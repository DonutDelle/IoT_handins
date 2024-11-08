use strum::IntoEnumIterator; 
use strum_macros::EnumIter; 



use crate::game_elements::*;
use crate::messages::*;

pub struct Game {
    pub players: Vec<PeerID>,
    pub deck: Deck,
    pub turn: usize,
    pub direction: i8,
    pub last_move: Option<Move>,
    pub hand: Vec<Card>,
    // Field for Kristian "cards" card key manager
}

impl Game {
    pub fn new(players: Vec<PeerID>) -> Game{
        Game { 
            players,
            deck: Vec::new(), 
            turn: 0,  
            direction: 1,
            last_move: None, 
            hand: Vec::new()
        }
    }

    pub fn start_new_game(&mut self, direction: Option<i8>) {
        self.turn = 0;
        self.last_move = None;
        self.direction = if let Some(d) = direction {
            d
        } else {
            1
        };
        
    }

    pub fn make_new_deck(&mut self, jokers: i32) {
        let mut deck: Vec<Card> = vec![];
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                deck.push(Card::Card(suit.clone(), rank));
            };
        };
        for i in 0..jokers {
            deck.push(Card::Joker(i as usize));
        }
        self.deck = deck;
    }

    pub fn shuffle_deck(&mut self) {
        // Mental poker call
    }

    pub fn check_valid_move(&self, next_move: &Move) -> bool {
        


        true
    }


}