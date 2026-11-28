# #1086 Input.dispatchTouchEvent reports success without dispatching events

**Verdict:** UNRECOGNISED - CDP touch feature

Input.dispatchTouchEvent acknowledges without dispatching because touch input is not implemented. This is a missing CDP input surface.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1086
