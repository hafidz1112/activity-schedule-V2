//! Entry point CLI `jadwal-kegiatan`.
//!
//! Binary tipis: semua logika ada di library crate (lihat `src/lib.rs`)
//! supaya bisa diuji lewat integration test (`tests/`).

use clap::Parser;
use jadwal_kegiatan::{commands, web, Cli, Commands};

#[tokio::main]
async fn main() {
    let cli = Cli::parse();
    let hasil = match &cli.command {
        Commands::Serve {} => web::jalankan_server().await,
        _ => commands::jalankan(&cli),
    };
    if let Err(e) = hasil {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}
