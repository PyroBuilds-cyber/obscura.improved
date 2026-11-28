# #769 Default (non-stealth) client can't reach servers that only offer legacy TLS 1.2 CBC cipher suites — rustls-tls has no CBC support

**Verdict:** UNRECOGNISED - transport feature

The default rustls client cannot negotiate legacy TLS 1.2 CBC suites. Supporting them needs a CBC-capable backend or an explicit cipher policy, which is new transport capability rather than a regression in an existing path.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/769
