//! Dashboard: live system, adapter, health and active issues.

use nanaininai_core::models::{
    DiagnosticResult, DiagnosticStatus, HealthReport, IpConfig, SystemInfo,
};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::theme;

#[derive(Default)]
pub struct DashboardState {
    pub loading: bool,
    pub error: Option<String>,
    pub system: Option<SystemInfo>,
    pub ip: Option<IpConfig>,
    pub health: Option<HealthReport>,
    pub diagnostics: Vec<DiagnosticResult>,
    pub loaded_once: bool,
}

fn kv(label: &str, value: impl Into<String>) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {label:<17}: "), theme::dim()),
        Span::raw(value.into()),
    ])
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.dashboard;
    if st.system.is_none() {
        let text = if st.loading {
            "RUNNING live system, network and health inspection...".to_string()
        } else if let Some(e) = &st.error {
            format!("ERROR: {e}")
        } else {
            "No data loaded yet. Press F5 to refresh.".to_string()
        };
        let style = if st.loading {
            theme::running()
        } else if st.error.is_some() {
            theme::fail()
        } else {
            theme::dim()
        };
        let para = Paragraph::new(Line::from(Span::styled(text, style)))
            .block(Block::bordered().title(" Dashboard "));
        frame.render_widget(para, area);
        return;
    }

    let [top, bottom] = Layout::vertical([Constraint::Length(12), Constraint::Min(0)]).areas(area);
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(54), Constraint::Percentage(46)]).areas(top);

    let sys = st.system.as_ref().unwrap();
    let mut sys_lines = vec![
        kv("Computer name", sys.computer_name.clone()),
        kv(
            "Windows",
            format!("{} {}", sys.windows_version, sys.edition),
        ),
        kv("Build", sys.build.clone()),
        kv("User", sys.current_user.clone()),
        kv(
            "Administrator",
            if sys.is_elevated {
                "YES (ADMIN)"
            } else {
                "NO (LIMITED)"
            },
        ),
        kv(
            "Operating mode",
            if sys.is_elevated {
                "ADMIN - configuration changes allowed (with confirmation)"
            } else {
                "LIMITED - read-only diagnostics, inspection, planning and previews"
            },
        ),
        kv(
            "Workgroup",
            format!(
                "{} ({})",
                sys.workgroup,
                if sys.is_domain_joined {
                    "domain-joined"
                } else {
                    "workgroup"
                }
            ),
        ),
        kv("Platform", sys.os_platform.clone()),
        kv("Agent platform", app.ctx.platform.name.clone()),
    ];
    if let Some(health) = &st.health {
        sys_lines.push(Line::from(vec![
            Span::styled(" LAN health       : ", theme::dim()),
            Span::styled(
                format!("{} / 100", health.score),
                theme::health_style(health.score),
            ),
        ]));
    }
    if let Some(error) = &st.error {
        sys_lines.push(Line::from(Span::styled(
            format!(" ERROR: {error}"),
            theme::fail(),
        )));
    }
    frame.render_widget(
        Paragraph::new(sys_lines).block(Block::bordered().title(" System ")),
        left,
    );

    let adapter = sys
        .primary_adapter()
        .or_else(|| sys.adapters.iter().find(|a| a.ipv4.is_some()));
    let mut net_lines: Vec<Line> = Vec::new();
    match adapter {
        Some(a) => {
            net_lines.push(kv("Adapter", a.name.clone()));
            net_lines.push(kv("Adapter status", a.status.clone()));
            net_lines.push(kv("MAC", a.mac.clone()));
            net_lines.push(kv(
                "IPv4",
                match &a.ipv4 {
                    Some(ip) => match a.prefix_length {
                        Some(p) => format!("{ip}/{p}"),
                        None => ip.clone(),
                    },
                    None => "-".to_string(),
                },
            ));
            net_lines.push(kv("Mode", if a.dhcp_enabled { "DHCP" } else { "Static" }));
            net_lines.push(kv(
                "Gateway",
                a.gateway.clone().unwrap_or_else(|| "-".into()),
            ));
            net_lines.push(kv(
                "DNS servers",
                if a.dns_servers.is_empty() {
                    "-".to_string()
                } else {
                    a.dns_servers.join(", ")
                },
            ));
            net_lines.push(kv(
                "Network profile",
                a.network_category
                    .clone()
                    .unwrap_or_else(|| "Unknown".into()),
            ));
            if let Some(ip) = &st.ip {
                net_lines.push(kv("Config summary", ip.summary()));
            }
            if let Some(health) = &st.health {
                if health.score >= 90 {
                    net_lines.push(Line::from(Span::styled(
                        " LAN status: healthy",
                        theme::pass(),
                    )));
                } else if health.score >= 70 {
                    net_lines.push(Line::from(Span::styled(
                        " LAN status: needs attention",
                        theme::warn(),
                    )));
                } else {
                    net_lines.push(Line::from(Span::styled(
                        " LAN status: unhealthy",
                        theme::fail(),
                    )));
                }
            }
        }
        None => {
            net_lines.push(Line::from(Span::styled(
                " No active adapter with an IPv4 address was found.",
                theme::warn(),
            )));
        }
    }
    frame.render_widget(
        Paragraph::new(net_lines).block(Block::bordered().title(" Network ")),
        right,
    );

    let mut issue_lines: Vec<Line> = Vec::new();
    for d in st
        .diagnostics
        .iter()
        .filter(|d| matches!(d.status, DiagnosticStatus::Warn | DiagnosticStatus::Fail))
    {
        let style = theme::status_style(d.status);
        issue_lines.push(Line::from(vec![
            Span::styled(format!(" {} ", d.symbol()), style),
            Span::styled(d.title.clone(), style),
            Span::raw("  "),
            Span::raw(d.message.clone()),
        ]));
        if let Some(action) = &d.recommended_action {
            issue_lines.push(Line::from(Span::styled(
                format!("      -> {action}"),
                theme::dim(),
            )));
        }
    }
    if let Some(health) = &st.health {
        let deductions: Vec<&nanaininai_core::models::HealthItem> = health.deductions().collect();
        if !deductions.is_empty() {
            issue_lines.push(Line::from(""));
            issue_lines.push(Line::from(Span::styled(
                " Health deductions:",
                theme::dim(),
            )));
            for item in deductions {
                issue_lines.push(Line::from(Span::styled(
                    format!(
                        "   -{:<2} {:<22} {}",
                        item.deduction, item.name, item.reason
                    ),
                    theme::dim(),
                )));
            }
        }
    }
    if issue_lines.is_empty() {
        issue_lines.push(Line::from(Span::styled(
            " No active warnings or failures.",
            theme::pass(),
        )));
    }
    frame.render_widget(
        Paragraph::new(issue_lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Warnings & Active Issues ")),
        bottom,
    );
}
