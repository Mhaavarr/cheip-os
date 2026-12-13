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

## 2026-12-11: what '/oppo/oem_partion' really is (IMEI) + SIM session race

- SIM: the card in slot 1 is read fine (USIM + ISIM), but cheip-sim-session ran at
  16.1 s while the modem answers QMI at ~17.9 s, so the session was never opened and
  ModemManager said "sim-missing". Opening it by hand: SIM seen (Jio, IMSI, number),
  radio on, network found, then reject cause 15. The script now waits for the card
  (up to 45 s), retries and logs (journalctl -t cheip-sim).
- The IMEI stays empty because the modem's NV backup is not served. Decoded from the
  realme rmt_storage (Infinity-X vendor, oppo_nv_client_thread): oppostanvbk and
  oppodycnvbk are "CNV" containers (super block of 7 u32: 0, version 1, 0, 0,
  sector size 512, sector count, entry count; then entries {start sector, board
  index, size, 0}). The board comes from ro.rf_version (stock: W_G_L_19651), board
  index 27 in the export table. For a read of '/oppo/oem_partion' the stock service
  builds ONE image at the start of the oembackup memory (client 4) and ignores the
  iovec addresses: 16 B header (0x5a, u32 dynamic size, u32 static size, u16 0x190),
  the board's dynamic entry, its static entry, then a 0x190 B info block (length,
  optional PCB data, build id + network serial, chip id, IMEISV software version).
- Serving the raw partition (rmtfs, or the earlier oppostanvbk mapping) copies it into
  the rmtfs memory (client 1) at the modem's iovec addresses: the modem crash-loops.
  Without it a warm modem restart is clean (tested 2026-12-11).
- rmtfs-realme-nv-image.patch: `rmtfs -R 27` builds that image read-only from both
  partitions and writes it into /dev/qcom_rmtfs_mem4; modem writes are ignored.
  Optional info values come from the environment (RMTFS_REALME_FULL_ID,
  RMTFS_REALME_SERIAL, RMTFS_REALME_SVN), so no device data is in the sources.
  Not done yet: PCB data (from opporeserve1) and the storage chip id.

## 2026-12-12: Jio registers, data and IMS bearer up

- rmtfs-realme now also fills the info block's PCB record (opporeserve1,
  0x428000, 0xb7 bytes, RSA-signed and tied to the chip id) and the chip id
  (first 4 bytes of /sys/devices/soc0/serial_number), as stock rmt_storage
  does. With that, Jio (405857) accepted the attach: registered home, LTE,
  CS+PS attached. Before, it rejected with cause 15 every time.
  `qmicli --dms-get-ids` still answers MissingArgument; that does not block.
- Mobile data failed with "Timed out waiting for link port net/qmapmux0.0":
  the udev rule only marked rmnet_ipa0. The qmapmux* links now get
  ID_MM_CANDIDATE too (77-cheip-mm-qcom-soc.rules). Then the jionet bearer
  connected and pings went out over Jio.
- After restarting 81voltd the modem asked again for the `ims` bearer, got
  an IPv6 address on qmapmux0.1, and LTE "Voice support" turned to yes.
  IMSA/IMS settings QMI answer InvalidOperation; no call placed yet.
- `rmtfs-realme.conf` here is the drop-in to make it permanent.

## 2026-12-12: call audio (internal codec, VoiceMMode1)

- Calls ring and can be answered. The voice path is the internal codec
  (LPASS digital + PM660L analog, as the Pixel 3a), DAI link VoiceMMode1
  (hw:0,4). The shell sets the mixer routes and holds hw:0,4 open.
- With the Pixel 3a voice topologies (0x10010F87 / 0x1000FFFB, custom ids
  from its ACDB calibration) the ADSP refused the session: q6cvp
  VSS_IVOCPROC_CMD_ENABLE failed with error 8, silence both ways.
- The ADSP's built-in topologies work: RX_DEFAULT 0x10F77 (69495) and
  TX_SM_ECNS 0x10F71 (69489); both directions opened without errors
  (set by hand). shell/src/voice.rs uses them since 1ab95e7.
