# Changelog core

## [0.1.0] — G0 DRAFT (belum direlease)

Tanggal kerja: 2026-12-29 UTC. Tag `core-contract-v0.1.0` belum diterbitkan.

### Ditambahkan

- Workspace 19 crate dengan target Android `arm64-v8a`, Rust 1.89.0, dan batas
  resource awal.
- Input TL layer 237, daftar simbol, dan provenance RSA produksi/Test DC.
- Primitive TL/wire, diagnostic PQC/TLS/storage, lifecycle core, dan UniFFI scaffold.
- ADR 0001–0020, kontrak kandidat, dokumen arsitektur/keamanan, dan tiga workflow.
- Spike isolated resmi `librqbit 8.1.1` dengan reqwest 0.12 rustls/webpki/ring.

### Batasan

Tidak ada klaim MTProto handshake, login, PQC produksi, cloud drive, chat,
Ghost Chat, live Test DC, atau perangkat fisik. Tag dan merge menunggu CI hijau
serta review.

### Perubahan kontrak

Kontrak kandidat 0.1.0 membekukan lifecycle/diagnostic dan error stabil awal.
Perubahan berikutnya memerlukan ADR dan migrasi eksplisit.
