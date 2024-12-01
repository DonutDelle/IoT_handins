use std::default;
use std::fmt;

use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator; 
use strum_macros::EnumIter;

use crate::messages::PeerID; 


pub type Deck = Vec<Card>;

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, PartialOrd, Ord)]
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
    pub fn to_number(&self) -> usize {
        match self {
            Card::Card(suit, rank) => {
                ((suit.clone() as usize - 3)*13) + (rank.clone() as usize - 2)
            },
            Card::Joker(i) => { 52 + i}
        }
    }
}

pub fn card_from_number(n: usize) -> Card {
    if n <= 52 {
        let suit = Suit::iter().nth((n-1)/13).unwrap();
        let rank = Rank::iter().nth((n-1)%13).unwrap();
        Card::Card(suit, rank)
    } else {
        Card::Joker(n-52)
    }
}

impl fmt::Display for Card {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Card::Card(suit, rank) => {
            let r = match rank {
                Rank::Queen | Rank::King | Rank::Jack | Rank::Ace => rank.to_string().chars().next().unwrap().to_string(),
                Rank::Two => 2.to_string(),
                _ => (rank.clone() as usize).to_string()
            };
                write!(f, "{} {}", suit, r)
            },
            Card::Joker(_n) => write!(f, "Joker"),
        }
    }
}



#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Default, Eq, Hash, PartialOrd, Ord)]
#[repr(usize)]
pub enum Suit {
    Spades = 3,
    Hearts = 4,
    Diamonds = 5,
    #[default]Clubs = 6,
}

impl fmt::Display for Suit {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let s = match self {
            Suit::Spades => "♠",
            Suit::Hearts => "❤",
            Suit::Diamonds => "♦",
            Suit::Clubs => "♣",
        };
        write!(f, "{}", s)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, Default, PartialOrd, Ord)]
#[repr(usize)]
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

impl fmt::Display for Rank {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{:?}", self)
    }
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Move {
    PlayCards(PeerID, Vec<Card>),
    BoardClear(PeerID, Card),
    BreakIn(PeerID, Vec<Card>),
    Pass(PeerID),
}
