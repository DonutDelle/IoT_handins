#[cfg(test)]

mod tests {
    use std::collections::HashMap;
    use std::collections::HashSet;

    use mental_poker::{key_gen, MentalPoker};
    use tracing::{debug, error, info, instrument, warn};

    use crate::*;
    use crate::messages::*;
    use crate::test_util::*;

    fn unpack(msg: Message) -> MentalPokerMessage {
        match msg {
            Message::MentalPokerMsg(m) => m,
            _ => panic!("wrong message type")
        }
    }

    fn get_deck_from_message(message: Message) -> Vec<Vec<u8>>{
        let unpacked_deck: Vec<Vec<u8>>;
        match message {
            Message::MentalPokerMsg(m) => {
                match m {
                    MentalPokerMessage::Step1Shuffle(deck) => {
                        unpacked_deck = deck;
                    }
                    MentalPokerMessage::Step2Shuffle(deck) => {
                        unpacked_deck = deck;
                    }
                    _ => panic!("uwu")
                }
            }
            _ => panic!("what?")
        }
        unpacked_deck
    }

    fn setup() -> Vec<MentalPoker> {
        let mut peer1 = MentalPoker::new(3, "peer1".to_string(), vec!["peer1".to_string(), "peer2".to_string(), "peer3".to_string()]);
        let mut peer2 = MentalPoker::new(3, "peer2".to_string(), vec!["peer1".to_string(), "peer2".to_string(), "peer3".to_string()]);
        let mut peer3 = MentalPoker::new(3, "peer3".to_string(), vec!["peer1".to_string(), "peer2".to_string(), "peer3".to_string()]);

        //round 1
        let message1 = peer1.initial_shuffle();
        let enc_deck1 = get_deck_from_message(message1);
        let message2 = peer2.step_1_shuffle(&enc_deck1);
        let enc_deck2 = get_deck_from_message(message2);
        let message3 = peer3.step_1_shuffle(&enc_deck2);
        let enc_deck3 = get_deck_from_message(message3);

        //round 2
        let message4 = peer1.step_2_shuffle(&enc_deck3);
        let enc_deck4 = get_deck_from_message(message4);
        let message5 = peer2.step_2_shuffle(&enc_deck4);
        let enc_deck5 = get_deck_from_message(message5);
        peer3.step_2_shuffle(&enc_deck5);

        //deal
        let messages = peer3.deal_cards();
        let mut recieve_message: HashMap<PeerID, Vec<Message>> = HashMap::new();
        for m in messages {
            match m {
                Message::MentalPokerMsg(mm) => {
                    match mm {
                        MentalPokerMessage::DealCards(id, keys, deck, deals) => {
                            if id == "peer1" { // to_string ???
                                let message6a = peer1.recieve_shuffled_deck(&keys, &deck, &deals);
                                recieve_message.insert(id, message6a);
                            } else {
                                let message6b = peer2.recieve_shuffled_deck(&keys, &deck, &deals);
                                recieve_message.insert(id, message6b);
                            }
                        }  
                        _ => panic!("YEEEEEEE")
                    }
                }
                _ => panic!("bro")
            }
        }
        for (_, ms) in recieve_message.into_iter() {
            for m in ms {
                match m {
                    Message::MentalPokerMsg(mm) => {
                        match mm {
                            MentalPokerMessage::SendRespectiveCardKeys(id,keys) => {
                                if id == "peer1" { // to_string ???
                                    peer1.recieve_keys(&keys);
                                }
                                if id == "peer2" { // to_string ???
                                    peer2.recieve_keys(&keys);
                                }
                                if id == "peer3" { // to_string ???
                                    peer3.recieve_keys(&keys);
                                }
                            }
                            _ => panic!("again should not happen")
                        }
                    }
                    _ => panic!("should not happen")
                }
            }
        }
        vec![peer1, peer2, peer3]
    }

    #[tokio::test]
    async fn hands_are_distributed() {
        let peers = setup();
        let mut cards: HashSet<Card> = HashSet::new();

        for mut p in peers.clone() {
            let cards_peer = &p.return_hand();
            for card in cards_peer {
                assert!(!cards.contains(card));
                cards.insert(card.clone());
            }
        }
        assert!(cards.len() == peers[0].card_list.len());
        for card in &peers[0].card_list {
            assert!(cards.contains(card));
        }
    }

