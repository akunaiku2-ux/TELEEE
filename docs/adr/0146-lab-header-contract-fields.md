# ADR 0146 — G1.5: Lab header dc_id/clock-skew fields + report completion

Status: Accepted (G1.5 batch). Feature code toward BAB 8.4 Lab header.

## What

BAB 8.4's Lab header wants: TEST DC/PRODUCTION badge (present),
TL_LAYER (present), dc_id, connection state (present as engine
state), SNTP-vs-server clock skew, engine version (present). The
last two data items have no producer in the current contract, so:

- `EngineSnapshot` gains `dcId: Int?` and `clockSkewMs: Long?`
  (UI-owned model, null by default). Lab rows display the value or
  the honest "not reported by this build" string (EN/ID) — never an
  invented number, never a PASS.
- `buildLabReport()` now also includes the report time (ISO-8601
  instant) and the app version, per BAB 8.4's report contents
  (device model and Android version were already included), plus
  `dc=` / `clock_skew_ms=` lines (`?` when unreported, matching the
  existing `engine=?` convention).

## Coordination

The producers are CORE-owned: DC id and clock skew must come from
the engine (version/status surface). A concrete field request is
posted to Issue #9 with this batch — when the contract grows those
fields, UI wires the mapper + store setters in one batch and the
rows light up with real values and no further UI change.
