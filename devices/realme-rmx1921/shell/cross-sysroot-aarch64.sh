#!/bin/sh
# Alpine edge aarch64 sysroot for cross-compiling the Cheip OS shell for the
# realme XT on an x86 CI runner. Usage: cross-sysroot-aarch64.sh DIR
# (the Lumia's armv7 one is scripts/cross-sysroot.sh)
set -e
S=$1
sudo apt-get update -qq && sudo apt-get install -y -qq clang lld llvm libclang-dev pkg-config python3 file
M=https://dl-cdn.alpinelinux.org/alpine/edge
curl -fsSL "$M/main/x86_64/" | grep -o 'apk-tools-static-[0-9][^"]*\.apk' | head -1 > /tmp/apkname
curl -fsSL "$M/main/x86_64/$(cat /tmp/apkname)" | tar -xz -C /tmp sbin/apk.static 2>/dev/null || true
mkdir -p "$S"
sudo /tmp/sbin/apk.static --arch aarch64 -X $M/main -X $M/community -U --allow-untrusted --root "$S" --initdb --no-scripts \
	add musl-dev gcc g++ libgcc libstdc++-dev eudev-dev libinput-dev libdrm-dev mesa-dev libxkbcommon-dev fontconfig-dev freetype-dev libseat-dev gstreamer-dev gst-plugins-base-dev
sudo chown -R "$USER" "$S"
