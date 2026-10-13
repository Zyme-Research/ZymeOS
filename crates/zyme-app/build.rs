// Tells each app's build script where the shared .slint library lives. Cargo
// passes it on as DEP_ZYME_APP_UI, and the app maps it to `@zyme`.
fn main() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    println!("cargo::metadata=ui={}", ui.display());
}
