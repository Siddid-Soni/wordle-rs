use std::io::{self, Write};
use std::time::Duration;

use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use rand::seq::SliceRandom;
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Gauge, Paragraph},
    Frame, Terminal,
};

use wordle::algorithms::{Greedy, Scored};
use wordle::{is_valid_guess, Correctness, Guess, Word};

const ANSWERS: &str = include_str!("../../answers.txt");
const MAX_GUESSES: usize = 6;
const TOP_N: usize = 10;

fn pick_random_answer() -> &'static Word {
    let words: Vec<&'static Word> = ANSWERS
        .split_whitespace()
        .map(|w| w.as_bytes().try_into().expect("answer not 5 bytes"))
        .collect();
    let mut rng = rand::thread_rng();
    words.choose(&mut rng).copied().expect("no answers")
}

struct App {
    answer: &'static Word,
    guesser: Greedy,
    history: Vec<Guess<'static>>,
    guesses: Vec<(Word, [Correctness; 5])>,
    input: String,
    message: Option<String>,
    finished: bool,
    won: bool,
    top: Vec<Scored>,
    initial_uncertainty: f64,
    uncertainty: f64,
    remaining: usize,
    show_answer: bool,
    should_quit: bool,
}

impl App {
    fn new() -> Self {
        let mut guesser = Greedy::new();
        let top = guesser.top_candidates(&[], TOP_N);
        let uncertainty = guesser.current_uncertainty();
        let remaining = guesser.remaining_len();
        Self {
            answer: pick_random_answer(),
            guesser,
            history: Vec::new(),
            guesses: Vec::new(),
            input: String::new(),
            message: None,
            finished: false,
            won: false,
            top,
            initial_uncertainty: uncertainty,
            uncertainty,
            remaining,
            show_answer: false,
            should_quit: false,
        }
    }

    fn reset(&mut self) {
        let mut guesser = Greedy::new();
        let top = guesser.top_candidates(&[], TOP_N);
        let uncertainty = guesser.current_uncertainty();
        let remaining = guesser.remaining_len();
        self.answer = pick_random_answer();
        self.guesser = guesser;
        self.history.clear();
        self.guesses.clear();
        self.input.clear();
        self.message = None;
        self.finished = false;
        self.won = false;
        self.top = top;
        self.uncertainty = uncertainty;
        self.remaining = remaining;
        self.show_answer = false;
    }

    fn submit(&mut self) {
        if self.finished {
            return;
        }
        if self.input.len() != 5 {
            self.message = Some("Need 5 letters".into());
            return;
        }
        let guess_bytes: Word = self
            .input
            .as_bytes()
            .try_into()
            .expect("input length checked");
        if !is_valid_guess(&guess_bytes) {
            self.message = Some(format!(
                "'{}' is not in the word list",
                self.input.to_uppercase()
            ));
            self.input.clear();
            return;
        }

        let mask = Correctness::compute(self.answer, &guess_bytes);
        self.guesses.push((guess_bytes, mask));
        self.history.push(Guess {
            word: std::borrow::Cow::Owned(guess_bytes),
            mask,
        });
        self.input.clear();
        self.message = None;

        if mask.iter().all(|c| matches!(c, Correctness::Correct)) {
            self.finished = true;
            self.won = true;
            self.top.clear();
            self.uncertainty = 0.0;
            self.remaining = 1;
            return;
        }
        if self.guesses.len() >= MAX_GUESSES {
            self.finished = true;
        }

        // Refine solver and recompute panels.
        self.top = self.guesser.top_candidates(&self.history, TOP_N);
        self.uncertainty = self.guesser.current_uncertainty();
        self.remaining = self.guesser.remaining_len();
    }
}

fn main() -> io::Result<()> {
    // Initial entropy computation is slow (~seconds); do it before raw mode
    // so the user sees feedback rather than a frozen blank screen.
    eprint!("Computing initial entropies... ");
    io::stderr().flush().ok();
    let app = App::new();
    eprintln!("done.");

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    res
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, mut app: App) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, &app))?;

        if !event::poll(Duration::from_millis(200))? {
            continue;
        }
        let Event::Key(key) = event::read()? else {
            continue;
        };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        handle_key(&mut app, key.code);
        if app.should_quit {
            return Ok(());
        }
    }
}

