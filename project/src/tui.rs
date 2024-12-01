use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode, KeyModifiers, MouseEvent, MouseEventKind};
use futures::{FutureExt, StreamExt};
use opentelemetry::Key;
use rand::seq::SliceRandom;
use ratatui::{layout::{Constraint, Layout}, text::Text, widgets::Cell, DefaultTerminal, Frame};
use ratatui::widgets::{Block, Row, Table, Paragraph, Borders, Wrap, Scrollbar, ScrollbarOrientation, ScrollbarState};
use ratatui::prelude::*;
use strum::IntoEnumIterator;
use tui_input::{Input, InputRequest, StateChanged};
use color_eyre::{eyre::Result, owo_colors::style};
use rand::{thread_rng, Rng};
use core::panic;
use std::f64::*;
use std::sync::Arc;
use tokio::sync::{Mutex, MutexGuard};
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
struct LogState {
    pub log: Vec<(String,LogColor)>,
    pub log_scroll: usize,
    pub new_log: bool,
}

#[derive(Debug)]
pub struct App {
    // Current value of the input field
    pub game: Arc<Mutex<Game>>,
    input: Input,
    should_quit: bool,
    frame_counter: usize,
    log_state: Mutex<LogState>,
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

        let log_state = LogState {
            log: vec![],
            log_scroll: 0,
            new_log: false,
        };
        
        Self {
            game,
            input: "".into(),
            should_quit: false,
            frame_counter: 0,
            log_state: log_state.into(),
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

        let current_player_index = current_player_index_option.unwrap_or(0);
        
        (player_list, hand_sizes, current_player_index)
    } 

