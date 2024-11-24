use crossterm::event::{self, Event, KeyEvent, KeyEventKind, KeyCode, KeyModifiers};
use ratatui::{text::Text, Frame, layout::{Constraint, Layout}, DefaultTerminal};
use ratatui::widgets::{Block, Row, Table, Paragraph, Borders};
use ratatui::prelude::*;
use strum::IntoEnumIterator;
use tui_input::{Input, InputRequest, StateChanged};
use color_eyre::eyre::Result;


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
}

impl App {
    pub fn new() -> Self {
        Self {
            input: "".into(),
        }
    }

    pub fn run(&mut self, mut terminal: DefaultTerminal) -> Result<()> {
        loop {
            terminal.draw(|frame| self.draw(frame))?;

            if let Event::Key(key) = event::read()? {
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
                            let play: Vec<Card> = query.split(' ').map(|i| card_from_number(i.parse().expect("Plays are not numbers"))).collect();
                            todo!("Perform card play query");
                            continue
                        }       
                        _ => continue
                    }
                }
            }
        }
    }

    fn draw(&self, frame: &mut Frame) {
        //let text = Text::raw("Hello World!");
        //frame.render_widget(text, frame.area());
    
        use Constraint::{Fill, Length, Min};
    
        let vertical = Layout::vertical([Length(1), Min(0), Length(10), Length(3)]);
        let [title_area, play_area, your_hand, input_area] = vertical.areas(frame.area());
        let horizontal = Layout::horizontal([Fill(1); 3]);
    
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
        
        

        
        
        
    

        //let scroll = app.input.visual_scroll(width as usize); // Scroll??
        let input = Paragraph::new(self.input.value())
            .style(Style::default().fg(Color::Yellow))
            //.scroll((0, scroll as u16)) // Scroll??
            .block(Block::default().borders(Borders::ALL).title("Input"));



            
        frame.render_widget(Block::bordered().title("Røvhul"), title_area);
        frame.render_widget(table, your_hand);
        frame.render_widget(input, input_area);

        //let [left_area, right_area] = horizontal.areas(play_area);
        //frame.render_widget(Block::bordered().title("Left"), left_area);
        //frame.render_widget(Block::bordered().title("Right"), right_area);
    }
}