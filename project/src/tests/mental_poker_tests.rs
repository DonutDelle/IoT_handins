#[cfg(test)]

mod tests {
    use cards::{keyGen, Cards};
    use tracing::{debug, error, info, instrument, warn};

    use crate::*;
    use crate::test_util::*;

    fn setup() -> (Cards, Vec<Cards>) {
        let mut dealer = Cards::new(3, "dealer".to_string(), "dealer".to_string());
        let mut peer1 = Cards::new(3, "peer1".to_string(), "dealer".to_string());
        let mut peer2 = Cards::new(3, "peer2".to_string(), "dealer".to_string());
        let mut peer3 = Cards::new(3, "peer3".to_string(), "dealer".to_string());
        let mut peers = vec![peer1];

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
            Message::RequestPrivateCard(from, to, index) => dealer.clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };
            
        let card_peer: Card = peers[0].clone().card_from_message(respond_private_card);

        //dealer get card from peer
        let request_private_card: Message = dealer.clone().request_private_card(43, "peer1".to_string());

        let respond_private_card = match request_private_card {
            Message::RequestPrivateCard(from, to, index) => peers[0].clone().return_private_card(index, from),
            _ => panic!("wrong message")
        };

        let card_dealer: Card = dealer.clone().card_from_message(respond_private_card);

        assert_eq!(card_peer, card_dealer);
    }

    #[tokio::test]
    async fn rsa_works_with_cards() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = keyGen();
        let (pk2, sk2) = keyGen();
        let ser_card = Cards::cardSerialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c = Cards::encrypt(&pk, &ser_card).expect("should encrypt");
        let c2 = Cards::encrypt(&pk2, &c).expect("should encrypt");
        let mut m1 = Cards::decrypt(&sk, &c2).expect("should decrypt");
        let mut m2 = Cards::decrypt(&sk2, &m1).expect("should decrypt");

        dbg!(m2.clone());

        let new_card = Cards::cardDeSerialize(&mut m2).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn rsa_works_with_cards_single() {
        let card: Card = Card::Card(Suit::Spades, Rank::Eight);
        let (pk, sk) = keyGen();
        let ser_card = Cards::cardSerialize(&card).expect("could not seri card");
        dbg!(ser_card.clone());

        let c2 = Cards::encrypt(&pk, &ser_card).expect("should encrypt");
        let mut m1 = Cards::decrypt(&sk, &c2).expect("should decrypt");

        dbg!(m1.clone());

        let new_card = Cards::cardDeSerialize(&mut m1).expect("should give original card");

        assert_eq!(card.clone(), new_card.clone());
    }

    #[tokio::test]
    async fn double_enc_works() {
        let m = vec![123];
        let (pk, sk) = keyGen();
        let (pk2, sk2) = keyGen();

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
        let (pk, sk) = keyGen();
        let (pk2, sk2) = keyGen();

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
        let (pk, sk) = keyGen();
        let (pk2, sk2) = keyGen();

        let c = Cards::encrypt(&pk, &m).expect("should encrypt");
        let mut m1 = Cards::decrypt(&sk, &c).expect("should decrypt");

        assert_eq!(m, m1);
        assert_ne!(m, c);
    }
}
