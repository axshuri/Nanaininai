# Nanaininai

**lanagent.exe** — a terminal-based Windows LAN administration tool that turns an
unconfigured PC into a validated LAN node with working networking, SMB sharing
and optional mapped drives.

This is the **Rust Native Edition**: a complete re-engineering of the original
C# / .NET 10 implementation (`legacy/csharp/`, kept untouched as the behavioral
reference). The executable has no .NET runtime dependency.

```text
Unconfigured Windows PC  ->  Working LAN PC
                             connectivity - SMB sharing - mapped drives
```

Pipeline used by Prepare-PC and every configuration change:

```text
SCAN -> DIAGNOSE -> PLAN -> CONFIRM -> APPLY -> VERIFY -> REPORT
```

## Features

| Area | What you get |
|---|---|
| Dashboard | Live computer name, Windows edition/version, administrator status, operating mode, primary adapter, IPv4/gateway/DNS, network profile, LAN health score, warnings and active issues |
| Network Configuration | Inspect all adapters; DHCP or static IPv4 (CIDR or subnet mask), gateway, DNS; validation; plan preview; explicit confirmation; apply; rollback snapshot |
| IP Planner | Editable LAN profiles, duplicate-free static allocation, gateway reservation, subnet validation, hostname generation, allocation report. Bundled `SCHOOL-18-PC`: 18 PCs `192.168.10.10`-`192.168.10.27`, gateway `.1`, reserved `.2`/`.3` |
| Discovery | Local-subnet scan (ICMP + SMB port 445), hostname, MAC, latency, TCP-only detection. Private subnets only, hard `/22` cap |
| Diagnostics | 11-test battery (adapter, link, IPv4, subnet, gateway, DNS, LAN connectivity, firewall rules, firewall profiles, file sharing, SMB connectivity, network profile) with PASS/WARN/FAIL/SKIPPED, explanation, details, action, admin flag and transparent health deductions |
| Check LAN | Discovery + SMB checks + duplicate-IP conflicts + gateway connectivity + LAN health score + human-readable report (saved to Desktop from the TUI) |
| SMB / Shares | SMB client/server/SMB1 status, share list with **share permissions and NTFS permissions shown separately**, create/remove share, remote read/write probes |
| Firewall | Domain/Private/Public profile status and the required rules (ICMPv4 Echo, SMB-In, Network Discovery). Enables one specific rule only; profiles are never disabled automatically |
| Network Drives | List, map (session or persistent) and disconnect drives with WNet APIs; current logon credentials only, no credential CLI arguments or logging |
| Computer Naming | Current name, Windows naming validation, rename with restart warning, workgroup/domain inspection (never auto-changed) |
| Logs | Structured JSONL (`ts, level, op, target, old, new, result, error, confirmed, dryRun`), daily file, level filter, credential scrubbing |
| Settings | TUI preferences with real effect (scan timeout, auto-load, log level filter) and read-only file locations |

## Requirements

- Windows 10 or Windows 11 (x64) to run `lanagent.exe`.
- Rust stable (1.80+) to build from source; MSVC toolchain for `x86_64-pc-windows-msvc`.
- Administrator privileges for configuration changes (read-only inspection, planning, diagnostics and previews work in LIMITED mode).
- Python 3.9+ for `scripts/version-manager.py` and the release tooling.

## Installation

Download a release from GitHub Releases:

| Asset | Purpose |
|---|---|
| `lanagent.exe` | Windows x64 executable (`x86_64-pc-windows-msvc`, release profile) |
| `Nanaininai-vX.Y.Z-Windows-x64.zip` | Portable archive (executable, README, LICENSE, SECURITY, CHANGELOG) |
| `SHA256SUMS.txt` | SHA-256 checksums for the executable and archive |

Verify before use:

```powershell
Get-FileHash .\lanagent.exe -Algorithm SHA256
```

or build from source (see [docs/BUILD.md](docs/BUILD.md)):

```bash
cargo build --release --target x86_64-pc-windows-msvc
# -> target/x86_64-pc-windows-msvc/release/lanagent.exe
```

## Usage

```text
lanagent            # no arguments: interactive TUI (Windows only)
lanagent --version  # Nanaininai v1.0.0 / Rust Native Edition / Windows x64
```

### CLI

