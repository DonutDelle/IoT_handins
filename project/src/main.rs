use color_eyre::eyre::Result;
use std::sync::Arc;
use time::macros::format_description;
use tracing::info;
use tracing_subscriber::filter::{EnvFilter, LevelFilter};
use tracing_subscriber::fmt::time::OffsetTime;
use std::net::SocketAddr;
use time::UtcOffset;
use std::collections::HashSet;

mod messages;
mod network;
mod peer;
mod game_elements;
mod game;
mod cards;
use peer::Peer;
use messages::Message;
use game_elements::*;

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
    let p1 = Arc::new(Peer::new(0,Some("Alpha")));
    p1.clone().start().await?;
    let p1_port = p1.listen_addr.lock().await.clone().port();
    let mut peers: Vec<Arc<Peer>> = vec![];

    for i in 0..5 {
        let p = Arc::new(Peer::new(0,Some(&*format!("peer{}", i))));
        p.clone().start().await?;
        let p_clone = p.clone();
        tokio::spawn(async move {
            let _ = p_clone.connect("127.0.0.1", p1_port).await;
        });
        peers.push(p);
    }

    tokio::time::sleep(tokio::time::Duration::from_millis(5000)).await;

    for p in peers.iter() {
        p.send(Message::GetPeerList(p.id.clone()), &SocketAddr::new("127.0.0.1".parse()?, p1_port)).await?;
        // tokio::time::sleep(tokio::time::Duration::from_millis(50)).await;
    }


    // let p2 = Arc::new(Peer::new(0,Some("Bravo")));
    // p2.clone().start().await?;
    // let p2_clone = p2.clone();
    // tokio::spawn(async move {
    //     let _ = p2_clone.connect("127.0.0.1", p1_port).await;
    // });

    // tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;
    
    // let p2_port = p2.listen_addr.lock().await.clone().port();
    // let p3 = Arc::new(Peer::new(0,Some("Charlie")));
    // p3.clone().start().await?;
    // let addr = SocketAddr::new("127.0.0.1".parse()?, p2_port);
    // let p3_clone = p3.clone();
    // tokio::spawn(async move {
    //     let _ = p3_clone.connect("127.0.0.1", p2_port).await;
    // });
    // tokio::time::sleep(tokio::time::Duration::from_millis(3000)).await;
    // p3.send(Message::GetPeerList("Charlie".to_string()), &addr).await?;
    

    tokio::time::sleep(tokio::time::Duration::from_millis(1000)).await;

    println!("----------------------------------------------------------------------------------------------------");
    println!("Alpha peer set: {:?}", p1.peer_set.lock().await);
    
    for p in peers.iter() {
        println!("----------------------------------------------------------------------------------------------------");
        println!("{:?} peer set: {:?}", p.id ,p.peer_set.lock().await);
    };

    Ok(())
}

fn main() -> Result<()> {

    let card = Card::Card(Suit::Diamonds, Rank::Eight);
    let ser = bincode::serialize(&card);


    color_eyre::install()?;
    setup_tracing();
    run()
}
