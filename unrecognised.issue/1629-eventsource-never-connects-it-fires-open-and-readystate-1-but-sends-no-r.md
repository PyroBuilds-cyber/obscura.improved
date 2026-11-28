# #1629 EventSource never connects: it fires open and readyState 1 but sends no request and delivers no messages

**Verdict:** UNRECOGNISED - feature request (EventSource)

EventSource is a stub that fires open without connecting. A real server-sent-events client is a missing API.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1629
