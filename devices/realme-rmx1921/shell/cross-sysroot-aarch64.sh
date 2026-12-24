#!/bin/sh
# Alpine edge aarch64 sysroot for cross-compiling the Cheip OS shell for the
# realme XT on an x86 CI runner. Usage: cross-sysroot-aarch64.sh DIR
# (the Lumia's armv7 one is scripts/cross-sysroot.sh)
set -e
S=$1
sudo apt-get update -qq && sudo apt-get install -y -qq clang lld llvm libclang-dev pkg-config ninja-build python3 file
M=https://dl-cdn.alpinelinux.org/alpine/edge
curl -fsSL "$M/main/x86_64/" | grep -o 'apk-tools-static-[0-9][^"]*\.apk' | head -1 > /tmp/apkname
curl -fsSL "$M/main/x86_64/$(cat /tmp/apkname)" | tar -xz -C /tmp sbin/apk.static 2>/dev/null || true
mkdir -p "$S"
sudo /tmp/sbin/apk.static --arch aarch64 -X $M/main -X $M/community -U --allow-untrusted --root "$S" --initdb --no-scripts \
	add musl-dev gcc g++ libgcc libstdc++-dev eudev-dev libinput-dev libdrm-dev mesa-dev libxkbcommon-dev fontconfig-dev freetype-dev libseat-dev gstreamer-dev gst-plugins-base-dev
sudo chown -R "$USER" "$S"
# GCC 16's C++ headers (Alpine edge, 12/2026) do not compile with the runner's
# clang 18 (__builtin_popcountg and more): take the headers of GCC 15 from a
# stable Alpine. Linking stays against edge's own, newer libstdc++.so
H=$(basename "$(ls -d "$S"/usr/include/c++/*/ | head -1)")
if [ "${H%%.*}" -ge 16 ]; then
	N=
	for r in v3.24 v3.23 v3.22; do
		U=https://dl-cdn.alpinelinux.org/alpine/$r/main/aarch64
		N=$(curl -fsSL "$U/" | grep -oE 'libstdc[+]{2}-dev-1[45][.][^"<>]*[.]apk' | head -1) || true
		[ -n "$N" ] && break
	done
	[ -n "$N" ] || { echo "::error::no GCC 14 or 15 headers found on Alpine"; exit 1; }
	rm -rf /tmp/gxx && mkdir -p /tmp/gxx
	curl -fsSL "$U/$N" | tar -xz -C /tmp/gxx usr/include 2>/dev/null || true
	O=$(basename "$(ls -d /tmp/gxx/usr/include/c++/*/ | head -1)")
	[ -f "/tmp/gxx/usr/include/c++/$O/vector" ] || { echo "::error::$N has no C++ headers"; exit 1; }
	rm -rf "$S/usr/include/c++/$H"
	cp -r "/tmp/gxx/usr/include/c++/$O" "$S/usr/include/c++/$O"
	# clang looks for the headers under the version of the gcc it finds
	ln -s "$O" "$S/usr/include/c++/$H"
	echo "::notice::C++ headers: $O from $r in place of $H"
fi
# Skia compiles with --target=aarch64-unknown-linux-musl: give that triple
# (and the short one) the Alpine libstdc++ config headers and gcc dir, as
# scripts/cross-sysroot.sh does for the Lumia
C=$(dirname "$(dirname "$(find "$S/usr/include/c++" -path '*/bits/c++config.h' | head -1)")")
V=$(dirname "$C")
for t in aarch64-unknown-linux-musl aarch64-linux-musl; do
	[ -e "$V/$t" ] || ln -s "$(basename "$C")" "$V/$t"
done
G=$(ls -d "$S"/usr/lib/gcc/*/ | head -1)
for t in aarch64-unknown-linux-musl aarch64-linux-musl; do
	[ -e "$S/usr/lib/gcc/$t" ] || ln -s "$(basename "$G")" "$S/usr/lib/gcc/$t"
done
