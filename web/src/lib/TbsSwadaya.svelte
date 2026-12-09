<script lang="ts">
  import { tick } from 'svelte';
  import X from '@lucide/svelte/icons/x';
  import Banknote from '@lucide/svelte/icons/banknote';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Plus from '@lucide/svelte/icons/plus';
  import Printer from '@lucide/svelte/icons/printer';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import IconButton from './IconButton.svelte';
  import { api, ApiError, query } from './api';
  import { rpBeli } from './pembelian';
  import NotaTbs from './NotaTbs.svelte';
  import { angka, hitungGrading, RIPE, type Aturan, type Nota, type Petani } from './tbs';
  import type { User } from './types';
  import './pembelian.css';

  export let user: User;

  const KEBUN = 'KOPERASI KUSUMA LESTARI';
  const tabs = [
    { id: 'nota', label: 'Nota TBS' },
    { id: 'bayar', label: 'Pembayaran KAS' },
    { id: 'petani', label: 'Petani' },
    { id: 'aturan', label: 'Aturan grading' },
  ] as const;
  type Tab = (typeof tabs)[number]['id'];
  let tab: Tab = 'nota';

  function tombolTab(event: KeyboardEvent, index: number) {
    const arah = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0;
    if (!arah) return;
    event.preventDefault();
    tab = tabs[(index + arah + tabs.length) % tabs.length].id;
    document.getElementById(`tbs-tab-${tab}`)?.focus();
  }

  const hariIni = () => { const d = new Date(); return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10); };
  const awalBulan = () => hariIni().slice(0, 8) + '01';

  let galat = '', pesan = '', sibuk = false;
  let petani: Petani[] = [];
  let aturan: Aturan[] = [];
  // Salinan untuk tab Aturan: pratinjau nota tetap memakai aturan tersimpan (yang dipakai server).
  let aturanEdit: Aturan[] = [];
  const kunciAturan = ['ambang', 'faktor', 'pembulatan', 'toleransi'] as const;
  $: aturanBerubah = aturanEdit.some((a, i) => kunciAturan.some(k => a[k] !== aturan[i]?.[k]));
  $: petaniAktif = petani.filter(p => p.aktif);

  async function jalan(f: () => Promise<void>) {
    if (sibuk) return;
    sibuk = true; galat = ''; pesan = '';
    try { await f(); } catch (e) { galat = (e as Error).message; } finally { sibuk = false; }
  }
  const opsi = (o: NonNullable<Parameters<typeof api>[1]> = {}) => ({ ...o, userId: user.id });

  async function muatMaster() {
    petani = (await api<{ petani: Petani[] }>('/admin/tbs/petani', opsi())).petani;
    aturan = (await api<{ aturan: Aturan[] }>('/admin/tbs/aturan', opsi())).aturan;
    aturanEdit = aturan.map(a => ({ ...a }));
    akunKas = (await api<{ akun: AkunKas[] }>('/kas/akun', opsi())).akun.filter(a => a.jenis === 'KAS' && a.aktif);
    if (akunTbs && !akunKas.some(a => a.id === akunTbs)) akunTbs = '';
  }

  // ---------- Nota ----------
  let dari = awalBulan(), sampai = hariIni(), filterPetani: number | '' = '', filterStatus = '';
  let daftar: Nota[] = [];
  type Form = { id?: number; petani_id: number | ''; kebun: string; disivi: string; tanggal: string; jam: string; driver: string;
    no_kendaraan: string; sampel: number; janjang_tiket: number | undefined; tbs_kg: number | undefined; harga: number | undefined; janjang: Record<number, number> };
  let form: Form | null = null;
  let kunci = crypto.randomUUID();
  let lihat: Nota | null = null;

  $: pratinjau = form ? hitungGrading(aturan, form.sampel, form.janjang_tiket ?? 0, form.tbs_kg ?? 0, form.harga ?? 0, form.janjang) : null;

  async function muatNota() {
    daftar = (await api<{ nota: Nota[] }>('/admin/tbs/nota' + query({ dari, sampai, petani: filterPetani, status: filterStatus }), opsi())).nota;
  }

  function baru() {
    form = { petani_id: '', kebun: KEBUN, disivi: '', tanggal: hariIni(), jam: '', driver: '', no_kendaraan: '', sampel: 125,
      janjang_tiket: undefined, tbs_kg: undefined, harga: daftar.at(-1)?.harga, janjang: {} };
    kunci = crypto.randomUUID();
  }

  async function ubah(n: Nota) {
    await jalan(async () => {
      const d = await api<Nota>(`/admin/tbs/nota/${n.id}`, opsi());
      form = { id: d.id, petani_id: d.petani_id, kebun: d.kebun, disivi: d.disivi ?? '', tanggal: d.tanggal, jam: d.jam ?? '',
        driver: d.driver ?? '', no_kendaraan: d.no_kendaraan ?? '', sampel: d.sampel, tbs_kg: d.tbs_kg, harga: d.harga,
        janjang_tiket: d.janjang_tiket ?? undefined, janjang: Object.fromEntries((d.grading ?? []).map(b => [b.kategori, b.janjang])) };
    });
  }

  function pilihPetani() {
    const p = petani.find(x => x.id === form?.petani_id);
    if (form && p && !form.disivi) form.disivi = p.kode;
  }

  function simpan() {
    const f = form;
    if (!f) return;
    if (!f.petani_id) { galat = 'Pilih petani.'; return; }
    if (pratinjau?.galat) { galat = pratinjau.galat; return; }
    const body = { petani_id: f.petani_id, kebun: f.kebun, disivi: f.disivi || null, tanggal: f.tanggal, jam: f.jam || null,
      driver: f.driver || null, no_kendaraan: f.no_kendaraan || null, sampel: f.sampel, janjang_tiket: f.janjang_tiket, tbs_kg: f.tbs_kg, harga: f.harga,
      janjang: aturan.filter(a => a.kategori !== RIPE).map(a => ({ kategori: a.kategori, janjang: Math.floor(f.janjang[a.kategori] || 0) })) };
    void jalan(async () => {
      let id = f.id;
      if (id) await api(`/admin/tbs/nota/${id}`, opsi({ method: 'PUT', body }));
      else {
        try { id = (await api<{ id: number }>('/admin/tbs/nota', opsi({ method: 'POST', body, headers: { 'Idempotency-Key': kunci } }))).id; }
        catch (e) { if (e instanceof ApiError && [400, 404, 409, 422].includes(e.status)) kunci = crypto.randomUUID(); throw e; }
      }
      form = null;
      pesan = 'Nota disimpan.';
      await muatNota();
      await muatBayar();
      lihat = await api<Nota>(`/admin/tbs/nota/${id}`, opsi());
    });
  }

  function hapus(n: Nota) {
    if (!confirm(`Hapus nota ${n.nomor} (${n.petani_nama})?`)) return;
    void jalan(async () => { await api(`/admin/tbs/nota/${n.id}`, opsi({ method: 'DELETE' })); pesan = 'Nota dihapus.'; await muatNota(); await muatBayar(); });
  }

  async function buka(n: Nota) {
    await jalan(async () => { lihat = await api<Nota>(`/admin/tbs/nota/${n.id}`, opsi()); });
    await tick();
    document.getElementById('tbs-tutup')?.focus();
  }

  // ---------- Pembayaran ----------
  let bDari = awalBulan(), bSampai = hariIni(), bStatus: 'BELUM' | 'LUNAS' = 'BELUM', tglBayar = hariIni();
  let bayarDaftar: Nota[] = [];
  let bayarFilter: { dari: string; sampai: string; status: 'BELUM' | 'LUNAS' } = { dari: bDari, sampai: bSampai, status: bStatus };
  $: totalBayar = bayarDaftar.reduce((s, n) => s + n.total, 0);
  $: totalNetto = bayarDaftar.reduce((s, n) => s + n.netto_kg, 0);

  // Akun KAS khusus TBS: diingat per perangkat.
  type AkunKas = { id: number; kode: string; nama: string; jenis: string; aktif: boolean };
  let akunKas: AkunKas[] = [];
  let akunTbs: number | '' = Number(localStorage.getItem('tbs-akun-kas')) || '';
  $: if (akunTbs) localStorage.setItem('tbs-akun-kas', String(akunTbs));
  $: namaAkunTbs = akunKas.find(a => a.id === akunTbs)?.nama ?? '';

  async function muatBayar() {
    bayarFilter = { dari: bDari, sampai: bSampai, status: bStatus };
    bayarDaftar = (await api<{ nota: Nota[] }>('/admin/tbs/nota' + query(bayarFilter), opsi())).nota;
  }

  function bayar(n: Nota) {
    if (!akunTbs) { galat = 'Pilih akun kas TBS.'; return; }
    if (!confirm(`Bayar tunai ${rpBeli(n.total)} ke ${n.petani_nama} (${n.nomor}) tanggal ${tglBayar} dari ${namaAkunTbs}?`)) return;
    void jalan(async () => {
      await api(`/admin/tbs/nota/${n.id}/bayar`, opsi({ method: 'POST', body: { tanggal: tglBayar, akun_id: akunTbs } }));
      pesan = `${n.nomor} dibayar dan diposting ke buku kas.`;
      await muatBayar();
      await muatNota();
    });
  }

  function batalBayar(n: Nota) {
    if (!confirm(`Batalkan pembayaran ${n.nomor}? Buku kas mendapat mutasi koreksi (kas masuk).`)) return;
    void jalan(async () => {
      await api(`/admin/tbs/nota/${n.id}/batal-bayar`, opsi({ method: 'POST', body: {} }));
      pesan = `Pembayaran ${n.nomor} dibatalkan.`;
      await muatBayar();
      await muatNota();
    });
  }

  // ---------- Petani ----------
  type FormPetani = { id?: number; kode: string; nama: string; no_hp: string; aktif: boolean };
  let fp: FormPetani | null = null;
  function simpanPetani() {
    const f = fp;
    if (!f) return;
    void jalan(async () => {
      await api(f.id ? `/admin/tbs/petani/${f.id}` : '/admin/tbs/petani',
        opsi({ method: f.id ? 'PUT' : 'POST', body: { kode: f.kode, nama: f.nama, no_hp: f.no_hp || null, aktif: f.aktif } }));
      fp = null; pesan = 'Petani disimpan.'; await muatMaster();
    });
  }

  function simpanAturan() {
    const di = (v: unknown, min: number, max: number) => typeof v === 'number' && v >= min && v <= max;
    const salah = aturanEdit.find(a => !(di(a.ambang, 0, 100) && di(a.faktor, 0, 1000) && di(a.toleransi, 0, 100)
      && Number.isInteger(a.pembulatan) && di(a.pembulatan, 1, 100000)));
    if (salah) { galat = `Isi ambang (0–100), faktor (0–1000), pembulatan (1–100000 kg) dan toleransi (0–100) untuk ${salah.nama}.`; return; }
    void jalan(async () => { await api('/admin/tbs/aturan', opsi({ method: 'PUT', body: aturanEdit })); pesan = 'Aturan grading disimpan.'; await muatMaster(); });
  }

  void jalan(async () => { await muatMaster(); await muatNota(); await muatBayar(); });
