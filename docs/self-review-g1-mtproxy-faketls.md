# Self-review BAB 28: MTProxy parsing dan FakeTLS primitives

Status: READY untuk PR; **code head `01cbfa2869b139c62928df4ea098c32e60486278`
CI-verified, bukan G1 completion**. Review awal dilakukan 2026-12-29 UTC terhadap
source working tree. Tidak ada Cargo/Rustc lokal, live Test DC, physical-device,
or release check yang diklaim dijalankan; GitHub Actions digunakan untuk
verifikasi remote yang dicatat di bawah.

## 1. Ruang lingkup dan gate

Increment ini hanya menambah `stg-wire::mtproxy` dan `stg-wire::faketls`:
- parsing raw/encoded secret dan dua share-link reference;
- penyimpanan key zeroizing, redaction, bounded parsing;
- TLS record encode/decode dengan payload `u16`;
- ClientHello digest/timestamp dan ServerHello HMAC verifier Sans-I/O;
- synthetic deterministic tests dan documentation.

Dikeluarkan secara eksplisit: ClientHello browser generation, FakeTLS handshake
socket dan nesting, DNS/IDNA/SNI policy, CDN/candidate selection, direct TCP/
MTProxy transport, authorization-key/PFS/SRP, seq_no session behavior, stg-net
integration, Lab/probe, core/FFI login integration, physical device, release,
live Test DC, G1 completion, dan `core-wave1-ready`. Tidak ada authorization
live Test DC atau release yang diasumsikan.

## 2. Ownership, lifetime, dan fail-closed paths

- `MtProxySecret` menyimpan `Zeroizing<[u8; 16]>` tanpa derive `Debug`; accessor
  key eksplisit dan `Debug` meredact key/host. `MtProxyLink` juga meredact secret.
- Key dibuat sebagai `Zeroizing` sejak copy pada semua branch. Error setelah
  copy juga menjatuhkan buffer zeroizing; error tidak mengembalikan secret.
- `parse_encoded_secret` menerima hex, Base64URL unpadded, atau padded sesuai
  reference gotd. Decoded buffer dikembalikan dalam `Zeroizing<Vec<u8>>`.
- Query decode memakai buffer zeroizing. Server/host string di-copy dengan
  `try_reserve_exact`; alokasi fail-closed melalui `AllocationFailed`.
- Raw secret dibatasi 272 byte; encoded 1.024 byte; link 2.048 byte; server 255
  byte. Tidak ada input yang di-resolve atau dibuka sebagai socket.
- Record decoder tidak membacanya di luar input. Truncated input mengembalikan
  `None`; verifier mengubahnya menjadi `UnexpectedEof`. High-level ServerHello
  rejects trailing bytes, unknown/unexpected record types, missing CCS, dan
  excessive handshake records.
- HMAC secret harus tepat 16 byte. Perbandingan memakai `subtle::ConstantTimeEq`.
  ClientHello first 28 digest bytes dan timestamp diperiksa; ServerHello seluruh
  32 HMAC bytes diperiksa. Wrong key/random/tamper tidak menghasilkan fallback.

## 2.1 Ownership, recovery, jaringan, dan cancellation

- Input record/secret/link dipinjam (`&[u8]`/`&str`); output owned (`MtProxyLink`,
  `MtProxySecret`, `Vec<u8>`, atau consumed length) dan lifetime record borrows
  tetap tied ke input. Tidak ada mutable global state atau lock.
- Parser bersifat stateless. Tidak ada crash recovery/state machine yang perlu
  dipulihkan; allocation failure mengembalikan error bertipe dan buffer sementara
  zeroizing dibuang. Tidak ada socket, server response, retry, atau network error
  yang diimplementasikan dalam increment ini.
- Tidak ada `.await`, task, atau cancellation point. Pemanggil yang nanti membuka
  socket harus menangani cancellation dan menutup connection pada error;
  tanggung jawab itu belum diimplementasikan di sini.
- Semua input attacker-controlled dibatasi oleh konstanta modul dan diperiksa
  sebelum slicing/copy. Time diinjeksikan melalui `now_unix`; tidak ada CSPRNG,
  wall clock, DNS, atau randomness tersembunyi pada verifier. Fixture bersifat
  deterministic.

## 3. Referensi dan mismatch policy

Sumber primer dibaca: gotd pin `fa000d40…` pada `mtproxy/secret.go`, secret test,
example MTProxy connect, dan FakeTLS source/test; tdesktop pin `ee5819bf…` pada
`mtproto_proxy_data.cpp`, `boxes/connection_box.cpp`, dan
`core/local_url_handlers.cpp`; RustCrypto `MACs` tag `hmac-v0.13.0` commit
`0236c8eb…` pada Cargo.toml, lib.rs, dan block_api.rs.

Perbedaan yang penting:
- gotd memilih Simple/Secured/TLS berdasarkan length dan tag; tdesktop memiliki
  status/policy tambahan pada beberapa decoded secret. Caller `connection_box.cpp`
  juga menunjukkan local URL case-insensitive dan normalisasi Base64, sedangkan
  branch `Unsupported` >=21 byte `0xEE` berada di path Web. Implementasi mengikuti
  aturan raw gotd dan canonical Base64URL yang dicatat dalam ADR-0030; ia tidak
  menggeneralisasi branch Web atau mengklaim parser tdesktop lengkap.
