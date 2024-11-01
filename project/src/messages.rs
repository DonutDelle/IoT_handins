use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::net::SocketAddr;
use std::collections::HashMap;
use tokio::net::TcpStream;

use crate::game_elements::*;


pub type ChannelMsg = (Message, SocketAddr);
pub type PeerID = String;

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Message {
    Connect(PeerID, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GetPeerList(PeerID),
    PeerListResponse(HashMap<String,SocketAddr>),
    ConnectResponse(PeerID, SocketAddr),
    GameMove(PeerID, Move),
    InitialShuffle(PeerID, Vec<(String, String)>)
}


