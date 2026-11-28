# #1077: WebCrypto ECDSA P-256 support: missing generateKey blocks Mercari DPoP API requests

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1077
- State when audited: open
- Classification: **feature request (WebCrypto asymmetric algorithms)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The report is explicitly a follow-up to #343 / merged #344, which implemented secret-key algorithms and intentionally left ECDSA unsupported. The application error is the shim's own `generateKey does not support ECDSA`, so the missing algorithm is surfaced rather than silently producing wrong keys. Supporting P-256 key generation is new cryptographic capability, not a regression. The related WebCrypto backend question (#1289) is already recorded in this folder.

## Evidence

- #343/#344 scoped WebCrypto to secret-key algorithms; #204 (deno_crypto) was closed unmerged.
- `generateKey` reports `does not support ECDSA`; no ECDSA key material is fabricated.
- No documentation claims ECDSA support.

## What would change this verdict

A documented ECDSA/P-256 contract, or a regression in an algorithm that previously worked.
Adding asymmetric WebCrypto remains valid product work.
