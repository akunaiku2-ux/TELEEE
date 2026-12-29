# ADR-0010: Format PQF1

- Status: **DESAIN G2 — format byte belum final**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

`PQF1` mempunyai magic/version, account-scope binding, epoch kunci, nonce unik,
AAD, panjang frame, ciphertext, dan authentication tag. Frame tidak melewati batas
`upload.getFile` yang diperoleh dari konfigurasi aplikasi; hubungan frame dengan
part dicatat secara eksplisit. Nonce tidak boleh dipakai ulang untuk plaintext
berbeda meskipun retry, resume, crash recovery, atau dua perangkat berjalan.

## Gerbang

Spesifikasi byte, vektor emas, anti-replay, uji tamper, dan alignment dengan
uploader harus diselesaikan sebelum enkripsi file diaktifkan. Versi tak dikenal
harus ditolak tanpa fallback.
