# Test plan

## On a computer, before every push

| Test | Command | Last result (25 Dec 2026) |
|---|---|---|
| App logic | `cd shell && cargo test -j1 --no-default-features --features screens --lib` | 77 passed, 0 failed, 1 ignored |
| Phone scripts | `sh devices/realme-rmx1921/tests/run.sh` | 88 passed, 0 failed (one needs root, nft and ip; skipped elsewhere) |
| Device folder | `python3 tools/device_check.py devices/realme-rmx1921` | ok |
| Screens | `cargo run --features screens --bin cheip-screens`, compare with the prototype | by eye |

The script tests also run at the start of every image build.

## On the phone, read only

`phone-check` on the owner's PC: failed services, restarts of the shell, Wi-Fi,
clock, battery, Android. No IMEI, numbers, Wi-Fi names or messages in a report.
Never read `/sys/kernel/debug/gpio` or the pinctrl pin lists: it froze the phone.

## By hand (nobody else can do these)

| Test | Result |
|---|---|
| Every tile and button of one design, then a look at the other fifteen | NOT VERIFIED |
| Loudspeaker, microphone, headset | NOT VERIFIED |
| Outgoing and incoming call, SMS, mobile data on the newest build | NOT VERIFIED (SIM out) |
| Bluetooth headphones, hotspot, microSD, file transfer | NOT VERIFIED |
| Ten restarts in a row; one night on battery | NOT VERIFIED |
| Everything on a second realme XT with an original display | NOT VERIFIED |
