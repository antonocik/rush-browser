use rush_browser::{serve, Config};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")),
        )
        .init();

    let cfg = Config::from_env();
    if let Err(e) = serve(cfg).await {
        eprintln!("server gagal: {e}");
        std::process::exit(1);
    }
}
