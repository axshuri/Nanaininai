//! Nanaininai terminal user interface.
//!
//! The TUI is a thin presentation layer: every action goes through the shared
//! `AgentContext` services, so CLI and TUI behave identically. Long-running
//! operations run on background threads and report back through an mpsc
//! channel, keeping the terminal responsive. The terminal is always restored
//! on exit, on error, and on panic.

pub mod app;
pub mod components;
pub mod dialogs;
pub mod screens;
pub mod theme;

use std::io::{self, Stdout};
use std::sync::Arc;
use std::time::Duration;

use crossterm::event::{self, Event, KeyEventKind};
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use crossterm::{cursor, execute};
use nanaininai_services::AgentContext;
use ratatui::backend::CrosstermBackend;
use ratatui::Terminal;

use crate::app::App;

fn restore_terminal() {
    let _ = disable_raw_mode();
    let mut out = io::stdout();
    let _ = execute!(out, LeaveAlternateScreen, cursor::Show);
}

/// Runs the interactive terminal UI until the user quits.
pub fn run(ctx: Arc<AgentContext>) -> io::Result<()> {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default_hook(info);
    }));

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    if let Err(e) = execute!(stdout, EnterAlternateScreen, cursor::Hide) {
        let _ = disable_raw_mode();
        return Err(e);
    }
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = match Terminal::new(backend) {
        Ok(t) => t,
        Err(e) => {
            restore_terminal();
            return Err(e);
        }
    };
    let _ = terminal.clear();
    let result = run_loop(&mut terminal, ctx);
    let _ = terminal.show_cursor();
    restore_terminal();
    result
}

fn run_loop(
    terminal: &mut Terminal<CrosstermBackend<Stdout>>,
    ctx: Arc<AgentContext>,
) -> io::Result<()> {
    let mut app = App::new(ctx);
    loop {
        app.poll_messages();
        terminal.draw(|frame| app.draw(frame))?;
        if app.should_quit {
            break;
        }
        if event::poll(Duration::from_millis(100))? {
            loop {
                match event::read()? {
                    Event::Key(key)
                        if matches!(key.kind, KeyEventKind::Press | KeyEventKind::Repeat) =>
                    {
                        app.handle_key(key);
                    }
                    Event::Resize(_, _) => {}
                    _ => {}
                }
                if !event::poll(Duration::from_millis(0))? {
                    break;
                }
            }
        } else {
            app.tick();
        }
    }
    Ok(())
}

/// Renders one frame into an arbitrary ratatui buffer-compatible terminal
/// (used by tests with `ratatui::backend::TestBackend`).
pub fn draw_app(app: &App, terminal: &mut Terminal<ratatui::backend::TestBackend>) {
    let _ = terminal.draw(|frame| app.draw(frame));
}
