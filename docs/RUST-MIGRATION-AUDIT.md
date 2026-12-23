# Rust Migration Audit

This document records the audit of the original C# / .NET 10 implementation
(preserved untouched under `legacy/csharp/`) and maps each component to the
Rust workspace. It is based on reading the C# sources, tests, README and
`docs/INTEGRATION-TESTING.md`, not only on documentation.

## 1. Original architecture (C# / .NET 10)

```text
src/Nanaininai.Core/         Pure .NET class library (platform-independent)
  Network/                   IpMath, IpValidator, IpPlanner, StrictInput
  Diagnostics/               HealthScorer
  Models/                    Domain models + Plan models
  Abstractions/              IPlatformService / capability interfaces
  Logging/                   JsonlLogger
  Configuration/             ProfileStore, LanProfile
src/Nanaininai/              WPF-less console/TUI app + CLI host
  Platform/                  netsh / WMI / PowerShell / ServiceController / WNet wrappers
  Services/                  DiagnosticEngine, FixService, CheckLanService, PreparePcService
  TUI/                       Terminal.Gui screens, dialogs, theme
  CliHost.cs                 Scriptable CLI (commands, arguments, prompts)
tests/Nanaininai.Tests/      105 xUnit unit tests
docs/INTEGRATION-TESTING.md  Manual Windows test scenarios
```

Key C# design facts found in the audit:

- Core has no Windows references and all behaviour rules live there.
- Services compose Core + Platform; TUI contains no networking logic.
- `StrictInput` whitelists input before anything reaches an external process.
- The Windows platform layer used several shell/scripting tools (`netsh`,
  `powershell`, `wmic`/WMI, `ServiceController`) plus one native API
  (`WNetAddConnection2` for drives). This is the main area replaced by
  `windows-rs`.
- Health scoring deducts points for specific findings; every deduction carries
  a reason string.
- LAN profile store is JSON at `C:\ProgramData\Nanaininai\profiles.json`,
  PascalCase properties, with a bundled `SCHOOL-18-PC` fallback.
- Logs are JSONL at `C:\ProgramData\Nanaininai\logs\lanagent-YYYYMMDD.log`.

## 2. Feature inventory (original behaviour)

| # | Feature | Behaviour observed in C# |
|---|---|---|
| 1 | Dashboard | Computer name, Windows edition/version, admin status, mode (LIMITED/ADMIN), primary adapter, adapter status, IPv4 config, gateway, DNS, network profile, LAN health score, warnings and active issues |
| 2 | Network management | List adapters + IPv4; static IPv4 via CIDR or dotted mask, gateway, DNS + alternate DNS; DHCP; validation; preview; confirm; apply; rollback snapshot; verify after apply |
| 3 | IP planner | Editable profiles, static allocation, duplicate prevention, gateway reservation, subnet validation, hostname generation, allocation report. Bundled `SCHOOL-18-PC`: 18 PCs `.10`-`.27`, gateway `.1`, names `SCHOOL-PC-01..18` |
| 4 | Discovery | Local subnet ping sweep, optional port-445 probe, hostname, MAC, latency, ONLINE/OFFLINE/TCP-ONLY status; private subnets only; `/22` cap |
| 5 | Diagnostics | 11-test battery with PASS/WARN/FAIL/SKIPPED, explanation, details, action, requires-admin; health score with visible deduction reasons |
| 6 | Check LAN | Discover, SMB availability, IP conflict detection, gateway check, score, report, unavailable devices; ICMP vs TCP distinction |
| 7 | SMB / Shares | SMB status (client/server/SMB1/sharing/discovery); list shares with share ACL and NTFS ACL separately; create share (Read/Change, never Everyone+FullControl); remove share; remote read/write test |
| 8 | Firewall | Domain/Private/Public profiles; required rules (ICMP Echo, SMB-In, Network Discovery); enable one specific rule; global master switch on/off (explicit, confirmed) |
| 9 | Drives | List mapped drives, map with persistent option, disconnect, validate UNC; credentials never on CLI; no credentials in logs |
| 10 | Naming | Current name, rename with Windows naming rules + restart warning, workgroup inspection (never auto-change) |
| 11 | Logging | JSONL with ts/level/op/target/old/new/result/error/confirmed/dryRun, level filter, daily files, credential scrubbing |
| 12 | Prepare-PC | SCAN -> DIAGNOSE -> PLAN -> CONFIRM -> APPLY -> VERIFY -> REPORT; `--dry-run`; safe fixes only (firewall rules, file sharing, Private profile) |
| 13 | Settings | TUI preferences: scan timeout (500/1000/2000/3000 ms), auto-load on start, log level filter |
| 14 | About | App name, version, edition, build profile, build date, commit, target platform |

