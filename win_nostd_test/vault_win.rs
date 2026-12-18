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
    fn Sleep(ms: u32);
}

#[repr(C)]
struct SecAttr { len: u32, desc: usize, inherit: i32 }
#[repr(C)]
struct StartupInfo { cb: u32, res: [usize; 3], x: u32, y: u32, xs: u32, ys: u32, xc: u32, yc: u32, fill: u32, flags: u32, show: u16, cb2: u16, res2: usize, std_in: isize, std_out: isize, std_err: isize }
#[repr(C)]
struct ProcInfo { proc_h: isize, thread_h: isize, pid: u32, tid: u32 }

pub struct Stats { pub node_id: u64, pub credits: u64, pub tasks: u64, pub online: bool, pub last_seen_seed: u32 }

static MY_NODE_ID: AtomicU64 = AtomicU64::new(0);
static OUTBOX_SEED: AtomicU32 = AtomicU32::new(0);
static PENDING_SEED: AtomicU32 = AtomicU32::new(0);
static EV_TYPE: AtomicU32 = AtomicU32::new(0);
static EV_PEER: AtomicU64 = AtomicU64::new(0);
static EV_SEED: AtomicU32 = AtomicU32::new(0);
static EV_NONCE: AtomicU32 = AtomicU32::new(0);
static EV_CYCLES: AtomicU64 = AtomicU64::new(0);
static NET_OK: AtomicU32 = AtomicU32::new(1);

fn fnv1a_256(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    let mut lane = 0u64;
    while lane < 4 {
        let mut h = 0xcbf29ce484222325u64 ^ lane.wrapping_mul(0x9e3779b97f4a7c15);
        let mut i = 0;
        while i < data.len() { h ^= data[i] as u64; h = h.wrapping_mul(0x100000001b3); i += 1; }
        out[lane as usize * 8..(lane as usize + 1) * 8].copy_from_slice(&h.to_le_bytes());
        lane += 1;
    }
    out
}

pub unsafe fn load_vault() -> Stats {
    let h = CreateFileA(b"vault.img\0".as_ptr(), 0xC0000000, 3, 0, 4, 0x80, 0);
    let mut st = Stats { node_id: ((GetTickCount64() ^ 0x53574150) % 89999) + 10000, credits: 50, tasks: 0, online: true, last_seen_seed: 0 };
    if h != -1 {
        let mut sec18 = [0u8; 512];
        let mut rd = 0u32;
        SetFilePointer(h, 18 * 512, core::ptr::null_mut(), 0);
        ReadFile(h, sec18.as_mut_ptr(), 512, &mut rd, 0);
        CloseHandle(h);
        if rd == 512 && &sec18[0..8] == b"2SWAPID\0" {
            st.node_id = (u64::from_le_bytes([sec18[8],sec18[9],sec18[10],sec18[11],sec18[12],sec18[13],sec18[14],sec18[15]]) % 89999) + 10000;
            st.credits = u64::from_le_bytes([sec18[16],sec18[17],sec18[18],sec18[19],sec18[20],sec18[21],sec18[22],sec18[23]]);
            st.tasks = u64::from_le_bytes([sec18[24],sec18[25],sec18[26],sec18[27],sec18[28],sec18[29],sec18[30],sec18[31]]);
            return st;
        }
    }
    save_vault(&st);
    st
}

pub unsafe fn save_vault(st: &Stats) {
    let h = CreateFileA(b"vault.img\0".as_ptr(), 0xC0000000, 3, 0, 4, 0x80, 0);
    if h == -1 { return; }
    let mut sb = [0u8; 512];
    sb[0..8].copy_from_slice(b"SWPTFS01"); sb[8..12].copy_from_slice(&1u32.to_le_bytes());
    let sbh = fnv1a_256(&sb[0..32]); sb[32..64].copy_from_slice(&sbh);
    let mut wr = 0u32;
    SetFilePointer(h, 16 * 512, core::ptr::null_mut(), 0); WriteFile(h, sb.as_ptr(), 512, &mut wr, 0);
    let mut sec18 = [0u8; 512];
    sec18[0..8].copy_from_slice(b"2SWAPID\0"); sec18[8..16].copy_from_slice(&st.node_id.to_le_bytes());
    sec18[16..24].copy_from_slice(&st.credits.to_le_bytes()); sec18[24..32].copy_from_slice(&st.tasks.to_le_bytes());
    let h18 = fnv1a_256(&sec18[0..32]); sec18[32..64].copy_from_slice(&h18);
    SetFilePointer(h, 18 * 512, core::ptr::null_mut(), 0); WriteFile(h, sec18.as_ptr(), 512, &mut wr, 0);
    CloseHandle(h);
}

