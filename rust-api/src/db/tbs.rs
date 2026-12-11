//! TBS swadaya (web admin): nota timbang & grading dari POM, dibayar tunai ke divisi lewat buku kas (sumber 'TBS').
use chrono::{NaiveDate, NaiveDateTime};
use oracle::Connection;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::{faktur, kas, opt, pembelian::{Operator, transaksi, tulis}};
use crate::error::{AppError, AppResult};

/// Kategori yang janjangnya = sisa sampel (tidak diinput).
pub const RIPE: i64 = 3;

pub fn migrate(c: &Connection) -> AppResult<usize> {
    let mut n = 0;
    // Dulu MOB_TBS_PETANI / PETANI_ID: ganti nama sekali sebelum tbs.sql (yang memakai nama baru) dijalankan.
    let ada = |sql: &str| c.query_row_as::<i64>(sql, &[]).map(|v| v > 0);
    if ada("SELECT COUNT(*) FROM USER_TABLES WHERE TABLE_NAME='MOB_TBS_PETANI'")? {
        c.execute("ALTER TABLE MOB_TBS_PETANI RENAME TO MOB_TBS_DIVISI", &[])?;
        n += 1;
    }
    if ada("SELECT COUNT(*) FROM USER_TAB_COLUMNS WHERE TABLE_NAME='MOB_TBS_NOTA' AND COLUMN_NAME='PETANI_ID'")? {
        c.execute("ALTER TABLE MOB_TBS_NOTA RENAME COLUMN PETANI_ID TO DIVISI_ID", &[])?;
        n += 1;
    }
    for ddl in include_str!("tbs.sql").replace("\r\n", "\n").split("\n/\n") {
        match c.execute(ddl.trim(), &[]) {
            Ok(_) => n += 1,
            Err(e) if matches!(e.oci_code(), Some(955 | 1408 | 1430)) => {}
            Err(e) => return Err(e.into()),
        }
    }
    // tbs.sql: seed (FAKTOR pecahan, TOLERANSI=ambang) disalin sekali ke AMBANG/FAKTOR_PCT/PEMBULATAN;
    // sesudahnya FAKTOR tidak dipakai dan TOLERANSI hanya label laporan.
    // DB lama: CHECK SUMBER MOB_KAS_MUTASI dibuat tanpa 'TBS'. SEARCH_CONDITION bertipe LONG, disaring di Rust.
    let mut lama = Vec::new();
    for r in c.query(
        "SELECT CONSTRAINT_NAME, SEARCH_CONDITION FROM USER_CONSTRAINTS WHERE TABLE_NAME='MOB_KAS_MUTASI' AND CONSTRAINT_TYPE='C'",
        &[],
    )? {
        let r = r?;
        let syarat: Option<String> = r.get(1)?;
        if syarat.is_some_and(|s| s.contains("'BELI_BAYAR'") && !s.contains("'TBS'")) {
            lama.push(r.get::<_, String>(0)?);
        }
    }
    for nama in &lama {
        c.execute(&format!("ALTER TABLE MOB_KAS_MUTASI DROP CONSTRAINT \"{nama}\""), &[])?;
    }
    if !lama.is_empty() {
        c.execute(
            "ALTER TABLE MOB_KAS_MUTASI ADD CONSTRAINT CK_MOB_KAS_MUTASI_SUMBER
             CHECK (SUMBER IN ('PENJUALAN','BELI_BAYAR','PINJAMAN','MANUAL','TRANSFER','TBS'))",
            &[],
        )?;
        n += 1;
    }
    c.commit()?;
    Ok(n)
}

fn teks(v: &str, panjang: usize, label: &str) -> AppResult<String> {
    let v = v.trim();
    if v.is_empty() || v.chars().count() > panjang || v.chars().any(char::is_control) {
        return Err(AppError::validation(format!("{label} wajib diisi, maksimal {panjang} karakter")));
    }
    Ok(v.to_owned())
}

fn teks_opsional(v: Option<&str>, panjang: usize, label: &str) -> AppResult<Option<String>> {
    v.map(str::trim).filter(|v| !v.is_empty()).map(|v| teks(v, panjang, label)).transpose()
}

// ---------- Hitung grading (murni) ----------

/// Sifat tambahan: tidak masuk total sampel dan tidak dibatasi.
pub const LONG_STALK: i64 = 8;

