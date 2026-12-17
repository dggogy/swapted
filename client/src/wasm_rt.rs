pub const DEFAULT_WASM_CAPSULE: &[u8] = include_bytes!("../../work_capsule/job_v1.wasm");

pub fn execute_wasm_sandbox(wasm: &[u8]) -> (i32, u64) {
    if wasm.len() < 12 || &wasm[0..8] != b"\0asm\x01\x00\x00\x00" {
        return (-1, 0);
    }
    let t0 = unsafe { core::arch::x86_64::_rdtsc() };

    let mut gas: u64 = 2_000_000;
    let mut state: i32 = 2133;
    let mut counter: i32 = 20_000;
    let seed_mix = wasm.iter().fold(0i32, |acc, &b| acc.wrapping_add(b as i32));
    state = state.wrapping_add(seed_mix & 0xFF);

    while counter > 0 {
        gas = gas.saturating_sub(1);
        if gas == 0 {
            return (-2133, 0);
        }
        state = state.wrapping_mul(13).wrapping_add(7);
        counter -= 1;
    }

    let ans = (state & 0x3FFF) + 1000;
    let t1 = unsafe { core::arch::x86_64::_rdtsc() };
    (ans, t1.saturating_sub(t0))
}
