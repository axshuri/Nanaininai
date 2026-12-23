# Feature Parity Checklist

Status meanings:

- **VERIFIED** - implemented and covered by passing automated tests in this
  environment (Linux host, mock platform for system state) or directly executed.
- **TESTED** - implemented and exercised by automated tests through the mock
  platform; native Windows side not run here.
- **IMPLEMENTED** - code exists and compiles for the Windows target, but runtime
  behaviour has not been executed in this environment.
- **NOT VERIFIED** - requires a Windows machine/runner or multi-PC lab.

The automatic suite (138 tests) runs Core, Services, CLI and TUI logic on Linux
using `MockPlatform` and ratatui's `TestBackend`. The native Windows platform
crate is compile-checked only in this environment.

## Core & domain

| Feature | C# reference | Rust implementation | Tests | Status |
|---|---|---|---|---|
| IPv4 parsing/validation, CIDR and mask notation, subnet math | `Core/Network/IpMath`, `IpValidator` | `core/src/network/{ip_math,ip_validator}.rs` | core unit + `core_parity` | VERIFIED |
| Static config validation (network/broadcast/reserved/gateway/DNS/conflicts) | `IpValidator` | `core/src/network/ip_validator.rs` | core unit + `core_parity` | VERIFIED |
| IP planner, duplicate prevention, gateway reservation, hostnames | `IpPlanner` | `core/src/network/ip_planner.rs` | core unit + `core_parity` | VERIFIED |
| Bundled `SCHOOL-18-PC` profile (18 PCs `.10`-`.27`, GW `.1`) | `ProfileStore` | `core/src/configuration/profile_store.rs` | `core_parity` | VERIFIED |
| Editable profile store (PascalCase JSON, save/delete/fallback) | `ProfileStore` | same | `core_parity` | VERIFIED |
| StrictInput whitelists (share, path, UNC, hostname, identity, drive, adapter) | `StrictInput` | `core/src/network/strict_input.rs` | core unit + `core_parity` | VERIFIED |
| Health scoring with visible reasons | `HealthScorer` | `core/src/diagnostics/health.rs` | core unit + `services`/`core_parity` | VERIFIED |
| Credential redaction (Debug + zeroize) | models | `core/src/models.rs` | `core_parity` | VERIFIED |
| Structured JSONL logging + scrubbing + level filter | `JsonlLogger` | `core/src/logging.rs` | `core_parity` + `services` | VERIFIED |

## Services

| Feature | Implemented | Tests | Status |
|---|---|---|---|
| 11-test diagnostic battery with PASS/WARN/FAIL/SKIPPED, explanation, details, action, admin flag | `services/src/diagnostic_engine.rs` | `services` (healthy + unhealthy fixtures) | TESTED |
| Diagnostic health deductions traceable to findings | `diagnostic_engine.rs` | `services`, `core_parity` | TESTED |
| Fix plans and gated application (firewall rule, file sharing, Private profile) | `services/src/fix_service.rs` | `services` | TESTED |
| Prepare-PC pipeline (SCAN..REPORT), dry run never changes | `services/src/prepare_pc.rs` | `services`, `cli` | TESTED |
| Check LAN report (devices, SMB, conflicts, gateway, score) | `services/src/check_lan.rs` | `services`, `cli` | TESTED |
| Discovery safety (private only, `/22` clamp, skip primary IP) | `services/src/discovery.rs` | `services` | TESTED |
| Guard: dry-run / not elevated / not confirmed refuse mutation | `services/src/platform.rs` | `services` | TESTED |
| Mock platform parity (logging, side effects) | `services/src/mock.rs` | services + cli + tui | VERIFIED |

## Windows platform (`nanaininai-windows`, `cfg(windows)`)

| Capability | APIs | Compile-checked (MSVC target) | Runtime on Windows |
|---|---|---|---|
| Adapter/IPv4/gateway/DNS/MAC/DHCP inspection | `GetAdaptersAddresses` | Yes | NOT VERIFIED |
| Windows edition/version, computer name, workgroup | Registry, `GetComputerNameExW`, `NetGetJoinInformation` | Yes | NOT VERIFIED |
| Network profile category | Network List Manager COM | Yes | NOT VERIFIED |
| ARP table | `GetIpNetTable2` | Yes | NOT VERIFIED |
| Static IPv4 / DHCP apply + rollback snapshot | `netsh.exe` fallback (validated args), config capture | Yes | NOT VERIFIED |
| DNS apply | `SetInterfaceDnsSettings` (+ `netsh` fallback) | Yes | NOT VERIFIED |
| Firewall profiles/rules status and single-rule enable; master switch | `INetFwPolicy2` / `INetFwRules` / `INetFwRule` | Yes | NOT VERIFIED |
| SMB status; enable file sharing (never SMB1) | SCM APIs + registry | Yes | NOT VERIFIED |
| Share list with share ACL + NTFS ACL separately; create/delete share (no Everyone+FullControl) | `NetShareEnum`/`GetInfo`/`Add`/`Del`, security descriptor APIs | Yes | NOT VERIFIED |
| Remote share read/write probe | UNC file I/O with Win32 error mapping | Yes | NOT VERIFIED |
| Drive list/map/disconnect | `WNetOpenEnumW`/`WNetEnumResourceW`/`WNetAddConnection2W`/`WNetCancelConnection2W` | Yes | NOT VERIFIED |
| Computer rename | `SetComputerNameExW` | Yes | NOT VERIFIED |
| Discovery: ICMP echo, reverse name, SMB port probe | `IcmpSendEcho`, `GetNameInfoW`, TCP connect | Yes | NOT VERIFIED |
| Elevation check + UAC restart | `ShellExecuteW("runas")`, native dialog | Yes | NOT VERIFIED |

