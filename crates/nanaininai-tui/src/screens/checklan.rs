//! Check LAN screen: complete LAN report with discovery, SMB, conflicts and health.

use nanaininai_services::LanReport;
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

#[derive(Default)]
pub struct CheckLanState {
    pub loading: bool,
    pub progress: String,
    pub report: Option<LanReport>,
    pub error: Option<String>,
    pub scroll: u16,
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.checklan;
    let [status_area, report_area] =
        Layout::vertical([Constraint::Length(3), Constraint::Min(4)]).areas(area);

    let status = if st.loading {
        Line::from(vec![
            Span::styled(" RUNNING ", theme::running()),
            Span::raw(st.progress.clone()),
        ])
    } else if let Some(report) = &st.report {
        Line::from(vec![
            Span::styled(" DONE ", theme::pass()),
            Span::raw(format!(
                " {} device(s), {} online   -   [r] run again   [s] save report",
                report.devices.len(),
                report.online_count()
            )),
        ])
    } else {
        Line::from(Span::styled(
            " Press [r] to run the full LAN check (discover, SMB, conflicts, gateway, health).",
            theme::dim(),
        ))
    };
    frame.render_widget(
        Paragraph::new(status).block(Block::bordered().border_style(theme::border(st.loading))),
        status_area,
    );

    let mut lines: Vec<Line> = Vec::new();
    if let Some(error) = &st.error {
        lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    if let Some(report) = &st.report {
        for line in report.render().lines() {
            let style = if line.starts_with("[OK]")
                || line.contains("ONLINE") && !line.contains("OFFLINE")
            {
                theme::pass()
            } else if line.starts_with("[WARN]")
                || line.contains("OFFLINE")
                || line.contains("CONFLICT")
            {
                theme::warn()
            } else if line.starts_with("[FAIL]") || line.contains("ERROR") {
                theme::fail()
            } else {
                theme::base()
            };
            lines.push(Line::from(Span::styled(line.to_string(), style)));
        }
    } else if st.loading {
        lines.push(Line::from(Span::styled(
            " Discovering devices, checking SMB availability and gateway connectivity...",
            theme::dim(),
        )));
    } else {
        lines.push(Line::from(Span::styled(
            " No report yet.\n\n The check scans only the local private subnet detected from the primary adapter\n (clamped to /22), checks SMB port 445 in addition to ICMP, detects duplicate IPs,\n evaluates gateway connectivity and computes the LAN health score.",
            theme::dim(),
        )));
    }
    let para = Paragraph::new(lines)
        .wrap(Wrap { trim: false })
        .scroll((st.scroll, 0))
        .block(Block::bordered().title(" LAN Report "));
    frame.render_widget(para, report_area);
}
