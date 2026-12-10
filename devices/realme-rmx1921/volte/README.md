# realme XT: VoLTE

Jio (the owner's network) is LTE only and refuses phones without VoLTE
(registration reject cause 15). The modem has its own IMS stack; on mainline
Linux it needs the host to answer its IMS Data service requests, which is
what 81voltd does (postmarketOS, by the sdm670 Pixel 3a maintainer).
The workflow realme-rmx1921-volte.yml builds it for the phone.
- 81voltd 1.2.0 needs qrtr-dev (libqrtr) to build.
- The modem has no IMEI (DMS get IDs: missing): rmtfs could not serve its
  NV backup, '/oppo/oem_partion' maps to 'oem_stanvbk' (OnePlus naming) while
  realme calls it 'oppostanvbk' (also 'oppodycnvbk'). rmtfs-realme-nv.patch
  adds the realme names; the build runs rmtfs read-only (-r) as before.
- Tried 10/12: serving oppostanvbk for '/oppo/oem_partion' (read-only)
  makes the modem crash at start ("SFR Init: wdog or kernel error
  suspected", crash loop). Reverted on the phone. The stock rmt_storage
  treats '/oppo/oem_partion' specially (oppo_cnv super block, board id
  redirects, reserve1), so it is not a plain copy of oppostanvbk. The
  plain '/oppo/oppostanvbk' and '/oppo/oppodycnvbk' paths in the patch are
  not requested by this modem. Next: find what stock rmt_storage returns
  for '/oppo/oem_partion' (vendor/bin/rmt_storage) and where the IMEI lives.
- 81voltd 1.2.0 runs and answers the modem's IMS Data service (messages 35,
  46, 52); no start-connection request yet, the modem never registers.
- 10/12 evening: realme's rmt_storage RUNS on mainline. Read-only stock
  Android (system partition + runtime APEX + vendor) in a chroot,
  libcheipprop for properties, rmtfs-uio + oppo-project modules
  (/proc/oppoVersion: project 19651, modem 11, operator 31, pcb 4). It
  registers its service and serves the modem exactly like stock (open fs1,
  fs2, fsg, fsc; reads), on loop copies of the partitions. The modem then
  hits 'fatal error without message' and crash-loops (it had crashed many
  times before this attempt; a clean boot test is still to do). Reverted to
  rmtfs; the phone did not come back on USB after that restart.

## Test 47 + RFSA results (2026-12-10)

- Test 47 DT adds realme's 1 MB `oembackup` buffer (client 4) at 0xfc403000 with guard pages.
  Boots fine; `/sys/class/rmtfs/qcom_rmtfs_mem4` present; modem behaves as before under Linux rmtfs.
- rmtfs-uio now exposes both buffers: uio0 "rmtfs" (client 1), uio1 "oembackup" (client 4).
- cheip-rfsa (QMI 0x1c, get_buff_addr): the modem DOES query it, but only for client 1
  (2 MB, answered 0xfc201000), never client 4. With the answer the modem gets further,
  rmtfs logs "failed to read sector 1", and the modem crash-loops (28 fatal errors in 2 min).
  Service disabled again; modem recovered. Note: libqrtr sockets are non-blocking, so the
  server needs poll() (fixed).
- realme rmt_storage in the chroot now opens /dev/uio0 and /dev/uio1 plus the loop copies,
  but still exits with status 1 repeatedly and the modem crashes (16 in 45 s). Reverted to rmtfs.
- Still no IMEI from DMS. Jio registration stays "searching".
