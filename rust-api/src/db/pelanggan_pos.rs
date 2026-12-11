use oracle::Connection;
use serde::{Deserialize, Serialize};

use super::{katalog::Pelanggan, opt, rupiah};
use crate::{
    domain::angsuran,
    error::{AppError, AppResult},
};

pub fn migrate(conn: &Connection, nik_umum: &str) -> AppResult<i64> {
    let ddl = include_str!("pelanggan_pos.sql").replace("\r\n", "\n");
    for sql in ddl.split("\n/\n").map(str::trim).filter(|s| !s.is_empty()) {
        match conn.execute(sql, &[]) {
            Ok(_) => (),
            Err(e) if matches!(e.oci_code(), Some(955 | 1430)) => (),
            Err(e) => return Err(e.into()),
        }
    }
    let trigger_errors: i64 = conn.query_row_as(
        "SELECT COUNT(*) FROM USER_ERRORS WHERE NAME = 'MOB_JAGA_FAKTUR_NONANGGOTA' AND TYPE = 'TRIGGER'",
        &[],
    )?;
    if trigger_errors > 0 {
        conn.execute("ALTER TRIGGER MOB_JAGA_FAKTUR_NONANGGOTA DISABLE", &[])?;
        return Err(AppError::Internal(
            "Trigger faktur nonanggota tidak valid; periksa USER_ERRORS".into(),
        ));
    }
    if super::katalog::pelanggan_by_nik(conn, nik_umum)?.is_none() {
        return Err(AppError::validation(
            "NIK pelanggan umum harus merujuk ke pelanggan aktif",
        ));
    }
    conn.execute_named(
        "UPDATE MOB_PELANGGAN_POS SET JENIS = 'ANGGOTA' WHERE JENIS = 'UMUM' AND NIK_ANGGOTA <> :umum",
        &[("umum", &nik_umum)],
    )?;
    conn.execute_named(
        "MERGE INTO MOB_PELANGGAN_POS P USING (
           SELECT NIK, NAMA_PELANGGAN, UNIT_KERJA, CASE WHEN AKTIF = 'Y' THEN 'Y' ELSE 'N' END AKTIF,
                  CASE WHEN NIK = :umum THEN 'UMUM' ELSE 'ANGGOTA' END JENIS
           FROM FIN_ANGGOTA
           WHERE NIK IS NOT NULL AND NAMA_PELANGGAN IS NOT NULL AND UNIT_KERJA IS NOT NULL
         ) A ON (P.NIK_ANGGOTA = A.NIK)
         WHEN MATCHED THEN UPDATE SET P.NAMA = A.NAMA_PELANGGAN, P.UNIT_KERJA = A.UNIT_KERJA, P.AKTIF = A.AKTIF, P.JENIS = A.JENIS
         WHEN NOT MATCHED THEN INSERT (JENIS, NIK_ANGGOTA, NAMA, UNIT_KERJA, AKTIF)
         VALUES (A.JENIS, A.NIK, A.NAMA_PELANGGAN, A.UNIT_KERJA, A.AKTIF)",
        &[("umum", &nik_umum)],
    )?;
    conn.execute(
        "UPDATE POS_PENJUALAN F SET (PELANGGAN_POS_ID, JENIS_PELANGGAN) =
           (SELECT P.ID, P.JENIS FROM MOB_PELANGGAN_POS P WHERE P.NIK_ANGGOTA = F.NIK)
         WHERE F.PELANGGAN_POS_ID IS NULL
           AND EXISTS (SELECT 1 FROM MOB_PELANGGAN_POS P JOIN FIN_ANGGOTA A ON A.NIK = P.NIK_ANGGOTA
                       WHERE P.NIK_ANGGOTA = F.NIK AND A.ID_PELANGGAN = F.ID_PELANGGAN)",
        &[],
    )?;
    let belum_cocok = conn.query_row_as(
        "SELECT COUNT(*) FROM POS_PENJUALAN WHERE PELANGGAN_POS_ID IS NULL",
        &[],
    )?;
    conn.commit()?;
    Ok(belum_cocok)
}