fn handle_key(app: &mut App, code: KeyCode) {
    match code {
        KeyCode::Esc => app.should_quit = true,
        KeyCode::Char('q') if app.finished => app.should_quit = true,
        KeyCode::Tab => app.show_answer = !app.show_answer,
        KeyCode::Char('r') if app.finished => app.reset(),
        KeyCode::Backspace => {
            if !app.finished {
                app.input.pop();
                app.message = None;
            }
        }
        KeyCode::Enter => app.submit(),
        KeyCode::Char(c) if c.is_ascii_alphabetic() && !app.finished => {
            if app.input.len() < 5 {
                app.input.push(c.to_ascii_lowercase());
                app.message = None;
            }
        }
        _ => {}
    }
}

fn ui(f: &mut Frame, app: &App) {
    let area = f.area();
    let title = if app.show_answer {
        format!(
            " Wordle — answer: {} (Tab to hide) ",
            std::str::from_utf8(app.answer).unwrap_or("?????")
        )
    } else {
        " Wordle — Tab to peek answer ".to_string()
    };
    let outer = Block::default().borders(Borders::ALL).title(title);
    let inner = outer.inner(area);
    f.render_widget(outer, area);

    let main_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(1)])
        .split(inner);

    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Length(28),
            Constraint::Min(24),
            Constraint::Length(34),
        ])
        .split(main_chunks[0]);

    draw_uncertainty(f, cols[0], app);
    draw_center(f, cols[1], app);
    draw_top_picks(f, cols[2], app);

    let footer = Line::from(Span::styled(
        "type letters · Enter submit · Backspace delete · Tab peek · r reset · Esc quit",
        Style::default().fg(Color::DarkGray),
    ));
    f.render_widget(
        Paragraph::new(footer).alignment(Alignment::Center),
        main_chunks[1],
    );
}

fn draw_uncertainty(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default().borders(Borders::ALL).title(" Uncertainty ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(2),
            Constraint::Length(3),
            Constraint::Length(2),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .split(inner);

    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                format!("H = {:.2} bits", app.uncertainty),
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("(from {:.2} bits)", app.initial_uncertainty),
                Style::default().fg(Color::DarkGray),
            )),
        ]),
        rows[0],
    );

    let ratio = if app.initial_uncertainty > 0.0 {
        (app.uncertainty / app.initial_uncertainty).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::TOP).title(" remaining "))
        .gauge_style(Style::default().fg(Color::Cyan).bg(Color::Black))
        .ratio(ratio)
        .label(format!("{:.0}%", ratio * 100.0));
    f.render_widget(gauge, rows[1]);

    f.render_widget(
        Paragraph::new(vec![Line::from(Span::styled(
            format!("Candidates: {}", app.remaining),
            Style::default().fg(Color::White),
        ))]),
        rows[2],
    );

    let bits_gained = (app.initial_uncertainty - app.uncertainty).max(0.0);
    f.render_widget(
        Paragraph::new(vec![Line::from(Span::styled(
            format!("Info gained: {:.2} bits", bits_gained),
            Style::default().fg(Color::Green),
        ))]),
        rows[3],
    );

    let guess_num = app.guesses.len().min(MAX_GUESSES);
    f.render_widget(
        Paragraph::new(vec![
            Line::from(Span::styled(
                format!("Guess {}/{}", guess_num, MAX_GUESSES),
                Style::default().fg(Color::White),
            )),
        ]),
        rows[4],
    );
}

