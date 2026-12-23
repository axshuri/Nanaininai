#!/usr/bin/env python3
"""Nanaininai version manager.

Authoritative version source: version.yml at the repository root.

Commands
--------
  show     Print the current version, release channel and build target.
  check    Validate version.yml and verify that Cargo.toml and the
           application constants are synchronized with it.
  propose  Inspect git history since the previous release tag, classify
           Conventional Commits and print the proposed next version.
           Never modifies any file.
  apply    Synchronize version.yml and Cargo.toml to the next (or an
           explicitly requested) version. Requires explicit approval via
           ``--approve`` or the environment variable
           ``NANAININAI_RELEASE_APPROVED=1``. Never commits, tags or pushes.

This script uses only the Python standard library.
"""

from __future__ import annotations

import argparse
import datetime as _dt
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
VERSION_YML = ROOT / "version.yml"
CARGO_TOML = ROOT / "Cargo.toml"
VERSION_RS = ROOT / "crates" / "nanaininai-core" / "src" / "version.rs"
CHANGELOG = ROOT / "docs" / "CHANGELOG.md"

SEMVER_RE = re.compile(r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)$")

SECTION_ORDER = ["project", "version", "release", "build"]
SECTION_COMMENTS = {
    "project": "Project identity",
    "version": "Semantic version (MAJOR.MINOR.PATCH) - single source of truth",
    "release": "Release channel settings",
    "build": "Target build configuration",
}

CONVENTIONAL_RE = re.compile(r"^(?P<type>[A-Za-z]+)(?:\((?P<scope>[^)]*)\))?(?P<bang>!)?:\s*(?P<desc>.+)$")
BREAKING_FOOTER_RE = re.compile(r"^BREAKING[ -]CHANGE:\s*(.+)$", re.MULTILINE)

# Conventional Commit types that trigger a release bump.
MINOR_TYPES = {"feat"}
PATCH_TYPES = {"fix", "perf", "revert"}
NO_RELEASE_TYPES = {"docs", "test", "chore", "ci", "build", "refactor", "style"}


class VersionError(Exception):
    """Raised for validation or git errors with a user-facing message."""


# --------------------------------------------------------------------- yaml

def parse_version_yml(text: str) -> dict:
    """Parses the small fixed-schema version.yml (nested string/int/bool maps)."""
    data: dict = {}
    current = None
    for lineno, raw in enumerate(text.splitlines(), start=1):
        line = raw.rstrip()
        if not line.strip() or line.lstrip().startswith("#"):
            continue
        indent = len(line) - len(line.lstrip(" "))
        stripped = line.strip()
        if ":" not in stripped:
            raise VersionError(f"version.yml:{lineno}: expected 'key: value', got {raw!r}")
        key, value = stripped.split(":", 1)
        key = key.strip()
        value = value.strip()
        if indent == 0:
            if value:
                data[key] = _parse_scalar(value)
                current = None
            else:
                data[key] = {}
                current = key
        elif indent == 2 and current is not None:
            data[current][key] = _parse_scalar(value)
        else:
            raise VersionError(f"version.yml:{lineno}: unexpected indentation")
    return data


def _parse_scalar(value: str):
    if len(value) >= 2 and value[0] == value[-1] and value[0] in "\"'":
        return value[1:-1]
    low = value.lower()
    if low in ("true", "false"):
        return low == "true"
    if re.fullmatch(r"-?\d+", value):
        return int(value)
    return value


def render_version_yml(data: dict) -> str:
    lines: list[str] = []
    for section in SECTION_ORDER:
        if section not in data:
            continue
        if lines:
            lines.append("")
        comment = SECTION_COMMENTS.get(section)
        if comment:
            lines.append(f"# {comment}")
        lines.append(f"{section}:")
        for key, value in data[section].items():
            if isinstance(value, bool):
                rendered = "true" if value else "false"
            else:
                rendered = str(value)
            lines.append(f"  {key}: {rendered}")
    return "\n".join(lines) + "\n"


