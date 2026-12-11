<script lang="ts">
  import { onDestroy, tick } from 'svelte';
  import X from '@lucide/svelte/icons/x';
  import Banknote from '@lucide/svelte/icons/banknote';
  import FileSpreadsheet from '@lucide/svelte/icons/file-spreadsheet';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Plus from '@lucide/svelte/icons/plus';
  import Printer from '@lucide/svelte/icons/printer';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import Undo2 from '@lucide/svelte/icons/undo-2';
  import IconButton from './IconButton.svelte';
  import { api, ApiError, query } from './api';
  import { rpBeli } from './pembelian';
  import NotaTbs from './NotaTbs.svelte';
  import { angka, exportLaporanTbs, hitungGrading, jumlah, rekapHarian, RIPE, type Aturan, type Divisi, type Kendaraan, type Nota } from './tbs';
  import type { User } from './types';
  import './pembelian.css';
  import { konfirmasi } from './konfirmasi';

  export let user: User;

  const KEBUN = 'KOPERASI KUSUMA LESTARI';
  const tabs = [
    { id: 'nota', label: 'Nota TBS' },
    { id: 'bayar', label: 'Pembayaran KAS' },
    { id: 'laporan', label: 'Laporan' },
    { id: 'divisi', label: 'Divisi' },
    { id: 'kendaraan', label: 'Kendaraan' },
    { id: 'aturan', label: 'Aturan grading' },
  ] as const;
  type Tab = (typeof tabs)[number]['id'];
  let tab: Tab = 'nota';

  function tombolTab(event: KeyboardEvent, index: number) {
    const arah = event.key === 'ArrowLeft' ? -1 : event.key === 'ArrowRight' ? 1 : 0;
    if (!arah && event.key !== 'Home' && event.key !== 'End') return;
    event.preventDefault();
    const tujuan = event.key === 'Home' ? 0 : event.key === 'End' ? tabs.length - 1 : (index + arah + tabs.length) % tabs.length;
    tab = tabs[tujuan].id;
    document.getElementById(`tbs-tab-${tab}`)?.focus();
  }

  const hariIni = () => { const d = new Date(); return new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString().slice(0, 10); };
  const awalBulan = () => hariIni().slice(0, 8) + '01';

  let sibuk = false;
  let toast: { pesan: string; galat: boolean } | null = null;
  let timerToast: ReturnType<typeof setTimeout>;

  function beriTahu(pesan: string, galat = false) {
    clearTimeout(timerToast);
    toast = { pesan, galat };
    timerToast = setTimeout(() => (toast = null), 7000);
  }

  onDestroy(() => clearTimeout(timerToast));
  let divisi: Divisi[] = [];
  let kendaraan: Kendaraan[] = [];
  let aturan: Aturan[] = [];
  let targetSampel: number;
  let targetSampelEdit: number | undefined;
  // Salinan untuk tab Aturan: pratinjau nota tetap memakai aturan tersimpan (yang dipakai server).
  let aturanEdit: Aturan[] = [];
  const kunciAturan = ['ambang', 'faktor', 'pembulatan', 'toleransi'] as const;
  $: aturanBerubah = targetSampelEdit !== targetSampel || aturanEdit.some((a, i) => kunciAturan.some(k => a[k] !== aturan[i]?.[k]));
  $: divisiAktif = divisi.filter(p => p.aktif);
  $: kendaraanAktif = kendaraan.filter(k => k.aktif);

  let notaBaru: HTMLButtonElement, divisiBaru: HTMLButtonElement, kendaraanBaru: HTMLButtonElement;
  let filterNota: HTMLButtonElement, filterBayar: HTMLButtonElement;
  let pilihanDivisi: HTMLSelectElement, kodeDivisi: HTMLInputElement, noPolisi: HTMLInputElement, pilihanKas: HTMLSelectElement;
  let tanggalBayar: HTMLInputElement;
  let pembukaNota: HTMLElement, pembukaDivisi: HTMLElement, pembukaKendaraan: HTMLElement, pembukaCetak: HTMLElement;

  function kembalikanFokus(panel: Tab, asal?: HTMLElement, cadangan?: HTMLElement) {
    if (tab !== panel || lihat) return;
    if (asal?.isConnected) {
      asal.focus();
      if (document.activeElement === asal) return;
    }
    cadangan?.focus();
    if (!cadangan || document.activeElement !== cadangan) document.getElementById(`tbs-tab-${panel}`)?.focus();
  }

  function validasiKolom(kolom: HTMLInputElement | HTMLSelectElement) {
    if (!kolom.willValidate) return true;
    const status = kolom.validity;
    const label = kolom.getAttribute('aria-label') || kolom.labels?.[0]?.firstChild?.textContent?.trim();
    let pesan: string;
    if (status.badInput) pesan = `${label} harus berupa angka.`;
    else if (kolom.required && !kolom.value.trim()) pesan = `${label} wajib diisi.`;
    else if (!status.valid) pesan = `${label} tidak valid. ${kolom.validationMessage}`;
    else return true;
    beriTahu(pesan, true);
    kolom.focus();
    return false;
  }

  function kirim(event: SubmitEvent, aksi: () => void) {
    const formulir = event.currentTarget as HTMLFormElement;
    const kolom = formulir.querySelectorAll<HTMLInputElement | HTMLSelectElement>('input, select');
    if (Array.from(kolom).every(validasiKolom)) aksi();
  }

  function tombolForm(event: KeyboardEvent, batal?: () => void) {
    if (event.defaultPrevented || event.isComposing || event.repeat || sibuk) return;
    if (event.key === 'Escape' && batal) {
      event.preventDefault();
      batal();
    }
    if (event.key !== 'Enter' || !(event.ctrlKey || event.metaKey) || event.altKey || event.shiftKey) return;
    event.preventDefault();
    const formulir = event.currentTarget as HTMLFormElement;
    const submit = formulir.querySelector<HTMLButtonElement>('button[type="submit"]:enabled');
    if (submit) formulir.requestSubmit(submit);
  }

  async function jalan(f: () => Promise<void>, cadangan?: HTMLElement) {
    if (sibuk) return;
    const panel = tab;
    const asal = document.activeElement instanceof HTMLElement ? document.activeElement : undefined;
    sibuk = true; toast = null;
    try {
      await f();
    } catch (e) {
      beriTahu((e as Error).message, true);
    } finally { sibuk = false; }
    await tick();
    if (document.activeElement === document.body || document.activeElement === asal) {
      if (cadangan || (asal && asal !== document.body)) kembalikanFokus(panel, asal, cadangan);
    }
  }
  const opsi = (o: NonNullable<Parameters<typeof api>[1]> = {}) => ({ ...o, userId: user.id });

  async function muatAturan(aturUlang = true) {
    const pengaturan = await api<{ aturan: Aturan[]; target_sampel: number }>('/admin/tbs/aturan', opsi());
    const adaDraf = aturanBerubah;
    aturan = pengaturan.aturan;
    targetSampel = pengaturan.target_sampel;
    if (aturUlang || !adaDraf) {
      aturanEdit = aturan.map(a => ({ ...a }));
      targetSampelEdit = targetSampel;
    }
  }

  async function muatMaster() {
    divisi = (await api<{ divisi: Divisi[] }>('/admin/tbs/divisi', opsi())).divisi;
    kendaraan = (await api<{ kendaraan: Kendaraan[] }>('/admin/tbs/kendaraan', opsi())).kendaraan;
    await muatAturan(false);
    akunKas = (await api<{ akun: AkunKas[] }>('/kas/akun', opsi())).akun.filter(a => a.jenis === 'KAS' && a.aktif);
    if (akunTbs && !akunKas.some(a => a.id === akunTbs)) akunTbs = '';
  }

  // ---------- Nota ----------
  let dari = awalBulan(), sampai = hariIni(), filterDivisi: number | '' = '', filterStatus = '';
  let daftar: Nota[] = [];
  type Form = { id?: number; divisi_id: number | ''; kebun: string; tanggal: string; jam: string; driver: string;
    no_kendaraan: string; no_spb: string; sampelNota?: number; janjang_tiket: number | undefined; tbs_kg: number | undefined; harga: number | undefined; janjang: Record<number, number> };
  let form: Form | null = null;
  let kunci = crypto.randomUUID();
  let lihat: Nota | null = null;
  let dialogNota: HTMLDialogElement, tutupNota: HTMLButtonElement, cetakNota: HTMLButtonElement;

  async function tampilkanNota(nota: Nota, asal: HTMLElement) {
    pembukaCetak = asal;
    lihat = nota;
    await tick();
    dialogNota.showModal();
    tutupNota.focus();
  }

  async function selesaiCetak() {
    lihat = null;
    await tick();
    kembalikanFokus('nota', pembukaCetak, notaBaru);
  }

  function tombolDialog(event: KeyboardEvent) {
    if (event.key !== 'Tab') return;
    const batas = event.shiftKey ? cetakNota : tutupNota;
    if (document.activeElement !== batas) return;
    event.preventDefault();
    (event.shiftKey ? tutupNota : cetakNota).focus();
  }

  async function batalNota() {
    form = null;
    await tick();
    kembalikanFokus('nota', pembukaNota, notaBaru);
  }

  $: targetNota = form?.sampelNota ?? targetSampel;
  $: pratinjau = form ? hitungGrading(aturan, targetNota, form.janjang_tiket ?? 0, form.tbs_kg ?? 0, form.harga ?? 0, form.janjang) : null;

  async function muatNota() {
    daftar = (await api<{ nota: Nota[] }>('/admin/tbs/nota' + query({ dari, sampai, divisi: filterDivisi, status: filterStatus }), opsi())).nota;
  }

  async function baru(event: MouseEvent) {
    pembukaNota = event.currentTarget as HTMLElement;
    driverOtomatis = '';
    form = { divisi_id: '', kebun: KEBUN, tanggal: hariIni(), jam: '', driver: '', no_kendaraan: '', no_spb: '',
      janjang_tiket: undefined, tbs_kg: undefined, harga: daftar.at(-1)?.harga, janjang: {} };
    kunci = crypto.randomUUID();
    await tick();
    pilihanDivisi.focus();
  }

  async function ubah(n: Nota, event: MouseEvent) {
    const asal = event.currentTarget as HTMLElement;
    await jalan(async () => {
      const d = await api<Nota>(`/admin/tbs/nota/${n.id}`, opsi());
      driverOtomatis = '';
      form = { id: d.id, divisi_id: d.divisi_id, kebun: d.kebun, tanggal: d.tanggal, jam: d.jam ?? '',
        driver: d.driver ?? '', no_kendaraan: d.no_kendaraan ?? '', no_spb: d.no_spb ?? '', sampelNota: d.sampel, tbs_kg: d.tbs_kg, harga: d.harga,
        janjang_tiket: d.janjang_tiket ?? undefined, janjang: Object.fromEntries((d.grading ?? []).map(b => [b.kategori, b.janjang])) };
      pembukaNota = asal;
    });
    if (!toast?.galat && tab === 'nota' && form?.id === n.id) pilihanDivisi.focus();
  }

  // No. kendaraan boleh diketik bebas; bila cocok dengan master, isi driver default
  // tanpa menimpa driver yang sudah diketik petugas.
  let driverOtomatis = '';
  function pilihKendaraan() {
    if (!form) return;
    const np = form.no_kendaraan.trim().toUpperCase();
    const k = kendaraanAktif.find(x => x.no_polisi === np);
    if (k?.driver && (!form.driver.trim() || form.driver === driverOtomatis)) form.driver = driverOtomatis = k.driver;
  }

  function simpan() {
    const f = form;
    if (!f) return;
    if (pratinjau?.galat) { beriTahu(pratinjau.galat, true); return; }
    const body = { divisi_id: f.divisi_id, kebun: f.kebun, tanggal: f.tanggal, jam: f.jam,
      driver: f.driver.trim(), no_kendaraan: f.no_kendaraan.trim(), no_spb: f.no_spb.trim(), sampel: targetNota, janjang_tiket: f.janjang_tiket, tbs_kg: f.tbs_kg, harga: f.harga,
      janjang: aturan.filter(a => a.kategori !== RIPE).map(a => ({ kategori: a.kategori, janjang: Number.isFinite(f.janjang[a.kategori]) ? f.janjang[a.kategori] : 0 })) };
    void jalan(async () => {
      let id = f.id;
      if (id) await api(`/admin/tbs/nota/${id}`, opsi({ method: 'PUT', body }));
      else {
        try { id = (await api<{ id: number }>('/admin/tbs/nota', opsi({ method: 'POST', body, headers: { 'Idempotency-Key': kunci } }))).id; }
        catch (e) {
          if (e instanceof ApiError && [400, 404, 409, 422].includes(e.status)) {
            kunci = crypto.randomUUID();
            if (e.code === 'TARGET_SAMPEL_BERUBAH') await muatAturan(false);
          }
          throw e;
        }
      }
      form = null;
      beriTahu('Nota disimpan.');
      await muatNota();
      await muatBayar();
      const nota = await api<Nota>(`/admin/tbs/nota/${id}`, opsi());
      if (tab === 'nota') await tampilkanNota(nota, pembukaNota);
    }, notaBaru);
  }

  async function hapus(n: Nota) {
    if (!(await konfirmasi(`Nota ${n.nomor} (${n.divisi_nama}) akan dihapus beserta grading-nya.`, { judul: 'Hapus nota?', ok: 'Hapus', bahaya: true }))) return;
    void jalan(async () => { await api(`/admin/tbs/nota/${n.id}`, opsi({ method: 'DELETE' })); beriTahu('Nota dihapus.'); await muatNota(); await muatBayar(); }, filterNota);
  }

  async function buka(n: Nota, event: MouseEvent) {
    const asal = event.currentTarget as HTMLElement;
    await jalan(async () => {
      const nota = await api<Nota>(`/admin/tbs/nota/${n.id}`, opsi());
      if (tab === 'nota') await tampilkanNota(nota, asal);
    });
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

  // Laporan: harian = rincian nota satu tanggal; bulanan = rekap per tanggal nota.
  let lJenis: 'harian' | 'bulanan' = 'harian';
  let lTanggal = hariIni();
  let lBulan = hariIni().slice(0, 7);
  let laporan: { jenis: 'harian' | 'bulanan'; periode: string; nota: Nota[] } | null = null;
  let filterLaporan: HTMLButtonElement;
  const akhirBulan = (b: string) => { const [y, m] = b.split('-').map(Number); return `${b}-${String(new Date(y, m, 0).getDate()).padStart(2, '0')}`; };
  $: judulLaporan = laporan ? `LAPORAN ${laporan.jenis.toUpperCase()} TBS SWADAYA — ${KEBUN} — ${laporan.jenis === 'harian' ? 'TANGGAL' : 'BULAN'} ${laporan.periode}` : '';
  $: totalLaporan = jumlah(laporan?.nota ?? []);

  async function muatLaporan() {
    const jenis = lJenis, periode = jenis === 'harian' ? lTanggal : lBulan;
    const [dari, sampai] = jenis === 'harian' ? [periode, periode] : [`${periode}-01`, akhirBulan(periode)];
    laporan = { jenis, periode, nota: (await api<{ nota: Nota[] }>('/admin/tbs/nota' + query({ dari, sampai }), opsi())).nota };
  }

  async function bayar(n: Nota) {
    if (!akunTbs) { beriTahu('Pilih akun kas TBS.', true); pilihanKas.focus(); return; }
    if (!validasiKolom(tanggalBayar)) return;
    if (!(await konfirmasi(`Bayar tunai ${rpBeli(n.total)} ke ${n.divisi_nama} (${n.nomor}) tanggal ${tglBayar} dari ${namaAkunTbs}?`, { judul: 'Bayar nota TBS', ok: 'Bayar' }))) return;
    void jalan(async () => {
      await api(`/admin/tbs/nota/${n.id}/bayar`, opsi({ method: 'POST', body: { tanggal: tglBayar, akun_id: akunTbs } }));
      beriTahu(`${n.nomor} dibayar dan diposting ke buku kas.`);
      await muatBayar();
      await muatNota();
    }, filterBayar);
  }

  async function batalBayar(n: Nota) {
    if (!(await konfirmasi(`Buku kas mendapat mutasi koreksi (kas masuk) untuk ${n.nomor}.`, { judul: `Batalkan pembayaran ${n.nomor}?`, ok: 'Batalkan pembayaran', bahaya: true }))) return;
    void jalan(async () => {
      await api(`/admin/tbs/nota/${n.id}/batal-bayar`, opsi({ method: 'POST', body: {} }));
      beriTahu(`Pembayaran ${n.nomor} dibatalkan.`);
      await muatBayar();
      await muatNota();
    }, filterBayar);
  }

  // ---------- Divisi ----------
  type FormDivisi = { id?: number; kode: string; nama: string; no_hp: string; aktif: boolean };
  let fd: FormDivisi | null = null;
  async function bukaDivisi(event: MouseEvent, d?: Divisi) {
    pembukaDivisi = event.currentTarget as HTMLElement;
    fd = d ? { id: d.id, kode: d.kode, nama: d.nama, no_hp: d.no_hp ?? '', aktif: d.aktif }
      : { kode: '', nama: '', no_hp: '', aktif: true };
    await tick();
    kodeDivisi.focus();
  }

  async function batalDivisi() {
    fd = null;
    await tick();
    kembalikanFokus('divisi', pembukaDivisi, divisiBaru);
  }

  function simpanDivisi() {
    const f = fd;
    if (!f) return;
    void jalan(async () => {
      await api(f.id ? `/admin/tbs/divisi/${f.id}` : '/admin/tbs/divisi',
        opsi({ method: f.id ? 'PUT' : 'POST', body: { kode: f.kode, nama: f.nama, no_hp: f.no_hp || null, aktif: f.aktif } }));
      fd = null; beriTahu('Divisi disimpan.'); await muatMaster();
    }, pembukaDivisi.isConnected ? pembukaDivisi : divisiBaru);
  }

  // ---------- Kendaraan ----------
  type FormKendaraan = { id?: number; no_polisi: string; driver: string; aktif: boolean };
  let fk: FormKendaraan | null = null;
  async function bukaKendaraan(event: MouseEvent, k?: Kendaraan) {
    pembukaKendaraan = event.currentTarget as HTMLElement;
    fk = k ? { id: k.id, no_polisi: k.no_polisi, driver: k.driver ?? '', aktif: k.aktif } : { no_polisi: '', driver: '', aktif: true };
    await tick();
    noPolisi.focus();
  }

  async function batalKendaraan() {
    fk = null;
    await tick();
    kembalikanFokus('kendaraan', pembukaKendaraan, kendaraanBaru);
  }

  function simpanKendaraan() {
    const f = fk;
    if (!f) return;
    void jalan(async () => {
      await api(f.id ? `/admin/tbs/kendaraan/${f.id}` : '/admin/tbs/kendaraan',
        opsi({ method: f.id ? 'PUT' : 'POST', body: { no_polisi: f.no_polisi, driver: f.driver.trim() || null, aktif: f.aktif } }));
      fk = null; beriTahu('Kendaraan disimpan.'); await muatMaster();
    }, pembukaKendaraan.isConnected ? pembukaKendaraan : kendaraanBaru);
  }

  let kolomTarget: HTMLInputElement;

  async function batalAturan() {
    aturanEdit = aturan.map(a => ({ ...a }));
    targetSampelEdit = targetSampel;
    await tick();
    if (document.activeElement === document.body) kolomTarget.focus();
  }

  function simpanAturan() {
    const di = (v: unknown, min: number, max: number) => typeof v === 'number' && v >= min && v <= max;
    const salah = aturanEdit.find(a => !(di(a.ambang, 0, 100) && di(a.faktor, 0, 1000) && di(a.toleransi, 0, 100)
      && Number.isInteger(a.pembulatan) && di(a.pembulatan, 1, 100000)));
    if (salah) { beriTahu(`Isi ambang (0–100), faktor (0–1000), pembulatan (1–100000 kg) dan toleransi (0–100) untuk ${salah.nama}.`, true); return; }
    void jalan(async () => {
      await api('/admin/tbs/aturan', opsi({ method: 'PUT', body: { aturan: aturanEdit, target_sampel: targetSampelEdit } }));
      beriTahu('Aturan grading disimpan.');
      await muatAturan();
    }, kolomTarget);
  }

  void jalan(async () => { await muatMaster(); await muatNota(); await muatBayar(); });
</script>

{#snippet notifikasi()}
  {#if toast}
    {#key toast}
      <p class="tbs-toast no-print" class:galat={toast.galat} role={toast.galat ? 'alert' : 'status'}>{toast.pesan}</p>
    {/key}
  {/if}
{/snippet}

<div class="beli tbs">
  <div class="beli-tab no-print" role="tablist" aria-label="TBS Swadaya">
    {#each tabs as t, i (t.id)}
      <button type="button" id={'tbs-tab-' + t.id} role="tab" aria-selected={tab === t.id} aria-controls={'tbs-panel-' + t.id}
        tabindex={tab === t.id ? 0 : -1} on:keydown={(e) => tombolTab(e, i)} on:click={() => (tab = t.id)}>{t.label}</button>
    {/each}
  </div>

  {#if !lihat}{@render notifikasi()}{/if}

  <!-- ===== Nota ===== -->
  <div class="panel beli-panel" id="tbs-panel-nota" role="tabpanel" aria-labelledby="tbs-tab-nota" hidden={tab !== 'nota'}>
    <header class="beli-baris-judul">
      <h2>Nota timbang &amp; grading</h2>
      <button class="primary tbs-ikon" type="button" disabled={sibuk || !targetSampel || !divisiAktif.length} bind:this={notaBaru} on:click={baru}><Plus size={18} aria-hidden="true" />Input nota</button>
    </header>
    {#if !divisiAktif.length}<p class="tbs-muted">Tambahkan divisi di tab Divisi terlebih dahulu.</p>{/if}

    {#if form}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Menangani pintasan dari kontrol di dalam formulir.) -->
      <form novalidate class="beli-form kisi tbs-form" aria-label={form.id ? 'Ubah nota' : 'Input nota'} on:keydown={(event) => tombolForm(event, batalNota)} on:submit|preventDefault={(event) => kirim(event, simpan)}>
        <label>Divisi <select required bind:this={pilihanDivisi} bind:value={form.divisi_id}>
          <option value="">Pilih</option>{#each divisiAktif as p (p.id)}<option value={p.id}>{p.kode} — {p.nama}</option>{/each}</select></label>
        <label>Kebun <input maxlength="100" required bind:value={form.kebun} /></label>
        <label>Tanggal <input type="date" required max={hariIni()} bind:value={form.tanggal} /></label>
        <label>Jam timbang <input type="time" required bind:value={form.jam} /></label>
        <label>No. kendaraan <input list="tbs-kendaraan" maxlength="20" required autocomplete="off" placeholder="Pilih atau ketik"
          bind:value={form.no_kendaraan} on:input={pilihKendaraan} /></label>
        <datalist id="tbs-kendaraan">{#each kendaraanAktif as k (k.id)}<option value={k.no_polisi}>{k.driver ?? ''}</option>{/each}</datalist>
        <label>Nama driver <input maxlength="60" required bind:value={form.driver} /></label>
        <label>No. SPB <input maxlength="30" required bind:value={form.no_spb} /></label>
        <label>Janjang tiket timbang <input type="number" min="1" max="9999999" step="1" required bind:value={form.janjang_tiket} /></label>
        <label>Total TBS (kg) <input type="number" min="1" max="1000000000" step="1" required bind:value={form.tbs_kg} /></label>
        <label>Harga TBS (Rp/kg) <input type="number" min="1" max="100000000" step="1" required bind:value={form.harga} /></label>

        <div class="tbs-wide">
          <table class="beli-tabel">
            <caption>Sampel grading (target {angka(targetNota)} janjang) — isi jumlah janjang (kosong = 0); RIPE = min(target, janjang tiket) − kategori lain; LONG STALK tidak ikut total sampel.</caption>
            <thead><tr><th>No</th><th>Deskripsi</th><th class="beli-angka">Janjang</th><th class="beli-angka">Grading (%)</th><th class="beli-angka">Denda (kg)</th></tr></thead>
            <tbody>
              {#each aturan as a, i (a.kategori)}
                {@const b = pratinjau?.baris[i]}
                <tr><td>{i + 1}</td><th scope="row">{a.nama}</th>
                  <td class="beli-angka">{#if a.kategori === RIPE}{b?.janjang ?? ''}{:else}
                    <input class="tbs-jj" type="number" min="0" max="99999" step="1" placeholder="0" aria-label={'Janjang ' + a.nama} bind:value={form.janjang[a.kategori]} />{/if}</td>
                  <td class="beli-angka">{b ? angka(b.persen, 1) : ''}</td>
                  <td class="beli-angka">{b?.denda_kg ? angka(b.denda_kg) : '-'}</td></tr>
              {/each}
            </tbody>
          </table>
          {#if pratinjau && !pratinjau.galat}
            {#if pratinjau.catatan}<p class="tbs-muted" role="status">{pratinjau.catatan}</p>{/if}
            <p class="tbs-ringkas">Potongan <b>{angka(pratinjau.potongan_kg)} kg ({angka(pratinjau.potongan_persen, 4)}%)</b> · Netto <b>{angka(pratinjau.netto_kg)} kg</b> · Total <b>{rpBeli(pratinjau.total)}</b></p>
          {/if}
        </div>
        <div class="tbs-wide tbs-aksi">
          <button class="primary" type="submit" disabled={sibuk} aria-keyshortcuts="Control+Enter Meta+Enter">Simpan</button>
          <button class="secondary" type="button" disabled={sibuk} on:click={batalNota}>Batal</button>
          <small class="tbs-muted">Ctrl/⌘ + Enter untuk simpan · Esc untuk batal</small>
        </div>
      </form>
    {/if}

    <form novalidate class="beli-filter tbs-filter" on:submit|preventDefault={(event) => kirim(event, () => jalan(muatNota))}>
      <label>Dari <input type="date" required bind:value={dari} /></label>
      <label>Sampai <input type="date" required min={dari} bind:value={sampai} /></label>
      <label>Divisi <select bind:value={filterDivisi}><option value="">Semua</option>{#each divisi as p (p.id)}<option value={p.id}>{p.nama}</option>{/each}</select></label>
      <label>Status <select bind:value={filterStatus}><option value="">Semua</option><option value="BELUM">Belum dibayar</option><option value="LUNAS">Sudah dibayar</option></select></label>
      <button class="primary" type="submit" disabled={sibuk} bind:this={filterNota}>Tampilkan</button>
    </form>
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
    <div class="beli-gulir" role="region" aria-label="Daftar nota TBS" tabindex="0"><table class="beli-tabel" aria-busy={sibuk}>
      <thead><tr><th>Nomor</th><th>Tanggal</th><th>Divisi</th><th>Kendaraan</th><th>SPB</th><th class="beli-angka">TBS</th><th class="beli-angka">Potongan</th>
        <th class="beli-angka">Netto</th><th class="beli-angka">Total</th><th>Status</th><th></th></tr></thead>
      <tbody>{#each daftar as n (n.id)}
        <tr><th scope="row">{n.nomor}</th><td>{n.tanggal}</td><td>{n.divisi_nama}</td><td>{n.no_kendaraan ?? '—'}</td><td>{n.no_spb ?? '—'}</td>
          <td class="beli-angka">{angka(n.tbs_kg)}</td><td class="beli-angka">{angka(n.potongan_kg)}</td><td class="beli-angka">{angka(n.netto_kg)}</td>
          <td class="beli-angka">{rpBeli(n.total)}</td>
          <td>{#if n.tgl_bayar}<span class="beli-status">dibayar {n.tgl_bayar}</span>{:else}<span class="beli-status gagal">belum</span>{/if}</td>
          <td class="tbs-tombol">
            <IconButton icon={Printer} label={'Cetak nota ' + n.nomor} hint="Cetak nota" disabled={sibuk} on:click={(event) => buka(n, event)} />
            {#if !n.tgl_bayar}
              <IconButton icon={Pencil} label={'Ubah nota ' + n.nomor} hint="Ubah nota" disabled={sibuk} on:click={(event) => ubah(n, event)} />
              <IconButton icon={Trash2} danger label={'Hapus nota ' + n.nomor} hint="Hapus nota" disabled={sibuk} on:click={() => hapus(n)} />
            {/if}
          </td></tr>
      {:else}<tr><td class="beli-kosong" colspan="11">Belum ada nota pada rentang ini.</td></tr>{/each}</tbody>
    </table></div>
  </div>

  <!-- ===== Pembayaran KAS ===== -->
  <div class="panel beli-panel" id="tbs-panel-bayar" role="tabpanel" aria-labelledby="tbs-tab-bayar" hidden={tab !== 'bayar'}>
    <h2 class="no-print">Pembayaran KAS ke divisi</h2>
    <p class="tbs-muted no-print">"Belum dibayar" menyaring menurut tanggal nota; "Sudah dibayar" menurut tanggal bayar. Pembayaran langsung dicatat sebagai kas keluar (sumber TBS) di akun kas TBS yang dipilih.</p>
    <form novalidate class="beli-filter tbs-filter no-print" on:submit|preventDefault={(event) => kirim(event, () => jalan(muatBayar))}>
      <label>Status <select bind:value={bStatus}><option value="BELUM">Belum dibayar</option><option value="LUNAS">Sudah dibayar</option></select></label>
      <label>Dari <input type="date" required bind:value={bDari} /></label>
      <label>Sampai <input type="date" required min={bDari} bind:value={bSampai} /></label>
      <button class="primary" type="submit" disabled={sibuk} bind:this={filterBayar}>Tampilkan</button>
      {#if bayarFilter.status === 'BELUM'}<label>Akun kas TBS <select bind:this={pilihanKas} bind:value={akunTbs}><option value="">Pilih</option>
        {#each akunKas as a (a.id)}<option value={a.id}>{a.kode} — {a.nama}</option>{/each}</select></label>
        <label>Tanggal bayar <input type="date" required max={hariIni()} bind:this={tanggalBayar} bind:value={tglBayar} /></label>{/if}
      <button class="secondary tbs-ikon" type="button" disabled={!bayarDaftar.length} on:click={() => window.print()}><Printer size={18} aria-hidden="true" />Cetak daftar</button>
    </form>
    <div class:cetak-tbs={!lihat} class="tbs-daftar">
      <h3 class="tbs-judul-cetak">DAFTAR {bayarFilter.status === 'LUNAS' ? 'PEMBAYARAN' : 'TAGIHAN'} TBS SWADAYA — {KEBUN}<br /><small>{bayarFilter.dari} s.d. {bayarFilter.sampai}</small></h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
      <div class="beli-gulir" role="region" aria-label="Daftar pembayaran TBS" tabindex="0"><table class="beli-tabel">
        <thead><tr><th>No</th><th>Nomor</th><th>Tgl nota</th><th>Divisi</th><th class="beli-angka">Netto (kg)</th><th class="beli-angka">Harga</th>
          <th class="beli-angka">Total</th><th>{bayarFilter.status === 'LUNAS' ? 'Tgl bayar' : 'Tanda tangan'}</th><th class="no-print"></th></tr></thead>
        <tbody>{#each bayarDaftar as n, i (n.id)}
          <tr><td>{i + 1}</td><th scope="row">{n.nomor}</th><td>{n.tanggal}</td><td>{n.divisi_nama}</td><td class="beli-angka">{angka(n.netto_kg)}</td>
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

  <!-- ===== Laporan ===== -->
  <div class="panel beli-panel" id="tbs-panel-laporan" role="tabpanel" aria-labelledby="tbs-tab-laporan" hidden={tab !== 'laporan'}>
    <h2 class="no-print">Laporan TBS Swadaya</h2>
    <p class="tbs-muted no-print">Menurut tanggal nota, termasuk nota yang belum dibayar. Harian: rincian per nota. Bulanan: rekap per tanggal.</p>
    <form novalidate class="beli-filter tbs-filter no-print" on:submit|preventDefault={(event) => kirim(event, () => jalan(muatLaporan))}>
      <label>Jenis <select bind:value={lJenis}><option value="harian">Harian</option><option value="bulanan">Bulanan</option></select></label>
      {#if lJenis === 'harian'}<label>Tanggal <input type="date" required max={hariIni()} bind:value={lTanggal} /></label>
      {:else}<label>Bulan <input type="month" required max={hariIni().slice(0, 7)} bind:value={lBulan} /></label>{/if}
      <button class="primary" type="submit" disabled={sibuk} bind:this={filterLaporan}>Tampilkan</button>
      <button class="secondary tbs-ikon" type="button" disabled={!laporan?.nota.length} on:click={() => window.print()}><Printer size={18} aria-hidden="true" />Cetak</button>
      <button class="secondary tbs-ikon" type="button" disabled={!laporan?.nota.length || sibuk}
        on:click={() => laporan && void jalan(() => exportLaporanTbs(laporan!.jenis, laporan!.periode, judulLaporan, laporan!.nota))}><FileSpreadsheet size={18} aria-hidden="true" />Ekspor Excel</button>
    </form>
    {#if laporan}
    <div class:cetak-tbs={!lihat} class="tbs-daftar">
      <h3 class="tbs-judul-cetak">{judulLaporan}</h3>
      <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
      <div class="beli-gulir" role="region" aria-label="Laporan TBS" tabindex="0"><table class="beli-tabel">
        {#if laporan.jenis === 'harian'}
        <caption>Laporan harian {laporan.periode}</caption>
        <thead><tr><th>No</th><th>Nomor</th><th>Divisi</th><th>Kendaraan</th><th>SPB</th><th class="beli-angka">TBS (kg)</th><th class="beli-angka">Potongan</th>
          <th class="beli-angka">Netto (kg)</th><th class="beli-angka">Harga</th><th class="beli-angka">Total</th><th>Status</th></tr></thead>
        <tbody>{#each laporan.nota as n, i (n.id)}
          <tr><td>{i + 1}</td><th scope="row">{n.nomor}</th><td>{n.divisi_nama}</td><td>{n.no_kendaraan ?? '—'}</td><td>{n.no_spb ?? '—'}</td>
            <td class="beli-angka">{angka(n.tbs_kg)}</td><td class="beli-angka">{angka(n.potongan_kg)}</td><td class="beli-angka">{angka(n.netto_kg)}</td>
            <td class="beli-angka">{rpBeli(n.harga)}</td><td class="beli-angka">{rpBeli(n.total)}</td><td>{n.tgl_bayar ? 'dibayar ' + n.tgl_bayar : 'belum'}</td></tr>
        {:else}<tr><td class="beli-kosong" colspan="11">Tidak ada nota.</td></tr>{/each}</tbody>
        <tfoot><tr><th colspan="5" scope="row">Total ({totalLaporan.nota} nota)</th><td class="beli-angka">{angka(totalLaporan.tbs_kg)}</td>
          <td class="beli-angka">{angka(totalLaporan.potongan_kg)}</td><td class="beli-angka">{angka(totalLaporan.netto_kg)}</td><td></td>
          <td class="beli-angka"><strong>{rpBeli(totalLaporan.total)}</strong></td><td></td></tr></tfoot>
        {:else}
        <caption>Laporan bulanan {laporan.periode}</caption>
        <thead><tr><th>Tanggal</th><th class="beli-angka">Jumlah nota</th><th class="beli-angka">TBS (kg)</th><th class="beli-angka">Potongan</th>
          <th class="beli-angka">Netto (kg)</th><th class="beli-angka">Total</th><th class="beli-angka">Sudah dibayar</th></tr></thead>
        <tbody>{#each rekapHarian(laporan.nota) as r (r.tanggal)}
          <tr><th scope="row">{r.tanggal}</th><td class="beli-angka">{r.nota}</td><td class="beli-angka">{angka(r.tbs_kg)}</td><td class="beli-angka">{angka(r.potongan_kg)}</td>
            <td class="beli-angka">{angka(r.netto_kg)}</td><td class="beli-angka">{rpBeli(r.total)}</td><td class="beli-angka">{rpBeli(r.dibayar)}</td></tr>
        {:else}<tr><td class="beli-kosong" colspan="7">Tidak ada nota.</td></tr>{/each}</tbody>
        <tfoot><tr><th scope="row">Total</th><td class="beli-angka">{totalLaporan.nota}</td><td class="beli-angka">{angka(totalLaporan.tbs_kg)}</td>
          <td class="beli-angka">{angka(totalLaporan.potongan_kg)}</td><td class="beli-angka">{angka(totalLaporan.netto_kg)}</td>
          <td class="beli-angka"><strong>{rpBeli(totalLaporan.total)}</strong></td><td class="beli-angka">{rpBeli(totalLaporan.dibayar)}</td></tr></tfoot>
        {/if}
      </table></div>
    </div>
    {/if}
  </div>

  <!-- ===== Divisi ===== -->
  <div class="panel beli-panel" id="tbs-panel-divisi" role="tabpanel" aria-labelledby="tbs-tab-divisi" hidden={tab !== 'divisi'}>
    <header class="beli-baris-judul">
      <h2>Divisi</h2>
      <button class="primary tbs-ikon" type="button" disabled={sibuk} bind:this={divisiBaru} on:click={(event) => bukaDivisi(event)}><Plus size={18} aria-hidden="true" />Tambah divisi</button>
    </header>
    {#if fd}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Menangani pintasan dari kontrol di dalam formulir.) -->
      <form novalidate class="beli-form kisi tbs-form" aria-label={fd.id ? 'Ubah divisi' : 'Tambah divisi'} on:keydown={(event) => tombolForm(event, batalDivisi)} on:submit|preventDefault={(event) => kirim(event, simpanDivisi)}>
        <label>Kode divisi <input maxlength="20" required bind:this={kodeDivisi} bind:value={fd.kode} /></label>
        <label>Nama <input maxlength="100" required bind:value={fd.nama} /></label>
        <label>No. HP <input maxlength="30" bind:value={fd.no_hp} /></label>
        <label class="check"><input type="checkbox" bind:checked={fd.aktif} /> Aktif</label>
        <div class="tbs-wide tbs-aksi">
          <button class="primary" type="submit" disabled={sibuk} aria-keyshortcuts="Control+Enter Meta+Enter">Simpan</button>
          <button class="secondary" type="button" disabled={sibuk} on:click={batalDivisi}>Batal</button>
          <small class="tbs-muted">Ctrl/⌘ + Enter untuk simpan · Esc untuk batal</small>
        </div>
      </form>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
    <div class="beli-gulir" role="region" aria-label="Daftar divisi" tabindex="0"><table class="beli-tabel">
      <thead><tr><th>Kode</th><th>Nama</th><th>No. HP</th><th></th></tr></thead>
      <tbody>{#each divisi as p (p.id)}
        <tr><th scope="row">{p.kode}</th><td>{p.nama}{#if !p.aktif} <span class="beli-status gagal">nonaktif</span>{/if}</td><td>{p.no_hp ?? '—'}</td>
          <td><IconButton icon={Pencil} label={'Ubah divisi ' + p.nama} hint="Ubah divisi" disabled={sibuk} on:click={(event) => bukaDivisi(event, p)} /></td></tr>
      {:else}<tr><td class="beli-kosong" colspan="4">Belum ada divisi.</td></tr>{/each}</tbody>
    </table></div>
  </div>

  <!-- ===== Kendaraan ===== -->
  <div class="panel beli-panel" id="tbs-panel-kendaraan" role="tabpanel" aria-labelledby="tbs-tab-kendaraan" hidden={tab !== 'kendaraan'}>
    <header class="beli-baris-judul">
      <h2>Kendaraan</h2>
      <button class="primary tbs-ikon" type="button" disabled={sibuk} bind:this={kendaraanBaru} on:click={(event) => bukaKendaraan(event)}><Plus size={18} aria-hidden="true" />Tambah kendaraan</button>
    </header>
    {#if fk}
      <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Menangani pintasan dari kontrol di dalam formulir.) -->
      <form novalidate class="beli-form kisi tbs-form" aria-label={fk.id ? 'Ubah kendaraan' : 'Tambah kendaraan'} on:keydown={(event) => tombolForm(event, batalKendaraan)} on:submit|preventDefault={(event) => kirim(event, simpanKendaraan)}>
        <label>No. polisi <input maxlength="20" required bind:this={noPolisi} bind:value={fk.no_polisi} /></label>
        <label>Driver default <input maxlength="60" bind:value={fk.driver} /></label>
        <label class="check"><input type="checkbox" bind:checked={fk.aktif} /> Aktif</label>
        <div class="tbs-wide tbs-aksi">
          <button class="primary" type="submit" disabled={sibuk} aria-keyshortcuts="Control+Enter Meta+Enter">Simpan</button>
          <button class="secondary" type="button" disabled={sibuk} on:click={batalKendaraan}>Batal</button>
          <small class="tbs-muted">Ctrl/⌘ + Enter untuk simpan · Esc untuk batal</small>
        </div>
      </form>
    {/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (Area tabel dapat digulir dengan keyboard.) -->
    <div class="beli-gulir" role="region" aria-label="Daftar kendaraan" tabindex="0"><table class="beli-tabel">
      <thead><tr><th>No. polisi</th><th>Driver default</th><th></th></tr></thead>
      <tbody>{#each kendaraan as k (k.id)}
        <tr><th scope="row">{k.no_polisi}{#if !k.aktif} <span class="beli-status gagal">nonaktif</span>{/if}</th><td>{k.driver ?? '—'}</td>
          <td><IconButton icon={Pencil} label={'Ubah kendaraan ' + k.no_polisi} hint="Ubah kendaraan" disabled={sibuk} on:click={(event) => bukaKendaraan(event, k)} /></td></tr>
      {:else}<tr><td class="beli-kosong" colspan="3">Belum ada kendaraan.</td></tr>{/each}</tbody>
    </table></div>
  </div>

  <!-- ===== Aturan ===== -->
  <div class="panel beli-panel" id="tbs-panel-aturan" role="tabpanel" aria-labelledby="tbs-tab-aturan" hidden={tab !== 'aturan'}>
    <h2>Aturan denda grading</h2>
    <p class="tbs-muted">Grading % = janjang × 100 ÷ target sampel. Denda (kg) = max(0, grading % − ambang %) × faktor % × netto, dibulatkan ke kelipatan pembulatan terdekat. Toleransi hanya penanda laporan, tidak memengaruhi denda. Sesuaikan dengan aturan POM; perubahan berlaku untuk nota yang disimpan berikutnya.</p>
    <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Menangani pintasan dari kontrol di dalam formulir.) -->
    <form novalidate aria-label="Aturan denda grading" on:keydown={(event) => tombolForm(event, aturanBerubah ? batalAturan : undefined)} on:submit|preventDefault={(event) => kirim(event, simpanAturan)}>
      <label>Target sampel (janjang)
        <input class="tbs-jj" type="number" min="1" max="99999" step="1" required bind:this={kolomTarget} bind:value={targetSampelEdit} />
      </label>
      <table class="beli-tabel tbs-aturan">
        <thead><tr><th>Kategori</th><th class="beli-angka">Ambang (%)</th><th class="beli-angka">Faktor netto (%)</th><th class="beli-angka">Pembulatan (kg)</th><th class="beli-angka">Toleransi (%)</th></tr></thead>
        <tbody>{#each aturanEdit as a (a.kategori)}
          <tr><th scope="row">{a.nama}</th>
            <td class="beli-angka"><input type="number" min="0" max="100" step="0.01" required aria-label={'Ambang ' + a.nama} bind:value={a.ambang} /></td>
            <td class="beli-angka"><input type="number" min="0" max="1000" step="0.01" required aria-label={'Faktor netto ' + a.nama} bind:value={a.faktor} /></td>
            <td class="beli-angka"><input type="number" min="1" max="100000" step="1" required aria-label={'Pembulatan ' + a.nama} bind:value={a.pembulatan} /></td>
            <td class="beli-angka"><input type="number" min="0" max="100" step="0.01" required aria-label={'Toleransi ' + a.nama} bind:value={a.toleransi} /></td></tr>
        {/each}</tbody>
      </table>
      <div class="tbs-aksi">
        <button class="primary" type="submit" disabled={sibuk || !aturanBerubah} aria-keyshortcuts="Control+Enter Meta+Enter">Simpan aturan</button>
        <button class="secondary" type="button" disabled={sibuk || !aturanBerubah} on:click={batalAturan}>Batalkan perubahan</button>
        <small class="tbs-muted">Ctrl/⌘ + Enter untuk simpan · Esc untuk batal</small>
      </div>
      {#if aturanBerubah}<p class="tbs-muted" role="status">Ada perubahan yang belum disimpan; input nota masih memakai aturan tersimpan.</p>{/if}
    </form>
  </div>
</div>

<dialog class="modal tbs-modal" bind:this={dialogNota} aria-label={lihat ? 'Nota ' + lihat.nomor : undefined}
  on:close={selesaiCetak} on:keydown={tombolDialog}>
  {#if lihat}
    <div class="row no-print"><strong>{lihat.nomor}</strong>
      <span><button class="primary tbs-ikon" type="button" bind:this={cetakNota} on:click={() => window.print()}><Printer size={18} aria-hidden="true" />Cetak nota</button>
      <button class="icon" type="button" aria-label="Tutup" bind:this={tutupNota} on:click={() => dialogNota.close()}><X size={20} aria-hidden="true" /></button></span></div>
    <NotaTbs nota={lihat} />
    {@render notifikasi()}
  {/if}
</dialog>

<style>
  .beli-tab button { border-bottom: 3px solid transparent; }
  .beli-tab button[aria-selected='true'] { border-bottom-color: var(--beli-focus); }
  .tbs-toast { position: fixed; inset: auto 16px calc(16px + env(safe-area-inset-bottom)) auto; z-index: 1000;
    box-sizing: border-box; max-width: min(420px, calc(100vw - 32px)); margin: 0; padding: 12px 16px;
    border-radius: 10px; background: #14532d; color: white; box-shadow: 0 4px 16px #0003; overflow-wrap: anywhere; pointer-events: none; }
  .tbs-toast.galat { background: #991b1b; }
  .tbs-muted { color: var(--beli-muted); font-size: .875rem; max-width: 72ch; }
  .tbs-form, .tbs-filter { margin: 16px 0; }
  .tbs-filter { display: flex; flex-wrap: wrap; gap: 8px; align-items: end; }
  .tbs-filter :is(input, select, button) { min-height: 44px; }
  .tbs-wide { grid-column: 1 / -1; }
  .tbs-aksi small { flex-basis: 100%; }
  .tbs-aksi { display: flex; gap: 8px; flex-wrap: wrap; margin-top: 12px; }
  .tbs-jj, .tbs-aturan input { width: 7em; text-align: right; }
  .tbs-aturan { max-width: 520px; }
  .tbs-ringkas { margin: 8px 0 0; }
  .tbs-tombol { display: flex; gap: 6px; flex-wrap: wrap; }
  .tbs-ikon { display: inline-flex; align-items: center; gap: 6px; }
  .tbs-judul-cetak { display: none; text-align: center; }
  .beli-gulir:focus-visible, .tbs-modal button:focus-visible { outline: 2px solid var(--beli-focus, #17863c); outline-offset: 2px; }
  .tbs-modal::backdrop { background: #071f13a8; }
  .tbs-modal { border: 0; max-width: 1000px; width: 96vw; max-height: 94vh; overflow: auto; }
  .tbs-modal .row { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-bottom: 8px; }
  caption { color: var(--beli-muted); font-size: .875rem; padding: 8px 0; text-align: left; }
  tfoot { background: var(--beli-soft); }
  @media print {
    .tbs-daftar:global(.cetak-tbs), .tbs-daftar:global(.cetak-tbs *) { visibility: visible; }
    .tbs-daftar:global(.cetak-tbs) { position: absolute; left: 0; top: 0; width: 100%; }
    .tbs-judul-cetak { display: block; }
    .beli-gulir { overflow: visible; }
    .tbs-modal[open] { position: absolute; inset: 0 auto auto 0; margin: 0; padding: 0; width: 100%; max-width: none; background: #fff; box-shadow: none; max-height: none; overflow: visible; }
    .tbs-modal::backdrop { display: none; }
  }
</style>
