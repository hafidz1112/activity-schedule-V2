//! Tipe error aplikasi beserta pesan yang informatif.
//!
//! Pesan mengikuti tabel Error Handling pada design.md:
//! - DataRusak menyebut path file yang rusak (Requirement 5.3).
//! - TidakDitemukan: "Kegiatan tidak ditemukan: {id}" (Requirements 3.2, 4.2).
//! - InputTidakValid: field kosong / format tanggal / status tidak valid
//!   (Requirements 1.2, 1.3, 3.2/3.3 via ubah status).

use std::fmt;
use std::io;

#[derive(Debug)]
pub enum AppError {
    IoError(io::Error),
    JsonError(serde_json::Error),
    /// Payload adalah path file data yang rusak.
    DataRusak(String),
    /// Payload adalah ID kegiatan yang tidak ditemukan.
    TidakDitemukan(String),
    /// Payload adalah pesan validasi input.
    InputTidakValid(String),
}

impl AppError {
    /// Error file data rusak, menyebut path (Requirement 5.3).
    pub fn data_rusak(path: &std::path::Path) -> Self {
        AppError::DataRusak(format!("File data rusak. Periksa: {}", path.display()))
    }

    /// ID kegiatan tidak ditemukan (Requirements 3.2, 4.2).
    pub fn kegiatan_tidak_ditemukan(id: &str) -> Self {
        AppError::TidakDitemukan(id.to_string())
    }

    /// Field wajib kosong (Requirement 1.2).
    pub fn field_kosong(nama_field: &str) -> Self {
        AppError::InputTidakValid(format!("{} tidak boleh kosong", nama_field))
    }

    /// Format tanggal/waktu salah (Requirement 1.3).
    pub fn format_tanggal(input: &str) -> Self {
        AppError::InputTidakValid(format!(
            "Format tanggal tidak valid: '{}'. Format yang diharapkan: YYYY-MM-DD HH:MM",
            input
        ))
    }

    /// Status tidak valid (Requirement 3.3).
    pub fn status_tidak_valid(input: &str) -> Self {
        AppError::InputTidakValid(format!(
            "Status tidak valid: '{}'. Status harus: terjadwal, selesai, dibatalkan",
            input
        ))
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::IoError(e) => write!(f, "Kesalahan I/O: {}", e),
            AppError::JsonError(e) => write!(f, "Kesalahan JSON: {}", e),
            // Payload sudah berupa path file (lihat `AppError::data_rusak`).
            AppError::DataRusak(path) => write!(f, "File data rusak. Periksa: {}", path),
            // Payload sudah berupa ID (lihat `AppError::kegiatan_tidak_ditemukan`).
            AppError::TidakDitemukan(id) => write!(f, "Kegiatan tidak ditemukan: {}", id),
            // Payload sudah berupa pesan validasi lengkap.
            AppError::InputTidakValid(pesan) => write!(f, "{}", pesan),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::IoError(e) => Some(e),
            AppError::JsonError(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for AppError {
    fn from(e: io::Error) -> Self {
        AppError::IoError(e)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(e: serde_json::Error) -> Self {
        AppError::JsonError(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Requirement 5.3: pesan DataRusak menyebut path file.
    #[test]
    fn display_data_rusak_menyebut_path() {
        let path = std::path::Path::new("data/jadwal.json");
        let err = AppError::data_rusak(path);
        let pesan = err.to_string();
        assert!(pesan.contains("File data rusak"), "pesan: {}", pesan);
        assert!(pesan.contains("data/jadwal.json"), "pesan: {}", pesan);
        assert!(matches!(err, AppError::DataRusak(_)));
    }

    // Requirements 3.2, 4.2: pesan ID tidak ditemukan.
    #[test]
    fn display_tidak_ditemukan_menyebut_id() {
        let id = "550e8400-e29b-41d4-a716-446655440000";
        let err = AppError::kegiatan_tidak_ditemukan(id);
        let pesan = err.to_string();
        assert_eq!(pesan, format!("Kegiatan tidak ditemukan: {}", id));
        assert!(matches!(err, AppError::TidakDitemukan(_)));
    }

    // Requirement 1.2: field wajib kosong.
    #[test]
    fn display_input_tidak_valid_field_kosong() {
        let err = AppError::field_kosong("Judul");
        assert_eq!(err.to_string(), "Judul tidak boleh kosong");
        assert!(matches!(err, AppError::InputTidakValid(_)));
    }

    // Requirement 1.3: format tanggal salah.
    #[test]
    fn display_input_tidak_valid_format_tanggal() {
        let err = AppError::format_tanggal("15-12-2026 9:00");
        let pesan = err.to_string();
        assert!(pesan.contains("15-12-2026 9:00"), "pesan: {}", pesan);
        assert!(pesan.contains("YYYY-MM-DD HH:MM"), "pesan: {}", pesan);
    }

    // Requirement 3.3: status tidak valid.
    #[test]
    fn display_input_tidak_valid_status() {
        let err = AppError::status_tidak_valid("batal");
        let pesan = err.to_string();
        assert!(pesan.contains("terjadwal, selesai, dibatalkan"), "pesan: {}", pesan);
        assert!(pesan.contains("batal"), "pesan: {}", pesan);
    }

    // Konversi From<io::Error>.
    #[test]
    fn dari_io_error() {
        let io_err = io::Error::new(io::ErrorKind::NotFound, "tidak ada file");
        let err: AppError = io_err.into();
        let pesan = err.to_string();
        assert!(pesan.starts_with("Kesalahan I/O:"), "pesan: {}", pesan);
        assert!(pesan.contains("tidak ada file"), "pesan: {}", pesan);
        assert!(matches!(err, AppError::IoError(_)));
    }

    // Konversi From<serde_json::Error>.
    #[test]
    fn dari_json_error() {
        let json_err = serde_json::from_str::<Vec<u8>>("{ rusak").unwrap_err();
        let err: AppError = json_err.into();
        let pesan = err.to_string();
        assert!(pesan.starts_with("Kesalahan JSON:"), "pesan: {}", pesan);
        assert!(matches!(err, AppError::JsonError(_)));
    }
}
