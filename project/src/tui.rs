use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode, KeyModifiers, MouseEvent, MouseEventKind};
use futures::{FutureExt, StreamExt};
use opentelemetry::Key;
use rand::seq::SliceRandom;
use ratatui::{layout::{Constraint, Layout}, text::Text, DefaultTerminal, Frame};
use ratatui::widgets::{Block, Row, Table, Paragraph, Borders, Wrap, Scrollbar, ScrollbarOrientation, ScrollbarState};
use ratatui::prelude::*;
use strum::IntoEnumIterator;
use tui_input::{Input, InputRequest, StateChanged};
use color_eyre::eyre::Result;
use rand::{thread_rng, Rng};
use core::panic;
use std::{f64::*, usize};
use std::sync::Arc;
use tokio::{sync::{Mutex, MutexGuard}};
use tokio::sync::mpsc::{Sender, Receiver};
use std::task::{Context, Waker};
use std::cmp::max;

use crate::messages::*;
use crate::game_elements::*;
use crate::game::*;



fn all_cards(jokers: usize) -> Vec<Card> {
    let mut card_list: Vec<Card> = Vec::new();
    for suit in Suit::iter() {
        for rank in Rank::iter() {
            card_list.push(Card::Card(suit.clone(), rank));
        }
    }
    for joker in 1..(jokers + 1) {
        card_list.push(Card::Joker(joker));
    }
    card_list
}

#[derive(Debug)]
pub struct App {
    // Current value of the input field
    pub game: Arc<Mutex<Game>>,
    input: Input,
    should_quit: bool,
    frame_counter: usize,
    pub log: Vec<(String,LogColor)>,
    log_scroll: usize,
    command_tx: Sender<String>,
    log_rx: Receiver<(String,LogColor)>,
}

impl App {
    pub fn new(game: Arc<Mutex<Game>>, tx: Sender<String>, rx: Receiver<(String,LogColor)>) -> Self {
        // let mut rng = rand::thread_rng();
        // let players = vec!["Alice".into(), "Bob".into(), "Charlie".into(), "David".into(), "Eve".into(), "Frank".into(), "Grace".into()];
        // let hand_sizes: Vec<usize> = (0..players.len()).map(|_| rng.gen_range(10..20)).collect();
        // let mut log: Vec<Line<>> = vec![];
        // for i in 1..20 {
        //     log.push(Line::from(format!("This is a log message {}", i)));
        // }
        Self {
            game,
            input: "".into(),
            should_quit: false,
            frame_counter: 0,
            log: vec![],
            log_scroll: 0,
            command_tx: tx,
            log_rx: rx,
        }
    }

    pub fn set_game(&mut self, game: Arc<Mutex<Game>>) {
        self.game = game;
    }

    fn create_player_list(&self, game_lock: &MutexGuard<'_, Game>) -> (Vec<String>,Vec<usize>,usize) {
        // let game_lock = self.game.lock().await;
        let my_index = game_lock.players.iter().position(|p| p == &game_lock.id).unwrap() + 1;

        let p_len = game_lock.players.len();

        let top_players: usize = if p_len == 1 {
            0
        } else if matches!(p_len, 2..=4) {
            1
        } else if p_len == 5 {
            2
        } else {
            3
        };
        let left_players: usize = if matches!(p_len, 0..=2) {
            0
        } else if matches!(p_len, 3..=6) {
            1
        } else {
            f64::ceil((p_len - 4) as f64 / 2_f64) as usize
        };
        let right_players: usize = if matches!(p_len, 0..=3) {
            0
        } else if matches!(p_len, 4..=5) {
            1
        } else {
            f64::floor((p_len - 4) as f64 / 2_f64) as usize
        };
        let mut j = right_players;
        let mut player_list: Vec<String> = game_lock.players.iter().cycle().skip(my_index + left_players).take(top_players).map(|p| p.to_string()).collect();
        let mut hand_sizes: Vec<usize> = game_lock.player_hand_sizes.iter().cycle().skip(my_index + left_players).take(top_players).copied().collect();
        for i in (1..left_players+1).rev() {
            player_list.extend(game_lock.players.iter().cycle().skip(my_index + i - 1).take(1).map(|p| p.to_string()));
            hand_sizes.extend(game_lock.player_hand_sizes.iter().cycle().skip(my_index + i - 1).take(1).copied());
            if j > 0 {
                
                player_list.extend(game_lock.players.iter().cycle().skip(my_index + left_players + top_players + right_players - j).take(1).map(|p| p.to_string()));
                hand_sizes.extend(game_lock.player_hand_sizes.iter().cycle().skip(my_index + left_players + top_players + right_players - j).take(1).copied());
                j -= 1;
            }
        }
        player_list.push(game_lock.id.clone());
        hand_sizes.push(game_lock.hand.len());
        let current_player_index_option = player_list.iter().position(|p| p == &game_lock.current_player);

        let current_player_index = if let Some(i) = current_player_index_option {
            i
        } else {
            panic!("{:?}, {:?}",game_lock.current_player, player_list);
            0
        }; 
        
        (player_list, hand_sizes, current_player_index)
    } 

