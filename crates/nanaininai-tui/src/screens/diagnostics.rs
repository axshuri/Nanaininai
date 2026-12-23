//! Diagnostics screen: 11-test battery, health score and fix actions.

use nanaininai_core::models::{DiagnosticResult, HealthReport};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

#[derive(Default)]
pub struct DiagnosticsState {
    pub loading: bool,
    pub loaded_once: bool,
    pub results: Vec<DiagnosticResult>,
    pub health: Option<HealthReport>,
    pub selected: usize,
    pub error: Option<String>,
    pub progress: String,
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.diagnostics;
    let [table_area, detail_area] =
        Layout::vertical([Constraint::Min(8), Constraint::Length(10)]).areas(area);

    let header = Row::new(vec!["Status", "Test", "Result"]).style(theme::title());
    let mut rows: Vec<Row> = Vec::new();
    for (i, r) in st.results.iter().enumerate() {
        let row = Row::new(vec![
            ratatui::widgets::Cell::from(Span::styled(r.symbol(), theme::status_style(r.status))),
            ratatui::widgets::Cell::from(r.title.clone()),
            ratatui::widgets::Cell::from(r.message.clone()),
        ]);
        rows.push(if i == st.selected {
            row.style(theme::selected())
        } else {
            row
        });
    }
    if rows.is_empty() {
        let text = if st.loading {
            format!("RUNNING {}", st.progress)
        } else if let Some(e) = &st.error {
            format!("ERROR: {e}")
        } else {
            "No diagnostics yet. Press [r] to run the 11-test battery.".to_string()
        };
        rows.push(Row::new(vec![ratatui::widgets::Cell::from(text)]));
    }
    let title = if st.loading {
        format!(" Diagnostics - RUNNING {} ", st.progress)
    } else if let Some(health) = &st.health {
        format!(" Diagnostics - LAN HEALTH {} / 100 ", health.score)
    } else {
        " Diagnostics ".to_string()
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Length(26),
            Constraint::Min(20),
        ],
    )
    .header(header)
    .column_spacing(1)
    .block(
        Block::bordered()
            .title(title)
            .title_style(if let Some(h) = &st.health {
                theme::health_style(h.score)
            } else {
                theme::title()
            }),
    );
    frame.render_widget(table, table_area);

    let mut lines: Vec<Line> = Vec::new();
    if let Some(r) = st.results.get(st.selected) {
        lines.push(Line::from(vec![
            Span::styled(format!(" {} ", r.symbol()), theme::status_style(r.status)),
            Span::styled(format!("{} ({})", r.title, r.id), theme::title()),
        ]));
        lines.push(Line::from(format!(" {}", r.message)));
        if !r.detail.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(" Details  : ", theme::dim()),
                Span::raw(r.detail.clone()),
            ]));
        }
        match &r.recommended_action {
            Some(action) => lines.push(Line::from(vec![
                Span::styled(" Action   : ", theme::warn()),
                Span::raw(action.clone()),
            ])),
            None => lines.push(Line::from(Span::styled(
                " Action   : none required",
                theme::dim(),
            ))),
        }
        lines.push(Line::from(vec![
            Span::styled(" Requires admin: ", theme::dim()),
            Span::raw(if r.requires_admin { "yes" } else { "no" }),
            Span::styled("   Automatic fix: ", theme::dim()),
            Span::raw(r.fix_id.clone().unwrap_or_else(|| "none".into())),
        ]));
        if r.fix_id.is_some() {
            lines.push(Line::from(Span::styled(
                " [f] apply fix (preview + confirm)   [d] dry-run fix",
                theme::info(),
            )));
        }
    } else if let Some(error) = &st.error {
        lines.push(Line::from(Span::styled(format!(" {error}"), theme::fail())));
    } else {
        lines.push(Line::from(Span::styled(
            " Run diagnostics to see details and recommended actions.",
            theme::dim(),
        )));
    }
    if let Some(health) = &st.health {
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            format!(" LAN HEALTH: {} / 100", health.score),
            theme::health_style(health.score),
        )));
        for item in health.items.iter().filter(|i| i.deduction > 0) {
            lines.push(Line::from(Span::styled(
                format!(
                    "   -{:<2} {:<22} {}",
                    item.deduction, item.name, item.reason
                ),
                theme::warn(),
            )));
        }
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Test Details & Health ")),
        detail_area,
    );
}
