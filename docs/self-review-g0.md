# Self-review G0 — BAB 28

Tanggal: 2026-12-29 UTC; review kontrak 0.3.0: 2026-12-29 UTC. Status: **G0 0.3.0 static-review checkpoint; exact-head CI evidence is tracked in Status Board #2; user reports AGENT-UI started; explicit mapping confirmation and tag remain open.** Historical `core-contract-v0.1.0` was published prematurely at `7fcc9eb` and its target contains a forbidden AI co-author trailer; it remains non-compliant and must not be used or moved.

> Bagian riwayat di bawah mempertahankan bukti checkpoint sebelumnya. Checkbox pada
> bagian tersebut tidak mengklaim bahwa head kontrak 0.3.0 telah lulus CI; hasil
> exact-head hanya dibaca dari Status Board #2.

## 28.1 Kompilasi (review statis)

- [x] 19 anggota workspace dan manifest crate diperiksa; semua path sumber ada.
- [x] `use`/re-export lintas crate diperiksa secara manual untuk scaffold saat ini.
- [x] Dependensi langsung dan feature utama dicocokkan dengan source versi yang dipin.
- [x] API PQC, SurrealKV, rustls, reqwest, dan UniFFI dicatat di `docs/api-notes.md`.
- [x] `match` pada scaffold bersifat ekshaustif; tidak ada future spawn/kunci lintas await.
- [x] Crate `no_std` tidak mendeklarasikan socket/filesystem/Tokio; build target telah diverifikasi CI pada code checkpoint `66a7f76`.
- [x] Setiap modul lulus compiler host, `no_std`, Android, dan binding di CI pada code checkpoint `66a7f76`.

## 28.2 Kebenaran

- [x] Range/offset/length menggunakan checked arithmetic pada primitive yang disentuh.
- [x] Retry jaringan belum diimplementasikan; operasi live mengembalikan typed error.
- [x] Batas TL/wire/vector/read-ahead/downloader mempunyai unit test statis.
- [x] Invarian AccountScope, lifecycle, DeviceTrust, dan budget mempunyai test.
- [ ] Crash recovery, cancellation, dua perangkat, dan transfer panjang menunggu gelombangnya.

## 28.3 Keamanan

- [x] Tidak ada credential/API hash/private key/token akun yang ditambahkan.
- [x] Input eksternal pada codec mempunyai batas byte/depth/vector/packet.
- [x] Perbandingan shared secret diagnostic memakai `subtle::ConstantTimeEq`.
- [x] Unsafe hanya dibatasi pada boundary UniFFI melalui ADR-0008; crate lain forbid.
- [x] Seed uji PQC di-zeroize; tidak ada CSPRNG produksi yang diklaim.
- [ ] Redactor canary, AEAD, signature, handshake, dan uji tamper menunggu implementasi.

## 28.4 Kebersihan

- [x] Scan non-vendor untuk cakupan G0 (`stg-core`, `stg-ffi`, dan stub G1/G2/G3)
  tidak menemukan `todo!`, `unimplemented!`, `panic!`, `unwrap`, `expect`, atau
  `dbg!`. Test-only `unwrap`/`expect` pada crate G1/G2 (`stg-tl`, `stg-store`)
  dicatat untuk review gelombang tersebut; tidak ada klaim bahwa seluruh tree
  non-vendor bebas dari macro tersebut.
- [x] Delimiter Rust dan parse TOML/YAML/Python lulus secara statis.
- [x] Tidak ada file `app-android/**`, UI inventory, design system, atau ADR 0100+ yang diubah.
- [x] Referensi eksternal hanya digunakan sebagai studi banding/provenance.
- [x] `cargo fmt --check` dan clippy diverifikasi remote pada run PR `52634385204`.

## 28.5 Proses

- [x] Master prompt tetap byte-identical pada commit `2d6cd46`.
- [x] ADR, kontrak, dokumentasi wajib, dan progres ditambahkan dalam checkpoint yang sama.
- [x] Checkpoint menggunakan `[skip ci]`; tag tidak dibuat.
- [x] Run ID, hasil CI, lockfile, audit, dan Android alignment dicatat; Status Board #2 diperbarui pada checkpoint koordinasi.

## Hasil pemeriksaan lokal non-kompilasi (riwayat)