def load_version_data() -> dict:
    if not VERSION_YML.exists():
        raise VersionError(f"{VERSION_YML} not found")
    return parse_version_yml(VERSION_YML.read_text(encoding="utf-8"))


def semver_of(data: dict) -> tuple[int, int, int]:
    try:
        v = data["version"]
        return int(v["major"]), int(v["minor"]), int(v["patch"])
    except (KeyError, TypeError, ValueError) as exc:
        raise VersionError(f"version.yml is missing valid version fields: {exc}") from exc


def semver_str(parts: tuple[int, int, int]) -> str:
    return ".".join(str(p) for p in parts)


def validate_version_data(data: dict, *, strict: bool = True) -> list[str]:
    """Returns a list of human-readable validation errors (empty when valid)."""
    errors: list[str] = []
    for section in ("project", "version", "release", "build"):
        if section not in data or not isinstance(data[section], dict):
            errors.append(f"version.yml: missing section '{section}'")
    if errors:
        return errors
    project, version, release, build = (
        data["project"],
        data["version"],
        data["release"],
        data["build"],
    )
    if not project.get("name"):
        errors.append("version.yml: project.name is empty")
    if not project.get("executable"):
        errors.append("version.yml: project.executable is empty")
    for key in ("major", "minor", "patch"):
        val = version.get(key)
        if not isinstance(val, int) or val < 0:
            errors.append(f"version.yml: version.{key} must be a non-negative integer")
    if not isinstance(release.get("prerelease"), bool):
        errors.append("version.yml: release.prerelease must be true or false")
    if not release.get("channel"):
        errors.append("version.yml: release.channel is empty")
    if not build.get("target"):
        errors.append("version.yml: build.target is empty")
    if not build.get("profile"):
        errors.append("version.yml: build.profile is empty")
    if strict and not errors:
        if project.get("executable") != "lanagent.exe":
            errors.append("version.yml: project.executable must be 'lanagent.exe'")
        if build.get("target") != "x86_64-pc-windows-msvc":
            errors.append("version.yml: build.target must be 'x86_64-pc-windows-msvc'")
        if build.get("profile") != "release":
            errors.append("version.yml: build.profile must be 'release'")
    return errors


# --------------------------------------------------------------- git / cargo

def git(*args: str, check: bool = False) -> subprocess.CompletedProcess:
    try:
        proc = subprocess.run(
            ["git", *args],
            cwd=str(ROOT),
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
        )
    except FileNotFoundError as exc:
        raise VersionError("git executable not found") from exc
    if check and proc.returncode != 0:
        raise VersionError(f"git {' '.join(args)} failed: {proc.stderr.strip()}")
    return proc


def last_release_tag() -> str | None:
    proc = git("describe", "--tags", "--abbrev=0", "--match", "v[0-9]*")
    if proc.returncode != 0:
        return None
    tag = proc.stdout.strip()
    return tag or None


def tag_exists(version: str) -> bool:
    proc = git("rev-parse", "-q", "--verify", f"refs/tags/v{version}")
    return proc.returncode == 0


def commits_since(tag: str | None) -> list[dict]:
    revision = f"{tag}..HEAD" if tag else "HEAD"
    proc = git("log", f"--format=%H%x1f%s%x1f%b%x1e", revision)
    if proc.returncode != 0:
        # Repository without commits or without a valid history yet.
        return []
    commits: list[dict] = []
    for chunk in proc.stdout.split("\x1e"):
        chunk = chunk.strip("\n")
        if not chunk.strip():
            continue
        parts = chunk.split("\x1f")
        if len(parts) < 2:
            continue
        sha = parts[0].strip()
        subject = parts[1].strip()
        body = parts[2].strip() if len(parts) > 2 else ""
        commits.append({"sha": sha, "subject": subject, "body": body})
    return commits


