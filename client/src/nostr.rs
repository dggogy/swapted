use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

static LAST_SEEN_SEED: AtomicU32 = AtomicU32::new(0);
static STARTED: AtomicU32 = AtomicU32::new(0);
static OUTBOX: Mutex<Vec<String>> = Mutex::new(Vec::new());
static EVENTS: Mutex<Vec<(u8, u64, u32, u32, u64)>> = Mutex::new(Vec::new());
const TOPIC: &[u8] = b"swapted/global/v1";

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

fn mqtt_publish(s: &mut TcpStream, msg: &str) -> bool {
    let payload = msg.as_bytes();
    let rem = 2 + TOPIC.len() + payload.len();
    if rem > 127 { return false; }
    let mut pkt = vec![0x30, rem as u8, 0x00, TOPIC.len() as u8];
    pkt.extend_from_slice(TOPIC);
    pkt.extend_from_slice(payload);
    s.write_all(&pkt).is_ok()
}

fn handle_text(txt: &str, short_id: u64, s: &mut TcpStream) {
    for tok in txt.split(|c: char| !c.is_ascii_graphic()) {
        if let Some(rest) = tok.strip_prefix("REQ:") {
            let p: Vec<&str> = rest.split(':').collect();
            if p.len() == 2 {
                if let (Ok(sender), Ok(seed)) = (p[0].parse::<u64>(), p[1].parse::<u32>()) {
                    if sender != short_id && seed != 0 && seed != LAST_SEEN_SEED.load(Ordering::SeqCst) {
                        LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
                        let (nonce, cycles) = unsafe { solve_mining_task(seed) };
                        if nonce != 0 {
                            let _ = mqtt_publish(s, &format!("ANS:{}:{}:{}:{}", sender, short_id, seed, nonce));
                            EVENTS.lock().unwrap().push((1, sender, seed, nonce, cycles));
                        }
                    }
                }
            }
        } else if let Some(rest) = tok.strip_prefix("ANS:") {
            let p: Vec<&str> = rest.split(':').collect();
            if p.len() == 4 {
                if let (Ok(target), Ok(worker), Ok(seed), Ok(nonce)) = (
                    p[0].parse::<u64>(), p[1].parse::<u64>(), p[2].parse::<u32>(), p[3].parse::<u32>()
                ) {
                    if target == short_id && worker != short_id && seed == LAST_SEEN_SEED.load(Ordering::SeqCst) && check_nonce(seed, nonce) {
                        LAST_SEEN_SEED.store(0, Ordering::SeqCst);
                        EVENTS.lock().unwrap().push((2, worker, seed, nonce, 0));
                    }
                }
            }
        }
    }
}

pub fn ensure_connected(node_id: u64) -> bool {
    if STARTED.swap(1, Ordering::SeqCst) == 0 {
        let short_id = (node_id % 89999) + 10000;
        std::thread::spawn(move || loop {
            if let Some(addr) = "broker.emqx.io:1883".to_socket_addrs().ok().and_then(|mut it| it.next()) {
                if let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(3)) {
                    let cid = format!("SWL_{}", short_id);
                    let mut conn = vec![0x10, (12 + cid.len()) as u8, 0x00, 0x04, b'M', b'Q', b'T', b'T', 0x04, 0x02, 0x00, 0x1E, 0x00, cid.len() as u8];
                    conn.extend_from_slice(cid.as_bytes());
                    if s.write_all(&conn).is_ok() {
                        let mut sub = vec![0x82, (5 + TOPIC.len()) as u8, 0x00, 0x01, 0x00, TOPIC.len() as u8];
                        sub.extend_from_slice(TOPIC);
                        sub.push(0x00);
                        let _ = s.write_all(&sub);
                        let _ = s.set_read_timeout(Some(Duration::from_millis(150)));
                        let mut last_ping = Instant::now();
                        let mut rx = [0u8; 512];
                        loop {
                            let pending: Vec<String> = OUTBOX.lock().unwrap().drain(..).collect();
                            for msg in pending {
                                if !mqtt_publish(&mut s, &msg) { break; }
                            }
                            if last_ping.elapsed() >= Duration::from_secs(12) {
                                if s.write_all(&[0xC0, 0x00]).is_err() { break; }
                                last_ping = Instant::now();
                            }
                            match s.read(&mut rx) {
                                Ok(0) => break,
                                Ok(n) => {
                                    let txt = String::from_utf8_lossy(&rx[..n]);
                                    handle_text(&txt, short_id, &mut s);
                                }
                                Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock || e.kind() == std::io::ErrorKind::TimedOut => {}
                                Err(_) => break,
                            }
                        }
                    }
                }
            }
            std::thread::sleep(Duration::from_secs(2));
        });
    }
    true
}

pub fn send_req(node_id: u64, seed: u32) -> bool {
    let short_id = (node_id % 89999) + 10000;
    LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
    OUTBOX.lock().unwrap().push(format!("REQ:{}:{}", short_id, seed));
    true
}

pub fn poll_network(my_id: u64) -> Option<(u8, u64, u32, u32, u64)> {
    ensure_connected(my_id);
    let mut q = EVENTS.lock().unwrap();
    if q.is_empty() { None } else { Some(q.remove(0)) }
}
