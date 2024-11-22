#[cfg(test)]

mod tests {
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

    fn setup() -> (MentalPoker, Vec<MentalPoker>) {
        let mut dealer = MentalPoker::new(3, "dealer".to_string(), "dealer".to_string());
        let peer1 = MentalPoker::new(3, "peer1".to_string(), "dealer".to_string());
        let peer2 = MentalPoker::new(3, "peer2".to_string(), "dealer".to_string());
        // let peer3 = Cards::new(3, "peer3".to_string(), "dealer".to_string());
        let peers = vec![peer1, peer2];

        let step_0 = unpack(dealer.dealer_shuffle_alpha());

        let mut step_1: Vec<Message> = vec![];
        for p in peers.clone().iter() {
            let step_1_i = p.participant_shuffle_alpha(&step_0);
            step_1.push(step_1_i);
        }

        let mut step_2: Vec<Message> = vec![];
        for m in step_1 {
            let step_2_i = dealer.dealer_shuffle_beta(&unpack(m));
            step_2.push(step_2_i);
        }

        let mut new_peers = vec![];
        let mut step_3: Vec<Message> = vec![];
        for (i,mut p) in peers.into_iter().enumerate() {
            let step_3_i = p.participant_shuffle_beta(&unpack(step_2[i].clone()));
            new_peers.push(p);
            step_3.push(step_3_i.clone());
        }

        for m in step_3 {
            dealer.dealer_shuffle_gamma(&unpack(m));
        }

        (dealer, new_peers)
    }

    #[tokio::test]
    async fn test_get_private() {
        let (dealer, peers) = setup();

        //get card from dealer
        let request_private_card: Message = peers[0].clone().request_private_card(43, &"dealer".to_string());

        let respond_private_card = match request_private_card {
            Message::MentalPokerMsg(MentalPokerMessage::RequestPrivateCard(from, _to, index)) => dealer.clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };
            
        let card_peer: Card = peers[0].clone().card_from_message(respond_private_card);

        //dealer get card from peer
        let request_private_card: Message = dealer.clone().request_private_card(43, &"peer1".to_string());

        let respond_private_card = match request_private_card {
            Message::MentalPokerMsg(MentalPokerMessage::RequestPrivateCard(from, _to, index)) => peers[0].clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };

        let card_dealer: Card = dealer.clone().card_from_message(respond_private_card);

        assert_eq!(card_peer, card_dealer);
    }

    #[tokio::test]
    async fn test_broadcast_dealer() {
        let (dealer, peers) = setup();

        let messages = dealer.reveal_private_card(10);

        let card1 = peers[0].clone().card_from_message(messages.clone());
        let card2 = peers[1].clone().card_from_message(messages.clone());

        assert_eq!(card1, card2)
    }

    #[tokio::test]
    async fn test_broadcast_peer() {
        let (dealer, peers) = setup();

        let message_peer = peers[0].clone().reveal_private_card(10);

        let card_dealer = dealer.clone().card_from_message(message_peer.clone());

        let message_dealer = dealer.clone().reveal_private_card(10);

        let card_peer = peers[1].clone().card_from_message(message_dealer.clone());

        assert_eq!(card_dealer, card_peer)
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
