**Language:** English | [Русский](README.ru.md)

# Swapted — Decentralized Cross-Platform Compute Barter (Windows & Linux)

**Swapted** is a zero-server, peer-to-peer compute barter network written in Rust. Nodes across Windows and Linux discover each other globally without centralized backend infrastructure, exchange verifiable Proof-of-Work (`PoW`) compute tasks, and settle balances (`SWAPT`) inside a local sector-based binary vault (`vault.img`).

---

## Verified Cross-Platform Architecture

1. **Ultra-Compact Native Clients (Zero Heavy Frameworks):**
   * **Windows (`release/swapted.exe`, ~20 KB):** Built with `#![no_std]` and `-nostdlib` directly against `kernel32.dll`, `user32.dll`, `gdi32.dll`, and native Windows `curl.exe` (`CREATE_NO_WINDOW`). Uses a dedicated background worker thread (`CreateThread`) so the GDI framebuffer UI remains responsive at 0 ms latency.
   * **Linux (`release/swapted-linux`):** Built with direct X11 (`XCreateImage` / `XPutImage`) rendering and a non-blocking background stream reader (`curl -s -N`) for instant push delivery.
2. **Global Discovery & Barter Protocol (`REQ` / `ANS`):**
   * Nodes connect over standard HTTPS (`443`) to a public pub-sub relay (`ntfy.envs.net/swpt2133`), working seamlessly behind NATs, routers, and firewalls from anywhere in the world.
   * **Dispatching Work (`-10 SWAPT`):** Requester broadcasts `REQ:<sender_id>:<seed>`.
   * **Solving & Settling (`+10 SWAPT`):** Any available peer with a distinct `node_id` solves the `FNV-1a` 8-round hash challenge (`(h & 0x7FFF) == 0`) using hardware cycle counters (`_rdtsc`), credits `+10 SWAPT` to its local vault, and broadcasts `ANS:<target_id>:<worker_id>:<seed>:<nonce>`.
   * **Cryptographic Verification:** The requester independently verifies `check_nonce(seed, nonce)` before recording `[OUT-OK]` in its live 3-line transaction audit log.
3. **Local Binary Vault (`vault.img`):**
   * **Sector 16 (Superblock):** Magic `SWPTFS01`, version header, and `FNV1a-256` integrity digest.
   * **Sector 18 (Identity & Ledger):** Magic `2SWAPID\0`, unique `node_id`, current `SWAPT` credit balance, total verified proofs counter, and `FNV1a-256` checksum.

---

## Quick Start

### Linux
```bash
chmod +x release/swapted-linux
./release/swapted-linux
```

### Windows
Download `release/swapted.exe` and double-click to launch (requires Windows 10/11 with built-in `curl.exe`).

1. Ensure both nodes display unique **`YOUR NODE ID: #...`** values (each node automatically generates its own `vault.img` on first launch).
2. Click **`DISPATCH REAL SEARCH TO PEER (-10 SWAPT)`** on one machine.
3. Watch the **`LIVE P2P TRANSACTION AUDIT LOG`** update on both screens as the remote peer solves the cryptographic proof (`KEY=...`), earns `+10 SWAPT`, and returns the verified result.

---

## Building from Source

### Linux Client
```bash
cargo build --release --manifest-path client/Cargo.toml
```

### Windows Client (Cross-Compiled from Linux)
```bash
rustc --crate-type=bin --target x86_64-pc-windows-gnu \
  -C panic=abort -C opt-level=z \
  -C link-args="-nostdlib -e mainCRTStartup -Wl,--subsystem,windows" \
  win_nostd_test/app.rs -o release/swapted.exe
```
