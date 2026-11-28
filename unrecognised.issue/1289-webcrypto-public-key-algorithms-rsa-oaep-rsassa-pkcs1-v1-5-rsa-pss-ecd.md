# #1289: WebCrypto public-key algorithms (RSA-OAEP, RSASSA-PKCS1-v1_5, RSA-PSS, ECDSA, ECDH, Ed25519): which backend?

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1289
- State when audited: open
- Classification: **design question / feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

The issue asks which crypto backend to use before contributing public-key WebCrypto. It is a design discussion, not a reproducible defect.

## Evidence

The body presents RustCrypto/ring/aws-lc-rs tradeoffs and asks for a backend decision.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
