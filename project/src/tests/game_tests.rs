#[cfg(test)]
mod tests {
    use crate::*;
    //use crate::game::*;
    use crate::test_util::*;
    use crate::game_elements::Move;

    fn generate_games(amount: usize) -> Vec<game::Game> {
        let mut games = vec![];
        let mut peerlist = vec![];
        for i in 0..amount {
            peerlist.push(i.to_string());
        }
        for i in 0..amount {
            let game = game::Game::new(peerlist.clone(), i.to_string());
            games.push(game);
        }
        games
    }

    fn make_valid_move_for_all_games(games: Vec<game::Game>, next_move: Move) -> Vec<game::Game> {
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {assert!(g.make_move(&next_move).is_ok()); g}).collect();
        games
    }

    fn make_non_valid_move_for_all_games(games: Vec<game::Game>, next_move: Move) -> Vec<game::Game> {
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {assert!(g.make_move(&next_move).is_err()); g}).collect();
        games
    }

    #[tokio::test]
    async fn test_hand_size_3_play() {
        let games = generate_games(3);
        let hands = vec![3,3,3];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("2".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Clubs, Rank::Four)]));
        assert!(games[0].get_winner() == Some("0".to_string()));
    }

    #[tokio::test]
    async fn test_have_to_play_same_amount_of_cards() {
        let games = generate_games(5);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five),Card::Card(Suit::Spades, Rank::Five)]));
        let games = make_non_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Clubs, Rank::Five)])); 
        let games = make_non_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![]));
        let games = make_non_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Hearts, Rank::Five),Card::Card(Suit::Diamonds, Rank::Five),Card::Card(Suit::Clubs, Rank::Five)]));
        let _ = make_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Hearts, Rank::Five),Card::Card(Suit::Diamonds, Rank::Five)]));    
    }

    #[tokio::test]
    async fn test_cannot_play_no_cards() {
        let games = generate_games(5);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let _ = make_non_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![]));    
    }

    #[tokio::test]
    async fn test_cannot_play_more_than_4_cards() {
        let games = generate_games(5);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let _ = make_non_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Hearts, Rank::Five),Card::Card(Suit::Diamonds, Rank::Five),Card::Card(Suit::Clubs, Rank::Five),Card::Card(Suit::Spades, Rank::Five),Card::Card(Suit::Diamonds, Rank::Five)]));    
    }

    #[tokio::test]
    async fn test_jokers_clear() {
        let games = generate_games(5);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Spades,Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::BoardClear("1".to_string(), Card::Joker(0)));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Spades,Rank::Four)]));
        let games = make_valid_move_for_all_games(games, Move::BoardClear("2".to_string(), Card::Joker(0)));
        let _ = make_valid_move_for_all_games(games, Move::PlayCards("2".to_string(), vec![Card::Card(Suit::Spades,Rank::Three)]));
    }

    #[tokio::test]
    async fn test_tens_clear() {
        let games = generate_games(5);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Spades,Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::BoardClear("1".to_string(), Card::Card(Suit::Spades,Rank::Ten)));
        let games = make_valid_move_for_all_games(games, Move::PlayCards("1".to_string(), vec![Card::Card(Suit::Spades,Rank::Four)]));
        let games = make_valid_move_for_all_games(games, Move::BoardClear("2".to_string(), Card::Card(Suit::Spades,Rank::Ten)));
        let _ = make_valid_move_for_all_games(games, Move::PlayCards("2".to_string(), vec![Card::Card(Suit::Spades,Rank::Three)]));
    }

    #[tokio::test]
    async fn test_all_passes_clears_board() {
        let games = generate_games(3);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let games = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Spades,Rank::Five)]));
        let games = make_valid_move_for_all_games(games, Move::Pass("1".to_string()));
        let games = make_valid_move_for_all_games(games, Move::Pass("2".to_string()));
        let _ = make_valid_move_for_all_games(games, Move::PlayCards("0".to_string(), vec![Card::Card(Suit::Spades,Rank::Four)]));
    }

    #[tokio::test]
    async fn test_cannot_pass_on_first_play() {
        let games = generate_games(3);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let _ = make_non_valid_move_for_all_games(games, Move::Pass("0".to_string()));
    }

    #[tokio::test]
    async fn test_cannot_pass_on_anothers_turn() {
        let games = generate_games(3);
        let hands = vec![13,13,13];
        let games: Vec<game::Game> = games.into_iter().map(|mut g| {g.deal_hands(hands.clone()); g}).collect();
        let _ = make_non_valid_move_for_all_games(games, Move::Pass("1".to_string()));
    }

}
