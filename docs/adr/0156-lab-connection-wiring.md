# ADR 0156 — G1.13: wire the Lab connection-status contract (CORE ADR 0160)

Status: Accepted (G1.13 batch). UI wiring of the producer CORE
landed in PR #112 (ADR 0160) answering the Issue #9 field request
from G1.5.

## What

- `SovereignGateway.connectionStatus()` joins the contract with an
  honest default (`NotImplemented("connection_status", "G1")`) so
  the debug/preview gateway stays truthful without inventing data;
  `UniFFIGateway` overrides it with the real FFI op.
- Mapping is exhaustive and null-preserving:
  `FfiConnectionStatus -> ConnectionStatusUi` with every
  `FfiConnectionSubstate` variant mapped (NotConnected /
  Handshaking / Initializing / Ready). Null dc/skew stay null —
  rendered "not reported by this build" (G1.5), never 0 or Ready.
- `EngineSnapshot.connectionSubstate` (default NOT_CONNECTED) and
  `EngineStateStore.setConnectionStatus` apply dc+skew+substate in
  one atomic `update{}`.
- LabScreen refreshes the snapshot on entry and shows a new
  "Connection: …" substate row under the engine-state row;
  `connectionSubstateLabel` lives next to `engineStateLabel` in
  Common. `buildLabReport` gains `substate=` on the dc line.
- Pinned by `ConnectionStatusTest`: all four enum mappings, record
  mapping with values and with nulls, and atomic store application.

Not claimed: any live connection. The engine still defaults to
NotConnected with unreported fields until the transport producer
(ADR 0160's `update_connection_status` path) feeds real snapshots
from the handshake work — the header will light up on its own.
