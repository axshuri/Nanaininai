//! Consistent visual theme for the Nanaininai terminal UI.

use nanaininai_core::models::DiagnosticStatus;
use ratatui::style::{Color, Modifier, Style};

pub const ACCENT: Color = Color::Cyan;

pub fn base() -> Style {
    Style::default().fg(Color::Gray)
}

pub fn pass() -> Style {
    Style::default()
        .fg(Color::Green)
        .add_modifier(Modifier::BOLD)
}

pub fn warn() -> Style {
    Style::default()
        .fg(Color::Yellow)
        .add_modifier(Modifier::BOLD)
}

pub fn fail() -> Style {
    Style::default().fg(Color::Red).add_modifier(Modifier::BOLD)
}

pub fn running() -> Style {
    Style::default()
        .fg(Color::Cyan)
        .add_modifier(Modifier::BOLD)
}

pub fn skipped() -> Style {
    Style::default().fg(Color::DarkGray)
}

pub fn info() -> Style {
    Style::default().fg(Color::LightBlue)
}

pub fn status_style(status: DiagnosticStatus) -> Style {
    match status {
        DiagnosticStatus::Pass => pass(),
        DiagnosticStatus::Warn => warn(),
        DiagnosticStatus::Fail => fail(),
        DiagnosticStatus::Skipped => skipped(),
        DiagnosticStatus::Info => info(),
    }
}

pub fn title() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

pub fn selected() -> Style {
    Style::default()
        .bg(Color::DarkGray)
        .fg(Color::White)
        .add_modifier(Modifier::BOLD)
}

pub fn dim() -> Style {
    Style::default().fg(Color::DarkGray)
}

pub fn border(focused: bool) -> Style {
    if focused {
        Style::default().fg(ACCENT)
    } else {
        Style::default().fg(Color::DarkGray)
    }
}

pub fn health_style(score: i32) -> Style {
    if score >= 90 {
        pass()
    } else if score >= 70 {
        warn()
    } else {
        fail()
    }
}

pub fn admin_badge(elevated: bool) -> Style {
    if elevated {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Green)
            .add_modifier(Modifier::BOLD)
    } else {
        Style::default()
            .fg(Color::Black)
            .bg(Color::Yellow)
            .add_modifier(Modifier::BOLD)
    }
}
