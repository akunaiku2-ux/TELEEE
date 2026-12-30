# Panduan pengguna TELEEE (build G0)

Versi ini adalah fondasi aplikasi. Engine lokal sudah bisa diperiksa;
login jaringan, chat, drive, dan unduhan menyusul bersama engine core.

## Mulai

1. **Onboarding.** Masukkan **API ID** dan **API hash** pribadi Anda dari
   `my.telegram.org` (menu “API development tools”). API hash disamarkan,
   tidak dicatat, tidak diunggah ke mana pun, dan hanya dipegang di memori
   sesi ini. Pilih **Test DC** untuk mencoba dengan aman, atau
   **Production DC** untuk akun asli.
2. **Masuk.** Tab telepon: kode masuk biasanya tiba di **chat resmi Telegram**
   di perangkat lain (bukan SMS). Login QR tersedia di tab yang sama.
   Pada build ini operasi jaringan login belum tersambung ke engine, jadi
   aplikasi akan mengatakan terus terang operasi itu belum tersedia —
   bukan berpura-pura berhasil.
3. **Protocol Lab** (Pengaturan → Protocol Lab): jalankan **self-check**
   lokal (penyimpanan, PQC, TLS), lihat versi engine dan TL layer, dan
   **Salin laporan uji** untuk ditempel ke percakapan bila Anda melaporkan
   masalah. Lencana **TEST DC** / **READ-ONLY** selalu tampil di header.

## Tab utama

- **Chat** — daftar percakapan tiba di Gelombang G3. Tombol gembok membuka
  penjelasan Ghost Chat; tombol + membuka layar masuk.
- **Drive** — katalog tiba di Gelombang G2. Tombol + menjelaskan batas ini
  dan dapat membawa Anda ke Protocol Lab.
- **Galeri / Transfer** — jujur kosong sampai katalog engine tersambung.
  Di Transfer, tombol + dapat **memeriksa link**: alamat lokal/privat
  ditolak demi keamanan.
- **Pengaturan** — tema (Sistem/Terang/Graphite/AMOLED + warna dinamis),
  bahasa per aplikasi (dibuka ke pengaturan sistem Android), penyimpanan &
  cache (ukuran nyata + bersihkan cache; Offline Pins tidak pernah ikut
  terhapus), keamanan (blokir screenshot, mode baca-saja, hapus cache otomatis
  saat ganti akun, salin config ter-redact), akun, izin & baterai,
  notifikasi, dan tentang.

## Hal penting

- TELEEE adalah klien **tidak resmi**; risiko pembatasan akun ada.
  Jangan jadikan Telegram satu-satunya tempat salinan data penting.
- Master key perangkat dibungkus **Android Keystore**; bila Keystore rusak,
  panduan pemulihan tampil di Lab — katalog Anda tidak dihapus otomatis.
- Tanpa layanan push dan tanpa telemetri: notifikasi pesan hanya andal
  selama proses aplikasi dapat berjalan.
- Berbagi teks/link (termasuk `magnet:`) ke TELEEE hanya menampilkan dialog
  konfirmasi; tidak ada yang diunduh otomatis.
