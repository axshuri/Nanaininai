# Security Model

Nanaininai changes operating-system configuration. Every capability is
constrained so that a mistake or a bug cannot silently weaken a machine.

## Privilege model

Two modes, mirroring the original implementation:

| Mode | Entry | Capabilities |
|---|---|---|
| LIMITED | Start without elevation and choose *Continue in Read-Only Mode* | Diagnose, inspect adapters, scan the local subnet, health report, IP planning, policy/profile editing, previews, dry runs, logs |
| ADMIN | Start elevated (UAC) via *Restart as Administrator* | Everything in LIMITED plus applying approved network changes, firewall rule changes, SMB/share changes, drive mapping, computer rename |

- Elevation is **never silent**. Starting the TUI without elevation shows:
  `Administrator privileges are required for configuration changes.`
  with `[Restart as Administrator] [Continue in Read-Only Mode] [Cancel]`.
- Inside the TUI, any privileged action requested in LIMITED mode opens the same
  three-option dialog (`R` / `C` / `Q`); nothing is applied.
- The elevation restart uses `ShellExecuteW` with the `runas` verb. The new
  process is a separate elevated `lanagent.exe`; the original exits.
- Backend enforcement: `guard_change` in `nanaininai-services/src/platform.rs`
  is called by every mutating platform operation (both the Windows
  implementation and the mock) and refuses when any of these is true:
  `ctx.dry_run`, not elevated, or not `user_confirmed`.

## Change pipeline

Every configuration change follows:

```text
validate -> preview -> explicit confirm -> (elevation check) -> apply -> verify -> log
```

- CLI confirmation reads a line from the terminal; when stdin/stdout is not a
  TTY the prompt returns "no" (never auto-confirms).
- TUI confirmation is a modal dialog showing the complete plan; `Y`/Enter
  applies, `N`/Esc cancels without applying.
- `--dry-run` is available on every changing CLI command and many TUI screens.
  Dry runs call the same code path with `OperationContext { dry_run: true }`
  and return before any system call. They never modify state.
- `prepare --dry-run` shows the complete planned changes and states
  "No changes were made."

## Firewall safety

- Firewall profiles (Domain, Private, Public) are **never disabled
  automatically** - not by diagnostics, not by Prepare-PC, not by fixes.
- The agent can enable one specific required rule at a time:
  `File and Printer Sharing (Echo Request - ICMPv4-In)`,
  `File and Printer Sharing (SMB-In)`, `Network Discovery (LLMNR-UDP-In)`,
  verified against the managed rule list. Any other rule name is rejected.
- The only way to disable firewall profiles is the explicit master switch
  (`lanagent firewall off` or TUI Firewall `[m]`), which:
  - requires ADMIN;
  - shows a warning that all profiles will be disabled;
  - requires explicit confirmation;
  - is logged.
  No automatic workflow calls it.

## SMB and share safety

- SMB1 is never enabled. Enabling file sharing starts/ensures the `Server`
  (LanmanServer) service, keeps SMB2 on, and reports SMB1 state as-is.
- Share creation refuses `Everyone + Full Control` (case-insensitive) in both
  the Windows implementation and the mock.
- New shares grant access only to the identities supplied (default
  `Authenticated Users`, Read or Change). The default `Everyone: Read` share
  grant is replaced by the computed DACL.
- Share creation modifies only share-level permissions. NTFS permissions of the
  folder are inspected and displayed separately and are **not** modified
  automatically.
- Removing a share deletes only the share; the folder and its files are kept.
- Share and local paths are validated with strict whitelists before reaching
  NetAPI32 or file APIs.

## Network scanning boundary

- Only private IPv4 LAN subnets are allowed: `10.0.0.0/8`, `172.16.0.0/12`,
  `192.168.0.0/16`.
- Prefixes wider than `/22` are clamped to the `/22` block containing the
  address (at most 1024 addresses / 1022 usable hosts per scan).
- Public, loopback, link-local, multicast or malformed CIDRs are rejected with
  an explanatory error before any packet is sent.
- Scanning never leaves the selected local subnet; there is no remote or
  internet scanning feature.
- `checklan` applies the same sanitizer to the detected or supplied subnet.

## Network configuration safety