def classify_commits(commits: list[dict]) -> dict:
    """Classifies commits into breaking / minor / patch / ignored buckets."""
    result = {
        "breaking": [],
        "minor": [],
        "patch": [],
        "no_release": [],
        "unclassified": [],
    }
    for commit in commits:
        subject = commit["subject"]
        body = commit["body"]
        match = CONVENTIONAL_RE.match(subject)
        breaking_footer = BREAKING_FOOTER_RE.search(body)
        if not match:
            result["unclassified"].append(commit)
            continue
        ctype = match.group("type").lower()
        breaking = bool(match.group("bang")) or bool(breaking_footer)
        entry = {**commit, "type": ctype, "description": match.group("desc")}
        if breaking:
            result["breaking"].append(entry)
        elif ctype in MINOR_TYPES:
            result["minor"].append(entry)
        elif ctype in PATCH_TYPES:
            result["patch"].append(entry)
        elif ctype in NO_RELEASE_TYPES:
            result["no_release"].append(entry)
        else:
            result["unclassified"].append(commit)
    return result


def bump(current: tuple[int, int, int], level: str) -> tuple[int, int, int]:
    major, minor, patch = current
    if level == "major":
        return major + 1, 0, 0
    if level == "minor":
        return major, minor + 1, 0
    if level == "patch":
        return major, minor, patch + 1
    return current


def decide_bump(classified: dict) -> tuple[str | None, str]:
    if classified["breaking"]:
        return "major", "breaking change detected (MAJOR)"
    if classified["minor"]:
        return "minor", "new backward-compatible feature (feat: -> MINOR)"
    if classified["patch"]:
        return "patch", "bug fix or compatible correction (fix:/perf:/revert: -> PATCH)"
    return None, "no release-relevant commits (docs/test/chore/ci/build/refactor/style or unclassified)"


def cargo_workspace_version() -> str | None:
    if not CARGO_TOML.exists():
        return None
    text = CARGO_TOML.read_text(encoding="utf-8")
    in_workspace = False
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith("["):
            in_workspace = stripped == "[workspace.package]"
            continue
        if in_workspace:
            m = re.match(r"^version\s*=\s*\"([^\"]+)\"", stripped)
            if m:
                return m.group(1)
    return None


def synchronize_files(new_version: str, data: dict) -> list[Path]:
    """Writes version.yml and Cargo.toml with the new version. Returns changed files."""
    changed: list[Path] = []
    old_version = semver_str(semver_of(data))
    data["version"]["major"], data["version"]["minor"], data["version"]["patch"] = (
        int(x) for x in new_version.split(".")
    )
    new_yml = render_version_yml(data)
    current_yml = VERSION_YML.read_text(encoding="utf-8")
    if new_yml != current_yml:
        VERSION_YML.write_text(new_yml, encoding="utf-8")
        changed.append(VERSION_YML)
    cargo_text = CARGO_TOML.read_text(encoding="utf-8")
    pattern = re.compile(r"(\[workspace\.package\][^\[]*?^\s*version\s*=\s*\")[^\"]+(\")", re.MULTILINE | re.DOTALL)
    if not pattern.search(cargo_text):
        raise VersionError("could not locate [workspace.package] version in Cargo.toml")
    new_cargo = pattern.sub(lambda m: f"{m.group(1)}{new_version}{m.group(2)}", cargo_text, count=1)
    if new_cargo != cargo_text:
        CARGO_TOML.write_text(new_cargo, encoding="utf-8")
        changed.append(CARGO_TOML)
    _ = old_version
    return changed


# ------------------------------------------------------------------ commands

