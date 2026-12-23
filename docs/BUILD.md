# Build Guide

## Producing `lanagent.exe`

### Requirements

| Tool | Version | Notes |
|---|---|---|
| Rust | stable (1.80+) | `rustup target add x86_64-pc-windows-msvc` |
| MSVC toolchain | Visual Studio 2022 Build Tools (Desktop C++ workload) | Linker and Windows SDK import libraries |
| Python | 3.9+ | Only for `scripts/version-manager.py` |

On Linux/macOS the same target can be cross-compiled with `cargo-xwin` or a
full MSVC-compatible linker setup; the supported and CI-verified build host is
`windows-latest`.

### Commands

```bash
rustup target add x86_64-pc-windows-msvc
cargo build --release --target x86_64-pc-windows-msvc
```

Output:

```text
target/x86_64-pc-windows-msvc/release/lanagent.exe
```

The release profile (`Cargo.toml`):

```toml
[profile.release]
opt-level = 3
lto = true
codegen-units = 1
panic = "abort"
strip = true
```

### Build metadata

The version comes from `version.yml` -> workspace `Cargo.toml` version ->
`CARGO_PKG_VERSION` (no hard-coded version anywhere else). Two optional
environment variables inject build metadata shown in `lanagent --version`
(version line only) and on the TUI About screen:

```bash
export NANAININAI_BUILD_DATE="$(date -u +%Y-%m-%d)"
export NANAININAI_GIT_COMMIT="$(git rev-parse --short HEAD)"
cargo build --release --target x86_64-pc-windows-msvc
```

CI sets both on every build. Local builds show `unknown` for build date and
commit unless the variables are set.

## Runtime dependencies

- The binary is a native `x86_64-pc-windows-msvc` executable. It has **no .NET
  or Visual C++ redistributable requirement**; it links only against Windows
  system DLLs (kernel32, advapi32, iphlpapi, mpr, netapi32, ws2_32, ole32,
  oleaut32, shell32, user32, etc.) through `windows-rs` raw-dylib/import
  linking.
- "Self-contained" here means: no managed runtime, no external tools required
  for normal operation, single `.exe` file.
- It is not claimed to be statically linked: Windows system DLLs are used as
  provided by the OS. Windows 10 and Windows 11 x64 ship all of the DLLs used.
- Target support: Windows 10 and Windows 11, x64. ARM64 is not a release target.

## Reproducible builds

- `Cargo.lock` is committed and should not be regenerated casually.
- The GitHub Actions workflows use `dtolnay/rust-toolchain@stable` and
  `Swatinem/rust-cache@v2` and build with `cargo build --release --target
  x86_64-pc-windows-msvc`.
- Release archives are generated reproducibly from the same commit by
  `build.yml` / `release.yml`; SHA-256 checksums are attached.
- To pin the toolchain exactly, create `rust-toolchain.toml` with a specific
  `channel`; the repository intentionally tracks stable so CI picks up patch
  releases. Record the Rust version used for a release in the release notes if
  bit-for-bit reproducibility is required.

## Verification performed

| Check | Where | Result |
|---|---|---|
| `cargo fmt --all -- --check` | Linux sandbox | Passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | Linux sandbox | Passed |
| `cargo clippy -p nanaininai-windows -p nanaininai-cli -p nanaininai-tui --target x86_64-pc-windows-msvc -- -D warnings` | Linux sandbox | Passed (type-check only, no linking) |
| `cargo test --workspace` | Linux sandbox | Passed (mock platform) |
| `cargo check -p nanaininai-windows --target x86_64-pc-windows-msvc` | Linux sandbox | Passed |
| Linking `lanagent.exe` (MSVC) and running it | Not available in the sandbox | **Not verified here** - performed by `ci.yml`, `build.yml`, `release.yml` on `windows-latest` |
| Windows runtime / multi-PC integration tests | Not available in the sandbox | **Not verified here** - see `docs/INTEGRATION-TESTING.md` |

The Linux sandbox has no MSVC linker libraries (`dbghelp.lib`,
`synchronization.lib`, Windows SDK import libraries), so the final executable
link and the Windows runtime checks were not executed locally. Do not treat a
successful `cargo check` for the Windows target as proof that Windows runtime
behaviour works; run the integration checklist on real hardware.

## CI and release

- `.github/workflows/ci.yml` - fmt, clippy (host + Windows target), tests,
  release build on `windows-latest`, PE x64 validation and a real
  `lanagent.exe --version` smoke run, artifact upload (never creates releases).
- `.github/workflows/build.yml` - manual Windows release build with binary
  validation, SHA-256 and `Nanaininai-Windows-x64` artifact.
- `.github/workflows/release.yml` - approved release: tests, build, package,
  checksums, release notes from commits, tag + GitHub Release, asset
  verification. See `docs/RELEASE-PROCESS.md`.
