# #870: Page.printToPDF emits a rasterized JPEG page instead of vector text — no embedded fonts, no text layer, capped at 800px (~97 DPI)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/870
- State when audited: open
- Classification: **feature request (PDF output fidelity)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The report's own comparison says pagination, page size and visual layout are correct; the request is to change how content is encoded — from one raster image to vector drawing operations with embedded fonts and a selectable text layer. That is a new PDF backend capability, not a broken existing contract. The current encoder is consistently raster, and the issue describes the resulting quality limit.

## Evidence

- `Page.printToPDF` output contains a JPEG page image and no font rows (`pdffonts` empty, `pdftotext` one byte).
- The report separates layout correctness from encoding and asks specifically for vector text.
- No code path or documentation claims a text layer or embedded fonts.

## What would change this verdict

A documented vector-PDF/selectable-text contract, or a regression where previously embedded
fonts disappeared. Text-layer PDF is tracked as product work; #1614 has already been recorded as
a related duplicate request.
