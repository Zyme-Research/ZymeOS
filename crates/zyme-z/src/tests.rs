//! Z's studio, driven without a window: every tool works with no limit,
//! pictures come in both ways, and a saved piece carries its lineage as
//! Files reads it.

use super::*;
use slint::Model;
use zyme_canvas::piece::Piece;
use zyme_canvas::scale::Handle;
use zyme_format::Blend;

/// More gestures than any Promise budget allows (its largest is 16).
const MANY: usize = 40;

/// A studio on an empty canvas: New's Paper ([485]) taken away, so the
/// tests of everything else count only their own layers. The Paper tests
/// use `Studio::new` itself.
fn bare(io: Option<AppIo>, sizes: Remembered) -> Studio {
    let mut studio = Studio::new(io, sizes);
    studio.canvas.clear(studio.canvas.piece.size());
    studio
}

/// A studio with the camera at 1× on the canvas's middle, where layers
/// land, and an opaque noisy 300 × 240 layer there.
fn studio_with_a_layer() -> Studio {
    let mut studio = bare(None, Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    let mut rng = fastrand_rng();
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng(), rng(), rng(), 255]));
    studio.canvas.piece.place("noisy".to_owned(), pixels, "noisy.png".to_owned());
    studio
}

/// A small deterministic byte source, so the test needs no RNG crate.
fn fastrand_rng() -> impl FnMut() -> u8 {
    let mut state: u32 = 0x9e37_79b9;
    move || {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        (state >> 24) as u8
    }
}

fn flat(studio: &mut Studio) -> RgbaImage {
    studio.canvas.piece.redraw();
    studio.canvas.piece.flat().clone()
}

/// The middle of the current layer, on the canvas.
fn middle(studio: &Studio) -> (f32, f32) {
    let rect = studio.canvas.piece.layer_rect();
    ((rect.x0 + rect.x1) as f32 / 2.0, (rect.y0 + rect.y1) as f32 / 2.0)
}

fn scratch(name: &str) -> (Config, PathBuf) {
    let dir = std::env::temp_dir().join(format!("zyme-z-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    (Config::at(dir.join("config/io.json"), dir.join("Zyme")), dir)
}

#[test]
fn every_brush_strokes_with_no_limit() {
    for tool in [Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge] {
        let mut studio = studio_with_a_layer();
        assert!(studio.choose_tool(tool), "{tool:?} taken in hand");
        let before = flat(&mut studio);
        let (x, y) = middle(&studio);
        for i in 0..MANY {
            let dy = (i % 8) as f32 * 10.0 - 40.0;
            assert_eq!(studio.press(x - 60.0, y + dy), Pressed::Started, "{tool:?} stroke {i}");
            studio.canvas.drag(x, y + dy);
            studio.canvas.drag(x + 60.0, y + dy);
            assert!(studio.canvas.release(), "{tool:?} stroke {i} marked");
            assert!(studio.choose_tool(tool), "{tool:?} still in hand after {i}");
        }
        assert!(flat(&mut studio) != before, "{tool:?} changed the pixels");
        assert!(studio.canvas.piece.unsaved);
    }
}

#[test]
fn warp_bends_with_no_limit() {
    let mut studio = studio_with_a_layer();
    assert!(studio.choose_tool(Kind::Warp));
    let before = flat(&mut studio);
    for i in 0..MANY {
        let nodes = studio.canvas.nodes();
        assert_eq!(nodes.len(), 16, "the lattice shows before drag {i}");
        // An inner node.
        let (x, y) = nodes[5];
        assert_eq!(studio.press(x, y), Pressed::Started, "drag {i}");
        let step = if i % 2 == 0 { 4.0 } else { -3.0 };
        for t in 1..=3 {
            studio.canvas.moved(x + step * t as f32, y + step * t as f32 / 2.0);
            studio.canvas.frame();
        }
        assert!(studio.canvas.release(), "drag {i} bent");
    }
    assert!(flat(&mut studio) != before);
}

#[test]
fn move_and_its_handles_work_with_no_limit() {
    let mut studio = studio_with_a_layer();
    assert!(studio.choose_tool(Kind::Move));
    let start = studio.canvas.piece.layer_rect();
    for i in 0..MANY {
        let (x, y) = middle(&studio);
        assert_eq!(studio.press(x, y), Pressed::Started, "move {i}");
        studio.canvas.drag(x + 5.0, y + 3.0);
        studio.canvas.release();
    }
    let moved = studio.canvas.piece.layer_rect();
    assert_eq!((moved.x0 - start.x0, moved.y0 - start.y0), (5 * MANY as i32, 3 * MANY as i32));

    // The bottom right handle, through the screen as the window has it.
    for i in 0..4 {
        let rect = studio.canvas.piece.layer_rect();
        let (x, y) = Handle::BottomRight.on(rect);
        let (sx, sy) = studio.canvas.camera.to_screen(x, y);
        studio.pointer_down(sx, sy, false);
        assert!(studio.canvas.scaling() == Some(Handle::BottomRight), "resize {i} took the handle");
        for t in 1..=3 {
            studio.canvas.pointer_moved(sx + 10.0 * t as f32, sy + 6.0 * t as f32);
            studio.canvas.frame();
        }
        studio.canvas.pointer_up();
        let resized = studio.canvas.piece.layer_rect();
        assert_eq!(
            (resized.x1 - resized.x0, resized.y1 - resized.y0),
            (rect.x1 - rect.x0 + 30, rect.y1 - rect.y0 + 18)
        );
    }
}

#[test]
fn every_blend_mode_can_be_set() {
    let mut studio = studio_with_a_layer();
    studio.canvas.piece.place(
        "top".to_owned(),
        RgbaImage::from_pixel(100, 100, image::Rgba([200, 40, 90, 255])),
        "top.png".to_owned(),
    );
    let mut seen = Vec::new();
    for blend in BLENDS {
        studio.canvas.piece.set_blend(blend);
        assert_eq!(studio.canvas.piece.layer().map(|layer| layer.props.blend), Some(blend));
        seen.push(flat(&mut studio));
    }
    for (i, a) in seen.iter().enumerate() {
        for b in &seen[i + 1..] {
            assert!(a != b, "each blend mode flattens differently");
        }
    }
}

#[test]
fn no_layer_says_so() {
    let mut studio = bare(None, Remembered::open(None));
    for tool in tools::ALL.into_iter().filter(|tool| !tool.makes_selection()) {
        studio.choose_tool(tool);
        assert_eq!(studio.press(800.0, 1000.0), Pressed::NoLayer);
        assert_eq!(studio.status, "Import or open a picture first.");
    }
    // Quick and Wand read the current layer, so they need one.
    for tool in [Kind::Quick, Kind::Wand] {
        studio.choose_tool(tool);
        assert_eq!(studio.press(800.0, 1000.0), Pressed::NoLayer);
        assert_eq!(studio.status, "Import or open a picture first.");
    }
    // Marquee and Lasso need none: the selection is the canvas's.
    for tool in [Kind::Marquee, Kind::Lasso] {
        studio.choose_tool(tool);
        assert_eq!(studio.press(800.0, 1000.0), Pressed::Started);
        studio.canvas.pointer_up();
        assert_eq!(studio.status, "");
    }
}

/// Import draws at random from Z's own input folder; Open image… lands
/// whatever was chosen, anywhere, a `.zyme` flattened. Both record the
/// file's path as the layer's lineage, and the first one fits the view.
/// Saved, Files' inspector shows each layer's line back to its file.
#[test]
fn imports_both_ways_and_saves_with_lineage() {
    let (config, dir) = scratch("both");
    let (io, error) = config.join(SLUG, true);
    assert!(error.is_none());
    assert_eq!(config.read().expect("read")[SLUG].input, Some(dir.join("Zyme")), "Z's own entry, at the defaults");
    let drawn_from = dir.join("Zyme/drawn.png");
    RgbaImage::from_pixel(40, 30, image::Rgba([10, 200, 30, 255])).save(&drawn_from).expect("png");
    let elsewhere = dir.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).expect("elsewhere");
    let opened_from = elsewhere.join("opened.png");
    RgbaImage::from_pixel(50, 20, image::Rgba([200, 10, 30, 255])).save(&opened_from).expect("png");
    let mut old = zyme_format::Document::new(30, 30);
    old.layers.push(zyme_format::Layer::new("old", RgbaImage::from_pixel(30, 30, image::Rgba([0, 0, 255, 255]))));
    let piece_from = elsewhere.join("old.zyme");
    zyme_format::save_as(&piece_from, &mut old).expect("save");

    let mut studio = bare(Some(io), Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);

    // At random: the folder has one picture.
    let drawn = studio.draw().expect("draw").expect("a picture");
    assert_eq!(drawn.path, drawn_from);
    let read = piece::read(&drawn.path).map(|p| piece::fit(p, studio.canvas.piece.size()));
    assert!(studio.land(&drawn, read), "the first picture fits the view");

    // By choice: a picture and a piece from outside the input folder.
    for path in [&opened_from, &piece_from] {
        let from = chosen(path.clone());
        let read = piece::read(&from.path).map(|p| piece::fit(p, studio.canvas.piece.size()));
        assert!(!studio.land(&from, read));
    }
    let layers = &studio.canvas.piece.doc.layers;
    assert_eq!(layers.iter().map(|l| l.props.name.as_str()).collect::<Vec<_>>(), ["drawn", "opened", "old"]);
    assert_eq!(layers[2].pixels().get_pixel(0, 0), &image::Rgba([0, 0, 255, 255]), "the piece flattened");
    let lineage: Vec<Option<&str>> = layers.iter().map(|l| l.props.derived_from.as_deref()).collect();
    let paths = [&drawn_from, &opened_from, &piece_from].map(|p| p.to_str());
    assert_eq!(lineage, paths);

    // A file that won't read says so and lands nothing.
    let broken = chosen(elsewhere.join("missing.png"));
    let read = piece::read(&broken.path).map(|p| piece::fit(p, studio.canvas.piece.size()));
    assert!(!studio.land(&broken, read));
    assert!(studio.status.starts_with("Couldn't read missing"), "{}", studio.status);
    assert_eq!(studio.canvas.piece.doc.layers.len(), 3);

    // Save opens in Z's own output folder.
    let output = studio.io.as_ref().map(AppIo::output).expect("io");
    let suggested = studio.canvas.piece.suggested(Some(&output));
    assert_eq!(suggested, dir.join("Z/untitled.zyme"));
    let saved = studio.canvas.piece.save(Some(&suggested)).expect("saved");
    assert!(!studio.canvas.piece.unsaved);

    let strips = zyme_filing::lineage::lineage(&saved, &[]);
    let found = |path: &Path| path.canonicalize().ok();
    let shown: Vec<(&str, Option<PathBuf>)> = strips
        .iter()
        .map(|strip| (strip.title.as_str(), strip.steps.first().and_then(|step| step.path.as_deref()).and_then(found)))
        .collect();
    assert_eq!(
        shown,
        [("old", found(&piece_from)), ("opened", found(&opened_from)), ("drawn", found(&drawn_from))],
        "Files shows each layer's line back to its file, top first"
    );
}

#[test]
fn save_opens_in_its_own_output_folder() {
    let (config, dir) = scratch("save");
    let (mut io, _) = config.join(SLUG, true);
    assert_eq!(Piece::new(1600, 2000).suggested(Some(&io.output())), dir.join("Z/untitled.zyme"));
    io.set_output(dir.join("gone")).expect("set");
    assert_eq!(Some(io.output()), std::env::home_dir());
}

/// Z's wires removed in Nodes (17 November 2026): with no output, Save
/// opens in Home; with no input, the draw says there's none, and Z started
/// again doesn't put either back.
#[test]
fn an_unlinked_z_saves_from_home_and_draws_nothing() {
    let (config, dir) = scratch("unlinked");
    let _ = config.join(SLUG, true);
    let mut watch = zyme_io::Watch::declaring(config.clone(), Vec::new());
    watch.unset(SLUG, zyme_io::Role::Output).expect("unset");
    watch.unset(SLUG, zyme_io::Role::Input).expect("unset");
    let (io, error) = config.join(SLUG, true);
    assert!(error.is_none());
    let home = std::env::home_dir().expect("a home");
    assert_eq!(Piece::new(1600, 2000).suggested(Some(&io.output())), home.join("untitled.zyme"));
    let mut studio = bare(Some(io), Remembered::open(None));
    assert_eq!(studio.draw().err().as_deref(), Some("no input folder"));
    let entry = &config.read().expect("read")[SLUG];
    assert_eq!((entry.input.as_ref(), entry.output.as_ref()), (None, None));
    assert!(dir.join("Z").is_dir(), "the folder itself is let be");
}

/// The preview stands in the layer while a node is dragged, so a save then
/// would keep it: Save waits for the release.
#[test]
fn save_waits_for_a_warp_to_land() {
    let mut studio = studio_with_a_layer();
    studio.choose_tool(Kind::Warp);
    let (x, y) = studio.canvas.nodes()[0];
    studio.press(x, y);
    assert_eq!(studio.key(Action::Save), Then::Save(false), "a node taken but not dragged");
    studio.canvas.moved(x - 30.0, y - 30.0);
    studio.canvas.frame();
    assert_eq!(studio.key(Action::Save), Then::Nothing);
    assert_eq!(studio.key(Action::SaveAs), Then::Nothing);
    studio.canvas.release();
    assert_eq!(studio.key(Action::Save), Then::Save(false));
    assert_eq!(studio.key(Action::Open), Then::Open);
    assert_eq!(studio.key(Action::Import), Then::Import);
}

/// Undo is on in Z: every gesture undoes through the key dispatcher, Mod +
/// Z, back to the empty piece, byte for byte, and Mod + Shift + Z redoes it
/// all. New starts a fresh history with undo still on.
#[test]
fn undo_and_redo_every_gesture_through_the_keys() {
    let layers = |studio: &Studio| -> Vec<(zyme_format::LayerProps, RgbaImage)> {
        studio.canvas.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect()
    };
    let mut studio = bare(None, Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    let mut states = vec![layers(&studio)];
    let mut rng = fastrand_rng();
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng(), rng(), rng(), 255]));
    studio.canvas.piece.place("noisy".to_owned(), pixels, "noisy.png".to_owned());
    states.push(layers(&studio));
    for tool in [Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge] {
        studio.choose_tool(tool);
        let (x, y) = middle(&studio);
        studio.press(x - 60.0, y);
        studio.canvas.drag(x + 200.0, y + 20.0);
        studio.canvas.release();
        states.push(layers(&studio));
    }
    studio.choose_tool(Kind::Warp);
    let (x, y) = studio.canvas.nodes()[5];
    studio.press(x, y);
    studio.canvas.moved(x + 30.0, y - 20.0);
    studio.canvas.frame();
    studio.canvas.release();
    states.push(layers(&studio));
    studio.choose_tool(Kind::Move);
    let (x, y) = middle(&studio);
    studio.press(x, y);
    studio.canvas.drag(x + 40.0, y + 25.0);
    studio.canvas.release();
    states.push(layers(&studio));
    studio.canvas.piece.set_blend(Blend::Darken);
    states.push(layers(&studio));

    let key = |studio: &mut Studio, text: &str, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command: true, shift, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    for i in (0..states.len() - 1).rev() {
        assert_eq!(key(&mut studio, "z", false), Then::Show, "undo {i}");
        assert!(layers(&studio) == states[i], "undone to {i}, byte for byte");
    }
    assert_eq!(key(&mut studio, "z", false), Then::Nothing, "nothing left to undo");
    for (i, state) in states.iter().enumerate().skip(1) {
        assert_eq!(key(&mut studio, "Z", true), Then::Show, "redo {i}");
        assert!(layers(&studio) == *state, "redone to {i}, byte for byte");
    }
    studio.canvas.piece.unsaved = false;
    assert!(studio.new_piece(), "the size sheet opens");
    studio.make_new(size::DEFAULT);
    assert!(
        !studio.canvas.piece.can_undo() && studio.canvas.piece.undo_cap().is_some(),
        "New: a fresh history, still on"
    );
}

/// New asks twice on an unsaved piece before the size sheet opens, makes
/// the piece at the size chosen, and remembers it in `canvas.json`, shared
/// with Promise ([248]; never `io.json`), for the next New and the next
/// start, the sizes before it offered beside it.
#[test]
fn new_asks_for_the_size_and_remembers_it() {
    let (config, dir) = scratch("new-size");
    let (io, _) = config.join(SLUG, true);
    let file = Remembered::shared(config.file()).expect("beside");
    let mut studio = bare(Some(io), Remembered::open(Some(file.clone())));
    assert_eq!(studio.canvas.piece.size(), size::DEFAULT, "nothing remembered yet");
    assert!(studio.sizes.recent().is_empty(), "and no recent list");
    assert!(studio.new_piece(), "an empty piece asks for the size at once");
    studio.make_new((2560, 1440));
    assert_eq!(studio.canvas.piece.size(), (2560, 1440));
    studio.canvas.piece.place("one".to_owned(), RgbaImage::new(10, 10), String::new());
    assert!(!studio.new_piece(), "unsaved: a warning first");
    assert!(studio.status.contains("isn't saved"));
    assert!(studio.new_piece(), "then the sheet");
    studio.make_new((777, 333));
    assert_eq!(studio.canvas.piece.size(), (777, 333));
    assert_eq!(studio.canvas.piece.doc.layers.len(), 1, "Paper alone");
    assert_eq!(Remembered::open(Some(file.clone())).size(), (777, 333), "remembered in canvas.json");
    assert_eq!(studio.sizes.recent(), [(777, 333), (2560, 1440)], "newest first");
    let entries = std::fs::read_to_string(config.file()).expect("io.json");
    assert!(!entries.contains("777"), "io.json holds folders only");
    // The next start opens at it.
    let (io, _) = config.join(SLUG, true);
    let studio = bare(Some(io), Remembered::open(Some(file)));
    assert_eq!(studio.canvas.piece.size(), (777, 333));
    let _ = std::fs::remove_dir_all(&dir);
}

