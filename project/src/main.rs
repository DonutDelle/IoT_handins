use color_eyre::eyre::Result;
use std::sync::Arc;

mod messages;
mod peer;
use peer::Peer;

#[tokio::main]
async fn main() -> Result<()> {
    color_eyre::install()?;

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
