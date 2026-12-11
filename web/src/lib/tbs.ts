// Modul TBS Swadaya: tipe dan hitung grading (pratinjau; server menghitung ulang, rumus = rust-api/src/db/tbs.rs).
export interface Aturan {
  kategori: number; nama: string;
  /** thresholdPct 0–100 */ ambang: number;
  /** netFactorPct 0–1000 */ faktor: number;
  /** roundingKg 1–100000 */ pembulatan: number;
  /** tolerancePct 0–100, hanya label */ toleransi: number;
}
export interface Divisi { id: number; kode: string; nama: string; no_hp: string | null; aktif: boolean }
export interface Kendaraan { id: number; no_polisi: string; driver: string | null; aktif: boolean }
export interface BarisGrading {
  kategori: number; nama: string; janjang: number; persen: number; denda_kg: number;
  allowed?: number; excess?: number; lebih_toleransi?: boolean;
}
export interface Nota {
  id: number; nomor: string; divisi_id: number; divisi_kode: string; divisi_nama: string; kebun: string; disivi: string | null;
  tanggal: string; jam: string | null; driver: string | null; no_kendaraan: string | null; no_spb: string | null; sampel: number; janjang_tiket: number | null;
  tbs_kg: number; potongan_kg: number; netto_kg: number; harga: number; total: number; tgl_bayar: string | null;
  bayar_user: string | null; dibuat_user: string | null; grading?: BarisGrading[];
}
export interface HasilGrading {
  baris: BarisGrading[]; sampel_aktual: number; catatan: string; potongan_kg: number; potongan_persen: number;
  netto_kg: number; total: number; galat: string;
}

/** Kategori yang janjangnya = sisa sampel. */
export const RIPE = 3;
/** Sifat tambahan: tidak masuk total sampel dan tidak dibatasi. */
export const LONG_STALK = 8;

const seratus = (v: number) => BigInt(Math.round(v * 100));
/** Bagi bulat, 0,5 menjauhi nol (pembilang/penyebut ≥ 0). */
const bagiBulat = (a: bigint, b: bigint) => (2n * a + b) / (2n * b);

/** Rumus Excel KSK, bilangan bulat eksak; sama dengan rust-api/src/db/tbs.rs `hitung`. */
export function hitungGrading(aturan: Aturan[], target: number, janjangTiket: number, tbs: number, harga: number,
  janjang: Record<number, number>): HasilGrading {
  const jj = (k: number) => Math.max(0, Math.floor(janjang[k] || 0));
  const lain = aturan.filter(a => a.kategori !== RIPE && a.kategori !== LONG_STALK).reduce((s, a) => s + jj(a.kategori), 0);
  const tiket = Math.floor(janjangTiket || 0);
  const ripe = Math.max(0, Math.min(target, tiket) - lain);
  const sampel = lain + ripe;
  const kosong = { baris: [], sampel_aktual: sampel, catatan: '', potongan_kg: 0, potongan_persen: 0, netto_kg: 0, total: 0 };
  if (!(sampel > 0)) return { ...kosong, galat: 'Total sampel harus lebih dari nol.' };
  if (!Number.isInteger(target) || !(target > 0)) return { ...kosong, galat: 'Target sampel tidak valid.' };
  if (sampel > tiket) return { ...kosong, galat: `Jumlah janjang grading (${sampel}) melebihi jumlah pada tiket timbang (${tiket}).` };
  if (!Number.isInteger(tbs) || !(tbs > 0)) return { ...kosong, galat: 'Netto tiket tidak valid.' };
  if (!(harga > 0)) return { ...kosong, galat: 'Harga harus lebih dari nol.' };
  const t = BigInt(target), netto = BigInt(tbs);
  const baris = aturan.map(a => {
    const j = a.kategori === RIPE ? ripe : jj(a.kategori);
    const bulat = BigInt(Math.min(100000, Math.max(1, Math.floor(a.pembulatan || 1))));
    let pembilang = (BigInt(j) * 10000n - seratus(a.ambang) * t) * seratus(a.faktor) * netto;
    if (pembilang < 0n) pembilang = 0n;
    const tol = seratus(a.toleransi);
    const allowed = Number(t * tol / 10000n);
    return {
      kategori: a.kategori, nama: a.nama, janjang: j, persen: Number(bagiBulat(BigInt(j) * 1000n, t)) / 10,
      denda_kg: Number(bagiBulat(pembilang, t * 100000000n * bulat) * bulat),
      allowed, excess: Math.max(0, j - allowed), lebih_toleransi: BigInt(j) * 10000n > tol * t,
    };
  });
  const potongan_kg = baris.reduce((s, b) => s + b.denda_kg, 0);
  if (potongan_kg > tbs) return { ...kosong, galat: 'Total denda melebihi netto timbang.' };
  const netto_kg = tbs - potongan_kg;
  return {
    baris, sampel_aktual: sampel, catatan: sampel !== target ? `Jumlah sampel aktual ${sampel} janjang; target ${target} janjang.` : '',
    potongan_kg, potongan_persen: Number(bagiBulat(BigInt(potongan_kg) * 1000000n, netto)) / 10000,
    netto_kg, total: netto_kg * harga, galat: '',
  };
}

