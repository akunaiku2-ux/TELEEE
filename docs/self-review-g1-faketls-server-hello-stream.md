# Self-review BAB 28: FakeTLS streaming ServerHello reassembly

Status: **CI PASSED pada exact code head `80f31f6561c654d04ebd90dcc990764f44228199`; bukan live-verified dan bukan G1 completion**.
Review statis dilakukan setelah PR #31 ter-merge di `003ab484b13641af5f6e36a2c2be229248d99ea9`.
Tidak ada Cargo/Rustc lokal, live Test DC, physical-device, release, atau G1-completion
check yang diklaim dijalankan.

## 1. Ruang lingkup dan gate

Increment ini menambah `FakeTlsServerHelloReader` di
`rust/stg-wire/src/faketls_transport.rs` dan deterministic Rust tests untuk:

- fragmentasi satu byte dan buffer parsial sebelum chunk koalesen;
- penentuan boundary packet berdasarkan struktur TLS record;
- pemisahan suffix setelah packet sehingga bytes transport berikutnya tidak
  dikonsumsi atau disimpan sebagai bagian ServerHello;
- penolakan record awal yang bukan Handshake dan poisoning setelah error.

Reader hanya merakit packet. Autentikasi HMAC tetap dilakukan oleh
`FakeTlsHandshake::complete`/`verify_server_hello` pada packet yang telah lengkap.
Dikeluarkan secara eksplisit: socket/DNS I/O, browser/uTLS-compatible ClientHello,
auth-key/PFS/SRP, session/network/Lab/probe/core/FFI integration, ACK/retransmit,
physical device, release, live Test DC, G1 completion, dan `core-wave1-ready`.
Tidak ada authorization live Test DC atau release yang diasumsikan.

## 2. API, ownership, dan consumed-count contract

`feed(&mut self, input: &[u8]) -> Result<usize, FakeTlsTransportError>` mengembalikan
jumlah byte dari input *pada panggilan itu* yang dipakai reader. Jika packet lengkap
berakhir sebelum input habis, suffix tidak dikonsumsi dan tidak disimpan. Caller
memanggil `next_packet(&mut Vec<u8>)` untuk mengambil packet, lalu meneruskan suffix
ke layer berikutnya. Jika packet sudah siap, `feed` mengembalikan zero; caller wajib
mengambil packet dahulu. `next_packet` mengembalikan `false` selama packet incomplete.

Invariant internal dijaga agar buffer berisi tepat satu packet ketika `next_packet`
dipanggil. Setiap suffix yang sempat ikut dalam chunk di-zero-kan sebelum buffer
ditruncate. Output packet adalah owned `Vec<u8>` milik caller; output tidak diklaim
ter-zeroize otomatis. Buffer internal memakai `Zeroizing<Vec<u8>>` dan di-zero-kan
saat packet diambil.

## 3. Bound, error, dan fail-closed behavior

- Buffer dibatasi oleh `MAX_SERVER_HELLO_PACKET_BYTES`; feed memotong chunk pada
  kapasitas yang tersisa sehingga input besar tidak menyebabkan allocation tak-terbatas.
- `decode_record` dipakai untuk validasi version/length dan untuk membedakan
  incomplete dari record lengkap. Struktur mengikuti verifier existing: first
  Handshake, Handshake berikutnya sampai ChangeCipherSpec, lalu Application record.
- Checked arithmetic dipakai untuk offset, kapasitas, dan consumed-count. Error
  aritmetika, bound, allocation, parser, dan output allocation mempoison reader;
  operasi berikutnya mengembalikan `Failed`.
- Reader tidak melakukan HMAC sendiri dan tidak memberikan fallback ke packet
  partial, plaintext, atau direct Obfuscated2. Socket EOF, timeout, retry, dan
  cancellation tetap tanggung jawab owner koneksi yang belum diimplementasikan.
- `Debug` meredact state. Tidak ada socket, DNS, global mutable state, atau live probe.

## 4. Referensi dan static verification

Sumber perilaku tetap gotd pin `fa000d40b71cadc554e5129ba2612ab11d46d9ea` untuk
FakeTLS record/ServerHello dan verifier ADR-0030/0031. Reader tidak mengklaim
uTLS Chrome fingerprint atau kompatibilitas server produksi.

- Formatter WASM `@dprint/formatter` + `@dprint/rustfmt` berhasil memproses
  `faketls_transport.rs`; `git diff --check` lulus. Ini hanya static formatting/syntax
  check, bukan Cargo, Clippy, atau test Rust lokal.
- Model Python independen berhasil membaca fixture 103-byte ClientHello dan
  111-byte ServerHello, mencocokkan ServerRandom/HMAC, serta mensimulasikan
  fragmentasi satu byte, buffer parsial + chunk koalesen, dan preservation suffix.
  Model ini bukan bukti eksekusi Rust atau live handshake.
- Source tests menambahkan coverage untuk fragmentation, coalesced suffix,
  invalid initial record, dan poisoning. Exact-head remote CI pada
  `80f31f6561c654d04ebd90dcc990764f44228199` diverifikasi melalui REST:
  `ci-core` `52973537523` (host `164015090550`, supply-chain `164015090874`,
  no_std `164015090950`), `ci-android-ffi` `52973541273` (job `164015101528`),
  dan `ci-android-apk` `52973544958` (job `164015123802`) semuanya **SUCCESS**.
  Annotation APK memuat entry `failure` untuk `CI-EVIDENCE` walaupun test/lint/ASM
  dan job agregat SUCCESS; ini dicatat sebagai caveat, bukan clean evidence review.
  Head `5d14631…` adalah repair history message-only dan run-nya tidak dipakai
  sebagai bukti final untuk head `80f31f6…`.

## 5. Review findings yang diperbaiki

1. Constructor publik awal tidak memiliki `Default`; ditambahkan agar Clippy
   `new_without_default` dengan `-D warnings` tidak gagal.
2. Error `checked_sub`/`checked_add` awal tidak selalu mempoison state; seluruh
   path error sekarang men-set `failed` sebelum kembali.
3. Consumed-count awal berisiko salah bila packet selesai dalam chunk setelah
   buffer parsial; ditambahkan checked subtraction dan guard `current <= consumed`.
   Tes koalesen dengan prefix 20 byte mencakup kasus ini.
4. Suffix setelah Application record tidak boleh ikut diverifikasi sebagai
   ServerHello atau hilang dari caller; reader truncate pada boundary dan tes
   memeriksa consumed-count serta suffix berikutnya.

## 6. Risiko sisa dan follow-up

- Reader belum terhubung ke socket/DNS atau connection owner; streaming socket
  handshake, deadline, retry, dan cancellation tetap terbuka.
- Minimal reference ClientHello belum diverifikasi terhadap server MTProxy produksi
  dan bukan profil browser lengkap.
- Auth-key/PFS/SRP, MTProto session/`seq_no`, ACK/retransmit, `stg-net` integration,
  Lab/probe/core/FFI integration, deterministic replay/ACK tests, physical-device,
  dan live Test DC tetap menjadi gate berikutnya.
- Merge PR baru untuk increment ini memerlukan explicit **Continue**. Hasil CI,
  merge, release, atau live Test DC tidak boleh diinferensikan dari review ini.

Keputusan reviewer: **CI PASSED pada exact code head `80f31f6…`**, bukan `G1
complete`, bukan live-verified, dan bukan release-ready. Merge PR #33 memerlukan
explicit **Continue**.
