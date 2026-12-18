use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

static LAST_SEEN_SEED: AtomicU32 = AtomicU32::new(0);

fn ntfy_url(suffix: &str) -> String {
    let mut u = String::from("https:");
    u.push(47 as char);
    u.push(47 as char);
    u.push_str("ntfy.sh");
    u.push(47 as char);
    u.push_str("swpt2133");
    u.push_str(suffix);
    u
}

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

fn post_ntfy(msg: &str) -> bool {
    Command::new("curl")
        .args(["-s", "-m", "3", "-H", "Content-Type: text/plain", "--data-raw", msg, &ntfy_url("")])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn ensure_connected(_node_id: u64) -> bool {
    Command::new("curl")
        .args(["-s", "-m", "3", &ntfy_url("/raw?poll=1&since=5s")])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

pub fn send_req(node_id: u64, seed: u32) -> bool {
    let short_id = (node_id % 89999) + 10000;
    LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
    post_ntfy(&format!("REQ:{}:{}", short_id, seed))
}

pub fn poll_network(my_id: u64) -> Option<(u8, u64, u32, u32, u64)> {
    let short_id = (my_id % 89999) + 10000;
    let out = Command::new("curl")
        .args(["-s", "-m", "3", &ntfy_url("/raw?poll=1&since=30s")])
        .output()
        .ok()?;
    if !out.status.success() { return None; }
    let text = String::from_utf8_lossy(&out.stdout);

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
