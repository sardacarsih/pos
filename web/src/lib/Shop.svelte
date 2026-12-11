<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import { onMount, onDestroy } from 'svelte';
  import { BrowserQRCodeReader } from '@zxing/browser';
  import { api, query } from './api';
  import { readDraft, saveDraft, submitDraft } from './checkout';
  import type { User, Product, Line, Draft, Data } from './types';
  import Receipt from './Receipt.svelte';
  import Photo from './Photo.svelte';
  import { infoSatuan, satuanKirim } from './satuan';
  export let user: User;
  export let koreksi: { faktur: Data; versi: string; pelanggan_pos_id?: number } | null = null;
  export let selesaiKoreksi: () => void = () => {};
  let alasan = '';
  let konfirmasi: { path: string; key: string; body: Data; total: number } | null = null;
  let products: Product[] = [], categories: Data[] = [], cart: Line[] = [], customers: Data[] = [];
  let search = '', category = '', customerSearch = '', selected: Data | null = null, cash = '', tenor = 1, page = 1, more = false;
  let loading = false, busy = false, error = '', invoice: Data | null = null, pending: Draft | null = null, showCustomer = false, scan = false, video: HTMLVideoElement, customerPage = 1, customerMore = false;
  let nonanggota: Data[] = [], pelangganPos: Data | null = null, kreditNonanggota = false;
  let controls: { stop(): void } | null = null, scanError = '', demo = false;
  const rp = (n: number) => new Intl.NumberFormat('id-ID', { style: 'currency', currency: 'IDR', maximumFractionDigits: 0 }).format(n || 0);
  $: estimate = cart.reduce((sum, line) => sum + Math.round(infoSatuan(line).harga * line.qty), 0);
  $: isCash = user.role !== 'ANGGOTA' && (pelangganPos ? !kreditNonanggota : !selected || selected.tunai || selected.nik === user.default_nik);
  onMount(async () => { if (koreksi) {
    const f = koreksi.faktur;
    cart = f.baris.map((b: Data) => ({
      product: { id: b.product_id, kode: b.kode, barcode: b.barcode, nama: b.nama,
        satuan: b.satuan, harga: b.harga, stok: null, kategori_id: '', kategori: '', foto: null },
      qty: b.qty
    }));
    tenor = f.tenor;
    if (koreksi.pelanggan_pos_id) {
      pelangganPos = { id: koreksi.pelanggan_pos_id, nama: f.nama_pelanggan, limit_kredit: 1 };
      kreditNonanggota = f.jenis_bayar === 'KREDIT';
    } else if (f.nik && f.nik !== user.default_nik) {
      selected = { nik: f.nik, nama: f.nama_pelanggan };
    }
  } else { pending = readDraft(user); }
  try { categories = await api('/kategori'); if (user.role === 'ANGGOTA') demo = (await api<Data>('/saya/dashboard')).belanja_demo; } catch (e) { error = String((e as Error).message); } await load(); });
  onDestroy(() => controls?.stop());
  async function load(next = false) { loading = true; error = ''; try { const p = next ? page + 1 : 1; const data = await api<Data>('/barang' + query({ q: search.trim(), kategori: category, page: p, size: 30 })); products = next ? [...products, ...data.items] : data.items; if (koreksi) muatSatuanKoreksi(products); page = p; more = data.ada_lagi; } catch (e) { error = (e as Error).message; } finally { loading = false; } }
  function add(p: Product) {
    const found = cart.find(x => x.product.id === p.id && (!koreksi || infoSatuan(x).satuan === p.satuan));
    if (found) found.qty = Math.min(1000, found.qty + 1);
    else cart.push({ product: p, qty: 1 });
    cart = [...cart];
  }
  function muatSatuanKoreksi(katalog: Product[]) {
    cart = cart.map(line => {
      const p = katalog.find(product => product.id === line.product.id);
      if (!p) return line;
      const satuanDasar = { satuan: p.satuan, harga: p.harga, isi: 1, barcode: p.barcode };
      return { ...line, product: { ...line.product, satuan_lain: [satuanDasar, ...(p.satuan_lain ?? [])]
        .filter(s => s.satuan !== line.product.satuan) } };
    });
  }
  async function findCustomers(next = false) { try { const p = next ? customerPage + 1 : 1; const result = await api<Data>('/pelanggan' + query({ q: customerSearch, page: p, size: 100 })); customers = next ? [...customers, ...result.items] : result.items; customerPage = p; customerMore = result.ada_lagi; } catch (e) { error = (e as Error).message; } }
  async function findNonMembers() {
    try { nonanggota = (await api<Data[]>('/pelanggan-pos/nonanggota')).filter(p => p.aktif); }
    catch (e) { error = (e as Error).message; }
  }
  function pilihPembeli(anggota: Data | null, nonanggota: Data | null = null) {
    selected = anggota;
    pelangganPos = nonanggota;
    kreditNonanggota = false;
    controls?.stop();
    scan = false;
    showCustomer = false;
  }
  async function startScan() { scan = true; scanError = ''; try { await new Promise(r => setTimeout(r, 0)); const reader = new BrowserQRCodeReader(); controls = await reader.decodeFromVideoDevice(undefined, video, async (result) => { if (!result) return; controls?.stop(); scan = false; try { pilihPembeli(await api('/pelanggan/by-nik/' + encodeURIComponent(result.getText().trim()))); } catch (e) { error = (e as Error).message; } }); } catch { scanError = 'Kamera tidak tersedia atau izin ditolak. Masukkan NIK melalui pencarian.'; } }
  async function pay(retry = false) { if (busy) return; error = ''; if (!navigator.onLine) { error = 'Tidak ada koneksi. Checkout memerlukan koneksi internet.'; return; }
    if (!retry && (!cart.length || cart.some(l => !Number.isFinite(l.qty) || l.qty <= 0 || l.qty > 1000 || Math.abs(Math.round(l.qty * 100) - l.qty * 100) > 1e-7))) { error = 'Jumlah harus antara 0,01 dan 1000, maksimal dua angka desimal.'; return; }
    if (!retry && isCash && (!cash || Number(cash) < 0 || !Number.isInteger(Number(cash)))) { error = 'Masukkan uang bayar dalam rupiah.'; return; }
    if (koreksi) {
      await tinjauKoreksi(koreksi);
      return;
    }
    busy = true; try { let draft = retry ? pending : null; if (!draft) { draft = { key: crypto.randomUUID(), userId: user.id, role: user.role, nik: user.role === 'ANGGOTA' || pelangganPos ? '' : selected?.nik || user.default_nik, ...(pelangganPos ? { pelanggan_pos_id: pelangganPos.id, metode_bayar: isCash ? 'TUNAI' : 'KREDIT' } : {}), tenor: Number(tenor), ...(isCash ? { uang_bayar: Number(cash) } : {}), baris: cart.map(l => ({ product_id: l.product.id, qty: Number(l.qty), ...(satuanKirim(l) ? { satuan: satuanKirim(l) } : {}) })) }; saveDraft(user, draft); pending = draft; } invoice = await submitDraft(user, draft); pending = null; cart = []; cash = ''; } catch (e) { pending = readDraft(user); error = (e as Error).message; } finally { busy = false; } }

  async function tinjauKoreksi(data: NonNullable<typeof koreksi>) {
    if (!alasan.trim()) { error = 'Masukkan alasan koreksi.'; return; }
    const path = '/admin/faktur/' + encodeURIComponent(data.faktur.no_transaksi);
    const key = crypto.randomUUID();
    const body = {
      versi: data.versi,
      alasan: alasan.trim(),
      faktur: {
        no_transaksi: data.faktur.no_transaksi,
        nik: pelangganPos ? '' : selected?.nik || user.default_nik,
        pelanggan_pos_id: pelangganPos?.id,
        metode_bayar: pelangganPos ? (isCash ? 'TUNAI' : 'KREDIT') : undefined,
        tenor,
        uang_bayar: isCash ? Number(cash) : undefined,
        baris: cart.map(l => ({
          product_id: l.product.id,
          satuan: infoSatuan(l).satuan,
          qty: Number(l.qty)
        }))
      }
    };
    busy = true;
    try {
      const result = await api<{ faktur: Data }>(path + '/preview', {
        method: 'POST', headers: { 'Idempotency-Key': key }, body
      });
      konfirmasi = { path, key, body: { ...body, total_dikonfirmasi: result.faktur.total }, total: result.faktur.total };
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }

  async function simpanKoreksi() {
    if (!konfirmasi || busy) return;
    const { path, key, body } = konfirmasi;
    busy = true;
    error = '';
    try {
      await api(path, { method: 'PATCH', headers: { 'Idempotency-Key': key }, body });
      selesaiKoreksi();
    } catch (e) {
      error = (e as Error).message;
    } finally {
      busy = false;
    }
  }
</script>
{#if demo}<div class="notice">MODE DEMO · Belanja anggota hanya simulasi dan tidak tersimpan.</div>{/if}
{#if pending}<div class="notice"><strong>Checkout belum selesai.</strong> Pulihkan transaksi sebelum memulai checkout baru. <button on:click={() => pay(true)} disabled={busy}>Pulihkan checkout</button></div>{/if}
{#if error}<div class="error" role="alert">{error}</div>{/if}
<div class="shop-layout"><section><div class="section-heading"><div><p class="eyebrow">KATALOG PRODUK</p><h2>Pilih barang</h2></div><span class="muted">{products.length} produk</span></div>
<form class="search" on:submit|preventDefault={() => load()}><input aria-label="Cari barang atau barcode" bind:value={search} placeholder="Cari nama atau barcode..."/><button class="secondary">Cari</button></form>
<div class="chips"><button class:active={!category} on:click={() => {category = ''; load();}}>Semua</button>{#each categories as c}<button class:active={category === c.id} on:click={() => {category = c.id; load();}}>{c.nama}</button>{/each}</div>
<div class="product-grid">{#each products as p}<button class="product" on:click={() => add(p)} disabled={!!pending}><span class="product-art">{#if p.foto}<Photo path={'/produk/' + p.id + '/foto'} alt={p.nama} fallback={p.nama.slice(0,2).toUpperCase()}/>{:else}{p.nama.slice(0,2).toUpperCase()}{/if}</span><span class="product-category">{p.kategori || 'PRODUK'}</span><strong>{p.nama}</strong><span class="muted">{p.satuan} {p.stok != null ? `· Stok ${p.stok}` : ''}</span><span class="product-price">{rp(p.harga)} <b>＋</b></span></button>{/each}</div>
{#if loading}<p class="muted">Memuat produk…</p>{:else if !products.length}<p class="empty">Tidak ada produk ditemukan.</p>{/if}{#if more}<button class="secondary wide" on:click={() => load(true)}>Muat lebih banyak</button>{/if}</section>
<aside class="cart panel"><div class="section-heading"><div><p class="eyebrow">{koreksi ? koreksi.faktur.no_transaksi : 'TRANSAKSI BARU'}</p><h2>Keranjang</h2></div><span class="badge">{cart.length}</span></div>
{#if !cart.length}<div class="empty cart-empty">Keranjang masih kosong.<br/>Pilih produk untuk memulai.</div>{/if}
{#each cart as line}<div class="cart-line"><div><strong>{line.product.nama}</strong><small>{rp(infoSatuan(line).harga)} / {infoSatuan(line).satuan}</small>{#if line.product.satuan_lain?.length}<select aria-label={'Satuan ' + line.product.nama} bind:value={line.satuan} disabled={!!pending}><option value={undefined}>{line.product.satuan}</option>{#each line.product.satuan_lain as s}<option value={s.satuan}>{s.satuan} (isi {s.isi})</option>{/each}</select>{/if}</div><div class="qty"><input type="number" min="0.01" max="1000" step="0.01" aria-label={'Jumlah ' + line.product.nama} bind:value={line.qty} disabled={!!pending}/><button class="icon" aria-label="Hapus" on:click={() => cart = cart.filter(x => x !== line)} disabled={!!pending}><X size={20} aria-hidden="true"/></button></div></div>{/each}
{#if user.role !== 'ANGGOTA'}<div class="divider"></div><span class="label">Pelanggan</span><button class="select-customer" on:click={() => {showCustomer = true; findCustomers(); findNonMembers();}} disabled={!!pending}><span>{pelangganPos?.nama || selected?.nama || 'Pelanggan umum'}</span><span>Ubah <ChevronRight size={16} class="chev" aria-hidden="true"/></span></button>{/if}
<div class="divider"></div><div class="receipt-line"><span>Perkiraan total</span><strong>{rp(estimate)}</strong></div><small class="muted">Total akhir dan potongan dihitung server.</small>
{#if pelangganPos}<label>Metode bayar<select bind:value={kreditNonanggota} disabled={!!pending}><option value={false}>Tunai</option><option value={true} disabled={pelangganPos.limit_kredit <= 0}>Kredit</option></select></label>{/if}
{#if isCash}<label>Uang bayar (Rp)<input type="number" min="0" step="1" bind:value={cash} disabled={!!pending} placeholder="0"/></label>{:else}<label>Tenor (bulan)<input type="number" min="1" max="12" step="1" bind:value={tenor} disabled={!!pending}/></label>{/if}
{#if koreksi}
  <label>Alasan koreksi<textarea bind:value={alasan} maxlength="250" rows="2" required></textarea></label>
{/if}
<button class="primary wide" on:click={() => pay()} disabled={busy || !!pending || !cart.length}>{busy ? 'Memproses…' : koreksi ? 'Tinjau koreksi' : isCash ? 'Bayar tunai' : 'Bayar kredit'}</button></aside></div>
{#if showCustomer}<div class="overlay"><section class="modal"><div class="row"><h2>Pilih pelanggan</h2><button aria-label="Tutup" class="icon" on:click={() => {showCustomer = false; controls?.stop(); scan = false;}}><X size={20} aria-hidden="true"/></button></div><button class="secondary wide" on:click={() => pilihPembeli(null)}>Pelanggan umum</button><form class="search" on:submit|preventDefault={() => findCustomers()}><input bind:value={customerSearch} placeholder="Cari nama atau NIK"/><button>Cari</button></form><button class="secondary wide" on:click={startScan}>Scan QR kartu anggota</button>{#if scan}<video bind:this={video} class="scanner" muted playsinline></video>{#if scanError}<p class="error">{scanError}</p>{/if}<button on:click={() => { controls?.stop(); scan = false; }}>Tutup kamera</button>{/if}{#if error}<div class="error">{error}</div>{/if}<h3>Anggota</h3><div class="scroll-list">{#each customers.filter(c => !c.tunai) as c}<button class="list-button" on:click={() => pilihPembeli(c)}><strong>{c.nama}</strong><small>{c.nik} · {c.unit_nama}</small></button>{/each}{#if customerMore}<button class="secondary wide" on:click={() => findCustomers(true)}>Muat lebih banyak</button>{/if}</div><h3>Nonanggota</h3>
<div class="scroll-list">{#each nonanggota.filter(c => !customerSearch.trim() || c.nama.toLowerCase().includes(customerSearch.trim().toLowerCase())) as c}
<button class="list-button" on:click={() => pilihPembeli(null, c)}><strong>{c.nama}</strong><small>{c.unit_kerja}</small></button>
{:else}<p class="muted">Tidak ada nonanggota ditemukan.</p>{/each}</div></section></div>{/if}
{#if invoice}<Receipt {invoice} close={() => invoice = null}/>{/if}

{#if konfirmasi && koreksi}
  <div class="overlay">
    <div class="modal" role="dialog" aria-modal="true" aria-label="Konfirmasi koreksi">
      <h2>Konfirmasi koreksi {koreksi.faktur.no_transaksi}</h2>
      <div class="receipt-line"><span>Total lama</span><strong>{rp(koreksi.faktur.total)}</strong></div>
      <div class="receipt-line"><span>Total baru</span><strong>{rp(konfirmasi.total)}</strong></div>
      {#if error}<div class="error" role="alert">{error}</div>{/if}
      <div class="row">
        <button class="secondary" disabled={busy} on:click={() => { konfirmasi = null; error = ''; }}>Kembali</button>
        <button class="primary" disabled={busy} on:click={simpanKoreksi}>Simpan koreksi</button>
      </div>
    </div>
  </div>
{/if}
