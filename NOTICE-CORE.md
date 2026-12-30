# NOTICE core TELEEE

Scaffold ini menggunakan dependensi dengan lisensi Apache-2.0, MIT, BSD, ISC,
MPL-2.0, CDLA-Permissive-2.0, dan lisensi lain yang disetujui dalam `rust/deny.toml`.
Hasil `cargo deny check licenses` dan `cargo audit` pada exact head dicatat di
Status Board #2; ringkasan di bawah bukan pengganti salinan lisensi upstream atau
audit kewajiban transitif. Jangan menganggap daftar ringkasan sebagai bukti bahwa
setiap dependensi telah diaudit independen.

## Kewajiban khusus

- UniFFI 0.32.2: MPL-2.0. Sertakan salinan lisensi dan berikan akses source
  sesuai ketentuan MPL untuk file yang diubah; jangan menghilangkan notice.
- webpki-roots 1.0.12: CDLA-Permissive-2.0. Pertahankan copyright/lisensi Mozilla
  dan jangan mengklaim roots sebagai kode buatan TELEEE.
- rustls/ring/AWS-LC dan dependensi native lainnya: pertahankan lisensi dan
  attribution masing-masing; audit transitif menentukan notice tambahan.
- SurrealKV 1.4.0: Apache-2.0 standalone, bukan full SurrealDB/BSL. Vendor
  `rust/vendor/surrealkv` mempertahankan `LICENSE` upstream dan `PATCH.md`;
  patch hash memakai `twox-hash 2.1.5` (MIT), bukan `xxhash-rust` BSL-1.0.
- rqbit package 9.0.0-rc.0 pada commit Git `4e5f94cbcf1d57ec500885c77cf1e24d70232d89`:
  Apache-2.0; pin diagnostik dan provenance dicatat pada ADR-0006.

Tidak ada credential, private key, API hash, token, atau data akun yang boleh
dimasukkan ke NOTICE, fixture, log, atau histori. Lisensi GPL/AGPL/BSL dan
dependensi yang dilarang harus ditolak, bukan di-allow tanpa review.
