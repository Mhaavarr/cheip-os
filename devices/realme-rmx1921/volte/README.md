# realme XT: VoLTE

Jio (the owner's network) is LTE only and refuses phones without VoLTE
(registration reject cause 15). The modem has its own IMS stack; on mainline
Linux it needs the host to answer its IMS Data service requests, which is
what 81voltd does (postmarketOS, by the sdm670 Pixel 3a maintainer).
The workflow realme-rmx1921-volte.yml builds it for the phone.
- 81voltd 1.2.0 needs qrtr-dev (libqrtr) to build.
