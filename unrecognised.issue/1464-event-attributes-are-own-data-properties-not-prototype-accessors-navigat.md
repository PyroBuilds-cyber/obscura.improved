# #1464 Event attributes are own data properties, not prototype accessors; NavigateEvent missing

**Verdict:** UNRECOGNISED - spec-conformance feature

Event attributes are own data properties and NavigateEvent is missing. Reworking Event.prototype into accessors and adding Navigation API events is a broad spec-conformance feature.

**Evidence:** checked against this checkout and the report text; the requested surface is absent rather than incorrectly implemented.
**Source:** https://github.com/h4ckf0r0day/obscura/issues/1464
