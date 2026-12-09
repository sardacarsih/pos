"""Uji tab TBS Swadaya terhadap build web lokal dengan API tiruan: nota POM KSK 04/12/2026."""

import base64
import json
import sys

from playwright.sync_api import expect, sync_playwright

# Aturan DB seed lama setelah migrasi (ambang = toleransi lama, faktor % = faktor x 100, pembulatan 10).
SEED_LAMA = [(1, "UN RIPE", 0, 50), (2, "UNDER RIPE", 0, 20), (3, "RIPE", 0, 0), (4, "OVER RIPE", 5, 25),
             (5, "EMPTY BUNCH", 0, 50), (6, "ROTTEN", 0, 0), (7, "ABNORMAL", 0, 0), (8, "LONG STALK", 0, 0)]
# Default Excel KSK dari spesifikasi.
KSK = [(1, "UN RIPE", 0, 50), (2, "UNDER RIPE", 3, 50), (3, "RIPE", 0, 0), (4, "OVER RIPE", 5, 25),
       (5, "EMPTY BUNCH", 0, 100), (6, "ROTTEN", 0, 50), (7, "ABNORMAL", 5, 50), (8, "LONG STALK", 0, 1)]


def uji_nota(url, aturan, harapan_denda, harapan_ringkas):
    user = {"id": 17, "role": "ADMIN", "nama": "Admin Uji", "ganti_password": False}
    claims = base64.urlsafe_b64encode(json.dumps(dict(sub=user["id"], role=user["role"])).encode()).decode().rstrip("=")
    kiriman = []

    def api(route):
        req = route.request
        path = req.url.split("/api/v1", 1)[1].split("?")[0]
        if path == "/web/auth/login":
            route.fulfill(json=dict(access_token=f"header.{claims}.signature", refresh_token="uji"))
        elif path == "/web/me":
            route.fulfill(json=user)
        elif path == "/admin/tbs/aturan":
            route.fulfill(json=dict(aturan=[dict(kategori=k, nama=n, ambang=a, faktor=f, pembulatan=10, toleransi=a)
                                            for k, n, a, f in aturan]))
        elif path == "/admin/tbs/petani":
            route.fulfill(json=dict(petani=[dict(id=1, kode="KKL-01", nama="Petani A", no_hp=None, aktif=True)]))
        elif path == "/admin/tbs/nota" and req.method == "POST":
            kiriman.append(req.post_data_json)
            route.fulfill(status=500, json=dict(pesan="berhenti di sini"))
        elif path == "/admin/tbs/nota":
            route.fulfill(json=dict(nota=[]))
        elif path == "/kas/akun":
            route.fulfill(json=dict(akun=[]))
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

        page.get_by_role("button", name="Input nota").click()
        form = page.get_by_role("form", name="Input nota")
        form.get_by_label("Petani").select_option("1")
        form.get_by_label("Jam timbang").fill("11:05")
        form.get_by_label("Nama driver").fill("DIKI")
        form.get_by_label("No. kendaraan").fill("KH 8954 SD")
        form.get_by_label("Target sampel (janjang)").fill("125")
        form.get_by_label("Janjang tiket timbang").fill("125")
        form.get_by_label("Total TBS (kg)").fill("2140")
        form.get_by_label("Harga TBS (Rp/kg)").fill("3150")
        form.get_by_label("Janjang UNDER RIPE").fill("6")
        form.get_by_label("Janjang OVER RIPE").fill("8")
        form.get_by_label("Janjang ABNORMAL").fill("8")

        baris = form.locator("table tbody tr")
        expect(baris).to_have_count(8)
        hasil = []
        for i in range(8):
            sel = baris.nth(i).locator("td")
            janjang = sel.nth(1).inner_text().strip() or sel.nth(1).locator("input").input_value()
            hasil.append((janjang or "0", sel.nth(2).inner_text().strip(), sel.nth(5).inner_text().strip()))
        ringkas = form.locator(".tbs-ringkas").inner_text().replace(" ", " ")
        print("  baris :", hasil)
        print("  ringkas:", ringkas)
        assert hasil == harapan_denda, hasil
        assert ringkas == harapan_ringkas, ringkas

        form.get_by_role("button", name="Simpan").click()
        expect(page.get_by_role("alert").first).to_be_visible()
        body = kiriman[0]
        assert (body["sampel"], body["janjang_tiket"], body["tbs_kg"], body["harga"]) == (125, 125, 2140, 3150), body
        assert {j["kategori"]: j["janjang"] for j in body["janjang"] if j["janjang"]} == {2: 6, 4: 8, 7: 8}, body
        browser.close()


def main(url):
    nota = [("0", "0,0", "-"), ("6", "4,8", "20"), ("103", "82,4", "-"), ("8", "6,4", "10"),
            ("0", "0,0", "-"), ("0", "0,0", "-"), ("8", "6,4", "-"), ("0", "0,0", "-")]
    print("Aturan DB (seed lama, termigrasi):")
    uji_nota(url, SEED_LAMA, nota, "Potongan 30 kg (1,4019%) · Netto 2.110 kg · Total Rp 6.646.500")
    print("Aturan default KSK spesifikasi:")
    ksk = list(nota)
    ksk[6] = ("8", "6,4", "10")
    uji_nota(url, KSK, ksk, "Potongan 40 kg (1,8692%) · Netto 2.100 kg · Total Rp 6.615.000")
    print("OK")


if __name__ == "__main__":
    main(sys.argv[1])
