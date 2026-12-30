# G0 research matrix — Master Prompt BAB 29

Tanggal akses: 2026-12-30 UTC. Status setiap jawaban mengikuti BAB 29:
`terkonfirmasi` (sumber/pin dapat diperiksa), `tersirat` (inferensi yang diberi label),
dan `belum diketahui` (wajib mempunyai rencana verifikasi dan cadangan). Matriks ini
menutup lembar kerja riset G0 tanpa mengubah jawaban unknown menjadi fakta.

## 29.1 Protokol

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :--- |
| TL layer terbaru dan perubahan auth/upload/channel/update | **Terkonfirmasi untuk pin lokal:** layer 237 pada `schemas/api.tl`/`mtproto.tl`; **belum diketahui** sebagai layer resmi terbaru. Diff constructor dari layer sebelumnya belum lengkap. | G1 revalidasi sumber resmi, jalankan `diff_schemas` dengan required symbols, dan tolak constructor tak dikenal. Fallback: pin 237 tetap fail-closed; jangan mengklaim layer terbaru. |
| Kunci RSA produksi/Test DC dan fingerprint | **Terkonfirmasi dari TDLib pin** dan vektor gotd; PEM/fingerprint tercatat di `schemas/PROVENANCE.md`. Kecocokan live `resPQ` **belum diketahui**. | G1 controlled Test DC exchange dengan izin eksplisit; bandingkan `resPQ`. Fallback: jangan lakukan handshake produksi dan jangan memakai key lain tanpa verifikasi. |
| Penurunan kunci Obfuscated2 dengan/tanpa secret proxy | **Tersirat dari gotd pin:** offset/codec dipisahkan; derivasi exact seluruh varian belum diketahui. | G1 vektor primer untuk secret empty, MTProxy TLS, dan codec custom. Fallback: hanya framing/ID helper; tidak ada encrypted transport. |
| Service message yang content-related | **Belum diketahui lengkap.** | Buat tabel constructor/seq_no dari source primer dan uji setiap varian pada G1. Fallback: jangan mengasumsikan semua service message dapat diabaikan. |
| Server bereaksi saat temporary key/PFS kedaluwarsa | **Belum diketahui secara live.** | Uji expiry pada server tiruan lalu Test DC yang diizinkan; retry dengan key baru tanpa plaintext fallback. |
| Error tanpa initConnection/layer terlalu lama | **Belum diketahui.** | Uji RPC server tiruan dengan varian init/layer dan katalogkan error resmi. Fallback: error bertipe, bukan mapping dugaan. |

## 29.2 Upload, download, dan batas

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :---: |
| Maksimum part untuk akun biasa, Premium, dan bot | **Belum diketahui** dari konfigurasi aplikasi saat ini. | Baca `help.getAppConfig`/`help.getConfig` pada G1/G2 dan simpan sumber nilai. Fallback: batas lokal konservatif + error bertipe; jangan hardcode angka. |
| Retensi potongan yang belum dirangkai | **Belum diketahui.** | Uji server tiruan/Test DC yang diizinkan dan catat TTL/hasil. Fallback: intent persisten dan resume aman tanpa bergantung pada retensi tak dikenal. |
| Apakah `tg_file_id` dapat dilanjutkan setelah koneksi/sesi/kunci berubah | **Belum diketahui.** | Uji perubahan konteks dan refresh `file_reference`; simpan origin context. Fallback: jangan melanjutkan byte tanpa identitas/context yang valid. |
| Masa praktis `file_reference` dan konteks asal | **Belum diketahui secara praktis.** | Uji refresh pada `FILE_REFERENCE_*`; simpan konteks asal. Fallback: refresh sebelum replay dan batalkan jika identitas berubah. |
| Paralelisme yang memicu FLOOD_WAIT/pemutusan | **Belum diketahui sebagai angka tetap.** | Gunakan backoff dari server + jitter terkendali dan uji cooldown. Fallback: batas lokal rendah, bukan klaim quota server. |

## 29.3 Bot dan channel

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :---: |
| Method yang dibutuhkan dan diizinkan untuk bot | Simbol minimum ada di `schemas/required-symbols.txt`; izin aktual **belum diverifikasi**. | Verifikasi rights dan RPC aktual pada G2/G3. Fallback: bot budget lokal, tidak ada eskalasi privilege. |
| Batas bot dan admin per channel | **Belum diketahui sebagai aturan current.** Angka 49/50 pada UI adalah kebutuhan uji, bukan fakta server. | Ambil rights/config aktual dan uji auto-demote/revoke. Fallback: reject overflow dan jangan menghardcode 50. |
| Bot menemukan channel dan access_hash tanpa data pengguna | **Belum diketahui sebagai alur lengkap.** access_hash wajib dari peer database; jangan ditebak. | Implementasi discovery melalui RPC dan persist peer access; uji min/zero/full hash. Fallback: minta identitas eksplisit dan fail closed. |
| Batas pembuatan channel dan pemberian error server | **Belum diketahui.** | Baca error/config aktual saat implementasi channel. Fallback: error bertipe dan jangan membuat channel otomatis saat batas tidak diketahui. |

