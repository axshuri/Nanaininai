<div align="center">

<img src="assets/banner.svg" alt="NANAININAI - Rust Native Edition" width="100%" />

<h1>NANAININAI</h1>

<p><strong>Windows LAN Administration Tool</strong> &middot; <strong>Rust Native Edition</strong></p>

<p><em>Native Windows LAN administration, diagnostics and automation &mdash; powered by Rust.</em></p>

<p>
  <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/rust-1.80%2B-000000?style=flat-square&amp;logo=rust&amp;logoColor=white" alt="Rust 1.80+"></a>
  <img src="https://img.shields.io/badge/Windows-10%20%7C%2011-0078D4?style=flat-square&amp;logo=windows&amp;logoColor=white" alt="Windows 10 and Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-MIT-3FB950?style=flat-square" alt="License: MIT"></a>
  <a href="version.yml"><img src="https://img.shields.io/badge/version-1.0.0-58A6FF?style=flat-square" alt="version.yml: 1.0.0"></a>
  <img src="https://img.shields.io/badge/platform-Windows%20x64-58A6FF?style=flat-square" alt="Platform: Windows x64">
  <img src="https://img.shields.io/badge/arch-x86_64-8B949E?style=flat-square" alt="Architecture: x86_64">
</p>

<p>
  <a href=".github/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/ci.yml?style=flat-square&amp;label=CI" alt="CI workflow status"></a>
  <a href=".github/workflows/build.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/build.yml?style=flat-square&amp;label=windows%20build" alt="Windows build workflow status"></a>
  <a href=".github/workflows/release.yml"><img src="https://img.shields.io/github/actions/workflow/status/axshuri/Nanaininai/release.yml?style=flat-square&amp;label=release%20workflow" alt="Release workflow status"></a>
  <a href="https://github.com/axshuri/Nanaininai/releases"><img src="https://img.shields.io/github/v/release/axshuri/Nanaininai?style=flat-square&amp;label=latest%20GitHub%20release" alt="Latest GitHub release"></a>
</p>

<p>
  <a href="https://github.com/axshuri/Nanaininai"><img src="https://img.shields.io/github/stars/axshuri/Nanaininai?style=flat-square&amp;label=stars" alt="GitHub stars"></a>
  <a href="https://github.com/axshuri/Nanaininai/forks"><img src="https://img.shields.io/github/forks/axshuri/Nanaininai?style=flat-square&amp;label=forks" alt="GitHub forks"></a>
  <a href="https://github.com/axshuri/Nanaininai/issues"><img src="https://img.shields.io/github/issues/axshuri/Nanaininai?style=flat-square&amp;label=open%20issues" alt="Open issues"></a>
</p>

<p>
  <strong>English</strong> &middot; <a href="README.fa.md">فارسی</a> &middot; <a href="README.ru.md">Русский</a>
</p>

</div>

> **Project status (2026-12-23).** The Rust Native Edition (version `1.0.0` in
> [`version.yml`](version.yml)) is implemented as a Cargo workspace. The
> automated suite (138 tests) passes on Linux against a mock platform and in
> CI on `windows-latest`. The native Windows layer is implemented and
> `lanagent.exe` is now linked and smoke-tested on Windows x64 by GitHub
> Actions (`--version` prints `Nanaininai v1.0.0` / `Rust Native Edition` /
> `Windows x64`). A GitHub Release `v1.0.0` is published with the executable,
> a portable archive and SHA-256 checksums. The earlier releases (`v0.1.1`,
> `v0.1.2`) belong to the C# implementation. See [Roadmap](#roadmap) and
> [Implementation Status](docs/IMPLEMENTATION-STATUS.md).

## Contents

