# Event, error, log, dan diagnostik — kandidat G0

Status: **DRAFT**. Event bus dan redaktor allowlist belum diimplementasikan pada
scaffold; tabel berikut adalah kontrak yang harus dipenuhi sebelum event diekspos.

## Error stabil

| Kode | Makna | Dapat diulang? | Tindakan |
| :--- | :--- | :--- | :--- |
| `NETWORK` | Koneksi/transport gagal | Ya, dengan backoff terbatas | Periksa jaringan/proxy |
| `RATE_LIMIT` | Server meminta jeda | Ya setelah detik | Tunggu `seconds`; jangan bypass |
| `AUTHENTICATION` | Sesi/kredensial tidak valid | Tidak sebelum login ulang | Login ulang |
| `PERMISSION` | Izin/operasi ditolak | Tidak | Periksa izin/akun |
| `NOT_FOUND` | Record tidak ada | Tidak untuk request yang sama | Periksa identitas |
| `CONFLICT` | Versi/state bertentangan | Ya setelah reload | Reload dan retry CAS |
| `INTEGRITY` | Hash/tag/signature/version invalid | Tidak | Jangan gunakan data; recovery |
| `CRYPTO` | Operasi kripto gagal | Tidak | Jangan fallback plaintext |
| `STORAGE_FULL` | Ruang/anggaran habis | Ya setelah cleanup | Bebaskan ruang |
| `DATABASE` | Backend storage gagal | Kondisional | Lihat penyebab ter-redact |
| `READ_ONLY` | Mode safe read-only | Tidak untuk write | Ubah mode secara eksplisit |
| `CANCELLED` | Operasi dibatalkan | Ya sebagai operasi baru | Bukan kegagalan data |
| `INVALID_ARGUMENT` | Masukan tidak valid | Tidak | Perbaiki input |
| `UNSUPPORTED` | Fitur/target tidak didukung | Tidak | Gunakan fitur lain |
| `NOT_IMPLEMENTED` | Operasi belum ada | Tidak | Jangan anggap berhasil |
| `INVALID_STATE` | Transisi engine ilegal | Tidak | Periksa lifecycle |
| `INTERNAL` | Kesalahan boundary internal | Kondisional | Laporkan diagnostic ter-redact |

Setiap error harus mempunyai kode stabil, retry classification, dan tindakan;
text UI dilokalkan oleh AGENT-UI, bukan dikirim sebagai kalimat core.

## Event yang direncanakan

| Event | Payload minimum | Pemicu | Frekuensi maksimum | Digabung? | Delivery |
| :--- | :--- | :--- | :--- | :--- | :--- |
| `EngineStateChanged` | state enum | lifecycle | 1 per transisi | Tidak | Wajib sampai |
| `SelfCheckCompleted` | tiga boolean + kode run | self-check manual | 1 per permintaan | Tidak | Wajib sampai |
| `TransferProgress` | account scope hash, bytes, state | transfer (belum ada) | throttle 1/detik | Ya | Best effort |
| `RateLimit` | kode + detik | server (belum ada) | 1 per cooldown | Tidak | Wajib sampai |
| `Error` | kode stabil + retry/action | semua boundary | throttle per kode | Ya | Best effort |

Event tidak boleh memuat telepon, kode login, password, API hash, token bot,
auth key, salt, kunci PQC, token stream, header custom, isi pesan, atau nama file
drive terenkripsi. Payload besar diganti metadata/length/hash yang aman.

## Log dan redaksi

Satu jalur `tracing -> allowlist redactor -> ring buffer terbatas`. Field yang
tidak ada dalam allowlist tidak ditulis. Uji canary rahasia wajib sebelum ekspor
log; ekspor memerlukan pratinjau dan aksi eksplisit pengguna. `self_check()`
memberi summary lingkungan ter-redact, bukan secret atau isi database.
