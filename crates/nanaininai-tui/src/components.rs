//! Reusable TUI helpers: text input fields, layout helpers, status spans.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use crate::theme;

/// A single-line editable text field with a character cursor.
#[derive(Debug, Clone, Default)]
pub struct TextField {
    pub value: String,
    pub cursor: usize,
}

impl TextField {
    pub fn new(value: impl Into<String>) -> Self {
        let value = value.into();
        let cursor = value.chars().count();
        Self { value, cursor }
    }

    pub fn set(&mut self, value: impl Into<String>) {
        self.value = value.into();
        self.cursor = self.value.chars().count();
    }

    fn chars(&self) -> Vec<char> {
        self.value.chars().collect()
    }

    fn set_chars(&mut self, chars: &[char]) {
        self.value = chars.iter().collect();
        self.cursor = self.cursor.min(chars.len());
    }

    /// Applies an editing key. Returns true when the key was consumed.
    pub fn handle_key(&mut self, key: KeyEvent) -> bool {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        match key.code {
            KeyCode::Char(c) if !ctrl && !alt => {
                let mut chars = self.chars();
                let at = self.cursor.min(chars.len());
                chars.insert(at, c);
                self.cursor = at + 1;
                self.set_chars(&chars);
                true
            }
            KeyCode::Backspace => {
                if self.cursor > 0 {
                    let mut chars = self.chars();
                    let at = (self.cursor - 1).min(chars.len());
                    if at < chars.len() {
                        chars.remove(at);
                    }
                    self.cursor = at;
                    self.set_chars(&chars);
                }
                true
            }
            KeyCode::Delete => {
                let mut chars = self.chars();
                if self.cursor < chars.len() {
                    chars.remove(self.cursor);
                    self.set_chars(&chars);
                }
                true
            }
            KeyCode::Left => {
                self.cursor = self.cursor.saturating_sub(1);
                true
            }
            KeyCode::Right => {
                let len = self.value.chars().count();
                self.cursor = (self.cursor + 1).min(len);
                true
            }
            KeyCode::Home => {
                self.cursor = 0;
                true
            }
            KeyCode::End => {
                self.cursor = self.value.chars().count();
                true
            }
            _ => false,
        }
    }
}

/// Renders the value of a field with a visible cursor when focused.
pub fn field_spans(field: &TextField, focused: bool) -> Vec<Span<'static>> {
    if field.value.is_empty() {
        if focused {
            return vec![Span::styled(
                " ",
                Style::default()
                    .bg(theme::ACCENT)
                    .fg(ratatui::style::Color::Black),
            )];
        }
        return vec![Span::styled("<empty>", theme::dim())];
    }
    let chars: Vec<char> = field.value.chars().collect();
    let cursor = field.cursor.min(chars.len());
    let mut spans = Vec::new();
    if focused {
        let before: String = chars[..cursor].iter().collect();
        if !before.is_empty() {
            spans.push(Span::raw(before));
        }
        if cursor < chars.len() {
            spans.push(Span::styled(
                chars[cursor].to_string(),
                Style::default()
                    .bg(theme::ACCENT)
                    .fg(ratatui::style::Color::Black)
                    .add_modifier(Modifier::BOLD),
            ));
            let after: String = chars[cursor + 1..].iter().collect();
            if !after.is_empty() {
                spans.push(Span::raw(after));
            }
        } else {
            spans.push(Span::styled(
                " ",
                Style::default()
                    .bg(theme::ACCENT)
                    .fg(ratatui::style::Color::Black),
            ));
        }
    } else {
        spans.push(Span::raw(field.value.clone()));
    }
    spans
}

/// One labelled form row: `Label : value`.
pub fn field_line(label: &str, field: &TextField, focused: bool, enabled: bool) -> Line<'static> {
    let label_style = if !enabled {
        theme::dim()
    } else if focused {
        theme::title()
    } else {
        theme::base()
    };
    let mut spans = vec![Span::styled(format!("{label:<16}: "), label_style)];
    if enabled {
        spans.extend(field_spans(field, focused));
    } else {
        spans.push(Span::styled("(not used in DHCP mode)", theme::dim()));
    }
    Line::from(spans)
}

/// A small centred rectangle for modal dialogs.
pub fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let w = area
        .width
        .saturating_mul(percent_x)
        .saturating_div(100)
        .max(40)
        .min(area.width);
    let h = area
        .height
        .saturating_mul(percent_y)
        .saturating_div(100)
        .max(8)
        .min(area.height);
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y + (area.height.saturating_sub(h)) / 2,
        w,
        h,
    )
}

/// A fixed-size rectangle centred in `area`.
pub fn centered_fixed(width: u16, height: u16, area: Rect) -> Rect {
    let w = width.min(area.width);
    let h = height.min(area.height);
    Rect::new(
        area.x + (area.width.saturating_sub(w)) / 2,
        area.y + (area.height.saturating_sub(h)) / 2,
        w,
        h,
    )
}

/// "ONLINE" / "OFFLINE" / "TCP only" badge for a LAN device.
pub fn device_status_span(online: bool, tcp_only: bool) -> Span<'static> {
    if online && tcp_only {
        Span::styled("TCP-ONLY", theme::warn())
    } else if online {
        Span::styled("ONLINE", theme::pass())
    } else {
        Span::styled("OFFLINE", theme::fail())
    }
}

/// Formats a boolean as an ENABLED/DISABLED span.
pub fn on_off_span(enabled: bool) -> Span<'static> {
    if enabled {
        Span::styled("ENABLED", theme::pass())
    } else {
        Span::styled("DISABLED", theme::fail())
    }
}
