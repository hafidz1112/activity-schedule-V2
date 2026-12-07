use serde::{Deserialize, Serialize};
use std::fmt;

/// Satu entri jadwal organisasi.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Kegiatan {
    pub id: String,               // UUID v4
    pub judul: String,
    pub tanggal_waktu: String,    // "YYYY-MM-DD HH:MM"
    pub lokasi: String,
    pub penanggung_jawab: String,
    pub catatan: String,
    pub status: Status,
}

/// Nilai keadaan sebuah kegiatan.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Terjadwal,
    Selesai,
    Dibatalkan,
}

impl Status {
    /// Parse status dari string (case-insensitive).
    /// Menolak nilai di luar terjadwal/selesai/dibatalkan (Requirement 3.3).
    pub fn from_str(s: &str) -> Result<Status, String> {
        match s.trim().to_lowercase().as_str() {
            "terjadwal" => Ok(Status::Terjadwal),
            "selesai" => Ok(Status::Selesai),
            "dibatalkan" => Ok(Status::Dibatalkan),
            _ => Err(format!(
                "status tidak valid: '{}'. Status yang sah: terjadwal, selesai, dibatalkan",
                s
            )),
        }
    }

    /// Representasi string lowercase (sesuai serialisasi serde).
    pub fn as_str(&self) -> &'static str {
        match self {
            Status::Terjadwal => "terjadwal",
            Status::Selesai => "selesai",
            Status::Dibatalkan => "dibatalkan",
        }
    }
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_str_valid() {
        assert_eq!(Status::from_str("terjadwal"), Ok(Status::Terjadwal));
        assert_eq!(Status::from_str("selesai"), Ok(Status::Selesai));
        assert_eq!(Status::from_str("dibatalkan"), Ok(Status::Dibatalkan));
    }

    #[test]
    fn from_str_case_insensitive() {
        assert_eq!(Status::from_str("TERJADWAL"), Ok(Status::Terjadwal));
        assert_eq!(Status::from_str("Selesai"), Ok(Status::Selesai));
        assert_eq!(Status::from_str("  Dibatalkan  "), Ok(Status::Dibatalkan));
    }

    #[test]
    fn from_str_invalid_mentions_valid_statuses() {
        let err = Status::from_str("batal").unwrap_err();
        assert!(err.contains("terjadwal"));
        assert!(err.contains("selesai"));
        assert!(err.contains("dibatalkan"));
        assert!(Status::from_str("").is_err());
        assert!(Status::from_str("selesa").is_err());
    }

    #[test]
    fn display_and_serde_lowercase() {
        assert_eq!(Status::Selesai.to_string(), "selesai");
        let json = serde_json::to_string(&Status::Dibatalkan).unwrap();
        assert_eq!(json, "\"dibatalkan\"");
        let st: Status = serde_json::from_str("\"terjadwal\"").unwrap();
        assert_eq!(st, Status::Terjadwal);
    }
}
