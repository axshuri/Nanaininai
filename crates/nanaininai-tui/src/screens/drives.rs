//! Network Drives screen: mapped drives via WNet APIs, map and disconnect.

use nanaininai_core::models::DriveMapping;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table};
use ratatui::Frame;

use crate::app::App;
use crate::components::field_line;
use crate::theme;

#[derive(Default)]
pub struct DrivesState {
    pub loading: bool,
    pub error: Option<String>,
    pub drives: Vec<DriveMapping>,
    pub selected: usize,
    pub mapping: bool,
    pub field_idx: usize,
    pub fields: Vec<crate::components::TextField>,
    pub persistent: bool,
}

impl DrivesState {
    /// Ensures the two text fields exist (letter, remote path).
    pub fn ensure_fields(&mut self) {
        if self.fields.is_empty() {
            self.fields = vec![
                crate::components::TextField::new("Z:"),
                crate::components::TextField::new(r"\\192.168.10.10\Share"),
            ];
        }
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.drives;
    let [table_area, form_area] =
        Layout::vertical([Constraint::Min(6), Constraint::Length(9)]).areas(area);

    let header =
        Row::new(vec!["Drive", "Remote path", "Persistent", "Status"]).style(theme::title());
    let mut rows: Vec<Row> = Vec::new();
    for (i, d) in st.drives.iter().enumerate() {
        let row = Row::new(vec![
            ratatui::widgets::Cell::from(d.letter.clone()),
            ratatui::widgets::Cell::from(d.remote_path.clone()),
            ratatui::widgets::Cell::from(if d.persistent { "YES" } else { "no" }),
            ratatui::widgets::Cell::from(d.status.clone()),
        ]);
        rows.push(if i == st.selected {
            row.style(theme::selected())
        } else {
            row
        });
    }
    if rows.is_empty() {
        rows.push(Row::new(vec![ratatui::widgets::Cell::from(
            if st.loading {
                "RUNNING loading mapped drives..."
            } else if st.error.is_some() {
                "Could not list mapped drives (see details below)."
            } else {
                "No mapped network drives."
            },
        )]));
    }
    let table = Table::new(
        rows,
        [
            Constraint::Length(6),
            Constraint::Length(44),
            Constraint::Length(11),
            Constraint::Min(12),
        ],
    )
    .header(header)
    .column_spacing(1)
    .block(Block::bordered().title(" Mapped Network Drives "));
    frame.render_widget(table, table_area);

    let mut lines: Vec<Line> = Vec::new();
    if st.mapping {
        lines.push(Line::from(Span::styled(
            " MAP NETWORK DRIVE - Up/Down moves between rows, type to edit, Enter maps, Esc cancels",
            theme::warn(),
        )));
        let labels = ["Drive letter", "Remote path"];
        for (i, label) in labels.iter().enumerate() {
            let focused = st.field_idx == i && !st.fields.is_empty();
            let line = field_line(label, &st.fields[i], focused, true);
            let mut spans = vec![Span::styled(
                if focused { ">" } else { " " },
                theme::title(),
            )];
            spans.extend(line.spans.iter().cloned());
            lines.push(Line::from(spans));
        }
        let pf = st.field_idx == 2;
        lines.push(Line::from(Span::styled(
            format!(
                "{} Persistent        : {}   (Enter/Left/Right toggles)",
                if pf { ">" } else { " " },
                if st.persistent {
                    "YES - reconnect at sign-in"
                } else {
                    "no - session only"
                }
            ),
            if pf { theme::selected() } else { theme::base() },
        )));
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            " Uses the current Windows logon credentials; Windows may prompt for credentials. No password is logged.",
            theme::dim(),
        )));
        lines.push(Line::from(Span::styled(
            " Press Enter on Drive letter or Remote path to review and map. Esc cancels.",
            theme::dim(),
        )));
    } else if let Some(d) = st.drives.get(st.selected) {
        lines.push(Line::from(vec![
            Span::styled(" Drive    : ", theme::dim()),
            Span::raw(d.letter.clone()),
            Span::styled("   Remote : ", theme::dim()),
            Span::raw(d.remote_path.clone()),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" Persistent: ", theme::dim()),
            Span::raw(if d.persistent { "YES" } else { "no" }),
            Span::styled("   Status : ", theme::dim()),
            Span::raw(d.status.clone()),
        ]));
        lines.push(Line::from(Span::styled(
            " [m] map new drive   [x] disconnect selected drive   [r] reload",
            theme::dim(),
        )));
    } else if let Some(error) = &st.error {
        lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            " [m] map new drive   [r] reload. No mapped network drives.",
            theme::dim(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::bordered()
                .title(" Details ")
                .border_style(theme::border(st.mapping)),
        ),
        form_area,
    );
}
