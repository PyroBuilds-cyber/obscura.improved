# #907 data: and blob: URLs are rejected for dynamic import(), module/classic scripts, and fetch()

**Verdict:** UNRECOGNISED - feature request (URL schemes)

data: and blob: URLs are not accepted by fetch, dynamic import or script loading. That is a missing URL-scheme surface; the engine currently handles network schemes only.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/907
