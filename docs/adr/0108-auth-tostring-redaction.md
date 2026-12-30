# ADR 0108 — Redacted toString for all secret-bearing auth inputs

Status: Accepted (G0.7 batch). Baseline `main` post PR #6/#7.

## Context

During the PR #7 fork review (Issue #10), AGENT-UI noted the CORE fork
redacted `toString()` on its auth input types while mainline only
redacted `SecretInput`. Mainline `PhoneInput`, `LoginChallenge`,
`CodeInput`, and `QrChallenge` were data classes whose generated
`toString()` prints the payload (phone number, one-time code,
challenge id, QR login URL which may embed a token). Any accidental
logging of auth state objects would leak them, contradicting the
"never log secrets" rule (ADR 0106 addendum).

## Decision

Override `toString()` on those four types to a constant redacted form,
matching `SecretInput`. Properties, constructors, equality, and all
call sites are unchanged; plaintext stays reachable for the gateway
call itself. Pinned by `AuthTypesTest.authToStringsNeverLeakPayloads`.

Not adopted from the fork: clearable inputs, per-variant error
metadata, resend/refresh/cancel QR operations, `expiresAtUnix` —
design alternatives requiring an explicit contract-change discussion,
not merge-resolution byproducts.
