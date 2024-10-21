use serde::{Deserialize, Serialize};
use uuid::Uuid;
use std::net::SocketAddr;
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Debug)]
pub enum Message {
    Connect(Uuid), // Sender's ID
    GetPeerList,
    PeerListResponse(HashMap<Uuid,SocketAddr>),
}