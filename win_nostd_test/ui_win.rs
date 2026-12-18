use crate::mqtt_work::{check_nonce, solve_mining_task};
use crate::vault_win::{
    mqtt_poll_event, mqtt_send_ai, mqtt_send_req, record_verified_proof, GetTickCount64, Stats,
    EV_TEXT, EV_TLEN,
};

pub const WIN_W: usize = 640;
pub const WIN_H: usize = 560;

pub struct UiState {
    pub stats: Stats,
    pub auto_pilot: bool,
    pub last_auto: u64,
    pub prompt: [u8; 48],
    pub plen: usize,
    pub log0: [u8; 64],
    pub log0_len: usize,
    pub log1: [u8; 64],
    pub log1_len: usize,
    pub log2: [u8; 64],
    pub log2_len: usize,
    pub hover: u8,
}

impl UiState {
    pub unsafe fn new(stats: Stats) -> Self {
        let mut a = Self {
            stats,
            auto_pilot: false,
            last_auto: GetTickCount64(),
            prompt: [0; 48],
            plen: 0,
            log0: [0; 64],
            log0_len: 0,
            log1: [0; 64],
            log1_len: 0,
            log2: [0; 64],
            log2_len: 0,
            hover: 0,
        };
        let def_p = b"WHAT IS RUST NOSTD IN 5 WORDS?";
        a.prompt[..def_p.len()].copy_from_slice(def_p);
        a.plen = def_p.len();
        a.set_log(2, b"CREDITS LOCKED BY CRYPTOGRAPHIC ACK + HASH CHAIN");
        a.set_log(1, b"CLICK AUTO-PILOT FOR AUTONOMOUS P2P BARTER");
        if a.stats.tampered {
            a.set_log(0, b"[SECURITY] VAULT SEAL MISMATCH -> RESET TO 0");
        } else {
            let mut b0 = [0u8; 64];
            let mut p = put_str(&mut b0, b"NODE #");
            p += put_num(&mut b0[p..], a.stats.node_id);
            p += put_str(&mut b0[p..], b" ONLINE (ACK-VERIFIED LEDGER + SEAL V2)");
            a.set_log(0, &b0[..p]);
        }
        a
    }

    pub fn set_log(&mut self, idx: usize, s: &[u8]) {
        let n = if s.len() > 64 { 64 } else { s.len() };
        if idx == 0 { self.log0[..n].copy_from_slice(&s[..n]); self.log0_len = n; }
        else if idx == 1 { self.log1[..n].copy_from_slice(&s[..n]); self.log1_len = n; }
        else { self.log2[..n].copy_from_slice(&s[..n]); self.log2_len = n; }
    }

    pub fn push_log(&mut self, s: &[u8]) {
        self.log2 = self.log1; self.log2_len = self.log1_len;
        self.log1 = self.log0; self.log1_len = self.log0_len;
        self.set_log(0, s);
    }

    pub unsafe fn on_char(&mut self, ch: u8) {
        if ch == 8 { if self.plen > 0 { self.plen -= 1; } }
        else if ch == 13 { self.dispatch_ai(); }
        else if ch >= 32 && ch < 127 && self.plen < 46 {
            self.prompt[self.plen] = if ch >= b'a' && ch <= b'z' { ch - 32 } else { ch };
            self.plen += 1;
        }
    }

    pub unsafe fn dispatch_pow(&mut self) {
        if self.stats.credits >= 10 {
            let seed = ((GetTickCount64() as u32) ^ 0xA5A51337) | 1;
            record_verified_proof(&mut self.stats, -10, seed, 0);
            mqtt_send_req(seed);
            let mut b = [0u8; 64];
            let mut p = put_str(&mut b, b"[POW-OUT] SENT SEED=");
            p += put_num(&mut b[p..], (seed % 100000) as u64);
            p += put_str(&mut b[p..], b" (-10, AWAITING ACK)");
            self.push_log(&b[..p]);
        } else {
            self.push_log(b"[WARN] INSUFFICIENT SWAPT BALANCE");
        }
    }

    pub unsafe fn dispatch_ai(&mut self) {
        if self.plen == 0 { return; }
        if self.stats.credits >= 10 {
            let req_id = ((GetTickCount64() as u32) ^ 0x5A17) | 1;
            record_verified_proof(&mut self.stats, -10, req_id, 0);
            mqtt_send_ai(req_id, &self.prompt[..self.plen]);
            let mut b = [0u8; 64];
            let mut p = put_str(&mut b, b"[AI-OUT] ");
            p += put_str(&mut b[p..], &self.prompt[..self.plen]);
            self.push_log(&b[..p]);
        } else {
            self.push_log(b"[WARN] NEED 10 SWAPT (MINE PROOF OR WAIT PEER)");
        }
    }

