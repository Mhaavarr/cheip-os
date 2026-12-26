# Feature matrix: realme XT

WORKING means seen working **on the phone**, on one unit (4 GB, 64 GB, replacement
display). Code that exists, compiles or passes a test on a computer is not enough.
Classes: WORKING, PARTIALLY WORKING, BROKEN, NOT IMPLEMENTED, BLOCKED, and
NOT VERIFIED (code or driver is there, never tried on the phone).

## Phone hardware

| Feature | Class | Evidence, and what is missing |
|---|---|---|
| Start | WORKING | build 103: system running, no failed service, no shell crash |
| Storage (UFS) | WORKING | 43 GB free; other makers and sizes not verified |
| Display, GPU | WORKING | the shell draws on the Adreno; highest clocks left out |
| Touch | WORKING | replacement display only; original display NOT VERIFIED |
| Volume keys, vibration, flashlight | WORKING | 8 Dec |
| Battery reading | WORKING | percentage, voltage, temperature |
| Charging | PARTIALLY WORKING | 1.41 A from USB at 2 %; wall charger not measured |
| VOOC | NOT IMPLEMENTED | pins and chip known; safety cut-offs come first |
| Wi-Fi | WORKING | the address changes at each start |
| Bluetooth | NOT VERIFIED | adapter present, no device paired |
| SIM, 4G, mobile data | WORKING | Jio, 12-13 Dec; not tried since, the SIM is out |
| Calls (VoLTE) | PARTIALLY WORKING | incoming call and earpiece both ways, 12-13 Dec; other cases not verified |
| Loudspeaker | PARTIALLY WORKING | worked by script; from a finished build NOT VERIFIED |
| SMS | NOT VERIFIED | |
| Ultra-wide camera | PARTIALLY WORKING | took photos; video quality not verified |
| Main camera | BLOCKED | patch 0019 stops the start (21 Dec); needs one flash per attempt |
| Front, depth and macro cameras | NOT IMPLEMENTED | |
| Auto-rotate, compass | WORKING | accelerometer and magnetometer, 15 Dec |
| Light, proximity | BROKEN | the sensor processor does not offer them reliably |
| Fingerprint | NOT IMPLEMENTED | |
| GPS | NOT VERIFIED | switch is there, no position ever seen |
| Suspend | NOT IMPLEMENTED | |
| Headset, microSD, file transfer (MTP), hotspot | NOT VERIFIED | |

## System

| Feature | Class | Evidence, and what is missing |
|---|---|---|
| Clock from the network | WORKING | build 103 |
| Android apps | WORKING | set up on the phone, starts in 30-45 s; VLC opened |
| Windows an Android app opens | WORKING | build 102: permission page came to the front |
| Android permissions | PARTIALLY WORKING | saved, but VLC noticed only after a restart |
| Android speed | NOT VERIFIED | GPU path on (seen in build 103's log), speed not measured |
| Own computer password | NOT VERIFIED | new; passes the script tests only |
| Radio board from the phone's numbers | PARTIALLY WORKING | build 103: 19651/11/31 read, board 27 chosen, modem runs, Wi-Fi up; with a SIM NOT VERIFIED |
| SSH closed on Wi-Fi | NOT VERIFIED | new; passes a test with real connections on a computer |
| Installer, backup, way back | NOT IMPLEMENTED | |
| Updates from Settings | NOT IMPLEMENTED | on this phone, no package source |
| Disk encryption | NOT IMPLEMENTED | |

## Tiles interface

| Feature | Class | Evidence, and what is missing |
|---|---|---|
| Sixteen designs, light and dark | PARTIALLY WORKING | pictures compared with the prototype; not every design seen on the phone |
| Home, clock, calculator, phone, messages, music, notes, settings, weather, calendar | PARTIALLY WORKING | in the build; no button-by-button test on the phone |
| Music favourites and Next, Notes search, browser stories | NOT IMPLEMENTED | in the prototype |
| Camera, Files, open chat, open note in the Tiles look | NOT IMPLEMENTED | they open in the old look |
