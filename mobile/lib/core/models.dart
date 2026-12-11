int _i(dynamic v) => (v as num?)?.toInt() ?? 0;
String _s(dynamic v) => (v as String?) ?? '';

/// Angka dari JSON; API mengirim kolom Decimal tertentu sebagai string (mis. stok, isi satuan).
double? _dn(dynamic v) => v is num
    ? v.toDouble()
    : v is String
    ? double.tryParse(v)
    : null;

class Profil {
  Profil({
    this.id = 0,
    required this.role,
    required this.nama,
    this.nik,
    this.gantiPassword = false,
    this.defaultNik = '',
  });
  final int id;
  final String role; // KASIR | ANGGOTA | ADMIN
  final String nama;
  final String? nik;
  final bool gantiPassword;
  final String defaultNik;

  factory Profil.fromLogin(Map<String, dynamic> j) => Profil(
    id: _i(j['id']),
    role: _s(j['role']),
    nama: _s(j['nama']),
    nik: j['nik'] as String?,
    gantiPassword: j['ganti_password'] == true,
  );

  Profil withMe(Map<String, dynamic> j) => Profil(
    id: _i(j['id']),
    role: role,
    nama: nama,
    nik: nik,
    gantiPassword: gantiPassword,
    defaultNik: _s(j['default_nik']),
  );
}

class Barang {
  Barang.fromJson(Map<String, dynamic> j)
    : id = _i(j['id']),
      kode = _s(j['kode']),
      barcode = _s(j['barcode']),
      nama = _s(j['nama']),
      satuan = _s(j['satuan']),
      harga = _i(j['harga']),
      stok = (j['stok'] as num?)?.toInt(),
      kategoriId = _s(j['kategori_id']),
      kategori = _s(j['kategori']),
      fotoVersi = (j['foto'] as num?)?.toInt(),
      satuanLain = [
        for (final s in (j['satuan_lain'] as List? ?? const []))
          SatuanJual.fromJson(s as Map<String, dynamic>),
      ],
      satuanPilih = j['satuan_pilih'] as String?;
  final int id;
  final String kode, barcode, nama, satuan, kategoriId, kategori;

  /// Satuan jual tambahan (box/dus); kosong = hanya satuan dasar.
  final List<SatuanJual> satuanLain;

  /// Hasil scan barcode satuan tambahan: nama satuan yang cocok (null = satuan dasar).
  final String? satuanPilih;
  final int harga;
  final int? stok;

  /// Versi foto unggahan admin (epoch detik); null = tidak ada, pakai ikon/foto bawaan.
  final int? fotoVersi;

  bool get dijualPerLiter {
    final s = satuan.trim().toLowerCase();
    return s == 'l' || s == 'ltr' || s == 'liter' || s == 'litre';
  }
}

typedef IsianSatuanJual = ({String satuan, num isi, num harga, String barcode});

/// Satuan jual tambahan: [isi] = jumlah satuan dasar per satuan ini.
class SatuanJual {
  SatuanJual.fromJson(Map<String, dynamic> j)
    : satuan = _s(j['satuan']),
      isi = _dn(j['isi']) ?? 1,
      harga = _i(j['harga']),
      barcode = _s(j['barcode']);
  final String satuan, barcode;
  final double isi;
  final int harga;
}

class Kategori {
  Kategori.fromJson(Map<String, dynamic> j)
    : id = _s(j['id']),
      nama = _s(j['nama']);
  final String id, nama;
}

class Satuan {
  Satuan.fromJson(Map<String, dynamic> j)
    : id = _s(j['id']),
      nama = _s(j['nama']);
  final String id, nama;
}

class Pelanggan {
  Pelanggan.fromJson(Map<String, dynamic> j)
    : nik = _s(j['nik']),
      nama = _s(j['nama']),
      unit = _s(j['unit_nama']),
      status = _s(j['status']),
      limit = _i(j['limit']),
      idPos = null,
      tunai = j['tunai'] == true;
  Pelanggan.nonanggota(Map<String, dynamic> j)
    : nik = '',
      nama = _s(j['nama']),
      unit = _s(j['unit_kerja']),
      status = '',
      limit = _i(j['limit_kredit']),
      idPos = _i(j['id']),
      tunai = false;
  final int? idPos;
  final String nik, nama, unit, status;
  final int limit;
  final bool tunai;
}

