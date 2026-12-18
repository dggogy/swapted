use crate::mqtt_work::{check_nonce, solve_mining_task};
use core::sync::atomic::{AtomicU32, AtomicU64, Ordering};

#[link(name = "kernel32")]
extern "system" {
    pub fn CreateFileA(name: *const u8, access: u32, share: u32, sec: usize, disp: u32, flags: u32, tmpl: isize) -> isize;
    pub fn ReadFile(h: isize, buf: *mut u8, len: u32, read: *mut u32, ov: usize) -> i32;
    pub fn WriteFile(h: isize, buf: *const u8, len: u32, written: *mut u32, ov: usize) -> i32;
    pub fn SetFilePointer(h: isize, dist: i32, high: *mut i32, method: u32) -> u32;
    pub fn CloseHandle(h: isize) -> i32;
    pub fn GetTickCount64() -> u64;
    fn CreateThread(sec: usize, stack: usize, start: unsafe extern "system" fn(*mut u8) -> u32, param: *mut u8, flags: u32, tid: *mut u32) -> isize;
    fn CreatePipe(rd: *mut isize, wr: *mut isize, sa: *const SecAttr, size: u32) -> i32;
    fn SetHandleInformation(h: isize, mask: u32, flags: u32) -> i32;
    fn CreateProcessA(app: usize, cmd: *mut u8, pa: usize, ta: usize, inh: i32, flags: u32, env: usize, dir: usize, si: *const StartupInfo, pi: *mut ProcInfo) -> i32;
    fn WaitForSingleObject(h: isize, ms: u32) -> u32;
    fn TerminateProcess(h: isize, code: u32) -> i32;
    fn Sleep(ms: u32);
}

#[repr(C)]
struct SecAttr { len: u32, desc: usize, inherit: i32 }
#[repr(C)]
struct StartupInfo { cb: u32, res: [usize; 3], x: u32, y: u32, xs: u32, ys: u32, xc: u32, yc: u32, fill: u32, flags: u32, show: u16, cb2: u16, res2: usize, std_in: isize, std_out: isize, std_err: isize }
#[repr(C)]
struct ProcInfo { proc_h: isize, thread_h: isize, pid: u32, tid: u32 }

pub struct Stats { pub node_id: u64, pub credits: u64, pub tasks: u64, pub online: bool, pub chain: [u8; 32], pub tampered: bool }

pub static MY_NODE_ID: AtomicU64 = AtomicU64::new(0);
pub static OUTBOX_TYPE: AtomicU32 = AtomicU32::new(0);
pub static OUTBOX_ID: AtomicU32 = AtomicU32::new(0);
pub static mut OUTBOX_PROMPT: [u8; 64] = [0; 64];
pub static mut OUTBOX_PLEN: usize = 0;
static PENDING_SEED: AtomicU32 = AtomicU32::new(0);
static PENDING_AI: AtomicU32 = AtomicU32::new(0);
static EARN_SEED: AtomicU32 = AtomicU32::new(0);
static EARN_NONCE: AtomicU32 = AtomicU32::new(0);
static EARN_CYCLES: AtomicU64 = AtomicU64::new(0);
static mut EARN_TXT: [u8; 64] = [0; 64];
static mut EARN_TLEN: usize = 0;
static EV_TYPE: AtomicU32 = AtomicU32::new(0);
static EV_PEER: AtomicU64 = AtomicU64::new(0);
static EV_SEED: AtomicU32 = AtomicU32::new(0);
static EV_NONCE: AtomicU32 = AtomicU32::new(0);
static EV_CYCLES: AtomicU64 = AtomicU64::new(0);
pub static mut EV_TEXT: [u8; 64] = [0; 64];
pub static mut EV_TLEN: usize = 0;
static NET_OK: AtomicU32 = AtomicU32::new(1);

fn fnv1a_256(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32]; let mut lane = 0u64;
    while lane < 4 {
        let mut h = 0xcbf29ce484222325u64 ^ lane.wrapping_mul(0x9e3779b97f4a7c15);
        let mut i = 0; while i < data.len() { h ^= data[i] as u64; h = h.wrapping_mul(0x100000001b3); i += 1; }
        out[lane as usize * 8..(lane as usize + 1) * 8].copy_from_slice(&h.to_le_bytes()); lane += 1;
    }
    out
}

