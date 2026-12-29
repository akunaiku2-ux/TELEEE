# ADR-0009: Hierarki kunci dan Keystore

- Status: **DESAIN G2 — belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Master key dibuat oleh CSPRNG yang dapat gagal, dibungkus oleh Keystore/Android
Keystore atau envelope yang terpisah, dan tidak pernah diserialisasikan plaintext
ke SQLite, SurrealKV, log, event, atau FFI. Kunci sesi, drive, sync, dan Ghost Chat
mempunyai turunan berbeda dengan domain separation. Rotasi kunci menggunakan epoch
dan versinya; invalidasi Keystore membuat operasi terkait gagal tertutup sampai
pemulihan dengan cadangan PQKB yang sah.

## Gerbang

G2 harus menentukan format wrap/unwrap, atomic write, backup/restore, rotasi, dan
uji kehilangan kunci. Jika kunci hilang, data terenkripsi dinyatakan tidak dapat
dipulihkan; jangan membuat fallback plaintext.
