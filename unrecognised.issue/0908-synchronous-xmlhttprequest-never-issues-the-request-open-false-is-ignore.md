# #908 Synchronous XMLHttpRequest never issues the request: open(..., false) is ignored and status stays 0

**Verdict:** UNRECOGNISED - feature request (synchronous XHR)

Synchronous XMLHttpRequest is not implemented, and the shim returns without issuing a blocking request. Adding blocking network I/O on the page thread is a new capability, not a narrow fix.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/908
