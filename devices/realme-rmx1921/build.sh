#!/bin/bash
# Build postmarketOS for the realme XT (RMX1921, SDM712) with pmbootstrap.
# Run by .github/workflows/realme-rmx1921.yml after pmbootstrap is installed.
#
# What it does:
#   1. adds device-realme-rmx1921 (pmos/) to pmaports
#   2. adds the device tree (kernel/0*.patch) to linux-postmarketos-qcom-sdm670
#   3. builds the kernel for aarch64 and installs a console rootfs
#   4. copies boot.img, the DTB and the rootfs image to $CHEIP_OUT
#
# Nothing here talks to a phone.
set -eu

DEVICE_DIR="$(cd "$(dirname "$0")" && pwd)"
CHEIP_OUT="${CHEIP_OUT:-$PWD/out-realme-rmx1921}"
KPKG=linux-postmarketos-qcom-sdm670
DTB=sdm710-realme-rmx1921
mkdir -p "$CHEIP_OUT"

note() { echo "::notice::$*"; }

# the phone scripts first: a broken one should not cost an hour
sh "$DEVICE_DIR/tests/run.sh"

yes "" | pmbootstrap init >/dev/null 2>&1 || true
APORTS="$(pmbootstrap config aports)"
WORK="$(pmbootstrap config work)"
note "pmaports: $(git -C "$APORTS" log -1 --format='%h %cs %s' 2>/dev/null || echo unknown)"

# --- 0. what upstream does for the closest phone (Pixel 3a), for comparison
KAPK="$(find "$APORTS/device" -path "*/$KPKG/APKBUILD" | head -1)"
SARGO="$(find "$APORTS/device" -type d -name device-google-sargo | head -1)"
test -n "$KAPK" || { echo "::error::$KPKG not found in pmaports"; exit 1; }
KDIR="$(dirname "$KAPK")"
{
	echo "### $KAPK"; cat "$KAPK"
	if [ -n "$SARGO" ]; then
		echo; echo "### $SARGO/deviceinfo"; cat "$SARGO/deviceinfo"
		echo; echo "### $SARGO/APKBUILD"; cat "$SARGO/APKBUILD"
	fi
} > "$CHEIP_OUT/upstream-reference.txt"
note "kernel package: $(sed -n 's/^pkgver=//p' "$KAPK")-r$(sed -n 's/^pkgrel=//p' "$KAPK")"

