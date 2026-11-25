# pos-api (Rust) + mobile (Flutter)

Kasir mobile dan "Transaksi Saya" anggota untuk Kopkar Kusuma Lestari. Database Oracle yang sama dengan desktop;
proyek C# tidak diubah. Tabel baru berprefiks `MOB_*` (user, sesi, kategori per user, nomor transaksi/idempotensi).

## Menjalankan
1. Pasang Oracle Instant Client (crate `oracle` memuat `oci.dll` saat runtime).
2. Salin `.env.example` ke `.env`, isi koneksi dan `POS_JWT_SECRET` (>= 32 karakter).
3. `cargo run -- migrate` (juga migrasi login desktop + seed admin; opsi `--admin-password`, `--skip-admin`, `--reset-admin`), lalu `cargo run -- user-add --username admin --nama "Admin" --role ADMIN`
   (password sementara dicetak sekali; wajib diganti saat login pertama), lalu `cargo run`.
4. HTTPS: dihentikan di reverse proxy (Caddy/nginx); set `POS_TRUST_PROXY=true`. Server tidak melayani TLS sendiri.
   Akun semua anggota aktif sekaligus: `cargo run -- user-add-anggota --dry-run` (hitung saja), lalu
   `cargo run -- user-add-anggota --xlsx anggota.xlsx` (username = NIK; daftar password sementara per unit kerja,
   wajib ganti saat login pertama). File berisi password: hapus setelah dibagikan.
5. Mobile: `flutter run --dart-define=API_URL=https://alamat-server`.

## Identitas
Satu akun = satu role: `KASIR` (penjualan), `ANGGOTA` (hanya data NIK-nya sendiri, NIK dari token), `ADMIN` (kelola user/kategori).
Pembatasan kategori per user kasir (`MOB_USER_KATEGORI`, kosong = semua) ditegakkan server di daftar, scan barcode, dan simpan faktur.

## Notifikasi transaksi anggota

Siapkan Firebase Cloud Messaging HTTP v1 dan service account dengan izin mengirim FCM. Simpan file JSON kredensial hanya di server dengan akses terbatas, lalu set `POS_FCM_PROJECT_ID` dan `GOOGLE_APPLICATION_CREDENTIALS` (path absolut). Tanpa konfigurasi ini API tetap berjalan, tetapi antrean tidak dikirim. Restart API setelah konfigurasi diperbaiki. Jangan menyertakan service account di APK, log, atau repositori.

Jalankan `cargo run -- migrate` sebelum menjalankan API versi ini. Migrasi memerlukan izin membuat tabel, indeks, dan trigger pada `POS_PENJUALAN`. Trigger `MOB_PUSH_SALE_INSERT` menulis antrean dalam transaksi Oracle yang sama untuk penjualan desktop dan mobile; uji migrasi dan penjualan pada database staging lebih dahulu. Karena trigger ikut dalam transaksi penjualan, kegagalan database saat menulis antrean dapat menolak penjualan, sedangkan kegagalan jaringan/FCM tidak. Worker mencoba ulang kegagalan pengiriman dengan backoff; pengiriman mungkin terduplikasi jika respons FCM hilang. Event tanpa perangkat anggota aktif ditandai selesai. Antrean yang terkirim tetap disimpan dan perlu kebijakan retensi operasional.

`PUT /api/v1/push/device` dan `DELETE /api/v1/push/device` hanya untuk akun anggota terautentikasi. Token didaftarkan per perangkat dan dilepas saat logout; logout offline tidak dapat segera mencabut token di server. Isi notifikasi umum dan detail tetap memerlukan autentikasi serta pemeriksaan kepemilikan. FCM memerlukan Google Play services; force-stop Android dapat menunda penerimaan sampai aplikasi dibuka kembali.

## Deploy produksi

Untuk rilis Pembelian Web, jalankan `pos-api migrate` dan `pos-api selftest` di staging sebelum mengganti API. Gunakan pemilik tabel Oracle yang juga dipakai BackOffice agar migrasi dapat membuat trigger pada `POS_PEMBELIAN` dan `POS_PEMBELIANDETAIL`. Trigger melindungi faktur web aktif sehingga koreksi dilakukan dari web. Verifikasi pembelian lama dari BackOffice dan cocokkan stok serta hutang dengan faktur web uji sebelum merilis web.

Untuk tes transaksi Oracle, arahkan `POS_TEST_ORACLE_PEMBELIAN` ke skema **kosong dan sekali pakai** dengan format `user/password@connect`, lalu jalankan `cargo test --test pembelian_oracle -- --nocapture`. Tes mengisi skema dengan tabel dan data contoh. Gunakan skema yang bisa dibuang setelah tes.

Modul Kas & Bank (`/api/v1/kas/*`, ADMIN): tabel `MOB_KAS_AKUN` dan `MOB_KAS_MUTASI`, tanpa trigger. Mutasi dari modul lain masuk lewat `POST /api/v1/kas/tarik` (penjualan tunai per hari, `MOB_BELI_BAYAR`, `FIN_PINJAMAN`) yang hanya mencatat selisih, sehingga aman diulang dan menghasilkan koreksi bila transaksi asal berubah. Tes Oracle: `POS_TEST_ORACLE_KAS` (skema kosong sekali pakai), `cargo test --test kas_oracle -- --nocapture`.

