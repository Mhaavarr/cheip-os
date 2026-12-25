# Development plan

Order: safe for every owner first, then daily use, then extras. One change per
restart on a phone. Done means seen on a phone and moved to WORKING in
[FEATURE_MATRIX.md](FEATURE_MATRIX.md).

| # | Step | Needs | State |
|---|---|---|---|
| 1 | Radio board from the phone's own numbers | install, then a SIM | code and tests done |
| 2 | Own computer password in Settings | install | code and tests done |
| 3 | Measure Android speed, find the permission cause | phone on USB, VLC playing | next |
| 4 | Read-only hardware report for other owners | nothing | next |
| 5 | Backup of boot, dtbo, vbmeta, vendor numbers and IMEI partitions, kept by the owner; written way back | a phone on Android | planned |
| 6 | Installer that checks model, project, bootloader and checksums | 4 and 5 | planned |
| 7 | First start asks for language, time zone, password | 2 | planned |
| 8 | Signed updates with the previous version kept | a place to host them, a signing key | planned |
| 9 | Original display test | an owner with an original display | BLOCKED |
| 10 | Remaining Tiles pages (Camera, Files, chat, note) | nothing | planned |
| 11 | Suspend | many restarts | planned |
| 12 | Main camera: find which part of patch 0019 stops the start | one approved flash per attempt | planned |
| 13 | Wall charging log, then VOOC with cut-offs | original charger, owner beside it | planned |
| 14 | Light, proximity, GPS, fingerprint | research | planned |

A failure that survives three different attempts is written down here and left.
