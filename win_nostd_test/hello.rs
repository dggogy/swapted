#![no_std]
#![no_main]

#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { loop {} }

#[link(name = "user32")]
extern "system" {
    fn MessageBoxA(hwnd: isize, text: *const u8, cap: *const u8, utype: u32) -> i32;
}
#[link(name = "kernel32")]
extern "system" {
    fn ExitProcess(code: u32) -> !;
}

#[no_mangle]
pub extern "system" fn mainCRTStartup() -> ! {
    unsafe {
        MessageBoxA(
            0,
            b"SWAPTED OS PORTABLE CLIENT IS ALIVE ON WINDOWS!\0".as_ptr(),
            b"Swapted v0.1\0".as_ptr(),
            0x40,
        );
        ExitProcess(0);
    }
}
