//! Library crate `jadwal_kegiatan`: modul publik yang dipakai
//! binary CLI (`src/main.rs`) dan integration test (`tests/`).

pub mod commands;
pub mod error;
pub mod handlers;
pub mod models;
pub mod store;
pub mod validasi;
pub mod web;

use clap::{Parser, Subcommand};

/// Pencatat jadwal kegiatan organisasi.
#[derive(Parser)]
#[command(name = "jadwal-kegiatan", version, about = "Pencatat jadwal kegiatan organisasi")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,
}

#[derive(Subcommand)]
pub enum Commands {
    /// Tambah kegiatan baru (Requirements 1.1–1.3).
    Tambah {
        /// Judul kegiatan (wajib).
        #[arg(short, long)]
        judul: String,
        /// Tanggal dan waktu, format "YYYY-MM-DD HH:MM" (wajib).
        #[arg(short, long)]
        tanggal: String,
        /// Lokasi kegiatan (opsional).
        #[arg(short, long)]
        lokasi: Option<String>,
        /// Penanggung jawab (opsional).
        #[arg(short, long)]
        pj: Option<String>,
        /// Catatan tambahan (opsional).
        #[arg(short, long)]
        catatan: Option<String>,
        /// Status awal: terjadwal, selesai, dibatalkan (opsional).
        #[arg(short, long)]
        status: Option<String>,
    },
    /// Lihat semua kegiatan atau satu kegiatan berdasarkan ID (Requirements 2.1–2.3).
    Lihat {
        /// ID kegiatan (opsional; tanpa ID menampilkan semua).
        #[arg(short, long)]
        id: Option<String>,
    },
    /// Ubah kegiatan berdasarkan ID (Requirements 3.1–3.3).
    Ubah {
        /// ID kegiatan yang diubah (wajib).
        #[arg(short, long)]
        id: String,
        /// Judul baru.
        #[arg(short, long)]
        judul: Option<String>,
        /// Tanggal dan waktu baru, format "YYYY-MM-DD HH:MM".
        #[arg(short, long)]
        tanggal: Option<String>,
        /// Lokasi baru.
        #[arg(short, long)]
        lokasi: Option<String>,
        /// Penanggung jawab baru.
        #[arg(short, long)]
        pj: Option<String>,
        /// Catatan baru.
        #[arg(short, long)]
        catatan: Option<String>,
        /// Status baru: terjadwal, selesai, dibatalkan.
        #[arg(short, long)]
        status: Option<String>,
    },
    /// Hapus kegiatan berdasarkan ID (Requirements 4.1–4.3).
    Hapus {
        /// ID kegiatan yang dihapus (wajib).
        #[arg(short, long)]
        id: String,
    },
    /// Jalankan mode web di http://localhost:3000 (Requirement 1.1).
    Serve {},
}
