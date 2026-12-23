//! Logs screen: structured JSONL entries with level filter and scrolling.

use nanaininai_core::models::{LogEntry, LogEventLevel};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

#[derive(Default)]
pub struct LogsState {
    pub entries: Vec<LogEntry>,
    pub scroll: usize,
}

fn level_style(level: LogEventLevel) -> ratatui::style::Style {
    match level {
        LogEventLevel::Info => theme::info(),
        LogEventLevel::Success => theme::pass(),
        LogEventLevel::Warn => theme::warn(),
        LogEventLevel::Error => theme::fail(),
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.logs;
    let filter = match app.settings.log_level {
        None => "All",
        Some(LogEventLevel::Info) => "Info+",
        Some(LogEventLevel::Success) => "Success+",
        Some(LogEventLevel::Warn) => "Warn+",
        Some(LogEventLevel::Error) => "Error",
    };
    let visible_rows = area.height.saturating_sub(2) as usize;
    let start = st
        .scroll
        .min(st.entries.len().saturating_sub(visible_rows.max(1)));
    let mut lines: Vec<Line> = Vec::new();
    if st.entries.is_empty() {
        lines.push(Line::from(Span::styled(
            " No log entries yet.",
            theme::dim(),
        )));
    }
    for e in st.entries.iter().skip(start).take(visible_rows.max(1)) {
        lines.push(Line::from(vec![
            Span::styled(format!(" {:<5} ", e.level.name()), level_style(e.level)),
            Span::raw(e.format()),
        ]));
    }
    let title = format!(
        " Log entries ({}/{}) - filter: {filter} - [l] level, [r] reload, Up/Down scroll ",
        st.entries
            .len()
            .saturating_sub(start)
            .min(visible_rows.max(1)),
        st.entries.len()
    );
    frame.render_widget(
        Paragraph::new(lines).block(Block::bordered().title(title)),
        area,
    );
}
