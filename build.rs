// Embeds the SFXCraft logo as the .exe icon (Explorer, Start menu, pinned taskbar).
fn main() {
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("embed Windows icon");
    }
}