    /// Create a table with the given hand. Returns table along with minimum needed table height
    fn create_table(&self, hand: &Vec<Card>) -> Table {
        use Constraint::{Length, Fill};

        let maybe_max_len = hand.iter().map(|c| c.to_string().len()).max();
        let max_len = maybe_max_len.unwrap_or(0);
        
        // Order: spades, hearts, diamonds, clubs, jokers
        let mut grouped_cards: Vec<Vec<Card>> = vec![vec![], vec![], vec![], vec![], vec![]];
        for c in hand.iter().rev() {
            let idx = match c {
                Card::Card(Suit::Spades, _) => 0,
                Card::Card(Suit::Hearts, _) => 1,
                Card::Card(Suit::Diamonds, _) => 2,
                Card::Card(Suit::Clubs, _) => 3,
                Card::Joker(_) => 4,
            };
            grouped_cards[idx].push(c.clone());
        }
        let mut row_vecs: Vec<Vec<String>> = vec![vec![]; max_len];
        while !grouped_cards.iter().all(|g| g.is_empty()) {
            for i in 0..max_len {
                for g in &mut grouped_cards {
                    if let Some(c) = g.pop() {
                        row_vecs[i].push(format!("{}) {}", c.to_number(), c));
                    } else {
                        row_vecs[i].push("".to_string());
                    }
                }
            }
        }

        let widths: Vec<Constraint> = vec![Fill(1); 5];
        let rows = row_vecs.into_iter().map(|rv| Row::new(rv)).collect::<Vec<Row>>();
        let table = Table::new(rows, widths)
            // .column_spacing(5)
            .block(Block::bordered().title("Your hand"));

        table
    }

    async fn handle_key_event(&mut self, event: KeyEvent) {
        if event.kind != KeyEventKind::Press {
            return;
        }
        match event.code {
            KeyCode::Esc => {
                self.should_quit = true; 
            },
            KeyCode::Char('u') if event.modifiers == KeyModifiers::CONTROL => {
                let req = InputRequest::DeleteLine;
                let _resp = self.input.handle(req);
            }
            KeyCode::Char(' ') => {
                let req = InputRequest::InsertChar(' ');
                let _resp = self.input.handle(req);
            },
            KeyCode::Char(to_insert) => {
                let req = InputRequest::InsertChar(to_insert);
                let _resp = self.input.handle(req);
            },
            KeyCode::Backspace => {
                let req = InputRequest::DeletePrevChar;
                let _resp = self.input.handle(req);
            },
            KeyCode::Right => {
                let req = InputRequest::GoToNextChar;
                let _resp = self.input.handle(req);
            }
            KeyCode::Left => {
                let req = InputRequest::GoToPrevChar;
                let _resp = self.input.handle(req);
            }
            KeyCode::Down => {
                if self.log_scroll < self.log.len() {
                    self.log_scroll += 1;
                }
            },
            KeyCode::Up => {
                self.log_scroll = self.log_scroll.saturating_sub(1);
            },
            KeyCode::Enter => {
                let query = self.input.value().to_string();
                let req = InputRequest::DeleteLine;
                let _resp = self.input.handle(req);
                //let _play: Vec<Card> = query.split(' ').filter(|i| (i.to_string()).parse::<usize>().is_ok()).map(|i| card_from_number(i.parse().expect("Plays are not numbers"))).collect();  
                // let input = query.split(' ').collect::<Vec<&str>>();
                self.command_tx.send(query).await.expect("Failed to send query");
                }

                // todo!("Perform card play query");
            _ => ()
        }
    }

    pub async fn run(&mut self, mut terminal: DefaultTerminal) -> Result<()> {
        let mut reader = event::EventStream::new();
        let mut ticker = tokio::time::interval(tokio::time::Duration::from_millis(100));

        loop {
            if self.should_quit {
                return Ok(());
            }

            if let Ok(log) = self.log_rx.try_recv() {
                self.log.push(log);
            }
            
            let game_lock = self.game.lock().await;
            terminal.draw(|frame| {
                self.draw(frame, &game_lock)
            })?;
            drop(game_lock);
            let ev = tokio::select! {
                maybe_event = reader.next().fuse() => {
                    if let Some(Ok(ev)) = maybe_event {
                        Some(ev)
                    } else {
                        println!("Event stream ended");
                        None
                    }
                },
                _ = ticker.tick().fuse() => {
                    self.frame_counter += 1;
                    None
                }
            };
            match ev {
                Some(Event::Key(key)) => {
                    self.handle_key_event(key).await;
                },
                None => (),
                _ => ()
            }
        }
    }

