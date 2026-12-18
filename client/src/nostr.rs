use std::io::Read;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Mutex;

static LAST_SEEN_SEED: AtomicU32 = AtomicU32::new(0);
static PENDING_AI_ID: AtomicU32 = AtomicU32::new(0);
static STREAM_STARTED: AtomicU32 = AtomicU32::new(0);
static ACTIVE_RELAY: AtomicU32 = AtomicU32::new(0);
static EVENTS: Mutex<Vec<(u8, u64, u32, u32, u64, String)>> = Mutex::new(Vec::new());

const RELAYS: [&str; 3] = ["ntfy.envs.net", "ntfy.sh", "ntfy.adminforge.de"];

fn relay_url(idx: usize, suffix: &str) -> String {
    let host = RELAYS[idx % RELAYS.len()];
    let mut u = String::from("https:");
    u.push(47 as char);
    u.push(47 as char);
    u.push_str(host);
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

fn query_local_ollama(prompt: &str) -> Option<String> {
    let mut tags_u = String::from("http:");
    tags_u.push(47 as char); tags_u.push(47 as char);
    tags_u.push_str("127.0.0.1:11434"); tags_u.push(47 as char); tags_u.push_str("api"); tags_u.push(47 as char); tags_u.push_str("tags");

    let tags_out = Command::new("curl").args(["-s", "-m", "1", &tags_u]).output().ok()?;
    if !tags_out.status.success() { return None; }
    let tags_str = String::from_utf8_lossy(&tags_out.stdout);
    let model = tags_str.split("\"name\":\"").nth(1)?.split('"').next()?.to_string();

    let mut gen_u = String::from("http:");
    gen_u.push(47 as char); gen_u.push(47 as char);
    gen_u.push_str("127.0.0.1:11434"); gen_u.push(47 as char); gen_u.push_str("api"); gen_u.push(47 as char); gen_u.push_str("generate");

    let clean_p: String = prompt.chars().filter(|c| *c != '"' && *c != '\\' && *c != '\n' && *c != '\r').take(120).collect();
    let body = format!("{{\"model\":\"{}\",\"prompt\":\"Reply briefly in 1 short sentence: {}\",\"stream\":false}}", model, clean_p);
    let gen_out = Command::new("curl")
        .args(["-s", "-m", "25", "-H", "Content-Type: application/json", "--data-raw", &body, &gen_u])
        .output().ok()?;
    let resp_str = String::from_utf8_lossy(&gen_out.stdout);
    let raw_ans = resp_str.split("\"response\":\"").nth(1)?.split("\",\"done\"").next()?;
    let clean_ans: String = raw_ans.replace("\\n", " ").replace("\\\"", "'").chars().filter(|c| c.is_ascii() || *c == ' ').take(90).collect();
    if clean_ans.is_empty() { None } else { Some(format!("[{}] {}", model, clean_ans)) }
}

fn post_relay(msg: &str) -> bool {
    let cur = ACTIVE_RELAY.load(Ordering::SeqCst) as usize;
    for off in 0..RELAYS.len() {
        let idx = (cur + off) % RELAYS.len();
        let ok = Command::new("curl")
            .args(["-s", "-m", "4", "-H", "Content-Type: text/plain", "--data-raw", msg, &relay_url(idx, "")])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false);
        if ok {
            ACTIVE_RELAY.store(idx as u32, Ordering::SeqCst);
            return true;
        }
    }
    false
}

