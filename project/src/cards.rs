use crate::{main, messages::*};
use crate::{game_elements::*, peer::Peer};
use bincode::{Error, ErrorKind};
use num_bigint::{BigUint};
use num_prime::RandPrime;
use num_integer::Integer;
use rand::rngs::StdRng;
use tracing_subscriber::field::display::Messages;
use std::collections::HashMap;
use strum::IntoEnumIterator;
use tracing::{debug, error, info, instrument, warn};
use color_eyre::eyre::{eyre, Result};

use rand::seq::SliceRandom;
use rand::{thread_rng, Rng, SeedableRng};

/*
This explain the mental poker flow (pre-requisite is that the peers is already in the p2p network):
1. One peer is choosen as the the dealer,
    call dealer.dealer_shuffle_alpha()
    and send each message to a different peer via Message::DealerShuffleAlpha

2. Once Message::DealerShuffleAlpha is recieved,
    call participant_shuffle_alpha with the contents of the recieved Message::DealerShuffleAlpha
    for each peer other than the dealer,
    then Message::ParticipantShuffleAlpha is sent back the the dealer by each on-dealer peer

3. Once the dealer has recieved Message::ParticipantShuffleAlpha from each peer, he then decrypts each card with his own private key,
    then he encrypts each card with their respective cardkey for each deck recieved, then they are sent back as Message:DealerShuffleBeta

4. Each participant then recieves Message:DealerShuffleBeta and decrypts each card with their private key, 
    then they encrypt each card with their respective cardkey and send that back to the dealer as Message:ParticipantShuffleBeta

5. Now both the participants and the dealer holds the info required to draw cards and reveal them, the deck is already shuffled
*/


#[derive(Clone)]
pub struct Cards {
    pub keys: Vec<(EncryptionKey, DecryptionKey)>,
    pub shuffle_key: (EncryptionKey, DecryptionKey),
    pub id: PeerID,
    card_list: Vec<Card>,
    enc_cards: Vec<Vec<u8>>,
    dealer_set: HashMap<PeerID, Vec<Vec<u8>>>,
    dealer: PeerID
}

#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct EncryptionKey{
    pub e: BigUint,
    pub n: BigUint
}
#[derive(serde::Serialize, serde::Deserialize, Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct DecryptionKey{
    pub d: BigUint,
    pub n: BigUint
}


impl Cards {
    pub fn new(jokers: i32, id: PeerID, dealer: PeerID) -> Cards {
        let mut cardkeys: Vec<(EncryptionKey, DecryptionKey)> = Vec::new();
        let mut cardList: Vec<Card> = Vec::new();
        for suit in Suit::iter() {
            for rank in Rank::iter() {
                cardkeys.push(keyGen());
                cardList.push(Card::Card(suit.clone(), rank));
            }
        }
        for joker in 1..(jokers + 1) {
            cardkeys.push(keyGen());
            cardList.push(Card::Joker(joker as usize));
        }

        let vec: Vec<Vec<u8>> = Vec::new();
        let dealer_set: HashMap<PeerID, Vec<Vec<u8>>> = HashMap::new();

        Cards {
            keys: cardkeys,
            shuffle_key: self::keyGen(),
            id: id,
            card_list: cardList,
            enc_cards: vec,
            dealer_set,
            dealer
        }
    }

    pub fn dealer_shuffle_alpha(&self, peers: usize) -> Vec<Message> { //todo refactor
        let mut encryptedDecks: Vec<Message> = Vec::new();

        let mut encCard: Vec<Vec<u8>> = Vec::new();
        for card in self.card_list.iter() {
            let ser_card_option = Cards::cardSerialize(card);

            let ser_card = match ser_card_option {
                Ok(bits) => bits,
                Err(_) => panic!("could not serialize"),
            };
            let c_option = Cards::encrypt(&self.shuffle_key.0, &ser_card);

            let c = match c_option {
                Ok(bits) => bits,
                Err(err) => {
                    dbg!(err);
                    panic!("could not encrypt")
                },
            };

            encCard.push(c.clone());
        }
        encCard.shuffle(&mut thread_rng());
        for _ in 0..peers {
            encryptedDecks.push(Message::DealerShuffleAlpha(self.id.clone(), encCard.clone()));
        }

        encryptedDecks
    }