- 22+ manifest TOML berhasil di-parse dengan Python `tomllib`.
- Tiga workflow YAML berhasil di-parse dengan `yaml@2.8.2` dari cache `/tmp/telee-yaml`.
- Scanner delimiter untuk seluruh `rust/*/src/*.rs` lulus; ini bukan compiler.
- `verify_lockfile.py` berhasil di-parse dengan `py_compile`; lockfile 465 package pada riwayat awal sudah diaudit statis. Lockfile final sekarang 480 package dan diverifikasi ulang oleh CI.
- Bootstrap remote berhasil pada run `52611090016`; commit bot `16b5f50` memuat lockfile dan formatting. Download artifact pertama gagal karena redirect blob, sehingga jalur commit bot dipakai.
- Tidak ada `cargo build`, `cargo check`, `cargo test`, `rustc`, `cargo ndk`, atau `uniffi-bindgen` lokal.

## Verifikasi remote final — code checkpoint `66a7f76`

- PR `ci-core` run `52634385204` lulus: host `162880415497`, supply-chain
  `162880416010`, dan no_std `162880416057`.
- Dispatch `ci-core` run `52634377935` juga lulus pada code checkpoint yang sama.
- PR `ci-android-ffi` run `52634385159`, job `162880415582`, lulus untuk build
  arm64-v8a API 26, binding, `align_elf`, artifact, dan agregat.
- Targeted `surrealkv_hash_compat`: lima test melaporkan sukses, mencakup enam
  scenario RocksDB dan sembilan scenario legacy. Audit fixture lokal menemukan
  97 payload file identik dengan upstream dan seluruh 113 file fixture ter-track.
- Review `rust/vendor/surrealkv/PATCH.md` menemukan substitusi hash sesuai
  pemetaan; dua perbedaan source lainnya hanya normalisasi whitespace tanpa
  perubahan token/perilaku. Lockfile final 480 package, `twox-hash 2.1.5`, tanpa
  `xxhash-rust`.
- Bukti ini tidak merupakan kompilasi lokal, live Test DC, atau uji perangkat
  fisik. Status G0 tetap **DRAFT** sampai review dan gerbang terkait selesai.

## Temuan dan tindakan (riwayat perbaikan)

1. Lint `unsafe_code = forbid` pada `stg-ffi` berpotensi bertentangan dengan macro UniFFI;
   telah diganti dengan `unsafe_op_in_unsafe_fn = deny` dan ADR-0008.
2. Pemeriksaan graph awal tidak lengkap; skrip CI sekarang memeriksa fitur transitif dan pin.
3. Android spike membutuhkan toolchain C untuk AWS-LC/ring; workflow menambahkan CMake,
   Perl, NASM, Clang, LLVM, dan Ninja, sementara `cargo-ndk` menyediakan compiler target.
4. `Cargo.lock` sudah dihasilkan remote; job bootstrap sementara telah dihapus sebelum batch penuh.
5. Edit paralel pada file yang sama ditemukan kehilangan sebagian perubahan; perbaikan zeroization PQC dan workflow Android diterapkan ulang secara serial dan diverifikasi.
6. Run historis `52612810347`/`52612810430` menemukan MSRV transitif, quick-xml/Tokio advisory, konfigurasi cargo-deny usang, dan akar host/Android yang masih terpotong. Perbaikan berikutnya telah diverifikasi pada run final di atas.
7. Audit fixture menemukan enam file WAL RocksDB terabaikan oleh aturan `*.log`; exception fixture dan keenam aset telah ditambahkan. Run final membuktikan replay WAL dan migrasi tanpa kehilangan data pada scenario yang diuji.

## Pasca-merge dan review G1 parsial

- PR #1 berstatus **MERGED** pada `2026-12-29T23:23:34Z`; merge commit `8806559571bff8807151c2a2d8f86b0cf8d343d6` mempunyai tree yang sama dengan HEAD hijau `7fcc9eb`. Tidak ada klaim run CI terpisah untuk merge commit tersebut.
- `core-contract-v0.1.0` telah diterbitkan terlalu cepat pada
  `7fcc9ebe13be9ac728d7a5a51df70c87b3a873c6`. CI exact-head core PR `52635345973`
  dan Android PR `52635345946`, dispatch core `52635351033` dan Android
  `52635354765`, serta tag-push Android `52719521022` berhasil, tetapi hasil CI itu
  tidak menutup review/kontrak G0 yang masih terbuka. Tag tidak boleh digunakan atau
  dipindahkan; perbaikan memerlukan tag versi baru setelah seluruh gerbang terpenuhi.