class BarisFaktur {
  BarisFaktur.fromJson(Map<String, dynamic> j)
    : nama = _s(j['nama']),
      satuan = _s(j['satuan']),
      qty = (j['qty'] as num?)?.toDouble() ?? 0,
      harga = _i(j['harga']),
      potongan = _i(j['potongan']),
      total = _i(j['total']);
  final String nama, satuan;
  final double qty;
  final int harga, potongan, total;
}

class Jadwal {
  Jadwal.fromJson(Map<String, dynamic> j)
    : ke = _i(j['ke']),
      jatuhTempo = _s(j['jatuh_tempo']),
      angsuran = _i(j['angsuran']),
      saldoAkhir = _i(j['saldo_akhir']);
  final int ke, angsuran, saldoAkhir;
  final String jatuhTempo;
}

class Faktur {
  Faktur.fromJson(Map<String, dynamic> j)
    : no = _s(j['no_transaksi']),
      tanggal = _s(j['tanggal']),
      jam = _s(j['jam']),
      kasir = _s(j['kasir']),
      namaKasir = _s(j['nama_kasir']),
      nik = _s(j['nik']),
      namaPelanggan = _s(j['nama_pelanggan']),
      jenisBayar = _s(j['jenis_bayar']),
      tenor = _i(j['tenor']),
      bruto = _i(j['bruto']),
      potongan = _i(j['potongan']),
      total = _i(j['total']),
      duplikat = j['duplikat'] == true,
      uangBayar = (j['uang_bayar'] as num?)?.toInt(),
      kembalian = (j['kembalian'] as num?)?.toInt(),
      baris = [
        for (final b in (j['baris'] as List? ?? []))
          BarisFaktur.fromJson(b as Map<String, dynamic>),
      ],
      jadwal = [
        for (final b in (j['jadwal'] as List? ?? []))
          Jadwal.fromJson(b as Map<String, dynamic>),
      ];
  final String no,
      tanggal,
      jam,
      kasir,
      namaKasir,
      nik,
      namaPelanggan,
      jenisBayar;
  String get identitasKasir {
    if (namaKasir.trim().isNotEmpty) return namaKasir.trim();
    if (kasir.trim().isNotEmpty) return kasir.trim();
    return 'Tidak tersedia';
  }

  final int tenor, bruto, potongan, total;
  final int? uangBayar, kembalian;
  final bool duplikat;
  final List<BarisFaktur> baris;
  final List<Jadwal> jadwal;
}

class Ringkasan {
  Ringkasan.fromJson(Map<String, dynamic> j)
    : nama = _s(j['nama']),
      periode = _i(j['periode']),
      dari = _s(j['dari']),
      sampai = _s(j['sampai']),
      limit = _i(j['limit']),
      belanja = _i(j['belanja_periode']),
      sisa = (j['sisa_limit'] as num?)?.toInt();
  final String nama, dari, sampai; // dari/sampai: YYYY-MM-DD
  final int periode, limit, belanja;
  final int? sisa; // null = tidak dibatasi
}

class TransaksiRingkas {
  TransaksiRingkas.fromJson(Map<String, dynamic> j)
    : no = _s(j['no_transaksi']),
      tanggal = _s(j['tanggal']),
      jam = _s(j['jam']),
      jenisBayar = _s(j['jenis_bayar']),
      tenor = _i(j['tenor']),
      total = _i(j['total']);
  final String no, tanggal, jam, jenisBayar;
  final int tenor, total;
}

