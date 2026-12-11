<script lang="ts">
  import { onMount } from 'svelte';
  import { api, query } from './api';
  import Receipt from './Receipt.svelte';
  import Shop from './Shop.svelte';
  import type { Data, User } from './types';

  export let user: User;

  type Ringkasan = {
    no_transaksi: string;
    tanggal: string | null;
    nama_pelanggan: string | null;
    jenis_bayar: string | null;
    total: number | null;
    status: 'AKTIF' | 'BATAL';
  };
  type Halaman = { items: Ringkasan[]; page: number; ada_lagi: boolean };
  type Detail = {
    faktur: Data;
    status: Ringkasan['status'];
    versi?: string;
    pelanggan_pos_id?: number;
    alasan_batal?: string;
    alasan_terkunci?: string;
  };

  const rupiah = new Intl.NumberFormat('id-ID', {
    style: 'currency', currency: 'IDR', maximumFractionDigits: 0
  });
  let filter = { q: '', dari: '', sampai: '', metode: '', status: '' };
  let diterapkan = { ...filter };
  let halaman: Halaman = { items: [], page: 1, ada_lagi: false };
  let detail: Detail | null = null;
  let mode: 'daftar' | 'buat' | 'edit' = 'daftar';
  let cetak = false;
  let pembatalan: { alasan: string; key: string; terkirim: string | null } | null = null;
  let sibuk = false;
  let error = '';
  let pesan = '';

  onMount(() => { void muat(1); });

  async function muat(page: number) {
    if (sibuk) return;
    sibuk = true;
    error = '';
    try {
      halaman = await api('/admin/penjualan' + query({ ...diterapkan, page }));
    } catch (e) {
      error = (e as Error).message;
    } finally {
      sibuk = false;
    }
  }

  function cari() {
    diterapkan = { ...filter, q: filter.q.trim() };
    void muat(1);
  }

  async function buka(no: string) {
    if (sibuk) return;
    sibuk = true;
    error = '';
    detail = null;
    pembatalan = null;
    try {
      detail = await api('/admin/penjualan/' + encodeURIComponent(no));
    } catch (e) {
      error = (e as Error).message;
    } finally {
      sibuk = false;
    }
  }

  async function batalkan() {
    if (sibuk || !detail?.versi || !pembatalan?.alasan.trim()) return;
    const alasan = pembatalan.alasan.trim();
    if (pembatalan.terkirim !== null && pembatalan.terkirim !== alasan) {
      pembatalan.key = crypto.randomUUID();
    }
    pembatalan.terkirim = alasan;
    const no = detail.faktur.no_transaksi;
    sibuk = true;
    error = '';
    try {
      await api('/admin/faktur/' + encodeURIComponent(no) + '/batal', {
        method: 'POST',
        headers: { 'Idempotency-Key': pembatalan.key },
        body: { versi: detail.versi, alasan }
      });
    } catch (e) {
      error = (e as Error).message;
      return;
    } finally {
      sibuk = false;
    }
    pesan = `Faktur ${no} dibatalkan.`;
    pembatalan = null;
    await muat(halaman.page);
    await buka(no);
  }

  async function kembali(sukses = false) {
    const no = detail?.faktur.no_transaksi;
    mode = 'daftar';
    await muat(halaman.page);
    if (no) await buka(no);
    if (sukses) pesan = `Koreksi faktur ${no} tersimpan.`;
  }
</script>

