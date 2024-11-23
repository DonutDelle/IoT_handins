use crate::{game_elements::*, peer::Peer};
use crate::{main, messages::*};
use bincode::{Error, ErrorKind};
use color_eyre::eyre::{eyre, Result};
use num_bigint::BigUint;
use num_integer::Integer;
use num_prime::RandPrime;
use rand::rngs::StdRng;
use std::collections::HashMap;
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
    pub own_hand: Vec<usize>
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
        let mut card_list: Vec<Card> = Vec::new();
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardkeys.push(key_gen());
                card_list.push(Card::Card(suit.clone(), rank));
            }
        }
        for joker in 1..(jokers + 1) {
            cardkeys.push(key_gen());
            card_list.push(Card::Joker(joker as usize));
        }

        let vec: Vec<Vec<u8>> = Vec::new();

        MentalPoker {
            keys: cardkeys,
            shuffle_key: self::key_gen(),
            id,
            card_list,
            enc_cards: vec,
            peer_chain,
            own_hand: vec![]
        }
    }

    pub fn initial_shuffle(&mut self) -> Message {
        let mut enc_card: Vec<Vec<u8>> = Vec::new();
        for card in self.card_list.iter() {
            let ser_card_option = MentalPoker::card_serialize(card);

            let ser_card = match ser_card_option {
                Ok(bits) => bits,
                Err(_) => panic!("could not serialize"),
            };
            let c_option = MentalPoker::encrypt(&self.shuffle_key.0, &ser_card);

            let c = match c_option {
                Ok(bits) => bits,
                Err(err) => {
                    panic!("could not encrypt: {}", err)
                }
            };

            enc_card.push(c.clone());
        }
        enc_card.shuffle(&mut thread_rng());
        self.enc_cards = enc_card.clone();
        Message::MentalPokerMsg(MentalPokerMessage::Step1Shuffle(enc_card.clone()))
    }

    pub fn step_1_shuffle(&mut self, enc_deck: &Vec<Vec<u8>>) -> Message {
        //todo  peers need to shuffle the same way
        let mut multi_enc_cards: Vec<Vec<u8>> = Vec::new();
        self.enc_cards = enc_deck.clone();
        for card_ser in enc_deck.iter() {
            let card_enc = MentalPoker::encrypt(&self.shuffle_key.0, card_ser);

            multi_enc_cards.push(match card_enc {
                Ok(bits) => bits,
                Err(err) => {
                    panic!("could not encrypt: {}", err)
                }
            });
        }
        multi_enc_cards.shuffle(&mut thread_rng()); //todo shuffle has to be identical
        Message::MentalPokerMsg(MentalPokerMessage::Step1Shuffle(multi_enc_cards))
    }

    pub fn step_2_shuffle(&mut self, deck: &Vec<Vec<u8>>) -> Message {
        let mut encrypted_deck: Vec<Vec<u8>> = Vec::new();
        for (i, card) in deck.iter().enumerate() {
            let c_option = MentalPoker::decrypt(&self.shuffle_key.1, card);

            let c = match c_option {
                Ok(bits) => bits,
                Err(_) => panic!("could not unpack c"),
            };
            
            let encrypted_card_option = MentalPoker::encrypt(&self.keys[i].0, &c);

            let encrypted_card = match encrypted_card_option {
                Ok(bits) => bits,
                Err(_) => panic!("could not unpack card"),
            };
            self.enc_cards[i] = encrypted_card.clone();
            encrypted_deck.push(encrypted_card);
        }
        Message::MentalPokerMsg(MentalPokerMessage::Step2Shuffle(
            encrypted_deck,
        ))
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
            current_peer = current_peer + 1;
            current_card_index = current_card_index + 1;
        }
        let mut messages: Vec<Message> = vec![];
        for (id, card_indexes) in deals.clone().into_iter() {
            if id == self.id {
                self.own_hand = card_indexes;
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
            self.enc_cards[card_index.clone()] = MentalPoker::decrypt(&self.keys[card_index].1, &self.enc_cards[card_index.clone()]).expect("could not decrypt card");
        }
        messages
    }

    pub fn recieve_shuffled_deck(&mut self, keys: &Vec<DecryptionKey>, recieved_deck: &Vec<Vec<u8>>, deals: &HashMap<PeerID, Vec<usize>>) -> Vec<Message> {
        self.enc_cards = recieved_deck.to_vec();
        let my_cards = deals.get(&self.id).expect("could not get deals for self");
        self.own_hand = my_cards.to_vec();
        for (i, card_index) in my_cards.iter().enumerate() {
            let first_decrypt = MentalPoker::decrypt(&keys[i], &self.enc_cards[card_index.clone()]).expect("could not decrypt card");
            self.enc_cards[card_index.clone()] = MentalPoker::decrypt(&self.keys[*card_index].1, &first_decrypt).expect("could not decrypt card");
        }
        let mut messages: Vec<Message> = vec![];
        for (id, card_indexes) in deals.into_iter() {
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

    pub fn recieve_keys(&mut self, keys: &Vec<DecryptionKey>) {
        for (i, card_index) in self.own_hand.iter().enumerate() {
            self.enc_cards[card_index.clone()] = MentalPoker::decrypt(&keys[i], &self.enc_cards[*card_index]).expect("could not decrypt card");
        }
    }

    pub fn receive_private_card(&mut self, key: &DecryptionKey, index: &usize) {
        self.enc_cards[*index] = MentalPoker::decrypt(&key, &self.enc_cards[*index]).expect("could not decrypt card");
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
