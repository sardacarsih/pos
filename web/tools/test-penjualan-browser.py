"""Uji CRUD penjualan web terhadap build lokal dengan API tiruan."""

import base64
import json
import sys
from urllib.parse import parse_qs, urlparse

from playwright.sync_api import expect, sync_playwright


def test_penjualan(url):
    user = dict(id=17, role="ADMIN", nama="Admin Uji", ganti_password=False, default_nik="UMUM")
    claims = base64.urlsafe_b64encode(json.dumps(dict(sub=17, role="ADMIN")).encode()).decode().rstrip("=")
    product = dict(id=1, kode="P1", nama="Teh Uji", barcode="1", satuan="PCS", harga=1000,
                   stok=10, kategori_id="1", kategori="Minuman", foto=None)
    invoice = dict(no_transaksi="LEGACY-1", tanggal="2026-11-24", jam="10:00:00",
                   nama_pelanggan="Pelanggan umum", nik="UMUM", jenis_bayar="TUNAI", total=1000, tenor=1,
                   baris=[dict(product_id=1, kode="P1", nama="Teh Uji", barcode="1",
                               satuan="PCS", harga=1000, qty=1, potongan=0, total=1000)])
    state = dict(status="AKTIF", versi="v1")
    actions = []
    filters = []

    def api(route):
        req = route.request
        parsed = urlparse(req.url)
        path = parsed.path.removeprefix("/api/v1")
        if path == "/web/auth/login":
            route.fulfill(json=dict(access_token=f"header.{claims}.signature", refresh_token="uji"))
        elif path == "/web/me":
            route.fulfill(json=user)
        elif path == "/admin/penjualan":
            query = parse_qs(parsed.query)
            filters.append(query)
            matches = query.get("status", [state["status"]])[0] == state["status"]
            route.fulfill(json=dict(items=[dict(invoice, status=state["status"])] if matches else [],
                                    page=1, ada_lagi=False))
        elif path == "/admin/penjualan/LEGACY-1":
            route.fulfill(json=dict(faktur=invoice, **state))
        elif path == "/admin/faktur/LEGACY-1/preview":
            assert req.post_data_json["versi"] == "v1"
            assert req.post_data_json["faktur"]["baris"][0]["qty"] == 2
            actions.append(("preview", req.headers["idempotency-key"]))
            route.fulfill(json=dict(faktur=dict(invoice, total=2000)))
        elif path == "/admin/faktur/LEGACY-1" and req.method == "PATCH":
            assert req.headers["idempotency-key"] == actions[-1][1]
            assert req.post_data_json["total_dikonfirmasi"] == 2000
            state["versi"] = "v2"
            invoice.update(total=2000)
            invoice["baris"][0].update(qty=2, total=2000)
            actions.append(("edit", req.headers["idempotency-key"]))
            route.fulfill(json=dict(status="AKTIF"))
        elif path == "/admin/faktur/LEGACY-1/batal":
            assert req.post_data_json == dict(versi="v2", alasan="Faktur ganda")
            state.update(status="BATAL", alasan_batal="Faktur ganda")
            state.pop("versi")
            actions.append(("batal", req.headers["idempotency-key"]))
            route.fulfill(json=dict(status="BATAL"))
        elif path == "/kategori":
            route.fulfill(json=[])
        elif path == "/barang":
            route.fulfill(json=dict(items=[product], ada_lagi=False))
        elif path == "/transaksi/nomor":
            route.fulfill(json=dict(no_transaksi="WEB-1"))
        elif path == "/faktur/WEB-1":
            route.fulfill(status=404, json=dict(pesan="Faktur tidak ditemukan"))
        elif path == "/faktur" and req.method == "POST":
            assert req.post_data_json["nik"] == "UMUM"
            assert req.post_data_json["uang_bayar"] == 1000
            actions.append(("buat", req.headers["idempotency-key"]))
            route.fulfill(json=dict(invoice, no_transaksi="WEB-1", total=1000,
                                    baris=[dict(invoice["baris"][0], qty=1, total=1000)]))
        else:
            route.fulfill(json={})

    with sync_playwright() as p:
        browser = p.chromium.launch()
        page = browser.new_page(viewport=dict(width=1440, height=900))
        page.set_default_timeout(7000)
        page.route("**/api/v1/**", api)
        page.route("https://fonts.googleapis.com/**", lambda route: route.abort())
        page.goto(url, wait_until="networkidle")
        page.get_by_label("Username").fill("admin")
        page.get_by_label("Password", exact=True).fill("uji")
        page.get_by_role("button", name="Masuk", exact=True).click()
        page.get_by_role("navigation", name="Menu utama").get_by_role("button", name="Penjualan", exact=True).click()

        page.get_by_label("Cari faktur").fill("LEGACY")
        page.get_by_role("button", name="Cari", exact=True).click()
        page.get_by_role("button", name="LEGACY-1", exact=True).click()
        assert filters[-1]["q"] == ["LEGACY"]
        page.get_by_role("button", name="Edit faktur").click()
        page.get_by_label("Jumlah Teh Uji").fill("2")
        page.get_by_label("Uang bayar (Rp)").fill("2000")
        page.get_by_label("Alasan koreksi").fill("Tambah satu barang")
        page.get_by_role("button", name="Tinjau koreksi").click()
        dialog = page.get_by_role("dialog", name="Konfirmasi koreksi")
        expect(dialog.get_by_text("Total baru")).to_be_visible()
        dialog.get_by_role("button", name="Simpan koreksi").click()
        expect(page.get_by_text("Koreksi faktur LEGACY-1 tersimpan.")).to_be_visible()

        page.get_by_role("button", name="Batalkan faktur").click()
        page.get_by_label("Alasan pembatalan").fill("Faktur ganda")
        page.get_by_role("button", name="Konfirmasi pembatalan").click()
        expect(page.get_by_text("Faktur LEGACY-1 dibatalkan.")).to_be_visible()
        page.get_by_role("button", name="Lihat struk").click()
        receipt = page.get_by_role("dialog", name="Rincian faktur")
        expect(receipt.get_by_text("Faktur batal", exact=True)).to_be_visible()
        expect(receipt.get_by_role("button", name="Cetak struk")).to_be_visible()
        receipt.get_by_role("button", name="Tutup", exact=True).click()
        expect(page.get_by_role("button", name="Edit faktur")).to_have_count(0)

        page.get_by_role("button", name="Buat penjualan").click()
        page.get_by_role("button", name="Teh Uji").click()
        page.get_by_label("Uang bayar (Rp)").fill("1000")
        page.get_by_role("button", name="Bayar tunai").click()
        expect(page.get_by_role("dialog", name="Rincian faktur").get_by_text("WEB-1", exact=False)).to_be_visible()
        assert [action for action, _ in actions] == ["preview", "edit", "batal", "buat"]
        browser.close()


if __name__ == "__main__":
    test_penjualan(sys.argv[1] if len(sys.argv) > 1 else "http://127.0.0.1:4179/")
    print("Uji browser Penjualan lulus.")
