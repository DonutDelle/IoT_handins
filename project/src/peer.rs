use color_eyre::eyre::Result;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{info, instrument};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::Receiver;

use crate::messages::*;
use crate::network::SocketHandler;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashSet<Uuid>>,
    id: Uuid,
    socket_handler: Mutex<SocketHandler>,
    rx: Mutex<Receiver<(Message, SocketAddr)>>,
}

impl Peer {
    pub fn new() -> Peer {
        let (tx, rx) = mpsc::channel(32);
        let id = Uuid::new_v4();
        Peer {
            peer_set: Mutex::new(HashSet::new()),
            id,
            socket_handler: Mutex::new(SocketHandler::new(tx)),
            rx: Mutex::new(rx)
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn start(self: Arc<Self>, port: u16) -> Result<()> {
        let listen_addr = SocketAddr::new("127.0.0.1".parse().unwrap(), port);

        let clone = self.clone();

        clone.socket_handler
            .lock()
            .await
            .listen(&listen_addr).await?;

        tokio::spawn(async move {
            self.handle_channel().await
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
    async fn handle_channel(self: Arc<Self>) -> Result<()> {
        let mut rx = self.rx.lock().await;
        while let Some((msg, peer_addr)) = rx.recv().await {
            let clone = self.clone();
            tokio::spawn( async move {
                clone.handle_message(msg, &peer_addr).await
            });
        }
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_message(self: Arc<Self>, msg: Message, sender: &SocketAddr) -> Result<()> {
        info!("Handling {:?}", msg);
        match msg {
            Message::Connect(uuid) => {
                self.socket_handler.lock().await.add_peer(&uuid, sender).await;
                self.peer_set.lock().await.insert(uuid);
                info!("Done with connect");
            }
            Message::GetPeerList => {
                self.socket_handler
                    .lock()
                    .await
                    .send(
                        Message::PeerListResponse(
                            self.socket_handler.lock().await.get_peer_set().await
                        ),
                        sender,
                    )
                    .await?;
            }
            Message::PeerListResponse(peers) => {
                for (uuid, sender) in peers.iter() {
                    self.socket_handler.lock().await.add_peer(uuid, sender).await;
                    self.peer_set.lock().await.insert(*uuid);
                }
            }
        }
        Ok(())
    }
}
