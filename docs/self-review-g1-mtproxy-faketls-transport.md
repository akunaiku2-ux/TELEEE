# Self-review BAB 28: FakeTLS transport dan nested Obfuscated2

Status: **READY untuk PR review; code head `ef3c67c5a7cd146585cfdd75854102f6a2f20b99`
CI PASSED, bukan live-verified dan bukan G1 completion**. Review statis dilakukan
terhadap working tree setelah PR #28 merge. Tidak ada Cargo/Rustc lokal, live Test
DC, physical-device, release, atau G1-completion check yang diklaim dijalankan.

## 1. Ruang lingkup dan gate

Increment ini menambah:

- `rust/stg-wire/src/faketls_transport.rs`: minimal reference ClientHello,
  FakeTLS payload codec, nested Obfuscated2 handshake, dan Sans-I/O transport;
- ekspor modul dan akses `pub(crate)` hanya untuk HMAC/secret validation yang
  dipakai bersama oleh modul FakeTLS;
- deterministic Rust tests di dalam modul baru;
- ADR-0031, update progress/vectors, dan review ini.

Dikeluarkan secara eksplisit: full browser/uTLS-compatible ClientHello, socket
and DNS I/O, streaming socket ServerHello, CDN/candidate selection, MTProto
authorization-key/PFS/SRP, session/network integration, `stg-net`/`stg-lab`/
`stg-probe` integration, physical device, release, live Test DC, G1 completion,
dan `core-wave1-ready`. Tidak ada authorization live Test DC atau release yang
diasumsikan.

## 2. Ownership, lifetime, secret handling, dan bounds

- `FakeTlsHandshake` menyimpan hanya ClientRandom dan zeroize pada drop;
  `complete` mengonsumsi state sehingga verification failure tidak dapat
  di-retry dengan state yang sama. `FakeTlsTransport` dan handshake state tidak
  derive `Debug`; keduanya meredact output.
- `MtProxySecret` adapter hanya menerima `SecretType::FakeTls`. Key 16 byte dan
  cloak host diambil melalui accessor parsed secret; simple/secured secret dan
  full encoded/`ee` input tidak silently dipakai sebagai HMAC key.
- `generate_client_hello` memakai RNG injeksi untuk session ID, tidak memilih
  OS RNG atau wall clock tersembunyi. Body, handshake message, record, HMAC, dan
  ciphertext temporary memakai `Zeroizing` di mana relevan. `session_id` juga
  di-zeroize setelah copy.
- Host dibatasi 255 byte dan divalidasi sebagai DNS ASCII pada profil minimum.
  Semua panjang SNI/extension/handshake dihitung dengan checked arithmetic dan
  dibatasi field TLS `u16`; allocation memakai `try_reserve_exact`.
- Unread ciphertext dibatasi oleh `MAX_FAKE_TLS_BUFFER_BYTES`; input yang
  melebihi bound menolak dan mempoison transport. Record decoder tetap
  borrower-bound terhadap buffer internal. Output caller-owned tidak diklaim
  ter-zeroize otomatis; caller harus memakai zeroizing buffer untuk plaintext
  sensitif.
- Transport error men-set `failed`; operasi berikutnya mengembalikan
  `FakeTlsTransportError::Failed`. Tidak ada fallback ke plaintext/direct
  Obfuscated2. Tidak ada socket, retry, deadline, cancellation, atau global
  mutable state.

## 3. Referensi dan mismatch policy

Sumber primer gotd pin `fa000d40…` dibaca pada FakeTLS ClientHello, ServerHello,
record, obfuscator, dan Obfuscated2 keys. Urutan yang diikuti adalah:

1. ClientHello dengan HMAC/timestamp di ClientRandom;
2. verifikasi ServerHello HMAC atas `client_random || packet` dengan
   ServerRandom di-zero-kan;
3. Obfuscated2 header 64 byte nested inside FakeTLS;
4. ChangeCipherSpec hanya pada FakeTLS payload pertama, kemudian Application
   records; dua arah CTR tidak di-reset pada fragmentasi.

Perbedaan penting yang tidak disembunyikan: gotd memakai uTLS
`HelloChrome_Auto`, sedangkan modul ini hanya minimal reference profile dengan
SNI dan cipher suite `0x1301`. Ia bukan pengganti fingerprint browser produksi
dan bukan bukti server akan menerima ClientHello. Parser tdesktop/Web tetap
tidak digeneralisasi. Zeroizing tidak menjamin temporary stack/register/compiler
atau salinan dependency.

## 4. Static and independent verification

- Formatter WASM berhasil memproses `faketls_transport.rs`, `faketls.rs`, dan
  `lib.rs`; `git diff --check` tidak menemukan whitespace error. Ini bukan
  kompilasi atau test Rust.
