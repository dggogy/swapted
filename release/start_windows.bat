@echo off
setlocal
set DIR=%~dp0
set IMG=%DIR%swapted-v0.1.img
set VAULT=%DIR%vault.img
set OVMF=%DIR%OVMF.fd

if not exist "%VAULT%" (
    echo [SWAPTED] Creating personal Sovereign Vault (16 MB)...
    fsutil file createnew "%VAULT%" 16777216 >nul
)

set QEMU_BIN=qemu-system-x86_64.exe
if exist "%DIR%qemu\qemu-system-x86_64.exe" set QEMU_BIN="%DIR%qemu\qemu-system-x86_64.exe"

%QEMU_BIN% -machine accel=whpx:tcg -cpu qemu64,+smep,+smap -smp 4 -m 512M ^
  -bios "%OVMF%" -vga std ^
  -netdev user,id=net0,hostfwd=udp::2133-:2133 ^
  -device virtio-net-pci,netdev=net0,disable-modern=on ^
  -drive file="%IMG%",format=raw ^
  -drive file="%VAULT%",if=none,id=drv0,format=raw ^
  -device virtio-blk-pci,drive=drv0,disable-modern=on ^
  -device qemu-xhci