class DashboardAnggota {
  DashboardAnggota.fromJson(Map<String, dynamic> j)
    : belanjaDemo = j['belanja_demo'] == true,
      periodeTerbuka = j['periode_terbuka'] == true,
      pesan = j['pesan'] as String?,
      ringkasan = j['ringkasan'] == null
          ? null
          : Ringkasan.fromJson(j['ringkasan'] as Map<String, dynamic>),
      terakhir = [
        for (final t in j['terakhir'] as List)
          TransaksiRingkas.fromJson(t as Map<String, dynamic>),
      ];
  final bool periodeTerbuka;
  final bool
  belanjaDemo; // true = belanja mandiri hanya simulasi (tidak disimpan)
  final String? pesan;
  final Ringkasan? ringkasan; // null = tanggal di luar semua periode
  final List<TransaksiRingkas> terakhir;
}

class TransaksiTerakhir {
  TransaksiTerakhir.fromJson(Map<String, dynamic> j)
    : no = _s(j['no_transaksi']),
      jam = _s(j['jam']),
      pelanggan = _s(j['nama_pelanggan']),
      jenisBayar = _s(j['jenis_bayar']),
      total = _i(j['total']);
  final String no, jam, pelanggan, jenisBayar;
  final int total;
}

/// Ringkasan hari ini milik kasir yang login (server membatasi ke username token).
class DashboardKasir {
  DashboardKasir.fromJson(Map<String, dynamic> j)
    : tanggal = _s(j['tanggal']),
      periodeTerbuka = j['periode_terbuka'] == true,
      periodePesan = j['periode_pesan'] as String?,
      periodeKode = j['periode_kode'] as String?,
      periode = (j['periode'] as num?)?.toInt(),
      periodeDari = j['periode_dari'] as String?,
      periodeSampai = j['periode_sampai'] as String?,
      jumlah = _i((j['ringkasan'] as Map)['jumlah']),
      total = _i((j['ringkasan'] as Map)['total']),
      tunai = _i((j['ringkasan'] as Map)['tunai']),
      kredit = _i((j['ringkasan'] as Map)['kredit']),
      terakhir = [
        for (final t in (j['terakhir'] as List? ?? []))
          TransaksiTerakhir.fromJson(t as Map<String, dynamic>),
      ];
  final String tanggal;
  final bool periodeTerbuka;
  final String? periodePesan;

  /// PERIODE_TUTUP | PERIODE_TIDAK_ADA | PERIODE_TIDAK_VALID; null = terbuka.
  final String? periodeKode;

  /// Periode hari ini dan rentang bulanannya (YYYY-MM-DD); null bila tanggal di luar semua periode.
  final int? periode;
  final String? periodeDari, periodeSampai;
  final int jumlah, total, tunai, kredit;
  final List<TransaksiTerakhir> terakhir;
}

class PerKasir {
  PerKasir.fromJson(Map<String, dynamic> j)
    : kasir = _s(j['kasir']),
      nama = _s(j['nama']),
      jumlah = _i(j['jumlah']),
      total = _i(j['total']);
  final String kasir, nama;
  final int jumlah, total;
}

class Terlaris {
  Terlaris.fromJson(Map<String, dynamic> j)
    : kode = _s(j['kode']),
      nama = _s(j['nama']),
      qty = (j['qty'] as num?)?.toDouble() ?? 0,
      total = _i(j['total']);
  final String kode, nama;
  final double qty;
  final int total;
}

