use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::net::SocketAddr;

#[derive(Serialize, Deserialize, Debug)]
pub enum Message {
    Connect(Uuid), // Sender's ID
    GetPeerList,
    PeerListResponse(Vec<(Uuid,SocketAddr)>),
}