/** Format angka gaya nota (titik ribuan, koma desimal). */
export const angka = (n: number, desimal = 0) =>
  new Intl.NumberFormat('id-ID', { minimumFractionDigits: desimal, maximumFractionDigits: desimal }).format(n);

/** Satu baris rekap (per tanggal, atau total). `dibayar` = total rupiah nota yang sudah dibayar. */
export interface RekapTbs { tanggal: string; nota: number; tbs_kg: number; potongan_kg: number; netto_kg: number; total: number; dibayar: number }

export function jumlah(nota: Nota[], tanggal = ''): RekapTbs {
  const r: RekapTbs = { tanggal, nota: nota.length, tbs_kg: 0, potongan_kg: 0, netto_kg: 0, total: 0, dibayar: 0 };
  for (const n of nota) {
    r.tbs_kg += n.tbs_kg; r.potongan_kg += n.potongan_kg; r.netto_kg += n.netto_kg; r.total += n.total;
    if (n.tgl_bayar) r.dibayar += n.total;
  }
  return r;
}

/** Rekap per tanggal nota, urut tanggal (laporan bulanan). */
export function rekapHarian(nota: Nota[]): RekapTbs[] {
  const per = new Map<string, Nota[]>();
  for (const n of nota) per.set(n.tanggal, [...(per.get(n.tanggal) ?? []), n]);
  return [...per.keys()].sort().map(t => jumlah(per.get(t)!, t));
}

/** Unduh laporan TBS sebagai .xlsx: harian = rincian per nota, bulanan = rekap per tanggal. */
export async function exportLaporanTbs(jenis: 'harian' | 'bulanan', periode: string, judul: string, nota: Nota[]) {
  const [ExcelJS, { saveWorkbook }] = await Promise.all([import('exceljs'), import('./tagihanExport')]);
  const wb = new ExcelJS.Workbook();
  wb.creator = 'Kopkar Kusuma Lestari';
  const sheet = wb.addWorksheet(jenis === 'harian' ? 'Harian' : 'Bulanan');
  sheet.addRow([judul]).font = { bold: true };
  sheet.addRow([]);
  const t = jumlah(nota);
  let angkaDari: number;
  if (jenis === 'harian') {
    sheet.addRow(['NO', 'NOMOR', 'TANGGAL', 'DIVISI', 'KENDARAAN', 'NO. SPB', 'TBS (KG)', 'POTONGAN (KG)', 'NETTO (KG)', 'HARGA', 'TOTAL', 'STATUS']);
    nota.forEach((n, i) => sheet.addRow([i + 1, n.nomor, n.tanggal, n.divisi_nama, n.no_kendaraan ?? '', n.no_spb ?? '',
      n.tbs_kg, n.potongan_kg, n.netto_kg, n.harga, n.total, n.tgl_bayar ? `Dibayar ${n.tgl_bayar}` : 'Belum']));
    sheet.addRow(['TOTAL', `${t.nota} nota`, '', '', '', '', t.tbs_kg, t.potongan_kg, t.netto_kg, '', t.total, '']);
    angkaDari = 7;
    sheet.columns.forEach((c, i) => { c.width = [5, 12, 11, 22, 12, 14][i] ?? 14; });
  } else {
    sheet.addRow(['TANGGAL', 'JUMLAH NOTA', 'TBS (KG)', 'POTONGAN (KG)', 'NETTO (KG)', 'TOTAL', 'SUDAH DIBAYAR']);
    for (const r of rekapHarian(nota)) sheet.addRow([r.tanggal, r.nota, r.tbs_kg, r.potongan_kg, r.netto_kg, r.total, r.dibayar]);
    sheet.addRow(['TOTAL', t.nota, t.tbs_kg, t.potongan_kg, t.netto_kg, t.total, t.dibayar]);
    angkaDari = 2;
    sheet.columns.forEach(c => { c.width = 16; });
  }
  sheet.getRow(3).font = { bold: true };
  sheet.lastRow!.font = { bold: true };
  for (let k = angkaDari; k <= sheet.columnCount; k++) sheet.getColumn(k).numFmt = '#,##0';
  await saveWorkbook(wb, `laporan-tbs-${jenis}-${periode}.xlsx`);
}
