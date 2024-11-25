#![allow(dead_code, unused_imports)]

use clap::Parser;
use color_eyre::eyre::Result;
use opentelemetry::global;
use rand::seq::SliceRandom;
use ratatui::layout::Rows;
use std::sync::Arc;
use time::macros::format_description;
use time::UtcOffset;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::Layer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode, KeyModifiers};
use ratatui::{text::Text, Frame, layout::{Constraint, Layout}, DefaultTerminal};
use ratatui::widgets::{Block, Row, Table, Paragraph, Borders};
use ratatui::prelude::*;
use strum::IntoEnumIterator;
use tui_input::{Input, InputRequest, StateChanged};
use std::str::FromStr;
use tokio::sync::oneshot;
use tokio::sync::Mutex;

mod game;
mod game_elements;
mod messages;
mod network;
mod peer;
mod mental_poker;
use peer::Peer;
use messages::Message;
use game_elements::*;
use tui::*;
mod test_util;
mod tests;
mod tui;

#[derive(Parser, Debug)]
#[command(about)]
struct Args {
    #[arg(short, long)]
    jaeger: bool,

    #[arg(short, long)]
    tui_only: bool,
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
        .with_file(true)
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
    }
}

fn input<T: FromStr>() -> Result<T, <T as FromStr>::Err> {
    let mut input: String = String::with_capacity(64); 

    std::io::stdin()
    .read_line(&mut input)
    .expect("Input could not be read");

    input.parse()
}

// #[tokio::main]
// async fn run_tui() -> Result<()> {
//     let terminal = ratatui::init();
//     let mut game = game::Game::new(vec!["Stacy".to_string(),"Adam".to_string()],"Adam".to_string()); //,"Konrad".to_string() 
//     game.deal_hands(vec![4,7,3]);
//     let new_game = Arc::new(Mutex::new(game));
//     App::new(new_game).run(terminal).await?;
//     ratatui::restore();
//     Ok(())
// }

#[tokio::main]
async fn run() -> Result<()> {
    let peer = Arc::new(Peer::new(0, None).await);
    peer.clone().start().await?;

    // println!("Own ID: {}. Listening on {}", peer.id, peer.get_listen_addr().await);
    // let game_arc = loop {
    //     let input: String = input()?;
    //     let args = input.split(' ').map(|s| s.trim()).collect::<Vec<&str>>();
    //     let pc = peer.clone();
    //     println!("{:?}", args);
    //     match args.as_slice() {
    //         ["connect", ip, port] => {
    //             let port = port.parse::<u16>().expect("Port must be a number");
    //             let other_id = pc.connect(ip, port).await?;

    //             let plm = Message::GetPeerList(pc.id.clone());
    //             pc.send(plm, &other_id).await?;
    //         }
    //         ["connect", port] => {
    //             let port = port.parse::<u16>().expect("Port must be a number");
    //             let other_id = pc.connect("127.0.0.1", port).await?;

    //             let plm = Message::GetPeerList(pc.id.clone());
    //             pc.send(plm, &other_id).await?;
    //         }
    //         ["announce"] => {
    //             let pcc = pc.clone();
    //             pcc.announce_game().await?;
    //             let (tx, rx) = oneshot::channel::<Arc<Mutex<game::Game>>>();
    //             pc.set_game_start_oneshot(tx).await;
    //             break rx.await?;
    //         }
    //         ["ready", id] => {
    //             let msg = Message::Ready(pc.id.clone());
    //             let (tx, rx) = oneshot::channel::<Arc<Mutex<game::Game>>>();
    //             pc.set_game_start_oneshot(tx).await;
    //             pc.send(msg, &id.to_string()).await?;
    //             println!("Sent ready message. Waiting for game to start...");
    //             break rx.await?;
    //         }
    //         _ => panic!("Invalid command")
    //     }
    // };

    // let terminal = ratatui::init();
    // App::new(game_arc).run(terminal).await?;
    // ratatui::restore();

    // run_tui().await?;
    Ok(())
}



fn main() -> Result<()> {
    let args = Args::parse();
    color_eyre::install()?;
    setup_tracing(args.jaeger);
    // if args.tui_only {
    //     run_tui()
    // } else {
    //     run()
    // }
    run()
}