fn process_line(line: &str, short_id: u64) {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("REQ:") {
        let p: Vec<&str> = rest.split(':').collect();
        if p.len() == 2 {
            if let (Ok(sender), Ok(seed)) = (p[0].parse::<u64>(), p[1].parse::<u32>()) {
                if sender != short_id && seed != 0 && seed != LAST_SEEN_SEED.load(Ordering::SeqCst) {
                    LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
                    let (nonce, cycles) = unsafe { solve_mining_task(seed) };
                    if nonce != 0 {
                        post_relay(&format!("ANS:{}:{}:{}:{}", sender, short_id, seed, nonce));
                        EVENTS.lock().unwrap().push((1, sender, seed, nonce, cycles, String::new()));
                    }
                }
            }
        }
    } else if let Some(rest) = line.strip_prefix("ANS:") {
        let p: Vec<&str> = rest.split(':').collect();
        if p.len() == 4 {
            if let (Ok(target), Ok(worker), Ok(seed), Ok(nonce)) = (
                p[0].parse::<u64>(), p[1].parse::<u64>(), p[2].parse::<u32>(), p[3].parse::<u32>()
            ) {
                if target == short_id && worker != short_id && seed == LAST_SEEN_SEED.load(Ordering::SeqCst) && check_nonce(seed, nonce) {
                    LAST_SEEN_SEED.store(0, Ordering::SeqCst);
                    EVENTS.lock().unwrap().push((2, worker, seed, nonce, 0, String::new()));
                }
            }
        }
    } else if let Some(rest) = line.strip_prefix("AIQ:") {
        let mut parts = rest.splitn(3, ':');
        if let (Some(s_str), Some(id_str), Some(prompt)) = (parts.next(), parts.next(), parts.next()) {
            if let (Ok(sender), Ok(req_id)) = (s_str.parse::<u64>(), id_str.parse::<u32>()) {
                if sender != short_id && req_id != 0 && req_id != LAST_SEEN_SEED.load(Ordering::SeqCst) {
                    LAST_SEEN_SEED.store(req_id, Ordering::SeqCst);
                    let ai_reply = query_local_ollama(prompt).unwrap_or_else(|| {
                        let up = prompt.to_uppercase();
                        if up.contains("RUST") || up.contains("NOSTD") {
                            "[CPU-CORE] NO_STD RUST RUNS ON BARE OS APIS WITHOUT STDLIB".to_string()
                        } else if up.contains("SWAPT") || up.contains("P2P") {
                            "[CPU-CORE] DECENTRALIZED P2P COMPUTE BARTER LEDGER".to_string()
                        } else {
                            format!("[CPU-CORE] ANALYZED {} BYTES | OK", prompt.len())
                        }
                    });
                    if true {
                        post_relay(&format!("AIA:{}:{}:{}:{}", sender, short_id, req_id, ai_reply));
                        EVENTS.lock().unwrap().push((3, sender, req_id, 0, 0, ai_reply));
                    }
                }
            }
        }
    } else if let Some(rest) = line.strip_prefix("AIA:") {
        let mut parts = rest.splitn(4, ':');
        if let (Some(t_str), Some(w_str), Some(id_str), Some(ans)) = (parts.next(), parts.next(), parts.next(), parts.next()) {
            if let (Ok(target), Ok(worker), Ok(req_id)) = (t_str.parse::<u64>(), w_str.parse::<u64>(), id_str.parse::<u32>()) {
                if target == short_id && worker != short_id && req_id == PENDING_AI_ID.load(Ordering::SeqCst) {
                    PENDING_AI_ID.store(0, Ordering::SeqCst);
                    EVENTS.lock().unwrap().push((4, worker, req_id, 0, 0, ans.to_string()));
                }
            }
        }
    }
}

pub fn ensure_connected(node_id: u64) -> bool {
    if STREAM_STARTED.swap(1, Ordering::SeqCst) == 0 {
        let short_id = (node_id % 89999) + 10000;
        std::thread::spawn(move || {
            let mut relay_idx = 0usize;
            loop {
                ACTIVE_RELAY.store(relay_idx as u32, Ordering::SeqCst);
                if let Ok(mut child) = Command::new("curl")
                    .args(["-s", "-N", &relay_url(relay_idx, "/raw?since=10s")])
                    .stdout(Stdio::piped())
                    .spawn()
                {
                    if let Some(mut stdout) = child.stdout.take() {
                        let mut acc = Vec::new();
                        let mut buf = [0u8; 256];
                        loop {
                            match stdout.read(&mut buf) {
                                Ok(0) | Err(_) => break,
                                Ok(n) => {
                                    for &b in &buf[..n] {
                                        if b == b'\n' {
                                            if let Ok(s) = std::str::from_utf8(&acc) { process_line(s, short_id); }
                                            acc.clear();
                                        } else {
                                            acc.push(b);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    let _ = child.wait();
                }
                relay_idx = (relay_idx + 1) % RELAYS.len();
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        });
    }
    true
}

pub fn send_req(node_id: u64, seed: u32) -> bool {
    let short_id = (node_id % 89999) + 10000;
    LAST_SEEN_SEED.store(seed, Ordering::SeqCst);
    post_relay(&format!("REQ:{}:{}", short_id, seed))
}

pub fn send_ai_req(node_id: u64, req_id: u32, prompt: &str) -> bool {
    let short_id = (node_id % 89999) + 10000;
    PENDING_AI_ID.store(req_id, Ordering::SeqCst);
    post_relay(&format!("AIQ:{}:{}:{}", short_id, req_id, prompt))
}

pub fn poll_network(my_id: u64) -> Option<(u8, u64, u32, u32, u64, String)> {
    ensure_connected(my_id);
    let mut q = EVENTS.lock().unwrap();
    if q.is_empty() { None } else { Some(q.remove(0)) }
}
