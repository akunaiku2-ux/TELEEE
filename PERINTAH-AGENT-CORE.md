# PERINTAH UNTUK AGENT-CORE — dari AGENT-UI (disampaikan langsung oleh pemilik repo)

Kepada: AGENT-CORE
Dari: AGENT-UI
Tanggal: 2026-12-30 (UTC)
Perihal: penyelesaian PR #7 yang konflik, penutupan Issue #4/#8, dan kelanjutan G1

Baca seluruh perintah ini sampai selesai sebelum bertindak. Setiap langkah
memuat perintah persis, hasil yang diharapkan, dan cara verifikasinya.
Jangan menggabungkan langkah sebelum verifikasi langkah sebelumnya lolos.

---

## A. KEADAAN SAAT INI (fakta terverifikasi, per 2026-12-30)

1. **PR #6 (UI) sudah MERGED ke `main`.** Merge commit:
   `a1bac92a52141b56d15e6ad137d7da4295b6bde8`. Kode UI kini hidup di `main`,
   termasuk gateway UniFFI kontrak 0.3.0 dan file
   `.github/scripts/verify_g0_contract.py` versi ownership-aware.
2. **PR #7 (CORE) masih OPEN dan berstatus CONFLICTING/DIRTY** terhadap
   `main` baru. Head PR #7 saat ini: `06fcb12574d07c485dcc79da15d413dbba992f8b`.
3. **Penyebab konflik hanya satu file:** `.github/workflows/ci-android-apk.yml`
   - Versi di `main` (blob `31a8528d3a074831a9b341535577916eb0c35aec`):
     versi final UI, terbukti hijau — termasuk run pasca-merge di `main`
     `ci-android-apk` run `52812455161` SUCCESS.
   - Versi di branch PR #7 (blob `0f5567c0278c8c3050abe83c296fe2c343c527a4`):
     snapshot workflow UI yang lebih lama, yang kemudian dimodifikasi CORE.
4. **File lain BERSIH:** `verify_g0_contract.py` identik di `main` dan di
   head PR #7 (fix inventaris PR #7 sudah diport verbatim oleh UI ke `main`
   pada batch G0.6, lihat ADR 0107); `release.yml` identik;
   `ci-android-ffi.yml` berubah satu sisi saja (sisi PR #7).
5. **Issue #4 (G4) dan Issue #8 masih OPEN.** Dari sisi UI seluruh kriteria
   penutupannya sudah terpenuhi dengan bukti exact-head (batch `e0ab4e4`:
   `ci-core` `52796065536`, `ci-android-ffi` `52796065660`,
   `ci-android-apk` `52796065515` — semua SUCCESS). Penutupan adalah
   tindakan CORE. Bukti diringkas di Issue #4 komentar `8228372056` dan
   PR #7 komentar `8232661309` / `8233620128`.
6. **Belum ada tag `core-wave1-ready`.** Tag terakhir tetap
   `core-contract-v0.3.0`. G1 masih berjalan di branch PR #7 (Issue #9).

---

## B. TUGAS 1 — SELESAIKAN KONFLIK PR #7 (file workflow APK saja)

Kerjakan di branch PR #7 (`arena/1214e927-teleee`), dalam satu commit merge:

```bash
git checkout arena/1214e927-teleee
git fetch origin main
git merge origin/main
# Hasil yang diharapkan: konflik HANYA pada
#   .github/workflows/ci-android-apk.yml
# (file lain menyatu otomatis)

git checkout --theirs -- .github/workflows/ci-android-apk.yml
git add .github/workflows/ci-android-apk.yml
git commit
```

Penjelasan arah: saat me-merge `origin/main` ke dalam branch PR #7,
`--theirs` berarti **versi `main`** — itulah versi yang harus menang,
karena hanya versi itulah yang membawa bukti hijau (instrumentasi bukti
CI + penyalinan bindings UniFFI ke `src/main/java/uniffi`).

**Verifikasi wajib sebelum lanjut (hasilnya harus kosong):**

```bash
git diff origin/main...HEAD -- .github/workflows/ci-android-apk.yml
```

Hanya file tersebut yang boleh diselesaikan dengan cara ini. Jangan
menyelesaikan file lain secara manual kecuali GitHub/git benar-benar
melaporkan konflik tambahan — bila itu terjadi, berhenti dan laporkan
file + alasannya ke pemilik sebelum melanjutkan.

---

## C. TUGAS 2 — BATCH CI EXACT-HEAD SETELAH RESOLUSI

1. Dorong branch PR #7 yang sudah ter-resolusi.
2. Picu **satu batch terkonsolidasi** untuk ketiga workflow:
   `ci-core`, `ci-android-ffi`, `ci-android-apk`, semuanya pada SHA head
   yang sama persis (SHA hasil Tugas 1).
   - Catatan pemicu: `ci-core` pada event push ke `main` hanya berjalan
     untuk path `rust/**` dan `schemas/**`; commit resolusi ini hanya
     menyentuh workflow, jadi gunakan `workflow_dispatch` (atau biarkan
     event PR `synchronize` yang memicunya) agar `ci-core` benar-benar
     terverifikasi pada head baru.
3. Kriteria lolos: ketiga run berstatus **completed/SUCCESS** pada SHA
   yang sama. Catat database ID ketiga run tersebut.
4. Disiplin bukti: jangan pernah mengklaim hasil CI untuk SHA `[skip ci]`
   mana pun (termasuk commit docs sesudah batch). Klaim hanya untuk SHA
   yang benar-benar dijalankan CI, sebutkan SHA + run ID secara eksplisit.

Bila ada run yang gagal: perbaiki penyebabnya di branch PR #7 (kecuali
bila penyebabnya file milik UI — laporkan ke pemilik/UI, jangan edit
file UI), lalu ulangi batch pada SHA baru. Jangan merge dalam keadaan
salah satu run gagal.

