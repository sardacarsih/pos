<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { ArrowDown, CalendarDays, Pencil, RefreshCw } from '@lucide/svelte';
  import { api, query } from './api';
  import { statusPeriode, type RespPeriode } from './topbar';

  export let onStatus: (status: RespPeriode) => void = () => {};

  const bagian = [
    { id: 'remise1', label: 'Remise 1' },
    { id: 'remise2', label: 'Remise 2' },
    { id: 'bulanan', label: 'Bulanan' }
  ] as const;
  const batas = [
    { id: 'dari', label: 'Mulai' },
    { id: 'sampai', label: 'Selesai' }
  ] as const;
  type Bagian = typeof bagian[number];
  type Batas = typeof batas[number];
  type Rentang = { dari: string | null; sampai: string | null; ditutup: boolean };
  type Jadwal = { periode: number; bulan: string } & Record<Bagian['id'], Rentang>;
  type Hasil = { status: 'disimpan'; jadwal: Jadwal } | { status: 'perlu_konfirmasi'; peringatan: string[] };

  const endpoint = '/admin/pengaturan-periode';
  const format = new Intl.DateTimeFormat('id-ID', { dateStyle: 'medium', timeZone: 'UTC' });
  const tampilTanggal = (tanggal: string | null) => tanggal ? format.format(new Date(tanggal)) : '—';
  let tahun = Number(new Intl.DateTimeFormat('en', { year: 'numeric', timeZone: 'Asia/Jakarta' }).format());
  let daftar: Jadwal[] = [];
  const formatBulan = new Intl.DateTimeFormat('id-ID', { month: 'long', timeZone: 'UTC' });
  let status: (RespPeriode & { tanggal?: string }) | null = null;
  let loadingStatus = true, statusGagal = '';
  let tujuan: number;
  $: tujuan = status?.periode ?? Number(status?.tanggal?.slice(0, 7).replace('-', ''));
  $: ringkasan = statusPeriode(status);
  $: namaAktif = status?.periode
    ? `${formatBulan.format(new Date(Date.UTC(Math.floor(status.periode / 100), status.periode % 100 - 1)))} ${Math.floor(status.periode / 100)}`
    : '';

  let loading = true, saving = false, loadError = '', saveError = '', notice = '';
  const statusRentang = ({ditutup, dari, sampai}: Rentang) =>
    ditutup ? 'Ditutup' : dari && sampai ? 'Terbuka' : dari || sampai ? 'Belum lengkap' : 'Belum diatur';
  let dialogStatus: HTMLDialogElement;
  let ubahStatus: { jadwal: Jadwal; grup: Bagian } | undefined;
  let statusError = '';

  function pilihStatus(jadwal: Jadwal, grup: Bagian) {
    ubahStatus = { jadwal, grup };
    statusError = '';
    dialogStatus.showModal();
  }

  async function simpanStatus() {
    if (!ubahStatus || saving) return;
    const { jadwal, grup } = ubahStatus;
    const sebelumnya = jadwal[grup.id];
    const ditutup = !sebelumnya.ditutup;
    saving = true;
    statusError = '';
    try {
      const hasil = await api<Jadwal>(endpoint + '/' + jadwal.periode + '/status', {
        method: 'PUT',
        body: { bagian: grup.id, ditutup, sebelumnya }
      });
      daftar = daftar.map(row => row.periode === jadwal.periode ? hasil : row);
      notice = `${grup.label} ${jadwal.bulan} ${ditutup ? 'ditutup' : 'dibuka'}.`;
      dialogStatus.close();
      await loadStatus();
    } catch (e) {
      statusError = (e as Error).message;
    } finally {
      saving = false;
    }
  }

  let dialogHapus: HTMLDialogElement;
  let hapus: Jadwal | undefined;
  let hapusError = '';
  const bisaHapus = (row: Jadwal) =>
    bagian.every(({ id }) => !row[id].ditutup) &&
    bagian.some(({ id }) => row[id].dari !== null || row[id].sampai !== null);

  function bukaHapus(row: Jadwal) {
    hapus = row;
    hapusError = '';
    dialogHapus.showModal();
  }

  async function kosongkan() {
    if (!hapus || saving) return;
    const { periode, remise1, remise2, bulanan } = hapus;
    saving = true;
    hapusError = '';
    try {
      const hasil = await api<Jadwal>(endpoint + '/' + periode, {
        method: 'DELETE',
        body: { remise1, remise2, bulanan }
      });
      daftar = daftar.map(row => row.periode === periode ? hasil : row);
      notice = 'Jadwal periode dikosongkan.';
      dialogHapus.close();
      await loadStatus();
    } catch (e) {
      hapusError = (e as Error).message;
    } finally {
      saving = false;
    }
  }

  let peringatan: string[] = [];
  let dialog: HTMLDialogElement;
  let tanggal = '';
  let edit: { jadwal: Jadwal; bagian: Bagian; batas: Batas } | undefined;

  onMount(muatUlang);

  async function loadStatus() {
    loadingStatus = true;
    statusGagal = '';
    try {
      const hasil = await api<RespPeriode & { tanggal?: string }>('/periode/status');
      if (typeof hasil.terbuka !== 'boolean') throw new Error('Status periode gagal dimuat.');
      status = hasil;
      onStatus(hasil);
    } catch (e) {
      status = null;
      statusGagal = (e as Error).message;
    } finally {
      loadingStatus = false;
    }
  }

  function muatUlang() {
    void load();
    void loadStatus();
  }

  async function keJadwal() {
    const periode = tujuan;
    if (!periode) return;
    const tahunTujuan = Math.floor(periode / 100);
    if (tahunTujuan < 2000 || tahunTujuan > 2100) return;
    if (tahun !== tahunTujuan || !daftar.length) {
      tahun = tahunTujuan;
      await load();
    }
    await tick();
    const heading = document.getElementById(`jadwal-${periode}`);
    heading?.focus();
    heading?.scrollIntoView({ block: 'start' });
  }

  async function load() {
    loading = true;
    daftar = [];
    loadError = '';
    notice = '';
    try {
      daftar = await api<Jadwal[]>(endpoint + query({ tahun }));
    } catch (e) {
      loadError = (e as Error).message;
    } finally {
      loading = false;
    }
  }

  function buka(jadwal: Jadwal, grup: Bagian, sisi: Batas) {
    edit = { jadwal, bagian: grup, batas: sisi };
    tanggal = jadwal[grup.id][sisi.id] ?? '';
    saveError = '';
    peringatan = [];
    dialog.showModal();
  }

  async function simpan(konfirmasi: string[]) {
    if (!edit || saving) return;
    const { jadwal, bagian, batas } = edit;
    saving = true;
    saveError = '';
    try {
      const hasil = await api<Hasil>(endpoint + '/' + jadwal.periode, {
        method: 'PATCH',
        body: {
          bagian: bagian.id, batas: batas.id, tanggal: tanggal || null,
          sebelumnya: jadwal[bagian.id], konfirmasi
        }
      });
      if (hasil.status === 'perlu_konfirmasi') {
        peringatan = hasil.peringatan;
      } else {
        daftar = daftar.map(row => row.periode === jadwal.periode ? hasil.jadwal : row);
        notice = 'Tanggal periode tersimpan.';
        dialog.close();
        await loadStatus();
      }
    } catch (e) {
      saveError = (e as Error).message;
    } finally {
      saving = false;
    }
  }
