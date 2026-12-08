#!/bin/sh
# Cross-compile the Cheip OS shell for the realme XT (aarch64 musl, SDM712:
# Cortex-A75 + A55) with the FemtoVG GLES renderer, which runs on the
# Adreno through Mesa freedreno. Usage: cross-shell-aarch64.sh SYSROOT OUT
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
exec $c --target=$T --sysroot=$SYSROOT -mcpu=cortex-a55 -fuse-ld=lld "\$@"
EOS
	chmod +x $o
done
export CC_aarch64_unknown_linux_musl=/tmp/cc-aarch64
export CXX_aarch64_unknown_linux_musl=/tmp/cxx-aarch64
export AR_aarch64_unknown_linux_musl=llvm-ar
export CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=/tmp/cc-aarch64
# dynamic musl, like everything else on the phone; A55 code runs on both cores types
export RUSTFLAGS="-C target-feature=-crt-static -C target-cpu=cortex-a55"
export PKG_CONFIG_ALLOW_CROSS=1 PKG_CONFIG_SYSROOT_DIR=$SYSROOT
export PKG_CONFIG_LIBDIR=$SYSROOT/usr/lib/pkgconfig:$SYSROOT/usr/share/pkgconfig
export BINDGEN_EXTRA_CLANG_ARGS="--target=$T --sysroot=$SYSROOT"
cd "$(dirname "$0")/../../../shell"
V=$(tr -d ' \nv' < ../RELEASE)
sed -i "0,/^version = .*/s//version = \"$V\"/" Cargo.toml
cargo build --release --target aarch64-unknown-linux-musl --no-default-features --features device --bin cheip-shell
B=target/aarch64-unknown-linux-musl/release/cheip-shell
cp $B "$OUT"
llvm-strip "$OUT"
file "$OUT"