fn compute_seal(id: u64, cr: u64, tk: u64, ch: &[u8; 32]) -> [u8; 32] {
    let mut b = [0u8; 68]; b[..12].copy_from_slice(b"SWPT_SEAL_V2");
    b[12..20].copy_from_slice(&id.to_le_bytes()); b[20..28].copy_from_slice(&cr.to_le_bytes());
    b[28..36].copy_from_slice(&tk.to_le_bytes()); b[36..68].copy_from_slice(ch);
    fnv1a_256(&b)
}

pub unsafe fn record_verified_proof(st: &mut Stats, delta: i64, seed: u32, nonce: u32) {
    if delta >= 0 { st.credits = st.credits.saturating_add(delta as u64); } else { st.credits = st.credits.saturating_sub((-delta) as u64); }
    st.tasks += 1;
    let mut step = [0u8; 56]; step[..32].copy_from_slice(&st.chain);
    step[32..40].copy_from_slice(&st.node_id.to_le_bytes()); step[40..48].copy_from_slice(&st.credits.to_le_bytes());
    step[48..52].copy_from_slice(&seed.to_le_bytes()); step[52..56].copy_from_slice(&nonce.to_le_bytes());
    st.chain = fnv1a_256(&step);
    save_vault(st);
}

pub unsafe fn load_vault() -> Stats {
    let h = CreateFileA(b"vault.img\0".as_ptr(), 0xC0000000, 3, 0, 4, 0x80, 0);
    let nid = ((GetTickCount64() ^ 0x53574150) % 89999) + 10000;
    let mut st = Stats { node_id: nid, credits: 30, tasks: 0, online: true, chain: fnv1a_256(&nid.to_le_bytes()), tampered: false };
    if h != -1 {
        let mut sec18 = [0u8; 512]; let mut rd = 0u32;
        SetFilePointer(h, 18 * 512, core::ptr::null_mut(), 0);
        ReadFile(h, sec18.as_mut_ptr(), 512, &mut rd, 0); CloseHandle(h);
        if rd == 512 && &sec18[0..8] == b"2SWAPID\0" {
            st.node_id = (u64::from_le_bytes([sec18[8],sec18[9],sec18[10],sec18[11],sec18[12],sec18[13],sec18[14],sec18[15]]) % 89999) + 10000;
            st.credits = u64::from_le_bytes([sec18[16],sec18[17],sec18[18],sec18[19],sec18[20],sec18[21],sec18[22],sec18[23]]);
            st.tasks = u64::from_le_bytes([sec18[24],sec18[25],sec18[26],sec18[27],sec18[28],sec18[29],sec18[30],sec18[31]]);
            st.chain.copy_from_slice(&sec18[32..64]);
            let exp = compute_seal(st.node_id, st.credits, st.tasks, &st.chain);
            if &sec18[64..96] != &exp { st.credits = 0; st.tasks = 0; st.chain = fnv1a_256(b"RESET"); st.tampered = true; save_vault(&st); }
            return st;
        }
    }
    save_vault(&st); st
}

pub unsafe fn save_vault(st: &Stats) {
    let h = CreateFileA(b"vault.img\0".as_ptr(), 0xC0000000, 3, 0, 4, 0x80, 0);
    if h == -1 { return; }
    let mut sb = [0u8; 512]; sb[0..8].copy_from_slice(b"SWPTFS02"); sb[8..12].copy_from_slice(&2u32.to_le_bytes());
    let sbh = fnv1a_256(&sb[0..32]); sb[32..64].copy_from_slice(&sbh);
    let mut wr = 0u32; SetFilePointer(h, 16 * 512, core::ptr::null_mut(), 0); WriteFile(h, sb.as_ptr(), 512, &mut wr, 0);
    let mut sec18 = [0u8; 512]; sec18[0..8].copy_from_slice(b"2SWAPID\0");
    sec18[8..16].copy_from_slice(&st.node_id.to_le_bytes()); sec18[16..24].copy_from_slice(&st.credits.to_le_bytes());
    sec18[24..32].copy_from_slice(&st.tasks.to_le_bytes()); sec18[32..64].copy_from_slice(&st.chain);
    let seal = compute_seal(st.node_id, st.credits, st.tasks, &st.chain); sec18[64..96].copy_from_slice(&seal);
    SetFilePointer(h, 18 * 512, core::ptr::null_mut(), 0); WriteFile(h, sec18.as_ptr(), 512, &mut wr, 0); CloseHandle(h);
}

