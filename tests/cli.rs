//! Integration tests end-to-end CLI `jadwal-kegiatan` (task 4.1).
//!
//! Setiap test berjalan di direktori kerja sementara sendiri sehingga
//! file `data/jadwal.json` saling terisolasi. Binary diuji via
//! `assert_cmd` + `predicates`.
//!
//! Requirements: 1.1–1.3, 2.1–2.3, 3.1–3.3, 4.1–4.3.

use assert_cmd::Command;
use predicates::prelude::*;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// Direktori kerja sementara unik per test (tanpa crate tempfile).
fn tempdir(nama: &str) -> PathBuf {
    static COUNTER: AtomicU32 = AtomicU32::new(0);
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir()
        .join("jadwal-kegiatan-cli-tests")
        .join(format!("{}-{}-{}", nama, std::process::id(), n));
    fs::create_dir_all(&dir).expect("gagal membuat direktori temp");
    dir
}

/// Command baru dengan cwd = direktori temp test ini.
fn cli(nama: &str) -> (Command, PathBuf) {
    let dir = tempdir(nama);
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir);
    (cmd, dir)
}

/// Baca file data JSON di direktori kerja sebagai array nilai.
fn baca_data(dir: &Path) -> Vec<serde_json::Value> {
    let path = dir.join("data").join("jadwal.json");
    assert!(path.exists(), "file data harus ada: {}", path.display());
    let isi = fs::read_to_string(&path).expect("gagal membaca file data");
    serde_json::from_str(&isi).expect("file data harus JSON valid")
}

/// Baca isi mentah file data (jika ada) untuk cek "tidak berubah".
fn isi_data(dir: &Path) -> Option<String> {
    let path = dir.join("data").join("jadwal.json");
    fs::read_to_string(path).ok()
}

/// Ambil ID kegiatan pertama dari file data.
fn id_pertama(dir: &Path) -> String {
    let daftar = baca_data(dir);
    assert!(!daftar.is_empty(), "harus ada minimal 1 kegiatan");
    daftar[0]["id"].as_str().expect("id harus string").to_string()
}

/// Tambah satu kegiatan contoh, kembalikan (Command-context dir, id).
fn tambah_contoh(nama: &str, judul: &str) -> (PathBuf, String) {
    let (mut cmd, dir) = cli(nama);
    cmd.args([
        "tambah",
        "--judul", judul,
        "--tanggal", "2026-12-15 09:00",
        "--lokasi", "Ruang Rapat A",
        "--pj", "Budi",
        "--catatan", "bawa notulensi",
    ])
    .assert()
    .success();
    let id = id_pertama(&dir);
    (dir, id)
}

// 1. Requirement 1.1: tambah lengkap → sukses, data tersimpan benar.
#[test]
fn tambah_valid() {
    let (mut cmd, dir) = cli("tambah-valid");
    cmd.args([
        "tambah",
        "--judul", "Rapat Bulanan",
        "--tanggal", "2026-12-15 09:00",
        "--lokasi", "Ruang Rapat A",
        "--pj", "Budi",
        "--catatan", "bawa notulensi bulan lalu",
    ])
    .assert()
    .success()
    .stdout(predicate::str::contains("Kegiatan ditambahkan"));

    let daftar = baca_data(&dir);
    assert_eq!(daftar.len(), 1, "tepat satu kegiatan tersimpan");
    let k = &daftar[0];
    assert_eq!(k["judul"], "Rapat Bulanan");
    assert_eq!(k["tanggal_waktu"], "2026-12-15 09:00");
    assert_eq!(k["lokasi"], "Ruang Rapat A");
    assert_eq!(k["penanggung_jawab"], "Budi");
    assert_eq!(k["catatan"], "bawa notulensi bulan lalu");
    assert_eq!(k["status"], "terjadwal");
    // ID UUID v4: 36 karakter, versi 4.
    let id = k["id"].as_str().unwrap();
    assert_eq!(id.len(), 36);
    assert_eq!(&id[14..15], "4");
}

