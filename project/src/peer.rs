use color_eyre::eyre::Result;
use std::collections::HashSet;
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
    pub peer_set: Mutex<HashSet<Uuid>>,
    id: Uuid,
    socket_handler: Mutex<SocketHandler>,
}

impl Peer {
    pub fn new() -> Peer {
        Peer {
            peer_set: Mutex::new(HashSet::new()),
            id: Uuid::new_v4(),
            socket_handler: Mutex::new(SocketHandler::new()),
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn start(self: Arc<Self>) -> Result<()> {
        let listen_addr = SocketAddr::new("127.0.0.1".parse().unwrap(), 9999);
        tokio::spawn(async move {
            self.socket_handler
            .lock()
            .await
            .listen(&listen_addr).await
        });
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn connect(&self, ip: &str, port: u16) -> Result<()> {
        let addr = SocketAddr::new(ip.parse()?, port);

        let mut sh = self.socket_handler.lock().await;
        sh.connect(&addr).await?;
        sh.send(Message::Connect(self.id), &addr).await?;

        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_message(self: Arc<Self>, msg: Message, sender: &SocketAddr) -> Result<()> {
        match msg {
            Message::Connect(uuid) => {
                self.socket_handler.lock().await.add_peer(&uuid, sender);
                self.peer_set.lock().await.insert(uuid);
            }
            Message::GetPeerList => {
                self.socket_handler
                    .lock()
                    .await
                    .send(
                        Message::PeerListResponse(
                            self.socket_handler.lock().await.get_peer_set()
                        ),
                        &sender,
                    )
                    .await?;
            }
            Message::PeerListResponse(peers) => {
                for (uuid, sender) in peers.iter() {
                    self.socket_handler.lock().await.add_peer(&uuid, sender);
                    self.peer_set.lock().await.insert(*uuid);
                }
            }
        }
        Ok(())
    }
}
