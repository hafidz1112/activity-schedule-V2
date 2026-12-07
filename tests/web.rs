//! Integration test server web `jadwal-kegiatan`.
//!
//! Server dinyalakan di port ephemeral (127.0.0.1:0) per test dengan file
//! JSON temp unik, lalu dipanggil via `reqwest`. Memvalidasi: Requirements
//! 1.2, 2.1, 2.2, 3.1–3.3, 4.1–4.3, 5.1, 5.3, 7.1 (lihat tasks.md 4.1).

use jadwal_kegiatan::handlers::buat_router;
use jadwal_kegiatan::models::Kegiatan;
use jadwal_kegiatan::web::ServerState;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

/// Direktori temp unik per pemanggilan (tanpa crate tempfile).
fn tempdir(nama: &str) -> std::path::PathBuf {
    // Counter unik: nanos sekarang + id proses.
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .subsec_nanos();
    let dir = std::env::temp_dir()
        .join("jadwal-kegiatan-web-tests")
        .join(format!("{}-{}-{}", nama, std::process::id(), nanos));
    std::fs::create_dir_all(&dir).expect("gagal membuat direktori temp");
    dir
}

/// Nyalakan server di port 0 (ephemeral), kembalikan (base_url, path_file).
///
/// JANGAN pakai `web::jalankan_server` (port 3000 tetap, bentrok produksi);
/// bangun `ServerState` + `buat_router` langsung seperti `jalankan_server`.
async fn spawn_server(nama: &str) -> (String, std::path::PathBuf) {
    let dir = tempdir(nama);
    let path = dir.join("jadwal.json");
    let state = Arc::new(ServerState {
        data: Mutex::new(Vec::new()),
        path: path.clone(),
    });
    let app = buat_router(state);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind port 0 harus sukses");
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("serve gagal");
    });
    (format!("http://{}", addr), path)
}

/// POST satu kegiatan valid, kembalikan (id, client, base_url, path).
async fn buat_satu(nama: &str, judul: &str) -> (reqwest::Client, String, String, std::path::PathBuf) {
    let (base, path) = spawn_server(nama).await;
    let client = reqwest::Client::new();
    let resp = client
        .post(format!("{}/api/kegiatan", base))
        .json(&serde_json::json!({
            "judul": judul,
            "tanggal_waktu": "2026-12-15 09:00",
            "lokasi": "Ruang A",
            "penanggung_jawab": "Budi",
            "catatan": "catatan lama"
        }))
        .send()
        .await
        .expect("POST gagal");
    assert_eq!(resp.status(), 201, "POST valid harus 201");
    let body: serde_json::Value = resp.json().await.unwrap();
    let id = body["id"].as_str().unwrap().to_string();
    (client, id, base, path)
}

// Requirement 1.2: halaman / berisi form dan tabel.
#[tokio::test]
async fn halaman_berisi_form() {
    let (base, _path) = spawn_server("halaman").await;
    let resp = reqwest::get(format!("{}/", base)).await.unwrap();
    assert_eq!(resp.status(), 200);
    let teks = resp.text().await.unwrap();
    assert!(teks.contains("form-tambah"), "harus memuat form-tambah");
    assert!(teks.contains("<table"), "harus memuat tabel");
}

// Requirement 2.2: daftar kosong.
#[tokio::test]
async fn daftar_kosong() {
    let (base, _path) = spawn_server("kosong").await;
    let resp = reqwest::get(format!("{}/api/kegiatan", base)).await.unwrap();
    assert_eq!(resp.status(), 200);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(json, serde_json::json!([]));
}

// Requirements 3.1, 6.1: POST valid → 201 + tersimpan di file.
#[tokio::test]
async fn post_valid_201_tersimpan() {
    let (client, id, base, path) = buat_satu("post-valid", "Rapat Bulanan").await;
    // GET memuat kegiatan (Requirement 2.1).
    let resp = client
        .get(format!("{}/api/kegiatan", base))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(json.as_array().unwrap().len(), 1);
    assert_eq!(json[0]["id"].as_str().unwrap(), id);
    assert_eq!(json[0]["judul"], "Rapat Bulanan");
    // File JSON memuat 1 entri dengan id sama.
    let isi = std::fs::read_to_string(&path).unwrap();
    let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
    assert_eq!(dimuat.len(), 1);
    assert_eq!(dimuat[0].id, id);
    assert_eq!(dimuat[0].judul, "Rapat Bulanan");
}

