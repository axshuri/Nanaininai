//! About screen: application name, version, build metadata and safety summary.

use nanaininai_core::version;
use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let kv = |label: &str, value: &str| -> Line<'static> {
        Line::from(vec![
            Span::styled(format!(" {label:<20}: "), theme::dim()),
            Span::raw(value.to_string()),
        ])
    };
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        format!(" {} v{}", version::APP_NAME, version::VERSION),
        theme::title(),
    )));
    lines.push(Line::from(Span::styled(
        format!(" {}", version::EDITION_NAME),
        theme::info(),
    )));
    lines.push(Line::from(""));
    lines.push(kv("Application", version::APP_NAME));
    lines.push(kv("Version", version::VERSION));
    lines.push(kv("Edition", version::EDITION_NAME));
    lines.push(kv("Executable", version::EXECUTABLE_NAME));
    lines.push(kv("Build profile", version::BUILD_PROFILE));
    lines.push(kv("Build date", version::BUILD_DATE));
    lines.push(kv("Git commit", version::GIT_COMMIT));
    lines.push(kv("Target architecture", version::TARGET_ARCH));
    lines.push(kv("Target platform", version::TARGET_PLATFORM));
    lines.push(kv("Platform backend", &app.ctx.platform.name));
    lines.push(kv(
        "Operating mode",
        if app.ctx.is_elevated() {
            "ADMIN"
        } else {
            "LIMITED (read-only)"
        },
    ));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(" SAFETY MODEL", theme::title())));
    for line in [
        " - Least privilege: LIMITED (read-only) and ADMIN modes; elevation is never silent.",
        " - Prepare-PC pipeline: SCAN -> DIAGNOSE -> PLAN -> CONFIRM -> APPLY -> VERIFY -> REPORT.",
        " - Dry run previews every change and never modifies the system.",
        " - Native Windows APIs (windows-rs) are used for adapters, firewall, SMB, drives, naming, ICMP.",
        "   Documented exception: persistent IPv4/DHCP assignment uses netsh.exe directly with validated",
        "   arguments because no supported public Win32 API is bound; DNS uses SetInterfaceDnsSettings.",
        " - No shell execution, no PowerShell, no WMIC; no credential logging or storage.",
        " - Firewall profiles are never disabled automatically; only specific required rules are enabled.",
        " - SMB1 is never enabled; Everyone + Full Control shares are refused.",
        " - Discovery scans only private local subnets, hard-capped at /22.",
        " - Version is sourced from version.yml via the workspace Cargo version.",
    ] {
        lines.push(Line::from(Span::styled(line.to_string(), theme::dim())));
    }
    frame.render_widget(
        Paragraph::new(lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" About Nanaininai ")),
        area,
    );
}
