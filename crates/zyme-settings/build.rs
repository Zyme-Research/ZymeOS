// `@zyme` is zyme-app's .slint library (the shared tokens, fonts and
// AppWindow); Cargo passes its path through the `links` metadata. Only the
// app has a UI: the library alone (zyme-session's) compiles none.
fn main() {
    #[cfg(feature = "app")]
    {
        let zyme_ui = std::env::var_os("DEP_ZYME_APP_UI").expect("zyme-app should export its ui directory");
        let config = slint_build::CompilerConfiguration::new()
            .with_library_paths(std::collections::HashMap::from([("zyme".into(), zyme_ui.into())]));
        slint_build::compile_with_config("ui/app.slint", config).expect("the app's .slint files should compile");
    }
}