Sumber pendukung yang dapat diakses: [Telegram peer database](https://core.telegram.org/api/peers)
dan [managed bots](https://core.telegram.org/api/bots/managed-bots). Halaman tersebut
menjelaskan access_hash dan BOT_CREATE_LIMIT_EXCEEDED; nilai batas aktual tetap harus
dibaca dari config/server, bukan disimpulkan dari snippet.

## 29.4 Kripto

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :--- |
| Status audit independen tiap crate PQC kandidat | **Belum diketahui lengkap.** Kandidat dipin di ADR-0003; asal RustCrypto bukan audit independen. | Catat audit/ advisory dari sumber primer per crate sebelum produksi. Fallback: diagnostic deterministic only; jangan klaim produksi PQC. |
| Constant-time pada aarch64 dan buktinya | **Belum diketahui** untuk seluruh implementasi/target. | Review assembly/source dan uji target; gunakan `subtle` untuk perbandingan yang disentuh. Fallback: jangan nyatakan constant-time terbukti. |
| Ukuran public key, ciphertext, signature, dan dampak amplop | Untuk ML-DSA-65 **tercatat dari source**: signing key 4032, verifying key 1952, signature 3309 byte; ukuran ML-KEM/X25519 dan dampak amplop harus divalidasi pada vektor. | Tambahkan golden vectors dan perhitungan overhead pada G2. Fallback: jangan menentukan frame size dari perkiraan. |
| Parameter Argon2id untuk RAM 4 GB | **Belum diketahui** tanpa benchmark perangkat. | Benchmark memory/time pada perangkat target dan simpan parameter di header. Fallback: jangan memilih parameter produksi tanpa bukti. |

Sumber NIST yang diakses: [FIPS 203](https://csrc.nist.gov/pubs/fips/203/final) dan
[FIPS 204](https://csrc.nist.gov/pubs/fips/204/final). Spreadsheet primer telah diperiksa
pada **2026-12-30 UTC**: FIPS 203 mempunyai **2 potential updates**; FIPS 204 mempunyai
**12 potential-update rows**, terakhir diperbarui **2026-07-31**. NIST menyatakan koreksi
potensial bukan perubahan resmi dan tidak memperkenalkan persyaratan teknis baru.
Daftar lengkapnya: [FIPS 203 errata](https://csrc.nist.gov/files/pubs/fips/203/final/docs/fips-203-potential-updates.xlsx)
dan [FIPS 204 errata](https://csrc.nist.gov/files/pubs/fips/204/final/docs/fips-204-potential-updates.xlsx).
Pemeriksaan daftar ini menutup pertanyaan *apa errata yang dipublikasikan*, tetapi
**audit independen/kepatuhan implementasi crate tetap `belum diketahui`** dan tidak boleh
diklaim dari keberadaan spreadsheet.

## 29.5 Android dan build

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :--- |
| NDK LTS yang menghasilkan 16 KB bawaan dan flag eksplisit | **Terkonfirmasi dari Android Developers:** NDK r28+ menghasilkan 16 KB-aligned secara bawaan; r27 atau lebih lama memerlukan linker flags. CI tetap memakai r27 dan memasang `max-page-size=16384` serta `common-page-size=16384`. | Pertahankan kedua flag dan periksa LOAD serta GNU_RELRO dengan `llvm-readelf`. Sumber: [Support 16 KB page sizes](https://developer.android.com/guide/practices/page-sizes). |
| Dependensi C/C++ dan dukungan target | **Terkonfirmasi sebagian dari lockfile/source:** SQLite bundled, ring/AWS-LC/native transitif; build Android harus membuktikan target. | CI host/Android membangun storage/PQC/TLS/downloader; audit graph aktual. Fallback: nonaktifkan spike melalui ADR jika target gagal, bukan mengganti TLS/OpenSSL. |
| Aturan foreground service, background, dan file access terbaru | **Terkonfirmasi sebagian dari dokumentasi Android:** restriksi start FGS API 31+, deklarasi service type/permission API 34+, perubahan `dataSync` API 35+, dan quota API 36+. Detail implementasi UI masih milik AGENT-UI. | UI wajib menguji OEM/process death; core menyediakan kontrak recovery. Sumber: [foreground-service changes](https://developer.android.com/develop/background-work/services/fgs/changes). Fallback: jangan mengklaim recovery latar belakang sebelum uji. |
| Kebutuhan UniFFI/JNA pada release yang diperkecil | **Belum diverifikasi.** Binding CI membuktikan generation/alignment, bukan R8/JNA runtime. | UI/release gate: uji R8 mapping, JNA load, dan perangkat fisik. Fallback: release tidak diberi label terverifikasi. |

## 29.6 Downloader

| Pertanyaan | Jawaban/status | Rencana dan cadangan |
| :--- | :--- | :--- |
| Revisi rqbit, patch, dan pemelihara | **Terkonfirmasi dari ADR-0006:** pin Git resmi `4e5f94c…`, package `9.0.0-rc.0`; fork tidak diadopsi. Pin Git bukan rilis crates.io. | Review diff dan provenance sebelum produksi. Fallback: isolated diagnostic hanya; tidak ada Session/DHT/transfer. |
| Perubahan fork yang menyentuh network/filesystem | **Belum selesai untuk seluruh diff.** Fork `anefzaoui/rqbit` mempunyai diff besar dan belum disetujui. | Audit setiap hunk network/filesystem dan uji pause/resume/crash. Fallback: jangan memakai fork. |
| Dependensi transitif unmaintained dan sikap proyek | **Belum selesai untuk seluruh graph.** Warning seperti backoff/bincode/chrono/instant/basic-toml harus ditinjau aktual. | `cargo audit` + review graph dan dokumentasikan exception hanya sesuai policy. Fallback: ganti dependensi atau nonaktifkan fitur; jangan ignore advisory untuk membuat CI hijau. |

## Fase 0 — reference ecosystem closure

| Referensi | Status G0 | Rencana/cadangan |
| :--- | :--- | :--- |
| gotd/td pin `fa000d40…` | **Terkonfirmasi sebagai sumber perilaku/pin**, bukan implementasi TELEEE atau bukti live. | Gunakan vektor G1 untuk codec/handshake; jangan menyalin kode sebagai bukti clean-room. |
| grammers resmi | **Belum diketahui**: sumber resmi tidak dapat diambil pada akses ini; fork hasil pencarian bukan otoritas. Fase 0 mencatat unknown beserta rencana/fallback, bukan mengkonfirmasi perilaku grammers. | G1 ambil source resmi, audit seq_no/migrasi/file-reference/reconnect, dan buat vektor. Fallback: tidak memakai fork sebagai authority. |
| telegramdesktop/tdesktop pin | **Terkonfirmasi sebagai input skema/provenance**; lisensi/redistribusi memerlukan clean-room review. | Review lisensi sebelum redistribusi; hanya input protokol terpin yang digunakan. |
| SurrealKV resmi tag `v1.4.0` | **Terkonfirmasi sebagai pin/patch**; build/diagnostic exact-head dicatat di Status Board #2, bukan metadata; perangkat fisik belum diverifikasi. | Pertahankan patch hash dan fallback SQLite sesuai ADR-0004 jika target gagal. |
| rqbit resmi/fork | **Terkonfirmasi sebagai keputusan pin/penolakan**; pause/resume produksi belum aman. | Isolated diagnostic saja; audit diff dan crash/resume sebelum G2 produksi. |
| Mahmud0808/TeleDrive | **Studi banding saja**, bukan bukti fitur TELEEE; Issue upstream tidak dianggap fix universal. | Uji cache/encryption/exclusion secara independen pada G2; jangan menyalin implementasi tanpa review lisensi. |

### Aturan penutupan riset Fase 0

BAB 29 mengizinkan jawaban `belum diketahui` asalkan rencana verifikasi dan cadangan
tertulis. Karena itu Fase 0 dapat ditinjau lengkap sebagai **lembar riset**: setiap
referensi mempunyai bukti primer, atau unknown yang eksplisit beserta rencana dan
fallback fail-closed. Unknown tidak boleh ditulis sebagai terkonfirmasi, dan tidak ada
klaim bahwa grammers, layer resmi terbaru, RSA live, atau perilaku server telah
terverifikasi. Detail pin dan keterbatasan tetap pada `docs/dependency-audit.md`,
`docs/mtproto-spec-notes.md`, `docs/reference-audit.md`, dan ADR-0003–0007/0023.
