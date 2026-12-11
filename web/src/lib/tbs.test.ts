import { describe, expect, it } from 'vitest';
import { hitungGrading, jumlah, rekapHarian, type Aturan, type Nota } from './tbs';

// Parameter default Excel KSK: kategori, nama, ambang, faktor %.
const aturan: Aturan[] = ([[1, 'UN RIPE', 0, 50], [2, 'UNDER RIPE', 3, 50], [3, 'RIPE', 0, 0], [4, 'OVER RIPE', 5, 25],
  [5, 'EMPTY BUNCH', 0, 100], [6, 'ROTTEN', 0, 50], [7, 'ABNORMAL', 5, 50], [8, 'LONG STALK', 0, 1]] as const)
  .map(([kategori, nama, ambang, faktor]) => ({ kategori, nama, ambang, faktor, pembulatan: 10, toleransi: ambang }));

describe('hitungGrading', () => {
  it('cocok dengan contoh acuan spesifikasi', () => {
    const h = hitungGrading(aturan, 125, 300, 3880, 1, { 1: 2, 2: 4, 4: 12, 5: 0, 6: 3, 7: 9, 8: 5 });
    expect(h.galat).toBe('');
    expect(h.baris.map(b => [b.janjang, b.denda_kg])).toEqual([[2, 30], [4, 0], [95, 0], [12, 40], [0, 0], [3, 50], [9, 40], [5, 0]]);
    expect([h.sampel_aktual, h.catatan, h.potongan_kg, h.potongan_persen, h.netto_kg]).toEqual([125, '', 160, 4.1237, 3720]);
    expect([h.baris[6].allowed, h.baris[6].excess, h.baris[6].lebih_toleransi]).toEqual([6, 3, true]);
  });

  it('ripe dari janjang tiket, long stalk di luar sampel, catatan sampel', () => {
    const h = hitungGrading(aturan, 125, 100, 1000, 1, { 1: 10, 8: 50 });
    expect([h.baris[2].janjang, h.sampel_aktual]).toEqual([90, 100]);
    expect(h.catatan).toBe('Jumlah sampel aktual 100 janjang; target 125 janjang.');
  });

  it('validasi dengan pesan spesifikasi', () => {
    expect(hitungGrading(aturan, 125, 0, 1000, 1, {}).galat).toMatch('Total sampel harus lebih dari nol');
    expect(hitungGrading(aturan, 10, 5, 1000, 1, { 1: 6 }).galat).toMatch('Jumlah janjang grading (6) melebihi jumlah pada tiket timbang (5)');
    expect(hitungGrading(aturan, 10, 10, 0, 1, {}).galat).toMatch('Netto tiket tidak valid');
    expect(hitungGrading(aturan.map(a => ({ ...a, faktor: 1000 })), 10, 10, 1000, 1, { 5: 10 }).galat).toMatch('Total denda melebihi netto timbang');
  });

  it('sama dengan grading.xlsx PKS KSK (DT 20 FKK, 6000 kg)', () => {
    const h = hitungGrading(aturan, 125, 125, 6000, 1, { 1: 1, 2: 5, 4: 7, 5: 1, 6: 1, 7: 7, 8: 17 });
    expect(h.galat).toBe('');
    expect(h.baris.map(b => [b.janjang, b.denda_kg])).toEqual([[1, 20], [5, 30], [103, 0], [7, 10], [1, 50], [1, 20], [7, 20], [17, 10]]);
    expect([h.potongan_kg, h.potongan_persen, h.netto_kg]).toEqual([160, 2.6667, 5840]);
  });

  it('sama dengan rumus Excel grading.xlsx untuk 20.000 kasus acak', () => {
    // ROUND Excel: normalisasi 15 digit signifikan lalu 0,5 menjauhi nol.
    const round = (x: number, d: number) => {
      const v = Number(x.toPrecision(15)) * 10 ** d;
      return Math.sign(v) * Math.round(Math.abs(Number(v.toPrecision(15)))) / 10 ** d;
    };
    const pos = (x: number) => (x > 0 ? x : 0);
    // Rumus sel F..Z baris 10, apa adanya (urutan operasi sama).
    const excel = (C: number, [D, G, L, O, R, U, X]: number[]) => {
      const E = D / 125 * 100, H = G / 125 * 100, M = L / 125 * 100, P = O / 125 * 100, S = R / 125 * 100, V = U / 125 * 100, Y = X / 125 * 100;
      const d = [round(((E / 100) * 0.5) * C, -1), pos(round((((H - 3) / 100) * 0.5) * C, -1)), 0,
        pos(round((((M - 5) / 100) * 0.25) * C, -1)), round((P / 100 * 1) * C, -1), round((S / 100 * 0.5) * C, -1),
        pos(round((((V - 5) / 100) * 0.5) * C, -1)), round((Y / 100 * 0.01) * C, -1)];
      return { d, total: d.reduce((s, x) => s + x, 0) };
    };
    let seed = 12345;
    const acak = (n: number) => { seed = (seed * 1103515245 + 12345) % 2147483648; return seed % n; };
    const beda: string[] = [];
    for (let i = 0; i < 20000; i++) {
      const tbs = 100 + acak(29901);
      const j = [acak(31), acak(31), acak(31), acak(31), acak(31), acak(31), acak(41)];
      if (j.slice(0, 6).reduce((s, x) => s + x, 0) > 125) continue;
      const x = excel(tbs, j);
      if (x.total > tbs) continue;
      const h = hitungGrading(aturan, 125, 125, tbs, 1, { 1: j[0], 2: j[1], 4: j[2], 5: j[3], 6: j[4], 7: j[5], 8: j[6] });
      const web = h.baris.map(b => b.denda_kg);
      if (h.galat || web.join() !== x.d.join() || h.netto_kg !== tbs - x.total)
        beda.push(`tbs=${tbs} jj=${j} excel=${x.d} web=${web} ${h.galat}`);
    }
    expect(beda).toEqual([]);
  });

  it('0,5 dibulatkan menjauhi nol', () => {
    expect(hitungGrading(aturan, 100, 100, 1000, 1, { 1: 1 }).baris[0].denda_kg).toBe(10);
  });
});

describe('rekap laporan TBS', () => {
  const n = (id: number, tanggal: string, total: number, tgl_bayar: string | null = null) =>
    ({ id, tanggal, tbs_kg: total + 10, potongan_kg: 10, netto_kg: total, total, tgl_bayar }) as Nota;
  const nota = [n(1, '2026-12-02', 100, '2026-12-03'), n(2, '2026-12-01', 50), n(3, '2026-12-02', 30)];

  it('mengelompokkan per tanggal, urut, dengan total dibayar', () => {
    expect(rekapHarian(nota)).toEqual([
      { tanggal: '2026-12-01', nota: 1, tbs_kg: 60, potongan_kg: 10, netto_kg: 50, total: 50, dibayar: 0 },
      { tanggal: '2026-12-02', nota: 2, tbs_kg: 150, potongan_kg: 20, netto_kg: 130, total: 130, dibayar: 100 },
    ]);
  });

  it('jumlah semua nota', () => {
    expect(jumlah(nota)).toEqual({ tanggal: '', nota: 3, tbs_kg: 210, potongan_kg: 30, netto_kg: 180, total: 180, dibayar: 100 });
    expect(jumlah([]).nota).toBe(0);
  });
});
