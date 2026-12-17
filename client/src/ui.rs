use crate::vault::{save_vault, VaultStats};
use crate::{nostr, wasm_rt};

pub const WIN_W: usize = 640;
pub const WIN_H: usize = 460;

pub struct AppState {
    pub stats: VaultStats,
    pub lang_ru: bool,
    pub status: String,
    pub status_ok: bool,
    pub hover_btn: u8,
}

impl AppState {
    pub fn new(stats: VaultStats) -> Self {
        let online = nostr::ensure_connected(stats.node_id);
        Self {
            stats,
            lang_ru: true,
            status: if online { "ONLINE: MQTT БРОКЕР ПОДКЛЮЧЁН (ГОТОВ К ОБМЕНУ)".to_string() } else { "OFFLINE: ЛОКАЛЬНЫЙ СЕЙФ SWAPTEDFS".to_string() },
            status_ok: true,
            hover_btn: 0,
        }
    }

    pub fn on_tick(&mut self) -> bool {
        if let Some((ev, peer, _seed, nonce, _cycles)) = nostr::poll_network(self.stats.node_id) {
            if ev == 1 {
                self.stats.credits += 10;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                self.status = format!("РЕШЕНА ЗАДАЧА #{}! KEY={} (+10 SWAPT)", peer % 100000, nonce);
                self.status_ok = true;
                return true;
            } else if ev == 2 {
                self.status = format!("ОТВЕТ ОТ УЗЛА #{}: KEY={} (ПРОВЕРЕНО!)", peer % 100000, nonce);
                self.status_ok = true;
                return true;
            }
        }
        false
    }

    pub fn on_mouse_move(&mut self, x: i32, y: i32) {
        self.hover_btn = if in_rect(x, y, 72, 244, 496, 52) {
            1
        } else if in_rect(x, y, 72, 310, 496, 52) {
            2
        } else if in_rect(x, y, 250, 412, 140, 32) {
            3
        } else {
            0
        };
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
                self.status = format!("ЛОКАЛЬНЫЙ ПОИСК: KEY={} | +{} SWAPT", nonce, reward);
                self.status_ok = true;
            }
        } else if self.hover_btn == 2 {
            if self.stats.credits >= 10 {
                let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u32).unwrap_or(0xA5A51337);
                self.stats.credits -= 10;
                self.stats.tasks += 1;
                save_vault(&self.stats);
                let sent = nostr::send_req(self.stats.node_id, seed);
                self.status = if sent {
                    format!("ЗАКАЗ #{} ОТПРАВЛЕН (-10 SWAPT): ЖДЁМ ОТВЕТ", seed % 100000)
                } else {
                    "СПИСАНО -10 SWAPT (ОФФЛАЙН-ЧЕК)".to_string()
                };
                self.status_ok = true;
            } else {
                self.status = "НЕДОСТАТОЧНО SWAPT".to_string();
                self.status_ok = false;
            }
        } else if self.hover_btn == 3 {
            self.lang_ru = !self.lang_ru;
        }
    }
}

fn in_rect(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
    px >= x && px < x + w && py >= y && py < y + h
}

fn fill_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    let x0 = x.max(0) as usize;
    let y0 = y.max(0) as usize;
    let x1 = (x + w).min(WIN_W as i32).max(0) as usize;
    let y1 = (y + h).min(WIN_H as i32).max(0) as usize;
    for yy in y0..y1 {
        let row = yy * WIN_W;
        for xx in x0..x1 {
            fb[row + xx] = col;
        }
    }
}

fn stroke_rect(fb: &mut [u32], x: i32, y: i32, w: i32, h: i32, col: u32) {
    fill_rect(fb, x, y, w, 1, col);
    fill_rect(fb, x, y + h - 1, w, 1, col);
    fill_rect(fb, x, y, 1, h, col);
    fill_rect(fb, x + w - 1, y, 1, h, col);
}