/// Persen dan faktor dalam per-seratus (2 desimal, sesuai kolom NUMBER(x,2)); hitungan memakai bilangan bulat eksak.
#[derive(Clone, Serialize, Deserialize)]
pub struct Aturan {
    pub kategori: i64,
    pub nama: String,
    /// thresholdPct 0–100.
    pub ambang: f64,
    /// netFactorPct 0–1000.
    pub faktor: f64,
    /// roundingKg 1–100000.
    pub pembulatan: i64,
    /// tolerancePct 0–100, hanya label laporan.
    pub toleransi: f64,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Baris {
    pub kategori: i64,
    pub nama: String,
    pub janjang: i64,
    /// Persen dalam per-sepuluh (48 = 4,8%), hanya tampilan/simpan; denda memakai nilai eksak.
    pub persen10: i64,
    pub denda_kg: i64,
    pub allowed: i64,
    pub excess: i64,
    pub lebih_toleransi: bool,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Hasil {
    pub baris: Vec<Baris>,
    pub sampel_aktual: i64,
    pub catatan: Option<String>,
    pub potongan_kg: i64,
    /// Potongan × 100 / netto, 4 desimal.
    pub potongan_persen: f64,
    pub netto_kg: i64,
    pub total: i64,
}

fn seratus(v: f64) -> i128 {
    (v * 100.0).round() as i128
}

/// Bagi bulat, 0,5 menjauhi nol (pembilang/penyebut ≥ 0).
fn bagi_bulat(a: i128, b: i128) -> i128 {
    (2 * a + b) / (2 * b)
}

/// Rumus Excel KSK: pct = janjang × 100 / target; denda = bulat(max(0, pct − ambang) × faktor% × netto / pembulatan) × pembulatan.
/// Harus sama dengan `web/src/lib/tbs.ts`.
pub fn hitung(aturan: &[Aturan], target: i64, janjang_tiket: i64, tbs_kg: i64, harga: i64, janjang: &[(i64, i64)]) -> AppResult<Hasil> {
    if janjang.iter().any(|(_, j)| !(0..=99_999).contains(j)) {
        return Err(AppError::validation("Jumlah janjang tidak valid"));
    }
    if !(0..=9_999_999).contains(&janjang_tiket) || !(1..=100_000_000).contains(&harga) {
        return Err(AppError::validation("Janjang tiket dan harga tidak valid"));
    }
    let jj = |k: i64| janjang.iter().find(|(kk, _)| *kk == k).map_or(0, |(_, j)| *j);
    let lain: i64 = aturan.iter().filter(|a| a.kategori != RIPE && a.kategori != LONG_STALK).map(|a| jj(a.kategori)).sum();
    let ripe = (target.min(janjang_tiket) - lain).max(0);
    let sampel = lain + ripe;
    if sampel <= 0 {
        return Err(AppError::validation("Total sampel harus lebih dari nol"));
    }
    if !(1..=100_000).contains(&target) {
        return Err(AppError::validation("Target sampel tidak valid"));
    }
    if sampel > janjang_tiket {
        return Err(AppError::validation(format!(
            "Jumlah janjang grading ({sampel}) melebihi jumlah pada tiket timbang ({janjang_tiket})"
        )));
    }
    if !(1..=1_000_000_000).contains(&tbs_kg) {
        return Err(AppError::validation("Netto tiket tidak valid"));
    }
    let (t, netto) = (target as i128, tbs_kg as i128);
    let mut baris = Vec::new();
    for a in aturan {
        let j = if a.kategori == RIPE { ripe } else { jj(a.kategori) };
        let pembulatan = a.pembulatan.clamp(1, 100_000) as i128;
        // dendaRaw = (j×10000 − ambang₁₀₀×t) × faktor₁₀₀ × netto / (t × 10⁸)
        let pembilang = (j as i128 * 10_000 - seratus(a.ambang) * t).max(0) * seratus(a.faktor) * netto;
        let denda_kg = (bagi_bulat(pembilang, t * 100_000_000 * pembulatan) * pembulatan) as i64;
        let tol = seratus(a.toleransi);
        let allowed = (t * tol / 10_000) as i64;
        baris.push(Baris {
            kategori: a.kategori, nama: a.nama.clone(), janjang: j,
            persen10: bagi_bulat(j as i128 * 1000, t) as i64, denda_kg,
            allowed, excess: (j - allowed).max(0), lebih_toleransi: j as i128 * 10_000 > tol * t,
        });
    }
    let potongan_kg: i64 = baris.iter().map(|b| b.denda_kg).sum();
    if potongan_kg > tbs_kg {
        return Err(AppError::validation("Total denda melebihi netto timbang"));
    }
    let netto_kg = tbs_kg - potongan_kg;
    Ok(Hasil {
        baris,
        sampel_aktual: sampel,
        catatan: (sampel != target).then(|| format!("Jumlah sampel aktual {sampel} janjang; target {target} janjang.")),
        potongan_kg,
        potongan_persen: bagi_bulat(potongan_kg as i128 * 1_000_000, netto) as f64 / 10_000.0,
        netto_kg,
        total: netto_kg * harga,
    })
}

// ---------- Divisi & kendaraan ----------

#[derive(Serialize, Deserialize)]
pub struct DivisiReq {
    pub kode: String,
    pub nama: String,
    pub no_hp: Option<String>,
    pub aktif: bool,
}

pub fn daftar_divisi(c: &Connection) -> AppResult<Value> {
    let mut out = Vec::new();
    for r in c.query("SELECT ID,KODE,NAMA,NO_HP,AKTIF FROM MOB_TBS_DIVISI ORDER BY NAMA", &[])? {
        let r = r?;
        out.push(json!({
            "id": r.get::<_, i64>(0)?, "kode": r.get::<_, String>(1)?, "nama": r.get::<_, String>(2)?,
            "no_hp": r.get::<_, Option<String>>(3)?, "aktif": r.get::<_, String>(4)? == "Y",
        }));
    }
    Ok(json!({ "divisi": out }))
}

/// INSERT ... RETURNING ID atau UPDATE ... WHERE ID=:id; ORA-1 (unik) jadi Conflict.
fn simpan_master(
    c: &Connection,
    id: Option<i64>,
    insert: &str,
    update: &str,
    params: &[(&str, &dyn oracle::sql_type::ToSql)],
    label: &str,
    unik: &str,
) -> AppResult<Value> {
    transaksi(c, || {
        let r = match id {
            Some(id) => {
                let mut p = params.to_vec();
                p.push(("id", &id));
                c.execute_named(update, &p).and_then(|s| s.row_count()).map(|n| (n > 0).then_some(id))
            }
            None => {
                let mut p = params.to_vec();
                p.push(("id", &None::<i64>));
                c.execute_named(insert, &p)
                    .and_then(|s| s.returned_values::<_, i64>("id"))
                    .map(|v| v.into_iter().next())
            }
        };
        match r {
            Ok(Some(id)) => Ok(json!({ "id": id })),
            Ok(None) => Err(AppError::NotFound(format!("{label} tidak ditemukan"))),
            Err(e) if e.oci_code() == Some(1) => Err(AppError::Conflict(format!("{unik} sudah dipakai"))),
            Err(e) => Err(e.into()),
        }
    })
}

pub fn simpan_divisi(c: &Connection, id: Option<i64>, p: &DivisiReq) -> AppResult<Value> {
    let kode = teks(&p.kode, 20, "Kode divisi")?.to_uppercase();
    let nama = teks(&p.nama, 100, "Nama divisi")?;
    let hp = teks_opsional(p.no_hp.as_deref(), 30, "No. HP")?;
    let aktif = if p.aktif { "Y" } else { "T" };
    simpan_master(
        c, id,
        "INSERT INTO MOB_TBS_DIVISI (KODE,NAMA,NO_HP,AKTIF) VALUES (:k,:n,:h,:a) RETURNING ID INTO :id",
        "UPDATE MOB_TBS_DIVISI SET KODE=:k,NAMA=:n,NO_HP=:h,AKTIF=:a WHERE ID=:id",
        &[("k", &kode), ("n", &nama), ("h", &hp), ("a", &aktif)],
        "Divisi", "Kode divisi",
    )
}

#[derive(Serialize, Deserialize)]
pub struct KendaraanReq {
    pub no_polisi: String,
    /// Driver default; di nota tetap bisa diubah.
    pub driver: Option<String>,
    pub aktif: bool,
}

pub fn daftar_kendaraan(c: &Connection) -> AppResult<Value> {
    let mut out = Vec::new();
    for r in c.query("SELECT ID,NO_POLISI,DRIVER,AKTIF FROM MOB_TBS_KENDARAAN ORDER BY NO_POLISI", &[])? {
        let r = r?;
        out.push(json!({
            "id": r.get::<_, i64>(0)?, "no_polisi": r.get::<_, String>(1)?,
            "driver": r.get::<_, Option<String>>(2)?, "aktif": r.get::<_, String>(3)? == "Y",
        }));
    }
    Ok(json!({ "kendaraan": out }))
}

pub fn simpan_kendaraan(c: &Connection, id: Option<i64>, p: &KendaraanReq) -> AppResult<Value> {
    let no = teks(&p.no_polisi, 20, "No. polisi")?.to_uppercase();
    let driver = teks_opsional(p.driver.as_deref(), 60, "Nama driver")?;
    let aktif = if p.aktif { "Y" } else { "T" };
    simpan_master(
        c, id,
        "INSERT INTO MOB_TBS_KENDARAAN (NO_POLISI,DRIVER,AKTIF) VALUES (:np,:dr,:a) RETURNING ID INTO :id",
        "UPDATE MOB_TBS_KENDARAAN SET NO_POLISI=:np,DRIVER=:dr,AKTIF=:a WHERE ID=:id",
        &[("np", &no), ("dr", &driver), ("a", &aktif)],
        "Kendaraan", "No. polisi",
    )
}

// ---------- Aturan ----------

#[derive(Serialize, Deserialize)]
pub struct PengaturanGrading {
    pub target_sampel: i64,
    pub aturan: Vec<Aturan>,
}

pub fn pengaturan_grading(c: &Connection) -> AppResult<PengaturanGrading> {
    let mut aturan = Vec::new();
    let mut target_sampel = None;
    for r in c.query(
        "SELECT a.KATEGORI,a.NAMA,a.AMBANG,a.FAKTOR_PCT,a.PEMBULATAN,a.TOLERANSI,p.TARGET_SAMPEL
         FROM MOB_TBS_ATURAN a CROSS JOIN MOB_TBS_PENGATURAN p WHERE p.ID=1 ORDER BY a.KATEGORI",
        &[],
    )? {
        let r = r?;
        target_sampel = Some(r.get(6)?);
        aturan.push(Aturan {
            kategori: r.get(0)?, nama: r.get(1)?, ambang: r.get(2)?, faktor: r.get(3)?, pembulatan: r.get(4)?, toleransi: r.get(5)?,
        });
    }
    let target_sampel = target_sampel.ok_or_else(|| AppError::Internal("Pengaturan grading TBS belum tersedia".into()))?;
    Ok(PengaturanGrading { target_sampel, aturan })
}

pub fn simpan_aturan(c: &Connection, daftar: &[Aturan], target_sampel: Option<i64>) -> AppResult<Value> {
    transaksi(c, || {
        if let Some(target) = target_sampel {
            if !(1..=99_999).contains(&target) {
                return Err(AppError::validation("Target sampel harus antara 1 dan 99.999 janjang"));
            }
            c.execute("UPDATE MOB_TBS_PENGATURAN SET TARGET_SAMPEL=:1 WHERE ID=1", &[&target])?;
        }
        for a in daftar {
            if !(0.0..=100.0).contains(&a.ambang) || !(0.0..=1000.0).contains(&a.faktor)
                || !(1..=100_000).contains(&a.pembulatan) || !(0.0..=100.0).contains(&a.toleransi)
            {
                return Err(AppError::validation(format!("Ambang/faktor/pembulatan/toleransi {} tidak valid", a.nama)));
            }
            let n = c
                .execute_named(
                    "UPDATE MOB_TBS_ATURAN SET AMBANG=:a,FAKTOR_PCT=:f,PEMBULATAN=:b,TOLERANSI=:t WHERE KATEGORI=:k",
                    &[("a", &a.ambang), ("f", &a.faktor), ("b", &a.pembulatan), ("t", &a.toleransi), ("k", &a.kategori)],
                )?
                .row_count()?;
            if n == 0 {
                return Err(AppError::NotFound("Kategori grading tidak ditemukan".into()));
            }
        }
        Ok(json!({ "ok": true }))
    })
}

// ---------- Nota ----------

#[derive(Serialize, Deserialize)]
pub struct Janjang {
    pub kategori: i64,
    pub janjang: i64,
}

#[derive(Serialize, Deserialize)]
pub struct NotaReq {
    pub divisi_id: i64,
    pub kebun: String,
    pub tanggal: NaiveDate,
    pub jam: Option<String>,
    pub driver: Option<String>,
    pub no_kendaraan: Option<String>,
    pub no_spb: Option<String>,
    /// Target yang digunakan untuk pratinjau, diverifikasi terhadap target resmi.
    pub sampel: i64,
    /// Jumlah janjang pada tiket timbang.
    pub janjang_tiket: i64,
    pub tbs_kg: i64,
    pub harga: i64,
    pub janjang: Vec<Janjang>,
}

#[derive(Deserialize)]
pub struct FilterNota {
    pub dari: NaiveDate,
    pub sampai: NaiveDate,
    pub divisi: Option<i64>,
    /// BELUM / LUNAS; LUNAS menyaring menurut tanggal bayar, selain itu menurut tanggal nota.
    pub status: Option<String>,
}

const KOLOM: &str = "n.ID,n.DIVISI_ID,p.KODE,p.NAMA,n.KEBUN,n.DISIVI,n.TANGGAL,n.JAM,n.DRIVER,n.NO_KENDARAAN,n.SAMPEL,
    n.TBS_KG,n.POTONGAN_KG,n.NETTO_KG,n.HARGA,n.TOTAL,n.TGL_BAYAR,n.BAYAR_USER,n.DIBUAT_USER,n.JANJANG_TIKET,n.NO_SPB";

fn nota_json(r: &oracle::Row) -> AppResult<Value> {
    let id: i64 = r.get(0)?;
    Ok(json!({
        "id": id, "nomor": format!("TBS-{id:06}"), "divisi_id": r.get::<_, i64>(1)?,
        "divisi_kode": r.get::<_, String>(2)?, "divisi_nama": r.get::<_, String>(3)?,
        "kebun": r.get::<_, String>(4)?, "disivi": r.get::<_, Option<String>>(5)?,
        "tanggal": r.get::<_, NaiveDateTime>(6)?.date(), "jam": r.get::<_, Option<String>>(7)?,
        "driver": r.get::<_, Option<String>>(8)?, "no_kendaraan": r.get::<_, Option<String>>(9)?,
        "sampel": r.get::<_, i64>(10)?, "tbs_kg": r.get::<_, i64>(11)?, "potongan_kg": r.get::<_, i64>(12)?,
        "netto_kg": r.get::<_, i64>(13)?, "harga": r.get::<_, i64>(14)?, "total": r.get::<_, i64>(15)?,
        "tgl_bayar": r.get::<_, Option<NaiveDateTime>>(16)?.map(|d| d.date()),
        "bayar_user": r.get::<_, Option<String>>(17)?, "dibuat_user": r.get::<_, Option<String>>(18)?,
        "janjang_tiket": r.get::<_, Option<i64>>(19)?, "no_spb": r.get::<_, Option<String>>(20)?,
    }))
}

pub fn daftar_nota(c: &Connection, f: &FilterNota) -> AppResult<Value> {
    if f.dari > f.sampai {
        return Err(AppError::validation("Rentang tanggal tidak valid"));
    }
    let lunas = f.status.as_deref() == Some("LUNAS");
    let kolom_tgl = if lunas { "n.TGL_BAYAR" } else { "n.TANGGAL" };
    let sql = format!(
        "SELECT {KOLOM} FROM MOB_TBS_NOTA n JOIN MOB_TBS_DIVISI p ON p.ID=n.DIVISI_ID
         WHERE {kolom_tgl} BETWEEN :dari AND :sampai AND (:divisi IS NULL OR n.DIVISI_ID=:divisi)
           AND (:status IS NULL OR (:status='LUNAS' AND n.TGL_BAYAR IS NOT NULL) OR (:status='BELUM' AND n.TGL_BAYAR IS NULL))
         ORDER BY {kolom_tgl},n.ID"
    );
    let mut out = Vec::new();
    for r in c.query_named(&sql, &[("dari", &f.dari), ("sampai", &f.sampai), ("divisi", &f.divisi), ("status", &f.status)])? {
        out.push(nota_json(&r?)?);
    }
    Ok(json!({ "nota": out }))
}

pub fn detail_nota(c: &Connection, id: i64) -> AppResult<Value> {
    let r = opt(c.query_row_named(
        &format!("SELECT {KOLOM} FROM MOB_TBS_NOTA n JOIN MOB_TBS_DIVISI p ON p.ID=n.DIVISI_ID WHERE n.ID=:id"),
        &[("id", &id)],
    ))?
    .ok_or_else(|| AppError::NotFound("Nota TBS tidak ditemukan".into()))?;
    let mut nota = nota_json(&r)?;
    let mut grading = Vec::new();
    for r in c.query_named(
        "SELECT KATEGORI,NAMA,JANJANG,PERSEN,DENDA_KG FROM MOB_TBS_GRADING WHERE NOTA_ID=:id ORDER BY KATEGORI",
        &[("id", &id)],
    )? {
        let r = r?;
        grading.push(json!({
            "kategori": r.get::<_, i64>(0)?, "nama": r.get::<_, String>(1)?, "janjang": r.get::<_, i64>(2)?,
            "persen": r.get::<_, f64>(3)?, "denda_kg": r.get::<_, i64>(4)?,
        }));
    }
    nota["grading"] = json!(grading);
    Ok(nota)
}

/// Kunci nota yang belum dibayar.
fn kunci_belum_bayar(c: &Connection, id: i64) -> AppResult<i64> {
    let r = opt(c.query_row_named("SELECT TGL_BAYAR,SAMPEL FROM MOB_TBS_NOTA WHERE ID=:id FOR UPDATE", &[("id", &id)]))?
        .ok_or_else(|| AppError::NotFound("Nota TBS tidak ditemukan".into()))?;
    if r.get::<_, Option<NaiveDateTime>>(0)?.is_some() {
        return Err(AppError::Conflict("Nota sudah dibayar; batalkan pembayaran dahulu".into()));
    }
    Ok(r.get(1)?)
}

fn tulis_nota(c: &Connection, u: &Operator, id: Option<i64>, p: &NotaReq) -> AppResult<i64> {
    let kebun = teks(&p.kebun, 100, "Kebun")?;
    let jam = teks(p.jam.as_deref().unwrap_or_default(), 5, "Jam timbang")?;
    let driver = teks(p.driver.as_deref().unwrap_or_default(), 60, "Nama driver")?;
    let kendaraan = teks(p.no_kendaraan.as_deref().unwrap_or_default(), 20, "No. kendaraan")?.to_uppercase();
    let spb = teks(p.no_spb.as_deref().unwrap_or_default(), 30, "No. SPB")?.to_uppercase();
    if chrono::NaiveTime::parse_from_str(&jam, "%H:%M").is_err() {
        return Err(AppError::validation("Jam timbang tidak valid"));
    }
    if p.tanggal > faktur::sekarang(c)?.0 {
        return Err(AppError::validation("Tanggal tidak boleh melewati hari ini"));
    }
    // DISIVI di nota = salinan kode divisi saat disimpan.
    let disivi: String = opt(c.query_row_as_named(
        "SELECT KODE FROM MOB_TBS_DIVISI WHERE ID=:id AND AKTIF='Y'",
        &[("id", &p.divisi_id)],
    ))?
    .ok_or_else(|| AppError::validation("Divisi tidak ditemukan atau tidak aktif"))?;
    let ada: i64 = c.query_row_as_named(
        "SELECT COUNT(*) FROM MOB_TBS_KENDARAAN WHERE NO_POLISI=:np AND AKTIF='Y'",
        &[("np", &kendaraan)],
    )?;
    if ada == 0 {
        return Err(AppError::validation("Kendaraan tidak ditemukan atau tidak aktif"));
    }
    let dipakai: i64 = c.query_row_as_named(
        "SELECT COUNT(*) FROM MOB_TBS_NOTA WHERE NO_SPB=:s AND ID<>NVL(:id,-1)",
        &[("s", &spb), ("id", &id)],
    )?;
    if dipakai > 0 {
        return Err(AppError::Conflict(format!("No. SPB {spb} sudah dipakai nota lain")));
    }
    let jj: Vec<(i64, i64)> = p.janjang.iter().map(|j| (j.kategori, j.janjang)).collect();
    let pengaturan = pengaturan_grading(c)?;
    let sampel = match id {
        Some(id) => kunci_belum_bayar(c, id)?,
        None => pengaturan.target_sampel,
    };
    if p.sampel != sampel {
        return Err(AppError::Rule {
            kode: "TARGET_SAMPEL_BERUBAH",
            pesan: format!("Target sampel yang berlaku adalah {sampel} janjang. Periksa kembali pratinjau nota."),
        });
    }
    if let Some(a) = pengaturan.aturan.iter().find(|a| a.kategori != RIPE && !jj.iter().any(|(k, _)| *k == a.kategori)) {
        return Err(AppError::validation(format!("Janjang {} wajib diisi", a.nama)));
    }
    let h = hitung(&pengaturan.aturan, sampel, p.janjang_tiket, p.tbs_kg, p.harga, &jj)?;
    let id = match id {
        Some(id) => {
            c.execute_named(
                "UPDATE MOB_TBS_NOTA SET DIVISI_ID=:pt,KEBUN=:kb,DISIVI=:dv,TANGGAL=:tg,JAM=:jm,DRIVER=:dr,NO_KENDARAAN=:nk,NO_SPB=:sb,
                   SAMPEL=:sp,JANJANG_TIKET=:jt,TBS_KG=:tb,POTONGAN_KG=:po,NETTO_KG=:ne,HARGA=:hg,TOTAL=:tt WHERE ID=:id",
                &[("pt", &p.divisi_id), ("kb", &kebun), ("dv", &disivi), ("tg", &p.tanggal), ("jm", &jam), ("dr", &driver),
                  ("nk", &kendaraan), ("sb", &spb), ("sp", &sampel), ("jt", &p.janjang_tiket), ("tb", &p.tbs_kg), ("po", &h.potongan_kg),
                  ("ne", &h.netto_kg), ("hg", &p.harga), ("tt", &h.total), ("id", &id)],
            )?;
            c.execute_named("DELETE FROM MOB_TBS_GRADING WHERE NOTA_ID=:id", &[("id", &id)])?;
            id
        }
        None => c
            .execute_named(
                "INSERT INTO MOB_TBS_NOTA (DIVISI_ID,KEBUN,DISIVI,TANGGAL,JAM,DRIVER,NO_KENDARAAN,NO_SPB,SAMPEL,JANJANG_TIKET,TBS_KG,POTONGAN_KG,
                   NETTO_KG,HARGA,TOTAL,DIBUAT_USER)
                 VALUES (:pt,:kb,:dv,:tg,:jm,:dr,:nk,:sb,:sp,:jt,:tb,:po,:ne,:hg,:tt,:us) RETURNING ID INTO :id",
                &[("pt", &p.divisi_id), ("kb", &kebun), ("dv", &disivi), ("tg", &p.tanggal), ("jm", &jam), ("dr", &driver),
                  ("nk", &kendaraan), ("sb", &spb), ("sp", &sampel), ("jt", &p.janjang_tiket), ("tb", &p.tbs_kg), ("po", &h.potongan_kg),
                  ("ne", &h.netto_kg), ("hg", &p.harga), ("tt", &h.total), ("us", &u.nama), ("id", &None::<i64>)],
            )?
            .returned_values::<_, i64>("id")?
            .into_iter()
            .next()
            .ok_or_else(|| AppError::Internal("Oracle tidak mengembalikan ID nota".into()))?,
    };
    for b in &h.baris {
        c.execute_named(
            "INSERT INTO MOB_TBS_GRADING (NOTA_ID,KATEGORI,NAMA,JANJANG,PERSEN,DENDA_KG) VALUES (:n,:k,:nm,:j,:p,:d)",
            &[("n", &id), ("k", &b.kategori), ("nm", &b.nama), ("j", &b.janjang),
              ("p", &(b.persen10 as f64 / 10.0)), ("d", &b.denda_kg)],
        )?;
    }
    Ok(id)
}

pub fn buat_nota(c: &Connection, u: &Operator, key: &str, p: &NotaReq) -> AppResult<String> {
    tulis(c, u, key, "TBS_NOTA", p, || Ok(tulis_nota(c, u, None, p)?.to_string()))
}

pub fn ubah_nota(c: &Connection, u: &Operator, id: i64, p: &NotaReq) -> AppResult<Value> {
    transaksi(c, || Ok(json!({ "id": tulis_nota(c, u, Some(id), p)? })))
}

pub fn hapus_nota(c: &Connection, id: i64) -> AppResult<Value> {
    transaksi(c, || {
        kunci_belum_bayar(c, id)?;
        c.execute_named("DELETE FROM MOB_TBS_NOTA WHERE ID=:id", &[("id", &id)])?;
        Ok(json!({ "ok": true }))
    })
}

// ---------- Pembayaran (kas keluar) ----------

#[derive(Deserialize)]
pub struct BayarReq {
    pub tanggal: NaiveDate,
    /// Akun KAS khusus pembelian TBS (bukan harus default).
    pub akun_id: i64,
}

/// Tandai lunas dari akun KAS pilihan lalu tarik sumber TBS tanggal itu ke buku kas dalam transaksi yang sama.
pub fn bayar(c: &Connection, u: &Operator, id: i64, p: &BayarReq) -> AppResult<Value> {
    if p.tanggal > faktur::sekarang(c)?.0 {
        return Err(AppError::validation("Tanggal bayar tidak boleh melewati hari ini"));
    }
    faktur::cek_periode(c, p.tanggal)?;
    transaksi(c, || {
        let mulai = opt(c.query_row_named(
            "SELECT TGL_SALDO_AWAL FROM MOB_KAS_AKUN WHERE ID=:id AND JENIS='KAS' AND AKTIF='Y' FOR UPDATE",
            &[("id", &p.akun_id)],
        ))?
        .ok_or_else(|| AppError::validation("Pilih akun KAS aktif untuk pembayaran TBS"))?
        .get::<_, NaiveDateTime>(0)?
        .date();
        if p.tanggal < mulai {
            return Err(AppError::validation("Tanggal bayar sebelum tanggal saldo awal akun"));
        }
        kunci_belum_bayar(c, id)?;
        // Nomor pembayaran naik tiap bayar (REF kas 'TBS-<id>[-n]'); data lama tanpa BAYAR_KE yang pernah
        // diposting dihitung sebagai pembayaran ke-1.
        let n = c
            .execute_named(
                "UPDATE MOB_TBS_NOTA SET TGL_BAYAR=:t,BAYAR_USER=:u,AKUN_ID=:a,
                   BAYAR_KE=GREATEST(NVL(BAYAR_KE,0),
                     (SELECT LEAST(COUNT(*),1) FROM MOB_KAS_MUTASI WHERE SUMBER='TBS' AND REF='TBS-'||:id)) + 1
                 WHERE ID=:id AND TANGGAL<=:t",
                &[("t", &p.tanggal), ("u", &u.nama), ("a", &p.akun_id), ("id", &id)],
            )?
            .row_count()?;
        if n == 0 {
            return Err(AppError::validation("Tanggal bayar tidak boleh sebelum tanggal nota"));
        }
        kas::tarik_isi(c, u, &kas::TarikReq { dari: p.tanggal, sampai: p.tanggal }, Some("TBS"))?;
        Ok(json!({ "ok": true }))
    })
}

/// Hapus status lunas; tarik ulang tanggal bayar lama menghasilkan mutasi koreksi (kas masuk).
pub fn batal_bayar(c: &Connection, u: &Operator, id: i64) -> AppResult<Value> {
    transaksi(c, || {
        let r = opt(c.query_row_named("SELECT TGL_BAYAR FROM MOB_TBS_NOTA WHERE ID=:id FOR UPDATE", &[("id", &id)]))?
            .ok_or_else(|| AppError::NotFound("Nota TBS tidak ditemukan".into()))?;
        let Some(tgl) = r.get::<_, Option<NaiveDateTime>>(0)?.map(|d| d.date()) else {
            return Err(AppError::Conflict("Nota belum dibayar".into()));
        };
        faktur::cek_periode(c, tgl)?;
        c.execute_named("UPDATE MOB_TBS_NOTA SET TGL_BAYAR=NULL,BAYAR_USER=NULL,AKUN_ID=NULL WHERE ID=:id", &[("id", &id)])?;
        kas::tarik_isi(c, u, &kas::TarikReq { dari: tgl, sampai: tgl }, Some("TBS"))?;
        Ok(json!({ "ok": true }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parameter default Excel KSK: (kategori, nama, ambang, faktor %, pembulatan, toleransi).
    fn ksk() -> Vec<Aturan> {
        [(1, "UN RIPE", 0.0, 50.0), (2, "UNDER RIPE", 3.0, 50.0), (3, "RIPE", 0.0, 0.0), (4, "OVER RIPE", 5.0, 25.0),
         (5, "EMPTY BUNCH", 0.0, 100.0), (6, "ROTTEN", 0.0, 50.0), (7, "ABNORMAL", 5.0, 50.0), (8, "LONG STALK", 0.0, 1.0)]
            .into_iter()
            .map(|(k, n, a, f)| Aturan { kategori: k, nama: n.into(), ambang: a, faktor: f, pembulatan: 10, toleransi: a })
            .collect()
    }

    #[test]
    fn contoh_acuan_spesifikasi() {
        let jj = [(1, 2), (2, 4), (4, 12), (5, 0), (6, 3), (7, 9), (8, 5)];
        let h = hitung(&ksk(), 125, 300, 3880, 1, &jj).unwrap();
        let d: Vec<_> = h.baris.iter().map(|b| (b.janjang, b.denda_kg)).collect();
        assert_eq!(d, [(2, 30), (4, 0), (95, 0), (12, 40), (0, 0), (3, 50), (9, 40), (5, 0)]);
        assert_eq!((h.sampel_aktual, h.catatan, h.potongan_kg, h.potongan_persen, h.netto_kg), (125, None, 160, 4.1237, 3720));
        // Label toleransi: abnormal 9 > floor(125×5%) = 6 -> lebih 3; underripe 4 > 3,75 janjang (3%).
        assert_eq!((h.baris[6].allowed, h.baris[6].excess, h.baris[6].lebih_toleransi), (6, 3, true));
        assert!(h.baris[1].lebih_toleransi && !h.baris[4].lebih_toleransi);
    }

    /// Aturan seed lama di DB setelah migrasi: ambang = toleransi lama, faktor % = faktor × 100, pembulatan 10.
    fn seed_lama() -> Vec<Aturan> {
        [(1, "UN RIPE", 0.0, 50.0), (2, "UNDER RIPE", 0.0, 20.0), (3, "RIPE", 0.0, 0.0), (4, "OVER RIPE", 5.0, 25.0),
         (5, "EMPTY BUNCH", 0.0, 50.0), (6, "ROTTEN", 0.0, 0.0), (7, "ABNORMAL", 0.0, 0.0), (8, "LONG STALK", 0.0, 0.0)]
            .into_iter()
            .map(|(k, n, a, f)| Aturan { kategori: k, nama: n.into(), ambang: a, faktor: f, pembulatan: 10, toleransi: a })
            .collect()
    }

    #[test]
    fn nota_pom_ksk_04_12_2026() {
        let jj = [(2, 6), (4, 8), (7, 8)];
        let h = hitung(&seed_lama(), 125, 125, 2140, 3150, &jj).unwrap();
        let d: Vec<_> = h.baris.iter().map(|b| (b.janjang, b.persen10, b.denda_kg)).collect();
        assert_eq!(d[1..4], [(6, 48, 20), (103, 824, 0), (8, 64, 10)]);
        assert_eq!(d[6], (8, 64, 0));
        assert_eq!((h.potongan_kg, h.netto_kg, h.total), (30, 2110, 6_646_500));
        // Default KSK spesifikasi: abnormal (6,4 − 5)% × 50% × 2140 = 14,98 -> 10 kg, jadi beda 10 kg dari nota.
        let k = hitung(&ksk(), 125, 125, 2140, 3150, &jj).unwrap();
        assert_eq!((k.baris[6].denda_kg, k.potongan_kg, k.netto_kg), (10, 40, 2100));
    }

    #[test]
    fn sama_dengan_grading_xlsx_pks_ksk() {
        let jj = [(1, 1), (2, 5), (4, 7), (5, 1), (6, 1), (7, 7), (8, 17)];
        let h = hitung(&ksk(), 125, 125, 6000, 1, &jj).unwrap();
        let d: Vec<_> = h.baris.iter().map(|b| (b.janjang, b.denda_kg)).collect();
        assert_eq!(d, [(1, 20), (5, 30), (103, 0), (7, 10), (1, 50), (1, 20), (7, 20), (17, 10)]);
        assert_eq!((h.potongan_kg, h.potongan_persen, h.netto_kg), (160, 2.6667, 5840));
    }

    #[test]
    fn ripe_dari_janjang_tiket_dan_catatan_sampel() {
        let h = hitung(&ksk(), 125, 100, 1000, 1, &[(1, 10), (8, 50)]).unwrap();
        assert_eq!((h.baris[2].janjang, h.sampel_aktual), (90, 100));
        assert_eq!(h.catatan.as_deref(), Some("Jumlah sampel aktual 100 janjang; target 125 janjang."));
        // Long stalk tidak ikut total sampel: 4% × 1% × 1000 = 0,4 -> 0.
        assert_eq!(h.baris[7].denda_kg, 0);
    }

    #[test]
    fn validasi_spesifikasi() {
        let pesan = |r: AppResult<Hasil>| r.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(pesan(hitung(&ksk(), 125, 0, 1000, 1, &[])).contains("Total sampel harus lebih dari nol"));
        assert!(pesan(hitung(&ksk(), 0, 10, 1000, 1, &[(1, 1)])).contains("Target sampel tidak valid"));
        assert!(pesan(hitung(&ksk(), 10, 5, 1000, 1, &[(1, 6)])).contains("Jumlah janjang grading (6) melebihi jumlah pada tiket timbang (5)"));
        assert!(pesan(hitung(&ksk(), 10, 10, 0, 1, &[])).contains("Netto tiket tidak valid"));
        let semua_kosong: Vec<_> = ksk().into_iter().map(|a| Aturan { faktor: 1000.0, ..a }).collect();
        assert!(pesan(hitung(&semua_kosong, 10, 10, 1000, 1, &[(5, 10)])).contains("Total denda melebihi netto timbang"));
    }

    #[test]
    fn setengah_dibulatkan_menjauhi_nol() {
        // 1 dari 100 × 50% × 1000 = 5 kg tepat -> pembulatan 10 menjadi 10.
        let h = hitung(&ksk(), 100, 100, 1000, 1, &[(1, 1)]).unwrap();
        assert_eq!(h.baris[0].denda_kg, 10);
    }
}