    pub unsafe fn on_timer(&mut self) -> bool {
        let mut dirty = false;
        let now = GetTickCount64();
        if self.auto_pilot && now.wrapping_sub(self.last_auto) >= 9000 {
            self.last_auto = now;
            if self.stats.credits >= 10 { self.dispatch_pow(); dirty = true; }
        }
        if let Some((ev, peer, _seed, nonce, cycles)) = mqtt_poll_event(&mut self.stats) {
            let mut b = [0u8; 64];
            let mut p = 0;
            if ev == 1 {
                p += put_str(&mut b[p..], b"[ACK-EARN +10] FOR #"); p += put_num(&mut b[p..], peer);
                p += put_str(&mut b[p..], b" KEY="); p += put_num(&mut b[p..], nonce as u64);
                p += put_str(&mut b[p..], b" ("); p += put_num(&mut b[p..], cycles / 1000); p += put_str(&mut b[p..], b"K)");
            } else if ev == 2 {
                p += put_str(&mut b[p..], b"[OUT-ACK] VERIFIED BY #"); p += put_num(&mut b[p..], peer);
                p += put_str(&mut b[p..], b" KEY="); p += put_num(&mut b[p..], nonce as u64);
            } else if ev == 3 {
                p += put_str(&mut b[p..], b"[AI-ACK +10] #"); p += put_num(&mut b[p..], peer);
                p += put_str(&mut b[p..], b": "); p += put_str(&mut b[p..], &EV_TEXT[..EV_TLEN]);
            } else if ev == 4 {
                p += put_str(&mut b[p..], b"[AI-ANS #"); p += put_num(&mut b[p..], peer);
                p += put_str(&mut b[p..], b"] "); p += put_str(&mut b[p..], &EV_TEXT[..EV_TLEN]);
            }
            self.push_log(&b[..p]);
            dirty = true;
        }
        dirty
    }

    pub fn on_move(&mut self, x: i32, y: i32) {
        self.hover = if in_rect(x, y, 56, 218, 252, 42) { 1 }
            else if in_rect(x, y, 332, 218, 252, 42) { 2 }
            else if in_rect(x, y, 56, 326, 336, 42) { 3 }
            else if in_rect(x, y, 404, 326, 180, 42) { 4 }
            else { 0 };
    }

    pub unsafe fn on_click(&mut self, x: i32, y: i32) {
        self.on_move(x, y);
        if self.hover == 1 {
            let seed = ((GetTickCount64() as u32) ^ 0x1337) | 1;
            let (nonce, cycles) = solve_mining_task(seed);
            if nonce > 0 && check_nonce(seed, nonce) {
                record_verified_proof(&mut self.stats, 10, seed, nonce);
                let mut b = [0u8; 64];
                let mut p = put_str(&mut b, b"[POW-SEALED] KEY=");
                p += put_num(&mut b[p..], nonce as u64);
                p += put_str(&mut b[p..], b" (+10 SWAPT, ");
                p += put_num(&mut b[p..], cycles / 1000);
                p += put_str(&mut b[p..], b"K)");
                self.push_log(&b[..p]);
            }
        } else if self.hover == 2 { self.dispatch_pow(); }
        else if self.hover == 3 { self.dispatch_ai(); }
        else if self.hover == 4 {
            self.auto_pilot = !self.auto_pilot;
            self.last_auto = GetTickCount64();
            self.push_log(if self.auto_pilot { b"[AUTO] AUTONOMOUS BARTER ENABLED (9S CYCLE)" } else { b"[AUTO] AUTONOMOUS BARTER PAUSED" });
        }
    }
}

