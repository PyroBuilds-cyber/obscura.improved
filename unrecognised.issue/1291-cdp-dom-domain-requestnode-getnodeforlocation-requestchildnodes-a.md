# #1291: CDP DOM domain: requestNode, getNodeForLocation, requestChildNodes and getAttributes are unimplemented (breaks go-rod, ferrum, chromedp)

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1291
- State when audited: open
- Classification: **feature request (CDP DOM surface)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

These four DOM methods and the node-tracking events are absent, and the server answers with an explicit `-32601 Unknown DOM method` rather than corrupting a reply. The report asks for the node-tracking surface used by go-rod, ferrum and chromedp; that is CDP coverage that has not been built, not a regression in an implemented DOM method.

## Evidence

- `DOM.getNodeForLocation`, `DOM.requestNode`, `DOM.requestChildNodes` and `DOM.getAttributes` return `Unknown DOM method`.
- `DOM.getDocument` and existing selector paths work; the missing piece is the node-tracking protocol layer.
- No documentation claims these methods are supported.

## What would change this verdict

A documented CDP coverage promise for these methods, or a regression in a method that used to
work. Implementing the DOM tracking surface is product work.
