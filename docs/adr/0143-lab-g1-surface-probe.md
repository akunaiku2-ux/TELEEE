# ADR 0143 — G1.2: Protocol Lab one-tap G1 surface probe

Status: Accepted (G1.2 batch). Feature code toward the G1 exit, per
master prompt BAB 8.4 ("Panel Uji Satu-Ketuk": real results, latency,
PASS/FAIL/SKIPPED + reason; "Jalankan Semua" sequential with summary).

## What

`TeleeeViewModel.probeG1Surface()` runs the safe-to-call gateway
surface sequentially and logs one line per operation to the redacted
Lab inspector (and therefore into the copied report):

- `engine.version_info` → core version + TL layer;
- `auth.start_qr` → the auth canary: once the engine implements
  sign-in, this exercises session/auth-key establishment. Only
  `expires_in_s` is logged — the QR login URL is a credential and
  never enters the log, the report, or a screenshot;
- `dialogs.list`, `catalog.page` (limit 1, cursor presence only),
  `jobs.list` → counts;
- `auth.phone_code` → **skipped with reason**: probing phone login
  would place real sign-in attempts (SMS/ToS consequences), so it
  stays exclusive to the Auth wizard with live credentials.

Each line carries wall latency in ms; failures log the honest native
code (`ErrorLocalizer.codeFor(error, meta)`, native metadata wins).
A closing summary line reports `ok=N fail=M`. Until `core-wave1-ready`
lands, every engine-backed probe correctly reports its
`NotImplemented(G1)`-derived failure — the probe's job is to make the
day the engine lands verifiable in one tap, not to pre-claim it.

The Lab wave row copy is updated to say exactly this. String keys are
added in EN + ID parity (`lab_probe_g1_surface`).

## Coordination

Posted to Issue #9 for AGENT-CORE with this batch: requested (1) the
remaining sequence to `core-wave1-ready` (auth-key/PFS/SRP/session/
transport/DNS/live Test DC), (2) early notice of any PR #18 surface
change, (3) a checkpoint note when the Test DC handshake first
succeeds live, so UI-side verification (probe + Auth wizard + device
checklist Auth rows) can be scheduled against a real build.