// 2. Requirement 1.2: tanpa --judul → clap error.
#[test]
fn tambah_tanpa_judul() {
    let (mut cmd, _dir) = cli("tambah-tanpa-judul");
    cmd.args(["tambah", "--tanggal", "2026-12-15 09:00"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("--judul"));
}

// 3. Requirement 1.2: judul kosong (spasi) → ditolak aplikasi.
#[test]
fn tambah_judul_kosong() {
    let (mut cmd, dir) = cli("tambah-judul-kosong");
    cmd.args([
        "tambah",
        "--judul", "   ",
        "--tanggal", "2026-12-15 09:00",
    ])
    .assert()
    .failure()
    .stderr(predicate::str::contains("Judul"));

    assert!(isi_data(&dir).is_none(), "tidak boleh ada file data tertulis");
}

// 4. Requirement 1.3: format tanggal salah → pesan format diharapkan.
#[test]
fn tambah_tanggal_salah() {
    for salah in ["besok", "15-12-2026 09:00", "2026-12-15", "2026-12-15 9:00"] {
        let (mut cmd, dir) = cli(&format!("tanggal-salah-{}", salah.len()));
        cmd.args(["tambah", "--judul", "Rapat", "--tanggal", salah])
            .assert()
            .failure()
            .stderr(predicate::str::contains("YYYY-MM-DD HH:MM"));
        assert!(isi_data(&dir).is_none(), "tidak boleh ada file data tertulis");
    }
}

// 5. Requirement 2.2: daftar kosong → pesan, exit 0.
#[test]
fn lihat_kosong() {
    let (mut cmd, _dir) = cli("lihat-kosong");
    cmd.args(["lihat"])
        .assert()
        .success()
        .stdout(predicate::str::contains("Belum ada kegiatan"));
}

// 6. Requirement 2.1: daftar berisi → tabel memuat semua kolom.
#[test]
fn lihat_isi() {
    let (mut cmd, dir) = cli("lihat-isi");
    let mut t1 = Command::cargo_bin("jadwal-kegiatan").unwrap();
    t1.current_dir(&dir)
        .args([
            "tambah",
            "--judul", "Rapat Pleno",
            "--tanggal", "2026-12-15 09:00",
            "--lokasi", "Aula Utama",
            "--pj", "Sinta",
        ])
        .assert()
        .success();
    let mut t2 = Command::cargo_bin("jadwal-kegiatan").unwrap();
    t2.current_dir(&dir)
        .args([
            "tambah",
            "--judul", "Kerja Bakti",
            "--tanggal", "2026-12-20 07:00",
            "--lokasi", "Halaman Kantor",
            "--pj", "Ari",
        ])
        .assert()
        .success();

    cmd.args(["lihat"]).assert().success().stdout(
        predicate::str::contains("Rapat Pleno")
            .and(predicate::str::contains("Kerja Bakti"))
            .and(predicate::str::contains("2026-12-15 09:00"))
            .and(predicate::str::contains("2026-12-20 07:00"))
            .and(predicate::str::contains("Aula Utama"))
            .and(predicate::str::contains("Halaman Kantor"))
            .and(predicate::str::contains("Sinta"))
            .and(predicate::str::contains("Ari"))
            .and(predicate::str::contains("terjadwal")),
    );
}

// 7. Requirement 2.3: detail per ID menampilkan semua field.
#[test]
fn lihat_detail_id() {
    let (dir, id) = tambah_contoh("lihat-detail", "Rapat Koordinasi");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["lihat", "--id", &id])
        .assert()
        .success()
        .stdout(
            predicate::str::contains(&id)
                .and(predicate::str::contains("Rapat Koordinasi"))
                .and(predicate::str::contains("2026-12-15 09:00"))
                .and(predicate::str::contains("Ruang Rapat A"))
                .and(predicate::str::contains("Budi"))
                .and(predicate::str::contains("bawa notulensi"))
                .and(predicate::str::contains("terjadwal")),
        );
}

