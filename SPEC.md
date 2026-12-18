**Language:** English | [Русский](SPEC.ru.md) · **Overview:** [README.md](README.md) | [README.ru.md](README.ru.md)

# Swapted Protocol & Binary Vault Specification (v2.0)

## 1. Network Transport & Multi-Relay Failover
* **Channel:** Public HTTP/HTTPS pub-sub streams over port `443` (`<relay>/swpt2133`).
* **Relay Priority Ring:**
  1. `https://envs.net`
  2. `https://ntfy.sh`
  3. `https://adminforge.de`
* **Delivery Mode:** Persistent chunked HTTP stream (`/raw?since=10s`) on both Windows (`curl.exe -s -N`) and Linux (`curl -s -N`). On stream disconnect, the client rotates to `(relay_idx + 1) % 3` after 1000 ms.

## 2. Wire Protocol Messages (ASCII Line-Delimited)

### 2.1 Proof-of-Work Compute Barter
* **Request (`-10 SWAPT`):** `REQ:<sender_id>:<seed>`
* **Solution:** `ANS:<target_id>:<worker_id>:<seed>:<nonce>`
* **Clearing Receipt (`+10 SWAPT`):** `ACK:<worker_id>:<requester_id>:<seed>:<nonce>`

### 2.2 Hybrid AI Prompt Barter
* **AI Request (`-10 SWAPT`):** `AIQ:<sender_id>:<req_id>:<prompt_utf8>`
* **AI Response + PoW Proof:** `AIA:<target_id>:<worker_id>:<req_id>:<nonce>:<answer_text>`
* **Clearing Receipt (`+10 SWAPT`):** `ACK:<worker_id>:<requester_id>:<req_id>:<nonce>`

## 3. Cryptographic Verification & Anti-Cheat Rules
1. **Hash Challenge (`check_nonce`):**
   * Initial state: `h = 0x811C9DC5 ^ seed` (32-bit FNV-1a).
   * 8 rounds (`i = 0..7`): `h ^= nonce.wrapping_add(i.wrapping_mul(0x9E3779B9)); h = h.wrapping_mul(0x01000193); h ^= h >> 13;`.
   * Valid proof condition: `(h & 0x7FFF) == 0`.
2. **Three-Step Settlement:** Worker nodes never self-credit on `ANS` or `AIA`. Balance increases only upon receiving a matching `ACK` whose `(seed, nonce)` pair matches the worker's pending outgoing proof and passes `check_nonce(seed, nonce)`.
3. **Replay Protection:** Every node maintains a ring buffer (`SEEN_SEEDS`) of recently processed task IDs and drops duplicate requests.

## 4. Binary Vault Layout (`vault.img` — `SWPTFS02`)
* **Sector 16 (Offset `8192`, 512 bytes — Superblock):**
  * `0..8`: Magic `"SWPTFS02"`
  * `8..12`: Version `2u32` (little-endian)
  * `32..64`: `FNV1a-256(sector[0..32])`
* **Sector 18 (Offset `9216`, 512 bytes — Sealed Ledger):**
  * `0..8`: Magic `"2SWAPID\0"`
  * `8..16`: `node_id` (`u64` LE, range `10000..99998`)
  * `16..24`: `credits` (`u64` LE, `SWAPT` balance)
  * `24..32`: `tasks` (`u64` LE, verified proof counter)
  * `32..64`: `chain_hash` (`[u8; 32]` rolling hash of `prev_chain || node_id || credits || seed || nonce`)
  * `64..96`: `seal` (`FNV1a-256("SWPT_SEAL_V2" || node_id || credits || tasks || chain_hash)`)
  * **Tamper Action:** If `seal` verification fails on boot, `credits` and `tasks` reset to `0` immediately.