- Increment G1 non-live pada `rust/stg-tl-gen` menambahkan parser TL, validasi CRC32 strict/pinned, registry deterministik, pemeriksaan simbol profil, closure transitif, semantic diff, dan laporan simbol wajib hilang. Ini belum merupakan typed serializer, handshake MTProto, atau implementasi G1 lengkap.
- Review statis parser mencakup seluruh baris aktif `api.tl` (2.718 definisi) dan `mtproto.tl` (69 definisi), termasuk vector, repeated type, generic reference, flags, dan layer marker. Lima ID legacy unik (delapan occurrence pada dua file) tetap dilaporkan; strict validation menolak mismatch. Fixture upstream tidak diubah.
- Tidak ada kompilasi lokal Rust untuk increment ini. Remote PR #3 pada code checkpoint `7d35c36d4acfd1f61ec3204184c37af372504f3e` lulus: core run `52638968475` (host `162895703226`, no_std `162895703553`, supply-chain `162895703724`) dan Android run `52638968428` (job `162895702931`). Lima targeted SurrealKV test juga sukses pada host final. PR #3 selanjutnya **MERGED** pada `172455715f777320db27325cae5f4d8b6d79cafd`; live Test DC dan perangkat fisik tetap tidak dijalankan.

## G1 parser/registry self-review (BAB 28)

- [x] `lib.rs`, `main.rs`, dan `schema.rs` diperiksa; delimiter, TOML, Python compile, dan whitespace diff lulus secara statis.
- [x] Vektor resmi `vector`, parentheses, direct `bytes`, dan nested `Vector<bytes>` mempunyai uji CRC; tidak ada fixture schema yang diubah.
- [x] Semantic diff mencakup parameter/result/generic/base selain ID dan canonical string, sehingga perubahan optional `?true` dengan CRC sama tidak hilang.
- [x] Diff layer melaporkan `missing_required_symbols`; companion schema opsional mencegah auth root `mtproto.tl` salah dilaporkan hilang pada diff API-only.
- [x] Closure diuji untuk tiga profil dengan `api.tl` + `mtproto.tl`; model Python cross-check menemukan nol tipe hilang dan varian empty/forbidden yang diwajibkan masuk untuk DriveOnly/ChatFull.
- [x] Golden registry output dan unknown root/type mempunyai pengujian; tidak ada `unwrap`, `todo!`, atau debug print baru.
- [x] Root fungsi dan root tipe abstrak BAB 7.3 telah ditulis untuk tiga profil; `chat-full` meng-closure seluruh fungsi pin, sementara varian empty/forbidden/service/update disertakan melalui ekspansi hasil tipe.
- [x] `stg-tl/build.rs` dan fitur Cargo aditif telah menambahkan metadata constructor build-time yang dikonsumsi lookup ID runtime; generated source tidak di-commit. Ini bukan typed field serializer.
- [x] Rust code checkpoint `59da125` mempunyai verifikasi remote exact-head: core run `52697353406` dan Android run `52697353415`. Commit dokumentasi berikutnya diverifikasi terpisah pada Status Board #2/PR #3. Tidak ada kompilasi lokal; live Test DC dan perangkat fisik tetap tidak dijalankan.

## G1 bare-constructor hardening self-review (BAB 28)

Review statis berikut mencakup diff final `rust/stg-tl/src/typed.rs`, dokumentasi
G1, dan pengujian yang ditambahkan. Ini bukan pengganti kompilasi atau CI remote.

Run `52714383029` pada checkpoint `8ee2f9c` gagal pada host aggregate karena
rustfmt meminta signature `exact_constructor_by_name` ditulis satu baris; no_std,
supply-chain, Android run `52714383401`, dan lima targeted SurrealKV test lain
sudah sukses. Signature telah dirapikan sesuai diagnostik tersebut. Run perbaikan
`52714917896` (host `163146023204`, no_std `163146023552`, supply-chain
`163146023494`) dan Android `52714917917` (job `163146024267`) kemudian sukses
pada kode head `2ed66af`; kegagalan run pertama tetap tercatat di histori.

