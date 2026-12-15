<script lang="ts">
  // Tata letak cetak meniru "Nota Timbang & FFB Grading" POM PT. KSK - Balai Riam.
  import { angka, type Nota } from './tbs';
  export let nota: Nota;
  $: g = nota.grading ?? [];
  $: totalJanjang = g.filter(b => b.kategori !== 3).reduce((s, b) => s + b.janjang, 0);
  const tgl = (s: string) => s.split('-').reverse().join('/');
  const strip = (n: number, d = 0) => (n ? angka(n, d) : '-');
</script>

<div class="nota-tbs cetak-tbs">
  <h1>NOTA TIMBANG &amp; FFB GRADING</h1>
  <h2>POM PT. KSK - BALAI RIAM</h2>
  <div class="kepala">
    <dl>
      <dt>KEBUN</dt><dd>: {nota.kebun}</dd>
      <dt>DISIVI</dt><dd>: {nota.disivi ?? '-'}</dd>
      <dt>TANGGAL</dt><dd>: {tgl(nota.tanggal)}</dd>
    </dl>
    <dl>
      <dt>NAMA DRIVER</dt><dd>: {nota.driver ?? '-'}</dd>
      <dt>NO. KENDARAAN</dt><dd>: {nota.no_kendaraan ?? '-'}</dd>
      <dt>NO. SPB</dt><dd>: {nota.no_spb ?? '-'}</dd>
      <dt>JAM TIMBANG</dt><dd>: {nota.jam ?? '-'}</dd>
    </dl>
  </div>
  <p class="divisi">Divisi: <b>{nota.divisi_nama}</b> ({nota.divisi_kode}) · {nota.nomor}</p>
  <div class="isi">
    <table class="grading">
      <thead>
        <tr><th rowspan="2">NO</th><th rowspan="2">DESKRIPSI</th><th colspan="3">SAMPLE GRADING ({nota.sampel} Janjang)</th></tr>
        <tr><th>JUMLAH JANJANG</th><th>GRADING (%)</th><th>DENDA (KG)</th></tr>
      </thead>
      <tbody>
        {#each g as b, i (b.kategori)}
          <tr><td class="c">{i + 1}</td><td>{b.nama}</td>
            <td class="r">{b.kategori === 3 ? '' : strip(b.janjang)}</td><td class="r">{strip(b.persen, 1)}</td>
            <td class="r">{b.kategori === 3 ? '' : strip(b.denda_kg)}</td></tr>
        {/each}
      </tbody>
      <tfoot><tr><th colspan="2">TOTAL</th><td class="r">{angka(totalJanjang)}</td>
        <td class="r">{angka(nota.potongan_kg * 100 / nota.tbs_kg, 2)}</td><td class="r">{angka(nota.potongan_kg)}</td></tr></tfoot>
    </table>
    <div class="kanan">
      <table class="ringkas">
        <tbody>
          <tr><th>TOTAL TBS (Kg)</th><td>:</td><td class="r">{angka(nota.tbs_kg)}</td></tr>
          <tr><th>TOTAL POTONGAN (Kg)</th><td>:</td><td class="r">{angka(nota.potongan_kg)}</td></tr>
          <tr><th>NETTO (KG)</th><td>:</td><td class="r">{angka(nota.netto_kg)}</td></tr>
          <tr class="sorot"><th>HARGA TBS</th><td>:</td><td class="r">Rp{angka(nota.harga)}</td></tr>
          <tr class="sorot"><th>TOTAL RUPIAH</th><td>:</td><td class="r">Rp{angka(nota.total)}</td></tr>
        </tbody>
      </table>
      <div class="ttd">
        <div><span>Kasir,</span><b>{nota.bayar_user ?? ''}</b><small>Kop. Kusuma Lestari</small></div>
        <div><span>Dibuat,</span><b>{nota.dibuat_user ?? ''}</b><small>Kop. Kusuma Lestari</small></div>
      </div>
    </div>
  </div>
  <p class="catatan">* Jumlah Sample Grading {nota.sampel} Janjang.{#if nota.tgl_bayar} Dibayar tunai {tgl(nota.tgl_bayar)}.{/if}</p>
</div>

<style>
  .nota-tbs { background: #fff; color: #111; padding: 24px; font: 13px/1.35 Arial, sans-serif; max-width: 960px; }
  h1, h2 { text-align: center; margin: 0; font-family: Georgia, serif; }
  h1 { font-size: 1.5rem; }
  h2 { font-size: 1.05rem; text-decoration: underline; margin-bottom: 18px; }
  .kepala { display: grid; grid-template-columns: 1fr 1fr; gap: 24px; }
  dl { display: grid; grid-template-columns: max-content 1fr; gap: 2px 18px; margin: 0; }
  dt { font-weight: 600; } dd { margin: 0; font-weight: 700; }
  .divisi { margin: 10px 0; }
  .isi { display: grid; grid-template-columns: 1.15fr 1fr; gap: 24px; align-items: start; }
  table { border-collapse: collapse; width: 100%; }
  .grading :is(th, td) { border: 1px solid #333; padding: 2px 6px; }
  .grading th { font-size: .8rem; }
  .grading tfoot :is(th, td) { border-top: 3px solid #e3cf2a; font-weight: 700; }
  .ringkas { border: 1px solid #333; }
  .ringkas :is(th, td) { padding: 2px 6px; border-bottom: 1px solid #333; text-align: left; font-weight: 600; }
  .ringkas .sorot :is(th, td) { background: #f3e86b; font-weight: 700; }
  .c { text-align: center; } .r { text-align: right !important; font-variant-numeric: tabular-nums; }
  .ttd { display: grid; grid-template-columns: 1fr 1fr; gap: 12px; margin-top: 18px; text-align: center; }
  .ttd div { display: grid; gap: 4px; } .ttd span { min-height: 56px; } .ttd b { text-decoration: underline; min-height: 1.2em; }
  .catatan { font-style: italic; margin: 10px 0 0; }
  @media print {
    @page notaTbs {
      size: 210mm 148.5mm;
      margin: 0;
    }
    :global(html:has(dialog[open] .nota-tbs)) { page: notaTbs; background: white; }
    /* Singkirkan daftar transaksi agar tidak menghasilkan halaman kosong. */
    :global(body:has(dialog[open] .nota-tbs) *:has(.nota-tbs)),
    :global(body:has(dialog[open] .nota-tbs)) {
      display: block;
      margin: 0;
      padding: 0;
      height: auto;
      min-height: 0;
      border: none;
      overflow: visible;
    }
    :global(body:has(dialog[open] .nota-tbs) :not(:has(.nota-tbs), .nota-tbs, .nota-tbs *)) {
      display: none;
    }
    .nota-tbs, .nota-tbs :global(*) { visibility: visible; }
    .nota-tbs {
      box-sizing: border-box;
      width: 100%;
      max-width: none;
      padding: 18mm 10.5mm 0;
      font-size: 2.73mm;
      print-color-adjust: exact;
      -webkit-print-color-adjust: exact;
      break-inside: avoid;
    }
    h1 { font-size: 5.04mm; }
    h2 { font-size: 3.53mm; margin-bottom: 3.78mm; }
    .kepala, .isi { gap: 5.04mm; }
    dl { gap: .42mm 3.78mm; }
    .divisi { margin: 2.1mm 0; }
    .grading th { font-size: 2.68mm; }
    .grading :is(th, td), .ringkas :is(th, td) { padding: .38mm 1.26mm; }
    .ttd { gap: 2.52mm; margin-top: 3.78mm; }
    .ttd div { gap: .84mm; }
    .ttd span { min-height: 11.76mm; }
    .catatan { margin-top: 2.1mm; }
  }
  @media screen and (max-width: 720px) { .isi, .kepala { grid-template-columns: 1fr; } }
</style>
