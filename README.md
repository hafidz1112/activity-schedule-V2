# jadwal-kegiatan

Aplikasi CLI untuk mencatat dan mengelola jadwal kegiatan, ditulis dengan Rust. Data disimpan sebagai JSON di `data/jadwal.json` (dibuat otomatis di direktori kerja).

## Build

```powershell
cargo build --release
```

Binary hasil build: `target\release\jadwal-kegiatan.exe`

Menjalankan seluruh test:

```powershell
cargo test
```

## Perintah

### Tambah kegiatan

```powershell
.\target\release\jadwal-kegiatan.exe tambah --judul "Rapat Bulanan" --tanggal "2026-12-15 09:00" --lokasi "Ruang Rapat A" --pj "Budi" --catatan "Bawa notulensi"
```

- `--judul` dan `--tanggal` wajib; format tanggal `YYYY-MM-DD HH:MM`.
- `--lokasi`, `--pj`, `--catatan`, `--status` opsional; status: `terjadwal`, `selesai`, `dibatalkan`.

### Lihat kegiatan

```powershell
.\target\release\jadwal-kegiatan.exe lihat                 # semua kegiatan (tabel)
.\target\release\jadwal-kegiatan.exe lihat --id <UUID>     # detail satu kegiatan
```

### Ubah kegiatan

```powershell
.\target\release\jadwal-kegiatan.exe ubah --id <UUID> --lokasi "Aula Utama" --status dibatalkan
```

Semua field opsional; hanya yang diberikan yang diubah.

### Hapus kegiatan

```powershell
.\target\release\jadwal-kegiatan.exe hapus --id <UUID>
```

Muncul konfirmasi (y/n) sebelum menghapus.

## Mode Web

Selain CLI, aplikasi memiliki mode web lokal. Jalankan server:

```powershell
.\target\release\jadwal-kegiatan.exe serve
```

Lalu buka browser di **http://localhost:3000**. Terminal akan menampilkan pesan "Aplikasi berjalan di http://localhost:3000"; biarkan terminal terbuka selama server dipakai (Ctrl+C untuk berhenti).

### Fitur dari browser

- **Tambah** kegiatan lewat form (judul, tanggal, waktu, status, lokasi, penanggung jawab, catatan).
- **Lihat** daftar kegiatan dalam tabel, urut menurut tanggal; tombol **Detail** menampilkan seluruh field termasuk ID dan catatan.
- **Ubah** kegiatan lewat tombol Ubah pada baris terkait (form terisi data lama).
- **Hapus** kegiatan dengan konfirmasi browser terlebih dahulu.
- Pesan kesalahan (mis. judul kosong atau format tanggal salah) tampil di halaman, tidak merusak data.

### Catatan

- Data disimpan di file `data/jadwal.json` yang **sama** dengan CLI — perubahan dari browser langsung terlihat lewat `lihat`, dan sebaliknya.
- Server hanya dapat diakses dari komputer sendiri (localhost, `127.0.0.1:3000`), tidak terekspos ke jaringan.
- Hindari menjalankan mode web dan perintah CLI secara bersamaan agar isi file tidak saling menimpa.

## Lokasi file data

`data/jadwal.json` pada direktori kerja saat aplikasi dijalankan. Jika file belum ada, aplikasi menganggap belum ada kegiatan dan membuatnya otomatis saat pertama kali menyimpan.
