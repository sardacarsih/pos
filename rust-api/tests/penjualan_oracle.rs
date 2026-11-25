//! Requires an empty, disposable Oracle schema (POS_TEST_ORACLE_PENJUALAN=user/password@connect).
use oracle::Connection;
use pos_api::{
    db::{faktur::Kasir, faktur::Opsi, penjualan},
    error::AppError,
};
use serde_json::json;

#[test]
fn koreksi_faktur_lama_pratinjau_dan_batal_beraudit() {
    let Ok(url) = std::env::var("POS_TEST_ORACLE_PENJUALAN") else {
        eprintln!("dilewati: POS_TEST_ORACLE_PENJUALAN tidak diset");
        return;
    };
    let (credentials, endpoint) = url.split_once('@').expect("format user/password@connect");
    let (user, password) = credentials.split_once('/').expect("format user/password");
    let _ = tracing_subscriber::fmt().with_test_writer().try_init();
    let c = Connection::connect(user, password, endpoint).expect("koneksi Oracle penjualan");
    assert_eq!(
        c.query_row_as::<i64>("SELECT COUNT(*) FROM USER_TABLES", &[])
            .unwrap(),
        0,
        "Uji penjualan membutuhkan skema Oracle kosong dan sekali pakai"
    );
    c.execute("ALTER SESSION SET DEFERRED_SEGMENT_CREATION=FALSE", &[])
        .unwrap();
    penjualan::migrate(&c).unwrap();
    assert_eq!(penjualan::migrate(&c).unwrap(), 0);

    for sql in [
        "CREATE TABLE POS_PENJUALAN (ID_PENJUALAN NUMBER PRIMARY KEY, NO_TRANSAKSI VARCHAR2(60) UNIQUE,
          TANGGAL DATE, JAM VARCHAR2(10), KASIR VARCHAR2(50), NAMA_KASIR VARCHAR2(100),
          ID_PELANGGAN NUMBER, NIK VARCHAR2(40), NAMA_PELANGGAN VARCHAR2(100), UNIT_KERJA VARCHAR2(20),
          STATUS VARCHAR2(10), BRUTO NUMBER, POTONGAN NUMBER, TOTAL NUMBER, JENIS_BAYAR VARCHAR2(20),
          KET_BAYAR VARCHAR2(20), TENOR NUMBER, ANGSURAN NUMBER, PENDING CHAR(1), ISLUNAS CHAR(1) DEFAULT 'T')",
        "CREATE TABLE POS_PENJUALAN_DETAIL (ID_PENJUALAN NUMBER REFERENCES POS_PENJUALAN(ID_PENJUALAN),
          NO_TRANSAKSI VARCHAR2(60), BARIS NUMBER, PRODUCT_ID NUMBER, KODE_BARANG VARCHAR2(50), BARCODE VARCHAR2(50),
          NAMA_BARANG VARCHAR2(100), SATUAN VARCHAR2(20), HPP NUMBER, HARGA_BARANG NUMBER, JUMLAH_BARANG NUMBER,
          ISI NUMBER, BRUTO NUMBER, POTONGAN NUMBER, TOTAL_HARGA NUMBER)",
        "CREATE TABLE POS_KREDIT_ANGSURAN (NO_TRANSAKSI VARCHAR2(60), ANGSURANKE NUMBER, PERIODE NUMBER,
          TANGGALJATUHTEMPO DATE, SALDOAWAL NUMBER, ANGSURAN NUMBER, SALDOAKHIR NUMBER, ISTAGIH CHAR(1) DEFAULT 'T')",
        "CREATE TABLE FIN_ANGGOTA (ID_PELANGGAN NUMBER, NIK VARCHAR2(40), NAMA_PELANGGAN VARCHAR2(100),
          UNIT_KERJA VARCHAR2(20), AKTIF CHAR(1), STATUS VARCHAR2(10), LIMIT_HUTANG NUMBER)",
        "CREATE TABLE FIN_UNITKERJA (KODE VARCHAR2(20), NAMA VARCHAR2(100))",
        "CREATE TABLE FIN_SETTINGS (CONFIG VARCHAR2(60), JUMLAH NUMBER)",
        "CREATE TABLE POS_PRODUCT (PRODUCTID NUMBER PRIMARY KEY, KODE_ITEM VARCHAR2(50))",
        "CREATE TABLE POS_POTONGANBERDASARKANQTY (KODE_ITEM VARCHAR2(50), MINQTY NUMBER, POTONGAN NUMBER)",
        "CREATE TABLE POS_STOCKOPNAME (KODE_BARANG VARCHAR2(50), TANGGAL DATE, SELISIH NUMBER)",
        "CREATE TABLE POS_STOCK (KODE_BARANG VARCHAR2(50), TANGGAL DATE, QUANTITY NUMBER)",
        "CREATE TABLE POS_PEMBELIAN (PURCHASE_ID NUMBER, TANGGAL DATE)",
        "CREATE TABLE POS_PEMBELIANDETAIL (PURCHASE_ID NUMBER, KODE_BARANG VARCHAR2(50), QUANTITY NUMBER)",
        "CREATE TABLE POS_BARANGRUSAK (KODE_BARANG VARCHAR2(50), TANGGAL DATE, JUMLAHFISIK NUMBER)",
        "CREATE TABLE POS_PERIODE (PERIODE NUMBER PRIMARY KEY, BDARI VARCHAR2(12), BSAMPAI VARCHAR2(12),
          R1DARI VARCHAR2(12), R1SAMPAI VARCHAR2(12), R2DARI VARCHAR2(12), R2SAMPAI VARCHAR2(12),
          REMISE1 CHAR(1), REMISE2 CHAR(1))",
        "CREATE TABLE MOB_KAS_AKUN (ID NUMBER)",
        "CREATE TABLE MOB_KAS_MUTASI (SUMBER VARCHAR2(20), REF VARCHAR2(100))",
        "INSERT INTO FIN_UNITKERJA VALUES ('UJI','Unit uji')",
        "INSERT INTO FIN_ANGGOTA VALUES (1,'UMUM','Pelanggan umum','UJI','Y','A',0)",
        "INSERT INTO POS_PRODUCT VALUES (1,'P1')",
        "INSERT INTO FIN_SETTINGS VALUES ('KONTROL_SALDO_QTY',1)",
        "INSERT INTO POS_STOCK VALUES ('P1',TRUNC(SYSDATE,'YYYY'),5)",
        "INSERT INTO POS_PERIODE (PERIODE, BDARI, BSAMPAI, REMISE1, REMISE2) VALUES
          (TO_NUMBER(TO_CHAR(SYSDATE,'YYYYMM')),
           TO_CHAR(TRUNC(SYSDATE,'MM'),'DD-MON-YYYY','NLS_DATE_LANGUAGE=ENGLISH'),
           TO_CHAR(LAST_DAY(SYSDATE),'DD-MON-YYYY','NLS_DATE_LANGUAGE=ENGLISH'),'N','N')",
        "INSERT INTO POS_PENJUALAN (ID_PENJUALAN,NO_TRANSAKSI,TANGGAL,JAM,KASIR,NAMA_KASIR,
          ID_PELANGGAN,NIK,NAMA_PELANGGAN,UNIT_KERJA,STATUS,BRUTO,POTONGAN,TOTAL,JENIS_BAYAR,KET_BAYAR,TENOR,ANGSURAN)
          VALUES (1,'LEGACY-1',TRUNC(SYSDATE),'10:00:00','desktop','Kasir Desktop',1,'UMUM',
          'Pelanggan umum','UJI','A',1000,0,1000,'TUNAI','KAS',1,1000)",
        "INSERT INTO POS_PENJUALAN_DETAIL VALUES (1,'LEGACY-1',1,1,'P1','1','Barang Lama','PCS',500,1000,1,1,1000,0,1000)",
    ] {
        c.execute(sql, &[]).unwrap_or_else(|e| panic!("{sql}: {e}"));
    }
    pos_api::db::pelanggan_pos::migrate(&c, "UMUM").unwrap();

    let (hari, _) = pos_api::db::faktur::sekarang(&c).unwrap();
    let stok = || {
        use chrono::Datelike;
        let awal = chrono::NaiveDate::from_ymd_opt(hari.year(), 1, 1).unwrap();
        pos_api::db::katalog::stok_map(&c, &["P1".into()], awal, hari).unwrap()["P1"]
    };
    assert_eq!(stok(), 4.into());
    let no = "LEGACY-1";
    let admin = Kasir {
        id: 1,
        username: "admin".into(),
        nama: "Admin Uji".into(),
        kategori: vec![],
    };
    let opsi = Opsi {
        default_nik: "UMUM",
        default_max_tenor: 12,
        demo: false,
    };
    c.execute(
        "INSERT INTO MOB_KAS_MUTASI VALUES ('PENJUALAN','JUAL-'||TO_CHAR(SYSDATE,'YYYYMMDD'))",
        &[],
    )
    .unwrap();
    c.commit().unwrap();
    assert!(penjualan::detail(&c, no).unwrap()["alasan_terkunci"].is_string());
    c.execute("DELETE FROM MOB_KAS_MUTASI", &[]).unwrap();
    c.commit().unwrap();
    let awal = penjualan::detail(&c, no).unwrap();
    let edit: penjualan::Edit = serde_json::from_value(json!({
        "versi": awal["versi"], "alasan": "Koreksi jumlah uji",
        "faktur": { "no_transaksi": no, "nik": "UMUM", "tenor": 1, "uang_bayar": 3000,
                    "baris": [{"product_id": 1, "satuan": "PCS", "qty": 2}] }
    }))
    .unwrap();
    let tiru = |key, total, preview| {
        penjualan::mutasi(
            &c,
            &admin,
            no,
            key,
            &edit.perubahan,
            Some((&edit.faktur, &opsi)),
            total,
            preview,
        )
    };
    let penulis_lama = Connection::connect(user, password, endpoint).unwrap();
    penulis_lama
        .execute(
            "UPDATE POS_PENJUALAN SET TOTAL=TOTAL WHERE NO_TRANSAKSI='LEGACY-1'",
            &[],
        )
        .unwrap();
    assert!(matches!(
        tiru("edit-1", None, true),
        Err(AppError::Conflict(_))
    ));
    penulis_lama.rollback().unwrap();
    assert_eq!(tiru("edit-1", None, true).unwrap()["faktur"]["total"], 2000);
    assert_eq!(penjualan::detail(&c, no).unwrap()["versi"], awal["versi"]);
    assert!(matches!(
        tiru("edit-1", Some(1999), false),
        Err(AppError::Conflict(_))
    ));
    assert_eq!(penjualan::detail(&c, no).unwrap()["versi"], awal["versi"]);
    assert_eq!(
        tiru("edit-1", Some(2000), false).unwrap()["status"],
        "AKTIF"
    );
    assert_eq!(
        tiru("edit-1", Some(2000), false).unwrap()["status"],
        "AKTIF"
    );
    assert!(matches!(
        tiru("edit-2", Some(2000), false),
        Err(AppError::Conflict(_))
    ));

    assert_eq!(stok(), 3.into());
    let hasil = penjualan::detail(&c, no).unwrap();
    assert_eq!(hasil["faktur"]["total"], 2000);
    assert_eq!(hasil["faktur"]["kasir"], "desktop");
    assert_eq!(hasil["faktur"]["jam"], "10:00:00");
    let batal =
        serde_json::from_value(json!({"versi": hasil["versi"], "alasan": "Pembatalan uji"}))
            .unwrap();
    c.execute("UPDATE POS_PERIODE SET REMISE1='Y',REMISE2='Y'", &[])
        .unwrap();
    c.commit().unwrap();
    assert!(matches!(
        penjualan::mutasi(&c, &admin, no, "batal-1", &batal, None, None, false),
        Err(AppError::Rule {
            kode: "PERIODE_TUTUP",
            ..
        })
    ));
    c.execute("UPDATE POS_PERIODE SET REMISE1='N',REMISE2='N'", &[])
        .unwrap();
    c.commit().unwrap();
    for _ in 0..2 {
        assert_eq!(
            penjualan::mutasi(&c, &admin, no, "batal-1", &batal, None, None, false).unwrap()["status"],
            "BATAL"
        );
    }
    assert_eq!(stok(), 5.into());
    let arsip = penjualan::detail(&c, no).unwrap();
    assert_eq!(arsip["status"], "BATAL");
    assert_eq!(arsip["faktur"]["total"], 2000);
    assert_eq!(arsip["faktur"]["baris"][0]["qty"], 2);
    assert_eq!(
        c.query_row_as::<i64>("SELECT COUNT(*) FROM POS_PENJUALAN", &[])
            .unwrap(),
        0
    );
    assert_eq!(
        c.query_row_as::<i64>("SELECT COUNT(*) FROM MOB_JUAL_AUDIT", &[])
            .unwrap(),
        2
    );
    let filter =
        serde_json::from_value(json!({ "q": "legacy", "status": "BATAL", "metode": "TUNAI" }))
            .unwrap();
    assert_eq!(
        penjualan::daftar(&c, filter).unwrap()["items"][0]["no_transaksi"],
        no
    );

    // Konversi tunai ke piutang nonanggota membangun jadwal dan melindungi pembayaran berikutnya.
    for sql in [
        "INSERT INTO MOB_PELANGGAN_POS (ID,JENIS,NAMA,UNIT_KERJA,LIMIT_KREDIT) VALUES
         (20,'NON_ANGGOTA','Nonanggota uji','UJI',1000)",
        "INSERT INTO POS_PENJUALAN (ID_PENJUALAN,NO_TRANSAKSI,TANGGAL,JAM,KASIR,NAMA_KASIR,
         ID_PELANGGAN,NIK,NAMA_PELANGGAN,UNIT_KERJA,STATUS,BRUTO,POTONGAN,TOTAL,JENIS_BAYAR,KET_BAYAR,TENOR,ANGSURAN)
         VALUES (2,'LEGACY-2',TRUNC(SYSDATE),'11:00:00','desktop','Kasir Desktop',1,'UMUM',
                 'Pelanggan umum','UJI','A',1000,0,1000,'TUNAI','KAS',1,1000)",
        "INSERT INTO POS_PENJUALAN_DETAIL VALUES (2,'LEGACY-2',1,1,'P1','1','Barang Lama','PCS',500,1000,1,1,1000,0,1000)",
    ] {
        c.execute(sql, &[]).unwrap();
    }
    c.commit().unwrap();
    let no = "LEGACY-2";
    let awal = penjualan::detail(&c, no).unwrap();
    let edit: penjualan::Edit = serde_json::from_value(json!({
        "versi": awal["versi"], "alasan": "Ubah pembayaran menjadi kredit",
        "faktur": { "no_transaksi": no, "nik": "", "pelanggan_pos_id": 20, "metode_bayar": "KREDIT",
                    "tenor": 2, "baris": [{"product_id": 1, "satuan": "PCS", "qty": 1}] }
    }))
    .unwrap();
    penjualan::mutasi(
        &c,
        &admin,
        no,
        "edit-kredit",
        &edit.perubahan,
        Some((&edit.faktur, &opsi)),
        Some(1000),
        false,
    )
    .unwrap();
    let kredit = penjualan::detail(&c, no).unwrap();
    assert_eq!(kredit["pelanggan_pos_id"], 20);
    assert_eq!(kredit["faktur"]["jadwal"].as_array().unwrap().len(), 2);
    pos_api::db::pelanggan_pos::bayar(&c, admin.id, "bayar-kredit", no, 500).unwrap();
    let dibayar = penjualan::detail(&c, no).unwrap();
    assert!(dibayar["alasan_terkunci"].is_string());
    let batal = serde_json::from_value(json!({
        "versi": dibayar["versi"], "alasan": "Pembatalan setelah pembayaran"
    }))
    .unwrap();
    assert!(matches!(
        penjualan::mutasi(&c, &admin, no, "batal-kredit", &batal, None, None, false),
        Err(AppError::Conflict(_))
    ));
}
