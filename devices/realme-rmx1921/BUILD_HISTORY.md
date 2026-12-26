# Build history

Workflow "realme XT build" in `Mhaavarr/cheip-os`; results are kept on the branch
`ci-logs-rmx1921`. A successful build proves only that it compiles and packs.
"Cancelled" is nearly always a newer push taking over. Newest first, from build 82.

| Build | Date | Commit | Result | What |
|---|---|---|---|---|
| 104 | 2026-12-26 | `531493c` | failure | SSH only over the cable. pmbootstrap built Alpine's new cross compiler halfway and wiped the package's build folder; the step is tried twice since then |
| 103 | 2026-12-25 | `853685b` | success | radio board from the phone's own numbers, own computer password, script tests, audit and plan |
| 102 | 2026-12-25 | `4ac9778` | success | Android: a window an app opens (permission page, file picker) is show… |
| 101 | 2026-12-25 | `c62d06d` | success | realme-rmx1921: Android apps: the set up installs Waydroid, downloads… |
| 100 | 2026-12-25 | `64b9c1b` | success | Tiles: the sixteen designs of the prototype for real: colours, glass,… |
| 99 | 2026-12-25 | `3a1e3d8` | success | tiles: home layouts of the prototype; clock, calendar, weather, setti… |
| 98 | 2026-12-24 | `05b9971` | success | realme-rmx1921 build: GCC 15 C++ headers, the runner's clang cannot r… |
| 97 | 2026-12-24 | `7eaacfe` | cancelled | tiles: themes in every app; panel, lock screen, calculator, phone, me… |
| 96 | 2026-12-21 | `0ec826d` | success | shell: the sixteen Tiles themes of the prototype, Tiles home on by de… |
| 95 | 2026-12-21 | `6c99b87` | success | realme-rmx1921: hold back the main camera device tree, it stops the bo |
| 94 | 2026-12-21 | `a9bdab5` | success | shell: Tiles home gets the Collage look |
| 93 | 2026-12-17 | `9eed2f1` | success | realme-rmx1921: main camera at 16 MP |
| 92 | 2026-12-17 | `7e62518` | success | realme-rmx1921: main camera in its working 3 MP mode |
| 91 | 2026-12-17 | `e05ae43` | success | realme-rmx1921: camss: keep the VFE clock up for the main camera |
| 90 | 2026-12-17 | `e7c295a` | success | shell: Camera app lenses, zoom, gallery, timer and night mode |
| 89 | 2026-12-17 | `5a3e5ca` | cancelled | realme-rmx1921: main camera driver (S5KGW1, C-PHY), camera app fixes |
| 88 | 2026-12-16 | `3b5132f` | success | rmx1921: working Camera app (libcamera preview, photo, video, flash) |
| 87 | 2026-12-16 | `2ca4ecc` | success | rmx1921: hi846: only offer modes the lane count supports |
| 86 | 2026-12-16 | `b29db08` | success | rmx1921: hi846: do not return 1 from s_ctrl |
| 85 | 2026-12-16 | `c799c7d` | success | realme-rmx1921: dts: hi846 on 4 lanes, as the stock camera |
| 84 | 2026-12-16 | `6d36fb3` | success | realme-rmx1921: ultra-wide camera: hi846 lane check fix, 2 lanes |
| 83 | 2026-12-15 | `0d631be` | success | realme-rmx1921: dts: hi846 orientation as a number |
| 82 | 2026-12-15 | `f2ddccf` | failure | realme-rmx1921: helper, audio, Bluetooth, sensors, firewall, ultra-wi… |

Builds 1 to 81: 8 to 13 Dec 2026. Failed among them: 31 (`aa5695e`) and 60 (`96d8c5e`).

## Seen on the phone

| Build | Result |
|---|---|
| 94 | did not start: main camera device tree (patch 0019), held back in 95 |
| 100 | installed as a package; started |
| 101 | system running, no failed service, no shell crash; Android set up |
| 102 | started; Android permission page comes to the front; speed not measured |
| 103 | installed 26 Dec: system running, no failed service, Wi-Fi up, radio board chosen from the phone's numbers; Android speed not measured (VLC was not open) |
