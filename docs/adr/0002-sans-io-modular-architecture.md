# ADR-0002: Arsitektur Sans-I/O no_std dan TL modular

- Status: **G0 REVIEW — scaffold ditinjau; exact-head evidence pending di Status Board #2**.
- Tanggal: 2026-12-30 UTC.

## Keputusan

Workspace berisi tepat 19 crate. `stg-tl`, `stg-wire`, `stg-store-api`, dan inti
`stg-pqc` menggunakan `no_std + alloc` tanpa I/O OS atau runtime async.
`stg-tl-gen` adalah host CLI/build-time; infrastruktur async dan storage berada
di crate terpisah; `stg-core` adalah facade dan `stg-ffi` satu-satunya boundary
UniFFI.

Tiga profil skema adalah `bot-worker`, `drive-only`, dan `chat-full`. Layer harus
tepat sama dengan pin (`237`); konstruktor, versi, panjang, kedalaman, dan alokasi
yang tidak valid ditolak tanpa fallback plaintext.

## Alasan

Pemisahan ini membuat parser dan framing dapat diuji tanpa socket, membatasi
permukaan Android, dan mencegah dependensi storage/runtime bocor ke inti protokol.

## Konsekuensi dan gerbang

Scaffold saat ini belum merupakan implementasi MTProto lengkap, generator TL
penuh, PFS/SRP, atau binding rilis. CI harus membuktikan host tests, tiga profil,
build `thumbv7em-none-eabi` untuk crate murni, Android `aarch64-linux-android`
API 26, dan binding UniFFI. Hasil tersebut belum tersedia saat ADR ditulis.
