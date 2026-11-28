# #1548: Media-surface fingerprint gaps: MediaRecorder missing; navigator.mediaDevices missing getSupportedConstraints / ondevicechange / setCaptureHandleConfig; legacy getUserMedia absent

- Issue: https://github.com/h4ckf0r0day/obscura/issues/1548
- State when audited: open
- Classification: **feature request (media API surface)**
- Audit date: 2026-11-28
- Repository revision: `c314827` plus this audit pass

## Why this is not counted as a defect

The report enumerates media/fingerprint surfaces that do not exist: `MediaRecorder`, several `navigator.mediaDevices` members, legacy `getUserMedia`, populated SDP, and codec reporting. These are additional APIs, and the report's own framing is fingerprint-surface coverage beyond sannysoft. No implemented media API is returning a wrong value; the missing names are `undefined`.

## Evidence

- The issue's table shows `undefined`/missing for the listed constructors and members.
- `new MediaRecorder(...)` throws `ReferenceError`, consistent with the constructor being absent.
- `RTCPeerConnection.createOffer().sdp` and `canPlayType` return empty strings rather than false positives.

## What would change this verdict

A documented media-surface contract, or a regression in an implemented media API. The listed
surfaces remain valid feature work.