# --- 1. device package
PKG="$APORTS/device/testing/device-realme-rmx1921"
rm -rf "$PKG" && mkdir -p "$PKG"
cp "$DEVICE_DIR"/pmos/* "$PKG/"
pmbootstrap checksum device-realme-rmx1921

# --- 2. device tree into the kernel package
cp "$DEVICE_DIR"/kernel/0*.patch "$DEVICE_DIR"/kernel/panel/*.c "$DEVICE_DIR"/kernel/soc/*.c "$KDIR/"
python3 - "$KAPK" "$DTB" "$DEVICE_DIR"/kernel/0*.patch "$DEVICE_DIR"/kernel/panel/*.c "$DEVICE_DIR"/kernel/soc/*.c <<'PY'
import os, re, sys
apkbuild, dtb, patches = sys.argv[1], sys.argv[2], sys.argv[3:]
s = open(apkbuild).read()
names = [os.path.basename(p) for p in patches]
s = re.sub(r'^source="', 'source="\n' + ''.join('\t' + n + '\n' for n in names) + '\t', s, count=1, flags=re.M)
# default_prepare applies the patch (it only creates a new file); this adds
# the DTB to the Makefile, whatever the Makefile around it looks like
hook = ("\techo 'dtb-$(CONFIG_ARCH_QCOM) += %s.dtb' >> arch/arm64/boot/dts/qcom/Makefile\n"
        "\ttest -f arch/arm64/boot/dts/qcom/%s.dts || { echo 'realme XT device tree missing'; return 1; }\n") % (dtb, dtb)
# SoC helpers (kernel/soc/*.c, such as oppo-project.c): into drivers/soc/qcom
# as modules, CONFIG_REALME_<NAME>
socs = [os.path.basename(p) for p in patches if '/kernel/soc/' in p]
for c in socs:
    base = c[:-2]
    sym = 'REALME_' + base.upper().replace('-', '_')
    hook += ("\tcp \"$srcdir\"/%s drivers/soc/qcom/\n"
             "\tprintf '\\nconfig %s\\n\\ttristate \"%s (realme XT)\"\\n\\tdepends on QCOM_SMEM\\n' >> drivers/soc/qcom/Kconfig\n"
             "\techo 'obj-$(CONFIG_%s) += %s.o' >> drivers/soc/qcom/Makefile\n") % (c, sym, base, sym, base)
# Panel drivers (kernel/panel/panel-*.c): copy them into drivers/gpu/drm/panel
# and add their Kconfig and Makefile entries, again whatever is around them
for c in [n for n in names if n.endswith('.c') and n not in socs]:
    base = c[:-2]                                   # panel-samsung-ams641rw01
    sym = 'DRM_PANEL_' + base[len('panel-'):].upper().replace('-', '_')
    hook += ("\tcp \"$srcdir\"/%s drivers/gpu/drm/panel/\n"
             "\tprintf '\\nconfig %s\\n\\ttristate \"%s (realme XT)\"\\n\\tdepends on OF\\n\\tdepends on DRM_MIPI_DSI\\n\\tdepends on BACKLIGHT_CLASS_DEVICE\\n' >> drivers/gpu/drm/panel/Kconfig\n"
             "\techo 'obj-$(CONFIG_%s) += %s.o' >> drivers/gpu/drm/panel/Makefile\n") % (c, sym, base, sym, base)
s2, n = re.subn(r'(^\s*default_prepare\s*\n)', lambda m: m.group(1) + hook, s, count=1, flags=re.M)
if n == 0:
    s2 = s.rstrip('\n') + '\n\nprepare() {\n\tdefault_prepare\n' + hook + '}\n'
# Higher pkgrel than the binary repository: otherwise pmbootstrap takes the
# official kernel (same version, no realme XT device tree) and skips the build
s2 = re.sub(r'^pkgrel=(\d+)', lambda m: 'pkgrel=%d' % (int(m.group(1)) + 100), s2, count=1, flags=re.M)
open(apkbuild, 'w').write(s2)
PY
# The realme XT stores everything on UFS (the Pixel 3a this kernel was made
# for uses eMMC): build the UFS host, Qualcomm glue and PHY into the kernel.
KCONF="$(ls "$KDIR"/config-*.aarch64 | head -1)"
cat >> "$KCONF" <<'KC'
# realme XT (RMX1921): internal storage is UFS
CONFIG_SCSI=y
CONFIG_BLK_DEV_SD=y
CONFIG_SCSI_UFSHCD=y
CONFIG_SCSI_UFSHCD_PLATFORM=y
CONFIG_SCSI_UFS_QCOM=y
CONFIG_PHY_QCOM_QMP=y
CONFIG_PHY_QCOM_QMP_UFS=y
# realme XT (RMX1921): display panel, kernel/panel/panel-samsung-ams641rw01.c
CONFIG_DRM_PANEL_SAMSUNG_AMS641RW01=m
# realme XT: speaker amplifier NXP TFA9890 (i2c4 0x35, tertiary MI2S)
CONFIG_SND_SOC_TFA989X=m
# /proc/oppoVersion from SMEM, for the stock modem NV helper
CONFIG_REALME_OPPO_PROJECT=m
# the rmtfs memory as UIO for the stock rmt_storage
CONFIG_UIO=m
CONFIG_REALME_RMTFS_UIO=m
# realme XT: readable console on a 1080x2340 panel (fbcon=font:TER16x32)
CONFIG_FONTS=y
CONFIG_FONT_TER16x32=y
# realme XT: touchscreen, Synaptics S3706 (RMI4 over I2C)
CONFIG_RMI4_CORE=y
CONFIG_RMI4_I2C=y
CONFIG_RMI4_F12=y
# realme XT: battery fuel gauge TI BQ27541 at i2c 0x55 (module, unused until the DT node is added)
CONFIG_BATTERY_BQ27XXX=m
CONFIG_BATTERY_BQ27XXX_I2C=m
# realme XT: ultra-wide camera Hynix Hi-846 (CCI 0 at 0x22, CSIPHY 2)
CONFIG_VIDEO_HI846=m
# realme XT: main camera Samsung S5KGW1 (CCI 1 at 0x10, CSIPHY 1, C-PHY), kernel/0018
CONFIG_VIDEO_S5KGW1=m
KC
pmbootstrap checksum "$KPKG"
cp "$KAPK" "$CHEIP_OUT/kernel-APKBUILD.txt"

# --- 3. build and install
pmbootstrap config device realme-rmx1921
pmbootstrap config ui console
pmbootstrap config hostname cheip-rmx1921
rc=0
for try in 1 2 3; do
	pmbootstrap build --force --arch aarch64 "$KPKG" && { rc=0; break; } || rc=$?
	tail -n 40 "$WORK/log.txt" | grep -q "fetch failed" || break
	echo "::warning::kernel download failed (attempt $try), retrying"; sleep 30
done
if [ "$rc" -ne 0 ]; then
	tail -n 400 "$WORK/log.txt" > "$CHEIP_OUT/kernel-build-error.txt"
	grep -E "error|Error|ERROR" "$WORK/log.txt" | tail -n 20 | while IFS= read -r l; do echo "::error::${l:0:300}"; done
	exit 2
fi
KAPKF="$(find "$WORK/packages" -name "$KPKG-*.apk" | sort | tail -1)"
mkdir -p /tmp/kcheck && tar -xzif "$KAPKF" -C /tmp/kcheck 2>/dev/null || true
# pmbootstrap removes the kernel build directory after packaging: check what
# matters in the package itself (built-in list and module files)
BUILTIN="$(find /tmp/kcheck -name modules.builtin | head -1)"
{
	echo "# built in (modules.builtin)"
	grep -E "ufs|qmp|rmi4|drm/msm|panel" "$BUILTIN" 2>/dev/null
	echo "# modules"
	find /tmp/kcheck -path "*drivers/gpu/drm/panel/*" -name "*ams641rw01*" -o -path "*rmi4*" -name "*.ko*"
} > "$CHEIP_OUT/kernel-check.txt"
for need in "ufs/core" "ufs-qcom" "phy-qcom-qmp-ufs" "rmi4/rmi_core" "rmi4/rmi_i2c" "drm/msm/msm"; do
	grep -q "$need" "$BUILTIN" || { echo "::error::kernel lacks $need built in (see kernel-check.txt)"; exit 2; }
done
find /tmp/kcheck -name "panel-samsung-ams641rw01.ko*" | grep -q . || { echo "::error::panel-samsung-ams641rw01 module missing"; exit 2; }
note "kernel package has UFS, RMI4 touch, msm DRM built in and the AMS641RW01 panel module"
# the speaker amplifier's module on its own too: it loads into the kernel the
# phone already runs (same version, no modversions), without a reinstall
find /tmp/kcheck -name "snd-soc-tfa989x.ko*" -exec cp {} "$CHEIP_OUT/" \; 2>/dev/null || true
find /tmp/kcheck \( -name "oppo-project.ko*" -o -name "rmtfs-uio.ko*" -o -name "uio.ko*" \) -exec cp {} "$CHEIP_OUT/" \; 2>/dev/null || true
# Device tree sources of exactly this kernel, from the source archive
# pmbootstrap downloaded, so a DTB-only change can be swapped into
# boot.img in minutes without a build
KTAR="$(ls "$WORK"/cache_distfiles/linux-sdm670-v*.tar.gz 2>/dev/null | head -1)"
if [ -n "$KTAR" ]; then
	rm -rf /tmp/kdts && mkdir -p /tmp/kdts
	tar -C /tmp/kdts --strip-components=1 -xzf "$KTAR" \
		--wildcards '*/arch/arm64/boot/dts/qcom' '*/include/dt-bindings' \
		'*/scripts/dtc/include-prefixes' '*/include/uapi/linux/input-event-codes.h' \
		'*/drivers/input/misc/qcom-spmi-haptics.c' \
		'*/sound/soc/qcom' '*/sound/soc/codecs/tfa989x.c' \
		'*/sound/soc/codecs/msm8916-wcd-*.c' 2>/dev/null || true
	# and the kernel config, to see which sound drivers are built
	cp "$KCONF" /tmp/kdts/kernel-config 2>/dev/null || true
	tar -C /tmp/kdts -cJf "$CHEIP_OUT/dts-tree.tar.xz" . && note "dts-tree.tar.xz saved ($(du -h "$CHEIP_OUT/dts-tree.tar.xz" | cut -f1))"