/// [485]: a new piece is one Paper layer, #F2F0EB, over a transparent
/// canvas. Hidden, the view is the checkerboard; erased, the checkerboard
/// shows there and Export as PNG writes clear pixels; and while Paper is
/// untouched a `.zyme` still opens whole onto it.
#[test]
fn a_new_piece_is_paper_over_transparency() {
    let (config, dir) = scratch("paper");
    let (io, _) = config.join(SLUG, true);
    let output = dir.join("Z");
    let mut studio = Studio::new(Some(io), Remembered::open(None));
    let size = studio.canvas.piece.size();
    let paper = &studio.canvas.piece.doc.layers;
    assert_eq!((paper.len(), paper[0].props.name.as_str()), (1, zyme_format::PAPER));
    assert_eq!(paper[0].pixels().dimensions(), size, "the whole canvas");
    assert!(paper[0].pixels().pixels().all(|p| p.0 == zyme_format::PAPER_COLOUR));
    assert!(studio.blank() && !studio.canvas.piece.unsaved);
    assert_eq!(studio.canvas.piece.ground(), zyme_canvas::Ground::Checker);

    let saved = dir.join("piece.zyme");
    zyme_format::save_as(&saved, &mut zyme_format::Document::on_paper(40, 30)).expect("saved");
    assert!(studio.opens_whole(&saved), "untouched Paper opens a piece whole");

    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    let view = |studio: &mut Studio| {
        studio.canvas.piece.touch(studio.canvas.piece.bounds());
        let shown = studio.canvas.redraw().expect("a view").image.to_rgb8().expect("rgb");
        shown.as_slice().iter().map(|p| [p.r, p.g, p.b]).collect::<Vec<_>>()
    };
    let [r, g, b, _] = zyme_format::PAPER_COLOUR;
    assert!(view(&mut studio).iter().all(|&p| p == [r, g, b]), "Paper, edge to edge");
    assert!(studio.canvas.piece.toggle_visible(0));
    let mut greys: Vec<[u8; 3]> = view(&mut studio);
    greys.sort_unstable();
    greys.dedup();
    assert_eq!(greys.len(), 2, "hidden, the checkerboard's two greys: {greys:?}");
    assert!(greys.iter().all(|p| p[0] == p[1] && p[1] == p[2]), "neutral");
    assert!(!studio.opens_whole(&saved), "a touched piece isn't replaced");
    assert!(studio.canvas.piece.toggle_visible(0));

    assert!(studio.choose_tool(Kind::Erase));
    let (x, y) = (size.0 as f32 / 2.0, size.1 as f32 / 2.0);
    assert_eq!(studio.press(x - 60.0, y), Pressed::Started);
    studio.canvas.drag(x, y);
    studio.canvas.drag(x + 60.0, y);
    assert!(studio.canvas.release());
    let (cx, cy) = (size.0 / 2, size.1 / 2);
    assert_eq!(flat(&mut studio).get_pixel(cx, cy)[3], 0, "erased to the canvas's own alpha");
    let shown = view(&mut studio);
    assert!(shown.iter().any(|p| greys.contains(p)), "the checkerboard shows through");
    let job = studio.export("20261203-120000".to_owned()).expect("a job");
    studio.exported(job.run());
    let name = studio.status.strip_prefix("Exported ").expect("confirmed").to_owned();
    let written = image::open(output.join(&name)).expect("a png").to_rgba8();
    assert_eq!(written.get_pixel(cx, cy)[3], 0, "exported clear");
    assert_eq!(written.get_pixel(2, 2).0, zyme_format::PAPER_COLOUR, "and Paper where it's left");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Z makes, edits and saves a piece at each preset and at a typed size:
/// a picture lands fitted to it and centred, every brush works it (Blur and
/// Smudge reaching past the picture to the whole canvas), and the saved
/// `.zyme` is that size.
#[test]
fn every_preset_and_a_typed_size_make_edit_and_save() {
    let (_, dir) = scratch("presets");
    let typed = size::parse("1234", " 777").expect("typed");
    let sizes = size::PRESETS.iter().map(|&(_, size)| size).chain([typed]);
    for size in sizes {
        let mut studio = bare(None, Remembered::open(None));
        studio.make_new(size);
        studio.canvas.camera.set_view(900.0, 800.0);
        let picture = piece::fit(RgbaImage::from_pixel(3000, 3000, image::Rgba([30, 160, 90, 255])), size);
        assert!(studio.land(&chosen(dir.join("big.png")), Ok(picture)), "{size:?}: the first fits the view");
        let at = studio.canvas.piece.layer_rect();
        assert!(at.x0 >= 0 && at.y0 >= 0 && at.x1 <= size.0 as i32 && at.y1 <= size.1 as i32, "{size:?}: {at:?}");
        let before = flat(&mut studio);
        assert_eq!(before.dimensions(), size);
        studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
        for tool in [Kind::Blur, Kind::Smudge, Kind::Noise, Kind::Erase] {
            assert!(studio.choose_tool(tool));
            let (x, y) = middle(&studio);
            assert_eq!(studio.press(x, y), Pressed::Started, "{size:?} {tool:?}");
            if tool.reaches_the_canvas() {
                let canvas = studio.canvas.piece.bounds();
                assert_eq!(
                    studio.canvas.piece.layer_rect(),
                    at.union(canvas),
                    "{size:?}: {tool:?} reaches the whole canvas"
                );
            }
            studio.canvas.drag(x + 80.0, y + 30.0);
            assert!(studio.canvas.release());
        }
        assert!(flat(&mut studio) != before, "{size:?}: edited");
        let saved = studio.canvas.piece.save(Some(&dir.join(format!("{}x{}", size.0, size.1)))).expect("saved");
        let doc = zyme_format::load(&saved).expect("loaded");
        assert_eq!((doc.width, doc.height), size, "saved at its size");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Canvas size, through Z: Mod + Shift + C opens the sheet (and waits for
/// a drag to land, as a save does), it grows and shrinks the piece around
/// each anchor with its layers kept, and it's one step Mod + Z undoes.
#[test]
fn canvas_size_grows_and_shrinks_around_each_anchor_with_layers_kept() {
    for anchor in Anchor::ALL {
        for to in [(2400, 2400), (900, 1100)] {
            let mut studio = studio_with_a_layer();
            let before: Vec<(i32, i32, RgbaImage)> =
                studio.canvas.piece.doc.layers.iter().map(|l| (l.props.x, l.props.y, l.pixels().clone())).collect();
            assert_eq!(studio.key(Action::CanvasSize), Then::SizeSheet(true));
            assert!(studio.canvas_size(to, anchor), "{to:?} at {anchor:?}");
            assert_eq!(studio.canvas.piece.size(), to);
            let shift = anchor.shift((1600, 2000), to);
            for ((x, y, pixels), layer) in before.iter().zip(&studio.canvas.piece.doc.layers) {
                assert_eq!((layer.props.x, layer.props.y), (x + shift.0, y + shift.1), "{to:?} at {anchor:?}");
                assert!(layer.pixels() == pixels, "the layer keeps its pixels");
            }
            assert_eq!(flat(&mut studio).dimensions(), to);
            assert!(studio.status.contains("1600 × 2000"), "{}", studio.status);
            assert_eq!(studio.key(Action::Canvas(zyme_canvas::keys::CanvasKey::Undo)), Then::Show);
            assert_eq!(studio.canvas.piece.size(), (1600, 2000), "one step back");
            assert_eq!(studio.canvas.piece.doc.layers[0].props.x, before[0].0);
        }
    }
    // A drag in progress lands first.
    let mut studio = studio_with_a_layer();
    let (x, y) = middle(&studio);
    studio.press(x, y);
    assert_eq!(studio.key(Action::CanvasSize), Then::Nothing);
    assert!(!studio.canvas_size((2000, 2000), Anchor::CENTRE));
    studio.canvas.release();
    assert_eq!(studio.key(Action::CanvasSize), Then::SizeSheet(true));
}

/// Selections in Z, through its keys: Select all, then Invert, Feather,
/// Delete, Copy and Cut to a new layer, each piece-changing one undone and
/// redone byte for byte; a selection set as a tool will set one (a mask)
/// works the same. With nothing selected, Edit ▸ Clear says so and Delete
/// deletes the layer, even the last, one undo bringing it back ([163]).
#[test]
fn selections_through_the_keys() {
    use slint::platform::Key;
    use zyme_canvas::{Combine, Selection};
    type Layers = (Vec<(zyme_format::LayerProps, RgbaImage)>, Option<usize>);
    let layers = |studio: &Studio| -> Layers {
        let all =
            studio.canvas.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect();
        (all, studio.canvas.piece.current())
    };
    let key = |studio: &mut Studio, text: &str, command: bool, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command, shift, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let delete = char::from(Key::Delete).to_string();
    let undo_redo = |studio: &mut Studio, before: &Layers, after: &Layers, what: &str| {
        assert_eq!(key(studio, "z", true, false), Then::Show);
        assert!(layers(studio) == *before, "{what}: undone, byte for byte");
        assert_eq!(key(studio, "Z", true, true), Then::Show);
        assert!(layers(studio) == *after, "{what}: redone, byte for byte");
    };

    let mut studio = studio_with_a_layer();
    assert_eq!(studio.menu("edit.clear"), Then::Show);
    assert_eq!(studio.status, "Nothing is selected.");
    let before = layers(&studio);
    assert_eq!(key(&mut studio, &delete, false, false), Then::Show);
    assert_eq!(studio.status, "Deleted the layer.");
    let after = layers(&studio);
    assert!(after.0.is_empty(), "the last layer goes, as Layer ▸ Delete's does");
    undo_redo(&mut studio, &before, &after, "delete the layer");
    assert_eq!(key(&mut studio, "z", true, false), Then::Show);
    assert!(layers(&studio) == before);
    let rect = studio.canvas.piece.layer_rect();

    // Select all, then Invert: nothing; Invert again: all.
    key(&mut studio, "a", true, false);
    assert_eq!(studio.canvas.selection().map(Selection::bounds), Some(studio.canvas.piece.bounds()));
    key(&mut studio, "I", true, true);
    assert!(studio.canvas.selection().is_none());
    key(&mut studio, "I", true, true);
    assert!(studio.canvas.selection().is_some());
    key(&mut studio, "d", true, false);
    assert!(studio.canvas.selection().is_none(), "Mod + D deselects");

    // A mask as a tool hands one over: the layer's left half, feathered.
    let half = image::GrayImage::from_fn(studio.canvas.piece.size().0, studio.canvas.piece.size().1, |x, y| {
        let inside = (x as i32) < (rect.x0 + rect.x1) / 2 && (y as i32) >= rect.y0 && (y as i32) < rect.y1;
        image::Luma([if inside { 255 } else { 0 }])
    });
    assert!(studio.canvas.select(half, Combine::Replace));
    studio.canvas.feather = 4.0;
    // Shift + F6 (and Select ▸ Feather…) asks for the radius first; the
    // sheet's Feather feathers by it.
    let shift_f6 = char::from(Key::F6).to_string();
    assert_eq!(key(&mut studio, &shift_f6, false, true), Then::FeatherSheet(true));
    assert_eq!(studio.menu("select.feather"), Then::FeatherSheet(true));
    assert!(studio.feather_by(4.0));
    let mid = (rect.x0 + rect.x1) / 2;
    let edge = studio.canvas.selection().map_or(0, |selection| selection.at(mid, (rect.y0 + rect.y1) / 2));
    assert!(edge > 0 && edge < 255, "feathered: {edge}");

    // Copy to a new layer, Mod + J.
    let before = layers(&studio);
    key(&mut studio, "j", true, false);
    let after = layers(&studio);
    assert_eq!(after.0.len(), 2, "copied to a new layer");
    assert_eq!(after.1, Some(1), "above, and worked on");
    assert!(after.0[0] == before.0[0], "the source kept");
    undo_redo(&mut studio, &before, &after, "copy");

    // Cut to a new layer from the bottom one, Mod + Shift + J.
    studio.canvas.piece.choose(0);
    let before = layers(&studio);
    key(&mut studio, "J", true, true);
    let after = layers(&studio);
    assert_eq!(after.0.len(), 3);
    assert_eq!(after.1, Some(1), "directly above the source");
    assert!(after.0[0].1 != before.0[0].1, "cut from the source");
    undo_redo(&mut studio, &before, &after, "cut");

    // Delete through it on the top layer.
    studio.canvas.piece.choose(2);
    let before = layers(&studio);
    let backspace = char::from(Key::Backspace).to_string();
    key(&mut studio, &backspace, false, false);
    let after = layers(&studio);
    assert!(after.0[2].1 != before.0[2].1 && after.0[..2] == before.0[..2], "only the current layer");
    undo_redo(&mut studio, &before, &after, "delete");
    assert!(studio.canvas.selection().is_some(), "undo leaves the selection");
}

/// Marquee (rectangle, ellipse) and Lasso (freehand, polygon, magnetic) through Z:
/// chosen by their letters, switched by the mode buttons, each making,
/// adding to (Shift) and subtracting from (Mod) the selection, with the
/// feather and anti-alias the settings give it; [81]'s operations work on
/// what they make, and a click deselects.
#[test]
fn marquee_and_lasso_in_every_mode() {
    use slint::platform::Key;
    let key = |studio: &mut Studio, text: &str, command: bool, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command, shift, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let selected =
        |studio: &Studio| studio.canvas.selection().map_or(0, |s| s.mask().iter().filter(|&&m| m >= 128).count());
    // A press at the canvas point, through the view, with Shift and Mod.
    let down = |studio: &mut Studio, (x, y): (f32, f32), shift: bool, command: bool| {
        let (ox, oy) = studio.canvas.camera.origin();
        let zoom = studio.canvas.camera.zoom();
        studio.canvas.shift.set(shift);
        studio.pointer_down(ox + x * zoom, oy + y * zoom, command);
        studio.canvas.shift.set(false);
    };
    let to = |studio: &mut Studio, (x, y): (f32, f32)| {
        let (ox, oy) = studio.canvas.camera.origin();
        let zoom = studio.canvas.camera.zoom();
        studio.canvas.pointer_moved(ox + x * zoom, oy + y * zoom);
    };
    // A drag across then down: a marquee's corners, a freehand's triangle.
    let drag = |studio: &mut Studio, from: (f32, f32), end: (f32, f32), shift: bool, command: bool| {
        down(studio, from, shift, command);
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            to(studio, (from.0 + (end.0 - from.0) * t, from.1));
        }
        for i in 1..=10 {
            let t = i as f32 / 10.0;
            to(studio, (end.0, from.1 + (end.1 - from.1) * t));
        }
        studio.canvas.pointer_up();
    };
    let click = |studio: &mut Studio, at: (f32, f32), shift: bool, command: bool| {
        down(studio, at, shift, command);
        studio.canvas.pointer_up();
    };

    for (member, tool, mode) in [
        (Member::Rectangle, Kind::Marquee, 0),
        (Member::Ellipse, Kind::Marquee, 1),
        (Member::Lasso, Kind::Lasso, 0),
        (Member::Polygon, Kind::Lasso, 1),
        (Member::Magnetic, Kind::Lasso, 2),
    ] {
        let what = format!("{tool:?} mode {mode}");
        let mut studio = studio_with_a_layer();
        // Select's dropdown picks the kind ([166]).
        assert!(studio.pick(member));
        assert_eq!(studio.canvas.tool(), tool);
        assert_eq!(studio.member(), Some(member), "{what}");
        let rect = studio.canvas.piece.layer_rect();
        let (x0, y0) = (rect.x0 as f32, rect.y0 as f32);
        // The magnetic lasso is clicked as the polygon is: its clicks are
        // anchors, and Enter closes it.
        let polygon = tool == Kind::Lasso && mode >= 1;
        // A shape over the layer's left part, then one over its right part.
        let make = |studio: &mut Studio, left: f32, shift: bool, command: bool| {
            let (a, b) = ((x0 + left, y0 + 20.0), (x0 + left + 150.0, y0 + 200.0));
            if polygon {
                click(studio, a, shift, command);
                click(studio, (b.0, a.1), false, false);
                click(studio, b, false, false);
                assert!(studio.canvas.tracing());
                assert_eq!(key(studio, &char::from(Key::Return).to_string(), false, false), Then::Show, "Enter closes");
            } else {
                drag(studio, a, b, shift, command);
            }
        };
        make(&mut studio, 10.0, false, false);
        let one = selected(&studio);
        assert!(one > 0, "{what}: makes a selection");
        make(&mut studio, 120.0, true, false);
        let both = selected(&studio);
        assert!(both > one, "{what}: Shift adds");
        make(&mut studio, 120.0, false, true);
        assert!(selected(&studio) < both, "{what}: Mod subtracts");

        // [81]'s operations on the result: Copy up, then Delete.
        let count = studio.canvas.piece.doc.layers.len();
        assert_eq!(key(&mut studio, "j", true, false), Then::Show);
        assert_eq!(studio.canvas.piece.doc.layers.len(), count + 1, "{what}: copied up");
        studio.canvas.piece.choose(0);
        let before = studio.canvas.piece.layer().map(|layer| layer.pixels().clone());
        assert_eq!(studio.menu("edit.clear"), Then::Show);
        let after = studio.canvas.piece.layer().map(|layer| layer.pixels().clone());
        assert!(after != before, "{what}: Edit ▸ Clear deleted through it");

        // The settings' feather and anti-alias reach the mask.
        let finish = studio.finish().expect("a selection tool");
        *finish = Finish { feather: 6.0, anti_alias: true };
        make(&mut studio, 10.0, false, false);
        let soft = studio.canvas.selection().expect("selected").mask().iter().any(|&m| m > 0 && m < 255);
        assert!(soft, "{what}: feathered");

        // A click (no polygon: Esc cancels one instead) deselects.
        if polygon {
            click(&mut studio, (x0, y0), false, false);
            assert_eq!(key(&mut studio, &char::from(Key::Escape).to_string(), false, false), Then::Show, "Esc cancels");
            assert!(!studio.canvas.outlining() && studio.canvas.selection().is_some());
        } else {
            click(&mut studio, (x0 + 50.0, y0 + 50.0), false, false);
            assert!(studio.canvas.selection().is_none(), "{what}: a click deselects");
        }
    }
}

/// The mode switch drops an open polygon; the tool's settings are its own.
#[test]
fn the_selection_tools_keep_their_own_settings() {
    let mut studio = studio_with_a_layer();
    assert!(studio.choose_tool(Kind::Lasso));
    assert!(studio.choose_mode(1));
    studio.pointer_down(100.0, 100.0, false);
    studio.canvas.pointer_up();
    assert!(studio.canvas.tracing());
    assert!(studio.choose_mode(0));
    assert!(!studio.canvas.outlining(), "the other mode drops it");
    if let Some(finish) = studio.finish() {
        finish.feather = 12.0;
    }
    assert!(studio.choose_tool(Kind::Marquee));
    assert_eq!(studio.finish().map(|finish| finish.feather), Some(0.0), "Marquee's own, 0 by default");
    assert!(studio.finish().is_some_and(|finish| finish.anti_alias), "anti-aliased by default");
    assert!(studio.choose_tool(Kind::Blur));
    assert!(studio.finish().is_none());
    assert_eq!(studio.member(), None);
}

/// A Custom theme's sheet ([482], a piece with guides): Export as PNG
/// leaves the guides out and offers `~/Themes/<piece>.png`; an
/// ordinary export of it leaves them out too.
#[test]
fn a_theme_sheet_exports_without_its_guides() {
    let (config, _dir) = scratch("export-sheet");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    assert!(studio.export_sheet().is_none());
    assert_eq!(studio.status, "Import or open a picture first.");
    let mut doc = zyme_format::Document::new(4, 2);
    doc.layers.push(zyme_format::Layer::new("ground", RgbaImage::from_pixel(4, 2, image::Rgba([255; 4]))));
    let mut guides = zyme_format::Layer::new("guides", RgbaImage::from_pixel(4, 2, image::Rgba([255, 0, 128, 255])));
    guides.props.guide = true;
    doc.layers.push(guides);
    studio.canvas.open(doc, PathBuf::from("/z/theme-20261203-120000.zyme"));
    let (plain, suggested) = studio.export_sheet().expect("a sheet");
    assert!(studio.export_sheet().is_none(), "one at a time");
    assert_eq!(plain.layers.len(), 1, "no guides");
    assert_eq!(zyme_format::flatten(&plain).get_pixel(0, 0).0, [255; 4]);
    let themes = zyme_app::custom_theme::user_folder().expect("a home");
    assert_eq!(suggested, themes.join("theme-20261203-120000.png"));
    studio.sheet_not_exported();
    let job = studio.export("20261203-120001".to_owned()).expect("a job");
    let zyme_canvas::export::What::Canvas(doc) = &job.what else { panic!("the canvas") };
    assert!(!doc.has_guides(), "an export never carries guides");
}

/// Export layer as PNG ([91], its own item since [127]): the whole layer
/// and then a selection's part, each trimmed with its alpha, straight into
/// Z's output folder (made though it was missing), named for the layer and
/// the stamp, a second in the same second taking `-2`; nothing showing
/// writes nothing and says so.
#[test]
fn export_layer_writes_the_layer_or_the_selection_trimmed() {
    use zyme_canvas::Combine;
    let (config, dir) = scratch("export");
    let (io, _) = config.join(SLUG, true);
    let output = dir.join("Z");
    std::fs::remove_dir_all(&output).expect("output gone");
    let mut studio = bare(Some(io), Remembered::open(None));
    let key = |studio: &mut Studio| {
        let press = zyme_canvas::keys::KeyPress {
            text: "W".into(),
            command: true,
            shift: true,
            alt: true,
            ..Default::default()
        };
        studio.key(keys::dispatch(&press, studio.context(false, false, false)).expect("taken"))
    };
    assert_eq!(key(&mut studio), Then::Export(true));
    assert!(studio.export_layer("s".to_owned()).is_none());
    assert_eq!(studio.status, "Import or open a picture first.");

    // A 60 × 50 layer, transparent but for an opaque 20 × 10 block at
    // (30, 25) and a faint pixel at (5, 40).
    let mut pixels = RgbaImage::new(60, 50);
    for x in 30..50 {
        for y in 25..35 {
            pixels.put_pixel(x, y, image::Rgba([200, 100, 50, 255]));
        }
    }
    pixels.put_pixel(5, 40, image::Rgba([0, 0, 0, 3]));
    studio.canvas.piece.place("part/one".to_owned(), pixels, "p.png".to_owned());
    let rect = studio.canvas.piece.layer_rect();

    let run = |studio: &mut Studio| {
        let job = studio.export_layer("20261027-120000".to_owned()).expect("a job");
        assert!(studio.export_layer("x".to_owned()).is_none(), "one at a time");
        assert!(studio.export("x".to_owned()).is_none(), "one at a time, of either");
        let result = job.run();
        studio.exported(result);
        let name = studio.status.strip_prefix("Exported ").expect("confirmed").to_owned();
        image::open(output.join(&name)).expect("a png").to_rgba8()
    };
    let whole = run(&mut studio);
    assert_eq!(studio.status, "Exported part-one-20261027-120000.png");
    assert_eq!(whole.dimensions(), (45, 16), "x 5..50, y 25..41");
    assert_eq!(whole.get_pixel(25, 0), &image::Rgba([200, 100, 50, 255]));
    assert_eq!(whole.get_pixel(0, 15)[3], 3);
    assert_eq!(whole.get_pixel(0, 0)[3], 0, "alpha kept");

    // A selection over the block's left half, at half strength.
    let size = studio.canvas.piece.size();
    let mask = image::GrayImage::from_fn(size.0, size.1, |x, y| {
        let (x, y) = (x as i32 - rect.x0, y as i32 - rect.y0);
        image::Luma([if (20..40).contains(&x) && (0..50).contains(&y) { 128 } else { 0 }])
    });
    assert!(studio.canvas.select(mask, Combine::Replace));
    let part = run(&mut studio);
    assert_eq!(studio.status, "Exported part-one-20261027-120000-2.png", "the stamp was taken");
    assert_eq!(part.dimensions(), (10, 10), "x 30..40 of the block");
    assert!(part.pixels().all(|p| p[3] == 128 && p[0] == 200));
    let mut files: Vec<_> =
        std::fs::read_dir(&output).expect("output").map(|e| e.expect("entry").file_name()).collect();
    files.sort();
    assert_eq!(
        files,
        ["part-one-20261027-120000-2.png", "part-one-20261027-120000.png"],
        "nothing else, no temp files"
    );

    // A selection over nothing that shows: nothing written.
    let mask = image::GrayImage::from_fn(size.0, size.1, |x, y| {
        image::Luma([if x as i32 - rect.x0 == 1 && y as i32 - rect.y0 == 1 { 255 } else { 0 }])
    });
    assert!(studio.canvas.select(mask, Combine::Replace));
    assert!(studio.export_layer("s".to_owned()).is_none());
    assert!(studio.status.starts_with("Nothing of this layer shows"), "{}", studio.status);
    assert_eq!(std::fs::read_dir(&output).expect("output").count(), 2);
}

/// Export as PNG ([127]): the whole canvas, every visible layer through
/// its mask, blend mode, opacity and HSL, at canvas size with its alpha
/// and untrimmed, equal to `zyme-format`'s flatten of the piece, whatever
/// is selected; named `untitled` until the piece is saved, then after it.
#[test]
fn export_writes_the_whole_canvas_flattened() {
    use zyme_canvas::Combine;
    let (config, dir) = scratch("export-canvas");
    let (io, _) = config.join(SLUG, true);
    let output = dir.join("Z");
    let mut studio = bare(Some(io), Remembered::open(None));
    let press = zyme_canvas::keys::KeyPress { text: "W".into(), command: true, shift: true, ..Default::default() };
    let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(action), Then::Export(false));
    assert!(studio.export("s".to_owned()).is_none());
    assert_eq!(studio.status, "Import or open a picture first.");

    // Three layers on the canvas, none covering all of it: an opaque one,
    // a half-transparent multiplied one with its hue turned, and a masked
    // one at 60 %, with a hidden one on top.
    let size = studio.canvas.piece.size();
    let block = |w: u32, h: u32, colour: [u8; 4]| RgbaImage::from_pixel(w, h, image::Rgba(colour));
    studio.canvas.piece.place("base".to_owned(), block(size.0 / 2, size.1 / 2, [40, 160, 220, 255]), String::new());
    studio.canvas.piece.place("tint".to_owned(), block(size.0 / 2, size.1 / 3, [250, 120, 30, 128]), String::new());
    let tint = studio.canvas.piece.current().expect("current");
    {
        let props = &mut studio.canvas.piece.doc.layers[tint].props;
        props.blend = Blend::Multiply;
        props.x += 7;
        props.adjust = Adjust { hue: 40.0, brightness: 15.0, contrast: 25.0, ..props.adjust };
    }
    studio.canvas.piece.place("masked".to_owned(), block(size.0 / 3, size.1 / 3, [10, 200, 90, 255]), String::new());
    let masked = studio.canvas.piece.current().expect("current");
    let (w, h) = (size.0 / 3, size.1 / 3);
    let mask = image::GrayImage::from_fn(w, h, |x, _| image::Luma([(x * 255 / w) as u8]));
    {
        let layer = &mut studio.canvas.piece.doc.layers[masked];
        layer.props.opacity = 0.6;
        layer.props.y -= 11;
        layer.mask = Some(zyme_format::Mask::new(0, 0, mask, 0));
    }
    studio.canvas.piece.place("hidden".to_owned(), block(size.0, size.1, [255, 0, 0, 255]), String::new());
    let hidden = studio.canvas.piece.current().expect("current");
    studio.canvas.piece.doc.layers[hidden].props.visible = false;
    // A selection doesn't narrow it.
    let selected = image::GrayImage::from_fn(size.0, size.1, |x, _| image::Luma([if x < 10 { 255 } else { 0 }]));
    assert!(studio.canvas.select(selected, Combine::Replace));

    let flat = zyme_format::flatten(&studio.canvas.piece.doc);
    assert!(flat.pixels().any(|p| p[3] == 0), "some of the canvas is transparent");
    let run = |studio: &mut Studio| {
        let job = studio.export("20261104-120000".to_owned()).expect("a job");
        assert!(studio.export_layer("x".to_owned()).is_none(), "one at a time, of either");
        let result = job.run();
        studio.exported(result);
        let name = studio.status.strip_prefix("Exported ").expect("confirmed").to_owned();
        (name.clone(), image::open(output.join(&name)).expect("a png").to_rgba8())
    };
    let (name, written) = run(&mut studio);
    assert_eq!(name, "untitled-20261104-120000.png");
    assert_eq!(written.dimensions(), size, "canvas size, untrimmed");
    assert!(written == flat, "the flatten, pixel for pixel");

    // Saved, it's named after the piece.
    let saved = dir.join("my piece.zyme");
    studio.canvas.piece.save(Some(&saved)).expect("saved");
    let (name, written) = run(&mut studio);
    assert_eq!(name, "my piece-20261104-120000.png");
    assert!(written == flat);
}

/// Layer masks through Z ([85]): Add from the selection, the mask's
/// thumbnail targeting it so every brush paints it (the Brush on P, black
/// hiding and white revealing, X swapping and D resetting them, [153]),
/// the pixels' thumbnail going back, Shift + click switching it
/// off, Invert, Apply and Delete, each one step that undoes; Cut a masked
/// copy; and a masked piece saved and loaded back the same.
#[test]
fn masks_through_z() {
    use zyme_canvas::Combine;
    let mut studio = studio_with_a_layer();
    let rect = studio.canvas.piece.layer_rect();
    let mid = (rect.x0 + rect.x1) / 2;
    let (cx, cy) = middle(&studio);
    let key = |studio: &mut Studio, text: &str, command: bool, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command, shift, ..Default::default() };
        keys::dispatch(&press, studio.context(false, false, false)).map(|action| studio.key(action))
    };
    let shows = |studio: &mut Studio, x: f32| flat(studio).get_pixel(x as u32, cy as u32)[3];
    let pixels = studio.canvas.piece.layer().map(|layer| layer.pixels().clone());

    // No mask yet: its thumbnail isn't there to target, and the commands say so.
    assert_eq!(studio.menu("layer.mask.invert"), Then::Nothing);
    assert_eq!(studio.status, "This layer has no mask.");
    assert!(studio.thumb(0, true, false) && !studio.canvas.piece.on_mask());
    assert_eq!(key(&mut studio, "x", false, false), None, "X is nothing off a mask");
    assert!(!studio.choose_tool(Kind::Brush), "no Brush off a mask");
    assert_eq!(key(&mut studio, "p", false, false), None, "nor its key");
    assert_eq!(key(&mut studio, "D", false, true), None, "nor Shift + D, the reset ([470])");

    // Add, from a selection of the layer's left half.
    let (width, height) = studio.canvas.piece.size();
    let half = image::GrayImage::from_fn(width, height, |x, _| image::Luma([if (x as i32) < mid { 255 } else { 0 }]));
    assert!(studio.canvas.select(half, Combine::Replace));
    assert_eq!(studio.menu("layer.add-mask"), Then::Show);
    assert_eq!(studio.menu("layer.add-mask"), Then::Nothing);
    assert_eq!(studio.status, "This layer has a mask already.");
    assert_eq!((shows(&mut studio, cx - 50.0), shows(&mut studio, cx + 50.0)), (255, 0));

    // The mask's thumbnail: Erase hides; the Brush's black hides and its
    // white reveals, X swapping them; the pixels never change.
    assert!(studio.thumb(0, true, false) && studio.canvas.piece.on_mask());
    assert!(studio.choose_tool(Kind::Erase));
    studio.canvas.settings_mut().size = 30.0;
    studio.press(cx - 50.0, cy);
    studio.canvas.drag(cx - 40.0, cy);
    studio.canvas.release();
    assert_eq!(shows(&mut studio, cx - 45.0), 0, "erase hides");
    let stroke = |studio: &mut Studio, x: f32, y: f32| {
        studio.press(x, y);
        studio.canvas.drag(x + 10.0, y);
        studio.canvas.release();
    };
    assert!(key(&mut studio, "p", false, false).is_some());
    assert_eq!(studio.canvas.tool(), Kind::Brush);
    assert_eq!(studio.canvas.greys, Greys::DEFAULT, "black to paint");
    studio.canvas.settings_mut().size = 30.0;
    studio.canvas.settings_mut().softness = 0.0;
    stroke(&mut studio, cx - 30.0, cy + 30.0);
    assert_eq!(flat(&mut studio).get_pixel((cx - 25.0) as u32, (cy + 30.0) as u32)[3], 0, "black hides");
    assert_eq!(key(&mut studio, "x", false, false), Some(Then::Show));
    assert_eq!(studio.canvas.greys, Greys { fore: 255, back: 0 }, "X swaps");
    stroke(&mut studio, cx + 50.0, cy);
    assert_eq!(shows(&mut studio, cx + 55.0), 255, "white reveals");
    assert_eq!(key(&mut studio, "D", false, true), Some(Then::Show));
    assert_eq!(studio.canvas.greys, Greys::DEFAULT, "Shift + D resets ([470])");
    // Each stroke one undo step: the white's undone, the black's still there.
    assert_eq!(key(&mut studio, "z", true, false), Some(Then::Show));
    assert_eq!(shows(&mut studio, cx + 55.0), 0, "the white stroke undone");
    assert_eq!(flat(&mut studio).get_pixel((cx - 25.0) as u32, (cy + 30.0) as u32)[3], 0, "the black kept");
    assert_eq!(key(&mut studio, "z", true, true), Some(Then::Show));
    assert_eq!(shows(&mut studio, cx + 55.0), 255, "redone");
    for tool in [Kind::Blur, Kind::Smudge, Kind::Noise] {
        assert!(studio.choose_tool(tool));
        let before = studio.canvas.piece.layer().and_then(|layer| layer.mask.clone());
        studio.press(cx - 20.0, cy - 30.0);
        for i in 1..=10 {
            studio.canvas.drag(cx - 20.0 + 4.0 * i as f32, cy - 30.0);
        }
        studio.canvas.release();
        let after = studio.canvas.piece.layer().and_then(|layer| layer.mask.clone());
        assert!(before.zip(after).is_some_and(|(a, b)| !a.same(&b)), "{tool:?} paints the mask");
    }
    assert!(studio.canvas.piece.layer().map(|layer| layer.pixels().clone()) == pixels, "the pixels untouched");

    // Shift + click on the mask switches it off: one step.
    let hidden = shows(&mut studio, cx - 45.0);
    assert!(hidden < 128, "{hidden}");
    studio.canvas.shift.set(true);
    assert!(studio.thumb(0, true, false));
    studio.canvas.shift.set(false);
    assert_eq!(studio.status, "Mask off: it hides nothing.");
    assert_eq!(shows(&mut studio, cx - 45.0), 255);
    assert_eq!(key(&mut studio, "z", true, false), Some(Then::Show));
    assert_eq!(shows(&mut studio, cx - 45.0), hidden, "undone: on again");

    // Layer ▸ Mask ▸ Invert, Disable, Apply and Delete, each undone.
    for id in ["layer.mask.invert", "layer.mask.toggle", "layer.mask.apply", "layer.mask.delete"] {
        let before = studio.canvas.piece.doc.clone();
        assert_eq!(studio.menu(id), Then::Show, "{id}");
        assert!(studio.canvas.piece.doc != before, "{id} changed the piece");
        assert_eq!(key(&mut studio, "z", true, false), Some(Then::Show));
        assert!(studio.canvas.piece.doc.layers == before.layers, "{id} undone");
    }
    // View alone and back, and Load as selection.
    assert_eq!(studio.menu("layer.mask.view"), Then::Show);
    assert!(studio.canvas.piece.viewing_mask());
    assert_eq!(studio.menu("layer.mask.view"), Then::Show);
    assert!(!studio.canvas.piece.viewing_mask());
    studio.canvas.select(image::GrayImage::from_pixel(width, height, image::Luma([255])), Combine::Replace);
    assert_eq!(studio.menu("select.deselect"), Then::Show);
    assert_eq!(studio.menu("layer.mask.load"), Then::Show, "loads");
    let shown = studio.canvas.piece.layer().and_then(|layer| layer.mask.clone()).expect("a mask");
    let loaded = studio.canvas.selection().map_or(0, |selection| selection.at(cx as i32 - 45, cy as i32));
    assert_eq!(loaded, shown.at(i64::from(cx as i32 - 45 - rect.x0), i64::from(cy as i32 - rect.y0)));
    assert_eq!(studio.menu("select.deselect"), Then::Show);
    // The pixels' thumbnail goes back to them.
    assert!(studio.thumb(0, false, false) && !studio.canvas.piece.on_mask());

    // Photoshop's thumbnail clicks ([96]): Mod + click loads the mask as
    // the selection, Mod + Alt subtracts it; Alt + click views it alone.
    studio.canvas.select(image::GrayImage::from_pixel(width, height, image::Luma([255])), Combine::Replace);
    assert!(studio.thumb(0, true, true), "loads");
    let loaded = studio.canvas.selection().map(|selection| selection.mask().clone());
    let mask = studio.canvas.piece.layer().and_then(|layer| layer.mask.clone()).expect("a mask");
    let at = |x: i32| loaded.as_ref().map(|m| m.get_pixel(x as u32, cy as u32)[0]);
    assert_eq!(at(cx as i32 - 45), Some(mask.at(i64::from(cx as i32 - 45 - rect.x0), i64::from(cy as i32 - rect.y0))));
    studio.canvas.alt.set(true);
    assert!(studio.thumb(0, true, true), "subtracts");
    let left = studio.canvas.selection().map_or(0, |selection| selection.at(cx as i32 + 45, cy as i32));
    // The mask there is nearly white: the Blur, Smudge and Noise strokes
    // above reach it, and with their dabs a tenth of the size apart their
    // soft edges lay down more than they did ([286]).
    let white = mask.at(i64::from(cx as i32 + 45 - rect.x0), i64::from(cy as i32 - rect.y0));
    assert!(
        white > 230 && u16::from(left) <= 257 - u16::from(white),
        "what the mask shows is taken away: {left} left of {white}"
    );
    assert!(studio.thumb(0, true, false) && studio.canvas.piece.viewing_mask(), "Alt + click views it");
    assert!(studio.thumb(0, true, false) && !studio.canvas.piece.viewing_mask(), "and again goes back");
    studio.canvas.alt.set(false);
    assert_eq!(studio.menu("layer.mask.delete"), Then::Show);
    // Layer ▸ Add mask, hiding: the selection hidden.
    assert!(studio.canvas.select(
        image::GrayImage::from_fn(width, height, |x, _| image::Luma([if (x as i32) < mid { 255 } else { 0 }])),
        Combine::Replace
    ));
    assert_eq!(studio.menu("layer.add-hiding-mask"), Then::Show);
    assert_eq!((shows(&mut studio, cx - 50.0), shows(&mut studio, cx + 50.0)), (0, 255), "hidden inside");
    // The options bar's Mask, with a mask: the selection replaces it; so
    // does Layer ▸ Mask ▸ Replace with selection, once it's changed.
    assert_eq!(studio.menu("layer.selection-mask"), Then::Show, "with a mask: the selection replaces it");
    assert_eq!((shows(&mut studio, cx - 50.0), shows(&mut studio, cx + 50.0)), (255, 0));
    assert_eq!(studio.menu("layer.mask.from-selection"), Then::Nothing);
    assert_eq!(studio.status, "The mask is the selection already.");
    assert_eq!(studio.menu("layer.mask.delete"), Then::Show);
    // Without one, Alt + the options bar's Mask hides it, as Alt + click did.
    studio.canvas.alt.set(true);
    assert_eq!(studio.menu("layer.selection-mask"), Then::Show);
    studio.canvas.alt.set(false);
    assert_eq!((shows(&mut studio, cx - 50.0), shows(&mut studio, cx + 50.0)), (0, 255), "hidden inside");
    assert_eq!(studio.menu("layer.selection-mask"), Then::Show);
    assert_eq!((shows(&mut studio, cx - 50.0), shows(&mut studio, cx + 50.0)), (255, 0));

    // A masked piece saves and loads back the same.
    let (_, dir) = scratch("masks");
    let saved = studio.canvas.piece.save(Some(&dir.join("masked.zyme"))).expect("saved");
    let loaded = zyme_format::load(&saved).expect("loaded");
    assert!(loaded == studio.canvas.piece.doc, "reopens identically");
    assert!(zyme_format::flatten(&loaded) == flat(&mut studio), "and flattens as it showed");

    // Cut, Mod + Shift + J: a masked copy of the whole layer.
    assert_eq!(studio.menu("layer.mask.delete"), Then::Show);
    let source = studio.canvas.piece.layer().map(|layer| layer.pixels().clone());
    assert_eq!(key(&mut studio, "J", true, true), Some(Then::Show));
    let copy = studio.canvas.piece.layer().expect("the copy");
    assert!(Some(copy.pixels()) == source.as_ref(), "the whole layer");
    assert!(copy.mask.is_some(), "masked by the selection");
    let _ = std::fs::remove_dir_all(dir);
}

