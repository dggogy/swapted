#!/usr/bin/env bash
set -e
DIR="$(cd "$(dirname "$0")" && pwd)"
IMG="$DIR/swapted-v0.1.img"
VAULT="$DIR/vault.img"

if [ ! -f "$VAULT" ]; then
    echo "[SWAPTED] Creating personal Sovereign Vault (16 MB)..."
    dd if=/dev/zero of="$VAULT" bs=1M count=16 status=none
fi

ACCEL=""
if [ -w /dev/kvm ]; then
    ACCEL="-machine accel=kvm:tcg -cpu qemu64,+smep,+smap"
else
    ACCEL="-machine accel=tcg -cpu qemu64,+smep,+smap"
fi

OVMF="/usr/share/ovmf/OVMF.fd"
[ ! -f "$OVMF" ] && OVMF="/usr/share/OVMF/OVMF_CODE.fd"

qemu-system-x86_64 \
    $ACCEL -smp 4 -m 512M \
    -bios "$OVMF" \
    -vga std \
    -netdev user,id=net0,hostfwd=udp::2133-:2133 \
    -device virtio-net-pci,netdev=net0,disable-modern=on \
    -drive file="$IMG",format=raw \
    -drive file="$VAULT",if=none,id=drv0,format=raw \
    -device virtio-blk-pci,drive=drv0,disable-modern=on \
    -device qemu-xhci
qemu-system-x86_64 \
    $ACCEL -smp 4 -m 512M \
    -bios "$OVMF" \
    -vga std \
    -netdev user,id=net0,hostfwd=udp::2133-:2133 \
    -device virtio-net-pci,netdev=net0,disable-modern=on \
    -drive file="$IMG",format=raw \
    -drive file="$VAULT",if=none,id=drv0,format=raw \
    -device virtio-blk-pci,drive=drv0,disable-modern=on \
    -device qemu-xhci
