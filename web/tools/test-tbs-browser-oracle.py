"""Run TBS Swadaya in Chromium against the Rust API and a disposable Oracle DB.

From the repo root: python web/tools/test-tbs-browser-oracle.py

Requires Docker in Linux-container mode, Cargo with Oracle Client libraries
available to the API, Node.js, installed web dependencies, and Python Playwright
with Chromium installed (python -m playwright install chromium).
"""

import os
import re
import shutil
import socket
import subprocess
import tempfile
import time
import uuid
from collections import deque
from contextlib import ExitStack
from pathlib import Path
from threading import Thread
from urllib.error import URLError
from urllib.request import urlopen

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

ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "rust-api"
WEB = ROOT / "web"
IMAGE = "gvenzl/oracle-free:23-slim-faststart"
DB_USER = "POS_TBS_E2E"
ADMIN_USER = "tbs-e2e-admin"
TOTAL = 6_615_000


def run(*args, **kwargs):
    return subprocess.run(args, check=True, text=True, encoding="utf-8", **kwargs)


def sql(container, password, statements):
    result = run(
        "docker", "exec", "-i", container, "sqlplus", "-L", "-s", "/nolog",
        input=(
            "whenever oserror exit failure\nwhenever sqlerror exit failure rollback\n"
            f'connect {DB_USER}/"{password}"@//127.0.0.1:1521/FREEPDB1\n'
            f"set linesize 200\nset serveroutput on\n{statements}\nexit success\n"
        ),
        stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
    )
    return result.stdout


def init_schema(container, password):
    schema_dir = RUST / "src" / "db"
    # The sales trigger requires unrelated desktop tables. Apply the web schema
    # before that trigger, plus the real cash and TBS schema scripts.
    web_schema = (schema_dir / "schema.sql").read_text(encoding="utf-8")
    web_schema = web_schema.split("CREATE OR REPLACE TRIGGER MOB_PUSH_SALE_INSERT", 1)[0]
    schemas = [web_schema]
    schemas.extend((schema_dir / name).read_text(encoding="utf-8") for name in ("kas.sql", "tbs.sql"))
    ddl = "\n/\n".join(schema.rstrip().removesuffix("/").rstrip() for schema in schemas)
    sql(container, password, ddl + """
/
CREATE TABLE POS_PERIODE (
  PERIODE NUMBER PRIMARY KEY, BDARI VARCHAR2(12), BSAMPAI VARCHAR2(12),
  R1DARI VARCHAR2(12), R1SAMPAI VARCHAR2(12), R2DARI VARCHAR2(12), R2SAMPAI VARCHAR2(12),
  REMISE1 CHAR(1), REMISE2 CHAR(1), BULANAN CHAR(1)
);
INSERT INTO POS_PERIODE (PERIODE, BDARI, BSAMPAI, REMISE1, REMISE2, BULANAN)
VALUES (EXTRACT(YEAR FROM SYSDATE)*100+EXTRACT(MONTH FROM SYSDATE),
  TO_CHAR(TRUNC(SYSDATE,'MM'),'DD-MON-YYYY','NLS_DATE_LANGUAGE=ENGLISH'),
  TO_CHAR(LAST_DAY(SYSDATE),'DD-MON-YYYY','NLS_DATE_LANGUAGE=ENGLISH'),'N','N','N');
INSERT INTO MOB_KAS_AKUN (KODE,NAMA,JENIS,SALDO_AWAL,TGL_SALDO_AWAL)
VALUES ('E2E','Kas TBS E2E','KAS',100000000,TRUNC(SYSDATE));
COMMIT;
""")


def verify_oracle(container, password, nota_id):
    return sql(container, password, f"""
DECLARE
  v_count NUMBER;
BEGIN
  SELECT COUNT(*) INTO v_count FROM MOB_TBS_NOTA
  WHERE ID={nota_id} AND DRIVER='DIKI E2E' AND DISIVI='E2E-01' AND NO_KENDARAAN='KH 8954 SD' AND TGL_BAYAR IS NULL
    AND NETTO_KG=2100 AND TOTAL={TOTAL};
  IF v_count <> 1 THEN raise_application_error(-20001, 'Unexpected saved nota'); END IF;
  SELECT COUNT(*) INTO v_count FROM MOB_TBS_GRADING WHERE NOTA_ID={nota_id};
  IF v_count <> 8 THEN raise_application_error(-20002, 'Unexpected grading row count'); END IF;
  SELECT COUNT(*) INTO v_count FROM MOB_KAS_MUTASI
  WHERE SUMBER='TBS' AND REF='TBS-'||{nota_id} AND NOMINAL={TOTAL}
  GROUP BY REF HAVING COUNT(*)=2 AND COUNT(DISTINCT ARAH)=2;
  dbms_output.put_line('PASS Oracle: saved nota, eight grading rows, and matching cash outflow and reversal.');
END;
/
""")


