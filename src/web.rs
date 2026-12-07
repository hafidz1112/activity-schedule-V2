//! Server HTTP lokal (axum) untuk aplikasi `jadwal-kegiatan`.
//!
//! Task 2.1: setup `ServerState`, `jalankan_server`, router + route stub,
//! dan helper penyimpanan async. Implementasi handler penuh ada di task 2.2
//! (modul `handlers` saat ini membalas 501).

use crate::error::AppError;
use crate::handlers;
use crate::models::Kegiatan;
use crate::store;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;

/// State server: data kegiatan di memori + path file penyimpanan.
///
/// `data` diproteksi `Mutex` supaya mutasi serial (Requirement 6.3);
/// `path` disimpan agar handler tidak menghitung ulang lokasi file.
pub struct ServerState {
    pub data: Mutex<Vec<Kegiatan>>,
    pub path: PathBuf,
}

/// Jalankan server HTTP di `127.0.0.1:3000`.
///
/// - Memuat data via `store::muat_semua`; JSON rusak → error (Requirement 5.3).
/// - Bind HANYA ke 127.0.0.1 (Requirement 7.2); gagal bind (port terpakai)
///   → `AppError::InputTidakValid` "Port 3000 sudah digunakan" (Requirement 1.3).
pub async fn jalankan_server() -> Result<(), AppError> {
    let path = store::path_data_default();
    // DataRusak merambat sebagai error; file tidak ditimpa (store::muat_semua).
    let daftar = store::muat_semua(&path)?;

    let state = Arc::new(ServerState {
        data: Mutex::new(daftar),
        path,
    });

    let listener = TcpListener::bind("127.0.0.1:3000")
        .await
        .map_err(|_| {
            AppError::InputTidakValid(
                "Port 3000 sudah digunakan. Tutup aplikasi lain yang memakai port tersebut, lalu coba lagi.".into(),
            )
        })?;

    let app = handlers::buat_router(state);

    println!("Aplikasi berjalan di http://localhost:3000 (tekan Ctrl+C untuk berhenti)");

    axum::serve(listener, app)
        .await
        .map_err(AppError::IoError)?;
    Ok(())
}

/// Simpan data (di bawah lock) ke file secara blocking-friendly.
///
/// Mengunci `data`, meng-clone isi, lalu menulis lewat
/// `tokio::task::spawn_blocking` supaya I/O file tidak memblok executor async.
pub async fn simpan_async(state: &Arc<ServerState>) -> Result<(), AppError> {
    let (daftar, path) = {
        let data = state
            .data
            .lock()
            .map_err(|_| AppError::InputTidakValid("state teracau (mutex poisoned)".into()))?;
        (data.clone(), state.path.clone())
    };
    tokio::task::spawn_blocking(move || store::simpan_semua(&path, &daftar))
        .await
        .map_err(|e| AppError::IoError(std::io::Error::other(e)))?
}

#[cfg(test)]
mod tests {
    use super::*;

    // Bind 127.0.0.1:3000 hanya diuji manual/E2E (task integration test);
    // di sini cukup pastikan ServerState bisa dibuat dan dibagikan via Arc.
    #[test]
    fn server_state_dapat_dibuat_dan_dibagikan() {
        let state = ServerState {
            data: Mutex::new(Vec::new()),
            path: PathBuf::from("data").join("jadwal.json"),
        };
        let arc = Arc::new(state);
        let jumlah = arc.data.lock().unwrap().len();
        assert_eq!(jumlah, 0);
        assert!(arc.path.ends_with("jadwal.json"));
    }
}
