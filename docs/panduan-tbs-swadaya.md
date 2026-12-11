# Panduan Operasional TBS Swadaya (Web Admin)

Panduan ini untuk petugas koperasi yang mencatat pembelian TBS (tandan buah segar) dari petani swadaya. Alurnya: siapkan aturan grading, data divisi dan kendaraan, input nota timbang dan grading, lalu bayar divisi dari kas TBS.

> Semua gambar di panduan ini adalah tangkapan layar uji tanggal **11/12/2026**. Datanya diambil dari laporan grading PKS (`grading.xlsx`, unit DT 20 FKK, kebun FAJAR BALAI MANDIRI). Nota uji itu sudah dibatalkan dan dihapus setelah pengujian. Hasil uji di server produksi (admin.kopkarksk.com) ada di bagian [Hasil uji produksi](#hasil-uji-produksi-11122026).

## 0. Persiapan sebelum mulai (sekali)

Sudah disiapkan di produksi pada 11/12/2026:

| Hal | Isi di produksi | Catatan |
|---|---|---|
| Akun kas untuk TBS | `KAS-TBS — Kas Pembelian TBS`, jenis KAS, saldo awal Rp 0 per 26/11/2026 | **Bukan** default tunai, jadi penjualan tunai tidak ikut masuk ke kas TBS |
| Akun kas utama | `KAS-UTAMA — Kas Utama`, jenis KAS, saldo awal Rp 0 per 26/11/2026 | **Default** untuk transaksi tunai (penjualan) |
| Aturan grading | Nilai KSK (lihat bagian 1), target sampel 125 janjang | |
| Nomor nota | Mulai dari **TBS-000001** | Nomor nota yang dihapus tidak dipakai ulang |

Sebelum membayar nota pertama, catat uang modal yang diserahkan ke kas TBS lewat **Kas & Bank → Catat Mutasi** (kas masuk ke `KAS-TBS`). Jika tidak dicatat, saldo kas TBS akan minus setelah pembayaran. Pembayaran tidak boleh bertanggal sebelum tanggal saldo awal akun.

## Ringkasan alur

| No | Langkah | Menu | Siapa |
|---|---|---|---|
| 0 | Siapkan akun kas TBS dan catat modal kas (sekali) | **Kas & Bank** → Akun / Catat Mutasi | Admin |
| 1 | Periksa aturan grading (sekali, atau saat aturan POM berubah) | TBS Swadaya → **Aturan grading** | Admin |
| 2 | Daftarkan divisi dan kendaraan (sekali per divisi/kendaraan) | TBS Swadaya → **Divisi**, **Kendaraan** | Admin |
| 3 | Input nota timbang dan grading tiap truk masuk | TBS Swadaya → **Nota TBS** | Admin |
| 4 | Periksa dan cetak nota | Nota TBS → ikon cetak | Admin |
| 5 | Bayar divisi dari kas TBS | TBS Swadaya → **Pembayaran KAS** | Admin/kasir |
| 6 | Cocokkan buku kas | **Kas & Bank** → Buku Kas / Bank | Admin |
| 7 | Laporan harian / bulanan | TBS Swadaya → **Laporan** | Admin |

Buka menu lewat sidebar: **Anggota & keuangan → TBS Swadaya**.

## 1. Aturan grading

![Aturan grading](img/tbs/01-aturan-grading.png)

Tab **Aturan grading** menyimpan parameter denda per kategori. Nilainya harus sama dengan aturan POM (PT. KSK – Balai Riam):

| Kategori | Ambang (%) | Faktor netto (%) | Keterangan |
|---|---|---|---|
| UN RIPE | 0 | 50 | |
| UNDER RIPE | 3 | 50 | denda hanya kelebihan di atas 3% |
| RIPE | 0 | 0 | tidak didenda; jumlahnya dihitung otomatis |
| OVER RIPE | 5 | 25 | denda hanya kelebihan di atas 5% |
| EMPTY BUNCH | 0 | 100 | |
| ROTTEN | 0 | 50 | |
| ABNORMAL | 5 | 50 | denda hanya kelebihan di atas 5% |
| LONG STALK | 0 | 1 | tidak ikut total sampel |

**Target sampel** = 125 janjang. Target diisi di tab ini (isian **Target sampel (janjang)** di atas tabel), bukan di form nota. Form Input nota hanya menampilkannya sebagai keterangan "target 125 janjang", sehingga operator tidak bisa mengubah target per nota. Jika admin mengubah target saat operator sedang mengisi nota, nota ditolak dengan pesan *"Target sampel yang berlaku adalah … janjang. Periksa kembali pratinjau nota."* Pratinjau dimuat ulang dengan target baru; periksa angkanya lalu simpan lagi.

**Pembulatan** = 10 kg. Kolom **Toleransi** hanya penanda di laporan dan tidak memengaruhi denda.

**Rumus:**

- Grading % = janjang × 100 ÷ target sampel.
- Denda (kg) = (grading % − ambang %), minimal 0, × faktor % × total TBS (kg). Hasilnya dibulatkan ke kelipatan 10 kg terdekat (0,5 dibulatkan ke atas).

Rumus ini sama dengan rumus di Excel laporan grading PKS.

Perubahan aturan hanya berlaku untuk nota yang **disimpan sesudahnya**. Nota lama tidak ikut berubah. Simpan dengan **Simpan aturan** (atau Ctrl + Enter).

## 2. Mendaftarkan divisi dan kendaraan

> Tangkapan layar di bagian ini masih memakai nama lama (**Petani**, isian **Kode / disivi**). Isinya sama; kini tab bernama **Divisi** dan isian **Kode divisi**.

![Form tambah divisi](img/tbs/02-petani-tambah.png)

1. Buka tab **Divisi** → klik **Tambah divisi**.
2. Isi **Kode divisi**, misalnya `FBM`, dan **Nama**, misalnya `FAJAR BALAI MANDIRI`. No. HP boleh kosong.
3. Biarkan **Aktif** tercentang, lalu klik **Simpan**.

![Daftar divisi](img/tbs/03-petani-daftar.png)

Lalu buka tab **Kendaraan** → klik **Tambah kendaraan**. Isi **No. polisi**, misalnya `DT 20 FKK`, dan **Driver default** (boleh kosong), lalu **Simpan**. No. polisi disimpan dalam huruf besar dan tidak boleh dobel.

Divisi dan kendaraan nonaktif tidak muncul di pilihan saat input nota. No. kendaraan tetap boleh diketik bebas; no. polisi yang belum terdaftar tidak otomatis masuk daftar Kendaraan. Untuk mengubah data, klik ikon pensil di barisnya. Nota lama tidak ikut berubah: kode divisi dan no. kendaraan disalin ke nota saat nota disimpan.

## 3. Input nota timbang dan grading

Buka tab **Nota TBS** → klik **Input nota**, lalu isi data dari tiket timbang dan lembar grading:

| Kolom | Isi | Contoh uji |
|---|---|---|
| Divisi | pilih dari daftar; kolom DISIVI di nota diisi otomatis dari kode divisi | FBM — FAJAR BALAI MANDIRI |
| Kebun | sesuai tiket | FAJAR BALAI MANDIRI |
| Tanggal | tanggal timbang (tidak boleh melewati hari ini) | 11/12/2026 |
| Jam timbang | jam masuk | 16:38 |
| No. kendaraan | pilih dari daftar kendaraan atau ketik no. polisi (boleh yang belum terdaftar) | DT 20 FKK |
| Nama driver | terisi dari driver default bila no. polisi ada di daftar; ubah jika berbeda di tiket | DRIVER FBM |
| No. SPB | nomor surat pengantar buah; wajib, disimpan huruf besar, dan satu nomor hanya boleh dipakai satu nota | SPB-0001 |
| Janjang tiket timbang | jumlah janjang di tiket | 125 |
| Total TBS (kg) | berat netto tiket timbang | 6000 |
| Harga TBS (Rp/kg) | harga hari itu | 3200 |
| Janjang per kategori | dari lembar grading; **isi 0 jika tidak ada** | lihat tabel di bawah |

**Semua kategori wajib diisi**, termasuk yang nilainya 0. Jika ada yang terlewat, nota tidak tersimpan dan muncul pesan seperti ini:

![Validasi janjang wajib diisi](img/tbs/04-validasi-janjang.png)

Setelah semua janjang diisi, tabel grading menghitung persen dan denda secara langsung. Baris di bawah tabel menampilkan potongan, netto, dan total:

![Input nota dengan pratinjau grading](img/tbs/05-input-nota-pratinjau.png)

Hal yang perlu diperhatikan:

- **RIPE dihitung otomatis**: min(target sampel, janjang tiket) dikurangi semua kategori lain kecuali LONG STALK.
- **LONG STALK** tidak ikut total sampel, tetapi tetap didenda 1%.
- Jika jumlah janjang grading melebihi janjang tiket, muncul pesan *"Jumlah janjang grading (…) melebihi jumlah pada tiket timbang (…)"*.
- Jika janjang tiket kurang dari target, nota tetap bisa disimpan dengan catatan *"Jumlah sampel aktual … janjang; target … janjang"*.

Periksa angka di layar dengan lembar grading PKS, lalu klik **Simpan** (atau Ctrl + Enter). Server menghitung ulang dengan rumus yang sama sebelum menyimpan.

## 4. Nota tersimpan dan cetak

![Nota tersimpan](img/tbs/06-nota-tersimpan.png)

Setelah disimpan, nota tampil dalam format **NOTA TIMBANG & FFB GRADING**. Klik **Cetak nota** untuk mencetak rangkap petani. Nota muncul di daftar dengan status **belum**:

![Daftar nota belum dibayar](img/tbs/07-daftar-nota-belum.png)

Selama belum dibayar, nota bisa diubah (ikon pensil) atau dihapus (ikon tempat sampah).

## 5. Pembayaran ke divisi

![Pembayaran - daftar belum dibayar](img/tbs/08-pembayaran-belum.png)

1. Buka tab **Pembayaran KAS**.
2. Pilih Status **Belum dibayar**, isi rentang tanggal nota, lalu klik **Tampilkan**.
3. Pilih **Akun kas TBS** (`KAS-TBS — Kas Pembelian TBS`) dan **Tanggal bayar**.
4. Klik **Bayar** pada nota yang dibayar. Periksa konfirmasi yang muncul, contohnya:
   *"Bayar tunai Rp 18.688.000 ke FAJAR BALAI MANDIRI (TBS-000061) tanggal 2026-12-11 dari Kas Pembelian TBS?"*
5. Klik **OK**. Nota pindah ke daftar **Sudah dibayar**:

![Pembayaran - sudah dibayar](img/tbs/09-pembayaran-lunas.png)

Nota yang sudah dibayar diberi keterangan *"Dibayar tunai …"*:

![Nota lunas](img/tbs/10-nota-lunas.png)

Pembayaran langsung tercatat sebagai **kas keluar** (sumber "Bayar TBS", referensi `TBS-<nomor>`) di akun kas yang dipilih. Tombol **Cetak daftar** mencetak daftar tagihan atau pembayaran untuk tanda tangan petani.

## 6. Cocokkan buku kas

![Buku kas](img/tbs/11-buku-kas.png)

Buka **Kas & Bank → Buku Kas / Bank**, pilih akun `KAS-TBS`, isi tanggal bayar, lalu klik **Tampilkan**. Setiap pembayaran nota muncul sebagai satu baris kas keluar dengan nominal sama dengan total nota. Pastikan saldo akhir sama dengan uang fisik di kas TBS.

## 7. Koreksi: batal bayar dan hapus nota

Nota yang **sudah dibayar dikunci**, sehingga tidak bisa diubah atau dihapus. Jika ada salah input:

1. Buka **Pembayaran KAS** → Status **Sudah dibayar** → klik ikon panah balik (**Batal bayar**) pada nota.
   Konfirmasi: *"Batalkan pembayaran … ? Buku kas mendapat mutasi koreksi (kas masuk)."* Nota kembali ke daftar belum dibayar:

   ![Setelah batal bayar](img/tbs/12-batal-bayar.png)

2. Perbaiki nota (ikon pensil) lalu bayar ulang, **atau** hapus nota (ikon tempat sampah, konfirmasi *"Hapus nota … ?"*):

   ![Nota dihapus](img/tbs/13-nota-dihapus.png)

Batal bayar **tidak menghapus** catatan kas lama. Sistem menambah mutasi koreksi (kas masuk) dengan nominal yang sama, jadi jejak audit tetap lengkap. Pembayaran ulang mendapat referensi baru (`TBS-<nomor>-2`, `-3`, dan seterusnya).

Batal bayar hanya bisa dilakukan jika periode tanggal bayarnya masih terbuka.

## 8. Laporan harian dan bulanan

Buka TBS Swadaya → tab **Laporan**. Pilih **Jenis**, lalu tanggal atau bulannya, dan klik **Tampilkan**.

- **Harian**: rincian per nota pada tanggal itu, berisi nomor, divisi, kendaraan, SPB, TBS, potongan, netto, harga, total dan status bayar, ditutup baris total.
- **Bulanan**: satu baris per tanggal dalam bulan itu, berisi jumlah nota, TBS, potongan, netto, total, dan yang sudah dibayar, ditutup total bulan.

Laporan menyaring menurut **tanggal nota** dan memuat nota yang belum dibayar. **Cetak** mencetak tabel dengan judul laporan. **Ekspor Excel** mengunduh file `.xlsx` dengan isi yang sama.

## Checklist harian

- [ ] Aturan grading sesuai aturan POM terbaru (cek bila ada surat perubahan).
- [ ] Setiap tiket timbang sudah diinput, dan janjang grading semua kategori terisi (0 bila tidak ada).
- [ ] Angka potongan dan netto di nota sama dengan lembar grading PKS.
- [ ] Nota dicetak dan diserahkan ke petani.
- [ ] Uang modal yang masuk ke kas TBS sudah dicatat lewat Catat Mutasi (kas masuk `KAS-TBS`).
- [ ] Pembayaran dilakukan dari akun **KAS-TBS** dengan tanggal bayar yang benar.
- [ ] Buku kas KAS-TBS dicocokkan dengan uang fisik di akhir hari.

## Hasil uji 11/12/2026: web app vs Excel PKS

Data: unit DT 20 FKK, TBS 6.000 kg, sampel 125 janjang, harga Rp 3.200/kg.

| Kategori | Janjang | Grading (%) | Denda Excel (kg) | Denda web app (kg) |
|---|---|---|---|---|
| UN RIPE | 1 | 0,8 | 20 | 20 |
| UNDER RIPE | 5 | 4,0 | 30 | 30 |
| RIPE | 103 | 82,4 | – | – |
| OVER RIPE | 7 | 5,6 | 10 | 10 |
| EMPTY BUNCH | 1 | 0,8 | 50 | 50 |
| ROTTEN | 1 | 0,8 | 20 | 20 |
| ABNORMAL | 7 | 5,6 | 20 | 20 |
| LONG STALK | 17 | 13,6 | 10 | 10 |
| **Total denda** | | | **160 (2,67%)** | **160 (2,6667%)** |
| **Netto (kg)** | | | **5.840** | **5.840** |
| **Total rupiah** | | | – | **Rp 18.688.000** |

| Langkah yang diuji | Hasil |
|---|---|
| Pratinjau grading di form = Excel | Sesuai |
| Validasi kategori kosong ("Janjang UN RIPE wajib diisi.") | Muncul, nota tidak tersimpan |
| Nota tersimpan di database (potongan 160, netto 5.840, total 18.688.000) | Sesuai |
| Bayar dari KAS-TBS → kas keluar Rp 18.688.000 ref TBS-61 | Sesuai |
| Batal bayar → mutasi koreksi kas masuk Rp 18.688.000; saldo bersih ref TBS-61 = 0 | Sesuai |
| Hapus nota uji | Nota terhapus |

Selain uji di layar, rumus web app juga dibandingkan dengan rumus sel Excel untuk 20.000 kombinasi data acak, dan hasilnya tidak ada selisih (uji otomatis `web/src/lib/tbs.test.ts`).

## Hasil uji produksi 11/12/2026

Server: **admin.kopkarksk.com** / api.kopkarksk.com, versi `main` 48e4844 (target sampel di tab Aturan grading). Data uji sama dengan tabel di atas, petani KKL-01.

| Langkah yang diuji | Hasil |
|---|---|
| Aturan grading produksi | Sudah nilai KSK (0/50, 3/50, 0/0, 5/25, 0/100, 0/50, 5/50, 0/1), pembulatan 10, target sampel 125 |
| Form Input nota | Tidak ada isian target; tampil keterangan "target 125 janjang" |
| Pratinjau grading per kategori | 20 / 30 / – / 10 / 50 / 20 / 20 / 10 kg, sama dengan Excel |
| Nota tersimpan dan cetakan | Potongan 160 kg (2,67%), netto 5.840 kg, total Rp 18.688.000 |
| Hapus nota uji | Nota terhapus; database produksi kembali 0 nota, 0 grading, 0 mutasi kas |
| Reset nomor nota | Nomor nota berikutnya **TBS-000001** |

**Pembayaran KAS tidak diuji di produksi**, supaya buku kas produksi tetap bersih dan nomor TBS-000001 tidak terpakai oleh nota uji. Alur pembayaran diuji di server lokal dengan kode yang sama (48e4844):

| Langkah | Hasil | Saldo KAS-TBS (lokal) |
|---|---|---|
| Sebelum uji | – | −Rp 7.015.000 |
| Bayar TBS-000062 dari KAS-TBS | Kas keluar Rp 18.688.000, ref `TBS-62` | −Rp 25.703.000 |
| Batal bayar | Koreksi kas masuk Rp 18.688.000, ref `TBS-62` | −Rp 7.015.000 (kembali) |
| Hapus nota uji | Nota terhapus | tetap |

Pembayaran pertama di produksi sebaiknya diawasi: setelah membayar, cocokkan barisnya di **Kas & Bank → Buku Kas / Bank** akun `KAS-TBS` (bagian 6).
