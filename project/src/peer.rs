use color_eyre::eyre::Result;
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, warn, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::mental_poker::{self, MentalPoker};
use crate::messages::*;
use crate::network::SocketHandler;
use crate::game::Game;
use crate::game_elements::*;
use crate::tui::App;

#[derive(Debug)]
pub struct Peer {
    pub peer_set: Mutex<HashSet<PeerID>>,
    pub id: PeerID,
    pub socket_handler: Mutex<SocketHandler>,
    rx: Mutex<Receiver<ChannelMsg>>,
    pub listen_addr: Mutex<SocketAddr>,

    // Peers that are ready to play. Only valid if host has announced a game.
    pub ready_peers: Mutex<Option<HashSet<PeerID>>>, 

    pub game_rx: Mutex<Receiver<MentalPokerMessage>>,
    pub game_tx: Mutex<Sender<MentalPokerMessage>>,
}

impl Peer {
    pub fn new(listen_port: u16, name: Option<&str>) -> Peer {
        let (
            tx, 
            rx
        ) = mpsc::channel(32); 

        let (
            game_tx,
            game_rx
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
            ready_peers: Mutex::new(None),
            game_rx: Mutex::new(game_rx),
            game_tx: Mutex::new(game_tx)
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

    pub async fn send_many(&self, msg: Message, dsts: &[PeerID]) -> Result<()> {
        for dst in dsts.iter() {
            self.send(msg.clone(), dst).await?;
        }
        Ok(())
    }
    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn broadcast(&self, msg: Message) -> Result<()> {
        let ps = self.peer_set.lock().await.clone();
        let dsts = ps.into_iter().collect::<Vec<PeerID>>();
        self.send_many(msg, &dsts).await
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
            // Connect and ConnectReponse are handled in the socket handler. We just need the id from Connect to add to the peer set.
            Message::Connect(id, _) => {
                self.peer_set.lock().await.insert(id); 
            }
            Message::ConnectResponse(_, _) => {
                error!("Received ConnectResponse message. This should not happen!");
            },
            Message::Ready(participant) => {
                let mut lock = self.ready_peers.lock().await;
                if let Some(set) = lock.as_mut() {
                    set.insert(participant);
                } else {
                    warn!("Received Ready message, but no game has been announced.");
                }
            }
            Message::AnnounceGame(host) => {
                info!("Received game announcement from host: {}. Autojoining...", host);
                let msg = Message::Ready(self.id.clone());
                self.send(msg, &host).await?;
            }
            Message::InitializeGame(dealer, participants, jokers) => {
                let s = self.clone();
                tokio::spawn(async move {
                    let _ = s.game_handler(dealer, participants, jokers).await;
                });
            }
            Message::MentalPokerMsg(m) => {
                self.game_tx.lock().await.send(m).await?;
            }
        }
        Ok(())
    }

    // GAME HANDLING BEYOND THIS POINT

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn announce_game(self: Arc<Self>) -> Result<()> {
        self.broadcast(Message::AnnounceGame(self.id.clone())).await?;

        let mut lock = self.ready_peers.lock().await;
        *lock = Some(HashSet::new());
        drop(lock);

        info!("Announced game. Waiting for players to join.");
        tokio::time::sleep(tokio::time::Duration::from_secs(5)).await; 

        let lock = self.ready_peers.lock().await;
        let participants = lock.clone().expect("No participant set. Should not happen");
        drop(lock);

        if participants.is_empty() {
            warn!("No participants joined the game. Cancelling game.");
            self.ready_peers.lock().await.take();
            return Ok(());
        } else {
            info!("All participants joined the game. Starting game...");
            let participants: Vec<PeerID> = participants.into_iter().collect();
            let msg = Message::InitializeGame(self.id.clone(), participants.clone(), 3);
            self.send_many(msg, &participants).await?;
        }

        Ok(())
    }


    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn game_handler(self: Arc<Self>, dealer: PeerID, players: Vec<PeerID>, jokers: usize) -> Result<()> {
        let mut rx = self.game_rx.lock().await;
        let mut mp = MentalPoker::new(jokers, self.id.clone(), players.clone());
        let mut game = Game::new(players.clone(), self.id.clone());

        let terminal = ratatui::init();
        // let mut app = App::new(&game);
        // tokio::spawn(async move {
        //     let _ = app.run(terminal, &game).await;
        // });

        loop {
            let msg = rx.recv().await.expect("Could not receive message");
            match msg {
                _ => {
                    error!("Unknown message type: {:?}", msg)
                }      
            }
        }
    }
}
