# #1526 TikTok: X-Bogus degrades to `1` (X-Gnarly/X-Dynosaur/msToken OK) -> API returns 200 with empty body

**Verdict:** UNRECOGNISED - site-specific anti-bot

TikTok's X-Bogus signature degrades to 1. The report depends on a live site's private signing flow and provides no self-contained reproduction, so it is not verifiable as an engine defect here.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1526
