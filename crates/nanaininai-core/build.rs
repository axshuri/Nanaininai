use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=NANAININAI_BUILD_DATE");
    println!("cargo:rerun-if-env-changed=NANAININAI_GIT_COMMIT");
    println!("cargo:rerun-if-env-changed=SOURCE_DATE_EPOCH");

    let build_date = std::env::var("NANAININAI_BUILD_DATE").unwrap_or_else(|_| {
        // Reproducible fallback: SOURCE_DATE_EPOCH, otherwise "unknown".
        match std::env::var("SOURCE_DATE_EPOCH") {
            Ok(v) => v,
            Err(_) => "unknown".to_string(),
        }
    });
    let commit = std::env::var("NANAININAI_GIT_COMMIT").unwrap_or_else(|_| {
        Command::new("git")
            .args(["rev-parse", "--short=7", "HEAD"])
            .output()
            .ok()
            .and_then(|o| {
                if o.status.success() {
                    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
                } else {
                    None
                }
            })
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "unknown".to_string())
    });
    println!("cargo:rustc-env=NANAININAI_BUILD_DATE={build_date}");
    println!("cargo:rustc-env=NANAININAI_GIT_COMMIT={commit}");
}