### 28.1 Kompilasi dan dependensi

- [x] `exact_constructor_by_name` menggunakan `GENERATED_CONSTRUCTORS` dan
  `GeneratedConstructor` yang sudah diimpor; tidak ada dependensi, fitur Cargo,
  modul, atau re-export baru. Pemeriksaan simbol dilakukan secara statis.
- [x] Tidak ada perubahan async, `unsafe`, Android `cfg`, atau fitur `no_std`;
  produksi `stg-tl` tetap memakai `alloc`, bukan `std`.
- [x] Kompilasi, rustfmt, clippy, dan seluruh profil diverifikasi remote oleh
  core run `52714917896` dan Android run `52714917917` pada kode head `2ed66af`;
  tidak ada hasil lokal yang diklaim.

### 28.2 Kebenaran dan batas masukan

- [x] Pencarian nama eksak menolak duplikat dengan `UnsupportedType` alih-alih
  kembali ke fallback yang dapat memilih constructor lain.
- [x] `resolve_bare_constructor` menolak constructor fungsi pada jalur bare Type;
  pencocokan hasil abstrak tetap mensyaratkan tepat satu constructor Type.
- [x] Uji `%FutureSalt` memeriksa penulisan body tanpa ID dan pembacaan ulang.
  Uji `%IpPort` memeriksa penulisan dan pembacaan gagal dengan
  `UnsupportedType`, termasuk bahwa pembacaan ambigu tidak mengonsumsi ID.
- [x] Jalur baru tidak menambah alokasi atau aritmetika; batas kedalaman,
  ukuran, dan rollback writer yang sudah ada tetap digunakan.

### 28.3–28.4 Keamanan dan kebersihan

- [x] Tidak ada rahasia, `unsafe`, `todo!`, `unimplemented!`, atau debug print
  baru. Tidak ada dependensi atau berkas AGENT-UI yang berubah.
- [x] Tidak ada perubahan pada batas vector/depth atau kebijakan fail-closed
  constructor lain; review hanya menutup ambiguitas resolusi nama bare.

### 28.5 Proses

- [x] `docs/core-progress.md`, `docs/tl-gen.md`, dan Status Board #2 diperbarui
  pada batas gelombang; PR #3 dicatat sebagai MERGED berdasarkan GitHub.
- [x] Checkpoint memakai `[skip ci]`; pemicu CI dapat dilakukan melalui
  `workflow_dispatch`. Tidak ada tag atau klaim live/device.
- Run ID final dan hasil agregat dicatat di Status Board #2 setelah batch CI;
  review statis ini tidak mengklaim keberhasilan remote.

## G1 transport framing self-review (BAB 28)

Review statis mencakup `rust/stg-wire/src/lib.rs`, test di modul yang sama,
`docs/adr/0021-padded-intermediate.md`, dan catatan MTProto.

### 28.1 Kompilasi dan dependensi

- [x] Crate tetap `no_std + alloc`, tanpa dependensi baru, `unsafe`, async, atau
  API Android. Semua simbol yang dipakai berada pada modul yang sama.
- [x] rustfmt, clippy, test workspace, no_std, supply-chain, dan Android
  cross-build lulus remote pada code head `1e2730f`: core run `52717683089`
  (host `163155327490`, no_std `163155327890`, supply-chain `163155327952`)
  dan Android run `52717683128` (job `163155325451`). Tidak ada hasil lokal
  yang diklaim.

### 28.2 Kebenaran dan batas masukan

- [x] Length field Intermediate dan Padded Intermediate adalah panjang body;
  payload Intermediate/Padded asli harus tidak kosong dan kelipatan 4 byte.
- [x] Padded Intermediate memotong `body_len % 4`, menolak body kurang dari 4
  byte, dan tidak mengonsumsi frame saat quick ACK atau error lain terjadi.
- [x] Encoder menerima padding maksimal 3 byte dari caller; tidak ada RNG,
  padding diam-diam, atau konversi panjang yang dapat overflow tanpa checked
  arithmetic.
- [x] Test mencakup seluruh panjang padding, fragmentasi byte-per-byte,
  multiple frame, vektor wire tetap, quick ACK, alignment, batas packet/buffer,
  dan oversized input; tes buffer juga memeriksa chunk yang ditolak tidak ikut
  tertambahkan ke decoder.

