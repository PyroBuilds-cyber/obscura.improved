# Next actions

Ordered by user-visible impact and ability to verify on this host.

1. **Refresh `ISSUE-AUDIT.md`.** Update the counts, the deferred table and the
   five rows changed in this pass. This is a documentation correction, not a
   behavior change.
2. **CDP scheduling / page lease batch (#1242 #1433).** #921 and #1515 are fixed;
   live GitHub still showed a 7.9 s first evaluate and Wikipedia delayed other
   commands 5-16 s behind page tasks. A shared scheduler that regains control
   between page-task chains is the highest latency win. Treat page leases and
   execution isolation as one design.
3. **Target registry (#543).** Add a process-wide target table and
   `Target.setAutoAttach`; verify with two CDP connections and a page created by
   the first.
4. **Vertical-align completion (#933).** Text-run offsets for `sub`, `super`,
   `text-top`, `text-bottom`, lengths and percentages are implemented in
   `0c12052`. Still add the same offsets to atomic replaced elements and
   account for the line strut in ascent/descent. Use the issue's image table
   and a Chrome geometry comparison. This is the only remaining layout item
   from the original #933/#1050 pair.
5. **CSP follow-up.** Parse child-frame policies, emit
   `securitypolicyviolation`, support report-only, and enforce at least
   `script-src`/`style-src` before calling CSP complete.
6. **Soak #783 follow-up.** The exact busy-page TCP-reset trigger is covered by
   a passing regression and #783 is closed. A multi-hour RSS soak was still not
   run; use one if a new idle-CPU report appears. #993 now has a supported UA
   override and a passing origin-header test; its browser-shell hydration path
   is still unimplemented and should only be revisited with a fresh V8 trace.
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
