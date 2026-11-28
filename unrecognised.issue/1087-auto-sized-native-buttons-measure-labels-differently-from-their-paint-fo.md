# #1087 Auto-sized native buttons measure labels differently from their paint font

**Verdict:** UNRECOGNISED - native control metrics feature

Auto-sized native buttons measure labels with the text heuristic rather than the paint font. Correcting that needs real font metrics for native controls, a feature and design change rather than a narrow bug.

**Evidence:** Not reproducible on this checkout: native button widths track the font family (monospace 108px vs serif 154px for the same label), so labels are not measured with a fixed heuristic.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1087