def test_browser(url, password, date):
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch()
        page = browser.new_page(viewport={"width": 1440, "height": 900}, timezone_id="Asia/Jakarta")
        page.clock.set_fixed_time(f"{date}T12:00:00+07:00")
        page.set_default_timeout(10000)
        page.goto(url)
        page.get_by_label("Username").fill(ADMIN_USER)
        page.get_by_label("Password", exact=True).fill(password)
        with page.expect_response(lambda r: r.url.endswith("/web/auth/login")) as login:
            page.get_by_role("button", name="Masuk", exact=True).click()
        assert login.value.ok, login.value.status
        menu = page.get_by_role("navigation", name="Menu utama")
        menu.get_by_role("button", name="TBS Swadaya", exact=True).click()

        page.get_by_role("tab", name="Divisi", exact=True).click()
        page.get_by_role("button", name="Tambah divisi").click()
        divisi = page.get_by_role("form", name="Tambah divisi")
        divisi.get_by_label("Kode divisi").fill("E2E-01")
        divisi.get_by_label("Nama", exact=True).fill("Divisi E2E")
        divisi.get_by_role("button", name="Simpan").click()
        expect(page.get_by_role("status").filter(has_text="Divisi disimpan.")).to_be_visible()

        # Tanpa driver default, agar validasi "Nama driver" di nota tetap teruji.
        page.get_by_role("tab", name="Kendaraan", exact=True).click()
        page.get_by_role("button", name="Tambah kendaraan").click()
        kendaraan = page.get_by_role("form", name="Tambah kendaraan")
        kendaraan.get_by_label("No. polisi").fill("kh 8954 sd")
        kendaraan.get_by_role("button", name="Simpan").click()
        expect(page.get_by_role("status").filter(has_text="Kendaraan disimpan.")).to_be_visible()

        page.get_by_role("tab", name="Nota TBS").click()
        page.get_by_role("button", name="Input nota").click()
        form = page.get_by_role("form", name="Input nota")
        save = form.get_by_role("button", name="Simpan")
        alert = page.get_by_role("alert")
        posts = []

        def is_create(request):
            return request.method == "POST" and request.url.endswith("/admin/tbs/nota")

        page.on("request", lambda request: posts.append(request) if is_create(request) else None)
        save.click()
        expect(alert).to_have_text("Divisi wajib diisi.")
        expect(form.get_by_label("Divisi")).to_be_focused()
        form.get_by_label("Divisi").select_option(label="E2E-01 — Divisi E2E")
        form.get_by_label("Divisi").press("Control+Enter")
        expect(alert).to_have_text("Jam timbang wajib diisi.")
        expect(form.get_by_label("Jam timbang")).to_be_focused()
        for label, value in [
            ("Jam timbang", "11:05"), ("Nama driver", "   "), ("No. SPB", f"SPB-E2E-{uuid.uuid4().hex[:8]}"),
            ("Janjang tiket timbang", "125"), ("Total TBS (kg)", "2140"), ("Harga TBS (Rp/kg)", "3150"),
        ]:
            form.get_by_label(label, exact=True).fill(value)
        form.get_by_label("No. kendaraan").fill("KH 8954 SD")
        save.click()
        expect(alert).to_have_text("Nama driver wajib diisi.")
        expect(form.get_by_label("Nama driver")).to_be_focused()
        form.get_by_label("Nama driver").fill("DIKI")
        save.click()
        expect(alert).to_have_text("Janjang UN RIPE wajib diisi.")
        expect(form.get_by_label("Janjang UN RIPE", exact=True)).to_be_focused()
        assert not posts, "Invalid form sent a nota request"

        for label, value in [
            ("UN RIPE", "0"), ("UNDER RIPE", "6"), ("OVER RIPE", "8"), ("EMPTY BUNCH", "0"),
            ("ROTTEN", "0"), ("ABNORMAL", "8"), ("LONG STALK", "0"),
        ]:
            form.get_by_label(f"Janjang {label}", exact=True).fill(value)
        expect(form.locator(".tbs-ringkas")).to_contain_text("Netto 2.100 kg")
        with page.expect_response(lambda response: is_create(response.request)) as created:
            form.get_by_label("Janjang ABNORMAL").press("Control+Enter")
        response = created.value
        assert response.ok, (response.status, response.text())
        nota_id = int(response.json()["id"])
        body = response.request.post_data_json
        nomor = f"TBS-{nota_id:06}"
        dialog = page.get_by_role("dialog", name=f"Nota {nomor}")
        expect(dialog.get_by_role("status")).to_have_text("Nota disimpan.")
        page.evaluate("window.print = () => { document.body.dataset.printed = 'yes' }")
        dialog.get_by_role("button", name="Cetak nota").click()
        expect(page.locator("body")).to_have_attribute("data-printed", "yes")
        dialog.get_by_role("button", name="Tutup").click()

        api = f"{url}/api/v1/admin/tbs/nota"
        token = page.evaluate("JSON.parse(sessionStorage.getItem('kopkar_web_tokens')).access_token")
        headers = {"Authorization": f"Bearer {token}"}
        for patch, label in [
            ({"driver": "   "}, "Nama driver"), ({"jam": "25:00"}, "Jam timbang"),
            ({"janjang": [row for row in body["janjang"] if row["kategori"] != 1], "no_spb": f"SPB-E2E-{uuid.uuid4().hex[:8]}"},
             "Janjang UN RIPE"),
            ({}, "No. SPB"),
        ]:
            rejected = page.request.post(
                api, data={**body, **patch},
                headers={**headers, "Idempotency-Key": str(uuid.uuid4())},
            )
            assert rejected.status in (400, 409, 422) and label in rejected.text(), (rejected.status, rejected.text())

        page.get_by_role("button", name=f"Ubah nota {nomor}").click()
        edit = page.get_by_role("form", name="Ubah nota")
        edit.get_by_label("Nama driver").fill("DIKI E2E")
        edit.get_by_role("button", name="Simpan").click()
        expect(dialog.get_by_role("status")).to_have_text("Nota disimpan.")
        dialog.get_by_role("button", name="Tutup").click()

        page.get_by_role("tab", name="Pembayaran KAS").click()
        panel = page.get_by_role("tabpanel", name="Pembayaran KAS")
        pay = panel.get_by_role("button", name=f"Bayar {nomor}")
        pay.click()
        expect(alert).to_have_text("Pilih akun kas TBS.")
        panel.get_by_label("Akun kas TBS").select_option(label="E2E — Kas TBS E2E")
        pay.click()
        jawab_konfirmasi(page, True)
        expect(page.get_by_role("status").filter(has_text="dibayar dan diposting")).to_be_visible()
        panel.get_by_label("Status").select_option("LUNAS")
        panel.get_by_role("button", name="Tampilkan").click()
        reverse = panel.get_by_role("button", name=f"Batal bayar {nomor}")
        expect(reverse).to_be_visible()
        reverse.click()
        jawab_konfirmasi(page, True)
        expect(page.get_by_role("status").filter(has_text=f"Pembayaran {nomor} dibatalkan.")).to_be_visible()
        detail = page.request.get(f"{api}/{nota_id}", headers=headers)
        assert detail.ok and detail.json()["tgl_bayar"] is None
        browser.close()
        return nota_id