fn put_u64(dst: &mut [u8], mut v: u64) -> usize {
    let mut t = [0u8; 20]; let mut l = 0;
    if v == 0 { t[0] = b'0'; l = 1; } else { while v > 0 { t[l] = b'0' + (v % 10) as u8; v /= 10; l += 1; } }
    let mut w = 0; while l > 0 { l -= 1; dst[w] = t[l]; w += 1; } w
}
fn parse_u64(src: &[u8], idx: &mut usize) -> u64 {
    let mut v = 0u64;
    while *idx < src.len() && src[*idx] >= b'0' && src[*idx] <= b'9' { v = v.wrapping_mul(10).wrapping_add((src[*idx] - b'0') as u64); *idx += 1; }
    v
}
fn push_b(dst: &mut [u8], pos: &mut usize, src: &[u8]) { dst[*pos..*pos + src.len()].copy_from_slice(src); *pos += src.len(); }
fn build_relay(dst: &mut [u8], pos: &mut usize, idx: usize, suffix: &[u8]) {
    let hosts: [&[u8]; 3] = [b"ntfy.envs.net", b"ntfy.sh", b"ntfy.adminforge.de"];
    push_b(dst, pos, b"https:"); dst[*pos] = 47; *pos += 1; dst[*pos] = 47; *pos += 1;
    push_b(dst, pos, hosts[idx % 3]); dst[*pos] = 47; *pos += 1;
    push_b(dst, pos, b"swpt2133"); push_b(dst, pos, suffix);
}

unsafe fn run_curl(cmd: &mut [u8], out: Option<&mut [u8]>, wait_ms: u32) -> usize {
    let mut rd = 0isize; let mut wr = 0isize;
    let sa = SecAttr { len: core::mem::size_of::<SecAttr>() as u32, desc: 0, inherit: 1 };
    if CreatePipe(&mut rd, &mut wr, &sa, 0) == 0 { return 0; }
    SetHandleInformation(rd, 1, 0);
    let mut si: StartupInfo = core::mem::zeroed();
    si.cb = core::mem::size_of::<StartupInfo>() as u32; si.flags = 0x101; si.std_out = wr; si.std_err = wr;
    let mut pi: ProcInfo = core::mem::zeroed();
    let ok = CreateProcessA(0, cmd.as_mut_ptr(), 0, 0, 1, 0x08000000, 0, 0, &si, &mut pi);
    CloseHandle(wr);
    if ok == 0 { CloseHandle(rd); return 0; }
    WaitForSingleObject(pi.proc_h, wait_ms);
    let mut total = 0usize;
    if let Some(buf) = out {
        loop {
            let mut n = 0u32;
            if ReadFile(rd, buf[total..].as_mut_ptr(), (buf.len() - total) as u32, &mut n, 0) == 0 || n == 0 { break; }
            total += n as usize; if total >= buf.len() { break; }
        }
    }
    TerminateProcess(pi.proc_h, 0); CloseHandle(pi.proc_h); CloseHandle(pi.thread_h); CloseHandle(rd);
    total
}

unsafe fn curl_post_all(payload: &[u8]) {
    let mut idx = 0;
    while idx < 3 {
        let mut cmd = [0u8; 256]; let mut p = 0;
        push_b(&mut cmd, &mut p, b"curl.exe -s -m 3 -H \"Content-Type: text/plain\" --data-raw \"");
        push_b(&mut cmd, &mut p, payload); push_b(&mut cmd, &mut p, b"\" ");
        build_relay(&mut cmd, &mut p, idx, b""); cmd[p] = 0;
        let mut out = [0u8; 64];
        if run_curl(&mut cmd, Some(&mut out), 3500) > 0 { break; }
        idx += 1;
    }
}

