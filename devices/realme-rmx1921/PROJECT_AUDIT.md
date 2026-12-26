# Project audit: Cheip OS on the realme XT

Date: 25 Dec 2026. Base: build 102 (`4ac9778`) and the changes after it.
What it rests on: the source, the build history on GitHub, reports read from
**one** phone (4 GB RAM, Samsung 64 GB UFS, replacement display, board
W_G_L_19651). Feature by feature: [FEATURE_MATRIX.md](FEATURE_MATRIX.md).

## What this is

A Linux system (postmarketOS edge, systemd, kernel `linux-postmarketos-qcom-sdm670`)
with the Cheip OS shell in Rust and Slint. It is not an Android ROM: there is no
AOSP tree, no HAL and no SELinux policy to build. Android 13 (LineageOS 20) runs
inside it, through Waydroid, only for Android apps.

| Part | Where | Size | State |
|---|---|---|---|
| Shell, logic | `shell/src` | 54 files, 29,900 lines | compiles, 77 tests pass |
| Shell, screens | `shell/ui` | 80 files, 15,400 lines | compiles |
| Common system files | `system` | 3,600 lines | in the image |
| This phone | `devices/realme-rmx1921` | 89 files, 12,600 lines | folder check and script tests pass |
| Kernel patches and drivers | `devices/realme-rmx1921/kernel` | 19,500 lines | builds; the main camera patch is held back |

## Findings

**High: stop other owners from installing it**

1. The radio board was fixed to the board of the first phone. *Changed in this
   round: chosen from the phone's own numbers; seen working in build 103, not yet with a SIM.*
2. Every image has the same login (`user` / `cheip`), and SSH answers on the
   USB network. *Changed in this round: Settings can make an own password; the
   first start does not ask for it yet. SSH also answered over
   Wi-Fi: postmarketOS closes it on mobile data only. Closed from build 105 on;
   not tested on a phone.*
3. No installer, no backup step, no tested way back to Android.
4. No updates from the phone itself, and packages are not signed for owners
   (`--allow-untrusted`).
5. Touch was never tried with an original display.

**Medium**

6. No suspend: standby time is unknown and probably short.
7. The main camera is off: its device tree patch stops the start.
8. The disk is not encrypted. The lock screen PIN is kept as a simple hash, so
   a person with the storage can find a short PIN.
9. Android: an app (VLC) did not notice an allowed permission until restarted.
10. SIM values: whether FULL_ID, SERIAL and SVN are needed at all is unknown.

**Low**

11. 128 `unwrap()` and 51 `unsafe` in the shell: each can end the shell if its
    assumption is wrong. No crash was seen in the last phone report.
12. README and device.json described the state of 8 Dec. *Corrected in this round.*

## What was not looked at

Every line of the shell by hand, battery life, heat, long runs, and anything on
a second phone.