// 8. Requirement 3.1: ubah field → tersimpan, pesan konfirmasi.
#[test]
fn ubah_berhasil() {
    let (dir, id) = tambah_contoh("ubah-berhasil", "Rapat Lama");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["ubah", "--id", &id, "--lokasi", "Ruang B", "--status", "selesai"])
        .assert()
        .success()
        .stdout(
            predicate::str::contains("Kegiatan diperbarui")
                .and(predicate::str::contains("Ruang B"))
                .and(predicate::str::contains("selesai")),
        );

    let daftar = baca_data(&dir);
    let k = &daftar[0];
    assert_eq!(k["lokasi"], "Ruang B");
    assert_eq!(k["status"], "selesai");
    // Field lain tidak berubah.
    assert_eq!(k["judul"], "Rapat Lama");
    assert_eq!(k["penanggung_jawab"], "Budi");
}

// 9. Requirement 3.3: status tidak valid → ditolak, file tidak berubah.
#[test]
fn ubah_status_tidak_valid() {
    let (dir, id) = tambah_contoh("ubah-status-salah", "Rapat X");
    let sebelum = isi_data(&dir).expect("data harus ada");

    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["ubah", "--id", &id, "--status", "batal"])
        .assert()
        .failure()
        .stderr(
            predicate::str::contains("Status tidak valid")
                .and(predicate::str::contains("terjadwal, selesai, dibatalkan")),
        );

    assert_eq!(isi_data(&dir).as_deref(), Some(sebelum.as_str()));
}

// 10. Requirement 3.2: ID tidak ada → error, tanpa mengubah data.
#[test]
fn ubah_id_tidak_ada() {
    let (dir, _id) = tambah_contoh("ubah-id-tidak-ada", "Rapat Y");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args([
            "ubah",
            "--id", "00000000-0000-4000-8000-000000000000",
            "--lokasi", "Ruang Z",
        ])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Kegiatan tidak ditemukan"));

    let daftar = baca_data(&dir);
    assert_eq!(daftar.len(), 1, "data tidak boleh berubah");
    assert_eq!(daftar[0]["lokasi"], "Ruang Rapat A");
}

// 11. Requirement 4.1: konfirmasi ya → terhapus, file jadi kosong.
#[test]
fn hapus_ya() {
    let (dir, id) = tambah_contoh("hapus-ya", "Rapat Semester");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["hapus", "--id", &id])
        .write_stdin("y\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Kegiatan dihapus"));

    let isi = isi_data(&dir).expect("file data tetap ada");
    let daftar: Vec<serde_json::Value> = serde_json::from_str(&isi).unwrap();
    assert!(daftar.is_empty(), "semua kegiatan terhapus");
}

// 12. Requirement 4.3: konfirmasi tidak → dibatalkan, data tetap.
#[test]
fn hapus_batal() {
    let (dir, id) = tambah_contoh("hapus-batal", "Rapat Mingguan");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["hapus", "--id", &id])
        .write_stdin("n\n")
        .assert()
        .success()
        .stdout(predicate::str::contains("Penghapusan dibatalkan"));

    let daftar = baca_data(&dir);
    assert_eq!(daftar.len(), 1, "kegiatan tetap ada");
    assert_eq!(daftar[0]["id"], serde_json::json!(id));
}

// 13. Requirement 4.2: hapus ID tidak ada → error.
#[test]
fn hapus_id_tidak_ada() {
    let (dir, _id) = tambah_contoh("hapus-tidak-ada", "Rapat Aman");
    let mut cmd = Command::cargo_bin("jadwal-kegiatan").unwrap();
    cmd.current_dir(&dir)
        .args(["hapus", "--id", "11111111-1111-4111-8111-111111111111"])
        .assert()
        .failure()
        .stderr(predicate::str::contains("Kegiatan tidak ditemukan"));

    let daftar = baca_data(&dir);
    assert_eq!(daftar.len(), 1, "data tidak boleh berubah");
}