## 3. CLI command inventory (original -> Rust)

| Original command | Rust status | Notes |
|---|---|---|
| `lanagent` (no args) | Preserved | TUI on Windows; non-Windows prints a clear message |
| `--version` | Preserved | `Nanaininai v1.0.0` / `Rust Native Edition` / `Windows x64` (Windows builds) |
| `scan [cidr]` | Preserved | Same safety boundary and `/22` clamp |
| `diagnose` | Preserved | Exit code 2 when a test FAILs |
| `health` | Preserved | Score + every deduction |
| `prepare [--dry-run]` | Preserved | Pipeline with confirmation prompt |
| `checklan [cidr]` | Preserved | Optional `--no-smb`? (not in original; default performs SMB checks) |
| `plan [--profile NAME]` | Preserved | Default first profile = `SCHOOL-18-PC` |
| `network show` | Preserved | |
| `network validate <spec> [gw] [dns] [alt]` | Preserved | `spec` is `a.b.c.d/prefix` or `/mask` |
| `network apply <spec> [gw] [dns] [alt] [--dry-run]` | Preserved | Prompts for confirmation |
| `network rollback` | Extended | Shows last saved rollback snapshot + current capture (original saved and displayed rollback info) |
| `firewall status` | Preserved | |
| `firewall enable "<rule>" [--dry-run]` | Preserved / extended | Restricted to the three required rules |
| `firewall on` / `firewall off` | Extended | Explicit master switch with confirmation |
| `smb status` | Preserved | |
| `shares list` (alias `share list`) | Preserved | Share vs NTFS permissions separate |
| `share test <\\host\share> [--write]` | Preserved | |
| `drive list` | Preserved | |
| `logs [--level] [--limit]` | Preserved / extended | Optional filters |
| `menu` | Preserved | Limited-mode interactive menu |
| `--dry-run` global flag | Preserved | Accepted by all changing commands |

## 4. TUI screen inventory

| Original screen (Terminal.Gui) | Rust screen (ratatui) | Status |
|---|---|---|
| Dashboard | `screens/dashboard.rs` | Implemented |
| Network configuration | `screens/network.rs` | Implemented |
| IP Planner | `screens/planner.rs` | Implemented |
| Discovery | `screens/discovery.rs` | Implemented |
| Diagnostics | `screens/diagnostics.rs` | Implemented |
| Check LAN | `screens/checklan.rs` | Implemented |
| Sharing / SMB | `screens/smb.rs` | Implemented |
| Firewall | `screens/firewall.rs` | Implemented |
| Drives | `screens/drives.rs` | Implemented |
| Naming | `screens/naming.rs` | Implemented |
| Logs | `screens/logs.rs` | Implemented |
| Settings | `screens/settings.rs` | Implemented |
| About | `screens/about.rs` | Implemented |
| Dialogs (confirm, message, elevation, help, quit) | `dialogs.rs` | Implemented |

## 5. Windows integration inventory (what replaced what)

| Capability | Original C# mechanism | Rust implementation |
|---|---|---|
| Adapter/IP/DNS/gateway read | `System.Net.NetworkInformation` + `netsh`/WMI | `GetAdaptersAddresses` (IP Helper) |
| ARP / MAC for discovery | `arp -a` parsing + `ping` | `GetIpNetTable2`, `IcmpSendEcho`, SMB TCP probe |
| Network profile | PowerShell (`Get-NetConnectionProfile`) | Network List Manager COM |
| Static IP / DHCP | `netsh interface ipv4 set address` | `netsh.exe` invoked directly with validated args (documented fallback); DHCP uses `netsh ... source=dhcp` |
| DNS servers | `netsh` / PowerShell | `SetInterfaceDnsSettings` (native), `netsh` fallback |
| Firewall profiles/rules | PowerShell `Get-NetFirewallProfile` / `Get-NetFirewallRule` | Firewall COM `INetFwPolicy2` / `INetFwRule` |
| Enable firewall rule | PowerShell `Enable-NetFirewallRule` | `INetFwRule::put_Enabled` |
| SMB services/state | PowerShell / registry | SCM APIs + registry |
| SMB1 state | Registry | Registry read only (never written) |
| Shares enumeration | `net share` / WMI | `NetShareEnum` / `NetShareGetInfo` |
| Share create/delete | `net share` / PowerShell | `NetShareAdd` / `NetShareDel` with security descriptors |
| NTFS permissions | `icacls` | `GetNamedSecurityInfoW` / `GetSecurityDescriptorDacl` |
| Remote SMB read/write test | `dir`/file copy over UNC | direct file I/O over UNC path + Win32 error mapping |
| Mapped drives | `WNetAddConnection2` P/Invoke + `net use` | `WNetOpenEnumW` / `WNetEnumResourceW` / `WNetAddConnection2W` / `WNetCancelConnection2W` |
| Rename computer | `wmic computersystem rename` / PowerShell | `SetComputerNameExW` |
| Workgroup/domain | WMI | `NetGetJoinInformation` |
| Windows edition/version | Registry | Registry read |
| Elevation | `Process.Start` with `runas` | `ShellExecuteW` with `runas` |
| Discovery ping | external `ping.exe` | `IcmpSendEcho` via `IcmpCreateFile` |

