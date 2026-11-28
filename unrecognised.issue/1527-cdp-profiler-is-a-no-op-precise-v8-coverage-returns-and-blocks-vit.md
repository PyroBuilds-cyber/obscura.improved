# #1527: CDP Profiler is a no-op: precise V8 coverage returns {} and blocks Vitest coverage

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1527
- State when audited: open
- Classification: **feature request (V8 precise coverage)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The `Profiler` domain is wired as an explicit empty response: it does not claim to collect coverage and then return fabricated data. The report asks for real script/function/range coverage so Vitest Browser Mode can use it. That is a new V8 instrumentation capability, not a regression in an implemented Profiler path.

## Evidence

- `crates/obscura-cdp/src/dispatch.rs` maps the Profiler domain to an empty no-op response (the report cites lines ~892–897).
- `Profiler.takePreciseCoverage` returns `{}` while Chromium returns a nonempty `result` array.
- No documentation promises coverage support.

## What would change this verdict

A documented Profiler/coverage contract, or a regression in coverage that used to work.
Implementing precise coverage remains feature work.
