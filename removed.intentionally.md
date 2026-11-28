# Intentionally removed issues

- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes
- Count: **0**

No upstream issue was intentionally removed by this audit. No code or supported
behavior was deleted to make a report disappear or to close an issue by stealth.

The audit diff is additive apart from one line in
`crates/obscura-js/js/bootstrap.js` that adds `selectedOptions` to the native
marker list; it replaces the list entry while adding the new accessor. That is a
fix, not a feature removal.

If a future change intentionally removes behavior covered by an issue, it must
be recorded here with the issue number, the removed behavior, the replacement or
migration path, and the commit that made the removal.
