use color_eyre::eyre::Result;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::str;
use std::sync::Arc;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Mutex;
use tracing::{debug, error, info, instrument, warn};
use uuid::Uuid;

use crate::messages::*;
use crate::network::SocketHandler;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashMap<Uuid, SocketAddr>>,
    id: Uuid,
    socket_handler: Mutex<SocketHandler>,
}

impl Peer {
    pub fn new() -> Peer {
        Peer {
            peer_set: Mutex::new(HashMap::new()),
            id: Uuid::new_v4(),
            socket_handler: Mutex::new(SocketHandler::new()),
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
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
                let _ = peer_handler.handle_message(socket).await;
            });
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn connect(&self, ip: &str, port: u16) -> Result<()> {
        let addr = SocketAddr::new(ip.parse()?, port);

        self.socket_handler
            .lock()
            .await
            // .expect("Could not get lock")
            .connect(&addr)
            .await?;
        self.socket_handler
            .lock()
            .await
            // .expect("Could not get lock")
            .send(Message::Connect(self.id), &addr)
            .await?;

        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_message(self: Arc<Self>, mut socket: TcpStream) -> Result<()> {
        let mut buf = String::new();
        let peer_addr = socket.peer_addr()?;
        let mut reader = BufReader::new(&mut socket);

        loop {
            if let Ok(0) = reader.read_line(&mut buf).await {
                warn!("Connection closed by peer: {}", peer_addr);
                return Ok(());
            }

            let msg: Message = match serde_json::from_str(&buf) {
                Ok(msg) => msg,
                Err(e) => {
                    error!("Failed to parse message. Reason: {}, message: {}", e, buf);
                    continue;
                }
            };

            info!("Received message: {:?}", msg);

            match msg {
                Message::Connect(uuid) => {
                    self.peer_set.lock().await.insert(uuid, peer_addr);
                }
                Message::GetPeerList => {
                    self.socket_handler
                        .lock()
                        .await
                        .send(
                            Message::PeerListResponse(
                                self.peer_set
                                    .lock()
                                    .await
                                    .iter()
                                    .map(|(k, v)| (k.clone(), v.clone()))
                                    .collect(),
                            ),
                            &peer_addr,
                        )
                        .await?;
                }
                Message::PeerListResponse(peers) => {
                    self.peer_set.lock().await.extend(peers);
                }
            }
        }
    }
}
