use color_eyre::eyre::Result;
use rand::Rng;
use std::collections::{HashMap, HashSet};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};

use crate::mental_poker::{self, MentalPoker};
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

    pub async fn send_many(&self, msg: Message, dsts: &Vec<PeerID>) -> Result<()> {
        for dst in dsts.iter() {
            self.send(msg.clone(), dst).await?;
        }
        Ok(())
    }
    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn broadcast(&self, msg: Message) -> Result<()> {
        let ps = self.peer_set.lock().await.clone();
        self.send_many(msg, &ps.into_iter().collect()).await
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
            Message::InitializeGame(dealer, participants, jokers) => {
                let s = self.clone();
                tokio::spawn(async move {
                    s.game_handler(dealer, participants, jokers).await;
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
    pub async fn dealer_shuffle(&self, mp: &MentalPoker, players: &Vec<PeerID>) -> Result<()> {
        let message = mp.dealer_shuffle_alpha();
        self.send_many(message, players).await
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn request_private_card(&self, mp: &MentalPoker, index: usize) -> Result<()> {
        let peer_set = self.peer_set.lock().await;
        if !mp.enc_cards.is_empty() {
            let mut rng = rand::thread_rng();
            let peer_index = rng.gen_range(0..(peer_set.len()));
            let peer_id = peer_set.iter().nth(peer_index).expect("could not get id");
            let message = mp.request_private_card(index, peer_id);
            self.send(message, peer_id).await
        } else {
            let dealer_id = &mp.dealer;
            let message = mp.request_private_card(index, dealer_id);
            self.send(message, &dealer_id).await
        }
    }

    pub async fn reveal_private_card(&self, mp: &MentalPoker, index: usize, players: &Vec<PeerID>) -> Result<()>  {
        let message: Message = mp.reveal_private_card(index);
        if mp.dealer == mp.id {
            for id in players {
                if *id == mp.id {continue};
                self.send(message.clone(), id).await?;
            }
            Ok(())
        } else {
            self.send(message, &mp.dealer).await?;
            Ok(())
        }
    }


    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn game_handler(self: Arc<Self>, dealer: PeerID, players: Vec<PeerID>, jokers: usize) -> Result<()> {
        let mut rx = self.game_rx.lock().await;
        let mut mp = MentalPoker::new(jokers, self.id.clone(), dealer);
        let mut game = Game::new(players.clone(), self.id.clone());

        self.dealer_shuffle(&mut mp, &players).await;

        loop {
            let msg = rx.recv().await.expect("Could not receive message");
            match msg {
                MentalPokerMessage::DealerShuffleAlpha(ref peer_id, _) => {
                    let new_message = mp.participant_shuffle_alpha(&msg);
                    self.send(new_message, peer_id).await?;
                }
                MentalPokerMessage::ParticipantShuffleAlpha(ref peer_id, _) => {
                    let new_message = mp.dealer_shuffle_beta(&msg);
                    self.send(new_message, peer_id).await?;
                }
                MentalPokerMessage::DealerShuffleBeta(ref from, _, _) => {
                    let new_message = mp.participant_shuffle_beta(&msg);
                    self.send(new_message, from).await?;
                }
                MentalPokerMessage::ParticipantShuffleBeta(ref from, ref to, _) => {
                    mp.dealer_shuffle_gamma(&msg);
                }
                MentalPokerMessage::RequestPrivateCard(ref from, _, index) => {
                    let message = mp.return_private_card(index, from.clone());
                    self.send(message, from).await?;
                }
                MentalPokerMessage::RespondPrivateCard(_, _, _, _) => {
                    let card = mp.card_from_message(Message::MentalPokerMsg(msg));
                    //do something with card
                }
                _ => {
                    error!("Unknown message type: {:?}", msg)
                }      
            }
        }
    }
}
