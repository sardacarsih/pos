use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{Datelike, Months, NaiveDate};
use oracle::Connection;
use serde::{Deserialize, Serialize};

use super::{AppState, Auth};
use crate::{
    auth::Role,
    db,
    error::{AppError, AppResult},
};

const BULAN: [&str; 12] = [
    "Januari",
    "Februari",
    "Maret",
    "April",
    "Mei",
    "Juni",
    "Juli",
    "Agustus",
    "September",
    "Oktober",
    "November",
    "Desember",
];
const TGL: &str = "'DD-MON-YYYY', 'NLS_DATE_LANGUAGE=ENGLISH'";

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(deny_unknown_fields)]
struct Rentang {
    dari: Option<NaiveDate>,
    sampai: Option<NaiveDate>,
    ditutup: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct Jadwal {
    periode: i32,
    bulan: String,
    remise1: Rentang,
    remise2: Rentang,
    bulanan: Rentang,
}

impl Jadwal {
    fn kosong(periode: i32) -> Self {
        Self {
            periode,
            bulan: BULAN[(periode % 100 - 1) as usize].into(),
            remise1: Rentang::default(),
            remise2: Rentang::default(),
            bulanan: Rentang::default(),
        }
    }

    fn rentang(&mut self, bagian: Bagian) -> &mut Rentang {
        match bagian {
            Bagian::Remise1 => &mut self.remise1,
            Bagian::Remise2 => &mut self.remise2,
            Bagian::Bulanan => &mut self.bulanan,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Bagian {
    Remise1,
    Remise2,
    Bulanan,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Batas {
    Dari,
    Sampai,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Ubah {
    bagian: Bagian,
    batas: Batas,
    #[serde(deserialize_with = "Deserialize::deserialize")]
    tanggal: Option<NaiveDate>,
    sebelumnya: Rentang,
    #[serde(default)]
    konfirmasi: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Kosongkan {
    remise1: Rentang,
    remise2: Rentang,
    bulanan: Rentang,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UbahStatus {
    bagian: Bagian,
    ditutup: bool,
    sebelumnya: Rentang,
}

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub(super) enum Hasil {
    Disimpan { jadwal: Jadwal },
    PerluKonfirmasi { peringatan: Vec<String> },
}

#[derive(Deserialize)]
pub(super) struct Tahun {
    tahun: i32,
}

fn baca(c: &Connection, awal: i32, akhir: i32) -> AppResult<Vec<Jadwal>> {
    let sql = format!(
        "SELECT PERIODE, BULAN,
         TO_DATE(R1DARI, {TGL}), TO_DATE(R1SAMPAI, {TGL}), REMISE1,
         TO_DATE(R2DARI, {TGL}), TO_DATE(R2SAMPAI, {TGL}), REMISE2,
         TO_DATE(BDARI, {TGL}), TO_DATE(BSAMPAI, {TGL}), BULANAN
         FROM POS_PERIODE WHERE PERIODE BETWEEN :awal AND :akhir ORDER BY PERIODE"
    );
    let mut jadwal = Vec::new();
    for row in c.query(&sql, &[&awal, &akhir])? {
        let row = row?;
        let periode: i32 = row.get(0)?;
        if !(1..=12).contains(&(periode % 100)) {
            continue;
        }
        let baca_rentang = |i: usize| -> AppResult<Rentang> {
            let flag: Option<String> = row.get(i + 2)?;
            Ok(Rentang {
                dari: row.get(i)?,
                sampai: row.get(i + 1)?,
                ditutup: flag.is_some_and(|v| v.trim().eq_ignore_ascii_case("Y")),
            })
        };
        jadwal.push(Jadwal {
            periode,
            bulan: row
                .get::<_, Option<String>>(1)?
                .filter(|nama| !nama.trim().is_empty())
                .unwrap_or_else(|| BULAN[(periode % 100 - 1) as usize].into()),
            remise1: baca_rentang(2)?,
            remise2: baca_rentang(5)?,
            bulanan: baca_rentang(8)?,
        });
    }
    Ok(jadwal)
}

fn peringatan(cur: &Jadwal, prev: Option<&Jadwal>, next: Option<&Jadwal>) -> Vec<String> {
    let mut hasil = Vec::new();
    let mut sambung = |akhir: Option<NaiveDate>, awal: Option<NaiveDate>, label: String| {
        if let (Some(akhir), Some(awal)) = (akhir, awal) {
            if let Some(esok) = akhir.succ_opt() {
                if awal != esok {
                    hasil.push(format!("{label} mulai {awal}, seharusnya {esok}."));
                }
            }
        }
    };
    sambung(
        cur.remise1.sampai,
        cur.remise2.dari,
        format!("Remise 2 periode {}", cur.periode),
    );
    for (sebelum, sesudah) in prev
        .map(|p| (p, cur))
        .into_iter()
        .chain(next.map(|n| (cur, n)))
    {
        sambung(
            sebelum.remise2.sampai,
            sesudah.remise1.dari,
            format!("Remise 1 periode {}", sesudah.periode),
        );
        sambung(
            sebelum.bulanan.sampai,
            sesudah.bulanan.dari,
            format!("Bulanan periode {}", sesudah.periode),
        );
    }
    hasil
}

pub(super) async fn daftar(
    State(s): State<AppState>,
    auth: Auth,
    Query(q): Query<Tahun>,
) -> AppResult<Json<Vec<Jadwal>>> {
    auth.peran(&[Role::Admin])?;
    if !(2000..=2100).contains(&q.tahun) {
        return Err(AppError::validation("Tahun harus antara 2000 dan 2100"));
    }
    let jadwal = db::run(&s.pool, move |c| {
        let mut tersimpan = baca(c, q.tahun * 100 + 1, q.tahun * 100 + 12)?
            .into_iter()
            .peekable();
        Ok((1..=12)
            .map(|bulan| {
                let periode = q.tahun * 100 + bulan;
                if tersimpan.peek().is_some_and(|j| j.periode == periode) {
                    tersimpan.next().unwrap()
                } else {
                    Jadwal::kosong(periode)
                }
            })
            .collect())
    })
    .await?;
    Ok(Json(jadwal))
}

pub(super) async fn ubah(
    State(s): State<AppState>,
    auth: Auth,
    Path(periode): Path<i32>,
    Json(form): Json<Ubah>,
) -> AppResult<Json<Hasil>> {
    auth.peran(&[Role::Admin])?;
    let bulan = bulan_periode(periode)?;
    if form
        .tanggal
        .is_some_and(|d| !(1..=9999).contains(&d.year()))
    {
        return Err(AppError::validation("Tanggal tidak valid"));
    }
    let id = |d: NaiveDate| d.year() * 100 + d.month() as i32;
    let prev = id(bulan - Months::new(1));
    let next = id(bulan + Months::new(1));
    let user = auth.0.sub;

    let hasil = db::run(&s.pool, move |c| {
        let hasil = simpan(c, periode, prev, next, &form);
        if matches!(&hasil, Ok(Hasil::Disimpan { .. })) {
            if let Err(e) = c.commit() {
                c.rollback()?;
                return Err(e.into());
            }
            tracing::info!(user, periode, "Pengaturan periode disimpan");
        } else {
            c.rollback()?;
        }
        hasil
    })
    .await?;
    Ok(Json(hasil))
}

fn bulan_periode(periode: i32) -> AppResult<NaiveDate> {
    NaiveDate::from_ymd_opt(periode / 100, (periode % 100) as u32, 1)
        .filter(|d| (2000..=2100).contains(&d.year()))
        .ok_or_else(|| AppError::validation("Periode tidak valid"))
}

fn kunci_jadwal(c: &Connection) -> AppResult<()> {
    // Serialize schedule edits, including absent rows and writers in BackOffice.
    c.execute(
        "LOCK TABLE POS_PERIODE IN SHARE ROW EXCLUSIVE MODE NOWAIT",
        &[],
    )
    .map_err(|e| match e.oci_code() {
        Some(54) => AppError::Conflict("Jadwal sedang diubah. Muat ulang dan coba lagi.".into()),
        _ => e.into(),
    })?;
    Ok(())
}

fn batas_pemakaian(jadwal: &Jadwal, bulan: NaiveDate) -> (NaiveDate, NaiveDate) {
    let mut mulai = bulan;
    let mut akhir = (bulan + Months::new(1)).pred_opt().unwrap();
    for rentang in [jadwal.remise1, jadwal.remise2, jadwal.bulanan] {
        for tanggal in [rentang.dari, rentang.sampai].into_iter().flatten() {
            mulai = mulai.min(tanggal);
            akhir = akhir.max(tanggal);
        }
    }
    (mulai, akhir)
}

fn pastikan_belum_dipakai(c: &Connection, jadwal: &Jadwal, bulan: NaiveDate) -> AppResult<()> {
    let (awal, akhir) = batas_pemakaian(jadwal, bulan);
    let (hari, _) = db::faktur::sekarang(c)?;
    if (awal..=akhir).contains(&hari) {
        return Err(AppError::Conflict(
            "Jadwal mencakup hari ini dan tidak bisa dikosongkan.".into(),
        ));
    }
    // NOWAIT keeps an ongoing posting or closing from racing the usage check.
    c.execute(
        "LOCK TABLE POS_PENJUALAN, MOB_JUAL_AUDIT, FIN_PINJAMAN, POS_KREDIT_ANGSURAN,
                    FIN_PINJAMAN_DETAIL, FIN_TAGIHAN_WASERDA, FIN_TAGIHAN_PINJAMAN IN SHARE MODE NOWAIT",
        &[],
    )
    .map_err(|e| match e.oci_code() {
        Some(54) => AppError::Conflict("Data transaksi sedang diproses. Coba lagi.".into()),
        _ => e.into(),
    })?;
    if jadwal_dipakai(c, jadwal.periode, awal, akhir)? {
        return Err(AppError::Conflict(
            "Periode sudah dipakai transaksi, angsuran, atau tagihan.".into(),
        ));
    }
    Ok(())
}

fn jadwal_dipakai(
    c: &Connection,
    periode: i32,
    awal: NaiveDate,
    akhir: NaiveDate,
) -> AppResult<bool> {
    let akhir_eksklusif = akhir.succ_opt().filter(|d| d.year() <= 9999);
    let dipakai: i32 = c.query_row_as_named(
        "SELECT CASE WHEN
          EXISTS (SELECT 1 FROM POS_PENJUALAN WHERE TANGGAL >= :awal AND (:akhir IS NULL OR TANGGAL < :akhir))
          OR EXISTS (SELECT 1 FROM MOB_JUAL_AUDIT WHERE TANGGAL >= :awal AND (:akhir IS NULL OR TANGGAL < :akhir))
          OR EXISTS (SELECT 1 FROM FIN_PINJAMAN WHERE TANGGAL >= :awal AND (:akhir IS NULL OR TANGGAL < :akhir))
          OR EXISTS (SELECT 1 FROM POS_KREDIT_ANGSURAN WHERE PERIODE = :periode)
          OR EXISTS (SELECT 1 FROM FIN_PINJAMAN_DETAIL WHERE PERIODE = :periode)
          OR EXISTS (SELECT 1 FROM FIN_TAGIHAN_WASERDA WHERE PERIODE = :periode)
          OR EXISTS (SELECT 1 FROM FIN_TAGIHAN_PINJAMAN WHERE PERIODE = :periode)
          THEN 1 ELSE 0 END FROM DUAL",
        &[("awal", &awal), ("akhir", &akhir_eksklusif), ("periode", &periode)],
    )?;
    Ok(dipakai != 0)
}

pub(crate) fn selftest(c: &Connection, hari: NaiveDate) -> AppResult<()> {
    let periode = hari.year() * 100 + hari.month() as i32;
    let bulan = bulan_periode(periode)?;
    let jadwal = baca(c, periode, periode)?
        .into_iter()
        .next()
        .unwrap_or_else(|| Jadwal::kosong(periode));
    let (awal, akhir) = batas_pemakaian(&jadwal, bulan);
    jadwal_dipakai(c, periode, awal, akhir)?;
    sudah_ditagih(c, periode, 3)?;
    Ok(())
}

pub(super) async fn kosongkan(
    State(s): State<AppState>,
    auth: Auth,
    Path(periode): Path<i32>,
    Json(form): Json<Kosongkan>,
) -> AppResult<Json<Jadwal>> {
    auth.peran(&[Role::Admin])?;
    let bulan = bulan_periode(periode)?;
    let user = auth.0.sub;
    let hasil = db::run(&s.pool, move |c| {
        let hasil = (|| {
            kunci_jadwal(c)?;
            let mut jadwal = baca(c, periode, periode)?
                .into_iter()
                .next()
                .ok_or_else(|| AppError::NotFound("Jadwal belum diatur".into()))?;
            let rentang = [jadwal.remise1, jadwal.remise2, jadwal.bulanan];
            if rentang.iter().any(|r| r.ditutup) {
                return Err(AppError::Conflict(
                    "Ada bagian periode yang sudah ditutup.".into(),
                ));
            }
            if rentang != [form.remise1, form.remise2, form.bulanan] {
                return Err(AppError::Conflict(
                    "Jadwal sudah berubah. Muat ulang dan coba lagi.".into(),
                ));
            }
            if rentang
                .iter()
                .all(|r| r.dari.is_none() && r.sampai.is_none())
            {
                c.rollback()?;
                return Ok(jadwal);
            }
            pastikan_belum_dipakai(c, &jadwal, bulan)?;
            c.execute(
                "UPDATE POS_PERIODE SET R1DARI = NULL, R1SAMPAI = NULL, R2DARI = NULL,
                 R2SAMPAI = NULL, BDARI = NULL, BSAMPAI = NULL WHERE PERIODE = :periode",
                &[&periode],
            )?;
            jadwal.remise1 = Rentang::default();
            jadwal.remise2 = Rentang::default();
            jadwal.bulanan = Rentang::default();
            c.commit()?;
            tracing::info!(user, periode, "Jadwal periode dikosongkan");
            Ok(jadwal)
        })();
        if hasil.is_err() {
            c.rollback()?;
        }
        hasil
    })
    .await?;
    Ok(Json(hasil))
}

pub(super) async fn ubah_status(
    State(s): State<AppState>,
    auth: Auth,
    Path(periode): Path<i32>,
    Json(form): Json<UbahStatus>,
) -> AppResult<Json<Jadwal>> {
    auth.peran(&[Role::Admin])?;
    bulan_periode(periode)?;
    let user = auth.0.sub;
    let jadwal = db::run(&s.pool, move |c| {
        let hasil = simpan_status(c, periode, &form).and_then(|(jadwal, berubah)| {
            c.commit()?;
            if berubah {
                tracing::info!(user, periode, bagian = ?form.bagian, ditutup = form.ditutup, "Status periode diubah dari web");
            }
            Ok(jadwal)
        });
        if hasil.is_err() {
            c.rollback()?;
        }
        hasil
    }).await?;
    Ok(Json(jadwal))
}

fn cek_status(rentang: Rentang, form: &UbahStatus) -> AppResult<bool> {
    // A retry already applied to the original dates succeeds safely.
    if rentang.dari != form.sebelumnya.dari || rentang.sampai != form.sebelumnya.sampai {
        return Err(AppError::Conflict(
            "Jadwal periode sudah berubah. Muat ulang dan coba lagi.".into(),
        ));
    }
    if rentang.ditutup == form.ditutup {
        return Ok(false);
    }
    if !matches!((rentang.dari, rentang.sampai), (Some(dari), Some(sampai)) if dari <= sampai) {
        return Err(AppError::validation(
            "Lengkapi rentang tanggal periode terlebih dahulu.",
        ));
    }
    Ok(true)
}

fn sudah_ditagih(c: &Connection, periode: i32, remise: i32) -> AppResult<bool> {
    let sudah_ditagih: i32 = c.query_row_as_named(
        "SELECT CASE WHEN EXISTS (
                SELECT 1 FROM FIN_TAGIHAN_WASERDA WHERE PERIODE = :periode AND REMISE = :remise
             ) OR (:remise = 3 AND EXISTS (
                SELECT 1 FROM FIN_TAGIHAN_PINJAMAN WHERE PERIODE = :periode
             )) THEN 1 ELSE 0 END FROM DUAL",
        &[("periode", &periode), ("remise", &remise)],
    )?;
    Ok(sudah_ditagih != 0)
}

fn simpan_status(c: &Connection, periode: i32, form: &UbahStatus) -> AppResult<(Jadwal, bool)> {
    kunci_jadwal(c)?;
    let mut jadwal = baca(c, periode, periode)?
        .into_iter()
        .next()
        .ok_or_else(|| AppError::NotFound("Jadwal belum diatur".into()))?;
    let rentang = jadwal.rentang(form.bagian);
    if !cek_status(*rentang, form)? {
        return Ok((jadwal, false));
    }
    let (kolom, remise) = match form.bagian {
        Bagian::Remise1 => ("REMISE1", 1),
        Bagian::Remise2 => ("REMISE2", 2),
        Bagian::Bulanan => ("BULANAN", 3),
    };
    if !form.ditutup && sudah_ditagih(c, periode, remise)? {
        return Err(AppError::Conflict(
            "Tagihan sudah terbentuk. Pembukaan kembali memerlukan penanganan di BackOffice."
                .into(),
        ));
    }
    let flag = if form.ditutup { "Y" } else { "T" };
    c.execute(
        &format!("UPDATE POS_PERIODE SET {kolom} = :flag WHERE PERIODE = :periode"),
        &[&flag, &periode],
    )?;
    rentang.ditutup = form.ditutup;
    Ok((jadwal, true))
}

fn simpan(c: &Connection, periode: i32, prev: i32, next: i32, form: &Ubah) -> AppResult<Hasil> {
    kunci_jadwal(c)?;
    let mut sekitar = baca(c, prev, next)?;
    let tersimpan = sekitar
        .iter()
        .position(|j| j.periode == periode)
        .map(|i| sekitar.remove(i));
    let baru = tersimpan.is_none();
    let mut jadwal = tersimpan.unwrap_or_else(|| Jadwal::kosong(periode));
    let rentang = jadwal.rentang(form.bagian);
    if rentang.ditutup {
        return Err(AppError::Conflict(
            "Bagian ini sudah ditutup. Muat ulang jadwal.".into(),
        ));
    }
    if *rentang != form.sebelumnya {
        return Err(AppError::Conflict(
            "Tanggal periode sudah berubah. Muat ulang jadwal.".into(),
        ));
    }
    let tanggal = match form.batas {
        Batas::Dari => &mut rentang.dari,
        Batas::Sampai => &mut rentang.sampai,
    };
    if *tanggal == form.tanggal {
        return Ok(Hasil::Disimpan { jadwal });
    }
    if form.tanggal.is_none() {
        // Check the previous dates before clearing one boundary.
        pastikan_belum_dipakai(c, &jadwal, bulan_periode(periode)?)?;
    }
    let rentang = jadwal.rentang(form.bagian);
    match form.batas {
        Batas::Dari => rentang.dari = form.tanggal,
        Batas::Sampai => rentang.sampai = form.tanggal,
    }
    if [jadwal.remise1, jadwal.remise2, jadwal.bulanan]
        .iter()
        .any(|r| matches!((r.dari, r.sampai), (Some(d), Some(s)) if d > s))
    {
        return Err(AppError::validation(
            "Tanggal mulai tidak boleh melebihi tanggal selesai",
        ));
    }
    let peringatan = peringatan(
        &jadwal,
        sekitar.iter().find(|j| j.periode == prev),
        sekitar.iter().find(|j| j.periode == next),
    );
    if !peringatan.is_empty() && peringatan != form.konfirmasi {
        return Ok(Hasil::PerluKonfirmasi { peringatan });
    }
    if baru {
        c.execute(
            "INSERT INTO POS_PERIODE (TAHUN, PERIODE, BULAN, REMISE1, R1DARI, R1SAMPAI,
             REMISE2, R2DARI, R2SAMPAI, BULANAN, BDARI, BSAMPAI)
             VALUES (:tahun, :periode, :bulan, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL, NULL)",
            &[&(periode / 100), &periode, &jadwal.bulan],
        )?;
    }
    let kolom = match (form.bagian, form.batas) {
        (Bagian::Remise1, Batas::Dari) => "R1DARI",
        (Bagian::Remise1, Batas::Sampai) => "R1SAMPAI",
        (Bagian::Remise2, Batas::Dari) => "R2DARI",
        (Bagian::Remise2, Batas::Sampai) => "R2SAMPAI",
        (Bagian::Bulanan, Batas::Dari) => "BDARI",
        (Bagian::Bulanan, Batas::Sampai) => "BSAMPAI",
    };
    c.execute(
        &format!(
            "UPDATE POS_PERIODE SET {kolom} = TO_CHAR(:tanggal, {TGL}) WHERE PERIODE = :periode"
        ),
        &[&form.tanggal, &periode],
    )?;
    Ok(Hasil::Disimpan { jadwal })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ubah_status_memerlukan_jadwal_valid_dan_mengenali_retry() {
        let terbuka = Rentang {
            dari: NaiveDate::from_ymd_opt(2026, 11, 1),
            sampai: NaiveDate::from_ymd_opt(2026, 11, 15),
            ditutup: false,
        };
        let tutup = UbahStatus {
            bagian: Bagian::Remise1,
            ditutup: true,
            sebelumnya: terbuka,
        };
        assert!(cek_status(terbuka, &tutup).unwrap());
        let ditutup = Rentang {
            ditutup: true,
            ..terbuka
        };
        assert!(!cek_status(ditutup, &tutup).unwrap());
        let buka = UbahStatus {
            ditutup: false,
            sebelumnya: ditutup,
            ..tutup
        };
        assert!(cek_status(ditutup, &buka).unwrap());
        let kosong = Rentang::default();
        let tutup_kosong = UbahStatus {
            ditutup: true,
            sebelumnya: kosong,
            ..buka
        };
        assert!(matches!(
            cek_status(kosong, &tutup_kosong),
            Err(AppError::Validation(_))
        ));
        assert!(matches!(
            cek_status(terbuka, &tutup_kosong),
            Err(AppError::Conflict(_))
        ));
    }

    #[test]
    fn cek_pemakaian_mencakup_bulan_dan_batas_jadwal_lintas_bulan() {
        let bulan = bulan_periode(202702).unwrap();
        let mut jadwal = Jadwal::kosong(202702);
        assert_eq!(
            batas_pemakaian(&jadwal, bulan),
            (bulan, NaiveDate::from_ymd_opt(2027, 2, 28).unwrap())
        );
        jadwal.remise1.dari = NaiveDate::from_ymd_opt(2027, 1, 28);
        jadwal.bulanan.sampai = NaiveDate::from_ymd_opt(2027, 3, 3);
        assert_eq!(
            batas_pemakaian(&jadwal, bulan),
            (jadwal.remise1.dari.unwrap(), jadwal.bulanan.sampai.unwrap())
        );
    }

    #[test]
    fn tanggal_kosong_harus_dikirim_secara_eksplisit() {
        let mut payload = json!({
            "bagian": "remise1",
            "batas": "dari",
            "sebelumnya": {"dari": null, "sampai": null, "ditutup": false}
        });
        assert!(serde_json::from_value::<Ubah>(payload.clone()).is_err());
        payload["tanggal"] = json!(null);
        assert!(
            serde_json::from_value::<Ubah>(payload.clone())
                .unwrap()
                .tanggal
                .is_none()
        );
        payload["tanggal"] = json!("2026-02-30");
        assert!(serde_json::from_value::<Ubah>(payload).is_err());
    }

    #[test]
    fn kesinambungan_memeriksa_jeda_dan_tumpang_tindih_lintas_tahun() {
        let desember = NaiveDate::from_ymd_opt(2026, 12, 31);
        let januari = NaiveDate::from_ymd_opt(2027, 1, 1);
        let mut prev = Jadwal::kosong(202612);
        prev.remise2.sampai = desember;
        prev.bulanan.sampai = desember;
        let mut cur = Jadwal::kosong(202701);
        cur.remise1.dari = januari;
        cur.bulanan.dari = januari;
        assert!(peringatan(&cur, Some(&prev), None).is_empty());
        cur.remise1.dari = desember;
        cur.bulanan.dari = NaiveDate::from_ymd_opt(2027, 1, 2);
        let pesan = peringatan(&cur, Some(&prev), None);
        assert_eq!(pesan.len(), 2);
        assert!(pesan.iter().all(|p| p.ends_with("2027-01-01.")));
    }
}
