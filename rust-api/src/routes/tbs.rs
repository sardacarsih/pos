use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
};
use oracle::Connection;
use serde::Deserialize;
use serde_json::{Value, json};

use super::{AppState, Auth, idempotency_key};
use crate::{
    auth::Role,
    db::{self, pembelian as beli, tbs},
    error::AppResult,
};

async fn jalankan(
    s: AppState,
    a: Auth,
    f: impl FnOnce(&Connection, &beli::Operator) -> AppResult<Value> + Send + 'static,
) -> AppResult<Json<Value>> {
    let id = a.peran(&[Role::Admin])?.sub;
    let hasil = db::run(&s.pool, move |c| {
        let u = beli::operator(c, id, true)?;
        f(c, &u)
    })
    .await?;
    Ok(Json(hasil))
}

pub async fn divisi(State(s): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    jalankan(s, a, |c, _| tbs::daftar_divisi(c)).await
}

pub async fn divisi_buat(State(s): State<AppState>, a: Auth, Json(req): Json<tbs::DivisiReq>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::simpan_divisi(c, None, &req)).await
}

pub async fn divisi_ubah(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<i64>,
    Json(req): Json<tbs::DivisiReq>,
) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::simpan_divisi(c, Some(id), &req)).await
}

pub async fn kendaraan(State(s): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    jalankan(s, a, |c, _| tbs::daftar_kendaraan(c)).await
}

pub async fn kendaraan_buat(State(s): State<AppState>, a: Auth, Json(req): Json<tbs::KendaraanReq>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::simpan_kendaraan(c, None, &req)).await
}

pub async fn kendaraan_ubah(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<i64>,
    Json(req): Json<tbs::KendaraanReq>,
) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::simpan_kendaraan(c, Some(id), &req)).await
}

pub async fn aturan(State(s): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    jalankan(s, a, |c, _| {
        let p = tbs::pengaturan_grading(c)?;
        Ok(json!({ "aturan": p.aturan, "target_sampel": p.target_sampel }))
    }).await
}

#[derive(Deserialize)]
#[serde(untagged)]
pub enum AturanReq {
    Pengaturan(tbs::PengaturanGrading),
    Kategori(Vec<tbs::Aturan>),
}

pub async fn aturan_ubah(State(s): State<AppState>, a: Auth, Json(req): Json<AturanReq>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| match req {
        AturanReq::Pengaturan(p) => tbs::simpan_aturan(c, &p.aturan, Some(p.target_sampel)),
        AturanReq::Kategori(aturan) => tbs::simpan_aturan(c, &aturan, None),
    }).await
}

pub async fn nota(State(s): State<AppState>, a: Auth, Query(q): Query<tbs::FilterNota>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::daftar_nota(c, &q)).await
}

pub async fn nota_detail(State(s): State<AppState>, a: Auth, Path(id): Path<i64>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::detail_nota(c, id)).await
}

pub async fn nota_buat(
    State(s): State<AppState>,
    a: Auth,
    headers: HeaderMap,
    Json(req): Json<tbs::NotaReq>,
) -> AppResult<Json<Value>> {
    let key = idempotency_key(&headers)?;
    jalankan(s, a, move |c, u| Ok(json!({ "id": tbs::buat_nota(c, u, &key, &req)?.parse::<i64>().unwrap_or(0) }))).await
}

pub async fn nota_ubah(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<i64>,
    Json(req): Json<tbs::NotaReq>,
) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, u| tbs::ubah_nota(c, u, id, &req)).await
}

pub async fn nota_hapus(State(s): State<AppState>, a: Auth, Path(id): Path<i64>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, _| tbs::hapus_nota(c, id)).await
}

pub async fn bayar(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<i64>,
    Json(req): Json<tbs::BayarReq>,
) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, u| tbs::bayar(c, u, id, &req)).await
}

pub async fn batal_bayar(State(s): State<AppState>, a: Auth, Path(id): Path<i64>) -> AppResult<Json<Value>> {
    jalankan(s, a, move |c, u| tbs::batal_bayar(c, u, id)).await
}