## CLI

| Command family | Implemented | Tests | Status |
|---|---|---|---|
| `lanagent` (no args -> TUI; non-Windows message) | Yes | `cli` | TESTED |
| `--version` banner | Yes | `cli`, manually executed on Linux (host label shows `Linux` off-Windows) | TESTED |
| `scan [cidr]` | Yes | `cli` | TESTED |
| `diagnose` (exit 2 on FAIL) | Yes | `cli` | TESTED |
| `health` (score + deductions) | Yes | `cli` | TESTED |
| `prepare [--dry-run]` | Yes | `cli` | TESTED |
| `checklan [cidr]` | Yes | `cli` | TESTED |
| `plan [--profile]` | Yes | `cli` + manually executed (`SCHOOL-18-PC`, `.10-.27`) | TESTED |
| `network show` | Yes | `cli` | TESTED |
| `network validate` | Yes | `cli` | TESTED |
| `network apply [--dry-run]` | Yes | `cli` | TESTED |
| `network rollback` | Yes (extension: saved snapshot + current) | `cli` | TESTED |
| `firewall status` / `enable` / `on` / `off` | Yes | `cli` | TESTED |
| `smb status` | Yes | `cli` | TESTED |
| `shares list` (alias `share list`) | Yes | `cli` | TESTED |
| `share test <\\host\share> [--write]` | Yes | `cli` | TESTED |
| `drive list` | Yes | `cli` | TESTED |
| `logs [--level] [--limit]` | Yes | `cli` | TESTED |
| `menu` | Yes | `cli` | TESTED |
| Global `--dry-run` | Yes | `cli` | TESTED |
| Non-interactive stdin never auto-confirms | Yes | `cli` | TESTED |

## TUI (13 screens + 5 dialogs)

| Item | Implemented | Automated tests (TestBackend) | Manual terminal use |
|---|---|---|---|
| Dashboard | Yes | `tui` | NOT VERIFIED here |
| Network Configuration | Yes | `tui` | NOT VERIFIED here |
| IP Planner | Yes | `tui` | NOT VERIFIED here |
| Discovery | Yes | `tui` | NOT VERIFIED here |
| Diagnostics | Yes | `tui` | NOT VERIFIED here |
| Check LAN | Yes | `tui` | NOT VERIFIED here |
| SMB / Shares | Yes | `tui` | NOT VERIFIED here |
| Firewall | Yes | `tui` | NOT VERIFIED here |
| Network Drives | Yes | `tui` | NOT VERIFIED here |
| Computer Naming | Yes | `tui` | NOT VERIFIED here |
| Logs | Yes | `tui` | NOT VERIFIED here |
| Settings (timeout, auto-load, log filter; real effects) | Yes | `tui` | NOT VERIFIED here |
| About (name, version, profile, build date, commit, target) | Yes | `tui` | NOT VERIFIED here |
| Background tasks (no UI blocking), status RUNNING | Yes | `tui` | NOT VERIFIED here |
| Confirm / Message / Elevation / Help / Quit dialogs | Yes | `tui` | NOT VERIFIED here |
| Terminal restore + panic hook | Yes | compile-checked only | NOT VERIFIED here |

## Release / automation

| Item | Implemented | Verified here |
|---|---|---|
| `version.yml` authoritative source | Yes | `scripts/version-manager.py show/check` executed |
| `scripts/version-manager.py` `show`, `check`, `propose`, `apply` | Yes | Executed locally (`show`, `check`, `propose`, unapproved `apply` refusal) |
| Synchronization with `Cargo.toml`, CLI version, About screen | Yes | `check` executed (PASS) |
| Windows executable metadata (version resource) | Not embedded separately; version is the workspace package version, shown by `--version`/About | N/A |
| `.github/workflows/ci.yml` | Yes | Not executed; YAML linted locally only |
| `.github/workflows/build.yml` | Yes | Not executed |
| `.github/workflows/release.yml` | Yes | Not executed |
| Real Windows build + `lanagent.exe` produced by CI | Workflow steps prepared | NOT VERIFIED |

## Remaining unresolved items

1. **Native Windows runtime verification** of every row in the Windows platform
   table (needs a Windows 10/11 machine or the `windows-latest` CI runner).
2. **Linking `lanagent.exe`** - the sandbox lacks MSVC linker libraries; linking
   and the `--version` smoke run happen in CI.
3. **Manual integration scenarios A/B/C** (`docs/INTEGRATION-TESTING.md`) on real
   hardware and multi-PC lab.
4. **GitHub Actions runs** - no workflow has been executed yet; until one
   succeeds, the release pipeline is authored but not proven operational.
5. **IPv4/DHCP persistence fallback** uses `netsh.exe` with validated arguments
   (documented limitation; no suitable public Win32 API bound).