- Static configuration validation (preserved from the original): valid IPv4,
  prefix 0-32 (or dotted mask), network/broadcast address rejected, reserved
  addresses rejected, gateway must be inside the subnet, gateway must not equal
  the PC address, gateway must not be network/broadcast, DNS format checked,
  duplicate-IP conflicts rejected when a known-IP list is supplied.
- Adapter names are validated (`StrictInput::is_valid_adapter_name`) before
  being passed to any API or the `netsh` fallback.
- Only the selected adapter is modified; unrelated adapters are never touched.
- Before applying, the previous configuration is captured as a rollback snapshot
  and persisted to `%ProgramData%\Nanaininai\last-rollback.json` (Windows) so
  `lanagent network rollback` can show it.
- After applying, the adapter is re-read and the resulting configuration is
  verified and reported.

## Computer naming and workgroup

- Computer names are validated: 1-15 characters, letters/digits/hyphens, must
  not start with a hyphen, no spaces.
- Rename requires ADMIN, confirmation, and displays a restart-required warning.
- Workgroup/domain membership is inspected only. Nanaininai **never changes the
  workgroup or joins/leaves a domain**.

## Credentials

- No credentials are accepted on CLI command lines.
- The drive mapping UI/CLI uses the current Windows logon credentials
  (`WNetAddConnection2W` with no explicit credential structure). Windows may
  prompt natively. There is no password field, no password storage and no
  plaintext credential file.
- `CredentialSet` in `nanaininai-core` wipes and zeroes its password buffer on
  drop and redacts it in `Debug`.
- The logger scrubs credential-like patterns (`password=`, `pwd=`, `token=`,
  `secret=`, `api_key=`) in every text field before storing or writing an entry.

## Input validation

Strict validators (`nanaininai-core/src/network/strict_input.rs`) gate values
that reach system APIs:

| Value | Rule |
|---|---|
| Share name | `^[A-Za-z0-9][A-Za-z0-9._-]{0,79}$` |
| Local path | absolute NTFS path `X:\...`, no `< > : " / \ | ? *` or control chars; UNC rejected |
| UNC path | `\\host\share[\sub...]`, host `[A-Za-z0-9.-]{1,253}`, 1-8 segments |
| Computer name | `^[A-Za-z0-9][A-Za-z0-9-]{0,14}$` |
| Identity | 1-120 chars, no `" CR LF ; | & $` |
| Drive letter | single letter `D:`-`Z:` (A/B reserved, C is the system drive) |
| Adapter name | 1-256 chars, no `"` CR LF |
| Chain input | validated fields, never concatenated into a shell command line |

## No shell execution

- Normal operations use native Windows APIs through `windows-rs`.
- No PowerShell, WMIC, WMI scripting, CMD or arbitrary external executables.
- Documented limitation: persistent IPv4/DHCP assignment uses `netsh.exe`
  directly (via `Command::new("netsh")`, no shell) with validated adapter name
  and validated IPv4/prefix/gateway values, because the classic `INetCfg` COM
  API is not bound in `windows-rs` and `AddIPAddress` only creates temporary
  addresses. DNS uses native `SetInterfaceDnsSettings` with a `netsh` fallback.
- No remote-control, backdoor, hidden network listener or telemetry exists.

## Logging

- Structured JSONL at `C:\ProgramData\Nanaininai\logs\lanagent-YYYYMMDD.log`.
- Fields: `ts, level, op, target, old, new, result, error, confirmed, dryRun`.
- `confirmed` and `dryRun` make it auditable whether a change was user-approved.
- Secrets are scrubbed before entries are stored in memory or written to disk.
- Log files are plain text; protect the directory with normal Windows ACLs
  (`ProgramData` restricts creation to administrators by default).

## Known limitations and residual risks

- Running `lanagent.exe` as Administrator gives the process full local admin
  rights; only use it on machines and networks you administer.
- Share permission changes use NetAPI32 security descriptors; unusual existing
  ACEs or protected DACLs are reported rather than silently rewritten.
- The Windows Firewall COM API may fail or hide rules in some hardened or
  third-party firewall configurations; those failures are reported, never
  bypassed by disabling the firewall.
- `netsh` fallback inherits the behaviour of the Windows command (e.g. it sets
  the address on the named interface); its arguments are validated before use.
- The automatic test suite uses a mock platform; native Windows behaviour must
  be verified with the manual checklist in `docs/INTEGRATION-TESTING.md`.