/// Quick (Q) and Wand (A) through Z, on a picture with a clear subject (a
/// grainy disc on a grainy ground): chosen by their letters, each takes the
/// disc and stops at its edge; Shift adds to a Wand's, Mod subtracts from
/// either; the tolerance and Contiguous in the settings reach the tool;
/// [81]'s Copy up works on what they make; nothing is an undo step.
#[test]
fn quick_selection_and_the_wand_through_z() {
    let key = |studio: &mut Studio, text: &str, command: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let mut studio = bare(None, Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    let mut rng = fastrand_rng();
    let picture = RgbaImage::from_fn(400, 320, |x, y| {
        let inside = (x as f32 - 200.0).hypot(y as f32 - 160.0) < 100.0;
        let grain = rng() / 16;
        let [r, g, b] = if inside { [190, 120, 60] } else { [40, 70, 110] };
        image::Rgba([r + grain, g + grain, b + grain, 255])
    });
    studio.canvas.piece.place("subject".to_owned(), picture, "subject.png".to_owned());
    let rect = studio.canvas.piece.layer_rect();
    let centre = (rect.x0 as f32 + 200.0, rect.y0 as f32 + 160.0);
    let score = |studio: &Studio| {
        let Some(selection) = studio.canvas.selection() else { return (0.0, 0) };
        let (mut inside, mut hit, mut stray) = (0, 0, 0);
        for (x, y, m) in selection.mask().enumerate_pixels() {
            let d = (x as f32 + 0.5 - centre.0).hypot(y as f32 + 0.5 - centre.1);
            if d < 98.0 {
                inside += 1;
                hit += usize::from(m[0] >= 128);
            } else if d > 102.0 {
                stray += usize::from(m[0] >= 128);
            }
        }
        (hit as f32 / inside as f32, stray)
    };
    let screen = |studio: &Studio, (x, y): (f32, f32)| {
        let (ox, oy) = studio.canvas.camera.origin();
        let zoom = studio.canvas.camera.zoom();
        (ox + x * zoom, oy + y * zoom)
    };
    let before = flat(&mut studio);

    // The Wand: a click on the disc.
    assert!(studio.pick(Member::Wand));
    assert_eq!(studio.canvas.tool(), Kind::Wand);
    assert_eq!(studio.tolerance().copied(), Some(32), "Photoshop's 32 by default");
    let (x, y) = screen(&studio, centre);
    studio.pointer_down(x, y, false);
    studio.canvas.pointer_up();
    let (hit, stray) = score(&studio);
    assert!(hit > 0.99 && stray == 0, "the wand takes the disc: {hit}, {stray}");
    // Shift adds the ground, Mod takes the disc back out.
    let (gx, gy) = screen(&studio, (rect.x0 as f32 + 5.0, rect.y0 as f32 + 5.0));
    studio.canvas.shift.set(true);
    studio.pointer_down(gx, gy, false);
    studio.canvas.shift.set(false);
    studio.canvas.pointer_up();
    let all = studio.canvas.selection().map_or(0, |s| s.mask().iter().filter(|&&m| m >= 128).count());
    assert!(all > 400 * 320 - 200, "Shift adds the ground ({all})");
    studio.pointer_down(x, y, true);
    studio.canvas.pointer_up();
    assert!(score(&studio).0 < 0.01, "Mod subtracts the disc");
    // A tolerance of 0 on grain takes next to nothing; off Contiguous, at
    // 255, everything of the layer and the empty canvas besides.
    key(&mut studio, "d", true);
    if let Some(tolerance) = studio.tolerance() {
        *tolerance = 0;
    }
    studio.pointer_down(x, y, false);
    studio.canvas.pointer_up();
    assert!(score(&studio).0 < 0.2, "tolerance 0 keeps to the clicked colour");
    if let Some(tolerance) = studio.tolerance() {
        *tolerance = 255;
    }
    studio.canvas.wand.contiguous = false;
    studio.pointer_down(x, y, false);
    studio.canvas.pointer_up();
    let (width, height) = studio.canvas.piece.size();
    let everything = studio.canvas.selection().map_or(0, |s| s.mask().iter().filter(|&&m| m >= 128).count());
    assert_eq!(everything, (width * height) as usize);

    // Quick: a short stroke inside the disc.
    key(&mut studio, "d", true);
    assert!(studio.pick(Member::Quick));
    assert_eq!(studio.canvas.tool(), Kind::Quick);
    assert!(studio.context(false, false, false).brush, "[ ] size it");
    let size = studio.canvas.settings().size;
    assert_eq!(key(&mut studio, "]", false), Then::Show);
    assert_eq!(studio.canvas.settings().size, size + 5.0);
    let (x0, y0) = screen(&studio, (centre.0 - 30.0, centre.1));
    let (x1, y1) = screen(&studio, (centre.0 + 30.0, centre.1 + 20.0));
    studio.pointer_down(x0, y0, false);
    for i in 1..=10 {
        let t = i as f32 / 10.0;
        studio.canvas.pointer_moved(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
    }
    studio.canvas.frame();
    assert!(studio.canvas.selection().is_some(), "it shows while painting");
    studio.canvas.pointer_up();
    let (hit, stray) = score(&studio);
    assert!(hit > 0.99 && stray == 0, "quick selection takes the disc: {hit}, {stray}");

    // Copy up works on it: a disc-sized layer above.
    let count = studio.canvas.piece.doc.layers.len();
    assert_eq!(key(&mut studio, "j", true), Then::Show);
    assert_eq!(studio.canvas.piece.doc.layers.len(), count + 1);
    let copied = studio.canvas.piece.layer_rect();
    assert!((copied.x1 - copied.x0 - 200).abs() <= 4 && (copied.y1 - copied.y0 - 200).abs() <= 4, "{copied:?}");
    studio.canvas.piece.choose(0);

    // Mod: a stroke over the disc takes it out.
    let (cx, cy) = screen(&studio, centre);
    studio.pointer_down(cx, cy, true);
    studio.canvas.pointer_up();
    assert!(score(&studio).0 < 0.01, "Mod subtracts");

    // Nothing but Copy up was a step (and the import before it), and the
    // picture is as it was.
    assert!(studio.canvas.undo(), "Copy up");
    assert!(flat(&mut studio) == before);
    assert!(studio.canvas.undo(), "the import");
    assert!(studio.canvas.piece.doc.layers.is_empty() && !studio.canvas.undo(), "and nothing else");
    assert!(studio.canvas.redo() && studio.canvas.redo());

    // Each keeps its own tolerance and finish.
    if let Some(finish) = studio.finish() {
        finish.feather = 5.0;
    }
    assert!(studio.pick(Member::Wand));
    assert_eq!(studio.finish().map(|finish| finish.feather), Some(0.0));
    assert_eq!(studio.tolerance().copied(), Some(255));
    assert!(studio.pick(Member::Quick));
    assert_eq!(studio.tolerance().copied(), Some(32));
}

/// A studio with a 400 × 320 picture of an orange disc (radius 100) on
/// blue, then moved and shrunk to half (200 × 160) as Move and its
/// handles leave a layer: its pixels at its new size, its corner moved.
/// The disc's centre and radius on the canvas.
fn studio_with_a_moved_subject() -> (Studio, (f32, f32), f32) {
    let mut studio = bare(None, Remembered::open(None));
    let picture = RgbaImage::from_fn(400, 320, |x, y| {
        let inside = (x as f32 + 0.5 - 200.0).hypot(y as f32 + 0.5 - 160.0) < 100.0;
        image::Rgba(if inside { [220, 120, 60, 255] } else { [40, 70, 110, 255] })
    });
    studio.canvas.piece.place("subject".to_owned(), picture, "subject.png".to_owned());
    let layer = studio.canvas.piece.doc.layers.last_mut().expect("the layer");
    let half = image::imageops::resize(layer.pixels(), 200, 160, image::imageops::FilterType::CatmullRom);
    layer.set_pixels(half);
    layer.props.x = 123;
    layer.props.y = 457;
    (studio, (223.0, 537.0), 50.0)
}

/// How much of the disc the selection holds, and how many pixels well
/// outside it are selected.
fn disc_score(studio: &Studio, centre: (f32, f32), radius: f32) -> (f32, usize) {
    let Some(selection) = studio.canvas.selection() else { return (0.0, 0) };
    let (mut inside, mut hit, mut stray) = (0, 0, 0);
    for (x, y, m) in selection.mask().enumerate_pixels() {
        let d = (x as f32 + 0.5 - centre.0).hypot(y as f32 + 0.5 - centre.1);
        if d < radius - 3.0 {
            inside += 1;
            hit += usize::from(m[0] >= 128);
        } else if d > radius + 3.0 {
            stray += usize::from(m[0] >= 128);
        }
    }
    (hit as f32 / inside as f32, stray)
}

/// The model's stand-in: the subject is what's orange.
fn orange(image: &RgbaImage) -> Result<image::GrayImage, String> {
    Ok(image::GrayImage::from_fn(image.width(), image.height(), |x, y| {
        let [r, _, b, _] = image.get_pixel(x, y).0;
        image::Luma([if r > 150 && b < 100 { 255 } else { 0 }])
    }))
}

#[test]
fn cut_out_subject_selects_it_on_a_moved_resized_layer() {
    let mut empty = bare(None, Remembered::open(None));
    assert!(empty.cut_out().is_none());
    assert_eq!(empty.status, "Import or open a picture first.");

    let (mut studio, centre, radius) = studio_with_a_moved_subject();
    let press = zyme_canvas::keys::KeyPress { text: "O".into(), command: true, shift: true, ..Default::default() };
    let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(action), Then::CutOut);

    // A second request supersedes the first: the first lands as nothing.
    let first = studio.cut_out().expect("a job");
    assert!(studio.status.starts_with("Cutting out the subject of subject"));
    let second = studio.cut_out().expect("a job");
    assert_eq!(second.at, (123, 457));
    assert_eq!(second.pixels.dimensions(), (200, 160));
    let steps = studio.canvas.piece.can_undo();
    assert!(!studio.cut_done(first.run(orange)));
    assert!(studio.canvas.selection().is_none(), "superseded");
    assert!(studio.cut_done(second.run(orange)));
    let (hit, stray) = disc_score(&studio, centre, radius);
    assert!(hit > 0.99 && stray == 0, "the disc is selected where the layer lies: {hit}, {stray}");
    assert_eq!(studio.canvas.piece.can_undo(), steps, "no undo step");
    assert!(studio.cutting.is_none());

    // One landing during a press waits for the release.
    let job = studio.cut_out().expect("a job");
    studio.canvas.selecting(SelectKey::Deselect);
    assert!(studio.choose_tool(Kind::Marquee));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.pointer_down(10.0, 10.0, false);
    assert!(studio.canvas.pressing());
    assert!(!studio.cut_done(job.run(orange)));
    studio.canvas.pointer_up();
    assert!(studio.settle());
    let (hit, stray) = disc_score(&studio, centre, radius);
    assert!(hit > 0.99 && stray == 0, "selected at the release: {hit}, {stray}");

    // No subject, or a failure, leaves the selection as it was.
    let job = studio.cut_out().expect("a job");
    assert!(!studio.cut_done(job.run(|image| Ok(image::GrayImage::new(image.width(), image.height())))));
    assert!(studio.canvas.selection().is_some());
    assert!(studio.status.starts_with("No subject found"));
    let job = studio.cut_out().expect("a job");
    assert!(!studio.cut_done(job.run(|_| Err("offline".to_owned()))));
    assert_eq!(studio.status, "Couldn't cut out the subject: offline");
    assert!(studio.canvas.selection().is_some());
}

// The real model through Z, on the moved and shrunk layer. It downloads
// the weights the first time (4.6 MB), so it needs the network once: run
// with `cargo test -p zyme-z --release -- --ignored cut_out`.
#[test]
#[ignore = "downloads the model weights on first run"]
fn cut_out_subject_with_the_model() {
    let (mut studio, centre, radius) = studio_with_a_moved_subject();
    let job = studio.cut_out().expect("a job");
    let done = job.run(|image| {
        let matte = subject::matte(|line| eprintln!("{line}"))?;
        matte.mask(image).map_err(subject::readable)
    });
    assert!(studio.cut_done(done), "{}", studio.status);
    let (hit, stray) = disc_score(&studio, centre, radius);
    assert!(hit > 0.95 && stray < 200, "the model's subject is the disc: {hit}, {stray}");
}

/// Enter (with Shift and Mod as `shift` and `command`) through the
/// dispatcher, as the window sends it.
fn enter(studio: &mut Studio, shift: bool, command: bool) -> Then {
    let text = char::from(slint::platform::Key::Return).to_string();
    let press = zyme_canvas::keys::KeyPress { text, shift, command, ..Default::default() };
    let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
    studio.key(action)
}

/// A drag with the tool in hand, on the canvas.
fn drag(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
    assert_eq!(studio.press(from.0, from.1), Pressed::Started);
    studio.canvas.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    studio.canvas.drag(to.0, to.1);
    studio.canvas.release();
}

/// How many canvas pixels are at least half selected.
fn selected(studio: &Studio) -> usize {
    studio.canvas.selection().map_or(0, |selection| selection.mask().iter().filter(|&&v| v >= 128).count())
}

/// Each primitive (U, then each tile of the picker) is dragged out,
/// moved, scaled by a handle and turned by its knob, and Enter selects
/// it; Shift + Enter adds another, Mod + Enter takes one away, Esc drops
/// one. No layer is needed and nothing is an undo step.
#[test]
fn each_primitive_is_dragged_out_transformed_and_selected() {
    let mut studio = bare(None, Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    let press = zyme_canvas::keys::KeyPress { text: "u".into(), ..Default::default() };
    let action = keys::dispatch(&press, studio.context(false, false, false)).expect("U");
    assert_eq!(studio.key(action), Then::Show);
    assert_eq!(studio.canvas.tool(), Kind::Shape);
    assert_eq!(studio.shapes.len(), zyme_canvas::Primitive::ALL.len(), "no library without a home");
    for (index, primitive) in zyme_canvas::Primitive::ALL.into_iter().enumerate() {
        assert!(studio.choose_shape(index), "{primitive:?}");
        drag(&mut studio, (500.0, 600.0), (700.0, 800.0));
        let frame = studio.canvas.placement().expect("placed").frame;
        assert_eq!(frame.size, (200.0, 200.0), "{primitive:?}");
        // Moved from its middle, scaled from its bottom edge, turned.
        drag(&mut studio, (600.0, 700.0), (650.0, 720.0));
        let bottom = studio.canvas.placement().expect("placed").frame.handle(Handle::Bottom);
        drag(&mut studio, bottom, (bottom.0, bottom.1 + 50.0));
        let frame = studio.canvas.placement().expect("placed").frame;
        assert_eq!((frame.centre, frame.size), ((650.0, 745.0), (200.0, 250.0)), "{primitive:?}");
        let knob = frame.knob(studio.canvas.camera.zoom());
        drag(&mut studio, knob, (frame.centre.0 + 100.0, frame.centre.1 - 100.0));
        let frame = studio.canvas.placement().expect("placed").frame;
        assert!((frame.angle - std::f32::consts::FRAC_PI_4).abs() < 1e-3, "{primitive:?} turned");
        let expected = studio.canvas.placement().expect("placed").mask(studio.canvas.piece.size());
        assert_eq!(enter(&mut studio, false, false), Then::Show);
        assert!(!studio.canvas.placed());
        assert_eq!(studio.canvas.selection().expect("selected").mask(), &expected, "{primitive:?}");
        // Its middle is selected, but for the ring's hole.
        let middle = studio.canvas.selection().expect("selected").at(650, 745);
        assert_eq!(middle, if primitive == zyme_canvas::Primitive::Ring { 0 } else { 255 }, "{primitive:?}'s middle");
        let alone = selected(&studio);
        assert!(alone > 10_000, "{primitive:?}: {alone}");
        // Shift + Enter adds one beside it; Mod + Enter takes it away again.
        drag(&mut studio, (100.0, 100.0), (300.0, 300.0));
        enter(&mut studio, true, false);
        assert!(selected(&studio) > alone, "{primitive:?} added");
        drag(&mut studio, (100.0, 100.0), (300.0, 300.0));
        enter(&mut studio, false, true);
        assert_eq!(selected(&studio), alone, "{primitive:?} subtracted");
    }
    // Esc drops a placed shape and the selection stays.
    drag(&mut studio, (100.0, 100.0), (300.0, 300.0));
    let esc = zyme_canvas::keys::KeyPress {
        text: char::from(slint::platform::Key::Escape).to_string(),
        ..Default::default()
    };
    let action = keys::dispatch(&esc, studio.context(false, false, false)).expect("Esc");
    studio.key(action);
    assert!(!studio.canvas.placed() && studio.canvas.selection().is_some());
    assert!(!studio.canvas.piece.can_undo(), "no step");
    assert!(keys::sheet().iter().any(|(keys, _)| keys == "U"));
}

/// Shape from layer alpha, from layer brightness and from selection each
/// save a `.zb` into the library (`~/Zyme/shapes` under a scratch home),
/// named after the layer, chosen in the picker; each is placed again and
/// selects what it was made from.
#[test]
fn shapes_from_a_layer_and_the_selection_are_saved_and_placed_again() {
    let (config, dir) = scratch("shapes");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    let library = dir.join("Zyme").join(shapes::FOLDER);
    assert_eq!(studio.shapes.dir(), Some(library.as_path()));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    // A disc, its left half bright and its right half dark, on clear.
    let picture = RgbaImage::from_fn(200, 200, |x, y| {
        let inside = (x as f32 + 0.5 - 100.0).hypot(y as f32 + 0.5 - 100.0) < 80.0;
        let tone = if x < 100 { 240 } else { 20 };
        image::Rgba([tone, tone, tone, if inside { 255 } else { 0 }])
    });
    assert!(!studio.shape_from(shapes::Source::Alpha), "no layer yet");
    studio.canvas.piece.place("disc".to_owned(), picture, "disc.png".to_owned());
    assert!(studio.choose_tool(Kind::Shape));
    let primitives = studio.shapes.len();

    assert!(studio.shape_from(shapes::Source::Alpha), "{}", studio.status);
    let bundle = library.join("disc.zb");
    let saved = zyme_brush::load(&bundle).expect("a .zb in the library");
    assert_eq!(saved.manifest.name, "disc");
    assert_eq!((saved.mask.width, saved.mask.height), (160, 160), "trimmed to the disc");
    assert_eq!(saved.manifest.derived_from.as_deref(), Some("disc: alpha"));
    assert_eq!(studio.shapes.len(), primitives + 1);
    assert_eq!(studio.shapes.chosen(), primitives, "the new shape is chosen");
    assert!(studio.status.contains("disc.zb"), "{}", studio.status);

    // Placed again at its own size where the disc is: it selects the disc.
    let rect = studio.canvas.piece.layer_rect();
    let (x0, y0) = (rect.x0 as f32 + 20.0, rect.y0 as f32 + 20.0);
    drag(&mut studio, (x0, y0), (x0 + 160.0, y0 + 160.0));
    enter(&mut studio, false, false);
    let disc = std::f32::consts::PI * 80.0 * 80.0;
    assert!((selected(&studio) as f32 - disc).abs() / disc < 0.02, "{}", selected(&studio));
    let selection = studio.canvas.selection().expect("selected");
    assert_eq!(selection.at(rect.x0 + 100, rect.y0 + 100), 255);
    assert_eq!(selection.at(rect.x0 + 25, rect.y0 + 25), 0, "outside the disc");

    // Brightness: only the bright half; a second save of the same layer
    // takes `-2`.
    assert!(studio.shape_from(shapes::Source::Brightness), "{}", studio.status);
    let bright = zyme_brush::load(&library.join("disc-2.zb")).expect("the brightness shape");
    assert_eq!((bright.mask.width, bright.mask.height), (80, 160), "the bright half of the disc");
    assert!(bright.manifest.derived_from.as_deref().is_some_and(|d| d.contains("brightness 128")));
    let chosen = studio.shapes.entries().nth(studio.shapes.chosen()).and_then(|entry| entry.path.clone());
    assert_eq!(chosen, Some(library.join("disc-2.zb")), "the new shape is chosen (sorted by file name)");
    drag(&mut studio, (x0, y0), (x0 + 80.0, y0 + 160.0));
    enter(&mut studio, false, false);
    assert!((selected(&studio) as f32 - disc / 2.0).abs() / disc < 0.02, "{}", selected(&studio));

    // The selection (that half disc) saved, and placed again elsewhere,
    // twice as big: the same shape.
    assert!(studio.shape_from(shapes::Source::Selection), "{}", studio.status);
    let from_selection = zyme_brush::load(&library.join("selection.zb")).expect("the selection's shape");
    assert_eq!((from_selection.mask.width, from_selection.mask.height), (80, 160));
    studio.canvas.selecting(zyme_canvas::SelectKey::Deselect);
    drag(&mut studio, (900.0, 200.0), (1060.0, 520.0));
    enter(&mut studio, false, false);
    assert!((selected(&studio) as f32 - disc * 2.0).abs() / (disc * 2.0) < 0.02, "{}", selected(&studio));
    studio.canvas.selecting(zyme_canvas::SelectKey::Deselect);
    assert!(!studio.shape_from(shapes::Source::Selection), "nothing selected");
    assert_eq!(studio.status, "Nothing is selected.");

    // A fresh studio reads the library back; a broken bundle is left out.
    std::fs::create_dir_all(library.join("broken.zb")).expect("broken");
    let (io, _) = config.join(SLUG, true);
    let mut again = bare(Some(io), Remembered::open(None));
    assert_eq!(again.shapes.len(), primitives + 3);
    let names: Vec<String> = again.shapes.entries().skip(primitives).map(|e| e.stencil.name.clone()).collect();
    assert_eq!(names, ["disc", "disc", "selection"]);
    assert!(again.choose_shape(primitives + 2));
    std::fs::remove_dir_all(&dir).expect("cleanup");
}

/// Mirror through Z ([89]): Shift + Y makes a linked twin across the
/// vertical axis and turns Mirror on, a move and a stroke land on both,
/// Mod + Z takes both back as one step, Y turns Mirror off and they're
/// independent, and the axis control makes four-way twins. The twins
/// save as ordinary layers.
#[test]
fn mirror_through_z() {
    let key = |studio: &mut Studio, text: &str, shift: bool, command: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, command, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let twin_at = |studio: &Studio, index: usize| {
        let layer = &studio.canvas.piece.doc.layers[index];
        (layer.props.x, layer.props.y)
    };
    // Across the vertical axis of a 1600 px wide canvas.
    let across = |studio: &Studio| {
        let rect = studio.canvas.piece.layer_rect();
        (studio.canvas.piece.size().0 as i32 - rect.x1, rect.y0)
    };
    let mut studio = studio_with_a_layer();
    studio.choose_tool(Kind::Move);
    let (x, y) = middle(&studio);
    studio.press(x, y);
    studio.canvas.drag(x - 300.0, y - 100.0);
    studio.canvas.release();
    assert!(!studio.canvas.piece.mirror.on);

    assert_eq!(key(&mut studio, "Y", true, false), Then::Show);
    assert!(studio.status.starts_with("Mirrored vertical"), "{}", studio.status);
    assert_eq!(studio.canvas.piece.doc.layers.len(), 2);
    assert!(studio.canvas.piece.mirror.on);
    assert_eq!(studio.canvas.mirror_guide(), (true, false));
    studio.canvas.piece.choose(0);
    assert_eq!(twin_at(&studio, 1), across(&studio));
    let pixels = studio.canvas.piece.doc.layers[0].pixels().clone();
    assert_eq!(studio.canvas.piece.doc.layers[1].pixels(), &image::imageops::flip_horizontal(&pixels));
    assert_eq!(key(&mut studio, "Y", true, false), Then::Show);
    assert_eq!(studio.status, "This layer has twins already.");

    // A move and a stroke on the original land on its twin.
    let before = studio.canvas.piece.doc.layers.clone();
    let (x, y) = middle(&studio);
    drag(&mut studio, (x, y), (x + 50.0, y + 30.0));
    assert_eq!(twin_at(&studio, 1), across(&studio));
    studio.choose_tool(Kind::Erase);
    let (x, y) = middle(&studio);
    drag(&mut studio, (x - 80.0, y), (x + 80.0, y + 20.0));
    let pixels = studio.canvas.piece.doc.layers[0].pixels().clone();
    assert_eq!(studio.canvas.piece.doc.layers[1].pixels(), &image::imageops::flip_horizontal(&pixels));
    // Undone, both go back together, a step a gesture.
    assert_eq!(key(&mut studio, "z", false, true), Then::Show);
    assert_eq!(key(&mut studio, "z", false, true), Then::Show);
    let layers = &studio.canvas.piece.doc.layers;
    assert!(layers.iter().zip(&before).all(|(a, b)| a.props == b.props && a.pixels() == b.pixels()));

    // Off, the twin stays put.
    assert_eq!(key(&mut studio, "y", false, false), Then::Show);
    assert!(!studio.canvas.piece.mirror.on && studio.status.starts_with("Mirror off"));
    assert_eq!(studio.canvas.mirror_guide(), (false, false));
    let still = twin_at(&studio, 1);
    studio.choose_tool(Kind::Move);
    let (x, y) = middle(&studio);
    drag(&mut studio, (x, y), (x - 40.0, y));
    assert_eq!(twin_at(&studio, 1), still);
    assert!(studio.canvas.piece.twin(1).is_some(), "the link is kept");

    // Both axes: three twins of a fresh layer, four-way.
    assert_eq!(key(&mut studio, "y", false, false), Then::Show);
    assert_eq!(studio.menu("image.axis-2"), Then::Show, "Image ▸ Mirror ▸ Both axes");
    assert_eq!(studio.menu("image.axis-2"), Then::Nothing, "already");
    assert!(!studio.choose_axis(9));
    studio.canvas.piece.place(
        "other".to_owned(),
        RgbaImage::from_pixel(40, 30, image::Rgba([1, 2, 3, 255])),
        String::new(),
    );
    assert_eq!(studio.menu("image.mirror-duplicate"), Then::Show);
    assert_eq!(studio.canvas.piece.doc.layers.len(), 6);
    assert_eq!(studio.canvas.mirror_guide(), (true, true));

    // Saved, they're ordinary layers.
    let (_, dir) = scratch("mirror");
    let path = studio.canvas.piece.save(Some(&dir.join("twins"))).expect("saved");
    let doc = zyme_format::open(&path).expect("opened");
    assert_eq!(doc.layers.len(), 6);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Rotate, distort and flip through Z ([90]): a drag just outside a
/// corner turns the layer (Shift snapping it to a quarter turn), Mod +
/// drag on each corner distorts it, H and Shift + H flip it; each is one
/// step Mod + Z takes back, and the piece saves and opens as it shows.
#[test]
fn rotate_distort_and_flip_through_z() {
    let key = |studio: &mut Studio, text: &str, shift: bool, command: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, command, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let mut studio = studio_with_a_layer();
    assert!(studio.canvas.transforms, "Z turns them on");
    studio.choose_tool(Kind::Move);
    let source = studio.canvas.piece.layer().expect("a layer").pixels().clone();
    let at = studio.canvas.piece.layer_rect();
    let mut steps = 0;

    // A quarter turn, from just outside the top right corner.
    let quad = studio.canvas.quad().expect("corners");
    let (cx, cy) = zyme_canvas::transform::centre(&quad);
    let (kx, ky) = (quad[1].0 + 15.0, quad[1].1 - 15.0);
    let reach = (kx - cx).hypot(ky - cy);
    let start = (ky - cy).atan2(kx - cx);
    let screen = |studio: &Studio, angle: f32| {
        studio.canvas.camera.to_screen(cx + reach * angle.cos(), cy + reach * angle.sin())
    };
    studio.canvas.shift.set(true);
    let (sx, sy) = screen(&studio, start);
    studio.pointer_down(sx, sy, false);
    assert!(studio.canvas.turning());
    for t in 1..=3 {
        let (x, y) = screen(&studio, start + (29.0 * t as f32).to_radians());
        studio.canvas.pointer_moved(x, y);
        studio.canvas.frame();
    }
    studio.canvas.pointer_up();
    studio.canvas.shift.set(false);
    steps += 1;
    let turned = studio.canvas.piece.layer_rect();
    assert_eq!(turned, zyme_canvas::rect::Rect::sized(at.x0 + 30, at.y0 - 30, 240, 300));
    let quarter = image::imageops::rotate90(&source);
    let pixels = studio.canvas.piece.layer().expect("a layer").pixels().clone();
    assert!(pixels.pixels().zip(quarter.pixels()).all(|(a, b)| a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 1)));

    // Each corner, Mod + dragged.
    for corner in 0..4 {
        let quad = studio.canvas.quad().expect("corners");
        let (sx, sy) = studio.canvas.camera.to_screen(quad[corner].0, quad[corner].1);
        studio.pointer_down(sx, sy, true);
        assert!(studio.canvas.posing(), "corner {corner}");
        studio.canvas.pointer_moved(sx + 12.0, sy - 9.0);
        studio.canvas.frame();
        studio.canvas.pointer_up();
        steps += 1;
        let now = studio.canvas.quad().expect("corners");
        let zoom = studio.canvas.camera.zoom();
        let moved = (now[corner].0 - quad[corner].0, now[corner].1 - quad[corner].1);
        assert!((moved.0 - 12.0 / zoom).abs() < 0.05 && (moved.1 + 9.0 / zoom).abs() < 0.05, "{corner}: {moved:?}");
    }

    // Flips, by key.
    let before = studio.canvas.piece.layer().expect("a layer").pixels().clone();
    assert_eq!(key(&mut studio, "h", false, false), Then::Show);
    assert_eq!(studio.status, "Flipped horizontal.");
    assert_eq!(studio.canvas.piece.layer().expect("a layer").pixels(), &image::imageops::flip_horizontal(&before));
    assert_eq!(key(&mut studio, "H", true, false), Then::Show);
    assert_eq!(studio.canvas.piece.layer().expect("a layer").pixels(), &image::imageops::rotate180(&before));
    steps += 2;

    // Saved, it opens as it shows.
    let (_, dir) = scratch("transform");
    let path = studio.canvas.piece.save(Some(&dir.join("turned"))).expect("saved");
    let doc = zyme_format::open(&path).expect("opened");
    let layer = studio.canvas.piece.layer().expect("a layer");
    assert_eq!(doc.layers[0].pixels(), layer.pixels());
    assert_eq!((doc.layers[0].props.x, doc.layers[0].props.y), (layer.props.x, layer.props.y));
    let _ = std::fs::remove_dir_all(&dir);

    // Every step undone, the layer is as it came in.
    for _ in 0..steps {
        assert_eq!(key(&mut studio, "z", false, true), Then::Show);
    }
    assert_eq!(studio.canvas.piece.layer().expect("a layer").pixels(), &source);
    assert_eq!(studio.canvas.piece.layer_rect(), at);
}

/// Layers reorder through Z ([101]): Mod + ] and Mod + [ move the current
/// layer up and down, with Shift to the top and the bottom, a row dragged
/// in the list lands where it's dropped, and each is one step Mod + Z
/// takes back. The moved layer keeps its mask and stays the current one,
/// and a move that can't happen says why.
#[test]
fn layers_reorder_by_key_and_by_drag() {
    let key = |studio: &mut Studio, text: &str, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, command: true, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let names = |studio: &Studio| -> Vec<String> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    let mut studio = studio_with_a_layer();
    for name in ["two", "three"] {
        let pixels = RgbaImage::from_pixel(80, 60, image::Rgba([200, 30, 30, 255]));
        studio.canvas.piece.place(name.to_owned(), pixels, String::new());
    }
    studio.canvas.piece.choose(0);
    assert_eq!(studio.menu("layer.add-mask"), Then::Show);
    let current = |studio: &Studio| studio.canvas.piece.layer().map(|layer| layer.props.name.clone());

    assert_eq!(key(&mut studio, "]", false), Then::Show);
    assert_eq!(names(&studio), ["two", "noisy", "three"]);
    assert_eq!(studio.status, "Moved noisy to 2 of 3.");
    assert_eq!(key(&mut studio, "}", true), Then::Show);
    assert_eq!(names(&studio), ["two", "three", "noisy"]);
    assert_eq!(studio.status, "Moved noisy to 1 of 3.");
    key(&mut studio, "]", false);
    assert_eq!(studio.status, "This layer is at the top already.");
    key(&mut studio, "[", false);
    assert_eq!(names(&studio), ["two", "noisy", "three"]);
    key(&mut studio, "{", true);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);
    assert_eq!(current(&studio).as_deref(), Some("noisy"));
    assert!(studio.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some()), "it keeps its mask");

    // The top row dragged to the bottom: "three" is the current layer now.
    assert!(studio.move_row(0, 2));
    assert_eq!(names(&studio), ["three", "noisy", "two"]);
    assert_eq!(current(&studio).as_deref(), Some("three"));
    assert!(!studio.move_row(1, 1), "dropped where it was");
    assert!(!studio.move_row(0, 3), "past the list");

    // Five moves, five steps.
    for _ in 0..5 {
        assert_eq!(key(&mut studio, "z", false), Then::Show);
    }
    assert_eq!(names(&studio), ["noisy", "two", "three"]);
    assert_eq!(current(&studio).as_deref(), Some("noisy"));
    assert!(studio.canvas.piece.can_undo(), "the mask is the step before");
    assert!(keys::sheet().iter().any(|(keys, what)| keys == "Drag a layer row" && what.contains("Esc")));
}

