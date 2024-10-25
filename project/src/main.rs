use color_eyre::eyre::Result;
use std::sync::Arc;
use time::macros::format_description;
use tracing::info;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::time::OffsetTime;

use time::UtcOffset;

mod messages;
mod network;
mod peer;
use peer::Peer;

fn setup_tracing() {
    let env_filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::DEBUG.into())
        .with_env_var("RUST_LOG")
        .from_env_lossy();

    let offset = UtcOffset::current_local_offset().expect("should get local offset!");
    let timer = OffsetTime::new(
        offset,
        format_description!("[minute]:[second].[subsecond digits:4]"),
    );
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_timer(timer)
        .with_line_number(true)
        // .with_file(true)
        .with_target(false)
        // .compact()
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");
}

#[tokio::main]
async fn run() -> Result<()> {
    let p1 = Arc::new(Peer::new(9999));
    let p = p1.clone();
    p.start().await?;

    for _ in 0..1 {
        // Find available port

        let p = Arc::new(Peer::new(8888));
        p.clone().start().await?;
        tokio::spawn(async move {
            let _ = p.connect("127.0.0.1", 9999).await;
        });
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(2500)).await;
    Ok(())
}

fn main() -> Result<()> {
    color_eyre::install()?;
    setup_tracing();
    run()
}
