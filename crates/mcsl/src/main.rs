use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;

use clap::Parser;
use mcsl_client::registry::DaemonNode;
use mcsl_client::server::{ClientState, build_router as build_client_router};
use mcsl_daemon::dispatcher::DaemonState;
use mcsl_daemon::server::build_router as build_daemon_router;
use tokio::net::TcpListener;

#[derive(Debug, Parser)]
#[command(
    name = "mcsl",
    version,
    about = "MCSL Future unified single-binary entrypoint"
)]
struct Cli {
    /// Run only the mcsl-daemon node runtime
    #[arg(long, conflicts_with = "client_only")]
    daemon_only: bool,

    /// Run only the mcsl-client relay and WebUI host
    #[arg(long, conflicts_with = "daemon_only")]
    client_only: bool,

    /// Bind address for mcsl-daemon (/api/v2)
    #[arg(long, default_value = "127.0.0.1:11452")]
    daemon_addr: SocketAddr,

    /// Bind address for mcsl-client (WebUI & /proxy/{daemon_id}/api/v2)
    #[arg(long, default_value = "127.0.0.1:11451")]
    client_addr: SocketAddr,

    /// Optional root directory for ScopedFs file management RPCs
    #[arg(long)]
    data_dir: Option<PathBuf>,
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
    tracing::info!("shutdown signal received");
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let run_daemon = !cli.client_only;
    let run_client = !cli.daemon_only;

    let daemon_state = match cli.data_dir {
        Some(dir) => {
            std::fs::create_dir_all(&dir)?;
            Arc::new(DaemonState::new().with_data_root(dir)?)
        }
        None => Arc::new(DaemonState::new()),
    };
    let client_state = Arc::new(ClientState::new());

    if run_daemon && run_client {
        client_state.registry.upsert(DaemonNode::new(
            daemon_state.node_id,
            "local",
            format!("ws://{}/api/v2", cli.daemon_addr),
        ));
    }

    tracing::info!(
        protocol = mcsl_protocol::PROTOCOL_VERSION,
        daemon = run_daemon,
        client = run_client,
        daemon_addr = %cli.daemon_addr,
        client_addr = %cli.client_addr,
        "starting mcsl"
    );

    match (run_daemon, run_client) {
        (true, false) => {
            let listener = TcpListener::bind(cli.daemon_addr).await?;
            tracing::info!(addr = %cli.daemon_addr, "mcsl-daemon listening");
            axum::serve(listener, build_daemon_router(daemon_state))
                .with_graceful_shutdown(shutdown_signal())
                .await?;
        }
        (false, true) => {
            let listener = TcpListener::bind(cli.client_addr).await?;
            tracing::info!(addr = %cli.client_addr, "mcsl-client listening");
            axum::serve(listener, build_client_router(client_state))
                .with_graceful_shutdown(shutdown_signal())
                .await?;
        }
        (true, true) => {
            let daemon_listener = TcpListener::bind(cli.daemon_addr).await?;
            let client_listener = TcpListener::bind(cli.client_addr).await?;
            tracing::info!(addr = %cli.daemon_addr, "mcsl-daemon listening");
            tracing::info!(addr = %cli.client_addr, "mcsl-client listening");

            let daemon_task = axum::serve(daemon_listener, build_daemon_router(daemon_state))
                .with_graceful_shutdown(shutdown_signal());
            let client_task = axum::serve(client_listener, build_client_router(client_state))
                .with_graceful_shutdown(shutdown_signal());

            tokio::try_join!(daemon_task, client_task)?;
        }
        (false, false) => unreachable!("conflicts_with prevents both flags being false"),
    }

    Ok(())
}