/// Several layers ([102]) through Z: Mod + click and Shift + click on the
/// rows select them; Move drags them together, H flips them about their
/// joint bounds, the eye hides them, Mod + J with nothing selected and the
/// Duplicate button copy them, Delete removes them, the slider sets their
/// opacity and a selected row dragged takes them along, each one step Mod
/// + Z takes back. A brush still paints the current layer alone.
#[test]
fn several_layers_act_together_through_z() {
    let key = |studio: &mut Studio, text: &str, command: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let names = |studio: &Studio| -> Vec<String> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    let corners = |studio: &Studio| -> Vec<(i32, i32)> {
        studio.canvas.piece.doc.layers.iter().map(|layer| (layer.props.x, layer.props.y)).collect()
    };
    let mut studio = studio_with_a_layer();
    for name in ["two", "three"] {
        let pixels = RgbaImage::from_pixel(80, 60, image::Rgba([200, 30, 30, 255]));
        studio.canvas.piece.place(name.to_owned(), pixels, String::new());
    }
    // Rows are top first: three, two, noisy.
    assert!(studio.choose_row(2, false));
    assert!(studio.choose_row(0, true), "Mod + click adds three");
    assert_eq!(studio.canvas.piece.selected(), [0, 2]);
    assert_eq!(studio.canvas.piece.layer().map(|l| l.props.name.as_str()), Some("three"));
    studio.canvas.shift.set(true);
    assert!(studio.choose_row(2, false), "Shift + click: the range from three");
    studio.canvas.shift.set(false);
    assert_eq!(studio.canvas.piece.selected(), [0, 1, 2]);
    assert!(studio.choose_row(1, true), "Mod + click takes two out");
    assert_eq!(studio.canvas.piece.selected(), [0, 2]);
    let start = corners(&studio);

    // Move, on the noisy layer, takes three along.
    assert!(studio.choose_tool(Kind::Move));
    let (x, y) = middle(&studio);
    let (x, y) = (x - 30.0, y + 30.0);
    studio.press(x, y);
    studio.canvas.drag(x + 50.0, y + 20.0);
    studio.canvas.release();
    let moved = corners(&studio);
    assert_eq!(moved[0], (start[0].0 + 50, start[0].1 + 20));
    assert_eq!(moved[2], (start[2].0 + 50, start[2].1 + 20));
    assert_eq!(moved[1], start[1], "two wasn't selected");
    assert_eq!(key(&mut studio, "z", true), Then::Show);
    assert_eq!(corners(&studio), start, "one step");

    assert_eq!(studio.menu("layer.flip-h"), Then::Show);
    assert!(corners(&studio) != start, "flipped across the joint bounds");
    key(&mut studio, "z", true);
    assert_eq!(corners(&studio), start);

    assert!(studio.toggle_row(0), "three's eye");
    let visible: Vec<bool> = studio.canvas.piece.doc.layers.iter().map(|l| l.props.visible).collect();
    assert_eq!(visible, [false, true, false]);
    key(&mut studio, "z", true);

    assert_eq!(key(&mut studio, "j", true), Then::Show);
    assert_eq!(names(&studio), ["noisy", "noisy copy", "two", "three", "three copy"]);
    assert_eq!(studio.status, "Duplicated 2 layers.");
    key(&mut studio, "z", true);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);
    assert_eq!(studio.canvas.piece.selected(), [0, 2], "the selection back too");

    assert!(studio.canvas.piece.adjust_opacity(0.4));
    studio.canvas.piece.settle_props();
    let opacity: Vec<f32> = studio.canvas.piece.doc.layers.iter().map(|l| l.props.opacity).collect();
    assert_eq!(opacity, [0.4, 1.0, 0.4]);
    key(&mut studio, "z", true);

    // The noisy layer's row dragged to the top takes three with it.
    assert!(studio.move_row(2, 0));
    assert_eq!(names(&studio), ["two", "noisy", "three"]);
    assert_eq!(studio.status, "Moved 2 layers.");
    key(&mut studio, "z", true);

    assert_eq!(studio.menu("layer.delete"), Then::Show);
    assert_eq!(names(&studio), ["two"]);
    assert_eq!(studio.status, "Deleted 2 layers.");
    key(&mut studio, "z", true);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);
    // Delete with nothing selected does the same, one undo step ([163]).
    let delete =
        zyme_canvas::keys::KeyPress { text: char::from(slint::platform::Key::Delete).into(), ..Default::default() };
    let action = keys::dispatch(&delete, studio.context(false, false, false));
    assert_eq!(action, Some(keys::Action::DeleteLayers));
    assert_eq!(studio.key(keys::Action::DeleteLayers), Then::Show);
    assert_eq!(names(&studio), ["two"]);
    key(&mut studio, "z", true);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);

    // A brush paints the current layer (three) alone.
    let before: Vec<RgbaImage> = studio.canvas.piece.doc.layers.iter().map(|l| l.pixels().clone()).collect();
    assert!(studio.choose_tool(Kind::Erase));
    let (x, y) = middle(&studio);
    studio.press(x, y);
    studio.canvas.drag(x + 10.0, y);
    studio.canvas.release();
    let after: Vec<RgbaImage> = studio.canvas.piece.doc.layers.iter().map(|l| l.pixels().clone()).collect();
    assert_eq!((after[0] == before[0], after[1] == before[1], after[2] == before[2]), (true, true, false));
}

/// Merge through Z ([103]): Mod + E merges the current layer down, or the
/// selected layers with several; Mod + Shift + E merges the visible ones;
/// Flatten image (the rows' menu) leaves one layer; each says so on the
/// status line and is one undo step, and one that can't says why.
#[test]
fn merges_through_z() {
    let key = |studio: &mut Studio, shift: bool| {
        let text = if shift { "E" } else { "e" };
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command: true, shift, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let names = |studio: &Studio| -> Vec<String> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    let undo = |studio: &mut Studio| {
        let press = zyme_canvas::keys::KeyPress { text: "z".into(), command: true, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action);
    };
    let mut studio = studio_with_a_layer();
    assert_eq!(key(&mut studio, false), Then::Show);
    assert_eq!(studio.status, "Nothing below this layer to merge into.");
    for name in ["two", "three"] {
        let pixels = RgbaImage::from_pixel(80, 60, image::Rgba([200, 30, 30, 255]));
        studio.canvas.piece.place(name.to_owned(), pixels, String::new());
    }
    key(&mut studio, false);
    assert_eq!(names(&studio), ["noisy", "two"]);
    assert_eq!(studio.status, "Merged three into two.");
    undo(&mut studio);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);

    // Rows are top first: three, two, noisy.
    assert!(studio.choose_row(2, false));
    assert!(studio.choose_row(0, true));
    key(&mut studio, false);
    assert_eq!(names(&studio), ["two", "three"]);
    assert_eq!(studio.status, "Merged 2 layers.");
    undo(&mut studio);

    assert!(studio.toggle_row(1), "two hidden");
    key(&mut studio, true);
    assert_eq!(names(&studio), ["two", "three"]);
    assert_eq!(studio.status, "Merged 2 visible layers.");
    undo(&mut studio);

    assert_eq!(studio.menu("layer.flatten"), Then::Show);
    assert_eq!(names(&studio), [zyme_canvas::piece::FLATTENED]);
    assert_eq!(studio.status, "Flattened the image.");
    assert_eq!(studio.canvas.piece.doc.layers[0].pixels().dimensions(), studio.canvas.piece.size());
    undo(&mut studio);
    assert_eq!(names(&studio), ["noisy", "two", "three"]);
}

/// Clip to canvas ([150], [160]): C and Image ▸ Clip to canvas flip one
/// state with any tool in hand, Move taking it up changes nothing, and it
/// survives a restart through `z.json`.
#[test]
fn clip_to_canvas_is_one_toggle_and_is_kept() {
    let (config, dir) = scratch("clip");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    recall_clip(&mut studio);
    assert!(studio.canvas.clip, "on by default");
    let press = |text: &str| zyme_canvas::keys::KeyPress { text: text.into(), ..Default::default() };
    for tool in [Kind::Blur, Kind::Move, Kind::Marquee] {
        assert!(studio.choose_tool(tool));
        let before = studio.canvas.clip;
        let action = keys::dispatch(&press("c"), studio.context(false, false, false)).expect("C is taken");
        assert_eq!(studio.key(action), Then::Show);
        assert_eq!(studio.canvas.clip, !before, "C with {tool:?}");
        assert_eq!(studio.menu("image.clip"), Then::Show);
        assert_eq!(studio.canvas.clip, before, "the menu with {tool:?}");
    }
    assert!(studio.choose_tool(Kind::Move));
    assert!(studio.canvas.clip, "Move doesn't show what hangs off by itself");
    assert_eq!(studio.menu("image.clip"), Then::Show);
    assert!(!studio.canvas.clip);
    assert!(studio.choose_tool(Kind::Blur));
    assert!(!studio.canvas.clip, "nor hide it when put down");

    // A restart reads it back from z.json.
    let file = settings::beside(config.file(), SLUG).expect("beside");
    assert_eq!(settings::read(&file).expect("z.json")["clip"], false);
    let mut again = bare(Some(config.join(SLUG, true).0), Remembered::open(None));
    recall_clip(&mut again);
    assert!(!again.canvas.clip, "kept across launches");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The tool bar arranged in the settings ([105]): a hidden tool leaves the
/// bar but its key still picks it up, a moved one moves, and both survive a
/// restart through `z.json`; Reset puts back the default.
#[test]
fn the_tool_bar_is_arranged_in_the_settings_and_kept() {
    use toolbar::default_order;
    let (config, dir) = scratch("toolbar");
    let file = settings::beside(config.file(), SLUG).expect("beside");
    let mut studio = Studio { toolbar: Toolbar::open(Some(file.clone())), ..bare(None, Remembered::open(None)) };
    assert!(studio.toolbar.shown().eq(default_order()), "every slot, in the default order");

    // Blur (row 1) off the bar, Shape (the last row) to the top.
    assert!(studio.toggle_tool_row(1));
    assert_eq!(studio.status, "Took Blur off the tool bar: B still picks it up.");
    assert!(studio.move_tool_row(default_order().len() - 1, 0));
    assert_eq!(studio.status, "Moved Shape to 1 of 9 on the tool bar.");
    assert!(!studio.move_tool_row(99, 0), "no such row");
    let shown: Vec<Slot> = studio.toolbar.shown().collect();
    assert_eq!(shown[..3], [Slot::Tool(Kind::Shape), Slot::Tool(Kind::Move), Slot::Tool(Kind::Noise)]);
    assert!(!shown.contains(&Slot::Tool(Kind::Blur)));

    // The selection tools are one row, Select: it moves and hides as one.
    let group = studio.toolbar.order().iter().position(|&slot| slot == Slot::Select).expect("Select");
    assert!(studio.move_tool_row(group, 1));
    assert_eq!(studio.status, "Moved Select to 2 of 9 on the tool bar.");
    assert!(studio.toggle_tool_row(1));
    assert_eq!(studio.status, "Took Select off the tool bar: Q still picks it up.");
    let press = |text: &str| zyme_canvas::keys::KeyPress { text: text.into(), ..Default::default() };
    let action = keys::dispatch(&press("q"), studio.context(false, false, false)).expect("taken");
    studio.key(action);
    assert_eq!(studio.canvas.tool(), Kind::Quick, "its key still works");
    assert!(studio.toggle_tool_row(1));
    assert_eq!(studio.status, "Select is back on the tool bar.");
    let shown: Vec<Slot> = studio.toolbar.shown().collect();

    // Its key still works.
    let action = keys::dispatch(&press("b"), studio.context(false, false, false)).expect("taken");
    studio.key(action);
    assert_eq!(studio.canvas.tool(), Kind::Blur);

    // A restart reads it back.
    let again = Studio { toolbar: Toolbar::open(Some(file.clone())), ..bare(None, Remembered::open(None)) };
    assert!(again.toolbar.shown().eq(shown.iter().copied()));
    assert!(!again.toolbar.is_shown(Slot::Tool(Kind::Blur)));

    // Reset.
    studio.reset_toolbar();
    assert!(studio.toolbar.shown().eq(default_order()));
    assert!(Toolbar::open(Some(file)).shown().eq(default_order()), "and so it starts");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Select tool ([166]): one slot on Q, quick selection until another
/// kind is used, the kind last used kept for the next launch; Q again the
/// next kind in the dropdown, Shift + Q the previous; M, L and A nothing.
#[test]
fn select_is_one_tool_on_q_and_q_cycles_its_kinds() {
    let (config, dir) = scratch("select-slot");
    let file = settings::beside(config.file(), SLUG).expect("beside");
    let mut studio = Studio { toolbar: Toolbar::open(Some(file.clone())), ..bare(None, Remembered::open(None)) };
    let key = |studio: &mut Studio, text: &str, shift: bool| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, ..Default::default() };
        if let Some(action) = keys::dispatch(&press, studio.context(false, false, false)) {
            studio.key(action);
        }
        studio.member()
    };
    assert_eq!(studio.toolbar.face(), Member::Quick, "quick selection, before any is used");
    assert_eq!(studio.member(), None, "Move in hand");

    // M, L and A pick nothing now.
    for free in ["m", "l", "a"] {
        assert_eq!(key(&mut studio, free, false), None, "{free}");
    }
    assert_eq!(studio.canvas.tool(), Kind::Move);

    // Q: quick selection; again, each kind in the dropdown's order, round.
    for &member in &select::MEMBERS {
        assert_eq!(studio.member().map_or(Member::Quick, |m| m.cycled(false)), member);
        assert_eq!(key(&mut studio, "q", false), Some(member));
    }
    assert_eq!(studio.canvas.lasso.trace, Trace::Magnetic);
    assert_eq!(key(&mut studio, "q", false), Some(Member::Quick), "round");
    // Shift + Q: back.
    assert_eq!(key(&mut studio, "Q", true), Some(Member::Magnetic));
    assert_eq!(key(&mut studio, "Q", true), Some(Member::Polygon));
    assert_eq!(key(&mut studio, "Q", true), Some(Member::Lasso));
    assert_eq!(key(&mut studio, "Q", true), Some(Member::Ellipse));
    assert_eq!(studio.canvas.marquee.shape, Shape::Ellipse);

    // From another tool, Q takes Select up at the kind last used.
    assert_eq!(key(&mut studio, "b", false), None);
    assert_eq!(studio.toolbar.face(), Member::Ellipse);
    assert_eq!(key(&mut studio, "q", false), Some(Member::Ellipse));

    // The dropdown's pick: tool and mode at once.
    assert!(studio.pick(Member::Magnetic));
    assert_eq!((studio.canvas.tool(), studio.canvas.lasso.trace), (Kind::Lasso, Trace::Magnetic));
    assert_eq!(studio.toolbar.face(), Member::Magnetic);
    assert!(studio.pick(Member::Wand));
    assert_eq!(studio.canvas.tool(), Kind::Wand);
    assert_eq!(studio.canvas.lasso.trace, Trace::Magnetic, "Lasso keeps its way");

    // The kind outlives the launch, in z.json.
    assert_eq!(settings::read(&file).expect("z.json")["select"], "wand");
    let mut again = Studio { toolbar: Toolbar::open(Some(file)), ..bare(None, Remembered::open(None)) };
    assert_eq!(again.toolbar.face(), Member::Wand);
    assert_eq!(key(&mut again, "q", false), Some(Member::Wand));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Select in the window ([166]): one tile, Select on Q, a click taking it
/// up at quick selection; the options bar opening with the kind dropdown,
/// a line of it picking that kind; Esc and a press outside close it; the
/// combine modes after it.
#[test]
fn the_select_slot_and_its_kind_dropdown_in_the_window() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_tools(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    let shows =
        |label: &str| ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0);
    let centre = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&app, label)
            .find(|element| element.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    let press = |position: LogicalPosition, button: PointerEventButton| {
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };
    let slot = || {
        let tools = app.get_tools();
        let slot = tools.iter().find(|tool| tool.group).expect("the Select slot");
        (slot.key.to_string(), slot.name.to_string(), slot.active)
    };
    // The Brush is off the bar with no mask targeted ([153]).
    assert_eq!(app.get_tools().row_count(), toolbar::default_order().len() - 1, "one slot for selecting");
    assert_eq!(slot(), ("Q".to_owned(), "Select".to_owned(), false));
    assert_eq!(app.get_select_kind(), "", "no dropdown with Move");

    // A click takes Select up at quick selection; the bar opens with it.
    press(centre("Select tool"), PointerEventButton::Left);
    assert_eq!(studio.borrow().member(), Some(Member::Quick));
    assert!(slot().2, "active");
    assert_eq!(app.get_tool_name(), "Select");
    assert_eq!(app.get_select_kind(), "Quick selection");
    assert!(!app.get_select_open(), "a click opens nothing");
    // Quick adds or subtracts.
    assert!(shows("Add to selection") && shows("Subtract from selection"));
    assert!(!shows("New selection"));

    // The dropdown: every kind; a line picks it.
    press(centre("Quick selection ▾"), PointerEventButton::Left);
    assert!(app.get_select_open());
    assert_eq!(app.get_select_members().row_count(), select::MEMBERS.len());
    press(centre("Polygonal lasso"), PointerEventButton::Left);
    assert!(!app.get_select_open(), "choosing closes it");
    assert_eq!(studio.borrow().member(), Some(Member::Polygon));
    assert_eq!(app.get_select_kind(), "Polygonal lasso");
    assert_eq!(slot(), ("Q".to_owned(), "Select".to_owned(), true), "the slot stays Select");
    // The four modes, after it.
    for mode in ["New selection", "Add to selection", "Subtract from selection", "Intersect with selection"] {
        assert!(shows(mode), "{mode}");
    }

    // Esc closes it.
    press(centre("Polygonal lasso ▾"), PointerEventButton::Left);
    assert!(app.get_select_open());
    app.window().dispatch_event(WindowEvent::KeyPressed { text: char::from(slint::platform::Key::Escape).into() });
    assert!(!app.get_select_open());

    // A press outside closes it too, and picks nothing.
    press(centre("Polygonal lasso ▾"), PointerEventButton::Left);
    assert!(app.get_select_open());
    press(LogicalPosition::new(900.0, 600.0), PointerEventButton::Left);
    assert!(!app.get_select_open());
    assert_eq!(studio.borrow().member(), Some(Member::Polygon));

    // From another tool, the click takes the kind last used.
    studio.borrow_mut().choose_tool(Kind::Blur);
    show(&app, &mut studio.borrow_mut());
    assert_eq!(app.get_select_kind(), "");
    press(centre("Select tool"), PointerEventButton::Left);
    assert_eq!(studio.borrow().member(), Some(Member::Polygon));
}

