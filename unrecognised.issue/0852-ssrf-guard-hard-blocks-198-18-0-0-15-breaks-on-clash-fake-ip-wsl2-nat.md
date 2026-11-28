# #852 SSRF guard hard-blocks 198.18.0.0/15, breaks on Clash fake-ip / WSL2 NAT

**Verdict:** UNRECOGNISED - security policy / expected behavior

198.18.0.0/15 is blocked deliberately alongside the other non-public ranges, and --allow-private-network is the documented escape hatch. Changing the default would weaken the SSRF guard, so this is a policy request, not a defect.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/852
