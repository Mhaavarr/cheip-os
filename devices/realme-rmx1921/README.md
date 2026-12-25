# realme XT (`realme-rmx1921`)

**Work in progress, tested on one phone. Not ready for other owners: see
[COMMUNITY.md](COMMUNITY.md).** What works today: [FEATURE_MATRIX.md](FEATURE_MATRIX.md).

RMX1921, project 19651. Snapdragon 712 (SDM710 family, PM660 + PM660A),
4-8 GB RAM, 6.4" 1080x2340 Samsung AMS641RW01 AMOLED (DSI command mode),
Synaptics S3706 touch, WCD934x audio with a TFA98xx speaker amplifier,
UFS storage and a microSD slot.

## How the hardware was brought up (first days, 8 Dec 2026)

History and technical notes; the current state is in the feature matrix.

| Step | State |
|---|---|
| Bootloader unlock (realme In-Depth Test app) | done |
| Device tree: memory map, serial, USB, framebuffer, keys | done |
| Kernel + initramfs boot, USB networking, telnet at 172.16.42.1 | done (8 Dec 2026) |
| Internal storage (UFS, Samsung KM5H7001DM 64 GB, one lane) | done (8 Dec 2026) |
| postmarketOS from `userdata`, ssh `user@172.16.42.1` | done (8 Dec 2026) |
| microSD (stock values collected, needs a card to test) | later |
| Display: AMS641RW01 panel driver (generated, `kernel/panel/`), msm DRM console | done (8 Dec 2026) |
| Touch: Synaptics S3706 (RMI4) on i2c9 | works (replacement-display controller: register map from the devicetree, kernel patches 0002, 0003; reset after the 2.8 V supply; restarted after the display comes up). Not yet: restart after screen off/on |
| Volume keys: gpio-keys on tlmm 24 (up) and 92 (down); the PMIC RESIN line gives nothing on this phone | works (8 Dec 2026) |
| Vibration: ERM motor on PM660 haptics, direct mode, 3.0 V (kernel patch 0004) | works (8 Dec 2026) |
| Flashlight: PM660L flash channels 1+2, torch 250 mA and flash 750 mA per channel | works (8 Dec 2026), as `white:flash` |
| Battery: fuel gauge BQ27411 on i2c10 (percentage, voltage, temperature, capacity) | done (8 Dec 2026) |
| Charging: PM660 charger, 4.35 V, USB 500 mA / 1.5 A, no VOOC | driver up, USB online, holds a full battery; charging from a lower level still to be seen |
| Modem DSP (remoteproc, firmware from the phone's modem partition via msm-firmware-loader; rmtfs read-only) | runs (8 Dec 2026) |
| Wi-Fi: WCN3990 / ath10k, board file built at boot from persist/bdwlan_19651.bin | works (8 Dec 2026): connects with NetworkManager (`nmcli device wifi connect`), internet OK; MAC address random for now |
| GPU: Adreno 616 (msm a6xx, Mesa freedreno "FD615"), zap shader a615_zap.mbn from the phone, SQE/GMU from firmware-qcom-adreno-a630 | works (8 Dec 2026): kmscube draws on screen with the GPU; speed-bin 128 not in the OPP table yet, so top clocks are left out |
| Cheip OS shell: aarch64 cross-build (FemtoVG GLES on the Adreno), started by systemd as `user` on the msm DRM display (`cheip/`, job "shell" in the workflow) | first build (8 Dec 2026) |

## What's here

- [`kernel/0001-arm64-dts-qcom-add-realme-rmx1921.patch`](kernel/): the
  device tree, a new file on top of `linux-postmarketos-qcom-sdm670`
  (sdm670-mainline). The memory map is the stock one of project 19651.
- [`pmos/`](pmos/): the `device-realme-rmx1921` package and its
  `deviceinfo`. The boot image layout (header v1, 4 KiB pages, base 0x0,
  DTB appended) is copied from the stock `boot.img`.
- [`kernel/panel/`](kernel/panel/): `panel-samsung-ams641rw01.c`, the
  panel driver generated with linux-mdss-dsi-panel-driver-generator from
  the realme device tree, plus the stock "display on after the first
  frame" step. build.sh adds it to the kernel with its Kconfig entry.
- [`build.sh`](build.sh): builds kernel, rootfs and `boot.img` with
  pmbootstrap, then sets the `boot.img` header version like OrangeFox
  (127.0.0, 2127-12). Run by `.github/workflows/realme-rmx1921.yml`.
- [`tools/`](tools/): `gen-dtbo-sink.py` writes the `-dtbo-sink.dtsi` of
  the patch from `dtbo-labels.txt` (label names only).

## Installing (fastboot, the phone has no `fastboot boot`)

From one run of the workflow, take `boot.img` (artifact `realme-rmx1921-boot`)
and `rootfs-realme-rmx1921.img.xz` (artifact `realme-rmx1921-rootfs`):
both must come from the **same** run, the boot image looks for the root
partition by its UUID. Unpack the `.xz`: what is inside is an Android
sparse image that fastboot writes as it is.

    fastboot --disable-verity --disable-verification flash vbmeta vbmeta.img   # once, stock vbmeta
    fastboot flash userdata rootfs-realme-rmx1921.img                           # erases userdata
    fastboot flash boot boot.img
    fastboot reboot

The CI boot image boots the installed system: `ssh user@172.16.42.1`
(password set by the build: `cheip`; make your own in Settings, Connected
devices, Computer password). For the initramfs debug
shell (telnet 172.16.42.1), add `pmos.debug-shell` to the kernel command
line. A new kernel brings new modules: flash the rootfs of the same run too. Force restart: unplug USB, hold Volume Down +
Power for about 30 s.

Keep the **stock** `dtbo`: this bootloader refuses an empty, dummy or
erased one. On Windows, give the `18d1:d001` device the "USB Composite
Device" driver, not the Google ADB one, to get the USB network.

## Notes for whoever continues

- `fastboot boot` is not supported ("unknown command"): every test is a
  `fastboot flash`. Back up `boot`, `dtbo`, `vbmeta` and `recovery` first.
- The realme bootloader picks the base DTB by the root property
  `oppo,prjversion` (19651 for this phone), then applies a matching
  overlay from the stock `dtbo`; if that fails it stays in fastboot. The
  DTB therefore carries `/realme-overlay-sink`: a disabled stub node per
  label the overlays reference, plus `__symbols__`. 73 of 76 stock entries
  apply, those of this phone change nothing outside the sink.
- Without `clk_ignore_unused pd_ignore_unused` the display, and with it
  the console, stops at about 0.65 s.
- The stock `vbmeta` describes a 16.6 MB boot image: flash it with
  verification disabled (`fastboot --disable-verity --disable-verification
  flash vbmeta vbmeta.img`), or the bootloader reports "the current image
  have been destroyed".
- No vendor files in this folder: firmware stays on the phone.