/// [244]: at 50% Z's own ground (the bars, the tool bar, the layers'
/// panel) lets the desktop through and follows a change while open, and
/// the canvas never does: it sits on the solid pasteboard, and the layers'
/// thumbnails are `ZPicture`s on the solid ground. Solid is as it was.
#[test]
fn at_half_the_panels_are_see_through_and_the_canvas_stays_solid() {
    use i_slint_backend_testing::ElementHandle;
    i_slint_backend_testing::init_no_event_loop();
    let (_, dir) = scratch("see-through");
    let settings = dir.join("settings.json");
    let store = |json: &str| {
        let new = dir.join("settings.json.new");
        std::fs::write(&new, json).expect("write");
        std::fs::rename(&new, &settings).expect("rename");
    };
    store(r#"{"transparency": {"windows_opacity": 50}}"#);
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_tools(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    zyme_app::transparency::follow_file(&app, Some(settings.clone()), |app, opacity| {
        app.global::<Theme>().set_windows_opacity(opacity);
    });
    let theme = app.global::<Theme>();
    let near = |colour: slint::Color, percent: f32| (f32::from(colour.alpha()) - percent / 100.0 * 255.0).abs() <= 1.0;
    assert!(near(theme.get_window_ground(), 50.0), "the panels' ground at half");
    assert_eq!(theme.get_pasteboard().alpha(), 255, "the canvas's pasteboard solid");
    assert_eq!(theme.get_ground().alpha(), 255, "the thumbnails' ground solid");
    let canvas = ElementHandle::find_by_element_type_name(&app, "CanvasView").next().expect("the canvas");
    assert!(canvas.size().width > 0.0 && (canvas.computed_opacity() - 1.0).abs() < f32::EPSILON);
    let thumbs = ElementHandle::find_by_element_type_name(&app, "ZPicture").count();
    assert!(thumbs >= 1, "the layer's thumbnail is a ZPicture");

    store(r#"{"transparency": {"windows_opacity": 90}}"#);
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
    slint::platform::update_timers_and_animations();
    assert!(near(theme.get_window_ground(), 90.0), "followed while open");
    store("{}");
    i_slint_backend_testing::mock_elapsed_time(zyme_app::theme::EVERY);
    slint::platform::update_timers_and_animations();
    assert_eq!(theme.get_window_ground(), theme.get_ground(), "solid: the ground as it was");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Shift and Alt held as the window's key events say, as on the Qt
/// backend, where winit never reports the modifiers: a Caps Lock going up
/// lets Shift go (`shift:both_capslock_cancel`).
#[test]
fn shift_and_alt_follow_the_windows_keys() {
    use slint::platform::{Key, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let studio = Rc::new(RefCell::new(bare(None, Remembered::open(None))));
    wire_canvas(&app, &studio);
    let key = |key: Key, down: bool| {
        let text = SharedString::from(char::from(key).to_string());
        let event = if down { WindowEvent::KeyPressed { text } } else { WindowEvent::KeyReleased { text } };
        app.window().dispatch_event(event);
    };
    let held = || {
        let s = studio.borrow();
        (s.canvas.shift.held(), s.canvas.alt.held())
    };
    assert_eq!(held(), (false, false), "nothing held at first");
    key(Key::Shift, true);
    assert_eq!(held(), (true, false), "Shift down");
    key(Key::Shift, false);
    assert_eq!(held(), (false, false), "Shift up");
    key(Key::ShiftR, true);
    key(Key::CapsLock, true);
    assert_eq!(held(), (true, false), "both Shifts down: Caps Lock's press holds on");
    key(Key::CapsLock, false);
    assert_eq!(held(), (false, false), "a release that comes as Caps Lock's lets go");
    key(Key::Alt, true);
    assert_eq!(held(), (false, true), "Alt down");
    key(Key::Shift, true);
    assert_eq!(held(), (true, true), "both");
    key(Key::Alt, false);
    key(Key::Shift, false);
    assert_eq!(held(), (false, false), "both up");
}

/// Frame times at a 4096² canvas through the backend `zyme_app::init`
/// picks (Qt, unless `SLINT_BACKEND` says otherwise), through its event
/// loop: a Move drag of a 4096² noisy layer, then an Erase and a Blur
/// stroke across it, the camera fitting the canvas in a 1600 × 1000
/// window. The pointer moves as fast as frames come (a 1 ms timer: each
/// tick moves it once, its frame is drawn on the next turn and painted by
/// the backend before the tick after), so a tick's spacing is a frame's
/// whole cost: composing the view on the CPU, handing Slint the image and
/// the backend painting it. Compare with `SLINT_DEBUG_PERFORMANCE=
/// refresh_lazy,console` for the frames the backend really painted
/// (`core/drag-and-drop.md` §6.10).
#[test]
#[ignore = "a measurement: QT_QPA_PLATFORM=offscreen cargo test --release -p zyme-z -- --ignored --nocapture frame_times"]
fn frame_times_at_4096() {
    use slint::{LogicalSize, Timer, TimerMode};
    use std::time::Instant;
    let backend = std::env::var("SLINT_BACKEND").unwrap_or_else(|_| "qt".to_owned());
    if backend == "qt" {
        assert_eq!(std::env::var("QT_QPA_PLATFORM").as_deref(), Ok("offscreen"), "never on the real screen");
    }
    zyme_app::init("zyme-z").expect("platform");
    let app = App::new().expect("window");
    app.window().set_size(LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(bare(None, Remembered::open(None))));
    {
        let mut s = studio.borrow_mut();
        s.make_new((4096, 4096));
        let mut rng = fastrand_rng();
        let pixels = RgbaImage::from_fn(4096, 4096, |_, _| image::Rgba([rng(), rng(), rng(), 255]));
        s.canvas.piece.place("noisy".to_owned(), pixels, "noisy.png".to_owned());
        redraw(&app, &mut s.canvas);
        show(&app, &mut s);
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_pressed(move |x, y, control| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.pointer_down(x, y, control);
            redraw(&app, &mut s.canvas);
        });
    }
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.global::<CanvasState>().on_released(move || {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.canvas.pointer_up();
            s.settle();
            redraw(&app, &mut s.canvas);
        });
    }
    wire_canvas(&app, &studio);
    app.show().expect("shown");

    let passes = [Kind::Move, Kind::Erase, Kind::Blur];
    const MOVES: usize = 240;
    // Per pass, how far apart its ticks came.
    let gaps: Rc<RefCell<Vec<Vec<Duration>>>> = Rc::new(RefCell::new(vec![Vec::new(); passes.len()]));
    let log = Rc::clone(&gaps);
    let (weak, s) = (app.as_weak(), Rc::clone(&studio));
    let (mut pass, mut step, mut waited) = (0, 0, 0);
    let mut last = Instant::now();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_millis(1), move || {
        let Some(app) = weak.upgrade() else { return };
        let gap = last.elapsed();
        last = Instant::now();
        // The window settles first (its size, the camera's fit).
        if waited < 200 {
            waited += 1;
            return;
        }
        let Some(&tool) = passes.get(pass) else {
            let _ = slint::quit_event_loop();
            return;
        };
        let state = app.global::<CanvasState>();
        // Across the canvas's middle half, left to right, twice.
        let along = (step % 120) as f32 / 120.0;
        let (x, y) = s.borrow().canvas.camera.to_screen(1024.0 + along * 2048.0, 1800.0 + (step / 120) as f32 * 400.0);
        if step == 0 {
            assert!(s.borrow_mut().choose_tool(tool), "{tool:?} in hand");
            state.invoke_pressed(x, y, false);
        } else {
            log.borrow_mut()[pass].push(gap);
            state.invoke_moved(x, y);
        }
        step += 1;
        if step > MOVES {
            state.invoke_released();
            pass += 1;
            step = 0;
        }
    });
    slint::run_event_loop().expect("ran");

    // The same gestures with no window, under the camera the window left:
    // the composing alone, which is the same whatever the backend.
    let composing: Vec<Vec<Duration>> = passes
        .iter()
        .map(|&tool| {
            let mut s = studio.borrow_mut();
            assert!(s.choose_tool(tool));
            let mut times = Vec::new();
            for step in 0..=MOVES {
                let along = (step % 120) as f32 / 120.0;
                let (x, y) = s.canvas.camera.to_screen(1024.0 + along * 2048.0, 1800.0 + (step / 120) as f32 * 400.0);
                if step == 0 {
                    s.pointer_down(x, y, false);
                    continue;
                }
                let start = Instant::now();
                s.canvas.pointer_moved(x, y);
                s.canvas.frame();
                times.push(start.elapsed());
            }
            s.canvas.pointer_up();
            s.settle();
            times
        })
        .collect();

    let zoom = studio.borrow().canvas.camera.zoom();
    println!("backend {backend}: a 4096² canvas at {:.0}% in a 1600 × 1000 window", zoom * 100.0);
    let report = |what: String, mut gaps: Vec<Duration>| {
        gaps.sort();
        let at = |q: f64| gaps.get(((gaps.len() as f64 - 1.0) * q) as usize).copied().unwrap_or_default();
        let mean = gaps.iter().sum::<Duration>() / gaps.len().max(1) as u32;
        println!(
            "{what}: {} moves, mean {mean:.1?}, median {:.1?}, p95 {:.1?}, max {:.1?}",
            gaps.len(),
            at(0.5),
            at(0.95),
            at(1.0)
        );
    };
    for (pass, tool) in passes.iter().enumerate() {
        report(format!("{tool:?} through {backend}"), gaps.borrow()[pass].clone());
        report(format!("{tool:?} composed alone"), composing[pass].clone());
    }
}

/// Files dropped on the canvas ([116]): the drop's point in the view goes
/// through the camera to the canvas, what opens lands there as new layers
/// above the current one (a `.zyme` as its flattened picture), cascading,
/// selected with the last current; what doesn't is counted on the status
/// line; Mod + Z takes the whole drop back at once. A drop of nothing Z
/// can open adds nothing.
#[test]
fn a_board_with_transformed_pictures_opens_flattened_and_says_so() {
    let (_, dir) = scratch("board");
    let mut doc = zyme_format::Document::new(40, 20);
    let mut turned = zyme_format::Layer::new("turned", RgbaImage::from_pixel(20, 10, image::Rgba([200, 0, 0, 255])));
    turned.props.transform = zyme_format::Transform { scale: 2.0, rotation: 90.0, ..zyme_format::Transform::IDENTITY };
    (turned.props.x, turned.props.y) = (10, 5);
    doc.layers.push(turned);
    let board = dir.join("board.zyme");
    zyme_format::save(&board, &mut doc).expect("board");
    let flat = zyme_format::save(&dir.join("plain.zyme"), &mut zyme_format::Document::new(4, 4));
    flat.expect("plain");

    let mut studio = studio_with_a_layer();
    let read = piece::read(&board);
    assert_eq!(read.as_ref().map(|pixels| pixels.get_pixel(20, 0).0), Ok([200, 0, 0, 255]), "turned, as it showed");
    assert!(!studio.land(&chosen(board.clone()), read));
    assert_eq!(studio.status, "Opened board flattened: its pictures' scale, turn and flip are baked in.");
    studio.status.clear();
    assert!(!studio.land(&chosen(dir.join("plain.zyme")), piece::read(&dir.join("plain.zyme"))));
    assert_eq!(studio.status, "", "a piece with none says nothing");

    let (pictures, skipped) = piece::read_dropped(&[board], studio.canvas.piece.size());
    assert!(studio.landed(pictures, skipped, (100, 100), "dropped"));
    assert_eq!(studio.status, "Flattened: a board's scaled, turned and flipped pictures are baked in.");
}

#[test]
fn files_dropped_on_the_canvas_land_as_layers_at_the_point() {
    let (_, dir) = scratch("drop");
    RgbaImage::from_pixel(80, 40, image::Rgba([200, 0, 0, 255])).save(dir.join("red.png")).expect("png");
    RgbaImage::from_pixel(30, 30, image::Rgba([0, 0, 200, 255])).save(dir.join("blue.webp")).expect("webp");
    std::fs::write(dir.join("notes.txt"), "words").expect("text");
    let mut doc = zyme_format::Document::new(60, 50);
    doc.layers.push(zyme_format::Layer::new("inside", RgbaImage::from_pixel(60, 50, image::Rgba([0, 90, 0, 255]))));
    zyme_format::save(&dir.join("piece.zyme"), &mut doc).expect("piece");
    let paths = ["red.png", "notes.txt", "piece.zyme", "blue.webp"].map(|name| dir.join(name));

    let mut studio = studio_with_a_layer();
    studio.canvas.camera.zoom_at((450.0, 400.0), 0.5);
    let before = studio.canvas.piece.doc.layers.len();
    let (x, y) = studio.canvas.camera.to_screen(500.0, 700.0);
    let at = studio.canvas.drop_point(x, y);
    assert_eq!(at, (500, 700), "the view's point, on the canvas");
    let (pictures, skipped) = piece::read_dropped(&paths, studio.canvas.piece.size());
    assert!(studio.landed(pictures, skipped, at, "dropped"));

    let layers = &studio.canvas.piece.doc.layers;
    let names: Vec<&str> = layers.iter().map(|layer| layer.props.name.as_str()).collect();
    assert_eq!(names, ["noisy", "red", "piece", "blue"], "above the current layer, in order");
    assert_eq!(layers[3].pixels().get_pixel(0, 0), &image::Rgba([0, 0, 200, 255]));
    assert_eq!(layers[2].pixels().get_pixel(0, 0), &image::Rgba([0, 90, 0, 255]), "the piece, flattened");
    // Odd sizes centre half a pixel up and left, as an import does.
    let centre = |index: usize| {
        let layer = &studio.canvas.piece.doc.layers[index];
        let (width, height) = (layer.pixels().width() as i32, layer.pixels().height() as i32);
        ((2 * layer.props.x + width + 1) / 2, (2 * layer.props.y + height + 1) / 2)
    };
    assert_eq!([centre(1), centre(2), centre(3)], [(500, 700), (536, 736), (572, 772)]);
    assert_eq!(studio.canvas.piece.selected(), [1, 2, 3]);
    assert_eq!(studio.canvas.piece.current(), Some(3));
    assert_eq!(studio.status, "Skipped 1 file Z can't open.");

    let press = zyme_canvas::keys::KeyPress { text: "z".into(), command: true, ..Default::default() };
    let undo = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(undo), Then::Show);
    assert_eq!(studio.canvas.piece.doc.layers.len(), before, "one undo takes the whole drop");

    let (pictures, skipped) = piece::read_dropped(&[dir.join("notes.txt"), dir.join("gone.png")], (1600, 2000));
    assert!(!studio.landed(pictures, skipped, at, "dropped"));
    assert_eq!(studio.canvas.piece.doc.layers.len(), before);
    assert_eq!(studio.status, "Nothing added: Z can't open the 2 files dropped.");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Drag out ([117]): a layer row's drag and a Mod + drag inside the
/// selection carry, byte for byte, the PNG Export as PNG writes of the same
/// thing, named after the layer. A row carries its whole layer (its mask
/// applied) whatever's selected on the canvas; a selected row carries every
/// selected layer, top first, and another row its own alone.
#[test]
fn a_dragged_row_and_a_lift_carry_what_export_writes() {
    use zyme_canvas::Combine;
    let (config, dir) = scratch("drag-out");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 1.0);
    studio.canvas.piece.place(
        "under".to_owned(),
        RgbaImage::from_pixel(20, 20, image::Rgba([9, 9, 9, 255])),
        String::new(),
    );
    // As Export's test: a 60 × 50 layer, transparent but for an opaque
    // 20 × 10 block at (30, 25) and a faint pixel at (5, 40), and a mask
    // hiding its right quarter.
    let mut pixels = RgbaImage::new(60, 50);
    for x in 30..50 {
        for y in 25..35 {
            pixels.put_pixel(x, y, image::Rgba([200, 100, 50, 255]));
        }
    }
    pixels.put_pixel(5, 40, image::Rgba([0, 0, 0, 3]));
    studio.canvas.piece.place("part/one".to_owned(), pixels, String::new());
    let top = studio.canvas.piece.current().expect("current");
    let mask = image::GrayImage::from_fn(60, 50, |x, _| image::Luma([if x < 45 { 255 } else { 0 }]));
    studio.canvas.piece.doc.layers[top].mask = Some(zyme_format::Mask::new(0, 0, mask, 0));
    let rect = studio.canvas.piece.layer_rect();

    let exported = |studio: &mut Studio| {
        let job = studio.export_layer(zyme_io::stamp_now()).expect("a job");
        let path = job.run().expect("written");
        studio.exported(Ok(path.clone()));
        std::fs::read(path).expect("exported")
    };
    let carried = |studio: &mut Studio, paths: &[PathBuf]| {
        studio.drag_began();
        assert!(!studio.status.starts_with("Couldn't"), "written by the time the drag starts: {}", studio.status);
        paths.iter().map(|path| std::fs::read(path).expect("offered")).collect::<Vec<_>>()
    };
    let names = |paths: &[PathBuf]| -> Vec<String> {
        paths.iter().map(|path| path.file_name().expect("name").to_string_lossy().into_owned()).collect()
    };

    let whole = exported(&mut studio);
    assert_eq!(image::load_from_memory(&whole).expect("png").to_rgba8().dimensions(), (40, 16), "masked, trimmed");
    let paths = studio.offer_row(0);
    assert_eq!(names(&paths), ["part-one.png"]);
    assert_eq!(carried(&mut studio, &paths), std::slice::from_ref(&whole), "the row's PNG is Export's");
    studio.outbox.ended(true);

    // A selection over the block's left half, at half strength: the lift
    // carries what Export writes of it.
    let size = studio.canvas.piece.size();
    let mask = image::GrayImage::from_fn(size.0, size.1, |x, y| {
        let (x, y) = (x as i32 - rect.x0, y as i32 - rect.y0);
        image::Luma([if (20..40).contains(&x) && (0..50).contains(&y) { 128 } else { 0 }])
    });
    assert!(studio.canvas.select(mask, Combine::Replace));
    let part = exported(&mut studio);
    studio.choose_tool(Kind::Move);
    let (sx, sy) = studio.canvas.camera.to_screen((rect.x0 + 30) as f32 + 0.5, (rect.y0 + 30) as f32 + 0.5);
    let Down::Lifted(paths, _) = studio.pointer_down(sx, sy, true) else { panic!("a lift") };
    assert!(!studio.canvas.pressing() && !studio.canvas.panning(), "nothing else started");
    assert_eq!(names(&paths), ["part-one.png"]);
    assert_eq!(carried(&mut studio, &paths), [part], "the lift's PNG is Export's");
    studio.outbox.ended(true);
    // The row still carries the whole layer.
    let paths = studio.offer_row(0);
    assert_eq!(carried(&mut studio, &paths), std::slice::from_ref(&whole));

    // Both selected: the top row carries both, top first; with the top
    // alone selected, the bottom row carries its own.
    assert!(studio.canvas.piece.pick(0));
    let paths = studio.offer_row(0);
    assert_eq!(names(&paths), ["part-one.png", "under.png"]);
    let pngs = carried(&mut studio, &paths);
    assert_eq!(pngs[0], whole);
    assert_eq!(image::load_from_memory(&pngs[1]).expect("png").to_rgba8().dimensions(), (20, 20));
    studio.canvas.piece.choose(top);
    assert_eq!(names(&studio.offer_row(1)), ["under.png"]);
    assert_eq!(names(&studio.offer_row(0)), ["part-one.png"]);
    assert!(studio.offer_row(2).is_empty(), "no such row");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The lift's gesture ([117]) leaves the others as they were
/// (`core/app-feel.md` §3.1): with Move, a Mod press inside the selection
/// lifts it, a plain one moves the layer, a Mod press outside it pans and
/// one on a corner distorts. Space always pans, another tool's Mod press
/// pans, and with no selection Mod pans everywhere.
#[test]
fn mod_inside_the_selection_lifts_and_pans_or_distorts_elsewhere() {
    let mut studio = studio_with_a_layer();
    studio.choose_tool(Kind::Move);
    let rect = studio.canvas.piece.layer_rect();
    let size = studio.canvas.piece.size();
    let inner = zyme_canvas::rect::Rect::sized(rect.x0 + 100, rect.y0 + 80, 100, 80);
    let select = |studio: &mut Studio, area: zyme_canvas::rect::Rect| {
        let mask = image::GrayImage::from_fn(size.0, size.1, |x, y| {
            let (x, y) = (x as i32, y as i32);
            image::Luma([if x >= area.x0 && x < area.x1 && y >= area.y0 && y < area.y1 { 255 } else { 0 }])
        });
        assert!(studio.canvas.select(mask, zyme_canvas::Combine::Replace));
    };
    select(&mut studio, inner);
    let screen = |studio: &Studio, x: i32, y: i32| studio.canvas.camera.to_screen(x as f32 + 0.5, y as f32 + 0.5);
    let (ix, iy) = screen(&studio, inner.x0 + 50, inner.y0 + 40);
    let (ox, oy) = screen(&studio, rect.x0 + 20, rect.y0 + 20);
    let release = |studio: &mut Studio| {
        studio.outbox.withdraw();
        studio.canvas.pointer_up();
    };

    assert!(matches!(studio.pointer_down(ix, iy, false), Down::Canvas));
    assert!(studio.canvas.pressing() && !studio.canvas.panning(), "a plain press moves the layer");
    release(&mut studio);
    assert!(matches!(studio.pointer_down(ix, iy, true), Down::Lifted(..)), "Mod inside lifts");
    assert!(!studio.canvas.pressing());
    release(&mut studio);
    assert!(matches!(studio.pointer_down(ox, oy, true), Down::Canvas));
    assert!(studio.canvas.panning(), "Mod outside the selection pans");
    release(&mut studio);
    studio.canvas.hand.key(zyme_canvas::camera::NavKey::Space, true);
    assert!(matches!(studio.pointer_down(ix, iy, false), Down::Canvas));
    assert!(studio.canvas.panning(), "Space pans, inside too");
    release(&mut studio);
    studio.canvas.hand.key(zyme_canvas::camera::NavKey::Space, false);
    studio.choose_tool(Kind::Erase);
    assert!(matches!(studio.pointer_down(ix, iy, true), Down::Canvas));
    assert!(studio.canvas.panning(), "another tool's Mod press pans");
    release(&mut studio);

    // Everything selected: a corner still distorts.
    studio.choose_tool(Kind::Move);
    select(&mut studio, zyme_canvas::rect::Rect::sized(0, 0, size.0, size.1));
    let quad = studio.canvas.quad().expect("corners");
    let (cx, cy) = studio.canvas.camera.to_screen(quad[0].0, quad[0].1);
    assert!(matches!(studio.pointer_down(cx, cy, true), Down::Canvas));
    assert!(studio.canvas.posing(), "Mod on a corner distorts");
    release(&mut studio);

    // Nothing selected: Mod pans.
    assert!(studio.canvas.selecting(SelectKey::Deselect));
    assert!(matches!(studio.pointer_down(ix, iy, true), Down::Canvas));
    assert!(studio.canvas.panning());
    release(&mut studio);
}

/// A layer row dragged in the window ([117], on the testing backend's
/// in-window drag, as on the winit fallback): the press offers the layer's
/// PNG, carried over the rows the line follows, and let go on a row the
/// layer moves there ([101]) and the file goes; a click offers and takes
/// it back.
#[test]
fn a_row_dragged_in_the_window_reorders_and_lets_its_file_go() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let mut studio = studio_with_a_layer();
    for name in ["two", "three"] {
        studio.canvas.piece.place(
            name.to_owned(),
            RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])),
            String::new(),
        );
    }
    let dir = studio.outbox.dir().to_owned();
    let studio = Rc::new(RefCell::new(studio));
    wire_drags(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_moved(move |from, to| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.move_row(from as usize, to as usize);
            show(&app, &mut s);
        });
    }
    show(&app, &mut studio.borrow_mut());
    let rows: Vec<_> = ElementHandle::find_by_element_id(&app, "ZLayers::row-touch").collect();
    assert_eq!(rows.len(), 3, "a row per layer");
    let at = |row: usize| {
        let (position, size) = (rows[row].absolute_position(), rows[row].size());
        LogicalPosition::new(position.x + 60.0, position.y + size.height / 2.0)
    };
    let names = || -> Vec<String> {
        studio.borrow().canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    let window = app.window();
    let press = |position| {
        window.dispatch_event(WindowEvent::PointerMoved { position });
        window.dispatch_event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    };
    let release =
        |position| window.dispatch_event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    // No offer's folder left, now or once its writer is done.
    let none_offered = || {
        (0..200).any(|_| {
            std::thread::sleep(Duration::from_millis(5));
            std::fs::read_dir(&dir).map_or(0, |entries| entries.count()) == 0
        })
    };

    // A click: offered, then let go.
    press(at(2));
    assert!(app.get_layer_drag_data().has_file_paths(), "the press offers the layer");
    release(at(2));
    assert!(!app.get_layer_drag_data().has_file_paths());
    assert!(none_offered(), "a click leaves no file");
    assert_eq!(names(), ["noisy", "two", "three"]);

    // The top row ("three") carried to the bottom row.
    press(at(0));
    let (from, to) = (at(0), at(2));
    for step in 1..=10 {
        let y = from.y + (to.y - from.y) * step as f32 / 10.0;
        window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(from.x, y) });
        slint::platform::update_timers_and_animations();
    }
    assert_eq!(app.get_drag_row(), 0, "the row is being dragged");
    assert_eq!(app.get_drag_to(), 2, "the line is at the bottom row");
    assert!(!app.global::<CanvasState>().get_takes_drops(), "the canvas takes no drops meanwhile");
    release(to);
    slint::platform::update_timers_and_animations();
    assert_eq!(names(), ["three", "noisy", "two"], "it moved to the bottom");
    assert_eq!((app.get_drag_row(), app.get_drag_to()), (-1, -1));
    assert!(app.global::<CanvasState>().get_takes_drops());
    assert!(none_offered(), "let go inside Z, the file goes");
}

/// A stack longer than the panel ([483]): a press and drag on the list
/// never scrolls it, the wheel does, a scroll bar shows, and a layer
/// carried from the bottom and held near the list's top scrolls it up,
/// so it lands on top in one drag.
#[test]
fn a_long_stack_scrolls_by_wheel_and_a_held_drag_reaches_the_top() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 700.0));
    let mut studio = studio_with_a_layer();
    for n in 1..32 {
        studio.canvas.piece.place(
            format!("l{n}"),
            RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255])),
            String::new(),
        );
    }
    let studio = Rc::new(RefCell::new(studio));
    wire_drags(&app, &studio);
    {
        let (weak, studio) = (app.as_weak(), Rc::clone(&studio));
        app.on_layer_moved(move |from, to| {
            let Some(app) = weak.upgrade() else { return };
            let mut s = studio.borrow_mut();
            s.move_row(from as usize, to as usize);
            show(&app, &mut s);
        });
    }
    show(&app, &mut studio.borrow_mut());
    let frame = ElementHandle::find_by_element_id(&app, "App::layers-frame").next().expect("the list");
    let (top, height) = (frame.absolute_position(), frame.size().height);
    let x = top.x + 60.0;
    // Only the rows in sight are found, top first.
    let rows = || -> Vec<_> { ElementHandle::find_by_element_id(&app, "ZLayers::row-touch").collect() };
    assert!(rows().len() < 32, "the stack is longer than the list");
    assert_eq!(ElementHandle::find_by_element_id(&app, "ZLayers::layers-bar").count(), 1, "a scroll bar shows");
    let tick = || {
        i_slint_backend_testing::mock_elapsed_time(Duration::from_millis(16));
        slint::platform::update_timers_and_animations();
    };
    let window = app.window();

    // A press and drag in the gap between two rows moves nothing.
    let gap = LogicalPosition::new(x, rows()[1].absolute_position().y - 5.0);
    let first_y = rows()[0].absolute_position().y;
    window.dispatch_event(WindowEvent::PointerMoved { position: gap });
    window.dispatch_event(WindowEvent::PointerPressed { position: gap, button: PointerEventButton::Left });
    for step in 1..=10 {
        let position = LogicalPosition::new(x, gap.y - 20.0 * step as f32);
        window.dispatch_event(WindowEvent::PointerMoved { position });
        tick();
    }
    window.dispatch_event(WindowEvent::PointerReleased { position: gap, button: PointerEventButton::Left });
    tick();
    assert_eq!(rows()[0].absolute_position().y, first_y, "a drag doesn't scroll");

    // The wheel scrolls down to the bottom row.
    let middle = LogicalPosition::new(x, top.y + height / 2.0);
    window.dispatch_event(WindowEvent::PointerMoved { position: middle });
    for _ in 0..20 {
        window.dispatch_event(WindowEvent::PointerScrolled { position: middle, delta_x: 0.0, delta_y: -500.0 });
        tick();
    }
    let bottom = rows().last().expect("a row in sight").absolute_position();

    // The bottom row carried up and held near the list's top.
    let from = LogicalPosition::new(x, bottom.y + 18.0);
    let to = LogicalPosition::new(x, top.y + 8.0);
    window.dispatch_event(WindowEvent::PointerMoved { position: from });
    window.dispatch_event(WindowEvent::PointerPressed { position: from, button: PointerEventButton::Left });
    for step in 1..=10 {
        let y = from.y + (to.y - from.y) * step as f32 / 10.0;
        window.dispatch_event(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
        tick();
    }
    assert_eq!(app.get_drag_row(), 31, "the wheel brought the bottom row in, and it's being dragged");
    for _ in 0..400 {
        tick();
    }
    assert_eq!(app.get_drag_to(), 0, "held there, the list scrolled to the top");
    window.dispatch_event(WindowEvent::PointerReleased { position: to, button: PointerEventButton::Left });
    tick();
    assert_eq!(
        studio.borrow().canvas.piece.doc.layers.last().map(|layer| layer.props.name.as_str()),
        Some("noisy"),
        "the bottom layer is on top"
    );
}

