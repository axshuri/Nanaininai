//! SMB Management / Shares screen: SMB status, share list with separate share
//! and NTFS permissions, create/remove share, remote share tests.

use nanaininai_core::models::{ShareInfo, SmbStatus};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::components::{field_line, field_spans, on_off_span, TextField};
use crate::theme;

pub const SHARE_FIELDS: [&str; 5] = [
    "Local folder",
    "Share name",
    "Description",
    "Access level",
    "Allowed identities",
];

pub struct SmbState {
    pub loading: bool,
    pub error: Option<String>,
    pub status: Option<SmbStatus>,
    pub shares: Vec<ShareInfo>,
    pub shares_note: Option<String>,
    pub selected: usize,
    pub creating: bool,
    pub field_idx: usize,
    pub fields: Vec<TextField>,
    pub testing: bool,
    pub test_target: TextField,
    pub test_write: bool,
}

impl Default for SmbState {
    fn default() -> Self {
        Self {
            loading: false,
            error: None,
            status: None,
            shares: Vec::new(),
            shares_note: None,
            selected: 0,
            creating: false,
            field_idx: 0,
            fields: vec![TextField::default(); 5],
            testing: false,
            test_target: TextField::new(r"\\192.168.10.10\Share"),
            test_write: false,
        }
    }
}

