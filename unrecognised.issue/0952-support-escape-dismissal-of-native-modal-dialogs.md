# #952 Support Escape dismissal of native modal dialogs

**Verdict:** UNRECOGNISED - missing keyboard feature

Escape does not dismiss a native modal dialog. Dialog cancel/close machinery exists in bootstrap.js, but routing Escape to it from the input and MCP paths is a new interaction, not a regression.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/952
