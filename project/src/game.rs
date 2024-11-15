use color_eyre::eyre::eyre;
use strum::IntoEnumIterator; 
use strum_macros::EnumIter; 
use color_eyre::eyre::Result;




use crate::game_elements::*;
use crate::messages::*;

pub struct Game {
    pub id: PeerID,
    pub players: Vec<PeerID>,
    pub current_player: PeerID,
    pub deck: Deck,
    pub cardPile: Deck,
    pub player_hand_sizes: Vec<usize>,
    pub turn: usize,
    pub passes_in_a_row: usize,
    pub direction: i8,
    pub last_move: Option<Move>,
    pub last_played_cards: Option<Vec<Card>>,
    pub last_player: PeerID,
    pub hand: Vec<Card>,
    // Field for Kristian "cards" card key manager
}

impl Game {
    pub fn new(players: Vec<PeerID>, id: PeerID) -> Game{
        Game { 
            id,
            current_player: players[0].clone(),
            last_player: players[0].clone(),
            players,
            deck: Vec::new(), 
            cardPile: Vec::new(),
            player_hand_sizes: Vec::new(),
            turn: 0,  
            passes_in_a_row: 0,
            direction: 1,
            last_move: None, 
            last_played_cards: None,
            hand: Vec::new()
        }
    }

    pub fn setup_for_new_game(&mut self, starting_player: PeerID, direction: Option<i8>) {
        self.current_player = starting_player.clone();
        self.passes_in_a_row = 0;
        self.cardPile.clear();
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

    pub fn make_new_deck(&mut self, jokers: usize) {
        let mut deck: Vec<Card> = vec![];
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                deck.push(Card::Card(suit.clone(), rank));
            };
        };
        for i in 0..jokers {
            deck.push(Card::Joker(i+1));
        }
        self.deck = deck;
    }

    pub fn shuffle_deck(&mut self) {
        // Mental poker call
    }

    pub fn deal_hands(&mut self, cards: Vec<usize>) { // Insert player many numbers in player_hand_sizes field
        self.player_hand_sizes = cards;
        // Set hands for players (need Kristian)
    }

    pub fn get_winner(&self) -> Option<PeerID> {
        if let Some(index) = self.player_hand_sizes.clone().into_iter().position(|i| i == 0) {
            return Some(self.players[index].clone())
        } else {
            return None
        }
    }

    pub fn make_move(&mut self, next_move: &Move) -> Result<()> {
        if self.is_move_valid(next_move) == false {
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
                self.subtract_hand_cards(mover.clone(), cards.len());
                self.setup_for_new_game(mover.clone(), None);
            }
            Move::BoardClear(mover, card) => {
                self.subtract_hand_cards(mover.clone(), 1);
                self.setup_for_new_game(mover.clone(), None);
            }
            Move::PlayCards(mover, cards) => {
                self.subtract_hand_cards(mover.clone(), cards.len());
                self.cardPile.extend(cards.clone());
                self.last_played_cards = Some(cards.clone());
                self.passes_in_a_row = 0;
                self.turn += 1;
                if self.cardPile.len() >= 4 {
                    for i in self.cardPile.len()-4..self.cardPile.len()-1 {
                        if self.cardPile[i] != self.cardPile[i+1] {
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
        return true
    }

    pub fn is_move_valid(&self, next_move: &Move) -> bool {
        match next_move {
            Move::Pass(mover) => {
                if *mover != self.current_player {
                    return false;
                }
                if self.last_played_cards == None {
                    return false;
                }
                true
            }
            Move::BoardClear(mover, card) => {
                if *mover != self.current_player {
                    return false;
                }
                if !self.enough_cards_in_hand(mover.clone(), 1) {
                    return false
                }
                match card {
                    Card::Joker(_) => {
                        true
                    }
                    Card::Card(_, rank) => {
                        match rank {
                            Rank::Ten => {
                                true
                            }
                            _ => {
                                false
                            }
                        }
                    }
                }
            }
            Move::BreakIn(mover, cards) => {
                if cards.len() == 0 {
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
                                        for c in self.cardPile.iter().rev() { // Check how many cards of the same rank are played in a row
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
                if *mover != self.current_player {
                    return false;
                }
                if cards.len() == 0 || cards.len() > 4 {
                    return false;
                }
                if !self.enough_cards_in_hand(mover.clone(), cards.len()) {
                    return false
                }
                if let Some(last_play) = &self.last_played_cards {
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
                } else {
                    if cards.len() == 1 {
                        return true;
                    } else {
                        let mut valid = true;
                        for i in 0..cards.len()-1 {
                            if cards[i].rank() == None { // Multiple cards were played where one was a joker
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
}