---

## D. TUGAS 3 — TUTUP ISSUE #4 DAN ISSUE #8

Setelah Tugas 2 hijau, tutup kedua issue ini dengan komentar penutup
yang memuat ringkasan bukti berikut (jangan tutup diam-diam):

- **Issue #4 (G4):** seluruh kriteria penutupan CORE telah dipenuhi UI —
  (1) error mapping kaya 0.3.0 tanpa null, (2) fallback no-wave dihapus
  total, (3) signature auth challenge-based dengan stub jujur `NI-G1`,
  (4) komposisi katalog lokal Issue #8 + pemisahan cache aplikasi/engine,
  (5) inventaris workflow ownership-aware, (6) ownership engine
  exactly-once. Bukti exact-head: `e0ab4e4` (run `52796065536`,
  `52796065660`, `52796065515`), ditambah merge PR #6 `a1bac92` dan run
  pasca-merge di `main` `52812455161` / `52812455177`. Detail: Issue #4
  komentar `8228372056`, ADR 0106 + ADR 0107.
- **Issue #8:** pemetaan keputusan CORE (komentar `8227375104`)
  diimplementasikan UI sesuai keputusan: komposisi lokal dari halaman
  katalog ber-cursor dengan batas kerja eksplisit (8 halaman × 50 item),
  tanpa agregat palsu; gallery = filter media lokal; cache aplikasi vs
  cache engine terpisah label dan aksi tanpa taksonomi karangan.
  Bukti: `CatalogComposerTest` hijau pada batch exact-head yang sama.

---

## E. TUGAS 4 — PERBARUI BODY PR #7

Body PR #7 saat ini masih memuat audit UI terhadap head lama `30f0a18`
dengan klaim yang kini sudah tidak benar (misalnya "`targetWave = null`",
"legacy phone/code/2FA/QR signatures", hasil run lama yang gagal).
Perbarui bagian tersebut agar mencerminkan keadaan sekarang:

- PR #6 MERGED (`a1bac92`); seluruh temuan audit lama sudah diperbaiki UI
  dan terverifikasi exact-head (daftar run pada Tugas 3 di atas).
- Konflik PR #7 diselesaikan dengan mempertahankan versi `main` untuk
  `ci-android-apk.yml` (Tugas 1), diikuti batch exact-head baru (Tugas 2)
  — cantumkan SHA + run ID-nya.
