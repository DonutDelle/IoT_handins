use color_eyre::eyre::Result;
use rand::Rng;
use tracing_subscriber::fmt::format::Format;
use std::collections::{HashMap, HashSet};
use std::net::{IpAddr, SocketAddr};
use std::ops::Add;
use std::sync::Arc;
use tokio::sync::Mutex;
use tracing::{error, warn, info, instrument, debug};
use uuid::Uuid;
use tokio::sync::mpsc;
use tokio::sync::mpsc::{Receiver, Sender};
use ratatui::text::Line;
use ratatui::style::*;
use owo_colors::OwoColorize;
use local_ip_address::local_ip;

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

    pub log_tx: Mutex<Sender<(String,LogColor)>>,

    pub command_rx: Mutex<Receiver<String>>,

    pub tui: Mutex<App>,

    pub game: Arc<Mutex<Game>>,

    pub messages: Mutex<usize>
}

impl Peer {
    pub async fn new(listen_port: u16, name: Option<&str>) -> Peer {
        let (
            tx, 
            rx
        ) = mpsc::channel(32); 

        let (
            game_tx,
            game_rx
        ) = mpsc::channel(32);

        let (
            command_tx,
            command_rx
        ) = mpsc::channel(32);

        let (
            log_tx,
            log_rx
        ) = mpsc::channel(32);
        
        let id: PeerID = if let Some(n) = name {
            n.to_string()
        } else {
            Uuid::new_v4().to_string().split('-').next().unwrap().to_string()
        };

        // let listen_addr = SocketAddr::new("0.0.0.0".parse().unwrap(), listen_port);
        let listen_addr = SocketAddr::new(local_ip().unwrap(), listen_port);

        let game = Arc::new(Mutex::new(Game::new(vec![id.clone()], id.clone())));
        game.lock().await.deal_hands(vec![0]);

        let tui = App::new(game.clone(), command_tx, log_rx);

        Peer {
            peer_set: Mutex::new(HashSet::new()),
            id: id.clone(),
            socket_handler: Mutex::new(SocketHandler::new(id.clone(), tx)),
            rx: Mutex::new(rx),
            listen_addr: Mutex::new(listen_addr),
            ready_peers: Mutex::new(None),
            game_rx: Mutex::new(game_rx),
            game_tx: Mutex::new(game_tx),
            command_rx: Mutex::new(command_rx),
            log_tx: Mutex::new(log_tx),
            tui: Mutex::new(tui),
            game,
            messages: Mutex::new(0)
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
        self.log_tx.lock().await.send((format!("Listening on {}", addr),LogColor::Blue)).await?;

        let sc = self.clone();
        tokio::spawn(async move {
            sc.handle_channel().await
        });
        
        let sc = self.clone();
        let gc = self.tui.lock().await.game.clone();
        tokio::spawn(async move {
            loop {
                let cmd = sc.clone().command_rx.lock().await.recv().await.expect("Could not receive command");
                let _ = sc.clone().handle_command(gc.clone(), cmd).await;
            }
        });

        let terminal = ratatui::init();
        self.tui.lock().await.run(terminal).await?;

        ratatui::restore();     
        Ok(())
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn connect(&self, ip: &str, port: u16) -> Result<PeerID> {
        let addr = SocketAddr::new(ip.parse()?, port);
        let mut sh = self.socket_handler.lock().await;
        let pid = sh.connect(&addr, &self.get_listen_addr().await).await?;
        self.peer_set.lock().await.insert(pid.clone());
        Ok(pid)
    }

    
    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn send(&self, msg: Message, dst: &PeerID) -> Result<()> {
        self.socket_handler.lock().await.send(msg, dst).await
    }

    pub async fn send_many(&self, msg: Message, dsts: &[PeerID]) -> Result<()> {
        for dst in dsts.iter() {
            if dst == &self.id {
                continue;
            }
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
        let mut lock = self.messages.lock().await;
        *lock = lock.add(1);
        drop(lock);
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
                self.log_tx.lock().await.send((format!("Received connect from {}", id),LogColor::Blue)).await?;
                self.peer_set.lock().await.insert(id); 
            }
            Message::ConnectResponse(_, _) => {
                error!("Received ConnectResponse message. This should not happen!");
            },
            Message::Ready(participant) => {
                self.log_tx.lock().await.send((format!("{} is ready", participant), LogColor::Blue)).await?;
                let mut lock = self.ready_peers.lock().await;
                if let Some(set) = lock.as_mut() {
                    set.insert(participant);
                } else {
                    warn!("Received Ready message, but no game has been announced.");
                }
            }
            Message::AnnounceGame(host) => {
                info!("Received game announcement from host: {}", host);
                self.log_tx.lock().await.send((format!("Received game announcement from host: {}. Waiting for start...", host), LogColor::Blue)).await?;
            }
            Message::InitializeGame(dealer, participants, jokers) => {
                self.log_tx.lock().await.send((format!("Received game initialization message from {}", dealer), LogColor::Blue)).await?;
                let s = self.clone();
                tokio::spawn(async move {
                    let _ = s.game_handler(participants, jokers).await;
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
        tokio::time::sleep(tokio::time::Duration::from_secs(10)).await; 

        let lock = self.ready_peers.lock().await;
        let mut participants = lock.clone().expect("No participant set. Should not happen");
        drop(lock);

        if participants.is_empty() {
            warn!("No participants joined the game. Cancelling game.");
            self.ready_peers.lock().await.take();
            return Ok(());
        } else {
            info!("All participants joined the game. Starting game...");
            participants.insert(self.id.clone());
            let mut participants: Vec<PeerID> = participants.into_iter().collect();
            participants.sort();
            let msg = Message::InitializeGame(self.id.clone(), participants.clone(), 3);
            self.send_many(msg, &participants).await?;
            let s = self.clone();
            tokio::spawn(async move {
                let _ = s.game_handler(participants, 3).await;
            });
        }

        Ok(())
    }

    async fn initial_shuffle(&self, first_peer: &mut MentalPoker) {
        let message = first_peer.initial_shuffle();
        let next = first_peer.get_next_peer();
        let _ = self.send(message, &next).await;
    }

    #[instrument(skip_all, fields(id = %self.id))]
    pub async fn game_handler(self: Arc<Self>, players: Vec<PeerID>, jokers: usize) -> Result<()> {
        self.log_tx.lock().await.send(("Starting game".to_string(), LogColor::Blue)).await?;
        let mut rx = self.game_rx.lock().await;
        let mut mp = MentalPoker::new(jokers, self.id.clone(), players.clone());
        // let game = Arc::new(Mutex::new(Game::new(players.clone(), self.id.clone())));

        self.log_tx.lock().await.send(("Shuffling...".to_string(), LogColor::Blue)).await?;
        if mp.id == mp.peer_chain[0] {
            self.initial_shuffle(&mut mp).await;
        }

        loop {
            let msg = rx.recv().await.expect("Could not receive message");
            match msg {
                MentalPokerMessage::Step1Shuffle(deck) => {
                    let message = 
                        if mp.id == mp.peer_chain[0] {
                            mp.step_2_shuffle(&deck)
                        } else {
                            mp.step_1_shuffle(&deck)
                        };
                    self.send(message, &mp.get_next_peer()).await?;
                }
                MentalPokerMessage::Step2Shuffle(deck) => {
                    let message = mp.step_2_shuffle(&deck);
                    if mp.id == mp.peer_chain[mp.peer_chain.len() - 1] {
                        let messages = mp.deal_cards();
                        for m in messages {
                            match m {
                                Message::MentalPokerMsg(MentalPokerMessage::DealCards(ref id, _, _, _)) => {
                                    self.send(m.clone(), id).await?;
                                }
                                _ => panic!("could not deal cards")
                            }
                        }
                    } else {
                        self.send(message, &mp.get_next_peer()).await?;
                    }
                }
                MentalPokerMessage::DealCards(ref _id, keys, enc_cards, deals) => {
                    let messages =  mp.recieve_shuffled_deck(&keys, &enc_cards, &deals);
                    for m in messages {
                        match m {
                            Message::MentalPokerMsg(MentalPokerMessage::SendRespectiveCardKeys(ref id, _)) => {
                                self.send(m.clone(), id).await?;
                            }
                            _ => panic!("could not handle recieved cards")
                        } 
                    }
                    if mp.is_done() {
                        break;
                    }
                }
                MentalPokerMessage::SendRespectiveCardKeys(_, keys) => {
                    mp.recieve_keys(&keys);
                    if mp.is_done() {
                        break;
                    }
                }
                _ => {
                    error!("Unknown message type: {:?}", msg)
                }      
            }
        }
        self.log_tx.lock().await.send(("Done shuffling".to_string(), LogColor::Blue)).await?;

        let msg_lock = self.messages.lock().await;
        let msg_send = (*msg_lock).clone();
        drop(msg_lock);

        self.log_tx.lock().await.send((format!("Messages so far: {}", msg_send), LogColor::Blue)).await?;

        let mut game_lock = self.game.lock().await;
        game_lock.update_players(&players);
        game_lock.set_own_hand(mp.return_hand());
        self.log_tx.lock().await.send(("own hand set".to_string(), LogColor::Blue)).await?;

        let mut hand_sizes = mp.hand_sizes.clone();
        hand_sizes.sort_by(|a,b| a.0.cmp(&b.0));
        let hand_sizes: Vec<usize> = hand_sizes.into_iter().map(|(_id, size)| size).collect();
        game_lock.deal_hands(hand_sizes);
        game_lock.deck = mp.card_list.clone();
        self.log_tx.lock().await.send(("dealt hands".to_string(), LogColor::Blue)).await?;
        drop(game_lock);

        // self.tui.lock().await.set_game(game.clone());
        self.log_tx.lock().await.send(("tui game sat".to_string(), LogColor::Blue)).await?;

        loop {
            let msg = rx.recv().await.expect("Could not receive message");
            // self.log_tx.lock().await.send((format!("game got msg: {:?}",&msg),LogColor::Green)).await?;
            match msg {
                MentalPokerMessage::GameMove(_mover, next_move) => {
                    let _move_result = self.game.lock().await.make_move(&next_move);
                    let maybe_winner = self.game.lock().await.get_winner();
                    if let Some(winner) = maybe_winner {
                        self.log_tx.lock().await.send((format!("{} Won!!!",winner),LogColor::Green)).await?;
                        let message = mp.reveal_all_cards();
                        self.send_many(message, &players).await?;
                        mp.has_broadcasted = true;
                    }
                }
                MentalPokerMessage::RevealCards(ls) => {
                    if !mp.has_broadcasted {
                        let maybe_winner = self.game.lock().await.get_winner();
                        if let Some(winner) = maybe_winner {
                            self.log_tx.lock().await.send((format!("{} Won!!!",winner),LogColor::Green)).await?;
                            let message = mp.reveal_all_cards();
                            self.send_many(message, &players).await?;
                            mp.has_broadcasted = true;
                        }
                    }
                    for (k,i) in ls.clone() {
                        mp.receive_private_card(&k, &i);
                    }
                    if mp.is_done_end() {
                        mp.decrypt_unknown_cards_own_key();

                        let msg_lock = self.messages.lock().await;
                        let msg_send = (*msg_lock).clone();
                        drop(msg_lock);

                        self.log_tx.lock().await.send((format!("Messages so far: {}", msg_send), LogColor::Blue)).await?;

                        let winner = self.game.lock().await.get_winner().expect("winner should be known");
                        let self_reported_deals = self.game.lock().await.revealed_cards.clone();
                        let (game_is_valid, opt_cheater) = mp.confirm_cards(self_reported_deals, winner);
                        if !game_is_valid {
                            self.log_tx.lock().await.send((format!("{} CHEATED!",opt_cheater.unwrap()),LogColor::Red)).await?; // Can I get some ID on this cheater???
                        } else {
                            self.log_tx.lock().await.send(("Game is valid".to_string(),LogColor::Green)).await?;
                        }  
                    }
                }
                _ => ()
            }
        }
    }

    async fn handle_command(self: Arc<Self>, game: Arc<Mutex<Game>>, query: String) -> Result<()>{
        self.log_tx.lock().await.send((format!("got command: {}",query),LogColor::Blue)).await?;
        let cmd = query.trim().split(' ').collect::<Vec<&str>>();
        if cmd.is_empty() {
            return Ok(())
        } 

        let mut game_lock = game.lock().await;
        
        match cmd.as_slice() {
            ["play", args @ ..] => {
                let try_parsed = args.iter().map(|i| i.parse::<usize>()).collect::<Vec<Result<usize,_>>>();
                if try_parsed.iter().any(|i| i.is_err()) {
                    self.log_tx.lock().await.send(("Invalid card play".to_string(),LogColor::Red)).await?;
                    return Ok(())
                }

                let play: Vec<Card> = try_parsed.into_iter().map(Result::unwrap).map(card_from_number).collect();
                // let play_copy = play.clone();
                let play_text: String = "Played cards: ".to_string() + &play.iter().map(|c| c.to_string()).collect::<Vec<String>>().join(", ");

                let next_move = if game_lock.current_player != self.id {
                    Move::BreakIn(self.id.clone(), play)
                } else if play.len() == 1 {
                    match &play[0] {
                        Card::Card(_, Rank::Ten) => Move::BoardClear(self.id.clone(), play[0].clone()),
                        Card::Joker(_) => Move::BoardClear(self.id.clone(), play[0].clone()),
                        Card::Card(_,_) => Move::PlayCards(self.id.clone(), play),                                
                    }
                } else {
                    Move::PlayCards(game_lock.id.clone(), play)
                };
                let move_result = game_lock.make_move(&next_move);
                if move_result.is_err() {
                    self.log_tx.lock().await.send(("Move not allowed".to_string(),LogColor::Red)).await?;
                    return Ok(())
                }


                self.log_tx.lock().await.send((play_text,LogColor::Green)).await?;

                let msg = Message::MentalPokerMsg(MentalPokerMessage::GameMove(self.id.clone(), next_move));
                // Send game move
                let players = &game_lock.players;
                self.send_many(msg, players).await?;

                Ok(())
            }
            ["pass"] => {
                let move_result = game_lock.make_move(&Move::Pass(self.id.clone()));
                if move_result.is_err() {
                    self.log_tx.lock().await.send(("You can't pass now".to_string(),LogColor::Red)).await?;
                    return Ok(())
                }

                let msg = Message::MentalPokerMsg(MentalPokerMessage::GameMove(self.id.clone(), Move::Pass(self.id.clone())));
                let players = &game_lock.players;
                self.send_many(msg, players).await?;
                Ok(())
            }
            ["connect", ip_arg, port_arg] => {
                let parsed_addr: (Result<IpAddr,_>,Result<u16,_>) = (ip_arg.parse(), port_arg.parse());
                if let (Ok(ip), Ok(port)) = parsed_addr {
                    self.log_tx.lock().await.send((format!("Connecting to {}",SocketAddr::new(ip, port)),LogColor::Blue)).await?;
                    let other_id = self.connect(ip_arg, port).await?;

                    let pl_msg = Message::GetPeerList(self.id.clone());
                    self.send(pl_msg, &other_id).await?;
                } else {
                    self.log_tx.lock().await.send(("Could not parse address".to_string(),LogColor::Red)).await?;
                }
                Ok(())
            }
            ["connect", port_arg] => {
                let parsed_port: Result<u16,_> = port_arg.parse();
                if let Ok(port) = parsed_port {
                    self.log_tx.lock().await.send((format!("Connecting to localhost:{}",port),LogColor::Blue)).await?;
                    let other_id = self.connect(&local_ip().unwrap().to_string(), port).await?;

                    let pl_msg = Message::GetPeerList(self.id.clone());
                    self.send(pl_msg, &other_id).await?;
                } else {
                    self.log_tx.lock().await.send(("Could not parse address".to_string(),LogColor::Red)).await?;
                }
                Ok(())
            }
            ["announce"] => {
                drop(game_lock);
                self.log_tx.lock().await.send(("Announcing game".to_string(),LogColor::Blue)).await?;
                self.announce_game().await?;
                Ok(())
            }
            ["ready", id] => {
                self.log_tx.lock().await.send(("Ready to play".to_string(),LogColor::Blue)).await?;
                let msg = Message::Ready(self.id.clone());
                self.send(msg, &id.to_string()).await?;
                Ok(())
            }
            _ => {
                self.log_tx.lock().await.send(("Unknown command".to_string(),LogColor::Red)).await?;
                Ok(())
            }
        }
    }
}
