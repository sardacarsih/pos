import { describe, expect, it } from 'vitest';
import { hitungGrading, type Aturan } from './tbs';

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

  it('0,5 dibulatkan menjauhi nol', () => {
    expect(hitungGrading(aturan, 100, 100, 1000, 1, { 1: 1 }).baris[0].denda_kg).toBe(10);
  });
});
