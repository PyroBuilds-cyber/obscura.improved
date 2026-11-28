# #1635: Trust a custom CA, or ignore certificate errors, for local HTTPS development

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1635
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

Trusting a custom CA or ignoring certificate errors for local HTTPS is a new trust-store capability. It is related to #1483 but asks for CA roots and/or `Security.setIgnoreCertificateErrors`, not a broken existing option.

## Evidence

The issue lists proposed `--ca-file`, system roots, and CDP certificate-ignore behavior; none is currently a documented CLI contract.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
