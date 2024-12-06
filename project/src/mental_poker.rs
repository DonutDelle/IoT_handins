use crate::{game_elements::*, peer::Peer};
use crate::{main, messages::*};
use bincode::{Error, ErrorKind};
use color_eyre::eyre::{eyre, Result};
use num_bigint::BigUint;
use num_integer::Integer;
use num_prime::RandPrime;
use rand::rngs::StdRng;
use std::collections::{HashMap, HashSet};
use strum::IntoEnumIterator;
use tracing::{debug, error, info, instrument, warn};

use rand::seq::SliceRandom;
use rand::{thread_rng, Rng};

#[derive(Clone, Debug)]
pub struct MentalPoker {
    pub keys: Vec<(EncryptionKey, DecryptionKey)>,
    pub shuffle_key: (EncryptionKey, DecryptionKey),
    pub id: PeerID,
    pub card_list: Vec<Card>,
    pub enc_cards: Vec<Vec<u8>>,
    pub peer_chain: Vec<PeerID>,
    pub own_hand: Vec<usize>,
    pub hand_sizes: Vec<(PeerID, usize)>,
    pub final_count: usize,
    pub decrypt_cards_count: usize,
    pub deals: HashMap<PeerID, Vec<usize>>,
    pub has_broadcasted: bool
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct EncryptionKey {
    pub e: BigUint,
    pub n: BigUint,
}
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct DecryptionKey {
    pub d: BigUint,
    pub n: BigUint,
}

impl MentalPoker {
    pub fn new(jokers: usize, id: PeerID, peer_chain: Vec<PeerID>) -> MentalPoker {
        let mut cardkeys: Vec<(EncryptionKey, DecryptionKey)> = Vec::new();
        let card_list: Vec<Card> = MentalPoker::create_alternative_deck(jokers);
        for _ in card_list.iter() {
                cardkeys.push(key_gen());
        }
        let final_count = if id == peer_chain[peer_chain.len()-1] {
            peer_chain.len()-1
        } else {
            peer_chain.len()-2
        };
        let decrypt_cards_count = usize::MAX;
        MentalPoker {
            keys: cardkeys,
            shuffle_key: self::key_gen(),
            id,
            card_list,
            enc_cards: vec![],
            peer_chain,
            own_hand: vec![],
            hand_sizes: vec![],
            final_count,
            decrypt_cards_count,
            deals: HashMap::new(),
            has_broadcasted: false
        }
    }

