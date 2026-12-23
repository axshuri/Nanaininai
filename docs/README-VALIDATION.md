# README Validation Report

Date: 2026-12-23
Scope: `README.md`, `README.fa.md`, `README.ru.md`, `assets/banner.svg`,
`assets/screenshots/README.md`.

## Sources checked before writing

- Rust workspace (`Cargo.toml`, crate sources) for dependencies, versions and
  features. `tracing` is not used and is therefore not listed in the README.
- CLI arguments (`crates/nanaininai-cli/src/arguments.rs`) and `lanagent --help`
  output; every documented command, alias and flag exists in the parser.
- `lanagent --version` executed on Linux; on a non-Windows host the third line
  reads `Linux`. The README shows the Windows x64 output and says so.
- `lanagent plan`, `network validate` (valid and invalid input) executed on
  Linux to capture representative output.
- TUI key handlers (`crates/nanaininai-tui/src/app.rs`) and screen help strings
  for all documented shortcuts and dialog keys.
- Services (`prepare_pc.rs`, `fix_service.rs`, `diagnostic_engine.rs`) for the
  pipeline description, the 11 diagnostic tests and the three Prepare-PC fixes.
- `.github/workflows/{ci,build,release}.yml`, `version.yml`,
  `scripts/version-manager.py` and `docs/*` for the automation sections.
- GitHub REST API metadata for `axshuri/Nanaininai` (public, default branch
  `main`, existing releases `v0.1.1` and `v0.1.2` from the C# line).

## Local links and anchors

| File | Local links | Anchor links | Missing |
|---|---|---|---|
| `README.md` | 33 | 17 | 0 |
| `README.fa.md` | 34 | 17 | 0 |
| `README.ru.md` | 34 | 17 | 0 |
| `assets/screenshots/README.md` | 0 | 0 | 0 |

Anchors were compared with GitHub-style heading slugs (including Persian and
Cyrillic headings and duplicate numbering). All local files referenced exist:
docs (`ARCHITECTURE`, `RUST-MIGRATION-AUDIT`, `FEATURE-PARITY`,
`IMPLEMENTATION-STATUS`, `SECURITY`, `INTEGRATION-TESTING`, `BUILD`,
`RELEASE-PROCESS`, `CHANGELOG`), `LICENSE`, `version.yml`,
`.github/workflows/*.yml`, `assets/banner.svg`, `assets/screenshots/README.md`,
`README.fa.md`, `README.ru.md`, `legacy/csharp/`.

## External links and badges

18 unique external URLs were requested on 2026-12-23; all returned HTTP 200.

| Badge / link | Type | Result |
|---|---|---|
| Rust 1.80+ | static Shields.io | 200 |
| Windows 10 \| 11 | static Shields.io | 200 |
| License MIT | static Shields.io | 200 |
| version 1.0.0 | static Shields.io (`version.yml`) | 200 |
| Platform Windows x64 | static Shields.io | 200 |
| Architecture x86_64 | static Shields.io | 200 |
| CI | dynamic Shields.io workflow status (`ci.yml`) | 200 |
| Windows build | dynamic Shields.io workflow status (`build.yml`) | 200 |
| Release workflow | dynamic Shields.io workflow status (`release.yml`) | 200 |
| Latest GitHub release | dynamic Shields.io release (`github/v/release`) | 200 |
| Stars / Forks / Open issues | dynamic Shields.io repository metrics | 200 |
| `rust-lang.org`, GitHub repository, releases, forks, issues | links | 200 |

Notes on dynamic badges:

- Workflow files are not yet on the `main` branch, so the three workflow status
  badges currently read "repo or workflow not found". They will update after
  the workflows are pushed. The README states that no workflow has run yet.
- The latest-release badge currently shows `v0.1.2`, which belongs to the C#
  implementation. The README explains this and does not claim a Rust release.
- GitHub metadata reported no detected license on `main`; the README uses a
  static MIT badge that matches the `LICENSE` file in this branch.

## Mermaid diagrams

Three diagrams in `README.md`: architecture flow, Prepare-PC pipeline, and the
CI/build/release pipeline. The same three diagrams appear in both translations
(identical blocks, checked programmatically). Each diagram was sent to
`mermaid.ink` for parsing/rendering and returned HTTP 200 with an image
response.

## GitHub Markdown rendering

All three README files were rendered through the GitHub Markdown API
(`POST /markdown`, mode `gfm`, context `axshuri/Nanaininai`):

| File | Rendered size | H1 | H2 | Tables | Badge images |
|---|---|---|---|---|---|
| `README.md` | 68,723 bytes | 1 | 16 | 11 | 13 |
| `README.fa.md` | 67,740 bytes | 1 | 16 | 11 | 13 |
| `README.ru.md` | 72,168 bytes | 1 | 16 | 11 | 13 |

The centered HTML header (banner, title, tagline, badges, language links) is
valid and balanced in all three files. No raw HTML leaked as text.

## Banner

- File: `assets/banner.svg` (3,636 bytes, 1280 x 300, no external references or
  embedded fonts).
- XML well-formedness checked with Python `ElementTree`.
- Rendered to PNG with `@resvg/resvg-js` using DejaVu fonts (the sandbox has no
  system fonts) and inspected visually: wordmark, subtitle, accent rule and
  node network render as intended.
- Not verified on GitHub itself; GitHub resolves the SVG font stack with system
  fonts (Segoe UI, Arial, sans-serif).

## Screenshots

No screenshots exist. `assets/screenshots/README.md` explains the placeholder
and lists the planned files. No mockups were generated or linked from the
README.

## CLI documentation cross-check

Every command and flag in the README exists in `arguments.rs` / `main.rs`:
`scan [cidr]`, `diagnose`, `health`, `prepare [--dry-run]`, `checklan [cidr]`
(alias `check-lan`), `plan [--profile]`, `network show|validate|apply|rollback`,
`firewall status|enable|on|off`, `smb status`, `shares list` (alias `share`),
`share test`, `drive list` (alias `drives`), `logs [--level] [--limit]`, `menu`,
`help`, `--version` / `-V`, global `--dry-run`.

## Remaining gaps

- Live rendering on GitHub after pushing the branch (badges, relative links,
  Mermaid client-side rendering) was not observed.
- Workflow status badges and the first Rust release will only become meaningful
  after the workflows run on GitHub.
- Genuine TUI screenshots remain pending real Windows execution.
- Translations are complete and structurally synchronized, but a native-speaker
  review is recommended before publishing.
