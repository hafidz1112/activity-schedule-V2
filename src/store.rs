//! Penyimpanan data: baca/tulis array JSON di `data/jadwal.json`.

use crate::error::AppError;
use crate::models::Kegiatan;
use std::fs;
use std::path::{Path, PathBuf};

/// Path penyimpanan default, relatif terhadap direktori kerja.
pub fn path_data_default() -> PathBuf {
    PathBuf::from("data").join("jadwal.json")
}

/// Muat semua kegiatan dari file penyimpanan.
///
/// - File belum ada → `Vec` kosong (Requirement 5.2).
/// - File ada tapi JSON rusak → `AppError::DataRusak`; file tidak ditimpa (Requirement 5.3).
pub fn muat_semua(path: &Path) -> Result<Vec<Kegiatan>, AppError> {
    if !path.exists() {
        return Ok(Vec::new());
    }
    let isi = fs::read_to_string(path)?;
    match serde_json::from_str::<Vec<Kegiatan>>(&isi) {
        Ok(daftar) => Ok(daftar),
        // Requirement 5.3: error menyebut path; file tidak ditimpa.
        Err(_) => Err(AppError::data_rusak(path)),
    }
}

/// Simpan semua kegiatan ke file penyimpanan.
///
/// Membuat direktori induk bila belum ada, lalu menulis pretty JSON.
pub fn simpan_semua(path: &Path, daftar: &[Kegiatan]) -> Result<(), AppError> {
    if let Some(dir) = path.parent() {
        if !dir.as_os_str().is_empty() {
            fs::create_dir_all(dir)?;
        }
    }
    let json = serde_json::to_string_pretty(daftar)?;
    fs::write(path, json)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Status;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Buat direktori sementara unik per pemanggil (tanpa crate tempfile).
    fn tempdir(nama: &str) -> PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir()
            .join("jadwal-kegiatan-tests")
            .join(format!(
                "{}-{}-{}",
                nama,
                std::process::id(),
                n
            ));
        fs::create_dir_all(&dir).expect("gagal membuat direktori temp");
        dir
    }

    fn contoh_kegiatan(i: usize) -> Kegiatan {
        let status = match i % 3 {
            0 => Status::Terjadwal,
            1 => Status::Selesai,
            _ => Status::Dibatalkan,
        };
        Kegiatan {
            id: format!("id-{:04}", i),
            judul: format!("Kegiatan {}", i),
            tanggal_waktu: format!("2026-12-{:02} 09:{:02}", i % 28 + 1, i % 60),
            lokasi: if i % 2 == 0 { "Ruang A".into() } else { String::new() },
            penanggung_jawab: format!("PJ {}", i % 5),
            catatan: if i % 4 == 0 { String::new() } else { format!("catatan {}", i) },
            status,
        }
    }

    // Requirement 5.2: file belum ada → daftar kosong.
    #[test]
    fn muat_semua_file_tidak_ada_mengembalikan_vec_kosong() {
        let dir = tempdir("file-hilang");
        let path = dir.join("data").join("jadwal.json");
        let hasil = muat_semua(&path).expect("harusnya Ok(Vec kosong)");
        assert!(hasil.is_empty());
    }

    // Requirement 5.1: file dan direktori induk otomatis dibuat,
    // dan 5.2: isi tersimpan dapat dimuat kembali.
    #[test]
    fn simpan_semua_membuat_file_dan_direktori_lalu_round_trip_satu_kali() {
        let dir = tempdir("simpan-baru");
        let path = dir.join("nested").join("data").join("jadwal.json");
        assert!(!path.exists());

        let daftar: Vec<Kegiatan> = (0..3).map(contoh_kegiatan).collect();
        simpan_semua(&path, &daftar).expect("simpan harus sukses");

        assert!(path.exists(), "file harus dibuat otomatis");
        let dimuat = muat_semua(&path).expect("muat harus sukses");
        assert_eq!(dimuat, daftar);
    }

    // Requirement 5.3: JSON rusak ditolak tanpa menimpa file.
    #[test]
    fn muat_semua_json_rusak_error_dan_file_tidak_ditimpa() {
        let dir = tempdir("json-rusak");
        let path = dir.join("jadwal.json");
        let isi_rusak = "{ ini bukan json valid ";
        fs::write(&path, isi_rusak).expect("gagal menulis file rusak");

        let err = muat_semua(&path).expect_err("JSON rusak harus error");
        match err {
            AppError::DataRusak(_) => {}
            lain => panic!("harusnya DataRusak, dapat: {:?}", lain),
        }

        let isi_sesudah = fs::read_to_string(&path).expect("file harus masih ada");
        assert_eq!(isi_sesudah, isi_rusak, "file rusak tidak boleh ditimpa");
    }

    /// LCG sederhana deterministik (tanpa crate rand).
    struct Lcg(u64);
    impl Lcg {
        fn next(&mut self) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            self.0 >> 16
        }
        fn below(&mut self, n: u64) -> u64 {
            self.next() % n
        }
    }

    fn kegiatan_acak(rng: &mut Lcg, i: usize) -> Kegiatan {
        let status = match rng.below(3) {
            0 => Status::Terjadwal,
            1 => Status::Selesai,
            _ => Status::Dibatalkan,
        };
        let kosong_atau = |rng: &mut Lcg, teks: String| {
            if rng.below(2) == 0 { String::new() } else { teks }
        };
        Kegiatan {
            id: format!("id-{:04}-{:05}", i, rng.below(100000)),
            judul: format!("Kegiatan {} v{}", i, rng.below(1000)),
            tanggal_waktu: format!(
                "2026-{:02}-{:02} {:02}:{:02}",
                rng.below(12) + 1,
                rng.below(28) + 1,
                rng.below(24),
                rng.below(60)
            ),
            lokasi: {
                let t = format!("Lokasi {}", rng.below(100));
                kosong_atau(rng, t)
            },
            penanggung_jawab: {
                let t = format!("PJ {}", rng.below(50));
                kosong_atau(rng, t)
            },
            catatan: {
                let t = format!("Catatan {}", rng.below(1000));
                kosong_atau(rng, t)
            },
            status,
        }
    }

    // Property 1 (design.md): round-trip simpan→muat 100 iterasi.
    // **Validates: Requirements 5.1, 5.2**
    #[test]
    fn property_1_round_trip_100_iterasi() {
        let dir = tempdir("round-trip");
        let path = dir.join("data").join("jadwal.json");
        let mut rng = Lcg(42);

        for iter in 0..100 {
            let jumlah = rng.below(11) as usize; // 0–10 kegiatan
            let daftar: Vec<Kegiatan> =
                (0..jumlah).map(|i| kegiatan_acak(&mut rng, iter * 100 + i)).collect();

            simpan_semua(&path, &daftar).expect("simpan harus sukses");
            let dimuat = muat_semua(&path).expect("muat harus sukses");

            assert_eq!(
                dimuat, daftar,
                "iterasi {}: round-trip tidak identik",
                iter
            );
        }
    }
}