</script>

<div class="pengaturan-periode">
  <section class="panel ringkasan" aria-labelledby="periode-berlaku" aria-busy={loadingStatus}>
    <div class="ringkasan-isi">
      <span class="ikon-kalender"><CalendarDays size={24} aria-hidden="true" /></span>
      <div>
        <h2 id="periode-berlaku">Periode transaksi saat ini</h2>
        {#if loadingStatus}
          <p class="keterangan" role="status">Memuat status periode…</p>
        {:else if statusGagal}
          <p class="error" role="alert">{statusGagal}</p>
          <button class="secondary" type="button" on:click={loadStatus}>Coba lagi</button>
        {:else if namaAktif && status}
          <p class="nama-periode">{namaAktif}</p>
          <p class="keterangan tanggal-numerik">{tampilTanggal(status.dari ?? null)} – {tampilTanggal(status.sampai ?? null)}</p>
          <span class="status" class:terbuka={status.terbuka} class:peringatan={!status.terbuka}>
            {status.terbuka ? 'Terbuka' : status.kode === 'PERIODE_TUTUP' ? 'Ditutup' : 'Belum valid'}
          </span>
          {#if !status.terbuka && ringkasan}<p class="keterangan">{ringkasan.judul}</p>{/if}
        {:else}
          <p class="nama-periode">Belum ada periode aktif</p>
          <p class="keterangan">Atur tanggal mulai dan selesai pada bagian Bulanan agar jadwal mencakup hari ini.</p>
        {/if}
      </div>
    </div>
    {#if !loadingStatus && tujuan && Math.floor(tujuan / 100) >= 2000 && Math.floor(tujuan / 100) <= 2100}
      <button type="button" class="primary tombol-ikon" disabled={loading || saving} on:click={keJadwal}>
        {namaAktif ? 'Kelola jadwal periode' : 'Atur jadwal bulan ini'}
        <ArrowDown size={16} aria-hidden="true" />
      </button>
    {/if}
  </section>

  <section class="panel daftar" aria-labelledby="judul-jadwal">
    <div class="kepala-daftar">
      <div>
        <h2 id="judul-jadwal">Jadwal periode</h2>
        <p class="keterangan">Kelola tanggal dan status Remise 1, Remise 2, dan Bulanan.</p>
      </div>
      <div class="toolbar filter">
        <div class="filter-tahun">
          <label for="tahun-jadwal-periode">Tahun</label>
          <select id="tahun-jadwal-periode" bind:value={tahun} on:change={load} disabled={loading || saving}>
            {#each Array.from({ length: 101 }, (_, i) => 2100 - i) as pilihan}
              <option value={pilihan}>{pilihan}</option>
            {/each}
          </select>
        </div>
        <button class="secondary tombol-ikon" type="button" on:click={muatUlang} disabled={loading || loadingStatus || saving}>
          <RefreshCw size={16} aria-hidden="true" /> Muat ulang
        </button>
      </div>
    </div>
    {#if notice}<p class="notice" role="status">{notice}</p>{/if}
    {#if loading}
      <p class="keadaan" role="status">Memuat jadwal periode…</p>
    {:else if loadError}
      <p class="error" role="alert">{loadError}</p>
    {:else if !daftar.length}
      <p class="keadaan">Belum ada jadwal periode untuk tahun {tahun}.</p>
    {:else}
      {#each daftar as row (row.periode)}
        <section class="bulan">
          <div class="kepala-bulan" class:bulan-berlaku={row.periode === status?.periode}>
            <h3 id={`jadwal-${row.periode}`} tabindex="-1">{row.bulan} {Math.floor(row.periode / 100)}</h3>
            {#if bisaHapus(row)}
              <button class="aksi-baris aksi-hapus" type="button" disabled={saving}
                aria-label={`Kosongkan jadwal ${row.bulan} ${Math.floor(row.periode / 100)}`}
                on:click={() => bukaHapus(row)}>Kosongkan jadwal</button>
            {/if}
          </div>
          <!-- svelte-ignore a11y_no_redundant_roles (pertahankan semantik tabel saat tampilan seluler memakai grid) -->
          <table role="table" aria-labelledby={`jadwal-${row.periode}`}>
            <thead>
              <tr>
              <th scope="col" role="columnheader">Bagian</th>
              <th scope="col" role="columnheader">Mulai</th>
              <th scope="col" role="columnheader">Selesai</th>
              <th scope="col" role="columnheader">Status</th>
              <th scope="col" role="columnheader">Tindakan</th>
            </tr></thead>
            <!-- svelte-ignore a11y_no_redundant_roles (tbody memakai display block pada seluler) -->
            <tbody role="rowgroup">
              {#each bagian as grup}
                {@const rentang = row[grup.id]}
                <!-- svelte-ignore a11y_no_redundant_roles (baris memakai display grid pada seluler) -->
                <tr role="row">
                  <th scope="row" role="rowheader">{grup.label}</th>
                  {#each batas as sisi}
                    <td role="cell" class="tanggal-numerik" class:mulai={sisi.id === 'dari'} class:selesai={sisi.id === 'sampai'}>
                      <span class="label-seluler" aria-hidden="true">{sisi.label}</span>
                      {#if rentang.ditutup}
                        <span>{tampilTanggal(rentang[sisi.id])}</span>
                      {:else}
                        <button class="aksi-baris edit-tanggal" type="button" disabled={saving}
                          aria-label={`Ubah tanggal ${sisi.label.toLowerCase()} ${grup.label} ${row.bulan} ${Math.floor(row.periode / 100)}`}
                          on:click={() => buka(row, grup, sisi)}>
                          {rentang[sisi.id] ? tampilTanggal(rentang[sisi.id]) : 'Atur tanggal'}
                          <Pencil size={13} aria-hidden="true" />
                        </button>
                      {/if}
                    </td>
                  {/each}
                  <td role="cell" class="kolom-status">
                    <span class="status" class:terbuka={statusRentang(rentang) === 'Terbuka'}
                      class:peringatan={rentang.ditutup || statusRentang(rentang) === 'Belum lengkap'}>
                      {statusRentang(rentang)}
                    </span>
                  </td>
                  <td role="cell" class="kolom-aksi">
                    {#if rentang.dari && rentang.sampai}
                      <button class="secondary aksi-baris" type="button" disabled={saving}
                        aria-label={`${rentang.ditutup ? 'Buka' : 'Tutup'} ${grup.label} ${row.bulan} ${Math.floor(row.periode / 100)}`}
                        on:click={() => pilihStatus(row, grup)}>
                        {rentang.ditutup ? 'Buka periode' : 'Tutup periode'}
                      </button>
                    {/if}
                  </td>
                </tr>
              {/each}
            </tbody>
          </table>
        </section>
      {/each}
    {/if}
  </section>
</div>

<dialog bind:this={dialog} aria-labelledby="judul-edit-periode" on:cancel={(e) => { if (saving) e.preventDefault(); }}>
  {#if edit}
    <form on:submit|preventDefault={() => simpan(peringatan)}>
      <h3 id="judul-edit-periode">{edit.bagian.label} · {edit.jadwal.bulan} {Math.floor(edit.jadwal.periode / 100)}</h3>
      <label>Tanggal {edit.batas.label.toLowerCase()}
        <input type="date" min="0001-01-01" max="9999-12-31" bind:value={tanggal}
          disabled={saving} on:input={() => { peringatan = []; saveError = ''; }} />
      </label>
      {#if tanggal !== (edit.jadwal[edit.bagian.id][edit.batas.id] ?? '')}
        <p class="keterangan">{edit.bagian.id === 'bulanan'
          ? 'Perubahan rentang bulanan dapat mengubah periode yang berlaku untuk transaksi pada tanggal terkait.'
          : 'Perubahan rentang remise dapat mengubah remise yang digunakan untuk menentukan akses transaksi pada tanggal terkait.'}</p>
      {/if}
      {#if peringatan.length}
        <div role="alert">
          <p>Jadwal tidak berkesinambungan. Tetap simpan?</p>
          <ul>{#each peringatan as pesan}<li>{pesan}</li>{/each}</ul>
        </div>
      {/if}
      {#if saveError}<p class="error" role="alert">{saveError}</p>{/if}
      <div class="toolbar">
        <button class="secondary" type="button" disabled={saving} on:click={() => dialog.close()}>Batal</button>
        <button class="primary" disabled={saving}>{saving ? 'Menyimpan…' : peringatan.length ? 'Tetap simpan' : 'Simpan'}</button>
      </div>
    </form>
  {/if}
</dialog>

<dialog bind:this={dialogStatus} aria-labelledby="judul-status-periode" on:cancel={(e) => { if (saving) e.preventDefault(); }}>
  {#if ubahStatus}
    {@const ditutup = ubahStatus.jadwal[ubahStatus.grup.id].ditutup}
    {@const aksi = ditutup ? 'Buka' : 'Tutup'}
    <form on:submit|preventDefault={simpanStatus}>
      <h3 id="judul-status-periode">{aksi} {ubahStatus.grup.label} · {ubahStatus.jadwal.bulan} {Math.floor(ubahStatus.jadwal.periode / 100)}?</h3>
      {#if ubahStatus.grup.id === 'bulanan'}
        <p>{ditutup
          ? 'Transaksi anggota dengan skema Bulanan dapat dilanjutkan sesuai jadwal dan status remise.'
          : 'Transaksi anggota dengan skema Bulanan pada periode ini akan diblokir.'}</p>
      {:else}
        <p>{ditutup
          ? 'Transaksi pada remise ini dapat dilanjutkan sesuai jadwal dan aturan periode yang berlaku.'
          : 'Transaksi yang masuk ke remise ini akan diblokir.'}</p>
      {/if}
      <p>{ditutup
        ? 'Jika tagihan sudah terbentuk, pembukaan kembali memerlukan penanganan di BackOffice.'
        : 'Periode dapat dibuka kembali dari sini selama tagihan belum terbentuk.'}</p>
      {#if statusError}<p class="error" role="alert">{statusError}</p>{/if}
      <div class="toolbar">
        <button class="secondary" type="button" disabled={saving} on:click={() => dialogStatus.close()}>Batal</button>
        <button class="primary" disabled={saving}>{saving ? 'Memproses…' : aksi + ' periode'}</button>
      </div>
    </form>
  {/if}
</dialog>

<dialog bind:this={dialogHapus} aria-labelledby="judul-hapus-periode" on:cancel={(e) => { if (saving) e.preventDefault(); }}>
  {#if hapus}
    <form on:submit|preventDefault={kosongkan}>
      <h3 id="judul-hapus-periode">Kosongkan jadwal {hapus.bulan} {Math.floor(hapus.periode / 100)}?</h3>
      <p>Semua tanggal Remise 1, Remise 2, dan Bulanan akan dikosongkan. Jadwal hanya dapat dikosongkan jika berada di luar tanggal hari ini dan belum dipakai untuk transaksi, angsuran, atau tagihan.</p>
      {#if hapusError}<p class="error" role="alert">{hapusError}</p>{/if}
      <div class="toolbar">
        <button class="secondary" type="button" disabled={saving} on:click={() => dialogHapus.close()}>Batal</button>
        <button class="primary" disabled={saving}>{saving ? 'Memproses…' : 'Kosongkan jadwal'}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  .pengaturan-periode, dialog {
    --periode-line: #dce7df;
    --periode-muted: #50665a;
    --periode-surface: #fff;
    --periode-subtle: #f4f8f4;
    --periode-accent: #175d34;
    --periode-accent-soft: #e7f3ea;
    --periode-warning: #725014;
    --periode-warning-soft: #fff2d5;
    --periode-danger: #922e26;
  }
  :global(.dark) .pengaturan-periode, :global(.dark) dialog {
    --periode-line: #34493c;
    --periode-muted: #adc3b4;
    --periode-surface: #172a21;
    --periode-subtle: #12231b;
    --periode-accent: #9ae6b5;
    --periode-accent-soft: #203c2d;
    --periode-warning: #f4d48a;
    --periode-warning-soft: #3b301b;
    --periode-danger: #ffc2b7;
  }
  .pengaturan-periode { display: grid; gap: 16px; }
  .panel { border: 1px solid var(--periode-line); padding: clamp(14px, 2vw, 24px); }
  .ringkasan, .kepala-daftar, .kepala-bulan, .toolbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 12px;
  }
  .ringkasan { background: var(--periode-subtle); align-items: flex-end; }
  .ringkasan-isi { display: flex; gap: 14px; min-width: 0; }
  .ikon-kalender {
    display: grid;
    place-items: center;
    flex: 0 0 44px;
    height: 44px;
    border-radius: 12px;
    color: var(--periode-accent);
    background: var(--periode-accent-soft);
  }
  .ringkasan h2 { font: 700 .875rem 'DM Sans', sans-serif; letter-spacing: 0; color: var(--periode-muted); }
  .nama-periode { font: 700 clamp(1.35rem, 3vw, 2rem)/1.2 Poppins, sans-serif; letter-spacing: -.04em; margin: 6px 0; }
  .keterangan { margin: 5px 0 0; color: var(--periode-muted); font-size: .875rem; line-height: 1.5; }
  .ringkasan .status { margin-top: 10px; }
  .ringkasan .error { margin: 8px 0; }
  .tombol-ikon { display: inline-flex; align-items: center; justify-content: center; gap: 8px; }
  .kepala-daftar { margin-bottom: 16px; align-items: end; }
  .filter-tahun { display: flex; align-items: center; gap: 8px; }
  .filter label { margin: 0; }
  .filter select { margin: 0; }
  .secondary { color: var(--periode-accent); background: var(--periode-accent-soft); }
  button, select { min-height: 44px; }
  button:focus-visible { outline: 2px solid var(--periode-accent); outline-offset: 2px; }
  .secondary:hover, .aksi-baris:hover { box-shadow: inset 0 0 0 1px currentColor; }
  .bulan { border: 1px solid var(--periode-line); border-radius: 12px; }
  .bulan + .bulan { margin-top: 12px; }
  .kepala-bulan { background: var(--periode-subtle); border-radius: 11px 11px 0 0; padding: 4px 14px; min-height: 52px; }
  .bulan-berlaku { background: var(--periode-accent-soft); }
  .kepala-bulan h3 { margin: 0; scroll-margin-top: 100px; }
  table { width: 100%; border-collapse: collapse; table-layout: fixed; font-size: .875rem; }
  th, td { padding: 8px 14px; text-align: left; border-top: 1px solid var(--periode-line); }
  thead th { color: var(--periode-muted); font-size: .8rem; }
  .tanggal-numerik { font-variant-numeric: tabular-nums; }
  .status { display: inline-block; border-radius: 99px; padding: 4px 9px; font-size: .75rem; font-weight: 700; color: var(--periode-muted); background: var(--periode-subtle); }
  .status.terbuka { color: var(--periode-accent); background: var(--periode-accent-soft); }
  .status.peringatan { color: var(--periode-warning); background: var(--periode-warning-soft); }
  .aksi-baris { font: inherit; font-size: .8rem; font-weight: 700; border-radius: 10px; padding: 6px 9px; }
  .edit-tanggal { display: inline-flex; align-items: center; gap: 6px; color: var(--periode-accent); text-align: left; margin-left: -9px; }
  .edit-tanggal :global(svg) { flex-shrink: 0; }
  .aksi-hapus { color: var(--periode-danger); }
  .label-seluler { display: none; }
  .keadaan { margin: 0; padding: 24px 12px; text-align: center; color: var(--periode-muted); background: var(--periode-subtle); border-radius: 12px; }
  dialog { width: min(460px, calc(100% - 32px)); max-height: calc(100dvh - 32px); border: 1px solid var(--periode-line); padding: 24px; border-radius: 16px; background: var(--periode-surface); color: inherit; }
  dialog::backdrop { background: #071f13a8; }
  dialog h3 { margin: 0 0 12px; font-size: 1.2rem; }
  dialog .toolbar { justify-content: flex-end; margin-top: 16px; }
  dialog :global([role="alert"]:not(.error)) { background: var(--periode-warning-soft); color: var(--periode-warning); padding: 12px; border-radius: 10px; margin-top: 12px; }
  dialog ul { padding-left: 20px; margin-bottom: 0; }
  @media (max-width: 850px) {
    table, tbody { display: block; }
    thead { position: absolute; width: 1px; height: 1px; overflow: hidden; clip-path: inset(50%); }
    tbody tr { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px 10px; padding: 12px; border-top: 1px solid var(--periode-line); align-items: center; }
    tbody th, td { padding: 0; border: 0; }
    tbody th { grid-area: 1 / 1; }
    .kolom-status { grid-area: 1 / 2; justify-self: end; }
    .mulai { grid-area: 2 / 1; }
    .selesai { grid-area: 2 / 2; }
    .kolom-aksi { grid-area: 3 / 1 / 4 / -1; }
    .kolom-aksi:empty { display: none; }
    .label-seluler { display: block; margin-top: 4px; font-size: .75rem; color: var(--periode-muted); }
    .label-seluler + span { display: inline-flex; align-items: center; min-height: 44px; }
  }
  @media (max-width: 480px) {
    .ringkasan > button, .filter { width: 100%; }
    .filter { justify-content: flex-start; }
  }
</style>