def cmd_show(_args: argparse.Namespace) -> int:
    data = load_version_data()
    errors = validate_version_data(data, strict=False)
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    v = semver_str(semver_of(data))
    prerelease = bool(data["release"].get("prerelease"))
    channel = data["release"].get("channel", "stable")
    print(f"Project      : {data['project'].get('name', 'Nanaininai')}")
    print(f"Executable   : {data['project'].get('executable', 'lanagent.exe')}")
    print(f"Version      : {v}")
    print(f"Tag          : v{v}")
    print(f"Channel      : {channel}" + (" (prerelease)" if prerelease else ""))
    print(f"Build target : {data['build'].get('target')} [{data['build'].get('profile')}]")
    print(f"Cargo.toml   : {cargo_workspace_version() or 'missing'}")
    return 0


def cmd_check(_args: argparse.Namespace) -> int:
    data = load_version_data()
    errors = validate_version_data(data, strict=True)
    if errors:
        for e in errors:
            print(f"FAIL: {e}", file=sys.stderr)
        return 1
    version = semver_str(semver_of(data))
    ok = True

    def report(condition: bool, message: str) -> None:
        nonlocal ok
        print(("PASS: " if condition else "FAIL: ") + message)
        if not condition:
            ok = False

    report(True, f"version.yml is valid (version {version})")
    cargo_version = cargo_workspace_version()
    report(
        cargo_version == version,
        f"Cargo.toml workspace version '{cargo_version}' matches version.yml '{version}'",
    )
    # Every crate must inherit the workspace version.
    inheritance_ok = True
    for crate in sorted((ROOT / "crates").glob("*/Cargo.toml")):
        text = crate.read_text(encoding="utf-8")
        if "version.workspace = true" not in text:
            inheritance_ok = False
            print(f"FAIL: {crate.relative_to(ROOT)} does not inherit version.workspace = true")
    report(inheritance_ok, "all crates inherit the workspace version")

    rs = VERSION_RS.read_text(encoding="utf-8") if VERSION_RS.exists() else ""
    report('env!("CARGO_PKG_VERSION")' in rs, "application version reads CARGO_PKG_VERSION (no hardcoding)")
    report(
        'EXECUTABLE_NAME: &str = "' + data["project"]["executable"] + '"' in rs,
        "executable name constant matches version.yml",
    )
    report(
        'EDITION_NAME: &str = "Rust Native Edition"' in rs,
        "edition name constant present (used by --version and the About screen)",
    )
    if CHANGELOG.exists():
        changelog = CHANGELOG.read_text(encoding="utf-8")
        has_entry = f"## [{version}]" in changelog or f"## [{version}]" in changelog.replace(" ", "")
        print(
            ("PASS: " if has_entry else "WARN: ")
            + f"docs/CHANGELOG.md {'has' if has_entry else 'does not have'} an entry for [{version}]"
        )
    else:
        print("WARN: docs/CHANGELOG.md not found")
    print("OK: version metadata is consistent." if ok else "FAILED: version metadata is inconsistent.")
    return 0 if ok else 1


def print_classification(classified: dict) -> None:
    def show(title: str, items: list[dict], attr: str = "subject") -> None:
        if not items:
            return
        print(f"  {title} ({len(items)}):")
        for item in items:
            text = item.get(attr) or item["subject"]
            print(f"    - {item['sha'][:8]} {text}")

    show("Breaking changes", classified["breaking"])
    show("Features", classified["minor"])
    show("Fixes / perf", classified["patch"])
    show("No release by convention", classified["no_release"])
    show("Unclassified (ignored)", classified["unclassified"])


def cmd_propose(args: argparse.Namespace) -> int:
    data = load_version_data()
    errors = validate_version_data(data, strict=False)
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    current = semver_of(data)
    tag = last_release_tag()
    commits = commits_since(tag)
    classified = classify_commits(commits)
    level, reason = decide_bump(classified)
    print(f"Current version : {semver_str(current)}")
    print(f"Previous tag    : {tag or '(none - considering all commits)'}")
    print(f"Commits since   : {len(commits)}")
    print_classification(classified)
    print(f"Decision        : {reason}")
    if level is None:
        print("Proposed version: (no release required)")
        if tag_exists(semver_str(current)):
            print(f"Note: tag v{semver_str(current)} already exists.")
        return 0
    proposed = bump(current, level)
    proposed_str = semver_str(proposed)
    print(f"Proposed version: {proposed_str} (bump: {level})")
    if tag_exists(proposed_str):
        print(
            f"WARNING: tag v{proposed_str} already exists - do not reuse it. "
            "Inspect history or pass an explicit --version to apply.",
            file=sys.stderr,
        )
    print("No files were modified (propose is read-only).")
    return 0


