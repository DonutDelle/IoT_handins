use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::str;
use std::sync::{Arc, Mutex};
use tokio::io::AsyncRead;
use tokio::io::BufReader;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use uuid::Uuid;

use crate::messages::*;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Arc<Mutex<HashMap<Uuid, SocketAddr>>>,
    id: Uuid,
}

impl Peer {
    pub fn new() -> Peer {
        Peer {
            peer_set: Arc::new(Mutex::new(HashMap::new())),
            id: Uuid::new_v4(),
        }
    }

    pub async fn start(self: Arc<Self>) {
        self.listen().await;
    }

    async fn listen(self: Arc<Self>) {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:9999")
            .await
            .expect("Failed to bind to address");

        loop {
            let (mut socket, addr): (TcpStream, SocketAddr) = listener.accept().await.unwrap();
            println!("Accepted connection from: {}", addr);
            let peer_handler = self.clone();
            tokio::spawn(async move {
                peer_handler.handle_socket(socket).await;
            });
        }
    }

    pub async fn connect(&self, ip: &str, port: u16) -> Result<(), Box<dyn std::error::Error>> {
        let addr = SocketAddr::new(ip.parse()?, port);

        let socket = TcpSocket::new_v4()?;
        let mut stream = socket.connect(addr).await?;

        let serialized = serde_json::to_string(&self.id).unwrap();
        let dto = MessageDTO {
            message_type: MessageType::Connect,
            payload: serialized,
        };

        let msg = serde_json::to_string(&dto)?;

        stream.write_all(&msg.into_bytes()).await?;
        stream.write_all(b"\n").await?;

        Ok(())
    }

    async fn handle_socket(self: Arc<Self>, mut socket: TcpStream) {
        let mut buf = String::new();
        let peer_addr = socket.peer_addr().unwrap();
        let mut reader = BufReader::new(&mut socket);

        loop {

            let bytes_read = reader
                .read_line(&mut buf)
                .await
                .expect("Failed to read data");

            if bytes_read == 0 {
                println!("Connection closed by peer: {}", peer_addr);
                break;
            }

            let msg: MessageDTO = serde_json::from_str(&buf).unwrap();

            match msg.message_type {
                MessageType::Connect => {
                    let uuid: Uuid = serde_json::from_str(&msg.payload).unwrap();
                    self.peer_set.lock().unwrap().insert(uuid, peer_addr);
                    println!("Peer set: {:?}", self.peer_set.lock().unwrap());
                }
            }
        }
    }
}
