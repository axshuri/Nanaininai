//! Screen registry: 13 functional screens, each backed by the services layer.

pub mod about;
pub mod checklan;
pub mod dashboard;
pub mod diagnostics;
pub mod discovery;
pub mod drives;
pub mod firewall;
pub mod logs;
pub mod naming;
pub mod network;
pub mod planner;
pub mod settings;
pub mod smb;

use ratatui::layout::Rect;
use ratatui::Frame;

use crate::app::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenId {
    Dashboard,
    Network,
    Planner,
    Discovery,
    Diagnostics,
    CheckLan,
    Smb,
    Firewall,
    Drives,
    Naming,
    Logs,
    Settings,
    About,
}

impl ScreenId {
    pub const ALL: [ScreenId; 13] = [
        ScreenId::Dashboard,
        ScreenId::Network,
        ScreenId::Planner,
        ScreenId::Discovery,
        ScreenId::Diagnostics,
        ScreenId::CheckLan,
        ScreenId::Smb,
        ScreenId::Firewall,
        ScreenId::Drives,
        ScreenId::Naming,
        ScreenId::Logs,
        ScreenId::Settings,
        ScreenId::About,
    ];

    pub fn title(self) -> &'static str {
        match self {
            ScreenId::Dashboard => "Dashboard",
            ScreenId::Network => "Network Config",
            ScreenId::Planner => "IP Planner",
            ScreenId::Discovery => "Discovery",
            ScreenId::Diagnostics => "Diagnostics",
            ScreenId::CheckLan => "Check LAN",
            ScreenId::Smb => "SMB / Shares",
            ScreenId::Firewall => "Firewall",
            ScreenId::Drives => "Network Drives",
            ScreenId::Naming => "Computer Naming",
            ScreenId::Logs => "Logs",
            ScreenId::Settings => "Settings",
            ScreenId::About => "About",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            ScreenId::Dashboard => "Live system, network and LAN health overview",
            ScreenId::Network => "Inspect, validate, preview and apply IPv4 configuration",
            ScreenId::Planner => "Editable LAN profiles and static IP allocation plans",
            ScreenId::Discovery => "Local-subnet scan (ICMP + SMB), hostnames and MAC addresses",
            ScreenId::Diagnostics => "11-test diagnostic battery with explanations and fixes",
            ScreenId::CheckLan => "Full LAN report: devices, SMB availability, conflicts, health",
            ScreenId::Smb => {
                "SMB status, shares with share and NTFS permissions, remote share tests"
            }
            ScreenId::Firewall => "Profile status and specific required rules only",
            ScreenId::Drives => "Mapped network drives via WNet APIs",
            ScreenId::Naming => "Computer name, workgroup inspection and rename",
            ScreenId::Logs => "Structured JSONL log entries",
            ScreenId::Settings => "TUI preferences and file locations",
            ScreenId::About => "Version, build metadata and safety summary",
        }
    }

    /// Context-sensitive help shown with `?`.
    pub fn help(self) -> &'static str {
        match self {
            ScreenId::Dashboard => {
                "DASHBOARD - live system information\n\n\
F5 / r   Refresh system info, diagnostics and health score\n\
The dashboard always reads live data from the Windows platform layer.\n\
Health deductions are listed with their reasons.\n\n\
Safety: read-only. Works in LIMITED mode."
            }
            ScreenId::Network => {
                "NETWORK CONFIGURATION\n\n\
Up / Down      Move focus: adapter selector, 5 fields, Mode, Validate, Preview, Apply, Dry run, Rollback\n\
Enter          On a field: start/stop editing (type to change; Enter/Esc finishes)\n\
               On the adapter row: load the selected adapter's current values\n\
               On Mode: toggle Static / DHCP\n\
               On the action rows: run that action\n\
Left / Right   On the adapter row: select adapter; on Mode: toggle\n\
[f] Load selected adapter values   [m] Toggle Static/DHCP\n\
[v] Validate (no changes)          [p] Preview the operation plan\n\
[a] Apply (validate -> preview -> confirm -> apply -> verify)\n\
[d] Dry run: runs the apply path with dry-run flag only (no changes)\n\
[r] Show the rollback snapshot for the selected adapter\n\n\
Static fields: IPv4 address, prefix (or mask), gateway, DNS, alternate DNS.\n\
Safety: manual validate -> preview -> explicit confirm -> apply -> verify."
            }
            ScreenId::Planner => {
                "IP PLANNER\n\n\
Up / Down      Select profile (normal mode) or move between fields (edit mode)\n\
[p] / Enter    Plan the selected profile and show the allocation report\n\
[e]            Edit the selected profile's fields\n\
[n]            Create a new profile (copy of the selected one)\n\
[s]            Save the edited profile (asks for confirmation)\n\
[x]            Delete the selected profile (asks for confirmation)\n\
Esc            Leave edit mode\n\n\
Fields: name, network CIDR, gateway, start IP, PC count, name prefix,\n\
name padding, reserved IPs (comma separated), preferred/alternate DNS.\n\
Changes are validated before saving; duplicates, gateway and subnet\n\
conflicts are rejected by the planner."
            }
            ScreenId::Discovery => {
                "NETWORK DISCOVERY\n\n\
Up / Down      Select device\n\
[c]            Edit the target subnet (CIDR); Enter saves and starts the scan\n\
[s]            Scan the subnet (ICMP ping + ARP/MAC + hostname + SMB)\n\
Esc            Stop editing the subnet field\n\n\
Hard limits: only private local subnets are accepted and the network is\n\
clamped to /22 (1022 hosts maximum). Public or remote networks are refused.\n\
A device answering TCP (SMB) but not ICMP is shown as TCP-ONLY, not OFFLINE."
            }
            ScreenId::Diagnostics => {
                "DIAGNOSTICS\n\n\
Up / Down      Select a test\n\
F5 / r         Re-run the full 11-test diagnostic battery\n\
[f]            Apply the recommended fix for the selected test (confirmation required)\n\
[d]            Dry run of the recommended fix (no changes are made)\n\n\
Tests: adapter, link, IPv4, subnet, gateway, DNS, connectivity, firewall,\n\
firewall profiles, sharing, SMB, network profile.\n\
Each test shows PASS/WARN/FAIL/SKIPPED with explanation, details, action."
            }
            ScreenId::CheckLan => {
                "CHECK LAN\n\n\
Up / Down      Scroll report\n\
PageUp/PageDown Scroll one page\n\
[r]            Run the full LAN check (discover, SMB, conflicts, gateway, health)\n\
[s]            Save the report to a text file\n\n\
The scan is limited to the local private subnet detected from the primary\n\
adapter (clamped to /22)."
            }
            ScreenId::Smb => {
                "SMB MANAGEMENT / SHARES\n\n\
Up / Down      Select a share\n\
F5 / r         Reload SMB status and shares\n\
[e]            Enable File and Printer Sharing (Server service + SMB2 + rules)\n\
[n]            New share form: type in fields, Up/Down moves between fields,\n\
               Left/Right on Access level cycles Read/Change/Full,\n\
               Enter reviews the plan and asks for confirmation, Esc cancels\n\
[x]            Remove the selected share (confirmation required)\n\
[t]            Test a remote share: type UNC path; Tab toggles Read / Read+Write;\n\
               Enter runs the test, Esc cancels\n\n\
Share permissions and NTFS permissions are always shown separately.\n\
SMB1 is never enabled. Everyone + Full Control is refused by the service."
            }
            ScreenId::Firewall => {
                "FIREWALL\n\n\
Up / Down      Select a required rule\n\
F5 / r         Reload profiles and required rules\n\
[e]            Enable the selected rule (confirmation required)\n\
[d]            Dry run: preview enabling the selected rule\n\
[m]            Master switch: turn ALL profiles on or off (explicit confirmation)\n\n\
Profiles are never disabled automatically, and Prepare-PC never turns the\n\
firewall off. Only the specific selected rule can be enabled."
            }
            ScreenId::Drives => {
                "NETWORK DRIVES\n\n\
Up / Down      Select a mapped drive\n\
F5 / r         Reload mapped drives\n\
[m]            Map a new drive form: Up/Down moves between Drive letter,\n\
               Remote path and Persistent; type to edit; Enter on a text row maps\n\
               the drive after confirmation; Enter/Left/Right on Persistent toggles;\n\
               Esc cancels\n\
[x]            Disconnect the selected drive (confirmation required)\n\n\
Mappings use WNet APIs with the current Windows credentials; no credentials\n\
are ever typed into command lines or written to logs."
            }
            ScreenId::Naming => {
                "COMPUTER NAMING\n\n\
[e]            Edit the new computer name (type; Enter validates and reviews)\n\
[a]            Apply the rename (validated, confirmation, restart required)\n\
Esc            Cancel editing\n\n\
Workgroup/domain membership is inspected only. Nanaininai never changes the\n\
workgroup automatically."
            }
            ScreenId::Logs => {
                "LOGS\n\n\
Up / Down      Scroll\n\
PageUp/PageDown Scroll one page\n\
[l]            Cycle level filter: All -> Info -> Warn -> Error\n\
F5 / r         Reload entries from the active log file\n\n\
Logs are JSONL with ts, level, op, target, old, new, result, error,\n\
confirmed, dryRun. Credential-like values are scrubbed before writing."
            }
            ScreenId::Settings => {
                "SETTINGS\n\n\
Up / Down      Select a setting\n\
Enter / Space  Toggle or cycle the selected setting\n\
Left / Right   Change the value\n\n\
Settings take effect immediately in the TUI (scan timeout, automatic\n\
screen loading, log level filter). File locations are shown read-only."
            }
            ScreenId::About => {
                "ABOUT\n\n\
Application name, version (from version.yml), build profile, build date,\n\
git commit, target architecture and the safety model summary.\n\
No keys besides global navigation."
            }
        }
    }
}

