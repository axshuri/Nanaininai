//! IP Planner: editable LAN profiles and allocation plans.

use nanaininai_core::models::LanProfile;
use nanaininai_core::network::{AllocationPlan, IpPlanner};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::App;
use crate::components::{field_line, TextField};
use crate::theme;

pub const PROFILE_FIELDS: [&str; 10] = [
    "Name",
    "Network CIDR",
    "Gateway",
    "Start IP",
    "PC count",
    "Name prefix",
    "Name padding",
    "Reserved IPs",
    "Preferred DNS",
    "Alternate DNS",
];

pub struct PlannerState {
    pub loading: bool,
    pub error: Option<String>,
    pub profiles: Vec<LanProfile>,
    pub selected: usize,
    pub plan: Option<AllocationPlan>,
    pub editing: bool,
    pub field_idx: usize,
    pub fields: Vec<TextField>,
}

impl Default for PlannerState {
    fn default() -> Self {
        Self {
            loading: false,
            error: None,
            profiles: Vec::new(),
            selected: 0,
            plan: None,
            editing: false,
            field_idx: 0,
            fields: vec![TextField::default(); 10],
        }
    }
}

impl PlannerState {
    fn fill_fields(&mut self, profile: &LanProfile) {
        self.fields[0].set(profile.name.clone());
        self.fields[1].set(profile.network_cidr.clone());
        self.fields[2].set(profile.gateway.clone());
        self.fields[3].set(profile.start_ip.clone());
        self.fields[4].set(profile.pc_count.to_string());
        self.fields[5].set(profile.name_prefix.clone());
        self.fields[6].set(profile.name_padding.to_string());
        self.fields[7].set(profile.reserved_ips.join(", "));
        self.fields[8].set(profile.preferred_dns.clone().unwrap_or_default());
        self.fields[9].set(profile.alternate_dns.clone().unwrap_or_default());
    }

    /// Enter edit mode and load the selected profile into the fields.
    pub fn begin_edit(&mut self) {
        if self.selected >= self.profiles.len() {
            self.profiles.sort_by(|a, b| a.name.cmp(&b.name));
        }
        match self.profiles.get(self.selected).cloned() {
            Some(profile) => {
                self.fill_fields(&profile);
                self.editing = true;
                self.field_idx = 0;
                self.error = None;
            }
            None => {
                self.editing = false;
            }
        }
    }

    /// Converts the edit fields into a profile; validates numeric fields.
    pub fn build_profile(&self) -> Result<LanProfile, String> {
        let name = self.fields[0].value.trim().to_string();
        if name.is_empty() {
            return Err("Profile name must not be empty.".to_string());
        }
        let pc_count: i32 = self.fields[4]
            .value
            .trim()
            .parse()
            .map_err(|_| "PC count must be a whole number between 1 and 1000.".to_string())?;
        if !(1..=1000).contains(&pc_count) {
            return Err("PC count must be between 1 and 1000.".to_string());
        }
        let name_padding: i32 = self.fields[6]
            .value
            .trim()
            .parse()
            .map_err(|_| "Name padding must be a whole number between 1 and 6.".to_string())?;
        if !(1..=6).contains(&name_padding) {
            return Err("Name padding must be between 1 and 6.".to_string());
        }
        let reserved: Vec<String> = self.fields[7]
            .value
            .split([',', ';', ' '])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        let optional = |idx: usize| {
            let v = self.fields[idx].value.trim().to_string();
            if v.is_empty() {
                None
            } else {
                Some(v)
            }
        };
        Ok(LanProfile {
            name,
            network_cidr: self.fields[1].value.trim().to_string(),
            gateway: self.fields[2].value.trim().to_string(),
            start_ip: self.fields[3].value.trim().to_string(),
            pc_count,
            name_prefix: self.fields[5].value.trim().to_string(),
            name_padding,
            reserved_ips: reserved,
            preferred_dns: optional(8),
            alternate_dns: optional(9),
        })
    }
}

