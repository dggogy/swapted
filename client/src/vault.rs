use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

pub struct VaultStats {
    pub node_id: u64,
    pub credits: u64,
    pub tasks: u64,
}

fn vault_path() -> PathBuf {
    if let Ok(mut exe) = std::env::current_exe() {
        exe.pop();
        exe.push("vault.img");
        return exe;
    }
    PathBuf::from("vault.img")
}

fn fnv1a_256(data: &[u8]) -> [u8; 32] {
    let mut out = [0u8; 32];
    for lane in 0..4u64 {
        let mut h = 0xcbf29ce484222325u64 ^ (lane.wrapping_mul(0x9e3779b97f4a7c15));
        for &b in data {
            h ^= b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
        out[lane as usize * 8..(lane as usize + 1) * 8].copy_from_slice(&h.to_le_bytes());
    }
    out
}

fn open_vault_file() -> Option<File> {
    let p1 = vault_path();
    if let Ok(f) = OpenOptions::new().read(true).write(true).create(true).open(&p1) {
        return Some(f);
    }
    if let Ok(appdata) = std::env::var("LOCALAPPDATA") {
        let mut dir = PathBuf::from(appdata);
        dir.push("Swapted");
        let _ = std::fs::create_dir_all(&dir);
        dir.push("vault.img");
        if let Ok(f) = OpenOptions::new().read(true).write(true).create(true).open(&dir) {
            return Some(f);
        }
    }
    None
}

pub fn load_or_init_vault() -> VaultStats {
    let mut file = match open_vault_file() {
        Some(f) => f,
        None => return VaultStats { node_id: 0x21335750, credits: 50, tasks: 0 },
    };
    let len = file.metadata().map(|m| m.len()).unwrap_or(0);
    if len < 16 * 1024 * 1024 {
        file.set_len(16 * 1024 * 1024).ok();
    }

    let mut sec18 = [0u8; 512];
    file.seek(SeekFrom::Start(18 * 512)).ok();
    let _ = file.read_exact(&mut sec18);

    if &sec18[0..8] == b"2SWAPID\0" {
        let node_id = u64::from_le_bytes(sec18[8..16].try_into().unwrap_or([1; 8]));
        let credits = u64::from_le_bytes(sec18[16..24].try_into().unwrap_or([0; 8]));
        let tasks = u64::from_le_bytes(sec18[24..32].try_into().unwrap_or([0; 8]));
        return VaultStats { node_id, credits, tasks };
    }

    let mut sb = [0u8; 512];
    sb[0..8].copy_from_slice(b"SWPTFS01");
    sb[8..12].copy_from_slice(&1u32.to_le_bytes());
    let sb_hash = fnv1a_256(&sb[0..32]);
    sb[32..64].copy_from_slice(&sb_hash);
    for s in [16u64, 17u64] {
        file.seek(SeekFrom::Start(s * 512)).ok();
        let _ = file.write_all(&sb);
    }

    let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(0x21335750);
    let node_id = ts ^ 0x5357_4150_5445_4421;
    let stats = VaultStats { node_id, credits: 50, tasks: 0 };
    save_vault(&stats);
    stats
}

pub fn save_vault(stats: &VaultStats) {
    let path = vault_path();
    if let Some(mut file) = open_vault_file() {
        let mut sec18 = [0u8; 512];
        sec18[0..8].copy_from_slice(b"2SWAPID\0");
        sec18[8..16].copy_from_slice(&stats.node_id.to_le_bytes());
        sec18[16..24].copy_from_slice(&stats.credits.to_le_bytes());
        sec18[24..32].copy_from_slice(&stats.tasks.to_le_bytes());
        let h = fnv1a_256(&sec18[0..32]);
        sec18[32..64].copy_from_slice(&h);
        file.seek(SeekFrom::Start(18 * 512)).ok();
        let _ = file.write_all(&sec18);

        let v_sec = 1056 + (stats.tasks % 1024);
        let mut vrec = [0u8; 512];
        vrec[0..8].copy_from_slice(b"SWAPTVCH");
        vrec[8..16].copy_from_slice(&stats.tasks.to_le_bytes());
        vrec[16..24].copy_from_slice(&stats.credits.to_le_bytes());
        let vh = fnv1a_256(&vrec[0..32]);
        vrec[32..64].copy_from_slice(&vh);
        file.seek(SeekFrom::Start(v_sec * 512)).ok();
        let _ = file.write_all(&vrec);
        let _ = file.sync_all();
    }
}
