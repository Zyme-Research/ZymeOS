// Tells each app's build script where the shared .slint library lives. Cargo
// passes it on as DEP_ZYME_APP_UI, and the app maps it to `@zyme`.
//
// With the `qt` feature it also finds out whether Slint's Qt backend really has
// Qt. Slint quietly builds the backend without it when qmake isn't found, and
// only fails once a window opens. Here that becomes `cfg(zyme_qt)`, so
// `init` falls back to winit instead, and a packaged build (zbuild sets
// ZYME_REQUIRE_QT) fails rather than ship a Qt app with no Qt in it.
use std::env;
use std::process::Command;

fn main() {
    let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("ui");
    println!("cargo::metadata=ui={}", ui.display());
    println!("cargo::rustc-check-cfg=cfg(zyme_qt)");
    if env::var_os("CARGO_FEATURE_QT").is_some() {
        qt();
    }
}

fn qt() {
    println!("cargo::rerun-if-env-changed=ZYME_REQUIRE_QT");
    println!("cargo::rerun-if-env-changed=SLINT_NO_QT");
    // The same tests Slint's Qt backend makes before it compiles (its build.rs,
    // 1.18.1): qttypes found Qt, SLINT_NO_QT isn't set, and it's 5.15 or 6.
    let found = env::var("DEP_QT_FOUND").is_ok_and(|found| found == "1");
    let version = env::var("DEP_QT_VERSION").unwrap_or_default();
    let usable =
        found && env::var_os("SLINT_NO_QT").is_none() && (version.starts_with("6.") || version.starts_with("5.15"));
    if !usable {
        let why =
            env::var("DEP_QT_ERROR_MESSAGE").unwrap_or_else(|_| format!("Qt {version} found, or SLINT_NO_QT set"));
        if env::var_os("ZYME_REQUIRE_QT").is_some() {
            panic!("the qt feature is on but Slint's Qt backend would build without Qt: {why}");
        }
        println!("cargo::warning=Qt not found, so init will run on winit: {why}");
        return;
    }
    println!("cargo::rustc-cfg=zyme_qt");
    // Where Qt's platform plugins live, for init's check that one can start.
    if let Some(plugins) = qmake_query("QT_INSTALL_PLUGINS") {
        println!("cargo::rustc-env=ZYME_QT_PLUGINS={plugins}");
    }
    cpp();
}

// The title bar's C++ (src/title_bar.rs), compiled as Slint's Qt backend
// compiles its own: Qt's flags and headers as qttypes found them.
#[cfg(feature = "qt")]
fn cpp() {
    let mut config = cpp_build::Config::new();
    for flag in env::var("DEP_QT_COMPILE_FLAGS").unwrap_or_default().split_terminator(';') {
        config.flag(flag);
    }
    config.flag_if_supported("-std=c++17");
    config.flag_if_supported("/std:c++17");
    // As Slint's: Qt's headers can pull in GL/gl.h, which isn't needed.
    config.define("QT_NO_OPENGL", None);
    if let Ok(include) = env::var("DEP_QT_INCLUDE_PATH") {
        config.include(include);
    }
    config.build("src/lib.rs");
    println!("cargo::rerun-if-changed=src/title_bar.rs");
}

#[cfg(not(feature = "qt"))]
fn cpp() {}

// Asks qmake as qttypes does: $QMAKE, else qmake6, else qmake.
fn qmake_query(var: &str) -> Option<String> {
    println!("cargo::rerun-if-env-changed=QMAKE");
    let candidates = match env::var("QMAKE") {
        Ok(qmake) => vec![qmake],
        Err(_) => vec!["qmake6".to_owned(), "qmake".to_owned()],
    };
    candidates.iter().find_map(|qmake| {
        let output = Command::new(qmake).args(["-query", var]).output().ok()?;
        let value = String::from_utf8(output.stdout).ok()?;
        let value = value.trim();
        (output.status.success() && !value.is_empty()).then(|| value.to_owned())
    })
}
