import { describe, expect, it } from 'vitest';
import { cocokScan, kembalian, nominalCepat, rentangTanggal } from './kasir';
import type { Product } from './types';

const p = (id: number, barcode: string): Product => ({
  id, barcode, nama: 'B' + id, kode: 'K' + id, satuan: 'PCS', harga: 1000, stok: 5, kategori_id: '', kategori: '', foto: null
});

describe('kasir', () => {
  it('scan hanya menambah bila tepat satu barcode dasar cocok', () => {
    const daftar = [p(1, '0001'), p(2, '0002'), p(3, '0002')];
    expect(cocokScan(daftar, ' 0001 ')?.id).toBe(1);
    expect(cocokScan(daftar, '0002')).toBeNull();
    expect(cocokScan(daftar, '01')).toBeNull();
    expect(cocokScan(daftar, '')).toBeNull();
  });

  it('nominal cepat: uang pas lalu pembulatan ke atas, tanpa duplikat', () => {
    expect(nominalCepat(37_500)).toEqual([37_500, 40_000, 50_000, 100_000]);
    expect(nominalCepat(100_000)).toEqual([100_000]);
    expect(nominalCepat(0)).toEqual([]);
  });

  it('kembalian hanya untuk rupiah bulat nonnegatif', () => {
    expect(kembalian('50000', 37_500)).toBe(12_500);
    expect(kembalian(30_000, 37_500)).toBe(-7_500);
    expect(kembalian('', 1)).toBeNull();
    expect(kembalian('1.5', 1)).toBeNull();
  });

  it('pintasan tanggal', () => {
    expect(rentangTanggal('hari', '2026-12-15')).toEqual({ dari: '2026-12-15', sampai: '2026-12-15' });
    expect(rentangTanggal('7', '2026-03-03')).toEqual({ dari: '2026-02-25', sampai: '2026-03-03' });
    expect(rentangTanggal('bulan', '2026-12-15')).toEqual({ dari: '2026-12-01', sampai: '2026-12-15' });
    expect(rentangTanggal('semua', '2026-12-15')).toEqual({ dari: '', sampai: '' });
  });
});