fn put_u64(dst: &mut [u8], mut v: u64) -> usize {
    let mut t = [0u8; 20];
    let mut l = 0;
    if v == 0 { t[0] = b'0'; l = 1; } else { while v > 0 { t[l] = b'0' + (v % 10) as u8; v /= 10; l += 1; } }
    let mut w = 0;
    while l > 0 { l -= 1; dst[w] = t[l]; w += 1; }
    w
}
fn parse_u64(src: &[u8], idx: &mut usize) -> u64 {
    let mut v = 0u64;
    while *idx < src.len() && src[*idx] >= b'0' && src[*idx] <= b'9' { v = v.wrapping_mul(10).wrapping_add((src[*idx] - b'0') as u64); *idx += 1; }
    v
}
fn push_bytes(dst: &mut [u8], pos: &mut usize, src: &[u8]) {
    dst[*pos..*pos + src.len()].copy_from_slice(src);
    *pos += src.len();
}
fn build_url(dst: &mut [u8], pos: &mut usize, suffix: &[u8]) {
    push_bytes(dst, pos, b"https:");
    dst[*pos] = 47; *pos += 1; dst[*pos] = 47; *pos += 1;
    push_bytes(dst, pos, b"ntfy.envs.net");
    dst[*pos] = 47; *pos += 1;
    push_bytes(dst, pos, b"swpt2133");
    push_bytes(dst, pos, suffix);
}

unsafe fn run_curl(cmd: &mut [u8], out: Option<&mut [u8]>) -> usize {
    let mut rd = 0isize; let mut wr = 0isize;
    let sa = SecAttr { len: core::mem::size_of::<SecAttr>() as u32, desc: 0, inherit: 1 };
    if CreatePipe(&mut rd, &mut wr, &sa, 0) == 0 { return 0; }
    SetHandleInformation(rd, 1, 0);
    let mut si: StartupInfo = core::mem::zeroed();
    si.cb = core::mem::size_of::<StartupInfo>() as u32;
    si.flags = 0x101; si.show = 0; si.std_out = wr; si.std_err = wr;
    let mut pi: ProcInfo = core::mem::zeroed();
    let ok = CreateProcessA(0, cmd.as_mut_ptr(), 0, 0, 1, 0x08000000, 0, 0, &si, &mut pi);
    CloseHandle(wr);
    if ok == 0 { CloseHandle(rd); return 0; }
    WaitForSingleObject(pi.proc_h, 4000);
    let mut total = 0usize;
    if let Some(buf) = out {
        loop {
            let mut n = 0u32;
            if ReadFile(rd, buf[total..].as_mut_ptr(), (buf.len() - total) as u32, &mut n, 0) == 0 || n == 0 { break; }
            total += n as usize; if total >= buf.len() { break; }
        }
    }
    CloseHandle(pi.proc_h); CloseHandle(pi.thread_h); CloseHandle(rd);
    total
}

unsafe fn curl_post(payload: &[u8]) -> bool {
    let mut cmd = [0u8; 192]; let mut p = 0;
    push_bytes(&mut cmd, &mut p, b"curl.exe -s -m 4 -H \"Content-Type: text/plain\" --data-raw \"");
    push_bytes(&mut cmd, &mut p, payload);
    push_bytes(&mut cmd, &mut p, b"\" ");
    build_url(&mut cmd, &mut p, b"");
    cmd[p] = 0;
    run_curl(&mut cmd, None);
    true
}

