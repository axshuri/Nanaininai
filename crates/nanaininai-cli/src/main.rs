//! `lanagent.exe` - entry point for the CLI and the interactive TUI.

use std::io::Write;
use std::process::ExitCode;
use std::sync::Arc;

use clap::Parser;
use nanaininai_core::logging::{LogService, LogSink};
use nanaininai_core::version;
use nanaininai_services::AgentContext;

use nanaininai_cli::arguments::Cli;
use nanaininai_cli::commands::{self, ConsolePrompter, Prompter};

fn build_context() -> Arc<AgentContext> {
    let log: Arc<dyn LogSink> = Arc::new(LogService::new(None));
    let bundle = nanaininai_services::Platform::bundle(log.clone());
    finish_context(bundle, log)
}

#[cfg(windows)]
fn native_bundle(log: Arc<dyn LogSink>) -> nanaininai_services::PlatformBundle {
    nanaininai_windows::WindowsPlatform::bundle(log)
}

fn finish_context(
    bundle: nanaininai_services::PlatformBundle,
    log: Arc<dyn LogSink>,
) -> Arc<AgentContext> {
    let ctx = AgentContext::new(bundle, log.clone());
    let exe = std::env::current_exe()
        .ok()
        .map(|p| p.to_string_lossy().to_string());
    log.info(
        "agent.start",
        exe.as_deref(),
        Some(&format!(
            "elevated={} os={} platform={}",
            ctx.is_elevated(),
            if cfg!(windows) {
                "Windows"
            } else {
                std::env::consts::OS
            },
            ctx.platform.name
        )),
    );
    ctx
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();

    // Preserve the original `lanagent --version` output contract.
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("{}", version::version_banner());
        return ExitCode::SUCCESS;
    }

    let parse_args = {
        let mut v = vec!["lanagent".to_string()];
        v.extend(args.iter().cloned());
        v
    };
    let cli = match Cli::try_parse_from(&parse_args) {
        Ok(c) => c,
        Err(e) => {
            // clap prints help/version requests to stdout and real errors to stderr.
            let _ = e.print();
            return if e.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };

    // No arguments (or no subcommand) = interactive TUI, as in the original app.
    if cli.command.is_none() {
        if !cfg!(windows) {
            eprintln!("Nanaininai is a Windows LAN administration tool.");
            eprintln!(
                "Run it on Windows (Windows 10/11) as lanagent.exe. On this platform only limited diagnostics are available."
            );
            return ExitCode::from(1);
        }
        #[cfg(windows)]
        {
            let log: Arc<dyn LogSink> = Arc::new(LogService::new(None));
            if !nanaininai_windows::is_admin() {
                let choice = nanaininai_windows::show_elevation_dialog(
                    "Nanaininai",
                    "Administrator privileges are required for configuration changes.\n\nCurrent mode: LIMITED (read-only diagnostics available)\n\nYes    = Restart as Administrator (Windows shows the permission prompt)\nNo     = Continue in Read-Only Mode\nCancel = Exit",
                );
                match choice {
                    nanaininai_windows::ElevationChoice::Exit => return ExitCode::SUCCESS,
                    nanaininai_windows::ElevationChoice::Elevate => {
                        if nanaininai_windows::restart_as_admin("")
                            == nanaininai_core::abstractions::RestartOutcome::Started
                        {
                            return ExitCode::SUCCESS;
                        }
                    }
                    nanaininai_windows::ElevationChoice::ContinueLimited => {}
                }
            }
            let bundle = native_bundle(log.clone());
            let ctx = finish_context(bundle, log);
            return match nanaininai_tui::run(ctx) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("Terminal UI error: {e}");
                    ExitCode::from(1)
                }
            };
        }
        #[cfg(not(windows))]
        {
            return ExitCode::from(1);
        }
    }

    let ctx = build_context();
    let prompter: &dyn Prompter = &ConsolePrompter;
    let stdout = std::io::stdout();
    let stderr = std::io::stderr();
    let mut out = stdout.lock();
    let mut err = stderr.lock();
    let code = commands::run(&cli, &ctx, prompter, &mut out, &mut err);
    let _ = out.flush();
    ExitCode::from((code.clamp(0, 255)) as u8)
}
