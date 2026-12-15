<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import Plus from '@lucide/svelte/icons/plus';
  import Minus from '@lucide/svelte/icons/minus';
  import Search from '@lucide/svelte/icons/search';
  import ShoppingCart from '@lucide/svelte/icons/shopping-cart';
  import { cocokScan, kembalian, nominalCepat } from './kasir';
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
  let cariEl: HTMLInputElement;
  let keranjangTerbuka = false;
  $: jumlahItem = cart.length;
  $: kembali = kembalian(cash, estimate);
  $: pilihanUang = nominalCepat(estimate);
  $: bisaBayar = !busy && !pending && cart.length > 0;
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
  onMount(() => { if (matchMedia('(pointer: fine)').matches) cariEl?.focus(); });
  onDestroy(() => controls?.stop());
  /** Enter di kotak cari: barcode yang cocok persis langsung masuk keranjang, selain itu tampilkan hasil. */
  async function cariAtauScan() {
    const kode = search.trim();
    const lokal = cocokScan(products, kode);
    if (lokal && !pending) { add(lokal); search = ''; cariEl?.focus(); return; }
    await load();
    const hasil = cocokScan(products, kode);
    if (hasil && !pending) { add(hasil); search = ''; await load(); cariEl?.focus(); }
  }
  function ubahQty(line: Line, d: number) {
    line.qty = Math.min(1000, Math.max(1, Math.round((Number(line.qty) + d) * 100) / 100));
    cart = [...cart];
  }
  function tombol(e: KeyboardEvent) {
    if (showCustomer || konfirmasi || invoice) return;
    const t = e.target as HTMLElement;
    const mengetik = t.tagName === 'INPUT' || t.tagName === 'TEXTAREA' || t.tagName === 'SELECT';
    if (e.key === 'F2' || (e.key === '/' && !mengetik)) { e.preventDefault(); cariEl?.focus(); cariEl?.select(); }
    else if (e.key === 'F9' && bisaBayar) { e.preventDefault(); void pay(); }
  }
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
<svelte:window on:keydown={tombol}/>