else
	echo "::warning::kernel source archive not found in cache_distfiles, no dts-tree.tar.xz"
fi
if find /tmp/kcheck -name "$DTB.dtb" | grep -q .; then
	note "kernel built: $(basename "$KAPKF") contains $DTB.dtb"
else
	echo "::error::$(basename "$KAPKF") has no $DTB.dtb"; exit 2
fi

# --- 3b. Cheip OS shell, when the "shell" job built it (CHEIP_SHELL_BIN)
EXTRA=""
if [ -n "${CHEIP_SHELL_BIN:-}" ] && [ -s "$CHEIP_SHELL_BIN" ]; then
	SP="$APORTS/device/testing/cheip-shell-rmx1921"
	rm -rf "$SP" && mkdir -p "$SP"
	cp "$DEVICE_DIR"/cheip/* "$SP/"
	cp "$CHEIP_SHELL_BIN" "$SP/cheip-shell"
	# SIM and VoLTE: never package a system without them (12/2026: a new
	# install lost the hand-installed files and the SIM stopped working)
	for f in rmtfs-realme 81voltd; do
		[ -s "${CHEIP_MODEM_BIN:-modem-bin}/$f" ] || { echo "::error::$f is missing (modem job)"; exit 5; }
		cp "${CHEIP_MODEM_BIN:-modem-bin}/$f" "$SP/$f"
	done
	cp "$DEVICE_DIR/volte/rmtfs-realme.conf" "$SP/"
	# a new package release for every CI run, so apk upgrades an installed
	# phone with the package on its own
	sed -i "s/^pkgrel=.*/pkgrel=${GITHUB_RUN_NUMBER:-0}/" "$SP/APKBUILD"
	cp "$DEVICE_DIR/../../system/cheip-session" "$SP/cheip-session"
	# abuild traces the binary's libraries only if they are installed in the
	# build root: list them (from its ELF header) as makedepends
	NEEDED="$(readelf -d "$CHEIP_SHELL_BIN" "$SP/rmtfs-realme" "$SP/81voltd" | sed -n 's/.*Shared library: \[\(.*\)\]/\1/p' | sort -u | tr '\n' ' ')"
	echo "$NEEDED" | tr ' ' '\n' > "$CHEIP_OUT/shell-needed.txt"
	MD="$(for l in $NEEDED; do printf 'so:%s ' "$l"; done)"
	sed -i "s|^makedepends=.*|makedepends=\"$MD\"|" "$SP/APKBUILD"
	note "shell links: $NEEDED"
	pmbootstrap checksum cheip-shell-rmx1921
	# twice: when Alpine's cross compiler is newer than its finished package,
	# pmbootstrap builds it in the middle of ours and its clean-up then takes
	# our build folder away (build 104). The second time the compiler is there
	pmbootstrap build --force --arch aarch64 cheip-shell-rmx1921 || {
		echo "::warning::cheip-shell-rmx1921 did not package, second try"
		pmbootstrap shutdown || true
		pmbootstrap build --force --arch aarch64 cheip-shell-rmx1921; } || {
		tail -n 200 "$WORK/log.txt" > "$CHEIP_OUT/shell-package-error.txt"
		echo "::error::cheip-shell-rmx1921 did not package"; exit 5; }
	EXTRA="--add cheip-shell-rmx1921"
	# the package on its own too: interface updates go onto the phone with
	# apk over the cable, without reinstalling (Wi-Fi and settings stay)
	cp "$WORK"/packages/*/aarch64/cheip-shell-rmx1921-*.apk "$CHEIP_OUT/" 2>/dev/null || true
	note "Cheip OS shell added: $(file -b "$CHEIP_SHELL_BIN" | cut -c1-80)"
else
	echo "::warning::no aarch64 Cheip OS shell: console image only"
fi

pmbootstrap -y install --password cheip $EXTRA || {
	tail -n 300 "$WORK/log.txt" > "$CHEIP_OUT/install-error.txt"
	grep -iE "error|fail|not found|missing" "$WORK/log.txt" | tail -n 15 | while IFS= read -r l; do echo "::error::install: ${l:0:300}"; done
	exit 3; }

# --- 4. results
rm -rf /tmp/pmos-export && pmbootstrap export /tmp/pmos-export
ls -la /tmp/pmos-export
cp -L /tmp/pmos-export/boot.img "$CHEIP_OUT/boot.img"
# The boot.img header carries an Android version and security patch level.
# mkbootimg leaves them at 0; set them like OrangeFox does (127.0.0, 2127-12),
# the highest values, so the security chip never sees a downgrade.
python3 - "$CHEIP_OUT/boot.img" <<'PY'
import struct, sys
p = sys.argv[1]
b = bytearray(open(p, 'rb').read())
assert b[:8] == b'ANDROID!'
v = (((127 << 14) | (0 << 7) | 0) << 11) | (((2127 - 2000) << 4) | 12)
struct.pack_into('<I', b, 44, v)
open(p, 'wb').write(b)
print('os_version/patch level set to %#x' % v)
PY
for f in /tmp/pmos-export/*.img; do
	case "$(basename "$f")" in boot.img) ;; *) cp -L "$f" "$CHEIP_OUT/rootfs-realme-rmx1921.img" ;; esac
done
DTBF="$(sudo find "$WORK"/chroot_rootfs_realme-rmx1921/boot -name "$DTB.dtb" 2>/dev/null | head -1)"
[ -n "$DTBF" ] && sudo cp "$DTBF" "$CHEIP_OUT/$DTB.dtb"
# The two things the realme bootloader needs, or it stays in fastboot
for need in "oppo,prjversion" "realme-overlay-sink" "__symbols__"; do
	sudo grep -qa "$need" "$CHEIP_OUT/$DTB.dtb" || { echo "::error::$DTB.dtb lacks $need"; exit 4; }
done
note "DTB has oppo,prjversion and the dtbo parking area"
sudo chown -R "$(id -u):$(id -g)" "$CHEIP_OUT"
[ -f "$CHEIP_OUT/rootfs-realme-rmx1921.img" ] && xz -T0 -6 "$CHEIP_OUT/rootfs-realme-rmx1921.img"

# boot.img header, so the layout can be checked against the stock one
python3 - "$CHEIP_OUT/boot.img" <<'PY' | tee "$CHEIP_OUT/boot-img-info.txt"
import struct, sys
b = open(sys.argv[1], 'rb').read(4096)
magic, ks, ka, rs, ra, ss, sa, ta, ps, hv = struct.unpack_from('<8s9I', b, 0)
print(f"magic={magic} header_version={hv} pagesize={ps}")
print(f"kernel_size={ks} kernel_addr={ka:#x} ramdisk_size={rs} ramdisk_addr={ra:#x} tags_addr={ta:#x}")
print("cmdline:", (b[64:576].rstrip(b'\0') + b[608:1632].rstrip(b'\0')).decode())
PY
( cd "$CHEIP_OUT" && sha256sum boot.img "$DTB.dtb" > SHA256SUMS 2>/dev/null || true )
ls -la "$CHEIP_OUT"
note "boot.img $(stat -c %s "$CHEIP_OUT/boot.img") bytes"
