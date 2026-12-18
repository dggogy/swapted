pub fn check_nonce(seed: u32, nonce: u32) -> bool {
    let mut h: u32 = 0x811C_9DC5 ^ seed;
    let mut i = 0u32;
    while i < 8 {
        h ^= nonce.wrapping_add(i.wrapping_mul(0x9E37_79B9));
        h = h.wrapping_mul(0x0100_0193);
        h ^= h >> 13;
        i += 1;
    }
    // Ищем реальный вектор уязвимости / прообраз (младшие 15 бит == 0 -> ~32 768 итераций в среднем)
    (h & 0x7FFF) == 0
}

pub unsafe fn solve_mining_task(seed: u32) -> (u32, u64) {
    let t0 = core::arch::x86_64::_rdtsc();
    let mut nonce: u32 = 1;
    while nonce < 5_000_000 {
        if check_nonce(seed, nonce) {
            let t1 = core::arch::x86_64::_rdtsc();
            return (nonce, t1.saturating_sub(t0));
        }
        nonce += 1;
    }
    let t1 = core::arch::x86_64::_rdtsc();
    (0, t1.saturating_sub(t0))
}

pub fn build_mqtt_connect(client_id: &[u8], out: &mut [u8; 128]) -> usize {
    let rem = 10 + 2 + client_id.len();
    out[0] = 0x10;
    out[1] = rem as u8;
    out[2..12].copy_from_slice(&[0x00, 0x04, b'M', b'Q', b'T', b'T', 0x04, 0x02, 0x00, 0x3C]);
    out[12] = 0x00;
    out[13] = client_id.len() as u8;
    out[14..14 + client_id.len()].copy_from_slice(client_id);
    14 + client_id.len()
}

pub fn build_mqtt_subscribe(topic: &[u8], out: &mut [u8; 128]) -> usize {
    let rem = 2 + 2 + topic.len() + 1;
    out[0] = 0x82;
    out[1] = rem as u8;
    out[2..4].copy_from_slice(&[0x00, 0x01]);
    out[4] = 0x00;
    out[5] = topic.len() as u8;
    out[6..6 + topic.len()].copy_from_slice(topic);
    out[6 + topic.len()] = 0x00;
    7 + topic.len()
}

pub fn build_mqtt_publish(topic: &[u8], payload: &[u8], out: &mut [u8; 256]) -> usize {
    let rem = 2 + topic.len() + payload.len();
    out[0] = 0x30;
    out[1] = rem as u8;
    out[2] = 0x00;
    out[3] = topic.len() as u8;
    out[4..4 + topic.len()].copy_from_slice(topic);
    out[4 + topic.len()..4 + topic.len() + payload.len()].copy_from_slice(payload);
    4 + topic.len() + payload.len()
}
