# Unintentionally removed issues

- Audit date: 2026-11-28
- Repository revision: `90d0f2d` plus the audit worktree changes
- Count: **0 identified**

No unintentional feature removal was found in the audited revision range. The
comparison against the upstream base (`efe1c95..HEAD`) contains the three
issue fixes, their tests, the audit records, and benchmark material. The only
deletion in the fix set is the one-line native-marker list edit in #1679, which
was replaced by the updated list; no capability was dropped.

This is a bounded statement about the audit range, not a claim that the project
never removed anything historically. If an issue is later found to have been
made unreachable by a regression, it must be recorded here with the issue
number, the last working revision, the regression commit if known, and the
reproduction.
