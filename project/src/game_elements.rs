use std::default;

use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator; 
use strum_macros::EnumIter;

use crate::messages::PeerID; 


pub type Deck = Vec<Card>;

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, PartialOrd)]
pub enum Card {
    Card(Suit, Rank),
    Joker(usize),
}

impl Card {
    pub fn rank(&self) -> Option<Rank> { // Get rank of card where Joker returns none
        match self {
            Card::Card(_, rank) => Some(rank.clone()),
            Card::Joker(_) => None,
        }
    }
    pub fn suit(&self) -> Option<Suit> { // Get suit of card where Joker returns none
        match self {
            Card::Card(suit, _) => Some(suit.clone()),
            Card::Joker(_) => None,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Default, Eq, Hash, PartialOrd)]
pub enum Suit {
    Spades = 3,
    Hearts = 4,
    Diamonds = 5,
    #[default]Clubs = 6,
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, Default, PartialOrd)]
pub enum Rank {
    Three = 3,
    Four = 4,
    Five = 5,
    Six = 6,
    #[default]Seven = 7,
    Eight = 8,
    Nine = 9,
    Ten = 10,
    Jack = 11,
    Queen = 12,
    King = 13,
    Ace = 14,
    Two = 15,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Move {
    PlayCards(PeerID, Vec<Card>),
    BoardClear(PeerID, Card),
    BreakIn(PeerID, Vec<Card>),
    Pass(PeerID),
}
