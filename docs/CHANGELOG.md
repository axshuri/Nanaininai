# Changelog

All notable changes to Nanaininai are documented in this file. The format follows
[Keep a Changelog](https://keepachangelog.com/) and the project uses
[Semantic Versioning](https://semver.org/). The authoritative version lives in
`version.yml`.

## [1.0.0] - 2026-12-23

Rust Native Edition - complete re-engineering of Nanaininai from C# / .NET 10 to
a native Rust workspace. The original C# implementation is preserved untouched
under `legacy/csharp/` as the behavioral reference.

### Added

- Cargo workspace with `nanaininai-core`, `nanaininai-services`,
  `nanaininai-windows`, `nanaininai-tui`, `nanaininai-cli` and
  `nanaininai-tests`.
- Platform-independent core: IPv4 math and validation, CIDR and subnet-mask
  notation, IP planner with duplicate prevention and hostname generation,
  strict input whitelists, LAN profile store with bundled `SCHOOL-18-PC`
  profile, transparent health scorer, structured JSONL logging with credential
  scrubbing and redacted credential container.
- Native Windows platform implementation through `windows-rs`: IP Helper
  adapter inspection, ARP table, Network List Manager profile detection,
  Windows Firewall COM profile/rule inspection and single-rule enablement, SCM
  and registry based SMB status/file sharing, NetAPI32 share enumeration,
  creation and deletion with share ACL and NTFS ACL shown separately, WNet
  mapped-drive management, `SetComputerNameExW` rename, ICMP echo and reverse
  lookup discovery, `ShellExecuteW("runas")` elevation with native dialog.
- Services layer: 11-test diagnostic battery, fix planning and gated
  application, Prepare-PC pipeline (SCAN -> DIAGNOSE -> PLAN -> CONFIRM ->
  APPLY -> VERIFY -> REPORT), Check LAN report, discovery scan safety with
  private-only subnets and hard `/22` cap, shared change guard
  (`dry_run`/elevation/confirmation), and a mock platform for tests.
- CLI with all original command families (`scan`, `diagnose`, `health`,
  `prepare`, `checklan`, `plan`, `network show|validate|apply|rollback`,
  `firewall status|enable|on|off`, `smb status`, `shares list`, `share test`,
  `drive list`, `logs`, `menu`, `--version`) plus global `--dry-run`.
- TUI with 13 functional screens (Dashboard, Network Config, IP Planner,
  Discovery, Diagnostics, Check LAN, SMB / Shares, Firewall, Network Drives,
  Computer Naming, Logs, Settings, About), sidebar navigation, context help,
  confirmation/message/elevation dialogs, background task execution and
  terminal restoration on exit and panic.
- Integration test suite (138 tests total) including C# parity tests, service
  tests, CLI command tests and TUI tests via `ratatui` `TestBackend`.
- Version and release automation: `version.yml`, `scripts/version-manager.py`
  (`show`, `check`, `propose`, `apply`), and GitHub Actions workflows
  `ci.yml`, `build.yml` and `release.yml`.
- Documentation: migration audit, architecture, feature parity, build guide,
  integration testing guide, security model, implementation status, changelog
  and release process; README rewritten for the Rust edition.

### Changed

- Replaced .NET 10 / Terminal.Gui implementation with Rust, ratatui and
  crossterm.
- Replaced shell/scripting based platform access (PowerShell, WMIC, ping, arp,
  net share, icacls, PowerShell firewall cmdlets) with native Windows APIs.
  Persistent IPv4/DHCP assignment uses `netsh.exe` directly with strictly
  validated arguments as a documented fallback (no suitable public Win32 API
  bound); DNS uses native `SetInterfaceDnsSettings` with a `netsh` fallback.
- Version display is `Nanaininai v1.0.0` / `Rust Native Edition` / `Windows x64`
  driven by `CARGO_PKG_VERSION` from `version.yml`.

### Security

- Preserved and enforced: least-privilege LIMITED/ADMIN modes, non-silent UAC
  elevation, validate -> preview -> confirm -> apply -> verify, dry-run that
  never changes the system, no automatic firewall profile disabling (explicit
  master switch only), SMB1 never enabled, `Everyone + Full Control` shares
  refused, workgroup never changed automatically, scan limited to private
  local subnets with `/22` cap, no credentials in CLI arguments, logs or
  plaintext storage.

### Known limitations / not yet verified

- Native Windows runtime behavior (every `nanaininai-windows` function)
  compiles for `x86_64-pc-windows-msvc` and is lint-clean but has not been
  executed in the Linux development environment.
- `lanagent.exe` linking, the real `--version` run and GitHub Actions workflow
  runs are performed by CI and have not yet been observed.
- Manual Windows and multi-PC integration scenarios (A, B, C) remain to be
  executed on real hardware.
