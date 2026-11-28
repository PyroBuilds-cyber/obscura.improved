# #936 UA stylesheet has no rules for small/big/sub/sup, code/kbd/samp/pre, blockquote, mark, u/ins, s/del/strike or q (and font-size: smaller|larger is unimplemented)

**Verdict:** UNRECOGNISED - CSS coverage feature

The UA stylesheet lacks default rules for small/big/sub/sup, code/kbd/samp/pre, blockquote, mark, u/ins, s/del/strike, q and font-size smaller/larger. This is incomplete default-style coverage, a feature gap rather than one broken behavior.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/936
