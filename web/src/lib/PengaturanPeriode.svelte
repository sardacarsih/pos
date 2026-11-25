<script lang="ts">
  import { onMount } from 'svelte';
  import { Lock, LockOpen } from '@lucide/svelte';
  import { api, query } from './api';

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
  let loading = false, saving = false, loadError = '', saveError = '', notice = '';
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

  onMount(() => { void load(); });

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
      }
    } catch (e) {
      saveError = (e as Error).message;
    } finally {
      saving = false;
    }
  }
</script>

<section class="panel">
  <div class="section-heading">
    <h2>Pengaturan Periode</h2>
    <label>Tahun
      <select bind:value={tahun} on:change={load} disabled={loading}>
        {#each Array.from({ length: 101 }, (_, i) => 2100 - i) as pilihan}
          <option value={pilihan}>{pilihan}</option>
        {/each}
      </select>
    </label>
  </div>
  <div class="toolbar">
    <button class="secondary" type="button" on:click={load} disabled={loading}>Muat ulang</button>
    <span role="status">{loading ? 'Memuat jadwal…' : notice}</span>
  </div>
  {#if loadError}<p class="error" role="alert">{loadError}</p>{/if}
  {#if daftar.length}
    <div class="table-wrap">
      <table>
        <thead><tr><th scope="col">Bulan</th>{#each bagian as grup}<th scope="col">{grup.label}</th>{/each}</tr></thead>
        <tbody>
          {#each daftar as row (row.periode)}
            <tr>
              <th scope="row">
                {row.bulan} <small>{row.periode}</small>
                {#if bisaHapus(row)}
                  <button class="secondary hapus" type="button" on:click={() => bukaHapus(row)}>Kosongkan jadwal</button>
                {/if}
              </th>
              {#each bagian as grup}
                {@const status = statusRentang(row[grup.id])}
                <td>
                  {#if status === 'Terbuka' || status === 'Ditutup'}
                    <strong class="status-jadwal" class:tertutup={status === 'Ditutup'}>
                      {#if status === 'Ditutup'}
                        <Lock size={14} aria-hidden="true" />
                      {:else}
                        <LockOpen size={14} aria-hidden="true" />
                      {/if}
                      {status}
                    </strong>
                  {:else}
                    <span>{status}</span>
                  {/if}
                  {#each batas as sisi}
                    <div class="tanggal">
                      <span>{sisi.label}</span>
                      {#if row[grup.id].ditutup}
                        <span>{tampilTanggal(row[grup.id][sisi.id])}</span>
                      {:else}
                        <button type="button" aria-label={`Ubah tanggal ${sisi.label.toLowerCase()} ${grup.label} ${row.bulan}`}
                          on:click={() => buka(row, grup, sisi)}>{tampilTanggal(row[grup.id][sisi.id])}</button>
                      {/if}
                    </div>
                  {/each}
                  {#if row[grup.id].dari && row[grup.id].sampai}
                    <button class="secondary aksi-status" type="button"
                      aria-label={`${row[grup.id].ditutup ? 'Buka' : 'Tutup'} ${grup.label} ${row.bulan}`}
                      on:click={() => pilihStatus(row, grup)}>
                      {row[grup.id].ditutup ? 'Buka periode' : 'Tutup periode'}
                    </button>
                  {/if}
                </td>
              {/each}
            </tr>
          {/each}
        </tbody>
      </table>
    </div>
  {/if}
</section>

<dialog bind:this={dialog} aria-labelledby="judul-edit-periode" on:cancel={(e) => { if (saving) e.preventDefault(); }}>
  {#if edit}
    <form on:submit|preventDefault={() => simpan(peringatan)}>
      <h3 id="judul-edit-periode">{edit.bagian.label} · {edit.jadwal.bulan} {Math.floor(edit.jadwal.periode / 100)}</h3>
      <label>Tanggal {edit.batas.label.toLowerCase()}
        <input type="date" min="0001-01-01" max="9999-12-31" bind:value={tanggal}
          disabled={saving} on:input={() => { peringatan = []; saveError = ''; }} />
      </label>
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
      <p>{ditutup ? 'Transaksi dapat dilanjutkan sesuai jadwal periode.' : 'Transaksi untuk bagian periode ini akan diblokir. Anda dapat membukanya kembali sebelum menjalankan Tutup Buku di BackOffice.'}</p>
      <p>Tindakan ini hanya mengubah status periode. Tagihan dan pembayaran tetap seperti semula.</p>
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
      <h3 id="judul-hapus-periode">Kosongkan jadwal {hapus.bulan}?</h3>
      <p>Semua tanggal Remise 1, Remise 2, dan Bulanan akan dikosongkan. Baris bulan tetap tersedia.</p>
      {#if hapusError}<p class="error" role="alert">{hapusError}</p>{/if}
      <div class="toolbar">
        <button class="secondary" type="button" disabled={saving} on:click={() => dialogHapus.close()}>Batal</button>
        <button class="primary" disabled={saving}>{saving ? 'Memproses…' : 'Kosongkan jadwal'}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  .section-heading, .toolbar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .section-heading { justify-content: space-between; }
  .section-heading label { margin-bottom: 0; }
  .table-wrap { overflow-x: auto; margin-top: 16px; }
  table { width: 100%; min-width: 650px; border-collapse: collapse; }
  th, td { padding: 12px; text-align: left; vertical-align: top; border-bottom: 1px solid #dce4dc; }
  td { width: 28%; }
  .hapus, .aksi-status { margin-top: 8px; font-size: .75rem; }
  small { display: block; font-weight: normal; }
  .status-jadwal {
    display: inline-flex;
    align-items: center;
    gap: .35rem;
    border: 1px solid currentColor;
    border-radius: 999px;
    padding: .2rem .55rem;
    font-size: .8rem;
  }
  .status-jadwal.tertutup {
    border-color: transparent;
    border-radius: .35rem;
    background: repeating-linear-gradient(
      135deg,
      color-mix(in srgb, currentColor 8%, transparent) 0 4px,
      color-mix(in srgb, currentColor 15%, transparent) 4px 5px
    );
  }
  .tanggal { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-top: 4px; }
  .tanggal button { color: inherit; background: transparent; text-decoration: underline; min-height: 32px; }
  dialog { width: min(420px, calc(100% - 32px)); border: 0; padding: 24px; border-radius: 16px; }
  dialog::backdrop { background: #0008; }
  dialog h3 { margin: 0 0 16px; }
  dialog .toolbar { justify-content: flex-end; }
</style>
