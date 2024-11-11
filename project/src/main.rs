use clap::Parser;
use color_eyre::eyre::Result;
use opentelemetry::global;
use std::net::SocketAddr;
use std::sync::Arc;
use time::macros::format_description;
use time::UtcOffset;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::prelude::*;
use tracing_subscriber::Layer;
use tracing_subscriber::{fmt, layer::SubscriberExt, util::SubscriberInitExt};

mod game;
mod game_elements;
mod BasicPadding;
mod messages;
mod network;
mod peer;
mod cards;
use peer::Peer;
use messages::Message;
use game_elements::*;
mod test_util;
mod tests;

#[derive(Parser, Debug)]
#[command(about)]
struct Args {
    #[arg(short, long)]
    jaeger: bool,
}

fn setup_tracing(enable_jaeger: bool) {
    let env_filter = EnvFilter::builder()
        .with_default_directive(LevelFilter::DEBUG.into())
        .with_env_var("RUST_LOG")
        .from_env_lossy();

    let offset = UtcOffset::current_local_offset().expect("should get local offset!");
    let timer = OffsetTime::new(
        offset,
        format_description!("[minute]:[second].[subsecond digits:4]"),
    );

    let c_layer = console_subscriber::spawn();
    let subscriber = tracing_subscriber::fmt::layer()
        // .with_file(true)
        // .compact()
        .with_timer(timer)
        .with_line_number(true)
        .with_target(false)
        .with_filter(env_filter);

    global::set_text_map_propagator(opentelemetry_jaeger::Propagator::new());
    let tracer = opentelemetry_jaeger::new_pipeline()
        .with_service_name("rovhul")
        .install_simple()
        .expect("Could not install opentelemetry tracer");

    let sub = tracing_subscriber::registry()
        .with(c_layer)
        .with(subscriber);

    if enable_jaeger {
        sub.with(tracing_opentelemetry::layer().with_tracer(tracer))
            .init();
    } else {
        sub.init();
    }
}

#[tokio::main]
async fn run() -> Result<()> {
    use test_util::*;

    let peers = create_peers(3);
    start_peers(&peers).await;

    let p0_addr = peers[0].get_listen_addr().await;
    for p in peers.iter().skip(1) {
        peer_connect(p, p0_addr.port()).await;
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(100)).await;

    for p in peers.iter().skip(1) {
        verify_connected(&[peers[0].clone(), p.clone()]).await;

        let msg = Message::GetPeerList(p.id.clone());
        p.send(msg, &p0_addr)
            .await
            .expect("Could not send GetPeerList");
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

    verify_connected(&peers).await;

    Ok(())
}

fn main() -> Result<()> {
    let args = Args::parse();
    color_eyre::install()?;
    setup_tracing(args.jaeger);
    run()
}
