# #1245 <iframe src="javascript:..."> is never run, the frame stays empty

**Verdict:** UNRECOGNISED - feature request (javascript: iframes)

javascript: URLs in an iframe src are not executed. Supporting them requires script-URL navigation semantics for child frames.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1245
