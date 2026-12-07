//! Logika perintah CLI: dispatch subcommand ke fungsi per perintah.
//! Implementasi penuh dikerjakan pada task 3.3–3.6.

use crate::error::AppError;
use crate::models::{Kegiatan, Status};
use crate::store;
use crate::validasi::{validasi_judul, validasi_status, validasi_tanggal};
use std::path::PathBuf;

use crate::{Cli, Commands};

/// Dispatch subcommand dari CLI ke fungsi per perintah.
pub fn jalankan(cli: &Cli) -> Result<(), AppError> {
    let path: PathBuf = store::path_data_default();
    match &cli.command {
        Commands::Tambah {
            judul,
            tanggal,
            lokasi,
            pj,
            catatan,
            status,
        } => tambah(
            judul,
            tanggal,
            lokasi.as_deref(),
            pj.as_deref(),
            catatan.as_deref(),
            status.as_deref(),
            &path,
        ),
        Commands::Lihat { id } => lihat(id.as_deref(), &path),
        Commands::Ubah {
            id,
            judul,
            tanggal,
            lokasi,
            pj,
            catatan,
            status,
        } => ubah(
            id,
            judul.as_deref(),
            tanggal.as_deref(),
            lokasi.as_deref(),
            pj.as_deref(),
            catatan.as_deref(),
            status.as_deref(),
            &path,
        ),
        Commands::Hapus { id } => hapus(id, &path),
        #[allow(unreachable_patterns)]
        Commands::Serve {} => {
            // Ditangani di `main` (butuh async runtime); tidak tercapai dari sini.
            unreachable!("serve ditangani di main sebelum memanggil commands::jalankan")
        }
    }
}

/// Tambah kegiatan baru (Requirements 1.1–1.3).
#[allow(clippy::too_many_arguments)]
fn tambah(
    judul: &str,
    tanggal: &str,
    lokasi: Option<&str>,
    pj: Option<&str>,
    catatan: Option<&str>,
    status: Option<&str>,
    path: &std::path::Path,
) -> Result<(), AppError> {
    // Requirement 1.2: judul wajib, tidak boleh kosong setelah trim.
    let judul_bersih = validasi_judul(judul)?;

    // Requirement 1.3: tanggal harus berformat "YYYY-MM-DD HH:MM".
    let tanggal_bersih = validasi_tanggal(tanggal)?;

    // Status: parse bila diberikan; default terjadwal (Requirements 1.1, 3.3).
    let status = validasi_status(status)?.unwrap_or(Status::Terjadwal);

    // Requirement 6.1/6.2: ID unik UUID v4.
    let kegiatan_baru = Kegiatan {
        id: uuid::Uuid::new_v4().to_string(),
        judul: judul_bersih.to_string(),
        tanggal_waktu: tanggal_bersih.to_string(),
        lokasi: lokasi.unwrap_or_default().to_string(),
        penanggung_jawab: pj.unwrap_or_default().to_string(),
        catatan: catatan.unwrap_or_default().to_string(),
        status,
    };

    let mut daftar = store::muat_semua(path)?;
    daftar.push(kegiatan_baru.clone());
    store::simpan_semua(path, &daftar)?;

    // Requirement 1.1: konfirmasi tampilan.
    println!(
        "Kegiatan ditambahkan: {} — {} ({})",
        kegiatan_baru.id, kegiatan_baru.judul, kegiatan_baru.tanggal_waktu
    );
    Ok(())
}

/// Lihat semua kegiatan atau satu kegiatan (Requirements 2.1–2.3).
fn lihat(id: Option<&str>, path: &std::path::Path) -> Result<(), AppError> {
    let daftar = store::muat_semua(path)?;

    match id {
        // Requirements 2.1, 2.2: tanpa --id → daftar semua / pesan kosong.
        None => {
            if daftar.is_empty() {
                println!("Belum ada kegiatan yang tercatat.");
            } else {
                tampilkan_tabel(&daftar);
            }
            Ok(())
        }
        // Requirement 2.3: detail satu kegiatan berdasarkan ID.
        Some(id_cari) => {
            let kegiatan = cari_berdasarkan_id(&daftar, id_cari)?;
            tampilkan_detail(kegiatan);
            Ok(())
        }
    }
}