    #[tokio::test]
    async fn cards_can_revealed() {
        let mut peers = setup();
        let message1 = peers[0].reveal_all_cards();
        let message2 = peers[2].reveal_all_cards();
        match message1 {
            Message::MentalPokerMsg(m) => {
                match m {
                    MentalPokerMessage::RevealCards(ls) => {
                        for (k,i) in ls {
                            peers[1].receive_private_card(&k, &i);
                        }
                    }
                    _ => panic!()  
                }
            }
            _ => panic!()
        }

        match message2 {
            Message::MentalPokerMsg(m) => {
                match m {
                    MentalPokerMessage::RevealCards(ls) => {
                        for (k,i) in ls {
                            let ser_card = &peers[0].enc_cards[i];
                            let card2 = MentalPoker::card_de_serialize(&mut ser_card.clone()).expect("could not de-ser");

                            dbg!(&card2);

                            peers[1].receive_private_card(&k, &i);
                            let ser_card = &peers[1].enc_cards[i];
                            let card1 = MentalPoker::card_de_serialize(&mut ser_card.clone()).expect("could not de-ser");

                            assert_eq!(card1, card2);
                        }
                    }
                    _ => panic!()  
                }
            }
            _ => panic!()
        }
    }

    #[tokio::test]
    async fn hand_sizes_test() {
        let peers = setup();
        for p in peers {
            for (id, amount) in p.hand_sizes {
                if id == "peer1" { // to_string ???
                    assert_eq!(19, amount);
                } else {
                    assert_eq!(18, amount);
                }
            }
        }
    }

    #[tokio::test]
    async fn final_count_check() {
        let peers = setup();
        for p in peers {
            assert!(p.is_done())
        }
    }

    #[tokio::test]
    async fn rsa_works_with_cards() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();
        let ser_card = MentalPoker::card_serialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c = MentalPoker::encrypt(&pk, &ser_card).expect("should encrypt");
        let c2 = MentalPoker::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = MentalPoker::decrypt(&sk, &c2).expect("should decrypt");
        let mut m2 = MentalPoker::decrypt(&sk2, &m1).expect("should decrypt");

        dbg!(m2.clone());

        let new_card = MentalPoker::card_de_serialize(&mut m2).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn rsa_works_with_cards_single() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = key_gen();
        let ser_card = MentalPoker::card_serialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c2 = MentalPoker::encrypt(&pk, &ser_card).expect("should encrypt");
        let mut m1 = MentalPoker::decrypt(&sk, &c2).expect("should decrypt");

        dbg!(m1.clone());

        let new_card = MentalPoker::card_de_serialize(&mut m1).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn double_enc_works() {
        let m = vec![123];
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();

        let c = MentalPoker::encrypt(&pk, &m).expect("should encrypt");
        let c2 = MentalPoker::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = MentalPoker::decrypt(&sk2, &c2).expect("should decrypt");
        let m2 = MentalPoker::decrypt(&sk, &m1).expect("should decrypt");
        

        assert_eq!(m, m2);
        assert_ne!(m, c);
    }

    #[tokio::test]
    async fn reverse_dec_works() {
        let m = vec![123];
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();

        let c = MentalPoker::encrypt(&pk, &m).expect("should encrypt");
        let c2 = MentalPoker::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = MentalPoker::decrypt(&sk, &c2).expect("should decrypt");
        let m2 = MentalPoker::decrypt(&sk2, &m1).expect("should decrypt");
        

        assert_eq!(m, m2);
        assert_ne!(m, c);
    }

    #[tokio::test]
    async fn rsa_works_mini() {
        let m = vec![2];
        let (pk, sk) = key_gen();

        let c = MentalPoker::encrypt(&pk, &m).expect("should encrypt");
        let m1 = MentalPoker::decrypt(&sk, &c).expect("should decrypt");

        assert_eq!(m, m1);
        assert_ne!(m, c);
    }
}
