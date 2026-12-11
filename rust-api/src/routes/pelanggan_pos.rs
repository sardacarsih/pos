use axum::{
    Json,
    extract::{Path, Query, State},
    http::HeaderMap,
};
use serde::Deserialize;
use serde_json::{Value, json};

use super::{AppState, Auth, idempotency_key};
use crate::{
    auth::Role,
    db::{self, pelanggan_pos as pos},
    error::{AppError, AppResult},
};

pub async fn daftar(State(s): State<AppState>, a: Auth) -> AppResult<Json<Vec<pos::NonAnggota>>> {
    let admin = a.peran(&[Role::Admin, Role::Kasir])?.role == Role::Admin;
    Ok(Json(
        db::run(&s.pool, move |c| {
            let mut data = pos::daftar(c)?;
            if !admin {
                data.retain(|p| p.aktif);
            }
            Ok(data)
        })
        .await?,
    ))
}

pub async fn buat(
    State(s): State<AppState>,
    a: Auth,
    Json(data): Json<pos::DataNonAnggota>,
) -> AppResult<Json<Value>> {
    a.peran(&[Role::Admin])?;
    db::run(&s.pool, move |c| pos::simpan(c, None, &data)).await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn ubah(
    State(s): State<AppState>,
    a: Auth,
    Path(id): Path<i64>,
    Json(data): Json<pos::DataNonAnggota>,
) -> AppResult<Json<Value>> {
    a.peran(&[Role::Admin])?;
    db::run(&s.pool, move |c| pos::simpan(c, Some(id), &data)).await?;
    Ok(Json(json!({"ok": true})))
}

pub async fn unit(State(s): State<AppState>, a: Auth) -> AppResult<Json<Vec<Value>>> {
    a.peran(&[Role::Admin])?;
    Ok(Json(
        db::run(&s.pool, |c| {
            let mut hasil = Vec::new();
            for row in c.query(
                "SELECT TO_CHAR(KODE), NAMA FROM FIN_UNITKERJA ORDER BY NAMA, KODE",
                &[],
            )? {
                let row = row?;
                hasil.push(
                    json!({"kode": row.get::<_, String>(0)?, "nama": row.get::<_, String>(1)?}),
                );
            }
            Ok(hasil)
        })
        .await?,
    ))
}

#[derive(Deserialize)]
pub struct Periode {
    bulan: String,
}

pub async fn tagihan(
    State(s): State<AppState>,
    a: Auth,
    Query(q): Query<Periode>,
) -> AppResult<Json<Vec<pos::Tagihan>>> {
    a.peran(&[Role::Admin])?;
    let awal = format!("{}-01", q.bulan);
    if q.bulan.len() != 7 || chrono::NaiveDate::parse_from_str(&awal, "%Y-%m-%d").is_err() {
        return Err(AppError::validation("Bulan harus dalam format YYYY-MM"));
    }
    Ok(Json(
        db::run(&s.pool, move |c| pos::tagihan(c, &awal)).await?,
    ))
}

#[derive(Deserialize)]
pub struct Pembayaran {
    jumlah: i64,
}

pub async fn bayar(
    State(s): State<AppState>,
    a: Auth,
    Path(no): Path<String>,
    headers: HeaderMap,
    Json(req): Json<Pembayaran>,
) -> AppResult<Json<Value>> {
    let user = a.peran(&[Role::Admin])?.sub;
    let kunci = idempotency_key(&headers)?;
    db::run(&s.pool, move |c| {
        pos::bayar(c, user, &kunci, &no, req.jumlah)
    })
    .await?;
    Ok(Json(json!({"ok": true})))
}