/// Cari kegiatan: ID persis, atau prefiks unik.
///
/// - Cocok persis (walau prefiks juga cocok di kegiatan lain) → kembalikan.
/// - Prefiks cocok di >1 kegiatan → error ambigu.
/// - Nol cocok → `AppError::kegiatan_tidak_ditemukan` (Requirement 2.3).
fn cari_berdasarkan_id<'a>(daftar: &'a [Kegiatan], id: &str) -> Result<&'a Kegiatan, AppError> {
    if let Some(k) = daftar.iter().find(|k| k.id == id) {
        return Ok(k);
    }
    let kandidat: Vec<&Kegiatan> = daftar
        .iter()
        .filter(|k| k.id.starts_with(id) && !id.is_empty())
        .collect();
    match kandidat.as_slice() {
        [] => Err(AppError::kegiatan_tidak_ditemukan(id)),
        [satu] => Ok(satu),
        banyak => Err(AppError::InputTidakValid(format!(
            "ID ambigu: '{}' cocok dengan {} kegiatan ({})",
            id,
            banyak.len(),
            banyak
                .iter()
                .map(|k| k.id.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
    }
}

/// Tampilkan ID terpotong: 8 karakter pertama + "…".
fn id_pendek(id: &str) -> String {
    if id.chars().count() > 8 {
        let potong: String = id.chars().take(8).collect();
        format!("{}…", potong)
    } else {
        id.to_string()
    }
}

/// Requirement 2.1: tabel semua kegiatan, lebar kolom dinamis.
fn tampilkan_tabel(daftar: &[Kegiatan]) {
    struct Kolom {
        header: &'static str,
        sel: fn(&Kegiatan) -> String,
    }

    let kolom = [
        Kolom {
            header: "ID",
            sel: |k: &Kegiatan| id_pendek(&k.id),
        },
        Kolom {
            header: "Judul",
            sel: |k: &Kegiatan| k.judul.clone(),
        },
        Kolom {
            header: "Tanggal",
            sel: |k: &Kegiatan| k.tanggal_waktu.clone(),
        },
        Kolom {
            header: "Lokasi",
            sel: |k: &Kegiatan| {
                if k.lokasi.is_empty() {
                    "-".to_string()
                } else {
                    k.lokasi.clone()
                }
            },
        },
        Kolom {
            header: "PJ",
            sel: |k: &Kegiatan| {
                if k.penanggung_jawab.is_empty() {
                    "-".to_string()
                } else {
                    k.penanggung_jawab.clone()
                }
            },
        },
        Kolom {
            header: "Status",
            sel: |k: &Kegiatan| k.status.to_string(),
        },
    ];

    // Lebar tiap kolom = max(panjang header, panjang isi terpanjang).
    let lebar: Vec<usize> = kolom
        .iter()
        .map(|kol| {
            let maks_isi = daftar
                .iter()
                .map(|k| (kol.sel)(k).chars().count())
                .max()
                .unwrap_or(0);
            kol.header.chars().count().max(maks_isi)
        })
        .collect();

    let baris = |sel_isi: Vec<String>| -> String {
        sel_isi
            .into_iter()
            .zip(&lebar)
            .map(|(isi, &w)| format!("{:<width$}", isi, width = w))
            .collect::<Vec<_>>()
            .join("  ")
    };

    let header = baris(kolom.iter().map(|k| k.header.to_string()).collect());
    let pemisah: Vec<String> = lebar.iter().map(|&w| "-".repeat(w)).collect();
    let pemisah = pemisah.join("  ");

    println!("{}", header);
    println!("{}", pemisah);
    for k in daftar {
        let isi: Vec<String> = kolom.iter().map(|kol| (kol.sel)(k)).collect();
        println!("{}", baris(isi));
    }
}

/// Requirement 2.3: detail lengkap satu kegiatan.
fn tampilkan_detail(k: &Kegiatan) {
    let kosong = "(kosong)";
    println!("ID                 : {}", k.id);
    println!("Judul              : {}", k.judul);
    println!("Tanggal & Waktu    : {}", k.tanggal_waktu);
    println!("Lokasi             : {}", tampil_atau(&k.lokasi, kosong));
    println!("Penanggung Jawab   : {}", tampil_atau(&k.penanggung_jawab, kosong));
    println!("Catatan            : {}", tampil_atau(&k.catatan, kosong));
    println!("Status             : {}", k.status);
}

fn tampil_atau<'a>(isi: &'a str, fallback: &'a str) -> &'a str {
    if isi.trim().is_empty() {
        fallback
    } else {
        isi
    }
}

/// Ubah kegiatan berdasarkan ID (Requirements 3.1–3.3).
///
/// - Cari per ID (persis atau prefiks unik) via `cari_berdasarkan_id`;
///   tidak ditemukan → `kegiatan_tidak_ditemukan`, data lain tak tersentuh (3.2).
/// - Validasi SEMUA input sebelum menyimpan: judul baru (jika diberikan) tidak
///   boleh kosong; tanggal baru format ketat; status via `Status::from_str` (3.3).
/// - Hanya field yang diberikan (Option is_some) yang diperbarui.
/// - Tampilkan detail versi terbaru (3.1).
#[allow(clippy::too_many_arguments)]
fn ubah(
    id: &str,
    judul: Option<&str>,
    tanggal: Option<&str>,
    lokasi: Option<&str>,
    pj: Option<&str>,
    catatan: Option<&str>,
    status: Option<&str>,
    path: &std::path::Path,
) -> Result<(), AppError> {
    // Requirement 3.2: cari kegiatan; ID unik jadi bisa dipetakan ke indeks.
    let mut daftar = store::muat_semua(path)?;
    let ditemukan = cari_berdasarkan_id(&daftar, id)?;
    let id_penuh = ditemukan.id.clone();
    let idx = daftar
        .iter()
        .position(|k| k.id == id_penuh)
        .expect("ID unik pasti ditemukan");

    // Validasi semua input SEBELUM mutasi/simpan (Requirements 3.2, 3.3).
    let judul_baru = judul.map(validasi_judul).transpose()?;
    let tanggal_baru = tanggal.map(validasi_tanggal).transpose()?;
    let status_baru = validasi_status(status)?;

    // Requirement 3.1: perbarui hanya field yang diberikan.
    let k = &mut daftar[idx];
    if let Some(j) = judul_baru {
        k.judul = j;
    }
    if let Some(t) = tanggal_baru {
        k.tanggal_waktu = t;
    }
    if let Some(l) = lokasi {
        k.lokasi = l.to_string();
    }
    if let Some(p) = pj {
        k.penanggung_jawab = p.to_string();
    }
    if let Some(c) = catatan {
        k.catatan = c.to_string();
    }
    if let Some(s) = status_baru {
        k.status = s;
    }

    store::simpan_semua(path, &daftar)?;

    // Requirement 3.1: tampilkan versi terbaru.
    println!("Kegiatan diperbarui:");
    tampilkan_detail(&daftar[idx]);
    Ok(())
}

/// Hapus kegiatan berdasarkan ID, dengan konfirmasi interaktif y/n
/// via stdin (Requirements 4.1–4.3).
fn hapus(id: &str, path: &std::path::Path) -> Result<(), AppError> {
    hapus_interaktif(id, path)
}

/// Alur runtime: tampilkan detail kegiatan, lalu prompt y/n dari stdin.
fn hapus_interaktif(id: &str, path: &std::path::Path) -> Result<(), AppError> {
    let daftar = store::muat_semua(path)?;
    let ditemukan = cari_berdasarkan_id(&daftar, id)?;
    let id_penuh = ditemukan.id.clone();

    // Tampilkan detail kegiatan yang akan dihapus.
    println!("Kegiatan yang akan dihapus:");
    tampilkan_detail(ditemukan);

    // Prompt konfirmasi: ulang maksimal 3x untuk jawaban tidak dikenali,
    // setelah itu batal otomatis.
    let keputusan = minta_konfirmasi_hapus();
    hapus_dengan_keputusan(&id_penuh, keputusan, path)
}

/// Baca jawaban y/n dari stdin. Ya: "y", "t", "ya". Tidak: "n".
/// Jawaban lain diminta ulang maksimal 3x; setelah itu batal otomatis.
fn minta_konfirmasi_hapus() -> bool {
    use std::io::{self, BufRead, Write};

    let stdin = io::stdin();
    let mut sisa_coba = 3;
    while sisa_coba > 0 {
        print!("Hapus kegiatan ini? (y/n): ");
        let _ = io::stdout().flush();

        let mut jawab = String::new();
        if stdin.lock().read_line(&mut jawab).unwrap_or(0) == 0 {
            // EOF (mis. stdin ditutup) → batal.
            eprintln!("Penghapusan dibatalkan.");
            return false;
        }
        let j = jawab.trim().to_lowercase();
        match j.as_str() {
            "y" | "t" | "ya" => return true,
            "n" => return false,
            _ => {
                sisa_coba -= 1;
                if sisa_coba > 0 {
                    println!("Jawaban tidak dikenali. Ketik y (ya) atau n (tidak).");
                }
            }
        }
    }
    println!("Jawaban tidak dikenali berulang. Penghapusan dibatalkan.");
    false
}

/// Logika inti hapus tanpa stdin: `keputusan` = true hapus, false pertahankan.
fn hapus_dengan_keputusan(
    id: &str,
    keputusan: bool,
    path: &std::path::Path,
) -> Result<(), AppError> {
    let mut daftar = store::muat_semua(path)?;
    let ditemukan = cari_berdasarkan_id(&daftar, id)?;
    let id_penuh = ditemukan.id.clone();

    if !keputusan {
        // Requirement 4.3: pertahankan tanpa perubahan.
        println!("Penghapusan dibatalkan.");
        return Ok(());
    }

    // Requirement 4.1: hapus dan simpan.
    daftar.retain(|k| k.id != id_penuh);
    store::simpan_semua(path, &daftar)?;
    println!("Kegiatan dihapus: {}", id_penuh);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store;
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    /// Direktori sementara unik per pemanggilan test.
    fn tempdir(nama: &str) -> PathBuf {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir()
            .join("jadwal-kegiatan-cmd-tests")
            .join(format!("{}-{}-{}", nama, std::process::id(), n));
        fs::create_dir_all(&dir).expect("gagal membuat direktori temp");
        dir
    }

    // Requirement 1.1/6.1: tambah valid → tersimpan dengan UUID v4, status default terjadwal.
    #[test]
    fn tambah_valid_menyimpan_kegiatan_baru() {
        let dir = tempdir("tambah-valid");
        let path = dir.join("data").join("jadwal.json");

        tambah(
            "Rapat Bulanan",
            "2026-12-15 09:00",
            Some("Ruang A"),
            Some("Budi"),
            Some("tes"),
            None,
            &path,
        )
        .expect("tambah harus sukses");

        let daftar = store::muat_semua(&path).expect("muat harus sukses");
        assert_eq!(daftar.len(), 1);
        let k = &daftar[0];
        assert_eq!(k.judul, "Rapat Bulanan");
        assert_eq!(k.tanggal_waktu, "2026-12-15 09:00");
        assert_eq!(k.lokasi, "Ruang A");
        assert_eq!(k.penanggung_jawab, "Budi");
        assert_eq!(k.catatan, "tes");
        assert_eq!(k.status, crate::models::Status::Terjadwal);
        // UUID v4: versi nibble 4.
        assert_eq!(k.id.as_bytes().get(14), Some(&b'4'));
        assert_eq!(k.id.matches('-').count(), 4, "UUID harus punya 5 segmen");
    }

    // Requirement 1.2: judul kosong / spasi → error field kosong, tidak menulis file.
    #[test]
    fn tambah_judul_kosong_ditolak() {
        let dir = tempdir("judul-kosong");
        let path = dir.join("data").join("jadwal.json");
        for judul in ["", "   ", "\t\n"] {
            let err = tambah(judul, "2026-12-15 09:00", None, None, None, None, &path)
                .expect_err("judul kosong harus error");
            match err {
                AppError::InputTidakValid(pesan) => {
                    assert!(pesan.to_lowercase().contains("judul"), "pesan: {}", pesan);
                }
                lain => panic!("harusnya InputTidakValid, dapat: {:?}", lain),
            }
        }
        assert!(!path.exists(), "tidak boleh ada file data tertulis");
    }

    // Requirement 1.3: format tanggal salah → error menyebut format, tidak menulis file.
    #[test]
    fn tambah_format_tanggal_salah_ditolak() {
        let dir = tempdir("tanggal-salah");
        let path = dir.join("data").join("jadwal.json");
        for tanggal in ["besok", "15-12-2026 09:00", "2026-12-15", "2026-12-15 9:00", "2026-13-45 09:00"] {
            let err = tambah("Rapat", tanggal, None, None, None, None, &path)
                .expect_err("tanggal salah harus error");
            match err {
                AppError::InputTidakValid(pesan) => {
                    assert!(pesan.contains("YYYY-MM-DD HH:MM"), "pesan: {}", pesan);
                }
                lain => panic!("harusnya InputTidakValid, dapat: {:?}", lain),
            }
        }
        assert!(!path.exists(), "tidak boleh ada file data tertulis");
    }

    // Requirement 3.3: status tidak valid ditolak; status sah diterima.
    #[test]
    fn tambah_status_valid_dan_tidak_valid() {
        let dir = tempdir("status");
        let path_ok = dir.join("ok.json");
        tambah(
            "Kegiatan",
            "2026-01-01 10:00",
            None,
            None,
            None,
            Some("selesai"),
            &path_ok,
        )
        .expect("status selesai harus diterima");
        let daftar = store::muat_semua(&path_ok).unwrap();
        assert_eq!(daftar[0].status, crate::models::Status::Selesai);

        let path_err = dir.join("err.json");
        let err = tambah(
            "Kegiatan",
            "2026-01-01 10:00",
            None,
            None,
            None,
            Some("batal"),
            &path_err,
        )
        .expect_err("status batal harus error");
        let pesan = err.to_string();
        assert!(pesan.contains("terjadwal, selesai, dibatalkan"), "pesan: {}", pesan);
        assert!(!path_err.exists());
    }

    // Requirement 6.2: menambah dua kali menghasilkan ID berbeda.
    #[test]
    fn tambah_dua_kali_id_unik() {
        let dir = tempdir("id-unik");
        let path = dir.join("data").join("jadwal.json");
        tambah("A", "2026-01-01 10:00", None, None, None, None, &path).unwrap();
        tambah("B", "2026-01-02 11:00", None, None, None, None, &path).unwrap();
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 2);
        assert_ne!(daftar[0].id, daftar[1].id);
    }
    // ===== Tests untuk `lihat` (Requirements 2.1–2.3, task 3.4) =====

    fn kegiatan_contoh(id: &str, judul: &str) -> Kegiatan {
        Kegiatan {
            id: id.to_string(),
            judul: judul.to_string(),
            tanggal_waktu: "2026-12-15 09:00".to_string(),
            lokasi: "Ruang A".to_string(),
            penanggung_jawab: "Budi".to_string(),
            catatan: "bawa notulensi".to_string(),
            status: Status::Terjadwal,
        }
    }

    // Requirement 2.2: daftar kosong → Ok, tidak error, tidak membuat file.
    #[test]
    fn lihat_daftar_kosong_ok() {
        let dir = tempdir("lihat-kosong");
        let path = dir.join("data").join("jadwal.json");
        lihat(None, &path).expect("lihat dengan daftar kosong harus Ok");
        assert!(!path.exists(), "lihat tidak boleh menulis file");
    }

    // Requirement 2.1: daftar berisi → Ok (tabel ditampilkan ke stdout).
    #[test]
    fn lihat_daftar_berisi_ok() {
        let dir = tempdir("lihat-berisi");
        let path = dir.join("data").join("jadwal.json");
        tambah("Rapat A", "2026-12-15 09:00", Some("Ruang A"), Some("Budi"), None, None, &path).unwrap();
        tambah("Rapat B", "2026-12-16 10:00", None, None, None, None, &path).unwrap();
        lihat(None, &path).expect("lihat dengan daftar berisi harus Ok");
    }

    // Requirement 2.3: detail per ID ditemukan (persis dan prefiks unik).
    #[test]
    fn lihat_detail_ditemukan_persis_dan_prefiks() {
        let dir = tempdir("lihat-detail");
        let path = dir.join("data").join("jadwal.json");
        tambah("Rapat Bulanan", "2026-12-15 09:00", Some("Ruang A"), Some("Budi"), Some("tes"), None, &path).unwrap();
        let daftar = store::muat_semua(&path).unwrap();
        let id = daftar[0].id.clone();

        lihat(Some(&id), &path).expect("detail per ID persis harus Ok");
        lihat(Some(&id[..6]), &path).expect("detail per prefiks unik harus Ok");
    }

    // Requirement 2.3: ID tidak ditemukan → TidakDitemukan dengan ID di pesan.
    #[test]
    fn lihat_id_tidak_ditemukan() {
        let dir = tempdir("lihat-tidak-ada");
        let path = dir.join("data").join("jadwal.json");
        tambah("Rapat", "2026-12-15 09:00", None, None, None, None, &path).unwrap();

        let err = lihat(Some("tidakada"), &path).expect_err("ID tidak ada harus error");
        match err {
            AppError::TidakDitemukan(ref id) => assert_eq!(id, "tidakada"),
            lain => panic!("harusnya TidakDitemukan, dapat: {:?}", lain),
        }
        assert!(err.to_string().contains("tidakada"));
    }

    // Prefiks ambigu (lebih dari satu cocok) → error ambigu.
    #[test]
    fn lihat_prefiks_ambigu_error() {
        let dir = tempdir("lihat-ambigu");
        let path = dir.join("data").join("jadwal.json");
        let daftar = vec![
            kegiatan_contoh("abcd1111-0000-0000-0000-000000000001", "Rapat 1"),
            kegiatan_contoh("abcd2222-0000-0000-0000-000000000002", "Rapat 2"),
        ];
        store::simpan_semua(&path, &daftar).unwrap();

        let err = lihat(Some("abcd"), &path).expect_err("prefiks ambigu harus error");
        match err {
            AppError::InputTidakValid(pesan) => {
                assert!(pesan.to_lowercase().contains("ambigu"), "pesan: {}", pesan);
            }
            lain => panic!("harusnya InputTidakValid, dapat: {:?}", lain),
        }
    }

    // ===== Tests untuk `ubah` (Requirements 3.1–3.3, task 3.5) =====

    /// Buat file data berisi 2 kegiatan contoh, kembalikan (path, id pertama).
    fn siapkan_data_ubah(nama: &str) -> (PathBuf, String, String) {
        let dir = tempdir(nama);
        let path = dir.join("data").join("jadwal.json");
        let daftar = vec![
            kegiatan_contoh("aaaa1111-0000-0000-0000-000000000001", "Rapat 1"),
            kegiatan_contoh("bbbb2222-0000-0000-0000-000000000002", "Rapat 2"),
        ];
        store::simpan_semua(&path, &daftar).unwrap();
        (
            path,
            daftar[0].id.clone(),
            daftar[1].id.clone(),
        )
    }

    // Requirement 3.1: ubah satu field (lokasi) → hanya lokasi berubah,
    // field lain dan kegiatan lain tidak terpengaruh.
    #[test]
    fn ubah_satu_field_field_lain_tetap() {
        let (path, id, id_lain) = siapkan_data_ubah("ubah-lokasi");
        ubah(&id, None, None, Some("Ruang B"), None, None, None, &path)
            .expect("ubah lokasi harus sukses");

        let daftar = store::muat_semua(&path).unwrap();
        let k = daftar.iter().find(|k| k.id == id).unwrap();
        assert_eq!(k.lokasi, "Ruang B", "lokasi harus berubah");
        // Field lain tidak berubah.
        assert_eq!(k.judul, "Rapat 1");
        assert_eq!(k.tanggal_waktu, "2026-12-15 09:00");
        assert_eq!(k.penanggung_jawab, "Budi");
        assert_eq!(k.catatan, "bawa notulensi");
        assert_eq!(k.status, Status::Terjadwal);
        // Kegiatan lain tidak tersentuh.
        let lain = daftar.iter().find(|k| k.id == id_lain).unwrap();
        assert_eq!(lain.lokasi, "Ruang A");
        assert_eq!(lain.judul, "Rapat 2");
    }

    // Requirement 3.1: ubah beberapa field sekaligus.
    #[test]
    fn ubah_banyak_field_sekaligus() {
        let (path, id, _) = siapkan_data_ubah("ubah-banyak");
        ubah(
            &id,
            Some("Rapat Baru"),
            Some("2027-01-20 14:30"),
            Some("Aula"),
            Some("Sinta"),
            Some("baru"),
            Some("selesai"),
            &path,
        )
        .expect("ubah banyak field harus sukses");

        let daftar = store::muat_semua(&path).unwrap();
        let k = daftar.iter().find(|k| k.id == id).unwrap();
        assert_eq!(k.judul, "Rapat Baru");
        assert_eq!(k.tanggal_waktu, "2027-01-20 14:30");
        assert_eq!(k.lokasi, "Aula");
        assert_eq!(k.penanggung_jawab, "Sinta");
        assert_eq!(k.catatan, "baru");
        assert_eq!(k.status, Status::Selesai);
    }

    // Prefiks unik juga bisa dipakai untuk mencari.
    #[test]
    fn ubah_prefiks_unik_berhasil() {
        let (path, id, _) = siapkan_data_ubah("ubah-prefiks");
        ubah(&id[..8], None, None, Some("Online"), None, None, None, &path)
            .expect("ubah via prefiks unik harus sukses");
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar[0].lokasi, "Online");
    }

    // Requirement 3.2: ID tidak ditemukan → TidakDitemukan, file tidak berubah.
    #[test]
    fn ubah_id_tidak_ditemukan_file_tidak_berubah() {
        let (path, id, id_lain) = siapkan_data_ubah("ubah-tidak-ada");
        let err = ubah("tidakada", Some("X"), None, None, None, None, None, &path)
            .expect_err("ID tidak ada harus error");
        match err {
            AppError::TidakDitemukan(ref i) => assert_eq!(i, "tidakada"),
            lain => panic!("harusnya TidakDitemukan, dapat: {:?}", lain),
        }
        // Data tidak berubah sama sekali.
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 2);
        let k = daftar.iter().find(|k| k.id == id).unwrap();
        assert_eq!(k.judul, "Rapat 1");
        assert!(daftar.iter().any(|k| k.id == id_lain));
    }

    // Requirement 3.3: status tidak valid ditolak, file tidak berubah.
    #[test]
    fn ubah_status_tidak_valid_ditolak() {
        let (path, id, _) = siapkan_data_ubah("ubah-status-salah");
        for s in ["batal", "proses", ""] {
            let err = ubah(&id, None, None, None, None, None, Some(s), &path)
                .expect_err("status tidak valid harus error");
            let pesan = err.to_string();
            assert!(pesan.contains("terjadwal, selesai, dibatalkan"), "pesan: {}", pesan);
        }
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar[0].status, Status::Terjadwal, "status tidak boleh berubah");
    }

    // Requirement 3.2: judul baru kosong ditolak, file tidak berubah.
    #[test]
    fn ubah_judul_kosong_ditolak() {
        let (path, id, _) = siapkan_data_ubah("ubah-judul-kosong");
        for j in ["", "   "] {
            let err = ubah(&id, Some(j), None, None, None, None, None, &path)
                .expect_err("judul kosong harus error");
            match err {
                AppError::InputTidakValid(pesan) => {
                    assert!(pesan.to_lowercase().contains("judul"), "pesan: {}", pesan);
                }
                lain => panic!("harusnya InputTidakValid, dapat: {:?}", lain),
            }
        }
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar[0].judul, "Rapat 1");
    }

    // Requirement 3.2: tanggal baru salah format ditolak, file tidak berubah.
    #[test]
    fn ubah_tanggal_salah_ditolak() {
        let (path, id, _) = siapkan_data_ubah("ubah-tanggal-salah");
        for t in ["besok", "15-12-2026 09:00", "2026-12-15", "2026-12-15 9:00"] {
            let err = ubah(&id, None, Some(t), None, None, None, None, &path)
                .expect_err("tanggal salah harus error");
            match err {
                AppError::InputTidakValid(pesan) => {
                    assert!(pesan.contains("YYYY-MM-DD HH:MM"), "pesan: {}", pesan);
                }
                lain => panic!("harusnya InputTidakValid, dapat: {:?}", lain),
            }
        }
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar[0].tanggal_waktu, "2026-12-15 09:00");
    }

    // ===== Tests untuk `hapus` (Requirements 4.1–4.3, task 3.6) =====

    /// Buat file data berisi 2 kegiatan, kembalikan (path, id pertama, id kedua).
    fn siapkan_data_hapus(nama: &str) -> (PathBuf, String, String) {
        let dir = tempdir(nama);
        let path = dir.join("data").join("jadwal.json");
        let daftar = vec![
            kegiatan_contoh("aaaa1111-0000-0000-0000-000000000001", "Rapat 1"),
            kegiatan_contoh("bbbb2222-0000-0000-0000-000000000002", "Rapat 2"),
        ];
        store::simpan_semua(&path, &daftar).unwrap();
        (path, daftar[0].id.clone(), daftar[1].id.clone())
    }

    // Requirement 4.1: keputusan ya → kegiatan hilang, kegiatan lain tetap.
    #[test]
    fn hapus_keputusan_ya_kegiatan_hilang_lain_tetap() {
        let (path, id, id_lain) = siapkan_data_hapus("hapus-ya");
        hapus_dengan_keputusan(&id, true, &path).expect("hapus dengan keputusan ya harus sukses");

        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 1, "hanya 1 kegiatan tersisa");
        assert!(!daftar.iter().any(|k| k.id == id), "kegiatan target hilang");
        assert!(daftar.iter().any(|k| k.id == id_lain), "kegiatan lain tetap ada");
        assert_eq!(daftar[0].judul, "Rapat 2");
    }

    // Requirement 4.3: keputusan tidak → file tidak berubah.
    #[test]
    fn hapus_keputusan_tidak_file_tidak_berubah() {
        let (path, id, id_lain) = siapkan_data_hapus("hapus-tidak");
        hapus_dengan_keputusan(&id, false, &path)
            .expect("hapus dengan keputusan tidak harus sukses (tanpa mutasi)");

        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 2, "tidak ada kegiatan yang hilang");
        assert!(daftar.iter().any(|k| k.id == id));
        assert!(daftar.iter().any(|k| k.id == id_lain));
    }

    // Requirement 4.2: ID tidak ditemukan → error, file tidak berubah.
    #[test]
    fn hapus_id_tidak_ditemukan_error() {
        let (path, id, _) = siapkan_data_hapus("hapus-tidak-ada");
        let err = hapus_dengan_keputusan("tidakada", true, &path)
            .expect_err("ID tidak ada harus error");
        match err {
            AppError::TidakDitemukan(ref i) => assert_eq!(i, "tidakada"),
            lain => panic!("harusnya TidakDitemukan, dapat: {:?}", lain),
        }
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 2, "data tidak boleh berubah");
        assert!(daftar.iter().any(|k| k.id == id));
    }

    // Prefiks unik juga bisa dipakai untuk menghapus.
    #[test]
    fn hapus_prefiks_unik_berhasil() {
        let (path, id, _) = siapkan_data_hapus("hapus-prefiks");
        hapus_dengan_keputusan(&id[..8], true, &path)
            .expect("hapus via prefiks unik harus sukses");
        let daftar = store::muat_semua(&path).unwrap();
        assert_eq!(daftar.len(), 1);
        assert!(!daftar.iter().any(|k| k.id == id));
    }
}
