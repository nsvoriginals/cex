use std::net::SocketAddr;
use std::path::PathBuf;

use tokio::net::TcpListener;
use tokio::signal;
use tracing::info;
use tracing_subscriber::EnvFilter;

use cex::{AppConfig, AppState, Db, JwtConfig, MatchingEngine, feed, router, sim};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let _ = dotenv::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info,cex=debug")),
        )
        .init();

    let cfg = AppConfig::from_env()?;
    let jwt = JwtConfig::from_env()?;
    info!(bind_addr = %cfg.bind_addr, symbols = ?cfg.symbols, "starting cex");

    let db = match Db::connect(&cfg.database_url).await {
        Ok(db) => db,
        Err(e) => {
            let host =
                cex::db_host(&cfg.database_url).unwrap_or_else(|| "(unknown host)".to_string());
            anyhow::bail!(
                "cannot reach database at {host}: {e}\n\
                 \x20 hints: (1) check DNS can resolve {host} (`nslookup {host}`)\n\
                 \x20 (2) Neon needs `sslmode=require` and, without TLS SNI,\n\
                 \x20 `options=endpoint%3D<endpoint-id>`\n\
                 \x20 (3) make sure DATABASE_URL in .env has no quotes or trailing CR"
            );
        }
    };
    info!("db connected, schema ensured");

    let mut engine = MatchingEngine::new(cfg.symbols.clone());

    let open = db.load_open_orders().await?;
    let restored = open.len();
    for order in open {
        if let Err(e) = engine.seed_resting_order(order) {
            tracing::warn!(?e, "skipping order with unknown symbol during restore");
        }
    }
    for sym in &cfg.symbols {
        if let Some(price) = db.last_price(sym).await? {
            engine.set_last_price(sym, price).ok();
        }
    }
    let (max_order, max_trade) = db.max_ids().await?;
    engine.set_id_floor(max_order + 1, max_trade + 1);
    info!(restored, max_order, max_trade, "engine hydrated");

    let state = AppState::new(engine, db, jwt);

    feed::spawn_price_feeds(state.clone());
    sim::spawn_simulator(state.clone(), cfg.bot_symbols.clone());

    let web_dir = std::env::var("CEX_WEB_DIR")
        .ok()
        .map(PathBuf::from)
        .or_else(|| {
            let p = std::env::current_dir().ok()?.join("web");
            if p.is_dir() { Some(p) } else { None }
        });
    if let Some(d) = &web_dir {
        info!(path = %d.display(), "serving static frontend");
    }
    let app = router(state, web_dir);

    let addr: SocketAddr = cfg.bind_addr.parse()?;
    let listener = TcpListener::bind(addr).await?;
    info!(%addr, "listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c()
            .await
            .expect("failed to install ctrl+c handler");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("shutdown signal received");
}
