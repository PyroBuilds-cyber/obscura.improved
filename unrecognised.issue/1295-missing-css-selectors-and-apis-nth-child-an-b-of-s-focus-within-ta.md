# #1295: Missing CSS selectors and APIs: :nth-child(An+B of S), :focus-within, :target, CSS.registerProperty, streaming TextDecoder

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1295
- State when audited: open
- Classification: **feature request (CSS/encoding capability coverage)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The report lists five capabilities that do not exist: the `of S` selector argument, `:focus-within`, `:target`, `CSS.registerProperty`, and streaming UTF-8 decoding. Selectors that are not implemented match nothing and the API is missing, but no implemented selector or decoder is producing a wrong result. This is a coverage request (the report names the corresponding Lexbench checks) rather than a regression.

## Evidence

- The issue's table shows `null`/`0`/`undefined`/missing-function results against Chrome's values.
- Basic `:has()`, `cssRules`, constructable stylesheets and non-streaming encoders already work, per the report.
- No documentation claims the five missing capabilities.

## What would change this verdict

A documented support matrix that includes these capabilities, or a regression in an implemented
selector/API. The five items remain valid feature work.
