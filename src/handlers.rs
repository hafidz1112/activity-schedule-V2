//! Handler HTTP untuk server web `jadwal-kegiatan`.
//!
//! Route (lihat design.md, "Modul baru `src/handlers.rs`"):
//! - `GET  /`                    → halaman HTML (Requirements 1.2)
//! - `GET  /api/kegiatan`        → daftar urut tanggal naik (Requirement 2.1, 2.2)
//! - `POST /api/kegiatan`        → buat, validasi via `validasi.rs`, UUID v4, 201 (3.1–3.3)
//! - `PUT  /api/kegiatan/{id}`   → ubah hanya field `Some`, 404 bila id tidak ada (4.1–4.3)
//! - `DELETE /api/kegiatan/{id}` → hapus, 204/404 (5.1–5.3)
//!
//! Semua mutasi menyimpan file `data/jadwal.json` (Requirements 6.1, 6.3).

use crate::error::AppError;
use crate::models::{Kegiatan, Status};
use crate::validasi::{validasi_judul, validasi_status, validasi_tanggal};
use crate::web::{simpan_async, ServerState};
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::{Json, Router};
use serde::Deserialize;
use std::sync::Arc;

/// Router lengkap dengan state `Arc<ServerState>`.
pub fn buat_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/", axum::routing::get(halaman_utama))
        .route(
            "/api/kegiatan",
            axum::routing::get(daftar_kegiatan).post(buat_kegiatan),
        )
        .route(
            "/api/kegiatan/{id}",
            axum::routing::put(ubah_kegiatan).delete(hapus_kegiatan),
        )
        .with_state(state)
}

/// Halaman utama: HTML + CSS + JS dimuat saat kompilasi dari `src/web_ui.html`
/// sehingga tetap 1 binary Rust mandiri dan bekerja 100% offline.
const HALAMAN: &str = include_str!("web_ui.html");

/// `GET /` — sajikan HTML (Requirement 1.2).
async fn halaman_utama() -> impl IntoResponse {
    (
        StatusCode::OK,
        [(axum::http::header::CONTENT_TYPE, "text/html; charset=utf-8")],
        HALAMAN,
    )
}

/// Body request `POST /api/kegiatan` (Requirements 3.1–3.3).
#[derive(Debug, Deserialize)]
struct BuatRequest {
    judul: String,
    tanggal_waktu: String,
    #[serde(default)]
    lokasi: Option<String>,
    #[serde(default)]
    penanggung_jawab: Option<String>,
    #[serde(default)]
    catatan: Option<String>,
    #[serde(default)]
    status: Option<String>,
}

/// Body request `PUT /api/kegiatan/{id}`: semua field opsional,
/// hanya field `Some` yang diperbarui (Requirement 4.1).
#[derive(Debug, Deserialize)]
struct UbahRequest {
    judul: Option<String>,
    tanggal_waktu: Option<String>,
    lokasi: Option<String>,
    penanggung_jawab: Option<String>,
    catatan: Option<String>,
    status: Option<String>,
}

/// `GET /api/kegiatan` — daftar urut naik per `tanggal_waktu` (Requirements 2.1, 2.2).
async fn daftar_kegiatan(State(state): State<Arc<ServerState>>) -> Json<Vec<Kegiatan>> {
    let mut daftar: Vec<Kegiatan> = match state.data.lock() {
        Ok(d) => d.clone(),
        Err(_) => Vec::new(),
    };
    // Format "YYYY-MM-DD HH:MM" tetap → urutan leksikografis = urutan waktu.
    daftar.sort_by(|a, b| a.tanggal_waktu.cmp(&b.tanggal_waktu));
    Json(daftar)
}

