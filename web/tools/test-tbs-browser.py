"""Uji tab TBS Swadaya terhadap build web lokal dengan API tiruan: nota POM KSK 04/12/2026."""

import base64
import json
import sys
from urllib.parse import parse_qs, urlsplit

from playwright.sync_api import expect, sync_playwright


def jawab_konfirmasi(page, ya, teks=None):
    """Jawab dialog konfirmasi aplikasi (KonfirmasiDialog): Batal terfokus lebih dulu; tidak = Esc."""
    dlg = page.locator("dialog.konfirmasi")
    expect(dlg).to_be_visible()
    if teks:
        expect(dlg).to_contain_text(teks)
    expect(dlg.get_by_role("button", name="Batal", exact=True)).to_be_focused()
    if ya:
        dlg.locator(".tombol button").last.click()
    else:
        page.keyboard.press("Escape")
    expect(dlg).to_be_hidden()

# Aturan DB seed lama setelah migrasi (ambang = toleransi lama, faktor % = faktor x 100, pembulatan 10).
SEED_LAMA = [(1, "UN RIPE", 0, 50), (2, "UNDER RIPE", 0, 20), (3, "RIPE", 0, 0), (4, "OVER RIPE", 5, 25),
             (5, "EMPTY BUNCH", 0, 50), (6, "ROTTEN", 0, 0), (7, "ABNORMAL", 0, 0), (8, "LONG STALK", 0, 0)]
# Default Excel KSK dari spesifikasi.
KSK = [(1, "UN RIPE", 0, 50), (2, "UNDER RIPE", 3, 50), (3, "RIPE", 0, 0), (4, "OVER RIPE", 5, 25),
       (5, "EMPTY BUNCH", 0, 100), (6, "ROTTEN", 0, 50), (7, "ABNORMAL", 5, 50), (8, "LONG STALK", 0, 1)]


