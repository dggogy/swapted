use crate::mqtt_work::solve_mining_task;
use crate::vault_win::{connect_mqtt, mqtt_poll_event, mqtt_send_req, save_vault, GetTickCount64, Stats};

pub const WIN_W: usize = 640;
pub const WIN_H: usize = 510;

pub struct UiState {
    pub stats: Stats,
    pub log0: [u8; 64], pub len0: usize,
    pub log1: [u8; 64], pub len1: usize,
    pub log2: [u8; 64], pub len2: usize,
    pub status_ok: bool,
    pub hover: u8,
}

impl UiState {
    pub unsafe fn new(mut stats: Stats) -> Self {
        connect_mqtt(&mut stats);
        let mut s = Self {
            stats,
            log0: [0; 64], len0: 0,
            log1: [0; 64], len1: 0,
            log2: [0; 64], len2: 0,
            status_ok: true, hover: 0,
        };
        s.push_bytes(b"PRESS DISPATCH OR WAIT FOR REMOTE PEER");
        s.push_bytes(b"WAITING FOR GLOBAL P2P BARTER EVENTS...");
        s.push_fmt(b"WINDOWS NODE #", s.stats.node_id, b" ONLINE (HTTPS TLS)", 0);
        s
    }

    pub fn push_bytes(&mut self, msg: &[u8]) {
        self.log2 = self.log1; self.len2 = self.len1;
        self.log1 = self.log0; self.len1 = self.len0;
        let n = msg.len().min(64);
        self.log0[..n].copy_from_slice(&msg[..n]);
        self.len0 = n;
    }

    fn push_fmt(&mut self, p1: &[u8], v1: u64, p2: &[u8], v2: u64) {
        let mut buf = [0u8; 64];
        let mut p = 0;
        let n1 = p1.len().min(36);
        buf[..n1].copy_from_slice(&p1[..n1]); p += n1;
        p += write_u64(&mut buf[p..], v1);
        let n2 = p2.len().min(64 - p);
        buf[p..p + n2].copy_from_slice(&p2[..n2]); p += n2;
        if v2 > 0 { p += write_u64(&mut buf[p..], v2); }
        self.push_bytes(&buf[..p]);
    }

    pub unsafe fn on_timer(&mut self) -> bool {
        if let Some((ev, peer, _seed, nonce, _cycles)) = mqtt_poll_event(&mut self.stats) {
            if ev == 1 {
                self.push_fmt(b"[IN] SOLVED FOR #", peer, b" KEY=", nonce as u64);
                self.status_ok = true;
                return true;
            } else if ev == 2 {
                self.push_fmt(b"[OUT-OK] SOLVED BY #", peer, b" KEY=", nonce as u64);
                self.status_ok = true;
                return true;
            }
        }
        false
    }

    pub fn on_move(&mut self, x: i32, y: i32) {
        self.hover = if in_rect(x, y, 72, 232, 496, 48) { 1 } else if in_rect(x, y, 72, 292, 496, 48) { 2 } else { 0 };
    }

    pub unsafe fn on_click(&mut self, x: i32, y: i32) {
        self.on_move(x, y);
        if self.hover == 1 {
            let seed = (GetTickCount64() as u32) | 1;
            let (nonce, cycles) = solve_mining_task(seed);
            if nonce > 0 {
                let rew = (cycles / 250_000).clamp(5, 25);
                self.stats.credits += rew;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                self.push_fmt(b"[LOCAL] KEY=", nonce as u64, b" -> +SWAPT=", rew);
                self.status_ok = true;
            }
        } else if self.hover == 2 {
            if self.stats.credits >= 10 {
                let seed = (GetTickCount64() as u32) ^ 0xA5A5_1337;
                self.stats.credits -= 10;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                mqtt_send_req(&mut self.stats, seed);
                self.push_fmt(b"[OUT] SENT SEED=", (seed % 100000) as u64, b" (-10 SWAPT)", 0);
                self.status_ok = true;
            } else {
                self.push_bytes(b"[WARN] INSUFFICIENT SWAPT BALANCE");
                self.status_ok = false;
            }
        }
    }
}

