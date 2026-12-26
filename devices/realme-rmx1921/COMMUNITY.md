# Cheip OS for every realme XT

The port was made and tested on **one** phone: 4 GB RAM, 64 GB Samsung UFS,
project 19651 and a replacement display. This is the list of what must be true
before other owners install it. A fix counts only when it is in the image, not
in a script for one phone.

Rules
- Nothing taken from one phone is built in or assumed: read it on the phone, or
  handle its absence.
- "Works" names the hardware it was seen on. Everything else is "not tested".
- persist, modemst1, modemst2, fsg, fsc and the oppo NV partitions (IMEI,
  calibration) are only ever read.
- No vendor files, serial numbers or IMEI data in git, images or reports.

## Must be done before anyone else installs it

| # | What | Today | Needed |
|---|---|---|---|
| 1 | Touch with the original display | only a replacement display was tested; the driver should leave the original controller alone (patches 0002, 0003) | a test on a phone with its first display |
| 2 | SIM values of the phone | optional; FULL_ID is read from the stock build.prop if it is still on the phone (`realme-rmtfs`) | a SIM test without the hand-written values |
| 3 | Radio board | chosen from project, modem and operator number; only 19651/11/31 is in the list, any other phone gets no SIM data (`/run/cheip-radio` says so) | a test on this phone, and the numbers of other regions from their owners |
| 4 | Password | every image has the login `user` / `cheip`, with SSH over USB (closed on Wi-Fi from build 105 on); Settings, Connected devices, can make an own one | the owner's own password at the first start; SSH off until asked for |
| 5 | Way back | written in the README only | backup of boot, dtbo, vbmeta and the IMEI partitions before the first flash, and a tested way back to Android |
| 6 | Installer | separate files flashed by hand | one download that checks model, project, unlocked bootloader and checksums, and says that userdata is erased |
| 7 | Updates | a package copied over USB; no repository on the phone | signed updates from Settings, with the previous version kept |

## Should follow

- Wi-Fi: the board file name is fixed (`bdwlan_19651.bin`); say so on screen when a phone has another one.
- Storage from other makers, 6 and 8 GB RAM, 128 GB: not tested.
- First start: language, time zone and automatic time asked for.
- Android apps: a permission allowed in Android's Settings was stored, but VLC
  kept asking until it was started again (25 Dec 2026). Find out why on a clean
  installation; never grant permissions behind the owner's back.
- Android picture speed (CHEIP_RENDERER): not measured yet.
- Main camera (patch 0019 held back), VOOC, suspend.

## Hardware seen working

| Display | Storage | RAM | Region / board | By |
|---|---|---|---|---|
| replacement (third-party S3706B) | Samsung KM5H7001DM 64 GB | 4 GB | W_G_L_19651 | Mhaavarr |