def uji_nota(url, aturan, harapan_denda, harapan_ringkas, uji_keyboard=False):
    user = {"id": 17, "role": "ADMIN", "nama": "Admin Uji", "ganti_password": False}
    claims = base64.urlsafe_b64encode(json.dumps(dict(sub=user["id"], role=user["role"])).encode()).decode().rstrip("=")
    kiriman = []
    aksi = []
    aturan_aktif = [dict(kategori=k, nama=n, ambang=a, faktor=f, pembulatan=10, toleransi=a)
                    for k, n, a, f in aturan]
    divisi = [dict(id=1, kode="KKL-01", nama="Divisi A", no_hp=None, aktif=True)]
    kendaraan = [dict(id=1, no_polisi="KH 8954 SD", driver="DIKI", aktif=True)]
    nota = None
    target_sampel = 125

    def api(route):
        nonlocal nota, aturan_aktif, target_sampel
        req = route.request
        path = req.url.split("/api/v1", 1)[1].split("?")[0]
        if path == "/web/auth/login":
            route.fulfill(json=dict(access_token=f"header.{claims}.signature", refresh_token="uji"))
        elif path == "/web/me":
            route.fulfill(json=user)
        elif path == "/admin/tbs/aturan":
            if req.method == "PUT":
                aturan_aktif = req.post_data_json["aturan"]
                target_sampel = req.post_data_json["target_sampel"]
                aksi.append("aturan")
            route.fulfill(json=dict(aturan=aturan_aktif, target_sampel=target_sampel))
        elif path.startswith("/admin/tbs/divisi"):
            if req.method == "POST":
                divisi.append(dict(id=2, **req.post_data_json))
                aksi.append("tambah divisi")
            elif req.method == "PUT":
                divisi[1].update(req.post_data_json)
                aksi.append("ubah divisi")
            route.fulfill(json=dict(divisi=divisi))
        elif path.startswith("/admin/tbs/kendaraan"):
            if req.method == "POST":
                kendaraan.append(dict(id=2, **req.post_data_json))
                aksi.append("tambah kendaraan")
            route.fulfill(json=dict(kendaraan=kendaraan))
        elif path == "/admin/tbs/nota" and req.method == "POST":
            body = req.post_data_json
            kiriman.append(body)
            if uji_keyboard:
                nota = dict(body, id=1, nomor="TBS-000001", divisi_nama="Divisi A", divisi_kode="KKL-01", netto_kg=2100,
                            potongan_kg=40, total=6615000, tgl_bayar=None,
                            grading=[dict(j, nama=next(n for k, n, *_ in aturan if k == j["kategori"]),
                                          persen=0, denda_kg=0) for j in body["janjang"]])
                route.fulfill(json=dict(id=1))
            else:
                route.fulfill(status=500, json=dict(pesan="berhenti di sini"))
        elif path == "/admin/tbs/nota":
            status = parse_qs(urlsplit(req.url).query).get("status", [""])[0]
            cocok = nota and (not status or bool(nota["tgl_bayar"]) == (status == "LUNAS"))
            route.fulfill(json=dict(nota=[nota] if cocok else []))
        elif path == "/admin/tbs/nota/1":
            if req.method == "PUT":
                nota.update(req.post_data_json)
                aksi.append("ubah nota")
            elif req.method == "DELETE":
                nota = None
                aksi.append("hapus nota")
            route.fulfill(json=nota or {})
        elif path == "/admin/tbs/nota/1/bayar":
            nota["tgl_bayar"] = req.post_data_json["tanggal"]
            aksi.append("bayar")
            route.fulfill(json={})
        elif path == "/admin/tbs/nota/1/batal-bayar":
            nota["tgl_bayar"] = None
            aksi.append("batal bayar")
            route.fulfill(json={})
        elif path == "/kas/akun":
            route.fulfill(json=dict(akun=[dict(id=1, kode="K01", nama="Kas Uji", jenis="KAS", aktif=True)]))
        else:
            route.fulfill(json={})

    with sync_playwright() as p:
        browser = p.chromium.launch(headless=True)
        page = browser.new_page(viewport={"width": 1440, "height": 900})
        page.set_default_timeout(7000)
        page.route("**/api/v1/**", api)
        page.route("https://fonts.googleapis.com/**", lambda route: route.abort())
        page.goto(url, wait_until="networkidle")
        page.get_by_label("Username").fill("admin")
        page.get_by_label("Password", exact=True).fill("uji")
        page.get_by_role("button", name="Masuk", exact=True).click()
        page.get_by_role("navigation", name="Menu utama").get_by_role("button", name="TBS Swadaya", exact=True).click()

        input_nota = page.get_by_role("button", name="Input nota")
        expect(input_nota).to_be_enabled()
        input_nota.press("Enter")
        form = page.get_by_role("form", name="Input nota")
        expect(form.get_by_label("Divisi")).to_be_focused()
        form.get_by_role("button", name="Simpan").click()
        expect(page.get_by_role("alert")).to_have_text("Divisi wajib diisi.")
        expect(form.get_by_label("Divisi")).to_be_focused()
        form.get_by_label("Divisi").select_option("1")
        form.get_by_label("Divisi").press("Control+Enter")
        expect(page.get_by_role("alert")).to_have_text("Jam timbang wajib diisi.")
        expect(form.get_by_label("Jam timbang")).to_be_focused()
        assert not kiriman
        form.get_by_label("Jam timbang").fill("11:05")
        # Diketik bebas dulu (tidak ada di master: driver tetap kosong), lalu dipilih dari daftar.
        form.get_by_label("No. kendaraan").fill("KB 1 BEBAS")
        expect(form.get_by_label("Nama driver")).to_have_value("")
        form.get_by_label("No. kendaraan").fill("kh 8954 sd")
        expect(form.get_by_label("Nama driver")).to_have_value("DIKI")
        form.get_by_label("No. SPB").fill("SPB-001")
        expect(form.get_by_label("Target sampel (janjang)")).to_have_count(0)
        expect(form.locator("caption")).to_contain_text("target 125 janjang")
        form.get_by_label("Janjang tiket timbang").fill("125")
        form.get_by_label("Total TBS (kg)").fill("2140")
        form.get_by_label("Harga TBS (Rp/kg)").fill("3150")
        form.get_by_label("Janjang UNDER RIPE").fill("6")
        form.get_by_label("Janjang OVER RIPE").fill("8")
        form.get_by_label("Janjang ABNORMAL").fill("8")

        form.get_by_label("Janjang ABNORMAL").press("Control+Enter")
        expect(page.get_by_role("alert")).to_have_text("Janjang UN RIPE wajib diisi.")
        assert not kiriman
        for nama in ("UN RIPE", "EMPTY BUNCH", "ROTTEN", "LONG STALK"):
            form.get_by_label("Janjang " + nama, exact=True).fill("0")

        baris = form.locator("table tbody tr")
        expect(baris).to_have_count(8)
        hasil = []
        for i in range(8):
            sel = baris.nth(i).locator("td")
            janjang = sel.nth(1).inner_text().strip() or sel.nth(1).locator("input").input_value()
            hasil.append((janjang or "0", sel.nth(2).inner_text().strip(), sel.nth(3).inner_text().strip()))
        ringkas = form.locator(".tbs-ringkas").inner_text().replace(" ", " ")
        print("  baris :", hasil)
        print("  ringkas:", ringkas)
        assert hasil == harapan_denda, hasil
        assert ringkas == harapan_ringkas, ringkas

        form.get_by_label("Janjang ABNORMAL").press("Control+Enter")
        if uji_keyboard:
            page.keyboard.press("Control+Enter")
            uji_alur_keyboard(page, aksi)
            assert len(kiriman) == 1
        else:
            expect(page.get_by_role("alert")).to_contain_text("berhenti di sini")
        body = kiriman[0]
        assert (body["divisi_id"], body["no_kendaraan"], body["driver"], body["no_spb"]) == (1, "kh 8954 sd", "DIKI", "SPB-001"), body
        assert (body["sampel"], body["janjang_tiket"], body["tbs_kg"], body["harga"]) == (125, 125, 2140, 3150), body
        assert {j["kategori"]: j["janjang"] for j in body["janjang"] if j["janjang"]} == {2: 6, 4: 8, 7: 8}, body
        browser.close()


