<script lang="ts">
  import { onMount } from 'svelte';
  import { ApiError, api, query } from './api';

  interface Pelanggan { id: number; nama: string; unit_kerja: string; aktif: boolean; limit_kredit: number }
  interface Unit { kode: string; nama: string }
  interface Tagihan { no_transaksi: string; nama: string; unit_kerja: string; jatuh_tempo: string; jumlah: number; dibayar: number; sisa: number }

  const kosong = () => ({ nama: '', unit_kerja: '', aktif: true, limit_kredit: 0 });
  const tanggal = new Date();
  let bulan = `${tanggal.getFullYear()}-${String(tanggal.getMonth() + 1).padStart(2, '0')}`;
  let bulanTampil = '';
  let unit = '', error = '', pesan = '', sibuk = false;
  let pelanggan: Pelanggan[] = [], unitKerja: Unit[] = [], tagihan: Tagihan[] = [];
  let data = kosong(), id: number | null = null;
  let faktur = '', jumlah: number | undefined;
  let percobaan: { faktur: string; jumlah: number; kunci: string } | null = null;
  $: terlihat = tagihan.filter(t => !unit || t.unit_kerja === unit);

  onMount(async () => {
    try {
      [pelanggan, unitKerja] = await Promise.all([api('/pelanggan-pos/nonanggota'), api('/pelanggan-pos/unit')]);
      await muatTagihan();
    } catch (e) { error = (e as Error).message; }
  });

  async function muatTagihan() {
    const periode = bulan;
    tagihan = await api('/pelanggan-pos/tagihan' + query({ bulan: periode }));
    bulanTampil = periode;
  }

  async function tindakan(kerjakan: () => Promise<void>) {
    if (sibuk) return;
    sibuk = true;
    error = pesan = '';
    try { await kerjakan(); }
    catch (e) { error = (e as Error).message; }
    finally { sibuk = false; }
  }

  function simpan() {
    const dipilih = id;
    if (dipilih === null) return;
    return tindakan(async () => {
      await api('/pelanggan-pos/nonanggota/' + dipilih, { method: 'PUT', body: data });
      data = kosong();
      id = null;
      pelanggan = await api('/pelanggan-pos/nonanggota');
      pesan = 'Data nonanggota tersimpan.';
    });
  }

  function bayar() {
    return tindakan(async () => {
      if (!percobaan) {
        if (!faktur || !jumlah || !Number.isSafeInteger(jumlah)) return;
        percobaan = { faktur, jumlah, kunci: crypto.randomUUID() };
      }
      try {
        await api('/pelanggan-pos/tagihan/' + encodeURIComponent(percobaan.faktur) + '/bayar', {
          method: 'POST', headers: { 'Idempotency-Key': percobaan.kunci }, body: { jumlah: percobaan.jumlah }
        });
      } catch (e) {
        if (e instanceof ApiError && [400, 403, 404, 409, 422].includes(e.status)) percobaan = null;
        throw e;
      }
      percobaan = null;
      faktur = '';
      jumlah = undefined;
      pesan = 'Pembayaran tersimpan.';
      await muatTagihan();
    });
  }

  function ekspor() {
    const sel = (v: string | number) => {
      const isi = typeof v === 'string' && /^[=+@\-\t\r\n]/.test(v) ? "'" + v : String(v);
      return '"' + isi.replaceAll('"', '""') + '"';
    };
    const csv = [
      ['Unit kerja', 'Faktur', 'Pelanggan', 'Jatuh tempo', 'Jumlah', 'Dibayar', 'Sisa'],
      ...terlihat.map(t => [t.unit_kerja, t.no_transaksi, t.nama, t.jatuh_tempo, t.jumlah, t.dibayar, t.sisa])
    ].map(row => row.map(sel).join(',')).join('\r\n');
    const url = URL.createObjectURL(new Blob(['\ufeff', csv], { type: 'text/csv;charset=utf-8' }));
    const link = document.createElement('a');
    link.href = url;
    link.download = `tagihan-nonanggota-${bulanTampil}.csv`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 0);
  }
</script>

