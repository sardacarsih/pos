<script lang="ts">
  import { onMount } from 'svelte';
  import X from '@lucide/svelte/icons/x';
  import ArrowLeft from '@lucide/svelte/icons/arrow-left';
  import Search from '@lucide/svelte/icons/search';
  import ReceiptIcon from '@lucide/svelte/icons/receipt';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Ban from '@lucide/svelte/icons/ban';
  import { api, query } from './api';
  import { rentangTanggal, type Rentang } from './kasir';
  import { hariJakarta } from './pembelian';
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
  const pintasan: { id: Rentang; label: string }[] = [
    { id: 'semua', label: 'Semua tanggal' }, { id: 'hari', label: 'Hari ini' },
    { id: '7', label: '7 hari' }, { id: 'bulan', label: 'Bulan ini' }, { id: 'kustom', label: 'Rentang' }
  ];
  let rentang: Rentang = 'semua';
  let filter = { q: '', dari: '', sampai: '', metode: '', status: '' };
  let diterapkan = { ...filter };
  let halaman: Halaman = { items: [], page: 1, ada_lagi: false };
  let dimuat = false;
  let detail: Detail | null = null;
  let nomorDibuka: string | null = null;
  let mode: 'daftar' | 'buat' | 'edit' = 'daftar';
  let cetak = false;
  let pembatalan: { alasan: string; key: string; terkirim: string | null } | null = null;
  let sibuk = false;
  let error = '';
  let pesan = '';

  $: totalAktif = halaman.items.reduce((n, f) => n + (f.status === 'AKTIF' ? f.total ?? 0 : 0), 0);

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
      dimuat = true;
    }
  }

  function cari() {
    diterapkan = { ...filter, q: filter.q.trim() };
    void muat(1);
  }

  function pilihRentang(r: Rentang) {
    rentang = r;
    if (r === 'kustom') return;
    filter = { ...filter, ...rentangTanggal(r, hariJakarta()) };
    cari();
  }

  async function buka(no: string) {
    if (sibuk) return;
    sibuk = true;
    error = '';
    detail = null;
    nomorDibuka = no;
    pembatalan = null;
    try {
      detail = await api('/admin/penjualan/' + encodeURIComponent(no));
    } catch (e) {
      error = (e as Error).message;
      nomorDibuka = null;
    } finally {
      sibuk = false;
    }
  }

  function tutupDetail() {
    detail = null;
    nomorDibuka = null;
    error = '';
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

  function tombol(e: KeyboardEvent) {
    if (e.key === 'Escape' && mode === 'daftar' && nomorDibuka && !pembatalan && !cetak) tutupDetail();
  }
</script>

<svelte:window on:keydown={tombol}/>

{#if mode === 'buat'}
  <div class="row">
    <h1 id="judul-halaman">Buat penjualan</h1>
    <button class="secondary pj-kembali" on:click={() => kembali()}><ArrowLeft size={18} aria-hidden="true"/>Daftar penjualan</button>
  </div>
  <Shop {user}/>
{:else if mode === 'edit' && detail?.versi}
  <div class="row">
    <h1 id="judul-halaman">Koreksi faktur</h1>
    <button class="secondary pj-kembali" on:click={() => kembali()}><ArrowLeft size={18} aria-hidden="true"/>Batal koreksi</button>
  </div>
  <Shop {user} koreksi={{ faktur: detail.faktur, versi: detail.versi, pelanggan_pos_id: detail.pelanggan_pos_id }}
    selesaiKoreksi={() => { void kembali(true); }}/>
{:else}
  <div class="row">
    <h1 id="judul-halaman">Penjualan</h1>
    <button class="primary" on:click={() => { tutupDetail(); mode = 'buat'; }}>Buat penjualan</button>
  </div>
  {#if pesan}<p class="notice" role="status">{pesan}</p>{/if}
  {#if error && !pembatalan}<p class="error" role="alert">{error}</p>{/if}

  <form class="panel pj-filter" on:submit|preventDefault={cari}>
    <div class="pj-cari">
      <label class="pj-sr" for="pj-q">Cari faktur</label>
      <Search size={18} aria-hidden="true"/>
      <input id="pj-q" bind:value={filter.q} maxlength="100" placeholder="Nomor faktur atau nama pelanggan"/>
      <button class="secondary" disabled={sibuk}>Cari</button>
    </div>
    <div class="pj-opsi">
      <div class="chips pj-chips" role="group" aria-label="Rentang tanggal">
        {#each pintasan as p (p.id)}
          <button type="button" class:active={rentang === p.id} aria-pressed={rentang === p.id} on:click={() => pilihRentang(p.id)}>{p.label}</button>
        {/each}
      </div>
      <label>Metode
        <select bind:value={filter.metode} on:change={cari}><option value="">Semua</option><option>TUNAI</option><option>KREDIT</option></select>
      </label>
      <label>Status
        <select bind:value={filter.status} on:change={cari}><option value="">Semua</option><option value="AKTIF">Aktif</option><option value="BATAL">Batal</option></select>
      </label>
    </div>
    {#if rentang === 'kustom'}
      <div class="pj-tanggal">
        <label>Dari<input type="date" bind:value={filter.dari}/></label>
        <label>Sampai<input type="date" min={filter.dari || undefined} bind:value={filter.sampai}/></label>
        <button class="secondary" disabled={sibuk}>Terapkan</button>
      </div>
    {/if}
  </form>

  <div class="pj-body" class:pj-ada-detail={nomorDibuka}>
    <section class="panel pj-daftar" aria-busy={sibuk} aria-label="Daftar faktur">
      {#if halaman.items.length}
        <p class="pj-ringkas">{halaman.items.length} faktur di halaman ini<span>Total aktif <strong>{rupiah.format(totalAktif)}</strong></span></p>
      {/if}
      <div class="pj-tabel">
        <table>
          <thead><tr><th scope="col">Faktur</th><th scope="col">Tanggal</th><th scope="col">Pelanggan</th>
            <th scope="col">Bayar</th><th scope="col" class="pj-angka">Total</th><th scope="col">Status</th></tr></thead>
          <tbody>
          {#if !dimuat}
            {#each Array(6) as _}
              <tr class="pj-skeleton" aria-hidden="true">{#each Array(6) as __}<td><span></span></td>{/each}</tr>
            {/each}
          {:else}
            {#each halaman.items as item (item.no_transaksi)}
              <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
              <tr class:pj-dipilih={nomorDibuka === item.no_transaksi} class:pj-batal={item.status === 'BATAL'}
                on:click={() => buka(item.no_transaksi)}>
                <td><button class="pj-no" disabled={sibuk} on:click|stopPropagation={() => buka(item.no_transaksi)}>{item.no_transaksi}</button></td>
                <td>{item.tanggal ?? '-'}</td>
                <td class="pj-nama">{item.nama_pelanggan ?? '-'}</td>
                <td>{#if item.jenis_bayar}<span class="pj-tag" class:pj-kredit={item.jenis_bayar === 'KREDIT'}>{item.jenis_bayar === 'KREDIT' ? 'Kredit' : 'Tunai'}</span>{:else}-{/if}</td>
                <td class="pj-angka">{item.total === null ? '-' : rupiah.format(item.total)}</td>
                <td>{#if item.status === 'BATAL'}<span class="pj-tag pj-tag-batal">Batal</span>{:else}<span class="pj-aktif">Aktif</span>{/if}</td>
              </tr>
            {:else}
              <tr><td colspan="6" class="empty">Tidak ada faktur untuk filter ini. Coba ubah rentang tanggal atau kata kunci.</td></tr>
            {/each}
          {/if}
          </tbody>
        </table>
      </div>
      <nav class="pj-halaman" aria-label="Halaman faktur">
        <button class="secondary" disabled={sibuk || halaman.page <= 1} on:click={() => muat(halaman.page - 1)}>Sebelumnya</button>
        <span>Halaman {halaman.page}</span>
        <button class="secondary" disabled={sibuk || !halaman.ada_lagi} on:click={() => muat(halaman.page + 1)}>Berikutnya</button>
      </nav>
    </section>

    {#if nomorDibuka}
      <aside class="panel pj-detail" aria-label="Detail faktur" aria-busy={!detail}>
        <div class="pj-detail-kepala">
          <div>
            <h2>{nomorDibuka}</h2>
            {#if detail}<p class="muted">{detail.faktur.tanggal} {detail.faktur.jam}{#if detail.faktur.nama_kasir}, kasir {detail.faktur.nama_kasir}{/if}</p>{/if}
          </div>
          <button class="icon" aria-label="Tutup detail" on:click={tutupDetail}><X size={20} aria-hidden="true"/></button>
        </div>

        {#if !detail}
          <div class="pj-skeleton-blok" aria-hidden="true"><span></span><span></span><span></span><span></span></div>
        {:else}
          {@const f = detail.faktur}
          <div class="pj-tags">
            <span class="pj-tag" class:pj-kredit={f.jenis_bayar === 'KREDIT'}>{f.jenis_bayar === 'KREDIT' ? `Kredit ${f.tenor}x` : 'Tunai'}</span>
            {#if detail.status === 'BATAL'}<span class="pj-tag pj-tag-batal">Batal</span>{:else}<span class="pj-tag">Aktif</span>{/if}
          </div>
          <p class="pj-pelanggan"><strong>{f.nama_pelanggan}</strong><small>{[f.nik, f.unit_kerja].filter(Boolean).join(', ')}</small></p>
          {#if detail.alasan_batal}<p class="error">Dibatalkan: {detail.alasan_batal}</p>{/if}
          {#if detail.alasan_terkunci}<p class="notice">{detail.alasan_terkunci}</p>{/if}

          <h3>Barang ({f.baris?.length ?? 0})</h3>
          <ul class="pj-baris">
            {#each f.baris ?? [] as b}
              <li>
                <span>{b.nama}<small>{b.qty} {b.satuan} x {rupiah.format(b.harga)}{b.potongan ? `, potongan ${rupiah.format(b.potongan)}` : ''}</small></span>
                <strong>{rupiah.format(b.total)}</strong>
              </li>
            {/each}
          </ul>

          <dl class="pj-jumlah">
            {#if f.potongan}<div><dt>Bruto</dt><dd>{rupiah.format(f.bruto)}</dd></div><div><dt>Potongan</dt><dd>-{rupiah.format(f.potongan)}</dd></div>{/if}
            <div class="pj-total"><dt>Total</dt><dd>{rupiah.format(f.total)}</dd></div>
            {#if f.uang_bayar != null}<div><dt>Dibayar</dt><dd>{rupiah.format(f.uang_bayar)}</dd></div><div><dt>Kembalian</dt><dd>{rupiah.format(f.kembalian)}</dd></div>{/if}
            {#if f.jenis_bayar === 'KREDIT' && f.angsuran}<div><dt>Angsuran</dt><dd>{rupiah.format(f.angsuran)} x {f.tenor}</dd></div>{/if}
          </dl>

          <div class="pj-aksi">
            <button class="secondary" on:click={() => cetak = true}><ReceiptIcon size={18} aria-hidden="true"/>Lihat struk</button>
            {#if detail.versi && !detail.alasan_terkunci}
              <button class="secondary" disabled={sibuk} on:click={() => mode = 'edit'}><Pencil size={18} aria-hidden="true"/>Edit faktur</button>
              <button class="pj-bahaya" disabled={sibuk} on:click={() => {
                error = '';
                pembatalan = { alasan: '', key: crypto.randomUUID(), terkirim: null };
              }}><Ban size={18} aria-hidden="true"/>Batalkan</button>
            {/if}
          </div>
        {/if}
      </aside>
    {/if}
  </div>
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
      <div class="pj-aksi">
        <button type="button" class="secondary" disabled={sibuk} on:click={() => { pembatalan = null; error = ''; }}>Kembali</button>
        <button class="pj-bahaya pj-bahaya-penuh" disabled={sibuk || !pembatalan.alasan.trim()}>Konfirmasi pembatalan</button>
      </div>
    </form>
    </div>
  </div>
{/if}

<style>
  .pj-kembali, .pj-aksi button { display: inline-flex; align-items: center; gap: 8px; }
  .pj-sr { position: absolute; width: 1px; height: 1px; overflow: hidden; clip: rect(0 0 0 0); margin: 0; }

  .pj-filter { padding: 16px 18px; margin-bottom: 16px; }
  .pj-cari { display: flex; align-items: center; gap: 10px; color: #6d8073; }
  .pj-cari input { flex: 1; min-width: 0; }
  .pj-opsi { display: flex; flex-wrap: wrap; align-items: end; gap: 12px; margin-top: 12px; }
  .pj-opsi label, .pj-tanggal label { margin: 0; min-width: 130px; }
  .pj-chips { margin: 0; flex: 1 1 320px; }
  .pj-chips button { background: #f2f7ef; }
  .pj-tanggal { display: flex; flex-wrap: wrap; align-items: end; gap: 12px; margin-top: 12px; }

  .pj-body { display: grid; gap: 16px; align-items: start; }
  @media (min-width: 1024px) {
    .pj-body.pj-ada-detail { grid-template-columns: minmax(0, 1fr) 420px; }
    .pj-detail { position: sticky; top: 20px; max-height: calc(100vh - 40px); overflow: auto; }
  }
  @media (max-width: 1023px) {
    .pj-detail { position: fixed; inset: 0; z-index: 20; border-radius: 0; overflow: auto; padding-bottom: calc(24px + env(safe-area-inset-bottom)); }
  }

  .pj-daftar { padding: 0; overflow: hidden; }
  .pj-ringkas { display: flex; flex-wrap: wrap; justify-content: space-between; gap: 8px; margin: 0; padding: 14px 18px; font-size: .85rem; color: #6d8073; border-bottom: 1px solid #edf2ed; }
  .pj-ringkas strong { color: #147d37; font-variant-numeric: tabular-nums; margin-left: 6px; }
  .pj-tabel { overflow-x: auto; }
  table { width: 100%; border-collapse: collapse; font-size: .88rem; }
  th { position: sticky; top: 0; text-align: left; padding: 10px 14px; font-size: .74rem; color: #6d8073; font-weight: 700; background: #f7faf6; }
  td { padding: 11px 14px; white-space: nowrap; border-top: 1px solid #edf2ed; }
  tbody tr { cursor: pointer; transition: background-color .15s; }
  tbody tr:hover { background: #f4f9f2; }
  tr.pj-dipilih { background: #e9f4e8; box-shadow: inset 3px 0 0 #147d37; }
  tr.pj-batal td:not(:last-child) { color: #8b978f; }
  tr.pj-batal .pj-no { text-decoration: line-through; }
  .pj-no { font-weight: 700; color: #166a32; padding: 0; }
  .pj-no:focus-visible { outline: 2px solid #147d37; outline-offset: 3px; border-radius: 4px; }
  .pj-nama { max-width: 220px; overflow: hidden; text-overflow: ellipsis; }
  .pj-angka { text-align: right; font-variant-numeric: tabular-nums; }
  td.empty { white-space: normal; cursor: default; }

  .pj-tag { display: inline-block; border-radius: 99px; padding: 3px 10px; font-size: .74rem; font-weight: 700; background: #e7f5e5; color: #197b39; }
  .pj-tag.pj-kredit { background: #f4efda; color: #725b16; }
  .pj-tag.pj-tag-batal { background: #fceae7; color: #a32c25; }
  .pj-aktif { font-size: .8rem; color: #6d8073; }

  .pj-halaman { display: flex; justify-content: flex-end; align-items: center; gap: 12px; padding: 12px 18px; border-top: 1px solid #edf2ed; font-size: .85rem; }
  .pj-halaman button { padding: 9px 14px; }

  .pj-skeleton span, .pj-skeleton-blok span { display: block; height: 12px; border-radius: 6px; background: #e8efe6; animation: pj-denyut 1.2s ease-in-out infinite; }
  .pj-skeleton-blok { display: grid; gap: 14px; padding-top: 12px; }
  .pj-skeleton-blok span:nth-child(2n) { width: 70%; }
  @keyframes pj-denyut { 50% { opacity: .45; } }

  .pj-detail-kepala { display: flex; justify-content: space-between; align-items: start; gap: 12px; }
  .pj-detail-kepala h2 { font-size: 1.25rem; margin-bottom: 4px; }
  .pj-tags { display: flex; gap: 8px; margin: 14px 0; }
  .pj-pelanggan strong { display: block; }
  .pj-pelanggan small { color: #6d8073; margin-top: 2px; }
  .pj-detail h3 { margin: 20px 0 6px; font-size: .95rem; }
  .pj-baris { list-style: none; margin: 0; padding: 0; }
  .pj-baris li { display: flex; justify-content: space-between; gap: 12px; padding: 10px 0; font-size: .86rem; }
  .pj-baris li + li { border-top: 1px solid #edf2ed; }
  .pj-baris small { color: #6d8073; margin-top: 3px; }
  .pj-baris strong { font-variant-numeric: tabular-nums; }
  .pj-jumlah { margin: 10px 0 0; padding-top: 10px; border-top: 1px dashed #b8c8b9; font-size: .86rem; }
  .pj-jumlah div { display: flex; justify-content: space-between; padding: 4px 0; }
  .pj-jumlah dt { color: #6d8073; }
  .pj-jumlah dd { margin: 0; font-variant-numeric: tabular-nums; }
  .pj-jumlah .pj-total { font-size: 1.1rem; font-weight: 800; padding: 8px 0; }
  .pj-jumlah .pj-total dt { color: inherit; }
  .pj-jumlah .pj-total dd { color: #147d37; }
  .pj-aksi { display: flex; flex-wrap: wrap; gap: 10px; margin-top: 20px; }
  .pj-aksi button { padding: 11px 15px; border-radius: 10px; font-weight: 700; }
  .pj-bahaya { background: #fceae7; color: #a32c25; }
  .pj-bahaya:hover:not(:disabled) { background: #f8d6d0; }
  .pj-bahaya-penuh { background: #b3261e; color: white; }
  .pj-bahaya-penuh:hover:not(:disabled) { background: #8f1d17; }
  button:active:not(:disabled) { transform: scale(.98); }

  :global(.dark) .pj-chips button, :global(.dark) th { background: #1f362b; }
  :global(.dark) .pj-ringkas, :global(.dark) td, :global(.dark) .pj-halaman, :global(.dark) .pj-baris li + li { border-color: #2c4437; }
  :global(.dark) tbody tr:hover { background: #1c3127; }
  :global(.dark) tr.pj-dipilih { background: #20402f; }
  :global(.dark) .pj-no { color: #8fd8a3; }
  :global(.dark) .pj-ringkas, :global(.dark) th, :global(.dark) .pj-aktif, :global(.dark) .pj-baris small,
  :global(.dark) .pj-pelanggan small, :global(.dark) .pj-jumlah dt, :global(.dark) .pj-cari { color: #9fb5a7; }
  :global(.dark) .pj-ringkas strong, :global(.dark) .pj-jumlah .pj-total dd { color: #8fd8a3; }
  :global(.dark) .pj-tag { background: #23462f; color: #a7e3b5; }
  :global(.dark) .pj-tag.pj-kredit { background: #4a3f17; color: #f1dd9b; }
  :global(.dark) .pj-tag.pj-tag-batal, :global(.dark) .pj-bahaya { background: #4a201c; color: #f6b8b0; }
  :global(.dark) .pj-skeleton span, :global(.dark) .pj-skeleton-blok span { background: #24392e; }

  @media (prefers-reduced-motion: reduce) {
    .pj-skeleton span, .pj-skeleton-blok span { animation: none; }
    tbody tr { transition: none; }
    button:active:not(:disabled) { transform: none; }
  }
</style>
