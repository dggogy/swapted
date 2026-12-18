mod nostr;
mod ui;
mod vault;
mod wasm_rt;

use ui::AppState;
use vault::load_or_init_vault;

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use std::io::{self, Write};

    pub fn run(mut app: AppState) {
        loop {
            print!("\x1B[2J\x1B[H");
            println!("============================================================");
            println!("  SWAPTED PORTABLE v0.1 | NOSTR + SWAPTEDFS + RDTSC PROOF   ");
            println!("============================================================");
            println!("  NODE ID : #{}", app.stats.node_id % 100_000_000);
            println!("  BALANCE : {} SWAPT  (1 SWAPT = 250,000 CPU cycles)", app.stats.credits);
            println!("  JOBS    : {} completed", app.stats.tasks);
            println!("------------------------------------------------------------");
            println!("  [1] ВЫПОЛНИТЬ ЗАДАЧУ (WASM + RDTSC)  -> Заработать SWAPT");
            println!("  [2] ЗАКАЗАТЬ РАСЧЁТ (-10 SWAPT)      -> Отправить в Nostr");
            println!("  [Q] ВЫХОД");
            println!("------------------------------------------------------------");
            println!("  STATUS: {}", app.status);
            println!("============================================================");
            print!("  Выберите действие [1 / 2 / Q] и нажмите Enter: ");
            let _ = io::stdout().flush();

            let mut input = String::new();
            if io::stdin().read_line(&mut input).is_err() {
                break;
            }
            match input.trim() {
                "1" => app.on_click(120, 260),
                "2" => app.on_click(120, 330),
                "q" | "Q" | "й" | "Й" => break,
                _ => {}
            }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};
    use ui::{render, WIN_H, WIN_W};

    #[repr(C)]
    union XEvent { type_: c_int, pad: [c_long; 24] }

    extern "C" {
        fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    pub fn run(mut app: AppState) {
        unsafe {
            let lib = dlopen(b"libX11.so.6\0".as_ptr() as *const c_char, 1);
            if lib.is_null() { return; }
            macro_rules! sym {
                ($name:expr, $t:ty) => { core::mem::transmute::<*mut c_void, $t>(dlsym(lib, concat!($name, "\0").as_ptr() as *const c_char)) };
            }
            let XOpenDisplay = sym!("XOpenDisplay", extern "C" fn(*const c_char) -> *mut c_void);
            let XDefaultScreen = sym!("XDefaultScreen", extern "C" fn(*mut c_void) -> c_int);
            let XRootWindow = sym!("XRootWindow", extern "C" fn(*mut c_void, c_int) -> c_ulong);
            let XCreateSimpleWindow = sym!("XCreateSimpleWindow", extern "C" fn(*mut c_void, c_ulong, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong) -> c_ulong);
            let XStoreName = sym!("XStoreName", extern "C" fn(*mut c_void, c_ulong, *const c_char) -> c_int);
            let XSelectInput = sym!("XSelectInput", extern "C" fn(*mut c_void, c_ulong, c_long) -> c_int);
            let XMapWindow = sym!("XMapWindow", extern "C" fn(*mut c_void, c_ulong) -> c_int);
            let XCreateGC = sym!("XCreateGC", extern "C" fn(*mut c_void, c_ulong, c_ulong, *mut c_void) -> *mut c_void);
            let XDefaultVisual = sym!("XDefaultVisual", extern "C" fn(*mut c_void, c_int) -> *mut c_void);
            let XDefaultDepth = sym!("XDefaultDepth", extern "C" fn(*mut c_void, c_int) -> c_int);
            let XCreateImage = sym!("XCreateImage", extern "C" fn(*mut c_void, *mut c_void, c_uint, c_int, c_int, *mut c_char, c_uint, c_uint, c_int, c_int) -> *mut c_void);
            let XPutImage = sym!("XPutImage", extern "C" fn(*mut c_void, c_ulong, *mut c_void, *mut c_void, c_int, c_int, c_int, c_int, c_uint, c_uint) -> c_int);
            let XNextEvent = sym!("XNextEvent", extern "C" fn(*mut c_void, *mut XEvent) -> c_int);
            let XInternAtom = sym!("XInternAtom", extern "C" fn(*mut c_void, *const c_char, c_int) -> c_ulong);
            let XSetWMProtocols = sym!("XSetWMProtocols", extern "C" fn(*mut c_void, c_ulong, *mut c_ulong, c_int) -> c_int);

            let dpy = XOpenDisplay(core::ptr::null());
            if dpy.is_null() { return; }
            let scr = XDefaultScreen(dpy);
            let root = XRootWindow(dpy, scr);
            let win = XCreateSimpleWindow(dpy, root, 200, 140, WIN_W as u32, WIN_H as u32, 0, 0, 0x090D16);
            XStoreName(dpy, win, b"Swapted Compute Exchange v0.1\0".as_ptr() as *const c_char);
            let mut wm_del = XInternAtom(dpy, b"WM_DELETE_WINDOW\0".as_ptr() as *const c_char, 0);
            XSetWMProtocols(dpy, win, &mut wm_del, 1);
            XSelectInput(dpy, win, (1 << 15) | (1 << 2) | (1 << 6) | (1 << 0));
            let XLookupString = sym!("XLookupString", extern "C" fn(*mut XEvent, *mut c_char, c_int, *mut usize, *mut c_void) -> c_int);
            XMapWindow(dpy, win);
            let gc = XCreateGC(dpy, win, 0, core::ptr::null_mut());
            let mut fb = vec![0u32; WIN_W * WIN_H];
            let img = XCreateImage(dpy, XDefaultVisual(dpy, scr), XDefaultDepth(dpy, scr) as u32, 2, 0, fb.as_mut_ptr() as *mut c_char, WIN_W as u32, WIN_H as u32, 32, (WIN_W * 4) as i32);

            let XPending = sym!("XPending", extern "C" fn(*mut c_void) -> c_int);
            loop {
                while XPending(dpy) == 0 {
                    if app.on_tick() {
                        render(&mut fb, &app);
                        XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                }
                let mut ev: XEvent = core::mem::zeroed();
                XNextEvent(dpy, &mut ev);
                match ev.type_ {
                    12 => { render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); }
                    6 => { let p = ev.pad.as_ptr() as *const c_int; app.on_mouse_move(*p.add(16), *p.add(17)); render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); }
                    2 => { let mut b = [0i8; 8]; let mut ks = 0usize; let n = XLookupString(&mut ev, b.as_mut_ptr(), 8, &mut ks, core::ptr::null_mut()); if n > 0 { app.on_key(b[0] as u8 as char); render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); } }
                    4 => { let p = ev.pad.as_ptr() as *const c_int; app.on_click(*p.add(16), *p.add(17)); render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); }
                    33 => break,
                    _ => {}
                }
            }
        }
    }
}

fn main() {
    let stats = load_or_init_vault();
    let app = AppState::new(stats);
    platform::run(app);
}
