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

cargo run --release -- --open   # sekalian membuka peramban sistem
```

Mesin hanya mendengarkan di `127.0.0.1`, jadi tidak ada permintaan izin firewall Windows dan proksi
tidak terbuka ke jaringan lokal. Setel `RUSH_HOST=0.0.0.0` bila memang ingin diakses dari perangkat
lain.

Variabel lingkungan yang dikenal:

| Variabel | Default | Keterangan |
| --- | --- | --- |
| `PORT` | `12000` | Port HTTP |
| `RUSH_HOST` | `127.0.0.1` | Alamat dengar; `0.0.0.0` membuka akses jaringan |
| `RUSH_DATA_DIR` | `data` (`%APPDATA%\Rush` di Windows) | Lokasi `history.json` dan `bookmarks.json` |
| `RUSH_STATIC_DIR` | `static` | Lokasi berkas antarmuka (aset tertanam dipakai bila tidak ada) |
| `RUSH_OPEN` | — | `1` sama dengan argumen `--open` |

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

## Semua platform

Mesin yang sama dipakai di mana-mana. `cargo build` menghasilkan binari desktop; di Android dan
iOS kode yang sama dikompilasi menjadi pustaka dan dijalankan di dalam aplikasi pembungkus, lalu
antarmuka dimuat dari `127.0.0.1`.

| Platform | Target | Berkas keluaran |
| --- | --- | --- |
| Linux x86_64 | `x86_64-unknown-linux-gnu` | `rush-browser` |
| Linux x86_64 (statis) | `x86_64-unknown-linux-musl` | `rush-browser` |
| Linux arm64 | `aarch64-unknown-linux-gnu` | `rush-browser` |
| Windows x86_64 | `x86_64-pc-windows-msvc` | `rush-browser.exe` + pemasang |
| Windows arm64 | `aarch64-pc-windows-msvc` | `rush-browser.exe` + pemasang |
| macOS Apple Silicon | `aarch64-apple-darwin` | `rush-browser` |
| macOS Intel | `x86_64-apple-darwin` | `rush-browser` |
| Android 7+ | `aarch64-linux-android`, `armv7-linux-androideabi`, `x86_64-linux-android` | `rush-0.1.1-android.apk` |
| iOS 15+ | `aarch64-apple-ios` | `rush-0.1.1-ios-unsigned.zip` |

Semua keluaran itu dibangun otomatis oleh `.github/workflows/build.yml` dan tersedia sebagai
artifact setiap kali ada push.

### Unduhan siap pakai

Keluaran terbaru ada di [Releases](https://github.com/antonocik/rush-browser/releases/latest):

| Berkas | Untuk |
| --- | --- |
| `rush-0.1.1-x86_64-unknown-linux-gnu.tar.gz` | Linux x86_64 |
| `rush-0.1.1-x86_64-unknown-linux-musl.tar.gz` | Linux statis (Alpine, container) |
| `rush-0.1.1-aarch64-unknown-linux-gnu.tar.gz` | Linux arm64 |
| `rush-0.1.1-windows-x64-setup.exe` | Windows x64 — pemasang, paling praktis |
| `rush-0.1.1-windows-arm64-setup.exe` | Windows on ARM — pemasang |
| `rush-0.1.1-x86_64-pc-windows-msvc.zip` | Windows x64 — portabel (tanpa pemasangan) |
| `rush-0.1.1-aarch64-pc-windows-msvc.zip` | Windows on ARM — portabel |
| `rush-0.1.1-aarch64-apple-darwin.tar.gz` | macOS Apple Silicon |
| `rush-0.1.1-x86_64-apple-darwin.tar.gz` | macOS Intel |
| `rush-0.1.1-android.apk` | Android 7+ (ditandatangani kunci debug) |
| `rush-0.1.1-ios-unsigned.zip` | iOS 15+, `Rush.app` tanpa tanda tangan |

Push tag `v*` tidak membangun ulang: job `release` mengambil artifact dari build hijau terakhir lalu
melampirkannya ke Release.

### Windows

Unduh `rush-<versi>-windows-x64-setup.exe` (atau `-arm64-setup.exe` untuk Windows on ARM) dari
halaman Releases, lalu jalankan. Pemasangnya NSIS dan bekerja per-mesin:

- Berkas dipasang di `C:\Program Files\Rush`, lalu terdaftar di **Aplikasi & fitur** dengan versi,
  ikon, dan tombol copot pemasangan.
- Pintasan **Start Menu** selalu dibuat dan menerima argumen `--open`, jadi sekali klik langsung
  membuka peramban sistem ke antarmuka Rush. Pintasan desktop dan autostart bersifat pilihan.
- Proses `rush-browser.exe` yang masih berjalan dimatikan lebih dulu, sehingga pemasangan ulang di
  atas versi lama tidak gagal karena berkas terkunci.
- `rush-browser.exe` didaftarkan di App Paths, jadi bisa dijalankan dari Win+R.
- Riwayat dan markah tinggal di `%APPDATA%\Rush`, bukan di folder pemasangan yang hanya-baca.
  Saat mencopot pemasangan, data itu ditanyakan lebih dulu dan secara default dipertahankan.

```powershell
# pemasangan senyap: hanya komponen wajib, tanpa pintasan desktop, tanpa menjalankan aplikasi
.\rush-0.1.1-windows-x64-setup.exe /S

