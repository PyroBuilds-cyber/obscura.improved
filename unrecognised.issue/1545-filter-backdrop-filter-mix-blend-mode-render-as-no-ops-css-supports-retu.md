# #1545 filter / backdrop-filter / mix-blend-mode render as no-ops; CSS.supports returns false for them

**Verdict:** UNRECOGNISED - CSS filter feature

filter, backdrop-filter and mix-blend-mode parse but render as no-ops, and CSS.supports returns false. A filter and compositing pipeline is a rendering feature.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1545
