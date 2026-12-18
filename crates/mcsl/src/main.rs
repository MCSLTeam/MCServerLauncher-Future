use clap::Parser;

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
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt::init();
    let cli = Cli::parse();

    tracing::info!(
        protocol = mcsl_protocol::PROTOCOL_VERSION,
        daemon_only = cli.daemon_only,
        client_only = cli.client_only,
        "mcsl entrypoint initialized (skeleton)"
    );

    Ok(())
}
