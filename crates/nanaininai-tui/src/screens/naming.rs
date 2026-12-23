//! Computer Naming screen: current name, workgroup inspection, validated rename.

use nanaininai_core::models::{SystemInfo, WorkgroupInfo};
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::components::{field_spans, TextField};
use crate::theme;

#[derive(Default)]
pub struct NamingState {
    pub loading: bool,
    pub error: Option<String>,
    pub info: Option<SystemInfo>,
    pub workgroup: Option<WorkgroupInfo>,
    pub new_name: TextField,
    pub editing: bool,
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.naming;
    let mut lines: Vec<Line> = Vec::new();
    match &st.info {
        Some(info) => {
            let kv = |label: &str, value: String| -> Line<'static> {
                Line::from(vec![
                    Span::styled(format!(" {label:<20}: "), theme::dim()),
                    Span::raw(value),
                ])
            };
            lines.push(kv("Current computer name", info.computer_name.clone()));
            lines.push(kv(
                "Windows",
                format!(
                    "{} {} (build {})",
                    info.windows_version, info.edition, info.build
                ),
            ));
            lines.push(kv("Current user", info.current_user.clone()));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                " WORKGROUP / DOMAIN (inspect only)",
                theme::title(),
            )));
            if let Some(wg) = &st.workgroup {
                lines.push(kv("Workgroup", wg.workgroup.clone()));
                lines.push(kv(
                    "Joined to domain",
                    if wg.is_domain_joined {
                        "YES"
                    } else {
                        "NO (workgroup)"
                    }
                    .to_string(),
                ));
                if !wg.detail.is_empty() {
                    lines.push(kv("Detail", wg.detail.clone()));
                }
            }
            lines.push(Line::from(Span::styled(
                " Nanaininai never changes the workgroup or domain automatically.",
                theme::dim(),
            )));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                " RENAME COMPUTER (requires Administrator + restart)",
                theme::title(),
            )));
            let focused = st.editing;
            let mut spans = vec![Span::styled(
                " New name            : ",
                if focused {
                    theme::title()
                } else {
                    theme::base()
                },
            )];
            spans.extend(field_spans(&st.new_name, focused));
            lines.push(Line::from(spans));
            lines.push(Line::from(Span::styled(
                " Rules: 1-15 characters, letters/digits/hyphens, not all digits, no spaces.",
                theme::dim(),
            )));
            lines.push(Line::from(""));
            if st.editing {
                lines.push(Line::from(Span::styled(
                    " EDITING - type the new name. Enter = validate + review, Esc = cancel.",
                    theme::warn(),
                )));
            } else {
                lines.push(Line::from(vec![
                    Span::styled(" [e] edit name    ", theme::info()),
                    Span::styled(
                        "[a] validate + rename (confirmation required)",
                        theme::info(),
                    ),
                ]));
            }
            lines.push(Line::from(Span::styled(
                " A restart is required before the new computer name takes effect.",
                theme::warn(),
            )));
        }
        None => {
            lines.push(Line::from(Span::styled(
                if st.loading {
                    " RUNNING loading computer identity..."
                } else {
                    " Computer information not loaded. Press F5."
                },
                if st.loading {
                    theme::running()
                } else {
                    theme::dim()
                },
            )));
        }
    }
    if let Some(error) = &st.error {
        lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Computer Identity ")),
        area,
    );
}
