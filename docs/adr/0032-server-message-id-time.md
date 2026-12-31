# ADR-0032: Server message identifiers and synchronized server time

- Status: **CI PASSED pada code head `281fefeead17738a2e90b0b4cb27b4613d3cb5d3` (core `52977304652`, FFI `52977304634`, APK `52977304564`). Checkpoint dokumentasi-only berikutnya; not live-verified, not G1 complete, and not released.**
- Tanggal: 2026-12-29 UTC.
- Scope: `rust/stg-wire/src/message_id.rs`, the shared receive-time call in
  `rust/stg-wire/src/record.rs`, deterministic tests, and this documentation.
  This is a Sans-I/O protocol-policy increment. It does not open sockets, perform
  DNS, implement authorization-key/PFS/SRP, create a session, or contact a Test DC.

## Konteks dan sumber primer

Referensi yang dipin dan dibaca langsung adalah gotd/td commit
`fa000d40b71cadc554e5129ba2612ab11d46d9ea`:

- `proto/message_id.go` dan `proto/message_id_test.go` untuk layout `msg_id`,
  yield client `00`, server response `01`, from-server `11`, jitter 22 bit,
  fallback monotonic, dan vektor `0x5bbe8e4e0000e428`.
- `mtproto/server_time.go` dan `mtproto/server_time_test.go` untuk offset
  server-minus-local, penggantian seed pada observasi pertama, minimum kenaikan
  100 mikrodetik, dan reset eksplisit dari notifikasi waktu.

Gotd adalah referensi perilaku, bukan wrapper Telegram, bukti kompatibilitas live,
atau otorisasi probe. Allocator client yang sudah ada di `service.rs` sengaja tidak
diangkat ulang atau diubah; server allocator mempunyai state sendiri agar dua
stream tidak saling menimpa monotonic counter.

## Keputusan API

1. `MessageType` dan `message_type` memetakan two low bits secara eksplisit:
   `0 -> Client`, `1 -> ServerResponse`, `3 -> FromServer`. Yield `2` dan ID
   nonpositif menghasilkan typed error, bukan diinterpretasikan sebagai client.
2. `message_creation_nanos` mengembalikan waktu perkiraan dalam Unix nanoseconds
   dengan aritmetika integer: detik dari 32 bit tinggi dan fraksi dari 32 bit
   rendah. Low word nol untuk client ID ditolak. Jitter tetap merupakan bagian
   dari fraksi yang didekode, sebagaimana referensi gotd.
3. `ServerMessageIdAllocator::next(now_unix_nanos, jitter, kind)` hanya menerima
   `ServerResponse` atau `FromServer`. Ia memakai yield yang sesuai, XOR 22 bit
   jitter non-secret dari caller, dan fallback monotonic berbasis langkah kelipatan
   empat. `reset_for_new_session` adalah satu-satunya cara menghapus `last`;
   reset tersebut tidak boleh dipakai untuk melewati monotonicitas dalam sesi yang
   sama. Kegagalan alokasi tidak mengubah state.
4. `ServerTime` menyimpan offset server-minus-local sebagai `Option<i64>` dan flag
   observasi. `new` tidak mempunyai offset; `with_seed`/`seed` adalah input eksplisit
   yang dapat berasal dari persistensi yang dipercaya. `server_now` gagal dengan
   `TimeNotInitialized` jika belum ada seed/observasi, sehingga tidak ada fallback
   diam-diam ke jam lokal.
5. Observasi pertama dari ID server response/from-server menggantikan seed, termasuk
   ke arah bawah. Observasi berikutnya hanya menaikkan offset bila selisihnya lebih
   besar dari offset saat ini plus 100 mikrodetik. `reset_message` adalah jalur
   eksplisit untuk koreksi ke bawah, misalnya notifikasi `bad_msg_notification`
   kode 17; untuk kode tersebut caller harus memakai `msg_id` notifikasi sendiri,
   bukan `bad_msg_id`. Reset offset tidak otomatis me-reset session atau mengirim
   resend.
6. `validate_server_message_id(msg_id, server_now_unix_seconds)` hanya menerima
   yield server `01`/`11` dan memeriksa jendela tertutup `[-300s, +30s]` pada
   nanosecond precision. `record::validate_received_record` sekarang memanggil
   fungsi ini sebelum `ReplayTracker::observe`; mapping error ke `RecordError`
   dipertahankan agar waktu tidak sinkron, ID invalid, overflow, dan luar window
   tetap typed dan fail-closed.

## Ownership, state, dan batas kegagalan

- Modul ini tidak melakukan alokasi, socket, DNS, RNG, clock read, enkripsi, atau
  I/O. Caller menyediakan waktu dan jitter; tidak ada CSPRNG tersembunyi.