{#if mode === 'buat'}
  <div class="row"><h1 id="judul-halaman">Buat penjualan</h1><button on:click={() => kembali()}>Kembali</button></div>
  <Shop {user}/>
{:else if mode === 'edit' && detail?.versi}
  <div class="row"><h1 id="judul-halaman">Koreksi faktur</h1><button on:click={() => kembali()}>Kembali</button></div>
  <Shop {user} koreksi={{ faktur: detail.faktur, versi: detail.versi, pelanggan_pos_id: detail.pelanggan_pos_id }}
    selesaiKoreksi={() => { void kembali(true); }}/>
{:else}
  <div class="row">
    <h1 id="judul-halaman">Penjualan</h1>
    <button class="primary" on:click={() => { detail = null; mode = 'buat'; }}>Buat penjualan</button>
  </div>
  {#if pesan}<p class="notice" role="status">{pesan}</p>{/if}
  {#if error && !pembatalan}<p class="error" role="alert">{error}</p>{/if}

  {#if detail}
    <section class="panel faktur" aria-label="Detail faktur">
      <div class="row">
        <h2>{detail.faktur.no_transaksi}</h2>
        <button on:click={() => { detail = null; error = ''; }}>Tutup detail</button>
      </div>
      <p>{detail.faktur.tanggal} · {detail.faktur.nama_pelanggan} · {detail.faktur.jenis_bayar}</p>
      <p><strong>{rupiah.format(detail.faktur.total)}</strong> · {detail.status === 'BATAL' ? 'Batal' : 'Aktif'}</p>
      {#if detail.alasan_batal}<p>Alasan pembatalan · {detail.alasan_batal}</p>{/if}
      {#if detail.alasan_terkunci}<p class="notice">{detail.alasan_terkunci}</p>{/if}
      <div class="actions">
        <button on:click={() => cetak = true}>Lihat struk</button>
        {#if detail.versi && !detail.alasan_terkunci}
          <button class="secondary" disabled={sibuk} on:click={() => mode = 'edit'}>Edit faktur</button>
          <button class="secondary" disabled={sibuk} on:click={() => {
            error = '';
            pembatalan = { alasan: '', key: crypto.randomUUID(), terkirim: null };
          }}>Batalkan faktur</button>
        {/if}
      </div>
    </section>
  {/if}

  <form class="panel filters" on:submit|preventDefault={cari}>
    <label>Cari faktur<input bind:value={filter.q} maxlength="100" placeholder="Nomor atau pelanggan"/></label>
    <label>Dari<input type="date" bind:value={filter.dari}/></label>
    <label>Sampai<input type="date" min={filter.dari || undefined} bind:value={filter.sampai}/></label>
    <label>Metode bayar<select bind:value={filter.metode}><option value="">Semua</option><option>TUNAI</option><option>KREDIT</option></select></label>
    <label>Status<select bind:value={filter.status}><option value="">Semua</option><option value="AKTIF">Aktif</option><option value="BATAL">Batal</option></select></label>
    <button class="secondary" disabled={sibuk}>Cari</button>
  </form>

  <div class="panel daftar" aria-busy={sibuk}>
    <table>
      <thead><tr><th scope="col">Faktur</th><th scope="col">Tanggal</th><th scope="col">Pelanggan</th>
        <th scope="col">Pembayaran</th><th scope="col">Total</th><th scope="col">Status</th></tr></thead>
      <tbody>
      {#each halaman.items as item}
        <tr>
          <td><button disabled={sibuk} on:click={() => buka(item.no_transaksi)}>{item.no_transaksi}</button></td>
          <td>{item.tanggal ?? '—'}</td><td>{item.nama_pelanggan ?? '—'}</td><td>{item.jenis_bayar ?? '—'}</td>
          <td>{item.total === null ? '—' : rupiah.format(item.total)}</td>
          <td>{item.status === 'BATAL' ? 'Batal' : 'Aktif'}</td>
        </tr>
      {:else}
        <tr><td colspan="6">{sibuk ? 'Memuat faktur…' : 'Tidak ada faktur ditemukan.'}</td></tr>
      {/each}
      </tbody>
    </table>
  </div>
  <nav class="actions" aria-label="Halaman faktur">
    <button disabled={sibuk || halaman.page <= 1} on:click={() => muat(halaman.page - 1)}>Sebelumnya</button>
    <span>Halaman {halaman.page}</span>
    <button disabled={sibuk || !halaman.ada_lagi} on:click={() => muat(halaman.page + 1)}>Berikutnya</button>
  </nav>
{/if}

{#if cetak && detail}
  <Receipt invoice={detail.faktur} alasanBatal={detail.alasan_batal} close={() => cetak = false}/>
{/if}

{#if pembatalan && detail}
  <div class="overlay">
    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="judul-batal">
    <form on:submit|preventDefault={batalkan}>
      <h2 id="judul-batal">Batalkan faktur {detail.faktur.no_transaksi}</h2>
      <p>Total faktur {rupiah.format(detail.faktur.total)}.</p>
      <label>Alasan pembatalan<textarea rows="3" maxlength="250" required bind:value={pembatalan.alasan} disabled={sibuk}></textarea></label>
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <div class="actions">
        <button type="button" disabled={sibuk} on:click={() => { pembatalan = null; error = ''; }}>Kembali</button>
        <button class="primary" disabled={sibuk || !pembatalan.alasan.trim()}>Konfirmasi pembatalan</button>
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .faktur, .filters, .daftar { margin: 1rem 0; }
  .faktur, .filters { padding: 1rem; }
  .filters, .actions { display: flex; align-items: end; flex-wrap: wrap; gap: .75rem; }
  .filters label { margin: 0; }
  .daftar { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; }
  th, td { padding: .65rem; text-align: left; white-space: nowrap; }
</style>
