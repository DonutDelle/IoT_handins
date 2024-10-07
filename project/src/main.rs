use tokio::net::{TcpListener, TcpStream};
use tokio::io::{AsyncWriteExt, AsyncReadExt};
use std::sync::Arc;

mod peer;
use peer::Peer;
use tokio::spawn;



#[tokio::main]
async fn main() {
    let mut p1 = Arc::new(Peer::new());
    let p = p1.clone();
    tokio::spawn(async move {
        p.start().await;
    });
        // p1.start().await;
        // println!("here");
    tokio::time::sleep(tokio::time::Duration::from_secs(2)).await;

    for _ in 0..10 {
        let p = Arc::new(Peer::new());
        println!("here");
        tokio::spawn(async move {
            p.connect("127.0.0.1", 9999).await.expect("Failed to connect");
        });
    }

    tokio::time::sleep(tokio::time::Duration::from_secs(10)).await;
    dbg!(&p1.peer_set);
}
// #[tokio::main]
// async fn main() {
//     println!("Hello, world!");

//     let listener = TcpListener::bind("127.0.0.1:8080").await.unwrap();

//     loop {
//         let (socket, addr) = listener.accept().await.unwrap();
//         println!("Accepted connection from: {}", addr);

//         tokio::spawn(async move {
//             handle_socket(socket).await;
//         });
        
//     }
// }

// async fn handle_socket(mut socket: TcpStream) {
//     let _ = socket.write_all(b"Hello from Rust!\n").await;

//     loop {
//         let mut buf: Vec<u8> = vec![];

//         socket.read_buf(&mut buf).await.expect("Failed to read data");
//         if buf.is_empty() {
//             break;
//         }
//         socket.write_all(&buf).await.expect("Failed to write data");
//     }
//     println!("Connection closed");
// }
