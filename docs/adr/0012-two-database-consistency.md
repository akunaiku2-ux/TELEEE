# ADR-0012: Konsistensi SQLite dan SurrealKV

- Status: **DESAIN G2 — implementasi transaksi lintas backend belum ada**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

SQLite adalah sumber kebenaran untuk metadata katalog relasional; SurrealKV adalah
sumber state konkuren/versi transfer. Setiap operasi gabungan memakai intent journal
atomik, urutan tulis tetap, dan recovery yang idempoten. Backend tidak boleh saling
menganggap commit tanpa journal.

## Gerbang

Uji crash di setiap titik tulis, retry, dan dua perangkat harus membuktikan tidak
ada kehilangan data atau duplikasi. Jika recovery tidak mungkin, operasi ditolak
ali-alih mengembalikan sukses.
