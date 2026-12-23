//! Command-line argument definitions (clap).
//!
//! The command families and argument semantics mirror the original C# CLI:
//! `lanagent <command> [options]`, with `--dry-run` accepted on every
//! configuration-changing command.

use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "lanagent",
    about = "Nanaininai - Windows LAN Networking Automation Agent",
    disable_version_flag = true,
    arg_required_else_help = false
)]
pub struct Cli {
    /// Preview changes without applying them
    #[arg(long, global = true)]
    pub dry_run: bool,

    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Discover devices on the local subnet (hard-capped at /22)
    Scan {
        /// Explicit local subnet in CIDR notation (e.g. 192.168.10.0/24)
        cidr: Option<String>,
    },
    /// Run the 11-test diagnostic battery
    Diagnose,
    /// Show the LAN health score
    Health,
    /// Run the "Prepare this PC" pipeline: SCAN -> DIAGNOSE -> PLAN -> CONFIRM -> APPLY -> VERIFY -> REPORT
    Prepare,
    /// Generate a full LAN report (discovery, SMB checks, conflicts, health)
    #[command(alias = "check-lan")]
    Checklan {
        /// Explicit local subnet in CIDR notation
        cidr: Option<String>,
    },
    /// Show the IP allocation plan for an editable LAN profile (default: first profile)
    Plan {
        /// Profile name (default: first configured profile, e.g. SCHOOL-18-PC)
        #[arg(long)]
        profile: Option<String>,
    },
    /// IPv4 configuration: show, validate, apply, rollback
    Network {
        #[command(subcommand)]
        cmd: NetworkCmd,
    },
    /// Windows Firewall: status, enable one rule, or the explicit all-profiles master switch
    Firewall {
        #[command(subcommand)]
        cmd: FirewallCmd,
    },
    /// SMB client/server status
    Smb {
        #[command(subcommand)]
        cmd: SmbCmd,
    },
    /// List SMB shares, or test a remote share
    #[command(alias = "share")]
    Shares {
        #[command(subcommand)]
        cmd: SharesCmd,
    },
    /// Mapped network drives
    #[command(alias = "drives")]
    Drive {
        #[command(subcommand)]
        cmd: DriveCmd,
    },
    /// Show recent structured log entries
    Logs {
        /// Minimum level: info, warn, error, all
        #[arg(long)]
        level: Option<String>,
        /// Maximum number of entries to show (default 100)
        #[arg(long)]
        limit: Option<usize>,
    },
    /// Interactive limited-mode administrator menu
    Menu,
}

#[derive(Debug, Subcommand)]
pub enum NetworkCmd {
    /// Show IP configuration for every adapter
    Show,
    /// Validate a static IPv4 configuration without applying it
    Validate {
        /// <ip>/<prefix-or-mask>, e.g. 192.168.10.10/24
        spec: String,
        /// Default gateway
        gateway: Option<String>,
        /// Preferred DNS server
        dns: Option<String>,
        /// Alternate DNS server
        alt_dns: Option<String>,
    },
    /// Validate, preview and apply a static IPv4 configuration (use --dry-run to preview only)
    Apply {
        /// <ip>/<prefix-or-mask>, e.g. 192.168.10.10/24
        spec: String,
        /// Default gateway
        gateway: Option<String>,
        /// Preferred DNS server
        dns: Option<String>,
        /// Alternate DNS server
        alt_dns: Option<String>,
    },
    /// Show the last saved rollback snapshot (or the current configuration)
    Rollback,
}

#[derive(Debug, Subcommand)]
pub enum FirewallCmd {
    /// Show firewall profiles and required LAN rule status
    Status,
    /// Enable one specific required rule (ICMP Echo, SMB-In, Network Discovery)
    Enable {
        /// Rule name (as shown by `firewall status`)
        #[arg(required = true, num_args = 1..)]
        rule: Vec<String>,
    },
    /// Turn all firewall profiles ON (explicit master switch)
    On,
    /// Turn all firewall profiles OFF (explicit master switch; requires confirmation)
    Off,
}

#[derive(Debug, Subcommand)]
pub enum SmbCmd {
    /// Show SMB client/server status
    Status,
}

#[derive(Debug, Subcommand)]
pub enum SharesCmd {
    /// List SMB shares with share and NTFS permissions shown separately
    List,
    /// Test a remote share (read, and optionally write)
    Test {
        /// UNC path, e.g. \\192.168.10.10\SchoolShare
        target: String,
        /// Also test write access (creates and removes a probe file)
        #[arg(long)]
        write: bool,
    },
}

#[derive(Debug, Subcommand)]
pub enum DriveCmd {
    /// List mapped network drives
    List,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_original_command_families() {
        let cli = Cli::try_parse_from([
            "lanagent",
            "network",
            "validate",
            "192.168.10.10/24",
            "192.168.10.1",
            "192.168.10.1",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Network {
                cmd: NetworkCmd::Validate { .. }
            })
        ));
        let cli =
            Cli::try_parse_from(["lanagent", "share", "test", r"\\host\share", "--write"]).unwrap();
        assert!(!cli.dry_run);
        assert!(matches!(
            cli.command,
            Some(Command::Shares {
                cmd: SharesCmd::Test { write: true, .. }
            })
        ));
        let cli = Cli::try_parse_from(["lanagent", "prepare", "--dry-run"]).unwrap();
        assert!(cli.dry_run);
        assert!(matches!(cli.command, Some(Command::Prepare)));
        let cli = Cli::try_parse_from(["lanagent", "drive", "list"]).unwrap();
        assert!(matches!(
            cli.command,
            Some(Command::Drive {
                cmd: DriveCmd::List
            })
        ));
        let cli = Cli::try_parse_from(["lanagent"]).unwrap();
        assert!(cli.command.is_none());
    }
}