pub fn snapshot_legacy(
    conn: &Connection,
    faktur: i64,
    pelanggan: &Pelanggan,
    umum: bool,
) -> AppResult<()> {
    let jenis = if umum { "UMUM" } else { "ANGGOTA" };
    match conn.execute_named(
        "MERGE INTO MOB_PELANGGAN_POS P USING (SELECT :nik NIK FROM DUAL) A ON (P.NIK_ANGGOTA = A.NIK)
         WHEN NOT MATCHED THEN INSERT (NIK_ANGGOTA, JENIS, NAMA, UNIT_KERJA)
         VALUES (A.NIK, :jenis, :nama, :unit)",
        &[("nik", &pelanggan.nik), ("jenis", &jenis), ("nama", &pelanggan.nama), ("unit", &pelanggan.unit_kerja)],
    ) {
        Ok(_) => (),
        Err(e) if e.oci_code() == Some(942) => return Ok(()),
        Err(e) if e.oci_code() == Some(1) => (),
        Err(e) => return Err(e.into()),
    }
    conn.execute_named(
        "UPDATE POS_PENJUALAN SET PELANGGAN_POS_ID =
           (SELECT ID FROM MOB_PELANGGAN_POS WHERE NIK_ANGGOTA = :nik), JENIS_PELANGGAN = :jenis
         WHERE ID_PENJUALAN = :id",
        &[("nik", &pelanggan.nik), ("jenis", &jenis), ("id", &faktur)],
    )?;
    Ok(())
}

#[derive(Serialize)]
pub struct NonAnggota {
    pub id: i64,
    pub nama: String,
    pub unit_kerja: String,
    pub aktif: bool,
    pub limit_kredit: i64,
}

#[derive(Deserialize)]
pub struct DataNonAnggota {
    pub nama: String,
    pub unit_kerja: String,
    pub aktif: bool,
    pub limit_kredit: i64,
}

pub fn daftar(conn: &Connection) -> AppResult<Vec<NonAnggota>> {
    let mut hasil = Vec::new();
    for row in conn.query(
        "SELECT ID, NAMA, UNIT_KERJA, AKTIF, LIMIT_KREDIT FROM MOB_PELANGGAN_POS
         WHERE JENIS = 'NON_ANGGOTA' ORDER BY NAMA, ID",
        &[],
    )? {
        let row = row?;
        hasil.push(NonAnggota {
            id: row.get(0)?,
            nama: row.get(1)?,
            unit_kerja: row.get(2)?,
            aktif: row.get::<_, String>(3)? == "Y",
            limit_kredit: row.get(4)?,
        });
    }
    Ok(hasil)
}

pub fn simpan(conn: &Connection, id: Option<i64>, data: &DataNonAnggota) -> AppResult<()> {
    let nama = data.nama.trim();
    let unit = data.unit_kerja.trim();
    if nama.is_empty()
        || nama.chars().count() > 100
        || unit.is_empty()
        || !(0..=9_007_199_254_740_991).contains(&data.limit_kredit)
    {
        return Err(AppError::validation(
            "Nama, unit kerja, atau limit kredit tidak valid",
        ));
    }
    if opt(conn.query_row_named(
        "SELECT KODE FROM FIN_UNITKERJA WHERE KODE = :unit",
        &[("unit", &unit)],
    ))?
    .is_none()
    {
        return Err(AppError::validation("Unit kerja tidak ditemukan"));
    }
    let aktif = if data.aktif { "Y" } else { "N" };
    let limit = data.limit_kredit;
    let hasil = match id {
        Some(id) => conn.execute_named(
            "UPDATE MOB_PELANGGAN_POS SET NAMA = :nama, UNIT_KERJA = :unit, AKTIF = :aktif, LIMIT_KREDIT = :limit
             WHERE ID = :id AND JENIS = 'NON_ANGGOTA'",
            &[("nama", &nama), ("unit", &unit), ("aktif", &aktif), ("limit", &limit), ("id", &id)],
        )?,
        None => conn.execute_named(
            "INSERT INTO MOB_PELANGGAN_POS (JENIS, NAMA, UNIT_KERJA, AKTIF, LIMIT_KREDIT)
             VALUES ('NON_ANGGOTA', :nama, :unit, :aktif, :limit)",
            &[("nama", &nama), ("unit", &unit), ("aktif", &aktif), ("limit", &limit)],
        )?,
    };
    if hasil.row_count()? == 0 {
        return Err(AppError::NotFound("Nonanggota tidak ditemukan".into()));
    }
    conn.commit()?;
    Ok(())
}

