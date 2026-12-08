import { describe, expect, it } from 'vitest';
import { hitungGrading, type Aturan } from './tbs';

const aturan: Aturan[] = ([[1, 'UN RIPE', 0.5, 0], [2, 'UNDER RIPE', 0.2, 0], [3, 'RIPE', 0, 0], [4, 'OVER RIPE', 0.25, 5],
  [5, 'EMPTY BUNCH', 0.5, 0], [6, 'ROTTEN', 0, 0], [7, 'ABNORMAL', 0, 0], [8, 'LONG STALK', 0, 0]] as const)
  .map(([kategori, nama, faktor, toleransi]) => ({ kategori, nama, faktor, toleransi }));

describe('hitungGrading', () => {
  it('mereproduksi nota POM KSK 04/12/2026', () => {
    const h = hitungGrading(aturan, 125, 2140, 3150, { 2: 6, 4: 8, 7: 8 });
    expect(h.galat).toBe('');
    expect(h.baris.map(b => [b.janjang, b.persen, b.denda_kg])).toEqual([
      [0, 0, 0], [6, 4.8, 20], [103, 82.4, 0], [8, 6.4, 10], [0, 0, 0], [0, 0, 0], [8, 6.4, 0], [0, 0, 0]
    ]);
    expect([h.potongan_kg, h.netto_kg, h.total]).toEqual([30, 2110, 6646500]);
  });

  it('menolak janjang melebihi sampel', () => {
    expect(hitungGrading(aturan, 10, 1000, 1000, { 1: 6, 2: 5 }).galat).not.toBe('');
  });
});
