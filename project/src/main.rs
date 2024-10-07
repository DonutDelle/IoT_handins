use std::sync::Arc;

mod peer;
mod messages;
use peer::Peer;

#[tokio::main]
async fn main() {
    let p1 = Arc::new(Peer::new());
    let p = p1.clone();
    tokio::spawn(async move {
        p.start().await;
    });
    // p1.start().await;
    // println!("here");
    tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

    for _ in 0..1 {
        let p = Arc::new(Peer::new());
        tokio::spawn(async move {
            p.connect("127.0.0.1", 9999)
                .await
                .expect("Failed to connect");
        });
    }

    tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
    dbg!(&p1.peer_set);
}