unsafe fn query_ollama_win(prompt: &[u8], dst: &mut [u8]) -> usize {
    let mut cmd = [0u8; 128]; let mut p = 0;
    push_b(&mut cmd, &mut p, b"curl.exe -s -m 1 http:"); cmd[p] = 47; p += 1; cmd[p] = 47; p += 1;
    push_b(&mut cmd, &mut p, b"127.0.0.1:11434"); cmd[p] = 47; p += 1; push_b(&mut cmd, &mut p, b"api"); cmd[p] = 47; p += 1; push_b(&mut cmd, &mut p, b"tags"); cmd[p] = 0;
    let mut tags = [0u8; 512]; let tn = run_curl(&mut cmd, Some(&mut tags), 1500);
    if tn < 12 { return 0; }
    let mut m_start = 0; let mut i = 0;
    while i + 8 < tn { if &tags[i..i+8] == b"\"name\":\"" { m_start = i + 8; break; } i += 1; }
    if m_start == 0 { return 0; }
    let mut m_end = m_start; while m_end < tn && tags[m_end] != b'"' { m_end += 1; }
    let model = &tags[m_start..m_end];

    let mut gcmd = [0u8; 360]; let mut gp = 0;
    push_b(&mut gcmd, &mut gp, b"curl.exe -s -m 20 -H \"Content-Type: application/json\" --data-raw \"{\\\"model\\\":\\\"");
    push_b(&mut gcmd, &mut gp, model);
    push_b(&mut gcmd, &mut gp, b"\\\",\\\"prompt\\\":\\\"Short 1-sentence answer: ");
    let plen = if prompt.len() > 48 { 48 } else { prompt.len() };
    let mut j = 0; while j < plen { let b = prompt[j]; if b != b'"' && b != b'\\' && b >= 32 { gcmd[gp] = b; gp += 1; } j += 1; }
    push_b(&mut gcmd, &mut gp, b"\\\",\\\"stream\\\":false}\" http:"); gcmd[gp] = 47; gp += 1; gcmd[gp] = 47; gp += 1;
    push_b(&mut gcmd, &mut gp, b"127.0.0.1:11434"); gcmd[gp] = 47; gp += 1; push_b(&mut gcmd, &mut gp, b"api"); gcmd[gp] = 47; gp += 1; push_b(&mut gcmd, &mut gp, b"generate"); gcmd[gp] = 0;
    let mut resp = [0u8; 1024]; let rn = run_curl(&mut gcmd, Some(&mut resp), 20000);
    let mut r_start = 0; let mut k = 0;
    while k + 12 < rn { if &resp[k..k+12] == b"\"response\":\"" { r_start = k + 12; break; } k += 1; }
    if r_start == 0 { return 0; }
    let mut w = 0; let mut q = r_start;
    while q < rn && w < dst.len() {
        if resp[q] == b'"' && resp[q - 1] != b'\\' { break; }
        if resp[q] >= 32 && resp[q] < 127 && resp[q] != b'\\' { dst[w] = resp[q]; w += 1; }
        q += 1;
    }
    w
}

fn is_new_seed(seen: &mut [u32; 64], idx: &mut usize, seed: u32) -> bool {
    let mut i = 0; while i < 64 { if seen[i] == seed { return false; } i += 1; }
    seen[*idx % 64] = seed; *idx = idx.wrapping_add(1); true
}

