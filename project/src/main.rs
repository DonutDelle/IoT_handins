use color_eyre::eyre::Result;
use std::sync::Arc;
use tracing::{debug, error, info, warn, span};
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use time::macros::format_description;

use time::UtcOffset;

mod messages;
mod peer;
use peer::Peer;

fn setup_tracing() {
    let env_filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::DEBUG.into())
        .with_env_var("RUST_LOG")
        .from_env_lossy();

    let offset = UtcOffset::current_local_offset().expect("should get local offset!");
    let timer = OffsetTime::new(offset, format_description!("[hour]:[minute]:[second].[subsecond digits:4]"));
    let subscriber = tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_timer(timer)
        // .with_line_number(true)
        // .with_file(true)
        .with_target(false)
        // .compact()
        .finish();
    tracing::subscriber::set_global_default(subscriber).expect("setting default subscriber failed");
}

#[tokio::main]
async fn run() -> Result<()> {
    let p1 = Arc::new(Peer::new());
    let p = p1.clone();
    tokio::spawn(async move {
        p.start().await;
    });

    // tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;

    for _ in 0..1 {
        let p = Arc::new(Peer::new());
        tokio::spawn(async move {
            p.connect("127.0.0.1", 9999)
                .await
                .expect("Failed to connect");
        });
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
    println!("Peer set: {:?}", p1.peer_set.lock().unwrap());
    Ok(())
}

fn main() -> Result<()> {
    color_eyre::install()?;
    setup_tracing();
    run()
}
