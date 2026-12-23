# Release Process

> Current status: the version manager has been executed locally (`show`,
> `check`, `propose`, approval-gate refusal). The GitHub Actions workflows have
> been authored but **no workflow run has occurred yet**, so no release has
> been produced by CI. Do not treat the pipeline as operational until a real
> run on `windows-latest` succeeds and the release assets are verified.

## 1. Versioning policy

- Semantic Versioning: `MAJOR.MINOR.PATCH`.
- `version.yml` at the repository root is the single authoritative source:

  ```yaml
  project:
    name: Nanaininai
    executable: lanagent.exe
  version:
    major: 1
    minor: 0
    patch: 0
  release:
    channel: stable
    prerelease: false
  build:
    target: x86_64-pc-windows-msvc
    profile: release
  ```

- Synchronization chain: `version.yml` -> workspace `Cargo.toml`
  `[workspace.package] version` -> every crate inherits
  `version.workspace = true` -> `nanaininai-core/src/version.rs` reads
  `env!("CARGO_PKG_VERSION")` -> `lanagent --version`, TUI About screen and
  release tag/archive names. `python3 scripts/version-manager.py check` verifies
  the chain.

### Increment rules (Conventional Commits since the previous `v*` tag)

| Commit | Effect |
|---|---|
| `feat:` | MINOR |
| `fix:`, `perf:`, `revert:` | PATCH |
| `feat!:`, any `type!:` or `BREAKING CHANGE:` footer | MAJOR |
| `docs:`, `test:`, `chore:`, `ci:`, `build:`, `refactor:`, `style:` | No release |
| Non-conventional / unclassified subjects | Ignored by the proposal; use an explicit `--version` if a release is intended |

Changes are inspected since the previous release tag (`git describe --tags
--abbrev=0 --match 'v[0-9]*'`). A version is never incremented just because a
file changed, and documentation-only changes produce no release.

## 2. Version manager (`scripts/version-manager.py`)

Standard library only; run from anywhere inside the repository.

| Command | Behaviour |
|---|---|
| `show` | Prints project, executable, version, tag, channel, target, `Cargo.toml` version |
| `check` | Validates `version.yml` fields, target/executable invariants, `Cargo.toml` synchronization, crate inheritance, version constants and changelog entry. Exit 1 on failure |
| `propose` | Reads git history, classifies commits and prints the proposed next version. **Never modifies files** |
| `apply` | Requires `--approve` or `NANAININAI_RELEASE_APPROVED=1`. Refuses without approval (exit 2), refuses an existing tag `vX.Y.Z`, refuses to apply the current version or no-bump state. Updates `version.yml` and root `Cargo.toml` (optional `--version X.Y.Z` for an explicit version). Never commits, tags, pushes or publishes |

Typical local flow:

```bash
python3 scripts/version-manager.py propose
python3 scripts/version-manager.py apply --approve     # after review
git diff                                               # review version.yml + Cargo.toml
git commit -am "chore(release): prepare vX.Y.Z"
```

## 3. Build process

1. Read `version.yml`; apply the optional explicit `version` workflow input
   using `apply --approve --version X.Y.Z` when supplied.
2. `python scripts/version-manager.py check`.
3. `cargo test --workspace`.
4. Build with metadata:

   ```bash
   export NANAININAI_BUILD_DATE="$(date -u +%Y-%m-%d)"
   export NANAININAI_GIT_COMMIT="$(git rev-parse --short HEAD)"
   cargo build --release --target x86_64-pc-windows-msvc
   ```

5. Validate `target/x86_64-pc-windows-msvc/release/lanagent.exe`: exists, size
   sanity, `MZ` header, PE signature, machine `0x8664`, and run
   `lanagent.exe --version` to check version/edition/target lines.

## 4. GitHub Actions workflows

All workflows use minimal permissions: `contents: read` at workflow level;
`contents: write` is granted **only** to the `publish` job in `release.yml`.
Only the default `GITHUB_TOKEN` is used. No repository secrets are referenced.
Third-party actions are the common `actions/checkout@v4`,
`actions/upload-artifact@v4`, `actions/download-artifact@v4`,
`dtolnay/rust-toolchain@stable` and `Swatinem/rust-cache@v2`.

### A. `ci.yml`

- Triggers: push to development branches (all branches except `main`), every
  pull request, `workflow_dispatch`.
- `linux` job: version check, `cargo fmt --check`, clippy host + Windows target,
  `cargo test --workspace`.
- `windows` job: version check, `cargo test --workspace` (compiles and tests on
  Windows, including the native crate), release build, PE/version validation,
  real `lanagent.exe --version` run, uploads `Nanaininai-CI-Windows-x64`
  artifact (14 days).
- Never creates a GitHub Release. Concurrency: `ci-<ref>`, cancel in progress.

### B. `build.yml` ("Windows Release Build")

- Trigger: `workflow_dispatch` only. Permissions: `contents: read`.
- Runs on `windows-latest`; version check, release build, binary validation
  inc. `--version`, SHA-256 generation, artifact upload:
  - Artifact name: `Nanaininai-Windows-x64`
  - Files: `lanagent.exe`, `SHA256SUMS.txt`
- Never creates tags or releases.

### C. `release.yml` ("Release")

- Triggers:
  - `workflow_dispatch` with required input `confirm` (must be exactly
    `RELEASE`) and optional explicit `version` `X.Y.Z`;
  - push of a SemVer tag matching `v[0-9]+.[0-9]+.[0-9]+`.
