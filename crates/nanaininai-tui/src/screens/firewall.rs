//! Firewall screen: profile status and specific required rules only.

use nanaininai_core::models::{FirewallRuleInfo, FirewallStatus};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table};
use ratatui::Frame;

use crate::app::App;
use crate::components::on_off_span;
use crate::theme;

#[derive(Default)]
pub struct FirewallState {
    pub loading: bool,
    pub error: Option<String>,
    pub status: Option<FirewallStatus>,
    pub rules: Vec<(String, Option<FirewallRuleInfo>)>,
    pub selected: usize,
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.firewall;
    let [profiles_area, rules_area] =
        Layout::vertical([Constraint::Length(8), Constraint::Min(6)]).areas(area);

    let mut profile_lines: Vec<Line> = Vec::new();
    match &st.status {
        Some(fw) => {
            profile_lines.push(Line::from(vec![
                Span::styled(" Domain profile  : ", theme::dim()),
                on_off_span(fw.domain_enabled),
                Span::raw("        "),
                Span::styled("Private profile : ", theme::dim()),
                on_off_span(fw.private_enabled),
            ]));
            profile_lines.push(Line::from(vec![
                Span::styled(" Public profile  : ", theme::dim()),
                on_off_span(fw.public_enabled),
            ]));
            profile_lines.push(Line::from(Span::styled(
                " Firewall profiles are never disabled automatically or by Prepare-PC.",
                theme::dim(),
            )));
            profile_lines.push(Line::from(Span::styled(
                " [m] Explicit master switch: turns ALL profiles on or off (always asks for confirmation).",
                theme::info(),
            )));
            if !fw.detail.is_empty() {
                profile_lines.push(Line::from(Span::styled(
                    format!(" Note: {}", fw.detail),
                    theme::dim(),
                )));
            }
        }
        None => profile_lines.push(Line::from(Span::styled(
            if st.loading {
                " RUNNING loading firewall status..."
            } else {
                " Firewall status not loaded. Press F5."
            },
            if st.loading {
                theme::running()
            } else {
                theme::dim()
            },
        ))),
    }
    if let Some(error) = &st.error {
        profile_lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    frame.render_widget(
        Paragraph::new(profile_lines).block(Block::bordered().title(" Windows Firewall Profiles ")),
        profiles_area,
    );

    let header =
        Row::new(vec!["Required rule", "Status", "Rule name", "Action"]).style(theme::title());
    let mut rows: Vec<Row> = Vec::new();
    for (i, (display, rule)) in st.rules.iter().enumerate() {
        let (status, name, action) = match rule {
            None => (
                Span::styled("NOT FOUND", theme::fail()),
                "-".to_string(),
                "No matching rule",
            ),
            Some(r) if r.enabled => (
                Span::styled("ENABLED", theme::pass()),
                r.name.clone(),
                "Already enabled",
            ),
            Some(r) => (
                Span::styled("DISABLED", theme::warn()),
                r.name.clone(),
                "[e] enable this rule   [d] dry-run",
            ),
        };
        let row = Row::new(vec![
            ratatui::widgets::Cell::from(display.clone()),
            ratatui::widgets::Cell::from(status),
            ratatui::widgets::Cell::from(name),
            ratatui::widgets::Cell::from(action),
        ]);
        rows.push(if i == st.selected {
            row.style(theme::selected())
        } else {
            row
        });
    }
    if rows.is_empty() {
        rows.push(Row::new(vec![ratatui::widgets::Cell::from(
            "No required rules loaded.",
        )]));
    }
    let table = Table::new(
        rows,
        [
            Constraint::Length(30),
            Constraint::Length(11),
            Constraint::Length(38),
            Constraint::Min(16),
        ],
    )
    .header(header)
    .column_spacing(1)
    .block(Block::bordered().title(
        " Required LAN Rules - Up/Down select, [e] enable selected rule (only that rule is changed) ",
    ));
    frame.render_widget(table, rules_area);
}