/// The menu bar in the window ([121], on the testing backend): a press on
/// Layer opens its menu, and Flip horizontal there flips the layer through
/// `menu-chosen`, as the key would; F10's `open-menus` opens File; a layer
/// row's right-click has the same Layer items, Duplicate among them; and
/// Select ▸ Feather… opens the feather sheet, whose Feather feathers.
#[test]
fn the_menus_reach_the_studio_through_the_window() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    // Past the tool bar's column, whose Select tile is no menu.
    let centre = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&app, label)
            .find(|element| element.size().width > 0.0 && element.absolute_position().x >= 72.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    let press = |position: LogicalPosition, button: PointerEventButton| {
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };
    let click = |label: &str| press(centre(label), PointerEventButton::Left);
    let pixels = || studio.borrow().canvas.piece.layer().map(|layer| layer.pixels().clone());

    assert_eq!(app.get_open_menu(), -1);
    click("Layer");
    assert_eq!(app.get_open_menu(), 3, "Layer is the fourth menu");
    let before = pixels();
    click("Flip horizontal");
    assert_eq!(app.get_open_menu(), -1, "choosing closes it");
    let after = pixels();
    assert!(after != before, "flipped through the menu");
    assert_eq!(studio.borrow().status, "Flipped horizontal.");

    app.invoke_open_menus();
    assert_eq!(app.get_open_menu(), 0, "F10's open-menus opens File");
    app.window().dispatch_event(WindowEvent::KeyPressed { text: char::from(slint::platform::Key::Escape).into() });
    assert_eq!(app.get_open_menu(), -1);

    // A layer row's right-click: the Layer items.
    let row = ElementHandle::find_by_element_id(&app, "ZLayers::row-touch").next().expect("a row");
    let (at, size) = (row.absolute_position(), row.size());
    press(LogicalPosition::new(at.x + size.width - 20.0, at.y + size.height / 2.0), PointerEventButton::Right);
    click("Duplicate layer");
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 2, "duplicated from the row's menu");

    // Select ▸ All, then Select ▸ Feather… and the sheet's Feather.
    click("Select");
    click("All");
    assert!(app.get_has_selection());
    {
        // The left half, which a feather softens.
        let mut s = studio.borrow_mut();
        let (width, height) = s.canvas.piece.size();
        let half = image::GrayImage::from_fn(width, height, |x, _| image::Luma([if x < width / 2 { 255 } else { 0 }]));
        assert!(s.canvas.select(half, zyme_canvas::Combine::Replace));
    }
    click("Select");
    click("Feather…");
    assert!(app.get_feather_open(), "the sheet asks for the radius");
    let mask = studio.borrow().canvas.selection().map(|selection| selection.mask().clone());
    app.set_feather(8.0);
    app.invoke_feather_accepted();
    app.invoke_close_feather_sheet();
    assert!(!app.get_feather_open());
    assert_eq!(studio.borrow().canvas.feather, 8.0);
    assert!(studio.borrow().canvas.selection().map(|selection| selection.mask().clone()) != mask, "feathered");
}

/// Adjust through Z ([122], [131]): Mod + U and Layer ▸ Hue/Saturation
/// focus the section (with no layer they say so); its values go live onto
/// the current layer alone, whatever else is selected, and letting go is
/// one undo step; a row's badge makes its layer current; saved and opened
/// again, the layer has its five values and the piece flattens the same.
#[test]
fn adjust_through_z() {
    let mut empty = bare(None, Remembered::open(None));
    assert_eq!(empty.menu("layer.hsl"), Then::Nothing);
    assert_eq!(empty.status, "Import or open a picture first.");

    let mut studio = studio_with_a_layer();
    let red = RgbaImage::from_pixel(80, 60, image::Rgba([200, 30, 30, 255]));
    studio.canvas.piece.place("red".to_owned(), red, String::new());
    let mod_u = zyme_canvas::keys::KeyPress { text: "u".into(), command: true, ..Default::default() };
    let action = keys::dispatch(&mod_u, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(action), Then::FocusAdjust);
    assert_eq!(studio.menu("layer.hsl"), Then::FocusAdjust);

    // Rows are top first: red, noisy. Both selected, noisy current.
    assert!(studio.choose_row(1, true));
    assert_eq!(studio.canvas.piece.selected(), [0, 1]);
    let before = flat(&mut studio);
    let set = Adjust { hue: 120.0, saturation: -20.0, lightness: 10.0, brightness: -30.0, contrast: 40.0 };
    assert!(studio.preview_adjust(Adjust { brightness: 30.0, ..Adjust::default() }));
    assert!(studio.preview_adjust(set));
    assert!(flat(&mut studio) != before, "live");
    studio.settle_adjust();
    let of = |studio: &Studio| studio.canvas.piece.doc.layers.iter().map(|l| l.props.adjust).collect::<Vec<_>>();
    assert_eq!(of(&studio), [set, Adjust::default()], "the current layer alone");
    let shown = flat(&mut studio);
    assert!(shown == zyme_format::flatten(&studio.canvas.piece.doc), "the view is the flatten");
    assert_eq!(studio.key(Action::Canvas(CanvasKey::Undo)), Then::Show);
    assert_eq!(of(&studio), [Adjust::default(), Adjust::default()], "one step");
    assert!(flat(&mut studio) == before);
    assert_eq!(studio.key(Action::Canvas(CanvasKey::Redo)), Then::Show);
    assert_eq!(of(&studio), [set, Adjust::default()]);

    // The badge makes its layer current, alone.
    assert_eq!(studio.adjust_badge(0), Then::FocusAdjust);
    assert_eq!(studio.canvas.piece.current(), Some(1));
    assert_eq!(studio.canvas.piece.selected(), [1]);
    assert_eq!(studio.adjust(), Adjust::default());

    let (_, dir) = scratch("adjust");
    let path = dir.join("adjust.zyme");
    studio.canvas.piece.save(Some(&path)).expect("save");
    let back = zyme_format::load(&path).expect("open again");
    assert_eq!(back.layers.iter().map(|l| l.props.adjust).collect::<Vec<_>>(), [set, Adjust::default()]);
    assert!(zyme_format::flatten(&back) == shown, "shown the same");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The Adjust section in the window ([131]): always there, it shows the
/// current layer's values; moved, they go live onto the layer, and let go
/// the row's badge is up; Layer ▸ Hue/Saturation gives it the keys, Right
/// and Shift + Right nudge the marked slider, Down moves the mark, Esc
/// gives the keys back; Reset all clears the five in one step.
#[test]
fn the_adjust_section_in_the_window() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{Key, PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    let click = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&app, label)
            .find(|element| element.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        let position = LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };
    let press = |key: Key, shift: bool| {
        if shift {
            app.window().dispatch_event(WindowEvent::KeyPressed { text: Key::Shift.into() });
        }
        app.window().dispatch_event(WindowEvent::KeyPressed { text: key.into() });
        app.window().dispatch_event(WindowEvent::KeyReleased { text: key.into() });
        if shift {
            app.window().dispatch_event(WindowEvent::KeyReleased { text: Key::Shift.into() });
        }
    };
    let adjust = || studio.borrow().canvas.piece.layer().map(|layer| layer.props.adjust).expect("a layer");
    let badge = |app: &App| app.get_layers().row_data(0).is_some_and(|row| row.adjusted);

    assert_eq!(app.get_adjust_hue(), 0.0);
    assert!(!badge(&app));
    app.set_adjust_hue(90.0);
    app.set_adjust_contrast(-25.0);
    app.invoke_adjust_changed();
    assert_eq!(adjust(), Adjust { hue: 90.0, contrast: -25.0, ..Adjust::default() }, "live");
    app.invoke_adjust_released();
    assert!(badge(&app), "the row says so");

    click("Layer");
    click("Hue/Saturation");
    assert!(app.get_adjust_focused(), "the section has the keys");
    app.set_adjust_row(0);
    press(Key::RightArrow, false);
    assert_eq!(adjust().hue, 91.0);
    press(Key::DownArrow, false);
    press(Key::DownArrow, false);
    press(Key::DownArrow, false);
    press(Key::RightArrow, true);
    assert_eq!(adjust().brightness, 10.0, "Shift nudges by 10");
    press(Key::Escape, false);
    assert!(!app.get_adjust_focused(), "Esc gives the keys back");

    click("Reset all");
    assert_eq!(adjust(), Adjust::default());
    assert!(!badge(&app));
    assert!(studio.borrow_mut().canvas.undo());
    assert_eq!(adjust(), Adjust { hue: 91.0, brightness: 10.0, contrast: -25.0, ..Adjust::default() }, "one step");

    // A stroke on the pixels bakes the adjustment first ([172]): the
    // sliders read 0, and one undo gives them back.
    {
        let mut s = studio.borrow_mut();
        assert!(s.choose_tool(Kind::Erase));
        let (x, y) = middle(&s);
        assert_eq!(s.press(x, y), Pressed::Started);
        assert_eq!(s.status, "Adjustment applied.");
        s.canvas.drag(x + 40.0, y);
        assert!(s.canvas.release());
        show(&app, &mut s);
    }
    assert_eq!(adjust(), Adjust::default(), "baked");
    assert_eq!((app.get_adjust_hue(), app.get_adjust_brightness(), app.get_adjust_contrast()), (0.0, 0.0, 0.0));
    assert!(!badge(&app));
    assert!(studio.borrow_mut().canvas.undo());
    show(&app, &mut studio.borrow_mut());
    assert_eq!(adjust(), Adjust { hue: 91.0, brightness: 10.0, contrast: -25.0, ..Adjust::default() }, "undone");
    assert_eq!(app.get_adjust_hue(), 91.0);
}

/// Move picks by double-click and puts its handles away by a click off
/// every layer ([129]), through the screen as the window has it: a
/// double-click on the lower layer's pixels makes it current (its row
/// the current one), and a click on the pasteboard hides the handles.
#[test]
fn move_picks_by_double_click_and_hides_its_handles_on_the_pasteboard() {
    let mut studio = studio_with_a_layer();
    let lower = middle(&studio);
    let pixels = RgbaImage::from_pixel(60, 60, image::Rgba([200, 30, 30, 255]));
    studio.canvas.piece.place("small".to_owned(), pixels, "small.png".to_owned());
    assert!(studio.choose_tool(Kind::Move));
    assert_eq!(studio.canvas.piece.current(), Some(1));
    // Off the small layer, on the noisy one under it.
    let (x, y) = (lower.0 - 120.0, lower.1 - 100.0);
    let (sx, sy) = studio.canvas.camera.to_screen(x, y);
    let corner =
        |studio: &Studio| studio.canvas.piece.doc.layers.iter().map(|l| (l.props.x, l.props.y)).collect::<Vec<_>>();
    let before = corner(&studio);
    for _ in 0..2 {
        studio.pointer_down(sx, sy, false);
        studio.canvas.pointer_up();
    }
    assert!(studio.canvas.double_click(sx, sy));
    assert_eq!(studio.canvas.piece.current(), Some(0), "the lower layer is current");
    assert!(studio.canvas.grips().is_some(), "with its handles");
    assert_eq!(corner(&studio), before, "the clicks moved nothing");
    // The pasteboard, left of the canvas.
    let (px, py) = studio.canvas.camera.to_screen(-40.0, y);
    studio.pointer_down(px, py, false);
    studio.canvas.pointer_up();
    assert!(studio.canvas.grips().is_none(), "the handles are put away");
    assert_eq!(studio.canvas.piece.current(), Some(0), "the layer stays current");
}

/// With Move's handles put away, Move does nothing ([385], the author's
/// ruling of 23 November 2026): a drag on the layer, through the window's
/// pointer, leaves it where it was and makes no undo step. A double-click
/// on it shows the handles again, and then a drag moves it.
#[test]
fn move_does_nothing_while_its_handles_are_away() {
    let mut studio = studio_with_a_layer();
    assert!(studio.choose_tool(Kind::Move));
    let rect = studio.canvas.piece.layer_rect();
    let (sx, sy) = {
        let (x, y) = middle(&studio);
        studio.canvas.camera.to_screen(x, y)
    };
    let drag = |studio: &mut Studio| {
        studio.pointer_down(sx, sy, false);
        studio.canvas.pointer_moved(sx + 20.0, sy);
        studio.canvas.pointer_moved(sx + 40.0, sy);
        studio.canvas.pointer_up();
    };
    // The pasteboard, left of the canvas.
    let (px, py) = studio.canvas.camera.to_screen(-40.0, middle(&studio).1);
    studio.pointer_down(px, py, false);
    studio.canvas.pointer_up();
    assert!(studio.canvas.grips().is_none(), "the handles are put away");
    let undoable = studio.canvas.piece.can_undo();
    drag(&mut studio);
    assert_eq!(studio.canvas.piece.layer_rect(), rect, "the layer stays");
    assert_eq!(studio.canvas.piece.can_undo(), undoable, "no undo step");
    assert!(studio.canvas.grips().is_none(), "a press doesn't show them");
    assert!(studio.canvas.double_click(sx, sy));
    drag(&mut studio);
    let moved = studio.canvas.piece.layer_rect();
    assert_eq!((moved.x0, moved.y0), (rect.x0 + 40, rect.y0), "shown, a drag moves it");
}

/// Z saves a piece with adjustment layers ([133]) as any piece, and opens
/// it back whole onto an empty canvas: its layers, their masks and effects
/// live, the canvas its size, Save writing back to it. Onto a canvas with
/// layers it lands flattened, as ever, the adjustments baked in. Merge,
/// Flatten and Export as PNG take them in.
#[test]
fn a_piece_with_adjustment_layers_saves_and_reopens_whole() {
    let (_, dir) = scratch("adjusted");
    let mut studio = studio_with_a_layer();
    assert!(studio.canvas.adjustments, "Z turns adjustment layers on");
    let blur = zyme_format::Effect::Blur { radius: 5.0 };
    assert!(studio.canvas.add_adjustment(blur, true));
    if let Some(mask) = studio.canvas.piece.layer_mut().and_then(|layer| layer.mask.as_mut()) {
        let (width, height) = mask.pixels().dimensions();
        *mask.pixels_mut() = image::GrayImage::from_fn(width, height, |x, _| image::Luma([(x % 256) as u8]));
    }
    studio.canvas.piece.touch(studio.canvas.piece.bounds());
    let shown = flat(&mut studio);
    assert!(shown == zyme_format::flatten(&studio.canvas.piece.doc));
    let path = studio.canvas.piece.save(Some(&dir.join("adjusted"))).expect("saved");

    let mut fresh = bare(None, Remembered::open(None));
    assert!(fresh.opens_whole(&path), "an empty canvas opens it whole");
    assert!(fresh.open_piece(&chosen(path.clone()), piece::open(&path)));
    assert_eq!(fresh.canvas.piece.size(), studio.canvas.piece.size());
    assert_eq!(fresh.canvas.piece.doc.layers.len(), 2);
    assert_eq!(fresh.canvas.effect(), Some(blur), "the adjustment layer current, live");
    assert_eq!(fresh.canvas.piece.saved_to.as_deref(), Some(path.as_path()));
    assert!(flat(&mut fresh) == shown, "and it shows the same");

    // Onto a canvas with layers, it lands as one picture, flattened.
    assert!(!fresh.opens_whole(&path));
    let mut other = studio_with_a_layer();
    other.land(&chosen(path.clone()), piece::read(&path).map(|p| piece::fit(p, other.canvas.piece.size())));
    assert!(other.canvas.piece.doc.layers.iter().all(|layer| !layer.is_adjustment()));

    // Flatten bakes it in: its one layer is what showed.
    assert!(fresh.canvas.piece.merge(zyme_canvas::Merge::Flatten));
    assert!(*fresh.canvas.piece.doc.layers[0].pixels() == shown);
    assert!(flat(&mut fresh) == zyme_format::flatten(&fresh.canvas.piece.doc));
    assert!(fresh.canvas.undo());
    assert_eq!(fresh.canvas.effect(), Some(blur));
}

/// One horizontal stroke of the tool in hand across the middle of the
/// canvas, from a third of the way in to two thirds, in canvas pixels as
/// `press` and `drag` take them, so the zoom doesn't move it.
fn stroke_across(studio: &mut Studio) {
    let (width, height) = studio.canvas.piece.size();
    let (y, from, to) = (height as f32 / 2.0, width as f32 / 3.0, width as f32 * 2.0 / 3.0);
    assert_eq!(studio.press(from, y), Pressed::Started);
    for step in 1..=8 {
        studio.canvas.drag(from + (to - from) * step as f32 / 8.0, y);
    }
    assert!(studio.canvas.release(), "the stroke marked");
}

/// `stroke_across` lands where it says at any zoom ([158]): zoomed out and
/// in, its Erase clears the canvas's middle and leaves a quarter of the way
/// down alone.
#[test]
fn stroke_across_lands_on_the_middle_at_any_zoom() {
    for zoom in [0.25, 2.0] {
        let mut studio = bare(None, Remembered::open(None));
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.canvas.camera.zoom_at((450.0, 400.0), zoom);
        let (width, height) = studio.canvas.piece.size();
        let white = RgbaImage::from_pixel(width, height, image::Rgba([255; 4]));
        studio.canvas.piece.place("white".to_owned(), white, String::new());
        assert!(studio.choose_tool(Kind::Erase));
        stroke_across(&mut studio);
        let pixels = studio.canvas.piece.layer().expect("a layer").pixels();
        assert!(pixels.get_pixel(width / 2, height / 2)[3] < 255, "zoom {zoom}: the middle erased");
        assert_eq!(pixels.get_pixel(width / 2, height / 4)[3], 255, "zoom {zoom}: only there");
    }
}

/// How much of the current adjustment layer's mask is painted in.
fn painted(studio: &Studio) -> u64 {
    let mask = studio.canvas.piece.layer().and_then(|layer| layer.mask.as_ref()).expect("a mask");
    mask.pixels().pixels().map(|pixel| u64::from(pixel[0])).sum()
}

/// A new adjustment layer covers the whole canvas ([155]): a Blur from the
/// menu blurs everything at once, the tool in hand unchanged; with a
/// selection it blurs only inside it and the selection is dropped. Mod + I
/// on it is Hide all: black, one undo step, the Brush in hand with white,
/// whose stroke paints the blur back in. Saved, the whole-canvas mask is
/// one white pixel, and the piece opens again the same.
#[test]
fn a_new_adjustment_covers_the_whole_canvas() {
    let (_, dir) = scratch("whole-canvas");
    // One layer of stripes over the canvas, so a blur changes every pixel.
    let striped = || {
        let mut studio = bare(None, Remembered::open(None));
        studio.canvas.camera.set_view(900.0, 800.0);
        studio.canvas.camera.zoom_at((450.0, 400.0), 0.25);
        let (width, height) = studio.canvas.piece.size();
        let stripes = RgbaImage::from_fn(width, height, |x, _| {
            if (x / 8) % 2 == 0 { image::Rgba([220, 60, 40, 255]) } else { image::Rgba([30, 90, 200, 255]) }
        });
        studio.canvas.piece.place("stripes".to_owned(), stripes, String::new());
        studio
    };
    let mut studio = striped();
    let (width, height) = studio.canvas.piece.size();
    assert!(studio.choose_tool(Kind::Erase));
    let before = flat(&mut studio);
    assert_eq!(studio.menu("layer.new-adjustment.blur"), Then::Show);
    assert_eq!(studio.canvas.tool(), Kind::Erase, "the tool in hand unchanged");
    assert!(studio.status.contains("whole canvas"), "{}", studio.status);
    let blurred = flat(&mut studio);
    assert!(blurred == zyme_format::flatten(&studio.canvas.piece.doc));
    let differs = |a: &RgbaImage, x: u32, y: u32| a.get_pixel(x, y) != before.get_pixel(x, y);
    let (third, rest) = (width / 3, width * 2 / 3);
    assert!(differs(&blurred, 7, 5) && differs(&blurred, rest + 7, height - 5), "blurred everywhere at once");

    // Saved, its mask is one white pixel, and it opens again the same.
    let path = studio.canvas.piece.save(Some(&dir.join("whole"))).expect("saved");
    let manifest = zyme_format::load_manifest(&path).expect("manifest");
    let Some(zyme_format::ManifestEntry::Adjust(entry)) = manifest.layers.last() else { panic!("an adjustment") };
    let mask = entry.mask.as_ref().expect("an explicit mask");
    assert_eq!((mask.width, mask.height, mask.default), (1, 1, 255));
    let mut fresh = bare(None, Remembered::open(None));
    assert!(fresh.open_piece(&chosen(path.clone()), piece::open(&path)));
    assert!(flat(&mut fresh) == blurred, "it opens blurring everything");

    // Mod + I: Hide all, one step, the Brush in hand with white.
    assert_eq!(studio.key(Action::InvertMask), Then::Show);
    assert!(flat(&mut studio) == before, "hidden, nothing blurred");
    assert_eq!(studio.canvas.tool(), Kind::Brush);
    assert_eq!(studio.canvas.greys.fore, 255);
    assert!(studio.canvas.undo());
    assert!(flat(&mut studio) == blurred, "one step");
    assert!(studio.canvas.redo());
    // A stroke across the middle, in canvas pixels.
    let mid = height / 2;
    assert_eq!(studio.press(third as f32, mid as f32), Pressed::Started);
    for step in 1..=8 {
        studio.canvas.drag((third + (rest - third) * step / 8) as f32, mid as f32);
    }
    assert!(studio.canvas.release());
    let painted_in = flat(&mut studio);
    assert!(differs(&painted_in, width / 2, mid), "the stroke paints the blur in");
    assert!(!differs(&painted_in, 7, 5), "only there");

    // With a selection, it blurs only inside it, and the selection goes.
    let mut selecting = striped();
    let before = flat(&mut selecting);
    let left = image::GrayImage::from_fn(width, height, |x, _| image::Luma([if x < third { 255 } else { 0 }]));
    assert!(selecting.canvas.select(left, zyme_canvas::Combine::Replace));
    assert_eq!(selecting.menu("layer.new-adjustment.blur"), Then::Show);
    assert!(selecting.canvas.selection().is_none(), "the selection becomes the mask");
    let inside = flat(&mut selecting);
    assert!(inside.get_pixel(7, 5) != before.get_pixel(7, 5), "blurred inside");
    assert!(inside.get_pixel(rest + 7, 5) == before.get_pixel(rest + 7, 5), "untouched outside");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Adjustment layers through Z ([140]): Layer ▸ New adjustment layer
/// Alt-clicked adds each of the three above the current layer, current,
/// hidden (the piece shows the same) and the Brush in hand ([155]); a
/// stroke paints it in, Erase takes it out, its settings tune it live, one undo step each let go. It's
/// hidden, renamed, reordered and deleted as any layer, saved and opened
/// again the same, Export as PNG writes it in, and Merge down bakes it.
#[test]
fn adjustment_layers_through_z() {
    use effects::Fresh;
    let (config, dir) = scratch("adjustment-layers");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 0.25);
    // A picture under them all: stripes of colour, so blur, noise and hue
    // each change it.
    let (width, height) = studio.canvas.piece.size();
    let stripes = RgbaImage::from_fn(width, height, |x, _| {
        if (x / 8) % 2 == 0 { image::Rgba([220, 60, 40, 255]) } else { image::Rgba([30, 90, 200, 255]) }
    });
    studio.canvas.piece.place("stripes".to_owned(), stripes, String::new());
    let mut values = Vec::new();
    for (fresh, id, tuned) in [
        (Fresh::Blur, "layer.new-adjustment.blur", [30.0, 0.0, 0.0]),
        (Fresh::Noise, "layer.new-adjustment.noise", [60.0, 2.0, 0.0]),
        (Fresh::Hsv, "layer.new-adjustment.hsv", [120.0, -40.0, 10.0]),
    ] {
        assert!(studio.choose_tool(Kind::Move));
        let below = studio.canvas.piece.current().expect("a layer");
        let before = flat(&mut studio);
        // Alt + click: Hide all ([155]), the Brush in hand to paint it in.
        studio.canvas.alt.set(true);
        assert_eq!(studio.menu(id), Then::Show, "{fresh:?}");
        studio.canvas.alt.set(false);
        let current = studio.canvas.piece.current().expect("current");
        assert_eq!(current, below + 1, "above the current layer");
        assert_eq!(effects::kind(studio.canvas.effect()), effects::kind(Some(fresh.effect(0))));
        assert_eq!(studio.canvas.tool(), Kind::Brush, "the Brush is in hand ([153])");
        assert_eq!(studio.canvas.greys.fore, 255, "white, to paint it in");
        assert!(studio.status.contains("white paints it in"), "{}", studio.status);
        assert_eq!(painted(&studio), 0, "empty");
        assert!(flat(&mut studio) == before, "{fresh:?} changes nothing until painted");

        // Hue/Saturation starts at 0: tune it first, still nothing shows.
        if fresh == Fresh::Hsv {
            assert!(studio.preview_effect(tuned));
            studio.settle_adjust();
            assert!(flat(&mut studio) == before);
        }
        stroke_across(&mut studio);
        let in_ = painted(&studio);
        assert!(in_ > 0, "{fresh:?} painted in");
        let shown = flat(&mut studio);
        assert!(shown != before, "{fresh:?} shows where it's painted");
        assert!(shown == zyme_format::flatten(&studio.canvas.piece.doc), "{fresh:?}: the view is the flatten");

        // Tuned live, one step let go.
        if fresh != Fresh::Hsv {
            let was = studio.effect_values();
            assert!(studio.preview_effect(tuned));
            assert!(flat(&mut studio) != shown, "{fresh:?} live");
            studio.settle_adjust();
            assert_eq!(studio.effect_values(), Some(tuned));
            assert!(studio.canvas.undo());
            assert_eq!(studio.effect_values(), was, "one step");
            assert!(studio.canvas.redo());
        }
        assert_eq!(studio.effect_values(), Some(tuned));

        // Erase takes it out.
        assert!(studio.choose_tool(Kind::Erase));
        stroke_across(&mut studio);
        assert!(painted(&studio) < in_, "{fresh:?} erased");
        assert!(studio.canvas.undo(), "the erase undone");
        assert_eq!(painted(&studio), in_);
        values.push(studio.effect_values());
    }
    // Rows are top first: Hue/Saturation, Dust, Blur, stripes.
    let names = |studio: &Studio| -> Vec<String> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    assert_eq!(names(&studio), ["stripes", "Blur", "Dust", "Hue/Saturation"]);
    let all = flat(&mut studio);

    // Hidden and shown.
    assert!(studio.toggle_row(1));
    assert!(flat(&mut studio) != all, "hiding the noise shows");
    assert!(studio.toggle_row(1));
    assert!(flat(&mut studio) == all);
    // Renamed, one step; an empty name keeps it.
    assert!(studio.rename_row(1, "  Grain "));
    assert!(!studio.rename_row(1, "   "));
    assert_eq!(names(&studio)[2], "Grain");
    assert!(studio.canvas.undo());
    assert_eq!(names(&studio)[2], "Dust");
    assert!(studio.canvas.redo());
    studio.canvas.piece.choose(1);
    assert_eq!(studio.menu("layer.rename"), Then::Rename(2), "the current row");
    // Reordered: the blur up over the noise, and the piece changes with it.
    assert_eq!(studio.menu("layer.arrange.forward"), Then::Show);
    assert_eq!(names(&studio), ["stripes", "Grain", "Blur", "Hue/Saturation"]);
    let reordered = flat(&mut studio);
    assert!(reordered != all);
    assert!(reordered == zyme_format::flatten(&studio.canvas.piece.doc));

    // Saved and opened again the same.
    let path = studio.canvas.piece.save(Some(&dir.join("adjusted"))).expect("saved");
    let mut fresh = bare(None, Remembered::open(None));
    assert!(fresh.open_piece(&chosen(path.clone()), piece::open(&path)));
    let effects_of = |studio: &Studio| -> Vec<Option<zyme_format::Effect>> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.effect).collect()
    };
    let masks_of = |studio: &Studio| -> Vec<Option<image::GrayImage>> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.mask.as_ref().map(|m| m.pixels().clone())).collect()
    };
    assert_eq!(names(&fresh), names(&studio));
    assert_eq!(effects_of(&fresh), effects_of(&studio));
    assert!(masks_of(&fresh) == masks_of(&studio), "the masks as painted");
    assert!(flat(&mut fresh) == reordered, "and it shows the same");

    // Export as PNG writes them in.
    let job = studio.export("20261104-120000".to_owned()).expect("a job");
    let result = job.run();
    studio.exported(result);
    let name = studio.status.strip_prefix("Exported ").expect("exported").to_owned();
    let written = image::open(dir.join("Z").join(&name)).expect("a png").to_rgba8();
    assert!(written == reordered, "the export is the flatten, adjustments in");

    // Merge down bakes one into the layer of pixels under it; onto an
    // adjustment layer it says why it can't.
    studio.canvas.piece.choose(3);
    studio.menu("layer.merge");
    assert!(studio.status.contains("needs a layer of pixels"), "{}", studio.status);
    assert_eq!(names(&studio).len(), 4, "nothing merged");
    studio.canvas.piece.choose(1);
    assert_eq!(studio.menu("layer.merge"), Then::Show);
    assert_eq!(names(&studio), ["stripes", "Blur", "Hue/Saturation"]);
    assert!(!studio.canvas.piece.is_adjustment(0), "baked into its pixels");
    assert!(flat(&mut studio) == reordered, "and it shows the same");
    // Deleted: the top adjustment layer goes, and undo brings it back.
    assert!(studio.canvas.undo());
    studio.canvas.piece.choose(3);
    assert_eq!(studio.menu("layer.delete"), Then::Show);
    assert_eq!(names(&studio).len(), 3);
    assert!(studio.canvas.undo());
    assert!(flat(&mut studio) == reordered);
    // A dragged row of an adjustment layer carries no file.
    assert!(studio.offer_row(0).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Adjustment layers in the window ([140]): the row shows the kind and its
/// mask; while one is current the section shows its settings, which go
/// live onto it and settle on release, the opacity reads Amount, and the
/// options bar says what the brush does; the Layer menu's Rename puts the
/// row's name up to type over, and a typed name lands.
#[test]
fn adjustment_layers_in_the_window() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    assert_eq!(app.get_effect_kind(), -1);
    assert_eq!(app.get_painting_hint(), "");

    // Alt + click: Hide all ([155]), the Brush in hand with white.
    studio.borrow_mut().canvas.alt.set(true);
    app.invoke_menu_chosen("layer.new-adjustment.noise".into());
    studio.borrow_mut().canvas.alt.set(false);
    let row = app.get_layers().row_data(0).expect("a row");
    assert_eq!(row.adjustment, 1, "the top row is Dust");
    assert!(row.has_mask);
    assert_eq!(row.name, "Dust");
    assert_eq!(app.get_layers().row_data(1).map(|row| row.adjustment), Some(-1));
    assert_eq!(app.get_effect_kind(), 1);
    assert_eq!(app.get_effect_title(), "Dust");
    assert_eq!((app.get_effect_a(), app.get_effect_b()), (15.0, 1.0));
    assert_eq!(app.get_painting_hint(), "Painting Dust in · X swaps to take it out");
    // The Brush in hand with white, on the bar while the mask is targeted ([153]).
    let tool_names = |app: &App| app.get_tools().iter().map(|tool| tool.name.to_string()).collect::<Vec<_>>();
    let before = studio.borrow().brush_from;
    assert_eq!(studio.borrow().canvas.tool(), Kind::Brush);
    assert_eq!(studio.borrow().canvas.greys, Greys::with_fore(255), "white to paint it in");
    assert!(app.get_paint());
    assert_eq!(
        (app.get_fore_grey(), app.get_back_grey()),
        (Color::from_rgb_u8(255, 255, 255), Color::from_rgb_u8(0, 0, 0))
    );
    assert!(tool_names(&app).contains(&"Brush".to_owned()), "on the bar");
    assert_eq!(studio.borrow_mut().key(keys::Action::SwapGreys), Then::Show);
    show(&app, &mut studio.borrow_mut());
    assert_eq!(app.get_painting_hint(), "Taking Dust out · X swaps to paint it in", "X swaps");
    assert_eq!(app.get_fore_grey(), Color::from_rgb_u8(0, 0, 0));

    app.set_effect_a(50.0);
    app.set_effect_b(4.0);
    app.invoke_adjust_changed();
    let effect = || studio.borrow().canvas.effect();
    assert!(matches!(effect(), Some(zyme_format::Effect::Noise { amount, size: 4, .. }) if amount == 0.5), "live");
    app.invoke_adjust_released();
    assert!(studio.borrow().canvas.piece.can_undo());
    assert!(studio.borrow_mut().canvas.undo());
    assert!(matches!(effect(), Some(zyme_format::Effect::Noise { size: 1, .. })), "one step");

    app.invoke_menu_chosen("layer.rename".into());
    assert_eq!(app.get_renaming(), 0, "the current row's name is up");
    app.invoke_layer_renamed(0, "Grit".into());
    assert_eq!(app.get_layers().row_data(0).map(|row| row.name), Some("Grit".into()));

    // The picture below current, no mask targeted: the Brush leaves the
    // bar and the tool it was taken up from comes back.
    assert!(studio.borrow_mut().choose_row(1, false));
    show(&app, &mut studio.borrow_mut());
    assert!(!studio.borrow().canvas.piece.on_mask());
    assert_eq!(studio.borrow().canvas.tool(), before);
    assert!(!app.get_paint());
    assert!(!tool_names(&app).contains(&"Brush".to_owned()), "off the bar");
}

