import type { Product } from './types';

/** Produk dengan barcode dasar persis sama dengan hasil scan; null bila tidak ada atau lebih dari satu.
 * shortcut: barcode satuan lain (dus, pak) belum ditambahkan langsung, kasir memilih dari hasil cari. */
export function cocokScan(produk: Product[], kode: string): Product | null {
  const q = kode.trim();
  if (!q) return null;
  const cocok = produk.filter(p => p.barcode === q);
  return cocok.length === 1 ? cocok[0] : null;
}

/** Pilihan uang diterima: uang pas lalu pembulatan ke atas 10 rb, 50 rb, 100 rb (tanpa duplikat). */
export function nominalCepat(total: number): number[] {
  if (!(total > 0)) return [];
  const naik = (kelipatan: number) => Math.ceil(total / kelipatan) * kelipatan;
  return [...new Set([total, naik(10_000), naik(50_000), naik(100_000)])].sort((a, b) => a - b);
}

/** Kembalian dari isian uang bayar; null bila isian kosong atau bukan rupiah bulat. */
export function kembalian(uang: string | number, total: number): number | null {
  if (uang === '' || uang === null || uang === undefined) return null;
  const n = Number(uang);
  return Number.isInteger(n) && n >= 0 ? n - total : null;
}

export type Rentang = 'semua' | 'hari' | '7' | 'bulan' | 'kustom';

/** Tanggal dari/sampai (YYYY-MM-DD) untuk pintasan filter, relatif terhadap `hari`. */
export function rentangTanggal(r: Rentang, hari: string): { dari: string; sampai: string } {
  if (r === 'semua' || r === 'kustom') return { dari: '', sampai: '' };
  if (r === 'hari') return { dari: hari, sampai: hari };
  if (r === 'bulan') return { dari: hari.slice(0, 8) + '01', sampai: hari };
  const d = new Date(hari + 'T00:00:00Z');
  d.setUTCDate(d.getUTCDate() - 6);
  return { dari: d.toISOString().slice(0, 10), sampai: hari };
}
