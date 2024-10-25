use color_eyre::eyre::Result;
use std::collections::HashSet;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::Receiver;
use tokio::net::TcpStream;

use crate::messages::*;
use crate::network::SocketHandler;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashSet<Uuid>>,
    id: Uuid,
    socket_handler: Mutex<SocketHandler>,
    rx: Mutex<Receiver<ChannelMsg>>,
    pub listen_addr: Mutex<SocketAddr>,
}

impl Peer {
    pub fn new(listen_port: u16) -> Peer {
        let (
            tx, 
            rx
        ) = mpsc::channel(32);
        let id = Uuid::new_v4();
        let listen_addr = SocketAddr::new("127.0.0.1".parse().unwrap(), listen_port);
        Peer {
            peer_set: Mutex::new(HashSet::new()),
            id,
            socket_handler: Mutex::new(SocketHandler::new(tx)),
            rx: Mutex::new(rx),
            listen_addr: Mutex::new(listen_addr)
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn start(self: Arc<Self>) -> Result<()> {
        let clone = self.clone();
        let addr = clone.socket_handler
                    .lock()
                    .await
                    .listen(&self.listen_addr.lock().await.clone()).await?;

        *self.listen_addr.lock().await = addr;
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
        sh.send(Message::Connect(self.id, self.listen_addr.lock().await.clone()), &addr).await?;
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn send(&self, msg: Message, dst: &SocketAddr) -> Result<()> {
        self.socket_handler.lock().await.send(msg, dst).await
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
        info!("Handling message: {:?}", msg);
        match msg {
            Message::Connect(uuid, listen_addr) => {
                if let Err(e) = self.socket_handler.lock().await.add_peer(&uuid, listen_addr, *sender).await {
                    error!("Failed to add peer: {} at addr {}: {}", uuid, sender, e);
                } else {
                    self.peer_set.lock().await.insert(uuid);
                }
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
                for (uuid, listen_addr) in peers.iter() {
                    if self.peer_set.lock().await.contains(uuid) {
                        continue;
                    } 
                    
                    else {
                        self.peer_set.lock().await.insert(*uuid);   
                        let mut sh = self.socket_handler.lock().await;
                        sh.connect(&listen_addr).await?;
                        self.send(Message::Connect(self.id, self.listen_addr.lock().await.clone()), &listen_addr).await?
                    }
                }
            }
        }
        Ok(())
    }
}
