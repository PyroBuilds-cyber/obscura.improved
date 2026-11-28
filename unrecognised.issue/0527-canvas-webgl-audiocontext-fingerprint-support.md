# #527: canvas / WebGL / AudioContext fingerprint support

- Issue: https://github.com/h4ckf0r0day/obscura/issues/527
- State when audited: open
- Classification: **feature request**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

This asks for canvas/WebGL/AudioContext fingerprint surface support. It is a capability request, not a regression with a single expected behavior; the concrete WebGL failure is tracked separately in #844.

## Evidence

The issue title and body request canvas, WebGL and AudioContext support; no existing test contract is broken by the current absence.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
