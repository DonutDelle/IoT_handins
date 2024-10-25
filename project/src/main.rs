use color_eyre::eyre::Result;
use std::sync::Arc;
use time::macros::format_description;
use tracing::info;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::time::OffsetTime;
use std::net::SocketAddr;
use time::UtcOffset;

mod messages;
mod network;
mod peer;
use peer::Peer;
use messages::Message;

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

    // for _ in 0..1 {
    //     // Find available port

    // }
    let p2 = Arc::new(Peer::new(0));
    p2.clone().start().await?;
    let p2_clone = p2.clone();
    tokio::spawn(async move {
        let _ = p2_clone.connect("127.0.0.1", 9999).await;
    });

    
    tokio::time::sleep(tokio::time::Duration::from_millis(2500)).await;
    let connect_port = p2.listen_addr.lock().await.clone().port();

    let p3 = Arc::new(Peer::new(0));
    p3.clone().start().await?;
    let addr = SocketAddr::new("127.0.0.1".parse()?, connect_port);
    tokio::spawn(async move {
        let _ = p3.connect("127.0.0.1", connect_port).await;
        let _ = p3.send(Message::GetPeerList, &addr).await;
    });
    

    tokio::time::sleep(tokio::time::Duration::from_millis(2500)).await;
    Ok(())
}

fn main() -> Result<()> {
    color_eyre::install()?;
    setup_tracing();
    run()
}