fn write_u64(dst: &mut [u8], mut v: u64) -> usize {
    let mut tmp = [0u8; 20];
    let mut l = 0;
    if v == 0 { tmp[0] = b'0'; l = 1; } else { while v > 0 { tmp[l] = b'0' + (v % 10) as u8; v /= 10; l += 1; } }
    let mut w = 0;
    while l > 0 && w < dst.len() { l -= 1; dst[w] = tmp[l]; w += 1; }
    w
}
fn in_rect(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
fn fill_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    let (x0, y0, x1, y1) = (x.max(0) as usize, y.max(0) as usize, (x + w).min(WIN_W as i32).max(0) as usize, (y + h).min(WIN_H as i32).max(0) as usize);
    let mut yy = y0;
    while yy < y1 { let row = yy * WIN_W; let mut xx = x0; while xx < x1 { fb[row + xx] = col; xx += 1; } yy += 1; }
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
        b'R' => [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x66,0x00], b'S' => [0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00],
        b'T' => [0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00], b'U' => [0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00],
        b'V' => [0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00], b'W' => [0x63,0x63,0x63,0x6B,0x7F,0x77,0x63,0x00],
        b'X' => [0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00], b'Y' => [0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00],
        b'Z' => [0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00], b'1' => [0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00],
        b'2' => [0x3C,0x66,0x06,0x0C,0x18,0x30,0x7E,0x00], b'3' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00],
        b'4' => [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00], b'5' => [0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00],
        b'6' => [0x3C,0x60,0x7C,0x66,0x66,0x66,0x3C,0x00], b'7' => [0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00],
        b'8' => [0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00], b'9' => [0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00],
        b':' => [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00], b'.' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00],
        b'-' => [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00], b'+' => [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00],
        b'=' => [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00], b'!' => [0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00],
        b'(' => [0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00], b')' => [0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00],
        b'[' => [0x3C,0x30,0x30,0x30,0x30,0x30,0x3C,0x00], b']' => [0x3C,0x0C,0x0C,0x0C,0x0C,0x0C,0x3C,0x00],
        b'|' => [0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00], b'#' => [0x36,0x36,0x7F,0x36,0x7F,0x36,0x36,0x00],
        b'>' => [0x30,0x18,0x0C,0x06,0x0C,0x18,0x30,0x00], _ => [0; 8],
    }
}
fn draw_bytes(fb: &mut [u32], mut x: i32, y: i32, s: &[u8], col: u32, scale: i32) {
    let mut i = 0;
    while i < s.len() {
        let mut ch = s[i];
        if ch >= b'a' && ch <= b'z' { ch -= 32; }
        let g = glyph(ch);
        let mut r = 0;
        while r < 8 {
            let mut c = 0;
            while c < 8 { if (g[r] >> (7 - c)) & 1 != 0 { fill_rect(fb, x + (c as i32) * scale, y + (r as i32) * scale, scale, scale, col); } c += 1; }
            r += 1;
        }
        x += 8 * scale; i += 1;
    }
}
fn draw_u64(fb: &mut [u32], x: i32, y: i32, v: u64, col: u32, scale: i32) {
    let mut buf = [0u8; 20];
    let len = write_u64(&mut buf, v);
    draw_bytes(fb, x, y, &buf[..len], col, scale);
}
pub fn render(fb: &mut [u32], app: &UiState) {
    fill_rect(fb, 0, 0, WIN_W as i32, WIN_H as i32, 0x00090D16);
    fill_rect(fb, 0, 0, WIN_W as i32, 34, 0x000F1522);
    fill_rect(fb, 18, 12, 10, 10, if app.stats.online { 0x0010B981 } else { 0x00F59E0B });
    draw_bytes(fb, 36, 13, b"SWAPTED WINDOWS NODE | GLOBAL P2P LEDGER", 0x00F8FAFC, 1);
    fill_rect(fb, 32, 48, 576, 444, 0x00131A29); stroke_rect(fb, 32, 48, 576, 444, 0x00263248);
    draw_bytes(fb, 56, 66, b"DECENTRALIZED COMPUTE BARTER (WINDOWS PEER)", 0x00F8FAFC, 1);
    fill_rect(fb, 56, 94, 252, 118, 0x000D131F); stroke_rect(fb, 56, 94, 252, 118, 0x001E293B);
    draw_bytes(fb, 72, 110, b"BALANCE (SWAPT)", 0x0094A3B8, 1);
    draw_u64(fb, 72, 144, app.stats.credits, 0x0010B981, 3);
    fill_rect(fb, 332, 94, 252, 118, 0x000D131F); stroke_rect(fb, 332, 94, 252, 118, 0x001E293B);
    draw_bytes(fb, 348, 110, b"VERIFIED PROOFS", 0x0094A3B8, 1);
    draw_u64(fb, 348, 138, app.stats.tasks, 0x0038BDF8, 2);
    draw_bytes(fb, 348, 180, b"YOUR NODE ID: #", 0x00F8FAFC, 1);
    draw_u64(fb, 468, 180, app.stats.node_id, 0x00F8FAFC, 1);
    fill_rect(fb, 72, 232, 496, 48, if app.hover == 1 { 0x00059669 } else { 0x0010B981 });
    draw_bytes(fb, 185, 252, b"SOLVE LOCAL CRYPTO PROOF (+SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 72, 292, 496, 48, if app.hover == 2 { 0x004F46E5 } else { 0x006366F1 });
    draw_bytes(fb, 165, 312, b"DISPATCH REAL SEARCH TO PEER (-10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 56, 356, 528, 118, 0x00090D16); stroke_rect(fb, 56, 356, 528, 118, 0x001E293B);
    draw_bytes(fb, 70, 368, b"LIVE P2P TRANSACTION AUDIT LOG:", 0x0064748B, 1);
    draw_bytes(fb, 70, 392, &app.log0[..app.len0], 0x0010B981, 1);
    draw_bytes(fb, 70, 418, &app.log1[..app.len1], 0x0038BDF8, 1);
    draw_bytes(fb, 70, 444, &app.log2[..app.len2], 0x0094A3B8, 1);
}