- Semua perkalian/penjumlahan waktu dan fallback memakai checked arithmetic.
  Error invalid time, overflow, yield unknown, type salah, dan window violation
  tidak mengubah allocator/offset state. Tidak ada plaintext atau fallback tanpa
  verifikasi.
- `ServerTime::observe_message` dan `reset_message` hanya menerima ID server yang
  secara struktural valid. Owner integrasi harus meneruskannya hanya dari record
  yang sudah diverifikasi/diautentikasi dan harus menerapkan validasi window serta
  replay sebelum dispatch. Bootstrap dari ID yang belum diverifikasi tidak boleh
  diperlakukan sebagai bukti keamanan atau live compatibility.
- Record layer tetap memakai `ReplayTracker` yang sama. Validasi session, direction,
  yield, dan waktu terjadi sebelum replay; duplikat tetap tidak di-dispatch ulang,
  sedangkan keputusan ACK parity pada duplikat tetap dipertahankan. Tidak ada
  monotonicitas global pada receipt dan tidak ada perubahan pada constructor-specific
  `seq_no`, ACK batching, atau retransmit planner.
- Tidak ada `SessionStore`, auth-key, PFS/SRP, socket, Lab/probe, core/FFI, physical
  device, release, atau live Test DC operation yang diimplementasikan oleh ADR ini.

## Verifikasi deterministik dan batas bukti

- Test di samping modul mencakup vektor gotd server response
  `0x5bbe8e4e0000e429` dan from-server `0x5bbe8e4e0000e42b`, yield `2`,
  monotonicitas lintas tipe, clock regression, fallback lintas detik
  `0x6553f100fffffff9 -> 0x6553f100fffffffd -> 0x6553f10100000001`,
  error tanpa mutasi, bootstrap seed, threshold 100 µs, reset ke bawah, dan
  boundary waktu `-300s`, `-301s`, `+30s`, `+31s`.
- Test record menambahkan penerimaan yield server `11` dan mempertahankan tes
  duplikat/replay yang sudah ada. Model Python independen mereproduksi vektor,
  decoding, monotonic fallback, dan batas jendela; hasil model bukan test Rust.
- Formatter WASM (`@dprint/rustfmt`) berhasil mem-parsing/memformat source dan
  `git diff --check` bersih. Ini hanya pemeriksaan statis. Tidak ada Cargo/Rustc
  lokal, Clippy lokal, Android build, atau live probe yang dijalankan.
- Remote CI pada code head `281fefeead17738a2e90b0b4cb27b4613d3cb5d3` adalah
  **SUCCESS**: `ci-core` `52977304652` (host `164027652238`, supply-chain
  `164027652218`, no_std `164027651953`), `ci-android-ffi` `52977304634` (job
  `164027650202`), dan `ci-android-apk` `52977304564` (job `164027652726`).
  APK tetap mempunyai annotation failure-level `CI-EVIDENCE` serta warning Node.js
  meskipun agregat SUCCESS; caveat tersebut tidak dianggap evidence review yang bersih.
- Checkpoint dokumentasi-only berikutnya menggunakan `[skip ci]`; tidak ada hasil CI
  yang diinferensikan untuk SHA dokumentasi. Bukti exact-head dokumentasi dicatat di
  PR #35/Status Board. Merge, release, G1 completion, physical-device, dan
  `core-wave1-ready` tetap tidak diklaim oleh code-head CI ini.

## Gerbang yang tetap terbuka

Integrasi dengan session owner, browser/socket/DNS transport, authorization-key/
PFS/SRP, Lab/probe/core/FFI, deterministic server mock/replay/ACK end-to-end,
physical-device verification, live Test DC, dan release tetap menjadi gate Issue #9.
Live Test DC memerlukan `STG_TEST_DC_ONLY=1` plus explicit approval. PR baru dan
merge aktif-session tetap memerlukan explicit **Continue**.

## Addendum — session owner composition (2026-12-29)

ADR-0033 menghubungkan primitive ini dalam `stg-wire::session::SessionOwner` tanpa
socket, auth-key, storage, atau Lab integration. Owner memvalidasi metadata verified
record sebelum observasi clock, lalu menerapkan window nanodetik, replay, dan ACK.
`validate_server_message_id_nanos` dan `validate_received_record_at_nanos` ditambahkan
agar fraksi `server_now` tidak hilang; API detik lama dipertahankan. Body dispatch,
retransmit/reset/reconciliation, transport, Lab/probe/core/FFI, physical-device, release,
dan live Test DC tetap menjadi gerbang Issue #9. Status CI increment owner dicatat secara
terpisah pada ADR-0033 dan self-review BAB 28-nya.