- Example gotd adalah reference parser, bukan bukti kompatibilitas semua client.
- HMAC 0.13 memakai `KeyInit` dan `Mac`; fitur `zeroize` meneruskan ke
  `digest/zeroize`. Lockfile tidak menambah dependency paket baru dan entry HMAC
  tetap hanya memiliki `digest`.

## 4. Test evidence dan keterbatasan

- Python independent HMAC model PASS untuk vektor sintetis ClientHello dan
  ServerHello yang strukturnya konsisten; record walk juga lulus. Model yang sama
  juga memverifikasi fixture ServerHello aktual gotd `alexbers.hex` dan
  `mtgv2.hex` dengan secret/client-random dari test source. Ini hanya pemeriksaan
  statis, bukan Rust test atau live verification.
- Rust source tests mencakup secret/link vectors, invalid input, Debug redaction,
  record codec, payload 20.000 byte, batas tepat 65.535 byte dan penolakan 65.536
  byte, packet bound, HMAC vectors, tamper, wrong key, truncated, trailing, missing
  CCS, excessive records, dan unknown record type.
- Code head `01cbfa2869b139c62928df4ea098c32e60486278` telah diverifikasi melalui
  REST API: `ci-core` run `52955362609` **SUCCESS** (host fmt/clippy/tests job
  `163954902120`, supply-chain job `163954901888`, no_std job `163954902382`),
  `ci-android-ffi` run `52955362615` **SUCCESS** (job `163954903908`), dan
  `ci-android-apk` run `52955362638` **SUCCESS** (job `163954904755`). Host
  `cargo test --workspace --locked` lulus pada run tersebut. Head dokumentasi-only
  berikutnya menggunakan `[skip ci]`; hasil exact-head-nya dicatat di PR/Status
  Board, bukan diasumsikan di review ini.
- Synthetic vectors bukan handshake live. Test DC hanya jika `STG_TEST_DC_ONLY=1`
  dan explicit user authorization diberikan; keduanya belum dipenuhi.

## 5. Review findings yang diperbaiki

1. `format!` tanpa `alloc::` pada no_std tests diperbaiki; `ToOwned` dihapus
   karena alokasi string memakai helper fallible.
2. Direct dependencies `base64` dan `hmac` ditambahkan; ekspor modul ditambahkan.
3. Key temporary awal tidak zeroized pada error host; copy key dipindahkan ke
   `Zeroizing` sejak awal semua branch.
4. HMAC API awal diasumsikan dari `Mac`; source primer menunjukkan `KeyInit`.
   Import dan constructor diperbaiki sesuai tag source.
5. Lockfile awal menambahkan `zeroize` ke paket HMAC; dikoreksi karena fitur itu
   meneruskan ke `digest/zeroize` dan Cargo.lock tetap memakai dependency `digest`.
6. Client random dan timestamp memakai slice untuk `ConstantTimeEq`; perbaikan
   Clippy menghilangkan borrow berlebihan tanpa mengubah perbandingan constant-time.
7. Output HMAC dikopikan ke array `[u8; 32]` tanpa asumsi konversi array crate.
8. `Vec::drain` yang tidak dikonsumsi di test diganti dengan `drop(drain(...))`
   untuk menghindari warning/Clippy `-D warnings`; offset CCS diuji secara dinamis
   setelah fixture ServerHello diganti dengan record yang strukturnya konsisten.
9. Timestamp ClientHello awalnya dibandingkan dengan operator biasa; sekarang
   menggunakan `ConstantTimeEq` seperti pemeriksaan digest.
10. Test trailing ClientHello awalnya memindahkan `record` lalu masih memakainya;
    sekarang memakai clone sehingga ownership test benar.
11. Checkpoint CI pertama menemukan lock entry `base64` ambigu dan formatting;
    entry dikoreksi ke `base64 0.22.1`, source diformat, dan tiga lint borrowing
    diperbaiki. Batch final di atas adalah bukti code head, bukan klaim untuk head
    dokumentasi-only.

## 6. Risiko sisa dan follow-up

- API verifier ClientHello bukan parser/validator browser ClientHello lengkap.
- Parser link sengaja fail-closed pada parameter unknown dan hanya mendukung
  canonical gotd/Base64URL; semantics tdesktop yang lebih luas belum diimplementasi
  atau diverifikasi, meskipun caller source relevan sudah dibaca.
- Zeroizing tidak menjamin semua temporary stack/register/compiler atau salinan
  di dalam dependency; batas ini dicatat, bukan diklaim hilang.
- Build no_std dan Android FFI/APK telah diverifikasi pada code head di atas;
  ini bukan mock server, physical-device test, atau live handshake. Gate tersebut
  tetap dibuktikan terpisah.
- Keputusan berikutnya hanya satu increment; approval merge tidak otomatis dan
  approval PR #26 sebelumnya sudah consumed.

Keputusan reviewer: **READY untuk PR review; code-head CI PASSED**, bukan
`G1 complete`, bukan live-verified, dan bukan release-ready.
