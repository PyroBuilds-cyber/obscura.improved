# #1436: Missing legacy named access on document, document.forms and form elements

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1436
- State when audited: open
- Classification: **feature request (legacy HTML named access)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

Window named access is implemented; the report asks for the remaining legacy surfaces: named properties on `document`, `HTMLCollection` named access on `document.forms`/`document.images`, and form controls exposed by `id`/`name`. Those APIs are absent, and the report ties them to legacy ASP.NET pages. This is a missing HTML capability, not a regression in the implemented `window` path.

## Evidence

- The issue's table shows `undefined` for `document.frmMain`, `document.forms.frmMain`, `document.logo` and `document.forms[0].hdLink`.
- `document.forms` is a `NodeList` without `namedItem`.
- `window.frmMain` works in both engines, confirming the narrower gap.

## What would change this verdict

A documented named-access contract, or a regression in `window` named access. Extending the
legacy named-access surface is feature work.
