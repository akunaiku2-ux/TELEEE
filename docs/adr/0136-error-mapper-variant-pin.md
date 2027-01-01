# ADR 0136 — G4.14: complete the StgException→UiError variant pin

Status: Accepted (G4.14 batch). Test-only; no production change.

## Gap found

`ErrorMappingTest` pinned the four payload-carrying native variants
(`Network`, `RateLimit`, `NotImplemented`, `Internal`) for both
`toUiError()` and metadata preservation (ADR 0106). The other
thirteen info-only variants (`Authentication`, `Permission`,
`NotFound`, `Conflict`, `Integrity`, `Crypto`, `StorageFull`,
`Database`, `ReadOnly`, `Cancelled`, `InvalidArgument`,
`Unsupported`, `InvalidState`) had no pin at all: swapping two
`when` branches in `UniFFIGateway.toUiError()`/`toMeta()` — e.g.
showing the storage-full guidance for a permission failure — would
have passed the full suite while giving users wrong recovery text.

## Fix

One data-driven test enumerates all thirteen remaining variants,
asserting for each: the exact `UiError` counterpart, and that
`toGatewayFailure()` preserves the `FfiErrorInfo` (code/retry/
action) verbatim. Together with the existing four, all 17
native-mapped branches of both mappers are now pinned. (The 18th
`UiError`, `NativeLibraryMissing`, is raised locally by the gateway
handle logic, never mapped from a native exception.)

Observed, unchanged: `FfiQrChallenge.expiresInSeconds` (ULong)
converts via `toInt()` in `toUiQrChallenge()`. A hypothetical
out-of-range native value would wrap, but the auth reducer clamps
the QR countdown to ≥ 1 (G4.3) and the engine is the only producer
of sane durations — pinning wrap semantics would cement a bug shape
nobody can trigger, so this is documented rather than changed.
