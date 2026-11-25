<script lang="ts">
  import { onMount } from 'svelte';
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
              <th scope="row">{row.bulan} <small>{row.periode}</small></th>
              {#each bagian as grup}
                <td>
                  <strong>{row[grup.id].ditutup ? 'Ditutup' : 'Terbuka'}</strong>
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

<style>
  .section-heading, .toolbar { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; }
  .section-heading { justify-content: space-between; }
  .section-heading label { margin-bottom: 0; }
  .table-wrap { overflow-x: auto; margin-top: 16px; }
  table { width: 100%; min-width: 650px; border-collapse: collapse; }
  th, td { padding: 12px; text-align: left; vertical-align: top; border-bottom: 1px solid #dce4dc; }
  td { width: 28%; }
  small { display: block; font-weight: normal; }
  .tanggal { display: flex; justify-content: space-between; align-items: center; gap: 8px; margin-top: 4px; }
  .tanggal button { color: inherit; background: transparent; text-decoration: underline; min-height: 32px; }
  dialog { width: min(420px, calc(100% - 32px)); border: 0; padding: 24px; border-radius: 16px; }
  dialog::backdrop { background: #0008; }
  dialog h3 { margin: 0 0 16px; }
  dialog .toolbar { justify-content: flex-end; }
</style>