fn glyph(ch: char) -> [u8; 8] {
    match ch {
        'A' | 'А' => [0x18,0x3C,0x66,0x66,0x7E,0x66,0x66,0x00],
        'B' | 'В' => [0x7C,0x66,0x66,0x7C,0x66,0x66,0x7C,0x00],
        'C' | 'С' => [0x3C,0x66,0x60,0x60,0x60,0x66,0x3C,0x00],
        'D' => [0x78,0x6C,0x66,0x66,0x66,0x6C,0x78,0x00],
        'E' | 'Е' | 'Ё' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x7E,0x00],
        'F' => [0x7E,0x60,0x60,0x7C,0x60,0x60,0x60,0x00],
        'G' => [0x3C,0x66,0x60,0x6E,0x66,0x66,0x3E,0x00],
        'H' | 'Н' => [0x66,0x66,0x66,0x7E,0x66,0x66,0x66,0x00],
        'I' => [0x3C,0x18,0x18,0x18,0x18,0x18,0x3C,0x00],
        'J' => [0x1E,0x0C,0x0C,0x0C,0x0C,0x6C,0x38,0x00],
        'K' | 'К' => [0x66,0x6C,0x78,0x70,0x78,0x6C,0x66,0x00],
        'L' => [0x60,0x60,0x60,0x60,0x60,0x60,0x7E,0x00],
        'M' | 'М' => [0x63,0x77,0x7F,0x6B,0x63,0x63,0x63,0x00],
        'N' => [0x66,0x76,0x7E,0x7E,0x6E,0x66,0x66,0x00],
        'O' | 'О' | '0' => [0x3C,0x66,0x66,0x66,0x66,0x66,0x3C,0x00],
        'P' | 'Р' => [0x7C,0x66,0x66,0x7C,0x60,0x60,0x60,0x00],
        'R' => [0x7C,0x66,0x66,0x7C,0x6C,0x66,0x66,0x00],
        'S' => [0x3C,0x66,0x60,0x3C,0x06,0x66,0x3C,0x00],
        'T' | 'Т' => [0x7E,0x18,0x18,0x18,0x18,0x18,0x18,0x00],
        'U' => [0x66,0x66,0x66,0x66,0x66,0x66,0x3C,0x00],
        'V' => [0x66,0x66,0x66,0x66,0x66,0x3C,0x18,0x00],
        'W' => [0x63,0x63,0x63,0x6B,0x7F,0x77,0x63,0x00],
        'X' | 'Х' => [0x66,0x66,0x3C,0x18,0x3C,0x66,0x66,0x00],
        'Y' | 'У' => [0x66,0x66,0x66,0x3C,0x18,0x18,0x18,0x00],
        'Z' => [0x7E,0x06,0x0C,0x18,0x30,0x60,0x7E,0x00],
        'Б' => [0x7E,0x60,0x60,0x7C,0x66,0x66,0x7C,0x00],
        'Г' => [0x7E,0x60,0x60,0x60,0x60,0x60,0x60,0x00],
        'Д' => [0x1E,0x36,0x36,0x36,0x36,0x7F,0x63,0x00],
        'Ж' => [0x6B,0x6B,0x3E,0x1C,0x3E,0x6B,0x6B,0x00],
        'З' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00],
        'И' | 'Й' => [0x66,0x66,0x6E,0x7E,0x76,0x66,0x66,0x00],
        'Л' => [0x1E,0x36,0x36,0x36,0x36,0x36,0x66,0x00],
        'П' => [0x7E,0x66,0x66,0x66,0x66,0x66,0x66,0x00],
        'Ф' => [0x18,0x7E,0xDB,0xDB,0xDB,0x7E,0x18,0x00],
        'Ц' => [0x66,0x66,0x66,0x66,0x66,0x7F,0x03,0x00],
        'Ч' => [0x66,0x66,0x66,0x3E,0x06,0x06,0x06,0x00],
        'Ш' | 'Щ' => [0x6B,0x6B,0x6B,0x6B,0x6B,0x7F,0x03,0x00],
        'Ь' | 'Ъ' => [0x60,0x60,0x60,0x7C,0x66,0x66,0x7C,0x00],
        'Ы' => [0x63,0x63,0x63,0x7B,0x6B,0x6B,0x7B,0x00],
        'Э' => [0x3C,0x66,0x06,0x1E,0x06,0x66,0x3C,0x00],
        'Ю' => [0x6C,0x76,0x76,0x7E,0x76,0x76,0x6C,0x00],
        'Я' => [0x3E,0x66,0x66,0x3E,0x1E,0x36,0x66,0x00],
        '1' => [0x18,0x38,0x18,0x18,0x18,0x18,0x7E,0x00],
        '2' => [0x3C,0x66,0x06,0x0C,0x18,0x30,0x7E,0x00],
        '3' => [0x3C,0x66,0x06,0x1C,0x06,0x66,0x3C,0x00],
        '4' => [0x0C,0x1C,0x3C,0x6C,0x7E,0x0C,0x0C,0x00],
        '5' => [0x7E,0x60,0x7C,0x06,0x06,0x66,0x3C,0x00],
        '6' => [0x3C,0x60,0x7C,0x66,0x66,0x66,0x3C,0x00],
        '7' => [0x7E,0x06,0x0C,0x18,0x30,0x30,0x30,0x00],
        '8' => [0x3C,0x66,0x66,0x3C,0x66,0x66,0x3C,0x00],
        '9' => [0x3C,0x66,0x66,0x3E,0x06,0x66,0x3C,0x00],
        ':' => [0x00,0x18,0x18,0x00,0x18,0x18,0x00,0x00],
        '.' => [0x00,0x00,0x00,0x00,0x00,0x18,0x18,0x00],
        '-' => [0x00,0x00,0x00,0x7E,0x00,0x00,0x00,0x00],
        '+' => [0x00,0x18,0x18,0x7E,0x18,0x18,0x00,0x00],
        '=' => [0x00,0x00,0x7E,0x00,0x7E,0x00,0x00,0x00],
        '(' => [0x0C,0x18,0x30,0x30,0x30,0x18,0x0C,0x00],
        ')' => [0x30,0x18,0x0C,0x0C,0x0C,0x18,0x30,0x00],
        '|' => [0x18,0x18,0x18,0x18,0x18,0x18,0x18,0x00],
        '#' => [0x36,0x36,0x7F,0x36,0x7F,0x36,0x36,0x00],
        ' ' => [0; 8],
        _ => [0x3C,0x66,0x06,0x0C,0x18,0x00,0x18,0x00],
    }
}