{#if demo}<div class="notice">MODE DEMO: belanja anggota hanya simulasi dan tidak tersimpan.</div>{/if}
{#if pending}
  <div class="notice"><strong>Checkout belum selesai.</strong> Pulihkan transaksi sebelum memulai checkout baru.
    <button on:click={() => pay(true)} disabled={busy}>Pulihkan checkout</button></div>
{/if}
{#if error}<div class="error" role="alert">{error}</div>{/if}

<div class="shop-layout kasir">
  <section aria-label="Katalog produk">
    <form class="kasir-cari" on:submit|preventDefault={cariAtauScan}>
      <Search size={18} aria-hidden="true"/>
      <input bind:this={cariEl} aria-label="Cari barang atau scan barcode" bind:value={search}
        placeholder="Scan barcode atau ketik nama barang" autocomplete="off"/>
      <button class="secondary">Cari<kbd>F2</kbd></button>
    </form>
    <div class="chips">
      <button class:active={!category} on:click={() => { category = ''; load(); }}>Semua</button>
      {#each categories as c}<button class:active={category === c.id} on:click={() => { category = c.id; load(); }}>{c.nama}</button>{/each}
    </div>
    <p class="muted kasir-jumlah">{products.length} produk{more ? ' (ada lagi)' : ''}</p>

    <div class="product-grid">
      {#each products as p (p.id)}
        <button class="product" on:click={() => add(p)} disabled={!!pending}>
          <span class="product-art">
            {#if p.foto}<Photo path={'/produk/' + p.id + '/foto'} alt={p.nama} fallback={p.nama.slice(0, 2).toUpperCase()}/>{:else}{p.nama.slice(0, 2).toUpperCase()}{/if}
          </span>
          <span class="product-category">{p.kategori || 'PRODUK'}</span>
          <strong>{p.nama}</strong>
          <span class="muted">{p.satuan}
            {#if p.stok != null}{#if p.stok <= 0}<span class="kasir-stok kasir-habis">Stok habis</span>{:else if p.stok <= 5}<span class="kasir-stok">Sisa {p.stok}</span>{:else}, stok {p.stok}{/if}{/if}
          </span>
          <span class="product-price">{rp(p.harga)}<span class="kasir-tambah" aria-hidden="true"><Plus size={16}/></span></span>
        </button>
      {/each}
    </div>
    {#if loading}<p class="muted">Memuat produk...</p>{:else if !products.length}<p class="empty">Tidak ada produk ditemukan. Periksa barcode atau kata kunci.</p>{/if}
    {#if more}<button class="secondary wide" on:click={() => load(true)}>Muat lebih banyak</button>{/if}
  </section>

  {#if keranjangTerbuka}<button class="kasir-scrim" aria-label="Tutup keranjang" on:click={() => keranjangTerbuka = false}></button>{/if}
  <aside class="cart panel" class:kasir-terbuka={keranjangTerbuka} aria-label="Keranjang">
    <div class="section-heading">
      <div><p class="eyebrow">{koreksi ? koreksi.faktur.no_transaksi : 'TRANSAKSI BARU'}</p><h2>Keranjang</h2></div>
      <span class="badge">{jumlahItem}</span>
      <button class="icon kasir-tutup" aria-label="Tutup keranjang" on:click={() => keranjangTerbuka = false}><X size={20} aria-hidden="true"/></button>
    </div>

    {#if !cart.length}<div class="empty cart-empty">Keranjang masih kosong.<br/>Scan barcode atau pilih produk.</div>{/if}
    {#each cart as line}
      <div class="cart-line kasir-line">
        <div class="kasir-line-info">
          <strong>{line.product.nama}</strong>
          <small>{rp(infoSatuan(line).harga)} / {infoSatuan(line).satuan}</small>
          {#if line.product.satuan_lain?.length}
            <select aria-label={'Satuan ' + line.product.nama} bind:value={line.satuan} disabled={!!pending}>
              <option value={undefined}>{line.product.satuan}</option>
              {#each line.product.satuan_lain as s}<option value={s.satuan}>{s.satuan} (isi {s.isi})</option>{/each}
            </select>
          {/if}
        </div>
        <div class="kasir-line-aksi">
          <strong class="kasir-subtotal">{rp(Math.round(infoSatuan(line).harga * line.qty))}</strong>
          <div class="kasir-stepper">
            <button aria-label={'Kurangi ' + line.product.nama} on:click={() => ubahQty(line, -1)} disabled={!!pending || line.qty <= 1}><Minus size={16} aria-hidden="true"/></button>
            <input type="number" min="0.01" max="1000" step="0.01" aria-label={'Jumlah ' + line.product.nama} bind:value={line.qty} disabled={!!pending}/>
            <button aria-label={'Tambah ' + line.product.nama} on:click={() => ubahQty(line, 1)} disabled={!!pending || line.qty >= 1000}><Plus size={16} aria-hidden="true"/></button>
          </div>
          <button class="icon kasir-hapus" aria-label={'Hapus ' + line.product.nama} on:click={() => cart = cart.filter(x => x !== line)} disabled={!!pending}><X size={18} aria-hidden="true"/></button>
        </div>
      </div>
    {/each}

    {#if user.role !== 'ANGGOTA'}
      <div class="divider"></div>
      <span class="label">Pelanggan</span>
      <button class="select-customer" on:click={() => { showCustomer = true; findCustomers(); findNonMembers(); }} disabled={!!pending}>
        <span>{pelangganPos?.nama || selected?.nama || 'Pelanggan umum'}</span><span>Ubah <ChevronRight size={16} class="chev" aria-hidden="true"/></span>
      </button>
    {/if}

    <div class="divider"></div>
    <div class="receipt-line kasir-total"><span>Perkiraan total</span><strong>{rp(estimate)}</strong></div>
    <small class="muted">Total akhir dan potongan dihitung server.</small>

    {#if pelangganPos}
      <label>Metode bayar
        <select bind:value={kreditNonanggota} disabled={!!pending}><option value={false}>Tunai</option><option value={true} disabled={pelangganPos.limit_kredit <= 0}>Kredit</option></select>
      </label>
    {/if}
    {#if isCash}
      <label>Uang diterima (Rp)<input type="number" min="0" step="1" inputmode="numeric" bind:value={cash} disabled={!!pending} placeholder="0"/></label>
      {#if pilihanUang.length}
        <div class="kasir-uang" role="group" aria-label="Uang diterima cepat">
          {#each pilihanUang as n, i}<button type="button" class:active={Number(cash) === n} on:click={() => cash = String(n)} disabled={!!pending}>{i === 0 ? 'Uang pas' : rp(n)}</button>{/each}
        </div>
      {/if}
      {#if kembali !== null && cart.length}
        <div class="receipt-line kasir-kembali" class:kasir-kurang={kembali < 0}><span>{kembali < 0 ? 'Uang kurang' : 'Kembalian (perkiraan)'}</span><strong>{rp(Math.abs(kembali))}</strong></div>
      {/if}
    {:else}
      <label>Tenor (bulan)<input type="number" min="1" max="12" step="1" bind:value={tenor} disabled={!!pending}/></label>
    {/if}
    {#if koreksi}
      <label>Alasan koreksi<textarea bind:value={alasan} maxlength="250" rows="2" required></textarea></label>
    {/if}
    <button class="primary wide kasir-bayar" on:click={() => pay()} disabled={!bisaBayar}>
      {busy ? 'Memproses...' : koreksi ? 'Tinjau koreksi' : isCash ? 'Bayar tunai' : 'Bayar kredit'}<kbd>F9</kbd>
    </button>
  </aside>
</div>

<div class="kasir-bar" aria-hidden={keranjangTerbuka}>
  <span><strong>{rp(estimate)}</strong><small>{jumlahItem} barang</small></span>
  <button class="primary" on:click={() => keranjangTerbuka = true}><ShoppingCart size={18} aria-hidden="true"/>Keranjang</button>
</div>

{#if showCustomer}
  <div class="overlay"><div class="modal" role="dialog" aria-modal="true" aria-labelledby="judul-pelanggan">
    <div class="row"><h2 id="judul-pelanggan">Pilih pelanggan</h2>
      <button aria-label="Tutup" class="icon" on:click={() => { showCustomer = false; controls?.stop(); scan = false; }}><X size={20} aria-hidden="true"/></button></div>
    <button class="secondary wide" on:click={() => pilihPembeli(null)}>Pelanggan umum</button>
    <form class="search" on:submit|preventDefault={() => findCustomers()}><input aria-label="Cari pelanggan" bind:value={customerSearch} placeholder="Cari nama atau NIK"/><button>Cari</button></form>
    <button class="secondary wide" on:click={startScan}>Scan QR kartu anggota</button>
    {#if scan}
      <video bind:this={video} class="scanner" muted playsinline></video>
      {#if scanError}<p class="error">{scanError}</p>{/if}
      <button on:click={() => { controls?.stop(); scan = false; }}>Tutup kamera</button>
    {/if}
    {#if error}<div class="error">{error}</div>{/if}
    <h3>Anggota</h3>
    <div class="scroll-list">
      {#each customers.filter(c => !c.tunai) as c}<button class="list-button" on:click={() => pilihPembeli(c)}><strong>{c.nama}</strong><small>{c.nik}, {c.unit_nama}</small></button>{/each}
      {#if customerMore}<button class="secondary wide" on:click={() => findCustomers(true)}>Muat lebih banyak</button>{/if}
    </div>
    <h3>Nonanggota</h3>
    <div class="scroll-list">
      {#each nonanggota.filter(c => !customerSearch.trim() || c.nama.toLowerCase().includes(customerSearch.trim().toLowerCase())) as c}
        <button class="list-button" on:click={() => pilihPembeli(null, c)}><strong>{c.nama}</strong><small>{c.unit_kerja}</small></button>
      {:else}<p class="muted">Tidak ada nonanggota ditemukan.</p>{/each}
    </div>
  </div></div>
{/if}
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

<style>
  .kasir-cari { display: flex; align-items: center; gap: 10px; margin: 0 0 4px; color: #6d8073; }
  .kasir-cari input { flex: 1; min-width: 0; font-size: 1rem; }
  .kasir-cari button, .kasir-bayar, .kasir-bar button { display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
  kbd { font: 600 .68rem/1 inherit; padding: 3px 5px; border-radius: 5px; background: #ffffff38; border: 1px solid currentColor; opacity: .7; }
  .kasir-jumlah { margin: -6px 0 12px; }
  .kasir-stok { display: inline-block; margin-left: 4px; padding: 1px 7px; border-radius: 99px; background: #f4efda; color: #725b16; font-size: .7rem; font-weight: 700; }
  .kasir-stok.kasir-habis { background: #fceae7; color: #a32c25; }
  .kasir-tambah { display: grid; place-items: center; width: 26px; height: 26px; border-radius: 99px; background: #e9f4e8; }

  .kasir-line { align-items: flex-start; }
  .kasir-line-info { min-width: 0; }
  .kasir-line-info select { margin-top: 6px; padding: 6px 8px; }
  .kasir-line-aksi { display: grid; grid-template-columns: auto auto; justify-items: end; align-items: center; gap: 6px 4px; }
  .kasir-subtotal { grid-column: 1 / -1; font-variant-numeric: tabular-nums; }
  .kasir-stepper { display: flex; align-items: center; border: 1px solid #dce6de; border-radius: 10px; overflow: hidden; }
  .kasir-stepper button { display: grid; place-items: center; width: 32px; height: 34px; color: #166a32; }
  .kasir-stepper button:hover:not(:disabled) { background: #e9f4e8; }
  .kasir-stepper input { width: 58px; padding: 6px 2px; border: 0; border-radius: 0; text-align: center; background: transparent; -moz-appearance: textfield; appearance: textfield; }
  .kasir-stepper input::-webkit-inner-spin-button, .kasir-stepper input::-webkit-outer-spin-button { -webkit-appearance: none; margin: 0; }
  .kasir-hapus { color: #a32c25; padding: 6px; }

  .kasir-total strong { font-size: 1.35rem; color: #147d37; font-variant-numeric: tabular-nums; }
  .kasir-uang { display: flex; flex-wrap: wrap; gap: 8px; margin: -6px 0 12px; }
  .kasir-uang button { padding: 8px 12px; border-radius: 99px; background: #e9f4e8; color: #166a32; font-size: .8rem; font-weight: 700; }
  .kasir-uang button.active { background: #147d37; color: white; }
  .kasir-kembali { margin-bottom: 12px; padding: 12px 14px; border-radius: 10px; background: #e9f4e8; }
  .kasir-kembali strong { font-size: 1.1rem; font-variant-numeric: tabular-nums; }
  .kasir-kembali.kasir-kurang { background: #fceae7; color: #a32c25; }
  .kasir-bayar { padding: 15px; font-size: 1rem; }

  .kasir-bar, .kasir-scrim, .kasir-tutup { display: none; }
  button:active:not(:disabled) { transform: scale(.98); }

  @media (max-width: 950px) {
    .kasir { padding-bottom: 84px; }
    .kasir-bar { display: flex; position: fixed; left: 0; right: 0; bottom: 0; z-index: 15; align-items: center; justify-content: space-between; gap: 12px;
      padding: 10px 16px calc(10px + env(safe-area-inset-bottom)); background: white; box-shadow: 0 -5px 25px #00250b14; }
    .kasir-bar strong { display: block; font-size: 1.15rem; color: #147d37; font-variant-numeric: tabular-nums; }
    .kasir-bar small { color: #6d8073; }
    .kasir-bar button { padding: 12px 18px; border-radius: 10px; }
    .cart { display: none; }
    .cart.kasir-terbuka { display: block; position: fixed; left: 0; right: 0; bottom: 0; z-index: 25; max-height: 88vh; overflow: auto;
      border-radius: 18px 18px 0 0; padding-bottom: calc(24px + env(safe-area-inset-bottom)); }
    .kasir-scrim { display: block; position: fixed; inset: 0; z-index: 24; background: #071f13a8; }
    .kasir-tutup { display: grid; }
    kbd { display: none; }
  }
  @media (max-width: 650px) {
    .kasir-bar { bottom: calc(60px + env(safe-area-inset-bottom)); padding-bottom: 10px; }
    .kasir { padding-bottom: 150px; }
  }

  :global(.dark) .kasir-bar { background: #172a21; }
  :global(.dark) .kasir-bar small, :global(.dark) .kasir-cari { color: #9fb5a7; }
  :global(.dark) .kasir-bar strong, :global(.dark) .kasir-total strong { color: #8fd8a3; }
  :global(.dark) .kasir-tambah, :global(.dark) .kasir-uang button, :global(.dark) .kasir-kembali { background: #23462f; color: #a7e3b5; }
  :global(.dark) .kasir-uang button.active { background: #147d37; color: white; }
  :global(.dark) .kasir-stepper { border-color: #3e5748; }
  :global(.dark) .kasir-stepper button { color: #a7e3b5; }
  :global(.dark) .kasir-stepper button:hover:not(:disabled) { background: #23462f; }
  :global(.dark) .kasir-stok { background: #4a3f17; color: #f1dd9b; }
  :global(.dark) .kasir-stok.kasir-habis, :global(.dark) .kasir-kembali.kasir-kurang { background: #4a201c; color: #f6b8b0; }
  :global(.dark) .kasir-hapus { color: #f6b8b0; }

  @media (prefers-reduced-motion: reduce) {
    button:active:not(:disabled) { transform: none; }
  }
</style>
