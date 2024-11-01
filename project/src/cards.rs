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
    pub fn new() -> Cards {
        let mut cardkeys: HashMap<Card, (RsaPublicKey, RsaPrivateKey)>  = HashMap::new();

        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardkeys.insert((suit.clone(), rank), keyGen());
            }
        }
        Cards {
            keys: cardkeys,
            shuffle_key: self::keyGen()
        }
    }

    pub fn initial_shuffle(self, peers: Vec<PeerID>) -> Vec<Message> {
        let encryptedDecks = Vec::new();
        let mut rng = rand::thread_rng();

        for peer in peers.iter() {
            for suit in Suit::iter() {
                for rank in Rank::iter() {
                    let enc_suit = self.shuffle_key.0.encrypt(&mut rng, Pkcs1v15Encrypt, suit);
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