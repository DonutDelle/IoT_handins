use crate::{main, messages::*};
use crate::{game_elements::*, peer::Peer};
use bincode::{Error, ErrorKind};
use rsa::pkcs8::der::Error;
use rsa::{Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
use core::panicking::panic;
use std::clone;
use std::collections::HashMap;
use strum::IntoEnumIterator;

use rand::seq::SliceRandom;
use rand::thread_rng;

/*
This explain the mental poker flow (pre-requisite is that the peers is already in the p2p network):
1. One peer is choosen as the the dealer,
    call dealer.dealer_shuffle_alpha()
    and send each message to a different peer via Message::DealerShuffleAlpha

2. Once Message::DealerShuffleAlpha is recieved,
    call participant_shuffle_alpha with the contents of the recieved Message::DealerShuffleAlpha
    for each peer other than the dealer,
    then Message::ParticipantShuffleAlpha is sent back the the dealer by each on-dealer peer

3. Once the dealer has recieved Message::ParticipantShuffleAlpha from each peer

*/

#[derive(Clone)]
pub struct Cards {
    pub keys: Vec<(RsaPublicKey, RsaPrivateKey)>,
    pub shuffle_key: (RsaPublicKey, RsaPrivateKey),
    pub id: PeerID,
    cardList: Vec<Card>,
    enc_cards: Vec<Vec<u8>>,
    dealer_set: HashMap<PeerID, Vec<Vec<u8>>>,
}

impl Cards {
    pub fn new(jokers: i32, id: PeerID) -> Cards {
        let mut cardkeys: Vec<(RsaPublicKey, RsaPrivateKey)> = Vec::new();

        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardkeys.push(keyGen());
            }
        }
        for joker in 1..(jokers + 1) {
            cardkeys.push(keyGen());
        }
        let mut cardList: Vec<Card> = Vec::new();
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardList.push(Card::Card(suit.clone(), rank));
            }
        }
        for i in 1..(jokers + 1) {
            cardList.push(Card::Joker(i as usize));
        }

        let vec: Vec<Vec<u8>> = Vec::new();
        let dealer_set: HashMap<PeerID, Vec<Vec<u8>>> = HashMap::new();

        Cards {
            keys: cardkeys,
            shuffle_key: self::keyGen(),
            id: id,
            cardList,
            enc_cards: vec,
            dealer_set,
        }
    }

    pub fn dealer_shuffle_alpha(&self, peers: usize) -> Vec<Message> {
        let mut encryptedDecks: Vec<Message> = Vec::new();

        for _ in 0..peers {
            let mut encCard: Vec<Vec<u8>> = Vec::new();
            for card in self.cardList.iter() {
                let ser_card_option = Cards::cardSerialize(card.clone());

                let ser_card = match ser_card_option {
                    Ok(bits) => bits,
                    Err(_) => panic!("could not serialize"),
                };
                let c_option = Cards::encrypt(self.shuffle_key.clone().0, ser_card.clone());

                let c = match c_option {
                    Ok(bits) => bits,
                    Err(_) => panic!("could not encrypt"),
                };

                encCard.push(c.clone());
            }
            encCard.shuffle(&mut thread_rng());
            encryptedDecks.push(Message::DealerShuffleAlpha(self.id.clone(), encCard));
        }

        encryptedDecks
    }

    fn participant_shuffle_alpha(&self, serCards: Vec<Vec<u8>>) -> Message {
        let mut encCard: Vec<Vec<u8>> = Vec::new();

        for (card_ser) in serCards.iter() {
            let card_enc = Cards::encrypt(self.shuffle_key.0.clone(), card_ser.clone());

            encCard.push(
                match card_enc {
                    Ok(bits) => bits,
                    Err(_) => panic!("could not encrypt"),
                });

            encCard.shuffle(&mut thread_rng());
        }

        Message::ParticipantShuffleAlpha(self.id.clone(), encCard)
    }

    fn dealer_shuffle_beta(&self, decks: Vec<Message>) -> Vec<Message> { //Should only take List<ParticipantShuffleAlpha>
        let mut messages: Vec<Message> = Vec::new();
        for deck in decks.iter() {
            match deck {
                Message::ParticipantShuffleAlpha(peerId, vec) => {
                    let mut encrypted_deck: Vec<Vec<u8>> = Vec::new();
                    for (i, card) in vec.iter().enumerate() {
                        let c_option = Cards::decrypt(self.shuffle_key.1.clone(), card.clone());

                        let c = match c_option {
                            Ok(bits) => bits,
                            Err(_) => panic!("could not unpack c"),
                        };

                        let encrypted_card_option = Cards::encrypt(self.keys[i].0.clone(), c);

                        let encrypted_card = match encrypted_card_option {
                            Ok(bits) => bits,
                            Err(_) => panic!("could not unpack card"),
                        };
                        encrypted_deck.push(encrypted_card);
                    }
                    messages.push(Message::DealerShuffleBeta(self.id.clone(), peerId.clone(), encrypted_deck));
                }
                _ => continue,
            }
        }

        messages
    }

    fn participant_shuffle_beta(&mut self, deck_message: Message) -> Message { //should only take DealerShuffleBetaa
        let message: Message;
        match deck_message {
            Message::DealerShuffleBeta(from, to, deck) => {
                let decrypted_deck: Vec<Vec<u8>> = deck.iter().map(|e| {
                    let dec_card = Cards::decrypt(self.shuffle_key.1.clone(), e.clone());
                    let card = match dec_card {
                        Ok(bits) => bits,
                        Err(_) => panic!("could decrypt"),
                    };
                    card
                }).collect();
                self.enc_cards = decrypted_deck.clone();

                let mut encrypted_deck: Vec<Vec<u8>> = Vec::new();
                for (i, e) in decrypted_deck.iter().enumerate() {
                    let enc_card_option = Cards::encrypt(self.keys[i].0.clone(), e.clone());
                    let enc_card = match enc_card_option {
                        Ok(bits) => bits,
                        Err(_) => panic!("could not unpack"),
                    };
                    encrypted_deck.push(enc_card);
                }
                message = Message::ParticipantShuffleBeta(from, to, encrypted_deck)
            }
            _ => panic!("wrong messagetype")
        }
        message
    }

    fn dealer_shuffle_gamma(&mut self, deck_message: Message) { //should be ParticipantShuffleBeta
        match deck_message {
            Message::ParticipantShuffleBeta(from, to, deck) => {
                let mut dec_card_list: Vec<Vec<u8>> = Vec::new();
                for (i,e) in deck.iter().enumerate() {
                    let dec_card_option = Cards::decrypt(self.keys[i].1.clone(), e.clone());

                    let dec_card = match dec_card_option {
                        Ok(bits) => bits,
                        Err(_) => panic!("could not decrypts"),
                    };

                    dec_card_list.push(dec_card);
                }

                self.dealer_set.insert(from, dec_card_list);
            }
            _ => todo!()
        }
    }

    fn cardSerialize(card: Card) -> Result<Vec<u8>, Box<ErrorKind>> {
        bincode::serialize(&card)
    }

    fn cardDeSerialize(ser_card: Vec<u8>) -> Result<Card, Box<ErrorKind>> {
        bincode::deserialize(&ser_card)
    }

    fn encrypt(key: RsaPublicKey, m: Vec<u8>) -> Result<Vec<u8>, rsa::Error> {
        let mut rng = rand::thread_rng();
        let c = key.encrypt(&mut rng, Pkcs1v15Encrypt, &m);
        c
    }

    fn decrypt(key: RsaPrivateKey, c: Vec<u8>) -> Result<Vec<u8>, rsa::Error> {
        let m = key.decrypt(Pkcs1v15Encrypt, &c);
        m
    }


}

fn keyGen() -> (RsaPublicKey, RsaPrivateKey) {
    let mut rng = rand::thread_rng();
    let keyLen = 1028;
    let sk = RsaPrivateKey::new(&mut rng, keyLen).expect("keyGen failed");
    let pk = RsaPublicKey::from(&sk);

    (pk, sk)
}
