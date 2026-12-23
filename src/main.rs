use std::net::SocketAddr;
use std::process::Command;

use rush_browser::{serve_with, Config};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = Config::from_env();
    let open = std::env::args().any(|a| a == "--open")
        || std::env::var("RUSH_OPEN").is_ok_and(|v| v == "1");
    let fallback = SocketAddr::from(([127, 0, 0, 1], cfg.port));

    let result = serve_with(cfg, |addr| {
        if open {
            open_browser(&url_of(addr));
        }
    })
    .await;

    match result {
        Ok(()) => {}
        // Clicking the shortcut twice should reuse the running server, not print an error.
        Err(e) if open && e.kind() == std::io::ErrorKind::AddrInUse => {
            let url = url_of(fallback);
            tracing::info!("Rush sudah berjalan di {url}, membuka tab baru");
            open_browser(&url);
        }
        Err(e) => {
            eprintln!("server gagal: {e}");
            std::process::exit(1);
        }
    }
}

fn url_of(addr: SocketAddr) -> String {
    let host = if addr.ip().is_unspecified() {
        "127.0.0.1".to_string()
    } else if addr.is_ipv6() {
        format!("[{}]", addr.ip())
    } else {
        addr.ip().to_string()
    };
    format!("http://{host}:{}", addr.port())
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