/// Closing the window (the session's Power off asks every window to):
/// a saved piece closes at once; an unsaved one stays and opens the close
/// sheet, which Cancel closes again.
#[test]
fn closing_an_unsaved_piece_asks_first() {
    use slint::platform::WindowEvent;
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_closing(&app, &studio);
    app.show().expect("shown");

    studio.borrow_mut().canvas.piece.unsaved = true;
    app.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(app.window().is_visible(), "an unsaved piece keeps the window");
    assert!(app.get_closing_open(), "and asks");
    app.invoke_close_closing_sheet();
    assert!(!app.get_closing_open(), "Cancel keeps Z open");
    assert!(app.window().is_visible());

    studio.borrow_mut().canvas.piece.unsaved = false;
    app.window().dispatch_event(WindowEvent::CloseRequested);
    assert!(!app.get_closing_open(), "a saved piece doesn't ask");
    assert!(!app.window().is_visible(), "it just closes");
}

/// The canvas's right-click ([164]): after the Select and Edit items, the
/// current layer's own by the Layer menu's ids (Mask ▸, Duplicate, Delete,
/// Flip, Rasterise, Merge down), each doing what its twin does; Flip and
/// Rasterise grey on an adjustment layer, and with no layer they're gone.
#[test]
fn the_canvas_menu_carries_the_layer_commands() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let studio = Rc::new(RefCell::new(bare(None, Remembered::open(None))));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    let ids = |app: &App| app.get_canvas_items().iter().map(|item| item.id.to_string()).collect::<Vec<_>>();
    let names = |studio: &Studio| -> Vec<String> {
        studio.canvas.piece.doc.layers.iter().map(|layer| layer.props.name.clone()).collect()
    };
    let enabled =
        |app: &App, id: &str| app.get_canvas_items().iter().find(|item| item.id == id).map(|item| item.enabled);
    assert!(!ids(&app).iter().any(|id| id.starts_with("layer.")), "no layer, no layer items");

    *studio.borrow_mut() = studio_with_a_layer();
    show(&app, &mut studio.borrow_mut());
    let layer_ids: Vec<String> = ids(&app).into_iter().filter(|id| id.starts_with("layer.")).collect();
    let expected = [
        "layer.mask",
        "layer.duplicate",
        "layer.delete",
        "layer.flip-h",
        "layer.flip-v",
        "layer.rasterise",
        "layer.merge",
    ];
    assert_eq!(layer_ids, expected, "in order, after the canvas's own");
    assert_eq!(ids(&app).first().map(String::as_str), Some("select.all"), "the canvas's own stay first");
    let mask = app.get_canvas_items().iter().find(|item| item.id == "layer.mask").expect("Mask ▸");
    let mask_ids: Vec<String> =
        mask.submenu.iter().map(|item| item.id.to_string()).filter(|id| !id.is_empty()).collect();
    for id in [
        "layer.add-mask",
        "layer.add-hiding-mask",
        "layer.mask.invert",
        "layer.mask.apply",
        "layer.mask.toggle",
        "layer.mask.delete",
    ] {
        assert!(mask_ids.iter().any(|it| it == id), "{id} in Mask ▸");
        assert!(menus::item(id).is_some());
    }
    assert_eq!(enabled(&app, "layer.rasterise"), Some(false), "nothing to bake");
    assert_eq!(enabled(&app, "layer.flip-h"), Some(true));

    // Each does what its Layer-menu twin does.
    app.invoke_menu_chosen("layer.add-mask".into());
    assert!(studio.borrow().canvas.piece.layer().is_some_and(|layer| layer.mask.is_some()));
    if let Some(layer) = studio.borrow_mut().canvas.piece.layer_mut() {
        layer.props.adjust = zyme_format::Adjust::hsl(90.0, 0.0, 0.0);
    }
    show(&app, &mut studio.borrow_mut());
    assert_eq!(enabled(&app, "layer.rasterise"), Some(true), "a mask and a hue to bake");
    let flattened = || zyme_format::flatten(&studio.borrow().canvas.piece.doc);
    let before = flattened();
    app.invoke_menu_chosen("layer.rasterise".into());
    {
        let s = studio.borrow();
        let layer = s.canvas.piece.layer().expect("a layer");
        assert!(layer.mask.is_none() && layer.props.adjust.is_none(), "baked");
    }
    assert!(flattened() == before, "and it shows the same");
    assert!(flat(&mut studio.borrow_mut()) == before, "and the view is the flatten");
    assert_eq!(app.get_adjust_hue(), 0.0, "the section reads 0 after");
    assert!(studio.borrow_mut().canvas.undo(), "one step");
    assert!(studio.borrow().canvas.piece.layer().is_some_and(|layer| layer.mask.is_some()));

    app.invoke_menu_chosen("layer.duplicate".into());
    assert_eq!(names(&studio.borrow()), ["noisy", "noisy copy"]);
    app.invoke_menu_chosen("layer.merge".into());
    assert_eq!(names(&studio.borrow()).len(), 1, "merged down");
    let pixels = || studio.borrow().canvas.piece.layer().map(|layer| layer.pixels().clone());
    let unflipped = pixels();
    app.invoke_menu_chosen("layer.flip-h".into());
    assert!(pixels() != unflipped, "flipped");
    app.invoke_menu_chosen("layer.flip-v".into());
    app.invoke_menu_chosen("layer.delete".into());
    assert!(names(&studio.borrow()).is_empty(), "deleted");
    assert!(!ids(&app).iter().any(|id| id.starts_with("layer.")), "and the layer items go with it");

    // On an adjustment layer, Flip and Rasterise grey, as in the Layer menu.
    *studio.borrow_mut() = studio_with_a_layer();
    app.invoke_menu_chosen("layer.new-adjustment.blur".into());
    assert!(studio.borrow().canvas.effect().is_some());
    assert_eq!(enabled(&app, "layer.flip-h"), Some(false));
    assert_eq!(enabled(&app, "layer.rasterise"), Some(false));
    assert_eq!(enabled(&app, "layer.duplicate"), Some(true));
}

/// Add mask leaves it ready to paint ([165]): the new mask targeted and
/// the Brush in hand with the colour that undoes its bulk. Add mask
/// hiding, then a stroke, reveals where it went; Add mask, then a stroke,
/// hides there; no tool or colour chosen between. One undo step takes the
/// mask off.
#[test]
fn a_new_mask_puts_the_brush_in_hand() {
    let mut studio = bare(None, Remembered::open(None));
    studio.canvas.camera.set_view(900.0, 800.0);
    studio.canvas.camera.zoom_at((450.0, 400.0), 0.25);
    let (width, height) = studio.canvas.piece.size();
    let white = RgbaImage::from_pixel(width, height, image::Rgba([255; 4]));
    studio.canvas.piece.place("white".to_owned(), white, String::new());
    assert!(studio.choose_tool(Kind::Erase));
    let alpha = |studio: &mut Studio, y: u32| flat(studio).get_pixel(width / 2, y)[3];
    let has_mask = |studio: &Studio| studio.canvas.piece.layer().is_some_and(|layer| layer.mask.is_some());

    // Hiding: all black, the Brush's white reveals.
    assert_eq!(studio.menu("layer.add-hiding-mask"), Then::Show);
    assert!(studio.canvas.piece.on_mask(), "the mask targeted");
    assert_eq!((studio.canvas.tool(), studio.canvas.greys.fore), (Kind::Brush, 255));
    assert_eq!(alpha(&mut studio, height / 2), 0, "all hidden");
    stroke_across(&mut studio);
    assert!(alpha(&mut studio, height / 2) > 0, "the stroke reveals");
    assert_eq!(alpha(&mut studio, height / 4), 0, "only there");
    assert!(studio.canvas.undo() && has_mask(&studio), "the stroke undone");
    assert!(studio.canvas.undo() && !has_mask(&studio), "then the mask, one step");

    // Revealing: all white, the Brush's black hides.
    assert_eq!(studio.menu("layer.add-mask"), Then::Show);
    assert!(studio.canvas.piece.on_mask(), "the mask targeted");
    assert_eq!((studio.canvas.tool(), studio.canvas.greys.fore), (Kind::Brush, 0));
    assert_eq!(alpha(&mut studio, height / 2), 255, "all shown");
    stroke_across(&mut studio);
    assert!(alpha(&mut studio, height / 2) < 255, "the stroke hides");
    assert_eq!(alpha(&mut studio, height / 4), 255, "only there");
    assert!(studio.canvas.undo() && studio.canvas.undo() && !has_mask(&studio), "one step");
}

/// M and Shift + M ([167]): Layer ▸ Add mask and Add mask hiding by their
/// keys, the mask targeted and the Brush in hand as from the menu ([165]);
/// on a layer that has a mask, M adds nothing and says so.
#[test]
fn m_adds_a_mask_and_shift_m_a_hiding_one() {
    let mut studio = bare(None, Remembered::open(None));
    let (width, height) = studio.canvas.piece.size();
    let white = RgbaImage::from_pixel(width, height, image::Rgba([255; 4]));
    studio.canvas.piece.place("white".to_owned(), white, String::new());
    let key = |studio: &mut Studio, shift: bool| {
        let text = if shift { "M" } else { "m" };
        let press = zyme_canvas::keys::KeyPress { text: text.into(), shift, ..Default::default() };
        keys::dispatch(&press, studio.context(false, false, false)).map(|action| studio.key(action))
    };

    assert_eq!(key(&mut studio, true), Some(Then::Show));
    assert!(studio.canvas.piece.on_mask(), "the mask targeted");
    assert_eq!((studio.canvas.tool(), studio.canvas.greys.fore), (Kind::Brush, 255), "white on a hiding mask");
    assert_eq!(flat(&mut studio).get_pixel(width / 2, height / 2)[3], 0, "all hidden");

    assert_eq!(key(&mut studio, false), Some(Then::Nothing), "a mask already");
    assert_eq!(studio.status, "This layer has a mask already.");

    assert!(studio.canvas.undo());
    assert!(studio.choose_tool(Kind::Erase));
    assert_eq!(key(&mut studio, false), Some(Then::Show));
    assert!(studio.canvas.piece.on_mask(), "the mask targeted");
    assert_eq!((studio.canvas.tool(), studio.canvas.greys.fore), (Kind::Brush, 0), "black on a revealing mask");
    assert_eq!(flat(&mut studio).get_pixel(width / 2, height / 2)[3], 255, "all shown");
}

/// The Brushes menu ([185]): beside Size for the brushes that reveal and
/// not for Smudge; it lists Round and the installed brushes; an entry
/// picked is the tool's tip, Softness greys and Spacing shows; another
/// tool keeps its own; every brush that takes one strokes with it.
#[test]
fn the_brushes_menu_gives_the_revealing_brushes_a_mask_tip() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    let (_, dir) = scratch("brushes");
    let mask = zyme_brush::Mask {
        width: 64,
        height: 64,
        data: (0..64 * 64).map(|i| if i % 64 < 32 { u16::MAX } else { 0 }).collect(),
    };
    let manifest = zyme_brush::Manifest {
        zyme_brush: zyme_brush::VERSION,
        name: "Half".to_owned(),
        width: 64,
        height: 64,
        derived_from: None,
    };
    zyme_brush::save(&dir.join("half.zb"), &zyme_brush::Brush { manifest, mask }).expect("bundle");
    // Its own preset ([398]): a quarter of the size apart, at 80% flow.
    let preset = zyme_brush::Preset { spacing: 0.25, flow: 0.8, ..Default::default() };
    zyme_brush::save_preset(&dir.join("half.zb"), &preset).expect("preset");
    let half = |file: &str| std::fs::read(dir.join("half.zb").join(file)).expect("bundle file");
    let untouched = (half("manifest.json"), half("mask.png"), half("dynamics.json"));

    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    studio.borrow_mut().land_brushes(brushes::read(&zyme_brush::bundles(&dir)));
    wire_tools(&app, &studio);
    wire_brushes(&app, &studio);
    studio.borrow_mut().choose_tool(Kind::Erase);
    show(&app, &mut studio.borrow_mut());
    let centre = |label: &str| {
        let found = ElementHandle::find_by_accessible_label(&app, label)
            .find(|element| element.size().width > 0.0)
            .unwrap_or_else(|| panic!("{label} shows"));
        let (at, size) = (found.absolute_position(), found.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    let press = |position: LogicalPosition| {
        let button = PointerEventButton::Left;
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };
    assert!(app.get_takes_tip());
    assert_eq!(app.get_tip_name(), "Round");
    assert!(!app.get_mask_tip());
    let names: Vec<String> = app.get_tips().iter().map(|tip| tip.name.to_string()).collect();
    assert_eq!(names, ["Round", "Half"]);

    press(centre("Round ▾"));
    press(centre("Half"));
    assert_eq!(app.get_tip_name(), "Half");
    assert!(app.get_mask_tip(), "Softness greys, Spacing shows");
    let brush = app.global::<ZBrush>();
    assert_eq!((brush.get_spacing(), brush.get_flow()), (25.0, 80.0), "Half's preset");
    assert!(!brush.get_tweaked());
    assert!(studio.borrow().canvas.tip().is_some());

    // The brush settings panel ([286]) beside it: what it shows is the
    // brush's preset ([398]; Half has none, so the plain defaults), a
    // change is the brush's for the session, and Back to preset undoes it.
    assert_eq!((brush.get_follow(), brush.get_scatter()), (false, 0.0), "no dynamics in the preset");
    press(centre("Dynamics ▾"));
    press(centre("Follow stroke"));
    assert!(brush.get_follow(), "a mask tip has an angle to follow the stroke with");
    brush.set_spacing(4.0);
    brush.set_flow(40.0);
    brush.set_scatter(250.0);
    brush.set_angle_jitter(100.0);
    {
        let mut s = studio.borrow_mut();
        read_brush(&app, s.canvas.settings_mut());
        let kept = s.canvas.settings();
        assert_eq!((kept.spacing, kept.flow), (0.04, 0.4));
        let dynamics = zyme_canvas::Dynamics { follow: true, scatter: 2.5, angle_jitter: 1.0, ..Default::default() };
        assert_eq!(kept.dynamics, dynamics);
        assert!(s.keep_brush(), "Half is tweaked for the session");
        // Noise has Round, with its own; Erase's brush comes back with its
        // tweak, and so does Half chosen again after Round.
        s.choose_tool(Kind::Noise);
        show(&app, &mut s);
        assert_eq!((brush.get_spacing(), brush.get_flow(), brush.get_follow()), (10.0, 100.0, false));
        assert!(!brush.get_tweaked());
        s.choose_tool(Kind::Erase);
        assert!(s.choose_tip(0) && s.choose_tip(1));
        show(&app, &mut s);
        assert_eq!((brush.get_spacing(), brush.get_flow(), brush.get_scatter()), (4.0, 40.0, 250.0));
        assert!(brush.get_tweaked());
    }
    press(centre("Back to preset"));
    assert_eq!(
        (brush.get_spacing(), brush.get_flow(), brush.get_follow(), brush.get_scatter(), brush.get_angle_jitter()),
        (25.0, 80.0, false, 0.0, 0.0),
        "Half's preset again"
    );
    assert!(!brush.get_tweaked());
    assert_eq!(studio.borrow().canvas.settings().dynamics, zyme_canvas::Dynamics::default());

    // Blur keeps its own (Round); Smudge takes none.
    studio.borrow_mut().choose_tool(Kind::Blur);
    show(&app, &mut studio.borrow_mut());
    assert_eq!(app.get_tip_name(), "Round");
    studio.borrow_mut().choose_tool(Kind::Smudge);
    show(&app, &mut studio.borrow_mut());
    assert!(!app.get_takes_tip());

    // Each brush that takes a tip strokes with it: half the dab only.
    for tool in [Kind::Blur, Kind::Noise, Kind::Erase] {
        let mut s = studio.borrow_mut();
        s.choose_tool(tool);
        assert!(s.choose_tip(1), "{tool:?} takes Half");
        s.canvas.settings_mut().size = 40.0;
        let before = flat(&mut s);
        let (x, y) = middle(&s);
        assert_eq!(s.press(x, y), Pressed::Started);
        assert!(s.canvas.release());
        let after = flat(&mut s);
        let (cx, cy) = (x as u32, y as u32);
        // An area, not one pixel: Noise takes a fresh seed each stroke, and
        // its grain at any one pixel can round to no change (#346).
        let mut white = (cx - 16..=cx - 4).flat_map(|px| (cy - 16..=cy + 16).map(move |py| (px, py)));
        assert!(
            white.any(|(px, py)| after.get_pixel(px, py) != before.get_pixel(px, py)),
            "{tool:?}: the white half works"
        );
        assert_eq!(after.get_pixel(cx + 8, cy), before.get_pixel(cx + 8, cy), "{tool:?}: the black half doesn't");
    }
    studio.borrow_mut().keep_brush();
    assert_eq!((half("manifest.json"), half("mask.png"), half("dynamics.json")), untouched, "Z never writes a brush");
    let _ = std::fs::remove_dir_all(&dir);
}

/// `zyme-z PICTURE` (#320): the first argument that isn't a flag is the
/// picture the desktop or Files opened Z on.
#[test]
fn a_picture_named_on_the_command_line() {
    let args = |list: &[&str]| list.iter().map(std::ffi::OsString::from).collect::<Vec<_>>().into_iter();
    assert_eq!(named_picture(args(&[])), None);
    assert_eq!(named_picture(args(&["--bench"])), None);
    assert_eq!(
        named_picture(args(&["/home/user/Desktop/a b.zyme"])),
        Some(PathBuf::from("/home/user/Desktop/a b.zyme"))
    );
    assert_eq!(named_picture(args(&["--bench", "x.zyme"])), Some(PathBuf::from("x.zyme")));
}

/// Copy and paste ([189]): Mod + C with nothing selected copies the
/// selected layer whole and Mod + V pastes an identical layer above it,
/// in place, selected, one undo step (twice gives two); with a marquee the
/// paste holds only its pixels, where they were; Mod + X copies, then
/// clears or deletes, one step; the keys sheet lists all three.
#[test]
fn copy_and_paste_make_layers_in_place() {
    let key = |studio: &mut Studio, text: &str| {
        let press = zyme_canvas::keys::KeyPress { text: text.into(), command: true, ..Default::default() };
        let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
        studio.key(action)
    };
    let count = |studio: &Studio| studio.canvas.piece.doc.layers.len();
    let mut studio = studio_with_a_layer();
    assert_eq!(key(&mut studio, "v"), Then::Show);
    assert_eq!(studio.status, "Nothing to paste: copy first.");
    assert_eq!(count(&studio), 1);
    // A layer with a mask, a blend, an opacity and an adjust of its own.
    assert_eq!(studio.key(Action::AddMask { hides: false }), Then::Show);
    {
        let layer = &mut studio.canvas.piece.doc.layers[0];
        layer.props.blend = Blend::Multiply;
        layer.props.opacity = 0.6;
        layer.props.adjust.hue = 40.0;
    }
    let source = studio.canvas.piece.doc.layers[0].clone();
    assert!(source.mask.is_some());

    assert_eq!(key(&mut studio, "c"), Then::Show);
    assert_eq!(studio.status, "Copied the layer.");
    assert_eq!(count(&studio), 1, "Copy adds nothing");
    assert_eq!(key(&mut studio, "v"), Then::Show);
    assert_eq!(studio.status, "Pasted a layer.");
    {
        let layers = &studio.canvas.piece.doc.layers;
        assert_eq!(layers.len(), 2);
        assert!(layers[1].pixels() == source.pixels(), "the same pixels");
        assert_eq!(layers[1].mask, source.mask, "the same mask");
        let props = zyme_format::LayerProps { name: "noisy copy".to_owned(), ..source.props.clone() };
        assert_eq!(layers[1].props, props, "in place, with its blend, opacity, adjust and lineage");
        assert_eq!(layers[0].props, source.props, "the source kept");
    }
    assert_eq!(studio.canvas.piece.selected(), [1], "the paste selected and current");
    assert_eq!(key(&mut studio, "v"), Then::Show, "twice");
    assert_eq!(count(&studio), 3);
    assert!(studio.canvas.piece.doc.layers[2].pixels() == source.pixels());
    assert_eq!(key(&mut studio, "z"), Then::Show);
    assert_eq!(count(&studio), 2, "undo takes one paste back");
    assert_eq!(key(&mut studio, "z"), Then::Show);
    assert_eq!(count(&studio), 1, "and the other");
    assert_eq!(studio.canvas.piece.doc.layers[0].props, source.props);

    // A marquee: the paste holds only its pixels, where they were.
    let rect = studio.canvas.piece.layer_rect();
    let (x0, y0) = (rect.x0 + 20, rect.y0 + 30);
    let (width, height) = studio.canvas.piece.size();
    let marquee = image::GrayImage::from_fn(width, height, |x, y| {
        let inside = (x as i32) >= x0 && (x as i32) < x0 + 50 && (y as i32) >= y0 && (y as i32) < y0 + 40;
        image::Luma([if inside { 255 } else { 0 }])
    });
    assert!(studio.canvas.select(marquee, Combine::Replace));
    assert_eq!(key(&mut studio, "c"), Then::Show);
    assert_eq!(studio.status, "Copied the selection.");
    assert_eq!(key(&mut studio, "v"), Then::Show);
    let (sx, sy) = ((x0 - rect.x0) as u32, (y0 - rect.y0) as u32);
    {
        let layers = &studio.canvas.piece.doc.layers;
        assert_eq!(layers.len(), 2);
        let pasted = &layers[1];
        assert_eq!(pasted.pixels().dimensions(), (50, 40), "only the marquee's pixels");
        assert_eq!((pasted.props.x, pasted.props.y), (x0, y0), "where they were");
        assert_eq!(pasted.pixels().get_pixel(0, 0), source.pixels().get_pixel(sx, sy));
        assert_eq!(pasted.pixels().get_pixel(49, 39), source.pixels().get_pixel(sx + 49, sy + 39));
        assert_eq!((pasted.props.blend, pasted.props.opacity), (Blend::Multiply, 0.6), "its blend and opacity");
    }
    assert_eq!(key(&mut studio, "z"), Then::Show);
    assert_eq!(count(&studio), 1, "one step");

    // Cut with the marquee: copied, then cleared from the layer, one step.
    assert_eq!(key(&mut studio, "x"), Then::Show);
    assert_eq!(studio.status, "Cut the selection.");
    assert_eq!(studio.canvas.piece.doc.layers[0].pixels().get_pixel(sx + 10, sy + 10)[3], 0, "cleared");
    assert_eq!(key(&mut studio, "z"), Then::Show);
    assert!(studio.canvas.piece.doc.layers[0].pixels() == source.pixels(), "one step back");
    assert_eq!(key(&mut studio, "v"), Then::Show);
    assert_eq!(studio.canvas.piece.doc.layers[1].pixels().dimensions(), (50, 40));

    // Cut with nothing selected: the layer goes, and comes back pasted.
    key(&mut studio, "d");
    assert_eq!(key(&mut studio, "x"), Then::Show);
    assert_eq!(studio.status, "Cut the layer.");
    assert_eq!(count(&studio), 1);
    assert_eq!(key(&mut studio, "v"), Then::Show);
    assert_eq!(count(&studio), 2);
    assert_eq!(studio.canvas.piece.doc.layers[1].pixels().dimensions(), (50, 40));

    let sheet = keys::sheet();
    for (letter, what) in [("C", "Copy"), ("X", "Cut"), ("V", "Paste")] {
        assert!(sheet.iter().any(|(k, w)| *k == format!("{MOD}+{letter}") && w.starts_with(what)), "{letter}");
    }
}

/// Edit ▸ Cut, Copy and Paste ([189]) are the keys' actions, and Paste is
/// greyed until something is copied.
#[test]
fn the_edit_menu_copies_and_pastes() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    assert_eq!(menus::item("edit.clipboard-copy"), Some(menus::Item::Key(Action::Copy)));
    assert_eq!(menus::item("edit.clipboard-cut"), Some(menus::Item::Key(Action::Cut)));
    assert_eq!(menus::item("edit.paste"), Some(menus::Item::Key(Action::Paste)));
    assert!(!app.get_can_paste(), "nothing copied");
    app.invoke_menu_chosen("edit.clipboard-copy".into());
    assert!(app.get_can_paste(), "something to paste");
    app.invoke_menu_chosen("edit.paste".into());
    assert_eq!(studio.borrow().canvas.piece.doc.layers.len(), 2);
}