    pub fn create_standard_deck(jokers: usize) -> Vec<Card> {
        let mut card_list: Vec<Card> = Vec::new();
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                card_list.push(Card::Card(suit.clone(), rank));
            }
        }
        for joker in 1..(jokers + 1) {
            card_list.push(Card::Joker(joker));
        }
        card_list
    }

    pub fn create_alternative_deck(jokers: usize) -> Vec<Card> {
        let mut card_list: Vec<Card> = Vec::new();

        card_list.push(Card::Card(Suit::Clubs, Rank::Two));
        card_list.push(Card::Card(Suit::Hearts, Rank::Two));
        card_list.push(Card::Card(Suit::Diamonds, Rank::Two));
        card_list.push(Card::Card(Suit::Spades, Rank::Two));

        card_list.push(Card::Card(Suit::Clubs, Rank::Eight));
        card_list.push(Card::Card(Suit::Hearts, Rank::Eight));
        card_list.push(Card::Card(Suit::Diamonds, Rank::Eight));
        card_list.push(Card::Card(Suit::Spades, Rank::Eight));

        card_list.push(Card::Card(Suit::Clubs, Rank::Queen));
        card_list.push(Card::Card(Suit::Hearts, Rank::Queen));
        card_list.push(Card::Card(Suit::Diamonds, Rank::Queen));
        card_list.push(Card::Card(Suit::Spades, Rank::Queen));

        for joker in 1..(jokers + 1) {
            card_list.push(Card::Joker(joker));
        }
        card_list
    }
    
    pub fn initial_shuffle(&mut self) -> Message {
        let mut enc_card: Vec<Vec<u8>> = self.card_list.iter()
            .map(|card| MentalPoker::card_serialize(card).expect("could not serialize"))
            .map(|ser_card| MentalPoker::encrypt(&self.shuffle_key.0, &ser_card).expect("could not encrypt"))
            .collect();
        
        enc_card.shuffle(&mut thread_rng());
        self.enc_cards = enc_card.clone();
        Message::MentalPokerMsg(MentalPokerMessage::Step1Shuffle(enc_card))
    }

    pub fn step_1_shuffle(&mut self, enc_deck: &[Vec<u8>]) -> Message {
        //todo  peers need to shuffle the same way
        self.enc_cards = enc_deck.to_vec();

        let mut multi_enc_cards: Vec<Vec<u8>> = enc_deck.iter()
            .map(|card| MentalPoker::encrypt(&self.shuffle_key.0, card).expect("could not encrypt"))
            .collect();

        multi_enc_cards.shuffle(&mut thread_rng()); //todo shuffle has to be identical
        Message::MentalPokerMsg(MentalPokerMessage::Step1Shuffle(multi_enc_cards))
    }

    pub fn step_2_shuffle(&mut self, deck: &[Vec<u8>]) -> Message {
        let encrypted_deck: Vec<Vec<u8>> = deck.iter().enumerate()
            .map(|(i, card)| {
                let c = MentalPoker::decrypt(&self.shuffle_key.1, card).expect("could not decrypt card");
                let encrypted_card = MentalPoker::encrypt(&self.keys[i].0, &c).expect("could not encrypt card");
                self.enc_cards[i] = encrypted_card.clone();
                encrypted_card
            })
            .collect(); 

        Message::MentalPokerMsg(MentalPokerMessage::Step2Shuffle(encrypted_deck))
    }

    pub fn deal_cards(&mut self) -> Vec<Message> {
        let mut deals: HashMap<PeerID, Vec<usize>> = HashMap::new();
        let mut current_card_index = 0;
        let max_card_index = self.card_list.len();
        let mut current_peer = 0;
        while current_card_index < max_card_index {
            if current_peer == self.peer_chain.len() {
                current_peer = 0;
            }
            let key = self.peer_chain[current_peer].clone();
            if !deals.contains_key(&key) {
                let vec = vec![current_card_index];
                deals.insert(key, vec);
            } else {
                let mut current_deals_peer: Vec<usize> = deals.get(&key).expect("could not find peer in peerset").clone();
                current_deals_peer.push(current_card_index);
                deals.insert(key, current_deals_peer);
            }
            current_peer += 1;
            current_card_index += 1;
        }
        self.deals = deals.clone();
        let mut messages: Vec<Message> = vec![];
        for (id, card_indexes) in deals.clone().into_iter() {
            self.hand_sizes.push((id.to_string(), card_indexes.len()));
            if id == self.id {
                self.own_hand = card_indexes.clone();
                self.decrypt_cards_count = (self.card_list.len() - card_indexes.len())*(self.peer_chain.len()-1);
                continue;
            }
            let mut dec_keys = vec![];
            for i in card_indexes.clone() {
                dec_keys.push(self.keys[i].1.clone());
            }
            let message = Message::MentalPokerMsg(MentalPokerMessage::DealCards(
                id.clone(), dec_keys, self.enc_cards.clone(), deals.clone()
            ));
            messages.push(message);
        }
        for card_index in self.own_hand.clone() {
            self.enc_cards[card_index] = MentalPoker::decrypt(&self.keys[card_index].1, &self.enc_cards[card_index]).expect("could not decrypt card");
        }
        messages
    }

    pub fn recieve_shuffled_deck(&mut self, keys: &[DecryptionKey], recieved_deck: &[Vec<u8>], deals: &HashMap<PeerID, Vec<usize>>) -> Vec<Message> {
        self.deals = deals.clone();
        self.enc_cards = recieved_deck.to_vec();
        let my_cards = deals.get(&self.id).expect("could not get deals for self");
        self.own_hand = my_cards.to_vec();
        self.decrypt_cards_count = (self.card_list.len() - my_cards.to_vec().len())*(self.peer_chain.len()-1);
        for (i, card_index) in my_cards.iter().enumerate() {
            let first_decrypt = MentalPoker::decrypt(&keys[i], &self.enc_cards[*card_index]).expect("could not decrypt card");
            self.enc_cards[*card_index] = MentalPoker::decrypt(&self.keys[*card_index].1, &first_decrypt).expect("could not decrypt card");
        }
        let mut messages: Vec<Message> = vec![];
        for (id, card_indexes) in deals.iter() {
            self.hand_sizes.push((id.to_string(), card_indexes.len()));
            if id == &self.id {
                continue;
            }
            let mut dec_keys = vec![];
            for i in card_indexes.clone() {
                dec_keys.push(self.keys[i].1.clone());
            }
            let message = Message::MentalPokerMsg(MentalPokerMessage::SendRespectiveCardKeys(
                id.to_string(), dec_keys
            ));
            messages.push(message);
        }
        messages
    }

    pub fn recieve_keys(&mut self, keys: &[DecryptionKey]) {
        if self.final_count == 0 {
            panic!("whrat, next decrypt would be one time too many")
        }
        self.final_count -= 1;
        for (i, card_index) in self.own_hand.iter().enumerate() {
            self.enc_cards[*card_index] = MentalPoker::decrypt(&keys[i], &self.enc_cards[*card_index]).expect("could not decrypt card");
        }
    }

    pub fn receive_private_card(&mut self, key: &DecryptionKey, index: &usize) {
        if self.own_hand.contains(index) {
            return;
        }
        self.decrypt_cards_count -= 1;
        self.enc_cards[*index] = MentalPoker::decrypt(key, &self.enc_cards[*index]).expect("could not decrypt card");
    }

    pub fn decrypt_unknown_cards_own_key(&mut self) {
        for (index,_) in self.card_list.iter().enumerate() {
            if self.own_hand.contains(&index) {
                continue
            }
            self.enc_cards[index] = MentalPoker::decrypt(&self.keys[index].1, &self.enc_cards[index]).expect("could not decrypt card");
        }
    }

    pub fn reveal_all_cards(&self) -> Message {
        let mut keys_index: Vec<(DecryptionKey, usize)> = vec![];
        for (i,_) in self.card_list.iter().enumerate() {
            keys_index.push((self.keys[i].1.clone(),i));
        }
        Message::MentalPokerMsg(MentalPokerMessage::RevealCards(keys_index))
    }

    pub fn confirm_cards(&self, reported_deals: HashMap<PeerID, HashSet<Card>>, winner: String) -> (bool,Option<PeerID>) {
        let mut card_distribution: HashMap<PeerID, Vec<Card>> = HashMap::new();
        for (id, indexes) in self.deals.iter() {
            for i in indexes {
                let ser_card = &self.enc_cards[*i];
                let card = MentalPoker::card_de_serialize(&mut ser_card.clone()).expect("could not de-ser");
                if card_distribution.contains_key(id) {
                    let mut vec = card_distribution.get(id).expect("should not be possible").clone();
                    vec.push(card.clone());
                    card_distribution.insert(id.to_string(), vec);
                } else {
                    card_distribution.insert(id.clone(), vec![card.clone()]);
                }

                for (id_check, cards_check) in reported_deals.iter() {
                    if id != id_check && cards_check.contains(&card) {
                        return (false, Some(id.clone()))
                    }
                }
            }
        }
        for (id, cards) in reported_deals.iter() {
            if winner == *id && cards.len() != card_distribution.get(id).expect("should be there").len() {
                return (false, Some(id.clone()))
            }
            for card in cards {
                let true_cards = card_distribution.get(id).expect("should not be possible");
                if !true_cards.contains(card) {
                    return (false, Some(id.clone()))
                }
            }
        }
        (true, None)
    }

    //indexes to share, can only share your hand
    pub fn check_card(&self, indexes: Vec<usize>) -> Message {
        let mut keys_index: Vec<(DecryptionKey, usize)> = vec![];
        for i in indexes {
            if self.own_hand.contains(&i) {
                keys_index.push((self.keys[i].1.clone(),i));
            }
        }
        Message::MentalPokerMsg(MentalPokerMessage::RevealCards(keys_index))
    }

    pub fn card_serialize(card: &Card) -> Result<Vec<u8>, Box<ErrorKind>> {
        bincode::serialize(&card)
    }

    pub fn card_de_serialize(ser_card: &mut Vec<u8>) -> Result<Card, Box<ErrorKind>> {
        let missing_zeroes = 12 - ser_card.len();
        let mut zeroes: Vec<u8> = (0..missing_zeroes).map(|_e| 0u8).collect();
        zeroes.append(ser_card);
        bincode::deserialize(&zeroes)
    }

    pub fn encrypt(key: &EncryptionKey, msg: &[u8]) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_be(msg);
        if int < key.n {
            return Ok(int.modpow(&key.e, &key.n).to_bytes_be());
        }
        Err(eyre!("Message too big"))
    }

    pub fn decrypt(key: &DecryptionKey, ciphertext: &[u8]) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_be(ciphertext);
        if int < key.n {
            return Ok(int.modpow(&key.d, &key.n).to_bytes_be());
        }
        Err(eyre!("Message too big"))
    }

    pub fn get_next_peer(&self) -> PeerID {
        let index = &self.peer_chain.iter().position(|other| other == &self.id).expect("could not unpack index");
        if (index+1) == self.peer_chain.len() {
           return self.peer_chain[0].clone()
        } 
        self.peer_chain[index + 1].clone()
    }

    pub fn return_hand(&mut self) -> Vec<Card> {
        self.card_get_collection(&self.own_hand)
    }

    fn card_get_collection(&self, card_indexes: &Vec<usize>) -> Vec<Card> {
        let mut cards: Vec<Card> = vec![];
        for card_index in card_indexes {
            let ser_card = &self.enc_cards[*card_index];
            let card = MentalPoker::card_de_serialize(&mut ser_card.clone()).expect("could not de-ser");
            cards.push(card);
        }
        cards.sort();
        cards
    }

    pub fn is_done(&self) -> bool {
        self.final_count == 0
    }

    pub fn is_done_end(&self) -> bool {
        self.decrypt_cards_count == 0
    }


}