def wait_until(check, description, timeout=120, process=None):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        if process is not None and process.poll() is not None:
            raise RuntimeError(f"{description} exited with code {process.returncode}")
        if check():
            return
        time.sleep(1)
    raise RuntimeError(f"Timed out waiting for {description}")


def http_ready(url):
    try:
        with urlopen(url, timeout=2) as response:
            return response.status == 200
    except URLError:
        return False


def free_port():
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def stop_server(process):
    if process.poll() is None:
        process.terminate()
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill()
            process.wait()


def start_server(stack, command, cwd, env, log):
    process = subprocess.Popen(
        command, cwd=cwd, env=env, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
        text=True, encoding="utf-8", errors="replace",
    )
    stack.callback(stop_server, process)

    def read_output():
        with process.stdout as stream:
            for line in stream:
                log.append(line.rstrip())

    Thread(target=read_output, daemon=True).start()
    return process


def main():
    for executable in ("docker", "cargo", "node"):
        if not shutil.which(executable):
            raise RuntimeError(f"{executable} must be available on PATH")
    vite = WEB / "node_modules" / "vite" / "bin" / "vite.js"
    if not vite.is_file():
        raise RuntimeError("Install the web dependencies before running this test")
    if run("docker", "info", "--format", "{{.OSType}}", capture_output=True).stdout.strip() != "linux":
        raise RuntimeError("Docker must be running in Linux-container mode")

    target = Path(os.environ.get("CARGO_TARGET_DIR", RUST / "target")).resolve()
    run("cargo", "build", "--bin", "pos-api", "--target-dir", str(target), cwd=RUST)
    api_bin = target / "debug" / ("pos-api.exe" if os.name == "nt" else "pos-api")
    container = f"pos-tbs-e2e-{uuid.uuid4().hex[:12]}"
    db_password = f"TbsE2e{uuid.uuid4().hex[:16]}"

    with tempfile.TemporaryDirectory(prefix="pos-tbs-e2e-") as temp, ExitStack() as stack:
        work = Path(temp)
        api_log, web_log = deque(maxlen=30), deque(maxlen=30)
        run(
            "docker", "run", "--detach", "--rm", "--name", container,
            "--publish", "127.0.0.1::1521", "--env", "ORACLE_PASSWORD",
            "--env", "APP_USER", "--env", "APP_USER_PASSWORD", IMAGE,
            env={**os.environ, "ORACLE_PASSWORD": db_password, "APP_USER": DB_USER,
                 "APP_USER_PASSWORD": db_password},
            stdout=subprocess.DEVNULL,
        )
        stack.callback(subprocess.run, ["docker", "stop", container], stdout=subprocess.DEVNULL)
        try:
            print("Waiting for disposable Oracle", flush=True)
            wait_until(
                lambda: "DATABASE IS READY TO USE!" in run(
                    "docker", "logs", container, stdout=subprocess.PIPE, stderr=subprocess.STDOUT,
                ).stdout,
                "Oracle startup", timeout=240,
            )
            init_schema(container, db_password)
            date_output = sql(container, db_password, "SELECT TO_CHAR(SYSDATE,'YYYY-MM-DD') FROM DUAL;")
            date = re.search(r"\b\d{4}-\d{2}-\d{2}\b", date_output).group()
            db_port = run("docker", "port", container, "1521/tcp", capture_output=True).stdout.strip().rsplit(":", 1)[1]
            api_port = free_port()
            env = {
                **os.environ, "POS_DB_USER": DB_USER, "POS_DB_PASSWORD": db_password,
                "POS_DB_CONNECT": f"//127.0.0.1:{db_port}/FREEPDB1",
                "POS_JWT_SECRET": uuid.uuid4().hex + uuid.uuid4().hex,
                "POS_BIND": f"127.0.0.1:{api_port}",
            }
            env.pop("POS_FCM_PROJECT_ID", None)
            result = run(
                str(api_bin), "user-add", "--username", ADMIN_USER,
                "--nama", "TBS E2E Admin", "--role", "ADMIN",
                cwd=work, env=env, capture_output=True,
            )
            admin_password = result.stdout.split("Password sementara: ", 1)[1].strip()
            sql(container, db_password, f"""
UPDATE MOB_USER SET MUST_CHANGE_PASSWORD=0 WHERE USERNAME='{ADMIN_USER}';
COMMIT;
""")
            api = start_server(stack, [str(api_bin), "serve"], work, env, api_log)
            api_url = f"http://127.0.0.1:{api_port}"
            wait_until(lambda: http_ready(f"{api_url}/health"), "Rust API", process=api)
            web_port = free_port()
            web = start_server(
                stack, ["node", str(vite), "--host", "127.0.0.1", "--port", str(web_port), "--strictPort"],
                WEB, {**os.environ, "API_PROXY_TARGET": api_url}, web_log,
            )
            url = f"http://127.0.0.1:{web_port}"
            wait_until(lambda: http_ready(url), "Vite", process=web)
            print("Running Chromium against the Rust API and Oracle", flush=True)
            nota_id = test_browser(url, admin_password, date)
            print("PASS Chromium: validation, save, print action, edit, payment, and reversal.")
            output = verify_oracle(container, db_password, nota_id)
            print(next(line for line in output.splitlines() if line.startswith("PASS Oracle:")))
        except Exception as error:
            if isinstance(error, subprocess.CalledProcessError) and error.output:
                print(error.output.replace(db_password, "[test database password]"), flush=True)
            for name, log in (("Rust API", api_log), ("Vite", web_log)):
                if log:
                    output = "\n".join(log.copy()).encode("ascii", "backslashreplace").decode("ascii")
                    print(f"--- {name} ---\n{output}", flush=True)
            raise


if __name__ == "__main__":
    main()