fn perm_summary(entries: &[nanaininai_core::models::PermissionEntry]) -> String {
    if entries.is_empty() {
        return "-".to_string();
    }
    entries
        .iter()
        .map(|p| format!("{}: {}", p.identity, p.rights))
        .collect::<Vec<_>>()
        .join("; ")
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.smb;
    let [status_area, shares_area, detail_area] = Layout::vertical([
        Constraint::Length(7),
        Constraint::Min(6),
        Constraint::Length(10),
    ])
    .areas(area);

    // SMB status
    let mut status_lines: Vec<Line> = Vec::new();
    match &st.status {
        Some(s) => {
            status_lines.push(Line::from(vec![
                Span::styled(" SMB Client        : ", theme::dim()),
                on_off_span(s.client_running),
                Span::raw("     "),
                Span::styled("SMB Server : ", theme::dim()),
                on_off_span(s.server_running),
            ]));
            status_lines.push(Line::from(vec![
                Span::styled(" File Sharing      : ", theme::dim()),
                match s.file_sharing_enabled {
                    Some(true) => Span::styled("ENABLED", theme::pass()),
                    Some(false) => Span::styled("DISABLED", theme::fail()),
                    None => Span::styled("UNKNOWN", theme::skipped()),
                },
                Span::raw("     "),
                Span::styled("Network Discovery : ", theme::dim()),
                match s.network_discovery_enabled {
                    Some(true) => Span::styled("ENABLED", theme::pass()),
                    _ => Span::styled("DISABLED", theme::warn()),
                },
            ]));
            status_lines.push(Line::from(vec![
                Span::styled(" SMB1 (obsolete)   : ", theme::dim()),
                if s.smb1_supported {
                    Span::styled(
                        "ENABLED - consider disabling (never enabled by Nanaininai)",
                        theme::warn(),
                    )
                } else {
                    Span::styled("DISABLED (good)", theme::pass())
                },
            ]));
            if !s.detail.is_empty() {
                status_lines.push(Line::from(Span::styled(
                    format!(" Note: {}", s.detail),
                    theme::dim(),
                )));
            }
        }
        None => {
            status_lines.push(Line::from(Span::styled(
                if st.loading {
                    " RUNNING loading SMB status..."
                } else {
                    " SMB status not loaded. Press F5."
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
        status_lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    frame.render_widget(
        Paragraph::new(status_lines)
            .block(Block::bordered().title(" SMB Status - [e] Enable File and Printer Sharing ")),
        status_area,
    );

    // Shares table
    let header = Row::new(vec![
        "Share",
        "Local path",
        "Share permissions",
        "NTFS permissions",
    ])
    .style(theme::title());
    let mut rows: Vec<Row> = Vec::new();
    for (i, s) in st.shares.iter().enumerate() {
        let row = Row::new(vec![
            ratatui::widgets::Cell::from(s.name.clone()),
            ratatui::widgets::Cell::from(s.local_path.clone()),
            ratatui::widgets::Cell::from(perm_summary(&s.share_permissions)),
            ratatui::widgets::Cell::from(perm_summary(&s.ntfs_permissions)),
        ]);
        rows.push(if i == st.selected {
            row.style(theme::selected())
        } else {
            row
        });
    }
    if rows.is_empty() {
        let text = if st.loading {
            "RUNNING loading shares..."
        } else if let Some(note) = &st.shares_note {
            // Leak-free owned cell text via String
            let _ = note;
            "Shares could not be listed (see details below)."
        } else {
            "No user shares found."
        };
        rows.push(Row::new(vec![ratatui::widgets::Cell::from(text)]));
    }
    let table = Table::new(
        rows,
        [
            Constraint::Length(16),
            Constraint::Length(24),
            Constraint::Percentage(30),
            Constraint::Percentage(30),
        ],
    )
    .header(header)
    .column_spacing(1)
    .block(Block::bordered().title(" Shares - share and NTFS permissions shown separately "));
    frame.render_widget(table, shares_area);

    // Detail / form area
    let mut lines: Vec<Line> = Vec::new();
    if st.creating {
        lines.push(Line::from(Span::styled(
            " NEW SHARE - Up/Down selects a field, type to edit, Enter on Access level cycles, Enter on other rows submits, Esc cancels",
            theme::warn(),
        )));
        for (i, label) in SHARE_FIELDS.iter().enumerate() {
            let focused = st.field_idx == i;
            let mut line = field_line(label, &st.fields[i], focused, true);
            let mut spans = vec![Span::styled(
                if focused { ">" } else { " " },
                theme::title(),
            )];
            spans.extend(line.spans.iter().cloned());
            line = Line::from(spans);
            if i == 3 {
                line = Line::from(vec![
                    Span::styled(if focused { ">" } else { " " }, theme::title()),
                    Span::styled(
                        format!("{label:<16}: "),
                        if focused {
                            theme::title()
                        } else {
                            theme::base()
                        },
                    ),
                    Span::styled(
                        format!(
                            "{}   (Left/Right or Enter cycles Read / Change / Full)",
                            st.fields[3].value
                        ),
                        if focused {
                            theme::selected()
                        } else {
                            theme::base()
                        },
                    ),
                ]);
            }
            lines.push(line);
            if i == 3 {
                lines.push(Line::from(Span::styled(
                    "   Never Everyone + Full Control: the service refuses that combination.",
                    theme::dim(),
                )));
            }
        }
        lines.push(Line::from(""));
        let mut spans = vec![Span::styled(" > ", theme::title())];
        spans.extend(field_spans(&st.fields[st.field_idx.min(4)], false));
        lines.push(Line::from(""));
        lines.push(Line::from(Span::styled(
            " Press Enter on Local folder / Share name / Description / Allowed identities to review and save.",
            theme::dim(),
        )));
    } else if st.testing {
        lines.push(Line::from(Span::styled(
            " TEST REMOTE SHARE - enter a UNC path (\\\\server\\share)",
            theme::warn(),
        )));
        let mut spans = vec![Span::styled(" UNC path: ", theme::title())];
        spans.extend(field_spans(&st.test_target, true));
        lines.push(Line::from(spans));
        lines.push(Line::from(vec![
            Span::styled(" Mode: ", theme::dim()),
            if st.test_write {
                Span::styled(
                    "Read + Write test (creates and removes a probe file)",
                    theme::warn(),
                )
            } else {
                Span::styled("Read test", theme::pass())
            },
            Span::styled("   (Tab toggles mode)", theme::dim()),
        ]));
        lines.push(Line::from(Span::styled(
            " Enter = run test   Esc = cancel",
            theme::dim(),
        )));
    } else if let Some(share) = st.shares.get(st.selected) {
        lines.push(Line::from(vec![
            Span::styled(" SHARE: ", theme::title()),
            Span::raw(share.name.clone()),
            Span::styled("   PATH: ", theme::dim()),
            Span::raw(share.local_path.clone()),
            Span::styled("   NETWORK: ", theme::dim()),
            Span::raw(share.network_path()),
        ]));
        if !share.description.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(" Description: ", theme::dim()),
                Span::raw(share.description.clone()),
            ]));
        }
        lines.push(Line::from(Span::styled(
            " SHARE PERMISSIONS:",
            theme::info(),
        )));
        for p in &share.share_permissions {
            lines.push(Line::from(format!(
                "   {:<32} {:<12} ({})",
                p.identity, p.rights, p.ace_type
            )));
        }
        lines.push(Line::from(Span::styled(
            " NTFS PERMISSIONS:",
            theme::info(),
        )));
        for p in &share.ntfs_permissions {
            lines.push(Line::from(format!(
                "   {:<32} {:<12} ({})",
                p.identity, p.rights, p.ace_type
            )));
        }
        if share.ntfs_permissions.is_empty() {
            lines.push(Line::from(Span::styled("   (not available)", theme::dim())));
        }
    } else if let Some(note) = &st.shares_note {
        lines.push(Line::from(Span::styled(
            format!(" Shares note: {note}"),
            theme::warn(),
        )));
        lines.push(Line::from(Span::styled(
            " Press [e] to enable File and Printer Sharing, then F5 to reload.",
            theme::dim(),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            " [n] new share   [x] remove selected share   [t] test remote share   [r] reload",
            theme::dim(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Details ")),
        detail_area,
    );
}
