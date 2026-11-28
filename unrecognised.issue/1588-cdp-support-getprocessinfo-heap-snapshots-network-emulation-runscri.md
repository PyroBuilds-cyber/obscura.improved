# #1588: CDP: support getProcessInfo, heap snapshots, network emulation, runScript and browser-session targets

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1588
- State when audited: open
- Classification: **feature request (CDP coverage), with implementation PRs**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

This is an explicit "support these CDP behaviors" request: `SystemInfo.getProcessInfo`, heap snapshots, `Network.emulateNetworkConditions`, `Runtime.compileScript`/`runScript`, page-session `Target.getTargetInfo`, and browser-session auto-attach. The reporter says they have a working implementation and one small PR per item, and asks a design question about CPU throttling. Missing protocol surface that is answered with unknown-method errors is a coverage gap, not a regression in an implemented method.

## Evidence

- The issue lists each missing method and its current response.
- It links one PR per item and reports its own test/benchmark results.
- The closing question about `Emulation.setCPUThrottlingRate` is a product decision, not a failing assertion.

## What would change this verdict

A documented CDP coverage promise, or a regression in an implemented method. The six additions
remain feature/tracking work.