No PowerShell, WMIC or CMD is invoked in the Rust implementation. The only
external process is `netsh.exe` for the documented IPv4/DHCP persistence
limitation; it is launched without a shell and only after strict validation.

## 6. Domain models and abstractions

Rust `nanaininai-core`:

- `AdapterInfo`, `Ipv4Config` (IP/prefix/gateway/DNS/DHCP), `NetworkConfig`.
- `DiagnosticTest`, `DiagnosticResult`, `DiagnosticStatus`
  (Pass/Warn/Fail/Skipped), `HealthReport`, `HealthDeduction`.
- `LanProfile`, `IPAllocation`, `IpPlan` (`IpPlanner` output).
- `DiscoveredDevice`, `DeviceStatus` (Online/Offline/TcpOnly).
- `FirewallProfileInfo`, `FirewallRuleInfo`, `SmbStatus`, `ShareInfo`,
  `PermissionEntry`, `DriveInfo`, `ComputerIdentity`.
- `OperationContext` (`dry_run`, `elevation`, `log`, `user_confirmed`),
  `OperationPlan`, `PlannedChange`, `OperationResult`, `PlannedChangeKind`.
- `CredentialSet` (zeroized, redacted Debug).
- `StrictInput` validators.
- Abstractions: `PlatformInfo`, `NetworkConfigurator`, `DiscoveryPlatform`,
  `FirewallPlatform`, `SmbPlatform`, `SharePlatform`, `DrivePlatform`,
  `NamingPlatform`, `ElevationPlatform`, `LogSink`.
- Errors: `CoreError` (thiserror) with user-facing messages; `CoreResult<T>`.

Rust `nanaininai-services`:

- `AgentContext` + `PlatformBundle` (composition root, `Arc`/`Weak` cycle-free).
- `DiagnosticEngine` (11 tests + health score), `FixService`,
  `CheckLanService`, `PreparePcService`, discovery scan loop and
  `sanitize_scan_subnet`.
- `Platform` trait (`bundle(log) -> PlatformBundle`) with three implementations:
  `StubPlatform`, `MockPlatform`, and (on Windows) `WindowsPlatform`.

## 7. Validation rules preserved

- IPv4 octets 0-255, no leading zeros/junk; prefix 0-32; dotted mask must be
  contiguous (`/255.255.255.0` etc.), mapped to prefix.
- Static address: not network or broadcast address; not in reserved range
  (`.0`, `.255`, network/broadcast); gateway inside subnet; gateway not equal PC
  IP; gateway not network/broadcast; DNS valid IPv4; duplicate known-IP
  conflict rejected.
- LAN profile: network CIDR valid; prefix >= 22 and private; gateway in subnet;
  start IP in subnet, not network/broadcast/gateway/reserved; host capacity fits
  the profile; device names valid and unique.
- Subnet scan sanitizer: private ranges only (`10/8`, `172.16/12`, `192.168/16`);
  clamp to `/22` block containing the address; prefix 22-30 for scans (wider is
  clamped, narrower rejected below /30); reject public/loopback/etc.
- StrictInput whitelists (see `docs/SECURITY.md`): share name, local path, UNC
  path, computer name, identity, drive letter, adapter name.
- Drive letters D-Z only. Computer names 1-15 chars letters/digits/hyphens, no
  leading hyphen.

## 8. Privilege requirements

| Operation | Requires ADMIN |
|---|---|
| Read-only dashboard/diagnostics/health/plan/scan/logs/preview/validate/dry-run | No |
| Apply network configuration | Yes |
| Enable firewall rule / master switch | Yes |
| Enable file sharing / create or delete share | Yes |
| Map or disconnect drives | Usually (UAC/per policy); enforced by confirmation and platform result |
| Rename computer | Yes |

