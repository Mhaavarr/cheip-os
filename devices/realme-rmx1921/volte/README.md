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
