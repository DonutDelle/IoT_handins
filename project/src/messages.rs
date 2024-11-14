use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use std::collections::HashMap;

use crate::game_elements::*;


pub type ChannelMsg = (Message, String);
pub type PeerID = String;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Message {
    Connect(PeerID, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GetPeerList(PeerID), // Sender's ID
    PeerListResponse(HashMap<String,SocketAddr>), // Map of PeerID to LISTENING address
    ConnectResponse(PeerID, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GameMove(PeerID, Move), // Sender's ID and the move
    Hello(String),
}