pub fn ambil_nonanggota(
    conn: &Connection,
    id: i64,
    kredit: bool,
    total: rust_decimal::Decimal,
) -> AppResult<Pelanggan> {
    let row = opt(conn.query_row_named(
        "SELECT NAMA, UNIT_KERJA, LIMIT_KREDIT FROM MOB_PELANGGAN_POS
         WHERE ID = :id AND JENIS = 'NON_ANGGOTA' AND AKTIF = 'Y' FOR UPDATE",
        &[("id", &id)],
    ))?
    .ok_or_else(|| {
        AppError::rule(
            "PELANGGAN_TIDAK_ADA",
            "Nonanggota tidak aktif atau tidak ditemukan",
        )
    })?;
    let limit: i64 = row.get(2)?;
    if kredit {
        let saldo: i64 = conn.query_row_as_named(
            "SELECT NVL(SUM(JUMLAH - DIBAYAR), 0) FROM MOB_PIUTANG_POS WHERE PELANGGAN_ID = :id",
            &[("id", &id)],
        )?;
        if limit <= 0
            || rust_decimal::Decimal::from(saldo) + total > rust_decimal::Decimal::from(limit)
        {
            return Err(AppError::rule(
                "LIMIT_NON_ANGGOTA",
                "Limit kredit nonanggota tidak mencukupi",
            ));
        }
    }
    Ok(Pelanggan {
        id,
        nik: String::new(),
        nama: row.get(0)?,
        unit_kerja: row.get(1)?,
        unit_nama: String::new(),
        status: "A".into(),
        limit: limit.into(),
    })
}

pub fn buat_piutang(
    conn: &Connection,
    id: i64,
    no: &str,
    tanggal: chrono::NaiveDate,
    jumlah: i64,
    tenor: i32,
) -> AppResult<()> {
    if jumlah <= 0 {
        return Err(AppError::validation("Nilai faktur kredit harus positif"));
    }
    conn.execute_named(
        "INSERT INTO MOB_PIUTANG_POS (NO_TRANSAKSI, PELANGGAN_ID, JUMLAH) VALUES (:no, :id, :jumlah)",
        &[("no", &no), ("id", &id), ("jumlah", &jumlah)],
    )?;
    for a in angsuran::hitung(no, tanggal, jumlah.into(), tenor).map_err(AppError::validation)? {
        let jatuh_tempo = a.jatuh_tempo.to_string();
        let nilai = rupiah(a.angsuran)?;
        conn.execute_named(
            "INSERT INTO MOB_PIUTANG_JADWAL (NO_TRANSAKSI, URUT, JATUH_TEMPO, JUMLAH)
             VALUES (:no, :urut, TO_DATE(:jt, 'YYYY-MM-DD'), :jumlah)",
            &[
                ("no", &no),
                ("urut", &a.ke),
                ("jt", &jatuh_tempo),
                ("jumlah", &nilai),
            ],
        )?;
    }
    Ok(())
}

