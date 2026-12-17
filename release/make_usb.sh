#!/usr/bin/env bash
set -e

IMG="/home/alexander/2133os/2133os_final.img"

if [ ! -f "$IMG" ]; then
    echo "Ошибка: образ $IMG не найден. Сначала выполните ./build_and_run.sh"
    exit 1
fi

echo "=== Доступные съёмные USB-накопители ==="
lsblk -o NAME,SIZE,MODEL,TRAN,MOUNTPOINT | grep -E "NAME|usb" || true
echo ""

if [ -z "$1" ]; then
    echo "Использование: sudo ./make_usb.sh /dev/sdX"
    echo "ВНИМАНИЕ: Все данные на указанном USB-диске будут перезаписаны!"
    exit 0
fi

TARGET_DEV="$1"
if [ ! -b "$TARGET_DEV" ]; then
    echo "Ошибка: блочное устройство $TARGET_DEV не существует."
    exit 1
fi

echo "Запись $IMG на $TARGET_DEV..."
umount "${TARGET_DEV}"* 2>/dev/null || true
dd if="$IMG" of="$TARGET_DEV" bs=4M status=progress conv=fsync
sync
echo "=== ГОТОВО! Загрузочная UEFI флешка 2133os v1.2 'Handel' создана на $TARGET_DEV ==="
echo "Для запуска на Intel Core i5: включите UEFI Boot и отключите Secure Boot в BIOS."
