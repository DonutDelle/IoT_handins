use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::net::SocketAddr;
use std::collections::HashMap;
use tokio::net::TcpStream;


pub type ChannelMsg = (Message, SocketAddr);

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Message {
    Connect(String, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GetPeerList(String),
    PeerListResponse(HashMap<String,SocketAddr>),
    ConnectResponse(String, SocketAddr),
}


