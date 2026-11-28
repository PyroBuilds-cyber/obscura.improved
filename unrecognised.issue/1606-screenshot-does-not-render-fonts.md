# #1606 Screenshot does not render fonts

**Verdict:** UNRECOGNISED - font coverage feature

Screenshots do not render webfonts and system fonts reliably. This is the same missing font rasterization and fallback surface as #606.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1606
