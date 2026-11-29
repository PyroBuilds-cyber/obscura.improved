# Next actions

Ordered by user-visible impact and ability to verify on this host.

1. **Refresh `ISSUE-AUDIT.md`.** Update the counts, the deferred table and the
   five rows changed in this pass. This is a documentation correction, not a
   behavior change.
2. **CDP scheduling / page lease batch (#921 #1433 #1515).** The live Wikipedia
   probe showed CDP commands delayed 5-16 s behind page tasks. A shared
   scheduler that drains protocol work before page microtasks is the highest
   latency win. Treat page leases and execution isolation as one design.
3. **Target registry (#543).** Add a process-wide target table and
   `Target.setAutoAttach`; verify with two CDP connections and a page created by
   the first.
4. **Vertical-align completion (#933).** Add per-run offsets in the text engine
   for `sub`, `super`, `text-top`, `text-bottom`, lengths and percentages, and
   account for the line strut in ascent/descent. Use the existing issue probe
   and a Chrome geometry comparison.
5. **CSP follow-up.** Parse child-frame policies, emit
   `securitypolicyviolation`, support report-only, and enforce at least
   `script-src`/`style-src` before calling CSP complete.
6. **Soak #783.** Run `obscura serve` with a local fixture for at least 30
   minutes, sample RSS every few seconds, and compare navigation counts. Only
   then decide whether the session-end GC work is sufficient.
7. **Stealth host pass.** On a NASM/CMake host, build `--features stealth` and
   repeat the AIA, header-order and TLS-fingerprint checks. Do not claim these
   paths from the default build.

## Definition of done for a fix

- A focused regression test or live probe fails before and passes after.
- The affected crate suite passes.
- The full workspace gate passes.
- The exact release build with `render` passes.
- The commit is factual, contains no AI attribution and is pushed to
  `origin/main`.
