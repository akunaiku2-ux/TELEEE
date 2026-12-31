# ADR-0030: MTProxy link parsing dan FakeTLS primitives

- Status: **CI PASSED pada code head `01cbfa2869b139c62928df4ea098c32e60486278` — pure-Rust Sans-I/O primitive checkpoint; not a complete FakeTLS handshake, live-verified, or G1 complete.**
- Tanggal: 2026-12-29 UTC.
- Scope: `stg-wire::mtproxy` dan `stg-wire::faketls` untuk parsing secret/link,
  bounded TLS record codec, ClientRandom digest/timestamp verification, dan
  ServerHello HMAC verification. Tidak ada socket, DNS, ClientHello generator,
  authorization-key/PFS/SRP, session/network integration, atau live Test DC.

## Konteks dan sumber primer

Referensi yang dipin dan dibaca langsung:

- gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea`:
  `mtproxy/secret.go`, `mtproxy/secret_test.go`,
  `examples/mtproxy-connect/main.go`, `mtproxy/faketls/*.go`, dan
  `mtproxy/obfuscated2/keys.go`.
  Example source menetapkan bentuk `tg://proxy?server=...&port=...&secret=...`
  dan `https://t.me/proxy?...`, serta decoding hex/Base64URL.
- Telegram Desktop `ee5819bf3913f9e61cb4135c07bb37f58798711e`:
  `Telegram/SourceFiles/mtproto/mtproto_proxy_data.cpp` untuk status secret dan
  `Telegram/SourceFiles/boxes/connection_box.cpp` untuk `ProxyDataFromLocalUrl`,
  `ProxyDataFromFields`, dan serialisasi link. Caller tdesktop juga membaca
  `core/local_url_handlers.cpp` untuk konversi public proxy link ke local URL.
  Tdesktop menerima local URL case-insensitive dan menormalkan `+`/`/` menjadi
  `-`/`_`; policy Web/MTProxy dan status-nya tidak sama dengan gotd. Parser ini
  sengaja hanya menerima bentuk kanonik gotd dan Base64URL, sehingga bukan
  kompatibilitas tdesktop lengkap.
- RustCrypto `MACs`, tag `hmac-v0.13.0` pada commit
  `0236c8eb50098dd7f277a71ab89caaeb1e7314df`: `hmac/Cargo.toml`,
  `hmac/src/lib.rs`, dan `hmac/src/block_api.rs` untuk API `KeyInit`/`Mac` dan
  fitur `zeroize = ["digest/zeroize"]`.

Source tersebut adalah referensi perilaku, bukan wrapper Telegram, bukti
kompatibilitas live, atau otorisasi probe Test DC.

## Keputusan

1. `parse_secret` mengikuti aturan length/tag gotd: 16 byte adalah Simple,
   17 byte adalah Secured, dan input lebih panjang adalah kandidat FakeTLS dengan
   cloak host. Tag yang diterima adalah `ef`, `ee`, atau `dd`. Simple dan FakeTLS
   memakai default Padded Intermediate sesuai constructor gotd; Secured memakai
   tag-nya. `obfuscated2_key` hanya mengeluarkan key untuk Simple/Secured dan
   menolak FakeTLS agar tidak disalahartikan sebagai Obfuscated2 biasa.
2. Parser link hanya menerima dua bentuk yang memiliki referensi di atas.
   Parameter `server`, `port`, dan `secret` wajib unik; parameter lain, fragment,
   encoding percent yang rusak, port non-desimal, port 0, dan port di atas 65535
   ditolak. Percent decoding dan `+` mengikuti query decoding, tetapi server tidak
   di-resolve dan IDNA/DNS diserahkan ke adapter yang terverifikasi.
3. Secret key disimpan dalam `Zeroizing<[u8; 16]>` sejak copy awal, termasuk jalur
   error. Buffer decoded dan packet sementara memakai zeroizing/bounded allocation.
   Error dan `Debug` tidak memuat key, encoded secret, cloak host, atau payload.
4. FakeTLS record memakai header 5 byte dan payload maksimum `u16::MAX` (65.535
   byte). Versi yang diterima adalah TLS 1.0–1.3 sesuai gotd. Decoder mengembalikan
   `Ok(None)` untuk input belum lengkap; high-level verifier mengubahnya menjadi
   error bertipe. Unknown record type tidak diubah menjadi plaintext.
5. `verify_client_hello_digest` hanya memeriksa HMAC-SHA256 atas record dengan
   ClientRandom di-zero-kan, 28 byte digest pertama, dan timestamp little-endian
   pada 4 byte terakhir. Ia **tidak** memvalidasi SNI, session ID, cipher suite,
   atau fingerprint browser. `verify_server_hello` memeriksa urutan record,
   maksimum 16 handshake record, ChangeCipherSpec, certificate Application record,
   HMAC atas `client_random || packet`, dan menolak trailing bytes.
6. `hmac 0.13.0` dan `base64 0.22.1` sudah terdapat dalam lock graph. `stg-wire`
   menambahkannya sebagai direct dependency tanpa paket baru. Karena graph juga
   memuat `base64 0.23.1`, lock entry `stg-wire` menggunakan `base64 0.22.1`.
   Fitur HMAC `zeroize` meneruskan ke `digest/zeroize`; `sha2/zeroize` sudah aktif.
   Temporary stack, register, atau salinan compiler tidak dijamin terhapus oleh fitur tersebut.

## Batas dan kegagalan

- Raw secret maksimum 272 byte (tag + 16-byte key + cloak host 255 byte);
  encoded secret maksimum 1.024 byte; link maksimum 2.048 byte; server maksimum
  255 byte. Alokasi menggunakan `try_reserve_exact` dan error `AllocationFailed`.
- Satu TLS record maksimum 65.540 byte termasuk header. ServerHello packet
  maksimum 18 record: first record, sampai 16 record dalam CCS scan (termasuk
  CCS), lalu certificate record. Input yang melebihi bound ditolak sebelum copy.
- Cloak host harus UTF-8, non-empty, dan bebas control/whitespace. Validasi DNS,
  IDNA, SNI, dan kebijakan host produksi tetap menjadi tanggung jawab adapter.
- gotd dan tdesktop memiliki perbedaan status untuk beberapa bentuk 17 byte dan
  secret panjang. Branch tdesktop `Unsupported` untuk decoded secret >=21 byte
  berawalan `0xEE` berada di path Web `status()`; caller MTProxy non-Web
  mendelegasikan ke `MtprotoPasswordStatus`. Implementasi ini mengikuti aturan
  raw gotd yang disebut di atas ditambah bound lokal; ia tidak menggeneralisasi
  branch Web tersebut atau mengklaim kompatibilitas tdesktop/server.
- Tidak ada fallback ke direct Obfuscated2, plaintext, atau koneksi tanpa
  obfuscation ketika FakeTLS atau struktur input tidak didukung.

## Verifikasi dan batas bukti

- Test deterministik mencakup vektor gotd secret, hex/Base64URL padded dan
  unpadded, kedua bentuk link, codec/tag, malformed input, record round-trip,
  payload 20.000 byte, batas `u16`, ClientHello digest/timestamp, ServerHello
  HMAC, tamper, wrong key, truncated input, trailing data, dan excessive records.
- Vektor ClientHello/ServerHello sintetis dihitung independen dengan Python
  `hmac`/`hashlib`; hex dan provenance ada di `docs/mtproxy-faketls-vectors.md`.
  Model Python juga memverifikasi fixture ServerHello gotd `alexbers.hex` dan
  `mtgv2.hex`. Semua hasil model tersebut hanya pemeriksaan statis, bukan bukti
  Rust test atau live handshake.
- Tidak ada Cargo/Rustc lokal yang dijalankan. Code head
  `01cbfa2869b139c62928df4ea098c32e60486278` telah diverifikasi melalui REST API:
  `ci-core` run `52955362609` (host `163954902120`, supply-chain `163954901888`,
  no_std `163954902382`), `ci-android-ffi` run `52955362615` (job
  `163954903908`), dan `ci-android-apk` run `52955362638` (job `163954904755`)
  semuanya **SUCCESS**. Head dokumentasi-only berikutnya menggunakan `[skip ci]`;
  hasil exact-head-nya dicatat di PR #28 dan Status Board #2.
- Increment ini belum mengimplementasikan ClientHello browser generation,
  FakeTLS socket handshake/nesting, DNS, CDN/candidate selection, auth-key/PFS/SRP,
  session/network integration, live Test DC, physical-device, release, G1
  completion, atau `core-wave1-ready`.

ADR-0031 mencatat increment berikutnya untuk `faketls_transport`:
minimal reference ClientHello, FakeTLS payload records, dan nested Obfuscated2
Sans-I/O. Scope historis ADR-0030 tetap berlaku; code head `ef3c67c…` telah CI
PASSED, tetapi documentation-only checkpoint tidak memiliki run ID yang
diinferensikan dan batas live/G1 di atas tetap berlaku.
