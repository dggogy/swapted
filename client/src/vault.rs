use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

pub struct VaultStats {
    pub node_id: u64,
    pub credits: u64,
    pub tasks: u64,
    pub chain_hash: [u8; 32],
    pub tampered: bool,
}

fn vault_path() -> PathBuf {
    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        exe.push("vault.img");
        return exe;
    }
    PathBuf::from("vault.img")
}

pub fn fnv1a_256(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for lane in 0..4u64 {
        let mut h = 0xcbf29ce484222325u64 ^ lane.wrapping_mul(0x9e3779b97f4a7c15);
        for &b in data {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        out[lane as usize * 8..(lane as usize + 1) * 8].copy_from_slice(&h.to_le_bytes());
    }
    out
}

fn compute_seal(node_id: u64, credits: u64, tasks: u64, chain: &[u8; 32]) -> [u8; 32] {
    let mut buf = Vec::with_capacity(64);
    buf.extend_from_slice(b"SWPT_SEAL_V2");
    buf.extend_from_slice(&node_id.to_le_bytes());
    buf.extend_from_slice(&credits.to_le_bytes());
    buf.extend_from_slice(&tasks.to_le_bytes());
    buf.extend_from_slice(chain);
    fnv1a_256(&buf)
}

pub fn record_verified_proof(st: &mut VaultStats, delta: i64, seed: u32, nonce: u32) {
    if delta >= 0 {
        st.credits = st.credits.saturating_add(delta as u64);
    } else {
        st.credits = st.credits.saturating_sub((-delta) as u64);
    }
    st.tasks += 1;
    let mut step = Vec::with_capacity(56);
    step.extend_from_slice(&st.chain_hash);
    step.extend_from_slice(&st.node_id.to_le_bytes());
    step.extend_from_slice(&st.credits.to_le_bytes());
    step.extend_from_slice(&seed.to_le_bytes());
    step.extend_from_slice(&nonce.to_le_bytes());
    st.chain_hash = fnv1a_256(&step);
    save_vault(st);
}

pub fn load_or_init_vault() -> VaultStats {
    let path = vault_path();
    if let Ok(mut f) = File::open(&path) {
        let mut sec18 = [0u8; 512];
        if f.seek(SeekFrom::Start(18 * 512)).is_ok() && f.read_exact(&mut sec18).is_ok() {
            if &sec18[0..8] == b"2SWAPID\0" {
                let node_id = (u64::from_le_bytes(sec18[8..16].try_into().unwrap()) % 89999) + 10000;
                let credits = u64::from_le_bytes(sec18[16..24].try_into().unwrap());
                let tasks = u64::from_le_bytes(sec18[24..32].try_into().unwrap());
                let mut chain = [0u8; 32];
                chain.copy_from_slice(&sec18[32..64]);
                let mut stored_seal = [0u8; 32];
                stored_seal.copy_from_slice(&sec18[64..96]);
                let expected = compute_seal(node_id, credits, tasks, &chain);
                if stored_seal == expected {
                    return VaultStats { node_id, credits, tasks, chain_hash: chain, tampered: false };
                } else {
                    let mut reset = VaultStats { node_id, credits: 0, tasks: 0, chain_hash: fnv1a_256(b"RESET"), tampered: true };
                    save_vault(&reset);
                    return reset;
                }
            }
        }
    }
    let tsc = unsafe { core::arch::x86_64::_rdtsc() };
    let node_id = (tsc % 89999) + 10000;
    let st = VaultStats { node_id, credits: 30, tasks: 0, chain_hash: fnv1a_256(&node_id.to_le_bytes()), tampered: false };
    save_vault(&st);
    st
}

pub fn save_vault(st: &VaultStats) {
    let path = vault_path();
    if let Ok(mut f) = OpenOptions::new().create(true).write(true).read(true).open(&path) {
        let mut sb = [0u8; 512];
        sb[0..8].copy_from_slice(b"SWPTFS02");
        sb[8..12].copy_from_slice(&2u32.to_le_bytes());
        let sbh = fnv1a_256(&sb[0..32]);
        sb[32..64].copy_from_slice(&sbh);
        let _ = f.seek(SeekFrom::Start(16 * 512));
        let _ = f.write_all(&sb);

        let mut sec18 = [0u8; 512];
        sec18[0..8].copy_from_slice(b"2SWAPID\0");
        sec18[8..16].copy_from_slice(&st.node_id.to_le_bytes());
        sec18[16..24].copy_from_slice(&st.credits.to_le_bytes());
        sec18[24..32].copy_from_slice(&st.tasks.to_le_bytes());
        sec18[32..64].copy_from_slice(&st.chain_hash);
        let seal = compute_seal(st.node_id, st.credits, st.tasks, &st.chain_hash);
        sec18[64..96].copy_from_slice(&seal);
        let _ = f.seek(SeekFrom::Start(18 * 512));
        let _ = f.write_all(&sec18);
    }
}
