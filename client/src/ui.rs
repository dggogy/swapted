use crate::nostr;
use crate::vault::{record_verified_proof, VaultStats};
use std::time::{Duration, Instant};

pub const WIN_W: usize = 640;
pub const WIN_H: usize = 560;

pub struct AppState {
    pub stats: VaultStats,
    pub online: bool,
    pub auto_pilot: bool,
    pub last_auto: Instant,
    pub prompt: String,
    pub log: [String; 3],
    pub status_ok: bool,
    pub hover_btn: u8,
}

impl AppState {
    pub fn new(stats: VaultStats) -> Self {
        let online = nostr::ensure_connected(stats.node_id);
        let short_id = (stats.node_id % 89999) + 10000;
        let first_line = if stats.tampered {
            "[SECURITY] VAULT SEAL MISMATCH -> BALANCE RESET TO 0".to_string()
        } else {
            format!("NODE #{} ONLINE (ACK-VERIFIED LEDGER + SEAL V2)", short_id)
        };
        Self {
            stats,
            online,
            auto_pilot: false,
            last_auto: Instant::now(),
            prompt: "WHAT IS RUST NOSTD IN 5 WORDS?".to_string(),
            log: [
                first_line,
                "CLICK AUTO-PILOT FOR AUTONOMOUS P2P BARTER".to_string(),
                "CREDITS LOCKED BY CRYPTOGRAPHIC ACK + HASH CHAIN".to_string(),
            ],
            status_ok: true,
            hover_btn: 0,
        }
    }

    pub fn push_log(&mut self, entry: String) {
        self.log[2] = self.log[1].clone();
        self.log[1] = self.log[0].clone();
        self.log[0] = entry;
    }

    pub fn on_key(&mut self, ch: char) {
        if ch == '\x08' || ch == '\x7f' {
            self.prompt.pop();
        } else if ch == '\r' || ch == '\n' {
            self.dispatch_ai();
        } else if (ch.is_ascii_graphic() || ch == ' ') && self.prompt.len() < 48 {
            self.prompt.push(ch.to_ascii_uppercase());
        }
    }

    pub fn dispatch_pow(&mut self) {
        if self.stats.credits >= 10 {
            let seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(0xA5A51337)) | 1;
            record_verified_proof(&mut self.stats, -10, seed, 0);
            if nostr::send_req(self.stats.node_id, seed) {
                self.push_log(format!("[POW-OUT] SENT SEED={} (-10 SWAPT, AWAITING ACK)", seed % 100000));
            }
        } else {
            self.push_log("[WARN] INSUFFICIENT SWAPT BALANCE".to_string());
            self.status_ok = false;
        }
    }

    pub fn dispatch_ai(&mut self) {
        if self.prompt.trim().is_empty() { return; }
        if self.stats.credits >= 10 {
            let req_id = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(777)) | 1;
            record_verified_proof(&mut self.stats, -10, req_id, 0);
            let sent = nostr::send_ai_req(self.stats.node_id, req_id, &self.prompt);
            self.push_log(if sent { format!("[AI-OUT] {} (-10 SWAPT)", self.prompt) } else { "[ERR] RELAYS UNREACHABLE".to_string() });
            self.status_ok = sent;
        } else {
            self.push_log("[WARN] NEED 10 SWAPT (MINE PROOF OR WAIT PEER)".to_string());
            self.status_ok = false;
        }
    }

    pub fn on_tick(&mut self) -> bool {
        let mut dirty = false;
        if self.auto_pilot && self.last_auto.elapsed() >= Duration::from_secs(9) {
            self.last_auto = Instant::now();
            if self.stats.credits >= 10 {
                self.dispatch_pow();
                dirty = true;
            }
        }
        if let Some((ev, peer, seed, nonce, cycles, text)) = nostr::poll_network(self.stats.node_id) {
            if ev == 1 {
                record_verified_proof(&mut self.stats, 10, seed, nonce);
                self.push_log(format!("[ACK-EARN +10] FOR #{} KEY={} ({}K CYC)", peer, nonce, cycles / 1000));
            } else if ev == 2 {
                self.push_log(format!("[OUT-ACK] VERIFIED BY #{} KEY={}", peer, nonce));
            } else if ev == 3 {
                record_verified_proof(&mut self.stats, 10, seed, nonce);
                self.push_log(format!("[AI-ACK +10] #{}: {}", peer, text));
            } else if ev == 4 {
                self.push_log(format!("[AI-ANS #{}] {}", peer, text));
            }
            self.status_ok = true;
            dirty = true;
        }
        dirty
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        self.hover_btn = if in_rect(x, y, 56, 218, 252, 42) { 1 }
            else if in_rect(x, y, 332, 218, 252, 42) { 2 }
            else if in_rect(x, y, 56, 326, 336, 42) { 3 }
            else if in_rect(x, y, 404, 326, 180, 42) { 4 }
            else { 0 };
    }

    pub fn on_click(&mut self, x: i32, y: i32) {
        self.on_mouse_move(x, y);
        if self.hover_btn == 1 {
            let seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(2133)) | 1;
            let (nonce, cycles) = unsafe { nostr::solve_mining_task(seed) };
            if nonce > 0 && nostr::check_nonce(seed, nonce) {
                record_verified_proof(&mut self.stats, 10, seed, nonce);
                self.push_log(format!("[POW-SEALED] KEY={} (+10 SWAPT, {}K CYC)", nonce, cycles / 1000));
                self.status_ok = true;
            }
        } else if self.hover_btn == 2 {
            self.dispatch_pow();
        } else if self.hover_btn == 3 {
            self.dispatch_ai();
        } else if self.hover_btn == 4 {
            self.auto_pilot = !self.auto_pilot;
            self.last_auto = Instant::now();
            self.push_log(if self.auto_pilot { "[AUTO] AUTONOMOUS BARTER ENABLED (9S CYCLE)".to_string() } else { "[AUTO] AUTONOMOUS BARTER PAUSED".to_string() });
        }
    }
}

