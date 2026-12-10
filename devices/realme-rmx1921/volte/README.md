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
