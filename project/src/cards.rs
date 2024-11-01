use rsa::{Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
use crate::game_elements::*;
use std::collections::HashMap;
use strum::IntoEnumIterator;
use crate::messages::*;

pub struct Cards {
    pub keys: HashMap<Card, (RsaPublicKey, RsaPrivateKey)>,
    pub shuffle_key: (RsaPublicKey, RsaPrivateKey)
}

impl Cards {
    pub fn new(jokers: i32) -> Cards {
        let mut cardkeys: HashMap<Card, (RsaPublicKey, RsaPrivateKey)>  = HashMap::new();

        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardkeys.insert(Card::Card(suit.clone(), rank), keyGen());
            }
        }
        for joker in 1..(jokers+1) {
            cardkeys.insert(Card::Joker(joker), keyGen());
        }
        Cards {
            keys: cardkeys,
            shuffle_key: self::keyGen()
        }
    }

    pub fn initial_shuffle(self, peers: Vec<PeerID>) -> Vec<Message> {
        let mut encryptedDecks: HashMap<Card, (Vec<u8>, Vec<u8>)> = HashMap::new();
        let mut rng = rand::thread_rng();

        for peer in peers.iter() {
            for suit in Suit::iter() {
                for rank in Rank::iter() {
                    let suit_value = suit.clone() as u8;
                    let rank_value = rank.clone() as u8;
                    let enc_suit = self.shuffle_key.0.encrypt(&mut rng, Pkcs1v15Encrypt, &[suit_value]);
                    let enc_rank = self.shuffle_key.0.encrypt(&mut rng, Pkcs1v15Encrypt, &[rank_value]);

                    let suit_final: Vec<u8>;      
                    let rank_final: Vec<u8>;              
                    if let Ok(option) = enc_suit {
                        suit_final = option;
                    } else {
                        continue;
                    }
                    if let Ok(option) = enc_rank {
                        rank_final = option;
                    } else {
                        continue;
                    }

                    encryptedDecks.insert(Card::Card(suit.clone(), rank.clone()), (suit_final, rank_final));
                }
            }
        }
        

        Vec::new()
    }
} 

fn keyGen() -> (RsaPublicKey, RsaPrivateKey) {
    let mut rng = rand::thread_rng();
    let keyLen = 1028;
    let sk = RsaPrivateKey::new(&mut rng, keyLen).expect("keyGen failed");
    let pk = RsaPublicKey::from(&sk);

    (pk, sk)
}