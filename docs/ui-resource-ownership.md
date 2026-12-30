# UI resource ownership checkpoint

Status: **static source audit for the integrated G0/G4 checkpoint; not a
physical-device or runtime ownership certification.**

## Production engine

- `UniFFIGateway` owns the `StgEngine` handle. `restartEngine()` shuts down the
  old handle before creating a new one.
- `closeEngine()` calls the engine lifecycle `shutdown()` once and, when the
  generated binding exposes `AutoCloseable`, calls `close()` once to release
  the native handle. The handle release is in `finally`, so a shutdown error
  does not skip it; the two operations are not conflated.
- Blocking `selfCheck()` is dispatched to `Dispatchers.IO`.
- The production source contains no FD ownership, listener/`Weak` registration,
  raw stream, upload-from-FD, or download-to-FD implementation. Those contract
  operations remain typed `NotImplemented`; this document does not claim that
  their runtime ownership is implemented.

## Preview and local data

- `PreviewSovereignGateway` exists only under `app-android/app/src/debug/`.
  The static gate rejects its name in main/release sources. Preview auth values
  are simulated and are not a live account, Test DC probe, or production login.
- `CacheScanner` only scans/deletes cache/code-cache content and protects
  `offline_pins`; it is not presented as a core-cache operation.
- The UI preference store contains non-secret preferences only. Auth codes,
  passwords, tokens, and keys are not written to DataStore or lab logs.

## Verification boundary

Exact-head GitHub Actions must still verify Kotlin compilation, JVM tests,
lint, debug/release assembly, and APK checks for the integrated commit. No
physical-device test, live Test DC test, R8/JNA release certification, GitHub
Release, or G1–G5 completion is claimed by this document.
