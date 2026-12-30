# Vektor dan batas provenans

Tanggal akses riset: 2026-12-29 UTC. Vektor berikut adalah bukti sumber atau
vektor upstream, bukan hasil eksekusi live Test DC.

## Fingerprint RSA

- Kunci gotd upstream pada commit `fa000d40b71cadc554e5129ba2612ab11d46d9ea`:
  suffix SHA-1 `7539B7CE82EB8F1A`; decoding little-endian signed `i64` adalah
  `1914007313702140277`. Sumber: `crypto/rsa_fingerpting_test.go`, blob
  `424dcf50b373d38ee7acd7ea3ec8d7484c26ee15`.
- Pemetaan kunci produksi/Test DC lokal dan perhitungannya terdapat pada
  `PROVENANCE.md`. Nilai tersebut telah direproduksi dari PEM dan algoritma
  sumber, tetapi belum dikonfirmasi melalui `resPQ` live.
- Vektor TDLib `RSA.cpp` memiliki fingerprint signed `-7596991558377038078` untuk
  kunci uji yang berbeda; jangan disamakan dengan kunci Telegram lokal.

## Skema

- Layer yang tertanam pada input pinned adalah 237.
- Vektor CRC yang diuji: vector mengikuti contoh dokumentasi `vector {t:Type} # [ t ] = Vector t;` →
  `vector t:Type # [ t ] = Vector t` → `1cb5c415`; regression lokal `getUsers(Vector int) = Vector User;`
  → `getUsers Vector int = Vector User` → `2d84d5f5`.
- Normalisasi `bytes` hanya untuk tipe langsung (`pq:bytes` → `pq:string`); nested
  `Vector<bytes>` tidak boleh diubah menjadi `Vector<string>`.
- Constructor yang tidak dikenal harus menghasilkan error bertipe. Parser/registry
  G1 telah lulus workspace test remote pada code checkpoint `7d35c36d4acfd1f61ec3204184c37af372504f3e`
  (PR #3, core run `52638968475`); strict CRC validation tetap menolak mismatch legacy.
  Closure dan golden tests untuk perubahan berikutnya diverifikasi pada exact head
  yang dicatat di Status Board #2/PR #3.

## Yang belum diverifikasi

Tidak ada vektor live handshake, login, upload, atau Test DC yang diklaim pada
berkas ini. G1 harus menambahkan vektor primer yang dapat direproduksi dan
mencatat sumber, hash, serta tanggal aksesnya.
