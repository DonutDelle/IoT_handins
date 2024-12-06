use color_eyre::eyre::eyre;
use strum::IntoEnumIterator; 
use color_eyre::eyre::Result;
use tokio::sync::Mutex;
use tokio::sync::mpsc::Receiver;
use std::collections::{HashMap, HashSet};


use crate::game_elements::*;
use crate::messages::*;

#[derive(Debug, Clone)]
pub struct Game {
    pub id: PeerID,
    pub players: Vec<PeerID>,
    pub current_player: PeerID,
    pub deck: Deck,
    pub card_pile: Deck,
    pub player_hand_sizes: Vec<usize>,
    pub turn: usize,
    pub passes_in_a_row: usize,
    pub direction: i8,
    pub last_move: Option<Move>,
    pub last_played_cards: Option<Vec<Card>>,
    pub last_player: PeerID,
    pub hand: Vec<Card>,
    pub revealed_cards: HashMap<PeerID, HashSet<Card>>
}

impl Game {
    pub fn new(players: Vec<PeerID>, id: PeerID) -> Game{
        let hand_sizes = vec![0; players.len()];
        Game { 
            id: id.clone(),
            current_player: id,
            last_player: players[0].clone(),
            players,
            deck: Vec::new(), 
            card_pile: Vec::new(),
            player_hand_sizes: hand_sizes,
            turn: 0,  
            passes_in_a_row: 0,
            direction: 1,
            last_move: None, 
            last_played_cards: None,
            hand: Vec::new(),
            revealed_cards: HashMap::new(),
        }
    }

    pub fn update_players(&mut self, players: &[PeerID]) {
        self.current_player = players[0].clone();
        self.last_player = players[0].clone();
        self.players = players.to_vec();
        self.revealed_cards = HashMap::new();
        for player in players.iter() {
            self.revealed_cards.insert(player.clone(), HashSet::new());
        }
    }

    pub fn setup_for_new_game(&mut self, starting_player: PeerID, direction: Option<i8>) {
        self.current_player = starting_player.clone();
        self.passes_in_a_row = 0;
        self.card_pile.clear();
        self.last_move = None;
        self.last_played_cards = None;
        self.last_player = starting_player.clone();
        self.turn = self.players.iter().position(|p| *p == starting_player).expect("Starting player is not in player list");
        self.direction = if let Some(d) = direction {
            d
        } else {
            1
        };
    }

    pub fn set_own_hand(&mut self, own_hand: Vec<Card>) {
        self.hand = own_hand;
    }

    pub fn deal_hands(&mut self, hand_sizes: Vec<usize>) { // Insert player many numbers in player_hand_sizes field
        self.player_hand_sizes = hand_sizes;
    }

    pub fn get_winner(&self) -> Option<PeerID> {
        self.player_hand_sizes.iter().position(|i| *i == 0).map(|index| self.players[index].clone())
    }

    pub fn make_move(&mut self, next_move: &Move) -> Result<()> {
        if !self.is_move_valid(next_move) {
            return Err(eyre!("Move is not valid"));
        }

        match next_move {
            Move::Pass(_) => {
                self.passes_in_a_row += 1;
                self.turn += 1;
                self.current_player = self.players[self.turn % self.players.len()].clone();
                if self.passes_in_a_row >= self.players.len()-1 {
                    self.setup_for_new_game(self.last_player.clone(), None);
                }
            }
            Move::BreakIn(mover, cards) => {
                self.revealed_cards.get_mut(mover).expect("Player not in revealed cards").extend(cards.clone());
                self.subtract_hand_cards(mover.clone(), cards.len());
                self.setup_for_new_game(mover.clone(), None);
                if *mover == self.id {
                    let new_hand: Vec<Card> = self.hand.clone().into_iter().filter(|c| !cards.contains(c)).collect();
                    self.hand = new_hand;
                }
            }
            Move::BoardClear(mover, card) => {
                self.revealed_cards.get_mut(mover).expect("Player not in revealed cards").insert(card.clone());
                self.subtract_hand_cards(mover.clone(), 1);
                self.setup_for_new_game(mover.clone(), None);
                if *mover == self.id {
                    let new_hand: Vec<Card> = self.hand.clone().into_iter().filter(|c| card != c).collect();
                    self.hand = new_hand;
                }
            }
            Move::PlayCards(mover, cards) => {
                self.revealed_cards.get_mut(mover).expect("Player not in revealed cards").extend(cards.clone());
                self.subtract_hand_cards(mover.clone(), cards.len());
                self.card_pile.extend(cards.clone());
                self.last_played_cards = Some(cards.clone());
                self.passes_in_a_row = 0;
                self.turn += 1;
                if *mover == self.id {
                    let new_hand: Vec<Card> = self.hand.clone().into_iter().filter(|c| !cards.contains(c)).collect();
                    self.hand = new_hand;
                }
                if self.card_pile.len() >= 4 {
                    for i in self.card_pile.len()-4..self.card_pile.len()-1 {
                        if self.card_pile[i].rank() != self.card_pile[i+1].rank() {
                            self.last_player = mover.clone();
                            self.current_player = self.players[self.turn % self.players.len()].clone();
                            return Ok(())
                        }
                    }
                    self.setup_for_new_game(mover.clone(), None);
                } else {
                    self.last_player = mover.clone();
                    self.current_player = self.players[self.turn % self.players.len()].clone();
                }
            } 
        }
        
        Ok(()) // Check for win and return ?
    }

