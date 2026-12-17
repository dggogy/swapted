mod nostr;
mod ui;
mod vault;
mod wasm_rt;

use ui::{render, AppState, WIN_H, WIN_W};
use vault::load_or_init_vault;

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use core::ffi::c_void;

    #[repr(C)]
    struct WndClassExA {
        cb_size: u32, style: u32,
        lpfn_wnd_proc: extern "system" fn(isize, u32, usize, isize) -> isize,
        cb_cls_extra: i32, cb_wnd_extra: i32, h_instance: isize,
        h_icon: isize, h_cursor: isize, hbr_background: isize,
        lpsz_menu_name: *const u8, lpsz_class_name: *const u8, h_icon_sm: isize,
    }
    #[repr(C)]
    struct Msg { hwnd: isize, message: u32, w_param: usize, l_param: isize, time: u32, pt_x: i32, pt_y: i32 }
    #[repr(C)]
    struct PaintStruct { hdc: isize, f_erase: i32, rc_paint: [i32; 4], f_restore: i32, f_inc_update: i32, rgb_reserved: [u8; 32] }
    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32, bi_width: i32, bi_height: i32, bi_planes: u16, bi_bit_count: u16,
        bi_compression: u32, bi_size_image: u32, bi_xpels: i32, bi_ypels: i32, bi_clr_used: u32, bi_clr_imp: u32,
    }
    #[repr(C)]
    struct BitmapInfo { bmi_header: BitmapInfoHeader, bmi_colors: [u32; 1] }

    #[link(name = "kernel32")]
    extern "system" { fn GetModuleHandleA(name: *const u8) -> isize; fn GetLastError() -> u32; }
    #[link(name = "user32")]
    extern "system" {
        fn RegisterClassExA(wc: *const WndClassExA) -> u16;
        fn CreateWindowExA(ex: u32, cls: *const u8, title: *const u8, style: u32, x: i32, y: i32, w: i32, h: i32, p: isize, m: isize, inst: isize, param: *mut c_void) -> isize;
        fn ShowWindow(hwnd: isize, cmd: i32) -> i32;
        fn UpdateWindow(hwnd: isize) -> i32;
        fn GetMessageA(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageA(msg: *const Msg) -> isize;
        fn DefWindowProcA(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize;
        fn PostQuitMessage(code: i32);
        fn InvalidateRect(hwnd: isize, rect: *const c_void, erase: i32) -> i32;
        fn BeginPaint(hwnd: isize, ps: *mut PaintStruct) -> isize;
        fn EndPaint(hwnd: isize, ps: *const PaintStruct) -> i32;
        fn LoadCursorA(inst: isize, name: usize) -> isize;
    }
    #[link(name = "gdi32")]
    extern "system" {
        fn StretchDIBits(hdc: isize, xd: i32, yd: i32, wd: i32, hd: i32, xs: i32, ys: i32, ws: i32, hs: i32, bits: *const c_void, info: *const BitmapInfo, usage: u32, rop: u32) -> i32;
    }

    static CLASS_NAME: &[u8] = b"SwaptedMainWin32\0";
    static TITLE_NAME: &[u8] = b"Swapted Compute Exchange v0.1\0";
    static mut STATE_PTR: *mut AppState = core::ptr::null_mut();
    static mut FB_PTR: *mut Vec<u32> = core::ptr::null_mut();

    extern "system" fn wnd_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
        unsafe {
            match msg {
                0x0001 | 0x0014 => 0,
                0x0002 => { PostQuitMessage(0); 0 }
                0x0200 => { if !STATE_PTR.is_null() { (*STATE_PTR).on_mouse_move((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32); InvalidateRect(hwnd, core::ptr::null(), 0); } 0 }
                0x0201 => { if !STATE_PTR.is_null() { (*STATE_PTR).on_click((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32); InvalidateRect(hwnd, core::ptr::null(), 0); } 0 }
                0x000F => {
                    let mut ps: PaintStruct = core::mem::zeroed();
                    let hdc = BeginPaint(hwnd, &mut ps);
                    if !STATE_PTR.is_null() && !FB_PTR.is_null() {
                        render(&mut *FB_PTR, &*STATE_PTR);
                        let bmi = BitmapInfo {
                            bmi_header: BitmapInfoHeader {
                                bi_size: 40, bi_width: WIN_W as i32, bi_height: -(WIN_H as i32), bi_planes: 1, bi_bit_count: 32,
                                bi_compression: 0, bi_size_image: 0, bi_xpels: 0, bi_ypels: 0, bi_clr_used: 0, bi_clr_imp: 0,
                            },
                            bmi_colors: [0],
                        };
                        StretchDIBits(hdc, 0, 0, WIN_W as i32, WIN_H as i32, 0, 0, WIN_W as i32, WIN_H as i32, (*FB_PTR).as_ptr() as *const c_void, &bmi, 0, 0x00CC0020);
                    }
                    EndPaint(hwnd, &ps);
                    0
                }
                _ => DefWindowProcA(hwnd, msg, wp, lp),
            }
        }
    }

    pub fn run(mut app: AppState) {
        unsafe {
            let mut fb = vec![0u32; WIN_W * WIN_H];
            STATE_PTR = &mut app;
            FB_PTR = &mut fb;
            let hinst = GetModuleHandleA(core::ptr::null());
            let wc = WndClassExA {
                cb_size: core::mem::size_of::<WndClassExA>() as u32, style: 3, lpfn_wnd_proc: wnd_proc,
                cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst, h_icon: 0,
                h_cursor: LoadCursorA(0, 32512), hbr_background: 6,
                lpsz_menu_name: core::ptr::null(), lpsz_class_name: CLASS_NAME.as_ptr(), h_icon_sm: 0,
            };
            let atom = RegisterClassExA(&wc);
            let hwnd = CreateWindowExA(0, CLASS_NAME.as_ptr(), TITLE_NAME.as_ptr(), 0x00CF0000, 120, 100, (WIN_W + 16) as i32, (WIN_H + 39) as i32, 0, 0, hinst, core::ptr::null_mut());
                        ShowWindow(hwnd, 5);
            UpdateWindow(hwnd);
            let mut msg: Msg = core::mem::zeroed();
            while GetMessageA(&mut msg, 0, 0, 0) > 0 { TranslateMessage(&msg); DispatchMessageA(&msg); }
        }
    }
}

#[cfg(target_os = "linux")]
mod platform {
    use super::*;
    use core::ffi::{c_char, c_int, c_long, c_uint, c_ulong, c_void};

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
            XSelectInput(dpy, win, (1 << 15) | (1 << 2) | (1 << 6));
            XMapWindow(dpy, win);
            let gc = XCreateGC(dpy, win, 0, core::ptr::null_mut());
            let mut fb = vec![0u32; WIN_W * WIN_H];
            let img = XCreateImage(dpy, XDefaultVisual(dpy, scr), XDefaultDepth(dpy, scr) as u32, 2, 0, fb.as_mut_ptr() as *mut c_char, WIN_W as u32, WIN_H as u32, 32, (WIN_W * 4) as i32);

            loop {
                let mut ev: XEvent = core::mem::zeroed();
                XNextEvent(dpy, &mut ev);
                match ev.type_ {
                    12 => { render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); }
                    6 => { let p = ev.pad.as_ptr() as *const c_int; app.on_mouse_move(*p.add(16), *p.add(17)); render(&mut fb, &app); XPutImage(dpy, win, gc, img, 0, 0, 0, 0, WIN_W as u32, WIN_H as u32); }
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