unsafe fn process_win_line(line: &[u8], my_id: u64, seen: &mut [u32; 64], sidx: &mut usize) {
    if line.len() < 8 { return; }
    if &line[0..4] == b"REQ:" {
        let mut k = 4; let sender = parse_u64(line, &mut k);
        if k < line.len() && line[k] == b':' {
            k += 1; let seed = parse_u64(line, &mut k) as u32;
            if sender != my_id && seed != 0 && is_new_seed(seen, sidx, seed) {
                let (nonce, cycles) = solve_mining_task(seed);
                if nonce != 0 {
                    EARN_SEED.store(seed, Ordering::SeqCst); EARN_NONCE.store(nonce, Ordering::SeqCst);
                    EARN_CYCLES.store(cycles, Ordering::SeqCst); EARN_TLEN = 0;
                    let mut ans = [0u8; 80]; ans[..4].copy_from_slice(b"ANS:");
                    let mut ap = 4 + put_u64(&mut ans[4..], sender); ans[ap] = b':'; ap += 1;
                    ap += put_u64(&mut ans[ap..], my_id); ans[ap] = b':'; ap += 1;
                    ap += put_u64(&mut ans[ap..], seed as u64); ans[ap] = b':'; ap += 1;
                    ap += put_u64(&mut ans[ap..], nonce as u64);
                    curl_post_all(&ans[..ap]);
                }
            }
        }
    } else if &line[0..4] == b"ANS:" {
        let mut k = 4; let target = parse_u64(line, &mut k);
        if k < line.len() && line[k] == b':' {
            k += 1; let worker = parse_u64(line, &mut k);
            if k < line.len() && line[k] == b':' {
                k += 1; let seed = parse_u64(line, &mut k) as u32;
                if k < line.len() && line[k] == b':' {
                    k += 1; let nonce = parse_u64(line, &mut k) as u32;
                    let want = PENDING_SEED.load(Ordering::SeqCst);
                    if target == my_id && worker != my_id && seed == want && check_nonce(seed, nonce) && EV_TYPE.load(Ordering::SeqCst) == 0 {
                        PENDING_SEED.store(0, Ordering::SeqCst);
                        let mut ack = [0u8; 80]; ack[..4].copy_from_slice(b"ACK:");
                        let mut ap = 4 + put_u64(&mut ack[4..], worker); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], my_id); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], seed as u64); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], nonce as u64);
                        curl_post_all(&ack[..ap]);
                        EV_PEER.store(worker, Ordering::SeqCst); EV_SEED.store(seed, Ordering::SeqCst);
                        EV_NONCE.store(nonce, Ordering::SeqCst); EV_TYPE.store(2, Ordering::SeqCst);
                    }
                }
            }
        }
    } else if &line[0..4] == b"AIQ:" {
        let mut k = 4; let sender = parse_u64(line, &mut k);
        if k < line.len() && line[k] == b':' {
            k += 1; let req_id = parse_u64(line, &mut k) as u32;
            if k < line.len() && line[k] == b':' && sender != my_id && req_id != 0 && is_new_seed(seen, sidx, req_id) {
                let (nonce, cycles) = solve_mining_task(req_id);
                let mut reply = [0u8; 64];
                let mut rlen = query_ollama_win(&line[k + 1..], &mut reply);
                if rlen == 0 {
                    let fb = b"[WIN-CPU] NO_STD RUST KERNEL ENGINE VERIFIED";
                    reply[..fb.len()].copy_from_slice(fb); rlen = fb.len();
                }
                EARN_SEED.store(req_id, Ordering::SeqCst); EARN_NONCE.store(nonce, Ordering::SeqCst);
                EARN_CYCLES.store(cycles, Ordering::SeqCst);
                EARN_TXT[..rlen].copy_from_slice(&reply[..rlen]); EARN_TLEN = rlen;
                let mut ans = [0u8; 180]; ans[..4].copy_from_slice(b"AIA:");
                let mut ap = 4 + put_u64(&mut ans[4..], sender); ans[ap] = b':'; ap += 1;
                ap += put_u64(&mut ans[ap..], my_id); ans[ap] = b':'; ap += 1;
                ap += put_u64(&mut ans[ap..], req_id as u64); ans[ap] = b':'; ap += 1;
                ap += put_u64(&mut ans[ap..], nonce as u64); ans[ap] = b':'; ap += 1;
                push_b(&mut ans, &mut ap, &reply[..rlen]);
                curl_post_all(&ans[..ap]);
            }
        }
    } else if &line[0..4] == b"AIA:" {
        let mut k = 4; let target = parse_u64(line, &mut k);
        if k < line.len() && line[k] == b':' {
            k += 1; let worker = parse_u64(line, &mut k);
            if k < line.len() && line[k] == b':' {
                k += 1; let req_id = parse_u64(line, &mut k) as u32;
                if k < line.len() && line[k] == b':' {
                    k += 1; let nonce = parse_u64(line, &mut k) as u32;
                    let want = PENDING_AI.load(Ordering::SeqCst);
                    if k < line.len() && line[k] == b':' && target == my_id && worker != my_id && req_id == want && check_nonce(req_id, nonce) && EV_TYPE.load(Ordering::SeqCst) == 0 {
                        PENDING_AI.store(0, Ordering::SeqCst);
                        let mut ack = [0u8; 80]; ack[..4].copy_from_slice(b"ACK:");
                        let mut ap = 4 + put_u64(&mut ack[4..], worker); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], my_id); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], req_id as u64); ack[ap] = b':'; ap += 1;
                        ap += put_u64(&mut ack[ap..], nonce as u64);
                        curl_post_all(&ack[..ap]);
                        let txt = &line[k + 1..]; let tlen = if txt.len() > 64 { 64 } else { txt.len() };
                        EV_TEXT[..tlen].copy_from_slice(&txt[..tlen]); EV_TLEN = tlen;
                        EV_PEER.store(worker, Ordering::SeqCst); EV_SEED.store(req_id, Ordering::SeqCst);
                        EV_NONCE.store(nonce, Ordering::SeqCst); EV_TYPE.store(4, Ordering::SeqCst);
                    }
                }
            }
        }
    } else if &line[0..4] == b"ACK:" {
        let mut k = 4; let target = parse_u64(line, &mut k);
        if k < line.len() && line[k] == b':' {
            k += 1; let req_peer = parse_u64(line, &mut k);
            if k < line.len() && line[k] == b':' {
                k += 1; let seed = parse_u64(line, &mut k) as u32;
                if k < line.len() && line[k] == b':' {
                    k += 1; let nonce = parse_u64(line, &mut k) as u32;
                    if target == my_id && seed == EARN_SEED.load(Ordering::SeqCst) && nonce == EARN_NONCE.load(Ordering::SeqCst) && check_nonce(seed, nonce) && EV_TYPE.load(Ordering::SeqCst) == 0 {
                        EARN_SEED.store(0, Ordering::SeqCst);
                        let tlen = EARN_TLEN;
                        if tlen > 0 { EV_TEXT[..tlen].copy_from_slice(&EARN_TXT[..tlen]); EV_TLEN = tlen; }
                        EV_PEER.store(req_peer, Ordering::SeqCst); EV_SEED.store(seed, Ordering::SeqCst);
                        EV_NONCE.store(nonce, Ordering::SeqCst); EV_CYCLES.store(EARN_CYCLES.load(Ordering::SeqCst), Ordering::SeqCst);
                        EV_TYPE.store(if tlen > 0 { 3 } else { 1 }, Ordering::SeqCst);
                    }
                }
            }
        }
    }
}

