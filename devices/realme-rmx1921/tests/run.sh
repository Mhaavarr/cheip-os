#!/bin/sh
# Tests of the realme XT's scripts on any computer: sh devices/realme-rmx1921/tests/run.sh
# Nothing here touches a phone: a folder stands in for its file system.
D=$(cd "$(dirname "$0")/.." && pwd); T=$(mktemp -d); bad=0
ok() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: wanted '$3', got '$2'"; bad=1; fi; }

for f in "$D"/cheip/* "$D"/pmos/* "$D"/build.sh; do
	head -n 1 "$f" 2>/dev/null | grep -qE '^#!/bin/(ba)?sh' || continue
	case "$(head -n 1 "$f")" in *bash*) c=bash ;; *) c=sh ;; esac
	$c -n "$f" && r=fine || r=broken
	ok "syntax ${f##*/}" "$r" fine
done
# every file the package installs is in its source list, and the other way
for f in $(sed -n '/^source="/,/"$/p' "$D/cheip/APKBUILD" | tr -d '"' | sed 's/^source=//'); do
	case "$f" in cheip-shell | cheip-session | rmtfs-realme | 81voltd | rmtfs-realme.conf) continue ;; esac
	[ -f "$D/cheip/$f" ] && r=there || r=missing
	ok "package file $f" "$r" there
	grep -q "\"\$srcdir\"/$f " "$D/cheip/APKBUILD" && r=yes || r=no
	ok "package installs $f" "$r" yes
done

# --- radio board
radio() { # project modem operator -> arguments of rmtfs-realme
	rm -f "$T/run/cheip-radio"; mkdir -p "$T/proc/oppoVersion" "$T/run" "$T/etc/cheip" "$T/usr/bin"
	for x in "prjName $1" "modemType $2" "operatorName $3"; do set -- $x; echo "${2:-}" > "$T/proc/oppoVersion/$1"; done
	printf '#!/bin/sh\necho "ARGS $* ID=${RMTFS_REALME_FULL_ID:-none}"\n' > "$T/usr/bin/rmtfs-realme"; chmod +x "$T/usr/bin/rmtfs-realme"
	CHEIP_ROOT="$T" sh "$D/cheip/realme-rmtfs" 2>/dev/null | sed -n 's/^ARGS //p'
}
ok "known phone" "$(radio 19651 11 31)" "-r -P -s -R 27 ID=none"
ok "another region: no foreign radio data" "$(radio 19651 12 40)" "-r -P -s ID=none"
ok "another model" "$(radio 18621 11 31)" "-r -P -s ID=none"
ok "numbers not readable" "$(radio)" "-r -P -s ID=none"
echo "RMTFS_REALME_SVN=14" > "$T/etc/cheip/realme-nv.env"
ok "installed by hand earlier, numbers not readable" "$(radio)" "-r -P -s -R 27 ID=none"
: > "$T/etc/cheip/realme-nv.env"
echo 9 > "$T/etc/cheip/rf-board"
ok "board chosen by hand" "$(radio 19651 12 40)" "-r -P -s -R 9 ID=none"
: > "$T/etc/cheip/rf-board"
mkdir -p "$T/run/msm-firmware-loader/mnt/vendor"
echo "ro.build.display.full_id=RMX1921_11_C.14_210724_00000000" > "$T/run/msm-firmware-loader/mnt/vendor/build.prop"
ok "build id from the stock Android" "$(radio 19651 11 31)" "-r -P -s -R 27 ID=RMX1921_11_C.14_210724_00000000"
echo 'ro.build.display.full_id=RMX1921;reboot' > "$T/run/msm-firmware-loader/mnt/vendor/build.prop"
ok "a strange build id is not used" "$(radio 19651 11 31)" "-r -P -s -R 27 ID=none"
grep -qiE "imei|[0-9]{8,}" "$T/run/cheip-radio" && r=yes || r=no
ok "no private number in the report" "$r" no

# --- SSH over the cable only: real packets, where the computer allows it
if [ "$(id -u)" = 0 ] && command -v nft >/dev/null && command -v ip >/dev/null && unshare -n true 2>/dev/null; then
	r=$(unshare -n sh "$D/tests/ssh-firewall.sh" "$D/cheip/40-cheip-ssh.nft" 2>&1)
	ok "SSH: open on the cable, closed on Wi-Fi, web still open" "$r" "usb0:22=open wlan0:22=closed wlan0:80=open"
else
	echo "skip SSH firewall with real packets (needs root, nft and ip)"
fi

# --- the computer password
mkdir -p "$T/bin"; printf '#!/bin/sh\ncat > "%s/set"\n' "$T" > "$T/bin/chpasswd"; chmod +x "$T/bin/chpasswd"
sed "s#/var/lib/cheip#$T/lib#g" "$D/cheip/cheip-helper" > "$T/helper"
p=$(PATH="$T/bin:$PATH" sh "$T/helper" password new); q=$(PATH="$T/bin:$PATH" sh "$T/helper" password new)
ok "password form" "$(echo "$p" | grep -cE '^[a-z2-9]{4}-[a-z2-9]{4}-[a-z2-9]{4}$')" 1
ok "password given to the system" "$(cat "$T/set")" "user:$q"
[ "$p" != "$q" ] && r=yes || r=no
ok "every password is new" "$r" yes
PATH="$T/bin:$PATH" sh "$T/helper" password "mine" >/dev/null 2>&1; ok "no password on the command line" "$?" 2

find "$T" -type f -delete; [ $bad = 0 ] && echo "ALL OK" || { echo "SOME FAILED"; exit 1; }
