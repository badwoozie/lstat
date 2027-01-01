use anyhow::Result;
use clap::Parser;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend, Terminal};
use std::{
    io,
    time::{Duration, Instant},
};

mod app;
mod platform;
mod types;
mod ui;

use app::{App, InputMode};
use types::Tab;

#[derive(Parser, Debug)]
#[command(name = "lstat", version, about = "Cross-platform terminal system monitor")]
struct Args {
    /// Refresh interval in milliseconds
    #[arg(short, long, default_value_t = 1000, value_name = "MS")]
    interval: u64,
    /// Start on tab (1-5 or name: processes|performance|disks|network|system)
    #[arg(short, long, value_name = "1-5")]
    tab: Option<String>,
}

fn parse_tab(s: &str) -> Option<Tab> {
    let t = s.trim().to_lowercase();
    match t.as_str() {
        "1" | "proc" | "procs" | "process" | "processes" => Some(Tab::Processes),
        "2" | "perf" | "performance" => Some(Tab::Performance),
        "3" | "disk" | "disks" => Some(Tab::Disks),
        "4" | "net" | "network" => Some(Tab::Network),
        "5" | "sys" | "system" => Some(Tab::System),
        _ => None,
    }
}

fn main() -> Result<()> {
    let args = Args::parse();
    let interval_ms = args.interval.max(100);
    let start_tab = args.tab.as_deref().and_then(parse_tab).unwrap_or(Tab::Processes);

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen, DisableMouseCapture);
        default_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, interval_ms, start_tab);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        eprintln!("lstat error: {err:?}");
        std::process::exit(1);
    }
    Ok(())
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, interval_ms: u64, start_tab: Tab) -> Result<()> {
    let mut app = App::new(start_tab);
    let tick_rate = Duration::from_millis(interval_ms);
    let mut last_tick = Instant::now();

    loop {
        terminal.draw(|f| ui::draw(f, &mut app))?;

        let timeout = tick_rate
            .checked_sub(last_tick.elapsed())
            .unwrap_or_else(|| Duration::from_secs(0));

        if event::poll(timeout)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => {
                    match app.input_mode {
                        InputMode::Normal => match key.code {
                            KeyCode::Char('q') | KeyCode::Esc => { app.should_quit = true; }
                            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => { app.should_quit = true; }
                            KeyCode::Char('1') => app.set_tab(0),
                            KeyCode::Char('2') => app.set_tab(1),
                            KeyCode::Char('3') => app.set_tab(2),
                            KeyCode::Char('4') => app.set_tab(3),
                            KeyCode::Char('5') => app.set_tab(4),
                            KeyCode::Tab => app.next_tab(),
                            KeyCode::BackTab => app.prev_tab(),
                            KeyCode::Down | KeyCode::Char('j') => app.next_item(),
                            KeyCode::Up | KeyCode::Char('k') => app.prev_item(),
                            KeyCode::Left | KeyCode::Char('h') => app.left(),
                            KeyCode::Right | KeyCode::Char('l') => app.right(),
                            KeyCode::PageDown => app.page_down(),
                            KeyCode::PageUp => app.page_up(),
                            KeyCode::Home => app.home(),
                            KeyCode::End => app.end(),
                            KeyCode::F(5) => app.refresh_now(),
                            KeyCode::Char('s') => app.toggle_sort_dir(),
                            KeyCode::Char('/') => app.start_filter(),
                            KeyCode::Char('x') | KeyCode::F(9) => app.ask_kill(),
                            KeyCode::Char('?') | KeyCode::F(1) => app.toggle_help(),
                            KeyCode::Char('K') => app.ask_kill_force(), // hidden power action (force)
                            _ => {}
                        },
                        InputMode::FilterEditing => match key.code {
                            KeyCode::Esc => app.cancel_filter(),
                            KeyCode::Enter => app.confirm_filter(),
                            KeyCode::Backspace => app.filter_backspace(),
                            KeyCode::Char(c) => {
                                if key.modifiers.contains(KeyModifiers::CONTROL) && c == 'c' { app.should_quit = true; }
                                else if !key.modifiers.contains(KeyModifiers::CONTROL) && !key.modifiers.contains(KeyModifiers::ALT) { app.filter_push(c); }
                            }
                            _ => {}
                        },
                        InputMode::ConfirmKill => match key.code {
                            KeyCode::Char('y') | KeyCode::Char('Y') => app.confirm_kill(),
                            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') => app.cancel_kill(),
                            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => { app.should_quit = true; }
                            _ => {}
                        },
                        InputMode::Help => match key.code {
                            KeyCode::Esc | KeyCode::Char('?') | KeyCode::F(1) | KeyCode::Enter => app.toggle_help(),
                            KeyCode::Char('q') => { app.should_quit = true; }
                            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => { app.should_quit = true; }
                            _ => {}
                        },
                    }
                }
                Event::Resize(_, _) => {}
                _ => {}
            }
        }

        if last_tick.elapsed() >= tick_rate {
            app.tick();
            last_tick = Instant::now();
        }

        if app.should_quit {
            return Ok(());
        }
    }
}