    fn draw(&self, frame: &mut Frame<'_>, game_lock: &MutexGuard<'_, Game>) {
        use Constraint::{Fill, Length, Min};

        let hand = &game_lock.hand;
        let mut table = self.create_table(hand);

        let sub = game_lock.players.len().saturating_sub(6);
        let extra_layers = sub/2 + (sub%2 != 0) as usize;

        let mut top_vert_layout = vec![Length(1), Fill(2), Fill(1), Fill(2), Fill(1)];
        for _ in 0..extra_layers {
            top_vert_layout.push(Fill(2));
            top_vert_layout.push(Fill(1));
        }
        // top_vert_layout.push(Length(hand_height as u16));
        // top_vert_layout.push(Length(3));
        top_vert_layout.push(Length(15));
        let vertical = Layout::vertical(top_vert_layout);
        let vertical_split = vertical.split(frame.area());
  
        
        //let vertical = Layout::vertical([Length(1), Fill(1), Min(2), Fill(1), Min(2), Fill(1), Length(3)]);
        //let [title_area, top_players, top_space, play_area, bottom_space, your_hand, input_area] = vertical.areas(frame.area());
        
        let mut top_layout = vec![Fill(1)];
        if game_lock.players.len() == 1{
        }else if matches!(game_lock.players.len(), 2..=4) {
            top_layout.push(Length(30));
            top_layout.push(Fill(1));
        } else if game_lock.players.len() == 5 {
            top_layout.push(Length(30));
            top_layout.push(Fill(1));
            top_layout.push(Length(30));
            top_layout.push(Fill(1));
        } else {
            for _ in 0..3 {
                top_layout.push(Length(30));
                top_layout.push(Fill(1));
            }
        }
        let horizontal_top = Layout::horizontal(top_layout);
        
        let horizontal_mid = Layout::horizontal([Length(30), Fill(1), Length(40), Fill(1), Length(30)]);


        

        // Title
        frame.render_widget(Block::bordered().title(format!("Røvhul, frame: {}", self.frame_counter)), vertical_split[0]);

        let (player_list, hand_sizes, current_player) = self.create_player_list(game_lock);
        
        let mut player_index = 0;

        // Top players
        let top_areas = horizontal_top.split(vertical_split[1]);
        frame.render_widget(Block::default().title(""), top_areas[0]);
        for i in (1..top_areas.len() - 1).step_by(2) {
            self.render_player(frame, top_areas[i], &player_list[player_index], hand_sizes[player_index], player_index == current_player);
            // frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), top_areas[i]);
            frame.render_widget(Block::default().title(""), top_areas[i + 1]);
            player_index += 1;
        }

        // Spacing
        frame.render_widget(Block::default().title(""), vertical_split[2]);

        // First middle layer
        let [left_players, left_space, card_pile, right_space, right_players] = horizontal_mid.areas(vertical_split[3]);
        if game_lock.players.len() > 2 {
            self.render_player(frame, left_players, &player_list[player_index], hand_sizes[player_index], player_index == current_player);
            // frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), left_players);
            player_index += 1;
        } else {
            frame.render_widget(Block::default().title(""), left_players);
        }
        frame.render_widget(Block::default().title(""), left_space);

        self.render_card_pile(frame, card_pile, &game_lock.card_pile);
        frame.render_widget(Block::bordered().title("Cardpile"), card_pile);

        frame.render_widget(Block::default().title(""), right_space);
        if game_lock.players.len() > 3 {
            self.render_player(frame, right_players, &player_list[player_index], hand_sizes[player_index], player_index == current_player);
            // frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), right_players);
            player_index += 1;
        } else {
            frame.render_widget(Block::default().title(""), right_players);
        }

        // Spacing
        frame.render_widget(Block::default().title(""), vertical_split[4]);

        // Further middle layers
        for i in (0..((player_list.len()+1).saturating_sub(6))).step_by(2) {
            let horizontal_mid2 = Layout::horizontal([Length(30), Fill(1), Length(30)]);
            let [left_players2, space, right_players2] = horizontal_mid2.areas(vertical_split[5 + i]);
            self.render_player(frame, left_players2, &player_list[player_index], hand_sizes[player_index], player_index == current_player);
            // frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), left_players2);
            player_index += 1;
            frame.render_widget(Block::default().title(""), space);
            if player_index < player_list.len() {
                self.render_player(frame, right_players2, &player_list[player_index], hand_sizes[player_index], player_index == current_player);
                // frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), right_players2);
                player_index += 1;
            } else {
                frame.render_widget(Block::default().title(""), right_players2);
            }
        }

        // Hand and input
        let horizontal_input = Layout::horizontal([Fill(3), Fill(1)]);
        let [inp_hand_area, log_area] = horizontal_input.areas(vertical_split[vertical_split.len() - 1]);
        let vertical_input = Layout::vertical([Fill(1), Length(3)]);
        let [hand_area, input_area] = vertical_input.areas(inp_hand_area);

        // Hand
        if player_index == current_player {
            table = table.style(Style::default().fg(Color::Green));
        }
        frame.render_widget(table, hand_area);
        // frame.render_widget(table, vertical_split[vertical_split.len() - 2]);

        // Input
        let input = Paragraph::new(self.input.value())
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Input"));
        // frame.render_widget(input, vertical_split[vertical_split.len() - 1]);
        frame.render_widget(input, input_area);

        // match color {LogColor::Red => Line::from(text.clone()).red(), LogColor::Blue => Line::from(text.clone()).blue(), LogColor::Green => Line::from(text.clone()).green()}

        // Log  
        //self.log.push(Line::from(">This is a very long log message that should wrap".to_string().green()));
        let lines: Vec<Line<'_>> = self.log.iter().map(|(text, color)| self.colorize_log(text,color)).collect();
        let log = Paragraph::new(lines)
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Log"))
            .scroll((self.log_scroll as u16, 0))
            .wrap(Wrap {trim: true});
        
        frame.render_widget(log, log_area);

        // Scrollbar Log
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(Some("↑"))
            .end_symbol(Some("↓"));
        let mut scrollbar_state = ScrollbarState::new(self.log.len()).position(self.log_scroll);
        frame.render_stateful_widget(scrollbar, log_area.inner(Margin {vertical: 1, horizontal: 0,}), &mut scrollbar_state);

    }

