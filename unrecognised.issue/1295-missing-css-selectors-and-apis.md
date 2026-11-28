# #1295 — Missing CSS selectors and APIs

Verdict: UNRECOGNISED.

The report bundles several independent requests: `:nth-child(An+B of S)`, `:focus-within`, `:target`, `CSS.registerProperty`, and streaming `TextDecoder`. These are feature additions rather than one reproducible defect. The checkout has partial selector support and separate `TextDecoder` behavior, so no single code path can be marked fixed or broken by this report.

No implementation or test is claimed for this issue in this pass.