    /// Create a table with the given hand. Returns table along with minimum needed table height
    fn create_table(&self, hand: &[Card]) -> Table {
        use Constraint::{Length, Fill};

        let mut row_vecs: Vec<Vec<Cell>> = vec![vec![]; 13];

        for (ri, rank) in Rank::iter().enumerate() {
           for suit in Suit::iter() {
               let c = Card::Card(suit.clone(), rank.clone());
               let cell = if hand.contains(&c) {
                     let cell_txt = format!("{: >2}) {}", c.to_number(), c);
                     let color = match suit {
                         Suit::Spades | Suit::Clubs => Color::White,
                         Suit::Hearts | Suit::Diamonds => Color::Red,
                     };
                     Cell::from(cell_txt).style(Style::default().fg(color))
                } else {
                    Cell::from("".to_string())
                };

                row_vecs[ri].push(cell);
           }
        }

        let jokers: Vec<&Card> = hand.iter().filter(|c| matches!(c, Card::Joker(_))).collect();
        for (i, j) in jokers.iter().enumerate() {
            let line = format!("{}) {}", j.to_number(), j);
            let cell = Cell::from(line).style(Style::default().fg(Color::Red));
            row_vecs[i].push(cell);
        }
        
        let widths: Vec<Constraint> = vec![Fill(1); 5];
        let rows = row_vecs.into_iter().map(Row::new).collect::<Vec<Row>>();
        let table = Table::new(rows, widths);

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
                let mut lsl = self.log_state.lock().await;
                if lsl.log_scroll < lsl.log.len() {
                    lsl.log_scroll += 1;
                }
            },
            KeyCode::Up => {
                let mut lsl = self.log_state.lock().await;
                lsl.log_scroll = lsl.log_scroll.saturating_sub(1);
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

            let game_lock = self.game.lock().await;
            let mut log_state = self.log_state.lock().await;
            terminal.draw(|frame| {
                self.draw(frame, &game_lock, &mut log_state)
            })?;

            drop(game_lock);
            drop(log_state);

            let ev = tokio::select! {
                maybe_event = reader.next().fuse() => {
                    if let Some(Ok(ev)) = maybe_event {
                        Some(ev)
                    } else {
                        println!("Event stream ended");
                        None
                    }
                },
                log = self.log_rx.recv().fuse() => {
                    if let Some(l) = log {
                        let mut lsl = self.log_state.lock().await;
                        lsl.log.push(l);
                        lsl.new_log = true;
                    }
                    None
                }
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

    fn draw(&self, frame: &mut Frame<'_>, game_lock: &MutexGuard<'_, Game>, log_state: &mut MutexGuard<'_, LogState>) {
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
        top_vert_layout.push(Length(18));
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
        let horizontal_input = Layout::horizontal([Fill(2), Fill(1)]);
        let [inp_hand_area, log_area] = horizontal_input.areas(vertical_split[vertical_split.len() - 1]);
        let vertical_input = Layout::vertical([Fill(1), Length(3)]);
        let [hand_area, input_area] = vertical_input.areas(inp_hand_area);

        // Hand
        if player_index == current_player {
            table = table.style(Style::default().fg(Color::Green));
        }
        table = table.block(Block::bordered().title(format!("{} - Your hand", game_lock.id)));
        frame.render_widget(table, hand_area);
        // frame.render_widget(table, vertical_split[vertical_split.len() - 2]);

        // Input
        let input = Paragraph::new(self.input.value())
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Input"));
        // frame.render_widget(input, vertical_split[vertical_split.len() - 1]);
        frame.render_widget(input, input_area);

        // Log  
        let wrapped_text = log_state.log.iter()
            .flat_map(|(text, color)| {
                let txt = format!("> {}", text);
                let wrapped = textwrap::wrap(&txt, log_area.width as usize - 4);
                wrapped.iter().map(|line| (line.to_string(), color.clone())).collect::<Vec<(String,LogColor)>>()
            })
            .map(|(text, color)| self.colorize_log(&text,&color)).collect();
        let lines: Vec<Line<'_>> = wrapped_text;
        let num_lines = lines.len();

        if log_state.new_log {
            log_state.new_log = false;
            log_state.log_scroll = max(num_lines.saturating_sub((log_area.height - 2).into()), 0);
        }

        let log = Paragraph::new(lines)
            .style(Style::default().fg(Color::Yellow))
            .block(Block::default().borders(Borders::ALL).title("Log"))
            // .wrap(Wrap {trim: true})
            .scroll((log_state.log_scroll as u16, 0));
        
        // Scrollbar Log
        let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(Some("↑"))
            .end_symbol(Some("↓"));
        let mut scrollbar_state = ScrollbarState::new(num_lines).position(log_state.log_scroll);
            
        frame.render_widget(log, log_area);

        frame.render_stateful_widget(scrollbar, log_area.inner(Margin {vertical: 1, horizontal: 0,}), &mut scrollbar_state);
    }

    fn colorize_log(&self, log: &str, color: &LogColor) -> Line<'static> {
        match color {
            LogColor::Red => Line::from(log.to_owned().clone()).red(),
            LogColor::Blue => Line::from(log.to_owned().clone()).blue(),
            LogColor::Green => Line::from(log.to_owned()).green(),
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

    fn render_card_pile(&self, frame: &mut Frame, box_to_render: Rect, card_pile: &[Card]) {
        use Constraint::Fill;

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
        let mut top_boxes: Vec<Rect> = top_hori.areas::<2>(top).to_vec();
        let bottom_boxes: Vec<Rect> = bottom_hori.areas::<2>(bottom).to_vec();
        top_boxes.extend(&bottom_boxes);
        for (c,cur_box) in cards.iter().zip(top_boxes.iter()) {
            let color = match c.suit() {
                Some(Suit::Spades) | Some(Suit::Clubs) => Color::White,
                Some(Suit::Hearts) | Some(Suit::Diamonds) => Color::Red,
                None => Color::Yellow,
            };
            let card_text = Paragraph::new(c.to_string())
                .style(Style::default().fg(color));
            frame.render_widget(card_text, *cur_box);
        }
    }
}