    fn colorize_log(&self, log: &str, color: &LogColor) -> Line<'static> {
        match color {
            LogColor::Red => Line::from(log.to_owned().clone()).red(),
            LogColor::Blue => Line::from(log.to_owned().clone()).blue(),
            LogColor::Green => Line::from(log.to_owned().clone()).green(),
        }
    }

    fn render_player(&self, frame: &mut Frame, box_to_render: Rect, player: &String, hand_size: usize, is_current: bool) {
        let mut outer_block = Block::bordered().title(format!("Player {}", player));
        if is_current {
            outer_block = outer_block.style(Style::default().fg(Color::Green));
        }
        frame.render_widget(&outer_block, box_to_render);
        let inner_block = Block::default().title(format!("Handsize: {}", hand_size));
        let inner_area = outer_block.inner(box_to_render);
        frame.render_widget(inner_block, inner_area);
    }

    fn render_card_pile(&self, frame: &mut Frame, box_to_render: Rect, card_pile: &Vec<Card>) {
        use Constraint::{Fill};

        let mut cards: Vec<Card> = vec![];
        let opt_rank = card_pile.last();
        if let Some(rank) = opt_rank {
            for card in card_pile.iter().rev() {
                if card.rank() == rank.rank() {
                    cards.push(card.clone());
                } else {
                    break;
                }
            }
        }
        let outer_block = Block::bordered().title("Cardpile");
        frame.render_widget(&outer_block, box_to_render);
        // let inner_block = Block::default().title("");

        let inner_area = outer_block.inner(box_to_render);
        let vert = Layout::vertical([Fill(1), Fill(1)]);
        let [top, bottom] = vert.areas(inner_area);
        let top_hori = Layout::horizontal([Fill(1), Fill(1)]);
        let bottom_hori = Layout::horizontal([Fill(1), Fill(1)]);
        let mut top_boxes: Vec<Rect> = top_hori.areas::<2>(top).iter().map(|f| *f).collect();
        let bottom_boxes: Vec<Rect> = bottom_hori.areas::<2>(bottom).iter().map(|f| *f).collect();
        top_boxes.extend(&bottom_boxes);
        for (c,cur_box) in cards.iter().zip(top_boxes.iter()) {
            let card_text = Paragraph::new(c.to_string())
                .style(Style::default().fg(Color::Yellow));
            frame.render_widget(card_text, *cur_box);
        }

        

        // let table = self.create_table(&cards);
        // let text = Paragraph::new(table)
        //     .style(Style::default().fg(Color::Yellow));
            // .block(Block::default().borders(Borders::ALL).title("Input"));
        
        // frame.render_widget(table, inner_area);
    }
}