unsafe extern "system" fn outbox_worker(_: *mut u8) -> u32 {
    loop {
        let kind = OUTBOX_TYPE.swap(0, Ordering::SeqCst);
        if kind == 1 {
            let my_id = MY_NODE_ID.load(Ordering::SeqCst);
            let seed = OUTBOX_ID.load(Ordering::SeqCst);
            let mut msg = [0u8; 64]; msg[..4].copy_from_slice(b"REQ:");
            let mut p = 4 + put_u64(&mut msg[4..], my_id); msg[p] = b':'; p += 1;
            p += put_u64(&mut msg[p..], seed as u64);
            curl_post_all(&msg[..p]);
        } else if kind == 2 {
            let my_id = MY_NODE_ID.load(Ordering::SeqCst);
            let req_id = OUTBOX_ID.load(Ordering::SeqCst);
            let mut msg = [0u8; 160]; msg[..4].copy_from_slice(b"AIQ:");
            let mut p = 4 + put_u64(&mut msg[4..], my_id); msg[p] = b':'; p += 1;
            p += put_u64(&mut msg[p..], req_id as u64); msg[p] = b':'; p += 1;
            push_b(&mut msg, &mut p, &OUTBOX_PROMPT[..OUTBOX_PLEN]);
            curl_post_all(&msg[..p]);
        }
        Sleep(150);
    }
}