fn draw_str(fb: &mut [u32], mut x: i32, y: i32, s: &str, col: u32, scale: i32) {
    for ch in s.to_uppercase().chars() {
        let g = glyph(ch);
        for r in 0..8 {
            for c in 0..8 {
                if (g[r] >> (7 - c)) & 1 != 0 {
                    fill_rect(fb, x + (c as i32) * scale, y + (r as i32) * scale, scale, scale, col);
                }
            }
        }
        x += 9 * scale;
    }
}

pub fn render(fb: &mut [u32], app: &AppState) {
    fill_rect(fb, 0, 0, WIN_W as i32, WIN_H as i32, 0x00090D16);
    fill_rect(fb, 0, 0, WIN_W as i32, 34, 0x000F1522);
    fill_rect(fb, 18, 12, 10, 10, 0x0010B981);
    draw_str(fb, 36, 13, "SWAPTED PORTABLE v0.1 | NOSTR + SWAPTEDFS", 0x00F8FAFC, 1);

    fill_rect(fb, 40, 52, 560, 346, 0x00131A29);
    stroke_rect(fb, 40, 52, 560, 346, 0x00263248);

    draw_str(fb, 72, 74, if app.lang_ru { "SWAPTED: ОБМЕН ВЫЧИСЛИТЕЛЬНОЙ МОЩНОСТЬЮ" } else { "SWAPTED: P2P COMPUTE EXCHANGE" }, 0x00F8FAFC, 1);
    draw_str(fb, 72, 92, if app.lang_ru { "ЕДИНЫЙ СЕЙФ VAULT.IMG + РЕАЛЬНЫЙ ЗАМЕР RDTSC" } else { "SHARED VAULT.IMG + HARDWARE RDTSC PROOF" }, 0x0064748B, 1);

    fill_rect(fb, 72, 118, 238, 106, 0x000D131F);
    stroke_rect(fb, 72, 118, 238, 106, 0x001E293B);
    draw_str(fb, 88, 134, if app.lang_ru { "БАЛАНС (SWAPT)" } else { "BALANCE (SWAPT)" }, 0x0094A3B8, 1);
    draw_str(fb, 88, 164, &app.stats.credits.to_string(), 0x0010B981, 3);

    fill_rect(fb, 330, 118, 238, 106, 0x000D131F);
    stroke_rect(fb, 330, 118, 238, 106, 0x001E293B);
    draw_str(fb, 346, 134, if app.lang_ru { "ВЫПОЛНЕНО ЗАДАЧ" } else { "WASM JOBS DONE" }, 0x0094A3B8, 1);
    draw_str(fb, 346, 158, &app.stats.tasks.to_string(), 0x0038BDF8, 2);
    draw_str(fb, 346, 192, &format!("ID #{}", app.stats.node_id % 100_000_000), 0x0094A3B8, 1);

    let b1_col = if app.hover_btn == 1 { 0x00059669 } else { 0x0010B981 };
    fill_rect(fb, 72, 244, 496, 52, b1_col);
    draw_str(fb, 180, 266, if app.lang_ru { "ВЫПОЛНИТЬ ЗАДАЧУ (WASM)" } else { "RUN COMPUTE JOB (WASM)" }, 0x00FFFFFF, 1);

    let b2_col = if app.hover_btn == 2 { 0x004F46E5 } else { 0x006366F1 };
    fill_rect(fb, 72, 310, 496, 52, b2_col);
    draw_str(fb, 175, 332, if app.lang_ru { "ЗАКАЗАТЬ РАСЧЁТ (-10 SWAPT)" } else { "DISPATCH JOB (-10 SWAPT)" }, 0x00FFFFFF, 1);

    let st_col = if app.status_ok { 0x0038BDF8 } else { 0x00F43F5E };
    draw_str(fb, 72, 376, &app.status, st_col, 1);

    let b3_col = if app.hover_btn == 3 { 0x00334155 } else { 0x001E293B };
    fill_rect(fb, 250, 412, 140, 32, b3_col);
    draw_str(fb, 282, 424, if app.lang_ru { "ЯЗЫК: RU" } else { "LANG: EN" }, 0x00E2E8F0, 1);
}
