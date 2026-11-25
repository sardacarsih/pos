use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
};
use serde_json::Value;

use super::{AppState, Auth, idempotency_key};
use crate::{
    auth::Role,
    db::{
        self,
        faktur::{Kasir, Opsi},
        penjualan,
    },
    error::AppResult,
};

pub async fn daftar(
    State(s): State<AppState>,
    a: Auth,
    Query(filter): Query<penjualan::Filter>,
) -> AppResult<Json<Value>> {
    a.peran(&[Role::Admin])?;
    db::run(&s.pool, move |c| penjualan::daftar(c, filter))
        .await
        .map(Json)
}

pub async fn detail(
    State(s): State<AppState>,
    a: Auth,
    Path(no): Path<String>,
) -> AppResult<Json<Value>> {
    a.peran(&[Role::Admin])?;
    db::run(&s.pool, move |c| penjualan::detail(c, &no))
        .await
        .map(Json)
}

pub async fn edit(
    State(s): State<AppState>,
    a: Auth,
    Path(no): Path<String>,
    headers: HeaderMap,
    Json(req): Json<penjualan::Edit>,
) -> AppResult<Json<Value>> {
    mutasi(
        s,
        a,
        no,
        headers,
        req.perubahan,
        Some(req.faktur),
        req.total_dikonfirmasi,
        false,
    )
    .await
}

pub async fn batal(
    State(s): State<AppState>,
    a: Auth,
    Path(no): Path<String>,
    headers: HeaderMap,
    Json(req): Json<penjualan::Perubahan>,
) -> AppResult<Json<Value>> {
    mutasi(s, a, no, headers, req, None, None, false).await
}

pub async fn preview(
    State(s): State<AppState>,
    a: Auth,
    Path(no): Path<String>,
    headers: HeaderMap,
    Json(req): Json<penjualan::Edit>,
) -> AppResult<Json<Value>> {
    mutasi(
        s,
        a,
        no,
        headers,
        req.perubahan,
        Some(req.faktur),
        None,
        true,
    )
    .await
}

async fn mutasi(
    s: AppState,
    a: Auth,
    no: String,
    headers: HeaderMap,
    perubahan: penjualan::Perubahan,
    req: Option<db::faktur::SimpanReq>,
    total_dikonfirmasi: Option<i64>,
    preview: bool,
) -> AppResult<Json<Value>> {
    let cl = a.peran(&[Role::Admin])?.clone();
    let key = idempotency_key(&headers)?;
    db::run(&s.pool, move |c| {
        let admin = Kasir {
            id: cl.sub,
            username: cl.usr,
            nama: cl.nama,
            kategori: db::user::allowed_kategori(c)?,
        };
        let opsi = Opsi {
            default_nik: &s.cfg.default_nik,
            default_max_tenor: s.cfg.default_max_tenor,
            demo: false,
        };
        penjualan::mutasi(
            c,
            &admin,
            &no,
            &key,
            &perubahan,
            req.as_ref().map(|r| (r, &opsi)),
            total_dikonfirmasi,
            preview,
        )
    })
    .await
    .map(Json)
}
