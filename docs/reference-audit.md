# Audit referensi perilaku — G0

Status: **studi banding/provenance**, bukan kode yang disalin atau bukti live.
Tanggal: 2026-12-29 UTC.

| Referensi dan pin | Perilaku yang dipelajari | Celah/risiko | Tindakan TELEEE |
| :--- | :--- | :--- | :--- |
| gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea` | pemisahan DC logis/Test, offset key exchange dan Obfuscated2, layer 237 | bukan implementasi TELEEE; tidak ada live Test DC | helper ID dipisahkan; vektor G1 diperlukan |
| telegramdesktop/tdesktop `ee5819bf3913f9e61cb4135c07bb37f58798711e` | skema API/MTProto dan RSA input | lisensi/source redistribution memerlukan review | hanya input protokol terpin; clean-room review sebelum redistribusi |
| TDLib `61f2c63ee8aa0020f00d1d937b3eefb47a466767` | branch RSA production/test dan fingerprint | bukan bukti handshake live | fingerprint dihitung dari PEM; uji `resPQ` belum dilakukan |
| librqbit 9.1.0 `4309d38769ef93f6ee4f01a1ab147009a197fa8f` | fitur TLS/SHA-1 dan bug pause/resume | reqwest 0.13/platform verifier; `.bitv` flush belum aman | tidak dipakai untuk produksi |
| anefzaoui/rqbit `ef50d87f…`, `6ae4fcb6…` | hook HTTP client dan perbaikan file/pause | diff besar, cakupan constructor tidak lengkap, belum disetujui | fork tidak diadopsi |
| zond/rqbit `084e770a…` | kandidat roots explicit | `webpki-root-certs` tidak otomatis sama dengan `webpki-roots`; diff besar | tidak diadopsi |
| librqbit resmi 8.1.1 `00b97485160ff5b5aa2b379ea0815d568ec665f0` | reqwest 0.12 rustls/webpki/ring | MSRV leaky-bucket 1.1.5 dan quick-xml 0.37.5 pada lockfile G0 | diganti sebagai spike oleh commit resmi di bawah |
| librqbit resmi Git `4e5f94cbcf1d57ec500885c77cf1e24d70232d89` (package 9.0.0-rc.0) | reqwest 0.12/rust-tls dan manifest quick-xml 0.41 | Git diagnostic, bukan rilis crates.io; perubahan source besar dan pause/resume belum diaudit | kandidat isolated compile/TLS spike; host/Android/audit menunggu CI |
| SurrealKV `b0e974d5d2ca81cd3da3ab2f1f3de8646c2b4038` | TreeBuilder, transaksi, set_at/get_at, durability | Android dan durability belum diuji | spike di CI; fallback ADR-0004 jika gagal |

Tidak ada struktur kode, nama internal, atau komentar dari referensi GPL/tanpa
lisensi yang disalin. Pemahaman perilaku digunakan untuk merancang implementasi
from scratch. Semua regresi pause/resume, tamper, dan crash harus mempunyai test
sendiri sebelum fitur diaktifkan.