fn draw_center(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default().borders(Borders::ALL).title(" Board ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length((MAX_GUESSES as u16) * 2 + 1),
            Constraint::Length(2),
            Constraint::Min(1),
        ])
        .split(inner);

    draw_board(
        f,
        rows[0],
        &app.guesses,
        Some(app.input.as_str()),
        app.finished,
    );

    let status_lines: Vec<Line> = if app.finished {
        if app.won {
            vec![Line::from(Span::styled(
                format!("✓ Solved in {}!  r=new  q=quit", app.guesses.len()),
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD),
            ))]
        } else {
            vec![Line::from(Span::styled(
                format!(
                    "✗ Out of guesses. Answer: {}.  r=new  q=quit",
                    std::str::from_utf8(app.answer).unwrap_or("?????")
                ),
                Style::default()
                    .fg(Color::Red)
                    .add_modifier(Modifier::BOLD),
            ))]
        }
    } else if let Some(msg) = &app.message {
        vec![Line::from(Span::styled(
            msg.clone(),
            Style::default().fg(Color::Yellow),
        ))]
    } else {
        vec![Line::from(Span::styled(
            "Your turn — type 5 letters.",
            Style::default().fg(Color::DarkGray),
        ))]
    };
    f.render_widget(
        Paragraph::new(status_lines).alignment(Alignment::Center),
        rows[1],
    );
}

fn draw_top_picks(f: &mut Frame, area: Rect, app: &App) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Top picks (E[info]) ");
    let inner = block.inner(area);
    f.render_widget(block, area);

    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(vec![
        Span::styled(
            " word  ",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            " E[bits]",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            "   p(ans)",
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
    ]));
    lines.push(Line::from(Span::styled(
        "─".repeat(30),
        Style::default().fg(Color::DarkGray),
    )));

    if app.top.is_empty() {
        lines.push(Line::from(Span::styled(
            " (no candidates)",
            Style::default().fg(Color::DarkGray),
        )));
    } else {
        for (i, c) in app.top.iter().enumerate() {
            let word = std::str::from_utf8(c.word).unwrap_or("?????").to_uppercase();
            let style = if i == 0 {
                Style::default()
                    .fg(Color::Green)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::White)
            };
            let marker = if i == 0 { "▶ " } else { "  " };
            lines.push(Line::from(Span::styled(
                format!(
                    "{}{:<5}  {:>5.2}    {:>5.1}%",
                    marker,
                    word,
                    c.entropy,
                    c.p_word * 100.0
                ),
                style,
            )));
        }
    }

    f.render_widget(Paragraph::new(lines), inner);
}

fn draw_board(
    f: &mut Frame,
    area: Rect,
    guesses: &[(Word, [Correctness; 5])],
    current_input: Option<&str>,
    finished: bool,
) {
    let mut lines: Vec<Line> = Vec::new();
    for row in 0..MAX_GUESSES {
        if let Some((word, mask)) = guesses.get(row) {
            lines.push(render_row(word, Some(mask)));
        } else if !finished && row == guesses.len() && current_input.is_some() {
            let input = current_input.unwrap();
            let mut padded = [b'_'; 5];
            for (i, c) in input.as_bytes().iter().take(5).enumerate() {
                padded[i] = *c;
            }
            lines.push(render_row(&padded, None));
        } else {
            lines.push(render_row(&[b'_'; 5], None));
        }
        lines.push(Line::from(""));
    }
    f.render_widget(Paragraph::new(lines).alignment(Alignment::Center), area);
}

fn render_row(word: &Word, mask: Option<&[Correctness; 5]>) -> Line<'static> {
    let mut spans: Vec<Span<'static>> = Vec::with_capacity(9);
    for i in 0..5 {
        let ch = word[i];
        let display = if ch == b'_' {
            ' '
        } else {
            (ch as char).to_ascii_uppercase()
        };
        let style = match mask.map(|m| m[i]) {
            Some(Correctness::Correct) => Style::default()
                .fg(Color::Black)
                .bg(Color::Green)
                .add_modifier(Modifier::BOLD),
            Some(Correctness::Misplaced) => Style::default()
                .fg(Color::Black)
                .bg(Color::Yellow)
                .add_modifier(Modifier::BOLD),
            Some(Correctness::Wrong) => Style::default()
                .fg(Color::White)
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
            None => Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        };
        spans.push(Span::styled(format!(" {} ", display), style));
        if i < 4 {
            spans.push(Span::raw(" "));
        }
    }
    Line::from(spans)
}
