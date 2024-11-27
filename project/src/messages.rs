use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::collections::HashMap;
use crate::mental_poker::{DecryptionKey, EncryptionKey};

use crate::game_elements::*;


pub type ChannelMsg = (Message, String);
pub type PeerID = String;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Message {
    Connect(PeerID, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GetPeerList(PeerID), // Sender's ID
    PeerListResponse(HashMap<String,SocketAddr>), // Map of PeerID to LISTENING address
    ConnectResponse(PeerID, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    AnnounceGame(PeerID), // Sender's ID (the host)
    Ready(PeerID), // Sender's ID
    InitializeGame(PeerID, Vec<PeerID>, usize), // host's ID and the list of participants and number of jokers
    MentalPokerMsg(MentalPokerMessage),
}

#[derive(Serialize, Deserialize, Debug, Clone)]

pub enum MentalPokerMessage {
    GameMove(PeerID, Move), // Sender's ID and the move
    Step1Shuffle(Vec<Vec<u8>>), //(encrypted deck one key)
    Step2Shuffle(Vec<Vec<u8>>), //(encrypted deck card keys)
    DealCards(PeerID, Vec<DecryptionKey>, Vec<Vec<u8>>, HashMap<PeerID, Vec<usize>>), //
    SendRespectiveCardKeys(PeerID,Vec<DecryptionKey>), //(to, keys peer needs for it's starting hand)
    RevealCards(Vec<(DecryptionKey,usize)>), //(decryption keys to share and card index)
    RespondReveal(Vec<(DecryptionKey,usize)>) //(decryption keys to share and card index)
}

#[derive(Debug, Clone)]
pub enum LogColor {
    Red,
    Blue,
    Green,
}

