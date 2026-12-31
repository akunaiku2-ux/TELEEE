# ADR-0027: G1 FFI auth surface

- Status: **G1 FFI AUTH SOURCE CHECKPOINT — typed `NotImplemented(G1)` stubs; not a live login implementation or G1 completion claim.**
- Tanggal: 2026-12-29 UTC.
- Sumber koordinasi: Issue #9, komentar AGENT-UI `8238641814` dan `8239698465`.

## Keputusan

Empat method diekspos pada `StgEngine` dengan error `StgError` yang sudah ada:

| Method | Parameter | Hasil |
| :--- | :--- | :--- |
| `start_phone_login` | `phone_e164: String` | `LoginChallenge` |
| `verify_login_code` | `challenge: String`, `code: String` | `LoginOutcome` |
| `submit_login_password` | `challenge: String`, `password: String` | `Authenticated` |
| `start_qr_login` | tidak ada | `QrChallenge` |

`LoginChallenge` adalah record opaque `{ id: String }`. Sesuai komentar UI,
continuation method menerima `id` sebagai `String`; UI harus meneruskan nilai itu
apa adanya, tanpa menginterpretasi atau mencatatnya. `LoginOutcome` mempunyai
`PasswordRequired` dan `Authenticated { account_ref: String }`. Password login
mengembalikan record `Authenticated { account_ref: String }`, yang UI map ke varian
terautentikasi pada `LoginOutcome`. `QrChallenge` mempunyai `login_url: String` dan
`expires_in_seconds: u32` (lifetime relatif, bukan timestamp absolut).

Bentuk target-only lama (`PhoneInput`, `CodeInput`, `SecretInput`, dan
`expires_at_unix`) tidak dipakai untuk empat permukaan FFI ini. Perbedaan ini adalah
keputusan kontrak yang disengaja berdasarkan komentar UI, bukan perubahan diam-diam;
mapping UI dicatat pada `ui-handoff-map.md` dan Issue #9.

## Error, keamanan, dan batas

Semua method saat ini mengembalikan `CoreError::NotImplemented` dengan operation yang
tepat dan `target_wave = "G1"`, lalu dipetakan ke `StgError::NotImplemented` dengan
`FfiErrorInfo.code = NOT_IMPLEMENTED` dan action `do_not_assume_success`. Tidak ada
method yang mengembalikan sesi palsu, mengubah state engine, atau membuka socket.
Input phone/OTP/password dibungkus `Zeroizing<String>` sejak boundary FFI dan tetap
ter-zeroize pada path return/error/panic; Debug auth types diredaksi.

Permukaan ini bersifat aditif terhadap permukaan aktual kontrak `0.3.0`, yang sebelumnya
tidak memiliki method auth. Tag `core-contract-v0.3.0` tidak dipindahkan. Perubahan
bentuk lebih lanjut memerlukan handoff/migrasi dan versi kontrak yang sesuai.

## Verifikasi dan batas

Test core dan FFI mencakup empat operation, metadata error, state yang tidak berubah,
serta redaction Debug. Kompilasi/test/binding/Android gate harus diverifikasi melalui
satu batch CI exact-head setelah seluruh source/test/dokumen ditulis. Tidak ada live
Test DC, physical-device, release, merge, atau `core-wave1-ready` claim dalam increment
ini. Implementasi Obfuscated2/auth-key/PFS/SRP dan login protokol tetap terbuka.