/// Ringkasan hari ini semua kasir + user mobile untuk dashboard admin.
class DashboardAdmin {
  DashboardAdmin.fromJson(Map<String, dynamic> j)
    : tanggal = _s(j['tanggal']),
      periodeTerbuka = j['periode_terbuka'] == true,
      periodePesan = j['periode_pesan'] as String?,
      periodeKode = j['periode_kode'] as String?,
      periode = (j['periode'] as num?)?.toInt(),
      periodeDari = j['periode_dari'] as String?,
      periodeSampai = j['periode_sampai'] as String?,
      jumlah = _i((j['ringkasan'] as Map)['jumlah']),
      total = _i((j['ringkasan'] as Map)['total']),
      tunai = _i((j['ringkasan'] as Map)['tunai']),
      kredit = _i((j['ringkasan'] as Map)['kredit']),
      perKasir = [
        for (final k in (j['per_kasir'] as List? ?? []))
          PerKasir.fromJson(k as Map<String, dynamic>),
      ],
      terlaris = [
        for (final t in (j['terlaris'] as List? ?? []))
          Terlaris.fromJson(t as Map<String, dynamic>),
      ],
      userAdmin = _i((j['user'] as Map)['admin']),
      userKasir = _i((j['user'] as Map)['kasir']),
      userAnggota = _i((j['user'] as Map)['anggota']),
      userNonaktif = _i((j['user'] as Map)['nonaktif']),
      userTerkunci = _i((j['user'] as Map)['terkunci']),
      // Server lama belum mengirim bagian ini: tampil tanpa pembanding/tren/peringatan.
      kemarin = j['kemarin'] == null
          ? null
          : HariJual.fromJson(j['kemarin'] as Map<String, dynamic>),
      tren = [
        for (final h in (j['tren'] as List? ?? []))
          HariJual.fromJson(h as Map<String, dynamic>),
      ],
      hargaRendah = _i((j['perhatian'] as Map?)?['harga_rendah']),
      tanpaHpp = _i((j['perhatian'] as Map?)?['tanpa_hpp']);
  final String tanggal;
  final bool periodeTerbuka;
  final String? periodePesan, periodeKode;
  final int? periode;
  final String? periodeDari, periodeSampai;
  final int jumlah, total, tunai, kredit;
  final List<PerKasir> perKasir;
  final List<Terlaris> terlaris;
  final int userAdmin, userKasir, userAnggota, userNonaktif, userTerkunci;

  /// Penjualan kemarin (pembanding KPI); null bila server belum mengirim.
  final HariJual? kemarin;

  /// 7 hari terakhir termasuk hari ini (lama -> baru); kosong bila server belum mengirim.
  final List<HariJual> tren;

  /// Jumlah produk aktif dengan harga jual <= harga beli.
  final int hargaRendah;

  /// Jumlah produk aktif yang belum punya harga beli (HPP belum diisi).
  final int tanpaHpp;
}

/// Penjualan satu hari (semua kasir).
class HariJual {
  HariJual.fromJson(Map<String, dynamic> j)
    : tanggal = _s(j['tanggal']),
      jumlah = _i(j['jumlah']),
      total = _i(j['total']);
  final String tanggal;
  final int jumlah, total;
}

class ProdukAdmin {
  ProdukAdmin.fromJson(Map<String, dynamic> j)
    : id = _i(j['id']),
      kode = _s(j['kode']),
      barcode = _s(j['barcode']),
      nama = _s(j['nama']),
      satuan = _s(j['satuan']),
      harga = _i(j['harga']),
      beli = _i(j['beli']),
      kategoriId = _s(j['kategori_id']),
      kategori = _s(j['kategori']),
      aktif = j['aktif'] == true,
      fotoVersi = (j['foto_versi'] as num?)?.toInt();
  final int? fotoVersi;
  final int id, harga, beli;
  final String kode, barcode, nama, satuan, kategoriId, kategori;
  final bool aktif;
}

/// Produk dengan stok sistem <= 0 (monitoring stok habis).
class StokItem {
  StokItem.fromJson(Map<String, dynamic> j)
    : id = _i(j['id']),
      kode = _s(j['kode']),
      nama = _s(j['nama']),
      satuan = _s(j['satuan']),
      kategori = _s(j['kategori']),
      barcode = _s(j['barcode']),
      stok = _dn(j['stok']) ?? 0,
      satuanTambahan = [
        for (final s in (j['satuan_tambahan'] as List? ?? const []))
          SatuanJual.fromJson(s as Map<String, dynamic>),
      ];
  final int id;
  final String kode, nama, satuan, kategori, barcode;
  final double stok;

  /// Satuan tambahan Katalog (hanya terisi bila diminta `multi_satuan=1`); [SatuanJual.harga] tidak dipakai di sini.
  final List<SatuanJual> satuanTambahan;
}

