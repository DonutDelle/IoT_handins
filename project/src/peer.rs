use color_eyre::eyre::Result;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::str;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tracing::{instrument, debug, error, info, warn};
use uuid::Uuid;

use crate::messages::*;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashMap<Uuid, SocketAddr>>,
    id: Uuid,
}

impl Peer {
    pub fn new() -> Peer {
        Peer {
            peer_set: Mutex::new(HashMap::new()),
            id: Uuid::new_v4(),
        }
    }

    pub async fn start(self: Arc<Self>) {
        let _ = self.listen().await;
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn listen(self: Arc<Self>) -> Result<()> {
        let listener: TcpListener = TcpListener::bind("127.0.0.1:9999").await?;

        loop {
            let (socket, addr): (TcpStream, SocketAddr) = listener.accept().await?;
            debug!("Accepted connection from: {}", addr);
            let peer_handler = self.clone();
            tokio::spawn(async move {
                let _ = peer_handler.handle_socket(socket).await;
            });
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn connect(&self, ip: &str, port: u16) -> Result<()> {
        let addr = SocketAddr::new(ip.parse()?, port);

        let mut retries = 0;
        let mut stream = loop {
            match TcpStream::connect(&addr).await {
                Ok(stream) => break Ok(stream),
                e @ Err(_) => {
                    if retries > 3 {
                        break e;
                    };
                    retries += 1;
                    tokio::time::sleep(tokio::time::Duration::from_millis(250)).await;
                }
            }
        }?;

        let serialized = serde_json::to_string(&self.id)?;
        let dto = MessageDTO {
            message_type: MessageType::Connect,
            payload: serialized,
        };

        let msg = serde_json::to_string(&dto)?;

        stream.write_all(&msg.clone().into_bytes()).await?;
        stream.write_all(b"\n").await?;

        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_socket(self: Arc<Self>, mut socket: TcpStream) -> Result<()> {
        let mut buf = String::new();
        let peer_addr = socket.peer_addr()?;
        let mut reader = BufReader::new(&mut socket);

        loop {
            if let Ok(0) = reader.read_line(&mut buf).await {
                warn!("Connection closed by peer: {}", peer_addr);
                return Ok(());
            }

            let msg: MessageDTO = match serde_json::from_str(&buf) {
                Ok(msg) => msg,
                Err(e) => {
                    error!("Failed to parse message. Reason: {}, message: {}", e, buf);
                    continue;
                }
            };

            info!("Received message: {:?}", msg.message_type);

            match msg.message_type {
                MessageType::Connect => {
                    let uuid: Uuid = serde_json::from_str(&msg.payload)?;
                    self.peer_set
                        .lock()
                        .expect("Could not get peer set lock")
                        .insert(uuid, peer_addr);
                }
                MessageType::GetPeerList => {
                    
                }
            }
        }
    }
}
