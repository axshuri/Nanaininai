//! Settings screen: TUI preferences with real effect plus read-only file locations.

use nanaininai_core::models::LogEventLevel;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let s = &app.settings;
    let mut lines: Vec<Line> = Vec::new();
    let row = |idx: usize, label: &str, value: String| -> Line<'static> {
        let focused = app.settings_index == idx;
        Line::from(Span::styled(
            format!(
                " {} {label:<24}: {}",
                if focused { ">" } else { " " },
                value
            ),
            if focused {
                theme::selected()
            } else {
                theme::base()
            },
        ))
    };
    lines.push(Line::from(Span::styled(
        " TUI SETTINGS - Up/Down selects, Enter/Space toggles/cycles",
        theme::title(),
    )));
    lines.push(row(
        0,
        "Scan timeout",
        format!("{} ms (used by Discovery scans)", s.scan_timeout_ms),
    ));
    lines.push(row(
        1,
        "Auto-load on open",
        if s.auto_load {
            "YES".into()
        } else {
            "no".into()
        },
    ));
    lines.push(row(
        2,
        "Log level filter",
        match s.log_level {
            None => "All".into(),
            Some(LogEventLevel::Info) => "Info and above".into(),
            Some(LogEventLevel::Success) => "Success and above".into(),
            Some(LogEventLevel::Warn) => "Warn and above".into(),
            Some(LogEventLevel::Error) => "Error only".into(),
        },
    ));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " LOCATIONS (read-only)",
        theme::title(),
    )));
    lines.push(Line::from(vec![
        Span::styled(" Profiles file       : ", theme::dim()),
        Span::raw(app.ctx.profiles.file_path().display().to_string()),
        if app.ctx.profiles.is_read_only() {
            Span::styled("  (read-only: could not create)", theme::warn())
        } else {
            Span::raw("")
        },
    ]));
    lines.push(Line::from(vec![
        Span::styled(" Log file            : ", theme::dim()),
        Span::raw(app.ctx.log.log_file_path()),
    ]));
    lines.push(Line::from(vec![
        Span::styled(" Platform backend    : ", theme::dim()),
        Span::raw(app.ctx.platform.name.clone()),
    ]));
    lines.push(Line::from(vec![
        Span::styled(" Operating mode      : ", theme::dim()),
        if app.ctx.is_elevated() {
            Span::styled("ADMIN", theme::pass())
        } else {
            Span::styled("LIMITED (read-only)", theme::warn())
        },
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " SAFETY (always enforced, not configurable)",
        theme::title(),
    )));
    for line in [
        " - Every configuration change: validate -> preview -> explicit confirm -> apply -> verify.",
        " - Dry run never changes the operating system.",
        " - Firewall profiles are never disabled automatically; Prepare-PC never turns the firewall off.",
        " - SMB1 is never enabled; Everyone + Full Control shares are refused.",
        " - Scanning is limited to private local subnets and clamped to /22.",
        " - Workgroup is never changed automatically; elevation is never silent.",
        " - Credential material is scrubbed from logs and never accepted on command lines.",
    ] {
        lines.push(Line::from(Span::styled(line.to_string(), theme::dim())));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Settings ")),
        area,
    );
}
