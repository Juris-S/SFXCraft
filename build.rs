// Embeds the SFXCraft logo as the .exe icon (Explorer, Start menu, pinned taskbar).
fn main() {
    // Short commit hash for the About panel and bug-report diagnostics.
    let hash = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_else(|| "unknown".to_string());
    println!("cargo:rustc-env=SFXCRAFT_GIT_HASH={hash}");
    println!("cargo:rerun-if-changed=.git/HEAD");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("embed Windows icon");
    }
}
