// Modul TBS Swadaya: tipe dan hitung grading (pratinjau; server menghitung ulang, rumus = rust-api/src/db/tbs.rs).
export interface Aturan { kategori: number; nama: string; faktor: number; toleransi: number }
export interface Petani { id: number; kode: string; nama: string; no_hp: string | null; aktif: boolean }
export interface BarisGrading { kategori: number; nama: string; janjang: number; persen: number; denda_kg: number }
export interface Nota {
  id: number; nomor: string; petani_id: number; petani_kode: string; petani_nama: string; kebun: string; disivi: string | null;
  tanggal: string; jam: string | null; driver: string | null; no_kendaraan: string | null; sampel: number; tbs_kg: number;
  potongan_kg: number; netto_kg: number; harga: number; total: number; tgl_bayar: string | null;
  bayar_user: string | null; dibuat_user: string | null; grading?: BarisGrading[];
}
export interface HasilGrading { baris: BarisGrading[]; potongan_kg: number; netto_kg: number; total: number; galat: string }

/** Kategori yang janjangnya = sisa sampel. */
export const RIPE = 3;

export function hitungGrading(aturan: Aturan[], sampel: number, tbs: number, harga: number, janjang: Record<number, number>): HasilGrading {
  const jj = (k: number) => Math.max(0, Math.floor(janjang[k] || 0));
  const lain = aturan.filter(a => a.kategori !== RIPE).reduce((s, a) => s + jj(a.kategori), 0);
  const kosong = { baris: [], potongan_kg: 0, netto_kg: 0, total: 0 };
  if (!(sampel > 0) || !(tbs > 0) || !(harga > 0)) return { ...kosong, galat: 'Sampel, total TBS dan harga harus lebih dari nol.' };
  if (lain > sampel) return { ...kosong, galat: 'Jumlah janjang melebihi sampel.' };
  const baris = aturan.map(a => {
    const j = a.kategori === RIPE ? sampel - lain : jj(a.kategori);
    const persen10 = Math.floor((j * 1000 + Math.floor(sampel / 2)) / sampel);
    const lebih = Math.max(0, persen10 / 10 - a.toleransi);
    const denda_kg = a.kategori === RIPE || j === 0 ? 0 : Math.round(lebih * a.faktor * tbs / 100 / 10) * 10;
    return { kategori: a.kategori, nama: a.nama, janjang: j, persen: persen10 / 10, denda_kg };
  });
  const potongan_kg = baris.reduce((s, b) => s + b.denda_kg, 0);
  if (potongan_kg > tbs) return { ...kosong, galat: 'Potongan melebihi total TBS; periksa aturan grading.' };
  const netto_kg = tbs - potongan_kg;
  return { baris, potongan_kg, netto_kg, total: netto_kg * harga, galat: '' };
}

/** Format angka gaya nota (titik ribuan, koma desimal). */
export const angka = (n: number, desimal = 0) =>
  new Intl.NumberFormat('id-ID', { minimumFractionDigits: desimal, maximumFractionDigits: desimal }).format(n);
