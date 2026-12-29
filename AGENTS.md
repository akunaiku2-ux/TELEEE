# Indeks agen repositori

- **AGENT-CORE**: aturan di `AGENTS-CORE.md`; mengurus `rust/**`, `schemas/**`,
  dokumen inti, ADR, kontrak, dan tiga workflow core. Tidak boleh menyentuh
  `app-android/**` atau area AGENT-UI.
- **AGENT-UI**: memiliki Android/UI. Core hanya menyediakan kontrak yang jelas;
  perubahan area UI tidak diizinkan untuk AGENT-CORE.
- Master prompt: `docs/prompts/PROMPT-AGENT-CORE.md` (pin dan hash pada
  `docs/core-progress.md`).
- Status dan gerbang: `docs/core-progress.md`; issue handoff #2.
- Keputusan arsitektur: `docs/adr/`; kontrak: `docs/contracts/`.

Selalu gunakan Bahasa Indonesia untuk komunikasi kerja. Tulis seluruh artefak
gelombang sebelum verifikasi batch, lakukan self-review BAB 28, dan jangan klaim
fitur selesai tanpa commit serta bukti CI.
