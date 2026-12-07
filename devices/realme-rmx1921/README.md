# realme XT (`realme-rmx1921`)

**Work in progress: not usable yet.**

RMX1921, project 19651. Snapdragon 712 (SDM710 family, PM660 + PM660A),
4-8 GB RAM, 6.4" 1080x2340 Samsung AMS641RW01 AMOLED (DSI command mode),
Synaptics S3706 touch, WCD934x audio with a TFA98xx speaker amplifier,
UFS storage and a microSD slot.

## Where it stands

| Step | State |
|---|---|
| Bootloader unlock (realme In-Depth Test app) | done |
| Device tree: memory map, serial, USB, framebuffer, keys | written, not booted yet |
| Kernel + initramfs boot, USB networking | next |
| Display, touch, storage (UFS, microSD) | later |
| aarch64 build of the Cheip OS shell | not in the project yet |

## What's here

- [`kernel/0001-arm64-dts-qcom-add-realme-rmx1921.patch`](kernel/): the
  device tree, a new file on top of `linux-postmarketos-qcom-sdm670`
  (sdm670-mainline). The memory map is the stock one of project 19651.
- [`pmos/`](pmos/): the `device-realme-rmx1921` package and its
  `deviceinfo`. The boot image layout (header v1, 4 KiB pages, base 0x0,
  DTB appended) is copied from the stock `boot.img`.
- [`build.sh`](build.sh): builds kernel, rootfs and `boot.img` with
  pmbootstrap. Run by `.github/workflows/realme-rmx1921.yml`.

## Notes for whoever continues

- The stock bootloader applies the realme overlay from the `dtbo`
  partition on top of whatever DTB it boots. A mainline DTB may need an
  empty `dtbo`. Back up `dtbo` first.
- No UFS or SD controller in `sdm670.dtsi` yet: the first boots stop in
  the initramfs (`pmos.debug-shell`) with USB networking.
- No vendor files in this folder: firmware stays on the phone.