/// A studio whose file clipboard ([250]) is a scratch folder's, holding a
/// cut of a red PNG and a text file, as Files on another workspace leaves
/// it. The picture's path, and the clipboard's file.
fn studio_with_a_copy_in_files(name: &str) -> (Studio, PathBuf, PathBuf, PathBuf) {
    use zyme_filing::clipboard::{self, Clip};
    let (_, dir) = scratch(name);
    let red = dir.join("red.png");
    RgbaImage::from_pixel(80, 40, image::Rgba([200, 0, 0, 255])).save(&red).expect("png");
    std::fs::write(dir.join("notes.txt"), "words").expect("text");
    let mut studio = studio_with_a_layer();
    studio.files = Clipboard::at(&dir.join("run"));
    let clip = Clip { paths: vec![dir.join("notes.txt"), red.clone()], how: zyme_filing::ops::Paste::Move };
    studio.files.write(&clip).expect("cut in Files");
    (studio, red, dir.join("run").join(clipboard::FILE), dir)
}

/// A PNG copied (here cut) in Files pastes as a new layer ([250]): Mod + V
/// at the view's centre, the canvas's right-click Paste where it was
/// right-clicked. The text file is skipped, the source and the clipboard
/// are untouched, and with no picture on it Paste has nothing to take.
#[test]
fn a_picture_copied_in_files_pastes_as_a_layer() {
    let (mut studio, red, _, dir) = studio_with_a_copy_in_files("paste-files");
    let press = zyme_canvas::keys::KeyPress { text: "v".into(), command: true, ..Default::default() };
    let action = keys::dispatch(&press, studio.context(false, false, false)).expect("taken");
    let centre = studio.canvas.drop_point(450.0, 400.0);
    assert_eq!(studio.key(action), Then::Paste(vec![red.clone()], centre), "at the view's centre");

    let (pictures, skipped) = piece::read_dropped(std::slice::from_ref(&red), studio.canvas.piece.size());
    assert!(studio.landed(pictures, skipped, centre, "pasted"));
    let layers = &studio.canvas.piece.doc.layers;
    assert_eq!(layers.len(), 2);
    assert_eq!(layers[1].props.name, "red");
    assert_eq!(layers[1].pixels().get_pixel(0, 0), &image::Rgba([200, 0, 0, 255]));
    assert!(red.exists(), "a cut in Files is still a copy here");
    assert_eq!(studio.files.pictures(), std::slice::from_ref(&red), "and stays on the clipboard");

    // The canvas's right-click: where it was clicked.
    studio.menu_point = (120.0, 90.0);
    let here = studio.canvas.drop_point(120.0, 90.0);
    assert_ne!(here, centre);
    assert_eq!(studio.menu("edit.paste-here"), Then::Paste(vec![red.clone()], here));

    // Only a text file copied: nothing to paste.
    let clip = zyme_filing::clipboard::Clip { paths: vec![dir.join("notes.txt")], how: zyme_filing::ops::Paste::Copy };
    studio.files.write(&clip).expect("copy");
    assert!(studio.paste_check(), "Paste greys");
    assert_eq!(studio.key(Action::Paste), Then::Show);
    assert_eq!(studio.status, "Nothing to paste: copy first.");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Mod + V pastes whichever was copied last ([250]): Z's layers or the
/// picture copied in Files, by Z's copy's time against the clipboard
/// file's.
#[test]
fn paste_takes_whichever_was_copied_last() {
    let (mut studio, red, file, dir) = studio_with_a_copy_in_files("newest");
    let stamp = |when: SystemTime| {
        std::fs::File::options().write(true).open(&file).expect("clipboard").set_modified(when).expect("time");
    };
    assert_eq!(studio.key(Action::Copy), Then::Show);
    let copied = studio.copied_at.expect("Z's copy has a time");

    // Files' copy came before Z's: Z's layer pastes.
    stamp(copied - Duration::from_secs(5));
    assert_eq!(studio.key(Action::Paste), Then::Show);
    assert_eq!(studio.status, "Pasted a layer.");
    assert_eq!(studio.canvas.piece.doc.layers.len(), 2);

    // Files' copy came after: its picture.
    stamp(copied + Duration::from_secs(5));
    assert!(matches!(studio.key(Action::Paste), Then::Paste(paths, _) if paths == [red.clone()]));
    assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "nothing of Z's pasted");

    // Z copies again: its layers are the newest.
    std::thread::sleep(Duration::from_millis(10));
    stamp(SystemTime::now());
    std::thread::sleep(Duration::from_millis(10));
    assert_eq!(studio.key(Action::Copy), Then::Show);
    assert_eq!(studio.key(Action::Paste), Then::Show);
    assert_eq!(studio.canvas.piece.doc.layers.len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

/// In the window, a menu opening reads the file clipboard ([250]): Paste
/// is on while a picture copied in Files is there, and the canvas's
/// right-click keeps its point for its Paste.
#[test]
fn the_menus_grey_paste_by_the_file_clipboard() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let (studio, _, file, dir) = studio_with_a_copy_in_files("menus");
    let studio = Rc::new(RefCell::new(studio));
    wire_menus(&app, &studio);
    show(&app, &mut studio.borrow_mut());
    assert!(!app.get_can_paste(), "not read yet");
    app.invoke_paste_check();
    assert!(app.get_can_paste(), "a picture copied in Files");
    app.invoke_canvas_pointed(30.0, 40.0);
    assert_eq!(studio.borrow().menu_point, (30.0, 40.0));
    std::fs::remove_file(&file).expect("cleared");
    app.invoke_paste_check();
    assert!(!app.get_can_paste(), "nothing to paste");
    let _ = std::fs::remove_dir_all(&dir);
}

/// [265]: every slot the bar can show, the mask Brush among them, has its
/// own page in `docs/z/`, named as the tool is on screen ([470]): Gwarp's
/// is `z/gwarp`, though `z.json` still stores it as `warp`.
#[test]
fn every_tool_has_its_documentation_entry() {
    let slots = toolbar::default_order();
    assert!(slots.contains(&Slot::Tool(Kind::Brush)) && slots.contains(&Slot::Select));
    for slot in slots {
        let entry = slot.docs();
        assert!(entry.starts_with("z/"), "{entry}");
        assert!(zyme_app::docs::exists(&entry), "{} has no page at {entry}", slot.name());
    }
    assert_eq!(Slot::Select.docs(), "z/select", "one page for every kind");
    for (tool, page, stored) in
        [(Kind::Warp, "z/gwarp", "warp"), (Kind::Smudge, "z/smieer", "smudge"), (Kind::Noise, "z/dust", "noise")]
    {
        assert_eq!(Slot::Tool(tool).docs(), page);
        assert_eq!(tools::from_id(stored), Some(tool), "{stored} still reads");
    }
}

/// [265] in the window: a right-click on a tile offers Show documentation
/// alone, which asks for that tool's entry and closes; Select's tile asks
/// for `z/select` and its left click still takes up the kind last used.
#[test]
fn a_tools_right_click_shows_its_documentation() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::{PointerEventButton, WindowEvent};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1600.0, 1000.0));
    let studio = Rc::new(RefCell::new(studio_with_a_layer()));
    wire_tools(&app, &studio);
    let asked = Rc::new(RefCell::new(Vec::<String>::new()));
    {
        let asked = Rc::clone(&asked);
        app.on_show_docs(move |entry| asked.borrow_mut().push(entry.to_string()));
    }
    show(&app, &mut studio.borrow_mut());
    let middle = |found: ElementHandle| {
        let (at, size) = (found.absolute_position(), found.size());
        LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
    };
    let shown = |label: &str| {
        ElementHandle::find_by_accessible_label(&app, label).find(|element| element.size().width > 0.0).map(middle)
    };
    // A tile, apart from anything else of the same name.
    let centre = |label: &str| {
        ElementHandle::find_by_accessible_label(&app, label)
            .find(|element| element.size().height == 56.0)
            .map(middle)
            .unwrap_or_else(|| panic!("the {label} tile shows"))
    };
    let press = |position: LogicalPosition, button: PointerEventButton| {
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        slint::platform::update_timers_and_animations();
    };

    assert!(shown("Show documentation").is_none(), "closed at first");
    for (tile, entry) in [("Blur", "z/blur"), ("Gwarp", "z/gwarp"), ("Select tool", "z/select"), ("Shape", "z/shape")] {
        press(centre(tile), PointerEventButton::Right);
        press(shown("Show documentation").unwrap_or_else(|| panic!("offered on {tile}")), PointerEventButton::Left);
        assert_eq!(asked.borrow().last().map(String::as_str), Some(entry), "{tile}");
        assert!(shown("Show documentation").is_none(), "choosing closes it");
    }
    assert_eq!(studio.borrow().canvas.tool(), Kind::Move, "a right-click picks no tool");

    // Esc closes it, asking nothing.
    press(centre("Dust"), PointerEventButton::Right);
    assert!(shown("Show documentation").is_some());
    app.window().dispatch_event(WindowEvent::KeyPressed { text: char::from(slint::platform::Key::Escape).into() });
    assert!(shown("Show documentation").is_none());
    assert_eq!(asked.borrow().len(), 4);

    // Select's left click is as it was.
    press(centre("Select tool"), PointerEventButton::Left);
    assert_eq!(studio.borrow().member(), Some(Member::Quick));
}

/// The window stops at its minimum size and nothing is cut off there
/// (`core/app-feel.md` §3.15): with every tool's options bar, with the
/// selection's actions at its end, with more layers than the panel holds
/// and with none.
#[test]
fn nothing_is_cut_off_at_the_minimum_size() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let mut studio = studio_with_a_layer();
    show(&app, &mut studio);
    zyme_app::testing::assert_fits_at_minimum(&app);
    for tool in tools::ALL {
        if !studio.choose_tool(tool) {
            continue;
        }
        show(&app, &mut studio);
        zyme_app::testing::assert_fits_at_minimum(&app);
    }
    // The mask Brush is in hand only on a layer's mask: its bar has the
    // greys, Hardness and the hint on top of the brush's.
    studio.menu("layer.add-hiding-mask");
    assert!(studio.canvas.piece.on_mask(), "the mask targeted");
    assert_eq!(studio.canvas.tool(), Kind::Brush, "the Brush in hand");
    show(&app, &mut studio);
    zyme_app::testing::assert_fits_at_minimum(&app);
    assert!(studio.choose_tool(Kind::Move));
    show(&app, &mut studio);
    // A selection puts its actions at the end of the bar.
    app.set_has_selection(true);
    zyme_app::testing::assert_fits_at_minimum(&app);
    app.set_has_selection(false);
    // The right panel's states: more layers than it holds, then none.
    for name in 0..12 {
        let pixels = RgbaImage::from_pixel(8, 8, image::Rgba([1, 2, 3, 255]));
        studio.canvas.piece.place(format!("layer {name}"), pixels, String::new());
    }
    show(&app, &mut studio);
    zyme_app::testing::assert_fits_at_minimum(&app);
    let mut empty = bare(None, Remembered::open(None));
    show(&app, &mut empty);
    zyme_app::testing::assert_fits_at_minimum(&app);
}

/// The status rail ([337]) says the tool in hand, the canvas's size, the
/// zoom and the layers, with unsaved or saved on the right; what the last
/// thing done said takes their place until something else is done.
#[test]
fn the_status_rail_says_the_tool_size_zoom_and_layers() {
    use i_slint_backend_testing::ElementHandle;
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
    zyme_app::title_bar::show(&app, true);
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    let shows =
        |label: &str| ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0);
    let mut empty = bare(None, Remembered::open(None));
    show(&app, &mut empty);
    assert!(shows("MOVE"), "no picture: the tool alone");
    assert!(!shows("UNSAVED") && !shows("SAVED"), "and nothing to save");

    let mut studio = studio_with_a_layer();
    show(&app, &mut studio);
    let zoom = (app.global::<CanvasState>().get_zoom() * 100.0).round();
    let size = size::label(studio.canvas.piece.size());
    assert!(shows(&format!("MOVE · {size} · {zoom}% · 1 LAYER")), "the tool, size, zoom and layers");
    assert!(shows("UNSAVED"));

    studio.status = "Nothing is selected.".to_owned();
    show(&app, &mut studio);
    assert!(shows("NOTHING IS SELECTED."), "what the last thing done said, in their place");
    studio.status.clear();
    studio.canvas.piece.unsaved = false;
    studio.canvas.piece.saved_to = Some(PathBuf::from("noisy.zyme"));
    show(&app, &mut studio);
    assert!(shows("SAVED") && !shows("UNSAVED"));
}

/// Under Tight bevel the status rail shows the hint for what the pointer is
/// on ([488]), its hover name, in place of the state; off it, the state
/// comes back. The floating label still shows it.
#[test]
fn the_status_rail_shows_the_hover_hint() {
    use i_slint_backend_testing::ElementHandle;
    use slint::LogicalPosition;
    use slint::platform::WindowEvent;
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
    zyme_app::title_bar::show(&app, true);
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    let mut studio = studio_with_a_layer();
    show(&app, &mut studio);
    let found = |label: &str| {
        ElementHandle::find_by_accessible_label(&app, label)
            .filter(|element| element.size().width > 0.0)
            .collect::<Vec<_>>()
    };
    let hint = tools::hint(Kind::Blur);
    let blur = ElementHandle::find_by_accessible_label(&app, "Blur")
        .find(|element| element.size().width > 0.0 && element.absolute_position().x < 40.0)
        .expect("the Blur tool key");
    let (at, size) = (blur.absolute_position(), blur.size());
    let point = |position| {
        app.window().dispatch_event(WindowEvent::PointerMoved { position });
        slint::platform::update_timers_and_animations();
    };
    point(LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0));
    let rail = found(&hint.to_uppercase());
    assert_eq!(rail.len(), 1, "the hint in the rail, in caps");
    assert!(rail[0].absolute_position().y > 860.0, "at the window's foot");
    assert!(!found(&hint).is_empty(), "and the floating label as before");
    assert!(found("UNSAVED").len() == 1, "the place stays");

    point(LogicalPosition::new(640.0, 440.0));
    assert!(found(&hint.to_uppercase()).is_empty(), "off it, no hint");
    let zoom = (app.global::<CanvasState>().get_zoom() * 100.0).round();
    let size = size::label(studio.canvas.piece.size());
    assert!(!found(&format!("MOVE · {size} · {zoom}% · 1 LAYER")).is_empty(), "the state comes back");
}

/// The tool bar follows the look while Z is open ([354]): under Original
/// each tool is a 56px tile with its key large and its name under it, in a
/// 72px column; under Tight bevel a 24 × 22 key holding its Pebble icon
/// ([338]), in a 40px column; and back.
#[test]
fn the_tool_bar_follows_the_look_while_open() {
    use i_slint_backend_testing::ElementHandle;
    use zyme_app::look::{self, Look};
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1280.0, 880.0));
    let mut studio = studio_with_a_layer();
    show(&app, &mut studio);
    let tile = || {
        let found = ElementHandle::find_by_accessible_label(&app, "Blur")
            .find(|element| element.size().width > 0.0 && element.absolute_position().x < 40.0)
            .expect("the Blur tool");
        (found.size().width, found.size().height)
    };
    // The tool's name as text under its key: Original's tile alone has one.
    let named = || ElementHandle::find_by_accessible_label(&app, "Blur").count();
    assert_eq!(tile(), (56.0, 56.0), "Original: the tile across its column");
    let original_names = named();
    look::show(&app, Look::TightBevel);
    assert_eq!(tile(), (24.0, 22.0), "Tight bevel: the tool key");
    assert!(named() < original_names, "no name under the key, its icon instead");
    look::show(&app, Look::Original);
    assert_eq!(tile(), (56.0, 56.0), "and back");
    assert_eq!(named(), original_names);
}

/// Renders the window on Qt in each look ([354]), to compare Original with
/// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
/// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-z -- --ignored the_window_rendered_in_each_look`.
#[test]
#[ignore = "renders on Qt, by hand"]
fn the_window_rendered_in_each_look() {
    if std::env::var("ZYME_LOOK_SHOT").is_err() {
        return;
    }
    zyme_app::init("zyme-z").expect("Qt");
    let app = App::new().expect("window");
    app.window().set_size(slint::LogicalSize::new(1280.0, 800.0));
    let mut studio = studio_with_a_layer();
    show(&app, &mut studio);
    zyme_app::testing::render_each_look(&app, "z");
    app.set_keys_open(true);
    zyme_app::testing::render_each_look(&app, "z-keys");
}

/// Deeper ([469]) on a three-layer document: its frame laid upright in the
/// canvas's proportions, Enter committing it; the answer is one layer the
/// canvas's size whose content is the framed region enlarged (the model's
/// stand-in enlarges by nearest neighbour), and one undo brings back the
/// three layers bit for bit.
#[test]
fn deeper_upscales_the_frame_in_place_and_undoes_in_one_step() {
    use zyme_canvas::shapes::Frame;
    let mut studio = bare(None, Remembered::open(None));
    studio.upscaler = deeper::tests::nearest;
    assert!(studio.canvas.resize_canvas((80, 100), Anchor::CENTRE));
    studio.canvas.camera.set_view(900.0, 800.0);
    let mut rng = fastrand_rng();
    let mut noise =
        |width, height, alpha: u8| RgbaImage::from_fn(width, height, |_, _| image::Rgba([rng(), rng(), rng(), alpha]));
    let (bottom, middle, top) = (noise(80, 100, 255), noise(60, 70, 140), noise(20, 30, 255));
    studio.canvas.piece.place("bottom".to_owned(), bottom, "bottom.png".to_owned());
    studio.canvas.piece.place("middle".to_owned(), middle, "middle.png".to_owned());
    studio.canvas.piece.place("top".to_owned(), top, "top.png".to_owned());
    studio.canvas.piece.doc.layers[1].props.blend = Blend::Multiply;
    assert_eq!(studio.canvas.piece.doc.layers.len(), 3);
    let before = studio.canvas.piece.doc.clone();
    let flat = zyme_format::flatten(&before);

    // Image ▸ Deeper lays the frame: 70% each way, centred, upright.
    assert_eq!(studio.menu("image.deeper"), Then::Show);
    assert!(studio.canvas.framed());
    assert_eq!(studio.canvas.tool(), Kind::Shape);
    assert_eq!(studio.canvas.nodes().len(), 4, "corners only: no knob");
    let laid = studio.canvas.placement().expect("laid").frame;
    assert_eq!((laid.centre, laid.angle), ((40.0, 50.0), 0.0));
    // Esc drops it, and nothing changed.
    let escape = zyme_canvas::keys::KeyPress {
        text: char::from(slint::platform::Key::Escape).to_string(),
        ..Default::default()
    };
    let action = keys::dispatch(&escape, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(action), Then::Show);
    assert!(!studio.canvas.framed());
    assert_eq!(studio.canvas.piece.doc, before);

    // Laid again, at its least, a quarter of the canvas, from (12, 15):
    // Enter commits it.
    assert_eq!(studio.menu("image.deeper"), Then::Show);
    studio.canvas.lift_frame();
    let frame = Frame { centre: (22.0, 27.5), size: (20.0, 25.0), angle: 0.0 };
    let size = studio.canvas.piece.size();
    studio.canvas.lay_frame_with(deeper::stencil(), frame, deeper::framing(size));
    let enter = zyme_canvas::keys::KeyPress {
        text: char::from(slint::platform::Key::Return).to_string(),
        ..Default::default()
    };
    let action = keys::dispatch(&enter, studio.context(false, false, false)).expect("taken");
    assert_eq!(studio.key(action), Then::Deepen);
    let job = studio.deeper_commit().expect("a job");
    assert!(!studio.canvas.framed(), "the frame is lifted");
    assert!(studio.status.starts_with("Deeper: upscaling 20 × 25 to 80 × 100"), "{}", studio.status);
    assert!(keys::dispatch(&escape, studio.context(false, false, false)) == Some(Action::DeeperCancel));
    assert!(studio.deeper_done(job.run()));

    let doc = &studio.canvas.piece.doc;
    assert_eq!((doc.width, doc.height, doc.layers.len()), (80, 100, 1));
    let layer = &doc.layers[0];
    assert_eq!(layer.props.name, "Deeper");
    assert_eq!(layer.props.derived_from.as_deref(), Some("Deeper"));
    assert_eq!(layer.pixels().dimensions(), (80, 100));
    let enlarged = RgbaImage::from_fn(80, 100, |x, y| *flat.get_pixel(12 + x / 4, 15 + y / 4));
    assert!(*layer.pixels() == enlarged, "the framed region, enlarged");
    assert!(studio.status.starts_with("Deeper: the frame upscaled"), "{}", studio.status);

    // One undo step brings the three layers back, bit for bit.
    assert!(studio.canvas.key(CanvasKey::Undo));
    assert_eq!(studio.canvas.piece.doc, before);
}

/// Deeper cancelled while it works leaves the document as it was, its
/// answer dropped; without the model the crop is enlarged plainly and the
/// status line says so.
#[test]
fn deeper_cancels_and_stands_without_the_model() {
    let mut studio = studio_with_a_layer();
    studio.upscaler = deeper::tests::nearest;
    let before = studio.canvas.piece.doc.clone();
    assert!(studio.deeper());
    let job = studio.deeper_commit().expect("a job");
    assert!(!studio.deeper(), "one at a time");
    assert!(studio.deeper_cancel());
    assert!(studio.status.starts_with("Deeper cancelled"));
    assert!(!studio.deeper_done(job.run()));
    assert_eq!(studio.canvas.piece.doc, before, "untouched");

    studio.upscaler = deeper::tests::missing;
    assert!(studio.deeper());
    let job = studio.deeper_commit().expect("a job");
    assert!(studio.deeper_done(job.run()));
    assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
    assert!(studio.status.starts_with("Deeper enlarged the frame plainly"), "{}", studio.status);
    assert!(studio.status.contains("isn't installed"), "{}", studio.status);

    // With nothing to work on, it says so.
    let mut empty = bare(None, Remembered::open(None));
    assert!(!empty.deeper());
    assert_eq!(empty.status, "Import or open a picture first.");
}

/// File ▸ Open recent ([484]): a save puts the piece at the top of the
/// one list Z and Promise share, an entry opens it, a piece gone drops out
/// as the menu bar opens, and Clear list empties it, greying the item.
#[test]
fn open_recent_lists_the_pieces_saved_and_opens_them() {
    i_slint_backend_testing::init_no_event_loop();
    let app = App::new().expect("window");
    let (config, dir) = scratch("recent");
    let (io, _) = config.join(SLUG, true);
    let mut studio = bare(Some(io), Remembered::open(None));
    let fill = RgbaImage::from_pixel(8, 8, image::Rgba([255, 0, 0, 255]));
    studio.land(&chosen(dir.join("red.png")), Ok(fill));
    let studio = Rc::new(RefCell::new(studio));
    wire_menus(&app, &studio);
    app.invoke_recent_check();
    assert_eq!(app.get_recent_items().row_count(), 0, "nothing yet: the item greys");

    let (first, second) = (dir.join("first.zyme"), dir.join("second.zyme"));
    for path in [&first, &second] {
        let mut s = studio.borrow_mut();
        let result = s.canvas.piece.save(Some(path));
        assert!(finish_save(&app, &mut s, result), "saved");
    }
    let labels: Vec<String> = app.get_recent_items().iter().map(|item| item.label.to_string()).collect();
    assert_eq!(labels, ["second.zyme", "first.zyme", "", "Clear list"], "newest first, then Clear list");
    let shared = zyme_io::recent::Recent::open(zyme_io::recent::Recent::shared(config.file()));
    assert_eq!(shared.files(), [second.clone(), first.clone()], "in the file Promise reads");

    // An entry opens the piece, as Open image… would.
    assert_eq!(studio.borrow_mut().menu("file.recent.1"), Then::OpenRecent(first.clone()));

    // A piece gone drops out as the menu bar opens.
    std::fs::remove_dir_all(&second).expect("gone");
    app.invoke_recent_check();
    let ids: Vec<String> = app.get_recent_items().iter().map(|item| item.id.to_string()).collect();
    assert_eq!(ids, ["file.recent.0", "", "file.recent-clear"]);
    assert_eq!(shared.files(), [first], "and out of the file");

    let then = studio.borrow_mut().menu("file.recent-clear");
    assert_eq!(then, Then::ShowRecent);
    follow(&app, &studio, then);
    assert_eq!(app.get_recent_items().row_count(), 0, "cleared");
    assert!(shared.files().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
