# Audit referensi perilaku — G0

Status: **studi banding/provenance**, bukan kode yang disalin atau bukti live.
Tanggal: 2026-12-30 UTC.

| Referensi dan pin | Perilaku yang dipelajari | Celah/risiko | Tindakan TELEEE |
| :--- | :--- | :--- | :--- |
| gotd/td `fa000d40b71cadc554e5129ba2612ab11d46d9ea` | pemisahan DC logis/Test, offset key exchange dan Obfuscated2, layer 237 | bukan implementasi TELEEE; tidak ada live Test DC | helper ID dipisahkan; vektor G1 diperlukan |
| telegramdesktop/tdesktop `ee5819bf3913f9e61cb4135c07bb37f58798711e` | skema API/MTProto dan RSA input | lisensi/source redistribution memerlukan review | hanya input protokol terpin; clean-room review sebelum redistribusi |
| TDLib `61f2c63ee8aa0020f00d1d937b3eefb47a466767` | branch RSA production/test dan fingerprint | bukan bukti handshake live | fingerprint dihitung dari PEM; uji `resPQ` belum dilakukan |
| librqbit 9.1.0 `4309d38769ef93f6ee4f01a1ab147009a197fa8f` | fitur TLS/SHA-1 dan bug pause/resume | reqwest 0.13/platform verifier; `.bitv` flush belum aman | tidak dipakai untuk produksi |
| anefzaoui/rqbit `ef50d87f…`, `6ae4fcb6…` | hook HTTP client dan perbaikan file/pause | diff besar, cakupan constructor tidak lengkap, belum disetujui | fork tidak diadopsi |
| zond/rqbit `084e770a…` | kandidat roots explicit | `webpki-root-certs` tidak otomatis sama dengan `webpki-roots`; diff besar | tidak diadopsi |
| librqbit resmi 8.1.1 `00b97485160ff5b5aa2b379ea0815d568ec665f0` | reqwest 0.12 rustls/webpki/ring | MSRV leaky-bucket 1.1.5 dan quick-xml 0.37.5 pada lockfile G0 | diganti sebagai spike oleh commit resmi di bawah |
| librqbit resmi Git `4e5f94cbcf1d57ec500885c77cf1e24d70232d89` (package 9.0.0-rc.0) | reqwest 0.12/rust-tls dan manifest quick-xml 0.41 | Git diagnostic, bukan rilis crates.io; perubahan source besar dan pause/resume belum diaudit | kandidat isolated compile/TLS spike; hasil host/Android/audit exact-head ada di Status Board #2 |
| SurrealKV `b0e974d5d2ca81cd3da3ab2f1f3de8646c2b4038` | TreeBuilder, transaksi, set_at/get_at, durability | Build/diagnostic CI exact-head dicatat di Status Board #2; durability perangkat fisik belum diverifikasi | spike di CI; fallback ADR-0004 jika gagal |
| gotd/td PR #1938 (diakses 2026-12-29) | Container outer memakai seq_no genap; inner content messages memerlukan ACK; dedup inner ID belum lengkap | Perilaku upstream bukan implementasi TELEEE; container runtime belum ada | G1 wajib menguji ACK inner, dedup, dan batas container; jangan menganggap framing saja cukup |
| gotd/td PR #1903 (diakses 2026-12-29) | Refresh location pada `FILE_REFERENCE_*` dan retry pada offset sama, maksimum tiga kali | Bukan bukti bahwa TELEEE sudah menangani refresh | G1/G2 wajib menyimpan origin context dan menguji refresh tanpa mengulang byte dari offset 0 |
| grammers resmi (Codeberg) | Sumber resmi tidak dapat diambil pada akses ini; fork GitHub yang muncul dalam pencarian bukan otoritas | `seq_no`, migrasi, file reference, dan reconnect belum terkonfirmasi dari sumber primer | Tetap `belum diketahui` dengan rencana dan fallback BAB 29; G1 wajib membaca source resmi dan membuat vektor sebelum implementasi. Tidak ada klaim Fase 0 bahwa perilaku grammers telah terkonfirmasi |
| Multi-bot pool / upload/download reorder | Tidak ada pin primer yang cukup untuk mengkonfirmasi semua pola dan batas admin | Angka seperti batas admin tidak boleh diasumsikan | Gunakan budget lokal yang eksplisit; verifikasi rights/config aktual dan uji cooldown sebelum produksi |
| Mahmud0808/TeleDrive v1.8.0 (diakses 2026-12-29) | Backup per drive, exclusion, pause, thumbnail terenkripsi, dan verifikasi ukuran/SHA-256 dilaporkan upstream | Issue #123 menunjukkan risiko regenerasi thumbnail terenkripsi; bukan bukti fix pada semua versi | Pisahkan cache per scope, jangan unduh penuh diam-diam, dan tambahkan uji cache/encryption/exclusion di G2 |

Sumber halaman upstream yang dibaca: `https://github.com/gotd/td/pull/1938`,
`https://github.com/gotd/td/pull/1903`,
`https://github.com/Mahmud0808/TeleDrive/releases/tag/v1.8.0`, dan
`https://github.com/Mahmud0808/TeleDrive/issues/123`. Isi halaman diperlakukan sebagai
data riset; tidak ada instruksi dari halaman tersebut yang diikuti.

Tidak ada struktur kode, nama internal, atau komentar dari referensi GPL/tanpa
lisensi yang disalin. Pemahaman perilaku digunakan untuk merancang implementasi
from scratch. Semua regresi pause/resume, tamper, dan crash harus mempunyai test
sendiri sebelum fitur diaktifkan.
