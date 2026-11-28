# #883 DOMParser ignores XML mime types: valid XML parses as HTML with an <html> root

**Verdict:** UNRECOGNISED - feature request (XML parsing)

DOMParser handles HTML only. Parsing XML mime types needs a separate XML parser and DOM mapping; the report asks for that new parser surface.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/883
