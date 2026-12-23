# Architecture

## Goals

- Preserve the original Nanaininai behaviour and safety boundaries.
- Replace C#/.NET with a native Rust workspace that produces a self-contained
  `lanagent.exe` for `x86_64-pc-windows-msvc`.
- Isolate every Windows API call behind interfaces so domain logic and
  services are testable on any host.
- Share one service layer between the CLI and the TUI (no duplicated logic).

## Workspace

```text
crates/
  nanaininai-core/       Platform-independent domain logic (no Windows code)
    models.rs            Domain models, diagnostic/health/log/plan models
    network/             IpMath, IpValidator, IpPlanner, StrictInput
    diagnostics/health.rs  Transparent health scorer
    logging.rs           Structured JSONL logger + credential scrubbing
    configuration/profile_store.rs  Editable LAN profiles (PascalCase JSON)
    abstractions.rs      Platform service traits + OperationContext
    version.rs           Version/build metadata constants
    error.rs             CoreError / CoreResult

  nanaininai-services/   Application services (platform-agnostic)
    agent_context.rs     Composition root (AgentContext, PlatformBundle)
    diagnostic_engine.rs 11-test diagnostic battery + health computation
    fix_service.rs       Fix plans and gated fix application
    check_lan.rs         Full LAN report workflow
    prepare_pc.rs        Prepare-PC pipeline (SCAN..REPORT)
    discovery.rs         Scan safety boundary (private only, /22 cap) + scan loop
    platform.rs          StubPlatform (non-Windows), guard_change, plan helpers
    mock.rs              MockPlatform for tests (in-memory, records side effects)

  nanaininai-windows/    Native Windows platform (compiled only on cfg(windows))
    adapters.rs          IP Helper adapters, gateway/DNS, ARP table, system info, workgroup
    network_config.rs    Static/DHCP apply, DNS (native), rollback snapshot, rename
    firewall.rs          Windows Firewall COM (INetFwPolicy2/INetFwRules/INetFwRule)
    smb.rs               SMB status and File and Printer Sharing enablement
    shares.rs            NetShareEnum/GetInfo/Add/Del + share/NTFS permissions
    drives.rs            WNet* mapped drives
    discovery.rs         ICMP (IcmpSendEcho), ARP lookup, reverse DNS, SMB port probe
    elevation.rs         is_admin, ShellExecuteW runas restart, native dialogs
    common.rs            Registry, COM guard, wide strings, GUID helpers
    lib.rs               WindowsPlatform::bundle(log) + re-exports

  nanaininai-tui/        ratatui + crossterm presentation layer
    app.rs               App state, background tasks, key dispatch, drawing
    screens/             One module per screen (13 screens)
    dialogs.rs           Confirm / Message / Elevation / Help / Quit modals
    components.rs        TextField, layout helpers, status spans
    theme.rs             Consistent colours and styles
    lib.rs               Terminal setup/restore, panic hook, event loop

  nanaininai-cli/        clap CLI and lanagent.exe entry point
    arguments.rs         Command/argument definitions (original CLI families)
    commands/            Command implementations (inspect, network, operations)
    lib.rs               Library surface for tests
    main.rs              Entry point: --version, TUI when no args, CLI dispatch

  nanaininai-tests/      Integration test suite (core parity, services, CLI, TUI)
```

Dependency direction (no cycles):

```text
core  <-  services  <-  windows
  ^          ^
  |          |
  +------ tui + cli  <-  tests
```

`nanaininai-core` has no Windows-specific dependency. `nanaininai-windows`
depends on `nanaininai-services` only for the `PlatformBundle` container type.
The binary entry point (`nanaininai-cli/src/main.rs`) selects the native bundle
(`nanaininai_windows::WindowsPlatform::bundle(log)`) on Windows and the
`StubPlatform` elsewhere; `nanaininai-services` itself never references the
Windows crate.

## Request flow

```text
CLI command / TUI screen action
        |
        v
AgentContext (services: diagnostics, fixes, check_lan, prepare)
        |
        v
PlatformBundle traits (system_info, network_config, discovery,
firewall, smb, shares, drives, elevation)
        |
        +--> nanaininai-windows (native Windows APIs, real system)
        +--> MockPlatform (tests, in-memory state + side-effect log)
        +--> StubPlatform (non-Windows hosts, returns "requires Windows")
```

`AgentContext` is created with `Arc::new_cyclic` so services can hold a `Weak`
reference to the context without reference cycles.

## Change safety pipeline

Mutating operations must follow:

1. **Validate** input in `core` (strict whitelists and IPv4 rules).
2. **Plan** an `OperationPlan` (ordered `PlannedChange` entries + warning).
3. **Preview** the plan to the user (`plan.render(dry_run)`).
4. **Confirm** explicitly: CLI prompts `[Y/N]` (never auto-confirms on
   non-interactive stdin); TUI shows a modal confirm dialog.
