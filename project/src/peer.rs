use color_eyre::eyre::Result;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::cards::Cards;
use crate::messages::*;
use crate::network::SocketHandler;
use crate::game::Game;
use crate::game_elements::*;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashSet<PeerID>>,
    pub id: PeerID,
    pub socket_handler: Mutex<SocketHandler>,
    rx: Mutex<Receiver<ChannelMsg>>,
    pub listen_addr: Mutex<SocketAddr>,
    pub mental_poker: Mutex<Option<Cards>>,
    pub game: Game,
    game_tx: Mutex<Sender<Move>>,
}

impl Peer {
    pub fn new(listen_port: u16, name: Option<&str>) -> Peer {
        let (
            tx, 
            rx
        ) = mpsc::channel(32);  

        let (game_tx,
             game_rx,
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
            socket_handler: Mutex::new(SocketHandler::new(id.clone(), tx)),
            rx: Mutex::new(rx),
            listen_addr: Mutex::new(listen_addr),
            mental_poker: Mutex::new(None),
            game: Game::new(vec![], id, game_rx),
            game_tx: Mutex::new(game_tx),
        }
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_socket_map_keys(&self) -> Vec<PeerID> {
        self.socket_handler.lock().await.socket_tx_map.lock().await.keys().cloned().collect()
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_id_map(&self) -> HashMap<PeerID, SocketAddr> {
        self.socket_handler.lock().await.id_map.lock().await.clone()
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn get_listen_addr(&self) -> SocketAddr {
        *self.listen_addr.lock().await
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn start(self: Arc<Self>) -> Result<()> {
        let clone = self.clone();
        let addr = clone.socket_handler
                    .lock()
                    .await
                    .listen(&self.get_listen_addr().await).await?;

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
        let pid = sh.connect(&addr, &self.get_listen_addr().await).await?;
        self.peer_set.lock().await.insert(pid);
        Ok(())
    }

    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn send(&self, msg: Message, dst: &PeerID) -> Result<()> {
        self.socket_handler.lock().await.send(msg, dst).await
    }
    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn broadcast(&self, msg: Message) -> Result<()> {
        let ps = self.peer_set.lock().await.clone();
        for id in ps.iter() {
            self.send(msg.clone(), id).await?;
        }
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_channel(self: Arc<Self>) -> Result<()> {
        let mut rx = self.rx.lock().await;
        while let Some((msg, id)) = rx.recv().await {
            let clone = self.clone();
            tokio::spawn( async move {
                clone.handle_message(msg, &id).await
            });
        }
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    async fn handle_message(self: Arc<Self>, msg: Message, sender: &PeerID) -> Result<()> {
        info!("Handling message: {:?}", msg);
        match msg {
            Message::GetPeerList(_sender_id) => {
                let mut sh = self.socket_handler.lock().await;
                let pm = sh.get_peer_map().await;
                info!("Responding with list of peers: {:?}", pm);
                sh.send(
                    Message::PeerListResponse(pm),
                    sender,
                ).await?;
            }
            Message::PeerListResponse(peers) => {
                let own_addr = self.get_listen_addr().await;
                for (id, listen_addr) in peers.iter() {
                    let ps = self.peer_set.lock().await;
                    let already_connected = ps.contains(id);
                    drop(ps);
                    if already_connected || *listen_addr == own_addr {
                        continue;
                    } else {
                        let ip = listen_addr.ip().to_string();
                        let port = listen_addr.port();
                        self.connect(&ip, port).await?;
                    }
                }
                debug!("New peer list: {:?}", self.peer_set.lock().await);
            }
            Message::GameMove(id, m) => {
                debug!("I received move: {:?} from {:?}", m, id);
            }
            // Connect and ConnectReponse are handled in the socket handler. We just need the id from Connect to add to the peer set.
            Message::Connect(id, _) => {
                self.peer_set.lock().await.insert(id); 
            }
            Message::ConnectResponse(_, _) => {
                error!("Received ConnectResponse message. This should not happen!");
            }
            _ => {
                error!("Unknown message type: {:?}", msg);
            }
        }
        Ok(())
    }

    // GAME HANDLING BEYOND THIS POINT


    #[instrument(skip_all, fields(id = %self.id))]
    pub fn setup_mental_poker(&mut self ,dealer: PeerID, jokers: usize) {
        let cards = Cards::new(jokers, self.id.clone(), dealer);
        self.mental_poker = Mutex::new(Some(cards));
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn dealer_shuffle(&self) {
        let message = self.mental_poker.lock().expect("mental poker instance not initialized").dealer_shuffle_alpha(self.peer_set.lock().await.len());
        self.broadcast(message);
    }
}