    pub fn participant_shuffle_alpha(&self, message: Message) -> Message { //todo  peers need to shuffle the same way
        let ser_cards = match message {
            Message::DealerShuffleAlpha(_, vec) => vec,
            _ => panic!("wrong message")
        };
        let mut encCard: Vec<Vec<u8>> = Vec::new();

        for (card_ser) in ser_cards.iter() {
            let card_enc = Cards::encrypt(&self.shuffle_key.0, card_ser);

            encCard.push(
                match card_enc {
                    Ok(bits) => bits,
                    Err(err) => {
                        dbg!(err);
                        panic!("could not encrypt")
                    },
                });

            //encCard.shuffle(&mut thread_rng());//todo shuffle has to be identical
        }

        Message::ParticipantShuffleAlpha(self.id.clone(), encCard)
    }

    pub fn dealer_shuffle_beta(&self, decks: Vec<Message>) -> Vec<Message> { //Should only take List<ParticipantShuffleAlpha>
        let mut messages: Vec<Message> = Vec::new();
        for deck in decks.iter() {
            match deck {
                Message::ParticipantShuffleAlpha(peerId, vec) => {
                    let mut encrypted_deck: Vec<Vec<u8>> = Vec::new();
                    for (i, card) in vec.iter().enumerate() {
                        let c_option = Cards::decrypt(&self.shuffle_key.1, card);

                        let c = match c_option {
                            Ok(bits) => bits,
                            Err(_) => panic!("could not unpack c"),
                        };

                        let encrypted_card_option = Cards::encrypt(&self.keys[i].0, &c);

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

    pub fn participant_shuffle_beta(&mut self, deck_message: Message) -> Message { //should only take DealerShuffleBetaa
        let message: Message;
        match deck_message {
            Message::DealerShuffleBeta(from, to, deck) => {
                let decrypted_deck: Vec<Vec<u8>> = deck.iter().map(|e| {
                    let dec_card = Cards::decrypt(&self.shuffle_key.1, e);
                    let card = match dec_card {
                        Ok(bits) => bits,
                        Err(_) => panic!("could decrypt"),
                    };
                    card
                }).collect();
                self.enc_cards = decrypted_deck.clone();

                let mut encrypted_deck: Vec<Vec<u8>> = Vec::new();
                for (i, e) in decrypted_deck.iter().enumerate() {
                    let enc_card_option = Cards::encrypt(&self.keys[i].0, e);
                    let enc_card = match enc_card_option {
                        Ok(bits) => bits,
                        Err(_) => panic!("could not unpack"),
                    };
                    encrypted_deck.push(enc_card);
                }
                message = Message::ParticipantShuffleBeta(to, from, encrypted_deck)
            }
            _ => panic!("wrong messagetype")
        }
        message
    }

    pub fn dealer_shuffle_gamma(&mut self, deck_message: Message) { //should be ParticipantShuffleBeta
        match deck_message {
            Message::ParticipantShuffleBeta(from, to, deck) => {
                let mut dec_card_list: Vec<Vec<u8>> = Vec::new();
                for (i,e) in deck.iter().enumerate() {
                    let dec_card_option = Cards::decrypt(&self.keys[i].1, &e);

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


    /*
    This explains how to reveal and get cards once shuffleling is complete:
    Get private card:
        1.  The peer who wants to see his own card without others knowing it, firstly he picks his confidant,
            if the peer is the dealer it could be anyone, possibly pick another peer at random, if the peer
            is not the dealer then the confidant should be the dealer
        2. After the confidant is picked the request_private_card is used to get the message
        3. The Message::RequestPrivateCard should then be send to the confidant, who then responds with Message::RespondPrivateCard,
            this message is generated with return_private_card(), this message contains the information neccesary for the peer to se his own card.
        4. The card can now be seend by using the card_from_message() method

    Reveal private card:
        1. when a peer wants to reveal is private card he calls the reval_private_card() method, if the peer is not the dealer
            then this results in one message wich should be sent to the dealer, this message is Message::RevealPrivateCard.
            The dealer can get the de-crypted card by calling the card_from_message() method
        2. When the dealer sees Message::RevealPrivateCard or he wants to reveal a card himself he also uses the reval_private_card() method.
        3. This method call results in a list of broadcasts, Message::BroadCastPrivateCard, which should be sent to all other peers
        4. when any peer recieves Message::BroadCastPrivateCard he has enough infomation to use card_from_message() in order to de-crypt the broadcasted card
    */

    // if peer is the dealer the confidant could be any other peer, othewise the confidant has to be the dealer
    pub fn request_private_card(self, index: usize, confidant: PeerID) -> Message {
        Message::RequestPrivateCard(self.id, confidant, index)
    }

    //Reponse to Message::RequestPrivateCard
    pub fn return_private_card(self, index: usize, sender: PeerID) -> Message {
        Message::RespondPrivateCard(self.id, sender, self.keys[index].1.clone(), index)
    }

    //only the dealer should reveal cards
    pub fn reveal_private_card(self, index: usize) -> Vec<Message> {
        if (self.dealer_set.is_empty()) {
            let mut one_vec: Vec<Message> = vec![];
            one_vec.push(Message::RevealPrivateCard(self.id, self.dealer, self.keys[index].1.clone(), index));
            one_vec
        } else {
            let mut many_vec: Vec<Message> = vec![];
            for _ in self.dealer_set.keys() {
                many_vec.push(
                    Message::BroadCastPrivateCard(self.id.clone(), self.keys[index].1.clone(), index)
                );
            }
            many_vec
        }
    }

    pub fn card_from_message(self, message: Message) -> Card {
        let mut key: DecryptionKey;
        let mut index;
        let mut confidant: PeerID;
        match message {
            Message::RevealPrivateCard(from, _, rsa_private_key, card_index) => {
                key = rsa_private_key;
                index = card_index;
                confidant = from;
            },
            Message::BroadCastPrivateCard(from, rsa_private_key, card_index) => {
                key = rsa_private_key;
                index = card_index;
                confidant = from;
            },
            Message::RespondPrivateCard(from, _, rsa_private_key, card_index) => {
                key = rsa_private_key;
                index = card_index;
                confidant = from;
            },
            _ => panic!("wrong message")
        }

        dbg!(&confidant);
        let encrypted_card: &Vec<u8> = {
            if (self.enc_cards.is_empty()) {
                dbg!(self.dealer_set.keys().collect::<Vec<&String>>());
                self.dealer_set.get(&confidant).expect("could not get participant cards").get(index).expect(&format!("No encrypted card found with idx {}", index))
            } else {
                self.enc_cards.get(index).expect(&format!("No encrypted card found with idx {}", index))
            }
        };
        let mut decrypted_card: Vec<u8> = Cards::decrypt(&key, &encrypted_card).expect("could not decrypt card");
        dbg!(&encrypted_card);
        dbg!(&decrypted_card);
        Cards::cardDeSerialize(&mut decrypted_card).expect("could not de-serialise card")
    }       

    pub fn cardSerialize(card: &Card) -> Result<Vec<u8>, Box<ErrorKind>> {
        bincode::serialize(&card)
    }

    pub fn cardDeSerialize(ser_card:&mut Vec<u8>) -> Result<Card, Box<ErrorKind>> {
        let missing_zeroes = 12 - ser_card.len();
        let mut zeroes: Vec<u8> = (0..missing_zeroes).map(|e| 0u8).collect();
        zeroes.append(ser_card);
        bincode::deserialize(&zeroes)
    }

    pub fn encrypt(key: &EncryptionKey, msg: &Vec<u8>) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_be(msg);
        if int < key.n {
            return Ok(int.modpow(&key.e, &key.n).to_bytes_be());
        }
        Err(eyre!("Message too big"))
    }

    pub fn decrypt(key: &DecryptionKey, ciphertext: &Vec<u8>) -> Result<Vec<u8>> {
        let int = BigUint::from_bytes_be(ciphertext);
        if int < key.n {
            return Ok(int.modpow(&key.d, &key.n).to_bytes_be());
        }
        Err(eyre!("Message too big"))
    }
}


pub fn keyGen() -> (EncryptionKey, DecryptionKey) {
    let mut rng = StdRng::seed_from_u64(69);

    // let key_length = 1024;
    // let p: BigUint = rng.gen_prime_exact(key_length, None);
    // let q: BigUint = rng.gen_prime_exact(key_length, None);
    let qq = "123658460577310586452536566684298542155957203968774044361024829283584468142264643380763629988556871407001460420163110725881637774751573283629986387774351673128785807276295175652860076507292264375130567228728487207676175426733172225169075683477884360814559412555465161842279092778274422773781016773080496319933";
    let pp = "170558400953641993463395373087832913150375709654384402564909386819520059635961552039386938255594124855056612330578632952488191259750832123765317104433774003296836541916892293660961503487952874415506980656743343752639078277660187069358763927885512971158154859297376641532978550731956834598175887505205162675329";
    let p: BigUint = pp.parse().unwrap();
    let q: BigUint = qq.parse().unwrap();
     
    let card: Card = Card::Card(Suit::Spades, Rank::Eight);
    let n = p.clone() * q.clone();
    let div = (p-1u8)*(q-1u8);

    let mut rng = rand::thread_rng();
    let d = loop {
        let x = rng.gen_range((BigUint::from(0u8))..n.clone());
        if x.gcd(&div) == BigUint::from(1u8) {
            break x;
        }
    };

    let e = d.modinv(&div).expect("mod option failed");

    (
        EncryptionKey{e,n: n.clone()},
        DecryptionKey{d,n},
    )
}