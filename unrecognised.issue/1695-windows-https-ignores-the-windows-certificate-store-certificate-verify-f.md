# #1695 Windows: HTTPS ignores the Windows certificate store (CERTIFICATE_VERIFY_FAILED behind TLS-inspecting AV/proxy)

**Verdict:** UNRECOGNISED - platform feature

The Windows build uses rustls and does not read the Windows certificate store. Integrating the platform trust store is a new platform feature.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1695
