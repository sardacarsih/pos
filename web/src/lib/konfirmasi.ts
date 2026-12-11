import { writable } from 'svelte/store';

// Pengganti window.confirm()/prompt(): satu dialog bergaya aplikasi (KonfirmasiDialog di halaman utama), dijawab lewat Promise.
export type OpsiKonfirmasi = { judul?: string; ok?: string; bahaya?: boolean };
export type Permintaan = Required<OpsiKonfirmasi> & {
  pesan: string;
  isian: string | null; // label kolom teks wajib (mode prompt), null = konfirmasi biasa
  jawab: (teks: string | null) => void; // null = batal
};

export const permintaan = writable<Permintaan | null>(null);

function minta(pesan: string, opsi: OpsiKonfirmasi, isian: string | null): Promise<string | null> {
  return new Promise(jawab => permintaan.update(lama => {
    lama?.jawab(null); // permintaan lama yang belum dijawab dianggap batal
    return { pesan, isian, judul: opsi.judul ?? 'Konfirmasi', ok: opsi.ok ?? 'Ya, lanjutkan', bahaya: opsi.bahaya ?? false, jawab };
  }));
}

export const konfirmasi = (pesan: string, opsi: OpsiKonfirmasi = {}): Promise<boolean> =>
  minta(pesan, opsi, null).then(t => t !== null);

/** Seperti prompt(): hasil teks yang sudah di-trim (tidak kosong), atau null bila batal. */
export const mintaTeks = (pesan: string, label: string, opsi: OpsiKonfirmasi = {}): Promise<string | null> =>
  minta(pesan, opsi, label);

export function jawabKonfirmasi(teks: string | null) {
  permintaan.update(p => { p?.jawab(teks); return null; });
}
