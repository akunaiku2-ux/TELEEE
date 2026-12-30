# Model ancaman dan keamanan — G0

Status: **G0 contract `0.3.0` candidate — static-review checkpoint; exact-head CI/tag
state is tracked in Status Board #2.** AGENT-UI telah menjalankan scaffold; konfirmasi
pemetaan tetap Issue #4/G4. Tabel ini
mencakup risiko scaffold dan gerbang sebelum fitur berikutnya diaktifkan; bukan sertifikasi keamanan produk.

## STRIDE

| Ancaman | Contoh pada sistem | Kontrol sekarang | Gerbang berikutnya |
| :--- | :--- | :--- | :--- |
| Spoofing | Constructor TL, DC, perangkat sync palsu | Pin schema/layer, AccountScope, DeviceTrust; handshake belum ada | Vektor primer, verifikasi signature, Test DC |
| Tampering | Frame, delta, katalog, ciphertext | Checked framing dan typed errors; AEAD/signature belum diimplementasikan | Tag/hash/signature verification dan uji tamper |
| Repudiation | Delta sync disangkal asalnya | DeviceTrust state machine awal | ML-DSA key registration/revocation |
| Information disclosure | Token, auth key, isi pesan pada log/event | Tidak ada secret hardcoded; diagnostik hanya boolean; redaksi dirancang | Allowlist redactor + canary test sebelum event/log |
| Denial of service | Panjang TL/packet/vector, rekursi, buffer | Batas byte/depth/vector/packet dan checked allocation pada codec | Fuzz, backpressure, resource benchmark |
| Elevation of privilege | Akun/bot/Test DC tercampur | AccountScope memisahkan owner dan environment | Isolasi storage/session dan uji lintas akun |

## Risiko sisa saat ini

- `stg-wire` hanya framing terbatas; tidak ada handshake, AES-IGE, PFS, atau SRP.
- `stg-pqc` hanya diagnostic deterministik; tidak ada CSPRNG produksi, envelope,
  atau key management.
- Storage spike menyimpan data non-secret pada path sementara dan tidak merupakan
  brankas terenkripsi.
- Downloader spike tidak membuat session, socket, tracker, DHT, UPnP, atau transfer.
- Live Test DC dan perangkat fisik belum diverifikasi.

## Pelaporan kerentanan

Jangan membuka issue publik berisi credential, token, auth key, atau data akun.
Laporkan melalui issue keamanan repositori dengan langkah reproduksi, dampak,
versi/commit, dan bukti ter-redact. Tim harus meninjau advisory serta keterjangkauan
jalur sebelum ada pengecualian; pengecualian memerlukan pemilik dan tanggal tinjau.

## Kontrol wajib sebelum rilis

Semua verifikasi kegagalan harus fail-closed, nonce/AEAD tidak boleh dipakai ulang,
input eksternal dibatasi, secret tidak boleh muncul pada Debug/log/event, dan unsafe
hanya pada boundary yang didokumentasikan. `cargo-audit` dan `cargo-deny` harus hijau
serta setiap advisory baru dianalisis, bukan diabaikan.
