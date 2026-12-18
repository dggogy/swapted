**Language:** English | [Русский](README.ru.md) · **Specification:** [SPEC.md](SPEC.md) | [SPEC.ru.md](SPEC.ru.md)

# Swapted — Tamper-Proof P2P Compute & AI Barter (Windows & Linux)

**Swapted** is a zero-server, peer-to-peer compute and AI barter network written in Rust. Nodes across Windows and Linux discover each other globally over multi-relay HTTPS streams, exchange verifiable Proof-of-Work (`PoW`) and hybrid AI tasks (`Ollama` + built-in `CPU-CORE`), and settle balances (`SWAPT`) inside a tamper-evident binary vault (`vault.img`).

---

## Core Capabilities

1. **Ultra-Compact Native Clients (Zero Heavy Frameworks):**
   * **Windows (`release/swapted.exe`, ~22 KB):** Built with `#![no_std]` and `-nostdlib` directly against `kernel32.dll`, `user32.dll`, `gdi32.dll`, and native Windows `curl.exe` (`CREATE_NO_WINDOW`). Runs dedicated background streaming and outbox threads (`CreateThread`) with 0 ms UI latency.
   * **Linux (`release/swapted-linux`):** Direct X11 framebuffer rendering (`XCreateImage` / `XPutImage`), keyboard prompt input (`XLookupString`), and non-blocking streaming (`curl -s -N`).
2. **Three-Step Cryptographic Clearing (`REQ` → `ANS` → `ACK`):**
   * **No Self-Crediting:** A worker node cannot grant itself `SWAPT` credits unilaterally.
   * **Work & Receipt Flow:** Requester broadcasts `REQ:<sender>:<seed>` or `AIQ:<sender>:<req_id>:<prompt>` (`-10 SWAPT`). Worker solves the cryptographic proof (`FNV-1a` 8-round challenge, `(h & 0x7FFF) == 0`) + AI/CPU prompt, replies with `ANS` or `AIA`, and only credits `+10 SWAPT` after receiving a verified `ACK:<worker>:<requester>:<seed>:<nonce>` receipt.
   * **Replay Protection:** Each node maintains a rolling history of processed task IDs (`SEEN_SEEDS`) to reject duplicate or replayed proofs.
3. **Tamper-Evident Binary Vault (`vault.img` — `SWPTFS02`):**
   * **Sector 16 (Superblock):** Magic `SWPTFS02`, version `2`, and `FNV1a-256` digest.
   * **Sector 18 (Sealed Ledger):** Magic `2SWAPID\0`, unique `node_id`, `credits`, `tasks`, rolling `chain_hash`, and `SWPT_SEAL_V2` (`FNV1a-256` seal). Any manual hex-editing of `vault.img` invalidates the seal and resets the balance to `0`.
4. **Hybrid AI Engine (`Ollama` + Built-in `CPU-CORE`) & `AUTO-PILOT`:**
   * Automatically routes `AIQ` prompts to a local `Ollama` instance (`http://127.0.0.1:11434`) when running, or falls back seamlessly to the built-in zero-install `CPU-CORE` analyzer.
   * Toggle **`AUTO-PILOT: ON/OFF`** in the UI for autonomous background compute barter every 9 seconds.
5. **Multi-Relay Failover Streaming:**
   * Streams events over HTTPS (`443`) with automatic failover across 3 independent public relays (`ntfy.envs.net` → `ntfy.sh` → `ntfy.adminforge.de`).

---

## Quick Start

### Linux
```bash
chmod +x release/swapted-linux
./release/swapted-linux
```

### Windows
Download `release/swapted.exe` and double-click to run (Windows 10/11).

* Type a prompt directly into the **`PROMPT:`** box and press `Enter` or click **`ASK REMOTE AI (-10 SWAPT)`**.
* Click **`AUTO-PILOT: OFF`** -> **`AUTO-PILOT: ON`** to let two nodes exchange verified proofs autonomously.
