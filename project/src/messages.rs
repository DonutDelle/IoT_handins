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
    InitializeGame(PeerID, Vec<PeerID>, usize), // Dealer's ID and the list of participants
    MentalPokerMsg(MentalPokerMessage),
}

#[derive(Serialize, Deserialize, Debug, Clone)]

pub enum MentalPokerMessage {
    GameMove(PeerID, Move), // Sender's ID and the move
    DealerShuffleAlpha(PeerID, Vec<Vec<u8>>), //(from, enc_dealer(card))
    ParticipantShuffleAlpha(PeerID, Vec<Vec<u8>>), //(from, enc_user(enc_dealer(card)))
    DealerShuffleBeta(PeerID, PeerID, Vec<Vec<u8>>), //(from, to, enc_dealer_cardkeys(enc_user(card))),
    ParticipantShuffleBeta(PeerID, PeerID, Vec<Vec<u8>>), // (from, to, enc_user_cardkeys(enc_dealer_cardkeys(card)))
    RequestPrivateCard(PeerID, PeerID, usize), // (from, to, card)
    RespondPrivateCard(PeerID, PeerID, DecryptionKey, usize), // (from, to, enc_card, index)
    RevealPrivateCard(PeerID, PeerID, DecryptionKey, usize), // (from, To, private key, index)
    BroadCastPrivateCard(PeerID, DecryptionKey, usize), //(from, private key, index)
    StartGame(PeerID), // Sender's/dealer's ID
}

