# ADR-0031: FakeTLS Sans-I/O transport dan nested Obfuscated2

- Status: **CI PASSED pada code head `80f31f6561c654d04ebd90dcc990764f44228199` untuk increment asli + streaming ServerHello reader (core `52973537523`, FFI `52973541273`, APK `52973544958`). Not live-verified, not a complete browser-compatible transport, and not G1 complete.**
- Tanggal: 2026-12-29 UTC.
- Scope: `stg-wire::faketls_transport` sebagai increment Sans-I/O berikutnya setelah ADR-0028/0030. Modul ini tidak membuka socket, melakukan DNS, atau menghubungi Test DC. Addendum streaming reader di bawah hanya merakit packet; socket/DNS tetap belum diimplementasikan.

## Konteks dan sumber primer

Referensi yang sama dengan checkpoint sebelumnya tetap menjadi sumber perilaku:

- gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea`: `mtproxy/faketls/faketls.go`,
  `client_hello.go`, `server_hello.go`, `record.go`, `tls.go`,
  `mtproxy/obfuscator/obfuscator.go`, dan `mtproxy/obfuscated2/keys.go`.
- Telegram Desktop `ee5819bf3913f9e61cb4135c07bb37f58798711e`: proxy secret/link
  handling hanya dipakai untuk membatasi perbedaan policy; tidak ada klaim
  kompatibilitas tdesktop lengkap.
- RustCrypto `zeroize-v1.8.1`: `Zeroizing` memberikan `Deref`/`DerefMut` dan
  zeroization pada drop. Temporary stack/register/compiler dan salinan di dalam
  dependency tidak dijamin terhapus.

Gotd menggunakan uTLS `HelloChrome_Auto` untuk ClientHello produksi. Implementasi
ini **tidak** menyalin atau mengklaim fingerprint Chrome tersebut. Ia hanya
membangun profil referensi minimum yang sudah memiliki vektor deterministik:
TLS record/handshake header, ClientHello version, 32-byte session ID, cipher suite
`0x1301`, null compression, dan SNI. Profil minimum ini untuk deterministic/mock
verification; profil browser produksi tetap merupakan gate terpisah.

## Keputusan API dan urutan handshake

1. `generate_client_hello` menerima CSPRNG injeksi, cloak host, parsed 16-byte
   key, dan `now_unix`. Ia mengembalikan record dan ClientRandom. ClientRandom
   dihitung sebagai HMAC-SHA256 atas record dengan field tersebut di-zero-kan;
   4 byte terakhir diganti dengan digest XOR timestamp little-endian.
2. `FakeTlsHandshake::begin`/`begin_with_secret` menyimpan ClientRandom dan
   mengembalikan ClientHello wire record. `complete`/`complete_with_secret`
   mengonsumsi state tersebut setelah `verify_server_hello` berhasil.
3. Setelah ServerHello diverifikasi, `Obfuscated2::handshake` membuat header 64
   byte. Header itu dikirim sebagai payload FakeTLS pertama: ChangeCipherSpec
   kemudian Application record. Payload berikutnya hanya Application record.
4. `FakeTlsTransport` menyimpan codec FakeTLS dan dua arah Obfuscated2. `feed`
   menerima fragment ciphertext; `decrypt_next` mengeluarkan satu Application
   payload yang telah didekrip; `encrypt_payload` meng-enkrip satu plaintext dan
   menambahkan record wire ke output. Tidak ada MTProto record, authorization
   key, PFS, SRP, session, atau socket yang diimplementasikan.
5. `begin_with_secret` dan `complete_with_secret` menerima `MtProxySecret` dan
   hanya mengizinkan `SecretType::FakeTls`. Simple/Secured secret ditolak dengan
   `InvalidSecretType`; full `ee` byte string tidak pernah diteruskan sebagai key.
   API byte-level tetap ada untuk deterministic tests dan adapter yang sudah
   memvalidasi parsed key/host.

## Bound, ownership, dan fail-closed behavior

- Cloak host pada profil minimum adalah DNS ASCII non-empty, maksimum 255 byte,
  label maksimum 63 byte, tanpa label kosong atau hyphen di awal/akhir. IDNA,
  IP-literal, trailing-dot, dan policy host produksi yang lebih luas tidak
  diasumsikan; input tersebut ditolak.
- ClientHello record dibatasi oleh field length TLS `u16`; allocation memakai
  `try_reserve_exact`. ServerHello memakai verifier ADR-0030, termasuk maksimum
  16 handshake records dan penolakan trailing data.
- Unread ciphertext mempunyai bound lokal `MAX_FAKE_TLS_BUFFER_BYTES`
  (1.179.720 byte pada konstanta saat ini). Caller harus menguras record dengan
  `decrypt_next` sebelum mengirim chunk besar berikutnya. Bound ini bukan
  konstanta Telegram.
- Buffer ciphertext internal dan temporary ClientHello/HMAC memakai `Zeroizing`.
  `FakeTlsHandshake` dan `FakeTlsTransport` mempunyai `Debug` yang meredact.
  Output wire/plaintext yang dikembalikan ke caller tetap menjadi tanggung jawab
  caller untuk zeroization jika berisi material sensitif.
- ServerHello verifier memerlukan packet lengkap bounded. `FakeTlsServerHelloReader`
  pada addendum streaming merakit fragment record dan menjaga suffix setelah packet;
  socket fragmentation untuk handshake dan socket/DNS I/O belum diimplementasikan.
  Payload records memang mendukung fragmentasi dan beberapa record melalui feed/drain
  berulang.
- Error handshake mengonsumsi `FakeTlsHandshake`; error pada transport menandai
  state `failed` dan menolak operasi berikutnya dengan `Failed`. Tidak ada
  fallback ke Obfuscated2 langsung, plaintext, atau koneksi tanpa obfuscation.
- Tidak ada socket, DNS, retry, deadline, cancellation, atau live probe. Owner
  koneksi masa depan wajib menutup connection pada error dan menangani
  cancellation secara terpisah.

## Verifikasi yang telah dilakukan saat penulisan

- Formatter WASM (`@dprint/rustfmt`) berhasil memproses source; ini adalah
  pemeriksaan format/sintaks, **bukan** Cargo, Clippy, atau test Rust lokal.
- Model Python independen berhasil mereproduksi record ClientHello 103 byte,
  ClientRandom, timestamp, dan ServerHello HMAC. Model OpenSSL independen
  berhasil memvalidasi header Obfuscated2 serta arah `ping` client→server dan
  `pong` server→client setelah header.
- Rust tests ditulis untuk vektor referensi, parsed-secret adapter, invalid
  host/secret/RNG, fragmentasi/CCS, record type rejection, nested mock exchange,
  dan poisoning setelah record invalid. Code head `ef3c67c…` telah diverifikasi
  melalui REST: `ci-core` run `52960557243` (host `163972125774`, supply-chain
  `163972126112`, no_std `163972126129`), `ci-android-ffi` run `52960559984`
  (job `163972135823`), dan `ci-android-apk` run `52960563095` (job
  `163972146143`) semuanya **SUCCESS**.
- Head awal `4795644…` mempunyai core `52960105969` **FAILURE** karena assertion
  test record offset; FFI `52960109033` dan APK `52960112198` saat itu SUCCESS.
  Repair `ef3c67c…` mengoreksi offset dan batch final di atas adalah bukti code
  head, bukan klaim untuk documentation-only checkpoint berikutnya.
- Annotation APK final memuat `CI-EVIDENCE run=52960563095 test=success
  lint=success asmDebug=success asmRelease=success`, tetapi juga entry
  `failure`-level untuk lint deprecation pada file UI-owned. Job agregat tetap
  SUCCESS; annotation tersebut tidak dianggap sebagai evidence review yang
  bersih dan tidak diubah oleh increment CORE ini.

## Konsekuensi dan batas bukti

Increment ini memperluas primitive menjadi transport Sans-I/O yang dapat diuji
secara deterministik, tetapi tidak menyelesaikan full production FakeTLS.
Browser-compatible ClientHello, socket/DNS integration, authorization-key/PFS/SRP,
session/network integration, `stg-net`/`stg-lab`/`stg-probe` integration,
deterministic server replay/ACK integration, physical-device verification, live
Test DC, release, G1 completion, dan `core-wave1-ready` tetap terbuka. Live Test
DC memerlukan `STG_TEST_DC_ONLY=1` plus explicit approval. Tidak ada merge PR
baru tanpa explicit **Continue**.

## Addendum — streaming ServerHello reassembly (2026-12-29)

`FakeTlsServerHelloReader` menambahkan reassembly bounded untuk packet ServerHello
sebelum verifier/HMAC. `feed` mengembalikan consumed-count relative kepada input
panggilan itu; suffix setelah Application record tidak dikonsumsi dan tetap milik
caller. `next_packet` mengembalikan packet lengkap atau `false` saat input belum
cukup. Buffer memakai `MAX_SERVER_HELLO_PACKET_BYTES`, checked arithmetic, dan
poisoning setelah structural/allocation/bound error. Packet yang telah lengkap tetap
harus diverifikasi oleh `FakeTlsHandshake::complete`; reader tidak melakukan HMAC
atau membuka socket.

Tes source mencakup fragmentasi satu byte, prefix parsial + chunk koalesen,
preservation suffix, invalid initial record, dan poisoning. Formatter WASM,
`git diff --check`, dan model Python independen adalah static checks. Exact-head
Rust CI untuk `80f31f6561c654d04ebd90dcc990764f44228199` adalah SUCCESS:
`ci-core` `52973537523`, `ci-android-ffi` `52973541273`, dan `ci-android-apk`
`52973544958`. Annotation APK mempunyai entry `failure` untuk `CI-EVIDENCE` walau
test/lint/ASM dan job agregat SUCCESS; caveat ini tidak dianggap clean evidence
review. Browser-compatible ClientHello,
socket/DNS, auth-key/PFS/SRP, session/network integration, ACK/retransmit,
physical-device, live Test DC, release, dan G1 completion tetap terbuka.
