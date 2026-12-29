# ADR-0011: Event wajib dan delivery

- Status: **DESAIN G3 — event bus belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Event penting (`EngineStateChanged`, `RateLimit`, error autentikasi, dan hasil
self-check eksplisit) memakai persistent outbox serta acknowledgement; penerima
lambat tidak boleh menyebabkan event hilang. Progress transfer boleh digabung dan
best-effort. Semua payload melalui allowlist redactor dan tidak memuat secret.

## Gerbang

Uji receiver lambat, restart, duplikat, dan urutan harus membuktikan at-least-once
delivery untuk event wajib tanpa duplikasi efek bisnis. Buffer channel dibatasi.
