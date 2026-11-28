# #1100 SVGGeometryElement.getTotalLength() not implemented (prototype chain exists, method throws)

**Verdict:** UNRECOGNISED - SVG geometry feature

SVGGeometryElement.getTotalLength() is absent. Computing path length is a new SVG geometry API, not an existing method returning a wrong value.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1100
