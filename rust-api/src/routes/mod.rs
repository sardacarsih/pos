pub mod admin;
pub mod anggota;
pub mod auth;
pub mod kasir;
pub mod kas;
pub mod pelanggan_pos;
mod anggota_admin;
mod riwayat_anggota;
mod unit_kerja_admin;
pub(crate) mod pengaturan_periode;
pub mod pembelian;
mod penjualan;
pub mod persediaan;
pub mod pinjaman;
pub mod profil;
pub mod push;
pub mod tbs;

use std::{net::SocketAddr, sync::Arc};

use axum::{
    Json, Router,
    extract::{ConnectInfo, DefaultBodyLimit, FromRequestParts},
    http::{HeaderMap, Request, request::Parts},
    routing::{get, patch, post, put},
};
use serde::Deserialize;
use serde_json::{Value, json};
use tower_http::{services::ServeDir, trace::TraceLayer};

use crate::{
    auth::{
        Role,
        throttle::IpLimiter,
        token::{self, Claims},
    },
    config::Config,
    db::DbPool,
    error::{AppError, AppResult},
};

#[derive(Clone)]
pub struct AppState {
    pub pool: DbPool,
    pub cfg: Arc<Config>,
    pub limiter: Arc<IpLimiter>,
}

/// Token akses yang valid (tanda tangan + kedaluwarsa). Cek peran lewat `peran`.
pub struct Auth(pub Claims);

impl Auth {
    /// Peran harus salah satu dari `roles` dan password sementara sudah diganti.
    pub fn peran(&self, roles: &[Role]) -> AppResult<&Claims> {
        if !roles.contains(&self.0.role) {
            return Err(AppError::Forbidden(
                "Akun ini tidak berhak mengakses fitur tersebut".into(),
            ));
        }
        if self.0.ganti {
            return Err(AppError::rule(
                "GANTI_PASSWORD",
                "Ganti password sementara terlebih dahulu",
            ));
        }
        Ok(&self.0)
    }
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        let h = parts
            .headers
            .get("authorization")
            .and_then(|v| v.to_str().ok())
            .ok_or(AppError::Unauthorized)?;
        let t = h.strip_prefix("Bearer ").ok_or(AppError::Unauthorized)?;
        let klaim = token::verify(&state.cfg.jwt_secret, t)?;
        if klaim.role == Role::Anggota && riwayat_anggota::aktif() {
            let id = klaim.sub;
            let nik = klaim.nik.clone().ok_or(AppError::Unauthorized)?;
            let iat = klaim.iat;
            let tersedia = crate::db::run(&state.pool, move |c| {
                Ok(c.query_row_as::<i64>(
                    "SELECT COUNT(*) FROM MOB_USER U LEFT JOIN FIN_ANGGOTA A ON A.NIK = U.NIK
                     WHERE U.USER_ID = :1 AND U.NIK = :2 AND U.ROLE = 'ANGGOTA'
                       AND U.IS_ACTIVE = 1
                       AND NOT EXISTS (
                         SELECT 1 FROM MOB_ANGGOTA_RIWAYAT R
                         WHERE R.ID_PELANGGAN = A.ID_PELANGGAN AND R.JENIS = 'BERHENTI'
                           AND (
                             SYS_EXTRACT_UTC(FROM_TZ(R.WAKTU, 'Asia/Jakarta')) >=
                               TIMESTAMP '1970-01-01 00:00:00' + NUMTODSINTERVAL(:3, 'SECOND')
                             OR NOT EXISTS (
                               SELECT 1 FROM MOB_ANGGOTA_RIWAYAT G
                               WHERE G.ID_PELANGGAN = R.ID_PELANGGAN
                                 AND G.JENIS = 'GABUNG_KEMBALI' AND G.ID > R.ID
                             )
                           )
                       )",
                    &[&id, &nik, &iat],
                )? == 1)
            }).await?;
            if !tersedia {
                return Err(AppError::Unauthorized);
            }
        }
        Ok(Auth(klaim))
    }
}

/// IP klien: X-Forwarded-For hanya dipercaya bila POS_TRUST_PROXY=true (di belakang reverse proxy).
pub struct ClientIp(pub String);