double _d(dynamic v) => _dn(v) ?? 0;

/// Ringkasan dokumen stock opname (riwayat SO).
class SoRingkas {
  SoRingkas.fromJson(Map<String, dynamic> j)
    : nomor = _s(j['nomor_so']),
      tanggal = _s(j['tanggal']),
      jumlahItem = _i(j['jumlah_item']),
      nilaiSelisih = _d(j['nilai_selisih']);
  final String nomor, tanggal;
  final int jumlahItem;
  final double nilaiSelisih;
}

class SoBaris {
  SoBaris.fromJson(Map<String, dynamic> j)
    : produkId = (j['produk_id'] as num?)?.toInt(),
      kode = _s(j['kode']),
      nama = _s(j['nama']),
      sistem = _d(j['jumlah_sistem']),
      fisik = _d(j['qty_fisik']),
      selisih = _d(j['selisih']);
  final int? produkId;
  final String kode, nama;
  final double sistem, fisik, selisih;
}

class SoDokumen {
  SoDokumen.fromJson(Map<String, dynamic> j)
    : nomor = _s(j['nomor_so']),
      tanggal = _s(j['tanggal']),
      versi = _s(j['versi']),
      items = [
        for (final b in (j['items'] as List? ?? []))
          SoBaris.fromJson(b as Map<String, dynamic>),
      ];
  final String nomor, tanggal;

  /// Sidik isi dokumen; dikirim balik saat ubah/hapus (server menolak bila sudah berubah).
  final String versi;
  final List<SoBaris> items;
}

/// Ringkasan dokumen barang rusak (riwayat).
class RusakRingkas {
  RusakRingkas.fromJson(Map<String, dynamic> j)
    : nomor = _s(j['nomor_so']),
      tanggal = _s(j['tanggal']),
      jumlahItem = _i(j['jumlah_item']),
      nilai = _d(j['nilai']);
  final String nomor, tanggal;
  final int jumlahItem;
  final double nilai;
}

class RusakBaris {
  RusakBaris.fromJson(Map<String, dynamic> j)
    : produkId = (j['produk_id'] as num?)?.toInt(),
      kode = _s(j['kode']),
      nama = _s(j['nama']),
      qty = _d(j['qty']),
      hpp = _d(j['hpp']),
      keterangan = _s(j['keterangan']);
  final int? produkId;
  final String kode, nama, keterangan;
  final double qty, hpp;
}

class RusakDokumen {
  RusakDokumen.fromJson(Map<String, dynamic> j)
    : nomor = _s(j['nomor_so']),
      tanggal = _s(j['tanggal']),
      versi = _s(j['versi']),
      total = _d(j['total']),
      items = [
        for (final b in (j['items'] as List? ?? []))
          RusakBaris.fromJson(b as Map<String, dynamic>),
      ];
  final String nomor, tanggal, versi;
  final double total;
  final List<RusakBaris> items;
}

class UserInfo {
  UserInfo.withAccess(UserInfo user, {bool? aktif, bool? terkunci})
    : id = user.id,
      username = user.username,
      nama = user.nama,
      role = user.role,
      nik = user.nik,
      aktif = aktif ?? user.aktif,
      terkunci = terkunci ?? user.terkunci,
      fotoVersi = user.fotoVersi,
      kategori = user.kategori;

  UserInfo.fromJson(Map<String, dynamic> j)
    : id = _i(j['id']),
      username = _s(j['username']),
      nama = _s(j['nama']),
      role = _s(j['role']),
      nik = j['nik'] as String?,
      aktif = j['aktif'] == true,
      terkunci = j['terkunci'] == true,
      fotoVersi = (j['foto_versi'] as num?)?.toInt(),
      kategori = [for (final k in (j['kategori'] as List? ?? [])) k as String];
  final int id;
  final String username, nama, role;
  final String? nik;
  final bool aktif, terkunci;
  final int? fotoVersi; // null = tanpa foto profil
  final List<String> kategori;
}