| Command | Purpose |
|---|---|
| `lanagent scan [cidr]` | Discover devices on the local subnet (private only, hard `/22` cap) |
| `lanagent diagnose` | Run the diagnostic battery. Exit code 2 when any test FAILs |
| `lanagent health` | Show LAN health score with every deduction explained |
| `lanagent prepare [--dry-run]` | Prepare-PC pipeline (dry-run never changes the system) |
| `lanagent checklan [cidr]` | Full LAN report: devices, SMB availability, conflicts, gateway, health |
| `lanagent plan [--profile NAME]` | Allocation plan for a LAN profile (default: first profile, e.g. `SCHOOL-18-PC`) |
| `lanagent network show` | IPv4 configuration of every adapter |
| `lanagent network validate <ip>/<prefix-or-mask> [gateway] [dns] [alt-dns]` | Validate a static configuration (no changes) |
| `lanagent network apply <spec> [gateway] [dns] [alt-dns] [--dry-run]` | Validate, preview, confirm, apply, verify |
| `lanagent network rollback` | Show the last saved rollback snapshot (and current capture) |
| `lanagent firewall status` | Profiles and required-rule status with fix hints |
| `lanagent firewall enable "<rule name>" [--dry-run]` | Enable one specific required rule |
| `lanagent firewall on` / `lanagent firewall off` | Explicit all-profiles master switch (always asks for confirmation) |
| `lanagent smb status` | SMB client/server/SMB1/file sharing/network discovery status |
| `lanagent shares list` (alias `share list`) | Shares with share permissions and NTFS permissions separately |
| `lanagent share test <\\host\share> [--write]` | Remote read test (and optional write probe) |
| `lanagent drive list` | Mapped network drives |
| `lanagent logs [--level info\|warn\|error\|all] [--limit N]` | Recent structured log entries and log file path |
| `lanagent menu` | Interactive limited-mode administrator menu |
| `lanagent help` | Generated command help |

`--dry-run` is a global flag accepted by every configuration-changing command.
Examples:

```text
lanagent scan 192.168.10.0/24
lanagent network validate 192.168.10.10/24 192.168.10.1 192.168.10.1
lanagent network apply 192.168.10.10/24 192.168.10.1 192.168.10.1 8.8.8.8 --dry-run
lanagent share test \\192.168.10.20\SchoolShare --write
```

Exit codes: `0` success; `1` failure/invalid/cancelled; `2` diagnostics reported FAIL.

### TUI navigation

The TUI has 13 screens backed by the same services as the CLI. It is
keyboard-first and never blocks while operations run on background threads.

| Key | Action |
|---|---|
| `Tab` | Switch focus between the sidebar and the content pane |
| `Up` / `Down` (+ `Enter` in sidebar) | Navigate screens / select rows / fields |
| `1`-`9` (sidebar) | Jump to screens 1-9 |
| `F5` | Refresh the current screen |
| `?` | Context-sensitive help for the current screen |
| `q` (sidebar) | Quit (confirmation) |
| `Ctrl+C` | Quit immediately |
| `Esc` | Cancel editing / leave edit mode / return to sidebar |
| `E` (sidebar) | Elevation dialog (restart as Administrator) |

Screens: Dashboard, Network Config, IP Planner, Discovery, Diagnostics, Check LAN,
SMB / Shares, Firewall, Network Drives, Computer Naming, Logs, Settings, About.

Every mutating action opens a confirmation dialog showing the full plan.
In LIMITED mode a mutating action opens the elevation dialog instead:

```text
Administrator privileges are required for configuration changes.
[R] Restart as Administrator   [C] Continue in Read-Only Mode   [Q] Cancel
```

`R` launches a new elevated process through the Windows UAC prompt; elevation is
never silent.

## Administrator requirements

| Capability | LIMITED (read-only) | ADMIN |
|---|---|---|
| Dashboard, diagnostics, health, logs, plan, scan, checklan, previews, dry-run | Yes | Yes |
| Validating / previewing network configuration | Yes | Yes |
| Apply network configuration, rename computer | No | Yes (with confirmation) |
| Enable firewall rule, master switch on/off | No | Yes (with confirmation) |
| Create/remove shares, enable file sharing | No | Yes (with confirmation) |
| Map/disconnect drives | Per Windows policy | Yes (with confirmation) |
| Edit/save LAN profiles | Yes | Yes |

