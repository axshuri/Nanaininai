//! Network Configuration screen: adapters, static/DHCP fields, validation,
//! preview, apply, dry-run and rollback snapshot.

use nanaininai_core::models::{AdapterInfo, OperationPlan};
use nanaininai_core::network::ValidationResult;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::components::field_line;
use crate::theme;

pub const FIELD_LABELS: [&str; 5] = [
    "IPv4 address",
    "Prefix / mask",
    "Gateway",
    "DNS server",
    "Alternate DNS",
];

pub struct NetworkState {
    pub loading: bool,
    pub error: Option<String>,
    pub adapters: Vec<AdapterInfo>,
    pub selected: usize,
    pub dhcp: bool,
    pub fields: Vec<crate::components::TextField>,
    pub focus: usize,
    pub editing: bool,
    pub validation: Option<ValidationResult>,
    pub plan: Option<OperationPlan>,
    pub result: Option<String>,
    pub rollback_text: Option<String>,
}

impl Default for NetworkState {
    fn default() -> Self {
        Self {
            loading: false,
            error: None,
            adapters: Vec::new(),
            selected: 0,
            dhcp: false,
            fields: vec![crate::components::TextField::default(); 5],
            focus: 0,
            editing: false,
            validation: None,
            plan: None,
            result: None,
            rollback_text: None,
        }
    }
}

impl NetworkState {
    pub fn selected_adapter(&self) -> Option<&AdapterInfo> {
        self.adapters.get(self.selected)
    }

    /// Loads the selected adapter's current values into the edit fields.
    pub fn fill_fields_from_selected(&mut self) {
        let Some(a) = self.selected_adapter().cloned() else {
            return;
        };
        self.dhcp = a.dhcp_enabled;
        self.fields[0].set(a.ipv4.clone().unwrap_or_default());
        self.fields[1].set(
            a.prefix_length
                .map(|p| p.to_string())
                .unwrap_or_else(|| "24".to_string()),
        );
        self.fields[2].set(a.gateway.clone().unwrap_or_default());
        self.fields[3].set(a.dns_servers.first().cloned().unwrap_or_default());
        self.fields[4].set(a.dns_servers.get(1).cloned().unwrap_or_default());
        self.validation = None;
        self.plan = None;
        self.result = None;
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.network;
    let [adapters_area, config_area, preview_area] = Layout::vertical([
        Constraint::Length(5),
        Constraint::Length(12),
        Constraint::Min(4),
    ])
    .areas(area);

    // Adapter selector
    let mut adapter_lines: Vec<Line> = Vec::new();
    if st.adapters.is_empty() {
        let text = if st.loading {
            " RUNNING loading adapters..."
        } else {
            " No adapters loaded. Press F5 to refresh."
        };
        adapter_lines.push(Line::from(Span::styled(
            text,
            if st.loading {
                theme::running()
            } else {
                theme::dim()
            },
        )));
    }
    for (i, a) in st.adapters.iter().enumerate() {
        let selected_row = i == st.selected;
        let text = format!(
            " {} {:<24} {:<8} {:<18} {}{}",
            if selected_row { ">" } else { " " },
            a.name,
            a.status,
            match (&a.ipv4, a.prefix_length) {
                (Some(ip), Some(p)) => format!("{ip}/{p}"),
                (Some(ip), None) => ip.clone(),
                _ => "-".to_string(),
            },
            if a.dhcp_enabled { "DHCP" } else { "Static" },
            if a.is_primary { "  [primary]" } else { "" }
        );
        let style = if i == st.selected {
            if st.focus == 0 {
                theme::selected()
            } else {
                theme::info()
            }
        } else {
            theme::base()
        };
        adapter_lines.push(Line::from(Span::styled(text, style)));
    }
    let adapter_title = if st.focus == 0 {
        " Adapters (focused - Left/Right selects, Enter loads values) "
    } else {
        " Adapters "
    };
    frame.render_widget(
        Paragraph::new(adapter_lines).block(
            Block::bordered()
                .title(adapter_title)
                .border_style(theme::border(st.focus == 0)),
        ),
        adapters_area,
    );

    // Configuration fields + action rows
    let mut lines: Vec<Line> = Vec::new();
    let mode_focused = st.focus == 6;
    lines.push(Line::from(Span::styled(
        format!(
            " {} Mode           : {}  (Left/Right or [m] toggles)",
            if mode_focused { ">" } else { " " },
            if st.dhcp {
                "DHCP (automatic)"
            } else {
                "Static IPv4"
            }
        ),
        if mode_focused {
            theme::selected()
        } else {
            theme::base()
        },
    )));
    for (i, label) in FIELD_LABELS.iter().enumerate() {
        let row = i + 1;
        let focused = st.focus == row;
        let enabled = !st.dhcp;
        let mut line = field_line(label, &st.fields[i], focused && st.editing, enabled);
        if focused && !st.editing {
            let mut spans = vec![Span::styled(">", theme::title())];
            spans.extend(line.spans.iter().cloned());
            line = Line::from(spans);
        } else {
            let mut spans = vec![Span::raw(" ")];
            spans.extend(line.spans.iter().cloned());
            line = Line::from(spans);
        }
        lines.push(line);
    }
    let actions = [
        (7usize, "[v] Validate configuration"),
        (8, "[p] Preview operation plan"),
        (9, "[a] Apply (confirm required)"),
        (10, "[d] Dry run (no changes)"),
        (11, "[r] View rollback snapshot"),
    ];
    let mut action_spans: Vec<Span> = vec![Span::raw(" ")];
    for (row, label) in actions {
        let style = if st.focus == row {
            theme::selected()
        } else {
            theme::info()
        };
        action_spans.push(Span::styled(
            format!("{} ", if st.focus == row { ">" } else { " " }),
            theme::title(),
        ));
        action_spans.push(Span::styled(format!("{label}  "), style));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(action_spans));
    if st.editing {
        lines.push(Line::from(Span::styled(
            " EDITING - type to change the value, Enter/Esc when done",
            theme::warn(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(" Static IPv4 Configuration ")
                .border_style(theme::border((1..=11).contains(&st.focus))),
        ),
        config_area,
    );

    // Preview & results
    let mut out: Vec<Line> = Vec::new();
    if let Some(error) = &st.error {
        out.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    if let Some(validation) = &st.validation {
        for line in validation.render().lines() {
            let style = if line.starts_with("[OK]") {
                theme::pass()
            } else if line.starts_with("[WARN]") {
                theme::warn()
            } else if line.starts_with("[FAIL]") || line.contains("ERROR") {
                theme::fail()
            } else {
                theme::base()
            };
            out.push(Line::from(Span::styled(line.to_string(), style)));
        }
        out.push(Line::from(""));
    }
    if let Some(plan) = &st.plan {
        for line in plan.render(false).lines() {
            out.push(Line::from(line.to_string()));
        }
        out.push(Line::from(""));
    }
    if let Some(result) = &st.result {
        for line in result.lines() {
            out.push(Line::from(line.to_string()));
        }
        out.push(Line::from(""));
    }
    if let Some(rollback) = &st.rollback_text {
        for line in rollback.lines() {
            out.push(Line::from(Span::styled(line.to_string(), theme::info())));
        }
    }
    if out.is_empty() {
        out.push(Line::from(Span::styled(
            " Validate, preview or apply to see results here. Dry run never changes the system.",
            theme::dim(),
        )));
    }
    frame.render_widget(
        Paragraph::new(out)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Preview & Results ")),
        preview_area,
    );
}
