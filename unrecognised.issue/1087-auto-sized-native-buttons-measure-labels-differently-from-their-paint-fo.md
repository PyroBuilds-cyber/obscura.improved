# #1087 Auto-sized native buttons measure labels differently from their paint font

**Verdict:** UNRECOGNISED - native control metrics feature

Auto-sized native buttons measure labels with the text heuristic rather than the paint font. Correcting that needs real font metrics for native controls, a feature and design change rather than a narrow bug.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1087
