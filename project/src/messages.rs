use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub enum MessageType {
    Connect,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct MessageDTO {
    pub message_type: MessageType,
    pub payload: String,
}