fn put_str(dst: &mut [u8], s: &[u8]) -> usize { let n = if s.len() > dst.len() { dst.len() } else { s.len() }; dst[..n].copy_from_slice(&s[..n]); n }
fn put_num(dst: &mut [u8], mut v: u64) -> usize {
    let mut t = [0u8; 20]; let mut l = 0;
    if v == 0 { t[0] = b'0'; l = 1; } else { while v > 0 { t[l] = b'0' + (v % 10) as u8; v /= 10; l += 1; } }
    let mut w = 0; while l > 0 && w < dst.len() { l -= 1; dst[w] = t[l]; w += 1; } w
}
fn in_rect(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
fn fill_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    let (x0, y0, x1, y1) = (if x < 0 { 0 } else { x as usize }, if y < 0 { 0 } else { y as usize }, if x + w > WIN_W as i32 { WIN_W } else { (x + w) as usize }, if y + h > WIN_H as i32 { WIN_H } else { (y + h) as usize });
    let mut yy = y0; while yy < y1 { let row = yy * WIN_W; let mut xx = x0; while xx < x1 { fb[row + xx] = col; xx += 1; } yy += 1; }
}
fn stroke_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    fill_rect(fb, x, y, w, 1, col); fill_rect(fb, x, y + h - 1, w, 1, col); fill_rect(fb, x, y, 1, h, col); fill_rect(fb, x + w - 1, y, 1, h, col);
}
fn glyph(ch: u8) -> [u8; 8] {
    match ch {
        b'A' => [0x18,0x3C,0x66,0x66,0x7E,0x66,0x66,0x00], b'B' => [0x7C,0x66,0x66,0x7C,0x66,0x66,0x7C,0x00],
        b'C' => [0x3C,0x66,0x60,0x60,0x60,0x66,0x3C,0x00], b'D' => [0x78,0x6C,0x66,0x66,0x66,0x6C,0x78,0x00],
        b'E' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x7E,0x00], b'F' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x60,0x00],
        b'G' => [0x3C,0x66,0x60,0x6E,0x66,0x66,0x3E,0x00], b'H' => [0x66,0x66,0x66,0x7E,0x66,0x66,0x66,0x00],
        b'I' => [0x3C,0x18,0x18,0x18,0x18,0x18,0x3C,0x00], b'J' => [0x1E,0x0C,0x0C,0x0C,0x0C,0x6C,0x38,0x00],
        b'K' => [0x66,0x6C,0x78,0x70,0x78,0x6C,0x66,0x00], b'L' => [0x60,0x60,0x60,0x60,0x60,0x60,0x7E,0x00],
        b'M' => [0x63,0x77,0x7F,0x6B,0x63,0x63,0x63,0x00], b'N' => [0x66,0x76,0x7E,0x7E,0x6E,0x66,0x66,0x00],
        b'O' | b'0' => [0x3C,0x66,0x66,0x66,0x66,0x66,0x3C,0x00], b'P' => [0x7C,0x66,0x66,0x7C,0x60,0x60,0x60,0x00],
        b'Q' => [0x3C,0x66,0x66,0x66,0x6E,0x3C,0x06,0x00], b'R' => [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x66,0x00],
        b'S' => [0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00], b'T' => [0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00],
        b'U' => [0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00], b'V' => [0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00],
        b'W' => [0x63,0x63,0x63,0x6B,0x7F,0x77,0x63,0x00], b'X' => [0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00],
        b'Y' => [0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00], b'Z' => [0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00],
        b'1' => [0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00], b'2' => [0x3C,0x66,0x06,0x0C,0x18,0x30,0x7E,0x00],
        b'3' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00], b'4' => [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00],
        b'5' => [0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00], b'6' => [0x3C,0x60,0x7C,0x66,0x66,0x66,0x3C,0x00],
        b'7' => [0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00], b'8' => [0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00],
        b'9' => [0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00], b':' => [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00],
        b'.' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00], b'-' => [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00],
        b'+' => [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00], b'=' => [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00],
        b'!' => [0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00], b'?' => [0x3C,0x66,0x06,0x0C,0x18,0x00,0x18,0x00],
        b'(' => [0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00], b')' => [0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00],
        b'[' => [0x3C,0x30,0x30,0x30,0x30,0x30,0x3C,0x00], b']' => [0x3C,0x0C,0x0C,0x0C,0x0C,0x0C,0x3C,0x00],
        b'|' => [0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00], b'#' => [0x36,0x36,0x7F,0x36,0x7F,0x36,0x36,0x00],
        b'>' => [0x30,0x18,0x0C,0x06,0x0C,0x18,0x30,0x00], b',' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x30],
        _ => [0; 8],
    }
}
fn draw_bytes(fb: &mut [u32], mut x: i32, y: i32, s: &[u8], col: u32, scale: i32) {
    let mut i = 0;
    while i < s.len() {
        let ch = if s[i] >= b'a' && s[i] <= b'z' { s[i] - 32 } else { s[i] };
        let g = glyph(ch);
        let mut r = 0; while r < 8 { let mut c = 0; while c < 8 { if (g[r] >> (7 - c)) & 1 != 0 { fill_rect(fb, x + (c as i32) * scale, y + (r as i32) * scale, scale, scale, col); } c += 1; } r += 1; }
        x += 8 * scale; i += 1;
    }
}
pub fn render(fb: &mut [u32], app: &UiState) {
    fill_rect(fb, 0, 0, WIN_W as i32, WIN_H as i32, 0x00090D16);
    fill_rect(fb, 0, 0, WIN_W as i32, 34, 0x000F1522);
    fill_rect(fb, 18, 12, 10, 10, if app.stats.online { 0x0010B981 } else { 0x00F59E0B });
    draw_bytes(fb, 36, 13, b"SWAPTED WINDOWS NODE | ACK-VERIFIED P2P LEDGER", 0x00F8FAFC, 1);
    fill_rect(fb, 32, 48, 576, 496, 0x00131A29); stroke_rect(fb, 32, 48, 576, 496, 0x00263248);
    draw_bytes(fb, 56, 64, b"TAMPER-PROOF COMPUTE & AI BARTER (WINDOWS)", 0x00F8FAFC, 1);
    fill_rect(fb, 56, 88, 252, 112, 0x000D131F); stroke_rect(fb, 56, 88, 252, 112, 0x001E293B);
    draw_bytes(fb, 72, 102, b"SEALED BALANCE (SWAPT)", 0x0094A3B8, 1);
    let mut bbuf = [0u8; 20]; let bl = put_num(&mut bbuf, app.stats.credits);
    draw_bytes(fb, 72, 136, &bbuf[..bl], 0x0010B981, 3);
    fill_rect(fb, 332, 88, 252, 112, 0x000D131F); stroke_rect(fb, 332, 88, 252, 112, 0x001E293B);
    draw_bytes(fb, 348, 102, b"VERIFIED PROOFS", 0x0094A3B8, 1);
    let mut tbuf = [0u8; 20]; let tl = put_num(&mut tbuf, app.stats.tasks);
    draw_bytes(fb, 348, 130, &tbuf[..tl], 0x0038BDF8, 2);
    let mut ibuf = [0u8; 32]; let mut ip = put_str(&mut ibuf, b"YOUR NODE ID: #"); ip += put_num(&mut ibuf[ip..], app.stats.node_id);
    draw_bytes(fb, 348, 172, &ibuf[..ip], 0x00F8FAFC, 1);
    fill_rect(fb, 56, 218, 252, 42, if app.hover == 1 { 0x00059669 } else { 0x0010B981 });
    draw_bytes(fb, 84, 235, b"MINE PROOF (+10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 332, 218, 252, 42, if app.hover == 2 { 0x000284C7 } else { 0x000EA5E9 });
    draw_bytes(fb, 362, 235, b"SEND POW (-10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 56, 274, 528, 38, 0x00090D16); stroke_rect(fb, 56, 274, 528, 38, 0x006366F1);
    let mut pbuf = [0u8; 64]; let mut pp = put_str(&mut pbuf, b"PROMPT: "); pp += put_str(&mut pbuf[pp..], &app.prompt[..app.plen]); pp += put_str(&mut pbuf[pp..], b"_");
    draw_bytes(fb, 68, 289, &pbuf[..pp], 0x00F8FAFC, 1);
    fill_rect(fb, 56, 326, 336, 42, if app.hover == 3 { 0x004F46E5 } else { 0x006366F1 });
    draw_bytes(fb, 104, 343, b"ASK REMOTE AI (-10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 404, 326, 180, 42, if app.auto_pilot { 0x00D97706 } else { 0x00334155 });
    draw_bytes(fb, 424, 343, if app.auto_pilot { b"AUTO-PILOT: ON" } else { b"AUTO-PILOT: OFF" }, 0x00FFFFFF, 1);
    fill_rect(fb, 56, 384, 528, 140, 0x00090D16); stroke_rect(fb, 56, 384, 528, 140, 0x001E293B);
    draw_bytes(fb, 70, 396, b"LIVE CRYPTO-VERIFIED AUDIT LOG:", 0x0064748B, 1);
    draw_bytes(fb, 70, 422, &app.log0[..app.log0_len], 0x0010B981, 1);
    draw_bytes(fb, 70, 454, &app.log1[..app.log1_len], 0x0038BDF8, 1);
    draw_bytes(fb, 70, 486, &app.log2[..app.log2_len], 0x0094A3B8, 1);
}