// Requirement 3.2: POST tanpa judul → 400 + pesan "Judul".
#[tokio::test]
async fn post_tanpa_judul_400() {
    let (base, _path) = spawn_server("post-tanpa-judul").await;
    let resp = reqwest::Client::new()
        .post(format!("{}/api/kegiatan", base))
        .json(&serde_json::json!({
            "judul": "   ",
            "tanggal_waktu": "2026-12-15 09:00"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert!(json["error"].as_str().unwrap().contains("Judul"), "respons: {}", json);
}

// Requirement 3.3: POST tanggal salah → 400 + format diharapkan.
#[tokio::test]
async fn post_tanggal_salah_400() {
    let (base, _path) = spawn_server("post-tanggal").await;
    let resp = reqwest::Client::new()
        .post(format!("{}/api/kegiatan", base))
        .json(&serde_json::json!({
            "judul": "Rapat",
            "tanggal_waktu": "besok"
        }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert!(
        json["error"].as_str().unwrap().contains("YYYY-MM-DD HH:MM"),
        "respons: {}", json
    );
}

// Requirement 4.1: PUT ubah satu field, field lain tetap.
#[tokio::test]
async fn put_ubah_field_200() {
    let (client, id, base, _path) = buat_satu("put-ubah", "Rapat Awal").await;
    let resp = client
        .put(format!("{}/api/kegiatan/{}", base, id))
        .json(&serde_json::json!({ "lokasi": "Aula Baru" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 200);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(json["lokasi"], "Aula Baru");

    // GET: lokasi berubah, judul/tanggal tetap.
    let resp = client
        .get(format!("{}/api/kegiatan", base))
        .send()
        .await
        .unwrap();
    let json: serde_json::Value = resp.json().await.unwrap();
    let k = &json[0];
    assert_eq!(k["lokasi"], "Aula Baru");
    assert_eq!(k["judul"], "Rapat Awal");
    assert_eq!(k["tanggal_waktu"], "2026-12-15 09:00");
    assert_eq!(k["penanggung_jawab"], "Budi");
    assert_eq!(k["catatan"], "catatan lama");
}

// Requirement 4.2: PUT status tidak valid → 400.
#[tokio::test]
async fn put_status_tidak_valid_400() {
    let (client, id, base, _path) = buat_satu("put-status", "Rapat Awal").await;
    let resp = client
        .put(format!("{}/api/kegiatan/{}", base, id))
        .json(&serde_json::json!({ "status": "batal" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 400);
    let json: serde_json::Value = resp.json().await.unwrap();
    let pesan = json["error"].as_str().unwrap();
    assert!(pesan.contains("Status tidak valid"), "respons: {}", json);
    assert!(
        pesan.contains("terjadwal") && pesan.contains("selesai") && pesan.contains("dibatalkan"),
        "harus menyebut daftar status sah: {}", pesan
    );
}

// Requirement 4.3: PUT id tidak ada → 404.
#[tokio::test]
async fn put_id_tidak_ada_404() {
    let (base, _path) = spawn_server("put-404").await;
    let resp = reqwest::Client::new()
        .put(format!("{}/api/kegiatan/tidak-ada", base))
        .json(&serde_json::json!({ "lokasi": "Ruang B" }))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 404);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert!(
        json["error"].as_str().unwrap().contains("tidak ditemukan"),
        "respons: {}", json
    );
}

// Requirements 5.1, 5.3: DELETE → 204 dan hilang dari daftar + file.
#[tokio::test]
async fn delete_204_hilang() {
    let (client, id, base, path) = buat_satu("delete", "Rapat Hapus").await;
    let resp = client
        .delete(format!("{}/api/kegiatan/{}", base, id))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 204);
    // GET kosong.
    let resp = client
        .get(format!("{}/api/kegiatan", base))
        .send()
        .await
        .unwrap();
    let json: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(json, serde_json::json!([]));
    // File juga kosong.
    let isi = std::fs::read_to_string(&path).unwrap();
    let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
    assert!(dimuat.is_empty());
}

// Requirement 5.3: DELETE id tidak ada → 404.
#[tokio::test]
async fn delete_id_tidak_ada_404() {
    let (base, _path) = spawn_server("delete-404").await;
    let resp = reqwest::Client::new()
        .delete(format!("{}/api/kegiatan/tidak-ada", base))
        .send()
        .await
        .unwrap();
    assert_eq!(resp.status(), 404);
    let json: serde_json::Value = resp.json().await.unwrap();
    assert!(
        json["error"].as_str().unwrap().contains("tidak ditemukan"),
        "respons: {}", json
    );
}

// Requirement 7.1 (level API): judul `<script>` tersimpan & dikembalikan
// sebagai data teks, bukan dieksekusi/dianggap markup.
#[tokio::test]
async fn escape_script_tersimpan_sebagai_teks() {
    let (client, id, base, path) = buat_satu("escape", "<script>alert(1)</script>").await;
    // POST sudah 201; GET mengembalikan judul persis sebagai string JSON.
    let resp = client
        .get(format!("{}/api/kegiatan", base))
        .send()
        .await
        .unwrap();
    let json: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(json[0]["judul"], "<script>alert(1)</script>");
    assert_eq!(json[0]["id"].as_str().unwrap(), id);
    // File menyimpan judul itu sebagai data JSON (di-escape oleh serializer).
    let isi = std::fs::read_to_string(&path).unwrap();
    assert!(
        isi.contains("alert(1)"),
        "judul harus tersimpan di file: {}", isi
    );
    let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
    assert_eq!(dimuat[0].judul, "<script>alert(1)</script>");
}

/// Property 1: Konsistensi API dan file penyimpanan.
/// **Validates: Requirements 6.1, 6.2**
///
/// Loop deterministik 20 iterasi: tiap iterasi POST kegiatan (judul, tanggal,
/// status bervariasi) → GET memuat kegiatan identik + file JSON memuat entri
/// identik (id, judul, status). Setelah 20 iterasi: GET memuat 20 kegiatan,
/// file berisi 20 entri.
#[tokio::test]
async fn property_1_konsistensi_api_dan_file() {
    let (base, path) = spawn_server("property-1").await;
    let client = reqwest::Client::new();

    let status_siklus = ["terjadwal", "selesai", "dibatalkan"];

    for i in 0..20 {
        let judul = format!("Kegiatan ke-{}", i);
        // Tanggal bervariasi deterministik: 2026-01-01 + i hari, jam bervariasi.
        let hari = 1 + i;
        let jam = format!("{:02}", 8 + (i % 10));
        let tanggal = format!("2026-01-{:02} {}:00", hari, jam);
        let status = status_siklus[i % 3];

        let resp = client
            .post(format!("{}/api/kegiatan", base))
            .json(&serde_json::json!({
                "judul": judul,
                "tanggal_waktu": tanggal,
                "lokasi": format!("Ruang {}", i % 5),
                "status": status
            }))
            .send()
            .await
            .expect("POST gagal");
        assert_eq!(resp.status(), 201, "iterasi {} harus 201", i);
        let dibuat: serde_json::Value = resp.json().await.unwrap();
        let id = dibuat["id"].as_str().unwrap().to_string();

        // GET memuat kegiatan dengan id, judul, status identik.
        let resp = client
            .get(format!("{}/api/kegiatan", base))
            .send()
            .await
            .unwrap();
        let daftar: serde_json::Value = resp.json().await.unwrap();
        let entri = daftar
            .as_array()
            .unwrap()
            .iter()
            .find(|k| k["id"].as_str() == Some(id.as_str()))
            .unwrap_or_else(|| panic!("iterasi {}: id {} tidak ada di GET", i, id));
        assert_eq!(entri["judul"], serde_json::json!(judul));
        assert_eq!(entri["status"], serde_json::json!(status));
        assert_eq!(entri["tanggal_waktu"], serde_json::json!(tanggal));

        // File JSON memuat entri identik.
        let isi = std::fs::read_to_string(&path).unwrap();
        let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
        let entri_file = dimuat
            .iter()
            .find(|k| k.id == id)
            .unwrap_or_else(|| panic!("iterasi {}: id {} tidak ada di file", i, id));
        assert_eq!(entri_file.judul, judul);
        assert_eq!(entri_file.status.as_str(), status);
        assert_eq!(entri_file.tanggal_waktu, tanggal);
        assert_eq!(dimuat.len(), (i + 1) as usize, "iterasi {}", i);
    }

    // Setelah 20 iterasi: GET memuat 20, file berisi 20.
    let resp = client
        .get(format!("{}/api/kegiatan", base))
        .send()
        .await
        .unwrap();
    let daftar: serde_json::Value = resp.json().await.unwrap();
    assert_eq!(daftar.as_array().unwrap().len(), 20);

    let isi = std::fs::read_to_string(&path).unwrap();
    let dimuat: Vec<Kegiatan> = serde_json::from_str(&isi).unwrap();
    assert_eq!(dimuat.len(), 20);
}
