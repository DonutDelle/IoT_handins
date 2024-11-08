use color_eyre::eyre::Result;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::Receiver;

use crate::messages::*;
use crate::network::SocketHandler;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashSet<String>>,
    pub id: String,
    socket_handler: Mutex<SocketHandler>,
    rx: Mutex<Receiver<ChannelMsg>>,
    pub listen_addr: Mutex<SocketAddr>,
}

impl Peer {
    pub fn new(listen_port: u16, name: Option<&str>) -> Peer {
        let (
            tx, 
            rx
        ) = mpsc::channel(32);  
        
        let id: PeerID = if let Some(n) = name {
            n.to_string()
        } else {
            Uuid::new_v4().to_string()
        };

        let listen_addr = SocketAddr::new("127.0.0.1".parse().unwrap(), listen_port);
        Peer {
            peer_set: Mutex::new(HashSet::new()),
            id: id.clone(),
            socket_handler: Mutex::new(SocketHandler::new(id, tx)),
            rx: Mutex::new(rx),
            listen_addr: Mutex::new(listen_addr)
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_socket_map_keys(&self) -> Vec<SocketAddr> {
        dbg!(1);
        let sh = self.socket_handler.lock().await;
        dbg!(2);
        let keys = sh.socket_map.lock().await.keys().cloned().collect();
        dbg!("2 done");
        keys
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_id_map(&self) -> HashMap<String, SocketAddr> {
        dbg!(3);
        let sh = self.socket_handler.lock().await;
        dbg!(4);
        let id_map = sh.id_map.lock().await.clone();
        id_map
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_listen_addr(&self) -> SocketAddr {
        dbg!(5);
        *self.listen_addr.lock().await
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn start(self: Arc<Self>) -> Result<()> {
        let clone = self.clone();
        dbg!(6);
        let addr = clone.socket_handler
                    .lock()
                    .await
                    .listen(&self.get_listen_addr().await).await?;

        dbg!(7);
        *self.listen_addr.lock().await = addr;
        tokio::spawn(async move {
            self.handle_channel().await
        });
        
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn connect(&self, ip: &str, port: u16) -> Result<()> {
        let addr = SocketAddr::new(ip.parse()?, port);
        dbg!(8);
        let mut sh = self.socket_handler.lock().await;
        sh.connect(&addr).await?;
        let msg = Message::Connect(self.id.clone(), self.get_listen_addr().await);
        sh.send(msg, &addr).await?;
        Ok(())
    }

    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn send(&self, msg: Message, dst: &SocketAddr) -> Result<()> {
        dbg!(9);
        self.socket_handler.lock().await.send(msg, dst).await
    }
    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn broadcast(&self, msg: Message) -> Result<()> {
        dbg!(10);
        let sh = self.socket_handler.lock().await;
        dbg!(11);
        let ps = self.peer_set.lock().await.clone();
        for id in ps.iter() {
            let addr = sh.get_peer_addr(id).await.expect("Could not find peer addr");
            self.send(msg.clone(), &addr).await?;
        }
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_channel(self: Arc<Self>) -> Result<()> {
        dbg!(12);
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
            Message::Connect(id, listen_addr) => {
                dbg!(13);
                if let Err(e) = self.socket_handler.lock().await.add_peer(id.clone(), listen_addr, *sender).await {
                    error!("Failed to add peer: {} at addr {}: {}", id, sender, e);
                } else {
                    dbg!(14);
                    self.peer_set.lock().await.insert(id);
                }
                self.send(Message::ConnectResponse(self.id.clone(), self.get_listen_addr().await), &listen_addr).await?;
            }
            Message::GetPeerList(sender_id) => {
                dbg!(15);
                let mut sh = self.socket_handler.lock().await;
                let receiver = sh.get_peer_addr(&sender_id).await.expect("Could not find sender addr");
                let pm = sh.get_peer_map().await;
                info!("Here is my list of peers you can get: {:?}", pm);
                sh.send(
                    Message::PeerListResponse(pm),
                    &receiver,
                ).await?;
            }
            Message::PeerListResponse(peers) => {
                let own_addr = self.get_listen_addr().await;
                dbg!(16);
                let mut sh = self.socket_handler.lock().await;
                dbg!(17);
                let mut ps = self.peer_set.lock().await;
                for (id, listen_addr) in peers.iter() {
                    if ps.contains(id) || *listen_addr == own_addr {
                        continue;
                    } else {
                        ps.insert(id.clone());
                        sh.connect(listen_addr).await?;
                        self.send(Message::Connect(self.id.clone(), own_addr), listen_addr).await?
                    }
                }
                debug!("New peer list: {:?}", ps);
            }
            Message::ConnectResponse(id, listen_addr) => {
                dbg!(18);
                let mut sh = self.socket_handler.lock().await;
                dbg!(19);
                self.peer_set.lock().await.insert(id.clone());
                sh.add_to_id_map(id, listen_addr).await?;
            }
            Message::GameMove(id, m) => {
                debug!("I received move: {:?} from {:?}", m, id);
            }
        }
        Ok(())
    }
}