/// `POST /api/kegiatan` — buat kegiatan baru (Requirements 3.1–3.3, 6.1).
async fn buat_kegiatan(
    State(state): State<Arc<ServerState>>,
    body: Bytes,
) -> Result<(StatusCode, Json<Kegiatan>), ApiError> {
    let req: BuatRequest = serde_json::from_slice(&body).map_err(|e| {
        AppError::InputTidakValid(format!("Body harus JSON valid: {}", e))
    })?;

    // Validasi SEBELUM mutasi, aturan identik dengan CLI (validasi.rs).
    let judul = validasi_judul(&req.judul)?;
    let tanggal = validasi_tanggal(&req.tanggal_waktu)?;
    let status = validasi_status(req.status.as_deref())?.unwrap_or(Status::Terjadwal);

    let kegiatan = Kegiatan {
        id: uuid::Uuid::new_v4().to_string(),
        judul,
        tanggal_waktu: tanggal,
        lokasi: req.lokasi.as_deref().map(str::trim).unwrap_or("").to_string(),
        penanggung_jawab: req
            .penanggung_jawab
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .to_string(),
        catatan: req.catatan.as_deref().map(str::trim).unwrap_or("").to_string(),
        status,
    };

    {
        let mut data = kunci_data(&state)?;
        data.push(kegiatan.clone());
    }
    simpan_async(&state).await?;

    Ok((StatusCode::CREATED, Json(kegiatan)))
}

/// `PUT /api/kegiatan/{id}` — ubah hanya field `Some` (Requirements 4.1–4.3, 6.1).
async fn ubah_kegiatan(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
    body: Bytes,
) -> Result<(StatusCode, Json<Kegiatan>), ApiError> {
    let req: UbahRequest = serde_json::from_slice(&body).map_err(|e| {
        AppError::InputTidakValid(format!("Body harus JSON valid: {}", e))
    })?;

    // Validasi SEMUA input sebelum mutasi.
    let judul_baru = match req.judul.as_deref() {
        Some(j) => Some(validasi_judul(j)?),
        None => None,
    };
    let tanggal_baru = match req.tanggal_waktu.as_deref() {
        Some(t) => Some(validasi_tanggal(t)?),
        None => None,
    };
    let status_baru = validasi_status(req.status.as_deref())?;

    let kegiatan = {
        let mut data = kunci_data(&state)?;
        let pos = data
            .iter()
            .position(|k| k.id == id)
            .ok_or_else(|| AppError::kegiatan_tidak_ditemukan(&id))?;
        let k = &mut data[pos];
        if let Some(j) = judul_baru {
            k.judul = j;
        }
        if let Some(t) = tanggal_baru {
            k.tanggal_waktu = t;
        }
        if let Some(l) = req.lokasi {
            k.lokasi = l.trim().to_string();
        }
        if let Some(p) = req.penanggung_jawab {
            k.penanggung_jawab = p.trim().to_string();
        }
        if let Some(c) = req.catatan {
            k.catatan = c.trim().to_string();
        }
        if let Some(s) = status_baru {
            k.status = s;
        }
        k.clone()
    };
    simpan_async(&state).await?;

    Ok((StatusCode::OK, Json(kegiatan)))
}

/// `DELETE /api/kegiatan/{id}` — hapus (Requirements 5.1–5.3, 6.1).
async fn hapus_kegiatan(
    State(state): State<Arc<ServerState>>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    {
        let mut data = kunci_data(&state)?;
        let pos = data
            .iter()
            .position(|k| k.id == id)
            .ok_or_else(|| AppError::kegiatan_tidak_ditemukan(&id))?;
        data.remove(pos);
    }
    simpan_async(&state).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Kunci state dengan pesan error yang jelas bila mutex teracau.
fn kunci_data(state: &Arc<ServerState>) -> Result<std::sync::MutexGuard<'_, Vec<Kegiatan>>, AppError> {
    state
        .data
        .lock()
        .map_err(|_| AppError::InputTidakValid("state teracau (mutex poisoned)".into()))
}

/// Error API: `AppError` → response HTTP (lihat tabel Error Handling design.md).
pub struct ApiError(pub AppError);

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, pesan) = match &self.0 {
            AppError::InputTidakValid(_) => (StatusCode::BAD_REQUEST, self.0.to_string()),
            AppError::TidakDitemukan(_) => (StatusCode::NOT_FOUND, self.0.to_string()),
            // IoError / JsonError / DataRusak
            _ => (StatusCode::INTERNAL_SERVER_ERROR, self.0.to_string()),
        };
        let body = serde_json::json!({ "error": pesan });
        (status, Json(body)).into_response()
    }
}