def uji_alur_keyboard(page, aksi):
    key = page.keyboard.press
    dialog = page.get_by_role("dialog", name="Nota TBS-000001")
    tutup = dialog.get_by_role("button", name="Tutup")
    cetak_dialog = dialog.get_by_role("button", name="Cetak nota")
    expect(dialog.get_by_role("status")).to_have_text("Nota disimpan.")
    expect(tutup).to_be_focused()
    key("Tab")
    expect(cetak_dialog).to_be_focused()
    key("Shift+Tab")
    expect(tutup).to_be_focused()
    page.evaluate("window.print = () => { document.body.dataset.printed = 'yes'; }")
    key("Tab")
    key("Space")
    expect(page.locator("body")).to_have_attribute("data-printed", "yes")
    key("Escape")
    expect(dialog).to_be_hidden()
    expect(page.get_by_role("button", name="Input nota", exact=True)).to_be_focused()

    ubah = page.get_by_role("button", name="Ubah nota TBS-000001")
    cetak = page.get_by_role("button", name="Cetak nota TBS-000001")
    cetak.press("Enter")
    expect(tutup).to_be_focused()
    key("Escape")
    expect(cetak).to_be_focused()
    key("Tab")
    expect(ubah).to_be_focused()
    key("Enter")
    formulir = page.get_by_role("form", name="Ubah nota")
    expect(formulir.get_by_label("Divisi")).to_be_focused()
    key("Escape")
    expect(ubah).to_be_focused()
    key("Enter")
    expect(formulir.get_by_label("Divisi")).to_be_focused()
    formulir.get_by_label("Harga TBS (Rp/kg)").fill("")
    key("Control+Enter")
    expect(formulir.get_by_label("Harga TBS (Rp/kg)")).to_be_focused()
    assert "ubah nota" not in aksi
    key("3")
    key("1")
    key("5")
    key("0")
    key("Meta+Enter")
    expect(tutup).to_be_focused()
    key("Escape")
    expect(ubah).to_be_focused()

    nota = page.get_by_role("tab", name="Nota TBS")
    bayar = page.get_by_role("tab", name="Pembayaran KAS")
    divisi = page.get_by_role("tab", name="Divisi", exact=True)
    kendaraan = page.get_by_role("tab", name="Kendaraan", exact=True)
    aturan = page.get_by_role("tab", name="Aturan grading")
    nota.press("End")
    expect(aturan).to_be_focused()
    key("Home")
    expect(nota).to_be_focused()
    key("ArrowRight")
    expect(bayar).to_be_focused()
    key("Tab")
    panel_bayar = page.get_by_role("tabpanel", name="Pembayaran KAS")
    status = panel_bayar.get_by_label("Status")
    expect(status).to_be_focused()
    bayar_nota = panel_bayar.get_by_role("button", name="Bayar TBS-000001")
    bayar_nota.press("Enter")
    kas = panel_bayar.get_by_label("Akun kas TBS")
    expect(kas).to_be_focused()
    key("ArrowDown")
    bayar_nota.press("Enter")
    jawab_konfirmasi(page, False, "Bayar tunai")
    assert "bayar" not in aksi
    expect(bayar_nota).to_be_focused()
    bayar_nota.press("Space")
    jawab_konfirmasi(page, True)
    tampilkan = panel_bayar.get_by_role("button", name="Tampilkan")
    expect(tampilkan).to_be_focused()
    status.press("ArrowDown")
    tampilkan.press("Enter")
    batal_bayar = panel_bayar.get_by_role("button", name="Batal bayar TBS-000001")
    expect(batal_bayar).to_be_visible()
    batal_bayar.press("Enter")
    jawab_konfirmasi(page, True, "mutasi koreksi")
    expect(tampilkan).to_be_focused()

    bayar.press("ArrowRight")
    laporan = page.get_by_role("tab", name="Laporan")
    expect(laporan).to_be_focused()
    panel_laporan = page.get_by_role("tabpanel", name="Laporan")
    panel_laporan.get_by_label("Jenis").select_option("bulanan")
    panel_laporan.get_by_role("button", name="Tampilkan").click()
    total_bulan = panel_laporan.locator("tfoot tr")
    expect(total_bulan).to_contain_text("2.140")
    expect(total_bulan).to_contain_text("6.615.000")
    expect(panel_laporan.locator("tbody tr")).to_have_count(1)
    panel_laporan.get_by_label("Jenis").select_option("harian")
    panel_laporan.get_by_role("button", name="Tampilkan").click()
    expect(panel_laporan.locator("tbody tr").first).to_contain_text("SPB-001")
    expect(panel_laporan.locator("tfoot tr")).to_contain_text("Total (1 nota)")
    with page.expect_download() as unduh:
        panel_laporan.get_by_role("button", name="Ekspor Excel").click()
    assert unduh.value.suggested_filename.startswith("laporan-tbs-harian-"), unduh.value.suggested_filename
    laporan.focus()
    key("ArrowRight")
    expect(divisi).to_be_focused()
    key("Tab")
    tambah = page.get_by_role("button", name="Tambah divisi")
    expect(tambah).to_be_focused()
    key("Space")
    kode = page.get_by_label("Kode divisi")
    expect(kode).to_be_focused()
    key("Escape")
    expect(tambah).to_be_focused()
    key("Enter")
    page.keyboard.type("UJI-02")
    key("Tab")
    nama = page.get_by_label("Nama", exact=True)
    expect(nama).to_be_focused()
    page.keyboard.type("Divisi B")
    key("Control+Enter")
    expect(tambah).to_be_focused()
    page.get_by_role("button", name="Ubah divisi Divisi B").press("Enter")
    expect(kode).to_be_focused()
    key("Tab")
    key("End")
    page.keyboard.type(" Baru")
    key("Meta+Enter")
    expect(page.get_by_role("button", name="Ubah divisi Divisi B Baru")).to_be_focused()

    divisi.press("ArrowRight")
    expect(kendaraan).to_be_focused()
    key("Tab")
    tambah_k = page.get_by_role("button", name="Tambah kendaraan")
    expect(tambah_k).to_be_focused()
    key("Enter")
    expect(page.get_by_label("No. polisi")).to_be_focused()
    page.keyboard.type("DA 1234 XY")
    key("Control+Enter")
    expect(tambah_k).to_be_focused()
    expect(page.get_by_role("button", name="Ubah kendaraan DA 1234 XY")).to_be_visible()

    kendaraan.press("ArrowRight")
    expect(aturan).to_be_focused()
    faktor = page.get_by_label("Faktor netto ABNORMAL")
    faktor.press("ArrowUp")
    key("Escape")
    expect(faktor).to_have_value("50")
    target = page.get_by_label("Target sampel (janjang)")
    expect(target).to_have_value("125")
    target.fill("0")
    key("Control+Enter")
    expect(target).to_be_focused()
    assert "aturan" not in aksi
    target.fill("100")
    key("Control+Enter")
    expect(page.get_by_text("Aturan grading disimpan.", exact=True)).to_be_visible()
    expect(target).to_have_value("100")

    aturan.press("ArrowRight")
    expect(nota).to_be_focused()
    page.get_by_role("button", name="Input nota", exact=True).press("Enter")
    baru = page.get_by_role("form", name="Input nota")
    expect(baru.locator("caption")).to_contain_text("target 100 janjang")
    expect(baru.get_by_label("Target sampel (janjang)")).to_have_count(0)
    key("Escape")
    ubah.press("Enter")
    expect(formulir.locator("caption")).to_contain_text("target 125 janjang")
    key("Escape")
    page.get_by_role("button", name="Hapus nota TBS-000001").press("Enter")
    jawab_konfirmasi(page, True, "akan dihapus")
    expect(page.get_by_role("tabpanel", name="Nota TBS").get_by_role("button", name="Tampilkan")).to_be_focused()
    assert aksi == ["ubah nota", "bayar", "batal bayar", "tambah divisi", "ubah divisi", "tambah kendaraan", "aturan", "hapus nota"], aksi


def main(url):
    nota = [("0", "0,0", "-"), ("6", "4,8", "20"), ("103", "82,4", "-"), ("8", "6,4", "10"),
            ("0", "0,0", "-"), ("0", "0,0", "-"), ("8", "6,4", "-"), ("0", "0,0", "-")]
    print("Aturan DB (seed lama, termigrasi):")
    uji_nota(url, SEED_LAMA, nota, "Potongan 30 kg (1,4019%) · Netto 2.110 kg · Total Rp 6.646.500")
    print("Aturan default KSK spesifikasi:")
    ksk = list(nota)
    ksk[6] = ("8", "6,4", "10")
    uji_nota(url, KSK, ksk, "Potongan 40 kg (1,8692%) · Netto 2.100 kg · Total Rp 6.615.000", uji_keyboard=True)
    print("OK")


if __name__ == "__main__":
    main(sys.argv[1])