5. **Elevation gate**: `guard_change` in the platform layer checks
   `ctx.dry_run`, `elevation`, `user_confirmed`. The TUI shows the elevation
   dialog before confirmation when not elevated.
6. **Apply** through the platform trait.
7. **Verify / log**: re-read state where applicable; write a JSONL entry.

Dry run (`OperationContext::dry_run`) short-circuits before any system call and
returns `OperationResult { dry_run: true, message: "DRY RUN - no changes were made." }`.

## Native Windows APIs

| Capability | API (windows-rs 0.101) |
|---|---|
| Adapter list, IPv4/prefix/gateway/DNS, DHCP flag, MAC, oper status | `GetAdaptersAddresses` (IP Helper) |
| ARP table | `GetIpNetTable2` |
| Network profile category | Network List Manager COM (`INetworkListManager`, `INetworkConnection`) |
| DNS servers | `SetInterfaceDnsSettings` (and read from adapter info) |
| Static IPv4 / DHCP assignment | Documented fallback: `netsh.exe interface ipv4 set address` with strictly validated arguments (no supported public Win32 API bound; `AddIPAddress` is temporary only) |
| Firewall profile state + rules | `INetFwPolicy2` / `INetFwRules` / `INetFwRule` COM |
| Firewall rule enable | `INetFwRule::put_Enabled(VARIANT_TRUE)` (only the named rule) |
| SMB services | Service Control Manager (`OpenSCManagerW`, `OpenServiceW`, `QueryServiceStatus`, `StartServiceW`) and registry (`Start` DWORD) |
| SMB1/SMB2 state | Registry `HKLM\SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters` |
| Shares and share ACL | `NetShareEnum` / `NetShareGetInfo` / `NetShareAdd` / `NetShareDel` / `NetShareSetInfo` |
| Share security descriptor + NTFS ACL | `GetNamedSecurityInfoW`, `SetNamedSecurityInfoW`, `GetSecurityDescriptorDacl`, `ConvertStringSidToSidW`, `LookupAccountNameW`, `InitializeAcl`, `AddAccessAllowedAceEx` |
| Mapped drives | `WNetOpenEnumW`, `WNetEnumResourceW`, `WNetGetConnectionW`, `WNetAddConnection2W`, `WNetCancelConnection2W` |
| Computer name / workgroup | `GetComputerNameExW`, `SetComputerNameExW`, `NetGetJoinInformation` |
| ICMP echo | `IcmpCreateFile`, `IcmpSendEcho`, `IcmpCloseHandle` |
| Reverse name lookup | `GetNameInfoW` |
| Elevation | `ShellExecuteW("runas")`, native `MessageBoxW` choice dialog |
| OS version/edition | Registry (`HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion`) + `GetComputerNameExW` |

No PowerShell, WMIC or CMD is used. The only external executable invoked is
`netsh.exe` for the documented IPv4/DHCP persistence limitation; it is spawned
directly (never through a shell) with validated arguments.

## Concurrency model

- Services and platform traits are synchronous. No async runtime (`tokio`) is
  needed for a terminal tool with short operations.
- The TUI runs every potentially slow operation (diagnostics, scans, Check LAN,
  firewall/SMB/drive/naming loads, share tests, confirmed changes) on a
  `std::thread` and receives results through an `mpsc` channel
  (`TaskMessage`). The event loop polls crossterm events with a 100 ms timeout,
  drains messages, draws, and advances a spinner while tasks are pending.
- Panics inside background tasks are caught and reported as error dialog text
  instead of terminating the UI thread.

## Terminal handling

- `enable_raw_mode` + `EnterAlternateScreen` + hidden cursor on start.
- Restoration runs on normal exit, on error returns, and from a panic hook
  (`disable_raw_mode`, `LeaveAlternateScreen`, show cursor).
- Rendering uses ratatui `Layout` with constraint-based regions, so resizing
  reflows the sidebar (26 columns) and content pane automatically.

## Logging

`nanaininai_core::logging::LogService` writes one JSON object per line:

```json
{"ts":"...","level":"Info","op":"network.apply","target":"Ethernet","old":null,"new":null,"result":"...","error":null,"confirmed":true,"dryRun":false}
```

- File: `<log dir>/lanagent-YYYYMMDD.log`; default dir
  `C:\ProgramData\Nanaininai\logs` (falls back to a temp directory when the
  default directory is not writable).
- In-memory ring of entries for `lanagent logs` and the Logs screen.
- `scrub_entry` replaces credential-like values (`password=`, `token=`,
  `secret=`, `pwd=`, `api_key=`) with `REDACTED` in target/old/new/result/error
  before the entry is stored or written.

## Profiles

`ProfileStore` reads/writes `C:\ProgramData\Nanaininai\profiles.json`
(PascalCase JSON via serde rename). When the file is missing or unreadable the
store opens read-only with the bundled `SCHOOL-18-PC` profile. Writes use a
temporary file + rename where possible.
