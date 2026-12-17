# Swapted OS v0.1 — Pocket Post-Quantum Compute Exchange

**English** | [Русский](README_RU.md)

**Swapted** is an ultra-lightweight (40 MB) microkernel OS written in pure `no_std` Safe Rust. It turns any idle PC or USB flash drive into an air-gapped **Ring 3 WASM compute worker** where users earn compute credits and swap them for peer-to-peer processing power — with zero accounts, zero servers, and post-quantum cryptographic protection (`ML-KEM-768` + `ML-DSA-44` + `SHA3-256`).

## Features
- **1-Click Launch or USB Boot:** Run inside a window on Linux/Windows or flash onto any USB stick for bare-metal UEFI boot.
- **Hardware-Isolated Sandbox:** Untrusted `.wasm` jobs execute strictly in Ring 3 (`CPL = 3`) with `SMEP`, `SMAP`, `W^X`, `NX-bit`, and Gas Guard.
- **Sovereign Vault (`SwaptedFS`):** Dual superblocks + tamper-proof `SHA3-256` voucher chain persisted on disk.
- **Direct P2P Compute Barter (`UDP :2133`):** Earn credits while idle and spend them to dispatch `.wasm` tasks across peers.

## Quick Start
- **Linux:** `cd release && ./start_linux.sh`
- **Windows:** Double-click `release\start_windows.bat` (requires QEMU)
- **USB Flash Drive:** `sudo ./release/make_usb.sh /dev/sdX` (with UEFI `Secure Boot` disabled)

See [SPEC.md](SPEC.md) for the `SwaptedFS` disk layout and `UDP :2133` protocol details.