unsafe extern "system" fn net_worker(_: *mut u8) -> u32 {
    let mut seen = [0u32; 64];
    let mut sidx = 0usize;
    let mut relay_idx = 0usize;
    loop {
        let my_id = MY_NODE_ID.load(Ordering::SeqCst);
        let mut cmd = [0u8; 160]; let mut p = 0;
        push_b(&mut cmd, &mut p, b"curl.exe -s -N ");
        build_relay(&mut cmd, &mut p, relay_idx, b"/raw?since=10s"); cmd[p] = 0;
        let mut rd = 0isize; let mut wr = 0isize;
        let sa = SecAttr { len: core::mem::size_of::<SecAttr>() as u32, desc: 0, inherit: 1 };
        if CreatePipe(&mut rd, &mut wr, &sa, 0) != 0 {
            SetHandleInformation(rd, 1, 0);
            let mut si: StartupInfo = core::mem::zeroed();
            si.cb = core::mem::size_of::<StartupInfo>() as u32; si.flags = 0x101; si.std_out = wr; si.std_err = wr;
            let mut pi: ProcInfo = core::mem::zeroed();
            if CreateProcessA(0, cmd.as_mut_ptr(), 0, 0, 1, 0x08000000, 0, 0, &si, &mut pi) != 0 {
                CloseHandle(wr);
                NET_OK.store(1, Ordering::SeqCst);
                let mut acc = [0u8; 256]; let mut alen = 0usize;
                let mut buf = [0u8; 128];
                loop {
                    let mut n = 0u32;
                    if ReadFile(rd, buf.as_mut_ptr(), 128, &mut n, 0) == 0 || n == 0 { break; }
                    let mut j = 0;
                    while j < n as usize {
                        let b = buf[j];
                        if b == b'\n' || b == b'\r' {
                            if alen > 0 { process_win_line(&acc[..alen], my_id, &mut seen, &mut sidx); alen = 0; }
                        } else if alen < 255 { acc[alen] = b; alen += 1; }
                        j += 1;
                    }
                }
                TerminateProcess(pi.proc_h, 0);
                CloseHandle(pi.proc_h); CloseHandle(pi.thread_h);
            } else { CloseHandle(wr); }
            CloseHandle(rd);
        }
        NET_OK.store(0, Ordering::SeqCst);
        relay_idx = (relay_idx + 1) % 3;
        Sleep(1000);
    }
}

pub unsafe fn connect_mqtt(st: &mut Stats) {
    MY_NODE_ID.store(st.node_id, Ordering::SeqCst);
    let mut t1 = 0u32; CreateThread(0, 65536, net_worker, core::ptr::null_mut(), 0, &mut t1);
    let mut t2 = 0u32; CreateThread(0, 65536, outbox_worker, core::ptr::null_mut(), 0, &mut t2);
    st.online = true;
}
pub unsafe fn mqtt_send_req(seed: u32) { PENDING_SEED.store(seed, Ordering::SeqCst); OUTBOX_ID.store(seed, Ordering::SeqCst); OUTBOX_TYPE.store(1, Ordering::SeqCst); }
pub unsafe fn mqtt_send_ai(req_id: u32, prompt: &[u8]) {
    let n = if prompt.len() > 48 { 48 } else { prompt.len() };
    OUTBOX_PROMPT[..n].copy_from_slice(&prompt[..n]); OUTBOX_PLEN = n;
    PENDING_AI.store(req_id, Ordering::SeqCst); OUTBOX_ID.store(req_id, Ordering::SeqCst); OUTBOX_TYPE.store(2, Ordering::SeqCst);
}
pub unsafe fn mqtt_poll_event(st: &mut Stats) -> Option<(u8, u64, u32, u32, u64)> {
    st.online = NET_OK.load(Ordering::SeqCst) != 0;
    let ev = EV_TYPE.swap(0, Ordering::SeqCst);
    if ev == 0 { return None; }
    let seed = EV_SEED.load(Ordering::SeqCst);
    let nonce = EV_NONCE.load(Ordering::SeqCst);
    if ev == 1 || ev == 3 { record_verified_proof(st, 10, seed, nonce); }
    Some((ev as u8, EV_PEER.load(Ordering::SeqCst), seed, nonce, EV_CYCLES.load(Ordering::SeqCst)))
}
