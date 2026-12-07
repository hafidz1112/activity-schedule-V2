//! Validasi input bersama untuk CLI dan web (Requirements 1.2, 1.3, 3.3).
//!
//! Diekstrak dari `commands.rs` supaya aturan validasi identik dipakai
//! oleh perintah CLI dan handler API web (lihat design.md, "Ekstraksi
//! validasi bersama"). Perilaku dan pesan error tidak berubah.

use crate::error::AppError;
use crate::models::Status;

/// Validasi judul wajib: tidak boleh kosong setelah trim (Requirement 1.2).
pub fn validasi_judul(judul: &str) -> Result<String, AppError> {
    let judul_bersih = judul.trim();
    if judul_bersih.is_empty() {
        return Err(AppError::field_kosong("Judul"));
    }
    Ok(judul_bersih.to_string())
}

/// Validasi format tanggal ketat "YYYY-MM-DD HH:MM" (Requirement 1.3).
/// Parse chrono (menolak tanggal tak masuk akal), lalu cek keketakan format
/// (chrono menerima "9:00" untuk %H — itu harus ditolak).
pub fn validasi_tanggal(tanggal: &str) -> Result<String, AppError> {
    let tanggal_bersih = tanggal.trim();
    let parsed = chrono::NaiveDateTime::parse_from_str(tanggal_bersih, "%Y-%m-%d %H:%M")
        .map_err(|_| AppError::format_tanggal(tanggal_bersih))?;
    if parsed.format("%Y-%m-%d %H:%M").to_string() != tanggal_bersih {
        return Err(AppError::format_tanggal(tanggal_bersih));
    }
    Ok(tanggal_bersih.to_string())
}

/// Validasi status (jika diberikan) via `Status::from_str` (Requirement 3.3).
pub fn validasi_status(status: Option<&str>) -> Result<Option<Status>, AppError> {
    match status {
        Some(s) => Status::from_str(s)
            .map(Some)
            .map_err(|_| AppError::status_tidak_valid(s)),
        None => Ok(None),
    }
}