## 9. Safety mechanisms (preserved)

- Validate -> preview -> confirm -> apply -> verify; dry run short-circuits.
- `guard_change` enforces elevation + confirmation + not dry-run in platform code.
- Firewall profiles never auto-disabled; Prepare-PC never turns firewall off.
- Only the three required firewall rules can be enabled.
- SMB1 never enabled; `Everyone + Full Control` refused.
- Workgroup never auto-changed.
- Scans limited to private selected subnet, `/22` max.
- No credentials in CLI args, logs or plaintext storage; log scrubbing.
- Elevation never silent (UAC via `runas`).
- No arbitrary shell/command execution.

## 10. Original test coverage and gaps

- Original: 105 xUnit unit tests in `tests/Nanaininai.Tests/`, covering IP
  math/validation/planner, strict input, health scoring, profile store,
  diagnostic engine, check-lan, prepare, fixes, logging (via mock platform).
- Original gaps: no automated tests for Windows platform code (netsh/WMI/
  PowerShell wrappers), no automated TUI tests, Windows behaviour only covered
  by the manual checklist in `docs/INTEGRATION-TESTING.md`.

## 11. Known limitations of the original implementation

- Platform operations depended on parsing localized text from `netsh`, `ping`,
  `arp`, `net share`, `icacls`, PowerShell and WMIC output.
- Static apply used `netsh` (acceptable but text-parsing heavy elsewhere).
- Windows-only verification was manual.

## 12. Migration mapping (C# -> Rust)

| C# component | Rust crate / module |
|---|---|
| `Core/Network/IpMath.cs`, `IpValidator.cs`, `IpPlanner.cs`, `StrictInput.cs` | `nanaininai-core/src/network/*` |
| `Core/Diagnostics/HealthScorer.cs` | `nanaininai-core/src/diagnostics/health.rs` |
| `Core/Models/*` | `nanaininai-core/src/models.rs` |
| `Core/Configuration/*` | `nanaininai-core/src/configuration/profile_store.rs` |
| `Core/Logging/*` | `nanaininai-core/src/logging.rs` |
| `Core/Abstractions/*` | `nanaininai-core/src/abstractions.rs` |
| `Platform/*` (netsh/WMI/PowerShell/ServiceController/WNet) | `nanaininai-windows/src/*` (native APIs), `StubPlatform` elsewhere |
| `Services/DiagnosticEngine` | `nanaininai-services/src/diagnostic_engine.rs` |
| `Services/FixService` | `nanaininai-services/src/fix_service.rs` |
| `Services/CheckLanService` | `nanaininai-services/src/check_lan.rs` |
| `Services/PreparePcService` | `nanaininai-services/src/prepare_pc.rs` |
| `Services/Discovery` | `nanaininai-services/src/discovery.rs` |
| `CliHost.cs` | `nanaininai-cli` (`arguments.rs`, `commands/*`, `main.rs`) |
| `TUI/*` (Terminal.Gui) | `nanaininai-tui` (ratatui + crossterm) |
| `tests/Nanaininai.Tests` | `nanaininai-tests` + unit tests inside each crate + `MockPlatform` in services |

## 13. Feature-parity checklist

Detailed status per feature is in `docs/FEATURE-PARITY.md` and
`docs/IMPLEMENTATION-STATUS.md`.

Unresolved / unverified items at the time of writing:

1. **Windows runtime verification** - the native Windows platform crate compiles
   for `x86_64-pc-windows-msvc` (type-checked and lint-clean), but the
   executable link and all real Windows API behaviour require a Windows machine
   or CI runner and have not been executed in this Linux environment.
2. **Windows integration tests** - scenarios A, B and C in
   `docs/INTEGRATION-TESTING.md` remain manual and unexecuted here.
3. **Automated TUI tests** - cover state transitions, dialogs and rendering via
   ratatui `TestBackend`; interactive keyboard-driven use on a real terminal is
   verified manually.
4. **IPv4/DHCP persistence** - uses `netsh.exe` (argument-validated, no shell)
   as a documented fallback because no suitable public Win32 API is bound in
   `windows-rs`; DNS uses native `SetInterfaceDnsSettings`.
5. **GitHub Actions** - workflows are authored and syntax-checked only; no
   workflow run has occurred yet, so no `lanagent.exe` artifact or GitHub
   Release has been produced by CI yet.