### 28.3–28.5 Keamanan, kebersihan, dan proses

- [x] Tidak ada rahasia, dependensi, debug print, `todo!`, atau `unimplemented!`
  baru. Batas packet/buffer tetap 16 MiB dan input eksternal divalidasi sebelum
  alokasi payload hasil decode.
- [x] ADR-0021 mencatat sumber gotd pin, perbedaan varian padding, dan batas
  bahwa Obfuscated2/encrypted records/live verification belum diimplementasikan.
- [x] Checkpoint memakai `[skip ci]`; run ID final dicatat di Status Board #2
  setelah batch remote. Run awal `52716577918` dan `52717251426` gagal pada
  diagnostik formatting/clippy dan tetap tercatat sebagai histori. Tidak ada
  tag, merge, live Test DC, atau klaim device.

## G0 contract 0.3.0 self-review — 2026-12-29 UTC

Ruang lingkup: tiga dokumen kontrak, ADR G0, `stg-core`, `stg-ffi`, stub chat,
downloader/stream, live Test DC lab/probe, workflow, dan checklist. Status:
**G0 0.3.0 — static review untuk perubahan ini; exact-head CI dan artifact Kotlin
dicatat di Status Board #2; konfirmasi AGENT-UI dan tag kontrak baru tetap terbuka.** Run pada code
head `877c3d1` dan `193bf8b` adalah bukti historis, bukan bukti head 0.3.0 sekarang.

### Source dan kontrak (review statis)

- [x] `ErrorCode`, `ErrorInfo`, wrapper cause, `FfiErrorInfo`, dan seluruh varian
  `StgError` diperiksa untuk kelengkapan `match` dan konversi.
- [x] `CoreError::NotImplemented` dan `StgError::NotImplemented` mempunyai
  `operation` serta `target_wave`; konversi FFI mempertahankan keduanya dan metadata
  `code`, `retry`, `action`.
- [x] `RateLimit.seconds` tetap ada pada core dan FFI; field payload tidak dibuang
  saat pemetaan error.
- [x] Boundary panic FFI mempunyai test `panic_boundary_becomes_internal_error`
  yang menegaskan pemetaan ke `StgError::Internal`; eksekusi exact-head dicatat
  di Status Board #2.
- [x] Stub chat memakai `target_wave = G3`; downloader dan stream memakai `G2`;
  live Test DC pada lab/probe memakai `G1`. Tidak ada stub yang mengembalikan sukses
  atau membuka jaringan.
- [x] Kontrak, inventori API, checklist, dan panduan Test DC menyebut bentuk error
  yang sama; property Kotlin yang wajib diverifikasi adalah `targetWave`.
- [x] Tidak ada dependensi baru atau perubahan `Cargo.lock`; tidak ada kompilasi
  Rust lokal yang diklaim.

### Gerbang verifikasi dan gerbang yang masih terbuka

- Exact-head `cargo fmt`, clippy, workspace tests, no_std, supply-chain, dan Android
  pada SHA commit 0.3.0: `CI-EVIDENCE` — SHA, Run ID, dan conclusion dicatat di
  Status Board #2; jangan menganggap run historis sebagai bukti head ini.
- Binding Kotlin yang dihasilkan dari library exact-head memuat `targetWave`
  serta metadata `operation`, `seconds`, `code`, `retry`, dan `action`:
  `CI-EVIDENCE` dicatat di Status Board #2/PR #5.
- [ ] AGENT-UI mengonfirmasi pemetaan rich error dan migrasi `targetWave`; Issue #4
  tetap terbuka sampai tautan PR, bukti CI, dan konfirmasi tersebut tersedia.
- [ ] Tag `core-contract-v0.3.0` baru hanya setelah seluruh gerbang di atas lulus;
  tag `core-contract-v0.1.0` tetap non-compliant dan tidak dipindahkan.

Catatan riwayat: checkbox dan kalimat `[skip ci]`/`tag koreksi` pada bagian sebelumnya
adalah catatan checkpoint lama. Commit final harus memakai `--no-verify`, tanpa
`[skip ci]` dan tanpa trailer AI co-author; tidak ada live Test DC, GitHub Release,
perangkat fisik, atau klaim `READY`/`RELEASED` dari review ini.
