//! Modal dialogs: confirmation, message/error, elevation, help and quit.

use ratatui::layout::Rect;
use ratatui::text::{Line, Text};
use ratatui::widgets::{Block, Clear, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::PendingAction;
use crate::components::centered_fixed;
use crate::theme;

#[derive(Debug, Clone)]
pub enum Modal {
    /// Explicit confirmation before applying a change.
    Confirm {
        title: String,
        body: String,
        action: PendingAction,
    },
    /// Information / error message with a single OK action.
    Message {
        title: String,
        body: String,
        error: bool,
    },
    /// Administrator privileges are required for configuration changes.
    Elevation { reason: Option<String> },
    /// Context-sensitive help for the active screen.
    Help { title: String, body: String },
    /// Quit confirmation.
    ConfirmQuit,
}

pub fn render_modal(frame: &mut Frame, area: Rect, modal: &Modal) {
    match modal {
        Modal::Confirm { title, body, .. } => {
            let lines = body.lines().count() as u16 + 6;
            let rect = centered_fixed(88, lines.max(10), area);
            frame.render_widget(Clear, rect);
            let block = Block::bordered()
                .title(Line::from(format!(" CONFIRM: {title} ")).style(theme::warn()))
                .border_style(theme::warn());
            let text = Text::from(vec![
                Line::from(""),
                Line::from(body.clone()),
                Line::from(""),
                Line::from(vec![
                    ratatui::text::Span::styled("[Y / Enter] Apply changes    ", theme::pass()),
                    ratatui::text::Span::styled("[N / Esc] Cancel", theme::fail()),
                ]),
            ]);
            let para = Paragraph::new(text).block(block).wrap(Wrap { trim: false });
            frame.render_widget(para, rect);
        }
        Modal::Message { title, body, error } => {
            let lines = body.lines().count() as u16 + 5;
            let rect = centered_fixed(88, lines.max(9), area);
            frame.render_widget(Clear, rect);
            let style = if *error { theme::fail() } else { theme::pass() };
            let label = if *error { "ERROR" } else { "RESULT" };
            let block = Block::bordered()
                .title(Line::from(format!(" {label}: {title} ")).style(style))
                .border_style(style);
            let text = Text::from(vec![
                Line::from(""),
                Line::from(body.clone()),
                Line::from(""),
                Line::from(vec![ratatui::text::Span::styled(
                    "[Enter / Esc] Close",
                    theme::dim(),
                )]),
            ]);
            let para = Paragraph::new(text).block(block).wrap(Wrap { trim: false });
            frame.render_widget(para, rect);
        }
        Modal::Elevation { reason } => {
            let rect = centered_fixed(84, 15, area);
            frame.render_widget(Clear, rect);
            let block = Block::bordered()
                .title(Line::from(" ADMINISTRATOR PRIVILEGES REQUIRED ").style(theme::warn()))
                .border_style(theme::warn());
            let mut lines = vec![
                Line::from(""),
                Line::from(ratatui::text::Span::styled(
                    "Administrator privileges are required for configuration changes.",
                    theme::warn(),
                )),
                Line::from(""),
                Line::from("The current session is running in LIMITED (read-only) mode."),
            ];
            if let Some(reason) = reason {
                lines.push(Line::from(""));
                lines.push(Line::from(ratatui::text::Span::styled(
                    reason.clone(),
                    theme::base(),
                )));
            }
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                ratatui::text::Span::styled("[R] Restart as Administrator", theme::pass()),
                ratatui::text::Span::raw("    "),
                ratatui::text::Span::styled("[C] Continue in Read-Only Mode", theme::info()),
                ratatui::text::Span::raw("    "),
                ratatui::text::Span::styled("[Q] Cancel", theme::fail()),
            ]));
            let para = Paragraph::new(Text::from(lines))
                .block(block)
                .wrap(Wrap { trim: false });
            frame.render_widget(para, rect);
        }
        Modal::Help { title, body } => {
            let lines = body.lines().count() as u16 + 5;
            let rect = centered_fixed(96, lines.max(10), area);
            frame.render_widget(Clear, rect);
            let block = Block::bordered()
                .title(Line::from(format!(" HELP: {title} ")).style(theme::title()))
                .border_style(theme::title());
            let text = Text::from(vec![
                Line::from(""),
                Line::from(body.clone()),
                Line::from(""),
                Line::from(ratatui::text::Span::styled(
                    "[Esc / Enter] Close help",
                    theme::dim(),
                )),
            ]);
            let para = Paragraph::new(text).block(block).wrap(Wrap { trim: false });
            frame.render_widget(para, rect);
        }
        Modal::ConfirmQuit => {
            let rect = centered_fixed(60, 9, area);
            frame.render_widget(Clear, rect);
            let block = Block::bordered()
                .title(Line::from(" QUIT ").style(theme::title()))
                .border_style(theme::title());
            let text = Text::from(vec![
                Line::from(""),
                Line::from("Quit Nanaininai?"),
                Line::from("No changes are in progress."),
                Line::from(""),
                Line::from(vec![
                    ratatui::text::Span::styled("[Y / Enter] Quit    ", theme::fail()),
                    ratatui::text::Span::styled("[N / Esc] Stay", theme::pass()),
                ]),
            ]);
            frame.render_widget(
                Paragraph::new(text).block(block).wrap(Wrap { trim: false }),
                rect,
            );
        }
    }
}
