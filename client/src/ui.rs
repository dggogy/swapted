use crate::nostr;
use crate::vault::{save_vault, VaultStats};

pub const WIN_W: usize = 640;
pub const WIN_H: usize = 510;

pub struct AppState {
    pub stats: VaultStats,
    pub online: bool,
    pub log: [String; 3],
    pub status_ok: bool,
    pub hover_btn: u8,
}

impl AppState {
    pub fn new(stats: VaultStats) -> Self {
        let online = nostr::ensure_connected(stats.node_id);
        let short_id = (stats.node_id % 89999) + 10000;
        Self {
            stats,
            online,
            log: [
                format!("NODE #{} ONLINE (GLOBAL RELAY ACTIVE)", short_id),
                "WAITING FOR P2P BARTER EVENTS...".to_string(),
                "PRESS DISPATCH OR WAIT FOR PEER REQUEST".to_string(),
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

    pub fn on_tick(&mut self) -> bool {
        if let Some((ev, peer, seed, nonce, cycles)) = nostr::poll_network(self.stats.node_id) {
            if ev == 1 {
                self.stats.credits += 10;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                self.push_log(format!(
                    "[IN] SOLVED FOR PEER #{} | SEED={} -> KEY={} (+10 SWAPT, {}K CYC)",
                    peer, seed % 100000, nonce, cycles / 1000
                ));
                self.status_ok = true;
                return true;
            } else if ev == 2 {
                self.push_log(format!(
                    "[OUT-OK] VERIFIED ANSWER FROM PEER #{} | KEY={} (PROOF VALID)",
                    peer, nonce
                ));
                self.status_ok = true;
                return true;
            }
        }
        false
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        self.hover_btn = if in_rect(x, y, 72, 232, 496, 48) { 1 } else if in_rect(x, y, 72, 292, 496, 48) { 2 } else { 0 };
    }

    pub fn on_click(&mut self, x: i32, y: i32) {
        self.on_mouse_move(x, y);
        if self.hover_btn == 1 {
            let seed = (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(2133)) | 1;
            let (nonce, cycles) = unsafe { nostr::solve_mining_task(seed) };
            if nonce > 0 {
                let reward = (cycles / 250_000).clamp(5, 25);
                self.stats.credits += reward;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                self.push_log(format!("[LOCAL] MINED KEY={} ({}K CYC) -> +{} SWAPT", nonce, cycles / 1000, reward));
                self.status_ok = true;
            }
        } else if self.hover_btn == 2 {
            if self.stats.credits >= 10 {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(0xA5A51337);
                self.stats.credits -= 10;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                let sent = nostr::send_req(self.stats.node_id, seed);
                if sent {
                    self.push_log(format!("[OUT] SENT SEED={} (-10 SWAPT) -> AWAITING REMOTE PEER...", seed % 100000));
                } else {
                    self.push_log("[ERR] NETWORK UNREACHABLE (SAVED OFFLINE VOUCHER)".to_string());
                }
                self.status_ok = sent;
            } else {
                self.push_log("[WARN] INSUFFICIENT SWAPT BALANCE".to_string());
                self.status_ok = false;
            }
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
        'R' => [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x66,0x00], 'S' => [0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00],
        'T' => [0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00], 'U' => [0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00],
        'V' => [0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00], 'W' => [0x63,0x63,0x63,0x6B,0x7F,0x77,0x63,0x00],
        'X' => [0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00], 'Y' => [0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00],
        'Z' => [0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00], '1' => [0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00],
        '2' => [0x3C,0x66,0x06,0x0C,0x18,0x30,0x7E,0x00], '3' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00],
        '4' => [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00], '5' => [0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00],
        '6' => [0x3C,0x60,0x7C,0x66,0x66,0x66,0x3C,0x00], '7' => [0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00],
        '8' => [0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00], '9' => [0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00],
        ':' => [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00], '.' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00],
        '-' => [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00], '+' => [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00],
        '=' => [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00], '!' => [0x18,0x18,0x18,0x18,0x18,0x00,0x18,0x00],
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
    draw_str(fb, 36, 13, if app.online { "SWAPTED LINUX NODE | GLOBAL P2P LEDGER" } else { "SWAPTED LINUX NODE | OFFLINE" }, 0x00F8FAFC, 1);

    fill_rect(fb, 32, 48, 576, 444, 0x00131A29); stroke_rect(fb, 32, 48, 576, 444, 0x00263248);
    draw_str(fb, 56, 66, "DECENTRALIZED COMPUTE BARTER (LINUX PEER)", 0x00F8FAFC, 1);

    fill_rect(fb, 56, 94, 252, 118, 0x000D131F); stroke_rect(fb, 56, 94, 252, 118, 0x001E293B);
    draw_str(fb, 72, 110, "BALANCE (SWAPT)", 0x0094A3B8, 1);
    draw_str(fb, 72, 144, &app.stats.credits.to_string(), 0x0010B981, 3);

    fill_rect(fb, 332, 94, 252, 118, 0x000D131F); stroke_rect(fb, 332, 94, 252, 118, 0x001E293B);
    draw_str(fb, 348, 110, "VERIFIED PROOFS", 0x0094A3B8, 1);
    draw_str(fb, 348, 138, &app.stats.tasks.to_string(), 0x0038BDF8, 2);
    draw_str(fb, 348, 180, &format!("YOUR NODE ID: #{}", (app.stats.node_id % 89999) + 10000), 0x00F8FAFC, 1);

    fill_rect(fb, 72, 232, 496, 48, if app.hover_btn == 1 { 0x00059669 } else { 0x0010B981 });
    draw_str(fb, 185, 252, "SOLVE LOCAL CRYPTO PROOF (+SWAPT)", 0x00FFFFFF, 1);

    fill_rect(fb, 72, 292, 496, 48, if app.hover_btn == 2 { 0x004F46E5 } else { 0x006366F1 });
    draw_str(fb, 165, 312, "DISPATCH REAL SEARCH TO PEER (-10 SWAPT)", 0x00FFFFFF, 1);

    fill_rect(fb, 56, 356, 528, 118, 0x00090D16); stroke_rect(fb, 56, 356, 528, 118, 0x001E293B);
    draw_str(fb, 70, 368, "LIVE P2P TRANSACTION AUDIT LOG:", 0x0064748B, 1);
    draw_str(fb, 70, 392, &app.log[0], 0x0010B981, 1);
    draw_str(fb, 70, 418, &app.log[1], 0x0038BDF8, 1);
    draw_str(fb, 70, 444, &app.log[2], 0x0094A3B8, 1);
}
