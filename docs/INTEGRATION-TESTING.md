# Integration Testing Guide (on Windows)

Status: **not yet executed in this environment.** This document preserves the
manual integration scenarios of the original project and adds the automated
checks that exist in the Rust workspace. The Windows-specific runtime checks
must be run on real Windows 10/11 machines (or the `windows-latest` CI runner
for the smoke checks). Never run destructive integration tests against a real
machine without explicit authorization.

## Automated tests (any OS, mock platform)

```bash
cargo test --workspace
python3 scripts/version-manager.py check
```

The suite (138 tests) covers:

| Suite | Focus |
|---|---|
| `nanaininai-core` unit tests | IP math, validation, planner, strict input, health, logging, profiles |
| `nanaininai-services` unit tests | Stub platform behaviour |
| `nanaininai-tests::core_parity` (50) | C# behavior parity: IP rules, planner, profiles, strict input, health, redaction, logging |
| `nanaininai-tests::services` (34) | Diagnostics (healthy/unhealthy), fixes, Prepare-PC, dry-run, guard, Check LAN, discovery clamp, mock effects |
| `nanaininai-tests::cli` (28) | Every CLI command family, dry-run, confirmation refusal, exit codes, version banner |
| `nanaininai-tests::tui` (12) | App state, screen rendering via `TestBackend`, dialogs, elevation gate, background tasks, settings effects |
| `nanaininai-cli` lib test | Argument parsing and aliases |

These use `MockPlatform` (in-memory system state plus a side-effect log), so
they prove domain/service/CLI/TUI logic and safety gates, **not** Windows API
behaviour.

On the `windows-latest` CI runner, the same `cargo test --workspace` run also
compiles the `nanaininai-windows` crate under `cfg(windows)` and runs the tests
with the host target, followed by a release build and a real
`lanagent.exe --version` execution. Even that is a smoke check, not a substitute
for the scenarios below.

## Environment matrix

| Scenario | Machines | Notes |
|---|---|---|
| A. Single PC | 1 (Windows 11 Pro) | Basics, no server peer |
| B. Workgroup trio | 3 (PC-01 Win10 Pro, PC-02 Win11 Pro, PC-03 Win11 Home) | Mixed OS versions |
| C. Full school LAN | 18 PCs + switch + router | SCHOOL-18-PC profile |

All machines: Ethernet to one switch, optional router at `192.168.10.1`,
workgroup `SCHOOL`, IPv4 range `192.168.10.10` - `192.168.10.27`.

Use the release executable `lanagent.exe` (or `cargo build --release --target
x86_64-pc-windows-msvc`). Copy it to a USB stick or UNC-accessible staging
folder. Log files: `C:\ProgramData\Nanaininai\logs\lanagent-YYYYMMDD.log`.

## 0. Automated gates to run first on each Windows machine

1. `lanagent.exe --version` prints `Nanaininai vX.Y.Z` / `Rust Native Edition` /
   `Windows x64` and exits 0.
2. `lanagent diagnose` runs read-only without admin; every test has status,
   explanation, details and action.
3. `lanagent logs` shows structured JSONL entries and a log file path.
4. Regression checks from the mock suite should also hold on Windows:
   `--dry-run` never changes state; non-interactive stdin does not confirm.

## A. Single PC checklist

1. `lanagent` - TUI opens in **LIMITED** mode; choose *Continue in Read-Only
   Mode*.
   - [ ] Dashboard shows computer name, edition, admin status, mode, adapter,
     status, IPv4, gateway, DNS, profile, health score.
   - [ ] Every health deduction has a visible reason.
   - [ ] `E` opens the elevation dialog; `R` launches UAC and the elevated
     instance shows ADMIN; `Q`/Esc cancels without elevating.
2. `lanagent diagnose` - all read-only tests produce `PASS`/`WARN`/`FAIL`/
   `SKIPPED` with explanations.
3. `lanagent network show` - matches `ipconfig /all`.
4. `lanagent network validate 192.168.10.10/24 192.168.10.1 192.168.10.1` - PASS.
5. `lanagent network validate 192.168.10.10/24 192.168.20.1` - FAIL (gateway
   outside subnet).
6. `lanagent network validate 192.168.10.0/24 192.168.10.1` - FAIL (network
   address).
7. `lanagent checklan` - report renders, no crash when alone on the LAN.
8. `lanagent firewall status` - shows Domain/Private/Public profiles and
   required-rule status.
9. `lanagent prepare --dry-run` - prints planned changes and states
   **No changes were made.** Nothing on the system changed.
10. `lanagent firewall off --dry-run` / `lanagent network apply ... --dry-run` -
    no changes, no elevation prompt.
11. Terminal resize: shrink/grow the window; layout reflows; `q` restores the
    terminal cursor and screen. Kill the process (Ctrl+C) and confirm the
    terminal is restored.

## B. Trio (PC-01/02/03) checklist