- Concurrency: `release-<repo>-<version-or-ref>`, `cancel-in-progress: false`.
- `build` job (read-only, `windows-latest`):
  1. Enforce `confirm == RELEASE` for manual dispatch.
  2. Optional explicit input applied via `version-manager.py apply --approve
     --version X.Y.Z` (the approved release workflow input).
  3. `version-manager.py check`; read version; for tag pushes verify
     `github.ref_name == v<version>`.
  4. `cargo test --workspace`.
  5. Build `lanagent.exe` (release profile).
  6. Validate PE x64 and `--version` output against `version.yml`.
  7. Package:
     - `lanagent.exe`
     - `Nanaininai-vX.Y.Z-Windows-x64.zip` (contains `lanagent.exe`, `README.md`,
       `LICENSE`, `SECURITY.md`, `CHANGELOG.md`, `RELEASE-PROCESS.md`)
     - `SHA256SUMS.txt` (SHA-256 of `lanagent.exe` and the zip)
  8. Upload `release-assets` artifact.
- `publish` job (`ubuntu-latest`, `needs: build`, `permissions: contents: write`,
  job concurrency `publish-<repo>-<tag>`, `cancel-in-progress: false`):
  1. Refuse if a GitHub Release `vX.Y.Z` already exists (never overwrite).
  2. If tag `vX.Y.Z` already exists, require it to point at `HEAD`.
  3. Download assets; verify required file names and `sha256sum -c`.
  4. Generate release notes from commits since the previous tag (grouped into
     Breaking Changes / Features / Fixes / Other Changes, plus asset list).
  5. Create annotated tag and push it (manual dispatch only, if missing).
  6. `gh release create vX.Y.Z --title "Nanaininai vX.Y.Z" --notes-file
     RELEASE_NOTES.md --verify-tag [--prerelease]` with the three assets.
     `--prerelease` is set when `release.prerelease: true` in `version.yml`.
  7. Poll `gh release view --json assets` until all three assets are attached;
     fail the job otherwise.

### Safety properties

- Failed tests, build, binary validation, metadata inconsistency or missing
  assets stop the pipeline before any release is published; the publish job
  only runs after `build` succeeds.
- Releases are never published from pull requests or untrusted input; manual
  dispatch requires the `RELEASE` confirmation string and write permission to
  trigger the workflow.
- Duplicate concurrent publications are blocked by the workflow concurrency
  group (`cancel-in-progress: false`) and the job-level publish concurrency
  group, plus the existing-release guard.
- `contents: write` is scoped to the publish job only.
- A published stable release is never overwritten; a new version tag is
  required for any correction.

## 5. Release asset structure

| Asset | Content |
|---|---|
| `lanagent.exe` | Windows x64 executable, `x86_64-pc-windows-msvc`, release profile |
| `Nanaininai-vX.Y.Z-Windows-x64.zip` | Portable archive with the executable and user documentation |
| `SHA256SUMS.txt` | `<sha256>  lanagent.exe` and `<sha256>  Nanaininai-vX.Y.Z-Windows-x64.zip` |

Release title: `Nanaininai vX.Y.Z`. Tag: `vX.Y.Z`.

## 6. Manual release approval

The release workflow is never triggered by a push to a branch. An approver
(repository admin with Actions write access) runs **Release** via
`workflow_dispatch`, types `RELEASE` in `confirm`, optionally supplies an
explicit version, and reviews the run. For a test release, use a prerelease
channel (`release.prerelease: true`) or a version below 1.0.0 until the process
is proven.

Recommended first controlled test:

1. Run `ci.yml` on a branch and confirm the Windows job produces and runs
   `lanagent.exe --version`.
2. Run `build.yml` and download the `Nanaininai-Windows-x64` artifact.
3. Run `release.yml` manually with `confirm: RELEASE` on a test version and
   verify tag, title, assets, checksums and notes.

## 7. Rollback and correction procedure

- Never overwrite or re-upload assets on a published release.
- To correct a published release:
  1. Fix the problem on a branch; CI must pass.
  2. Prepare a new PATCH (or appropriate) version with
     `version-manager.py apply --approve` (or the workflow's explicit `version`
     input) and merge through the normal branch flow.
  3. Run `release.yml` with `confirm: RELEASE` to publish `vX.Y.(Z+1)`.
  4. Optionally mark the faulty release as "pre-release"/edit the release notes
     with a pointer to the fixed version; do not delete immutable tags that
     users may have pinned.
- If a release is created with wrong/missing assets, delete the GitHub Release
  and its tag only through an explicit administrator action, fix the cause, and
  publish again with a fresh tag. CI will refuse to reuse an existing tag.
- Application rollback: each network configuration apply captures a rollback
  snapshot (`lanagent network rollback` on Windows). This is separate from
  release rollback.

## 8. GitHub Actions permissions summary

| Workflow | Trigger | Top-level permissions | Job-level write |
|---|---|---|---|
| `ci.yml` | branch push, PR, dispatch | `contents: read` | none |
| `build.yml` | dispatch | `contents: read` | none |
| `release.yml` | dispatch (`confirm=RELEASE`), `v*` tag | `contents: read` | `publish`: `contents: write` |

## 9. Definition of done for the release system

Not yet satisfied in this environment:

- [ ] A Windows `.exe` is successfully built by CI.
- [ ] CI tests pass on the Windows runner.
- [ ] `version.yml` is read correctly in CI.
- [ ] Application `--version` output is checked on Windows.
- [ ] `Cargo.toml` and metadata are synchronized (verified locally with `check`).
- [ ] Release archive and `SHA256SUMS.txt` are generated and verified.
- [ ] A GitHub Release is created through Actions with all assets attached.
- [ ] Release notes and tags are correct.
- [ ] Duplicate publication is refused by the guards.

See `docs/IMPLEMENTATION-STATUS.md` for current status.
