use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::net::SocketAddr;
use std::collections::HashMap;
use tokio::net::TcpStream;


pub type ChannelMsg = (Message, SocketAddr);

#[derive(Serialize, Deserialize, Debug)]
pub enum Message {
    Connect(Uuid, SocketAddr), // Sender's ID and the adrees sender is LISTENING on
    GetPeerList,
    PeerListResponse(HashMap<Uuid,SocketAddr>),
}
