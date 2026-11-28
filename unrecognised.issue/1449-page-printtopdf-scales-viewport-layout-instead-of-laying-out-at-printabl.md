# #1449 Page.printToPDF scales viewport layout instead of laying out at printable width

**Verdict:** UNRECOGNISED - PDF feature

printToPDF lays out at the viewport and scales, rather than reflowing at printable width. True print layout is a new pagination and layout path.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1449
