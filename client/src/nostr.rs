use std::io::{Read, Write};
use std::net::{TcpStream, UdpSocket};
use std::sync::Mutex;
use std::time::Duration;

static MQTT_STREAM: Mutex<Option<TcpStream>> = Mutex::new(None);
static UDP_SOCK: Mutex<Option<UdpSocket>> = Mutex::new(None);
const TOPIC: &[u8] = b"swapted/barter/v1";

pub fn check_nonce(seed: u32, nonce: u32) -> bool {
    let mut h: u32 = 0x811C_9DC5 ^ seed;
    for i in 0..8u32 {
        h ^= nonce.wrapping_add(i.wrapping_mul(0x9E37_79B9));
        h = h.wrapping_mul(0x0100_0193);
        h ^= h >> 13;
    }
    (h & 0x7FFF) == 0
}

pub unsafe fn solve_mining_task(seed: u32) -> (u32, u64) {
    let t0 = core::arch::x86_64::_rdtsc();
    for nonce in 1..5_000_000u32 {
        if check_nonce(seed, nonce) {
            return (nonce, core::arch::x86_64::_rdtsc().saturating_sub(t0));
        }
    }
    (0, core::arch::x86_64::_rdtsc().saturating_sub(t0))
}

pub fn ensure_connected(node_id: u64) -> bool {
    {
        let mut ug = UDP_SOCK.lock().unwrap();
        if ug.is_none() {
            if let Ok(u) = UdpSocket::bind("0.0.0.0:21337") {
                let _ = u.set_broadcast(true);
                let _ = u.set_nonblocking(true);
                *ug = Some(u);
            }
        }
    }
    let mut guard = MQTT_STREAM.lock().unwrap();
    if guard.is_some() { return true; }
    let addr = std::net::SocketAddr::from(([91, 121, 93, 94], 1883));
    if let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_millis(1200)) {
        let cid = format!("SWL{:06}", node_id % 999999);
        let mut conn = vec![0x10, (12 + cid.len()) as u8, 0x00, 0x04, b'M', b'Q', b'T', b'T', 0x04, 0x02, 0x00, 0x3C, 0x00, cid.len() as u8];
        conn.extend_from_slice(cid.as_bytes());
        if s.write_all(&conn).is_ok() {
            let _ = s.set_read_timeout(Some(Duration::from_millis(600)));
            let mut ack = [0u8; 8];
            let _ = s.read(&mut ack);
            let mut sub = vec![0x82, (5 + TOPIC.len()) as u8, 0x00, 0x01, 0x00, TOPIC.len() as u8];
            sub.extend_from_slice(TOPIC);
            sub.push(0x00);
            let _ = s.write_all(&sub);
            let _ = s.set_nonblocking(true);
            *guard = Some(s);
        }
    }
    UDP_SOCK.lock().unwrap().is_some() || guard.is_some()
}

fn publish_raw(payload: &[u8]) -> bool {
    let mut ok = false;
    if let Some(u) = UDP_SOCK.lock().unwrap().as_ref() {
        if u.send_to(payload, "255.255.255.255:21337").is_ok() { ok = true; }
    }
    let mut guard = MQTT_STREAM.lock().unwrap();
    if let Some(s) = guard.as_mut() {
        let mut pkt = vec![0x30, (2 + TOPIC.len() + payload.len()) as u8, 0x00, TOPIC.len() as u8];
        pkt.extend_from_slice(TOPIC);
        pkt.extend_from_slice(payload);
        if s.write_all(&pkt).is_ok() { ok = true; } else { *guard = None; }
    }
    ok
}

pub fn send_req(node_id: u64, seed: u32) -> bool {
    ensure_connected(node_id);
    let mut pay = Vec::with_capacity(16);
    pay.extend_from_slice(b"REQ!");
    pay.extend_from_slice(&node_id.to_le_bytes());
    pay.extend_from_slice(&seed.to_le_bytes());
    publish_raw(&pay)
}

pub fn poll_network(my_id: u64) -> Option<(u8, u64, u32, u32, u64)> {
    ensure_connected(my_id);
    let mut rx = [0u8; 512];
    let mut n = 0usize;
    if let Some(u) = UDP_SOCK.lock().unwrap().as_ref() {
        if let Ok((len, _)) = u.recv_from(&mut rx) { n = len; }
    }
    if n == 0 {
        let mut guard = MQTT_STREAM.lock().unwrap();
        if let Some(s) = guard.as_mut() {
            match s.read(&mut rx) {
                Ok(len) if len > 0 => n = len,
                Ok(_) => { *guard = None; }
                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(_) => { *guard = None; }
            }
        }
    }
    if n == 0 { return None; }
    let data = &rx[..n];
    let mut i = 0;
    while i + 16 <= data.len() {
        if &data[i..i + 4] == b"REQ!" {
            let sender = u64::from_le_bytes(data[i+4..i+12].try_into().ok()?);
            let seed = u32::from_le_bytes(data[i+12..i+16].try_into().ok()?);
            if sender != my_id && seed != 0 {
                let (nonce, cycles) = unsafe { solve_mining_task(seed) };
                if nonce != 0 {
                    let mut ans = Vec::with_capacity(28);
                    ans.extend_from_slice(b"ANS!");
                    ans.extend_from_slice(&sender.to_le_bytes());
                    ans.extend_from_slice(&my_id.to_le_bytes());
                    ans.extend_from_slice(&seed.to_le_bytes());
                    ans.extend_from_slice(&nonce.to_le_bytes());
                    publish_raw(&ans);
                    return Some((1, sender, seed, nonce, cycles));
                }
            }
        } else if i + 28 <= data.len() && &data[i..i + 4] == b"ANS!" {
            let target = u64::from_le_bytes(data[i+4..i+12].try_into().ok()?);
            let worker = u64::from_le_bytes(data[i+12..i+20].try_into().ok()?);
            let seed = u32::from_le_bytes(data[i+20..i+24].try_into().ok()?);
            let nonce = u32::from_le_bytes(data[i+24..i+28].try_into().ok()?);
            if target == my_id && worker != my_id && check_nonce(seed, nonce) {
                return Some((2, worker, seed, nonce, 0));
            }
        }
        i += 1;
    }
    None
}
