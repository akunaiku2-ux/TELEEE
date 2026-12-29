# ADR-0016: Ghost Chat ratchet/epoch

- Status: **DESAIN G3 — belum diimplementasikan**.
- Tanggal: 2026-12-29 UTC.

## Keputusan yang direncanakan

Ghost Chat memakai epoch dan ratchet yang terikat pada identitas hybrid KEM/signature,
AAD, dan anti-replay. Desain final harus memilih konstruksi yang diaudit, bukan
menggabungkan primitif secara ad hoc. Setiap amplop mempunyai versi dan penerima
terbatas.

## Gerbang

Analisis keamanan, vektor ratchet, kehilangan pesan, replay, dan perangkat revoked
harus diselesaikan sebelum fitur aktif. Tidak ada Ghost Chat produksi pada G0–G2.