/// Periode yang sudah diatur (rentang bulanan, YYYY-MM-DD) untuk pemilih periode admin.
class PeriodeInfo {
  PeriodeInfo.fromJson(Map<String, dynamic> j)
    : periode = _i(j['periode']),
      dari = _s(j['dari']),
      sampai = _s(j['sampai']);
  final int periode;
  final String dari, sampai;
}

class RekapItem {
  RekapItem.fromJson(Map<String, dynamic> j)
    : nik = _s(j['nik']),
      nama = _s(j['nama']),
      unit = _s(j['unit']),
      jumlah = _i(j['jumlah']),
      total = _i(j['total']),
      tunai = _i(j['tunai']),
      kredit = _i(j['kredit']),
      limit = _i(j['limit']),
      sisaLimit = (j['sisa_limit'] as num?)?.toInt();
  final String nik, nama, unit;
  final int jumlah, total, tunai, kredit, limit;
  final int? sisaLimit; // null = limit tidak dibatasi
}

/// Rekap belanja per anggota pada satu periode (admin).
class RekapAnggota {
  RekapAnggota.fromJson(Map<String, dynamic> j)
    : periode = _i(j['periode']),
      dari = _s(j['dari']),
      sampai = _s(j['sampai']),
      jumlahAnggota = _i(j['jumlah_anggota']),
      jumlahTransaksi = _i(j['jumlah_transaksi']),
      total = _i(j['total']),
      tunai = _i(j['tunai']),
      kredit = _i(j['kredit']),
      items = [
        for (final x in (j['items'] as List? ?? []))
          RekapItem.fromJson(x as Map<String, dynamic>),
      ];
  final int periode, jumlahAnggota, jumlahTransaksi, total, tunai, kredit;
  final String dari, sampai;
  final List<RekapItem> items;
}

/// Jumlah transaksi dan nilai rupiahnya.
class BagianJual {
  BagianJual.fromJson(Map<String, dynamic>? j)
    : jumlah = _i(j?['jumlah']),
      total = _i(j?['total']);
  final int jumlah, total;
}

/// Penjualan dipecah menurut jenis bayar; `lain` = selain TUNAI/KREDIT.
class PecahanJual {
  PecahanJual.fromJson(Map<String, dynamic> j)
    : tunai = BagianJual.fromJson(j['tunai'] as Map<String, dynamic>?),
      kredit = BagianJual.fromJson(j['kredit'] as Map<String, dynamic>?),
      lain = BagianJual.fromJson(j['lain'] as Map<String, dynamic>?),
      total = BagianJual.fromJson(j['total'] as Map<String, dynamic>?);
  final BagianJual tunai, kredit, lain, total;
}

class RincianKasir {
  RincianKasir.fromJson(Map<String, dynamic> j)
    : kasir = _s(j['kasir']),
      nama = _s(j['nama']),
      pecahan = PecahanJual.fromJson(j);
  final String kasir, nama;
  final PecahanJual pecahan;
}

class RincianHari {
  RincianHari.fromJson(Map<String, dynamic> j)
    : tanggal = _s(j['tanggal']),
      tunai = _i(j['tunai']),
      kredit = _i(j['kredit']),
      lain = _i(j['lain']),
      jumlah = _i(j['jumlah']);
  final String tanggal;
  final int tunai, kredit, lain, jumlah;
}

/// Rincian penjualan semua kasir pada satu rentang tanggal (tunai vs kredit, per kasir, per hari).
class RincianPenjualan {
  RincianPenjualan.fromJson(Map<String, dynamic> j)
    : dari = _s(j['dari']),
      sampai = _s(j['sampai']),
      hari = _i(j['hari']),
      ringkasan = PecahanJual.fromJson(j['ringkasan'] as Map<String, dynamic>),
      perKasir = [
        for (final k in (j['per_kasir'] as List? ?? []))
          RincianKasir.fromJson(k as Map<String, dynamic>),
      ],
      harian = [
        for (final h in (j['harian'] as List? ?? []))
          RincianHari.fromJson(h as Map<String, dynamic>),
      ];
  final String dari, sampai;
  final int hari;
  final PecahanJual ringkasan;
  final List<RincianKasir> perKasir;
  final List<RincianHari> harian;
}

