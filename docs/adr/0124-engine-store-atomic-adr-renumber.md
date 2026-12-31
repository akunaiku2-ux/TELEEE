# ADR 0124 — G4.9: atomic EngineStateStore updates; ADR 0119 renumber

Status: Accepted (G4.9 batch). Pure UI; no behavior change.

## EngineStateStore atomicity

All seven setters used read-modify-write (`.value = _snapshot.value.copy(...)`),
which loses updates if two writers race. Today every writer is the
ViewModel on the Main dispatcher (serialized), but the store is
explicitly designed to also receive the future UniFFI event listener
(cross-thread, per its KDoc). Setters now use
`MutableStateFlow.update { }` (CAS loop), making each transition
atomic regardless of writer thread. Semantics per setter unchanged.

## ADR number collision (0119 x2)

CORE's ADR 0119 (nested application Object caller gate, PR #52)
merged before this lane's ADR 0119 (data-layer audit, PR #53), so
the data-layer ADR is renumbered to 0123 — the next free number
after CORE's 0120/0121/0122 — with its ui-progress reference updated.
CORE's 0119 and its references are untouched. Both lanes should
claim numbers from the shared `docs/adr/` listing at write time,
as both did here after the fact.