def _approval_present(args: argparse.Namespace) -> bool:
    if getattr(args, "approve", False):
        return True
    return os.environ.get("NANAININAI_RELEASE_APPROVED", "").strip() == "1"


def cmd_apply(args: argparse.Namespace) -> int:
    data = load_version_data()
    errors = validate_version_data(data, strict=False)
    if errors:
        for e in errors:
            print(f"ERROR: {e}", file=sys.stderr)
        return 1
    if not _approval_present(args):
        print(
            "ERROR: apply requires explicit approval. Re-run with --approve "
            "(or set NANAININAI_RELEASE_APPROVED=1 in the approved release workflow).",
            file=sys.stderr,
        )
        return 2
    current = semver_of(data)
    current_str = semver_str(current)
    if args.version:
        if not SEMVER_RE.match(args.version):
            print(f"ERROR: '{args.version}' is not MAJOR.MINOR.PATCH.", file=sys.stderr)
            return 1
        target_str = args.version
        reason = "explicitly requested version"
    else:
        tag = last_release_tag()
        commits = commits_since(tag)
        classified = classify_commits(commits)
        level, reason = decide_bump(classified)
        if level is None:
            print(
                f"ERROR: {reason}. Nothing to apply; use --version X.Y.Z to force a version.",
                file=sys.stderr,
            )
            return 1
        target_str = semver_str(bump(current, level))
    if target_str == current_str:
        print(f"ERROR: version is already {current_str}; nothing to do.", file=sys.stderr)
        return 1
    target_tuple = tuple(int(x) for x in target_str.split("."))
    if args.version is None and target_tuple <= current:
        print(f"ERROR: proposed version {target_str} is not greater than {current_str}.", file=sys.stderr)
        return 1
    if tag_exists(target_str):
        print(
            f"ERROR: tag v{target_str} already exists. Refusing to reuse a release tag.",
            file=sys.stderr,
        )
        return 1
    changed = synchronize_files(target_str, data)
    print(f"Approved  : {reason}")
    print(f"Version   : {current_str} -> {target_str}")
    for path in changed:
        print(f"Updated   : {path.relative_to(ROOT)}")
    if not changed:
        print("No files needed changes.")
    print(f"Next tag  : v{target_str}")
    print(f"Date      : {_dt.date.today().isoformat()}")
    print("Nothing was committed, tagged or pushed. Create the release through the release workflow.")
    return 0


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="version-manager.py",
        description="Nanaininai version manager (version.yml is authoritative).",
    )
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("show", help="print the current version information")
    sub.add_parser("check", help="validate version.yml and its synchronization with Cargo.toml")
    sub.add_parser("propose", help="propose the next version from git history (read-only)")

    apply_p = sub.add_parser("apply", help="synchronize version.yml and Cargo.toml")
    apply_p.add_argument("--approve", action="store_true", help="explicit approval for the version change")
    apply_p.add_argument("--version", help="explicit MAJOR.MINOR.PATCH to apply instead of the proposal")
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    try:
        if args.command == "show":
            return cmd_show(args)
        if args.command == "check":
            return cmd_check(args)
        if args.command == "propose":
            return cmd_propose(args)
        if args.command == "apply":
            return cmd_apply(args)
    except VersionError as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    parser.print_help()
    return 1


if __name__ == "__main__":
    sys.exit(main())
