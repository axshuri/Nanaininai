//! CLI command implementations shared with the TUI through the services layer.

pub mod inspect;
pub mod network;
pub mod operations;

use std::io::{IsTerminal, Write};
use std::sync::Arc;

use nanaininai_services::AgentContext;

use crate::arguments::{Cli, Command};

/// Choice offered when a task needs Administrator privileges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ElevationMenu {
    Restart,
    Continue,
    Cancel,
}

/// Interaction callbacks used by CLI commands (overridable in tests).
pub trait Prompter {
    /// Ask a yes/no question. Non-interactive input never auto-confirms.
    fn confirm(&self, prompt: &str) -> bool;
    /// Offer [R] Restart as Administrator / [C] Continue / [Q] Cancel.
    fn choose_elevation(&self, prompt: &str) -> ElevationMenu;
    /// Read one line of input.
    fn read_line(&self, prompt: &str) -> Option<String>;
}

/// Console-backed prompter. Never auto-confirms when not attached to a terminal.
pub struct ConsolePrompter;

impl Prompter for ConsolePrompter {
    fn confirm(&self, prompt: &str) -> bool {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return false;
        }
        print!("{prompt}");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return false;
        }
        let answer = line.trim().to_lowercase();
        let yes = answer == "y" || answer == "yes";
        println!("{}", if yes { "Y" } else { "N" });
        yes
    }

    fn choose_elevation(&self, prompt: &str) -> ElevationMenu {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return ElevationMenu::Cancel;
        }
        print!("{prompt}");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return ElevationMenu::Cancel;
        }
        match line.trim().to_uppercase().as_str() {
            "R" => ElevationMenu::Restart,
            "C" => ElevationMenu::Continue,
            _ => ElevationMenu::Cancel,
        }
    }

    fn read_line(&self, prompt: &str) -> Option<String> {
        if !std::io::stdin().is_terminal() {
            return None;
        }
        print!("{prompt}");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        std::io::stdin().read_line(&mut line).ok()?;
        Some(line.trim().to_string())
    }
}

/// Prompter that always confirms (used only by tests for non-destructive paths).
#[allow(dead_code)]
pub struct AlwaysConfirmPrompter;

impl Prompter for AlwaysConfirmPrompter {
    fn confirm(&self, _prompt: &str) -> bool {
        true
    }
    fn choose_elevation(&self, _prompt: &str) -> ElevationMenu {
        ElevationMenu::Continue
    }
    fn read_line(&self, _prompt: &str) -> Option<String> {
        None
    }
}

/// Prompter that never confirms and returns no input.
#[allow(dead_code)]
pub struct NeverPrompter;

impl Prompter for NeverPrompter {
    fn confirm(&self, _prompt: &str) -> bool {
        false
    }
    fn choose_elevation(&self, _prompt: &str) -> ElevationMenu {
        ElevationMenu::Cancel
    }
    fn read_line(&self, _prompt: &str) -> Option<String> {
        None
    }
}

/// Dispatches a parsed CLI command against the shared application context.
pub fn run(
    cli: &Cli,
    ctx: &Arc<AgentContext>,
    prompter: &dyn Prompter,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> i32 {
    let dry_run = cli.dry_run;
    let result = match &cli.command {
        None => {
            let _ = writeln!(
                err,
                "No command supplied. Run lanagent with no arguments to open the interactive TUI."
            );
            1
        }
        Some(Command::Scan { cidr }) => inspect::scan(ctx, cidr.as_deref(), out, err),
        Some(Command::Diagnose) => inspect::diagnose(ctx, out),
        Some(Command::Health) => inspect::health(ctx, out),
        Some(Command::Checklan { cidr }) => inspect::checklan(ctx, cidr.as_deref(), out),
        Some(Command::Plan { profile }) => inspect::plan(ctx, profile.as_deref(), out, err),
        Some(Command::Logs { level, limit }) => {
            inspect::logs(ctx, level.as_deref(), *limit, out, err)
        }
        Some(Command::Network { cmd }) => network::run(ctx, cmd, dry_run, prompter, out, err),
        Some(Command::Prepare) => operations::prepare(ctx, dry_run, prompter, out, err),
        Some(Command::Firewall { cmd }) => {
            operations::firewall(ctx, cmd, dry_run, prompter, out, err)
        }
        Some(Command::Smb { cmd }) => operations::smb(ctx, cmd, out),
        Some(Command::Shares { cmd }) => operations::shares(ctx, cmd, prompter, out, err),
        Some(Command::Drive { cmd }) => operations::drive(ctx, cmd, out),
        Some(Command::Menu) => operations::menu(ctx, prompter, out, err),
    };
    result
}

/// Writes an operation result to the output stream.
pub fn print_result(result: &nanaininai_core::models::OperationResult, out: &mut dyn Write) {
    let _ = writeln!(
        out,
        "{} {}",
        if result.success { "[OK]" } else { "[FAIL]" },
        result.message
    );
    if let Some(details) = result.details.as_deref().filter(|d| !d.is_empty()) {
        let _ = writeln!(out, "{details}");
    }
}
