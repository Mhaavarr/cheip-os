#!/bin/sh
# Cross-compile the Cheip OS shell for the realme XT (aarch64 musl, SDM712)
# with Skia (Ganesh GLES on the Adreno through Mesa freedreno), FemtoVG and
# the software renderer, like the Lumia build. Usage: cross-shell-aarch64.sh SYSROOT OUT
set -e
SYSROOT=$(readlink -f "$1"); OUT=$(realpath -m "$2")
T=aarch64-alpine-linux-musl
# Alpine's own triple, so clang finds the gcc runtime in the sysroot; cc-rs
# adds --target=aarch64-unknown-linux-musl, which is dropped here
for c in clang clang++; do
	o=/tmp/cc-aarch64; [ $c = clang++ ] && o=/tmp/cxx-aarch64
	cat > $o <<EOS
#!/bin/sh
for a do shift; case "\$a" in --target=*|-march=*|-mcpu=*) ;; *) set -- "\$@" "\$a" ;; esac; done
exec $c --target=$T --sysroot=$SYSROOT -march=armv8.2-a+fp16+rcpc+crypto -fuse-ld=lld "\$@"
EOS
	chmod +x $o
done
export CC_aarch64_unknown_linux_musl=/tmp/cc-aarch64
export CXX_aarch64_unknown_linux_musl=/tmp/cxx-aarch64
export AR_aarch64_unknown_linux_musl=llvm-ar
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=/tmp/cc-aarch64
# Dynamic musl, like everything else on the phone. Only the CPU features the
# SDM712 reports (/proc/cpuinfo: atomics fphp asimdhp asimdrdm lrcpc, no
# asimddp): "cortex-a55" turns on dot product, which the Kryo 360 lacks
# (SIGILL at start, test 35)
export RUSTFLAGS="-C target-cpu=generic -C target-feature=-crt-static,+v8.2a,+lse,+rdm,+rcpc,+fp16,+crc,+aes,+sha2,-dotprod"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$SYSROOT
export PKG_CONFIG_LIBDIR=$SYSROOT/usr/lib/pkgconfig:$SYSROOT/usr/share/pkgconfig
export BINDGEN_EXTRA_CLANG_ARGS="--target=$T --sysroot=$SYSROOT"
# skia-bindings: the wrappers already carry target and sysroot
export SDKTARGETSYSROOT=$SYSROOT
# skia-bindings treats *-linux-musl as Alpine and adds -I/usr/include/c++/V
# with V from "g++ -dumpversion": the runner's Ubuntu headers (13), which
# break against Alpine's libc. Answer a version with no such folder, so clang
# takes libstdc++ from the sysroot (as for the Lumia's musleabihf target)
mkdir -p /tmp/cheip-bin
cat > /tmp/cheip-bin/g++ <<'EOS'
#!/bin/sh
[ "$1" = -dumpversion ] && { echo none-use-sysroot; exit 0; }
exec /usr/bin/g++ "$@"
EOS
chmod +x /tmp/cheip-bin/g++
export PATH=/tmp/cheip-bin:$PATH
export CARGO_PROFILE_RELEASE_STRIP=false
cd "$(dirname "$0")/../../../shell"
V=$(tr -d ' \nv' < ../RELEASE)
sed -i "0,/^version = .*/s//version = \"$V\"/" Cargo.toml
cargo build --release --target aarch64-unknown-linux-musl --no-default-features --features device-skia --bin cheip-shell
B=target/aarch64-unknown-linux-musl/release/cheip-shell
cp $B "$OUT"
llvm-strip "$OUT"
file "$OUT"
