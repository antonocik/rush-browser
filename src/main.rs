// A window app should not drag a console window around on Windows; the log goes to a file
// there instead (see `init_logging`).
#![cfg_attr(all(windows, feature = "gui"), windows_subsystem = "windows")]

use std::net::{IpAddr, SocketAddr};
use std::process::Command;

use rush_browser::{serve_with, Config};
use tracing_subscriber::EnvFilter;

fn main() {
    init_logging();

    let args: Vec<String> = std::env::args().skip(1).collect();
    let headless = args.iter().any(|a| a == "--headless" || a == "--server")
        || std::env::var("RUSH_HEADLESS").is_ok_and(|v| v == "1");
    let open =
        args.iter().any(|a| a == "--open") || std::env::var("RUSH_OPEN").is_ok_and(|v| v == "1");

    let target = positional_target(&args);
    let cfg = Config::from_env();
    if headless {
        run_server(cfg, open, target);
        return;
    }

    #[cfg(feature = "gui")]
    open_window(cfg, target);

    #[cfg(not(feature = "gui"))]
    run_server(cfg, open, target);
}

/// Server only: no window, no browser. Keeps serving until the process is stopped.
fn run_server(cfg: Config, open: bool, target: Option<String>) {
    let fallback = SocketAddr::new(loopback(cfg.host), cfg.port);
    let runtime = tokio::runtime::Runtime::new().expect("runtime tokio gagal dibuat");

    let deep = target.clone();
    let result = runtime.block_on(serve_with(cfg, move |addr| {
        if open {
            open_browser(&rush_browser::open_url(&url_of(addr), deep.as_deref()));
        }
    }));

    match result {
        Ok(()) => {}
        Err(e) if open && e.kind() == std::io::ErrorKind::AddrInUse => {
            let url = rush_browser::open_url(&url_of(fallback), target.as_deref());
            tracing::info!("Rush sudah berjalan di {url}, membuka tab baru");
            open_browser(&url);
        }
        Err(e) => {
            tracing::error!("server gagal: {e}");
            std::process::exit(1);
        }
    }
}

/// Desktop app: hand the request to the instance that is already running, or start the engine
/// and show the first window. One process owns the engine, so every window shares one writer.
#[cfg(feature = "gui")]
fn open_window(cfg: Config, target: Option<String>) {
    let addr = SocketAddr::new(loopback(cfg.host), cfg.port);
    if is_rush(addr) {
        if ask_for_window(addr, target.as_deref()) {
            tracing::info!("Rush sudah berjalan, jendela baru diminta");
            return;
        }
        tracing::warn!("Rush lain di {addr} tidak menerima permintaan jendela, memakai port bebas");
    }

    let (tx, rx) = std::sync::mpsc::channel();
    let hook: rush_browser::WindowHook = std::sync::Arc::new(move |requested| {
        let _ = tx.send(requested);
    });

    let mut cfg = cfg;
    let url = match start(&cfg, hook.clone()) {
        Ok(url) => url,
        // Something else (or an older Rush) owns the port; a free one is fine for a window.
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            cfg.port = 0;
            match start(&cfg, hook) {
                Ok(url) => url,
                Err(e) => fatal(&e),
            }
        }
        Err(e) => fatal(&e),
    };

    // The event loop ends the process when the last window closes, so only setup failures
    // come back here.
    if let Err(e) = rush_browser::gui::run(url.clone(), target, rx) {
        tracing::error!("{e}");
        eprintln!(
            "{e}\nJalankan `rush-browser --headless` untuk mode server saja, lalu buka {url} di peramban."
        );
        std::process::exit(1);
    }
}

#[cfg(feature = "gui")]
fn start(cfg: &Config, hook: rush_browser::WindowHook) -> std::io::Result<String> {
    use std::time::Duration;

    let rx = rush_browser::start_background_with(cfg.clone(), Some(hook))?;
    match rx.recv_timeout(Duration::from_secs(10)) {
        Ok(Ok(addr)) => Ok(url_of(addr)),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(std::io::Error::new(std::io::ErrorKind::TimedOut, e)),
    }
}

#[cfg(feature = "gui")]
fn fatal(e: &std::io::Error) -> ! {
    tracing::error!("server gagal: {e}");
    std::process::exit(1);
}

/// Asks the running instance for one more window. `false` when it does not answer like Rush.
#[cfg(feature = "gui")]
fn ask_for_window(addr: SocketAddr, target: Option<&str>) -> bool {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let body = match target {
        Some(url) => serde_json::json!({ "url": url }).to_string(),
        None => String::new(),
    };
    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(1200)));
    let request = format!(
        "POST /api/window HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut response = String::new();
    let _ = stream.take(256).read_to_string(&mut response);
    response.starts_with("HTTP/1.1 202") || response.starts_with("HTTP/1.0 202")
}

/// `rush-browser example.com` behaves like `chrome example.com`: the first tab opens it.
fn positional_target(args: &[String]) -> Option<String> {
    let raw = args.iter().find(|a| !a.starts_with('-'))?;
    Some(if raw.contains("://") {
        raw.clone()
    } else {
        format!("https://{raw}")
    })
}

/// A port that answers `/api/health` with this app's name belongs to another Rush instance.
#[cfg(feature = "gui")]
fn is_rush(addr: SocketAddr) -> bool {
    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::Duration;

    let Ok(mut stream) = TcpStream::connect_timeout(&addr, Duration::from_millis(400)) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(Duration::from_millis(800)));
    let request = format!("GET /api/health HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    if stream.write_all(request.as_bytes()).is_err() {
        return false;
    }
    let mut body = String::new();
    let _ = stream.take(2048).read_to_string(&mut body);
    body.contains("\"rush-browser\"")
}

fn loopback(host: IpAddr) -> IpAddr {
    if host.is_unspecified() {
        IpAddr::from([127, 0, 0, 1])
    } else {
        host
    }
}

fn url_of(addr: SocketAddr) -> String {
    let ip = loopback(addr.ip());
    if ip.is_ipv6() {
        format!("http://[{ip}]:{}", addr.port())
    } else {
        format!("http://{ip}:{}", addr.port())
    }
}

fn open_browser(url: &str) {
    let spawned = if cfg!(windows) {
        Command::new("cmd").args(["/C", "start", "", url]).spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(e) = spawned {
        tracing::warn!("tidak bisa membuka peramban sistem: {e}");
    }
}

#[cfg(all(windows, feature = "gui"))]
fn init_logging() {
    use std::io::Write;

    use tracing_subscriber::fmt::writer::BoxMakeWriter;

    let path = Config::from_env().data_dir.join("rush.log");
    let writer = BoxMakeWriter::new(move || -> Box<dyn Write + Send> {
        match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(file) => Box::new(file),
            Err(_) => Box::new(std::io::sink()),
        }
    });
    tracing_subscriber::fmt()
        .with_env_filter(filter())
        .with_writer(writer)
        .with_ansi(false)
        .init();
}

#[cfg(not(all(windows, feature = "gui")))]
fn init_logging() {
    tracing_subscriber::fmt().with_env_filter(filter()).init();
}

fn filter() -> EnvFilter {
    EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"))
}
