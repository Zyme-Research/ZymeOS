// `@zyme` is zyme-app's .slint library (the shared tokens, fonts and
// AppWindow); Cargo passes its path through the `links` metadata.
fn main() {
    let zyme_ui = std::env::var_os("DEP_ZYME_APP_UI").expect("zyme-app should export its ui directory");
    // Debug builds carry the element info the tests find the menu bar's
    // titles and lines by (`i_slint_backend_testing::ElementHandle`), as Z's
    // and Files' do; release builds, the ones packaged, don't.
    let debug = std::env::var("PROFILE").is_ok_and(|profile| profile == "debug");
    let config = slint_build::CompilerConfiguration::new()
        .with_library_paths(std::collections::HashMap::from([("zyme".into(), zyme_ui.into())]))
        .with_debug_info(debug);
    slint_build::compile_with_config("ui/hello.slint", config).expect("zyme-hello's .slint file should compile");
}