</script>

<div class="beli tbs">
  <div class="beli-tab no-print" role="tablist" aria-label="TBS Swadaya">
    {#each tabs as t, i (t.id)}
      <button type="button" id={'tbs-tab-' + t.id} role="tab" aria-selected={tab === t.id} aria-controls={'tbs-panel-' + t.id}
        tabindex={tab === t.id ? 0 : -1} on:keydown={(e) => tombolTab(e, i)} on:click={() => (tab = t.id)}>{t.label}</button>
    {/each}
  </div>

  {#if galat}<p class="error no-print" role="alert">{galat}</p>{/if}
  {#if pesan}<p class="success no-print" role="status">{pesan}</p>{/if}

  <!-- ===== Nota ===== -->
  <div class="panel beli-panel" id="tbs-panel-nota" role="tabpanel" aria-labelledby="tbs-tab-nota" hidden={tab !== 'nota'}>
    <header class="beli-baris-judul">
      <h2>Nota timbang &amp; grading</h2>
      <button class="primary tbs-ikon" type="button" disabled={sibuk || !petaniAktif.length} on:click={baru}><Plus size={18} aria-hidden="true" />Input nota</button>
    </header>
    {#if !petaniAktif.length}<p class="tbs-muted">Tambahkan petani di tab Petani terlebih dahulu.</p>{/if}

    {#if form}
      <form class="beli-form kisi tbs-form" aria-label={form.id ? 'Ubah nota' : 'Input nota'} on:submit|preventDefault={simpan}>
        <label>Petani <select required bind:value={form.petani_id} on:change={pilihPetani}>
          <option value="">Pilih</option>{#each petaniAktif as p (p.id)}<option value={p.id}>{p.kode} — {p.nama}</option>{/each}</select></label>
        <label>Kebun <input maxlength="100" required bind:value={form.kebun} /></label>
        <label>Disivi <input maxlength="50" bind:value={form.disivi} /></label>
        <label>Tanggal <input type="date" required max={hariIni()} bind:value={form.tanggal} /></label>
        <label>Jam timbang <input type="time" bind:value={form.jam} /></label>
        <label>Nama driver <input maxlength="60" bind:value={form.driver} /></label>
        <label>No. kendaraan <input maxlength="20" bind:value={form.no_kendaraan} /></label>
        <label>Target sampel (janjang) <input type="number" min="1" step="1" required bind:value={form.sampel} /></label>
        <label>Janjang tiket timbang <input type="number" min="1" step="1" required bind:value={form.janjang_tiket} /></label>
        <label>Total TBS (kg) <input type="number" min="1" step="1" required bind:value={form.tbs_kg} /></label>
        <label>Harga TBS (Rp/kg) <input type="number" min="1" step="1" required bind:value={form.harga} /></label>

        <div class="tbs-wide">
          <table class="beli-tabel">
            <caption>Sampel grading — isi jumlah janjang; RIPE = min(target, janjang tiket) − kategori lain; LONG STALK tidak ikut total sampel.</caption>
            <thead><tr><th>No</th><th>Deskripsi</th><th class="beli-angka">Janjang</th><th class="beli-angka">Grading (%)</th><th class="beli-angka">Toleransi (jjg)</th><th class="beli-angka">Lebih</th><th class="beli-angka">Denda (kg)</th></tr></thead>
            <tbody>
              {#each aturan as a, i (a.kategori)}
                {@const b = pratinjau?.baris[i]}
                <tr><td>{i + 1}</td><th scope="row">{a.nama}</th>
                  <td class="beli-angka">{#if a.kategori === RIPE}{b?.janjang ?? ''}{:else}
                    <input class="tbs-jj" type="number" min="0" step="1" aria-label={'Janjang ' + a.nama} bind:value={form.janjang[a.kategori]} />{/if}</td>
                  <td class="beli-angka">{b ? angka(b.persen, 1) : ''}</td><td class="beli-angka">{b?.allowed ?? ''}</td>
                  <td class="beli-angka">{#if b?.lebih_toleransi}<span class="beli-status gagal">+{b.excess}</span>{/if}</td>
                  <td class="beli-angka">{b?.denda_kg ? angka(b.denda_kg) : '-'}</td></tr>
              {/each}
            </tbody>
          </table>
          {#if pratinjau?.galat}<p class="error" role="alert">{pratinjau.galat}</p>
          {:else if pratinjau}
            {#if pratinjau.catatan}<p class="tbs-muted" role="status">{pratinjau.catatan}</p>{/if}
            <p class="tbs-ringkas">Potongan <b>{angka(pratinjau.potongan_kg)} kg ({angka(pratinjau.potongan_persen, 4)}%)</b> · Netto <b>{angka(pratinjau.netto_kg)} kg</b> · Total <b>{rpBeli(pratinjau.total)}</b></p>
          {/if}
        </div>
        <div class="tbs-wide tbs-aksi">
          <button class="primary" type="submit" disabled={sibuk}>Simpan</button>
          <button class="secondary" type="button" disabled={sibuk} on:click={() => (form = null)}>Batal</button>
        </div>
      </form>
    {/if}

    <form class="beli-filter tbs-filter" on:submit|preventDefault={() => jalan(muatNota)}>
      <label>Dari <input type="date" required bind:value={dari} /></label>
      <label>Sampai <input type="date" required min={dari} bind:value={sampai} /></label>
      <label>Petani <select bind:value={filterPetani}><option value="">Semua</option>{#each petani as p (p.id)}<option value={p.id}>{p.nama}</option>{/each}</select></label>
      <label>Status <select bind:value={filterStatus}><option value="">Semua</option><option value="BELUM">Belum dibayar</option><option value="LUNAS">Sudah dibayar</option></select></label>
      <button class="primary" type="submit" disabled={sibuk}>Tampilkan</button>
    </form>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
    <div class="beli-gulir" role="region" aria-label="Daftar nota TBS" tabindex="0"><table class="beli-tabel" aria-busy={sibuk}>
      <thead><tr><th>Nomor</th><th>Tanggal</th><th>Petani</th><th>Kendaraan</th><th class="beli-angka">TBS</th><th class="beli-angka">Potongan</th>
        <th class="beli-angka">Netto</th><th class="beli-angka">Total</th><th>Status</th><th></th></tr></thead>
      <tbody>{#each daftar as n (n.id)}
        <tr><th scope="row">{n.nomor}</th><td>{n.tanggal}</td><td>{n.petani_nama}</td><td>{n.no_kendaraan ?? '—'}</td>
          <td class="beli-angka">{angka(n.tbs_kg)}</td><td class="beli-angka">{angka(n.potongan_kg)}</td><td class="beli-angka">{angka(n.netto_kg)}</td>
          <td class="beli-angka">{rpBeli(n.total)}</td>
          <td>{#if n.tgl_bayar}<span class="beli-status">dibayar {n.tgl_bayar}</span>{:else}<span class="beli-status gagal">belum</span>{/if}</td>
          <td class="tbs-tombol">
            <IconButton icon={Printer} label={'Cetak nota ' + n.nomor} hint="Cetak nota" disabled={sibuk} on:click={() => buka(n)} />
            {#if !n.tgl_bayar}
              <IconButton icon={Pencil} label={'Ubah nota ' + n.nomor} hint="Ubah nota" disabled={sibuk} on:click={() => ubah(n)} />
              <IconButton icon={Trash2} danger label={'Hapus nota ' + n.nomor} hint="Hapus nota" disabled={sibuk} on:click={() => hapus(n)} />
            {/if}
          </td></tr>
      {:else}<tr><td class="beli-kosong" colspan="10">Belum ada nota pada rentang ini.</td></tr>{/each}</tbody>
    </table></div>
  </div>

  <!-- ===== Pembayaran KAS ===== -->
  <div class="panel beli-panel" id="tbs-panel-bayar" role="tabpanel" aria-labelledby="tbs-tab-bayar" hidden={tab !== 'bayar'}>
    <h2 class="no-print">Pembayaran KAS ke petani</h2>
    <p class="tbs-muted no-print">"Belum dibayar" menyaring menurut tanggal nota; "Sudah dibayar" menurut tanggal bayar. Pembayaran langsung dicatat sebagai kas keluar (sumber TBS) di akun kas TBS yang dipilih.</p>
    <form class="beli-filter tbs-filter no-print" on:submit|preventDefault={() => jalan(muatBayar)}>
      <label>Status <select bind:value={bStatus}><option value="BELUM">Belum dibayar</option><option value="LUNAS">Sudah dibayar</option></select></label>
      <label>Dari <input type="date" required bind:value={bDari} /></label>
      <label>Sampai <input type="date" required min={bDari} bind:value={bSampai} /></label>
      <button class="primary" type="submit" disabled={sibuk}>Tampilkan</button>
      {#if bayarFilter.status === 'BELUM'}<label>Akun kas TBS <select bind:value={akunTbs}><option value="">Pilih</option>
        {#each akunKas as a (a.id)}<option value={a.id}>{a.kode} — {a.nama}</option>{/each}</select></label>
        <label>Tanggal bayar <input type="date" required max={hariIni()} bind:value={tglBayar} /></label>{/if}
      <button class="secondary tbs-ikon" type="button" disabled={!bayarDaftar.length} on:click={() => window.print()}><Printer size={18} aria-hidden="true" />Cetak daftar</button>
    </form>
    <div class:cetak-tbs={!lihat} class="tbs-daftar">
      <h3 class="tbs-judul-cetak">DAFTAR {bayarFilter.status === 'LUNAS' ? 'PEMBAYARAN' : 'TAGIHAN'} TBS SWADAYA — {KEBUN}<br /><small>{bayarFilter.dari} s.d. {bayarFilter.sampai}</small></h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
      <div class="beli-gulir" role="region" aria-label="Daftar pembayaran TBS" tabindex="0"><table class="beli-tabel">
        <thead><tr><th>No</th><th>Nomor</th><th>Tgl nota</th><th>Petani</th><th class="beli-angka">Netto (kg)</th><th class="beli-angka">Harga</th>
          <th class="beli-angka">Total</th><th>{bayarFilter.status === 'LUNAS' ? 'Tgl bayar' : 'Tanda tangan'}</th><th class="no-print"></th></tr></thead>
        <tbody>{#each bayarDaftar as n, i (n.id)}
          <tr><td>{i + 1}</td><th scope="row">{n.nomor}</th><td>{n.tanggal}</td><td>{n.petani_nama}</td><td class="beli-angka">{angka(n.netto_kg)}</td>
            <td class="beli-angka">{rpBeli(n.harga)}</td><td class="beli-angka">{rpBeli(n.total)}</td>
            <td>{n.tgl_bayar ?? ''}{#if n.bayar_user}<small> · {n.bayar_user}</small>{/if}</td>
            <td class="no-print">{#if n.tgl_bayar}<IconButton icon={Undo2} danger label={'Batal bayar ' + n.nomor} hint="Batal bayar" disabled={sibuk} on:click={() => batalBayar(n)} />
              {:else}<button class="primary tbs-ikon" type="button" aria-label={'Bayar ' + n.nomor} disabled={sibuk} on:click={() => bayar(n)}><Banknote size={16} aria-hidden="true" />Bayar</button>{/if}</td></tr>
        {:else}<tr><td class="beli-kosong" colspan="9">Tidak ada nota.</td></tr>{/each}</tbody>
        <tfoot><tr><th colspan="4" scope="row">Total ({bayarDaftar.length} nota)</th><td class="beli-angka">{angka(totalNetto)}</td><td></td>
          <td class="beli-angka"><strong>{rpBeli(totalBayar)}</strong></td><td colspan="2"></td></tr></tfoot>
      </table></div>
    </div>
  </div>

  <!-- ===== Petani ===== -->
  <div class="panel beli-panel" id="tbs-panel-petani" role="tabpanel" aria-labelledby="tbs-tab-petani" hidden={tab !== 'petani'}>
    <header class="beli-baris-judul">
      <h2>Petani swadaya</h2>
      <button class="primary tbs-ikon" type="button" disabled={sibuk} on:click={() => (fp = { kode: '', nama: '', no_hp: '', aktif: true })}><Plus size={18} aria-hidden="true" />Tambah petani</button>
    </header>
    {#if fp}
      <form class="beli-form kisi tbs-form" on:submit|preventDefault={simpanPetani}>
        <label>Kode / disivi <input maxlength="20" required bind:value={fp.kode} /></label>
        <label>Nama <input maxlength="100" required bind:value={fp.nama} /></label>
        <label>No. HP <input maxlength="30" bind:value={fp.no_hp} /></label>
        <label class="check"><input type="checkbox" bind:checked={fp.aktif} /> Aktif</label>
        <div class="tbs-wide tbs-aksi">
          <button class="primary" type="submit" disabled={sibuk}>Simpan</button>
          <button class="secondary" type="button" disabled={sibuk} on:click={() => (fp = null)}>Batal</button>
        </div>
      </form>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
    <div class="beli-gulir" role="region" aria-label="Daftar petani" tabindex="0"><table class="beli-tabel">
      <thead><tr><th>Kode</th><th>Nama</th><th>No. HP</th><th></th></tr></thead>
      <tbody>{#each petani as p (p.id)}
        <tr><th scope="row">{p.kode}</th><td>{p.nama}{#if !p.aktif} <span class="beli-status gagal">nonaktif</span>{/if}</td><td>{p.no_hp ?? '—'}</td>
          <td><IconButton icon={Pencil} label={'Ubah petani ' + p.nama} hint="Ubah petani" disabled={sibuk} on:click={() => (fp = { id: p.id, kode: p.kode, nama: p.nama, no_hp: p.no_hp ?? '', aktif: p.aktif })} /></td></tr>
      {:else}<tr><td class="beli-kosong" colspan="4">Belum ada petani.</td></tr>{/each}</tbody>
    </table></div>
  </div>

  <!-- ===== Aturan ===== -->
  <div class="panel beli-panel" id="tbs-panel-aturan" role="tabpanel" aria-labelledby="tbs-tab-aturan" hidden={tab !== 'aturan'}>
    <h2>Aturan denda grading</h2>
    <p class="tbs-muted">Grading % = janjang × 100 ÷ target sampel. Denda (kg) = max(0, grading % − ambang %) × faktor % × netto, dibulatkan ke kelipatan pembulatan terdekat. Toleransi hanya penanda laporan, tidak memengaruhi denda. Sesuaikan dengan aturan POM; perubahan berlaku untuk nota yang disimpan berikutnya.</p>
    <form on:submit|preventDefault={simpanAturan}>
      <table class="beli-tabel tbs-aturan">
        <thead><tr><th>Kategori</th><th class="beli-angka">Ambang (%)</th><th class="beli-angka">Faktor netto (%)</th><th class="beli-angka">Pembulatan (kg)</th><th class="beli-angka">Toleransi (%)</th></tr></thead>
        <tbody>{#each aturanEdit as a (a.kategori)}
          <tr><th scope="row">{a.nama}</th>
            <td class="beli-angka"><input type="number" min="0" max="100" step="0.01" aria-label={'Ambang ' + a.nama} bind:value={a.ambang} /></td>
            <td class="beli-angka"><input type="number" min="0" max="1000" step="0.01" aria-label={'Faktor netto ' + a.nama} bind:value={a.faktor} /></td>
            <td class="beli-angka"><input type="number" min="1" max="100000" step="1" aria-label={'Pembulatan ' + a.nama} bind:value={a.pembulatan} /></td>
            <td class="beli-angka"><input type="number" min="0" max="100" step="0.01" aria-label={'Toleransi ' + a.nama} bind:value={a.toleransi} /></td></tr>
        {/each}</tbody>
      </table>
      <div class="tbs-aksi">
        <button class="primary" type="submit" disabled={sibuk || !aturanBerubah}>Simpan aturan</button>
        <button class="secondary" type="button" disabled={sibuk || !aturanBerubah} on:click={() => (aturanEdit = aturan.map(a => ({ ...a })))}>Batalkan perubahan</button>
      </div>
      {#if aturanBerubah}<p class="tbs-muted" role="status">Ada perubahan yang belum disimpan; input nota masih memakai aturan tersimpan.</p>{/if}
    </form>
  </div>
</div>

{#if lihat}
  <div class="overlay"><div class="modal tbs-modal" role="dialog" aria-modal="true" aria-label={'Nota ' + lihat.nomor}>
    <div class="row no-print"><strong>{lihat.nomor}</strong>
      <span><button class="primary tbs-ikon" type="button" on:click={() => window.print()}><Printer size={18} aria-hidden="true" />Cetak nota</button>
      <button id="tbs-tutup" class="icon" type="button" aria-label="Tutup" on:click={() => (lihat = null)}><X size={20} aria-hidden="true" /></button></span></div>
    <NotaTbs nota={lihat} />
  </div></div>
{/if}

<style>
  .beli-tab button { border-bottom: 3px solid transparent; }
  .beli-tab button[aria-selected='true'] { border-bottom-color: var(--beli-focus); }
  .beli > :is(.error, .success) { margin: 0; }
  .success { padding: 12px 16px; border-radius: 10px; background: var(--beli-soft); color: var(--beli-focus); font-size: .875rem; }
  .tbs-muted { color: var(--beli-muted); font-size: .875rem; max-width: 72ch; }
  .tbs-form, .tbs-filter { margin: 16px 0; }
  .tbs-filter { display: flex; flex-wrap: wrap; gap: 8px; align-items: end; }
  .tbs-filter :is(input, select, button) { min-height: 44px; }
  .tbs-wide { grid-column: 1 / -1; }
  .tbs-aksi { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 12px; }
  .tbs-jj, .tbs-aturan input { width: 7em; text-align: right; }
  .tbs-aturan { max-width: 520px; }
  .tbs-ringkas { margin: 8px 0 0; }
  .tbs-tombol { display: flex; gap: 6px; flex-wrap: wrap; }
  .tbs-ikon { display: inline-flex; align-items: center; gap: 6px; }
  .tbs-judul-cetak { display: none; text-align: center; }
  .tbs-modal { max-width: 1000px; width: 96vw; max-height: 94vh; overflow: auto; }
  .tbs-modal .row { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 8px; }
  caption { color: var(--beli-muted); font-size: .875rem; padding: 8px 0; text-align: left; }
  tfoot { background: var(--beli-soft); }
  @media print {
    .tbs-daftar:global(.cetak-tbs), .tbs-daftar:global(.cetak-tbs *) { visibility: visible; }
    .tbs-daftar:global(.cetak-tbs) { position: absolute; left: 0; top: 0; width: 100%; }
    .tbs-judul-cetak { display: block; }
    .beli-gulir { overflow: visible; }
    .overlay, .tbs-modal { position: static; background: #fff; box-shadow: none; max-height: none; overflow: visible; }
  }
</style>