## Security model

- Least privilege: LIMITED read-only mode and ADMIN mode; elevation is never silent.
- No shell, PowerShell, WMIC or arbitrary command execution. One documented
  exception: persistent IPv4/DHCP assignment calls `netsh.exe` directly with
  validated arguments because no supported public Win32 API is bound; DNS uses
  `SetInterfaceDnsSettings` with a `netsh` fallback.
- Validate -> preview -> explicit confirm -> apply -> verify for every change.
- Dry run never touches the system.
- Firewall profiles are never disabled automatically; Prepare-PC never turns the
  firewall off. Only the explicit master switch can disable profiles, after confirmation.
- SMB1 is never enabled. `Everyone + Full Control` shares are refused.
- Discovery scans only private local subnets and is hard-capped at `/22`.
- Workgroup is never changed automatically.
- No credential material on command lines, in logs, or in plaintext storage;
  credential-like values are scrubbed before log entries are written.
- Logs: `C:\ProgramData\Nanaininai\logs\lanagent-YYYYMMDD.log` (JSONL).
- Profiles: `C:\ProgramData\Nanaininai\profiles.json`.

See [docs/SECURITY.md](docs/SECURITY.md) for the full security model and
[docs/INTEGRATION-TESTING.md](docs/INTEGRATION-TESTING.md) for real-Windows tests.

## Building from source

```bash
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

CI build metadata (`NANAININAI_BUILD_DATE`, `NANAININAI_GIT_COMMIT`) is injected
by GitHub Actions and shown on the About screen. Details and reproducibility
notes are in [docs/BUILD.md](docs/BUILD.md); the automated release system is in
[docs/RELEASE-PROCESS.md](docs/RELEASE-PROCESS.md).

## Testing

```bash
cargo test --workspace        # 138 tests: core parity, services, CLI, TUI
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nanaininai-windows -p nanaininai-cli -p nanaininai-tui --target x86_64-pc-windows-msvc -- -D warnings
python3 scripts/version-manager.py check
```

The automated suite runs against a mock platform. Real Windows API behaviour and
multi-PC scenarios require the manual integration checklist in
[docs/INTEGRATION-TESTING.md](docs/INTEGRATION-TESTING.md). See
[docs/IMPLEMENTATION-STATUS.md](docs/IMPLEMENTATION-STATUS.md) for what has and
has not been verified.

## Repository layout

```text
crates/nanaininai-core/      Platform-independent domain logic (no Windows code)
crates/nanaininai-services/  Diagnostics, fixes, Prepare-PC, Check LAN, discovery safety, AgentContext, mock platform
crates/nanaininai-windows/   Native Windows APIs via windows-rs (cfg(windows))
crates/nanaininai-tui/       ratatui/crossterm terminal UI (13 screens, dialogs, background tasks)
crates/nanaininai-cli/       clap CLI + lanagent.exe entry point
crates/nanaininai-tests/     Integration tests: core parity, services, CLI, TUI
scripts/version-manager.py   Version.yml synchronization and release proposals
version.yml                  Authoritative version / channel / target
legacy/csharp/               Original C# implementation (behavioral reference, untouched)
docs/                        Audit, architecture, parity, build, testing, security, status, release
profiles/                    Example LAN profile (SCHOOL-18-PC)
```

## Documentation

- [docs/RUST-MIGRATION-AUDIT.md](docs/RUST-MIGRATION-AUDIT.md) - audit of the original C# implementation and migration mapping
- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) - workspace architecture and native API usage
- [docs/FEATURE-PARITY.md](docs/FEATURE-PARITY.md) - feature parity checklist
- [docs/BUILD.md](docs/BUILD.md) - reproducible build instructions
- [docs/INTEGRATION-TESTING.md](docs/INTEGRATION-TESTING.md) - Windows and multi-PC test scenarios
- [docs/SECURITY.md](docs/SECURITY.md) - security and privilege model
- [docs/IMPLEMENTATION-STATUS.md](docs/IMPLEMENTATION-STATUS.md) - implementation and verification status
- [docs/CHANGELOG.md](docs/CHANGELOG.md) - release history
- [docs/RELEASE-PROCESS.md](docs/RELEASE-PROCESS.md) - versioning, CI and release workflow

## License

MIT - see [LICENSE](LICENSE).
