# ADR 0157 — G1.14: pull-to-refresh on Gallery and Transfers

Status: Accepted (G1.14 batch). Completes ADR 0155's follow-up;
no contract or ViewModel change.

## What

Gallery (LazyVerticalGrid) and Transfers (LazyColumn under the
filter chips) gain the same Material 3 `PullToRefreshBox` wiring
as Chats/Drive in G1.12:

- `isRefreshing = refreshing && state is UiState.Populated` with
  `onRefresh` calling the existing loader — identical semantics:
  content stays visible during reload, the VM flag is the only
  progress signal, first loads keep the single Loading spinner.
- The G1.12 loader treatment (keep-content + shared flag) already
  covers `loadGallery`/`loadJobs`, so this batch is screen wiring
  only.

All four list surfaces are now consistently pull-to-refreshable.
