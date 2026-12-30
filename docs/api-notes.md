# Catatan API dependensi yang diverifikasi

Tanggal: 2026-12-30 UTC. Semua entri di bawah adalah inspeksi source/metadata,
bukan bukti kompilasi. Pin dan feature harus cocok dengan `Cargo.lock`; job bootstrap
sementara yang pernah dipakai telah dihapus.

## PQC

- `ml-kem 0.3.8`, commit `9bcd024f0d18641e967ce1e05e86acad31b4ddaf`:
  `DecapsulationKey::<MlKem768>::from_seed(Seed)`, `encapsulation_key()`,
  `Encapsulate::encapsulate_deterministic(&B32)`, dan
  `Decapsulate::decapsulate(&Ciphertext)`. Feature `alloc`, `zeroize`; tanpa
  `getrandom`. Sumber: `src/decapsulation_key.rs`, `src/encapsulation_key.rs`,
  `src/lib.rs`.
- `ml-dsa 0.1.3`, commit `358f4a76d033b9e440d1e2caf3f916af009b4ea1`:
  `SigningKey::<MlDsa65>::from_seed(&Seed)`, trait `Signer::try_sign`, dan
  `AsRef<VerifyingKey<_>>` saat `alloc` aktif. Feature `alloc`, `zeroize`; tanpa
  `getrandom`/`pkcs8` default. Sumber: `src/signing.rs`, `src/lib.rs`.
- `x25519-dalek 2.0.1`, tag `x25519-2.0.1`: `StaticSecret::from([u8; 32])`,
  `PublicKey::from(&StaticSecret)`, `diffie_hellman`, `was_contributory`.
  Feature yang dipakai: `alloc`, `precomputed-tables`, `static_secrets`, `zeroize`.
- `rustls 0.23.47`, tag `v/0.23.47` (pin aktual pada `Cargo.toml`/`Cargo.lock`): `RootCertStore::from_iter`, `roots`,
  `ClientConfig::builder_with_provider(Arc<CryptoProvider>)`,
  `with_safe_default_protocol_versions`, `with_root_certificates`,
  `with_no_client_auth`, dan `crypto::ring::default_provider`.

## Storage

- `surrealkv 1.4.0`, commit `b0e974d5d2ca81cd3da3ab2f1f3de8646c2b4038`:
  `TreeBuilder::new`, `with_path`, `with_versioning(bool, u64)`,
  `build_async`, `Tree::begin`, `Transaction::set_durability`,
  `set_at`, `get_at`, `commit().await`, dan `Tree::close().await`.
  Feature default `encryption` dimatikan.
- `rusqlite 0.43.0`: metadata crates.io menyatakan MSRV 1.89.0 dan feature
  `bundled`; feature SQLCipher dimatikan. Pemanggilan `Connection`, `params!`,
  FTS5 trigram harus dibuktikan oleh build host/Android.

## TLS/downloader

- `reqwest 0.12.24`, commit `b126ca49da7897e5d676639cdbf67a0f6838b586`:
  `rustls-tls-webpki-roots` mengaktifkan `rustls-tls-webpki-roots-no-provider`
  dan `__rustls-ring`; `ClientBuilder::use_preconfigured_tls` menerima
  `rustls::ClientConfig` dan menghasilkan `TlsBackend::BuiltRustls`.
  `tls_built_in_root_certs(false)` dan `no_proxy()` dipanggil pada diagnostic.
- Tokio `1.53.5` dipilih karena memperbaiki RUSTSEC-2026-0386
  (`AsyncFd` constructors) dan tetap mendukung Rust 1.89; `1.54.0` tidak dipilih
  karena terkena RUSTSEC-2026-0384. Metadata crates.io menyatakan MSRV 1.71.
- `librqbit` resmi commit Git `4e5f94cbcf1d57ec500885c77cf1e24d70232d89`
  (package version `9.0.0-rc.0`, diagnostik Git-only): feature `rust-tls` memilih
  `reqwest/rustls-tls`, `sha1w/sha1-ring`, dan `librqbit-core/sha1-ring`;
  `librqbit::version()` adalah `const fn -> &'static str`. Manifest pada commit
  ini meminta `quick-xml 0.41` dan masih memakai reqwest 0.12 sebelum migrasi
  0.13. Feature default (`default-tls`, `http-api-client`) dimatikan. Lockfile
  dan hasil build remote masih harus membuktikan graph aktual.

## UniFFI/CI

- `uniffi 0.32.2`, commit `7bc621ee9d0d15371d792612707ba5ed4111f950`:
  runtime dan generator harus memakai versi yang sama. `stg-uniffi-bindgen`
  mengaktifkan `cli`; perintah `generate --library --language kotlin --out-dir ...
  --no-format <cdylib>` didukung oleh CLI source.
- GitHub Actions official documentation menyatakan `[skip ci]`/`[ci skip]` pada
  commit atau HEAD commit PR dapat mencegah workflow `push` dan `pull_request`.
  Checks yang di-skip dapat tetap `Pending`; karena itu checkpoint tidak boleh
  dianggap bukti hijau dan tag tidak boleh dibuat pada commit `[skip ci]`.
- `cargo-ndk 4.1.2`, tag `v4.1.2`: menetapkan `CC`, `CXX`, `AR`, `RANLIB`, linker,
sysroot, dan flags target berdasarkan NDK. NDK r27+ didukung; CI tetap memasang
`-Wl,-z,max-page-size=16384` dan `-Wl,-z,common-page-size=16384` secara eksplisit.

## Batas bukti

Code head `877c3d1` lulus host/Android, graph fitur transitif, advisory, lisensi,
binding Kotlin, dan alignment pada run `52722135756`/`52722135748`; hasil itu historis
dan tidak memverifikasi head berikutnya. Exact-head 0.3.0 dan binding Kotlin dicatat di
Status Board #2/PR #5. AGENT-UI telah menjalankan scaffold; observasi mapping aktual PR
#6 ada di `docs/contracts/ui-handoff-map.md`, sedangkan konfirmasi UI tetap Issue #4/G4.
Live Test DC dan perangkat fisik belum dilakukan dan tidak diklaim dari CI.
