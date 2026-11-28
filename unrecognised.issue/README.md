# Unrecognised issue records

This folder records reports from the upstream issue list that are not counted as
defects in `projects/obscura`, with the evidence for that decision.

The distinction matters:

- **Feature request**: the requested capability is absent by design or has not been
  built. That is product input, not a regression.
- **Tracking/question**: the issue has no failing assertion to reproduce.
- **Insufficient reproduction**: the report cannot be reduced to a deterministic
  expected-versus-actual case.
- **Expected behavior**: the current behavior follows the documented contract or is
  the safer default.
- **Duplicate**: another issue already owns the same contract.

These files do not close the upstream issues and do not claim the requests are
worthless. They record why this checkout does not classify them as bugs to fix.
