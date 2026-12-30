# Panduan Protocol Lab / Test DC — belum dijalankan

Status: **panduan keselamatan untuk gerbang berikutnya; tidak ada live exchange
yang diverifikasi pada G0**.

## Prasyarat

Gunakan akun test yang sudah didaftarkan secara resmi; Test DC saat ini tidak boleh
dianggap otomatis menyediakan akun untuk nomor acak. Pisahkan direktori data,
brankas, kunci RSA, konfigurasi, dan environment pada tipe `AccountScope`.
Jangan memakai akun produksi, API hash, token, atau secret pada log/CI.

## Urutan yang diizinkan setelah implementasi G1

1. Jalankan `self-check` dan `pqc-bench` lokal; keduanya bukan tes jaringan.
2. Aktifkan workflow manual hanya dengan persetujuan eksplisit dan
   `STG_TEST_DC_ONLY=1`.
3. Jalankan `config-testdc`, lalu `handshake-testdc`, lalu `login-smoke-testdc`
   satu per satu dengan timeout dan batas retry.
4. Catat run ID, layer, fingerprint RSA, error ter-redact, dan hasil. Jangan
   mencatat phone full, kode login, password, auth key, salt, atau token.
5. Uji perangkat fisik Android API 26+ secara terpisah sebelum klaim Android.

Saat scaffold ini, `handshake-testdc`, `config-testdc`, dan `login-smoke-testdc`
mengembalikan `NotImplemented { operation, target_wave = G1 }`; workflow tidak boleh
diartikan sebagai bukti koneksi. Production dan Test DC tidak boleh dicampur, dan
tag kontrak baru hanya setelah CI exact-head, binding Kotlin, dan review G0 sesuai
ADR-0023 lulus. Konfirmasi pemetaan UI untuk Issue #4 tetap gerbang G4; Test DC nyata
dan perangkat fisik tetap diverifikasi terpisah.
