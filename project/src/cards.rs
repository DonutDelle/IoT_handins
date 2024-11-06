use crate::messages::*;
use crate::{game_elements::*, peer::Peer};
use rsa::{Pkcs1v15Encrypt, RsaPrivateKey, RsaPublicKey};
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

pub struct Cards {
    pub keys: Vec<(RsaPublicKey, RsaPrivateKey)>,
    pub shuffle_key: (RsaPublicKey, RsaPrivateKey),
    pub id: PeerID,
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
        Cards {
            keys: cardkeys,
            shuffle_key: self::keyGen(),
            id: id,
        }
    }

    pub fn dealer_shuffle_alpha(self, peers: usize) -> Vec<Message> {
        let mut encryptedDecks: Vec<Message> = Vec::new();
        let mut rng = rand::thread_rng();

        for _ in 0..peers {
            let mut encCard: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
            for suit in Suit::iter() {
                for rank in Rank::iter() {

                    let card = Card::Card(suit.clone(), rank.clone());

                    let suit_value = suit.clone() as u8;
                    let rank_value = rank.clone() as u8;
                    let enc_suit =
                        self.shuffle_key
                            .0
                            .encrypt(&mut rng, Pkcs1v15Encrypt, &[suit_value]);
                    let enc_rank =
                        self.shuffle_key
                            .0
                            .encrypt(&mut rng, Pkcs1v15Encrypt, &[rank_value]);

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

                    encCard.push((suit_final, rank_final));
                }
            }
            encCard.shuffle(&mut thread_rng());
            encryptedDecks.push(Message::DealerShuffleAlpha(self.id.clone(), encCard));
        }

        encryptedDecks
    }

    fn participant_shuffle_alpha(self, encCards: Vec<(Vec<u8>, Vec<u8>)>) -> Message {
        let mut encCard: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut rng = rand::thread_rng();
        for (suit, rank) in encCards.iter() {
            let enc_suit = self.shuffle_key.0.encrypt(&mut rng, Pkcs1v15Encrypt, suit);
            let enc_rank = self.shuffle_key.0.encrypt(&mut rng, Pkcs1v15Encrypt, rank);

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

            encCard.shuffle(&mut thread_rng());
            encCard.push((suit_final, rank_final));
        }

        Message::ParticipantShuffleAlpha(self.id.clone(), encCard)
    }

    fn dealer_shuffle_beta(self, decks: Vec<Message>) -> Vec<Message> {
        for deck in decks.iter() {
            match deck {
                Message::ParticipantShuffleAlpha(peerId, vec) => {
                    for (i, (suit_enc, rank_enc)) in vec.iter().enumerate() {
                        let suit = self.shuffle_key.1.decrypt(Pkcs1v15Encrypt, suit_enc);
                        let rank = self.shuffle_key.1.decrypt(Pkcs1v15Encrypt, rank_enc);

                        let suit_final: Vec<u8>;
                        let rank_final: Vec<u8>;
                        if let Ok(option) = suit {
                            suit_final = option;
                        } else {
                            continue;
                        }
                        if let Ok(option) = rank {
                            rank_final = option;
                        } else {
                            continue;
                        }


                    }
                }
                _ => todo!(),
            }
        }

        todo!()
    }
}

fn keyGen() -> (RsaPublicKey, RsaPrivateKey) {
    let mut rng = rand::thread_rng();
    let keyLen = 1028;
    let sk = RsaPrivateKey::new(&mut rng, keyLen).expect("keyGen failed");
    let pk = RsaPublicKey::from(&sk);

    (pk, sk)
}