pub fn bayar(conn: &Connection, user: i64, kunci: &str, no: &str, jumlah: i64) -> AppResult<()> {
    if jumlah <= 0 {
        return Err(AppError::validation("Pembayaran harus lebih dari nol"));
    }
    let hasil = (|| {
        let pelanggan = opt(conn.query_row_named(
            "SELECT P.ID FROM MOB_PELANGGAN_POS P JOIN MOB_PIUTANG_POS H ON H.PELANGGAN_ID = P.ID
             WHERE H.NO_TRANSAKSI = :no FOR UPDATE OF P.ID",
            &[("no", &no)],
        ))?;
        if pelanggan.is_none() {
            return Err(AppError::NotFound(
                "Piutang nonanggota tidak ditemukan".into(),
            ));
        }
        match conn.execute_named(
            "INSERT INTO MOB_PIUTANG_BAYAR (USER_ID, KUNCI, NO_TRANSAKSI, JUMLAH) VALUES (:u, :k, :no, :jumlah)",
            &[("u", &user), ("k", &kunci), ("no", &no), ("jumlah", &jumlah)],
        ) {
            Ok(_) => (),
            Err(e) if e.oci_code() == Some(1) => {
                let lama: (String, i64) = conn.query_row_as_named(
                    "SELECT NO_TRANSAKSI, JUMLAH FROM MOB_PIUTANG_BAYAR WHERE USER_ID = :u AND KUNCI = :k",
                    &[("u", &user), ("k", &kunci)],
                )?;
                if lama.0 != no || lama.1 != jumlah {
                    return Err(AppError::Conflict("Kunci pembayaran sudah digunakan".into()));
                }
                conn.rollback()?;
                return Ok(());
            }
            Err(e) => return Err(e.into()),
        }
        let perubahan = conn.execute_named(
            "UPDATE MOB_PIUTANG_POS SET DIBAYAR = DIBAYAR + :jumlah
             WHERE NO_TRANSAKSI = :no AND JUMLAH - DIBAYAR >= :jumlah",
            &[("no", &no), ("jumlah", &jumlah)],
        )?;
        if perubahan.row_count()? == 0 {
            return Err(AppError::validation("Pembayaran melebihi sisa piutang"));
        }
        conn.commit()?;
        Ok(())
    })();
    if hasil.is_err() {
        let _ = conn.rollback();
    }
    hasil
}

#[derive(Serialize)]
pub struct Tagihan {
    no_transaksi: String,
    nama: String,
    unit_kerja: String,
    jatuh_tempo: String,
    jumlah: i64,
    dibayar: i64,
    sisa: i64,
}

pub fn tagihan(conn: &Connection, bulan: &str) -> AppResult<Vec<Tagihan>> {
    let mut hasil = Vec::new();
    for row in conn.query_named(
        "WITH JADWAL AS (
           SELECT J.*, SUM(J.JUMLAH) OVER (PARTITION BY J.NO_TRANSAKSI ORDER BY J.URUT) - J.JUMLAH AS SEBELUMNYA
           FROM MOB_PIUTANG_JADWAL J
         )
         SELECT J.NO_TRANSAKSI, F.NAMA_PELANGGAN, F.UNIT_KERJA, TO_CHAR(J.JATUH_TEMPO, 'YYYY-MM-DD'),
                J.JUMLAH, LEAST(J.JUMLAH, GREATEST(0, H.DIBAYAR - J.SEBELUMNYA))
         FROM JADWAL J JOIN MOB_PIUTANG_POS H ON H.NO_TRANSAKSI = J.NO_TRANSAKSI
         JOIN POS_PENJUALAN F ON F.NO_TRANSAKSI = J.NO_TRANSAKSI
         WHERE J.JATUH_TEMPO >= TO_DATE(:bulan, 'YYYY-MM-DD')
           AND J.JATUH_TEMPO < ADD_MONTHS(TO_DATE(:bulan, 'YYYY-MM-DD'), 1)
         ORDER BY F.UNIT_KERJA, J.JATUH_TEMPO, J.NO_TRANSAKSI",
        &[("bulan", &bulan)],
    )? {
        let row = row?;
        let jumlah: i64 = row.get(4)?;
        let dibayar: i64 = row.get(5)?;
        hasil.push(Tagihan {
            no_transaksi: row.get(0)?, nama: row.get(1)?, unit_kerja: row.get(2)?,
            jatuh_tempo: row.get(3)?, jumlah, dibayar, sisa: jumlah - dibayar,
        });
    }
    Ok(hasil)
}
