use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode, KeyModifiers};
use futures::{FutureExt, StreamExt};
use rand::Fill;
use ratatui::{text::Text, Frame, layout::{Constraint, Layout}, DefaultTerminal};
use ratatui::widgets::{Block, Row, Table, Paragraph, Borders};
use ratatui::prelude::*;
use strum::IntoEnumIterator;
use tui_input::{Input, InputRequest, StateChanged};
use color_eyre::eyre::Result;
use rand::{thread_rng, Rng};
use core::panic;
use std::f64::*;

use crate::messages::*;
use crate::game_elements::*;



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

pub struct App {
    // Current value of the input field
    input: Input,
    players: Vec<PeerID>,
    hand_sizes: Vec<usize>,
    id: PeerID,
    frame_counter: usize
}

impl App {
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let players = vec!["Alice".into(), "Bob".into(), "Charlie".into(), "David".into(), "Eve".into(), "Frank".into(), "Grace".into()];
        let hand_sizes: Vec<usize> = (0..players.len()).map(|_| rng.gen_range(10..20)).collect();
        Self {
            input: "".into(),
            players: players.clone(),
            hand_sizes,
            id: players[4].clone(),
            frame_counter: 0
        }
    }

    fn create_player_list(&self) -> (Vec<String>,Vec<usize>) {
        let my_index = self.players.iter().position(|p| p == &self.id).unwrap() + 1;

        let top_players: usize = if self.players.len() == 1 {
            0
        } else if matches!(self.players.len(), 2..=4) {
            1
        } else if self.players.len() == 5 {
            2
        } else {
            3
        };
        let left_players: usize = if self.players.len() == 1 {
            0
        } else if matches!(self.players.len(), 2..=5) {
            1
        } else {
            f64::ceil((self.players.len() - 4) as f64 / 2_f64) as usize
        };
        let right_players: usize = if self.players.len() == 1 {
            0
        } else if matches!(self.players.len(), 3..=5) {
            1
        } else {
            f64::floor((self.players.len() - 4) as f64 / 2_f64) as usize
        };
        let mut j = right_players;
        let mut player_list: Vec<String> = self.players.iter().cycle().skip(my_index + left_players).take(top_players).map(|p| p.to_string()).collect();
        let mut hand_sizes: Vec<usize> = self.hand_sizes.iter().cycle().skip(my_index + left_players).take(top_players).copied().collect();
        for i in (1..left_players+1).rev() {
            player_list.extend(self.players.iter().cycle().skip(my_index + i - 1).take(1).map(|p| p.to_string()));
            hand_sizes.extend(self.hand_sizes.iter().cycle().skip(my_index + i - 1).take(1).copied());
            if j > 0 {

                player_list.extend(self.players.iter().cycle().skip(my_index + left_players + top_players + right_players - j).take(1).map(|p| p.to_string()));
                hand_sizes.extend(self.hand_sizes.iter().cycle().skip(my_index + left_players + top_players + right_players - j).take(1).copied());
                j -= 1;
            }
        }
    
        (player_list, hand_sizes)
    } 

    pub async fn run(&mut self, mut terminal: DefaultTerminal) -> Result<()> {
        let mut reader = event::EventStream::new();
        let mut ticker = tokio::time::interval(tokio::time::Duration::from_millis(100));

        loop {
            terminal.draw(|frame| self.draw(frame))?;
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

            if let Some(Event::Key(key)) = ev {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Esc => {
                            let req = InputRequest::DeleteLine;
                            let _resp = self.input.handle(req);
                        },
                        KeyCode::Char('q') => {
                            return Ok(())
                        },
                        KeyCode::Char(' ') => {
                            let req = InputRequest::InsertChar(' ');
                            let _resp = self.input.handle(req);
                        },
                        KeyCode::Char(to_insert) if to_insert.is_numeric() => {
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
                        KeyCode::Enter => {
                            let query = self.input.value().to_string();
                            let req = InputRequest::DeleteLine;
                            let _resp = self.input.handle(req);
                            let _play: Vec<Card> = query.split(' ').filter(|i| (i.to_string()).parse::<usize>().is_ok()).map(|i| card_from_number(i.parse().expect("Plays are not numbers"))).collect();
                            // todo!("Perform card play query");
                            continue
                        }
                        _ => continue
                    }
                }
            }
        }
    }

    fn draw(&self, frame: &mut Frame) {

        use Constraint::{Fill, Length, Min};

        let sub = self.players.len().saturating_sub(6);
        let extra_layers = sub/2 + (sub%2 != 0) as usize;

        let mut top_vert_layout = vec![Length(1), Fill(2), Fill(1), Fill(2), Fill(1)];
        for _ in 0..extra_layers {
            top_vert_layout.push(Fill(2));
            top_vert_layout.push(Fill(1));
        }
        top_vert_layout.push(Fill(2));
        top_vert_layout.push(Length(3));
        let vertical = Layout::vertical(top_vert_layout);
        let vertical_split = vertical.split(frame.area());
  
        
        //let vertical = Layout::vertical([Length(1), Fill(1), Min(2), Fill(1), Min(2), Fill(1), Length(3)]);
        //let [title_area, top_players, top_space, play_area, bottom_space, your_hand, input_area] = vertical.areas(frame.area());
        
        let mut top_layout = vec![Fill(1)];
        if self.players.len() == 1{
        }else if matches!(self.players.len(), 2..=4) {
            top_layout.push(Length(20));
            top_layout.push(Fill(1));
        } else if self.players.len() == 5 {
            top_layout.push(Length(20));
            top_layout.push(Fill(1));
            top_layout.push(Length(20));
            top_layout.push(Fill(1));
        } else {
            for _ in 0..3 {
                top_layout.push(Length(20));
                top_layout.push(Fill(1));
            }
        }
        let horizontal_top = Layout::horizontal(top_layout);
        
        let horizontal_mid = Layout::horizontal([Length(20), Fill(1), Length(40), Fill(1), Length(20)]);

        let n_rows = 5;
        let all_cards = all_cards(3);
        let n_cols = all_cards.len().div_ceil(n_rows);
        let mut rows = vec![];
        let mut max_len = 0;
        for i in 0..n_rows {
            let mut row = vec![];
            for j in 0..n_cols {
                let idx = i * n_cols + j;
                if let Some(c) = all_cards.get(idx) {
                    let s = c.to_string();
                    if s.len() > max_len {
                        max_len = s.len();
                    }
                    row.push(s);
                }
            }
            rows.push(Row::new(row));
        }
        let widths: Vec<Constraint> = rows.iter().map(|_r| Constraint::Length(max_len as u16)).collect();
        let table = Table::new(rows, widths)
            .block(Block::bordered().title("Your hand"));

        let input = Paragraph::new(self.input.value())
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Input"));



        // Title
        frame.render_widget(Block::bordered().title(format!("Røvhul, frame: {}", self.frame_counter)), vertical_split[0]);

        let (player_list, _hand_sizes) = self.create_player_list();
        let mut player_index = 0;

        // Top players
        let top_areas = horizontal_top.split(vertical_split[1]);
        frame.render_widget(Block::default().title(""), top_areas[0]);
        for i in (1..top_areas.len() - 1).step_by(2) {
            frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), top_areas[i]);
            frame.render_widget(Block::default().title(""), top_areas[i + 1]);
            player_index += 1;
        }

        // Spacing
        frame.render_widget(Block::default().title(""), vertical_split[2]);

        // First middle layer
        let [left_players, left_space, card_pile, right_space, right_players] = horizontal_mid.areas(vertical_split[3]);
        frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), left_players);
        player_index += 1;
        frame.render_widget(Block::default().title(""), left_space);
        frame.render_widget(Block::bordered().title("Cardpile"), card_pile);
        frame.render_widget(Block::default().title(""), right_space);
        frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), right_players);
        player_index += 1;

        // Spacing
        frame.render_widget(Block::default().title(""), vertical_split[4]);

        // Further middle layers
        for i in (0..(player_list.len().saturating_sub(6)+1)).step_by(2) {
            let horizontal_mid2 = Layout::horizontal([Length(20), Fill(1), Length(20)]);
            let [left_players2, space, right_players2] = horizontal_mid2.areas(vertical_split[5 + i]);
            frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), left_players2);
            player_index += 1;
            frame.render_widget(Block::default().title(""), space);
            if player_index < player_list.len() {
                frame.render_widget(Block::bordered().title(format!("Player {}", player_list[player_index])), right_players2);
                player_index += 1;
            } else {
                frame.render_widget(Block::default().title(""), right_players2);
            }
        }

        // Hand
        frame.render_widget(table, vertical_split[vertical_split.len() - 2]);

        // Input
        frame.render_widget(input, vertical_split[vertical_split.len() - 1]);
    }
}
