# Rush

Peramban web kecil yang seluruh mesinnya ditulis dengan **Rust** (Axum + reqwest), dengan antarmuka
tab, bilah alamat, riwayat, markah, dan palet perintah. Tidak ada bundler, tidak ada framework
frontend — hanya HTML, CSS, dan JavaScript biasa yang disajikan oleh server Rust.

```
┌──────────────────────────────────────────────────────────┐
│ 01  Hacker News  ✕ │ 02  Tab baru  ✕ │ +           rush.  │
│ ◀ ▶ ↻ │ https://news.ycombinator.com/ │ ctrl K ★ ☰ ◐     │
│ ● Hacker News                                            │
├──────────────────────────────────────────────────────────┤
│  iframe ← /api/page?url=…  (proksi + rewrite di Rust)     │
└──────────────────────────────────────────────────────────┘
```

## Fitur

- **Tab** — buka, tutup, pindah (ctrl 1–9), buka ulang tab terakhir (ctrl shift T).
- **Bilah alamat pintar** — alamat langsung dibuka; teks biasa dikirim ke mesin pencari pilihan.
- **Proksi halaman** — setiap halaman diambil oleh Rust, dibersihkan, lalu disuntik ulang agar
  tautan, formulir, dan `window.open` tetap berada di dalam peramban.
- **Riwayat & markah** — disimpan di server sebagai JSON, bisa dicari, dihapus satu per satu atau
  seluruhnya.
- **Palet perintah** (ctrl K) — aksi cepat, riwayat, markah, dan pencarian web dalam satu kotak.
- **Tema kertas / tinta** — mengikuti preferensi sistem bila dipilih `auto`.
- **Favicon** — diambil lewat proksi dan di-cache di memori.

## Menjalankan

Butuh Rust (stable) — pasang lewat <https://rustup.rs> bila belum ada.

```bash
cargo run --release
# lalu buka http://localhost:12000
```

Variabel lingkungan yang dikenal:

| Variabel | Default | Keterangan |
| --- | --- | --- |
| `PORT` | `12000` | Port HTTP |
| `RUSH_DATA_DIR` | `data` | Lokasi `history.json` dan `bookmarks.json` |
| `RUSH_STATIC_DIR` | `static` | Lokasi berkas antarmuka |

## API

| Metode | Rute | Keterangan |
| --- | --- | --- |
| `GET` | `/api/health` | Status mesin |
| `GET` | `/api/page?url=…` | Ambil halaman lewat proksi (HTML di-rewrite) |
| `GET` | `/api/favicon?url=…` | Favicon situs, di-cache di memori |
| `GET` `POST` `DELETE` | `/api/history` | Daftar, tambah, kosongkan riwayat |
| `DELETE` | `/api/history/:id` | Hapus satu entri riwayat |
| `GET` `POST` | `/api/bookmarks` | Daftar, tambah markah |
| `DELETE` | `/api/bookmarks/:id` | Hapus satu markah |

## Cara kerja proksi

1. URL divalidasi: hanya `http`/`https`, tanpa kredensial, dan host harus resolve ke alamat publik.
   Loopback, jaringan privat, link-local, CGNAT, dan `.local`/`.internal` ditolak.
2. Redirect diikuti manual (maksimal 6) supaya setiap lompatan ikut divalidasi.
3. Badan respons dibatasi 8 MB, timeout 20 detik.
4. HTML: `<meta>` CSP dibuang, `<base>` lama diganti, lalu disuntik skrip kecil yang meneruskan klik
   tautan, submit form GET, dan `window.open` ke jendela induk lewat `postMessage`.

Karena iframe berada di origin yang sama dengan aplikasi, judul dan favicon halaman bisa dibaca
langsung setelah `load`, sehingga tab selalu menampilkan judul yang benar.

## Pintasan

`ctrl T` tab baru · `ctrl W` tutup tab · `ctrl L` bilah alamat · `ctrl R` muat ulang ·
`ctrl K` palet · `ctrl B` panel · `ctrl D` markahi · `alt ←/→` maju–mundur · `ctrl 1–9` pindah tab

## Struktur

```
src/main.rs    router Axum, endpoint riwayat & markah
src/proxy.rs   validasi URL, fetch, rewrite HTML, halaman galat, favicon
src/store.rs   penyimpanan JSON untuk riwayat dan markah
static/        antarmuka: index.html, styles.css, app.js
```

## Batasan

Beberapa situs memang tidak bisa dipakai penuh di dalam iframe: yang bergantung pada `localStorage`
per-origin, service worker, atau alur login pihak ketiga (mis. Google) akan menolak atau berperilaku
aneh. Sebagian situs juga memblokir permintaan dari IP pusat data (mis. Wikipedia kadang membalas
HTTP 429). Ini batasan model proksi, bukan bug antarmuka.
