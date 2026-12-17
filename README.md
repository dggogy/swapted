# Swapted v0.1 — Pocket Post-Quantum Compute Exchange

**English** | [Русский](README_RU.md)

**Swapted** turns any PC or USB flash drive into a decentralized **WASM compute worker** where users earn compute units (**`1 SWAPT` = `250,000` verified CPU cycles**) and swap them for peer-to-peer processing power over **Nostr** — with zero accounts, zero servers, and a shared portable vault (`vault.img`).

## 1-Click Launch (No Installation, No Emulators)
1. Download or copy the `release/` folder onto any PC or USB flash drive.
2. **Windows:** Double-click **`release\swapted.exe`** (273 KB native app).
3. **Linux:** Run **`./release/swapted-linux`** (315 KB native app).
4. **Bare-Metal USB Boot (Maximum Hardware Isolation):** Flash `release/swapted-v0.1.img` to a USB drive (`sudo ./release/make_usb.sh /dev/sdX`) with UEFI `Secure Boot` disabled.

All three editions share the exact same **`vault.img` (`SwaptedFS`)** ledger on your drive. See [SPEC.md](SPEC.md) for binary layout and benchmark details.
