# Current issue ledger

Derived from the 2026-11-28 audit plus the fixes in this pass.

## Counts

| State | Count |
|---|---|
| Audited issues | 155 |
| Fixed/implemented | 88 |
| Still open | 8 |
| Blocked | 7 |
| Inconclusive | 0 |
| Unrecognised as defects | 52 |

## Closed in this pass

| Issue | Commit | Scope |
|---|---|---|
| #737 | `c9a35ae` | Inline-block rows wrap inside their table container |
| #1216 | `94c75b0` | Default transport fetches missing AIA intermediates; stealth hook still open |
| #1038 | `4ee78a5` | Real page WebSocket transport |
| #933 | `7290737`, `0c12052`, `f83dc58` | Baseline alignment, text-run offsets and line-box growth, plus atomic replaced-element offsets and mixed-line strut descent |
| #1648 | `96a9c0b` | CSP `img-src` enforcement for renderer and scripted images |
| #1050 | verified | Flex dialog with nested column content keeps positive intrinsic height and width |
| #783 | verified | Busy page with TCP reset releases every CDP connection slot |
| #921 | `c35519f` | Input commands answer immediately during a JS-triggered navigation |
| #807 | `afb2b33` | Playwright fill/click path verified; fake box-model fallback replaced with Chrome errors and client rects |
| #683 | verified | Exact MCP reproduction returns in 1.8 s; navigation deadline bounds hung loads |
| #993 | verified | UA override returns Craigslist's server-rendered results |

## Open (8)

| Area | Issues | Next concrete action |
|---|---|---|
| CDP scheduling and target model | #543 #1242 #1433 | Add a shared target registry and prioritize CDP commands over queued page work; then revisit page leases and execution isolation |
| Stealth/TLS | #571 #977 #1216 #1355 #1399 | Build on a NASM/CMake host; add the AIA hook to the wreq client |

## Blocked (7)

#866 #878 #925 #1323 #1356 #1587 #1680. These still need live fixtures,
reporter applications or soak environments; no verdict was downgraded.

## Inconclusive (0)

None. #1242 is now confirmed OPEN with a live GitHub capture.

## Notes on partial closures

- **#1216** is fixed for `ObscuraHttpClient` and live-tested against
  `incomplete-chain.badssl.com`. The stealth `wreq` client still has no AIA
  retry, so the issue stays open in the stealth column.
