# #1650 Text measurement fabricates widths (chars × 0.4286em) regardless of font; content-sized controls get wrong geometry and hit-testing breaks

**Verdict:** UNRECOGNISED - design limitation / feature

Text measurement uses a characters-times-0.4286em heuristic. Real per-font metrics and shaping are a known design limitation of the CPU text path, not a narrow regression.

**Evidence:** Not reproducible on this checkout: span widths differ by font (monospace 96px vs serif 142px for ten M at 16px), so text measurement is not the fixed 0.4286em heuristic.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1650