/// One-line key hint shown in the footer for the active screen.
pub fn hints(id: ScreenId) -> &'static str {
    match id {
        ScreenId::Dashboard => "F5 refresh",
        ScreenId::Network => "Up/Down focus  Enter edit/run  f fill  m mode  v validate  p preview  a apply  d dry-run  r rollback",
        ScreenId::Planner => "Up/Down select  Enter plan  e edit  n new  s save  x delete",
        ScreenId::Discovery => "c cidr  s scan  Up/Down select",
        ScreenId::Diagnostics => "Up/Down select  r run  f fix  d dry-run fix",
        ScreenId::CheckLan => "r run  s save report  Up/Down scroll",
        ScreenId::Smb => "Up/Down select  r reload  e enable sharing  n new  x remove  t test remote  Tab toggles test write",
        ScreenId::Firewall => "Up/Down select  e enable rule  d dry-run  m master switch on/off  r reload",
        ScreenId::Drives => "Up/Down select  m map (Enter maps)  x disconnect  r reload",
        ScreenId::Naming => "e edit name  a apply rename",
        ScreenId::Logs => "Up/Down scroll  l level filter  r reload",
        ScreenId::Settings => "Up/Down select  Enter toggle  Left/Right change",
        ScreenId::About => "",
    }
}

pub fn render_screen(id: ScreenId, frame: &mut Frame, area: Rect, app: &App) {
    match id {
        ScreenId::Dashboard => dashboard::render(frame, area, app),
        ScreenId::Network => network::render(frame, area, app),
        ScreenId::Planner => planner::render(frame, area, app),
        ScreenId::Discovery => discovery::render(frame, area, app),
        ScreenId::Diagnostics => diagnostics::render(frame, area, app),
        ScreenId::CheckLan => checklan::render(frame, area, app),
        ScreenId::Smb => smb::render(frame, area, app),
        ScreenId::Firewall => firewall::render(frame, area, app),
        ScreenId::Drives => drives::render(frame, area, app),
        ScreenId::Naming => naming::render(frame, area, app),
        ScreenId::Logs => logs::render(frame, area, app),
        ScreenId::Settings => settings::render(frame, area, app),
        ScreenId::About => about::render(frame, area, app),
    }
}
