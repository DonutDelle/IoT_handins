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
    DealerShuffleAlpha(PeerID, Vec<(Vec<u8>, Vec<u8>)>), //(enc_d(suit),enc_d(rank))
    ParticipantShuffleAlpha(PeerID, Vec<(Vec<u8>, Vec<u8>)>), //(enc_i(enc_d(suit)),enc_i(enc_d(rank)))
    DealerShuffleBeta(PeerID, Vec<(Vec<u8>, Vec<u8>)>) //()
}


