#![no_std]
#![no_main]

mod mqtt_work;
mod ui_win;
mod vault_win;

use core::ffi::c_void;
use ui_win::{render, UiState, WIN_H, WIN_W};
use vault_win::load_vault;

#[no_mangle] pub extern "C" fn rust_eh_personality() {}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

#[repr(C)]
struct WndClassA {
    style: u32, lpfn_wnd_proc: extern "system" fn(isize, u32, usize, isize) -> isize,
    cb_cls_extra: i32, cb_wnd_extra: i32, h_instance: isize, h_icon: isize,
    h_cursor: isize, hbr_background: isize, lpsz_menu_name: *const u8, lpsz_class_name: *const u8,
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
extern "system" {
    fn GetModuleHandleA(name: *const u8) -> isize;
    fn VirtualAlloc(addr: usize, size: usize, atype: u32, prot: u32) -> *mut u32;
    fn ExitProcess(code: u32) -> !;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterClassA(wc: *const WndClassA) -> u16;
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
    fn SetTimer(hwnd: isize, id: usize, elapse: u32, proc: usize) -> usize;
}
#[link(name = "gdi32")]
extern "system" {
    fn StretchDIBits(hdc: isize, xd: i32, yd: i32, wd: i32, hd: i32, xs: i32, ys: i32, ws: i32, hs: i32, bits: *const c_void, info: *const BitmapInfo, usage: u32, rop: u32) -> i32;
}

static CLASS_NAME: &[u8] = b"SwaptedNoStdWnd\0";
static TITLE_NAME: &[u8] = b"Swapted Compute Exchange v0.1\0";
static mut UI_PTR: *mut UiState = core::ptr::null_mut();
static mut FB_PTR: *mut u32 = core::ptr::null_mut();

extern "system" fn wnd_proc(hwnd: isize, msg: u32, wp: usize, lp: isize) -> isize {
    unsafe {
        match msg {
            0x0001 | 0x0014 => 0,
            0x0002 => { PostQuitMessage(0); 0 }
            0x0113 => { if !UI_PTR.is_null() && (*UI_PTR).on_timer() { InvalidateRect(hwnd, core::ptr::null(), 0); } 0 }
            0x0200 => {
                if !UI_PTR.is_null() {
                    (*UI_PTR).on_move((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
                    InvalidateRect(hwnd, core::ptr::null(), 0);
                }
                0
            }
            0x0102 => { if !UI_PTR.is_null() { (*UI_PTR).on_char(wp as u8); InvalidateRect(hwnd, core::ptr::null(), 0); } 0 }
        0x0201 => {
                if !UI_PTR.is_null() {
                    (*UI_PTR).on_click((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
                    InvalidateRect(hwnd, core::ptr::null(), 0);
                }
                0
            }
            0x000F => {
                let mut ps: PaintStruct = core::mem::zeroed();
                let hdc = BeginPaint(hwnd, &mut ps);
                if !UI_PTR.is_null() && !FB_PTR.is_null() {
                    let fb_slice = core::slice::from_raw_parts_mut(FB_PTR, WIN_W * WIN_H);
                    render(fb_slice, &*UI_PTR);
                    let bmi = BitmapInfo {
                        bmi_header: BitmapInfoHeader {
                            bi_size: 40, bi_width: WIN_W as i32, bi_height: -(WIN_H as i32), bi_planes: 1, bi_bit_count: 32,
                            bi_compression: 0, bi_size_image: 0, bi_xpels: 0, bi_ypels: 0, bi_clr_used: 0, bi_clr_imp: 0,
                        },
                        bmi_colors: [0],
                    };
                    StretchDIBits(hdc, 0, 0, WIN_W as i32, WIN_H as i32, 0, 0, WIN_W as i32, WIN_H as i32, FB_PTR as *const c_void, &bmi, 0, 0x00CC0020);
                }
                EndPaint(hwnd, &ps);
                0
            }
            _ => DefWindowProcA(hwnd, msg, wp, lp),
        }
    }
}

#[no_mangle]
pub extern "system" fn mainCRTStartup() -> ! {
    unsafe {
        let fb = VirtualAlloc(0, WIN_W * WIN_H * 4, 0x3000, 0x04);
        let mut ui = UiState::new(load_vault());
        vault_win::connect_mqtt(&mut ui.stats);
        UI_PTR = &mut ui;
        FB_PTR = fb;

        let hinst = GetModuleHandleA(core::ptr::null());
        let wc = WndClassA {
            style: 3, lpfn_wnd_proc: wnd_proc, cb_cls_extra: 0, cb_wnd_extra: 0, h_instance: hinst,
            h_icon: 0, h_cursor: LoadCursorA(0, 32512), hbr_background: 0,
            lpsz_menu_name: core::ptr::null(), lpsz_class_name: CLASS_NAME.as_ptr(),
        };
        RegisterClassA(&wc);
        let hwnd = CreateWindowExA(0, CLASS_NAME.as_ptr(), TITLE_NAME.as_ptr(), 0x10CA0000, 140, 110, (WIN_W + 16) as i32, (WIN_H + 39) as i32, 0, 0, hinst, core::ptr::null_mut());
        ShowWindow(hwnd, 5);
        UpdateWindow(hwnd);
        SetTimer(hwnd, 1, 300, 0);

        let mut msg: Msg = core::mem::zeroed();
        while GetMessageA(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageA(&msg);
        }
        ExitProcess(0);
    }
}