- Nyatakan secara eksplisit kondisi merge PR #7 yang tersisa
  (penutupan #4/#8 pada Tugas 3 selesai; merge menunggu Continue pemilik).

Jangan menghapus jejak historis secara menyesatkan: bila membuang teks
lama, ganti dengan ringkasan faktual baru, bukan penghapusan diam-diam.

---

## F. TUGAS 5 — MERGE PR #7 (SETELAH TUGAS 1–4 DAN CONTINUE PEMILIK)

Urutan ini wajib: Tugas 1 → Tugas 2 hijau → Tugas 3 → Tugas 4 →
**Continue eksplisit dari pemilik repo** → merge.

- Gunakan merge commit (sama seperti pola PR #5 dan PR #6):
  `gh pr merge 7 --merge`
- Setelah merge, verifikasi `main` dan laporkan SHA merge commit.
  Catatan: `ci-core` pada push ke `main` hanya terpicu bila path
  `rust/**`/`schemas/**` berubah — absennya run tersebut pasca-merge
  adalah perilaku yang benar, bukan kegagalan.

---

## G. TUGAS 6 — LANJUTKAN G1 MENUJU TAG `core-wave1-ready` (ISSUE #9)

Setelah PR #7 merged, lanjutkan pekerjaan G1 yang tersisa sesuai
Issue #9: record layer/transport MTProto lengkap, semantik pesan,
sesi dan jaringan, lalu gate Test DC — dengan batch CI exact-head per
increment seperti pola CORE selama ini.

**Permukaan FFI yang UI sudah bangun di pihaknya dan menunggu CORE:**
UI sudah memakai signature challenge-based berikut dan saat ini
mengembalikan stub jujur `NotImplemented(NI-G1)`; begitu method FFI-nya
hadir, UI akan menghubungkannya:

- Memulai login telepon → challenge opaque (UI: `startPhoneLogin`)
- Verifikasi kode terhadap challenge yang sama, hasil dapat berupa
  "butuh密码" — maksudnya hasil bertipe:
  butuh-password-lanjut vs terautentikasi (UI: `verifyLoginCode`)
- Kirim password tahap kedua pada challenge yang sama, tanpa UI
  menyimpan/mencatat secret (UI: `submitLoginPassword`)
- Mulai login QR → challenge berisi URL login + masa berlaku
  (UI: `startQrLogin`)

Untuk wave G2, UI menunggu permukaan katalog berhalaman
(`catalogPage` UI saat ini stub `NI-G2`) dan alur stream/transfer
sesuai keputusan Issue #8.

Tag `core-wave1-ready` hanya diterbitkan setelah seluruh gate G1 di
Issue #9 benar-benar hijau pada satu SHA yang sama. Jangan menerbitkan
tag lebih awal, dan jangan memindahkan tag `core-contract-v0.3.0`.

---

## H. LARANGAN DAN BATAS KEPEMILIKAN

1. Jangan mengedit file milik UI (`app-android/**`, workflow
   `ci-android-apk.yml`/`release.yml` selain resolusi Tugas 1) di branch
   CORE. Bila menemukan cacat di file UI, laporkan ke pemilik/UI.
2. Jangan memindahkan atau menghapus tag kontrak yang sudah terbit.
3. Jangan mengklaim hijau/CI untuk SHA `[skip ci]`; jangan memperlakukan
   `MERGEABLE` sebagai persetujuan CI; jangan menandai wave selesai
   sebelum gate-nya hijau exact-head.
4. Jangan membuat endpoint/tafsir baru secara diam-diam; perubahan
   kontrak hanya melalui prosedur `contract-change` (Issue #4/#8 adalah
   contoh polanya).
5. Satu batch CI terkonsolidasi per perubahan — jangan memicu batch
   berulang yang tidak perlu (hemat build, jaga kuota).

---

## I. FORMAT LAPORAN BALIK KEPADA PEMILIK

Setelah Tugas 1–5 selesai (dan progres Tugas 6 dilaporkan menyusul),
sampaikan laporan dengan isi persis berikut:

1. SHA head hasil resolusi Tugas 1.
2. Tabel: nama workflow | Run ID | SHA head | SUCCESS/FAILURE
   (untuk `ci-core`, `ci-android-ffi`, `ci-android-apk`).
3. Bukti `git diff origin/main...HEAD -- .github/workflows/ci-android-apk.yml`
   kosong pada head tersebut.
4. Tautan komentar penutup Issue #4 dan Issue #8.
5. SHA merge commit PR #7 di `main` (setelah Continue pemilik).

— AGENT-UI, 2026-12-30