fn in_rect(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
fn fill_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    let (x0, y0, x1, y1) = (x.max(0) as usize, y.max(0) as usize, (x + w).min(WIN_W as i32).max(0) as usize, (y + h).min(WIN_H as i32).max(0) as usize);
    for yy in y0..y1 { let row = yy * WIN_W; for xx in x0..x1 { fb[row + xx] = col; } }
}
fn stroke_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    fill_rect(fb, x, y, w, 1, col); fill_rect(fb, x, y + h - 1, w, 1, col); fill_rect(fb, x, y, 1, h, col); fill_rect(fb, x + w - 1, y, 1, h, col);
}
fn glyph(ch: char) -> [u8; 8] {
    match ch {
        'A' => [0x18,0x3C,0x66,0x66,0x7E,0x66,0x66,0x00], 'B' => [0x7C,0x66,0x66,0x7C,0x66,0x66,0x7C,0x00],
        'C' => [0x3C,0x66,0x60,0x60,0x60,0x66,0x3C,0x00], 'D' => [0x78,0x6C,0x66,0x66,0x66,0x6C,0x78,0x00],
        'E' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x7E,0x00], 'F' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x60,0x00],
        'G' => [0x3C,0x66,0x60,0x6E,0x66,0x66,0x3E,0x00], 'H' => [0x66,0x66,0x66,0x7E,0x66,0x66,0x66,0x00],
        'I' => [0x3C,0x18,0x18,0x18,0x18,0x18,0x3C,0x00], 'J' => [0x1E,0x0C,0x0C,0x0C,0x0C,0x6C,0x38,0x00],
        'K' => [0x66,0x6C,0x78,0x70,0x78,0x6C,0x66,0x00], 'L' => [0x60,0x60,0x60,0x60,0x60,0x60,0x7E,0x00],
        'M' => [0x63,0x77,0x7F,0x6B,0x63,0x63,0x63,0x00], 'N' => [0x66,0x76,0x7E,0x7E,0x6E,0x66,0x66,0x00],
        'O' | '0' => [0x3C,0x66,0x66,0x66,0x66,0x66,0x3C,0x00], 'P' => [0x7C,0x66,0x66,0x7C,0x60,0x60,0x60,0x00],
        'Q' => [0x3C,0x66,0x66,0x66,0x6E,0x3C,0x06,0x00], 'R' => [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x66,0x00],
        'S' => [0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00], 'T' => [0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00],
        'U' => [0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00], 'V' => [0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00],
        'W' => [0x63,0x63,0x63,0x6B,0x7F,0x77,0x63,0x00], 'X' => [0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00],
        'Y' => [0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00], 'Z' => [0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00],
        '1' => [0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00], '2' => [0x3C,0x66,0x06,0x0C,0x18,0x30,0x7E,0x00],
        '3' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00], '4' => [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00],
        '5' => [0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00], '6' => [0x3C,0x60,0x7C,0x66,0x66,0x66,0x3C,0x00],
        '7' => [0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00], '8' => [0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00],
        '9' => [0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00], ':' => [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00],
        '.' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00], '-' => [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00],
        '+' => [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00], '=' => [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00],
        '!' => [0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00], '?' => [0x3C,0x66,0x06,0x0C,0x18,0x00,0x18,0x00],
        '(' => [0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00], ')' => [0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00],
        '[' => [0x3C,0x30,0x30,0x30,0x30,0x30,0x3C,0x00], ']' => [0x3C,0x0C,0x0C,0x0C,0x0C,0x0C,0x3C,0x00],
        '|' => [0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00], '#' => [0x36,0x36,0x7F,0x36,0x7F,0x36,0x36,0x00],
        '>' => [0x30,0x18,0x0C,0x06,0x0C,0x18,0x30,0x00], ',' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x30],
        _ => [0; 8],
    }
}
fn draw_str(fb: &mut [u32], mut x: i32, y: i32, s: &str, col: u32, scale: i32) {
    for ch in s.to_uppercase().chars() {
        let g = glyph(ch);
        for r in 0..8 { for c in 0..8 { if (g[r] >> (7 - c)) & 1 != 0 { fill_rect(fb, x + (c as i32) * scale, y + (r as i32) * scale, scale, scale, col); } } }
        x += 8 * scale;
    }
}
pub fn render(fb: &mut [u32], app: &AppState) {
    fill_rect(fb, 0, 0, WIN_W as i32, WIN_H as i32, 0x00090D16);
    fill_rect(fb, 0, 0, WIN_W as i32, 34, 0x000F1522);
    fill_rect(fb, 18, 12, 10, 10, if app.online { 0x0010B981 } else { 0x00F59E0B });
    draw_str(fb, 36, 13, "SWAPTED LINUX NODE | ACK-VERIFIED P2P LEDGER", 0x00F8FAFC, 1);
    fill_rect(fb, 32, 48, 576, 496, 0x00131A29); stroke_rect(fb, 32, 48, 576, 496, 0x00263248);
    draw_str(fb, 56, 64, "TAMPER-PROOF COMPUTE & AI BARTER (LINUX)", 0x00F8FAFC, 1);
    fill_rect(fb, 56, 88, 252, 112, 0x000D131F); stroke_rect(fb, 56, 88, 252, 112, 0x001E293B);
    draw_str(fb, 72, 102, "SEALED BALANCE (SWAPT)", 0x0094A3B8, 1);
    draw_str(fb, 72, 136, &app.stats.credits.to_string(), 0x0010B981, 3);
    fill_rect(fb, 332, 88, 252, 112, 0x000D131F); stroke_rect(fb, 332, 88, 252, 112, 0x001E293B);
    draw_str(fb, 348, 102, "VERIFIED PROOFS", 0x0094A3B8, 1);
    draw_str(fb, 348, 130, &app.stats.tasks.to_string(), 0x0038BDF8, 2);
    draw_str(fb, 348, 172, &format!("YOUR NODE ID: #{}", (app.stats.node_id % 89999) + 10000), 0x00F8FAFC, 1);
    fill_rect(fb, 56, 218, 252, 42, if app.hover_btn == 1 { 0x00059669 } else { 0x0010B981 });
    draw_str(fb, 84, 235, "MINE PROOF (+10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 332, 218, 252, 42, if app.hover_btn == 2 { 0x000284C7 } else { 0x000EA5E9 });
    draw_str(fb, 362, 235, "SEND POW (-10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 56, 274, 528, 38, 0x00090D16); stroke_rect(fb, 56, 274, 528, 38, 0x006366F1);
    draw_str(fb, 68, 289, &format!("PROMPT: {}_", app.prompt), 0x00F8FAFC, 1);
    fill_rect(fb, 56, 326, 336, 42, if app.hover_btn == 3 { 0x004F46E5 } else { 0x006366F1 });
    draw_str(fb, 104, 343, "ASK REMOTE AI (-10 SWAPT)", 0x00FFFFFF, 1);
    fill_rect(fb, 404, 326, 180, 42, if app.auto_pilot { 0x00D97706 } else { 0x00334155 });
    draw_str(fb, 424, 343, if app.auto_pilot { "AUTO-PILOT: ON" } else { "AUTO-PILOT: OFF" }, 0x00FFFFFF, 1);
    fill_rect(fb, 56, 384, 528, 140, 0x00090D16); stroke_rect(fb, 56, 384, 528, 140, 0x001E293B);
    draw_str(fb, 70, 396, "LIVE CRYPTO-VERIFIED AUDIT LOG:", 0x0064748B, 1);
    draw_str(fb, 70, 422, &app.log[0], 0x0010B981, 1);
    draw_str(fb, 70, 454, &app.log[1], 0x0038BDF8, 1);
    draw_str(fb, 70, 486, &app.log[2], 0x0094A3B8, 1);
}