- Python independent HMAC model PASS: record ClientHello tepat 103 byte,
  ClientRandom
  `fc16c92b18936d0fda2e5fb84cc506321089b391171ccf14b61204e75a808170`,
  timestamp 1.286.736.061, dan ServerHello packet 111 byte. Model juga memeriksa
  zeroing, first-28 digest, timestamp XOR, dan ServerHello HMAC.
- Python/OpenSSL independent CTR model PASS untuk nested header dengan random
  `0x11`, protocol `dd dd dd dd`, DC wire 10002. `ping` client→server dan `pong`
  server→client recovered setelah consumption header 64 byte. Ini hanya model,
  bukan test Rust atau live exchange.
- Rust source tests mencakup exact ClientHello vector, parsed-secret adapter,
  invalid host/secret/RNG, fragmentation dan CCS skipping, handshake/alert
  rejection, nested bidirectional mock exchange, dan poisoning after invalid
  record. Code head `ef3c67c…` lulus remote: `ci-core` run `52960557243`
  (host `163972125774`, supply-chain `163972126112`, no_std `163972126129`),
  `ci-android-ffi` run `52960559984` (job `163972135823`), dan `ci-android-apk`
  run `52960563095` (job `163972146143`), semuanya **SUCCESS**.
- Head awal `4795644…` gagal core `52960105969` pada assertion offset record
  tes; FFI `52960109033` dan APK `52960112198` saat itu SUCCESS. Repair
  `ef3c67c…` adalah satu-line correction dan batch final di atas adalah bukti
  code head. Log job tidak dapat diambil karena EOF yang diketahui; conclusion
  dan job diverifikasi melalui REST, bukan dari log yang diasumsikan.
- Annotation APK final memuat notice `CI-EVIDENCE` dengan test/lint/asm success,
  tetapi juga failure-level lint deprecation pada path UI-owned. Job agregat
  SUCCESS; annotation tersebut dicatat sebagai caveat, bukan evidence bersih.

## 5. Review findings yang diperbaiki

1. Konstruksi ClientHello awal hanya membungkus body dan belum menambahkan
   handshake type/length24. Dikoreksi menjadi record header || handshake header
   || body sehingga offset ClientRandom 11 dan vektor 103 byte benar.
2. Tes nested awal mengasumsikan CCS pada payload setelah header. Dikoreksi:
   header pertama memiliki CCS, payload berikutnya hanya Application record;
   tes membaca record dari offset yang benar.
3. Tes arah awal akan decrypting outbound sendiri. Dikoreksi dengan mock server
   `Obfuscated2::accept`: server decrypt client payload dan encrypt response;
   client decrypt response dengan arah inbound yang benar.
4. API byte-level awal terlalu longgar untuk integrasi parser. Ditambahkan
   `begin_with_secret`/`complete_with_secret` yang fail-closed pada jenis secret.
5. Coercion `Zeroizing` dan allocation/error paths ditinjau; slice/mut slice
   dibuat eksplisit dan allocation failure mempoison transport.
6. Buffer input diberi bound eksplisit dan state error dipoison; tidak ada
   fallback atau reset CTR diam-diam.
7. Source `zeroize 1.8.1` tidak mempunyai `Zeroizing::into_inner`. Pemanggilan
   awal diganti dengan `owned_copy` fallible ke `Vec<u8>`; temporary zeroizing
   tetap di-zeroize pada drop dan wire output tetap owned.

## 6. Risiko sisa dan follow-up

- Minimal reference ClientHello belum diverifikasi terhadap server MTProxy
  produksi dan bukan profil Chrome lengkap.
- Handshake ServerHello masih memerlukan packet lengkap bounded; socket
  fragmentation, DNS, timeout, cancellation, dan connection ownership belum
  diimplementasikan.
- Auth-key/PFS/SRP, MTProto session/`seq_no`, ACK/retransmit, `stg-net`
  integration, Lab/probe/core/FFI integration, deterministic replay/ACK tests,
  physical-device, dan live Test DC tetap menjadi gate berikutnya.
- Code head `ef3c67c…` telah mempunyai CI PASSED seperti dicatat di atas.
  Dokumentasi-only checkpoint berikutnya memakai `[skip ci]`; evidence head
  dokumentasi diverifikasi/di-record terpisah di PR #31/Status Board #2 dan tidak
  diinferensikan dari code head.

Keputusan reviewer: **READY untuk PR review; code-head CI PASSED**. Bukan
`G1 complete`, bukan live-verified, dan bukan release-ready. Merge PR #31
memerlukan explicit **Continue**.