// ---- pinjaman anggota ----

int _bulat(Object? v) => (v as num? ?? 0).round();

class AturanPinjaman {
  final double bunga;
  final int maksTenor, maksPinjaman; // maksPinjaman 0 = tanpa batas
  AturanPinjaman({
    required this.bunga,
    required this.maksTenor,
    required this.maksPinjaman,
  });
  factory AturanPinjaman.fromJson(Map<String, dynamic> j) => AturanPinjaman(
    bunga: (j['bunga'] as num).toDouble(),
    maksTenor: j['maks_tenor'] as int,
    maksPinjaman: j['maks_pinjaman'] as int,
  );
}

class PengajuanPinjaman {
  final int id, jumlah, tenor, angsuran;
  final int? antrian, verifUser, setujuUser;
  final String status, keperluan, tglAju;
  final String? noTransaksi, alasan, nik, nama;
  PengajuanPinjaman({
    required this.id,
    required this.jumlah,
    required this.tenor,
    required this.angsuran,
    this.antrian,
    required this.status,
    required this.keperluan,
    required this.tglAju,
    this.noTransaksi,
    this.alasan,
    this.nik,
    this.nama,
    this.verifUser,
    this.setujuUser,
  });
  factory PengajuanPinjaman.fromJson(Map<String, dynamic> j) =>
      PengajuanPinjaman(
        id: j['id'] as int,
        jumlah: j['jumlah'] as int,
        tenor: j['tenor'] as int,
        angsuran: _bulat(j['angsuran']),
        antrian: j['antrian'] as int?,
        status: j['status'] as String,
        keperluan: j['keperluan'] as String,
        tglAju: (j['tgl_aju'] as String? ?? '').split('T').first,
        noTransaksi: j['no_transaksi'] as String?,
        alasan: j['alasan'] as String?,
        nik: j['nik'] as String?,
        nama: j['nama'] as String?,
        verifUser: j['verif_user'] as int?,
        setujuUser: j['setuju_user'] as int?,
      );
  bool get berjalan =>
      const ['DIAJUKAN', 'DIVERIFIKASI', 'DISETUJUI'].contains(status);
}

class PinjamanAktif {
  final String noTransaksi, tanggal;
  final int pinjaman, tenor, angsuran, angsuranLewat;
  PinjamanAktif({
    required this.noTransaksi,
    required this.tanggal,
    required this.pinjaman,
    required this.tenor,
    required this.angsuran,
    required this.angsuranLewat,
  });
  factory PinjamanAktif.fromJson(Map<String, dynamic> j) => PinjamanAktif(
    noTransaksi: j['no_transaksi'] as String,
    tanggal: j['tanggal'] as String,
    pinjaman: j['pinjaman'] as int,
    tenor: j['tenor'] as int,
    angsuran: _bulat(j['angsuran']),
    angsuranLewat: j['angsuran_lewat'] as int,
  );
}

class PinjamanSaya {
  final AturanPinjaman aturan;
  final List<PengajuanPinjaman> pengajuan;
  final List<PinjamanAktif> aktif;
  PinjamanSaya({
    required this.aturan,
    required this.pengajuan,
    required this.aktif,
  });
  factory PinjamanSaya.fromJson(Map<String, dynamic> j) => PinjamanSaya(
    aturan: AturanPinjaman.fromJson(j['aturan'] as Map<String, dynamic>),
    pengajuan: [
      for (final p in j['pengajuan'] as List)
        PengajuanPinjaman.fromJson(p as Map<String, dynamic>),
    ],
    aktif: [
      for (final p in j['pinjaman_aktif'] as List)
        PinjamanAktif.fromJson(p as Map<String, dynamic>),
    ],
  );
}

