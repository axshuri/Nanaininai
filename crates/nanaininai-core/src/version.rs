//! Application version and build metadata.
//!
//! The authoritative version lives in the repository `version.yml`. The sync
//! tooling writes the same value into the workspace `Cargo.toml`, so reading
//! the Cargo package version here keeps every surface consistent.

pub const APP_NAME: &str = "Nanaininai";
pub const EXECUTABLE_NAME: &str = "lanagent.exe";
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const EDITION_NAME: &str = "Rust Native Edition";

/// Build profile as compiled ("release" or "debug").
pub const BUILD_PROFILE: &str = if cfg!(debug_assertions) {
    "debug"
} else {
    "release"
};

/// Build date (UTC, YYYY-MM-DD) injected by CI, or "unknown" for local builds.
pub const BUILD_DATE: &str = match option_env!("NANAININAI_BUILD_DATE") {
    Some(v) => v,
    None => "unknown",
};

/// Short git commit injected by CI, or resolved by the build script.
pub const GIT_COMMIT: &str = match option_env!("NANAININAI_GIT_COMMIT") {
    Some(v) => v,
    None => "unknown",
};

/// Human-readable target platform of this binary.
pub const TARGET_PLATFORM: &str = if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
    "Windows x64"
} else if cfg!(all(target_os = "windows", target_arch = "aarch64")) {
    "Windows ARM64"
} else if cfg!(target_os = "windows") {
    "Windows x86"
} else if cfg!(target_os = "linux") {
    "Linux"
} else if cfg!(target_os = "macos") {
    "macOS"
} else {
    "unknown"
};

/// Architecture label for the About screen.
pub const TARGET_ARCH: &str = if cfg!(target_arch = "x86_64") {
    "x86_64"
} else if cfg!(target_arch = "aarch64") {
    "aarch64"
} else if cfg!(target_arch = "x86") {
    "x86"
} else {
    "unknown"
};

/// Text printed for `lanagent --version`.
pub fn version_banner() -> String {
    format!(
        "{} v{}\n{}\n{}",
        APP_NAME, VERSION, EDITION_NAME, TARGET_PLATFORM
    )
}
