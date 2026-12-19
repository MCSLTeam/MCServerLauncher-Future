use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use clap::Parser;
use mcsl_client::registry::{DaemonNode, NodeRegistry};
use mcsl_client::server::{ClientState, build_router as build_client_router};
use mcsl_core::repository::DaemonStore;
use mcsl_core::sql_store::SqliteStore;
use mcsl_daemon::dispatcher::{DaemonState, spawn_background_tasks};
use mcsl_daemon::server::build_router as build_daemon_router;
use tokio::net::TcpListener;
use uuid::Uuid;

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

    /// Root data directory for SQLite database, node registry, backups, and ScopedFs
    #[arg(long, default_value = "./data")]
    data_dir: PathBuf,

    /// Disable authentication on /api/v2 (local debugging only)
    #[arg(long)]
    no_auth: bool,
}

fn load_or_create_root_token(store: &dyn DaemonStore, data_dir: &Path) -> anyhow::Result<String> {
    let token = if let Some(existing) = store.get_kv("root_token") {
        existing
    } else {
        let generated = format!(
            "mcsl_{}{}",
            Uuid::new_v4().simple(),
            Uuid::new_v4().simple()
        );
        store
            .set_kv("root_token", &generated)
            .map_err(|e| anyhow::anyhow!("failed to persist root token: {e}"))?;
        let token_path = data_dir.join("admin.token");
        write_secret_file(&token_path, &generated)?;
        tracing::info!(token_file = %token_path.display(), "generated initial admin token");
        generated
    };
    let token_path = data_dir.join("admin.token");
    if !token_path.exists() {
        write_secret_file(&token_path, &token)?;
    }
    Ok(token)
}

fn write_secret_file(path: &Path, content: &str) -> anyhow::Result<()> {
    std::fs::write(path, format!("{content}\n"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o600);
        let _ = std::fs::set_permissions(path, perms);
    }
    Ok(())
}

fn load_or_create_node_id(store: &dyn DaemonStore) -> Uuid {
    if let Some(raw) = store.get_kv("node_id")
        && let Ok(parsed) = Uuid::parse_str(raw.trim())
    {
        return parsed;
    }
    let id = Uuid::new_v4();
    let _ = store.set_kv("node_id", &id.to_string());
    id
}

async fn shutdown_signal(daemon_state: Arc<DaemonState>) {
    tokio::select! {
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("ctrl-c shutdown signal received");
            daemon_state.shutdown_tx.send_replace(true);
        }
        _ = daemon_state.wait_for_shutdown() => {
            tracing::info!("RPC graceful shutdown requested");
        }
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    let run_daemon = !cli.client_only;
    let run_client = !cli.daemon_only;

    std::fs::create_dir_all(&cli.data_dir)?;
    let abs_data_dir = std::fs::canonicalize(&cli.data_dir)?;

    let mut daemon_builder = DaemonState::new().with_data_root(&abs_data_dir)?;
    if run_daemon {
        let db_path = abs_data_dir.join("mcsl.db");
        let db_url = format!("sqlite://{}?mode=rwc", db_path.display());
        let sqlite = Arc::new(SqliteStore::open(&db_url)?);
        let node_id = load_or_create_node_id(sqlite.as_ref());
        daemon_builder.node_id = node_id;
        daemon_builder = daemon_builder.with_store(sqlite).load_persisted_state();
        if cli.no_auth {
            daemon_builder = daemon_builder.with_require_auth(false);
            tracing::warn!("--no-auth enabled; /api/v2 accepts unauthenticated connections");
        } else {
            let root_token =
                load_or_create_root_token(daemon_builder.store.as_ref(), &abs_data_dir)?;
            daemon_builder = daemon_builder.with_root_token(root_token);
        }
    }
    let daemon_state = Arc::new(daemon_builder);

    let registry = Arc::new(NodeRegistry::open(abs_data_dir.join("nodes.json"))?);
    let client_state = Arc::new(ClientState::with_registry(registry));

    if run_daemon && run_client {
        client_state.registry.upsert(DaemonNode::new(
            daemon_state.node_id,
            "local",
            format!("ws://{}/api/v2", cli.daemon_addr),
        ));
    }

    if run_daemon {
        spawn_background_tasks(Arc::clone(&daemon_state));
    }

    tracing::info!(
        protocol = mcsl_protocol::PROTOCOL_VERSION,
        daemon = run_daemon,
        client = run_client,
        daemon_addr = %cli.daemon_addr,
        client_addr = %cli.client_addr,
        data_dir = %abs_data_dir.display(),
        auth_enabled = !cli.no_auth,
        "starting mcsl"
    );

    match (run_daemon, run_client) {
        (true, false) => {
            let listener = TcpListener::bind(cli.daemon_addr).await?;
            tracing::info!(addr = %cli.daemon_addr, "mcsl-daemon listening");
            axum::serve(listener, build_daemon_router(Arc::clone(&daemon_state)))
                .with_graceful_shutdown(shutdown_signal(Arc::clone(&daemon_state)))
                .await?;
        }
        (false, true) => {
            let listener = TcpListener::bind(cli.client_addr).await?;
            tracing::info!(addr = %cli.client_addr, "mcsl-client listening");
            axum::serve(listener, build_client_router(client_state))
                .with_graceful_shutdown(shutdown_signal(Arc::clone(&daemon_state)))
                .await?;
        }
        (true, true) => {
            let daemon_listener = TcpListener::bind(cli.daemon_addr).await?;
            let client_listener = TcpListener::bind(cli.client_addr).await?;
            tracing::info!(addr = %cli.daemon_addr, "mcsl-daemon listening");
            tracing::info!(addr = %cli.client_addr, "mcsl-client listening");

            let daemon_task = axum::serve(
                daemon_listener,
                build_daemon_router(Arc::clone(&daemon_state)),
            )
            .with_graceful_shutdown(shutdown_signal(Arc::clone(&daemon_state)));
            let client_task = axum::serve(client_listener, build_client_router(client_state))
                .with_graceful_shutdown(shutdown_signal(Arc::clone(&daemon_state)));

            tokio::try_join!(daemon_task, client_task)?;
        }
        (false, false) => unreachable!("conflicts_with prevents both flags being false"),
    }

    daemon_state.processes.shutdown_all();
    daemon_state.plugins.shutdown_all();
    Ok(())
}