- [Introduction](#introduction)
- [Download](#download)
- [Features](#features)
- [Screenshots](#screenshots)
- [Architecture](#architecture)
- [How It Works](#how-it-works)
- [Technology Stack](#technology-stack)
- [Installation](#installation)
- [Usage](#usage)
- [CLI and TUI Navigation](#cli-and-tui-navigation)
- [Security](#security)
- [Automated Builds and Releases](#automated-builds-and-releases)
- [Roadmap](#roadmap)
- [Contributing](#contributing)
- [Documentation](#documentation)
- [License](#license)

## Introduction

Nanaininai is a terminal-based Windows LAN administration tool. It takes a PC
with incomplete or inconsistent network settings and turns it into a validated
LAN node with working IPv4 connectivity, SMB file sharing and, where needed,
mapped network drives. It ships as one executable, `lanagent.exe`, with an
interactive terminal UI and a scriptable CLI that share the same service layer.

**The problem it solves.** Setting up a small Windows workgroup by hand is slow
and error-prone: static addresses, gateway and DNS, the right firewall rules,
file-sharing services, share permissions, mapped drives and computer names all
have to agree. Mistakes cause hard-to-diagnose connectivity failures. Nanaininai
inspects the machine, explains every finding, plans each change, asks for
explicit confirmation and verifies the result.

**Who it is for.** System administrators, school and small-office IT staff, lab
technicians and power users who prepare Windows 10/11 PCs for a LAN. It is not
a remote-control tool and performs no internet scanning.

**Why Rust.** The original C# / .NET 10 implementation is preserved untouched
under [`legacy/csharp/`](legacy/csharp/) as the behavioral reference. The
rewrite uses Rust to produce a single native executable with no .NET runtime
requirement, direct Win32 access through `windows-rs` instead of shelling out
to PowerShell, WMIC or text-parsing commands, memory safety at the FFI
boundary, and tests that run in the same build system as the application.

**Windows-native architecture.** Platform calls are isolated in
`nanaininai-windows` behind interfaces consumed by `nanaininai-services`. The
domain logic in `nanaininai-core` has no Windows dependencies and is tested on
any host. On Windows, the binary selects the native platform; other hosts use a
stub platform for development and tests.

## Download

Nanaininai is distributed as a single Windows x64 executable, `lanagent.exe`.
No Rust toolchain or build tools are required to use a published build.

### Latest Build (GitHub Actions)

The latest Windows x64 build is produced by the
[`build.yml`](.github/workflows/build.yml) workflow and published as a workflow
artifact:

1. Open the latest successful run of the
   [Windows Release Build](https://github.com/axshuri/Nanaininai/actions/workflows/build.yml)
   workflow.
2. Scroll to the **Artifacts** section of the run summary.
3. Download the `Nanaininai-Windows-x64` artifact (a ZIP containing
   `lanagent.exe` and `SHA256SUMS.txt`).
4. Extract the archive.
5. Run `lanagent.exe`.

A CI build artifact (`Nanaininai-CI-Windows-x64`) is also produced by
[`ci.yml`](.github/workflows/ci.yml) for every push and pull request; it
contains `lanagent.exe` only and is retained for 14 days.

### Official Releases

Official releases are published on the
[GitHub Releases page](https://github.com/axshuri/Nanaininai/releases). The
current release is `v1.0.0`:

| Asset | Purpose |
|---|---|
| [`lanagent.exe`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/lanagent.exe) | Windows x64 executable, release build |
| [`Nanaininai-v1.0.0-Windows-x64.zip`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/Nanaininai-v1.0.0-Windows-x64.zip) | Portable archive: executable, README, LICENSE, SECURITY, CHANGELOG, RELEASE-PROCESS |
| [`SHA256SUMS.txt`](https://github.com/axshuri/Nanaininai/releases/download/v1.0.0/SHA256SUMS.txt) | SHA-256 checksums for the executable and the archive |

Verify a downloaded file before use:

```powershell
Get-FileHash .\lanagent.exe -Algorithm SHA256
```

The expected hash for `lanagent.exe` v1.0.0 is
`b48b275ec67d069e56778d762906df7b1286d7176141ab1a13a2d9ecef5d5118`.

## Features

| Feature | Description | Status | Verification |
|---|---|---|---|
| Dashboard | Live computer, Windows edition, administrator mode, adapter, IPv4, gateway, DNS, network profile, LAN health score, warnings and issues | Implemented | Automated TUI/service tests (mock) |
| Network Management | Inspect adapters; DHCP or static IPv4 with CIDR or subnet mask, gateway and DNS; validation, preview, confirmation, apply, rollback snapshot | Implemented | Core, CLI and TUI tests; Windows apply path compile-checked only |
| IP Planner | Editable LAN profiles, static allocation without duplicates, gateway reservation, subnet validation, hostname generation. Bundled `SCHOOL-18-PC`: 18 PCs on `192.168.10.10`-`192.168.10.27`, gateway `192.168.10.1` | Implemented | Core, CLI and TUI tests |
| Discovery | Local-subnet scan with ICMP echo and SMB probe, hostname, MAC address, latency, TCP-only detection; private subnets only with a hard `/22` cap | Implemented | Safety boundary and scan loop tests (mock); native probe compile-checked only |
| Diagnostics | 11-test battery with PASS/WARN/FAIL/SKIPPED, explanation, details, suggested action and transparent health-score deductions | Implemented | Service, CLI and TUI tests (mock) |
| Check LAN | One report combining devices, SMB availability, duplicate-IP conflicts, gateway reachability and LAN health score | Implemented | Service, CLI and TUI tests (mock) |
| SMB | SMB client/server/SMB1 status, share list with share and NTFS permissions shown separately, share creation and removal, remote read/write probes. Never enables SMB1 or `Everyone + Full Control` | Implemented | Service, CLI and TUI tests (mock); native path compile-checked only |
| Firewall | Domain/Private/Public profile status and the required rules (ICMPv4 Echo, SMB-In, Network Discovery); enables one rule at a time; explicit master switch only | Implemented | Service, CLI and TUI tests (mock); COM path compile-checked only |
| Network Drives | List, map (persistent or session-only) and disconnect drives with WNet APIs; drive letters D-Z; no credentials on command lines or in logs | Implemented | CLI and TUI tests (mock); WNet path compile-checked only |
| Computer Naming | Current name, rename with Windows naming rules and restart warning, workgroup/domain inspection (never changed automatically) | Implemented | CLI and TUI tests (mock); rename API compile-checked only |
| Logging | Structured JSONL entries (`ts, level, op, target, old, new, result, error, confirmed, dryRun`), daily files, level filter, credential scrubbing | Implemented | Core, service, CLI and TUI tests |
| CLI | Automation interface for every command family, global `--dry-run`, aliases and exit codes | Implemented | 28 CLI tests plus manual runs on a non-Windows host |
| TUI | 13-screen ratatui/crossterm interface with background tasks, dialogs, context help and elevation flow | Implemented | 12 TUI tests via `TestBackend`; real-terminal use not yet verified |

"Automated tests (mock)" means the logic is exercised through `MockPlatform`
(in-memory system state plus a side-effect log), not against Windows APIs.
No feature is marked as verified on Windows until it is executed there.

## Screenshots

Genuine application screenshots are **not available yet**. The TUI has not
been run on a real Windows terminal in this development environment, and
mockups are not presented as real captures. The placeholder directory
[`assets/screenshots/`](assets/screenshots/README.md) lists the planned files:

```text
assets/screenshots/
├── dashboard.png
├── network.png
├── diagnostics.png
├── discovery.png
├── planner.png
├── firewall.png
└── smb.png
```

Screenshots will be added after `lanagent.exe` runs on Windows 10/11.

## Architecture

Nanaininai is a Cargo workspace with six crates. The CLI and the TUI are thin
presentation layers over one shared service layer; domain logic and platform
code are separated so that rules are testable without Windows.

```mermaid
flowchart TD
    TUI["nanaininai-tui<br/>Ratatui + Crossterm TUI, 13 screens"]
    CLI["nanaininai-cli<br/>Clap CLI, lanagent.exe entry point"]
    Services["nanaininai-services<br/>Diagnostics, Fixes, Prepare-PC, Check LAN, Discovery, AgentContext"]
    Core["nanaininai-core<br/>IP math, Validation, Planner, Models, Health, Logging, Profiles"]
    Windows["nanaininai-windows<br/>Native Windows API layer via windows-rs"]
    OS["Windows 10 / 11"]
    Tests["nanaininai-tests<br/>138 automated tests + MockPlatform"]

    TUI --> Services
    CLI --> Services
    Services --> Core
    Services --> Windows
    Windows --> OS
    Tests -.-> Core
    Tests -.-> Services
    Tests -.-> CLI
    Tests -.-> TUI
```

| Crate | Responsibility |
|---|---|
| `nanaininai-core` | Platform-independent domain logic: IPv4 math, validators, strict input whitelists, IP planner, LAN profiles, health scoring, JSONL logging with credential scrubbing, shared models and traits |
| `nanaininai-services` | Application services: 11-test diagnostic engine, fix plans, Prepare-PC pipeline, Check LAN, discovery scan loop and safety boundary, change guard, `AgentContext`, `StubPlatform`, `MockPlatform` |
| `nanaininai-windows` | Native Windows implementation (`cfg(windows)`): IP Helper adapters, Firewall COM, SCM/registry SMB, NetAPI32 shares and ACLs, WNet drives, ICMP discovery, computer naming, UAC elevation |
| `nanaininai-tui` | Ratatui + Crossterm terminal UI: 13 screens, dialogs, theme, background tasks, terminal restore and panic hook |
| `nanaininai-cli` | Clap command definitions and handlers, confirmation prompts, `lanagent.exe` binary |
| `nanaininai-tests` | Cross-crate integration tests: C# parity, services, CLI and TUI |

Rules enforced by the layout: `nanaininai-core` never depends on Windows
code; services depend only on traits; the TUI contains no networking or
system-configuration logic; CLI and TUI call the same services.

## How It Works

Every configuration change follows the same pipeline. Prepare-PC runs all
stages; individual commands run the applicable subset.

```mermaid
flowchart TD
    A["SCAN"] --> B["DIAGNOSE"]
    B --> C["PLAN"]
    C --> D["CONFIRM"]
    D --> E["APPLY"]
    E --> F["VERIFY"]
    F --> G["REPORT"]
```

| Stage | What happens |
|---|---|
| **SCAN** | Read live system state: adapters, IPv4, gateway, DNS, services, firewall rules, shares, network profile |
| **DIAGNOSE** | Run the 11-test battery; produce PASS / WARN / FAIL / SKIPPED with explanation, details, action and health deductions |
| **PLAN** | Build a complete list of planned changes. Prepare-PC considers only safe fixes: required firewall rules, file sharing, and changing a Public profile to Private on a trusted LAN |
| **CONFIRM** | Show the full plan, including warnings. Nothing is applied without an explicit `yes` / `Y` |
| **APPLY** | Check administrator mode, confirmation and dry-run flags, then perform only the approved changes |
| **VERIFY** | Re-read the affected state after applying and report the result |
| **REPORT** | Show success, warnings or failures, and write a structured JSONL log entry |

**Preview and explicit confirmation are mandatory.** The guard in the service
layer refuses any mutation when the operation is a dry run, the user has not
confirmed, or the process is not elevated. `--dry-run` follows the same code
path and stops before touching the system; it prints the plan and states that
no changes were made.

## Technology Stack

| Purpose | Technology | Notes |
|---|---|---|
| Language | Rust (edition 2021, MSRV 1.80) | Stable toolchain |
| Windows APIs | `windows` 0.101 (`windows-rs`) | IP Helper, Firewall COM, NetAPI32, WNet, SCM, Shell APIs |
| TUI | `ratatui` 0.30 + `crossterm` 0.29 | 13 screens, dialogs, `TestBackend` tests |
| CLI | `clap` 4 (derive) | Original command families, global `--dry-run` |
| Serialization | `serde` 1 + `serde_json` 1 | LAN profiles and JSONL logs |
| Errors | `thiserror` 2 | Typed core errors with user-facing messages |
| Date/time | `chrono` 0.4 | Timestamps for logs and report file names |
| Validation | `regex` 1 | Strict input whitelists |
| Build | Cargo workspace, release profile with LTO, strip and `panic = "abort"` | Target `x86_64-pc-windows-msvc` |
| Automation | GitHub Actions (`ci.yml`, `build.yml`, `release.yml`), Python 3 stdlib version manager | See [Automated Builds and Releases](#automated-builds-and-releases) |
| Logging | Custom JSONL logger in `nanaininai-core` | The `tracing` crates are not used |

## Installation

### Requirements

- Windows 10 or Windows 11, x64 (`x86_64-pc-windows-msvc` build).
- Administrator privileges only for operations that require them. Read-only
  diagnostics, planning and previews work in LIMITED mode.
- To build from source: Rust stable (1.80+), the MSVC toolchain and Windows SDK
  (Visual Studio 2022 Build Tools, Desktop development with C++), plus Python
  3.9+ for the version manager script.

### From a release

Release assets are published on the
[GitHub Releases page](https://github.com/axshuri/Nanaininai/releases):

| Asset | Purpose |
|---|---|
| `lanagent.exe` | Windows x64 executable, release build |
| `Nanaininai-vX.Y.Z-Windows-x64.zip` | Portable archive: executable, README, LICENSE, SECURITY, CHANGELOG, RELEASE-PROCESS |
| `SHA256SUMS.txt` | SHA-256 checksums for the executable and the archive |

> The Rust edition is now released as `Nanaininai v1.0.0` (see
> [Download](#download) and the
> [GitHub Releases page](https://github.com/axshuri/Nanaininai/releases)).
> Earlier releases (`v0.1.1`, `v0.1.2`) were built from the earlier C#
> implementation.

Verify a downloaded file before use:

```powershell
Get-FileHash .\lanagent.exe -Algorithm SHA256
```

### Build from source

```powershell
git clone https://github.com/axshuri/Nanaininai.git
cd Nanaininai
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

The executable is written to:

```text
target\x86_64-pc-windows-msvc\release\lanagent.exe
```

Optional build metadata for the About screen:

```powershell
$env:NANAININAI_BUILD_DATE = (Get-Date).ToUniversalTime().ToString("yyyy-MM-dd")
$env:NANAININAI_GIT_COMMIT = (git rev-parse --short HEAD)
cargo build --release --target x86_64-pc-windows-msvc
```

The binary links only Windows system DLLs. It needs no .NET runtime and no
Visual C++ redistributable. It is not statically linked and is not claimed to
be dependency-free beyond the Windows system DLLs it uses. See
[Build Instructions](docs/BUILD.md) for details.

## Usage

Run with no arguments for the interactive TUI, or use a command for automation:

```powershell
lanagent --version
lanagent scan
lanagent diagnose
lanagent health
lanagent prepare --dry-run
lanagent checklan
lanagent plan
lanagent network show
lanagent firewall status
lanagent smb status
lanagent shares list
lanagent drive list
lanagent logs
```

`lanagent --version` prints (on a Windows x64 build):

```text
Nanaininai v1.0.0
Rust Native Edition
Windows x64
```

`lanagent` with no arguments starts the TUI on Windows. On a non-Windows host
it prints a notice and exits with code 1.

### Command reference

| Command | Purpose |
|---|---|
| `lanagent` | Start the interactive TUI (Windows only) |
| `lanagent --version`, `lanagent -V` | Print version, edition and target platform |
| `lanagent scan [cidr]` | Discover devices on the local subnet (private only, `/22` max) |
| `lanagent diagnose` | Run the 11-test battery; exit code 2 when any test FAILs |
| `lanagent health` | Show the LAN health score and every deduction |
| `lanagent prepare [--dry-run]` | Run Prepare-PC: SCAN, DIAGNOSE, PLAN, CONFIRM, APPLY, VERIFY, REPORT |
| `lanagent checklan [cidr]` | Full LAN report: devices, SMB checks, conflicts, gateway, health (alias `check-lan`) |
| `lanagent plan [--profile <name>]` | IP allocation plan for a LAN profile; default is the first profile (`SCHOOL-18-PC`) |
| `lanagent network show` | IPv4 configuration of every adapter |
| `lanagent network validate <ip>/<prefix-or-mask> [gateway] [dns] [alt-dns]` | Validate a static configuration without changing anything |
| `lanagent network apply <ip>/<prefix-or-mask> [gateway] [dns] [alt-dns]` | Validate, preview, confirm, apply and verify (supports `--dry-run`) |
| `lanagent network rollback` | Show the last saved rollback snapshot, or the current configuration |
| `lanagent firewall status` | Profiles and required-rule status with hints |
| `lanagent firewall enable "<rule name>"` | Enable one specific required rule (supports `--dry-run`) |
| `lanagent firewall on` / `lanagent firewall off` | Explicit master switch for all firewall profiles (confirmation required) |
| `lanagent smb status` | SMB client/server/SMB1, file sharing and discovery status |
| `lanagent shares list` (alias `share list`) | Shares with share permissions and NTFS permissions shown separately |
| `lanagent share test <\\host\share> [--write]` | Remote read test, and optional write probe with a temporary file |
| `lanagent drive list` (alias `drives list`) | Mapped network drives |
| `lanagent logs [--level info\|warn\|error\|all] [--limit N]` | Recent structured log entries and the log file path |
| `lanagent menu` | Interactive limited-mode administrator menu |
| `lanagent help [command]` | Generated command help |

`--dry-run` is a global flag and is accepted by every configuration-changing
command. Exit codes: `0` success, `1` failure or cancellation, `2` clap errors
or diagnostic FAILs.

### Examples

```powershell
# Validate a static configuration, then preview it
lanagent network validate 192.168.10.10/24 192.168.10.1 192.168.10.1
lanagent --dry-run network apply 192.168.10.10/24 192.168.10.1 192.168.10.1 8.8.8.8

# Scan the local /24, run the full LAN check, inspect firewall and shares
lanagent scan 192.168.10.0/24
lanagent checklan 192.168.10.0/24
lanagent firewall status
lanagent shares list

# Enable one required firewall rule, test a share for write access
lanagent firewall enable "File and Printer Sharing (Echo Request - ICMPv4-In)"
lanagent share test \\192.168.10.20\SchoolShare --write
```

Example output from `lanagent plan` (run on a Linux host with the mock
platform):

```text
Profile: SCHOOL-18-PC
[WARN] Allocated addresses 192.168.10.10 - 192.168.10.27; remember to configure the matching range on the switch/router DHCP exclusions if present.

NETWORK PLANNER
Network: 192.168.10.0/24

Gateway              192.168.10.1  (gateway)
SCHOOL-PC-01         192.168.10.10
SCHOOL-PC-02         192.168.10.11
...
SCHOOL-PC-18         192.168.10.27
```

Example validation output:

```text
[PASS] configuration is valid.
```

```text
[FAIL] 192.168.10.0/24 is the network or broadcast address of its subnet and cannot be assigned to a host.
[WARN] No preferred DNS configured; hostname resolution may fail.
```

## CLI and TUI Navigation

The TUI has 13 screens: Dashboard, Network Config, IP Planner, Discovery,
Diagnostics, Check LAN, SMB / Shares, Firewall, Network Drives, Computer Naming,
Logs, Settings and About. Every screen is connected to the same services as
the CLI. Potentially slow work (diagnostics, scans, Check LAN, share tests,
confirmed changes) runs on background threads; the footer shows a spinner and
`RUNNING N background task(s)` while work is pending.

### Global keys

| Key | Action |
|---|---|
| `Tab` / `Shift+Tab` | Switch focus between the sidebar and the content pane |
| `Up` / `Down` | Move the selection in the sidebar or the active screen |
| `Enter` / `Right` (sidebar) | Open the selected screen and focus its content |
| `1`-`9` (sidebar) | Jump to screens 1-9 (Dashboard through Network Drives) |
| `F5` | Reload the current screen (Planner and Logs reload their data) |
| `?` | Context-sensitive help for the active screen; close with `Esc` or `Enter` |
| `Esc` | Leave edit mode, or return focus to the sidebar |
| `q` (sidebar) | Quit with a confirmation dialog (`y` / `Y` / `Enter` confirms) |
| `Ctrl+C` | Quit immediately |
| `e` / `E` (sidebar) | Open the elevation dialog |

### Dialogs and administrator mode

| Dialog | Keys |
|---|---|
| Confirm | `y` / `Y` / `Enter` applies the shown plan; `n` / `N` / `Esc` cancels without changes |
| Message | `Enter`, `Esc`, `Space`, `y` or `Y` closes |
| Elevation | `R` restarts as Administrator (Windows UAC prompt); `C` continues in read-only mode; `Q` / `Esc` cancels |
| Help | `Esc` or `Enter` closes |

The footer always shows the current mode: `ADMIN` or `LIMITED (read-only)`.
When started without elevation, the TUI shows a native dialog first: restart as
Administrator, continue in read-only mode, or exit. In LIMITED mode, a
mutating action opens the elevation dialog instead of applying changes.
Elevation is never silent.

### Screen shortcuts

| Screen | Keys |
|---|---|
| **Dashboard** | `r` or `F5` refreshes system info, diagnostics and health score |
| **Network Config** | `Enter` edits the focused field or runs the focused action; `Left` / `Right` select the adapter or toggle Static/DHCP; `f` load adapter values, `m` toggle Static/DHCP, `v` validate, `p` preview plan, `a` apply, `d` dry run, `r` rollback snapshot |
| **IP Planner** | `Up` / `Down` select a profile; `Enter` or `p` plan; `e` edit; `n` new profile; `s` save (confirm); `x` delete (confirm); in edit mode `Up` / `Down` move between fields, `Enter` / `Esc` finish |
| **Discovery** | `c` edit the subnet CIDR (`Enter` saves and starts the scan, `Esc` cancels); `s` scan |
| **Diagnostics** | `Up` / `Down` select a test; `r` or `F5` re-run all tests; `f` apply the recommended fix (confirm); `d` dry run of the fix |
| **Check LAN** | `Up` / `Down`, `PageUp` / `PageDown` scroll; `r` run the LAN check; `s` save the report to the Desktop (or current directory) |
| **SMB / Shares** | `r` or `F5` reload; `e` enable File and Printer Sharing (confirm); `n` new share form (`Up` / `Down` fields, `Left` / `Right` cycles access Read/Change/Full, `Enter` reviews and confirms, `Esc` cancels); `x` remove share (confirm); `t` test a remote share (`Tab` toggles Read / Read+Write, `Enter` runs, `Esc` cancels) |
| **Firewall** | `r` or `F5` reload; `e` enable the selected rule (confirm); `d` dry run; `m` master switch for all profiles (confirm) |
| **Network Drives** | `r` or `F5` reload; `m` map form (letter, remote path, persistent; `Enter` on a text row reviews and confirms; `Enter` / `Left` / `Right` on Persistent toggles; `Esc` cancels); `x` disconnect the selected drive (confirm) |
| **Computer Naming** | `e` edit the new name; `Enter` validates and reviews; `a` apply the rename (confirm); `Esc` cancels editing |
| **Logs** | `Up` / `Down`, `PageUp` / `PageDown` scroll; `l` cycle the level filter; `r` reload |
| **Settings** | `Up` / `Down` select; `Enter`, `Space`, `Left` or `Right` changes the value: scan timeout (500 / 1000 / 2000 / 3000 ms), auto-load on start, log level filter |
| **About** | Read-only: version, edition, executable, build profile, build date, git commit, target architecture and platform, backend, mode, safety summary |

## Security

Full details are in [Security](docs/SECURITY.md). The main guarantees:

- **Least privilege.** LIMITED mode is read-only: diagnostics, inspection,
  planning, previews, dry runs and LAN discovery. ADMIN mode is required to
  apply changes. Elevation uses the Windows UAC prompt and is never silent.
- **Native Windows APIs.** Adapters, firewall, SMB, shares, drives, naming and
  discovery use `windows-rs`. No PowerShell, WMIC, CMD or arbitrary shell
  commands are used. One documented exception: persistent IPv4/DHCP assignment
  calls `netsh.exe` directly with validated arguments, because no suitable
  public Win32 API is bound; DNS uses `SetInterfaceDnsSettings` with a `netsh`
  fallback.
- **Explicit confirmation.** Validate -> preview -> confirm -> apply -> verify.
  Non-interactive CLI input never auto-confirms. The service guard refuses
  mutations when the operation is a dry run, not confirmed, or not elevated.
- **Dry Run.** `--dry-run` and the TUI dry-run actions never change the system;
  they print the plan and state that no changes were made.
- **Rollback.** Before a network configuration is applied, the previous
  configuration is captured as a rollback snapshot and saved so
  `lanagent network rollback` can display it.
- **Credential redaction.** No credentials on command lines, in logs or in
  plaintext storage. Drive mapping uses the current Windows logon credentials;
  Windows may prompt natively. Credential-like log values are scrubbed, and the
  credential container wipes and zeroes memory on drop.
- **SMB safety.** SMB1 is never enabled. Shares with `Everyone + Full Control`
  are refused. Share permissions and NTFS permissions are shown separately, and
  NTFS permissions are not modified automatically when a share is created.
- **Firewall safety.** Firewall profiles are never disabled automatically, and
  Prepare-PC never turns the firewall off. Only the three required rules (ICMPv4
  Echo, SMB-In, Network Discovery) can be enabled individually. The only way to
  disable profiles is the explicit master switch after Administrator mode and
  confirmation.
- **Local subnet scanning boundaries.** Discovery accepts private subnets only
  (`10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`), clamps wider ranges to the
  `/22` block containing the address (1022 hosts maximum), and rejects public,
  loopback or malformed ranges before any packet is sent.
- **Workgroup safety.** Workgroup/domain membership is inspected only. It is
  never changed automatically.

## Automated Builds and Releases

Three GitHub Actions workflows automate checks and releases. All three have now
run successfully on the default branch (`main`); the status badges above
reflect the latest runs. The release workflow published `Nanaininai v1.0.0`.

| Workflow | Trigger | What it does |
|---|---|---|
| [`ci.yml`](.github/workflows/ci.yml) | Push to development branches, pull requests, manual dispatch | Version check, `cargo fmt --check`, clippy (host and Windows target), tests, Windows release build, PE x64 validation, real `lanagent.exe --version` check, CI artifact. Never creates releases |
| [`build.yml`](.github/workflows/build.yml) | Manual dispatch | Windows x64 release build, binary validation, `--version` check, SHA-256 file, `Nanaininai-Windows-x64` artifact |
| [`release.yml`](.github/workflows/release.yml) | Manual dispatch with `confirm: RELEASE`, or a `vX.Y.Z` tag push | Tests, build, binary validation, ZIP packaging, checksums, release notes from commits, tag creation, GitHub Release, asset verification |

```mermaid
flowchart TD
    A["Push to development branch / Pull request"] --> B["CI workflow (ci.yml)"]
    B --> C["fmt, clippy, tests"]
    C --> D["Windows x64 release build"]
    D --> E["CI artifact - no release"]

    M["Manual build.yml dispatch"] --> N["Nanaininai-Windows-x64 artifact"]

    R["Approved release.yml dispatch (confirm: RELEASE) or vX.Y.Z tag"] --> T["Tests, build, binary validation"]
    T --> U["ZIP + SHA256SUMS.txt"]
    U --> V["Tag + GitHub Release + asset verification"]
```

**Versioning.** [`version.yml`](version.yml) is the single authoritative version
source. It is synchronized with the workspace `Cargo.toml`, and every crate
inherits `version.workspace = true`. The application reads
`CARGO_PKG_VERSION`, so `--version`, the About screen, the release tag and the
archive name stay consistent.

```text
version-manager.py show      # print current version and target
version-manager.py check     # validate version.yml and Cargo.toml synchronization
version-manager.py propose   # read-only: classify Conventional Commits since the last tag
version-manager.py apply     # requires --approve or NANAININAI_RELEASE_APPROVED=1
```

**Release assets.** `lanagent.exe`,
`Nanaininai-vX.Y.Z-Windows-x64.zip`, and `SHA256SUMS.txt`. Release title:
`Nanaininai vX.Y.Z`. Tag: `vX.Y.Z`.

**Safeguards.** Releases are never published from pull requests or failed
builds. Manual releases require the exact confirmation input `RELEASE`.
`contents: write` is granted only to the `publish` job. Workflow and job
concurrency groups prevent duplicate concurrent publications. An existing
release is never overwritten, and an existing tag is never reused. Tests,
binary validation or asset verification failures stop the release.

Release details, rollback procedure and permissions are in
[Release Process](docs/RELEASE-PROCESS.md).

## Roadmap

- [x] Repository audit and C# to Rust migration mapping
- [x] Rust workspace, core domain logic and 138-test automated suite (mock platform)
- [x] Native Windows platform adapters implemented and compile-checked for `x86_64-pc-windows-msvc`
- [x] CLI parity: all command families, aliases and global `--dry-run`
- [x] TUI with 13 screens, dialogs, context help and background tasks (rendering tested via `TestBackend`)
- [x] Version metadata and `scripts/version-manager.py`
- [x] GitHub Actions workflows authored (`ci.yml`, `build.yml`, `release.yml`)
- [x] First Windows CI run: `lanagent.exe` linked, tests and the `--version` check passed on `windows-latest`
- [ ] Real Windows runtime verification of the native platform layer (smoke-tested in CI; broader scenario validation pending)
- [ ] Multi-PC integration scenarios A, B and C ([Integration Testing](docs/INTEGRATION-TESTING.md))
- [ ] Real-terminal TUI review and genuine screenshots
- [x] First Rust GitHub Release (`Nanaininai v1.0.0`)

## Contributing

1. Fork the repository and create a topic branch from `main`, for example
   `feat/tui-firewall-columns` or `fix/ip-validator`.
2. Follow the existing architecture: domain rules belong in
   `nanaininai-core`, coordination in `nanaininai-services`, Windows API calls
   in `nanaininai-windows`, and only presentation in the TUI and CLI. Do not
   add business logic to the TUI.
3. Keep the safety rules intact: no shell execution, no automatic firewall
   disabling, no SMB1, no `Everyone + Full Control` shares, no scanning
   outside private local subnets, and no credentials in arguments or logs.
4. Use Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, ...). Breaking
   changes use `!` or a `BREAKING CHANGE:` footer. The version manager derives
   release proposals from these subjects.
5. Run the checks before opening a pull request:

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo clippy -p nanaininai-windows -p nanaininai-cli -p nanaininai-tui --target x86_64-pc-windows-msvc -- -D warnings
cargo test --workspace
python scripts/version-manager.py check
```

On Linux or macOS, replace `python` with `python3` and prefix `cargo`
commands with `export PATH="$HOME/.cargo/bin:$PATH"` if Rust is installed
through rustup. Formatting, clippy and all 138 tests currently pass on the
Linux host; the Windows-target clippy command is a type-check only, not a full
link.

6. Update the relevant documentation (including `README.fa.md` and
   `README.ru.md` when user-facing behaviour changes) and keep the English
   README authoritative.
7. Open a pull request describing the change, the checks you ran and any
   Windows verification you could not perform.

## Documentation

| Document | Contents |
|---|---|
| [Architecture](docs/ARCHITECTURE.md) | Workspace layout, crate boundaries, native API mapping, concurrency and terminal handling |
| [Migration Audit](docs/RUST-MIGRATION-AUDIT.md) | Audit of the original C# implementation and C# to Rust component mapping |
| [Feature Parity](docs/FEATURE-PARITY.md) | Feature-by-feature parity checklist and unresolved items |
| [Implementation Status](docs/IMPLEMENTATION-STATUS.md) | Status table and verification levels |
| [Security](docs/SECURITY.md) | Privilege model, change pipeline, firewall, SMB, scanning, credentials and limitations |
| [Integration Testing](docs/INTEGRATION-TESTING.md) | Automated test coverage and manual Windows scenarios A, B and C |
| [Build Instructions](docs/BUILD.md) | Reproducible build steps, metadata, runtime dependencies and verification status |
| [Release Process](docs/RELEASE-PROCESS.md) | Versioning policy, commit rules, workflows, release assets and rollback |
| [Changelog](docs/CHANGELOG.md) | Release history |

Translations: [فارسی](README.fa.md) &middot; [Русский](README.ru.md). The English
README is authoritative.

## License

Nanaininai is released under the [MIT License](LICENSE).

The original C# implementation is kept under [`legacy/csharp/`](legacy/csharp/)
as the behavioral reference and is not part of the Rust build. Third-party
crates retain their own licenses.