    fn subtract_hand_cards(&mut self, mover: PeerID, cards: usize) {
        let index = self.players.iter().position(|p| *p == mover).expect("Moving player is not in player list");
        self.player_hand_sizes[index] -= cards;
    }

    fn enough_cards_in_hand(&self, mover: PeerID, cards: usize) -> bool{
        let index = self.players.iter().position(|p| *p == mover).expect("Moving player is not in player list");
        if self.player_hand_sizes[index] < cards {
            return false
        }
        true
    }

    pub fn is_move_valid(&self, next_move: &Move) -> bool {
        match next_move {
            Move::Pass(mover) => {
                if *mover != self.current_player {
                    return false;
                }
                if self.last_played_cards.is_none() {
                    return false;
                }
                true
            }
            Move::BoardClear(mover, card) => {
                if !self.deck.contains(card) {
                    return false
                }
                if *mover != self.current_player {
                    return false
                }
                if !self.enough_cards_in_hand(mover.clone(), 1) {
                    return false
                }
                match card {
                    Card::Joker(_) => {
                        true
                    }
                    Card::Card(_, rank) => {
                        matches!(rank, Rank::Ten)
                    }
                    
                }
            }
            Move::BreakIn(mover, cards) => {
                if cards.is_empty() {
                    return false;
                }
                if cards.iter().any(|c| !self.deck.contains(c)) {
                    return false;
                }
                if !self.enough_cards_in_hand(mover.clone(), cards.len()) {
                    return false
                }
                if let Some(last_played) = &self.last_played_cards {
                    if cards.len() == 1  {
                        match &cards[0] {
                            Card::Joker(_) => {
                                return true;
                            }
                            Card::Card(_, rank) => {
                                match rank {
                                    Rank::Ten => {
                                        return true;
                                    }
                                    rank => {
                                        let stack_rank = last_played[0].rank().expect("Cannot get rank of joker card"); 
                                        if *rank != stack_rank {
                                            return false;
                                        }
                                        let mut cards_stack_size = 0;
                                        for c in self.card_pile.iter().rev() { // Check how many cards of the same rank are played in a row
                                            if c.rank() == Some(stack_rank.clone()) {
                                                cards_stack_size += 1;
                                            } else {
                                                break;
                                            }
                                        }
                                        if cards_stack_size + 1 == 4 {
                                            return true;
                                        }   
                                        return false;
                                    }
                                }
                            }
                        }
                    }
                    if last_played.len() != cards.len() {
                        return false;
                    }
                    let mut valid = true;
                    for i in 0..last_played.len() {
                        if last_played[i] != cards[i] {
                            valid = false;
                            break;
                        }
                    }
                    valid
                } else {
                    false
                }
            }
            Move::PlayCards(mover, cards) => {
                if cards.iter().any(|c| !self.deck.contains(c)) {
                    return false;
                }
                if *mover != self.current_player {
                    return false;
                }
                if cards.is_empty() || cards.len() > 4 {
                    return false;
                }
                if !self.enough_cards_in_hand(mover.clone(), cards.len()) {
                    return false
                }
                if let Some(last_play) = &self.last_played_cards {
                    if self.card_pile.len() + cards.len() >= 4 {
                        let mut pile_to_check = self.card_pile[((self.card_pile.len()-4)+cards.len())..self.card_pile.len()].to_vec();
                        pile_to_check.extend(cards.clone());
                        let mut all_same = true;
                        for i in 0..3 {
                            if pile_to_check[i].rank() != pile_to_check[i+1].rank() {
                                all_same = false;
                            }
                        }
                        if all_same {
                            return true;
                        }
                    }
                    if cards.len() != last_play.len() {
                        return false;
                    }
                    if cards.len() == 1 && (cards[0].rank() < last_play[0].rank()){
                        return false;
                    }
                    let mut valid = true;
                    for i in 0..cards.len()-1 {
                        if cards[i].rank() < last_play[i].rank() { 
                            valid = false;
                            break;
                        }
                        if cards[i].rank() != cards[i+1].rank() {
                            valid = false;
                            break;
                        }
                    }
                    valid
                } else if cards.len() == 1 {
                    true
                } else {
                    let mut valid = true;
                    for i in 0..cards.len()-1 {
                        if cards[i].rank().is_none() { // Multiple cards were played where one was a joker
                            valid = false;
                            break;
                        } else if cards[i].rank() == Some(Rank::Ten) { // Multiple cards were played where one was a ten
                            valid = false;
                            break;
                        }
                        if cards[i].rank() != cards[i+1].rank() {
                            valid = false;
                            break;
                        }
                    }
                    valid
                }
            }
        }
    }
}
