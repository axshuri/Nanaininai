//! Network Discovery screen: local-subnet scan with live results table.

use nanaininai_core::models::LanDevice;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Row, Table, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::components::{device_status_span, field_spans, TextField};
use crate::theme;

#[derive(Default)]
pub struct DiscoveryState {
    pub cidr: TextField,
    pub editing_cidr: bool,
    pub loading: bool,
    pub progress: String,
    pub devices: Vec<LanDevice>,
    pub selected: usize,
    pub error: Option<String>,
    pub scanned: bool,
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.discovery;
    let [target_area, table_area, detail_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(6),
        Constraint::Length(8),
    ])
    .areas(area);

    let mut target_spans = vec![Span::styled(" Subnet (CIDR): ", theme::title())];
    target_spans.extend(field_spans(&st.cidr, st.editing_cidr));
    let hint = if st.editing_cidr {
        "   Enter = save + scan   Esc = cancel"
    } else {
        "   [c] edit   [s] scan   limit: private subnets only, hard /22 cap"
    };
    target_spans.push(Span::styled(hint, theme::dim()));
    frame.render_widget(
        Paragraph::new(Line::from(target_spans))
            .block(Block::bordered().border_style(theme::border(st.editing_cidr))),
        target_area,
    );

    let header = Row::new(vec![
        "IP address",
        "Hostname",
        "MAC address",
        "Status",
        "Latency",
        "SMB",
    ])
    .style(theme::title());
    let mut rows: Vec<Row> = Vec::new();
    for (i, d) in st.devices.iter().enumerate() {
        let latency = match d.latency_ms {
            Some(ms) => format!("{:.0} ms", ms),
            None => "-".to_string(),
        };
        let row = Row::new(vec![
            ratatui::widgets::Cell::from(d.ip.clone()),
            ratatui::widgets::Cell::from(d.hostname.clone().unwrap_or_else(|| "-".into())),
            ratatui::widgets::Cell::from(d.mac.clone().unwrap_or_else(|| "-".into())),
            ratatui::widgets::Cell::from(device_status_span(d.online, d.tcp_only)),
            ratatui::widgets::Cell::from(latency),
            ratatui::widgets::Cell::from(if d.smb_available {
                Span::styled("yes", theme::pass())
            } else {
                Span::styled("no", theme::dim())
            }),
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
                format!("RUNNING {}", st.progress)
            } else if let Some(e) = &st.error {
                format!("ERROR: {e}")
            } else {
                "No devices yet. Press [s] to scan the subnet.".to_string()
            },
        )]));
    }
    let title = if st.loading {
        format!(" Devices - RUNNING {} ", st.progress)
    } else if st.scanned {
        format!(" Devices - {} found ", st.devices.len())
    } else {
        " Devices ".to_string()
    };
    let table = Table::new(
        rows,
        [
            Constraint::Length(16),
            Constraint::Length(20),
            Constraint::Length(18),
            Constraint::Length(9),
            Constraint::Length(8),
            Constraint::Length(5),
        ],
    )
    .header(header)
    .column_spacing(1)
    .block(Block::bordered().title(title));
    frame.render_widget(table, table_area);

    // Selected device detail
    let mut lines: Vec<Line> = Vec::new();
    if let Some(d) = st.devices.get(st.selected) {
        lines.push(Line::from(vec![
            Span::styled(" IP       : ", theme::dim()),
            Span::raw(d.ip.clone()),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" Hostname : ", theme::dim()),
            Span::raw(
                d.hostname
                    .clone()
                    .unwrap_or_else(|| "(not resolved)".into()),
            ),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" MAC      : ", theme::dim()),
            Span::raw(d.mac.clone().unwrap_or_else(|| "(unknown)".into())),
        ]));
        lines.push(Line::from(vec![
            Span::styled(" Status   : ", theme::dim()),
            device_status_span(d.online, d.tcp_only),
            Span::raw(format!(
                "   latency: {}   SMB port 445: {}",
                d.latency_ms
                    .map(|m| format!("{m:.0} ms"))
                    .unwrap_or_else(|| "-".into()),
                if d.smb_available { "open" } else { "closed" }
            )),
        ]));
        if d.tcp_only {
            lines.push(Line::from(Span::styled(
                " Note: answers TCP (SMB) but not ICMP - counted as reachable, not offline.",
                theme::warn(),
            )));
        }
        if !d.notes.is_empty() {
            lines.push(Line::from(vec![
                Span::styled(" Notes    : ", theme::dim()),
                Span::raw(d.notes.clone()),
            ]));
        }
    } else if let Some(error) = &st.error {
        lines.push(Line::from(Span::styled(format!(" {error}"), theme::fail())));
    } else {
        lines.push(Line::from(Span::styled(
            " Select a device to see details.",
            theme::dim(),
        )));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Device Details ")),
        detail_area,
    );
}
