**Language:** English | [Русский](SPEC.ru.md)

# Swapted Protocol & SwaptedFS Specification (v0.1)

**English** | [Русский](SPEC_RU.md)

## 1. SwaptedFS Disk Layout (512-byte sectors)
- **Sector 16 & 17:** Primary & Backup Superblocks (`Magic: "SWPTFS01"`, `Version: 1`, `SHA3-256` integrity digest).
- **Sector 18:** Sovereign Node Identity (`Magic: "2SWAPID"`, `node_id: u64`, `compute_credits: u64`, `tasks_completed: u64`, `SHA3-256`).
- **Sectors 32..159:** Persistent Store-and-Forward Outbox (128 slots, `Magic: "SWPTOTBX"`, `msg_id`, `target_ip`, `delivered` flag).
- **Sectors 1056+:** Append-Only `SHA3-256` Voucher Chain (`Magic: "SWAPTVCH"`, linked via `prev_hash`).

## 2. P2P Barter Wire Protocol (UDP :2133)
Every Swapted datagram begins with a 13-byte header:
- `0..4`: Magic `b"SWPT"`
- `4`: Packet Type (`0x01` = Message, `0x02` = Delivery ACK, `0x03` = Ring 3 WASM Work Capsule)
- `5..13`: `msg_id` (`u64` little-endian)
- `13..`: Payload (UTF-8 message or binary `.wasm` module starting with `\0asm\x01\x00\x00\x00`)

## 3. Unit of Compute Labor (`1 SWAPT`) & Benchmark Record
- **Standard Unit:** `1 SWAPT` = `250,000` verified hardware CPU cycles (`RDTSC`) executed inside the isolated Ring 3 (`CPL = 3`) WebAssembly sandbox.
- **Reference Benchmark (v0.1):**
  - Workload: 20,000-iteration deterministic state-transition & modular hash loop (`work_capsule`).
  - Verified Output (`exit_code`): `1075613709`
  - Measured Hardware Cost: `3,396,116 CPU cycles` (`~1.1 ms` on 3.0 GHz x86_64)
  - Minted Reward: `13 SWAPT` (recorded in `SwaptedFS` `SHA3-256` voucher chain).