1. **Elevation flow**: run on PC-01, pick *Restart as Administrator*, accept
   UAC, verify the status bar shows **ADMIN**.
2. **Static apply**: on PC-02 with a DHCP-leased `192.168.10.12`:
   - Network screen -> Static, `192.168.10.12/24`, GW `192.168.10.1`,
     DNS `192.168.10.1`.
   - [ ] Preview lists exactly: address, gateway, DNS changes.
   - [ ] After apply, `lanagent network show` matches; ping PC-01 works.
   - [ ] Rollback snapshot saved and logged (`lanagent network rollback`,
     `lanagent logs`).
   - [ ] `lanagent network rollback` after reboot shows the last snapshot and
     the current live configuration.
3. **Firewall rule**: disable *File and Printer Sharing (SMB-In)* on PC-03 via
   Windows settings.
   - [ ] `lanagent diagnose` on PC-01 flags it; `lanagent firewall status`
     shows it disabled.
   - [ ] From PC-03 the fix dialog previews and enables **only that rule**
     (verify in `wf.msc` that all three profiles stay enabled).
4. **ICMP case**: block ICMP Echo inbound on PC-03 (keep SMB reachable).
   - [ ] `checklan` reports the device as reachable (TCP-only), with a message
     like "reachable over TCP but did not answer ICMP".
   - [ ] Recommended fix enables the ICMPv4 Echo rule, not the firewall.
5. **Network profile**: set PC-02 profile to Public.
   - [ ] Diagnostic warns; fix offers Private **with confirmation**.
6. **Sharing**: create share `SchoolShare` on `D:\SchoolShare` (Read,
   Authenticated Users).
   - [ ] `lanagent shares list` shows the share plus share permissions and NTFS
     permissions **separately**.
   - [ ] `lanagent share test \\PC-02\SchoolShare --write` from PC-01: read
     passes, write denied with a permission reason.
   - [ ] Creating a share as Everyone + Full Control is refused.
   - [ ] `lanagent smb status` shows SMB1 disabled/not enabled (never changed).
7. **Drives**: map `Z:` -> `\\PC-02\SchoolShare` on PC-01 (persistent).
   - [ ] `lanagent drive list` shows it; disconnect works.
   - [ ] Malformed share name is rejected; nonexistent share yields a
     human-readable error (path not found guidance).
   - [ ] `lanagent logs` contains no password or token material.
8. **Naming**: rename PC-03 to `SCHOOL-PC-03`; warning about restart is shown;
   the name applies after reboot.
9. **Workgroup**: put PC-03 in `WORKGROUP`; diagnostics/Prepare-PC flag the
   mismatch and show info only - the workgroup is never changed.
10. **Master firewall switch**: `lanagent firewall off` requires ADMIN and
    confirmation; `lanagent firewall on` restores profiles. No diagnostic,
    fix, or Prepare-PC run ever disables a profile.

## C. Full 18-PC school scenario

1. On the admin PC: `lanagent plan` -> `SCHOOL-18-PC` plan lists
   `SCHOOL-PC-01` ... `SCHOOL-PC-18` on `.10` ... `.27`, gateway reserved, no
   duplicates.
2. For each PC i: apply static config from the plan (CLI or TUI), rename to
   `SCHOOL-PC-XX`, join workgroup `SCHOOL`, reboot.
3. From PC-01: `lanagent checklan`
   - [ ] 18 devices found, all ONLINE, gateway listed.
   - [ ] No duplicate-IP conflicts.
   - [ ] Score reflects intentional deviations with explicit deductions.
4. Create `SchoolShare` on PC-01, map `Z:` on all others, test read + write.
5. Disconnect the switch uplink for one PC and re-run `checklan` - verify
   OFFLINE status and an issue line. Separate a TCP-only device from offline.
6. Verify log files contain structured entries (`ts, level, op, target, old,
   new, result, error, confirmed, dryRun`) and **no password/token material
   anywhere**.
7. Verify scanning boundaries: public CIDR is rejected; `/16` is clamped to the
   `/22` block containing the address.

## Regression guards (must stay true)

- `lanagent firewall off` (master switch) runs only from the explicit control,
  always after ADMIN + warning + confirmation. No automatic code path (fixes,
  Prepare-PC, dry-run, diagnostics) ever turns firewall profiles off.
- No share can be created with Everyone + Full Control.
- Every change follows validate -> plan preview -> explicit confirmation ->
  (elevation) -> apply -> verify.
- `--dry-run` never touches the system.
- Scans are restricted to the user-selected private local subnet (hard-capped
  at `/22`).
- SMB1 is never enabled; workgroup is never auto-changed; credentials never
  appear on command lines or in logs.

## Known unverified items in this environment

- Any execution of `nanaininai-windows` functions against the real OS.
- All scenarios above (A, B, C) and the CI workflows.
- Linking and running `lanagent.exe` (done by CI on `windows-latest`).
