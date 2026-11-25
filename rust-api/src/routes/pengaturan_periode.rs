use axum::{
    Json,
    extract::{Path, Query, State},
};
use chrono::{Months, NaiveDate};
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

#[derive(Clone, Copy, Deserialize)]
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
    use chrono::Datelike;
    auth.peran(&[Role::Admin])?;
    let bulan = NaiveDate::from_ymd_opt(periode / 100, (periode % 100) as u32, 1)
        .filter(|d| (2000..=2100).contains(&d.year()))
        .ok_or_else(|| AppError::validation("Periode tidak valid"))?;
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

fn simpan(c: &Connection, periode: i32, prev: i32, next: i32, form: &Ubah) -> AppResult<Hasil> {
    // Serialize schedule edits, including absent rows and writers in BackOffice.
    c.execute(
        "LOCK TABLE POS_PERIODE IN SHARE ROW EXCLUSIVE MODE NOWAIT",
        &[],
    )
    .map_err(|e| match e.oci_code() {
        Some(54) => AppError::Conflict("Jadwal sedang diubah. Muat ulang dan coba lagi.".into()),
        _ => e.into(),
    })?;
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
    *tanggal = form.tanggal;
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
