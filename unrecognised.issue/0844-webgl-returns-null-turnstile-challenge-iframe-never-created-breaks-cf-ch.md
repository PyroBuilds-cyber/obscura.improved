# #844 WebGL returns null + Turnstile challenge iframe never created (breaks CF challenge flows)

**Verdict:** UNRECOGNISED - platform feature (WebGL)

The engine has no WebGL implementation. docs/Configure-stealth-and-proxies.md states that canvas.getContext('webgl') returns null, and the report asks for a WebGL surface plus the Turnstile flow that depends on it. That is a feature, not a narrow defect.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/844
