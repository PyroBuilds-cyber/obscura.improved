# #1542: --eval is silently ignored when --dump or --selector is also passed (exits 0, no warning)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1542
- State when audited: open
- Classification: **expected/documented behavior**
- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes

## Why this is not counted as a defect

`--eval` is not ignored when `--dump` or `--selector` is present: the expression runs for its side effects, then the requested page read is emitted. The eval result itself is intentionally not printed in that combined mode. A warning could improve UX, but the current behavior is documented in `run_fetch` and was confirmed with `AFTER_EVAL` in the dumped text.

## Evidence

`crates/obscura-cli/src/main.rs:1344-1375` evaluates, settles, then falls through to selector/dump; probe `--eval 'document...textContent="AFTER_EVAL"' --dump text` printed `AFTER_EVAL`.

## What would change this verdict

A reduced, deterministic reproduction with an expected-versus-actual assertion, or an
explicit project contract that makes the requested behavior a requirement. Feature
requests remain valid product input; they are simply not bug fixes.
