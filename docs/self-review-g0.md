# Self-review G0 — BAB 28

Tanggal: 2026-12-29 UTC. Status: **DRAFT — run remote lama gagal; perbaikan dependensi/CI belum diverifikasi ulang**.

## 28.1 Kompilasi (review statis)

- [x] 19 anggota workspace dan manifest crate diperiksa; semua path sumber ada.
- [x] `use`/re-export lintas crate diperiksa secara manual untuk scaffold saat ini.
- [x] Dependensi langsung dan feature utama dicocokkan dengan source versi yang dipin.
- [x] API PQC, SurrealKV, rustls, reqwest, dan UniFFI dicatat di `docs/api-notes.md`.
- [x] `match` pada scaffold bersifat ekshaustif; tidak ada future spawn/kunci lintas await.
- [x] Crate `no_std` tidak mendeklarasikan socket/filesystem/Tokio; build target tetap menunggu CI.
- [ ] Setiap modul harus lulus compiler host, `no_std`, Android, dan binding di CI.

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

- [x] Scan tidak menemukan `unwrap`, `expect`, `todo!`, `unimplemented!`, `panic!`, atau `dbg!`.
- [x] Delimiter Rust dan parse TOML/YAML/Python lulus secara statis.
- [x] Tidak ada file `app-android/**`, UI inventory, design system, atau ADR 0100+ yang diubah.
- [x] Referensi eksternal hanya digunakan sebagai studi banding/provenance.
- [ ] `cargo fmt --check` dan clippy harus diverifikasi remote.

## 28.5 Proses

- [x] Master prompt tetap byte-identical pada commit `2d6cd46`.
- [x] ADR, kontrak, dokumentasi wajib, dan progres ditambahkan dalam checkpoint yang sama.
- [x] Checkpoint menggunakan `[skip ci]`; tag tidak dibuat.
- [ ] Run ID, hasil CI, lockfile, audit, Android alignment, dan Status Board akhir menunggu batch.

## Hasil pemeriksaan lokal non-kompilasi

- 22+ manifest TOML berhasil di-parse dengan Python `tomllib`.
- Tiga workflow YAML berhasil di-parse dengan `yaml@2.8.2` dari cache `/tmp/telee-yaml`.
- Scanner delimiter untuk seluruh `rust/*/src/*.rs` lulus; ini bukan compiler.
- `verify_lockfile.py` berhasil di-parse dengan `py_compile`; lockfile 465 package sudah diaudit statis untuk versi, pin Git, dan nama package terlarang.
- Bootstrap remote berhasil pada run `52611090016`; commit bot `16b5f50` memuat lockfile dan formatting. Download artifact pertama gagal karena redirect blob, sehingga jalur commit bot dipakai.
- Tidak ada `cargo build`, `cargo check`, `cargo test`, `rustc`, `cargo ndk`, atau `uniffi-bindgen` lokal.

## Temuan dan tindakan

1. Lint `unsafe_code = forbid` pada `stg-ffi` berpotensi bertentangan dengan macro UniFFI;
   telah diganti dengan `unsafe_op_in_unsafe_fn = deny` dan ADR-0008.
2. Pemeriksaan graph awal tidak lengkap; skrip CI sekarang memeriksa fitur transitif dan pin.
3. Android spike membutuhkan toolchain C untuk AWS-LC/ring; workflow menambahkan CMake,
   Perl, NASM, Clang, LLVM, dan Ninja, sementara `cargo-ndk` menyediakan compiler target.
4. `Cargo.lock` sudah dihasilkan remote; job bootstrap sementara telah dihapus sebelum batch penuh.
5. Edit paralel pada file yang sama ditemukan kehilangan sebagian perubahan; perbaikan zeroization PQC dan workflow Android diterapkan ulang secara serial dan diverifikasi.
6. Run `52612810347`/`52612810430` menemukan MSRV transitif, quick-xml/Tokio advisory, konfigurasi cargo-deny usang, dan akar host/Android yang masih terpotong. Checkpoint berikutnya menyiapkan pin baru, bootstrap lockfile manual, dan artefak log penuh; hasilnya belum merupakan bukti lulus.