unsafe extern "system" fn net_worker(_: *mut u8) -> u32 {
    let mut last_seen = 0u32;
    loop {
        let my_id = MY_NODE_ID.load(Ordering::SeqCst);
        let out_seed = OUTBOX_SEED.swap(0, Ordering::SeqCst);
        if out_seed != 0 {
            let mut msg = [0u8; 64]; msg[..4].copy_from_slice(b"REQ:");
            let mut p = 4 + put_u64(&mut msg[4..], my_id); msg[p] = b':'; p += 1;
            p += put_u64(&mut msg[p..], out_seed as u64);
            curl_post(&msg[..p]);
        }
        let mut cmd = [0u8; 160]; let mut p = 0;
        push_bytes(&mut cmd, &mut p, b"curl.exe -s -m 4 ");
        build_url(&mut cmd, &mut p, b"/raw?poll=1&since=15s");
        cmd[p] = 0;
        let mut rx = [0u8; 1024];
        let total = run_curl(&mut cmd, Some(&mut rx));
        NET_OK.store(1, Ordering::SeqCst);
        let data = &rx[..total];
        let mut i = 0;
        while i + 8 < data.len() {
            if &data[i..i + 4] == b"REQ:" {
                let mut k = i + 4; let sender = parse_u64(data, &mut k);
                if k < data.len() && data[k] == b':' {
                    k += 1; let seed = parse_u64(data, &mut k) as u32;
                    if sender != my_id && seed != 0 && seed != last_seen && EV_TYPE.load(Ordering::SeqCst) == 0 {
                        last_seen = seed;
                        let (nonce, cycles) = solve_mining_task(seed);
                        if nonce != 0 {
                            let mut ans = [0u8; 80]; ans[..4].copy_from_slice(b"ANS:");
                            let mut ap = 4 + put_u64(&mut ans[4..], sender); ans[ap] = b':'; ap += 1;
                            ap += put_u64(&mut ans[ap..], my_id); ans[ap] = b':'; ap += 1;
                            ap += put_u64(&mut ans[ap..], seed as u64); ans[ap] = b':'; ap += 1;
                            ap += put_u64(&mut ans[ap..], nonce as u64);
                            curl_post(&ans[..ap]);
                            EV_PEER.store(sender, Ordering::SeqCst); EV_SEED.store(seed, Ordering::SeqCst);
                            EV_NONCE.store(nonce, Ordering::SeqCst); EV_CYCLES.store(cycles, Ordering::SeqCst);
                            EV_TYPE.store(1, Ordering::SeqCst);
                        }
                    }
                }
            } else if &data[i..i + 4] == b"ANS:" {
                let mut k = i + 4; let target = parse_u64(data, &mut k);
                if k < data.len() && data[k] == b':' {
                    k += 1; let worker = parse_u64(data, &mut k);
                    if k < data.len() && data[k] == b':' {
                        k += 1; let seed = parse_u64(data, &mut k) as u32;
                        if k < data.len() && data[k] == b':' {
                            k += 1; let nonce = parse_u64(data, &mut k) as u32;
                            let want = PENDING_SEED.load(Ordering::SeqCst);
                            if target == my_id && worker != my_id && seed == want && check_nonce(seed, nonce) && EV_TYPE.load(Ordering::SeqCst) == 0 {
                                PENDING_SEED.store(0, Ordering::SeqCst);
                                EV_PEER.store(worker, Ordering::SeqCst); EV_SEED.store(seed, Ordering::SeqCst);
                                EV_NONCE.store(nonce, Ordering::SeqCst); EV_TYPE.store(2, Ordering::SeqCst);
                            }
                        }
                    }
                }
            }
            i += 1;
        }
        Sleep(2500);
    }
}

pub unsafe fn connect_mqtt(st: &mut Stats) {
    MY_NODE_ID.store(st.node_id, Ordering::SeqCst);
    let mut tid = 0u32;
    CreateThread(0, 65536, net_worker, core::ptr::null_mut(), 0, &mut tid);
    st.online = true;
}
pub unsafe fn mqtt_send_req(st: &mut Stats, seed: u32) { st.last_seen_seed = seed; PENDING_SEED.store(seed, Ordering::SeqCst); OUTBOX_SEED.store(seed, Ordering::SeqCst); }
pub unsafe fn mqtt_poll_event(st: &mut Stats) -> Option<(u8, u64, u32, u32, u64)> {
    st.online = NET_OK.load(Ordering::SeqCst) != 0;
    let ev = EV_TYPE.swap(0, Ordering::SeqCst);
    if ev == 0 { return None; }
    if ev == 1 { st.credits += 10; st.tasks += 1; save_vault(st); }
    Some((ev as u8, EV_PEER.load(Ordering::SeqCst), EV_SEED.load(Ordering::SeqCst), EV_NONCE.load(Ordering::SeqCst), EV_CYCLES.load(Ordering::SeqCst)))
}