pub fn key_gen() -> (EncryptionKey, DecryptionKey) {
    // let key_length = 1024;
    // let mut rng = StdRng::seed_from_u64(69);
    // let p: BigUint = rng.gen_prime_exact(key_length, None);
    // let q: BigUint = rng.gen_prime_exact(key_length, None);
    let qq = "123658460577310586452536566684298542155957203968774044361024829283584468142264643380763629988556871407001460420163110725881637774751573283629986387774351673128785807276295175652860076507292264375130567228728487207676175426733172225169075683477884360814559412555465161842279092778274422773781016773080496319933";
    let pp = "170558400953641993463395373087832913150375709654384402564909386819520059635961552039386938255594124855056612330578632952488191259750832123765317104433774003296836541916892293660961503487952874415506980656743343752639078277660187069358763927885512971158154859297376641532978550731956834598175887505205162675329";
    let p: BigUint = pp.parse().unwrap();
    let q: BigUint = qq.parse().unwrap();

    let n = p.clone() * q.clone();
    let div = (p - 1u8) * (q - 1u8);

    let mut rng = rand::thread_rng();
    let d = loop {
        let x = rng.gen_range((BigUint::from(0u8))..n.clone());
        if x.gcd(&div) == BigUint::from(1u8) {
            break x;
        }
    };

    let e = d.modinv(&div).expect("mod option failed");

    (EncryptionKey { e, n: n.clone() }, DecryptionKey { d, n })
}
