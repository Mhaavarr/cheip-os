# Held back

Patches here are kept but not applied: `build.sh` only takes `kernel/0*.patch`.

- `0019-arm64-dts-qcom-realme-rmx1921-add-the-main-camera.patch`: with it the
  phone stops after the realme logo, before the initramfs brings up USB
  networking (21 Dec 2026, build of a9bdab5). The same kernel with the device
  tree from before this patch boots. The patch adds three fixed regulators on
  TLMM 27, 29 and 41, a second CCI pin group and the S5KGW1 node. Until the
  part that stops the boot is found, the main camera stays off and the
  S5KGW1 driver (0018) is built but has nothing to bind to.
