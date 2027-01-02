# ADR 0152 — G1.9: transfer detail screen + honest category chips

Status: Accepted (G1.9 batch). Feature + honesty fix on the
transfers surface; no contract change.

## What

- Job rows were display-only with no destination (same defect class
  as chat rows before G1.6). They now open `JobDetailScreen` at
  `job_detail/{jobId}` (Uri-encoded id, pure `jobDetailRoute`
  helper): title, status, progress bar + rounded percent when the
  engine reports progress, and the job id — all from `JobUi`.
  Pause/resume/cancel do not exist in the contract; the screen
  carries an honest note pointing at the G2 job-control surface
  instead of dead buttons.
- Resolution via pure `findJobById` (first exact match, null when
  absent) and `percentOf` (round + clamp 0..100), both pinned by
  `JobDetailTest`. Absent/empty/failed states reuse the shared
  Empty/Error states with refresh, mirroring G1.6.
- **Category chips made honest.** The Uploads/Downloads/HTTP/
  Torrents chips changed selection state but filtered nothing: the
  Populated list ignored the filter, and `JobUi` carries no
  kind/direction to filter by (`jobs()` is still
  `NotImplemented(G2)`). The four category chips are now disabled
  with an explanatory caption until the G2 jobs surface exposes a
  kind field — requested from CORE in Issue #9 with this batch.
  The ALL chip and the enum stay, so wiring real filtering later
  is a mapper field + `filterJobs` away.

Today the jobs list itself always reports the honest G2 error;
the detail destination lights up the moment G2 jobs land, exactly
like the G1.6 chat detail pattern.
