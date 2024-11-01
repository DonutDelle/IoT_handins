use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use strum_macros::EnumIter;

pub type Deck = Vec<Card>;
pub type Card = (Suit, Rank);

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash)]
pub enum Suit {
    Spades,
    Hearts,
    Diamonds,
    Clubs,
}

#[derive(Serialize, Deserialize, Debug, Clone, EnumIter, PartialEq, Eq, Hash)]
pub enum Rank {
    Two,
    Three,
    Four,
    Five,
    Six,
    Seven,
    Eight,
    Nine,
    Ten,
    Jack,
    Queen,
    King,
    Ace,
}

#[derive(Serialize, Deserialize, Debug, Clone)]
pub enum Move {
    PlayCards(Vec<Card>),
    DrawCard,
    Pass,
    BoardClear(Card),
    BreakIn(Vec<Card>),
}
