#[cfg(test)]

mod tests {
    use cards::{key_gen, Cards};
    use tracing::{debug, error, info, instrument, warn};

    use crate::*;
    use crate::test_util::*;

    fn setup() -> (Cards, Vec<Cards>) {
        let mut dealer = Cards::new(3, "dealer".to_string(), "dealer".to_string());
        let peer1 = Cards::new(3, "peer1".to_string(), "dealer".to_string());
        let peer2 = Cards::new(3, "peer2".to_string(), "dealer".to_string());
        // let peer3 = Cards::new(3, "peer3".to_string(), "dealer".to_string());
        let peers = vec![peer1, peer2];

        let n = peers.len();

        let step_0 = dealer.dealer_shuffle_alpha(n);

        let mut step_1: Vec<Message> = vec![];
        for (i,p) in peers.clone().iter().enumerate() {
            let step_1_i = p.participant_shuffle_alpha(step_0[i].clone());
            step_1.push(step_1_i);
        }

        let step_2 = dealer.dealer_shuffle_beta(step_1);

        let mut new_peers = vec![];
        let mut step_3: Vec<Message> = vec![];
        for (i,mut p) in peers.into_iter().enumerate() {
            let step_3_i = p.participant_shuffle_beta(step_2[i].clone());
            new_peers.push(p);
            step_3.push(step_3_i.clone());
        }

        for m in step_3 {
            dealer.dealer_shuffle_gamma(m);
        }

        (dealer, new_peers)
    }

    #[tokio::test]
    async fn test_get_private() {
        let (dealer, peers) = setup();

        //get card from dealer
        let request_private_card: Message = peers[0].clone().request_private_card(43, "dealer".to_string());

        let respond_private_card = match request_private_card {
            Message::RequestPrivateCard(from, _to, index) => dealer.clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };
            
        let card_peer: Card = peers[0].clone().card_from_message(respond_private_card);

        //dealer get card from peer
        let request_private_card: Message = dealer.clone().request_private_card(43, "peer1".to_string());

        let respond_private_card = match request_private_card {
            Message::RequestPrivateCard(from, _to, index) => peers[0].clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };

        let card_dealer: Card = dealer.clone().card_from_message(respond_private_card);

        assert_eq!(card_peer, card_dealer);
    }

    #[tokio::test]
    async fn test_broadcast_dealer() {
        let (dealer, peers) = setup();

        let messages = dealer.reveal_private_card(10);

        let card1 = peers[0].clone().card_from_message(messages[0].clone());
        let card2 = peers[1].clone().card_from_message(messages[1].clone());

        assert_eq!(card1, card2)
    }

    #[tokio::test]
    async fn test_broadcast_peer() {
        let (dealer, peers) = setup();

        let message_peer = peers[0].clone().reveal_private_card(10);

        let card_dealer = dealer.clone().card_from_message(message_peer[0].clone());

        let message_dealer = dealer.clone().reveal_private_card(10);

        let card_peer = peers[1].clone().card_from_message(message_dealer[1].clone());

        assert_eq!(card_dealer, card_peer)
    }

    #[tokio::test]
    async fn rsa_works_with_cards() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();
        let ser_card = Cards::card_serialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c = Cards::encrypt(&pk, &ser_card).expect("should encrypt");
        let c2 = Cards::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = Cards::decrypt(&sk, &c2).expect("should decrypt");
        let mut m2 = Cards::decrypt(&sk2, &m1).expect("should decrypt");

        dbg!(m2.clone());

        let new_card = Cards::card_de_serialize(&mut m2).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn rsa_works_with_cards_single() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = key_gen();
        let ser_card = Cards::card_serialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c2 = Cards::encrypt(&pk, &ser_card).expect("should encrypt");
        let mut m1 = Cards::decrypt(&sk, &c2).expect("should decrypt");

        dbg!(m1.clone());

        let new_card = Cards::card_de_serialize(&mut m1).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn double_enc_works() {
        let m = vec![123];
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();

        let c = Cards::encrypt(&pk, &m).expect("should encrypt");
        let c2 = Cards::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = Cards::decrypt(&sk2, &c2).expect("should decrypt");
        let m2 = Cards::decrypt(&sk, &m1).expect("should decrypt");
        

        assert_eq!(m, m2);
        assert_ne!(m, c);
    }

    #[tokio::test]
    async fn reverse_dec_works() {
        let m = vec![123];
        let (pk, sk) = key_gen();
        let (pk2, sk2) = key_gen();

        let c = Cards::encrypt(&pk, &m).expect("should encrypt");
        let c2 = Cards::encrypt(&pk2, &c).expect("should encrypt");
        let m1 = Cards::decrypt(&sk, &c2).expect("should decrypt");
        let m2 = Cards::decrypt(&sk2, &m1).expect("should decrypt");
        

        assert_eq!(m, m2);
        assert_ne!(m, c);
    }

    #[tokio::test]
    async fn rsa_works_mini() {
        let m = vec![2];
        let (pk, sk) = key_gen();

        let c = Cards::encrypt(&pk, &m).expect("should encrypt");
        let m1 = Cards::decrypt(&sk, &c).expect("should decrypt");

        assert_eq!(m, m1);
        assert_ne!(m, c);
    }
}
