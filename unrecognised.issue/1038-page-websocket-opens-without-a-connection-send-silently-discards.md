# #1038 page `WebSocket` opens without a connection; `send()` silently discards

**Verdict:** UNRECOGNISED - feature request (WebSocket)

The in-page WebSocket constructor is a stub that fakes open and drops frames. A working socket needs a network WebSocket client; the report asks for that missing platform API.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1038
