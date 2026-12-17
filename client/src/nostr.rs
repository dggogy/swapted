use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

static LAST_SEEN_SEED: AtomicU32 = AtomicU32::new(0);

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

fn open_ntfy() -> Option<TcpStream> {
    let addr = "ntfy.sh:80".to_socket_addrs().ok()?.next()?;
    let s = TcpStream::connect_timeout(&addr, Duration::from_millis(1200)).ok()?;
    let _ = s.set_read_timeout(Some(Duration::from_millis(1200)));
    let _ = s.set_write_timeout(Some(Duration::from_millis(1200)));
    Some(s)
}

fn post_ntfy(msg: &str) -> bool {
    let mut s = match open_ntfy() { Some(st) => st, None => return false };
    let body = format!("{{\"topic\":\"swapted_barter_2133\",\"message\":\"{}\"}}", msg);
    let req = format!(
        "POST / HTTP/1.1\r\nHost: ntfy.sh\r\nContent-Type: application/json\r\nConnection: close\r\nContent-Length: {}\r\n\r\n{}",
        body.len(),
        body
    );
    if s.write_all(req.as_bytes()).is_err() { return false; }
    let mut rx = [0u8; 128];
    let _ = s.read(&mut rx);
    true
}

pub fn ensure_connected(_node_id: u64) -> bool {
    open_ntfy().is_some()
}

pub fn send_req(node_id: u64, seed: u32) -> bool {
    let short_id = (node_id % 89999) + 10000;
    LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
    post_ntfy(&format!("REQ:{}:{}", short_id, seed))
}

pub fn poll_network(my_id: u64) -> Option<(u8, u64, u32, u32, u64)> {
    let short_id = (my_id % 89999) + 10000;
    let mut s = open_ntfy()?;
    let get = b"GET /swapted_barter_2133/raw?poll=1&since=15s HTTP/1.1\r\nHost: ntfy.sh\r\nConnection: close\r\n\r\n";
    s.write_all(get).ok()?;
    let mut text = String::new();
    let _ = s.read_to_string(&mut text);

    for line in text.lines() {
        let line = line.trim();
        if let Some(rest) = line.strip_prefix("REQ:") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 2 {
                if let (Ok(sender), Ok(seed)) = (parts[0].parse::<u64>(), parts[1].parse::<u32>()) {
                    if sender != short_id && seed != 0 && seed != LAST_SEEN_SEED.load(Ordering::SeqCst) {
                        LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
                        let (nonce, cycles) = unsafe { solve_mining_task(seed) };
                        if nonce != 0 {
                            post_ntfy(&format!("ANS:{}:{}:{}:{}", sender, short_id, seed, nonce));
                            return Some((1, sender, seed, nonce, cycles));
                        }
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("ANS:") {
            let parts: Vec<&str> = rest.split(':').collect();
            if parts.len() == 4 {
                if let (Ok(target), Ok(worker), Ok(seed), Ok(nonce)) = (
                    parts[0].parse::<u64>(),
                    parts[1].parse::<u64>(),
                    parts[2].parse::<u32>(),
                    parts[3].parse::<u32>(),
                ) {
                    if target == short_id && worker != short_id && seed == LAST_SEEN_SEED.load(Ordering::SeqCst) && check_nonce(seed, nonce) {
                        LAST_SEEN_SEED.store(0, Ordering::SeqCst);
                        return Some((2, worker, seed, nonce, 0));
                    }
                }
            }
        }
    }
    None
}
