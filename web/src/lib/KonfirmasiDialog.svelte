<script lang="ts">
  import { tick } from 'svelte';
  import { permintaan, jawabKonfirmasi } from './konfirmasi';

  let dialog: HTMLDialogElement;
  let asal: HTMLElement | null = null;
  let teks = '';
  let galat = '';

  $: p = $permintaan;
  $: if (dialog) {
    if (p && !dialog.open) void buka();
    else if (!p && dialog.open) dialog.close();
  }

  async function buka() {
    asal = document.activeElement as HTMLElement | null;
    teks = galat = '';
    await tick(); // isi dialog harus sudah dirender agar showModal memfokuskan kontrol pertama
    if (!dialog.open) dialog.showModal();
  }

  function jawab(ya: boolean) {
    const isi = teks.trim();
    if (ya && p?.isian && !isi) { galat = `${p.isian} wajib diisi.`; return; }
    dialog.close();
    asal?.focus?.(); // kembalikan fokus sebelum pemanggil melanjutkan (pemanggil boleh memindahkannya lagi)
    jawabKonfirmasi(ya ? (p?.isian ? isi : '') : null);
  }
</script>

<!-- Tanpa kolom isian, Batal mendapat fokus pertama dari showModal: Enter/Esc yang tak sengaja tidak menjalankan aksi. -->
<dialog class="modal konfirmasi" role="alertdialog" aria-labelledby="konfirmasi-judul" aria-describedby="konfirmasi-pesan"
  bind:this={dialog} on:cancel|preventDefault={() => jawab(false)}>
  {#if p}
    <form on:submit|preventDefault={() => jawab(true)}>
      <h2 id="konfirmasi-judul">{p.judul}</h2>
      <p id="konfirmasi-pesan">{p.pesan}</p>
      {#if p.isian}
        <label>{p.isian}<input bind:value={teks} maxlength="200" aria-invalid={!!galat} on:input={() => (galat = '')} /></label>
        {#if galat}<p class="error" role="alert">{galat}</p>{/if}
      {/if}
      <div class="tombol">
        <button class="secondary" type="button" on:click={() => jawab(false)}>Batal</button>
        <button class={p.bahaya ? 'btn-danger' : 'primary'} type="submit">{p.ok}</button>
      </div>
    </form>
  {/if}
</dialog>

<style>
  dialog.konfirmasi { border: 0; width: min(calc(100% - 40px), 460px); }
  dialog::backdrop { background: #071f13a8; }
  h2 { font-size: 1.2rem; margin-bottom: 12px; }
  p { white-space: pre-line; line-height: 1.55; font-size: .92rem; }
  .tombol { display: flex; justify-content: flex-end; gap: 10px; margin-top: 22px; flex-wrap: wrap; }
</style>