# mencopot pemasangan tanpa dialog; data di %APPDATA%\Rush tetap disimpan
& "$env:ProgramFiles\Rush\uninstall.exe" /S
```

Membangun pemasangnya sendiri butuh [NSIS](https://nsis.sourceforge.io) (`choco install nsis`):

```powershell
cargo build --release --bin rush-browser
$version = (Get-Content Cargo.toml | Select-String '^version = "(.*)"' |
  Select-Object -First 1).Matches.Groups[1].Value
& "C:\Program Files (x86)\NSIS\makensis.exe" "/DVERSION=$version" `
  /DARCH=x64 /DPAYLOAD=target\release /DOUTFILE=dist\rush-setup.exe installer\windows\rush.nsi
```

Ikon aplikasi di `installer/windows/rush.ico` dihasilkan oleh `scripts/make-icon.py` dan ikut
tertanam di `rush-browser.exe` lewat `build.rs`, jadi Explorer, pintasan, dan kotak properti berkas
menampilkan versi serta ikon yang sama.

### Android

```bash
cargo install cargo-ndk
rustup target add aarch64-linux-android armv7-linux-androideabi x86_64-linux-android

cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 \
  -o mobile/android/app/src/main/jniLibs build --release --lib

cd mobile/android && gradle assembleDebug
# APK: mobile/android/app/build/outputs/apk/debug/app-debug.apk
```

`MainActivity` memuat `librush_browser.so`, memanggil `rushStart(12000, filesDir)` lewat JNI, lalu
menampilkan `http://127.0.0.1:12000/` di WebView.

### iOS

```bash
rustup target add aarch64-apple-ios
cargo build --release --target aarch64-apple-ios --lib   # librush_browser.a

brew install xcodegen
cd mobile/ios && xcodegen generate
open Rush.xcodeproj   # pilih tim penandatangan, lalu jalankan di perangkat
```

`RushServer.swift` memanggil `rush_start_server()` dari pustaka statis Rust, dan `RushWebView`
memuat alamat loopback dengan beberapa kali percobaan ulang sampai mesin siap.

### Demo statis (GitHub Pages)

<https://antonocik.github.io/rush-browser/> menyajikan antarmuka yang sama tanpa backend: halaman
dimuat langsung di iframe, riwayat dan markah disimpan di `localStorage` peramban. Bangun ulang
direktori keluaran dengan:

```bash
./scripts/build-pages.sh   # hasil di _site/
```

## Struktur

```
src/lib.rs     router Axum, endpoint riwayat & markah, aset tertanam, titik masuk C/JNI
src/main.rs    binari desktop: konfigurasi + serve
src/proxy.rs   validasi URL, fetch, rewrite HTML, halaman galat, favicon
src/store.rs   penyimpanan JSON untuk riwayat dan markah
static/        antarmuka: index.html, styles.css, app.js
mobile/android Kotak WebView + JNI (Kotlin)
mobile/ios     Aplikasi SwiftUI + WKWebView (XcodeGen)
scripts/       build-pages.sh
```

## Batasan

Versi Android dan iOS menjalankan WebView sistem, jadi perilakunya mengikuti WebView perangkat —
bukan Chromium bawaan seperti di desktop.

Beberapa situs memang tidak bisa dipakai penuh di dalam iframe: yang bergantung pada `localStorage`
per-origin, service worker, atau alur login pihak ketiga (mis. Google) akan menolak atau berperilaku
aneh. Sebagian situs juga memblokir permintaan dari IP pusat data (mis. Wikipedia kadang membalas
HTTP 429). Ini batasan model proksi, bukan bug antarmuka.