{#if error}<p class="error" role="alert">{error}</p>{/if}
{#if pesan}<p class="notice" role="status">{pesan}</p>{/if}

<section class="panel">
  <h2>Pelanggan nonanggota</h2>
  {#if id !== null}
  <h3>Ubah nonanggota</h3>
  <form class="table-controls" on:submit|preventDefault={simpan}>
    <label>Nama<input bind:value={data.nama} maxlength="100" required /></label>
    <label>Unit kerja<select bind:value={data.unit_kerja} required>
      <option value="">Pilih unit kerja</option>
      {#each unitKerja as u}<option value={u.kode}>{u.nama}</option>{/each}
    </select></label>
    <label>Limit kredit (Rp)<input type="number" bind:value={data.limit_kredit} min="0" step="1" required /></label>
    <label><input type="checkbox" bind:checked={data.aktif} /> Aktif</label>
    <button disabled={sibuk}>Simpan</button>
    <button type="button" class="secondary" on:click={() => { id = null; data = kosong(); }}>Batal</button>
  </form>
  {/if}
  <div class="table-wrap"><table>
    <thead><tr><th>Nama</th><th>Unit kerja</th><th>Limit (Rp)</th><th>Status</th><th>Aksi</th></tr></thead>
    <tbody>{#each pelanggan as p (p.id)}
      <tr><td>{p.nama}</td><td>{unitKerja.find(u => u.kode === p.unit_kerja)?.nama ?? p.unit_kerja}</td><td>{p.limit_kredit.toLocaleString('id-ID')}</td><td>{p.aktif ? 'Aktif' : 'Nonaktif'}</td>
      <td><button disabled={sibuk} on:click={() => { id = p.id; data = { nama: p.nama, unit_kerja: p.unit_kerja, aktif: p.aktif, limit_kredit: p.limit_kredit }; }}>Ubah</button></td></tr>
    {:else}<tr><td colspan="5">Belum ada nonanggota terdaftar.</td></tr>{/each}</tbody>
  </table></div>
</section>

<section class="panel">
  <h2>Tagihan nonanggota per unit kerja</h2>
  <form class="table-controls" on:submit|preventDefault={() => tindakan(muatTagihan)}>
    <label>Bulan jatuh tempo<input type="month" bind:value={bulan} required /></label>
    <label>Unit kerja<select bind:value={unit}><option value="">Semua unit</option>
      {#each unitKerja as u}<option value={u.kode}>{u.nama}</option>{/each}
    </select></label>
    <button disabled={sibuk}>Tampilkan</button>
    <button type="button" class="secondary" on:click={ekspor} disabled={!terlihat.length || sibuk || bulan !== bulanTampil}>Ekspor CSV</button>
  </form>
  <div class="table-wrap"><table>
    <thead><tr><th>Unit kerja</th><th>Faktur</th><th>Pelanggan</th><th>Jatuh tempo</th><th>Jumlah (Rp)</th><th>Dibayar (Rp)</th><th>Sisa (Rp)</th><th>Aksi</th></tr></thead>
    <tbody>{#each terlihat as t}
      <tr><td>{t.unit_kerja}</td><td>{t.no_transaksi}</td><td>{t.nama}</td><td>{t.jatuh_tempo}</td><td>{t.jumlah.toLocaleString('id-ID')}</td><td>{t.dibayar.toLocaleString('id-ID')}</td><td>{t.sisa.toLocaleString('id-ID')}</td>
      <td>{#if t.sisa > 0}<button disabled={sibuk || !!percobaan} on:click={() => { faktur = t.no_transaksi; jumlah = t.sisa; }}>Bayar</button>{/if}</td></tr>
    {:else}<tr><td colspan="8">Tidak ada angsuran pada periode dan unit ini.</td></tr>{/each}</tbody>
  </table></div>
  {#if faktur}
    <form class="table-controls" on:submit|preventDefault={bayar}>
      <label>Pembayaran faktur {faktur} (Rp)<input type="number" bind:value={jumlah} min="1" step="1" required disabled={sibuk || !!percobaan} /></label>
      <button disabled={sibuk}>{percobaan ? 'Coba lagi' : 'Catat pembayaran'}</button>
      <button type="button" class="secondary" on:click={() => { faktur = ''; jumlah = undefined; }} disabled={sibuk || !!percobaan}>Batal</button>
    </form>
  {/if}
</section>