pub fn render(frame: &mut Frame, area: Rect, app: &App) {
    let st = &app.planner;
    let [left, right] =
        Layout::horizontal([Constraint::Percentage(36), Constraint::Percentage(64)]).areas(area);

    // Profile list
    let mut list_lines: Vec<Line> = Vec::new();
    if st.profiles.is_empty() {
        list_lines.push(Line::from(Span::styled(
            " No profiles. Press [n] to create one.",
            theme::dim(),
        )));
    }
    for (i, p) in st.profiles.iter().enumerate() {
        let text = format!(
            " {} {:<20} {} ({} PCs)",
            if i == st.selected { ">" } else { " " },
            p.name,
            p.network_cidr,
            p.pc_count
        );
        let style = if i == st.selected {
            theme::selected()
        } else {
            theme::base()
        };
        list_lines.push(Line::from(Span::styled(text, style)));
    }
    list_lines.push(Line::from(""));
    list_lines.push(Line::from(Span::styled(
        " Enter plan  e edit  n new  s save  x delete",
        theme::dim(),
    )));
    frame.render_widget(
        Paragraph::new(list_lines).block(Block::bordered().title(" LAN Profiles ")),
        left,
    );

    let [fields_area, plan_area] =
        Layout::vertical([Constraint::Length(13), Constraint::Min(5)]).areas(right);

    // Field editor / read-only profile summary
    let mut field_lines: Vec<Line> = Vec::new();
    if st.editing {
        field_lines.push(Line::from(Span::styled(
            " EDIT MODE - Up/Down selects a field, type to edit, Enter/Esc to finish",
            theme::warn(),
        )));
        for (i, label) in PROFILE_FIELDS.iter().enumerate() {
            let focused = st.field_idx == i;
            let mut line = field_line(label, &st.fields[i], focused, true);
            let mut spans = vec![Span::styled(
                if focused { ">" } else { " " },
                theme::title(),
            )];
            spans.extend(line.spans.iter().cloned());
            line = Line::from(spans);
            field_lines.push(line);
        }
    } else {
        match st.profiles.get(st.selected) {
            Some(p) => {
                let rows = [
                    ("Name", p.name.clone()),
                    ("Network CIDR", p.network_cidr.clone()),
                    ("Gateway", p.gateway.clone()),
                    ("Start IP", p.start_ip.clone()),
                    ("PC count", p.pc_count.to_string()),
                    ("Name prefix", p.name_prefix.clone()),
                    ("Name padding", p.name_padding.to_string()),
                    ("Reserved IPs", p.reserved_ips.join(", ")),
                    (
                        "Preferred DNS",
                        p.preferred_dns.clone().unwrap_or_else(|| "-".into()),
                    ),
                    (
                        "Alternate DNS",
                        p.alternate_dns.clone().unwrap_or_else(|| "-".into()),
                    ),
                ];
                for (label, value) in rows {
                    field_lines.push(Line::from(vec![
                        Span::styled(format!(" {label:<15}: "), theme::dim()),
                        Span::raw(value),
                    ]));
                }
            }
            None => field_lines.push(Line::from(Span::styled(
                " No profile selected.",
                theme::dim(),
            ))),
        }
    }
    if let Some(error) = &st.error {
        field_lines.push(Line::from(Span::styled(format!(" {error}"), theme::fail())));
    }
    frame.render_widget(
        Paragraph::new(field_lines)
            .wrap(Wrap { trim: false })
            .block(
                Block::bordered()
                    .title(" Profile Editor ")
                    .border_style(theme::border(st.editing)),
            ),
        fields_area,
    );

    // Allocation plan
    let mut plan_lines: Vec<Line> = Vec::new();
    match &st.plan {
        Some(plan) => {
            if st.editing {
                plan_lines.push(Line::from(Span::styled(
                    " Showing the last planned profile. Leave edit mode and press [s] or [p] to plan the edited values.",
                    theme::dim(),
                )));
                plan_lines.push(Line::from(""));
            }
            for line in plan.render_report().lines() {
                let style = if line.contains("ERROR") || line.starts_with("[FAIL]") {
                    theme::fail()
                } else if line.starts_with("[WARN]") || line.contains("WARNING") {
                    theme::warn()
                } else {
                    theme::base()
                };
                plan_lines.push(Line::from(Span::styled(line.to_string(), style)));
            }
        }
        None => plan_lines.push(Line::from(Span::styled(
            " Press [Enter] or [p] to plan the selected profile.",
            theme::dim(),
        ))),
    }
    frame.render_widget(
        Paragraph::new(plan_lines)
            .wrap(Wrap { trim: false })
            .block(Block::bordered().title(" Allocation Report ")),
        plan_area,
    );
}

/// Plans a profile directly (used by tests of the planner screen state helpers).
pub fn plan_profile(profile: &LanProfile) -> AllocationPlan {
    IpPlanner::plan_profile(profile)
}