Modul Pinjaman: anggota mengajukan lewat `/api/v1/saya/pinjaman` (NIK dari token); pengurus ADMIN memproses lewat `/api/v1/pinjaman/{id}/{verifikasi|setujui|tolak|cairkan}` sesuai hak tahap di `MOB_PINJAMAN_HAK` (satu pengajuan wajib ditangani orang berbeda per tahap). Pengajuan disetujui antre FIFO; pencairan hanya untuk kepala antrian bila sisa `MOB_PINJAMAN_PLAFON` periode (plafon − `SUM(FIN_PINJAMAN.PINJAMAN)` periode berjalan) cukup. Pencairan menulis `FIN_PINJAMAN` + `FIN_PINJAMAN_DETAIL` (nomor `P-yy-nnnnnn`, anuitas sama dengan BackOffice), jadi tagihan dan tarik KAS tidak berubah. Aturan: `FIN_SETTINGS` BUNGA_EFEKTIF, MAXANGSURAN, MAX_PINJAMAN (0 = tanpa batas). Tes Oracle: `POS_TEST_ORACLE_PINJAMAN`, `cargo test --test pinjaman_oracle`.

`.\rust-api\tools\deploy-api.ps1` (dari root repo): test, build release, kirim lewat SSH ke `.tmp`, cocokkan sha256, cadangkan ke `pos-api-release.prev.exe`, tukar biner, restart layanan `KopkarPosApi`, health check, dan rollback otomatis bila gagal. Jalankan `pos-api migrate` terpisah bila rilis memuat perubahan skema. `pos-api selftest` menjalankan query baca saja terhadap database yang dikonfigurasi (dipanggil otomatis oleh deploy sebelum biner ditukar). Urutan lengkap (preflight, smoke test, rollback, web) ada di [`docs/deploy-produksi.md`](../docs/deploy-produksi.md); `-DryRun` melatih test + build tanpa SSH.

## Endpoint (`/api/v1`)
auth: `login`, `refresh`, `logout`, `ganti-password`, `GET /me` · kasir: `periode/status`, `transaksi/nomor`, `barang`,
`barang/by-barcode/{kode}`, `kategori`, `pelanggan`, `pelanggan/by-nik/{nik}`, `POST faktur`, `GET faktur/{no}` ·
anggota: `saya/ringkasan`, `saya/transaksi`, `saya/transaksi/{no}` · admin: `admin/dashboard`, `admin/produk` (+ `PUT admin/produk/{id}`, `PUT/DELETE admin/produk/{id}/foto`), `GET produk/{id}/foto`, `admin/users` (+ `reset-password`, `aktif`, `kategori`), `admin/kategori`.

## Foto produk
Admin mengunggah foto lewat `PUT /admin/produk/{id}/foto` (body = bytes PNG/JPEG mentah). Server memvalidasi isi file: maks 1 MB,
jenis dari magic bytes, file lengkap (tidak terpotong), sisi 200-2048 px, dan hampir persegi (selisih lebar-tinggi maks 10%).
Disimpan di tabel `MOB_PRODUK_FOTO` (BLOB; dibuat oleh `cargo run -- migrate`, **jalankan sebelum deploy**); `POS_PRODUCT` tidak diubah.
`foto` (di `/barang`) / `foto_versi` (di `/admin/produk`) = epoch detik unggah atau null; klien memakainya sebagai kunci cache.

## Idempotensi dan offline
Fase 1 wajib online. `POST /transaksi/nomor` dan `POST /faktur` wajib menerima header `Idempotency-Key` UUID v4.
Mobile memakai satu kunci per checkout. Penerbitan nomor dengan kunci yang sama mengembalikan nomor yang sama;
penyimpanan faktur dengan kunci dan payload yang sama mengembalikan faktur yang sama (`duplikat: true`),
sedangkan payload berbeda menghasilkan `409 KONFLIK`. Catatan kunci tersimpan di `MOB_IDEMPOTENCY` tanpa kedaluwarsa
agar checkout dapat dipulihkan setelah aplikasi dimulai ulang. Jalankan `cargo run -- migrate` sebelum deploy API.
Nomor BBM-yy-nnnnnn tetap memakai counter `NOMOR_TRANSAKSI` kode `BBM` (terpisah dari counter desktop `PENJUALAN`, FOR UPDATE).
Untuk offline kelak: antrean lokal faktur bernomor yang sudah diterbitkan, kontrol limit tetap di server saat sinkron
(faktur kredit bisa ditolak saat sinkron), cache katalog dan pelanggan yang lebih lengkap.

## Batasan yang diketahui
- Tidak ada OpenAPI; model Dart ditulis tangan di `mobile/lib/core/models.dart`.
- Struk: PDF 58 mm lewat dialog cetak/bagikan; printer thermal Bluetooth langsung belum diimplementasikan.
- Harga rupiah tetap bilangan bulat; qty API menerima angka desimal hingga dua tempat, dengan perhitungan server memakai Decimal.
- Cache lokal katalog belum ada (pencarian lewat server dengan paging dan debounce).

## Tagihan vs Rekap

`GET /api/v1/admin/tagihan-vs-rekap?periode=202603&remise=1` hanya untuk ADMIN; remise 1 = Remise I, 2 = Remise II, 3 = Bulanan. Tagihan Waserda berasal dari cursor `rekap_NIK` pada `FINANCE.TAGIHAN_ALL`; rekap adalah jumlah penjualan kredit dalam rentang tanggal terpilih. Selisih adalah tagihan dikurangi rekap, dan bukan otomatis kesalahan. Endpoint tidak mengubah data.


Prosedur rilis Penjualan Web mengikuti urutan migrasi Oracle, API, lalu web. Jalankan `pos-api migrate` di staging untuk memasang arsip dan izin transaksi `MOB_JUAL_*` serta memperbarui trigger faktur nonanggota. Jalankan `cargo test --test penjualan_oracle -- --nocapture` dengan `POS_TEST_ORACLE_PENJUALAN` menunjuk skema Oracle kosong dan sekali pakai. Verifikasi juga faktur lama dan status penagihan di staging sebelum menerapkan migrasi ke produksi.
