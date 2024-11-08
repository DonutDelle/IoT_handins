use std::default;

use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator; 
use strum_macros::EnumIter; 


pub type Deck = Vec<Card>;

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash)]
pub enum Card {
    Card(Suit, Rank),
    Joker(usize),
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, Default)]
pub enum Suit {
    Spades = 3,
    Hearts = 4,
    Diamonds = 5,
    #[default]Clubs = 6,
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash, Default)]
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
    PlayCards(Vec<Card>),
    BoardClear(Card),
    BreakIn(Vec<Card>),
    Pass,
}
