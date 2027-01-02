# ADR 0155 — G1.12: pull-to-refresh on Chats and Drive

Status: Accepted (G1.12 batch). Interaction feature; no contract
change.

## What

Chats and Drive lists gain Material 3 pull-to-refresh
(`PullToRefreshBox`). The foundation is in the ViewModel:

- A shared `_refreshing` StateFlow backs all four domain loaders.
  Unlike the list states — `StateFlow` conflates equal values, so a
  reload returning identical data emits nothing and a screen-local
  spinner flag could stick forever — the boolean always toggles
  true→false around each fetch and clears reliably.
- Loaders no longer unconditionally swap in `UiState.Loading`:
  when the current state is Populated, the content stays visible
  during reload and `_refreshing` is the only progress signal.
  From Empty/Failed/Loading the explicit Loading state behaves
  exactly as before (manual retry buttons included).
- Screens show the indicator only over existing content
  (`refreshing && state is Populated`), so first loads keep the
  single centered Loading spinner — no double spinners.

Gallery and Transfers loaders received the same VM treatment for
consistency; their pull indicators follow in the next batch.
No unit test pins the Compose gesture itself (no composition
harness in this repo); the VM flag semantics are exercised by
every existing loader path in CI.
