# #606 In the screenshot, Chinese text cannot be displayed properly

**Verdict:** UNRECOGNISED - font coverage feature

The report asks screenshot text to render Chinese glyphs. The CPU rasterizer has no system-font fallback or bundled CJK face, so this is missing font coverage rather than a broken code path. Adding hostname-specific font behavior would not be acceptable.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/606
