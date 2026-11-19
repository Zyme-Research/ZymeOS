//! Nodes' window made headless, through Slint's testing backend.

use slint::{ModelRc, VecModel};

use super::*;

fn node(title: &str, x: f32, y: f32, is_app: bool) -> NodeView {
    NodeView {
        title: title.into(),
        detail: "~/a folder with a very long path/that runs on and on/past the node".into(),
        count: "1234".into(),
        x,
        y,
        is_app,
        inlet: true,
        outlet: true,
        ..NodeView::default()
    }
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): with no nodes, with nodes inside and past
/// the view, and with the strip asking for a new folder's name.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.set_node_width(220.0);
    app.set_node_height(56.0);
    zyme_app::testing::assert_fits_at_minimum(&app);

    let nodes = vec![
        node("Z", 40.0, 40.0, true),
        node("A folder with a very long name that runs past its node", 400.0, 40.0, false),
        node("Far off", 4000.0, 3000.0, false),
        node("Before the view", -400.0, -300.0, true),
    ];
    app.set_nodes(ModelRc::new(VecModel::from(nodes)));
    app.set_status(
        "Shotgun would save into ~/a folder with a very long name, and then some more to say about it".into(),
    );
    zyme_app::testing::assert_fits_at_minimum(&app);

    app.set_naming("Shotgun's output".into());
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.set_naming_error("A folder's name can't have a / in it, nor be empty or only dots".into());
    zyme_app::testing::assert_fits_at_minimum(&app);
}