impl From<AppError> for ApiError {
    fn from(e: AppError) -> Self {
        ApiError(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use axum::body::Body;
    use axum::http::Request;
    use std::fs;
    use std::path::PathBuf;
    use tower::ServiceExt; // untuk `oneshot`

    /// Direktori temp unik per pemanggilan (tanpa crate tempfile).
    fn tempdir(nama: &str) -> PathBuf {
        let dir = std::env::temp_dir()
            .join("jadwal-kegiatan-handlers")
            .join(format!("{}-{}", nama, std::process::id()));
        fs::create_dir_all(&dir).expect("gagal membuat direktori temp");
        dir
    }

    fn router_test(nama: &str) -> (Router, PathBuf) {
        let dir = tempdir(nama);
        let path = dir.join("jadwal.json");
        let state = Arc::new(ServerState {
            data: Mutex::new(Vec::new()),
            path: path.clone(),
        });
        (buat_router(state), path)
    }

    async fn baca_json(resp: Response) -> serde_json::Value {
        let body = axum::body::to_bytes(resp.into_body(), 1_048_576).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn get_root_membalas_200_dengan_halaman() {
        let (app, _path) = router_test("root");
        let resp = app
            .oneshot(Request::get("/").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = axum::body::to_bytes(resp.into_body(), 1_048_576)
            .await
            .unwrap();
        let teks = String::from_utf8_lossy(&body).to_string();
        assert!(teks.contains("<form"), "harus memuat form");
        assert!(teks.contains("<table"), "harus memuat tabel");
        assert!(teks.contains("id=\"form-tambah\""));
        assert!(teks.contains("id=\"form-ubah\""));
        assert!(teks.contains("id=\"tabel\""));
        assert!(teks.contains("id=\"detail\""));
        assert!(teks.contains("id=\"pesan-error\""));
        assert!(teks.contains("/api/kegiatan"));
        assert!(teks.contains("confirm("));
        assert!(!teks.contains("<script src="), "tanpa file JS eksternal");
    }

    #[tokio::test]
    async fn get_daftar_kosong_membalas_200_array_kosong() {
        let (app, _path) = router_test("kosong");
        let resp = app
            .oneshot(Request::get("/api/kegiatan").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let json = baca_json(resp).await;
        assert!(json.is_array(), "respons: {}", json);
        assert_eq!(json.as_array().unwrap().len(), 0);
    }

    #[tokio::test]
    async fn post_valid_membalas_201_dan_tersimpan_di_file() {
        let (app, path) = router_test("post-valid");
        let body = serde_json::json!({
            "judul": "Rapat Bulanan",
            "tanggal_waktu": "2026-12-15 09:00",
            "lokasi": "Ruang A",
            "penanggung_jawab": "Budi"
        });
        let resp = app
            .oneshot(
                Request::post("/api/kegiatan")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let json = baca_json(resp).await;
        assert_eq!(json["judul"], "Rapat Bulanan");
        assert_eq!(json["status"], "terjadwal");
        assert!(json["id"].as_str().unwrap().len() == 36);

        // State tersimpan ke file (Requirement 6.1).
        let isi = fs::read_to_string(&path).unwrap();
        let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
        assert_eq!(dimuat.len(), 1);
        assert_eq!(dimuat[0].judul, "Rapat Bulanan");
        assert_eq!(dimuat[0].id, json["id"].as_str().unwrap());
    }

    #[tokio::test]
    async fn post_tanpa_judul_membalas_400() {
        let (app, _path) = router_test("post-tanpa-judul");
        let body = serde_json::json!({
            "judul": "   ",
            "tanggal_waktu": "2026-12-15 09:00"
        });
        let resp = app
            .oneshot(
                Request::post("/api/kegiatan")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let json = baca_json(resp).await;
        assert!(json["error"].as_str().unwrap().contains("Judul"));
    }

    #[tokio::test]
    async fn post_tanggal_salah_membalas_400_dengan_format() {
        let (app, _path) = router_test("post-tanggal");
        let body = serde_json::json!({
            "judul": "Rapat",
            "tanggal_waktu": "15-12-2026 9:00"
        });
        let resp = app
            .oneshot(
                Request::post("/api/kegiatan")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let json = baca_json(resp).await;
        assert!(json["error"].as_str().unwrap().contains("YYYY-MM-DD HH:MM"));
    }

    #[tokio::test]
    async fn post_body_bukan_json_membalas_400() {
        let (app, _path) = router_test("post-bukan-json");
        let resp = app
            .oneshot(
                Request::post("/api/kegiatan")
                    .body(Body::from("bukan json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let json = baca_json(resp).await;
        assert!(json["error"].as_str().unwrap().contains("JSON"));
    }

    async fn siapkan_satu_kegiatan(nama: &str) -> (Router, String, PathBuf) {
        let (app, path) = router_test(nama);
        let body = serde_json::json!({
            "judul": "Rapat Awal",
            "tanggal_waktu": "2026-12-15 09:00",
            "lokasi": "Ruang A",
            "penanggung_jawab": "Budi",
            "catatan": "catatan lama"
        });
        let resp = app
            .clone()
            .oneshot(
                Request::post("/api/kegiatan")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let json = baca_json(resp).await;
        (app, json["id"].as_str().unwrap().to_string(), path)
    }

    #[tokio::test]
    async fn put_ubah_lokasi_field_lain_tetap() {
        let (app, id, _path) = siapkan_satu_kegiatan("put-lokasi").await;
        let body = serde_json::json!({ "lokasi": "Ruang B" });
        let resp = app
            .oneshot(
                Request::put(format!("/api/kegiatan/{}", id))
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let json = baca_json(resp).await;
        assert_eq!(json["lokasi"], "Ruang B");
        assert_eq!(json["judul"], "Rapat Awal");
        assert_eq!(json["tanggal_waktu"], "2026-12-15 09:00");
        assert_eq!(json["penanggung_jawab"], "Budi");
        assert_eq!(json["catatan"], "catatan lama");
        assert_eq!(json["status"], "terjadwal");
    }

    #[tokio::test]
    async fn put_status_tidak_valid_membalas_400() {
        let (app, id, _path) = siapkan_satu_kegiatan("put-status").await;
        let body = serde_json::json!({ "status": "batal" });
        let resp = app
            .oneshot(
                Request::put(format!("/api/kegiatan/{}", id))
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let json = baca_json(resp).await;
        assert!(json["error"].as_str().unwrap().contains("Status tidak valid"));
    }

    #[tokio::test]
    async fn put_id_tidak_ada_membalas_404() {
        let (app, _path) = router_test("put-404");
        let body = serde_json::json!({ "lokasi": "Ruang B" });
        let resp = app
            .oneshot(
                Request::put("/api/kegiatan/tidak-ada")
                    .body(Body::from(body.to_string()))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let json = baca_json(resp).await;
        assert_eq!(
            json["error"].as_str().unwrap(),
            "Kegiatan tidak ditemukan: tidak-ada"
        );
    }

    #[tokio::test]
    async fn delete_ada_membalas_204_dan_hilang_dari_file() {
        let (app, id, path) = siapkan_satu_kegiatan("delete").await;
        let resp = app
            .oneshot(
                Request::delete(format!("/api/kegiatan/{}", id))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NO_CONTENT);
        let isi = fs::read_to_string(&path).unwrap();
        let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
        assert!(dimuat.is_empty(), "kegiatan harus terhapus dari file");
    }

    #[tokio::test]
    async fn delete_id_tidak_ada_membalas_404() {
        let (app, _path) = router_test("delete-404");
        let resp = app
            .oneshot(
                Request::delete("/api/kegiatan/tidak-ada")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let json = baca_json(resp).await;
        assert_eq!(
            json["error"].as_str().unwrap(),
            "Kegiatan tidak ditemukan: tidak-ada"
        );
    }

    #[tokio::test]
    async fn get_daftar_diurut_naik_per_tanggal() {
        let (app, _path) = router_test("urut");
        for (judul, tanggal) in [
            ("Terlambat", "2026-12-20 10:00"),
            ("Awal", "2026-12-01 08:00"),
            ("Tengah", "2026-12-10 09:00"),
        ] {
            let body = serde_json::json!({ "judul": judul, "tanggal_waktu": tanggal });
            let resp = app
                .clone()
                .oneshot(
                    Request::post("/api/kegiatan")
                        .body(Body::from(body.to_string()))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::CREATED);
        }
        let resp = app
            .oneshot(Request::get("/api/kegiatan").body(Body::empty()).unwrap())
            .await
            .unwrap();
        let json = baca_json(resp).await;
        let judul: Vec<&str> = json
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["judul"].as_str().unwrap())
            .collect();
        assert_eq!(judul, ["Awal", "Tengah", "Terlambat"]);
    }
}
