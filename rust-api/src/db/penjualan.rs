use std::io::Write;

use chrono::NaiveDate;
use oracle::{Connection, sql_type::Clob};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{
    Binds, dec,
    faktur::{self, Historis, Kasir, Koreksi, Opsi, SimpanReq},
    opt, tm,
};
use crate::error::{AppError, AppResult};

pub fn migrate(c: &Connection) -> AppResult<usize> {
    let ddl = include_str!("penjualan.sql").replace("\r\n", "\n");
    let mut diterapkan = 0;
    for sql in ddl.split("\n/\n").map(str::trim).filter(|s| !s.is_empty()) {
        match c.execute(sql, &[]) {
            Ok(_) => diterapkan += 1,
            Err(e) if e.oci_code() == Some(955) => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(diterapkan)
}

#[derive(Deserialize)]
pub struct Filter {
    q: Option<String>,
    dari: Option<NaiveDate>,
    sampai: Option<NaiveDate>,
    status: Option<String>,
    metode: Option<String>,
    page: Option<u32>,
}

pub fn daftar(c: &Connection, f: Filter) -> AppResult<Value> {
    if f.dari
        .zip(f.sampai)
        .is_some_and(|(dari, sampai)| dari > sampai)
    {
        return Err(AppError::validation("Rentang tanggal terbalik"));
    }
    let page = f.page.unwrap_or(1).max(1);
    let mut binds = Binds::default();
    let mut sql = format!(
        "SELECT NO_TRANSAKSI,TO_CHAR(TANGGAL,'YYYY-MM-DD'),PELANGGAN,JENIS_BAYAR,{},STATUS FROM (
            SELECT NO_TRANSAKSI,TANGGAL,NAMA_PELANGGAN PELANGGAN,JENIS_BAYAR,TOTAL,'AKTIF' STATUS FROM POS_PENJUALAN
            UNION ALL
            SELECT NO_TRANSAKSI,TANGGAL,PELANGGAN,JENIS_BAYAR,TOTAL,'BATAL' FROM MOB_JUAL_AUDIT WHERE AKSI='BATAL'
         ) WHERE NO_TRANSAKSI IS NOT NULL", tm("TOTAL")
    );
    if let Some(q) = f.q.as_deref().map(str::trim).filter(|q| !q.is_empty()) {
        binds.add("q", q);
        sql.push_str(" AND (INSTR(UPPER(NO_TRANSAKSI), UPPER(:q)) > 0 OR INSTR(UPPER(PELANGGAN), UPPER(:q)) > 0)");
    }
    if let Some(dari) = f.dari {
        binds.add("dari", dari);
        sql.push_str(" AND TANGGAL >= TO_DATE(:dari,'YYYY-MM-DD')");
    }
    if let Some(sampai) = f.sampai {
        binds.add("sampai", sampai);
        sql.push_str(" AND TANGGAL < TO_DATE(:sampai,'YYYY-MM-DD') + 1");
    }
    if let Some(status) = f.status {
        binds.add("status", status);
        sql.push_str(" AND STATUS = :status");
    }
    if let Some(metode) = f.metode {
        binds.add("metode", metode);
        sql.push_str(" AND JENIS_BAYAR = :metode");
    }
    binds.add("offset", u64::from(page - 1) * 25);
    sql.push_str(" ORDER BY TANGGAL DESC, NO_TRANSAKSI DESC OFFSET TO_NUMBER(:offset) ROWS FETCH NEXT 26 ROWS ONLY");
    let mut items = Vec::new();
    for row in binds.with(|p| c.query_named(&sql, p))? {
        let r = row?;
        items.push(json!({
            "no_transaksi": r.get::<_, String>(0)?, "tanggal": r.get::<_, Option<String>>(1)?,
            "nama_pelanggan": r.get::<_, Option<String>>(2)?, "jenis_bayar": r.get::<_, Option<String>>(3)?,
            "total": r.get::<_, Option<String>>(4)?.map(|s| dec(&s)).transpose()?.map(super::tampil),
            "status": r.get::<_, String>(5)?
        }));
    }
    let ada_lagi = items.len() > 25;
    items.truncate(25);
    Ok(json!({ "items": items, "page": page, "ada_lagi": ada_lagi }))
}

fn hash(value: &impl Serialize) -> AppResult<String> {
    let bytes = serde_json::to_vec(value).map_err(json_error)?;
    Ok(faktur::hex_digest(&Sha256::digest(bytes)))
}

fn json_error(e: serde_json::Error) -> AppError {
    AppError::Internal(format!("Data audit penjualan: {e}"))
}

fn snapshot(c: &Connection, no: &str) -> AppResult<Value> {
    let mut result = serde_json::Map::new();
    for (table, order) in [
        ("POS_PENJUALAN", "ID_PENJUALAN"),
        ("POS_PENJUALAN_DETAIL", "BARIS, PRODUCT_ID"),
        ("POS_KREDIT_ANGSURAN", "ANGSURANKE"),
        ("MOB_PIUTANG_POS", "NO_TRANSAKSI"),
        ("MOB_PIUTANG_JADWAL", "URUT"),
    ] {
        let sql = format!(
            "SELECT JSON_OBJECT(* RETURNING CLOB) FROM {table} WHERE NO_TRANSAKSI=:no ORDER BY {order}"
        );
        let rows = c
            .query_named(&sql, &[("no", &no)])?
            .map(|row| {
                let raw = row?.get::<_, String>(0)?;
                serde_json::from_str::<Value>(&raw).map_err(json_error)
            })
            .collect::<AppResult<Vec<_>>>()?;
        result.insert(table.into(), Value::Array(rows));
    }
    Ok(Value::Object(result))
}

fn archive(c: &Connection, no: &str) -> AppResult<Option<Value>> {
    let row = opt(c.query_row_named(
        "SELECT STRUK,ALASAN FROM MOB_JUAL_AUDIT WHERE NO_TRANSAKSI=:no AND AKSI='BATAL'",
        &[("no", &no)],
    ))?;
    row.map(|r| {
        let faktur: Value = serde_json::from_str(&r.get::<_, String>(0)?).map_err(json_error)?;
        Ok(json!({"faktur": faktur, "status": "BATAL", "alasan_batal": r.get::<_, String>(1)?}))
    })
    .transpose()
}

fn conflict(pesan: &str) -> AppError {
    AppError::Conflict(pesan.into())
}

fn kelayakan(c: &Connection, f: &faktur::FakturResp, s: &Value) -> AppResult<()> {
    let header = &s["POS_PENJUALAN"];
    if header.as_array().map(Vec::len) != Some(1)
        || s["POS_PENJUALAN_DETAIL"]
            .as_array()
            .is_none_or(Vec::is_empty)
    {
        return Err(conflict(
            "Header atau detail faktur tidak dapat diverifikasi",
        ));
    }
    let tanggal: NaiveDate = f
        .tanggal
        .parse()
        .map_err(|_| conflict("Tanggal faktur tidak valid"))?;
    faktur::cek_periode_untuk_status(c, tanggal, &f.status)?;
    if !matches!(f.jenis_bayar.as_str(), "TUNAI" | "KREDIT") {
        return Err(conflict("Metode pembayaran lama tidak dapat diverifikasi"));
    }
    let angsuran = s["POS_KREDIT_ANGSURAN"].as_array().unwrap();
    let piutang = s["MOB_PIUTANG_POS"].as_array().unwrap();
    if f.jenis_bayar == "KREDIT" {
        if header[0]["ISLUNAS"].as_str() != Some("T")
            || angsuran.iter().any(|a| a["ISTAGIH"].as_str() != Some("T"))
            || piutang.iter().any(|p| p["DIBAYAR"].as_i64() != Some(0))
        {
            return Err(conflict(
                "Tagihan sudah diproses atau status pembayaran tidak dapat diverifikasi",
            ));
        }
        if (f.ket_bayar == "PIUTANG"
            && (piutang.len() != 1
                || s["MOB_PIUTANG_JADWAL"].as_array().map(Vec::len) != Some(f.tenor as usize)))
            || (f.ket_bayar != "PIUTANG" && f.tenor > 1 && angsuran.len() != f.tenor as usize)
        {
            return Err(conflict("Jadwal tagihan faktur tidak lengkap"));
        }
    }
    for tanggal in f.jadwal.iter().map(|j| j.jatuh_tempo.as_str()) {
        let due = tanggal
            .get(..10)
            .and_then(|t| t.parse().ok())
            .ok_or_else(|| conflict("Tanggal tagihan tidak dapat diverifikasi"))?;
        cek_periode_tagihan(c, due)?;
    }
    if f.jenis_bayar == "TUNAI" {
        cek_kas(c, tanggal)?;
    }
    Ok(())
}

fn cek_kas(c: &Connection, tanggal: NaiveDate) -> AppResult<()> {
    let kas: i64 = c.query_row_as_named(
        "SELECT COUNT(*) FROM MOB_KAS_MUTASI WHERE SUMBER='PENJUALAN'
         AND REF='JUAL-' || TO_CHAR(:tanggal,'YYYYMMDD')",
        &[("tanggal", &tanggal)],
    )?;
    if kas > 0 {
        return Err(conflict(
            "Penjualan tunai tanggal ini sudah dicatat dalam buku kas",
        ));
    }
    Ok(())
}

pub(super) fn cek_periode_tagihan(c: &Connection, due: NaiveDate) -> AppResult<()> {
    // Jadwal yang akan datang dapat mendahului konfigurasi periode berikutnya.
    if faktur::periode_untuk_tanggal(c, due)?.is_some() || due <= faktur::sekarang(c)?.0 {
        faktur::cek_periode(c, due)?;
    }
    Ok(())
}

pub fn detail(c: &Connection, no: &str) -> AppResult<Value> {
    for _ in 0..2 {
        let awal = snapshot(c, no)?;
        let Some(f) = faktur::muat(c, no)? else {
            return archive(c, no)?
                .ok_or_else(|| AppError::NotFound("Faktur tidak ditemukan".into()));
        };
        // Pastikan struk dibaca di antara dua snapshot yang sama sebelum versi ditawarkan.
        let s = snapshot(c, no)?;
        if awal != s {
            continue;
        }
        let alasan = match kelayakan(c, &f, &s) {
            Ok(()) => None,
            Err(AppError::Conflict(pesan) | AppError::Rule { pesan, .. }) => Some(pesan),
            Err(e) => return Err(e),
        };
        let pelanggan_pos_id =
            if s["POS_PENJUALAN"][0]["JENIS_PELANGGAN"].as_str() == Some("NON_ANGGOTA") {
                s["POS_PENJUALAN"][0]["PELANGGAN_POS_ID"].as_i64()
            } else {
                None
            };
        return Ok(json!({
            "faktur": f, "status": "AKTIF", "versi": hash(&s)?, "alasan_terkunci": alasan,
            "pelanggan_pos_id": pelanggan_pos_id
        }));
    }
    Err(conflict("Faktur sedang berubah. Muat ulang detail."))
}

#[derive(Deserialize, Serialize)]
pub struct Perubahan {
    versi: String,
    alasan: String,
}

#[derive(Deserialize)]
pub struct Edit {
    #[serde(flatten)]
    pub perubahan: Perubahan,
    pub faktur: SimpanReq,
    pub total_dikonfirmasi: Option<i64>,
}

fn bersihkan(c: &Connection, no: &str) -> AppResult<()> {
    for table in [
        "MOB_PIUTANG_JADWAL",
        "MOB_PIUTANG_POS",
        "POS_KREDIT_ANGSURAN",
        "POS_PENJUALAN_DETAIL",
    ] {
        c.execute_named(
            &format!("DELETE FROM {table} WHERE NO_TRANSAKSI=:no"),
            &[("no", &no)],
        )?;
    }
    Ok(())
}

pub fn mutasi(
    c: &Connection,
    admin: &Kasir,
    no: &str,
    key: &str,
    data: &Perubahan,
    edit: Option<(&SimpanReq, &Opsi)>,
    total_dikonfirmasi: Option<i64>,
    preview: bool,
) -> AppResult<Value> {
    let alasan = data.alasan.trim();
    if alasan.is_empty() || alasan.chars().count() > 250 {
        return Err(AppError::validation(
            "Alasan wajib diisi, maksimal 250 karakter",
        ));
    }
    if edit.is_some_and(|(req, _)| req.no_transaksi != no) {
        return Err(AppError::validation("Nomor faktur tidak cocok"));
    }
    if let Some((req, _)) = edit {
        if req.baris.is_empty() || req.baris.len() > 200 {
            return Err(AppError::validation(
                "Jumlah baris faktur harus antara 1 dan 200",
            ));
        }
        if req
            .baris
            .iter()
            .any(|b| b.satuan.as_deref().is_none_or(|s| s.trim().is_empty()))
        {
            return Err(AppError::validation(
                "Satuan wajib diisi untuk setiap baris koreksi",
            ));
        }
    }
    let aksi = if edit.is_some() { "EDIT" } else { "BATAL" };
    let payload = hash(&(
        aksi,
        no,
        &data.versi,
        alasan,
        edit.map(|(req, _)| req),
        total_dikonfirmasi,
    ))?;
    let hasil = (|| {
        // Saluran lama menulis langsung ke Oracle. Ambil lock tanpa menunggu agar konflik
        // dengan posting, penutupan periode, atau penagihan tidak membuat antrean silang.
        for table in [
            "MOB_JUAL_AUDIT",
            "POS_PERIODE",
            "FIN_ANGGOTA",
            "POS_PRODUCT",
            "POS_PENJUALAN",
            "POS_PENJUALAN_DETAIL",
            "POS_KREDIT_ANGSURAN",
            "MOB_PELANGGAN_POS",
            "MOB_PIUTANG_POS",
            "MOB_PIUTANG_JADWAL",
            "MOB_PIUTANG_BAYAR",
            "MOB_KAS_AKUN",
            "MOB_KAS_MUTASI",
            "POS_STOCKOPNAME",
        ] {
            match c.execute(
                &format!("LOCK TABLE {table} IN SHARE ROW EXCLUSIVE MODE NOWAIT"),
                &[],
            ) {
                Ok(_) => {}
                Err(e) if e.oci_code() == Some(54) => {
                    return Err(conflict("Data penjualan sedang diproses. Coba lagi."));
                }
                Err(e) => return Err(e.into()),
            }
        }
        if let Some(lama) = opt(c.query_row_as_named::<String>(
            "SELECT PAYLOAD_HASH FROM MOB_JUAL_AUDIT WHERE USER_ID=:u AND KUNCI=:k",
            &[("u", &admin.id), ("k", &key)],
        ))? {
            if lama != payload {
                return Err(conflict(
                    "Kunci idempotensi sudah dipakai dengan data berbeda",
                ));
            }
            c.rollback()?;
            return Ok(
                json!({"no_transaksi": no, "status": if aksi == "EDIT" { "AKTIF" } else { "BATAL" }}),
            );
        }
        let f = faktur::muat(c, no)?
            .ok_or_else(|| conflict("Faktur aktif tidak ditemukan. Muat ulang daftar."))?;
        let awal = snapshot(c, no)?;
        if hash(&awal)? != data.versi {
            return Err(conflict(
                "Faktur sudah berubah. Muat ulang sebelum mencoba lagi.",
            ));
        }
        kelayakan(c, &f, &awal)?;
        let tanggal: NaiveDate = f
            .tanggal
            .parse()
            .map_err(|_| conflict("Tanggal faktur tidak valid"))?;
        let mut baris = Vec::new();
        let sql = format!(
            "SELECT PRODUCT_ID,KODE_BARANG,BARCODE,NAMA_BARANG,SATUAN,{},{},{} FROM POS_PENJUALAN_DETAIL WHERE NO_TRANSAKSI=:no ORDER BY BARIS",
            tm("NVL(ISI,1)"),
            tm("HARGA_BARANG"),
            tm("HPP")
        );
        for r in c.query_named(&sql, &[("no", &no)])? {
            let r = r?;
            baris.push(Historis {
                id: r.get(0)?,
                kode: r.get(1)?,
                barcode: r.get::<_, Option<String>>(2)?.unwrap_or_default(),
                nama: r.get(3)?,
                satuan: r.get(4)?,
                isi: dec(&r.get::<_, String>(5)?)?,
                harga: dec(&r.get::<_, String>(6)?)?,
                hpp: dec(&r.get::<_, String>(7)?)?,
            });
        }
        let mut kode = baris.iter().map(|b| b.kode.clone()).collect::<Vec<_>>();
        if let Some((req, _)) = edit {
            for b in &req.baris {
                if let Some(k) = opt(c.query_row_as_named::<String>(
                    "SELECT KODE_ITEM FROM POS_PRODUCT WHERE PRODUCTID=:id",
                    &[("id", &b.product_id)],
                ))? {
                    kode.push(k);
                }
            }
        }
        kode.sort_unstable();
        kode.dedup();
        for k in kode {
            super::pembelian::cek_opname(c, &k, tanggal)?;
        }
        let struk = serde_json::to_string(&f).map_err(json_error)?;
        c.execute_named(
            "INSERT INTO MOB_JUAL_IZIN (NO_TRANSAKSI) VALUES (:no)",
            &[("no", &no)],
        )?;
        let id = awal["POS_PENJUALAN"][0]["ID_PENJUALAN"]
            .as_i64()
            .ok_or_else(|| conflict("ID faktur tidak dapat diverifikasi"))?;
        let sesudah = if let Some((req, opsi)) = edit {
            // Cek stok dan piutang terhadap saldo tanpa komponen faktur lama.
            bersihkan(c, no)?;
            let faktur = faktur::simpan_inner(
                c,
                admin,
                req,
                opsi,
                key,
                Some(Koreksi {
                    id,
                    tanggal,
                    baris: &baris,
                }),
            )?;
            if faktur.jenis_bayar == "TUNAI" {
                cek_kas(c, tanggal)?;
            }
            if preview {
                c.rollback()?;
                return Ok(json!({"faktur": faktur}));
            }
            if total_dikonfirmasi != Some(faktur.total) {
                return Err(conflict(
                    "Total faktur berubah. Tinjau kembali sebelum menyimpan.",
                ));
            }
            let baru = snapshot(c, no)?;
            Some(serde_json::to_string(&baru).map_err(json_error)?)
        } else {
            None
        };
        let sebelum = serde_json::to_string(&awal).map_err(json_error)?;
        let struk = buat_clob(c, &struk)?;
        let sebelum = buat_clob(c, &sebelum)?;
        let sesudah = sesudah.as_deref().map(|s| buat_clob(c, s)).transpose()?;
        c.execute_named(
            "INSERT INTO MOB_JUAL_AUDIT (NO_TRANSAKSI,AKSI,USER_ID,USER_NAMA,KUNCI,PAYLOAD_HASH,ALASAN,TANGGAL,
             PELANGGAN,JENIS_BAYAR,TOTAL,STRUK,SEBELUM,SESUDAH)
             VALUES (:no,:aksi,:u,:nama,:k,:hash,:alasan,:tanggal,:pelanggan,:jenis,:total,:struk,:sebelum,:sesudah)",
            &[("no", &no), ("aksi", &aksi), ("u", &admin.id), ("nama", &admin.nama),
              ("k", &key), ("hash", &payload), ("alasan", &alasan), ("tanggal", &tanggal),
              ("pelanggan", &f.nama_pelanggan), ("jenis", &f.jenis_bayar), ("total", &f.total),
              ("struk", &struk), ("sebelum", &sebelum), ("sesudah", &sesudah)],
        )?;
        if edit.is_none() {
            bersihkan(c, no)?;
            let stmt = c.execute_named(
                "DELETE FROM POS_PENJUALAN WHERE ID_PENJUALAN=:id",
                &[("id", &id)],
            )?;
            if stmt.row_count()? != 1 {
                return Err(conflict("Header faktur sudah berubah"));
            }
        }
        c.commit()?;
        Ok(json!({"no_transaksi": no, "status": if aksi == "EDIT" { "AKTIF" } else { "BATAL" }}))
    })();
    if hasil.is_err() {
        let _ = c.rollback();
    }
    hasil
}

fn buat_clob(c: &Connection, teks: &str) -> AppResult<Clob> {
    let mut lob = Clob::new(c)?;
    lob.write_all(teks.as_bytes())
        .map_err(|e| AppError::Internal(format!("Gagal menyimpan audit: {e}")))?;
    Ok(lob)
}