class BarisAngsuran {
  final int ke, angsuran, sisa;
  final String jatuhTempo;
  BarisAngsuran({
    required this.ke,
    required this.angsuran,
    required this.sisa,
    required this.jatuhTempo,
  });
  factory BarisAngsuran.fromJson(Map<String, dynamic> j) => BarisAngsuran(
    ke: j['ke'] as int,
    angsuran: _bulat(j['angsuran']),
    sisa: _bulat(j['saldo_akhir']),
    jatuhTempo: j['jatuh_tempo'] as String,
  );
}

/// Antrian dana pencairan periode berjalan (pengurus).
class AntrianPinjaman {
  final int periode, terpakai;
  final int? plafon, sisa;
  final List<PengajuanPinjaman> items;
  AntrianPinjaman({
    required this.periode,
    required this.terpakai,
    this.plafon,
    this.sisa,
    required this.items,
  });
  factory AntrianPinjaman.fromJson(Map<String, dynamic> j) => AntrianPinjaman(
    periode: j['periode'] as int,
    terpakai: j['terpakai'] as int,
    plafon: j['plafon'] as int?,
    sisa: j['sisa'] as int?,
    items: [
      for (final p in j['items'] as List)
        PengajuanPinjaman.fromJson(p as Map<String, dynamic>),
    ],
  );
}

class BarisLaporanPinjaman {
  final String noTransaksi, tanggal;
  final String? nik, nama, unitKerja, jatuhTempoAkhir;
  final int pinjaman, tenor, angsuran, angsuranLewat, sisaPokok;
  BarisLaporanPinjaman({
    required this.noTransaksi,
    required this.tanggal,
    this.nik,
    this.nama,
    this.unitKerja,
    this.jatuhTempoAkhir,
    required this.pinjaman,
    required this.tenor,
    required this.angsuran,
    required this.angsuranLewat,
    required this.sisaPokok,
  });
  factory BarisLaporanPinjaman.fromJson(Map<String, dynamic> j) =>
      BarisLaporanPinjaman(
        noTransaksi: j['no_transaksi'] as String,
        tanggal: j['tanggal'] as String,
        nik: j['nik'] as String?,
        nama: j['nama'] as String?,
        unitKerja: j['unit_kerja'] as String?,
        jatuhTempoAkhir: j['jatuh_tempo_akhir'] as String?,
        pinjaman: j['pinjaman'] as int,
        tenor: j['tenor'] as int,
        angsuran: _bulat(j['angsuran']),
        angsuranLewat: j['angsuran_lewat'] as int,
        sisaPokok: _bulat(j['sisa_pokok']),
      );
}

class LaporanPinjaman {
  final int jumlah, totalPinjaman, totalSisaPokok;
  final List<BarisLaporanPinjaman> items;
  LaporanPinjaman({
    required this.jumlah,
    required this.totalPinjaman,
    required this.totalSisaPokok,
    required this.items,
  });
  factory LaporanPinjaman.fromJson(Map<String, dynamic> j) => LaporanPinjaman(
    jumlah: j['jumlah'] as int,
    totalPinjaman: j['total_pinjaman'] as int,
    totalSisaPokok: _bulat(j['total_sisa_pokok']),
    items: [
      for (final b in j['items'] as List)
        BarisLaporanPinjaman.fromJson(b as Map<String, dynamic>),
    ],
  );
}

/// Aksi pengurus yang ditawarkan (port `aksiTersedia` web); server tetap memeriksa ulang.
List<String> aksiPinjaman(
  PengajuanPinjaman p,
  List<String> hak,
  int userId,
  bool kepalaAntrian,
) {
  final pegang = p.verifUser == userId || p.setujuUser == userId;
  bool ada(String t) => hak.contains(t);
  switch (p.status) {
    case 'DIAJUKAN':
      return ada('VERIFIKASI') ? ['verifikasi', 'tolak'] : [];
    case 'DIVERIFIKASI':
      return ada('SETUJU') ? [if (!pegang) 'setujui', 'tolak'] : [];
    case 'DISETUJUI':
      return [
        if (ada('CAIR') && !pegang && kepalaAntrian) 'cairkan',
        if (ada('SETUJU')) 'tolak',
      ];
    default:
      return [];
  }
}