impl FromRequestParts<AppState> for ClientIp {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, AppError> {
        if state.cfg.trust_proxy
            && let Some(ip) = parts
                .headers
                .get("x-forwarded-for")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.split(',').next())
        {
            return Ok(ClientIp(ip.trim().to_string()));
        }
        let ip = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|c| c.0.ip().to_string())
            .unwrap_or_else(|| "unknown".into());
        Ok(ClientIp(ip))
    }
}

#[derive(Deserialize)]
pub struct Paging {
    pub q: Option<String>,
    pub page: Option<u32>,
    pub size: Option<u32>,
}

impl Paging {
    pub fn page(&self) -> u32 {
        self.page.unwrap_or(1).max(1)
    }
    pub fn size(&self) -> u32 {
        self.size.unwrap_or(30).clamp(1, 100)
    }
}

pub fn halaman<T: serde::Serialize>(items: Vec<T>, ada_lagi: bool, page: u32) -> Json<Value> {
    Json(json!({ "items": items, "ada_lagi": ada_lagi, "page": page }))
}

/// Checkout uses a canonical UUID v4 so a caller can safely persist and replay it.
pub fn idempotency_key(headers: &HeaderMap) -> AppResult<String> {
    let raw = headers
        .get("Idempotency-Key")
        .and_then(|value| value.to_str().ok())
        .ok_or_else(|| AppError::validation("Header Idempotency-Key wajib diisi"))?;
    let key = raw.to_ascii_lowercase();
    let bytes = key.as_bytes();
    let valid = bytes.len() == 36
        && [8, 13, 18, 23].iter().all(|&i| bytes[i] == b'-')
        && bytes
            .iter()
            .enumerate()
            .all(|(i, b)| [8, 13, 18, 23].contains(&i) || b.is_ascii_hexdigit())
        && bytes[14] == b'4'
        && matches!(bytes[19], b'8' | b'9' | b'a' | b'b');
    if !valid {
        return Err(AppError::validation(
            "Idempotency-Key harus berupa UUID versi 4",
        ));
    }
    Ok(key)
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .nest_service("/downloads", ServeDir::new("downloads"))
        .route("/api/v1/admin/anggota", get(anggota_admin::daftar).post(anggota_admin::daftar_baru))
        .route("/api/v1/admin/anggota/riwayat", get(riwayat_anggota::daftar))
        .route("/api/v1/admin/anggota/{id}/mutasi", post(riwayat_anggota::ubah))
        .route("/api/v1/admin/anggota/{id}", get(anggota_admin::lihat).patch(anggota_admin::ubah))
        .route("/api/v1/admin/anggota/{id}/aktif", put(anggota_admin::ubah_aktif))
        .route("/api/v1/admin/unit-kerja", get(unit_kerja_admin::daftar).post(unit_kerja_admin::buat))
        .route("/api/v1/admin/unit-kerja/{kode}", axum::routing::patch(unit_kerja_admin::ubah).delete(unit_kerja_admin::hapus))
        .route("/health", get(|| async { Json(json!({ "status": "ok" })) }))
        .route("/api/v1/auth/login", post(auth::login))
        .route("/api/v1/auth/refresh", post(auth::refresh))
        .route("/api/v1/web/auth/login", post(auth::login_web))
        .route("/api/v1/web/auth/refresh", post(auth::refresh_web))
        .route("/api/v1/auth/logout", post(auth::logout))
        .route("/api/v1/auth/ganti-password", post(auth::ganti_password))
        .route("/api/v1/me", get(auth::me))
        .route("/api/v1/web/me", get(auth::me_web))
        .route("/api/v1/push/device", put(push::register).delete(push::remove))
        // profil sendiri (semua role)
        .route("/api/v1/profil", get(profil::lihat).put(profil::ubah))
        .route(
            "/api/v1/profil/foto",
            get(profil::foto_ambil)
                .put(profil::foto_ubah)
                .delete(profil::foto_hapus)
                // Foto maks 1 MB + sedikit ruang (default body 256 KB tidak cukup).
                .layer(DefaultBodyLimit::max(1_100_000)),
        )
        // kasir
        .route("/api/v1/periode/status", get(kasir::periode_status))
        .route("/api/v1/kasir/dashboard", get(kasir::dashboard))
        .route("/api/v1/kasir/riwayat", get(kasir::riwayat))
        .route("/api/v1/transaksi/nomor", post(kasir::nomor))
        .route("/api/v1/barang", get(kasir::barang))
        .route(
            "/api/v1/barang/by-barcode/{kode}",
            get(kasir::barang_barcode),
        )
        .route("/api/v1/kategori", get(kasir::kategori))
        .route("/api/v1/pelanggan", get(kasir::pelanggan))
        .route("/api/v1/pelanggan-pos/nonanggota", get(pelanggan_pos::daftar).post(pelanggan_pos::buat))
        .route("/api/v1/pelanggan-pos/nonanggota/{id}", put(pelanggan_pos::ubah))
        .route("/api/v1/pelanggan-pos/unit", get(pelanggan_pos::unit))
        .route("/api/v1/pelanggan-pos/tagihan", get(pelanggan_pos::tagihan))
        .route("/api/v1/pelanggan-pos/tagihan/{no}/bayar", post(pelanggan_pos::bayar))
        .route("/api/v1/pelanggan/by-nik/{nik}", get(kasir::pelanggan_nik))
        .route("/api/v1/pelanggan/{nik}/foto", get(kasir::foto_anggota))
        .route("/api/v1/faktur", post(kasir::simpan))
        .route("/api/v1/faktur/{no}", get(kasir::faktur))
        // anggota
        .route("/api/v1/saya/ringkasan", get(anggota::ringkasan))
        .route("/api/v1/saya/dashboard", get(anggota::dashboard))
        .route("/api/v1/saya/belanja/nomor", post(anggota::nomor))
        .route("/api/v1/saya/belanja", post(anggota::simpan))
        .route("/api/v1/saya/transaksi", get(anggota::transaksi))
        .route("/api/v1/saya/transaksi/{no}", get(anggota::detail))
        // admin
        .route("/api/v1/admin/users", get(admin::list).post(admin::buat))
        .route("/api/v1/web/admin/users", get(admin::list_web).post(admin::buat_web))
        .route("/api/v1/pembelian/referensi", get(pembelian::referensi))
        .route("/api/v1/supplier", get(pembelian::daftar_supplier).post(pembelian::buat_supplier))
        .route("/api/v1/supplier/{kode}", patch(pembelian::ubah_supplier))
        .route("/api/v1/pembelian", get(pembelian::riwayat).post(pembelian::posting))
        .route("/api/v1/pembelian/{no}", get(pembelian::detail))
        .route("/api/v1/pembelian/{no}/batal", post(pembelian::batal))
        .route("/api/v1/pembelian/{no}/saldo-awal", post(pembelian::saldo_awal).patch(pembelian::koreksi_saldo))
        .route("/api/v1/hutang-supplier", get(pembelian::hutang))
        .route("/api/v1/kas/akun", get(kas::akun).post(kas::akun_buat))
        .route("/api/v1/kas/akun/{id}", put(kas::akun_ubah))
        .route("/api/v1/kas/buku", get(kas::buku))
        .route("/api/v1/kas/mutasi", post(kas::manual))
        .route("/api/v1/kas/mutasi/{id}/batal", post(kas::batal))
        .route("/api/v1/kas/transfer", post(kas::transfer))
        .route("/api/v1/kas/tarik", post(kas::tarik))
        .route("/api/v1/admin/tbs/divisi", get(tbs::divisi).post(tbs::divisi_buat))
        .route("/api/v1/admin/tbs/kendaraan", get(tbs::kendaraan).post(tbs::kendaraan_buat))
        .route("/api/v1/admin/tbs/kendaraan/{id}", put(tbs::kendaraan_ubah))
        .route("/api/v1/admin/tbs/divisi/{id}", put(tbs::divisi_ubah))
        .route("/api/v1/admin/tbs/aturan", get(tbs::aturan).put(tbs::aturan_ubah))
        .route("/api/v1/admin/tbs/nota", get(tbs::nota).post(tbs::nota_buat))
        .route("/api/v1/admin/tbs/nota/{id}", get(tbs::nota_detail).put(tbs::nota_ubah).delete(tbs::nota_hapus))
        .route("/api/v1/admin/tbs/nota/{id}/bayar", post(tbs::bayar))
        .route("/api/v1/admin/tbs/nota/{id}/batal-bayar", post(tbs::batal_bayar))
        .route("/api/v1/saya/pinjaman", get(pinjaman::saya).post(pinjaman::ajukan))
        .route("/api/v1/saya/pinjaman/simulasi", post(pinjaman::simulasi))
        .route("/api/v1/saya/pinjaman/{id}/batal", post(pinjaman::batal))
        .route("/api/v1/pinjaman", get(pinjaman::daftar))
        .route("/api/v1/pinjaman/antrian", get(pinjaman::antrian))
        .route("/api/v1/pinjaman/laporan", get(pinjaman::laporan))
        .route("/api/v1/pinjaman/pengaturan", get(pinjaman::pengaturan))
        .route("/api/v1/pinjaman/pengaturan/hak", put(pinjaman::hak))
        .route("/api/v1/pinjaman/pengaturan/maks", put(pinjaman::maks))
        .route("/api/v1/pinjaman/plafon/{periode}", put(pinjaman::plafon))
        .route("/api/v1/pinjaman/{id}", get(pinjaman::detail))
        .route("/api/v1/pinjaman/{id}/{aksi}", post(pinjaman::proses))
        .route("/api/v1/hutang-supplier/{no}/pembayaran", post(pembelian::bayar))
        .route("/api/v1/hutang-supplier/{no}/pembayaran/{id}/balik", post(pembelian::balik))
        .route(
            "/api/v1/admin/users/{id}/reset-password",
            post(admin::reset_password),
        )
        .route("/api/v1/admin/users/{id}/aktif", put(admin::aktif))
        .route("/api/v1/admin/users/{id}/foto", get(admin::foto_user))
        .route("/api/v1/admin/produk-urut", put(admin::set_urut_produk))
        .route(
            "/api/v1/admin/kategori-tampil",
            get(admin::kategori_tampil).put(admin::set_kategori_tampil),
        )
        .route(
            "/api/v1/admin/kategori",
            get(admin::semua_kategori).post(admin::buat_kategori),
        )
        .route(
            "/api/v1/admin/kategori/{id}",
            put(admin::ubah_kategori).delete(admin::hapus_kategori),
        )
        .route("/api/v1/admin/kategori/{id}/jejak", get(admin::kategori_jejak))
        .route(
            "/api/v1/admin/satuan",
            get(admin::semua_satuan).post(admin::buat_satuan),
        )
        .route(
            "/api/v1/admin/satuan/{id}",
            put(admin::ubah_satuan).delete(admin::hapus_satuan),
        )
        .route("/api/v1/admin/satuan/{id}/jejak", get(admin::satuan_jejak))
        .route("/api/v1/admin/dashboard", get(admin::dashboard))
        .route("/api/v1/admin/dashboard/stok-habis", get(admin::dashboard_stok_habis))
        .route("/api/v1/admin/menu-badge", get(admin::menu_badge))
        .route("/api/v1/admin/penjualan/rincian", get(admin::penjualan_rincian))
        .route("/api/v1/admin/periode", get(admin::periode_list))
        .route("/api/v1/admin/pengaturan-periode", get(pengaturan_periode::daftar))
        .route("/api/v1/admin/pengaturan-periode/{periode}", patch(pengaturan_periode::ubah).delete(pengaturan_periode::kosongkan))
        .route("/api/v1/admin/pengaturan-periode/{periode}/status", put(pengaturan_periode::ubah_status))
        .route("/api/v1/admin/rekap-anggota", get(admin::rekap_anggota))
        .route("/api/v1/admin/tagihan-vs-rekap", get(admin::tagihan_vs_rekap))
        .route(
            "/api/v1/admin/rekap-anggota/{nik}/transaksi",
            get(admin::rekap_transaksi),
        )
        .route("/api/v1/admin/faktur/{no}", get(admin::faktur_admin).patch(penjualan::edit))
        .route("/api/v1/admin/penjualan", get(penjualan::daftar))
        .route("/api/v1/admin/penjualan/{no}", get(penjualan::detail))
        .route("/api/v1/admin/faktur/{no}/preview", post(penjualan::preview))
        .route("/api/v1/admin/faktur/{no}/batal", post(penjualan::batal))
        .route("/api/v1/admin/produk", get(admin::produk_list).post(admin::produk_buat))
        .route("/api/v1/admin/produk/{id}", put(admin::produk_ubah).delete(admin::produk_hapus))
        .route("/api/v1/admin/produk/{id}/jejak", get(admin::produk_jejak))
        .route("/api/v1/admin/produk/{id}/satuan", get(admin::produk_satuan).put(admin::produk_satuan_ganti))
        .route("/api/v1/admin/stok-habis", get(admin::stok_habis))
        .route("/api/v1/admin/stok", get(admin::stok_cari))
        .route(
            "/api/v1/admin/stok-opname",
            post(admin::stok_opname).get(admin::stok_opname_riwayat),
        )
        .route("/api/v1/admin/stok-opname/dokumen", post(admin::stok_opname_dokumen))
        .route(
            "/api/v1/admin/barang-rusak",
            post(admin::barang_rusak_baru).get(admin::barang_rusak_riwayat),
        )
        .route(
            "/api/v1/admin/barang-rusak/{nomor}",
            get(admin::barang_rusak_detail)
                .put(admin::barang_rusak_ubah)
                .delete(admin::barang_rusak_hapus),
        )
        .route(
            "/api/v1/admin/stok-opname/{nomor}",
            get(admin::stok_opname_detail)
                .put(admin::stok_opname_ubah)
                .delete(admin::stok_opname_hapus),
        )
        // persediaan (ADMIN-only)
        .route("/api/v1/admin/persediaan/kartu", get(persediaan::kartu))
        .route(
            "/api/v1/admin/persediaan/sesuaikan",
            get(persediaan::daftar).post(persediaan::buat),
        )
        .route("/api/v1/admin/persediaan/sesuaikan/{id}/balik", post(persediaan::balik))
        .route("/api/v1/admin/persediaan/valuasi", get(persediaan::valuasi))
        .route("/api/v1/admin/persediaan/valuasi-item", get(persediaan::valuasi_item))
        .route("/api/v1/admin/persediaan/stok-minimum", get(persediaan::stok_minimum))
        .route("/api/v1/admin/persediaan/stok-min/{produk_id}", put(persediaan::set_stok_min))
        .route(
            "/api/v1/admin/produk/{id}/foto",
            put(admin::foto_ubah)
                .delete(admin::foto_hapus)
                // Unggah foto: batas body lebih besar dari default 256 KB (foto maks 1 MB + sedikit ruang).
                .layer(DefaultBodyLimit::max(1_100_000)),
        )
        .route("/api/v1/produk/{id}/foto", get(kasir::foto_ambil))
        .layer(DefaultBodyLimit::max(256 * 1024))
        .layer(TraceLayer::new_for_http().make_span_with(|r: &Request<_>| {
            // Hanya method + path: query (nama/NIK) dan header tidak ikut log.
            tracing::info_span!("req", method = %r.method(), path = %r.uri().path())
        }))
        .with_state(state)
}

#[cfg(test)]
mod idempotency_key_tests {
    use axum::http::{HeaderMap, HeaderValue};

    use super::idempotency_key;

    #[test]
    fn requires_canonical_uuid_v4_header() {
        let mut headers = HeaderMap::new();
        assert!(idempotency_key(&headers).is_err());

        headers.insert("Idempotency-Key", HeaderValue::from_static("not-a-uuid"));
        assert!(idempotency_key(&headers).is_err());

        headers.insert(
            "Idempotency-Key",
            HeaderValue::from_static("d9428888-122b-4f8a-8e3c-20d3c7eab5f1"),
        );
        assert_eq!(
            idempotency_key(&headers).unwrap(),
            "d9428888-122b-4f8a-8e3c-20d3c7eab5f1"
        );
    }
}
