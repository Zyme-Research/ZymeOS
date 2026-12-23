use super::*;
use crate::camera::NavKey;
use crate::outline::Shape;
use crate::piece;
use crate::reveal;
use zyme_format::Blend;

/// The blend modes Promise's panel offers, for a stack in each.
const BLENDS: [Blend; 5] = [Blend::Normal, Blend::Multiply, Blend::Screen, Blend::Darken, Blend::Lighten];

/// A budget that never runs out and counts what's spent.
#[derive(Default)]
struct Counted {
    spent: [u32; Kind::ALL.len()],
}

impl Counted {
    fn spent(&self, kind: Kind) -> u32 {
        self.spent[kind as usize]
    }
}

impl Budget<Kind> for Counted {
    fn can_use(&self, _: Kind) -> bool {
        true
    }

    fn spend(&mut self, kind: Kind) {
        self.spent[kind as usize] += 1;
    }
}

type Studio = Canvas<Kind, Counted>;

/// The size most of these tests work at, Promise's: 4:5. The tests of
/// any size (`sized`) run at others too.
const SIZE: (u32, u32) = (1600, 2000);

/// Every kind as a tool, Move in hand, nothing spent.
fn new_studio() -> Studio {
    Canvas::new(&Kind::ALL, Counted::default(), SIZE)
}

fn name(kind: Kind) -> String {
    format!("{kind:?}")
}

fn studio_with_a_layer() -> Studio {
    let mut studio = new_studio();
    studio.piece.place(
        "test".to_owned(),
        RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
        "test.png".to_owned(),
    );
    studio
}

fn stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32)) {
    studio.press(from.0, from.1);
    studio.drag((from.0 + to.0) / 2.0, (from.1 + to.1) / 2.0);
    studio.drag(to.0, to.1);
    studio.release();
}

#[test]
fn several_moves_between_frames_flatten_once() {
    for tool in [Kind::Move, Kind::Erase, Kind::Warp] {
        let mut studio = studio_with_a_layer();
        studio.tool = tool;
        // Warp grabs its corner node; Move and Erase work from there too.
        let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
        studio.press(x, y);
        assert!(studio.stroke.is_some(), "{}", name(tool));
        studio.frame();
        let asked = (1..=5).filter(|&i| studio.moved(x + 10.0 * i as f32, y)).count();
        assert_eq!(asked, 1, "{}: one frame asked for", name(tool));
        assert!(studio.frame().is_some(), "{}: the frame draws", name(tool));
        assert!(studio.frame().is_none(), "{}: and nothing is left over", name(tool));
        assert!(studio.moved(x + 60.0, y), "{}: the next move asks again", name(tool));
    }
    // Only the last position is drawn, and the layer is there.
    let mut studio = studio_with_a_layer();
    let x = studio.piece.layer().map(|layer| layer.props.x);
    studio.press(800.0, 1000.0);
    (1..=5).for_each(|i| _ = studio.moved(800.0 + 10.0 * i as f32, 1000.0));
    assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
}

/// Five noisy layers, partly transparent, in every blend mode from the
/// bottom up, so non-`Normal` modes lie above whichever layer is worked.
fn studio_with_a_stack() -> Studio {
    let mut studio = new_studio();
    let mut rng = fastrand::Rng::with_seed(53);
    for (i, blend) in BLENDS.into_iter().enumerate() {
        let pixels = RgbaImage::from_fn(240, 200, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
        studio.piece.place(format!("l{i}"), pixels, "test.png".to_owned());
        let layer = studio.piece.layer_mut().expect("placed");
        layer.props.x += 37 * i as i32 - 70;
        layer.props.y += 23 * i as i32 - 40;
        layer.props.blend = blend;
        layer.props.opacity = [1.0, 0.8, 0.6, 1.0, 0.45][i];
    }
    studio.piece.redraw();
    studio
}

/// A layer's hue, saturation and lightness ([122]) show in every frame
/// as the whole flatten does, while a gesture works on that layer or
/// on another, under it or over it; the adjusted pixels are kept for
/// the layers a gesture isn't changing, and made again once it's over.
#[test]
fn frames_show_each_layer_through_its_hsl() {
    for current in [0, 2, 4] {
        for tool in [Kind::Noise, Kind::Erase, Kind::Smudge, Kind::Move, Kind::Warp] {
            let mut studio = studio_with_a_stack();
            for (index, hue) in [(1, 120.0), (2, -60.0), (4, 30.0)] {
                studio.piece.doc.layers[index].props.adjust =
                    zyme_format::Adjust { hue, saturation: -30.0, lightness: 15.0, brightness: 20.0, contrast: -10.0 };
            }
            studio.piece.touch(studio.piece.bounds());
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "shown through it");
            studio.piece.choose(current);
            studio.tool = tool;
            let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
            studio.press(x, y);
            for i in 1..=3 {
                studio.moved(x + 15.0 * i as f32, y + 9.0 * i as f32);
                studio.frame();
                let whole = zyme_format::flatten(&studio.piece.doc);
                assert!(*studio.piece.flat() == whole, "{} on {current}: frame {i}", name(tool));
            }
            studio.release();
            studio.piece.touch(studio.piece.bounds());
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "after {}", name(tool));
        }
    }
}

/// While a gesture holds the layers below flat, every frame is the same,
/// byte for byte, as flattening the whole stack, on the bottom, a middle
/// and the top layer and for every tool; and the hold ends with the
/// gesture, or when the stack changes during it.
#[test]
fn frames_from_the_layers_below_are_the_whole_flatten() {
    for current in [0, 2, BLENDS.len() - 1] {
        // The selection tools never touch the piece.
        for tool in Kind::ALL.into_iter().filter(|tool| !tool.makes_selection()) {
            let mut studio = studio_with_a_stack();
            studio.piece.choose(current);
            studio.tool = tool;
            // The Brush paints a mask, so it needs one ([153]).
            if tool == Kind::Brush {
                assert!(studio.piece.add_mask(None, false) && studio.piece.target_mask(true));
            }
            // Warp grabs its corner node; the others work from there too.
            let (x, y) = studio.piece.layer().map_or((0.0, 0.0), |layer| (layer.props.x as f32, layer.props.y as f32));
            studio.press(x, y);
            assert!(studio.piece.holds_below(), "{} on {current}", name(tool));
            let mut drawn = 0;
            for i in 1..=4 {
                studio.moved(x + 15.0 * i as f32, y + 9.0 * i as f32);
                // A brush stamps only every so far, so a frame may find nothing.
                drawn += usize::from(studio.frame().is_some());
                let whole = zyme_format::flatten(&studio.piece.doc);
                assert!(*studio.piece.flat() == whole, "{} on {current}: frame {i} is the whole flatten", name(tool));
            }
            assert!(drawn > 0, "{} on {current}: the gesture drew", name(tool));
            studio.release();
            assert!(!studio.piece.holds_below(), "{} on {current}: released", name(tool));
        }
    }
    // The stack changing mid-gesture drops the hold, and frames go on
    // flattening every layer.
    let mut studio = studio_with_a_stack();
    studio.piece.choose(1);
    studio.press(800.0, 1000.0);
    studio.piece.set_blend(Blend::Lighten);
    assert!(!studio.piece.holds_below());
    studio.moved(830.0, 1010.0);
    studio.frame();
    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
    studio.release();
    studio.press(800.0, 1000.0);
    studio.piece.place(
        "new".to_owned(),
        RgbaImage::from_pixel(50, 50, image::Rgba([1, 2, 3, 200])),
        "n.png".to_owned(),
    );
    assert!(!studio.piece.holds_below(), "an import lands");
    studio.release();
    studio.press(800.0, 1000.0);
    studio.piece.choose(0);
    assert!(!studio.piece.holds_below(), "another layer is chosen");
}

/// [452]: an app's held view (`Piece::hold_view`, Deck's Gwarp and
/// sliders) shows a filter, an opacity or a picture standing in the
/// current layer without flattening, and once let go the piece is the
/// whole flatten, as if it had never been held; a gesture ends it.
#[test]
fn a_held_view_waits_and_lands_as_the_whole_flatten() {
    let filter = zyme_format::Filter { hue_rotate: 90.0, saturate: 150.0, ..zyme_format::Filter::NONE };
    let mut studio = studio_with_a_stack();
    studio.piece.choose(2);
    assert!(studio.piece.hold_view());
    let flat = studio.piece.flat().clone();
    assert!(studio.piece.filter_layer(filter) && studio.piece.adjust_opacity(0.5));
    assert!(studio.piece.overlaid(), "still held through its looks");
    assert!(studio.redraw().is_some(), "the view shows them");
    assert!(*studio.piece.flat() == flat, "nothing flattened while held");
    let rect = studio.piece.layer_rect();
    assert!(studio.piece.stand_view(RgbaImage::from_pixel(30, 25, image::Rgba([200, 10, 10, 255])), rect));
    assert!(studio.redraw().is_some());
    assert!(studio.piece.let_go_view() && !studio.piece.overlaid());
    assert!(!studio.piece.let_go_view(), "once");
    studio.redraw();
    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "landed");

    // A gesture ends it.
    assert!(studio.piece.hold_view());
    studio.tool = Kind::Noise;
    let (x, y) = (studio.piece.layer_rect().x0 as f32 + 20.0, studio.piece.layer_rect().y0 as f32 + 20.0);
    studio.press(x, y);
    assert!(!studio.piece.let_go_view(), "the press let it go");
    studio.release();
    studio.redraw();
    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));

    assert!(!studio.piece.stand_view(RgbaImage::new(1, 1), rect), "nothing stands unheld");
}

/// `tool` in hand at `size` canvas pixels, whatever the zoom.
fn brush(studio: &mut Studio, tool: Kind, size: f32) {
    studio.tool = tool;
    studio.settings[tool as usize].size = size * studio.camera.zoom();
}

/// A stroke from `from` to `to` in canvas pixels, in `steps` moves.
fn drag_stroke(studio: &mut Studio, from: (f32, f32), to: (f32, f32), steps: u32) {
    studio.press(from.0, from.1);
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        studio.drag(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t);
    }
    studio.release();
}

/// The current layer's alpha at (`x`, `y`) on the canvas; 0 off it.
fn alpha_at(studio: &Studio, x: i32, y: i32) -> u8 {
    let Some(layer) = studio.piece.layer() else { return 0 };
    let (lx, ly) = (x - layer.props.x, y - layer.props.y);
    let pixels = layer.pixels();
    if lx < 0 || ly < 0 || lx >= pixels.width() as i32 || ly >= pixels.height() as i32 {
        return 0;
    }
    pixels.get_pixel(lx as u32, ly as u32)[3]
}

/// Smudge carries colour past the layer's edge, into what was empty, and
/// the layer is trimmed to what it covered and what the stroke left.
#[test]
fn a_smudge_reaches_past_the_layer() {
    // The layer covers 700..900 × 900..1100.
    let mut studio = studio_with_a_layer();
    let at = studio.piece.layer_rect();
    brush(&mut studio, Kind::Smudge, 40.0);
    drag_stroke(&mut studio, (860.0, 1000.0), (980.0, 1000.0), 30);
    let past = (901..1000).filter(|&x| alpha_at(&studio, x, 1000) > 0).count();
    assert!(past > 20, "{past} pixels carried past the edge");
    // The stroke stayed within the layer's rows and right of its left
    // edge, so only the right edge moves, to about where it ended.
    let now = studio.piece.layer_rect();
    assert_eq!((now.x0, now.y0, now.y1), (at.x0, at.y0, at.y1), "trimmed: {now:?}");
    assert!(now.x1 > 960 && now.x1 <= 1002, "trimmed to the stroke: {now:?}");
    assert_eq!(studio.budget.spent(Kind::Smudge), 1, "one stroke, one use");
}

/// Blur spreads an opaque layer's edge out into the margin around it.
#[test]
fn a_blur_spreads_the_edge_out() {
    let mut studio = studio_with_a_layer();
    brush(&mut studio, Kind::Blur, 60.0);
    drag_stroke(&mut studio, (900.0, 960.0), (900.0, 1040.0), 10);
    let just_outside = alpha_at(&studio, 903, 1000);
    assert!(just_outside > 0 && just_outside < 255, "alpha {just_outside} just past the edge");
    assert!(studio.piece.layer_rect().x1 > 903);
}

/// A stroke that stays inside the layer leaves it its size and place,
/// and so does Noise or Erase going past it; on a layer hanging off the
/// canvas too, which keeps its part off it.
#[test]
fn a_layer_keeps_its_bounds_unless_a_stroke_leaves_it() {
    for tool in Kind::ALL.into_iter().filter(|tool| tool.is_brush()) {
        for hanging in [false, true] {
            let mut studio = studio_with_a_layer();
            if hanging && let Some(layer) = studio.piece.layer_mut() {
                (layer.props.x, layer.props.y) = (-120, 1900);
            }
            let at = studio.piece.layer_rect();
            let (cx, cy) = ((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
            brush(&mut studio, tool, 20.0);
            drag_stroke(&mut studio, (cx - 30.0, cy), (cx + 30.0, cy + 20.0), 12);
            let name = name(tool);
            assert_eq!(studio.piece.layer_rect(), at, "{name} inside, hanging {hanging}");
            assert_eq!(studio.piece.layer().map(|layer| layer.pixels().dimensions()), Some((200, 200)));
            if !tool.reaches_the_canvas() {
                drag_stroke(&mut studio, (cx, cy), (cx + 300.0, cy + 260.0), 20);
                assert_eq!(studio.piece.layer_rect(), at, "{name} past the edge, hanging {hanging}");
            }
        }
    }
}

/// Through a stroke that grows the layer and the trim at its release,
/// what's on the canvas is the saved piece's flatten, and a layer that
/// hangs off shows past the edge at its own place and size.
#[test]
fn growing_and_trimming_show_what_is_saved() {
    for current in [0, 2] {
        for tool in [Kind::Smudge, Kind::Blur] {
            let mut studio = studio_with_a_stack();
            studio.piece.choose(current);
            if let Some(layer) = studio.piece.layer_mut() {
                layer.props.x = -60;
            }
            studio.piece.touch(Rect::sized(0, 0, SIZE.0, SIZE.1));
            studio.piece.redraw();
            brush(&mut studio, tool, 50.0);
            let at = studio.piece.layer_rect();
            let y = (at.y0 + at.y1) as f32 / 2.0;
            studio.press(at.x1 as f32 - 40.0, y);
            for i in 1..=6 {
                studio.moved(at.x1 as f32 - 40.0 + 25.0 * i as f32, y);
                studio.frame();
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{} frame {i}", name(tool));
            }
            studio.release();
            studio.piece.redraw();
            assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{} released", name(tool));
            let rect = studio.piece.layer_rect();
            assert_eq!(rect.x0, -60, "the part off the canvas stays");
            let shown = studio.piece.overhang();
            assert!(shown.iter().any(|o| o.at == rect && o.image.size().width == (rect.x1 - rect.x0) as u32));
        }
    }
}

/// [62]'s case: the press and the release of a stroke that grows the
/// layer to the canvas, Blur and Smudge, on a 1600 × 2000 layer and on a
/// 1040 × 832 one grown to 1600 × 2000, and Blur's effect alone. Run in
/// release: `cargo test --release -p zyme-canvas -- --ignored --nocapture grow_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn grow_timing() {
    let runs = 10;
    let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0 / f64::from(runs);
    for (width, height) in [(SIZE.0, SIZE.1), (1040, 832)] {
        for tool in [Kind::Blur, Kind::Smudge] {
            let (mut press, mut release) = (0.0, 0.0);
            for _ in 0..runs {
                let mut studio = new_studio();
                let pixels = RgbaImage::from_pixel(width, height, image::Rgba([90, 120, 60, 255]));
                studio.piece.place("big".to_owned(), pixels, String::new());
                studio.piece.redraw();
                brush(&mut studio, tool, 300.0);
                let start = std::time::Instant::now();
                studio.press(800.0, 1000.0);
                press += ms(start);
                studio.drag(900.0, 1000.0);
                let start = std::time::Instant::now();
                studio.release();
                release += ms(start);
            }
            eprintln!("{} on {width} × {height}: press {press:.1} ms, release {release:.1} ms", name(tool));
        }
    }
    let canvas = RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba([90, 120, 60, 255]));
    let start = std::time::Instant::now();
    for _ in 0..runs {
        drop(reveal::blur(&canvas, 20.0));
    }
    eprintln!("blur alone on the canvas: {:.1} ms", ms(start));
}

/// With the hand armed, by Space, by Ctrl/Cmd or by Ctrl/Cmd held at the
/// press, a press and a drag pan the view: no tool sees them, nothing is
/// marked or moved, nothing is spent. Released, the next press is the tool's.
/// To a selection tool Ctrl/Cmd is Mod, so only Space pans
/// (`mod_subtracts_and_space_still_pans`).
#[test]
fn a_pan_never_spends_a_use() {
    for tool in Kind::ALL {
        for how in [Some(NavKey::Space), Some(NavKey::Control), None] {
            if tool.makes_selection() && how != Some(NavKey::Space) {
                continue;
            }
            let mut studio = studio_with_a_layer();
            studio.camera.set_view(900.0, 800.0);
            studio.tool = tool;
            // The Brush paints a mask, so it needs one ([153]).
            if tool == Kind::Brush {
                assert!(studio.piece.add_mask(None, false) && studio.piece.target_mask(true));
            }
            // Shape drags out the shape it has.
            studio.choose_stencil(Arc::new(Stencil::primitive(crate::shapes::Primitive::Circle)));
            studio.piece.redraw();
            let (before, at, left) =
                (studio.piece.flat().clone(), studio.piece.layer_rect(), studio.budget.spent(tool));
            // The layer's corner, where Warp has a node and every tool works.
            let (x, y) = studio.camera.origin();
            let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
            if let Some(key) = how {
                studio.hand.key(key, true);
            }
            studio.pointer_down(corner.0, corner.1, how.is_none());
            assert!(studio.stroke.is_none(), "{}: no tool took the press", name(tool));
            for i in 1..=4 {
                assert_eq!(studio.pointer_moved(corner.0 + 20.0 * i as f32, corner.1 + 9.0 * i as f32), Moved::Camera);
            }
            studio.pointer_up();
            studio.frame();
            assert!(close(studio.camera.origin(), (x + 80.0, y + 36.0)), "{}: the view moved", name(tool));
            assert_eq!(studio.budget.spent(tool), left, "{}: nothing spent", name(tool));
            assert_eq!(studio.piece.layer_rect(), at, "{}: the layer stayed", name(tool));
            assert!(*studio.piece.flat() == before, "{}: nothing marked", name(tool));

            // Disarmed, the same press is the tool's again, in canvas pixels.
            studio.hand.drop_keys();
            let (x, y) = studio.camera.origin();
            let corner = (x + at.x0 as f32 * studio.camera.zoom(), y + at.y0 as f32 * studio.camera.zoom());
            studio.pointer_down(corner.0, corner.1, false);
            assert!(studio.stroke.is_some(), "{}: the tool takes it", name(tool));
            studio.pointer_up();
        }
    }
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
}

/// A press off the canvas still reaches the tool: a move or a stroke can
/// start in the void.
#[test]
fn a_stroke_can_start_off_the_canvas() {
    let mut studio = studio_with_a_layer();
    studio.camera.set_view(900.0, 800.0);
    studio.tool = Kind::Move;
    let x = studio.piece.layer().map(|layer| layer.props.x);
    // Left of the canvas, in the void.
    let (ox, oy) = studio.camera.origin();
    studio.pointer_down(ox - 40.0, oy + 300.0, false);
    studio.pointer_moved(ox - 40.0 - 36.0, oy + 300.0);
    studio.pointer_up();
    // 36 screen pixels at 0.36 is 100 canvas pixels.
    assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x - 100));
}

/// The same size on screen at two zooms gives canvas sizes in the ratio
/// of the zooms, and the stroke's footprint in the piece is the ring's:
/// a dab of Erase clears a run as wide as the size, divided by the zoom.
#[test]
fn a_size_is_on_the_screen_whatever_the_zoom() {
    let mut studio = studio_with_a_layer();
    studio.camera.set_view(900.0, 800.0);
    studio.tool = Kind::Erase;
    let tool = Kind::Erase as usize;
    studio.settings[tool].size = 40.0;
    studio.settings[tool].softness = 0.0;
    let (centre, zoom) = (studio.camera.to_screen(800.0, 1000.0), studio.camera.zoom());
    let near = studio.stroke_settings().size;
    studio.camera.zoom_at(centre, zoom * 2.0);
    let far = studio.stroke_settings().size;
    assert!((near / far - 2.0).abs() < 1e-4, "{near} at {zoom}, {far} at twice that");
    assert!((near - 40.0 / zoom).abs() < 1e-3);
    assert_eq!(studio.settings().size, 40.0, "the panel's size doesn't move");

    for zoom in [1.0, 2.0] {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.tool = Kind::Erase;
        studio.settings[tool].size = 40.0;
        studio.settings[tool].softness = 0.0;
        studio.camera.zoom_at(studio.camera.to_screen(800.0, 1000.0), zoom);
        let (x, y) = studio.camera.to_screen(800.0, 1000.0);
        studio.pointer_down(x, y, false);
        studio.pointer_up();
        let layer = studio.piece.layer().expect("a layer");
        let row = (1000 - layer.props.y) as u32;
        let cleared = (0..layer.pixels().width()).filter(|&x| layer.pixels().get_pixel(x, row)[3] < 255).count();
        let wide = 40.0 / zoom;
        assert!((cleared as f32 - wide).abs() <= 2.0, "at {zoom}: {cleared} cleared, the ring is {wide}");
    }
}

/// A stroke's dynamics reach the canvas ([286]): with none set Erase
/// clears its own band and nothing beside it, up to the stroke's end (the
/// release lays the last stretch); with Scatter its dabs land across the
/// stroke, either side, no further than the scatter; and it's one undo
/// step all the same.
#[test]
fn a_strokes_dynamics_reach_the_canvas() {
    use crate::brush::Dynamics;
    let stroke = |dynamics: Dynamics| {
        let mut studio = studio_with_a_layer();
        studio.piece.set_undo(Some(crate::history::Cap::DEFAULT));
        brush(&mut studio, Kind::Erase, 12.0);
        studio.settings[Kind::Erase as usize].softness = 0.0;
        studio.settings[Kind::Erase as usize].dynamics = dynamics;
        drag_stroke(&mut studio, (720.0, 1000.0), (880.0, 1000.0), 4);
        studio
    };
    let beside = |studio: &Studio, off: i32| (720..880).filter(|&x| alpha_at(studio, x, 1000 + off) < 255).count();
    let plain = stroke(Dynamics::default());
    assert!([721, 800, 879].into_iter().all(|x| alpha_at(&plain, x, 1000) == 0), "cleared to its end");
    assert_eq!((beside(&plain, -20), beside(&plain, 20)), (0, 0), "a plain stroke keeps to its band");

    let mut scattered = stroke(Dynamics { scatter: 3.0, ..Dynamics::default() });
    assert!(beside(&scattered, -20) > 0 && beside(&scattered, 20) > 0, "scattered either side");
    assert_eq!((beside(&scattered, -50), beside(&scattered, 50)), (0, 0), "no further than its scatter");
    assert!(scattered.piece.undo());
    assert!((-40..=40).all(|off| beside(&scattered, off) == 0), "one undo step");
}

/// A brush tip ([185]): Erase with a mask whose left half is white clears
/// only the left half of its footprint, the round falloff comes back
/// with `None`, Smudge never takes one, and the scaled tip is kept for
/// the next stroke at the same size.
#[test]
fn a_mask_tip_shapes_the_dab() {
    let half = zyme_brush::Mask {
        width: 100,
        height: 100,
        data: (0..100 * 100).map(|i| if i % 100 < 50 { u16::MAX } else { 0 }).collect(),
    };
    let tip = Arc::new(Stencil::new("half", half));
    let stroke = |tip: Option<Arc<Stencil>>| {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.camera.zoom_at(studio.camera.to_screen(800.0, 1000.0), 1.0);
        studio.tool = Kind::Erase;
        studio.settings[Kind::Erase as usize].size = 40.0;
        studio.settings[Kind::Erase as usize].softness = 0.0;
        studio.set_tip(Kind::Erase, tip);
        let (x, y) = studio.camera.to_screen(800.0, 1000.0);
        studio.pointer_down(x, y, false);
        studio.pointer_up();
        let layer = studio.piece.layer().expect("a layer");
        let at =
            |dx: i32| layer.pixels().get_pixel((800 + dx - layer.props.x) as u32, (1000 - layer.props.y) as u32)[3];
        (at(-10), at(10), at(-17))
    };
    let (left, right, edge) = stroke(Some(Arc::clone(&tip)));
    assert_eq!((left, right), (0, 255), "the white half erases, the black half doesn't");
    assert_eq!(edge, 0, "a square tip reaches its corners' columns: no round falloff");
    let (left, right, _) = stroke(None);
    assert_eq!((left, right), (0, 0), "round again");

    let mut studio = studio_with_a_layer();
    studio.set_tip(Kind::Smudge, Some(Arc::clone(&tip)));
    studio.tool = Kind::Smudge;
    assert!(studio.tip().is_none(), "Smudge stays round");
    studio.set_tip(Kind::Blur, Some(Arc::clone(&tip)));
    studio.tool = Kind::Blur;
    let first = studio.scaled_tip(50.0).expect("scaled");
    let again = studio.scaled_tip(50.0).expect("scaled");
    assert!(Arc::ptr_eq(&first, &again), "kept for the same size");
    assert!(!Arc::ptr_eq(&first, &studio.scaled_tip(60.0).expect("scaled")), "scaled again at another");
}

/// Shift + drag with a brush resizes it, 1 px to 1 size unit within
/// 6–500: no stroke, nothing marked, nothing spent, the panel following.
#[test]
fn shift_drag_resizes_and_spends_nothing() {
    for tool in Kind::ALL.into_iter().filter(|tool| tool.is_brush()) {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.tool = tool;
        studio.piece.redraw();
        let (before, left, from) = (studio.piece.flat().clone(), studio.budget.spent(tool), studio.settings().size);
        let (x, y) = studio.camera.to_screen(800.0, 1000.0);
        studio.shift.set(true);
        studio.pointer_down(x, y, false);
        assert!(studio.stroke.is_none(), "{}: not a stroke", name(tool));
        assert_eq!(studio.pointer_moved(x + 30.0, y + 50.0), Moved::Size);
        assert_eq!(studio.settings().size, from + 30.0, "{}: right grows", name(tool));
        studio.pointer_moved(x - 1000.0, y);
        assert_eq!(studio.settings().size, brush::MIN_SIZE, "{}", name(tool));
        studio.pointer_moved(x + 1000.0, y);
        assert_eq!(studio.settings().size, brush::MAX_SIZE, "{}", name(tool));
        studio.pointer_moved(x - 12.4, y);
        studio.pointer_up();
        studio.frame();
        assert_eq!(studio.settings().size, from - 12.0, "{}: whole sizes", name(tool));
        assert!(studio.resize.is_none());
        assert_eq!(studio.budget.spent(tool), left, "{}: nothing spent", name(tool));
        assert!(*studio.piece.flat() == before, "{}: nothing marked", name(tool));
    }
}

/// After a Shift + drag resize, once winit reports Shift up (or focus is
/// lost), a plain press paints.
#[test]
fn a_plain_press_after_a_shift_drag_resize_paints() {
    for release in [true, false] {
        let mut studio = studio_with_a_layer();
        studio.camera.set_view(900.0, 800.0);
        studio.tool = Kind::Erase;
        let (x, y) = studio.camera.to_screen(800.0, 1000.0);
        studio.shift.set(true);
        studio.pointer_down(x, y, false);
        studio.pointer_moved(x + 20.0, y);
        studio.pointer_up();
        if release {
            studio.shift.set(false)
        } else {
            studio.shift.lost()
        }
        let left = studio.budget.spent(Kind::Erase);
        studio.pointer_down(x, y, false);
        assert!(studio.resize.is_none(), "{release:?}: not a resize");
        assert!(studio.stroke.is_some(), "{release:?}: a stroke");
        studio.pointer_up();
        assert_eq!(studio.budget.spent(Kind::Erase), left + 1, "{release:?}");
    }
}

/// Esc backs out of a press that hasn't marked and puts back what it
/// moved: a move, a warp node not yet dragged, a pan, a resize. A brush
/// has marked at its press, so its stroke goes on. Nothing is spent.
#[test]
fn esc_abandons_a_press_that_has_not_marked() {
    let mut studio = studio_with_a_layer();
    studio.camera.set_view(900.0, 800.0);
    let x = studio.piece.layer().map(|layer| layer.props.x);
    studio.press(800.0, 1000.0);
    studio.drag(860.0, 1000.0);
    assert!(studio.abandonable());
    assert!(studio.key(CanvasKey::BackOut));
    assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the layer goes back");
    assert!(studio.stroke.is_none() && !studio.piece.holds_below());
    studio.drag(900.0, 1000.0);
    studio.release();
    assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x, "the rest of the drag reaches nothing");

    studio.tool = Kind::Warp;
    let (wx, wy) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
    studio.press(wx, wy);
    assert!(studio.abandonable(), "a node taken but not dragged");
    studio.key(CanvasKey::BackOut);
    studio.release();
    assert_eq!(studio.budget.spent(Kind::Warp), 0);
    studio.press(wx, wy);
    studio.drag(wx - 30.0, wy);
    assert!(!studio.abandonable(), "a bent warp has marked");
    studio.release();

    let origin = studio.camera.origin();
    studio.hand.key(NavKey::Space, true);
    studio.pointer_down(300.0, 300.0, false);
    studio.pointer_moved(380.0, 340.0);
    studio.key(CanvasKey::BackOut);
    assert!(close(studio.camera.origin(), origin), "the view goes back");
    studio.pointer_moved(420.0, 340.0);
    assert!(close(studio.camera.origin(), origin));
    studio.pointer_up();
    studio.hand.drop_keys();

    studio.tool = Kind::Erase;
    let size = studio.settings().size;
    studio.shift.set(true);
    studio.pointer_down(300.0, 300.0, false);
    studio.pointer_moved(340.0, 300.0);
    studio.key(CanvasKey::BackOut);
    assert_eq!(studio.settings().size, size, "the size goes back");
    studio.pointer_up();
    studio.shift.set(false);

    let left = studio.budget.spent(Kind::Erase);
    studio.press(800.0, 1000.0);
    assert!(!studio.abandonable(), "a brush marks at its press");
    studio.key(CanvasKey::BackOut);
    assert!(studio.stroke.is_some());
    studio.release();
    assert_eq!(studio.budget.spent(Kind::Erase), left + 1);
}

#[test]
fn moving_is_free() {
    let mut studio = studio_with_a_layer();
    let x = studio.piece.layer().map(|layer| layer.props.x);
    stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
    assert_eq!(studio.piece.layer().map(|layer| layer.props.x), x.map(|x| x + 50));
    assert_eq!(studio.budget.spent(Kind::Move), 0);
}

#[test]
fn a_warp_spends_only_if_it_bends() {
    let mut studio = studio_with_a_layer();
    studio.tool = Kind::Warp;
    let budget = 0;
    // Far from every node: nothing happens.
    stroke(&mut studio, (100.0, 100.0), (120.0, 100.0));
    assert_eq!(studio.budget.spent(Kind::Warp), budget);
    // The top-left node of the layer, dragged out.
    let (x, y) = studio.piece.layer().map(|layer| (layer.props.x as f32, layer.props.y as f32)).unwrap_or_default();
    stroke(&mut studio, (x, y), (x - 30.0, y - 30.0));
    assert_eq!(studio.budget.spent(Kind::Warp), budget + 1);
    assert!(studio.piece.layer().is_some_and(|layer| layer.pixels().width() > 200));
}

/// A studio at 1× with Warp in hand on a noisy 300 × 240 layer, which it
/// returns as it was, with its corner on the canvas.
fn studio_with_a_noisy_layer() -> (Studio, RgbaImage, (f32, f32)) {
    let mut studio = studio_at_zoom(1.0);
    let mut rng = fastrand::Rng::with_seed(63);
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
    studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
    let corner = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
    (studio, pixels, corner)
}

/// Where node `index` of the lattice shown is, on the canvas.
fn node_at(studio: &Studio, index: usize) -> (f32, f32) {
    studio.nodes().get(index).copied().expect("a lattice")
}

/// Drags node `index` by (`dx`, `dy`), a frame between each step as the
/// window has it.
fn drag_node(studio: &mut Studio, index: usize, (dx, dy): (f32, f32)) {
    let (x, y) = node_at(studio, index);
    studio.press(x, y);
    assert!(matches!(studio.stroke, Some(Stroke::Warp { node, .. }) if node == index), "node {index} taken");
    for step in 1..=3 {
        let t = step as f32 / 3.0;
        studio.moved(x + dx * t, y + dy * t);
        studio.frame();
    }
    studio.release();
}

/// Two drags of different nodes leave both bends, the second starting
/// from where the first left the lattice; the result is one warp of the
/// layer as it was through the final lattice, not a warp of a warp; and
/// each drag spends one.
#[test]
fn warp_keeps_its_lattice_between_drags() {
    let (mut studio, source, (x, y)) = studio_with_a_noisy_layer();
    let budget = 0;
    drag_node(&mut studio, 0, (-30.0, -20.0));
    assert_eq!(studio.budget.spent(Kind::Warp), budget + 1);
    // The next press finds the corner node where the drag left it, not on
    // a fresh grid over the bent layer's new bounds.
    assert_eq!(node_at(&studio, 0), (x - 30.0, y - 20.0));
    assert_eq!(node_at(&studio, 3), (x + 300.0, y));
    drag_node(&mut studio, 3, (25.0, 15.0));
    assert_eq!(studio.budget.spent(Kind::Warp), budget + 2);
    assert_eq!(node_at(&studio, 0), (x - 30.0, y - 20.0), "the second drag kept the first's bend");

    let mut both = Lattice::new(300, 240);
    both.set(0, -30.0, -20.0);
    both.set(3, 325.0, 15.0);
    let (once, dx, dy) = warp::warp(&source, &both);
    let layer = studio.piece.layer().expect("a layer");
    assert!(*layer.pixels() == once, "two drags are one warp of the source through the final lattice");
    assert_eq!((layer.props.x, layer.props.y), (x as i32 + dx, y as i32 + dy));
    let mut second = Lattice::new(300, 240);
    second.set(3, 325.0, 15.0);
    assert!(warp::warp(&source, &second).0 != once, "the first bend is still there");

    // Warping the first result again would compound: it isn't what was made.
    let mut first = Lattice::new(300, 240);
    first.set(0, -30.0, -20.0);
    let (bent, ..) = warp::warp(&source, &first);
    let mut on = Lattice::new(bent.width(), bent.height());
    on.set(3, bent.width() as f32 + 25.0, 15.0);
    assert!(warp::warp(&bent, &on).0 != once);
}

/// A brush stroke (Smudge and Blur grow the layer, the others don't)
/// between two warps ends the lattice: the next Warp press starts a
/// fresh one over the layer's new bounds.
#[test]
fn a_brush_stroke_ends_the_lattice() {
    for brush in [Kind::Erase, Kind::Noise, Kind::Smudge, Kind::Blur] {
        let (mut studio, _, (x, y)) = studio_with_a_noisy_layer();
        drag_node(&mut studio, 5, (40.0, -30.0));
        assert!(studio.piece.bend().is_some());
        studio.tool = brush;
        stroke(&mut studio, (x + 150.0, y + 120.0), (x + 170.0, y + 130.0));
        studio.tool = Kind::Warp;
        assert!(studio.piece.bend().is_none(), "{brush:?} ended the lattice");
        let rect = studio.piece.layer_rect();
        assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32), "{brush:?}");
        assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32), "{brush:?}");
        // And the next warp bends the layer's pixels as they are now.
        let now = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
        drag_node(&mut studio, 0, (-10.0, -10.0));
        let mut lattice = Lattice::new(now.width(), now.height());
        lattice.set(0, -10.0, -10.0);
        assert!(studio.piece.layer().is_some_and(|l| *l.pixels() == warp::warp(&now, &lattice).0), "{brush:?}");
    }
}

/// Moving the layer and changing its blend mode keep the lattice: it
/// lives in the layer's own coordinates and moves with it.
#[test]
fn moving_the_layer_keeps_the_lattice() {
    let (mut studio, source, (x, y)) = studio_with_a_noisy_layer();
    drag_node(&mut studio, 0, (-30.0, -20.0));
    studio.tool = Kind::Move;
    let (lx, ly) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
    stroke(&mut studio, (lx + 100.0, ly + 100.0), (lx + 150.0, ly + 70.0));
    studio.piece.set_blend(Blend::Multiply);
    studio.tool = Kind::Warp;
    assert_eq!(node_at(&studio, 0), (x + 20.0, y - 50.0), "the lattice moved with the layer");
    drag_node(&mut studio, 15, (20.0, 20.0));
    let mut lattice = Lattice::new(300, 240);
    lattice.set(0, -30.0, -20.0);
    lattice.set(15, 320.0, 260.0);
    let (once, dx, dy) = warp::warp(&source, &lattice);
    let layer = studio.piece.layer().expect("a layer");
    assert!(*layer.pixels() == once);
    assert_eq!((layer.props.x, layer.props.y), (x as i32 + 50 + dx, y as i32 - 30 + dy));
    assert_eq!(studio.budget.spent(Kind::Warp), 2);
}

/// Esc on a node taken but not moved, or a press away from every node,
/// spends nothing and leaves the lattice as it was.
#[test]
fn backing_out_of_a_warp_leaves_the_lattice() {
    let (mut studio, ..) = studio_with_a_noisy_layer();
    drag_node(&mut studio, 5, (40.0, -30.0));
    let nodes = studio.piece.bend().map(|bend| bend.lattice.clone());
    assert!(nodes.is_some(), "the first drag's lattice is kept");
    let pixels = studio.piece.layer().map(|l| l.pixels().clone());
    let left = studio.budget.spent(Kind::Warp);
    let (x, y) = node_at(&studio, 10);
    studio.press(x, y);
    assert!(studio.stroke.is_some());
    studio.key(CanvasKey::BackOut);
    studio.moved(x + 50.0, y + 50.0);
    studio.release();
    stroke(&mut studio, (5.0, 5.0), (40.0, 40.0));
    assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), nodes);
    assert_eq!(studio.piece.layer().map(|l| l.pixels().clone()), pixels);
    assert_eq!(studio.budget.spent(Kind::Warp), left);
}

/// A studio with Warp in hand and the camera at `zoom`, on the canvas's
/// middle, where the layers land.
fn studio_at_zoom(zoom: f32) -> Studio {
    let mut studio = studio_with_a_layer();
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), zoom);
    assert_eq!(studio.camera.zoom(), zoom);
    studio.tool = Kind::Warp;
    studio
}

/// A node takes a press within 14 screen pixels of it, whatever the zoom.
#[test]
fn a_node_is_14_screen_pixels_wide_at_any_zoom() {
    for zoom in [0.25, 1.0, 4.0] {
        let corner =
            |studio: &Studio| studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        for (screen, takes) in [(13.0, true), (15.0, false)] {
            let mut studio = studio_at_zoom(zoom);
            let (x, y) = corner(&studio);
            studio.press(x - screen / zoom, y);
            assert_eq!(studio.stroke.is_some(), takes, "{screen} screen px at {zoom}×");
        }
    }
}

/// While a node is dragged the layer shows a preview at the press's zoom,
/// already the shape and the place the release gives it; the release
/// makes it once at full resolution, the same as warping the layer as it
/// was, and spends one.
#[test]
fn a_warp_previews_at_the_zoom_and_commits_the_full_warp() {
    for zoom in [0.3, 1.0, 2.0] {
        let mut studio = studio_at_zoom(zoom);
        let mut rng = fastrand::Rng::with_seed(58);
        let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        studio.piece.place("noisy".to_owned(), pixels, String::new());
        let before = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
        let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
        studio.press(x + 100.0, y);
        assert!(studio.stroke.is_some(), "the top row's second node");
        for i in 1..=3 {
            studio.moved(x + 100.0 + 20.0 * i as f32, y - 25.0 * i as f32);
            assert!(studio.frame().is_some());
        }
        let during = studio.piece.layer_rect();
        // The preview stands in the layer in the drag's overlay ([179]).
        let current = studio.piece.current().expect("a layer");
        let preview = studio.piece.preview(current).map(|(p, _)| p.clone()).expect("a preview");
        studio.release();

        let mut lattice = Lattice::new(before.width(), before.height());
        lattice.set(1, 160.0, -75.0);
        let (full, dx, dy) = warp::warp(&before, &lattice);
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == full, "at {zoom}×: the release is the full warp");
        assert_eq!(during, studio.piece.layer_rect(), "at {zoom}×: no settle-pop");
        assert_eq!((layer.props.x, layer.props.y), (x as i32 + dx, y as i32 + dy));
        assert_eq!(preview == full, zoom >= 1.0, "at {zoom}×: coarser only under 1×");
        assert_eq!(studio.budget.spent(Kind::Warp), 1);
    }
}

/// A big layer at a close zoom: only what's in the view is drawn while
/// the node is dragged, and the release is the whole warp. A zoom
/// during the drag draws it again for the new view.
#[test]
fn a_warp_previews_only_the_view() {
    let mut studio = studio_at_zoom(2.0);
    let pixels = RgbaImage::from_pixel(1000, 1000, image::Rgba([200, 60, 30, 255]));
    studio.piece.place("big".to_owned(), pixels, String::new());
    let before = studio.piece.layer().map(|l| l.pixels().clone()).expect("a layer");
    let at = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
    // A middle node of the layer, near the middle of the canvas and the view.
    let (x, y) = (at.0 + 333.3, at.1 + 333.3);
    studio.press(x, y);
    assert!(studio.stroke.is_some());
    studio.moved(x + 10.0, y + 10.0);
    studio.frame();
    let opaque = |studio: &Studio| {
        let current = studio.piece.current().expect("a layer");
        studio.piece.preview(current).map_or(0, |(p, _)| p.pixels().filter(|p| p[3] > 0).count())
    };
    let seen = opaque(&studio);
    assert!(seen > 0 && seen < 400_000, "{seen} pixels drawn of a million");
    assert!(studio.view_moved(), "a zoom out asks for a frame");
    studio.camera.zoom_at((450.0, 400.0), 0.5);
    studio.frame();
    assert!(opaque(&studio) > 900_000, "all of it in view now");
    studio.release();
    let mut lattice = Lattice::new(1000, 1000);
    lattice.set(5, x + 10.0 - at.0, y + 10.0 - at.1);
    let (full, ..) = warp::warp(&before, &lattice);
    assert!(studio.piece.layer().is_some_and(|l| *l.pixels() == full), "the release is the whole warp");
}

/// The lattice's lines follow the bent surface through every node.
#[test]
fn the_lattice_is_drawn_along_the_surface() {
    let mut studio = studio_at_zoom(1.0);
    assert_eq!(studio.guides().matches('M').count(), 2 * (warp::CELLS + 1));
    let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
    studio.press(x, y);
    studio.moved(x - 40.0, y - 20.0);
    let guides = studio.guides();
    assert!(guides.starts_with(&format!("M {:.1} {:.1} ", x - 40.0, y - 20.0)), "{guides}");
    studio.release();
    studio.tool = Kind::Move;
    assert!(studio.guides().is_empty() && studio.nodes().is_empty());
}

/// A studio at `zoom` with Move in hand on a noisy 300 × 240 layer, and
/// its pixels.
fn studio_to_resize(zoom: f32) -> (Studio, RgbaImage) {
    let mut studio = studio_at_zoom(zoom);
    studio.tool = Kind::Move;
    let mut rng = fastrand::Rng::with_seed(64);
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
    studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
    (studio, pixels)
}

/// Drags `handle` of the current layer by (`dx`, `dy`) canvas pixels, a
/// frame between each step as the window has it, through the screen.
fn drag_handle(studio: &mut Studio, handle: Handle, (dx, dy): (f32, f32)) {
    let (x, y) = handle.on(studio.piece.layer_rect());
    let zoom = studio.camera.zoom();
    let (sx, sy) = studio.camera.to_screen(x, y);
    studio.pointer_down(sx, sy, false);
    assert!(matches!(studio.stroke, Some(Stroke::Scale { handle: h, .. }) if h == handle), "{handle:?} taken");
    for step in 1..=3 {
        let t = step as f32 / 3.0;
        studio.pointer_moved(sx + dx * zoom * t, sy + dy * zoom * t);
        studio.frame();
    }
    studio.pointer_up();
}

/// Each corner and each edge gives the rectangle under the hand, with the
/// opposite corner or edge where it was, and the layer resampled to it.
#[test]
fn a_handle_resizes_with_the_opposite_side_fixed() {
    let cases = [
        (Handle::BottomRight, (60.0, -40.0), (0, 0, 60, -40)),
        (Handle::TopLeft, (-30.0, 20.0), (-30, 20, 0, 0)),
        (Handle::TopRight, (45.0, -15.0), (0, -15, 45, 0)),
        (Handle::BottomLeft, (25.0, 35.0), (25, 0, 0, 35)),
        (Handle::Right, (-120.0, 77.0), (0, 0, -120, 0)),
        (Handle::Left, (-50.0, -9.0), (-50, 0, 0, 0)),
        (Handle::Top, (33.0, 40.0), (0, 40, 0, 0)),
        (Handle::Bottom, (-8.0, 90.0), (0, 0, 0, 90)),
    ];
    for (handle, by, (dx0, dy0, dx1, dy1)) in cases {
        let (mut studio, source) = studio_to_resize(1.0);
        let at = studio.piece.layer_rect();
        drag_handle(&mut studio, handle, by);
        let now = studio.piece.layer_rect();
        assert_eq!(now, Rect { x0: at.x0 + dx0, y0: at.y0 + dy0, x1: at.x1 + dx1, y1: at.y1 + dy1 }, "{handle:?}");
        let (w, h) = ((now.x1 - now.x0) as u32, (now.y1 - now.y0) as u32);
        let layer = studio.piece.layer().expect("a layer");
        assert!(
            *layer.pixels() == scale::resample(&source, w, h, None),
            "{handle:?}: one resample of the press's pixels"
        );
        assert!(studio.piece.unsaved);
    }
}

/// Shift keeps a corner's aspect, and dragging past the opposite side
/// clamps at 1 px rather than flipping the layer.
#[test]
fn shift_keeps_the_aspect_and_a_resize_never_flips() {
    let (mut studio, _) = studio_to_resize(0.5);
    let at = studio.piece.layer_rect();
    studio.shift.set(true);
    drag_handle(&mut studio, Handle::BottomRight, (150.0, 10.0));
    let now = studio.piece.layer_rect();
    let (w, h) = (now.x1 - now.x0, now.y1 - now.y0);
    assert!((w * 240 - h * 300).abs() <= 300, "{w} × {h} keeps 5:4");
    assert!(w > 300, "it grew: {w}");
    assert_eq!((now.x0, now.y0), (at.x0, at.y0), "the opposite corner stays");

    studio.shift.set(false);
    let at = studio.piece.layer_rect();
    drag_handle(&mut studio, Handle::Left, (5000.0, 0.0));
    let now = studio.piece.layer_rect();
    assert_eq!(now, Rect { x0: at.x1 - 1, ..at }, "clamped at 1 px, the right edge fixed");
    assert_eq!(studio.piece.layer().map(|l| l.pixels().dimensions()), Some((1, (at.y1 - at.y0) as u32)));
}

/// A resize, however many, spends nothing.
#[test]
fn a_resize_spends_nothing() {
    let (mut studio, _) = studio_to_resize(1.0);
    let left = Kind::ALL.map(|tool| studio.budget.spent(tool));
    for handle in Handle::ALL {
        drag_handle(&mut studio, handle, (12.0, -7.0));
    }
    assert_eq!(Kind::ALL.map(|tool| studio.budget.spent(tool)), left);
}

/// Esc during a resize drag puts the layer back, byte for byte, where it
/// was, with its kept warp; the rest of the drag reaches nothing.
#[test]
fn esc_puts_a_resized_layer_back() {
    for zoom in [0.4, 1.0] {
        let (mut studio, _) = studio_to_resize(zoom);
        studio.tool = Kind::Warp;
        drag_node(&mut studio, 5, (30.0, -20.0));
        studio.tool = Kind::Move;
        let (pixels, at) = (studio.piece.layer().map(|l| l.pixels().clone()), studio.piece.layer_rect());
        let bend = studio.piece.bend().map(|bend| bend.lattice.clone());
        assert!(bend.is_some());
        let (x, y) = Handle::BottomRight.on(at);
        let (sx, sy) = studio.camera.to_screen(x, y);
        studio.pointer_down(sx, sy, false);
        studio.pointer_moved(sx + 80.0, sy + 50.0);
        studio.frame();
        assert_ne!(studio.piece.layer_rect(), at, "the preview shows the new size");
        assert!(studio.abandonable());
        studio.key(CanvasKey::BackOut);
        studio.pointer_moved(sx + 120.0, sy + 90.0);
        studio.pointer_up();
        studio.frame();
        assert_eq!(studio.piece.layer_rect(), at, "at {zoom}×");
        assert_eq!(studio.piece.layer().map(|l| l.pixels().clone()), pixels, "at {zoom}×: byte for byte");
        assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), bend, "at {zoom}×: the lattice stays");
        studio.piece.redraw();
        assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
    }
}

/// The handles are Move's alone: with any other tool there are none, and
/// a press where one would be is that tool's.
#[test]
fn the_handles_are_only_moves() {
    for tool in Kind::ALL {
        let (mut studio, _) = studio_to_resize(1.0);
        studio.tool = tool;
        assert_eq!(studio.grips().is_some(), tool == Kind::Move, "{}", name(tool));
        let (x, y) = Handle::Right.on(studio.piece.layer_rect());
        studio.press(x, y);
        assert_eq!(matches!(studio.stroke, Some(Stroke::Scale { .. })), tool == Kind::Move, "{}", name(tool));
        studio.release();
    }
    assert!(new_studio().grips().is_none(), "no layer, no handles");
    // A press away from them still moves the layer.
    let (mut studio, _) = studio_to_resize(1.0);
    let at = studio.piece.layer_rect();
    stroke(&mut studio, (at.x0 as f32 + 150.0, at.y0 as f32 + 120.0), (at.x0 as f32 + 190.0, at.y0 as f32 + 100.0));
    assert_eq!(studio.piece.layer_rect(), at.offset(40, -20));
}

/// A handle takes a press within 14 screen pixels of it, whatever the zoom.
#[test]
fn a_handle_is_14_screen_pixels_wide_at_any_zoom() {
    for zoom in [0.25, 1.0, 4.0] {
        for (screen, takes) in [(13.0, true), (15.0, false)] {
            let (mut studio, _) = studio_to_resize(zoom);
            let (x, y) = Handle::Top.on(studio.piece.layer_rect());
            studio.press(x, y - screen / zoom);
            let scaling = matches!(studio.stroke, Some(Stroke::Scale { .. }));
            assert_eq!(scaling, takes, "{screen} screen px at {zoom}×");
        }
    }
}

/// A resize ends a kept warp lattice: the next Warp press starts a fresh
/// one over the resampled layer.
#[test]
fn a_resize_ends_the_lattice() {
    let (mut studio, _) = studio_to_resize(1.0);
    studio.tool = Kind::Warp;
    drag_node(&mut studio, 5, (30.0, -20.0));
    assert!(studio.piece.bend().is_some());
    studio.tool = Kind::Move;
    drag_handle(&mut studio, Handle::Bottom, (0.0, 60.0));
    assert!(studio.piece.bend().is_none(), "the resize ended it");
    studio.tool = Kind::Warp;
    let rect = studio.piece.layer_rect();
    assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32));
    assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32));
}

/// While a handle is dragged the layer shows the press's pixels at the
/// press's zoom, at the rectangle the release gives it: the release
/// changes only the sharpness, and a save waits for it.
#[test]
fn a_resize_previews_at_the_zoom_and_commits_full_resolution() {
    for zoom in [0.3, 1.0, 2.0] {
        let (mut studio, source) = studio_to_resize(zoom);
        let at = studio.piece.layer_rect();
        let (sx, sy) = studio.camera.to_screen(at.x1 as f32, at.y1 as f32);
        studio.pointer_down(sx, sy, false);
        studio.pointer_moved(sx + 90.0 * zoom, sy + 60.0 * zoom);
        assert!(studio.frame().is_some());
        let during = studio.piece.layer_rect();
        assert_eq!(during, Rect { x1: at.x1 + 90, y1: at.y1 + 60, ..at }, "at {zoom}×");
        let current = studio.piece.current().expect("a layer");
        let preview = studio.piece.preview(current).map(|(p, _)| p.clone()).expect("a preview");
        assert!(studio.previewing(), "a save waits for the release");
        studio.pointer_up();
        assert_eq!(studio.piece.layer_rect(), during, "at {zoom}×: no settle-pop");
        let full = scale::resample(&source, 390, 300, None);
        assert!(
            studio.piece.layer().is_some_and(|l| *l.pixels() == full),
            "at {zoom}×: the release is full resolution"
        );
        // At 1× and closer the preview is the resample itself, where
        // it's in the view; under 1× it's coarser.
        let [vx0, vy0, vx1, vy1] = studio.camera.seen().expect("a view");
        let seen = |x: u32, y: u32| {
            let (cx, cy) = ((during.x0 + x as i32) as f32, (during.y0 + y as i32) as f32);
            cx >= vx0 && cy >= vy0 && cx + 1.0 <= vx1 && cy + 1.0 <= vy1
        };
        let same =
            preview.enumerate_pixels().filter(|&(x, y, _)| seen(x, y)).all(|(x, y, p)| p == full.get_pixel(x, y));
        assert_eq!(same, zoom >= 1.0, "at {zoom}×: coarser only under 1×");
        studio.piece.redraw();
        assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc));
    }
}

/// A resize of a layer with an adjustment ([162]) previews from its
/// pixels adjusted once at the press: a frame shows them as they are,
/// never adjusting them again. The release is the source resampled, as
/// without, and the flatten exact.
#[test]
fn a_resize_previews_an_adjusted_layer_adjusted_once() {
    for zoom in [0.3, 1.0] {
        let (mut studio, source) = studio_to_resize(zoom);
        let adjust =
            zyme_format::Adjust { brightness: 25.0, contrast: 40.0, ..zyme_format::Adjust::hsl(60.0, -40.0, 0.0) };
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.adjust = adjust;
        }
        assert!(shows_the_flatten(&mut studio));
        let adjusted = studio.piece.layer().map(|layer| layer.adjusted().into_owned()).expect("a layer");
        let at = studio.piece.layer_rect();
        let (sx, sy) = studio.camera.to_screen(at.x1 as f32, at.y1 as f32);
        studio.pointer_down(sx, sy, false);
        studio.pointer_moved(sx + 90.0 * zoom, sy + 60.0 * zoom);
        assert!(studio.frame().is_some());
        let layer = studio.piece.layer().expect("a layer");
        assert_eq!(layer.props.adjust, adjust, "the adjustment stays");
        let current = studio.piece.current().expect("a layer");
        let (preview, through) = studio.piece.preview(current).expect("a preview");
        assert!(through, "at {zoom}×: the preview isn't adjusted again");
        if zoom >= 1.0 {
            // At 1× the preview is the adjusted pixels resampled, where
            // it's in the view.
            let want = scale::resample(&adjusted, 390, 300, None);
            let [vx0, vy0, vx1, vy1] = studio.camera.seen().expect("a view");
            let during = studio.piece.layer_rect();
            let seen = |x: u32, y: u32| {
                let (cx, cy) = ((during.x0 + x as i32) as f32, (during.y0 + y as i32) as f32);
                cx >= vx0 && cy >= vy0 && cx + 1.0 <= vx1 && cy + 1.0 <= vy1
            };
            assert!(
                preview.enumerate_pixels().filter(|&(x, y, _)| seen(x, y)).all(|(x, y, p)| p == want.get_pixel(x, y))
            );
        }
        studio.pointer_up();
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == scale::resample(&source, 390, 300, None), "at {zoom}×: the release is the source");
        assert_eq!(layer.props.adjust, adjust);
        assert!(shows_the_flatten(&mut studio), "at {zoom}×: and shows exactly");
    }
}

/// A Move holds the layers under what it moves flat, and the plain ones
/// over it flat as one picture, for a layer alone and for a group
/// ([162]): a frame is within rounding of the flatten, and once let go
/// the view is the flatten exactly. As a drag is where there's no
/// overlay ([179]).
#[test]
fn a_move_holds_the_layers_under_and_over_it() {
    let mut rng = fastrand::Rng::with_seed(162);
    let mut noisy = |alpha: bool| {
        RgbaImage::from_fn(300, 240, |_, _| {
            image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), if alpha { rng.u8(..) } else { 255 }])
        })
    };
    for group in [false, true] {
        let mut studio = undoable(Cap::DEFAULT);
        studio.piece.overlays = false;
        studio.camera.set_view(900.0, 800.0);
        studio.tool = Kind::Move;
        for (i, at) in [(500, 700), (550, 750), (600, 800), (650, 850)].into_iter().enumerate() {
            studio.piece.place(format!("n{i}"), noisy(i > 0), String::new());
            if let Some(layer) = studio.piece.layer_mut() {
                (layer.props.x, layer.props.y) = at;
                layer.props.opacity = if i == 3 { 0.6 } else { 1.0 };
                layer.props.adjust = zyme_format::Adjust::hsl(30.0 * i as f32, 0.0, 0.0);
            }
        }
        studio.piece.choose(1);
        if group {
            assert!(studio.piece.pick(2));
        }
        assert!(shows_the_flatten(&mut studio));
        studio.press(700.0, 900.0);
        assert!(studio.piece.holds_below() && studio.piece.holds_above(), "group {group}: both held");
        for i in 1..=4 {
            studio.moved(700.0 + 23.0 * i as f32, 900.0 - 17.0 * i as f32);
            studio.frame();
            let flat = zyme_format::flatten(&studio.piece.doc);
            // In premultiplied terms: a colour at little alpha shows little.
            let near = studio.piece.flat().pixels().zip(flat.pixels()).all(|(a, b)| {
                let alpha = a[3].abs_diff(b[3]) <= 2;
                alpha
                    && (0..3).all(|i| {
                        (u32::from(a[i]) * u32::from(a[3])).abs_diff(u32::from(b[i]) * u32::from(b[3])) <= 2 * 255
                    })
            });
            assert!(near, "group {group}: a frame is the flatten, to within rounding");
        }
        studio.release();
        assert!(!studio.piece.holds_above());
        assert!(shows_the_flatten(&mut studio), "group {group}: the release is exact");
    }
}

/// [64]'s case, measured as [58]'s warp: a corner of a noisy 1000 px and
/// 2000 px square layer dragged out, in a 1000 × 860 view at its fit and
/// at 1×: the press, one step of the drag (the move, its frame and what
/// hangs off the canvas) and the release. Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture scale_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn scale_timing() {
    let steps = 30;
    for side in [1000, 2000] {
        for fit in [true, false] {
            let mut studio = new_studio();
            studio.camera.set_view(1000.0, 860.0);
            if !fit {
                studio.camera.zoom_at((500.0, 430.0), 1.0);
            }
            let mut rng = fastrand::Rng::with_seed(64);
            let pixels = RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
            studio.piece.place("big".to_owned(), pixels, String::new());
            studio.piece.redraw();
            drop(studio.piece.overhang());
            let at = studio.piece.layer_rect();
            let start = std::time::Instant::now();
            studio.press(at.x1 as f32, at.y1 as f32);
            let press = start.elapsed().as_secs_f64() * 1000.0;
            assert!(matches!(studio.stroke, Some(Stroke::Scale { .. })));
            let mut shown = studio.frame();
            let start = std::time::Instant::now();
            for i in 1..=steps {
                studio.moved(at.x1 as f32 + 4.0 * i as f32, at.y1 as f32 + 3.0 * i as f32);
                shown = studio.frame().or(shown);
                drop(studio.piece.overhang());
            }
            let step = start.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
            let start = std::time::Instant::now();
            studio.release();
            shown = studio.frame().or(shown);
            drop(studio.piece.overhang());
            let release = start.elapsed().as_secs_f64() * 1000.0;
            drop(shown);
            eprintln!(
                "{side} px at zoom {:.2}: press {press:.1} ms, drag step {step:.1} ms, release {release:.1} ms",
                studio.camera.zoom()
            );
        }
    }
}

/// Every layer's props and pixels: the piece, for comparing byte for
/// byte.
type State = Vec<(zyme_format::LayerProps, RgbaImage)>;

fn state(studio: &Studio) -> State {
    studio.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect()
}

/// A named gesture on a studio.
type Gesture = (&'static str, Box<dyn Fn(&mut Studio)>);

/// `new_studio` with undo on.
fn undoable(cap: Cap) -> Studio {
    new_studio().with_undo(cap)
}

/// One of every gesture that changes the piece, on a stack with a layer
/// hanging off the canvas: an import, each brush (Blur and Smudge grow
/// the layer past its edge and trim it back), two warp drags, a resize,
/// a move and a blend change. Undone one by one, the piece is what it
/// was before each, byte for byte, its bounds and overhang included, and
/// the view is the whole flatten; redone, what it was after. Nothing is
/// spent or given back by either.
#[test]
fn every_gesture_undoes_and_redoes_exactly() {
    let mut studio = undoable(Cap::DEFAULT);
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    let mut rng = fastrand::Rng::with_seed(68);
    let mut states = vec![state(&studio)];
    let mut noisy =
        |w: u32, h: u32| RgbaImage::from_fn(w, h, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
    studio.piece.place("low".to_owned(), noisy(400, 300), String::new());
    states.push(state(&studio));
    studio.piece.place("hanging".to_owned(), noisy(300, 240), String::new());
    if let Some(layer) = studio.piece.layer_mut() {
        (layer.props.x, layer.props.y) = (-120, 700);
    }
    // Placed and put off the edge as one: an app never moves a layer by
    // hand, so the move is folded into the import here.
    studio.piece.set_undo(Some(Cap::DEFAULT));
    let mut states = vec![state(&studio)];
    let gestures: [Gesture; 11] = [
        (
            "erase",
            Box::new(|s| {
                brush(s, Kind::Erase, 30.0);
                drag_stroke(s, (-50.0, 800.0), (60.0, 840.0), 10)
            }),
        ),
        (
            "noise",
            Box::new(|s| {
                brush(s, Kind::Noise, 40.0);
                drag_stroke(s, (0.0, 760.0), (100.0, 820.0), 10)
            }),
        ),
        (
            "blur",
            Box::new(|s| {
                brush(s, Kind::Blur, 50.0);
                drag_stroke(s, (150.0, 800.0), (260.0, 820.0), 12)
            }),
        ),
        (
            "smudge",
            Box::new(|s| {
                brush(s, Kind::Smudge, 40.0);
                drag_stroke(s, (140.0, 760.0), (240.0, 700.0), 20)
            }),
        ),
        (
            "warp",
            Box::new(|s| {
                s.tool = Kind::Warp;
                drag_node(s, 5, (40.0, -30.0))
            }),
        ),
        (
            "warp again",
            Box::new(|s| {
                s.tool = Kind::Warp;
                drag_node(s, 0, (-30.0, -20.0))
            }),
        ),
        (
            "resize",
            Box::new(|s| {
                s.tool = Kind::Move;
                drag_handle(s, Handle::BottomRight, (60.0, 25.0))
            }),
        ),
        (
            "move",
            Box::new(|s| {
                s.tool = Kind::Move;
                let r = s.piece.layer_rect();
                let (x, y) = ((r.x0 + r.x1) as f32 / 2.0, (r.y0 + r.y1) as f32 / 2.0);
                stroke(s, (x, y), (x + 70.0, y - 45.0));
            }),
        ),
        ("blend", Box::new(|s| s.piece.set_blend(Blend::Multiply))),
        (
            "import",
            Box::new(|s| {
                s.piece.place(
                    "top".to_owned(),
                    RgbaImage::from_pixel(90, 70, image::Rgba([200, 30, 60, 180])),
                    String::new(),
                )
            }),
        ),
        (
            "erase the bottom",
            Box::new(|s| {
                s.piece.choose(0);
                brush(s, Kind::Erase, 40.0);
                drag_stroke(s, (700.0, 900.0), (800.0, 1000.0), 10)
            }),
        ),
    ];
    for (name, gesture) in &gestures {
        gesture(&mut studio);
        let now = state(&studio);
        assert!(now != *states.last().expect("a state"), "{name} changed the piece");
        states.push(now);
    }
    let spent = Kind::ALL.map(|kind| studio.budget.spent(kind));
    let shown = |studio: &mut Studio| {
        studio.piece.redraw();
        *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
    };
    for (i, (name, _)) in gestures.iter().enumerate().rev() {
        assert!(studio.key(CanvasKey::Undo), "{name} undoes");
        assert!(state(&studio) == states[i], "{name} undone, byte for byte");
        assert!(shown(&mut studio), "{name} undone: the view is the flatten");
        if i == gestures.len() - 1 {
            assert_eq!(studio.piece.current(), Some(0), "the layer it worked is current");
        }
    }
    assert!(!studio.undo(), "the import and its move came before undo was on");
    for (i, (name, _)) in gestures.iter().enumerate() {
        assert!(studio.key(CanvasKey::Redo), "{name} redoes");
        assert!(state(&studio) == states[i + 1], "{name} redone, byte for byte");
        assert!(shown(&mut studio), "{name} redone: the view is the flatten");
    }
    assert!(!studio.redo());
    assert_eq!(Kind::ALL.map(|kind| studio.budget.spent(kind)), spent, "undo never touches the budget");
    // The hanging layer still shows past the edge at its own bounds.
    studio.piece.choose(1);
    let rect = studio.piece.layer_rect();
    assert!(studio.piece.overhang().iter().any(|o| o.at == rect));
}

/// With undo off, as Promise has it, nothing is recorded and nothing
/// is held: Mod + Z does nothing.
#[test]
fn with_undo_off_nothing_is_kept() {
    let mut studio = studio_with_a_layer();
    brush(&mut studio, Kind::Blur, 60.0);
    drag_stroke(&mut studio, (750.0, 950.0), (850.0, 1050.0), 10);
    studio.piece.set_blend(Blend::Screen);
    assert_eq!(studio.piece.history_bytes(), 0);
    let before = state(&studio);
    assert!(!studio.key(CanvasKey::Undo) && !studio.key(CanvasKey::Redo));
    assert!(state(&studio) == before);
    studio.clear(SIZE);
    assert!(studio.piece.undo_cap().is_none(), "New keeps it off");
}

/// A long session stays within the cap, the oldest steps going first,
/// and what's kept still undoes exactly.
#[test]
fn a_long_session_stays_within_the_cap() {
    let cap = Cap { steps: 1000, bytes: 3 << 20 };
    let mut studio = undoable(cap);
    studio.piece.place(
        "test".to_owned(),
        RgbaImage::from_pixel(600, 600, image::Rgba([90, 120, 60, 255])),
        String::new(),
    );
    let mut states = vec![state(&studio)];
    for i in 0..80 {
        let tool = [Kind::Blur, Kind::Erase, Kind::Noise, Kind::Smudge][i % 4];
        brush(&mut studio, tool, 60.0);
        let y = 750.0 + (i % 20) as f32 * 25.0;
        drag_stroke(&mut studio, (550.0, y), (1050.0, y + 10.0), 12);
        assert!(studio.piece.history_bytes() <= cap.bytes, "stroke {i}: {} bytes", studio.piece.history_bytes());
        states.push(state(&studio));
    }
    let mut undone = 0;
    while studio.undo() {
        undone += 1;
        assert!(state(&studio) == states[states.len() - 1 - undone]);
    }
    assert!(undone > 3 && undone < 80, "{undone} kept of 80");
}

/// A new gesture after an undo ends the redos, and undo waits for a
/// press to end.
#[test]
fn a_new_gesture_ends_the_redos_and_undo_waits_for_the_release() {
    let mut studio = undoable(Cap::DEFAULT);
    studio.piece.place(
        "test".to_owned(),
        RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
        String::new(),
    );
    stroke(&mut studio, (800.0, 1000.0), (850.0, 1000.0));
    stroke(&mut studio, (850.0, 1000.0), (870.0, 1010.0));
    assert!(studio.undo());
    assert!(studio.piece.can_redo());
    stroke(&mut studio, (820.0, 1000.0), (800.0, 900.0));
    assert!(!studio.piece.can_redo(), "a new gesture ends the redos");
    studio.press(800.0, 900.0);
    studio.drag(810.0, 900.0);
    assert!(!studio.undo(), "not mid-gesture");
    studio.release();
    assert!(studio.undo());
    // A move back to where it started, or a press that misses, is no
    // step, so the redo is still there.
    stroke(&mut studio, (800.0, 1000.0), (800.0, 1000.0));
    studio.tool = Kind::Warp;
    stroke(&mut studio, (5.0, 5.0), (40.0, 40.0));
    assert!(studio.piece.can_redo(), "nothing changed, nothing recorded");
}

/// [445]: a Blur over one flat colour changes nothing, and is no step;
/// with `steps_every_stroke` on (Deck's) it's one, which undo takes back
/// and which ends the redos, as a stroke that missed the picture still
/// isn't.
#[test]
fn every_stroke_is_a_step_only_where_an_app_asks() {
    for every in [false, true] {
        let mut studio = undoable(Cap::DEFAULT);
        studio.steps_every_stroke = every;
        let mut doc = zyme_format::Document::new(SIZE.0, SIZE.1);
        doc.layers.push(zyme_format::Layer::new("flat", RgbaImage::from_pixel(SIZE.0, SIZE.1, image::Rgba([90; 4]))));
        studio.open(doc, std::path::PathBuf::new());
        let before = studio.piece.flat().clone();
        brush(&mut studio, Kind::Blur, 60.0);
        assert!(!studio.piece.can_undo());
        drag_stroke(&mut studio, (800.0, 1000.0), (900.0, 1000.0), 6);
        assert!(*studio.piece.flat() == before, "a blur over one colour changes nothing");
        assert_eq!(studio.piece.can_undo(), every, "every {every}: a step only where asked");
        if every {
            assert!(studio.undo() && studio.piece.can_redo() && !studio.piece.can_undo());
            assert!(*studio.piece.flat() == before);
            // A stroke off the picture reaches nothing, and is no step.
            drag_stroke(&mut studio, (4000.0, 5000.0), (4100.0, 5000.0), 6);
            assert!(studio.piece.can_redo(), "a press that misses is no step");
        }
    }
}

/// What undo adds to a stroke across the whole canvas on a 1600 × 2000
/// layer (the press's copy of the layer, the release's comparison and
/// crops), against the same stroke with undo off. Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture undo_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn undo_timing() {
    let runs = 10;
    for on in [false, true] {
        let mut studio = if on { undoable(Cap::DEFAULT) } else { new_studio() };
        let mut rng = fastrand::Rng::with_seed(68);
        let pixels = RgbaImage::from_fn(SIZE.0, SIZE.1, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        studio.piece.place("big".to_owned(), pixels, String::new());
        brush(&mut studio, Kind::Erase, 80.0);
        let (mut press, mut release, mut undo) = (0.0, 0.0, 0.0);
        for i in 0..runs {
            let y = 200.0 + 150.0 * i as f32;
            let start = std::time::Instant::now();
            studio.press(100.0, y);
            press += start.elapsed().as_secs_f64() * 1000.0;
            studio.drag(1500.0, y + 40.0);
            let start = std::time::Instant::now();
            studio.release();
            release += start.elapsed().as_secs_f64() * 1000.0;
        }
        let start = std::time::Instant::now();
        for _ in 0..runs {
            studio.undo();
        }
        undo += start.elapsed().as_secs_f64() * 1000.0;
        let n = f64::from(runs);
        eprintln!(
            "undo {}: press {:.1} ms, release {:.1} ms, undo {:.1} ms; {} MB held",
            if on { "on" } else { "off" },
            press / n,
            release / n,
            undo / n,
            studio.piece.history_bytes() >> 20
        );
    }
}

/// Undoing a warp drag drops the kept lattice: the next warp starts a
/// fresh one over the layer as it's back to. Undoing a move keeps it.
#[test]
fn undo_and_the_kept_lattice() {
    let (studio, ..) = studio_with_a_noisy_layer();
    let mut studio = studio.with_undo(Cap::DEFAULT);
    drag_node(&mut studio, 5, (40.0, -30.0));
    drag_node(&mut studio, 0, (-20.0, -20.0));
    studio.tool = Kind::Move;
    let r = studio.piece.layer_rect();
    stroke(&mut studio, (r.x0 as f32 + 100.0, r.y0 as f32 + 100.0), (r.x0 as f32 + 130.0, r.y0 as f32 + 90.0));
    let kept = studio.piece.bend().map(|bend| bend.lattice.clone());
    assert!(studio.undo(), "the move");
    assert_eq!(studio.piece.bend().map(|bend| bend.lattice.clone()), kept, "a move's undo keeps it");
    assert!(studio.undo(), "the second warp");
    assert!(studio.piece.bend().is_none(), "the lattice is dropped");
    studio.tool = Kind::Warp;
    let rect = studio.piece.layer_rect();
    assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32));
    assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32));
}

/// A whole-document change (Canvas size, [79]) is one step that swaps
/// the document back and forth.
#[test]
fn a_whole_document_change_is_one_step() {
    let mut studio = undoable(Cap::DEFAULT);
    studio.piece.place(
        "test".to_owned(),
        RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
        String::new(),
    );
    let before = state(&studio);
    let (doc, current) = (studio.piece.doc.clone(), studio.piece.current());
    studio.piece.doc.layers.clear();
    studio.piece.choose(0);
    studio.piece.record_whole(doc, current);
    let after = state(&studio);
    assert!(studio.undo());
    assert!(state(&studio) == before);
    assert!(studio.redo());
    assert!(state(&studio) == after);
}

/// A warp drag on a noisy 1000 px and 2000 px square layer, centred, in a
/// 1000 × 860 view (about the opening window's) at its fit and at 1×: what one step of the drag costs
/// (the move, its frame, and what hangs off the canvas), and the release.
/// Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture warp_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn warp_timing() {
    let steps = 30;
    for side in [1000, 2000] {
        for fit in [true, false] {
            let mut studio = new_studio();
            studio.camera.set_view(1000.0, 860.0);
            if !fit {
                studio.camera.zoom_at((500.0, 430.0), 1.0);
            }
            let mut rng = fastrand::Rng::with_seed(58);
            let pixels = RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
            studio.piece.place("big".to_owned(), pixels, String::new());
            studio.piece.redraw();
            drop(studio.piece.overhang());
            studio.tool = Kind::Warp;
            let (x, y) = studio.piece.layer().map(|l| (l.props.x as f32, l.props.y as f32)).unwrap_or_default();
            let start = std::time::Instant::now();
            studio.press(x, y);
            let press = start.elapsed().as_secs_f64() * 1000.0;
            assert!(studio.stroke.is_some());
            let mut shown = studio.frame();
            let start = std::time::Instant::now();
            for i in 1..=steps {
                studio.moved(x - 2.0 * i as f32, y - 3.0 * i as f32);
                shown = studio.frame().or(shown);
                drop(studio.piece.overhang());
            }
            let step = start.elapsed().as_secs_f64() * 1000.0 / f64::from(steps);
            let start = std::time::Instant::now();
            studio.release();
            shown = studio.frame().or(shown);
            drop(studio.piece.overhang());
            let release = start.elapsed().as_secs_f64() * 1000.0;
            drop(shown);
            eprintln!(
                "{side} px at zoom {:.2}: press {press:.1} ms, drag step {step:.1} ms, release {release:.1} ms",
                studio.camera.zoom()
            );
        }
    }
}

/// The sizes the tests of any size run at: Promise's 4:5, landscape and
/// portrait the other way, and an odd small one.
const SIZES: [(u32, u32); 4] = [(1600, 2000), (2400, 1600), (1200, 2400), (777, 333)];

/// A studio `size` pixels, undo on, the camera fitted in a 900 × 800 view.
fn sized(size: (u32, u32)) -> Studio {
    let mut studio = Canvas::new(&Kind::ALL, Counted::default(), size).with_undo(Cap::DEFAULT);
    studio.camera.set_view(900.0, 800.0);
    studio
}

/// The view as shown: its size and its pixels, on white.
fn shown(studio: &mut Studio) -> (u32, u32, bool) {
    studio.piece.set_ground(crate::view::Ground::White);
    let image = studio.piece.redraw().and_then(|shown| shown.image.to_rgb8()).expect("a frame");
    let flat = zyme_format::flatten(&studio.piece.doc);
    let white = |c: u8, a: u8| ((u32::from(c) * u32::from(a) + 255 * (255 - u32::from(a)) + 127) / 255) as u8;
    let same = image
        .as_slice()
        .iter()
        .zip(flat.pixels())
        .all(|(shown, p)| (shown.r, shown.g, shown.b) == (white(p[0], p[3]), white(p[1], p[3]), white(p[2], p[3])));
    (image.width(), image.height(), same && *studio.piece.flat() == flat)
}

/// At every size, a picture lands centred and fitted within 65% of it,
/// the view is the piece's size and its flatten, the camera fits it, a
/// Blur reaches the whole canvas, what hangs off its edge shows past it,
/// and Save writes the piece at its own size.
#[test]
fn any_size_places_draws_reaches_and_saves() {
    let dir = std::env::temp_dir().join(format!("zyme-canvas-sizes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    for size in SIZES {
        let (width, height) = size;
        let mut studio = sized(size);
        assert_eq!(studio.piece.size(), size);
        assert!(
            close(studio.camera.to_screen(width as f32 / 2.0, height as f32 / 2.0), (450.0, 400.0)),
            "{size:?} centred"
        );
        let picture = piece::fit(RgbaImage::from_pixel(5000, 3000, image::Rgba([40, 90, 160, 255])), size);
        let (pw, ph) = picture.dimensions();
        assert!(
            pw as f32 <= 0.65 * width as f32 + 0.5 && ph as f32 <= 0.65 * height as f32 + 0.5,
            "{size:?}: {pw} × {ph}"
        );
        assert!(
            pw as f32 >= 0.65 * width as f32 - 1.0 || ph as f32 >= 0.65 * height as f32 - 1.0,
            "{size:?}: as large as fits"
        );
        studio.piece.place("picture".to_owned(), picture, String::new());
        let at = studio.piece.layer_rect();
        // Centred, to the pixel an odd size allows.
        assert!(
            (at.x0 + at.x1 - width as i32).abs() <= 2 && (at.y0 + at.y1 - height as i32).abs() <= 2,
            "{size:?}: {at:?}"
        );
        assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: the view");

        // Blur grows the layer to cover the whole canvas for the stroke.
        brush(&mut studio, Kind::Blur, 40.0);
        studio.press(at.x0 as f32 + 10.0, at.y0 as f32 + 10.0);
        assert_eq!(studio.piece.layer_rect(), at.union(studio.piece.bounds()), "{size:?}: Blur reaches the canvas");
        studio.drag(at.x0 as f32 - 30.0, at.y0 as f32 + 10.0);
        studio.release();
        assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: after the blur");

        // Off the right edge, it hangs off and shows past it.
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.x = width as i32 - 40;
        }
        studio.piece.touch(studio.piece.bounds());
        let rect = studio.piece.layer_rect();
        assert!(studio.piece.overhang().iter().any(|o| o.at == rect), "{size:?}: overhang");
        assert_eq!(shown(&mut studio), (width, height, true), "{size:?}: hanging");

        let path = studio.piece.save(Some(&dir.join(format!("{width}x{height}")))).expect("saved");
        let doc = zyme_format::load(&path).expect("loaded");
        assert_eq!((doc.width, doc.height), size, "saved at its size");
        assert_eq!(zyme_format::flatten(&doc), zyme_format::flatten(&studio.piece.doc));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Canvas size, at every size, grown and shrunk around each of the nine
/// anchors: the layers keep their pixels and move with the anchor (what
/// falls past the new edge hangs off), the view and the camera follow,
/// and it's one undo step that puts back the size, the fit, the view and
/// every layer exactly, and redoes as exactly.
#[test]
fn canvas_size_grows_and_shrinks_around_each_anchor() {
    for size in SIZES {
        for to in [(size.0 + 301, size.1 + 120), (size.0 / 2, size.1 * 2 / 3), (size.1, size.0)] {
            for anchor in piece::Anchor::ALL {
                let mut studio = sized(size);
                let mut rng = fastrand::Rng::with_seed(79);
                let mut noisy = |w: u32, h: u32| {
                    RgbaImage::from_fn(w, h, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]))
                };
                studio.piece.place("low".to_owned(), noisy(size.0 / 2, size.1 / 3), String::new());
                studio.piece.place("hanging".to_owned(), noisy(200, 150), String::new());
                if let Some(layer) = studio.piece.layer_mut() {
                    (layer.props.x, layer.props.y) = (-60, size.1 as i32 - 100);
                }
                studio.piece.touch(studio.piece.bounds());
                shown(&mut studio);
                // The imports came before: only Canvas size is a step.
                studio.piece.set_undo(Some(Cap::DEFAULT));
                let (before, fit) = (state(&studio), (studio.camera.zoom(), studio.camera.origin()));
                let label = format!("{size:?} to {to:?} at {anchor:?}");

                assert!(studio.resize_canvas(to, anchor), "{label}");
                assert_eq!(studio.piece.size(), to, "{label}");
                let along = |part: u8, from: u32, to: u32| match part {
                    0 => 0,
                    1 => (to as i32 - from as i32).div_euclid(2),
                    _ => to as i32 - from as i32,
                };
                let (dx, dy) = (along(anchor.column, size.0, to.0), along(anchor.row, size.1, to.1));
                let after = state(&studio);
                for ((was, pixels), (now, kept)) in before.iter().zip(&after) {
                    assert!(pixels == kept, "{label}: pixels kept");
                    assert_eq!((now.x, now.y), (was.x + dx, was.y + dy), "{label}: moved with the anchor");
                }
                assert_eq!(studio.camera.canvas(), (to.0 as f32, to.1 as f32), "{label}");
                assert!(
                    close(studio.camera.to_screen(to.0 as f32 / 2.0, to.1 as f32 / 2.0), (450.0, 400.0)),
                    "{label}: refitted"
                );
                assert_eq!(shown(&mut studio), (to.0, to.1, true), "{label}: the view");
                let canvas = studio.piece.bounds();
                let hanging = studio
                    .piece
                    .doc
                    .layers
                    .iter()
                    .filter(|layer| {
                        let at =
                            Rect::sized(layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height());
                        canvas.union(at) != canvas
                    })
                    .count();
                assert_eq!(studio.piece.overhang().len(), hanging, "{label}: what falls off hangs off");
                assert!(studio.piece.unsaved);

                assert!(studio.undo(), "{label}: undoes");
                assert!(state(&studio) == before, "{label}: undone, byte for byte");
                assert_eq!(studio.piece.size(), size);
                assert_eq!((studio.camera.zoom(), studio.camera.origin()), fit, "{label}: the old fit");
                assert_eq!(shown(&mut studio), (size.0, size.1, true), "{label}: undone view");
                assert!(!studio.undo(), "{label}: one step");
                assert!(studio.redo(), "{label}: redoes");
                assert!(state(&studio) == after, "{label}: redone, byte for byte");
                assert_eq!(studio.camera.canvas(), (to.0 as f32, to.1 as f32));
                assert_eq!(shown(&mut studio), (to.0, to.1, true), "{label}: redone view");
                assert_eq!(studio.piece.history_bytes(), 0, "{label}: it keeps no pixels");
            }
        }
    }
}

/// Canvas size waits for a press to end, and the same size is no change.
#[test]
fn canvas_size_waits_for_the_press() {
    let mut studio = sized((1600, 2000));
    studio.piece.place(
        "test".to_owned(),
        RgbaImage::from_pixel(200, 200, image::Rgba([90, 90, 90, 255])),
        String::new(),
    );
    assert!(!studio.resize_canvas((1600, 2000), piece::Anchor::CENTRE), "the same size");
    studio.press(800.0, 1000.0);
    assert!(!studio.resize_canvas((2000, 2000), piece::Anchor::CENTRE), "not mid-drag");
    studio.release();
    assert!(studio.resize_canvas((2000, 2000), piece::Anchor::CENTRE));
    assert_eq!(studio.piece.size(), (2000, 2000));
    // New at another size starts there, refitted, with no history.
    studio.clear((2560, 1440));
    assert_eq!((studio.piece.size(), studio.camera.canvas()), ((2560, 1440), (2560.0, 1440.0)));
    assert!(!studio.piece.can_undo());
}

/// Every layer's props and pixels, and which is current: the piece as
/// undo must put it back.
fn layers(studio: &Studio) -> (Vec<(zyme_format::LayerProps, RgbaImage)>, Option<usize>) {
    let layers = studio.piece.doc.layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone())).collect();
    (layers, studio.piece.current())
}

/// A stack of three with the middle one current, and undo on.
fn selecting() -> Studio {
    let mut studio = studio_with_a_stack().with_undo(Cap::DEFAULT);
    studio.piece.choose(2);
    studio
}

/// The canvas's mask with `rect` selected, white.
fn mask(rect: Rect) -> GrayImage {
    GrayImage::from_fn(SIZE.0, SIZE.1, |x, y| {
        let inside = (rect.x0..rect.x1).contains(&(x as i32)) && (rect.y0..rect.y1).contains(&(y as i32));
        image::Luma([if inside { 255 } else { 0 }])
    })
}

/// Select all, Deselect, Invert and Feather change the selection and
/// nothing else: no step, no change to the piece.
#[test]
fn selection_operations_change_only_the_selection() {
    let mut studio = selecting();
    let before = layers(&studio);
    assert!(studio.selection().is_none());
    assert!(studio.selecting(SelectKey::All));
    assert_eq!(studio.selection().map(Selection::bounds), Some(studio.piece.bounds()));
    assert!(studio.selecting(SelectKey::Invert));
    assert!(studio.selection().is_none(), "everything inverted is nothing");
    assert!(studio.selecting(SelectKey::Invert), "nothing inverted is everything");
    assert!(studio.selection().is_some());
    assert!(studio.selecting(SelectKey::Deselect));
    assert!(!studio.selecting(SelectKey::Deselect), "nothing to deselect");
    assert!(!studio.selecting(SelectKey::Feather), "nothing to feather");
    let rect = Rect::sized(700, 900, 200, 160);
    assert!(studio.select(mask(rect), Combine::Replace));
    studio.feather = 6.0;
    assert!(studio.selecting(SelectKey::Feather));
    let soft = studio.selection().expect("feathered");
    assert!(soft.at(700, 980) > 0 && soft.at(700, 980) < 255, "the edge is soft");
    assert_eq!(soft.at(800, 980), 255);
    assert!(!studio.select(GrayImage::new(10, 10), Combine::Replace), "another size");
    assert!(layers(&studio) == before, "the piece is untouched");
    assert!(!studio.piece.can_undo(), "no step");
}

/// Delete, Copy and Cut each work on the current layer only, are one
/// step each, and undo and redo byte for byte; with nothing selected,
/// only Copy does anything (it duplicates the layer). The selection runs off
/// the layer's left edge, so the new layer is trimmed to both.
#[test]
fn delete_copy_and_cut_are_one_step_each() {
    for key in [SelectKey::Delete, SelectKey::Copy, SelectKey::Cut] {
        let mut studio = selecting();
        if key == SelectKey::Copy {
            // With nothing selected, Copy duplicates the layer ([102]).
            assert!(studio.selecting(key), "Copy: nothing selected duplicates");
            assert!(studio.undo());
        } else {
            assert!(!studio.selecting(key), "{key:?}: nothing selected");
        }
        let source = studio.piece.layer_rect();
        let rect = Rect { x0: source.x0 - 20, y0: source.y0 + 30, x1: source.x0 + 60, y1: source.y0 + 80 };
        studio.select(mask(rect), Combine::Replace);
        let before = layers(&studio);
        assert!(studio.selecting(key), "{key:?}");
        let after = layers(&studio);
        assert!(studio.piece.unsaved);
        let count = before.0.len();
        let inside = (source.x0 + 10, source.y0 + 50);
        assert!(before.0[..2] == after.0[..2], "{key:?}: the layers below untouched");
        match key {
            SelectKey::Delete => {
                assert_eq!(after.0.len(), count);
                assert_eq!(alpha_at(&studio, inside.0, inside.1), 0, "cleared");
            }
            _ => {
                assert_eq!(after.0.len(), count + 1, "{key:?}: a layer added");
                assert_eq!(after.1, Some(3), "{key:?}: directly above, and worked on");
                assert_eq!(studio.piece.layer_rect(), rect.intersect(source), "{key:?}: trimmed, where it was");
                let (copied, from) = (&after.0[3], &before.0[2]);
                assert_eq!((copied.0.blend, copied.0.opacity), (from.0.blend, from.0.opacity));
                let (lx, ly) = ((inside.0 - source.x0) as u32, (inside.1 - source.y0) as u32);
                let (cx, cy) =
                    ((inside.0 - rect.intersect(source).x0) as u32, (inside.1 - rect.intersect(source).y0) as u32);
                assert_eq!(copied.1.get_pixel(cx, cy), from.1.get_pixel(lx, ly), "{key:?}: the pixels themselves");
                let left = after.0[2].1.get_pixel(lx, ly)[3];
                assert_eq!(
                    left == 0,
                    key == SelectKey::Cut || from.1.get_pixel(lx, ly)[3] == 0,
                    "{key:?}: cut clears, copy keeps"
                );
            }
        }
        assert!(studio.undo(), "{key:?}: undoes");
        assert!(layers(&studio) == before, "{key:?}: undone, byte for byte");
        assert!(!studio.piece.can_undo(), "{key:?}: one step");
        assert!(studio.redo(), "{key:?}: redoes");
        assert!(layers(&studio) == after, "{key:?}: redone, byte for byte");
        assert!(studio.selection().is_some(), "{key:?}: the selection stays");
    }
}

/// Nothing selected of the layer is nothing done; a selection doesn't
/// outlive New or a Canvas size.
#[test]
fn the_selection_ends_with_the_canvas() {
    let mut studio = selecting();
    studio.select(mask(Rect::sized(0, 0, 10, 10)), Combine::Replace);
    for key in [SelectKey::Delete, SelectKey::Copy, SelectKey::Cut] {
        assert!(!studio.selecting(key), "{key:?}: nothing of the layer");
    }
    assert!(!studio.piece.can_undo());
    let changes = studio.selection_changes();
    assert!(studio.resize_canvas((1800, 2000), piece::Anchor::CENTRE));
    assert!(studio.selection().is_none(), "Canvas size drops it");
    assert_ne!(studio.selection_changes(), changes, "and the ants know");
    studio.selecting(SelectKey::All);
    studio.clear(SIZE);
    assert!(studio.selection().is_none(), "New drops it");
    studio.selecting(SelectKey::All);
    assert_eq!(studio.pointer_down(10.0, 10.0, true), None, "a pan");
    assert!(!studio.selecting(SelectKey::Deselect), "not during a press");
}

/// Photoshop's modifiers and modes ([96]): Alt subtracts and Shift +
/// Alt intersects, as Mod and Shift + Mod do; with none held, the
/// panel's mode decides, and a click no longer deselects under Add.
#[test]
fn alt_and_the_panel_mode_meet_the_selection() {
    let mut studio = outlining(Kind::Marquee);
    let (a, b) = (on_screen(&studio, 100.0, 100.0), on_screen(&studio, 300.0, 300.0));
    outline_drag(&mut studio, a, b, false, false);
    let whole = selected(&studio);
    let (c, d) = (on_screen(&studio, 200.0, 100.0), on_screen(&studio, 300.0, 300.0));
    studio.alt.set(true);
    outline_drag(&mut studio, c, d, false, false);
    let left = selected(&studio);
    assert!(left > 0 && left < whole * 3 / 5, "Alt subtracts: {left} of {whole}");
    outline_drag(&mut studio, a, b, false, false);
    studio.alt.set(false);
    outline_drag(&mut studio, a, b, false, false);
    studio.alt.set(true);
    outline_drag(&mut studio, c, d, true, false);
    studio.alt.set(false);
    assert!(selected(&studio) < whole * 3 / 5, "Shift + Alt intersects");
    studio.combine = Combine::Add;
    outline_drag(&mut studio, a, b, false, false);
    assert_eq!(selected(&studio), whole, "the panel's Add, with nothing held");
    studio.pointer_down(a.0 + 400.0, a.1 + 400.0, false);
    studio.pointer_up();
    assert!(studio.selection().is_some(), "a click under Add keeps it");
    studio.combine = Combine::Subtract;
    studio.shift.set(true);
    outline_drag(&mut studio, c, d, true, false);
    assert_eq!(selected(&studio), whole, "Shift held overrides the panel");
}

/// Reselect brings back what Deselect dropped, once.
#[test]
fn reselect_brings_back_the_dropped_selection() {
    let mut studio = selecting();
    assert!(!studio.selecting(SelectKey::Reselect), "nothing dropped");
    studio.select(mask(Rect::sized(40, 60, 100, 80)), Combine::Replace);
    let before = studio.selection().map(|s| s.mask().clone());
    assert!(studio.selecting(SelectKey::Deselect));
    assert!(studio.selecting(SelectKey::Reselect));
    assert_eq!(studio.selection().map(|s| s.mask().clone()), before);
    assert!(!studio.selecting(SelectKey::Reselect), "only once");
}

/// A layer's alpha or its mask loads as a selection where the layer
/// sits, met as asked ([96]).
#[test]
fn a_layer_or_its_mask_loads_as_a_selection() {
    let mut studio = selecting();
    let rect = studio.piece.layer_rect();
    let index = studio.piece.current().expect("a layer");
    assert!(!studio.load_selection(index, true, Combine::Replace), "no mask to load");
    assert!(studio.load_selection(index, false, Combine::Replace));
    let loaded = studio.selection().expect("the layer's alpha").bounds();
    assert_eq!(rect.intersect(loaded), loaded, "inside the layer");
    let half = Rect { x1: (rect.x0 + rect.x1) / 2, ..rect };
    studio.select(mask(half), Combine::Replace);
    assert!(studio.mask_op(mask::MaskOp::AddHidden), "hides the selection");
    let layer = studio.piece.layer().expect("a layer");
    assert_eq!(layer.mask.as_ref().map(|m| m.at(0, 0)), Some(0), "hidden inside the selection");
    studio.selecting(SelectKey::Deselect);
    assert!(studio.load_selection(index, true, Combine::Replace));
    let from_mask = studio.selection().expect("the mask");
    assert_eq!((from_mask.at(half.x0 + 1, half.y0 + 1), from_mask.at(half.x1 + 1, half.y0 + 1)), (0, 255));
    assert!(studio.load_selection(index, true, Combine::Subtract));
    assert!(studio.selection().is_none(), "the mask taken from itself is nothing");
}

/// Viewing a mask alone draws it as grey over the whole canvas, and
/// choosing another layer ends it.
#[test]
fn a_mask_is_viewed_alone() {
    let mut studio = selecting();
    assert!(studio.piece.add_mask(None, true), "all black");
    studio.piece.redraw();
    assert!(studio.piece.view_mask(true));
    assert!(studio.piece.viewing_mask());
    studio.piece.redraw().expect("redrawn whole");
    assert_eq!(studio.piece.flat().get_pixel(0, 0).0, [0, 0, 0, 255], "the mask's outside is its default, black");
    assert!(studio.piece.view_mask(false));
    studio.piece.redraw().expect("redrawn whole");
    assert_ne!(studio.piece.flat().get_pixel(0, 0).0, [0, 0, 0, 255], "the piece again");
    studio.piece.view_mask(true);
    studio.piece.choose(0);
    assert!(!studio.piece.viewing_mask(), "another layer ends it");
}

/// A selection tool's drag on the screen from `from` to `to` (screen
/// pixels), across and then down, with Shift (`shift`) and Mod
/// (`command`) at the press: a marquee from corner to corner, a freehand
/// lasso a right triangle.
fn outline_drag(studio: &mut Studio, from: (f32, f32), to: (f32, f32), shift: bool, command: bool) {
    studio.shift.set(shift);
    studio.pointer_down(from.0, from.1, command);
    let turn = (to.0, from.1);
    for (a, b) in [(from, turn), (turn, to)] {
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            studio.pointer_moved(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t);
        }
    }
    studio.pointer_up();
    studio.shift.set(false);
}

/// The screen point of the canvas point (`x`, `y`).
fn on_screen(studio: &Studio, x: f32, y: f32) -> (f32, f32) {
    let (ox, oy) = studio.camera.origin();
    (ox + x * studio.camera.zoom(), oy + y * studio.camera.zoom())
}

/// How many canvas pixels are selected at least half.
fn selected(studio: &Studio) -> usize {
    studio.selection().map_or(0, |selection| selection.mask().iter().filter(|&&m| m >= 128).count())
}

/// A studio at zoom 1 with a stack, undo on, for the selection tools.
fn outlining(tool: Kind) -> Studio {
    let mut studio = selecting();
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    studio.tool = tool;
    studio
}

/// Marquee in each shape and freehand Lasso replace, add to (Shift),
/// subtract from (Mod) and intersect with (both) the selection, touching
/// nothing of the piece and making no step.
#[test]
fn each_dragged_outline_replaces_adds_and_subtracts() {
    for (tool, shape) in
        [(Kind::Marquee, Shape::Rectangle), (Kind::Marquee, Shape::Ellipse), (Kind::Lasso, Shape::Rectangle)]
    {
        let mut studio = outlining(tool);
        studio.marquee.shape = shape;
        studio.marquee.finish.anti_alias = false;
        studio.lasso.finish.anti_alias = false;
        let before = layers(&studio);
        let zoom = studio.camera.zoom();
        let (a, b) = (on_screen(&studio, 100.0, 100.0), on_screen(&studio, 500.0, 400.0));
        outline_drag(&mut studio, a, b, false, false);
        let one = selected(&studio);
        assert!(one > 0, "{tool:?} {shape:?}: something selected");
        let selection = studio.selection().expect("selected");
        match (tool, shape) {
            (Kind::Marquee, Shape::Rectangle) => {
                assert_eq!(selection.bounds(), Rect { x0: 100, y0: 100, x1: 500, y1: 400 })
            }
            (Kind::Marquee, Shape::Ellipse) => {
                assert_eq!(selection.at(300, 250), 255, "the middle");
                assert_eq!(selection.at(105, 105), 0, "the box's corner");
            }
            // Across, down, and straight back.
            _ => {
                assert_eq!(selection.at(450, 150), 255, "inside");
                assert_eq!(selection.at(150, 350), 0, "past the closing line");
            }
        }
        let (c, d) = (on_screen(&studio, 400.0, 300.0), on_screen(&studio, 800.0, 700.0));
        outline_drag(&mut studio, c, d, true, false);
        let added = selected(&studio);
        assert!(added > one, "{tool:?} {shape:?}: Shift adds");
        outline_drag(&mut studio, c, d, false, true);
        let taken = selected(&studio);
        assert!(taken < added && taken <= one, "{tool:?} {shape:?}: Mod subtracts ({taken} of {added})");
        outline_drag(&mut studio, a, b, false, false);
        outline_drag(&mut studio, c, d, true, true);
        assert!(selected(&studio) < one, "{tool:?} {shape:?}: both intersect");
        assert!(layers(&studio) == before, "{tool:?} {shape:?}: the piece untouched");
        assert!(!studio.piece.can_undo(), "{tool:?} {shape:?}: no step");
        assert!((studio.camera.zoom() - zoom).abs() < f32::EPSILON, "Mod didn't pan or zoom");
    }
}

/// A freehand lasso follows the drag and closes straight back.
#[test]
fn a_freehand_lasso_follows_the_drag() {
    let mut studio = outlining(Kind::Lasso);
    studio.lasso.finish.anti_alias = false;
    let points = [(200.0, 200.0), (600.0, 200.0), (600.0, 600.0)];
    let screen: Vec<(f32, f32)> = points.iter().map(|&(x, y)| on_screen(&studio, x, y)).collect();
    studio.pointer_down(screen[0].0, screen[0].1, false);
    for pair in screen.windows(2) {
        for i in 1..=20 {
            let t = i as f32 / 20.0;
            studio.pointer_moved(pair[0].0 + (pair[1].0 - pair[0].0) * t, pair[0].1 + (pair[1].1 - pair[0].1) * t);
        }
    }
    assert!(studio.outlining() && studio.outline_dashes().iter().any(|set| !set.is_empty()), "it shows as it's drawn");
    studio.pointer_up();
    assert!(!studio.outlining());
    let area = selected(&studio) as f32;
    assert!((area - 80_000.0).abs() < 1000.0, "half of 400 × 400: {area}");
    let selection = studio.selection().expect("selected");
    assert_eq!(selection.at(550, 250), 255);
    assert_eq!(selection.at(250, 550), 0, "past the closing line");
}

/// A polygon lasso: clicks add corners, a click on the first closes it,
/// Enter closes it, Esc cancels it, Backspace takes its last corner off;
/// between clicks it follows the pointer, and Mod at its first click
/// subtracts.
#[test]
fn a_polygon_lasso_closes_on_its_first_corner_or_enter() {
    let mut studio = outlining(Kind::Lasso);
    studio.lasso.trace = Trace::Polygon;
    studio.lasso.finish.anti_alias = false;
    let corners = [(100.0, 100.0), (500.0, 100.0), (500.0, 500.0), (100.0, 500.0)];
    let click = |studio: &mut Studio, (x, y): (f32, f32), command: bool| {
        let (sx, sy) = on_screen(studio, x, y);
        studio.pointer_down(sx, sy, command);
        studio.pointer_up();
    };
    for &corner in &corners {
        click(&mut studio, corner, false);
        assert!(studio.tracing(), "open between clicks");
        assert!(studio.abandonable(), "Esc can cancel it");
    }
    let (hx, hy) = on_screen(&studio, 300.0, 600.0);
    assert_eq!(studio.pointer_moved(hx, hy), Moved::Frame, "the pointer reaches it without a press");
    assert!(studio.outline_dashes().iter().any(|set| set.contains("600.0")));
    click(&mut studio, (104.0, 97.0), false);
    assert!(!studio.tracing(), "closed on its first corner");
    assert_eq!(selected(&studio), 400 * 400);

    // Enter closes; Mod at the first click subtracts.
    for &corner in &[(200.0, 200.0), (300.0, 200.0), (300.0, 300.0)] {
        click(&mut studio, corner, corner == (200.0, 200.0));
    }
    assert!(studio.key(CanvasKey::Close));
    assert!(!studio.tracing());
    assert!(selected(&studio) < 400 * 400 && selected(&studio) > 400 * 400 - 6000, "a triangle taken out");

    // Esc cancels, and the selection stays.
    let before = selected(&studio);
    for &corner in &corners[..3] {
        click(&mut studio, corner, false);
    }
    // Backspace takes corners off down to the first ([163]).
    assert!(studio.anchoring());
    assert!(studio.key(CanvasKey::Unanchor) && studio.key(CanvasKey::Unanchor));
    assert!(!studio.key(CanvasKey::Unanchor), "only the first corner");
    assert!(studio.tracing());
    assert!(studio.key(CanvasKey::BackOut));
    assert!(!studio.tracing() && !studio.outlining());
    assert_eq!(selected(&studio), before);
    assert!(!studio.key(CanvasKey::Close), "nothing to close");

    // Another tool, or the other mode, drops an open one.
    click(&mut studio, (10.0, 10.0), false);
    assert!(studio.tracing());
    assert!(studio.choose_tool(Kind::Marquee));
    assert!(!studio.outlining());
}

/// A drag under 6 screen px a side is a click: without a modifier it
/// deselects, with one it does nothing; at a lower zoom the same canvas
/// drag is smaller on screen.
#[test]
fn a_small_drag_is_a_click_that_deselects() {
    for tool in [Kind::Marquee, Kind::Lasso] {
        let mut studio = outlining(tool);
        studio.selecting(SelectKey::All);
        let a = on_screen(&studio, 300.0, 300.0);
        outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 4.0), true, false);
        assert!(studio.selection().is_some(), "{tool:?}: Shift + click does nothing");
        outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 4.0), false, true);
        assert!(studio.selection().is_some(), "{tool:?}: Mod + click does nothing");
        outline_drag(&mut studio, a, (a.0 + 5.0, a.1 + 5.0), false, false);
        assert!(studio.selection().is_none(), "{tool:?}: a click deselects");
        studio.marquee.shape = Shape::Rectangle;
        outline_drag(&mut studio, a, (a.0 + 7.0, a.1 + 3.0), false, false);
        assert!(studio.selection().is_some(), "{tool:?}: 7 px across is a drag");
    }
}

/// Mod with a selection tool subtracts and never pans; Space still pans;
/// and the hand shows only for Space.
#[test]
fn mod_subtracts_and_space_still_pans() {
    let mut studio = outlining(Kind::Marquee);
    studio.hand.key(NavKey::Control, true);
    assert!(!studio.hand_out(), "no grab cursor for Mod");
    assert_eq!(studio.pointer_down(10.0, 10.0, true), Some(Pressed::Started));
    assert!(!studio.panning());
    studio.pointer_up();
    studio.hand.key(NavKey::Control, false);
    studio.hand.key(NavKey::Space, true);
    assert!(studio.hand_out());
    assert_eq!(studio.pointer_down(10.0, 10.0, false), None);
    assert!(studio.panning());
    studio.pointer_up();
    studio.hand.key(NavKey::Space, false);
    studio.tool = Kind::Blur;
    studio.hand.key(NavKey::Control, true);
    assert!(studio.hand_out(), "Mod is the hand to every other tool");
}

/// Esc during a marquee's drag cancels it; the selection is as it was.
#[test]
fn esc_cancels_a_marquee_drag() {
    let mut studio = outlining(Kind::Marquee);
    studio.pointer_down(100.0, 100.0, false);
    studio.pointer_moved(300.0, 300.0);
    assert!(studio.abandonable());
    studio.back_out();
    assert!(!studio.pressing() && !studio.outlining());
    studio.pointer_moved(400.0, 400.0);
    studio.pointer_up();
    assert!(studio.selection().is_none());
}

/// The tools need no layer, and their feather reaches the mask; the
/// selection's operations work on what they make.
#[test]
fn the_operations_work_on_what_the_tools_make() {
    let mut empty = Canvas::new(&Kind::ALL, Counted::default(), SIZE);
    empty.tool = Kind::Marquee;
    assert_eq!(empty.press(10.0, 10.0), Pressed::Started, "no layer needed");
    empty.drag(400.0, 400.0);
    empty.release();
    assert!(empty.selection().is_some());

    let mut studio = outlining(Kind::Marquee);
    studio.marquee.finish.feather = 5.0;
    let source = studio.piece.layer_rect();
    let (a, b) = (
        on_screen(&studio, source.x0 as f32 + 20.0, source.y0 as f32 + 20.0),
        on_screen(&studio, source.x0 as f32 + 120.0, source.y0 as f32 + 90.0),
    );
    outline_drag(&mut studio, a, b, false, false);
    let edge = studio.selection().map_or(0, |s| s.at(source.x0 + 20, source.y0 + 50));
    assert!(edge > 0 && edge < 255, "feathered: {edge}");
    let count = studio.piece.doc.layers.len();
    assert!(studio.selecting(SelectKey::Copy));
    assert_eq!(studio.piece.doc.layers.len(), count + 1, "copied up");
    studio.piece.choose(2);
    assert!(studio.selecting(SelectKey::Delete));
    assert!(studio.selecting(SelectKey::Invert));
    assert!(studio.selecting(SelectKey::Feather));
    assert!(studio.selecting(SelectKey::Cut));
    assert!(studio.undo() && studio.undo() && studio.undo());
}

/// A layer's props, pixels and mask (its place, default, switch and
/// pixels), for comparing byte for byte.
type Masked = Vec<(zyme_format::LayerProps, RgbaImage, Option<(i32, i32, u8, bool, GrayImage)>)>;

fn masked(studio: &Studio) -> Masked {
    studio
        .piece
        .doc
        .layers
        .iter()
        .map(|layer| {
            let mask = layer.mask.as_ref().map(|m| (m.x, m.y, m.default, m.enabled, m.pixels().clone()));
            (layer.props.clone(), layer.pixels().clone(), mask)
        })
        .collect()
}

/// The single 200 × 200 layer (700..900 × 900..1100) with undo on, a
/// mask hiding its right half (from a selection), and the mask
/// targeted.
fn masked_studio() -> Studio {
    let mut studio = studio_with_a_layer();
    studio.piece.set_undo(Some(Cap::DEFAULT));
    assert!(studio.select(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 }), Combine::Replace));
    let selection = studio.selection.take();
    assert!(studio.piece.add_mask(selection.as_ref(), false));
    assert!(studio.piece.target_mask(true));
    // Undo starts here, with nothing to undo.
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio
}

/// The current layer's mask at (`x`, `y`) on the canvas.
fn mask_at(studio: &Studio, x: i32, y: i32) -> u8 {
    let Some(layer) = studio.piece.layer() else { return 0 };
    layer.mask.as_ref().map_or(255, |m| m.at(i64::from(x - layer.props.x), i64::from(y - layer.props.y)))
}

/// While the mask is targeted every brush paints the mask, never the
/// pixels: Erase conceals; the Brush paints its foreground, white showing
/// ([153]); Blur softens its edge; Smudge smears it; Noise grains it. Each
/// is one step that undoes.
#[test]
fn every_brush_paints_a_targeted_mask() {
    let mut studio = masked_studio();
    let pixels = studio.piece.layer().map(|layer| layer.pixels().clone());
    assert_eq!((mask_at(&studio, 750, 1000), mask_at(&studio, 850, 1000)), (255, 0));

    brush(&mut studio, Kind::Erase, 30.0);
    drag_stroke(&mut studio, (720.0, 950.0), (760.0, 950.0), 6);
    assert_eq!(mask_at(&studio, 740, 950), 0, "erase conceals");
    assert_eq!(zyme_format::flatten(&studio.piece.doc).get_pixel(740, 950)[3], 0);
    studio.greys = Greys::DEFAULT.swapped();
    brush(&mut studio, Kind::Brush, 30.0);
    drag_stroke(&mut studio, (840.0, 1050.0), (880.0, 1050.0), 6);
    assert_eq!(mask_at(&studio, 860, 1050), 255, "the Brush's white shows");
    studio.greys = Greys::DEFAULT;

    let before = mask_at(&studio, 795, 1000);
    brush(&mut studio, Kind::Blur, 60.0);
    drag_stroke(&mut studio, (800.0, 980.0), (800.0, 1020.0), 6);
    let (inside, outside) = (mask_at(&studio, 795, 1000), mask_at(&studio, 805, 1000));
    assert!(inside < before && outside > 0, "blur softens the edge: {inside}, {outside}");

    let edge = mask_at(&studio, 815, 1080);
    brush(&mut studio, Kind::Smudge, 40.0);
    drag_stroke(&mut studio, (770.0, 1080.0), (840.0, 1080.0), 30);
    assert!(mask_at(&studio, 815, 1080) > edge, "smudge smears white into the black");

    let mask_before = studio.piece.layer().and_then(|layer| layer.mask.clone());
    brush(&mut studio, Kind::Noise, 60.0);
    drag_stroke(&mut studio, (730.0, 1040.0), (770.0, 1040.0), 6);
    let mask_after = studio.piece.layer().and_then(|layer| layer.mask.clone());
    assert!(mask_before.zip(mask_after).is_some_and(|(a, b)| !a.same(&b)), "noise grains it");

    assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == pixels, "the pixels are untouched");
    studio.piece.redraw();
    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "the view is the flatten");
    for _ in 0..5 {
        assert!(studio.undo());
    }
    assert_eq!((mask_at(&studio, 740, 950), mask_at(&studio, 850, 1000)), (255, 0), "all undone");
    assert!(studio.piece.on_mask(), "undo leaves the mask targeted");
    // Back on the pixels, Erase erases them.
    assert!(studio.piece.target_mask(false));
    brush(&mut studio, Kind::Erase, 30.0);
    drag_stroke(&mut studio, (720.0, 950.0), (760.0, 950.0), 6);
    assert_eq!(alpha_at(&studio, 740, 950), 0);
    assert_eq!(mask_at(&studio, 740, 950), 255);
}

/// The mask Brush ([153]): black (the default) hides and white shows,
/// in greys between at the opacity, each stroke one undo step; swapped
/// and reset as X and D do. Off a mask it misses and marks nothing, and
/// `take_brush` puts it in hand with a chosen foreground.
#[test]
fn the_brush_paints_its_grey_onto_a_targeted_mask() {
    let mut studio = masked_studio();
    let pixels = studio.piece.layer().map(|layer| layer.pixels().clone());
    assert_eq!(studio.greys, Greys { fore: 0, back: 255 }, "black over white");

    brush(&mut studio, Kind::Brush, 30.0);
    studio.settings[Kind::Brush as usize].softness = 0.0;
    drag_stroke(&mut studio, (720.0, 950.0), (760.0, 950.0), 6);
    assert_eq!(mask_at(&studio, 740, 950), 0, "black hides");
    studio.greys = studio.greys.swapped();
    assert_eq!(studio.greys, Greys { fore: 255, back: 0 }, "X swaps");
    drag_stroke(&mut studio, (840.0, 950.0), (880.0, 950.0), 6);
    assert_eq!(mask_at(&studio, 860, 950), 255, "white reveals");
    // At half opacity a stroke goes halfway to its grey.
    studio.settings[Kind::Brush as usize].strength = 0.5;
    drag_stroke(&mut studio, (840.0, 1050.0), (880.0, 1050.0), 6);
    assert!((126..=129).contains(&mask_at(&studio, 860, 1050)), "half opacity: {}", mask_at(&studio, 860, 1050));
    assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == pixels, "the pixels are untouched");
    studio.piece.redraw();
    assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "the view is the flatten");

    // Each stroke one undo step.
    assert!(studio.undo());
    assert_eq!(mask_at(&studio, 860, 1050), 0);
    assert!(studio.undo());
    assert_eq!(mask_at(&studio, 860, 950), 0);
    assert!(studio.undo());
    assert_eq!(mask_at(&studio, 740, 950), 255, "all undone");
    assert!(!studio.undo(), "three strokes, three steps");
    assert_eq!(Greys::default(), Greys::DEFAULT, "D resets");

    // Off the mask the Brush misses, and nothing is recorded.
    assert!(studio.piece.target_mask(false));
    assert!(matches!(studio.press(740.0, 950.0), Pressed::Missed));
    assert!(!studio.pressing() && !studio.piece.can_undo(), "nothing marked");

    // An app puts it in hand with white to paint.
    assert!(studio.piece.target_mask(true));
    studio.tool = Kind::Move;
    assert!(studio.take_brush(255));
    assert_eq!((studio.tool, studio.greys), (Kind::Brush, Greys { fore: 255, back: 0 }));
    let mut promise = Canvas::new(&[Kind::Move, Kind::Erase], Unlimited, SIZE);
    assert!(!promise.take_brush(255), "an app without the Brush");
    assert_eq!(promise.greys, Greys::DEFAULT);
}

/// [442]: while an app softens, the mask Brush feathers the mask under
/// its stroke as `brushCore.js`'s `soften` does: towards the blur of the
/// mask as the press found it (sigma half the dab's radius), at the
/// stroke's strength, so a hard stroke at full strength along the edge
/// leaves the mask's blur there and nothing past the dab. One undo step;
/// the pixels untouched; the view the flatten. Off the mask it misses.
#[test]
fn soften_feathers_a_mask_s_edge_as_brush_core_does() {
    for strength in [1.0, 0.5] {
        let mut studio = masked_studio();
        studio.soften = true;
        let pixels = studio.piece.layer().map(|layer| layer.pixels().clone());
        let before = mask_of(&studio);
        // Hard, 40 px across: sigma 10, the layer's corner at (700, 900).
        mask_brush(&mut studio, Kind::Brush, 40.0, strength);
        drag_stroke(&mut studio, (800.0, 960.0), (800.0, 1040.0), 8);
        let after = mask_of(&studio);
        let blurred = reveal::blur(&mask::proxy(&before), 10.0);
        let mut feathered = 0;
        for (x, y, pixel) in after.enumerate_pixels() {
            let value = pixel[0];
            let (cx, cy) = (x as f32 + 0.5 - 100.0, y as f32 + 0.5);
            let off = cx.hypot(cy - cy.clamp(60.0, 140.0));
            let was = before.get_pixel(x, y)[0];
            if off > 21.0 {
                assert_eq!(value, was, "past the dab, unchanged at ({x}, {y})");
            } else if off < 18.0 {
                let want = reveal::soften([was; 4], blurred.get_pixel(x, y).0, 1.0, strength)[0];
                assert!(value.abs_diff(want) <= 1, "({x}, {y}) at {strength}: {value}, not {want}");
                feathered += usize::from(value != was);
            }
        }
        assert!(feathered > 1000, "the edge feathered: {feathered}");
        let (inside, outside) = (after.get_pixel(95, 100)[0], after.get_pixel(105, 100)[0]);
        assert!(255 > inside && inside > outside && outside > 0, "a ramp across the edge: {inside}, {outside}");
        assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == pixels, "the pixels are untouched");
        assert!(shows_the_flatten(&mut studio), "it exports as shown");
        assert!(studio.undo());
        assert!(mask_of(&studio) == before, "one step, undone");
        assert!(!studio.undo());
    }
    // Off the mask the Brush misses, softening or not.
    let mut studio = masked_studio();
    studio.soften = true;
    assert!(studio.piece.target_mask(false));
    studio.tool = Kind::Brush;
    assert!(matches!(studio.press(740.0, 950.0), Pressed::Missed));
}

/// Every mask command, a mask stroke, and Move, resize and warp carrying
/// the mask: each one step, undone and redone byte for byte (the mask
/// included), with the view the whole flatten.
#[test]
fn mask_commands_and_carried_masks_undo_exactly() {
    let mut studio = studio_with_a_layer();
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    studio.piece.set_undo(Some(Cap::DEFAULT));
    let mut states = vec![masked(&studio)];
    let gestures: [Gesture; 14] = [
        ("add", Box::new(|s| assert!(s.piece.add_mask(None, false)))),
        ("from selection", Box::new(|s| assert!(s.piece.mask_from_selection(&mask_selection())))),
        ("disable", Box::new(|s| assert!(s.piece.toggle_mask()))),
        ("enable", Box::new(|s| assert!(s.piece.toggle_mask()))),
        ("invert", Box::new(|s| assert!(s.piece.invert_mask()))),
        (
            "paint",
            Box::new(|s| {
                assert!(s.piece.target_mask(true));
                brush(s, Kind::Erase, 30.0);
                drag_stroke(s, (720.0, 950.0), (880.0, 950.0), 8);
                s.piece.target_mask(false);
            }),
        ),
        (
            "move",
            Box::new(|s| {
                s.tool = Kind::Move;
                stroke(s, (800.0, 1000.0), (870.0, 955.0));
            }),
        ),
        (
            "resize",
            Box::new(|s| {
                s.tool = Kind::Move;
                drag_handle(s, Handle::BottomRight, (60.0, 25.0))
            }),
        ),
        (
            "warp",
            Box::new(|s| {
                s.tool = Kind::Warp;
                drag_node(s, 5, (40.0, -30.0))
            }),
        ),
        (
            "warp again",
            Box::new(|s| {
                s.tool = Kind::Warp;
                drag_node(s, 0, (-30.0, -20.0))
            }),
        ),
        (
            "smudge the pixels",
            Box::new(|s| {
                brush(s, Kind::Smudge, 40.0);
                let r = s.piece.layer_rect();
                drag_stroke(s, (r.x0 as f32 + 20.0, r.y0 as f32 + 30.0), (r.x0 as f32 - 60.0, r.y0 as f32), 20)
            }),
        ),
        ("apply", Box::new(|s| assert!(s.piece.apply_mask()))),
        ("add again", Box::new(|s| assert!(s.piece.add_mask(None, false)))),
        ("delete", Box::new(|s| assert!(s.piece.delete_mask()))),
    ];
    for (name, gesture) in &gestures {
        gesture(&mut studio);
        let now = masked(&studio);
        assert!(now != *states.last().expect("a state"), "{name} changed the piece");
        if let Some(layer) = studio.piece.layer().filter(|layer| layer.mask.is_some())
            && *name != "smudge the pixels"
        {
            let mask = layer.mask.as_ref().map(|m| (m.x, m.y, m.pixels().dimensions()));
            assert_eq!(mask, Some((0, 0, layer.pixels().dimensions())), "{name}: the mask covers the layer");
        }
        states.push(now);
    }
    let shown = |studio: &mut Studio| {
        studio.piece.redraw();
        *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
    };
    for (i, (name, _)) in gestures.iter().enumerate().rev() {
        assert!(studio.undo(), "{name} undoes");
        assert!(masked(&studio) == states[i], "{name} undone, byte for byte");
        assert!(shown(&mut studio), "{name} undone: the view is the flatten");
    }
    assert!(!studio.undo());
    for (i, (name, _)) in gestures.iter().enumerate() {
        assert!(studio.redo(), "{name} redoes");
        assert!(masked(&studio) == states[i + 1], "{name} redone, byte for byte");
        assert!(shown(&mut studio), "{name} redone: the view is the flatten");
    }
}

/// Rasterise ([164]) bakes the layer's adjustment and mask into its
/// pixels as one undo step: it shows the same, with neither left; with
/// nothing to bake, or on an adjustment layer, it does nothing.
#[test]
fn rasterise_bakes_the_adjustment_and_the_mask() {
    let mut studio = studio_with_a_layer();
    studio.piece.set_undo(Some(Cap::DEFAULT));
    assert!(!studio.rasterise(), "nothing to bake");
    assert!(studio.piece.add_mask(Some(&mask_selection()), false));
    if let Some(layer) = studio.piece.layer_mut() {
        layer.props.adjust = zyme_format::Adjust { contrast: 40.0, ..zyme_format::Adjust::hsl(60.0, -40.0, 20.0) };
    }
    let before = masked(&studio);
    let shown = studio.piece.layer().map(|layer| layer.shown().into_owned());
    assert!(studio.rasterise());
    let layer = studio.piece.layer().expect("a layer");
    assert!(layer.mask.is_none() && layer.props.adjust.is_none(), "both baked");
    assert_eq!(Some(layer.pixels().clone()), shown, "it shows the same");
    assert!(!studio.rasterise(), "nothing left to bake");
    assert!(studio.undo(), "one step");
    assert!(masked(&studio) == before, "undone, byte for byte");
    studio.adjustments = true;
    assert!(studio.add_adjustment(zyme_format::Effect::Blur { radius: 4.0 }, false));
    assert!(!studio.rasterise(), "an adjustment layer has no pixels of its own");
}

/// A whole-layer effect baked ([207], Promise's Image menu) is what a
/// flatten of the layer under an adjustment layer of it gives, byte for
/// byte, for each kind, with adjustment layers off; through a selection
/// it reaches only what's selected; one undo step; nothing for an effect
/// that changes nothing, or during a press.
#[test]
fn an_effect_bakes_as_the_adjustment_layer_flattens() {
    let (width, height) = SIZE;
    let pixels = RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([(x * 7 % 256) as u8, (y * 5 % 256) as u8, ((x + y) * 3 % 256) as u8, 255])
    });
    let effects = [
        zyme_format::Effect::Blur { radius: 12.0 },
        zyme_format::Effect::Noise { amount: 0.4, size: 3, seed: 7 },
        zyme_format::Effect::Hsv { hue: 60.0, saturation: -30.0, lightness: 10.0 },
    ];
    for effect in effects {
        let mut studio = new_studio();
        studio.piece.set_undo(Some(Cap::DEFAULT));
        studio.piece.doc.layers.push(zyme_format::Layer::new("ground", pixels.clone()));
        studio.piece.choose(0);
        // Z's way: an adjustment layer of it over the whole canvas, flattened.
        let mut doc = studio.piece.doc.clone();
        let mut over = zyme_format::Layer::adjustment("over", effect, width, height);
        over.mask = Some(crate::mask::made((width, height), (0, 0), None));
        doc.layers.push(over);
        let z = zyme_format::flatten(&doc);

        assert!(!studio.adjustments);
        assert!(studio.bake_effect(effect), "{effect:?}");
        assert_eq!(studio.piece.doc.layers.len(), 1, "no adjustment layer");
        let layer = studio.piece.layer().expect("a layer");
        assert!(*layer.pixels() == z, "{effect:?}: the flatten's pixels");
        assert!(studio.undo(), "one step");
        assert!(*studio.piece.layer().expect("a layer").pixels() == pixels, "undone");
    }
    let mut studio = studio_with_a_layer();
    assert!(!studio.bake_effect(zyme_format::Effect::Blur { radius: 0.0 }), "nothing to bake");
    // The layer is 700..900 across; the selection stops at 800.
    studio.selection = Some(mask_selection());
    if let Some(layer) = studio.piece.layer_mut() {
        layer.set_pixels(RgbaImage::from_fn(200, 200, |x, _| image::Rgba([(x % 2 * 200) as u8, 90, 90, 255])));
    }
    let before = studio.piece.layer().expect("a layer").pixels().clone();
    assert!(studio.bake_effect(zyme_format::Effect::Blur { radius: 4.0 }));
    let after = studio.piece.layer().expect("a layer").pixels();
    assert_ne!(after.get_pixel(50, 100), before.get_pixel(50, 100), "selected: blurred");
    assert_eq!(after.get_pixel(150, 100), before.get_pixel(150, 100), "unselected: as it was");
    studio.tool = Kind::Blur;
    studio.press(800.0, 1000.0);
    assert!(studio.pressing());
    assert!(!studio.bake_effect(zyme_format::Effect::Blur { radius: 4.0 }), "not during a press");
}

/// The adjustment the bake tests set: every slider off 0.
fn some_adjust() -> zyme_format::Adjust {
    zyme_format::Adjust { brightness: -20.0, contrast: 30.0, ..zyme_format::Adjust::hsl(60.0, -40.0, 20.0) }
}

/// A stroke on an adjusted layer's pixels bakes its adjustment first
/// ([172]): the layer has none once the stroke starts, its pixels are
/// what painting the adjusted pixels gives, and one undo gives back the
/// unpainted layer with its adjustment.
#[test]
fn a_stroke_bakes_the_adjustment_first() {
    for tool in [Kind::Erase, Kind::Blur] {
        let mut studio = studio_with_a_layer();
        studio.piece.set_undo(Some(Cap::DEFAULT));
        // The same layer, adjusted by hand, painted the same way.
        let mut plain = studio_with_a_layer();
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.adjust = some_adjust();
        }
        if let Some(layer) = plain.piece.layer_mut() {
            layer.props.adjust = some_adjust();
            assert!(layer.apply_adjust());
        }
        let before = masked(&studio);
        let (x, y) = studio.piece.layer().map_or((0, 0), |layer| (layer.props.x, layer.props.y));
        let (from, to) = ((x as f32 + 40.0, y as f32 + 100.0), (x as f32 + 160.0, y as f32 + 100.0));
        for one in [&mut studio, &mut plain] {
            brush(one, tool, 40.0);
            assert_eq!(one.press(from.0, from.1), Pressed::Started, "{}", name(tool));
            assert!(one.piece.layer().is_some_and(|layer| layer.props.adjust.is_none()), "{}", name(tool));
            one.drag(to.0, to.1);
            one.release();
        }
        let layer = studio.piece.layer().expect("a layer");
        assert!(layer.props.adjust.is_none(), "{}: baked", name(tool));
        assert!(
            Some(layer.pixels()) == plain.piece.layer().map(zyme_format::Layer::pixels),
            "{}: adjusted, then painted",
            name(tool)
        );
        assert!(masked(&studio) != before, "{}: painted", name(tool));
        assert!(studio.undo(), "{}: one step", name(tool));
        assert!(masked(&studio) == before, "{}: undone, pixels and adjustment", name(tool));
        assert!(!studio.piece.can_undo(), "{}: the bake and the stroke are one step", name(tool));
    }
}

/// A press's bake changes nothing on screen, so it redraws nothing
/// ([180]): the flatten, made fresh, is the one before it, exactly, for
/// each kind of adjustment, kept for the flatten or not.
#[test]
fn a_bake_shows_the_same() {
    let adjusts = [
        some_adjust(),
        zyme_format::Adjust::hsl(-120.0, 60.0, -35.0),
        zyme_format::Adjust { brightness: 25.0, contrast: -40.0, ..zyme_format::Adjust::default() },
    ];
    for adjust in adjusts {
        for kept in [false, true] {
            let mut studio = studio_with_a_layer();
            if let Some(layer) = studio.piece.layer_mut() {
                layer.props.adjust = adjust;
                if kept {
                    layer.keep_adjusted();
                }
            }
            let flatten = |studio: &Studio| {
                let (width, height) = (studio.piece.doc.width, studio.piece.doc.height);
                let mut canvas = RgbaImage::new(width, height);
                let area = zyme_format::Area { x: 0, y: 0, width, height };
                zyme_format::composite_area(&studio.piece.doc.layers, &mut canvas, area);
                canvas
            };
            let before = flatten(&studio);
            brush(&mut studio, Kind::Erase, 40.0);
            studio.piece.begin_stroke_step();
            assert!(studio.piece.bake_adjust(), "{adjust:?}");
            assert!(flatten(&studio) == before, "{adjust:?}, kept {kept}: the same picture");
        }
    }
}

/// A stroke on a targeted mask isn't one on the pixels: the layer's
/// adjustment stays live ([172]).
#[test]
fn a_mask_stroke_keeps_the_adjustment() {
    let mut studio = masked_studio();
    if let Some(layer) = studio.piece.layer_mut() {
        layer.props.adjust = some_adjust();
    }
    let pixels = studio.piece.layer().map(|layer| layer.pixels().clone());
    for tool in [Kind::Brush, Kind::Erase, Kind::Blur] {
        brush(&mut studio, tool, 80.0);
        stroke(&mut studio, (300.0, 1000.0), (1300.0, 1000.0));
        let layer = studio.piece.layer().expect("a layer");
        assert_eq!(layer.props.adjust, some_adjust(), "{}", name(tool));
        assert_eq!(Some(layer.pixels().clone()), pixels, "{}: the pixels untouched", name(tool));
    }
}

/// The selection the mask tests cut with: the canvas's left half.
fn mask_selection() -> Selection {
    Selection::new(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 })).expect("a selection")
}

/// A resize and a warp carry the mask: what it hid is still hidden
/// where the pixels went.
#[test]
fn resize_and_warp_carry_the_mask() {
    let mut studio = masked_studio();
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    studio.tool = Kind::Move;
    drag_handle(&mut studio, Handle::Right, (200.0, 0.0));
    // 400 wide now: the left half (700..900) shows, the right is hidden.
    let flat = zyme_format::flatten(&studio.piece.doc);
    assert_eq!((flat.get_pixel(850, 1000)[3], flat.get_pixel(950, 1000)[3]), (255, 0));
    studio.tool = Kind::Warp;
    drag_node(&mut studio, 4, (0.0, 0.0));
    drag_node(&mut studio, 6, (0.0, 30.0));
    let layer = studio.piece.layer().expect("a layer");
    let mask = layer.mask.as_ref().expect("a mask");
    assert_eq!((mask.x, mask.y, mask.pixels().dimensions()), (0, 0, layer.pixels().dimensions()));
    let flat = zyme_format::flatten(&studio.piece.doc);
    assert_eq!((flat.get_pixel(800, 950)[3], flat.get_pixel(1000, 950)[3]), (255, 0));
    // A move takes the mask along, relative to the layer.
    studio.tool = Kind::Move;
    stroke(&mut studio, (800.0, 1000.0), (700.0, 1000.0));
    let flat = zyme_format::flatten(&studio.piece.doc);
    assert_eq!((flat.get_pixel(700, 950)[3], flat.get_pixel(900, 950)[3]), (255, 0));
}

/// Cut to a new layer, masked: the whole layer copied with a mask of
/// the selection, the source cleared there, the view the same; one
/// step.
#[test]
fn a_masked_cut_copies_the_layer_with_a_mask() {
    let mut studio = studio_with_a_layer();
    studio.piece.set_undo(Some(Cap::DEFAULT));
    let source = studio.piece.layer().map(|layer| layer.pixels().clone());
    let flat = zyme_format::flatten(&studio.piece.doc);
    assert!(studio.piece.cut_masked(&mask_selection()));
    assert_eq!(studio.piece.doc.layers.len(), 2);
    let copy = studio.piece.layer().expect("the copy is current");
    assert!(Some(copy.pixels()) == source.as_ref(), "the whole layer, its pixels untouched");
    assert_eq!(mask_at(&studio, 750, 1000), 255);
    assert_eq!(mask_at(&studio, 850, 1000), 0);
    assert_eq!(studio.piece.doc.layers[0].pixels().get_pixel(50, 100)[3], 0, "cut from the source");
    assert!(zyme_format::flatten(&studio.piece.doc) == flat, "the picture looks the same");
    assert!(studio.undo());
    assert_eq!(studio.piece.doc.layers.len(), 1);
    assert!(studio.piece.layer().map(|layer| layer.pixels().clone()) == source);
    // Nothing of the layer selected: nothing happens.
    assert!(!studio.piece.cut_masked(&Selection::new(mask(Rect { x0: 0, y0: 0, x1: 10, y1: 10 })).expect("sel")));
}

/// A masked layer saves and loads back the same, and the view is its
/// flatten.
#[test]
fn a_masked_layer_saves_and_reopens() {
    let mut studio = masked_studio();
    brush(&mut studio, Kind::Blur, 60.0);
    drag_stroke(&mut studio, (800.0, 980.0), (800.0, 1020.0), 6);
    let dir = std::env::temp_dir().join(format!("zyme-canvas-mask-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    let saved = studio.piece.save(Some(&dir.join("masked.zyme"))).expect("save");
    let loaded = zyme_format::load(&saved).expect("load");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(loaded == studio.piece.doc, "reopens identically");
    studio.piece.redraw();
    assert!(*studio.piece.flat() == zyme_format::flatten(&loaded));
}

/// A studio with one layer, a 300 px picture of a red disc (radius
/// 100) on blue, at zoom 1, and the region tool `tool` in hand. The
/// disc's centre on the canvas.
fn regional(tool: Kind) -> (Studio, (f32, f32)) {
    let mut studio = new_studio();
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    let picture = RgbaImage::from_fn(300, 300, |x, y| {
        let inside = (x as f32 - 150.0).hypot(y as f32 - 150.0) < 100.0;
        image::Rgba(if inside { [210, 40, 30, 255] } else { [30, 60, 200, 255] })
    });
    studio.piece.place("disc".to_owned(), picture, "disc.png".to_owned());
    studio.tool = tool;
    let rect = studio.piece.layer_rect();
    (studio, (rect.x0 as f32 + 150.0, rect.y0 as f32 + 150.0))
}

/// A magnetic lasso ([84]) traced roughly round the disc, up to 6 px
/// off its edge, closes onto it at a click on its start; Backspace
/// takes an anchor off, Enter closes, Esc cancels, Mod at the first
/// click subtracts, and with no layer it can't start.
#[test]
fn a_magnetic_lasso_closes_onto_the_disc() {
    let (mut studio, centre) = regional(Kind::Lasso);
    studio.lasso.trace = Trace::Magnetic;
    studio.lasso.finish.anti_alias = false;
    let at = |studio: &Studio, angle: f32, off: f32| {
        on_screen(studio, centre.0 + (100.0 + off) * angle.cos(), centre.1 + (100.0 + off) * angle.sin())
    };
    let click = |studio: &mut Studio, (x, y): (f32, f32), command: bool| {
        assert!(studio.pointer_down(x, y, command).is_some());
        studio.pointer_up();
    };
    // Round once, wobbling in and out, a point every few pixels.
    let trace = |studio: &mut Studio, turn: f32, command: bool| {
        let start = at(studio, 0.0, 4.0);
        click(studio, start, command);
        assert!(studio.tracing() && studio.anchoring(), "open between clicks");
        for i in 1..200 {
            let angle = turn * i as f32 / 200.0;
            let (x, y) = at(studio, angle, 6.0 * (angle * 11.0).sin());
            studio.pointer_moved(x, y);
        }
    };
    trace(&mut studio, std::f32::consts::TAU, false);
    assert!(studio.outline_dashes().iter().any(|set| !set.is_empty()), "it shows as it's traced");
    // Backspace takes the last anchor off, and the trace goes on.
    assert!(studio.key(CanvasKey::Unanchor));
    let (x, y) = at(&studio, -0.05, -3.0);
    studio.pointer_moved(x, y);
    let start = at(&studio, 0.0, 2.0);
    click(&mut studio, start, false);
    assert!(!studio.tracing(), "closed on its start");
    let (hit, stray) = disc_score(&studio, centre);
    assert!(hit > 0.999 && stray == 0, "{hit} of the disc, {stray} stray");

    // Mod at the first click subtracts; Enter closes half a turn.
    trace(&mut studio, std::f32::consts::PI, true);
    assert!(studio.key(CanvasKey::Close));
    assert!(!studio.tracing());
    let (hit, _) = disc_score(&studio, centre);
    assert!((0.4..0.6).contains(&hit), "half the disc taken out: {hit}");

    // Esc cancels, and the selection stays; Backspace with only the
    // start does nothing.
    let before = selected(&studio);
    let start = at(&studio, 0.0, 0.0);
    click(&mut studio, start, false);
    assert!(!studio.key(CanvasKey::Unanchor), "only the start");
    assert!(studio.abandonable());
    assert!(studio.key(CanvasKey::BackOut));
    assert!(!studio.outlining());
    assert_eq!(selected(&studio), before);

    // It reads the current layer, so it needs one.
    let mut empty = new_studio();
    empty.camera.set_view(900.0, 800.0);
    empty.tool = Kind::Lasso;
    empty.lasso.trace = Trace::Magnetic;
    assert_eq!(empty.pointer_down(450.0, 400.0, false), Some(Pressed::NoLayer));
    assert!(!empty.outlining());
}

/// How much of the disc (well inside) is selected, and how many
/// selected pixels lie well outside it.
fn disc_score(studio: &Studio, centre: (f32, f32)) -> (f32, usize) {
    let Some(selection) = studio.selection() else { return (0.0, 0) };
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
}

/// Wand: a click on the disc selects it and stops at its edge; Shift
/// adds the background, Mod takes the disc back out; nothing is a step
/// and the piece is untouched. It needs a layer.
#[test]
fn the_wand_selects_by_colour_from_a_click() {
    let (mut studio, centre) = regional(Kind::Wand);
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio.piece.redraw();
    let flat = studio.piece.flat().clone();
    assert_eq!(studio.press_with(centre.0, centre.1, false), Pressed::Started);
    assert!(studio.selection().is_none(), "it selects at the release");
    studio.release();
    let (hit, stray) = disc_score(&studio, centre);
    assert!(hit > 0.999 && stray == 0, "the disc: {hit}, {stray}");

    studio.shift.set(true);
    studio.press_with(centre.0 + 130.0, centre.1, false);
    studio.release();
    studio.shift.set(false);
    let added = selected(&studio);
    assert!(added > 300 * 300 - 100, "Shift adds the background ({added})");
    assert_eq!(
        studio.selection().map(|s| s.at(centre.0 as i32 + 400, centre.1 as i32)),
        Some(0),
        "the empty canvas isn't the layer's blue"
    );

    studio.press_with(centre.0, centre.1, true);
    studio.release();
    let (hit, _) = disc_score(&studio, centre);
    assert!(hit < 0.001, "Mod subtracts the disc");
    assert!(!studio.undo(), "never a step");
    studio.piece.redraw();
    assert!(*studio.piece.flat() == flat, "the piece is untouched");

    // Not contiguous, a click on the empty canvas takes all of it, but
    // a tolerance of 0 doesn't reach the layer.
    let finish = Finish { anti_alias: false, feather: 0.0 };
    studio.wand = Wand { contiguous: false, tolerance: 0, finish };
    studio.press_with(5.0, 5.0, false);
    studio.release();
    assert_eq!(selected(&studio), 1600 * 2000 - 300 * 300);

    let mut empty = new_studio();
    empty.tool = Kind::Wand;
    assert_eq!(empty.press_with(10.0, 10.0, false), Pressed::NoLayer);
}

/// Quick: a short stroke inside the disc fills it, the selection
/// following the stroke live; Mod subtracts; Esc puts the selection
/// back as the press found it; Shift + drag sizes the brush, `[ ]` too.
#[test]
fn quick_selection_grows_live_and_finishes_at_the_release() {
    let (mut studio, centre) = regional(Kind::Quick);
    studio.settings_mut().size = 16.0;
    assert_eq!(studio.press_with(centre.0 - 20.0, centre.1, false), Pressed::Started);
    assert!(studio.selection().is_some(), "live from the first dab");
    assert!(studio.moved(centre.0 + 20.0, centre.1 + 10.0));
    studio.frame();
    assert!(studio.selection().is_some());
    studio.release();
    let (hit, stray) = disc_score(&studio, centre);
    assert!(hit > 0.999 && stray == 0, "the disc: {hit}, {stray}");
    let soft = studio.selection().is_some_and(|s| s.mask().iter().any(|&m| m > 0 && m < 255));
    assert!(soft, "anti-aliased");

    // Mod: a stroke on the disc takes it out again.
    studio.press_with(centre.0, centre.1, true);
    studio.release();
    assert_eq!(selected(&studio), 0, "subtracted (the anti-aliased rim is under half)");

    // Esc mid-stroke puts the selection back.
    studio.press_with(centre.0, centre.1, false);
    studio.release();
    let before = selected(&studio);
    studio.press_with(centre.0 + 130.0, centre.1 + 130.0, false);
    assert!(selected(&studio) > before, "the background shows live");
    assert!(studio.abandonable());
    assert!(studio.key(CanvasKey::BackOut));
    assert_eq!(selected(&studio), before, "Esc puts it back");
    assert!(!studio.pressing());
    studio.release();
    assert_eq!(selected(&studio), before, "the release after Esc does nothing");

    // Its size is a brush's.
    let size = studio.settings().size;
    studio.shift.set(true);
    assert_eq!(studio.pointer_down(300.0, 300.0, false), None, "Shift + drag sizes it");
    studio.pointer_moved(320.0, 300.0);
    studio.pointer_up();
    studio.shift.set(false);
    assert_eq!(studio.settings().size, size + 20.0);
    assert!(studio.key(CanvasKey::Size(-5.0)));
    assert_eq!(studio.settings().size, size + 15.0);
}

/// Both read the current layer only: the layer above the disc changes
/// nothing of what they select from it.
#[test]
fn region_tools_read_the_current_layer() {
    let (mut studio, centre) = regional(Kind::Wand);
    studio.piece.place(
        "cover".to_owned(),
        RgbaImage::from_pixel(400, 400, image::Rgba([0, 255, 0, 255])),
        "c.png".to_owned(),
    );
    studio.piece.choose(0);
    studio.press_with(centre.0, centre.1, false);
    studio.release();
    let (hit, stray) = disc_score(&studio, centre);
    assert!(hit > 0.999 && stray == 0, "the disc under the cover: {hit}, {stray}");
}

/// A frame laid by the app (Deck's Closer): moved and turned as a shape
/// is, its corners keeping its aspect, no edge handles, never past its
/// largest (it stops there, full size where it last fitted), and a press
/// off it drags nothing out. Lifted, it's gone. Never a step.
#[test]
fn a_frame_keeps_its_aspect_and_its_limit() {
    let mut studio = new_studio();
    studio.tool = Kind::Shape;
    let rectangle = Arc::new(Stencil::primitive(crate::shapes::Primitive::Rectangle));
    let start = Frame { centre: (200.0, 150.0), size: (160.0, 200.0), angle: 0.0 };
    studio.lay_frame(rectangle, start, (240.0, 300.0));
    assert_eq!(studio.nodes().len(), 5, "four corners and the knob");
    assert_eq!(studio.press(20.0, 20.0), Pressed::Missed, "nothing dragged out");
    assert_eq!(studio.placement().expect("laid").frame, start);
    // An edge's handle is the frame itself: it moves.
    let (hx, hy) = start.handle(Handle::Right);
    studio.press(hx, hy);
    studio.drag(hx + 10.0, hy);
    studio.release();
    let moved = studio.placement().expect("laid").frame;
    assert_eq!((moved.centre, moved.size), ((210.0, 150.0), (160.0, 200.0)));
    // A corner scales both ways at its aspect, the opposite corner pinned.
    let (cx, cy) = moved.handle(Handle::BottomRight);
    studio.press(cx, cy);
    studio.drag(cx + 40.0, cy + 10.0);
    let grown = studio.placement().expect("laid").frame;
    assert!((grown.size.0 / grown.size.1 - 0.8).abs() < 1e-4, "{:?}", grown.size);
    assert!(grown.size.0 > 160.0);
    let pinned = moved.handle(Handle::TopLeft);
    let now = grown.handle(Handle::TopLeft);
    assert!((pinned.0 - now.0).abs() < 1e-3 && (pinned.1 - now.1).abs() < 1e-3);
    // Past its largest it stops: full size, where it last fitted.
    studio.drag(cx + 400.0, cy + 500.0);
    let stopped = studio.placement().expect("laid").frame;
    assert_eq!((stopped.centre, stopped.size), (grown.centre, (240.0, 300.0)));
    studio.release();
    assert!(!studio.piece.can_undo(), "no step");
    assert_eq!(studio.lift_frame(), Some(stopped));
    assert!(studio.placement().is_none() && studio.lift_frame().is_none());
    // Lifted, the Shape tool drags shapes out again.
    studio.choose_stencil(Arc::new(Stencil::primitive(crate::shapes::Primitive::Circle)));
    assert_eq!(studio.press(20.0, 20.0), Pressed::Started);
}

/// Z's Deeper's frame ([469], `lay_frame_with`): upright, so it has no
/// knob and a press where the knob would be turns nothing; and its corners
/// stop at its least size, the frame as it last was.
#[test]
fn an_upright_frame_has_no_knob_and_a_least_size() {
    let mut studio = new_studio();
    studio.tool = Kind::Shape;
    let rectangle = Arc::new(Stencil::primitive(crate::shapes::Primitive::Rectangle));
    let start = Frame { centre: (200.0, 150.0), size: (160.0, 200.0), angle: 0.0 };
    let framing = Framing { largest: (240.0, 300.0), smallest: (60.0, 75.0), upright: true };
    studio.lay_frame_with(rectangle, start, framing);
    assert!(studio.framed());
    assert_eq!(studio.nodes().len(), 4, "four corners, no knob");
    assert!(!studio.guides().contains("M 200.0 50.0 L"), "no stalk: {}", studio.guides());
    let (kx, ky) = start.knob(studio.camera.zoom());
    assert_eq!(studio.press(kx, ky), Pressed::Missed, "no knob to turn");
    assert_eq!(studio.placement().expect("laid").frame, start);
    // A corner dragged inward shrinks it, at its aspect, down to the least.
    let (cx, cy) = start.handle(Handle::BottomRight);
    studio.press(cx, cy);
    studio.drag(cx - 60.0, cy - 75.0);
    let shrunk = studio.placement().expect("laid").frame;
    assert!((shrunk.size.0 - 100.0).abs() < 1e-3, "{:?}", shrunk.size);
    // Past it, the corner stops.
    studio.drag(cx - 150.0, cy - 190.0);
    assert_eq!(studio.placement().expect("laid").frame, shrunk);
    studio.release();
    assert_eq!(studio.lift_frame(), Some(shrunk));
    assert!(!studio.framed());
}

/// A Shape gesture: dragged out, moved, scaled by a handle, turned by
/// its knob, then committed by Enter's key as each `Combine`; Esc
/// puts a drag back, or drops the shape; a click keeps the one there
/// was; another tool drops it. Never a step, never a layer needed.
#[test]
fn a_shape_is_dragged_out_transformed_and_committed() {
    let mut studio = new_studio();
    studio.tool = Kind::Shape;
    assert_eq!(studio.press(100.0, 100.0), Pressed::Missed, "no shape chosen");
    studio.choose_stencil(Arc::new(Stencil::primitive(crate::shapes::Primitive::Rectangle)));
    let zoom = studio.camera.zoom();
    assert_eq!(studio.press(100.0, 100.0), Pressed::Started, "no layer needed");
    studio.drag(300.0, 200.0);
    assert!(studio.placing() && studio.outlining());
    studio.release();
    let frame = studio.placement().expect("placed").frame;
    assert_eq!((frame.centre, frame.size), ((200.0, 150.0), (200.0, 100.0)));
    assert!(studio.abandonable(), "Esc can drop it");
    assert_eq!(studio.nodes().len(), 9, "eight handles and the knob");
    assert!(studio.outline_dashes().iter().all(|set| !set.is_empty()));
    // Moved from inside.
    studio.press(200.0, 150.0);
    studio.drag(220.0, 160.0);
    studio.release();
    assert_eq!(studio.placement().expect("placed").frame.centre, (220.0, 160.0));
    // Scaled by its right edge's handle.
    let (hx, hy) = studio.placement().expect("placed").frame.handle(Handle::Right);
    studio.press(hx, hy);
    studio.drag(hx + 40.0, hy);
    studio.release();
    assert_eq!(studio.placement().expect("placed").frame.size, (240.0, 100.0));
    // Turned by its knob, a quarter, and Esc mid-drag puts it back.
    let before = studio.placement().expect("placed").frame;
    let (kx, ky) = before.knob(zoom);
    studio.press(kx, ky);
    let reach = (ky - before.centre.1).abs();
    studio.drag(before.centre.0 + reach, before.centre.1);
    assert!((studio.placement().expect("placed").frame.angle - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
    studio.back_out();
    assert_eq!(studio.placement().expect("still placed").frame, before);
    // A click outside it keeps it.
    studio.press(20.0, 20.0);
    studio.release();
    assert_eq!(studio.placement().expect("kept").frame, before);
    // Enter: it replaces the selection, and is done.
    assert!(studio.key(CanvasKey::Place(Combine::Replace)));
    assert!(studio.placement().is_none() && !studio.outlining());
    let selection = studio.selection().expect("selected");
    assert_eq!(selection.at(220, 160), 255);
    assert_eq!(selection.at(95, 160), 0);
    let selected = |studio: &Studio| studio.selection().map_or(0, |s| s.mask().iter().filter(|&&v| v > 127).count());
    let whole = selected(&studio);
    assert_eq!(whole, 240 * 100);
    // Another, subtracted.
    studio.press(100.0, 110.0);
    studio.drag(200.0, 210.0);
    studio.release();
    studio.key(CanvasKey::Place(Combine::Subtract));
    assert!(selected(&studio) < whole);
    // Esc with no press drops a shape; another tool drops one too.
    studio.press(10.0, 10.0);
    studio.drag(60.0, 60.0);
    studio.release();
    studio.back_out();
    assert!(studio.placement().is_none());
    studio.press(10.0, 10.0);
    studio.drag(60.0, 60.0);
    studio.release();
    assert!(studio.choose_tool(Kind::Marquee) && studio.placement().is_none());
    assert!(!studio.piece.can_undo(), "no step");
}

/// Every layer whole: props, pixels and mask.
type Whole = Vec<(zyme_format::LayerProps, RgbaImage, Option<zyme_format::Mask>)>;

fn whole(studio: &Studio) -> Whole {
    let layers = &studio.piece.doc.layers;
    layers.iter().map(|layer| (layer.props.clone(), layer.pixels().clone(), layer.mask.clone())).collect()
}

/// Each pair of linked layers is exactly mirrored: the pixels as they
/// show (through the mask) and the raw pixels, flipped pixel for pixel,
/// and the corner across the canvas's centre. Checked by hand, not
/// through `Flip`.
fn mirrored(studio: &Studio) -> Result<(), String> {
    let piece = &studio.piece;
    let (width, height) = (piece.size().0 as i32, piece.size().1 as i32);
    for (a, one) in piece.doc.layers.iter().enumerate() {
        let Some(me) = piece.twin(a) else { continue };
        for (b, other) in piece.doc.layers.iter().enumerate() {
            let Some(them) = piece.twin(b).filter(|them| b != a && them.group == me.group) else { continue };
            let flip = me.flip.to(them.flip);
            let (w, h) = one.pixels().dimensions();
            if other.pixels().dimensions() != (w, h) {
                return Err(format!("{a} and {b}: sizes differ"));
            }
            let x = if flip.across { width - one.props.x - w as i32 } else { one.props.x };
            let y = if flip.down { height - one.props.y - h as i32 } else { one.props.y };
            if (other.props.x, other.props.y) != (x, y) {
                return Err(format!("{a} and {b}: {:?}, not {:?}", (other.props.x, other.props.y), (x, y)));
            }
            let (shown, twin_shown) = (one.masked(), other.masked());
            for (px, py, pixel) in one.pixels().enumerate_pixels() {
                let fx = if flip.across { w - 1 - px } else { px };
                let fy = if flip.down { h - 1 - py } else { py };
                if other.pixels().get_pixel(fx, fy) != pixel || twin_shown.get_pixel(fx, fy) != shown.get_pixel(px, py)
                {
                    return Err(format!("{a} and {b}: ({px}, {py}) isn't mirrored"));
                }
            }
        }
    }
    Ok(())
}

/// A noisy, masked, off-centre layer, mirror-duplicated across `axis`
/// with undo on, at 1×.
fn mirror_studio(axis: crate::mirror::Axis) -> Studio {
    let mut studio = undoable(Cap::DEFAULT);
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 1.0);
    let mut rng = fastrand::Rng::with_seed(89);
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), rng.u8(..)]));
    studio.piece.place("noisy".to_owned(), pixels, String::new());
    if let Some(layer) = studio.piece.layer_mut() {
        (layer.props.x, layer.props.y) = (200, 300);
    }
    let half = Selection::new(mask(Rect { x0: 0, y0: 0, x1: 330, y1: 2000 }));
    assert!(studio.piece.add_mask(half.as_ref(), false));
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio.piece.mirror.axis = axis;
    assert!(!studio.piece.mirror.on);
    assert!(studio.mirror_duplicate(), "{axis:?}");
    studio
}

/// Mirror duplicate across each axis makes linked twins (three for
/// both), Mirror on; a move, a corner resize, a warp drag and a brush
/// stroke, on the original or a twin, keep every twin exactly
/// mirrored; each is one undo step that takes all the twins back
/// together; and with Mirror off they're independent, until it's on
/// again and the next gesture mirrors them.
#[test]
fn mirror_twins_stay_mirrored_and_undo_together() {
    use crate::mirror::Axis;
    for axis in Axis::ALL {
        let mut studio = mirror_studio(axis);
        let count = 1 + axis.flips().len();
        assert_eq!(studio.piece.doc.layers.len(), count, "{axis:?}");
        assert!(studio.piece.mirror.on, "duplicating turns Mirror on");
        assert!((0..count).all(|i| studio.piece.twin(i).is_some()));
        assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: duplicated");
        assert!(!studio.mirror_duplicate(), "a linked layer isn't duplicated again");
        let mut states = vec![whole(&studio)];
        let gestures: [Gesture; 4] = [
            (
                "move",
                Box::new(|s| {
                    s.piece.choose(0);
                    s.tool = Kind::Move;
                    drag_stroke(s, (350.0, 420.0), (391.0, 377.0), 4);
                }),
            ),
            (
                "corner resize",
                Box::new(|s| {
                    s.piece.choose(1);
                    s.tool = Kind::Move;
                    drag_handle(s, Handle::BottomRight, (47.0, -31.0));
                }),
            ),
            (
                "warp",
                Box::new(|s| {
                    s.piece.choose(0);
                    s.tool = Kind::Warp;
                    drag_node(s, 4, (25.0, -18.0));
                }),
            ),
            (
                "stroke",
                Box::new(|s| {
                    let last = s.piece.doc.layers.len() - 1;
                    s.piece.choose(last);
                    brush(s, Kind::Erase, 40.0);
                    let rect = s.piece.layer_rect();
                    let (x, y) = (rect.x0 as f32, rect.y0 as f32);
                    drag_stroke(s, (x + 20.0, y + 30.0), (x + 160.0, y + 90.0), 12);
                }),
            ),
        ];
        for (what, gesture) in &gestures {
            gesture(&mut studio);
            assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: {what}");
            assert_ne!(states.last(), Some(&whole(&studio)), "{axis:?}: {what} changed something");
            states.push(whole(&studio));
        }
        // Each gesture is one step, every twin with it.
        states.pop();
        for (what, _) in gestures.iter().rev() {
            assert!(studio.undo(), "{axis:?}: undo {what}");
            assert_eq!(Some(&whole(&studio)), states.last(), "{axis:?}: {what} undone");
            states.pop();
        }
        assert!(studio.redo() && mirrored(&studio).is_ok(), "{axis:?}: redone");
        assert!(studio.undo());

        // Off, they're independent: a move leaves the twins.
        assert!(studio.set_mirror(false));
        assert!(studio.mirror_guide() == (false, false));
        studio.piece.choose(0);
        studio.tool = Kind::Move;
        let twins: Whole = whole(&studio)[1..].to_vec();
        drag_stroke(&mut studio, (350.0, 420.0), (300.0, 400.0), 3);
        assert_eq!(whole(&studio)[1..].to_vec(), twins, "{axis:?}: independent");
        assert!(mirrored(&studio).is_err());
        // On again, the link holds: the next gesture mirrors them.
        assert!(studio.set_mirror(true));
        assert_eq!(studio.mirror_guide(), axis.lines());
        drag_stroke(&mut studio, (300.0, 400.0), (310.0, 405.0), 2);
        assert_eq!(mirrored(&studio), Ok(()), "{axis:?}: linked again");

        // Undoing the duplicate deletes the twins, and the link breaks.
        while studio.undo() {}
        assert_eq!(studio.piece.doc.layers.len(), 1);
        assert!(studio.piece.twin(0).is_none(), "{axis:?}: the link broke");
    }
}

/// A move's twins follow it live, before the release; Esc puts them
/// back with it. With undo off (Promise's way) Mirror still works.
#[test]
fn a_move_mirrors_live_and_backs_out_with_its_twins() {
    let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
    studio.piece.choose(0);
    studio.tool = Kind::Move;
    let before = whole(&studio);
    studio.press(350.0, 420.0);
    studio.drag(330.0, 400.0);
    studio.frame();
    assert_eq!(mirrored(&studio), Ok(()), "live");
    studio.back_out();
    studio.release();
    assert_eq!(whole(&studio), before, "backed out, twins too");
    assert!(!studio.piece.can_redo());

    let mut plain = new_studio();
    plain.piece.place("plain".to_owned(), RgbaImage::from_pixel(50, 40, image::Rgba([9, 8, 7, 255])), String::new());
    assert!(plain.mirror_duplicate());
    plain.tool = Kind::Erase;
    drag_stroke(&mut plain, (790.0, 1000.0), (810.0, 1000.0), 2);
    assert_eq!(mirrored(&plain), Ok(()), "undo off");
}

/// An opaque noisy 300 × 240 layer with Move in hand, transforms on and
/// undo on, the camera at `zoom`: opaque, so a quarter turn can be
/// compared with the pixels turned.
fn transforming(zoom: f32) -> (Studio, RgbaImage) {
    let mut studio = studio_at_zoom(zoom);
    studio.tool = Kind::Move;
    studio.transforms = true;
    let mut rng = fastrand::Rng::with_seed(90);
    let pixels = RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
    studio.piece.place("noisy".to_owned(), pixels.clone(), String::new());
    studio.piece.set_undo(Some(Cap::DEFAULT));
    (studio, pixels)
}

/// Turns the current layer by `degrees` (clockwise on screen), from a
/// press 20 screen px out past its top right corner, round its centre,
/// a frame between each step, through the screen; Shift held if `snap`.
fn turn(studio: &mut Studio, degrees: f32, snap: bool) {
    let quad = studio.quad().expect("corners");
    let (cx, cy) = transform::centre(&quad);
    let (kx, ky) = quad[1];
    let length = (kx - cx).hypot(ky - cy);
    let reach = length + 20.0 / studio.camera.zoom();
    let start = (ky - cy).atan2(kx - cx);
    let at = |s: &Studio, angle: f32| s.camera.to_screen(cx + reach * angle.cos(), cy + reach * angle.sin());
    studio.shift.set(snap);
    let (sx, sy) = at(studio, start);
    studio.pointer_down(sx, sy, false);
    assert!(studio.turning(), "a press just outside the corner turns");
    for step in 1..=3 {
        let (x, y) = at(studio, start + (degrees * step as f32 / 3.0).to_radians());
        studio.pointer_moved(x, y);
        studio.frame();
    }
    studio.pointer_up();
    studio.shift.set(false);
}

/// Mod + drags `corner` of the current layer by (`dx`, `dy`) canvas
/// pixels, through the screen; Shift held if `skew`.
fn distort(studio: &mut Studio, corner: usize, (dx, dy): (f32, f32), skew: bool) {
    let (x, y) = studio.quad().expect("corners")[corner];
    let zoom = studio.camera.zoom();
    let (sx, sy) = studio.camera.to_screen(x, y);
    studio.shift.set(skew);
    studio.pointer_down(sx, sy, true);
    assert!(studio.posing() && !studio.panning(), "Mod on a corner distorts, not pans");
    for step in 1..=3 {
        let t = step as f32 / 3.0;
        studio.pointer_moved(sx + dx * zoom * t, sy + dy * zoom * t);
        studio.frame();
    }
    studio.pointer_up();
    studio.shift.set(false);
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 1e-2 && (a.1 - b.1).abs() < 1e-2
}

fn within_one(a: &RgbaImage, b: &RgbaImage) -> bool {
    a.dimensions() == b.dimensions()
        && a.pixels().zip(b.pixels()).all(|(a, b)| a.0.iter().zip(b.0).all(|(a, b)| a.abs_diff(b) <= 1))
}

/// A quarter turn (Shift snapping it there) turns the layer about its
/// centre and maps its pixels once: they're the pixels turned. Two
/// eighth turns come to the same, since the second starts from the
/// pose the first kept, not from its result. Each is one undo step,
/// and undo puts the layer back byte for byte and drops the pose.
#[test]
fn a_turn_maps_the_pixels_once_and_undoes() {
    let (mut studio, source) = transforming(1.0);
    let before = state(&studio);
    let at = studio.piece.layer_rect();
    turn(&mut studio, 88.0, true);
    let now = studio.piece.layer_rect();
    assert_eq!(now, Rect::sized(at.x0 + 30, at.y0 - 30, 240, 300), "about the centre");
    let turned = image::imageops::rotate90(&source);
    assert!(within_one(studio.piece.layer().expect("a layer").pixels(), &turned), "the pixels turned");
    assert!(studio.piece.pose().is_some(), "the pose is kept");
    assert!(studio.piece.unsaved);
    let after = state(&studio);
    assert!(studio.undo());
    assert_eq!(state(&studio), before, "undone");
    assert!(studio.piece.pose().is_none(), "undo drops the pose");
    assert!(studio.redo());
    assert_eq!(state(&studio), after, "redone");

    let (mut twice, _) = transforming(1.0);
    turn(&mut twice, 44.0, true);
    assert_eq!(twice.piece.layer_rect().x1 - twice.piece.layer_rect().x0, 382, "45°: the diagonal's width");
    turn(&mut twice, 47.0, true);
    assert_eq!(twice.piece.layer_rect(), now);
    assert!(within_one(twice.piece.layer().expect("a layer").pixels(), &turned), "no blur compounded");
    assert!(twice.undo());
    assert!(twice.undo());
    assert_eq!(twice.piece.layer().map(|layer| layer.pixels().clone()), Some(source));
}

/// Mod + drag on each corner moves that corner alone; the layer covers
/// the new quad, and its corners are where they were dragged. Shift
/// keeps the corner on an edge. Each is one undo step.
#[test]
fn each_corner_distorts_alone_and_undoes() {
    for corner in 0..4 {
        let (mut studio, _) = transforming(0.5);
        let before = state(&studio);
        let start = studio.quad().expect("corners");
        distort(&mut studio, corner, (37.0, -23.0), false);
        let quad = studio.quad().expect("corners");
        for i in 0..4 {
            let expected = if i == corner { (start[i].0 + 37.0, start[i].1 - 23.0) } else { start[i] };
            assert!(near(quad[i], expected), "corner {corner}: {quad:?}");
        }
        assert_eq!(studio.piece.layer_rect(), transform::bounds(&quad), "corner {corner}");
        assert_eq!(studio.nodes(), Vec::from(quad), "the kept corners show");
        assert!(studio.undo());
        assert_eq!(state(&studio), before, "corner {corner} undone");
    }
    let (mut studio, _) = transforming(1.0);
    let start = studio.quad().expect("corners");
    distort(&mut studio, 2, (40.0, 6.0), true);
    let quad = studio.quad().expect("corners");
    assert!(near(quad[2], (start[2].0 + 40.0, start[2].1)), "skewed along the bottom edge: {quad:?}");
}

/// A turn previews at the zoom and the release keeps its rectangle,
/// only sharper; a distort past folding stops at the last good quad.
#[test]
fn a_turn_previews_with_the_releases_bounds() {
    let (mut studio, _) = transforming(0.5);
    let quad = studio.quad().expect("corners");
    let (cx, cy) = transform::centre(&quad);
    let (kx, ky) = quad[0];
    let (sx, sy) = studio.camera.to_screen(kx - 20.0, ky - 20.0);
    studio.pointer_down(sx, sy, false);
    assert!(studio.turning());
    let (ex, ey) = studio.camera.to_screen(cx - 300.0, cy + 40.0);
    studio.pointer_moved(ex, ey);
    studio.frame();
    assert!(studio.previewing());
    let shown = studio.piece.layer_rect();
    studio.pointer_up();
    assert_eq!(studio.piece.layer_rect(), shown);

    let (mut studio, _) = transforming(1.0);
    distort(&mut studio, 0, (400.0, 300.0), false);
    assert!(transform::convex(&studio.quad().expect("corners")), "never folds");
}

/// Esc during a turn or a distort puts the layer back as the press
/// found it, its kept pose with it.
#[test]
fn esc_puts_a_turned_layer_back() {
    let (mut studio, _) = transforming(1.0);
    turn(&mut studio, 30.0, false);
    let (before, pose) = (state(&studio), studio.piece.pose().map(|pose| pose.corners));
    for command in [false, true] {
        let quad = studio.quad().expect("corners");
        let (x, y) = if command { quad[3] } else { (quad[1].0 + 12.0, quad[1].1 - 12.0) };
        let (sx, sy) = studio.camera.to_screen(x, y);
        studio.pointer_down(sx, sy, command);
        assert!(studio.posing(), "{command}");
        studio.pointer_moved(sx + 60.0, sy + 25.0);
        studio.frame();
        studio.key(CanvasKey::BackOut);
        studio.pointer_up();
        assert_eq!(state(&studio), before, "{command}");
        assert_eq!(studio.piece.pose().map(|pose| pose.corners), pose);
    }
}

/// Flip horizontal and vertical swap the pixels and the mask exactly,
/// in place; twice is as before; each is one undo step. A turned
/// layer's pose flips with it, so the next turn still starts from it.
#[test]
fn flips_are_exact_and_undo() {
    let (mut studio, source) = transforming(1.0);
    let half = Selection::new(mask(Rect { x0: 0, y0: 0, x1: 800, y1: 2000 }));
    assert!(studio.piece.add_mask(half.as_ref(), false));
    let at = studio.piece.layer_rect();
    let mask_before = studio.piece.layer().and_then(|layer| layer.mask.clone()).expect("a mask");
    let before = whole(&studio);
    assert!(studio.flip(Flip { across: true, down: false }));
    let layer = studio.piece.layer().expect("a layer");
    assert_eq!(*layer.pixels(), image::imageops::flip_horizontal(&source));
    let (w, h) = layer.pixels().dimensions();
    let flipped = layer.mask.as_ref().expect("a mask").covering(w, h);
    let original = mask_before.covering(w, h);
    assert_eq!(*flipped.pixels(), image::imageops::flip_horizontal(original.pixels()), "the mask with it");
    assert_eq!(studio.piece.layer_rect(), at, "in place");
    assert!(studio.flip(Flip { across: false, down: true }));
    assert_eq!(*studio.piece.layer().expect("a layer").pixels(), image::imageops::rotate180(&source));
    assert!(studio.undo());
    assert!(studio.undo());
    assert_eq!(whole(&studio), before);
    assert!(studio.redo());
    assert!(studio.flip(Flip { across: true, down: false }));
    assert_eq!(*studio.piece.layer().expect("a layer").pixels(), source, "twice is as before");

    let (mut studio, _) = transforming(1.0);
    turn(&mut studio, 30.0, false);
    let corners = studio.piece.pose().expect("a pose").corners;
    let (w, _) = studio.piece.layer().expect("a layer").pixels().dimensions();
    assert!(studio.flip(Flip { across: true, down: false }));
    let mirrored = studio.piece.pose().expect("the pose flips").corners;
    assert!(near(mirrored[0], (w as f32 - corners[0].0, corners[0].1)));
    assert!(!studio.flip(Flip::NONE), "no flip, no step");
}

/// A turn or distort ends a kept warp lattice, as undo does; a brush
/// stroke, a resize or a warp ends a kept pose. Without transforms (an
/// app that never turns them on), Move only moves and resizes: a
/// press past a corner is a move, and Mod on a corner pans.
#[test]
fn transforms_and_the_kept_lattice() {
    let (mut studio, _) = transforming(1.0);
    studio.tool = Kind::Warp;
    drag_node(&mut studio, 5, (20.0, 12.0));
    assert!(studio.piece.bend().is_some());
    studio.tool = Kind::Move;
    turn(&mut studio, 20.0, false);
    assert!(studio.piece.bend().is_none(), "the turn ended the lattice");
    assert!(studio.piece.pose().is_some());
    drag_handle(&mut studio, Handle::Right, (30.0, 0.0));
    assert!(studio.piece.pose().is_none(), "a resize ends the pose");
    turn(&mut studio, 20.0, false);
    studio.tool = Kind::Warp;
    drag_node(&mut studio, 5, (20.0, 12.0));
    assert!(studio.piece.pose().is_none(), "a warp ends the pose");

    let (mut plain, _) = transforming(1.0);
    plain.transforms = false;
    let quad = plain.quad().expect("corners");
    let (sx, sy) = plain.camera.to_screen(quad[1].0 + 15.0, quad[1].1 - 15.0);
    plain.pointer_down(sx, sy, false);
    assert!(matches!(plain.stroke, Some(Stroke::Move { .. })), "a move");
    plain.pointer_up();
    let (sx, sy) = plain.camera.to_screen(quad[3].0, quad[3].1);
    plain.pointer_down(sx, sy, true);
    assert!(plain.panning(), "Mod pans");
    plain.pointer_up();
    assert!(plain.corners().is_empty());

    // With them on, Mod away from a corner still pans.
    let (mut studio, _) = transforming(1.0);
    let (x, y) = studio.camera.to_screen(quad[0].0 + 80.0, quad[0].1 + 80.0);
    studio.pointer_down(x, y, true);
    assert!(studio.panning());
    studio.pointer_up();
}

/// With Mirror on, a turn, a distort and a flip on a linked layer land
/// on its twins, mirrored, and undo with them.
#[test]
fn transforms_keep_twins_mirrored() {
    let mut studio = mirror_studio(crate::mirror::Axis::Both);
    studio.transforms = true;
    studio.tool = Kind::Move;
    let before = whole(&studio);
    turn(&mut studio, 25.0, false);
    assert_eq!(mirrored(&studio), Ok(()), "turned");
    distort(&mut studio, 2, (30.0, 20.0), false);
    assert_eq!(mirrored(&studio), Ok(()), "distorted");
    assert!(studio.flip(Flip { across: false, down: true }));
    assert_eq!(mirrored(&studio), Ok(()), "flipped");
    for _ in 0..3 {
        assert!(studio.undo());
    }
    assert_eq!(whole(&studio), before);
}

/// Three layers, named a, b and c bottom to top, with undo on; b has a
/// mask, targeted, and is the current layer.
fn stacked() -> Studio {
    let mut studio = undoable(Cap::DEFAULT);
    for (name, shade) in [("a", 40), ("b", 120), ("c", 200)] {
        let pixels = RgbaImage::from_pixel(120, 90, image::Rgba([shade, shade, shade, 255]));
        studio.piece.place(name.to_owned(), pixels, String::new());
    }
    studio.piece.choose(1);
    assert!(studio.piece.add_mask(None, false));
    assert!(studio.piece.target_mask(true));
    // Undo starts here, with nothing to undo.
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio
}

fn names(studio: &Studio) -> Vec<&str> {
    studio.piece.doc.layers.iter().map(|layer| layer.props.name.as_str()).collect()
}

/// Arrange ([101]): the current layer moves up, down, to the top and to
/// the bottom, keeping its mask, its mask targeted and its place as the
/// current layer; each is one undo step, undone and redone exactly, and
/// a move to where it is already does nothing and records nothing.
#[test]
fn arrange_moves_the_current_layer_one_step_each() {
    let mut studio = stacked();
    let before = whole(&studio);
    let current = |studio: &Studio| studio.piece.layer().map(|layer| layer.props.name.clone());
    let moves = [
        (Arrange::Up, ["a", "c", "b"]),
        (Arrange::Bottom, ["b", "a", "c"]),
        (Arrange::Top, ["a", "c", "b"]),
        (Arrange::Down, ["a", "b", "c"]),
        (Arrange::Down, ["b", "a", "c"]),
    ];
    let mut states = vec![whole(&studio)];
    for (arrange, order) in moves {
        assert!(studio.key(CanvasKey::Arrange(arrange)), "{arrange:?}");
        assert_eq!(names(&studio), order, "{arrange:?}");
        assert_eq!(current(&studio).as_deref(), Some("b"), "{arrange:?}: still the current layer");
        assert!(studio.piece.layer().is_some_and(|layer| layer.mask.is_some()), "{arrange:?}: its mask");
        assert!(studio.piece.on_mask(), "{arrange:?}: its mask still targeted");
        states.push(whole(&studio));
    }
    assert!(!studio.arrange(Arrange::Bottom), "at the bottom already");
    assert!(!studio.arrange(Arrange::Down));
    for state in states.iter().rev().skip(1) {
        assert!(studio.undo());
        assert_eq!(&whole(&studio), state);
        assert_eq!(current(&studio).as_deref(), Some("b"));
    }
    assert!(!studio.undo(), "one step each, and no more");
    assert_eq!(whole(&studio), before);
    for state in states.iter().skip(1) {
        assert!(studio.redo());
        assert_eq!(&whole(&studio), state);
    }
    // The flatten follows the order: b on top covers the others where
    // all three cascaded imports overlap.
    let (x, y) = (SIZE.0 / 2 + 30, SIZE.1 / 2 + 30);
    assert!(studio.arrange(Arrange::Top));
    studio.frame();
    assert_eq!(studio.piece.flat().get_pixel(x, y)[0], 120);
    assert!(studio.undo());
    studio.frame();
    assert_eq!(studio.piece.flat().get_pixel(x, y)[0], 200, "c on top again");
}

/// A drag in the layer list (`move_layer`) moves any layer, current or
/// not, to any place, and the moved layer is the current one after;
/// undone, the old current layer is again. Not during a press, and not
/// past the stack.
#[test]
fn a_dragged_layer_lands_where_it_is_dropped() {
    let mut studio = stacked();
    assert!(studio.move_layer(2, 0));
    assert_eq!(names(&studio), ["c", "a", "b"]);
    assert_eq!(studio.piece.current(), Some(0));
    assert!(!studio.piece.on_mask(), "c has no mask to target");
    assert!(studio.undo());
    assert_eq!(names(&studio), ["a", "b", "c"]);
    assert_eq!(studio.piece.current(), Some(1));
    assert!(studio.piece.on_mask(), "b's mask is targeted again");
    assert!(!studio.move_layer(1, 1), "no move");
    assert!(!studio.move_layer(0, 3), "past the stack");
    assert!(!studio.move_layer(3, 0));
    studio.tool = Kind::Erase;
    studio.press(50.0, 50.0);
    assert!(!studio.move_layer(0, 2), "not during a press");
    studio.release();
}

/// Twins ([89]) keep their link through a reorder, and Mirror still
/// mirrors a gesture on one onto the other after it.
#[test]
fn twins_stay_linked_when_reordered() {
    let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
    let pixels = RgbaImage::from_pixel(50, 50, image::Rgba([10, 200, 10, 255]));
    studio.piece.place("plain".to_owned(), pixels, String::new());
    assert!(studio.move_layer(2, 0));
    assert!(studio.piece.twin(0).is_none(), "the plain layer isn't linked");
    assert!(studio.piece.twin(1).is_some() && studio.piece.twin(2).is_some());
    studio.piece.choose(2);
    assert!(studio.arrange(Arrange::Bottom));
    assert!(studio.piece.twin(0).is_some() && studio.piece.twin(2).is_some());
    assert!(studio.piece.twin(1).is_none());
    studio.piece.choose(0);
    studio.tool = Kind::Move;
    drag_stroke(&mut studio, (350.0, 420.0), (391.0, 377.0), 4);
    assert_eq!(mirrored(&studio), Ok(()), "moved after the reorder");
}

/// Two noisy 300 × 240 layers apart, n0 at (400, 600) and n1 at (900,
/// 1000), both selected with n0 current, Move in hand with transforms
/// on, undo on with nothing to undo, at 0.5×: their joint bounds are
/// (400, 600)–(1200, 1240).
fn grouped() -> (Studio, [RgbaImage; 2]) {
    let mut studio = undoable(Cap::DEFAULT);
    studio.camera.set_view(900.0, 800.0);
    studio.camera.zoom_at((450.0, 400.0), 0.5);
    studio.tool = Kind::Move;
    studio.transforms = true;
    let mut rng = fastrand::Rng::with_seed(102);
    let mut noisy = || RgbaImage::from_fn(300, 240, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
    let pixels = [noisy(), noisy()];
    for (i, (pixels, at)) in pixels.iter().zip([(400, 600), (900, 1000)]).enumerate() {
        studio.piece.place(format!("n{i}"), pixels.clone(), String::new());
        if let Some(layer) = studio.piece.layer_mut() {
            (layer.props.x, layer.props.y) = at;
        }
    }
    studio.piece.set_undo(Some(Cap::DEFAULT));
    assert!(studio.piece.pick(0), "Mod + click adds n0");
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1], Some(0)));
    assert!(studio.piece.grouped());
    assert_eq!(studio.grips(), Some(Rect { x0: 400, y0: 600, x1: 1200, y1: 1240 }), "the joint bounds");
    (studio, pixels)
}

fn corners(studio: &Studio) -> Vec<(i32, i32)> {
    studio.piece.doc.layers.iter().map(|layer| (layer.props.x, layer.props.y)).collect()
}

/// One undo step takes `studio` back to `before`, and redo to where it
/// was.
fn one_step(studio: &mut Studio, before: &Whole, what: &str) {
    let after = whole(studio);
    assert!(studio.undo(), "{what}: undoes");
    assert_eq!(&whole(studio), before, "{what}: undone exactly");
    assert!(!studio.undo(), "{what}: one step");
    assert!(studio.redo(), "{what}: redoes");
    assert_eq!(whole(studio), after, "{what}: redone exactly");
    assert!(studio.undo());
}

/// The Layers panel's clicks ([102]): Mod + click adds a layer to the
/// selection and makes it current, or takes it out (the topmost left
/// is then current, and the last one stays); Shift + click selects the
/// range from the current layer, which stays current; a plain click
/// selects one. The selection follows the layers through a reorder.
#[test]
fn layers_are_picked_by_mod_and_shift_click() {
    let mut studio = stacked();
    assert_eq!(studio.piece.selected(), [1]);
    assert!(studio.piece.pick(2));
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)));
    assert!(studio.piece.pick(1), "out again");
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2], Some(2)));
    assert!(!studio.piece.pick(2), "the last one stays");
    assert!(studio.piece.pick(0));
    assert!(studio.piece.pick(0), "the current one out: the topmost left is current");
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2], Some(2)));
    assert!(studio.piece.pick_range(0));
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1, 2], Some(2)));
    assert!(studio.piece.pick_range(1), "from the same anchor");
    assert_eq!(studio.piece.selected(), [1, 2]);
    assert!(studio.move_layer(1, 0), "a selected row dragged takes the others along");
    assert_eq!(names(&studio), ["b", "c", "a"]);
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![0, 1], Some(1)));
    studio.piece.choose(2);
    assert_eq!(studio.piece.selected(), [2], "a plain click selects one");
    assert!(!studio.piece.grouped());
}

/// Move, flip, turn, distort and the handles act on the group about
/// its joint bounds ([102]), each one undo step for both layers, and
/// Esc puts a group's move back. The painting tools stay on the
/// current layer.
#[test]
fn a_group_moves_flips_and_transforms_together() {
    let (mut studio, pixels) = grouped();
    let before = whole(&studio);

    drag_stroke(&mut studio, (550.0, 720.0), (650.0, 770.0), 4);
    assert_eq!(corners(&studio), [(500, 650), (1000, 1050)], "moved together");
    one_step(&mut studio, &before, "move");

    studio.press(550.0, 720.0);
    studio.drag(700.0, 720.0);
    studio.back_out();
    studio.release();
    assert_eq!(whole(&studio), before, "Esc puts both back");
    assert!(!studio.piece.can_undo());

    assert!(studio.flip(Flip { across: true, down: false }));
    assert_eq!(corners(&studio), [(900, 600), (400, 1000)], "across the joint bounds' middle");
    for (layer, pixels) in studio.piece.doc.layers.iter().zip(&pixels) {
        assert_eq!(layer.pixels(), &image::imageops::flip_horizontal(pixels), "each flipped in place");
    }
    one_step(&mut studio, &before, "flip");

    // A quarter turn about the joint centre (800, 920): each layer's
    // centre turns with it, and each lies on its side.
    turn(&mut studio, 90.0, true);
    let centres: Vec<(i32, i32)> = studio
        .piece
        .doc
        .layers
        .iter()
        .map(|layer| {
            let (w, h) = layer.pixels().dimensions();
            assert!(w.abs_diff(240) <= 3 && h.abs_diff(300) <= 3, "on its side: {w} × {h}");
            (layer.props.x + w as i32 / 2, layer.props.y + h as i32 / 2)
        })
        .collect();
    for (centre, want) in centres.iter().zip([(1000, 670), (600, 1170)]) {
        assert!(centre.0.abs_diff(want.0) <= 3 && centre.1.abs_diff(want.1) <= 3, "{centre:?}, not {want:?}");
    }
    assert!(studio.piece.pose().is_some(), "each keeps its pose");
    one_step(&mut studio, &before, "turn");

    distort(&mut studio, 2, (120.0, 80.0), false);
    assert!(whole(&studio) != before, "distorted");
    assert!(studio.piece.doc.layers.iter().all(|layer| layer.pixels().dimensions() != (300, 240)));
    one_step(&mut studio, &before, "distort");

    // The right handle half as wide again: each layer stretches, and
    // n1 moves out with its share.
    drag_stroke(&mut studio, (1200.0, 920.0), (1600.0, 920.0), 4);
    let sized: Vec<(i32, i32, u32, u32)> = studio
        .piece
        .doc
        .layers
        .iter()
        .map(|layer| (layer.props.x, layer.props.y, layer.pixels().width(), layer.pixels().height()))
        .collect();
    for (got, want) in sized.iter().zip([(400, 600, 450, 240), (1150, 1000, 450, 240)]) {
        let near = |a: i32, b: i32| a.abs_diff(b) <= 1;
        assert!(
            near(got.0, want.0) && near(got.1, want.1) && near(got.2 as i32, want.2) && got.3 == want.3,
            "{got:?}, not {want:?}"
        );
    }
    one_step(&mut studio, &before, "resize");

    studio.tool = Kind::Erase;
    studio.press(550.0, 720.0);
    studio.drag(560.0, 730.0);
    studio.release();
    assert_eq!(studio.piece.doc.layers[1].pixels(), &pixels[1], "a brush paints the current layer alone");
    assert!(studio.piece.doc.layers[0].pixels() != &pixels[0]);
}

/// Adjust ([122], [131]): the values go live onto the current layer
/// alone, whatever else is selected; letting go is one undo step and
/// putting them back records none; Merge down bakes the lower layer's
/// adjustment into its pixels, the upper going in through its own,
/// and the piece shows the same.
#[test]
fn adjust_is_live_on_the_current_layer() {
    use zyme_format::Adjust;
    let mut studio = stacked();
    assert!(studio.piece.pick(2));
    let before = whole(&studio);
    let hsl = Adjust::hsl;
    let of = |studio: &Studio| studio.piece.doc.layers.iter().map(|l| l.props.adjust).collect::<Vec<_>>();

    assert!(studio.piece.adjust_layer(hsl(40.0, 10.0, -20.0)));
    assert!(studio.piece.adjust_layer(hsl(400.0, 10.0, -30.0)));
    assert!(!studio.piece.adjust_layer(hsl(180.0, 10.0, -30.0)), "clamped: the same");
    studio.piece.settle_props();
    let set = hsl(180.0, 10.0, -30.0);
    assert_eq!(of(&studio), [Adjust::default(), Adjust::default(), set], "the current layer alone");
    one_step(&mut studio, &before, "adjust");

    assert!(studio.piece.adjust_layer(hsl(0.0, 0.0, 50.0)));
    assert!(studio.piece.revert_props());
    assert_eq!(whole(&studio), before, "Cancel puts it back");
    assert!(!studio.undo(), "and records nothing");

    // Merge down: the lower layer's HSL baked in.
    studio.piece.choose(2);
    let layers = &mut studio.piece.doc.layers;
    layers[1].props.adjust = Adjust { brightness: 30.0, contrast: 45.0, ..hsl(0.0, 0.0, -50.0) };
    layers[2].props.adjust = Adjust { contrast: -20.0, ..hsl(0.0, 0.0, 40.0) };
    layers[2].props.x += 30;
    let look = looks(&studio);
    assert!(studio.merge(Merge::Down));
    assert_eq!(studio.piece.doc.layers[1].props.adjust, Adjust::default(), "baked in");
    assert!(looks(&studio) == look, "the piece shows the same");
}

/// Hide, show, opacity, blend, duplicate and delete act on every
/// selected layer ([102]), each one undo step; the eye on a row that
/// isn't selected acts on that one alone.
#[test]
fn layer_commands_act_on_the_selection() {
    let mut studio = stacked();
    assert!(studio.piece.pick(2));
    let before = whole(&studio);
    let visible = |studio: &Studio| studio.piece.doc.layers.iter().map(|l| l.props.visible).collect::<Vec<_>>();

    assert!(studio.piece.toggle_visible(1));
    assert_eq!(visible(&studio), [true, false, false]);
    one_step(&mut studio, &before, "hide");
    assert!(studio.piece.toggle_visible(0));
    assert_eq!(visible(&studio), [false, true, true], "not selected: alone");
    one_step(&mut studio, &before, "hide one");

    assert!(studio.piece.adjust_opacity(0.5));
    assert!(studio.piece.adjust_opacity(0.3));
    studio.piece.settle_props();
    let opacity: Vec<f32> = studio.piece.doc.layers.iter().map(|l| l.props.opacity).collect();
    assert_eq!(opacity, [1.0, 0.3, 0.3]);
    one_step(&mut studio, &before, "opacity");

    studio.piece.set_blend(Blend::Screen);
    let blends: Vec<Blend> = studio.piece.doc.layers.iter().map(|l| l.props.blend).collect();
    assert_eq!(blends, [Blend::Normal, Blend::Screen, Blend::Screen]);
    one_step(&mut studio, &before, "blend");

    assert!(studio.selecting(SelectKey::Copy), "Mod + J with nothing selected duplicates");
    assert_eq!(names(&studio), ["a", "b", "b copy", "c", "c copy"]);
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![2, 4], Some(4)), "the copies");
    assert!(studio.piece.doc.layers[2].mask.is_some(), "with its mask");
    one_step(&mut studio, &before, "duplicate");
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)), "undone, as selected");

    assert!(studio.delete_layers());
    assert_eq!(names(&studio), ["a"]);
    assert_eq!(studio.piece.current(), Some(0));
    one_step(&mut studio, &before, "delete");
    assert_eq!((studio.piece.selected(), studio.piece.current()), (vec![1, 2], Some(2)), "undone, as selected");

    studio.piece.pick_range(0);
    assert!(studio.delete_layers());
    assert!(studio.piece.doc.layers.is_empty() && studio.piece.current().is_none(), "all of them");
    assert!(!studio.delete_layers());
    assert!(studio.undo());
    assert_eq!(whole(&studio), before);
}

/// Arrange with several selected ([102]) moves each as far as the
/// others and the ends allow, keeping their order; a drag of a
/// selected row moves the block. One undo step each.
#[test]
fn selected_layers_arrange_together() {
    let mut studio = stacked();
    let pixels = RgbaImage::from_pixel(60, 60, image::Rgba([90, 90, 90, 255]));
    studio.piece.place("d".to_owned(), pixels, String::new());
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio.piece.choose(0);
    assert!(studio.piece.pick(2));
    let before = whole(&studio);
    assert!(studio.arrange(Arrange::Up));
    assert_eq!(names(&studio), ["b", "a", "d", "c"]);
    assert_eq!(studio.piece.selected(), [1, 3], "the selection follows");
    assert_eq!(studio.piece.layer().map(|l| l.props.name.as_str()), Some("c"));
    one_step(&mut studio, &before, "up");
    assert!(studio.arrange(Arrange::Top));
    assert_eq!(names(&studio), ["b", "d", "a", "c"]);
    assert!(!studio.arrange(Arrange::Up), "at the top already");
    assert!(studio.arrange(Arrange::Bottom));
    assert_eq!(names(&studio), ["a", "c", "b", "d"]);
    assert!(studio.undo() && studio.undo());
    assert_eq!(whole(&studio), before);
    assert!(studio.move_layer(0, 3), "a's row dragged to the top");
    assert_eq!(names(&studio), ["b", "d", "a", "c"]);
    one_step(&mut studio, &before, "drag");
}

/// With Mirror on, a group's move and turn keep each twin mirrored
/// ([89]): a selected twin of another selected layer follows it by
/// mirroring rather than moving on its own.
#[test]
fn a_group_keeps_its_twins_mirrored() {
    let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
    let pixels = RgbaImage::from_pixel(50, 50, image::Rgba([10, 200, 10, 255]));
    studio.piece.place("plain".to_owned(), pixels, String::new());
    studio.piece.set_undo(Some(Cap::DEFAULT));
    studio.transforms = true;
    studio.piece.choose(0);
    assert!(studio.piece.pick_range(2));
    assert_eq!(studio.piece.sources(), [0, 2], "the twin follows its source");
    let before = whole(&studio);
    let plain = corners(&studio)[2];
    studio.tool = Kind::Move;
    drag_stroke(&mut studio, (790.0, 1000.0), (750.0, 1040.0), 4);
    assert_eq!(corners(&studio)[2], (plain.0 - 40, plain.1 + 40), "the plain layer moved");
    assert_eq!(mirrored(&studio), Ok(()), "moved");
    one_step(&mut studio, &before, "move");
    turn(&mut studio, 30.0, true);
    assert_eq!(mirrored(&studio), Ok(()), "turned");
    one_step(&mut studio, &before, "turn");
}

/// The piece as it shows: every visible layer flattened.
fn looks(studio: &Studio) -> RgbaImage {
    zyme_format::flatten(&studio.piece.doc)
}

/// Merge down ([103]): the current layer goes into the one below
/// through its blend mode, opacity and mask, the lower one's mask
/// applied first; the result is the lower layer, covering both, with
/// its name, blend, opacity and lineage, and the piece shows the same.
/// A hidden upper layer is dropped. One undo step, exactly.
#[test]
fn merge_down_blends_the_layer_into_the_one_below() {
    let mut studio = undoable(Cap::DEFAULT);
    let lower = RgbaImage::from_fn(200, 160, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 90, 255]));
    studio.piece.place("lower".to_owned(), lower, "paper.png".to_owned());
    let upper = RgbaImage::from_fn(150, 150, |x, _| image::Rgba([200, 60, 30, (x * 255 / 150) as u8]));
    studio.piece.place("upper".to_owned(), upper, "ink.png".to_owned());
    let layers = &mut studio.piece.doc.layers;
    (layers[0].props.x, layers[0].props.y) = (300, 400);
    (layers[1].props.x, layers[1].props.y) = (420, 380);
    layers[1].props.blend = Blend::Multiply;
    layers[1].props.opacity = 0.6;
    // Each hides a band of itself.
    let band = |width, height| GrayImage::from_fn(width, height, |x, _| image::Luma([if x < 40 { 0 } else { 255 }]));
    layers[0].mask = Some(zyme_format::Mask::new(0, 0, band(200, 160), 255));
    layers[1].mask = Some(zyme_format::Mask::new(10, 0, band(60, 150), 255));
    studio.piece.set_undo(Some(Cap::DEFAULT));
    let (before, look) = (whole(&studio), looks(&studio));

    assert!(studio.merge(Merge::Down));
    assert_eq!(names(&studio), ["lower"]);
    assert_eq!(studio.piece.current(), Some(0));
    let merged = &studio.piece.doc.layers[0];
    assert!(merged.mask.is_none(), "the masks applied");
    assert_eq!((merged.props.x, merged.props.y), (300, 380));
    assert_eq!(merged.pixels().dimensions(), (270, 180), "covering both");
    assert_eq!(merged.props.derived_from.as_deref(), Some("paper.png"), "the lower layer's lineage");
    assert_eq!(merged.pixels().get_pixel(10, 30)[3], 0, "where the lower mask hid it");
    assert!(looks(&studio) == look, "the piece shows the same");
    one_step(&mut studio, &before, "merge down");

    // The lower layer's own blend and opacity stay, and apply to both.
    studio.piece.doc.layers[0].props.blend = Blend::Screen;
    studio.piece.doc.layers[0].props.opacity = 0.4;
    assert!(studio.merge(Merge::Down));
    let props = &studio.piece.doc.layers[0].props;
    assert_eq!((props.name.as_str(), props.blend, props.opacity), ("lower", Blend::Screen, 0.4));
    assert!(studio.undo());

    // A hidden upper layer is dropped: the lower one, its mask applied.
    studio.piece.doc.layers[0].props = before[0].0.clone();
    studio.piece.doc.layers[1].props.visible = false;
    let masked = studio.piece.doc.layers[0].masked().into_owned();
    assert!(studio.merge(Merge::Down));
    let merged = &studio.piece.doc.layers[0];
    let kept = image::imageops::crop_imm(merged.pixels(), 0, 20, 200, 160).to_image();
    assert!(kept == masked, "only the lower layer's pixels");
    assert_eq!(merged.pixels().get_pixel(250, 10)[3], 0, "nothing of the upper");
    assert!(studio.undo());

    studio.piece.choose(0);
    assert!(!studio.merge(Merge::Down), "nothing below the bottom layer");
    assert!(!studio.merge(Merge::Visible), "one visible layer");
}

/// Merge selected ([103]): the selected layers become one at the
/// topmost one's place, with its name, normal and opaque, through their
/// blends, opacities and masks; Mod + E does it with several selected.
/// Merge visible merges the visible ones and leaves a hidden one as it
/// is. Each is one undo step, the selection back with it.
#[test]
fn merge_selected_and_visible_make_one_layer() {
    let mut studio = stacked();
    studio.piece.doc.layers[2].props.blend = Blend::Multiply;
    studio.piece.doc.layers[2].props.opacity = 0.5;
    studio.piece.doc.layers[1].mask.as_mut().expect("b's mask").pixels_mut().fill(120);
    studio.piece.choose(1);
    assert!(studio.piece.pick(2));
    let before = whole(&studio);

    // b and c onto nothing, at their joint bounds, as the flatten has them.
    let (b, c) = (studio.piece.doc.layers[1].clone(), studio.piece.doc.layers[2].clone());
    let rect = studio.piece.rect_of(1).union(studio.piece.rect_of(2));
    let mut alone = zyme_format::Document::new((rect.x1 - rect.x0) as u32, (rect.y1 - rect.y0) as u32);
    alone.layers = vec![b, c];
    for layer in &mut alone.layers {
        layer.props.x -= rect.x0;
        layer.props.y -= rect.y0;
    }
    let expected = zyme_format::flatten(&alone);

    assert!(studio.key(CanvasKey::Merge(Merge::Down)), "Mod + E with several");
    assert_eq!(names(&studio), ["a", "c"]);
    assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(1), vec![1]));
    let merged = &studio.piece.doc.layers[1];
    assert!(*merged.pixels() == expected);
    assert_eq!((merged.props.x, merged.props.y), (rect.x0, rect.y0));
    assert_eq!((merged.props.blend, merged.props.opacity, merged.props.visible), (Blend::Normal, 1.0, true));
    assert!(merged.mask.is_none() && merged.props.derived_from.is_none(), "no mask, lineage severed");
    one_step(&mut studio, &before, "merge selected");
    assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(2), vec![1, 2]), "undone, as selected");

    // Two not side by side: the merged layer lands at the topmost's place.
    studio.piece.choose(0);
    assert!(studio.piece.pick(2));
    assert!(studio.merge(Merge::Selected));
    assert_eq!(names(&studio), ["b", "c"]);
    assert!(studio.undo());

    // Merge visible with b hidden: a and c merge, b stays as it was.
    studio.piece.choose(1);
    assert!(studio.piece.toggle_visible(1));
    let hidden = studio.piece.doc.layers[1].clone();
    let look = looks(&studio);
    assert!(studio.merge(Merge::Visible));
    assert_eq!(names(&studio), ["b", "c"]);
    assert!(studio.piece.doc.layers[0] == hidden, "the hidden layer untouched");
    assert_eq!(studio.piece.current(), Some(1));
    assert!(looks(&studio) == look);
    assert!(studio.undo());
    assert!(studio.piece.toggle_visible(2));
    assert!(!studio.merge(Merge::Visible), "one visible layer");
    assert!(!studio.merge(Merge::Selected), "one selected");
}

/// Flatten image ([103]): one layer the canvas's size, what the piece
/// shows, masks applied, hidden layers and what hangs off the canvas
/// gone, its transparency kept. One undo step, the selection back.
#[test]
fn flatten_image_leaves_one_layer_the_canvas_size() {
    let mut studio = stacked();
    studio.piece.doc.layers[1].mask.as_mut().expect("b's mask").pixels_mut().fill(0);
    studio.piece.doc.layers[0].props.visible = false;
    studio.piece.doc.layers[2].props.x = -50;
    studio.piece.choose(1);
    assert!(studio.piece.pick(2));
    let (before, look) = (whole(&studio), looks(&studio));
    assert!(studio.merge(Merge::Flatten));
    assert_eq!(names(&studio), [crate::piece::FLATTENED]);
    assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(0), vec![0]));
    let flat = &studio.piece.doc.layers[0];
    assert_eq!((flat.props.x, flat.props.y, flat.pixels().dimensions()), (0, 0, SIZE));
    assert!(*flat.pixels() == look && flat.mask.is_none());
    let a = before[0].0.clone();
    assert_eq!(flat.pixels().get_pixel(a.x as u32 + 1, a.y as u32 + 1)[3], 0, "hidden a is gone, b masked out");
    assert_eq!(flat.pixels().get_pixel(SIZE.0 - 1, SIZE.1 - 1)[3], 0, "the paper stays clear");
    one_step(&mut studio, &before, "flatten");
    assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(2), vec![1, 2]), "undone, as selected");
    studio.piece.doc.layers.clear();
    studio.piece.choose(0);
    assert!(!studio.merge(Merge::Flatten), "no layer");
}

/// Flatten image and Merge visible trim to the canvas ([190]): a layer
/// hanging off the left edge, merged and moved back in, shows nothing
/// where the overhang was. Merge down keeps the overhang, and Merge
/// visible's trim is part of its one undo step.
#[test]
fn flatten_and_merge_visible_trim_to_the_canvas() {
    // Layer c hangs 50 pixels off the left edge; a and b stay on.
    let hanging = || {
        let mut studio = stacked();
        studio.piece.doc.layers[2].props.x = -50;
        studio.piece.choose(2);
        studio
    };
    // The merged layer, moved 50 pixels right: is the column it brought
    // in from past the edge clear?
    let overhang_after = |merge: Merge| {
        let mut studio = hanging();
        let row = studio.piece.doc.layers[2].props.y + 1;
        let before = whole(&studio);
        assert!(studio.merge(merge), "{merge:?} merges");
        let current = studio.piece.current().expect("a merged layer");
        let layer = &studio.piece.doc.layers[current];
        let (x, y) = (layer.props.x, layer.props.y);
        let bounds = Rect::sized(x, y, layer.pixels().width(), layer.pixels().height());
        let inside = Rect::sized(0, 0, SIZE.0, SIZE.1);
        if merge != Merge::Down {
            assert_eq!(bounds.intersect(inside), bounds, "{merge:?}: within the canvas");
            one_step(&mut studio, &before, &format!("{merge:?}"));
            assert!(studio.redo());
        }
        // What lands at canvas (10, row) after the move came from (-40, row).
        let layer = &studio.piece.doc.layers[studio.piece.current().expect("a merged layer")];
        let (from_x, from_y) = (u32::try_from(-40 - layer.props.x), u32::try_from(row - layer.props.y));
        from_x
            .ok()
            .zip(from_y.ok())
            .and_then(|(fx, fy)| layer.pixels().get_pixel_checked(fx, fy))
            .map_or(0, |pixel| pixel[3])
    };
    assert_eq!(overhang_after(Merge::Flatten), 0, "flatten: the overhang is gone");
    assert_eq!(overhang_after(Merge::Visible), 0, "merge visible: the overhang is gone");
    assert_eq!(overhang_after(Merge::Down), 255, "merge down: the overhang is kept");
}

/// A merge ends the twins' link and the kept pose of the layers it
/// merges ([103]): the merged layer follows nothing.
#[test]
fn a_merge_ends_twins_and_kept_poses() {
    let mut studio = mirror_studio(crate::mirror::Axis::Vertical);
    studio.transforms = true;
    studio.tool = Kind::Move;
    turn(&mut studio, 25.0, false);
    assert!(studio.piece.pose().is_some() && studio.piece.twin(0).is_some());
    let current = studio.piece.current().expect("a twin");
    studio.piece.choose(current.max(1));
    assert!(studio.merge(Merge::Down));
    assert_eq!(studio.piece.doc.layers.len(), 1);
    assert!(studio.piece.twin(0).is_none(), "unlinked");
    assert!(studio.piece.pose().is_none(), "its pose ended");
}

/// Four layers over the same 400 px square at (100, 100), bottom up: an
/// opaque one; one opaque on its left quarter and faint (alpha 20,
/// under `PICK_ALPHA`) elsewhere; one hidden; one masked out wholly.
/// And an opaque 100 px one at (700, 700) on top, current.
fn picking() -> Studio {
    let mut studio = new_studio();
    let square = |name: &str, pixels: RgbaImage, studio: &mut Studio| {
        studio.piece.place(name.to_owned(), pixels, String::new());
        let layer = studio.piece.layer_mut().expect("placed");
        (layer.props.x, layer.props.y) = (100, 100);
    };
    square("opaque", RgbaImage::from_pixel(400, 400, image::Rgba([40, 40, 40, 255])), &mut studio);
    let faint = RgbaImage::from_fn(400, 400, |x, _| image::Rgba([90, 90, 90, if x < 100 { 255 } else { 20 }]));
    square("faint", faint, &mut studio);
    square("hidden", RgbaImage::from_pixel(400, 400, image::Rgba([0, 0, 0, 255])), &mut studio);
    studio.piece.layer_mut().expect("placed").props.visible = false;
    square("masked", RgbaImage::from_pixel(400, 400, image::Rgba([0, 0, 0, 255])), &mut studio);
    studio.piece.layer_mut().expect("placed").mask = Some(zyme_format::Mask::new(0, 0, GrayImage::new(0, 0), 0));
    studio.piece.place("top".to_owned(), RgbaImage::from_pixel(100, 100, image::Rgba([200, 0, 0, 255])), String::new());
    let layer = studio.piece.layer_mut().expect("placed");
    (layer.props.x, layer.props.y) = (700, 700);
    studio.camera.set_view(900.0, 800.0);
    studio.camera.fit();
    studio
}

fn click(studio: &mut Studio, (x, y): (f32, f32)) {
    studio.press(x, y);
    studio.release();
}

fn double_click(studio: &mut Studio, (x, y): (f32, f32)) -> bool {
    click(studio, (x, y));
    click(studio, (x, y));
    let (sx, sy) = studio.camera.to_screen(x, y);
    studio.double_click(sx, sy)
}

/// Picking ([129]): the topmost layer that shows at a point, past a
/// hidden one, one masked out and one too faint there.
#[test]
fn the_topmost_layer_that_shows_is_picked() {
    let studio = picking();
    assert_eq!(studio.piece.layer_at(150.0, 150.0), Some(1), "the faint layer's opaque quarter");
    assert_eq!(studio.piece.layer_at(300.0, 300.0), Some(0), "through its faint part, the hidden and the masked");
    assert_eq!(studio.piece.layer_at(750.0, 750.0), Some(4));
    assert_eq!(studio.piece.layer_at(600.0, 300.0), None, "the paper");
    assert_eq!(studio.piece.layer_at(-50.0, 300.0), None, "the pasteboard");
    // A layer at a low opacity lets the pick through too.
    let mut studio = picking();
    studio.piece.doc.layers[1].props.opacity = 0.05;
    assert_eq!(studio.piece.layer_at(150.0, 150.0), Some(0));
}

/// A double-click with Move makes the layer under it current, with its
/// handles, out of a multi-select too; on nothing it picks nothing.
/// No other tool picks.
#[test]
fn a_double_click_picks_the_layer_under_it() {
    let mut studio = picking();
    assert!(studio.piece.pick(1), "a multi-select of two");
    assert!(double_click(&mut studio, (300.0, 300.0)));
    assert_eq!((studio.piece.current(), studio.piece.selected()), (Some(0), vec![0]));
    assert_eq!(studio.grips(), Some(Rect::sized(100, 100, 400, 400)), "its handles show at once");
    assert!(!double_click(&mut studio, (600.0, 300.0)), "nothing there");
    assert_eq!(studio.piece.current(), Some(0), "the current layer stays");
    assert!(studio.handles_hidden(), "its clicks put the handles away");
    assert!(double_click(&mut studio, (750.0, 750.0)));
    assert!(!studio.handles_hidden(), "a pick shows them");
    assert_eq!(studio.piece.layer_rect(), Rect::sized(700, 700, 100, 100), "the clicks moved nothing");
    studio.tool = Kind::Erase;
    let (x, y) = studio.camera.to_screen(150.0, 150.0);
    assert!(!studio.double_click(x, y), "Move's alone");
    assert_eq!(studio.piece.current(), Some(4));
}

/// An app with the handles off ([555], `Canvas::handles`) has none to show,
/// with Move or Warp, and has them back as it turns them on.
#[test]
fn an_app_can_have_no_handles_or_lattice_shown() {
    let mut studio = picking();
    for (tool, has) in [(Kind::Move, "handles"), (Kind::Warp, "a lattice")] {
        studio.tool = tool;
        studio.handles = false;
        assert!(studio.grips().is_none() && studio.nodes().is_empty() && studio.guides().is_empty(), "{tool:?}");
        studio.handles = true;
        assert!(studio.grips().is_some() || !studio.nodes().is_empty(), "{tool:?} has {has} again");
    }
}

/// A click where no layer shows hides the handles, the layer staying
/// current; a click on a layer that isn't current doesn't (the first
/// of a double-click). A press on the current layer's pixels doesn't
/// bring them back ([385]); a double-click on a layer, or taking Move up
/// again, does. With them showing, a drag from nowhere moves the layer.
#[test]
fn a_click_off_every_layer_hides_the_handles() {
    let mut studio = picking();
    click(&mut studio, (300.0, 300.0));
    assert!(!studio.handles_hidden(), "a layer shows there, if not the current one");
    for at in [(600.0, 300.0), (-80.0, -80.0)] {
        click(&mut studio, at);
        assert!(studio.handles_hidden(), "{at:?}: the paper and the pasteboard hide them");
        assert!(studio.grips().is_none() && studio.nodes().is_empty() && studio.corners().is_empty());
        assert_eq!(studio.piece.current(), Some(4), "the layer stays current");
        click(&mut studio, (750.0, 750.0));
        assert!(studio.handles_hidden(), "a click on its pixels leaves them away");
        assert!(double_click(&mut studio, (750.0, 750.0)));
        assert!(!studio.handles_hidden(), "a double-click on it brings them back");
    }
    click(&mut studio, (600.0, 300.0));
    assert!(studio.choose_tool(Kind::Move), "Move again");
    assert!(!studio.handles_hidden());
    // Showing, a drag from the paper moves the layer, handles and all.
    stroke(&mut studio, (600.0, 300.0), (640.0, 300.0));
    assert!(!studio.handles_hidden(), "a drag isn't a click");
    assert_eq!(studio.piece.layer_rect(), Rect::sized(740, 700, 100, 100));
}

/// With Move's handles put away, Move does nothing ([385], the author's
/// ruling of 23 November 2026): a click or a drag, from the paper, the
/// layer's pixels or where a handle was, moves, resizes and turns
/// nothing and makes no undo step. Panning still works; with the handles
/// shown again, Move is as it was.
#[test]
fn move_does_nothing_while_its_handles_are_away() {
    let mut studio = picking().with_undo(Cap::DEFAULT);
    studio.transforms = true;
    click(&mut studio, (600.0, 300.0));
    assert!(studio.handles_hidden());
    assert!(!studio.piece.can_undo(), "a click is no step");
    let layers = |studio: &Studio| {
        let layers = studio.piece.doc.layers.iter();
        layers.map(|l| (l.props.x, l.props.y, l.pixels().dimensions())).collect::<Vec<_>>()
    };
    let before = layers(&studio);
    // The paper, the layer's pixels, a corner handle, just outside it.
    for from in [(600.0, 300.0), (750.0, 750.0), (700.0, 700.0), (690.0, 690.0)] {
        assert_eq!(studio.press(from.0, from.1), Pressed::Missed, "{from:?}");
        assert!(!studio.pressing());
        studio.drag(from.0 + 40.0, from.1 + 30.0);
        assert!(!studio.release());
        assert_eq!(layers(&studio), before, "{from:?}: nothing moved");
        assert!(studio.handles_hidden(), "{from:?}: the handles stay away");
    }
    assert!(!studio.piece.can_undo(), "nothing to take back");
    // The view still pans, with Space held.
    let origin = studio.camera.origin();
    studio.hand.key(NavKey::Space, true);
    assert_eq!(studio.pointer_down(400.0, 400.0, false), None, "a pan");
    studio.pointer_moved(450.0, 420.0);
    studio.pointer_up();
    studio.hand.key(NavKey::Space, false);
    assert_ne!(studio.camera.origin(), origin, "panned");
    assert_eq!(layers(&studio), before);
    // Shown again by a double-click, a drag moves the layer, one step.
    assert!(double_click(&mut studio, (750.0, 750.0)));
    stroke(&mut studio, (750.0, 750.0), (790.0, 750.0));
    assert_eq!(studio.piece.layer_rect(), Rect::sized(740, 700, 100, 100));
    assert!(studio.piece.can_undo());
}

/// A studio for adjustment layers ([133]): 400 × 300, undo on,
/// adjustment layers on, two picture layers (a gradient under a smaller
/// patch), the top one current.
fn adjusting() -> Studio {
    let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (400, 300)).with_undo(Cap::DEFAULT);
    studio.adjustments = true;
    // White in hand, so the Brush paints an effect in ([153]).
    studio.greys = Greys::with_fore(255);
    let gradient = RgbaImage::from_fn(400, 300, |x, y| {
        image::Rgba([(x * 255 / 400) as u8, (y * 255 / 300) as u8, ((x + y) % 256) as u8, 255])
    });
    studio.piece.place("base".to_owned(), gradient, String::new());
    let patch = RgbaImage::from_fn(120, 80, |x, _| image::Rgba([250, 20, 40, if x < 60 { 255 } else { 160 }]));
    studio.piece.place("patch".to_owned(), patch, String::new());
    studio.piece.redraw();
    studio
}

/// The view is the whole flatten, exactly.
fn shows_the_flatten(studio: &mut Studio) -> bool {
    studio.piece.redraw();
    *studio.piece.flat() == zyme_format::flatten(&studio.piece.doc)
}

/// A brush of `tool`, `size` canvas pixels across, hard, at `strength`.
fn mask_brush(studio: &mut Studio, tool: Kind, size: f32, strength: f32) {
    studio.tool = tool;
    let zoom = studio.camera.zoom();
    let settings = &mut studio.settings[tool as usize];
    (settings.size, settings.softness, settings.strength) = (size * zoom, 0.0, strength);
}

/// The current layer's mask, whole.
fn mask_of(studio: &Studio) -> GrayImage {
    studio.piece.layer().and_then(|layer| layer.mask.as_ref()).map(|mask| mask.pixels().clone()).unwrap_or_default()
}

const BLUR: zyme_format::Effect = zyme_format::Effect::Blur { radius: 6.0 };
const NOISE: zyme_format::Effect = zyme_format::Effect::Noise { amount: 0.6, size: 1, seed: 11 };
const HSV: zyme_format::Effect = zyme_format::Effect::Hsv { hue: 120.0, saturation: -40.0, lightness: 10.0 };

/// Each type lands above the current layer, current after, named for
/// its type, its mask black over the canvas: the view doesn't change.
/// One undo step each. With adjustment layers off, nothing is added.
#[test]
fn each_type_is_added_above_the_current_layer_empty() {
    let mut off = adjusting();
    off.adjustments = false;
    assert!(!off.add_adjustment(BLUR, true), "off unless the app turns it on");
    let mut studio = adjusting();
    let before = studio.piece.flat().clone();
    studio.piece.choose(0);
    for (effect, name) in [(BLUR, "Blur"), (NOISE, "Dust"), (HSV, "Hue/Saturation")] {
        let below = studio.piece.current().expect("a layer");
        assert!(studio.add_adjustment(effect, true));
        let layer = studio.piece.layer().expect("current");
        assert_eq!(studio.piece.current(), Some(below + 1), "{name}: above the current layer");
        assert_eq!((layer.props.name.as_str(), layer.effect), (name, Some(effect)));
        assert_eq!(studio.effect(), Some(effect));
        let mask = layer.mask.as_ref().expect("a mask");
        assert_eq!(mask.pixels().dimensions(), (400, 300));
        assert!(mask.pixels().iter().all(|&v| v == 0), "{name}: empty");
        assert!(shows_the_flatten(&mut studio));
        assert!(*studio.piece.flat() == before, "{name}: nothing changes until it's painted");
    }
    assert_eq!(studio.piece.doc.layers.len(), 5);
    assert_eq!(studio.piece.doc.layers[4].props.name, "patch", "the top layer stays on top");
    assert!(studio.undo() && studio.undo() && studio.undo());
    assert_eq!(studio.piece.doc.layers.len(), 2);
    assert!(studio.redo());
    assert_eq!(studio.effect(), Some(BLUR));
}

/// A new adjustment layer covers the whole canvas ([155]): its mask all
/// white, so a blur shows everywhere at once and the view is the flatten.
/// With a selection, the mask is the selection, its soft edge included, and
/// the selection is dropped (Reselect brings it back). Hidden, it's black
/// either way. One undo step, which leaves the selection dropped.
#[test]
fn a_new_adjustment_covers_the_whole_canvas_or_the_selection() {
    let mut studio = adjusting();
    let before = studio.piece.flat().clone();
    assert!(studio.add_adjustment(NOISE, false));
    let mask = mask_of(&studio);
    assert_eq!(mask.dimensions(), (400, 300));
    assert!(mask.iter().all(|&v| v == 255), "all white");
    assert!(shows_the_flatten(&mut studio));
    // How many pixels of `columns` differ from before.
    let changed = |studio: &Studio, columns: std::ops::Range<u32>| {
        let flat = studio.piece.flat();
        let count = columns.clone().flat_map(|x| (0..300).map(move |y| (x, y)));
        count.filter(|&(x, y)| flat.get_pixel(x, y) != before.get_pixel(x, y)).count() as u32
    };
    assert!(changed(&studio, 0..400) > 400 * 300 * 9 / 10, "grained everywhere at once");
    assert!(studio.undo());
    assert!(shows_the_flatten(&mut studio) && *studio.piece.flat() == before, "one step");

    // A selection with a soft edge becomes the mask, and is dropped.
    let selected = GrayImage::from_fn(400, 300, |x, _| {
        image::Luma([if x < 150 {
            255
        } else if x < 160 {
            128
        } else {
            0
        }])
    });
    assert!(studio.select(selected.clone(), Combine::Replace));
    assert!(studio.add_adjustment(NOISE, false));
    assert!(mask_of(&studio) == selected, "the selection, feather and all");
    assert!(studio.selection().is_none(), "the selection is dropped");
    assert!(shows_the_flatten(&mut studio));
    assert!(changed(&studio, 0..150) > 150 * 300 * 9 / 10, "grained inside");
    assert_eq!(changed(&studio, 160..400), 0, "untouched outside");
    assert!(studio.selecting(SelectKey::Reselect), "Reselect brings it back");
    assert!(studio.selection().is_some());

    // Hidden: the selection's inverse, or all black with none.
    assert!(studio.add_adjustment(BLUR, true));
    assert!(mask_of(&studio).enumerate_pixels().all(|(x, y, v)| v[0] == 255 - selected.get_pixel(x, y)[0]));
    assert!(studio.add_adjustment(HSV, true));
    assert!(mask_of(&studio).iter().all(|&v| v == 0), "all black");
}

/// The brushes paint an adjustment layer's mask: the Brush, white in
/// hand, paints the effect in and Erase takes it out (black); painting in and
/// erasing all of it out leaves the mask black again. The pixels
/// below never change, the view is the flatten after every stroke,
/// and undo takes a stroke back.
#[test]
fn brushes_paint_the_effect_in_and_erase_it_out() {
    for effect in [BLUR, NOISE, HSV] {
        let mut studio = adjusting();
        let pictures: Vec<RgbaImage> = studio.piece.doc.layers.iter().map(|l| l.pixels().clone()).collect();
        assert!(studio.add_adjustment(effect, true));
        mask_brush(&mut studio, Kind::Brush, 40.0, 1.0);
        drag_stroke(&mut studio, (100.0, 150.0), (300.0, 150.0), 8);
        let mask = mask_of(&studio);
        assert_eq!(mask.get_pixel(200, 150)[0], 255, "{effect:?}: painted in");
        assert_eq!(mask.get_pixel(200, 50)[0], 0, "{effect:?}: only where it was painted");
        assert!(shows_the_flatten(&mut studio), "{effect:?}");
        let with = studio.piece.flat().get_pixel(200, 150).0;
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.visible = false;
        }
        assert!(zyme_format::flatten(&studio.piece.doc).get_pixel(200, 150).0 != with, "{effect:?} shows");
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.visible = true;
        }
        // Undo takes the stroke back, redo brings it.
        assert!(studio.undo());
        assert!(mask_of(&studio).iter().all(|&v| v == 0), "{effect:?}: undone");
        assert!(studio.redo());
        assert!(mask_of(&studio) == mask);
        mask_brush(&mut studio, Kind::Erase, 70.0, 1.0);
        drag_stroke(&mut studio, (90.0, 150.0), (310.0, 150.0), 8);
        assert!(mask_of(&studio).iter().all(|&v| v == 0), "{effect:?}: erased out, all black");
        assert!(shows_the_flatten(&mut studio));
        let after: Vec<RgbaImage> =
            studio.piece.doc.layers.iter().filter(|l| !l.is_adjustment()).map(|l| l.pixels().clone()).collect();
        assert!(after == pictures, "{effect:?}: the pixels below never change");
    }
}

/// Noise on an adjustment layer's mask lays greyscale grain, a texture of
/// its own, not the effect painted in flat ([153]); one undo step.
#[test]
fn noise_grains_an_adjustment_layer_s_mask() {
    let mut studio = adjusting();
    assert!(studio.add_adjustment(HSV, true));
    mask_brush(&mut studio, Kind::Noise, 80.0, 1.0);
    drag_stroke(&mut studio, (150.0, 150.0), (250.0, 150.0), 8);
    let mask = mask_of(&studio);
    let stroke: Vec<u8> = (160..240).map(|x| mask.get_pixel(x, 150)[0]).collect();
    assert!(stroke.iter().any(|&v| v > 0), "grain shows some of it");
    assert!(stroke.iter().all(|&v| v < 255), "never painted in whole");
    assert!(stroke.windows(2).any(|pair| pair[0] != pair[1]), "a texture, not one grey");
    assert!(studio.undo());
    assert!(mask_of(&studio).iter().all(|&v| v == 0), "undone");
}

/// Blur softens an adjustment layer's mask and Smudge drags it, as on
/// any mask; Move and Warp don't apply, and show no handles.
#[test]
fn blur_and_smudge_work_the_mask_and_move_and_warp_do_not_apply() {
    let mut studio = adjusting();
    assert!(studio.add_adjustment(HSV, true));
    mask_brush(&mut studio, Kind::Brush, 60.0, 1.0);
    drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
    let painted = mask_of(&studio);
    mask_brush(&mut studio, Kind::Blur, 120.0, 1.0);
    drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
    let edge = mask_of(&studio).get_pixel(232, 150)[0];
    assert!(edge > 0 && edge < 255, "softened: {edge}");
    mask_brush(&mut studio, Kind::Smudge, 60.0, 1.0);
    drag_stroke(&mut studio, (200.0, 150.0), (260.0, 150.0), 12);
    assert!(mask_of(&studio).get_pixel(250, 150)[0] > painted.get_pixel(250, 150)[0], "dragged along");
    assert!(shows_the_flatten(&mut studio));
    let before = masked(&studio);
    for tool in [Kind::Move, Kind::Warp] {
        studio.tool = tool;
        assert_eq!(studio.grips(), None, "{tool:?}: no handles");
        assert!(studio.nodes().is_empty(), "{tool:?}: no lattice");
        assert_eq!(studio.press(200.0, 150.0), Pressed::Missed, "{tool:?}");
        studio.drag(260.0, 200.0);
        studio.release();
    }
    assert!(masked(&studio) == before, "nothing moved");
}

/// Settings dragged live: a blur's drawn from what's below averaged
/// down while it moves, and the release (`settle_props`) draws it
/// exactly, the same as the flatten, as one undo step. HSV and noise
/// are drawn exactly as they move.
#[test]
fn live_edits_equal_the_flatten_on_release() {
    for (effect, then) in [
        (BLUR, [zyme_format::Effect::Blur { radius: 30.0 }, zyme_format::Effect::Blur { radius: 90.0 }]),
        (HSV, [zyme_format::Effect::Hsv { hue: -60.0, saturation: 30.0, lightness: 0.0 }, HSV]),
        (NOISE, [zyme_format::Effect::Noise { amount: 0.2, size: 3, seed: 2 }, NOISE]),
    ] {
        let mut studio = adjusting();
        // Zoomed out, as on a large canvas: the display scale is a third.
        studio.camera.zoom_at((0.0, 0.0), 0.3);
        assert!(studio.add_adjustment(effect, true));
        mask_brush(&mut studio, Kind::Brush, 160.0, 1.0);
        drag_stroke(&mut studio, (80.0, 150.0), (320.0, 150.0), 6);
        assert!(shows_the_flatten(&mut studio));
        for (i, live) in then.into_iter().enumerate() {
            let changed = studio.adjust_effect(live);
            assert!(changed || live == effect, "{live:?}");
            studio.piece.redraw();
            if !matches!(live, zyme_format::Effect::Blur { .. }) {
                assert!(shows_the_flatten(&mut studio), "{live:?} is exact as it moves");
            } else if i == 1 {
                assert!(*studio.piece.flat() != zyme_format::flatten(&studio.piece.doc), "a cheap preview");
            }
        }
        assert!(!studio.adjust_effect(BLUR) || matches!(effect, zyme_format::Effect::Blur { .. }));
        studio.piece.settle_props();
        assert!(shows_the_flatten(&mut studio), "{effect:?}: exact on release");
        let settled = studio.effect();
        assert!(studio.undo());
        assert_eq!(studio.effect(), Some(effect), "one step back to where it started");
        assert!(shows_the_flatten(&mut studio));
        assert!(studio.redo());
        assert_eq!(studio.effect(), settled);
    }
}

/// A blur reaching past `EXACT_REACH` is mixed in from its averaged-down
/// effect while its mask is painted, and drawn exactly at the release;
/// one within it is exact all along. Painting a layer under a blur
/// redraws as far as the blur spreads it.
#[test]
fn the_redraw_stays_exact_around_blurs() {
    for radius in [6.0, 80.0] {
        let mut studio = adjusting();
        assert!(studio.add_adjustment(zyme_format::Effect::Blur { radius }, true));
        mask_brush(&mut studio, Kind::Brush, 50.0, 1.0);
        studio.press(120.0, 140.0);
        for x in [150.0, 200.0, 250.0] {
            studio.drag(x, 140.0);
            studio.piece.redraw();
            if radius < piece::EXACT_REACH as f32 {
                assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "exact as it paints");
            }
        }
        studio.release();
        assert!(shows_the_flatten(&mut studio), "radius {radius}: exact after the release");
        // A layer under the blur, painted: the change spreads.
        studio.piece.choose(1);
        mask_brush(&mut studio, Kind::Erase, 30.0, 1.0);
        drag_stroke(&mut studio, (180.0, 140.0), (220.0, 150.0), 4);
        assert!(shows_the_flatten(&mut studio), "radius {radius}: under the blur");
        // And one above it.
        assert!(studio.add_adjustment(HSV, true));
        studio.piece.choose(2);
        mask_brush(&mut studio, Kind::Brush, 30.0, 1.0);
        drag_stroke(&mut studio, (100.0, 100.0), (140.0, 120.0), 4);
        assert!(shows_the_flatten(&mut studio), "radius {radius}: a blur's mask under another layer");
    }
}

/// An adjustment layer moves up and down the stack as any layer does,
/// changing what it reaches, and is deleted; the view is the flatten
/// each time, and undo puts each back.
#[test]
fn adjustment_layers_reorder_and_delete() {
    let mut studio = adjusting();
    studio.piece.choose(0);
    assert!(studio.add_adjustment(HSV, true));
    mask_brush(&mut studio, Kind::Brush, 400.0, 1.0);
    drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
    assert!(shows_the_flatten(&mut studio));
    let under = studio.piece.flat().clone();
    assert!(studio.piece.arrange(Arrange::Up), "above the patch");
    assert_eq!(studio.piece.current(), Some(2));
    assert!(studio.piece.is_adjustment(2));
    assert!(shows_the_flatten(&mut studio));
    assert!(*studio.piece.flat() != under, "the patch is changed too now");
    assert!(studio.move_layer(2, 0), "to the bottom: nothing under it");
    assert!(shows_the_flatten(&mut studio));
    assert!(studio.undo() && studio.undo());
    assert!(shows_the_flatten(&mut studio));
    assert!(*studio.piece.flat() == under);
    assert!(studio.delete_layers());
    assert_eq!(studio.piece.doc.layers.len(), 2);
    assert!(shows_the_flatten(&mut studio));
    assert!(studio.undo());
    assert!(studio.piece.is_adjustment(1));
    assert!(shows_the_flatten(&mut studio));
    assert!(*studio.piece.flat() == under);
}

/// Merge down bakes an adjustment layer into the layer below, and
/// Merge visible and Flatten image bake it into what's under it: each
/// leaves the view as it was. Nothing merges down onto one.
#[test]
fn merging_bakes_an_adjustment_layer_in() {
    for merge in [Merge::Down, Merge::Visible, Merge::Flatten] {
        let mut studio = adjusting();
        studio.piece.choose(0);
        assert!(studio.add_adjustment(zyme_format::Effect::Hsv { hue: 90.0, saturation: 0.0, lightness: 0.0 }, true));
        mask_brush(&mut studio, Kind::Brush, 120.0, 1.0);
        drag_stroke(&mut studio, (150.0, 150.0), (250.0, 150.0), 4);
        let shown = zyme_format::flatten(&studio.piece.doc);
        assert!(studio.piece.merge(merge), "{merge:?}");
        assert!(studio.piece.doc.layers.iter().all(|layer| !layer.is_adjustment()), "{merge:?}: baked in");
        assert!(zyme_format::flatten(&studio.piece.doc) == shown, "{merge:?}: shows the same");
        assert!(shows_the_flatten(&mut studio));
    }
    // A blur merged down onto the patch alone blurs it outward, the
    // layer growing as far as the blur spread it, and no further.
    let mut studio = adjusting();
    assert!(studio.add_adjustment(BLUR, true));
    mask_brush(&mut studio, Kind::Brush, 400.0, 1.0);
    drag_stroke(&mut studio, (200.0, 150.0), (201.0, 150.0), 1);
    let patch = studio.piece.rect_of(1);
    assert!(studio.piece.merge(Merge::Down));
    let merged = studio.piece.rect_of(1);
    assert!(merged.x0 < patch.x0 && merged.x1 > patch.x1, "a blur spreads the layer below: {merged:?}");
    assert!(merged.x0 >= patch.x0 - 6 && merged.x1 <= patch.x1 + 6, "as far as it reaches: {merged:?}");
    assert!(studio.piece.layer().is_some_and(|layer| layer.props.name == "patch" && !layer.is_adjustment()));
    assert!(shows_the_flatten(&mut studio));
    studio.piece.choose(1);
    assert!(studio.add_adjustment(HSV, true));
    studio.piece.choose(1);
    assert!(studio.piece.arrange(Arrange::Up));
    assert!(!studio.piece.merge(Merge::Down), "nothing merges down onto an adjustment layer");
}

/// A piece with adjustment layers saves and reopens the same: each
/// layer's effect, mask and props, and the view. With adjustment layers
/// off, it opens flattened, and isn't tied to the file.
#[test]
fn adjustment_layers_save_and_reopen() {
    let dir = std::env::temp_dir().join(format!("zyme-canvas-adjust-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut studio = adjusting();
    for (effect, at) in [(BLUR, 120.0), (NOISE, 200.0), (HSV, 280.0)] {
        assert!(studio.add_adjustment(effect, true));
        mask_brush(&mut studio, Kind::Brush, 70.0, 0.8);
        drag_stroke(&mut studio, (at, 60.0), (at, 240.0), 6);
    }
    if let Some(layer) = studio.piece.layer_mut() {
        (layer.props.opacity, layer.props.blend) = (0.7, Blend::Multiply);
    }
    assert!(shows_the_flatten(&mut studio));
    let shown = studio.piece.flat().clone();
    let path = studio.piece.save(Some(&dir.join("adjusted"))).expect("saved");
    let doc = piece::open(&path).expect("read");
    let mut reopened = Canvas::new(&Kind::ALL, Counted::default(), (10, 10)).with_undo(Cap::DEFAULT);
    reopened.adjustments = true;
    reopened.open(doc, path.clone());
    assert_eq!(reopened.piece.size(), (400, 300));
    assert_eq!(reopened.piece.current(), Some(4), "the top layer current");
    assert_eq!(reopened.piece.saved_to.as_deref(), Some(path.as_path()));
    let effects = |studio: &Studio| studio.piece.doc.layers.iter().map(|layer| layer.effect).collect::<Vec<_>>();
    assert_eq!(effects(&reopened), effects(&studio));
    let seen = |studio: &Studio| {
        studio
            .piece
            .doc
            .layers
            .iter()
            .map(|layer| {
                let mask = layer.mask.as_ref().map(|mask| mask.covering(400, 300).pixels().clone());
                (layer.props.clone(), layer.pixels().clone(), mask)
            })
            .collect::<Vec<_>>()
    };
    assert!(seen(&reopened) == seen(&studio), "the same layers");
    assert!(shows_the_flatten(&mut reopened));
    assert!(*reopened.piece.flat() == shown, "and shows the same");
    // Painted again and saved back where it came from.
    mask_brush(&mut reopened, Kind::Erase, 400.0, 1.0);
    drag_stroke(&mut reopened, (200.0, 150.0), (201.0, 150.0), 1);
    assert_eq!(reopened.piece.save(None).expect("saved back"), path);
    let again = piece::open(&path).expect("read again");
    assert!(again.layers[4].mask.as_ref().is_some_and(|mask| mask.pixels().iter().all(|&v| v == 0)));
    let mut off = Canvas::new(&Kind::ALL, Counted::default(), (10, 10));
    off.open(piece::open(&path).expect("read"), path.clone());
    assert_eq!(off.piece.doc.layers.len(), 1, "flattened with adjustment layers off");
    assert_eq!(off.piece.saved_to, None);
    assert!(shows_the_flatten(&mut off));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Times an adjustment layer covering a 4096² canvas ([133]): a Blur
/// (radius 10, 24, 100 and 400) and an HSV layer, over one picture
/// layer. For each: the full flatten, the press's hold (and the
/// averaged-down effect, past `EXACT_REACH`), a frame of its mask
/// painted with a 600 px brush moving 40 px, the release's exact
/// redraw, and a settings drag's frame and its settle. Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture adjustment_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn adjustment_timing() {
    let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
    let side = 4096;
    for effect in [
        zyme_format::Effect::Blur { radius: 10.0 },
        zyme_format::Effect::Blur { radius: 24.0 },
        zyme_format::Effect::Blur { radius: 100.0 },
        zyme_format::Effect::Blur { radius: 400.0 },
        HSV,
    ] {
        let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (side, side)).with_undo(Cap::DEFAULT);
        studio.adjustments = true;
        let picture = RgbaImage::from_fn(side, side, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8, 255])
        });
        studio.piece.place("picture".to_owned(), picture, String::new());
        studio.camera.zoom_at((0.0, 0.0), 0.25);
        studio.piece.redraw();
        assert!(studio.add_adjustment(effect, true));
        if let Some(mask) = studio.piece.layer_mut().and_then(|layer| layer.mask.as_mut()) {
            mask.pixels_mut().fill(255);
        }
        studio.piece.touch(studio.piece.bounds());
        let start = std::time::Instant::now();
        studio.piece.redraw();
        let full = ms(start);
        mask_brush(&mut studio, Kind::Erase, 600.0, 1.0);
        let start = std::time::Instant::now();
        studio.press(1000.0, 2000.0);
        studio.piece.redraw();
        let press = ms(start);
        let frames = 20;
        let start = std::time::Instant::now();
        for i in 1..=frames {
            studio.drag(1000.0 + 40.0 * i as f32, 2000.0);
            studio.piece.redraw();
        }
        let frame = ms(start) / f64::from(frames);
        studio.release();
        let start = std::time::Instant::now();
        studio.piece.redraw();
        let release = ms(start);
        let drags = 10;
        let start = std::time::Instant::now();
        for i in 1..=drags {
            let live = match effect {
                zyme_format::Effect::Blur { radius } => zyme_format::Effect::Blur { radius: radius + i as f32 },
                _ => zyme_format::Effect::Hsv { hue: 10.0 * i as f32, saturation: 0.0, lightness: 0.0 },
            };
            studio.adjust_effect(live);
            studio.piece.redraw();
        }
        let drag = ms(start) / f64::from(drags);
        let start = std::time::Instant::now();
        studio.piece.settle_props();
        studio.piece.redraw();
        let settle = ms(start);
        eprintln!(
            "{effect:?}: flatten {full:.0} ms, press {press:.0} ms, painting {frame:.1} ms a frame, release {release:.0} ms; settings drag {drag:.1} ms a frame, settle {settle:.0} ms"
        );
    }
}

/// Times Move on a 4096² canvas ([162]): a 2048² noisy layer over a
/// full-canvas picture and four half-clear 2048² layers, under four more,
/// with no adjustment, an HSL and a brightness/contrast, in a 1000 × 860
/// view at its fit. For each: a frame of a corner handle dragged out, of
/// a plain move, and of a group's move (it and the layer over it), each
/// with what hangs off the canvas. Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture move_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn move_timing() {
    let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
    let (side, half) = (4096, 2048);
    let steps = 20;
    let adjusts = [
        ("none", zyme_format::Adjust::default()),
        ("HSL", zyme_format::Adjust::hsl(40.0, -30.0, 10.0)),
        ("B/C", zyme_format::Adjust { brightness: 20.0, contrast: 30.0, ..zyme_format::Adjust::default() }),
    ];
    for (named, adjust) in adjusts {
        let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (side, side)).with_undo(Cap::DEFAULT);
        studio.transforms = true;
        studio.camera.set_view(1000.0, 860.0);
        studio.camera.fit();
        let picture = RgbaImage::from_fn(side, side, |x, y| {
            image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x ^ y) % 256) as u8, 255])
        });
        studio.piece.place("picture".to_owned(), picture, String::new());
        let striped = |shade: u8| {
            RgbaImage::from_fn(half, half, |x, _| image::Rgba([shade, 40, 90, if x % 2 == 0 { 0 } else { 160 }]))
        };
        for shade in 0..4 {
            studio.piece.place(format!("under {shade}"), striped(40 * shade), String::new());
        }
        let mut rng = fastrand::Rng::with_seed(64);
        let noisy = RgbaImage::from_fn(half, half, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
        studio.piece.place("noisy".to_owned(), noisy, String::new());
        for shade in 0..4 {
            studio.piece.place(format!("over {shade}"), striped(200 - 40 * shade), String::new());
        }
        studio.piece.choose(5);
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.adjust = adjust;
        }
        studio.piece.touch(studio.piece.bounds());
        studio.piece.redraw();
        drop(studio.piece.overhang());
        studio.tool = Kind::Move;
        let time = |studio: &mut Studio, from: (f32, f32), by: (f32, f32)| {
            let start = std::time::Instant::now();
            studio.press(from.0, from.1);
            let mut shown = studio.frame();
            let press = ms(start);
            let start = std::time::Instant::now();
            for i in 1..=steps {
                studio.moved(from.0 + by.0 * i as f32, from.1 + by.1 * i as f32);
                shown = studio.frame().or(shown);
                drop(studio.piece.overhang());
            }
            let step = ms(start) / f64::from(steps);
            let start = std::time::Instant::now();
            studio.release();
            shown = studio.frame().or(shown);
            drop((shown, studio.piece.overhang()));
            (press, step, ms(start))
        };
        let at = studio.piece.layer_rect();
        let (press, resize, release) = time(&mut studio, (at.x1 as f32, at.y1 as f32), (12.0, 9.0));
        eprintln!("{named}: resize press {press:.0} ms, {resize:.1} ms a frame, release {release:.0} ms");
        let at = studio.piece.layer_rect();
        let middle = ((at.x0 + at.x1) as f32 / 2.0, (at.y0 + at.y1) as f32 / 2.0);
        let (press, moving, release) = time(&mut studio, middle, (-15.0, -10.0));
        eprintln!("{named}: move press {press:.0} ms, {moving:.1} ms a frame, release {release:.0} ms");
        studio.piece.pick(6);
        let (press, group, release) = time(&mut studio, middle, (10.0, 12.0));
        eprintln!("{named}: group move press {press:.0} ms, {group:.1} ms a frame, release {release:.0} ms");
    }
}

/// [179]'s stack, 1800 × 1400, fitted in a 900 × 800 view (about 45%, so
/// the overlay's pictures are averaged down): a noisy opaque paper and a
/// part-clear layer under the current one; the current one, part-clear,
/// with its own HSL and a mask that hides its left third; over it a
/// plain layer at 70%, one in Screen, and a Hue/Saturation adjustment
/// layer whose mask shows it on the right half only. Transforms and
/// adjustment layers on, undo on; drags shown as an overlay or not.
fn overlay_studio(overlays: bool) -> Studio {
    let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (1800, 1400)).with_undo(Cap::DEFAULT);
    studio.adjustments = true;
    studio.transforms = true;
    studio.piece.overlays = overlays;
    studio.camera.set_view(900.0, 800.0);
    studio.camera.fit();
    let mut rng = fastrand::Rng::with_seed(179);
    let mut noisy = |width: u32, height: u32, clear: bool| {
        RgbaImage::from_fn(width, height, |x, y| {
            let alpha = if clear { (x * 7 + y * 3) as u8 | 0x40 } else { 255 };
            image::Rgba([rng.u8(..), (x / 4) as u8, (y / 3) as u8, alpha])
        })
    };
    let layers = [
        ("paper", noisy(1800, 1400, false), (0, 0), Blend::Normal, 1.0),
        ("under", noisy(700, 500, true), (300, 200), Blend::Normal, 1.0),
        ("moving", noisy(800, 600, true), (500, 400), Blend::Normal, 1.0),
        ("over", noisy(400, 300, true), (900, 700), Blend::Normal, 0.7),
        ("screen", noisy(300, 300, false), (400, 800), Blend::Screen, 1.0),
    ];
    for (name, pixels, at, blend, opacity) in layers {
        studio.piece.place(name.to_owned(), pixels, String::new());
        let layer = studio.piece.layer_mut().expect("placed");
        (layer.props.x, layer.props.y) = at;
        (layer.props.blend, layer.props.opacity) = (blend, opacity);
    }
    assert!(studio.add_adjustment(HSV, false));
    if let Some(mask) = studio.piece.layer_mut().and_then(|layer| layer.mask.as_mut()) {
        let width = mask.pixels().width();
        mask.pixels_mut()
            .enumerate_pixels_mut()
            .for_each(|(x, _, value)| value.0 = [if x < width / 2 { 0 } else { 255 }]);
    }
    studio.piece.choose(2);
    assert!(studio.piece.add_mask(None, false));
    if let Some(layer) = studio.piece.layer_mut() {
        layer.props.adjust = zyme_format::Adjust::hsl(40.0, -20.0, 5.0);
        if let Some(mask) = layer.mask.as_mut() {
            mask.pixels_mut()
                .enumerate_pixels_mut()
                .for_each(|(x, _, value)| value.0 = [if x < 266 { 0 } else { 255 }]);
        }
    }
    assert!(shows_the_flatten(&mut studio));
    studio
}

/// The gestures [179] shows as an overlay, each with its frames as the
/// window has them.
#[derive(Clone, Copy, Debug)]
enum Drag {
    Move,
    Group,
    Resize,
    Turn,
    Distort,
    Warp,
}

/// `drag` on `studio`, a frame after each step; the last frame shown.
/// `during` sees the studio mid-drag.
fn drag(studio: &mut Studio, drag: Drag, during: &mut impl FnMut(&mut Studio)) -> Option<Shown> {
    let mut last = None;
    let step = |studio: &mut Studio, last: &mut Option<Shown>| {
        if let Some(shown) = studio.frame() {
            *last = Some(shown);
        }
    };
    match drag {
        Drag::Move | Drag::Group => {
            studio.tool = Kind::Move;
            if let Drag::Group = drag {
                assert!(studio.piece.pick(4));
            }
            studio.press(900.0, 700.0);
            for i in 1..=4 {
                studio.moved(900.0 + 31.0 * i as f32, 700.0 - 19.0 * i as f32);
                step(studio, &mut last);
            }
        }
        Drag::Resize | Drag::Turn | Drag::Distort => {
            studio.tool = Kind::Move;
            let quad = studio.quad().expect("corners");
            let zoom = studio.camera.zoom();
            let (x, y, command, by) = match drag {
                Drag::Resize => (quad[2].0, quad[2].1, false, (130.0, 90.0)),
                Drag::Distort => (quad[2].0, quad[2].1, true, (60.0, -45.0)),
                _ => {
                    let (cx, cy) = transform::centre(&quad);
                    let (kx, ky) = quad[1];
                    let length = (kx - cx).hypot(ky - cy);
                    let reach = (length + 20.0 / zoom) / length;
                    (cx + (kx - cx) * reach, cy + (ky - cy) * reach, false, (0.0, 120.0))
                }
            };
            let (sx, sy) = studio.camera.to_screen(x, y);
            studio.pointer_down(sx, sy, command);
            assert!(studio.posing() || studio.scaling().is_some(), "{drag:?} taken");
            for i in 1..=3 {
                let t = i as f32 / 3.0;
                studio.pointer_moved(sx + by.0 * zoom * t, sy + by.1 * zoom * t);
                step(studio, &mut last);
            }
        }
        Drag::Warp => {
            studio.tool = Kind::Warp;
            let (x, y) = (500.0 + 800.0 / 3.0, 400.0 + 600.0 / 3.0);
            studio.press(x, y);
            for i in 1..=3 {
                studio.moved(x + 25.0 * i as f32, y + 15.0 * i as f32);
                step(studio, &mut last);
            }
        }
    }
    during(studio);
    if studio.stroke.is_some() {
        studio.release();
    } else {
        studio.pointer_up();
    }
    last
}

const DRAGS: [Drag; 6] = [Drag::Move, Drag::Group, Drag::Resize, Drag::Turn, Drag::Distort, Drag::Warp];

/// [179]'s check: a drag shown as an overlay ends exactly as one that
/// flattened every frame did: the same layers (pixels, place, mask), the
/// same flatten, which is the document's, and the view the flatten's,
/// sampled whole again. During it, the flatten itself isn't touched.
/// Undo takes it back as before.
#[test]
fn a_drag_shown_as_an_overlay_ends_as_before() {
    for kind in DRAGS {
        let mut shown = overlay_studio(true);
        let mut flattened = overlay_studio(false);
        let before = shown.piece.flat().clone();
        let mut held = false;
        drag(&mut shown, kind, &mut |studio| {
            held = studio.piece.overlaid() && *studio.piece.flat() == before;
        });
        assert!(held, "{kind:?}: shown as an overlay, the flatten untouched till the release");
        drag(&mut flattened, kind, &mut |studio| assert!(!studio.piece.overlaid()));
        for (a, b) in shown.piece.doc.layers.iter().zip(&flattened.piece.doc.layers) {
            assert!(a.pixels() == b.pixels(), "{kind:?}: {}'s pixels", a.props.name);
            assert_eq!((&a.props, &a.mask, a.effect), (&b.props, &b.mask, b.effect), "{kind:?}");
        }
        let view = shown.redraw().expect("the view, drawn from the flatten again");
        flattened.redraw();
        assert!(shown.piece.flat() == flattened.piece.flat(), "{kind:?}: the same flatten");
        assert!(shows_the_flatten(&mut shown), "{kind:?}: the document's");
        let sight = shown.sight().expect("a view");
        let fresh = crate::view::View::new(shown.piece.ground()).show(shown.piece.flat(), sight).expect("fresh");
        let pixels = |shown: &Shown| shown.image.to_rgb8().expect("rgb").as_slice().to_vec();
        assert!(pixels(&view) == pixels(&fresh), "{kind:?}: the view is the flatten's");
        assert!(shown.undo() && flattened.undo(), "{kind:?}: one step");
        assert!(shows_the_flatten(&mut shown) && *shown.piece.flat() == before, "{kind:?}: undone");
    }
}

/// While it's dragged, the overlay looks like the result: each frame is
/// within a few levels of the frame that flattened at full resolution
/// (the averaged-down pictures and the preview's filter part them, at
/// edges most), the Hue/Saturation layer over the moving one applied.
/// Measured: a mean of 0.9–1.1 levels of 255, 99% within 6–7.
#[test]
fn an_overlay_looks_like_the_flatten() {
    for kind in [Drag::Move, Drag::Group, Drag::Resize, Drag::Turn, Drag::Warp] {
        let overlay = drag(&mut overlay_studio(true), kind, &mut |_| {}).expect("frames");
        let flattened = drag(&mut overlay_studio(false), kind, &mut |_| {}).expect("frames");
        assert_eq!(overlay.at, flattened.at);
        let (a, b) = (overlay.image.to_rgb8().expect("rgb"), flattened.image.to_rgb8().expect("rgb"));
        assert_eq!((a.width(), a.height()), (b.width(), b.height()));
        let mut differences: Vec<u8> = a
            .as_slice()
            .iter()
            .zip(b.as_slice())
            .flat_map(|(a, b)| [a.r.abs_diff(b.r), a.g.abs_diff(b.g), a.b.abs_diff(b.b)])
            .collect();
        let mean = differences.iter().map(|&d| f64::from(d)).sum::<f64>() / differences.len() as f64;
        differences.sort_unstable();
        let p99 = differences[differences.len() * 99 / 100];
        assert!(mean < 2.0 && p99 <= 12, "{kind:?}: mean {mean:.2}, 99% within {p99}");
    }
}

/// What a brush's press costs at 4096², piece by piece ([180]), and a
/// move's dabs: Blur, Noise, Erase and Smudge on a canvas-sized layer
/// with an HSL adjustment (the press bakes it), and, for the press's
/// other work, a 2048² layer over four others (Smudge and Blur grow it to
/// the canvas, and every brush flattens what's under it once). The brush
/// is 476 canvas pixels across, a 100 px ring at fit. Run in release:
/// `cargo test --release -p zyme-canvas -- --ignored --nocapture brush_timing`.
#[test]
#[ignore = "a timing, not a check"]
fn brush_timing() {
    let ms = |start: std::time::Instant| start.elapsed().as_secs_f64() * 1000.0;
    let side = 4096;
    let mut rng = fastrand::Rng::with_seed(180);
    let noisy = RgbaImage::from_fn(side, side, |_, _| image::Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]));
    for kind in [Kind::Blur, Kind::Noise, Kind::Erase, Kind::Smudge] {
        let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (side, side)).with_undo(Cap::DEFAULT);
        studio.camera.set_view(1600.0, 1000.0);
        studio.camera.fit();
        studio.piece.place("noise".to_owned(), noisy.clone(), String::new());
        if let Some(layer) = studio.piece.layer_mut() {
            layer.props.adjust = zyme_format::Adjust::hsl(40.0, -30.0, 10.0);
            layer.keep_adjusted();
        }
        studio.piece.touch(studio.piece.bounds());
        studio.piece.redraw();
        brush(&mut studio, kind, 476.0);
        let start = std::time::Instant::now();
        studio.press(1000.0, 1000.0);
        let press = ms(start);
        let start = std::time::Instant::now();
        let moves = 60;
        for i in 1..=moves {
            studio.drag(1000.0 + 48.0 * i as f32, 1000.0 + 20.0 * i as f32);
        }
        let dabs = ms(start) / f64::from(moves);
        let start = std::time::Instant::now();
        studio.release();
        eprintln!("{kind:?}: press {press:.1} ms, dabs {dabs:.2} ms a move (48 px), release {:.1} ms", ms(start));
    }
    // The press's other work, on a stack: grow the layer, hold what's under it.
    let mut studio = Canvas::new(&Kind::ALL, Counted::default(), (side, side)).with_undo(Cap::DEFAULT);
    for shade in 0..4u8 {
        let under =
            RgbaImage::from_fn(side, side, |x, _| image::Rgba([shade * 40, 40, 90, if x % 2 == 0 { 0 } else { 160 }]));
        studio.piece.place(format!("under {shade}"), under, String::new());
    }
    let half = RgbaImage::from_fn(side / 2, side / 2, |x, y| image::Rgba([(x % 256) as u8, (y % 256) as u8, 7, 255]));
    studio.piece.place("half".to_owned(), half, String::new());
    studio.piece.begin_stroke_step();
    let start = std::time::Instant::now();
    assert!(studio.piece.grow_to_canvas());
    let grow = ms(start);
    let start = std::time::Instant::now();
    studio.piece.hold_below();
    eprintln!("grow_to_canvas {grow:.1} ms (2048² to 4096²), hold_below {:.1} ms (four 4096² layers)", ms(start));
}

/// How sharp `pixels` are over `area` (x0, y0, x1, y1, its own pixels):
/// the mean difference between each pixel and its right and lower
/// neighbours, over the three colour channels. Noise loses it as it's
/// resampled.
fn sharpness(pixels: &RgbaImage, area: (u32, u32, u32, u32)) -> f64 {
    let (x0, y0, x1, y1) = area;
    let (mut sum, mut count) = (0u64, 0u64);
    for y in y0..y1 {
        for x in x0..x1 {
            let here = pixels.get_pixel(x, y).0;
            for (nx, ny) in [(x + 1, y), (x, y + 1)] {
                let there = pixels.get_pixel(nx, ny).0;
                sum += (0..3).map(|c| u64::from(here[c].abs_diff(there[c]))).sum::<u64>();
                count += 3;
            }
        }
    }
    sum as f64 / count as f64
}

/// The switch beside undo ([206], `Canvas::keeping_poses`): with poses
/// kept (Z's way, the default) a 10° turn and a −10° turn map the source
/// twice and leave the pixels as they were; with none kept (Promise's)
/// each release resamples what's there, so the picture comes back softer.
#[test]
fn a_turn_there_and_back_softens_only_without_kept_poses() {
    let (mut kept, source) = transforming(1.0);
    assert!(kept.piece.keeps(), "kept by default");
    let at = kept.piece.layer_rect();
    turn(&mut kept, 10.0, false);
    turn(&mut kept, -10.0, false);
    assert_eq!(kept.piece.layer_rect(), at);
    assert!(kept.piece.layer().is_some_and(|layer| *layer.pixels() == source), "identical, kept");

    let (studio, _) = transforming(1.0);
    let mut fresh = studio.keeping_poses(false);
    turn(&mut fresh, 10.0, false);
    assert!(fresh.piece.pose().is_none(), "no pose kept");
    turn(&mut fresh, -10.0, false);
    let now = fresh.piece.layer_rect();
    assert!(now.x0 < at.x0 && now.x1 > at.x1, "the bounds of a turned turn: {now:?}");
    let layer = fresh.piece.layer().expect("a layer");
    // The picture where it was, its middle well inside its edges.
    let (ox, oy) = ((at.x0 - now.x0) as u32, (at.y0 - now.y0) as u32);
    let inside = (ox + 40, oy + 40, ox + 260, oy + 200);
    let (before, after) = (sharpness(&source, (40, 40, 260, 200)), sharpness(layer.pixels(), inside));
    assert!(after < before * 0.6, "softer: {after:.1} against {before:.1}");
}

/// Esc during a turn puts the picture back with no pose kept too: the
/// commitment starts at the release.
#[test]
fn esc_puts_a_turn_back_without_kept_poses() {
    let (studio, _) = transforming(1.0);
    let mut studio = studio.keeping_poses(false);
    let before = state(&studio);
    let quad = studio.quad().expect("corners");
    let (sx, sy) = studio.camera.to_screen(quad[1].0 + 20.0, quad[1].1 - 20.0);
    studio.pointer_down(sx, sy, false);
    assert!(studio.turning());
    studio.pointer_moved(sx + 40.0, sy + 60.0);
    studio.frame();
    studio.key(CanvasKey::BackOut);
    studio.frame();
    assert!(!studio.pressing());
    assert_eq!(state(&studio), before, "put back");
}

/// With none kept a warp is one release: a second warp starts from the
/// warped pixels with a straight lattice over their bounds, so it bends
/// the first's result, not its source.
#[test]
fn a_second_warp_starts_from_a_straight_lattice_without_kept_poses() {
    let (studio, source, _) = studio_with_a_noisy_layer();
    let mut studio = studio.keeping_poses(false);
    drag_node(&mut studio, 0, (-30.0, -20.0));
    assert!(studio.piece.bend().is_none(), "no lattice kept");
    let rect = studio.piece.layer_rect();
    assert_eq!(node_at(&studio, 0), (rect.x0 as f32, rect.y0 as f32), "straight over the warped bounds");
    assert_eq!(node_at(&studio, 15), (rect.x1 as f32, rect.y1 as f32));
    let bent = studio.piece.layer().map(|layer| layer.pixels().clone()).expect("a layer");
    let mut first = Lattice::new(300, 240);
    first.set(0, -30.0, -20.0);
    assert!(bent == warp::warp(&source, &first).0, "the first warp, once");
    drag_node(&mut studio, 3, (25.0, 15.0));
    let mut on = Lattice::new(bent.width(), bent.height());
    on.set(3, bent.width() as f32 + 25.0, 15.0);
    assert!(
        studio.piece.layer().is_some_and(|layer| *layer.pixels() == warp::warp(&bent, &on).0),
        "a warp of the warp"
    );
    // A new piece keeps the switch.
    studio.clear((400, 400));
    assert!(!studio.piece.keeps());
}

/// Confined ([208], Promise's): a brush stroke reaches only inside the
/// selection, the rest of the layer as the press found it; off (Z's, the
/// default) the same stroke reaches across, selection or not.
#[test]
fn a_confined_stroke_keeps_inside_the_selection() {
    for confined in [false, true] {
        for tool in [Kind::Erase, Kind::Smudge, Kind::Blur, Kind::Noise] {
            // A noisy layer over 650..950 × 880..1120; the left of x = 800
            // is selected.
            let (mut studio, before, corner) = studio_with_a_noisy_layer();
            studio.confined = confined;
            let (width, height) = studio.piece.size();
            let left = GrayImage::from_fn(width, height, |x, _| image::Luma([if x < 800 { 255 } else { 0 }]));
            assert!(studio.select(left, Combine::Replace));
            brush(&mut studio, tool, 40.0);
            drag_stroke(&mut studio, (680.0, 1000.0), (920.0, 1000.0), 40);
            let layer = studio.piece.layer().expect("a layer");
            let (x0, y0) = (layer.props.x, layer.props.y);
            let changed = |x: i32| {
                let (lx, ly) = ((x - x0) as u32, (1000 - y0) as u32);
                let was = before.get_pixel((x - corner.0 as i32) as u32, (1000 - corner.1 as i32) as u32);
                layer.pixels().get_pixel(lx, ly) != was
            };
            let tool = name(tool);
            assert!((690..790).any(changed), "{tool}: the stroke marks inside the selection");
            let outside = (810..910).filter(|&x| changed(x)).count();
            if confined {
                assert_eq!(outside, 0, "{tool}: nothing changed outside the selection");
            } else {
                assert!(outside > 0, "{tool}: unconfined, it reaches across");
            }
        }
    }
}

/// `selection::confine` mixes a change back by how selected each pixel
/// is: all of it where it's selected, none where it isn't, half on a
/// half-selected edge.
#[test]
fn confine_keeps_a_change_by_how_selected_it_is() {
    let before = RgbaImage::from_pixel(3, 1, image::Rgba([0, 0, 0, 255]));
    let mut after = RgbaImage::from_pixel(3, 1, image::Rgba([200, 100, 50, 255]));
    let mask = GrayImage::from_fn(5, 1, |x, _| image::Luma([[0, 255, 128, 0, 0][x as usize]]));
    let selection = Selection::new(mask).expect("something selected");
    // The layer's corner at x = 1: its pixels see 255, 128 and 0.
    selection::confine(&mut after, &before, (1, 0), &selection, Rect::sized(0, 0, 3, 1));
    assert_eq!(after.get_pixel(0, 0).0, [200, 100, 50, 255], "selected: kept");
    assert_eq!(after.get_pixel(1, 0).0, [100, 50, 25, 255], "half selected: half");
    assert_eq!(after.get_pixel(2, 0).0, [0, 0, 0, 255], "not selected: put back");
}

/// Every brush in hand at `size` on the test layer, shaded across so a
/// smudge or a blur shows, with undo on; the mask Brush on a mask of its
/// own (it paints nothing else, [153]).
fn every_brush(size: f32) -> impl Iterator<Item = (Kind, Studio)> {
    Kind::ALL.into_iter().filter(|tool| tool.is_brush()).map(move |tool| {
        let mut studio = studio_with_a_layer();
        if let Some(layer) = studio.piece.layer_mut() {
            for (x, _, pixel) in layer.pixels_mut().enumerate_pixels_mut() {
                let shade = (x * 255 / 199) as u8;
                *pixel = image::Rgba([shade, 255 - shade, 90, 255]);
            }
        }
        if tool == Kind::Brush {
            assert!(studio.piece.add_mask(None, false) && studio.piece.target_mask(true));
        }
        studio.piece.set_undo(Some(crate::history::Cap::DEFAULT));
        brush(&mut studio, tool, size);
        (tool, studio)
    })
}

/// The current layer's pixels and mask, to tell whether a stroke changed
/// either.
fn layer_state(studio: &Studio) -> (RgbaImage, Option<GrayImage>, Rect) {
    let layer = studio.piece.layer().expect("a layer");
    (layer.pixels().clone(), layer.mask.as_ref().map(|mask| mask.pixels().clone()), studio.piece.layer_rect())
}

/// [246]: a stroke pressed off the picture and dragged onto it works from
/// where it crosses in, as one pressed on it: Erase all but clears the path inside
/// the layer (700..900 × 900..1100) up to where it stops, every brush
/// changes the picture, and the stroke is one use and one undo step. One
/// that leaves and comes back on is still that one stroke.
#[test]
fn a_stroke_pressed_off_the_picture_works_where_it_crosses_in() {
    for (tool, mut studio) in every_brush(20.0) {
        let name = name(tool);
        let before = layer_state(&studio);
        let marked = {
            studio.press(600.0, 1000.0);
            for i in 1..=20 {
                studio.moved(600.0 + 10.0 * i as f32, 1000.0);
                studio.frame();
            }
            let marked = studio.release();
            // The release lays the stroke's last stretch ([286]); the
            // redraw every app follows it with shows it.
            studio.redraw();
            marked
        };
        assert!(marked, "{name}: the stroke marked");
        assert!(layer_state(&studio) != before, "{name} changed the picture");
        assert_eq!(studio.budget.spent(tool), 1, "{name}: one use");
        assert!(studio.piece.unsaved && studio.piece.can_undo(), "{name}: unsaved, one step");
        assert!(*studio.piece.flat() == zyme_format::flatten(&studio.piece.doc), "{name}: shown as saved");
        if tool == Kind::Erase {
            for x in (710..=790).step_by(10) {
                assert!(alpha_at(&studio, x, 1000) < 16, "erased at {x}");
            }
            assert_eq!(alpha_at(&studio, 860, 1000), 255, "past where it stopped");
        }
        assert!(studio.piece.undo());
        assert!(layer_state(&studio) == before, "{name}: undone in one step");
        // Off, on, off and back on again: one stroke all the same.
        studio.press(650.0, 960.0);
        for x in [720.0, 650.0, 600.0, 760.0] {
            studio.drag(x, 960.0);
        }
        assert!(studio.release(), "{name}: re-entered");
        assert_eq!(studio.budget.spent(tool), 2, "{name}: one more use");
        if tool == Kind::Erase {
            assert!(alpha_at(&studio, 740, 960) < 16, "erased after coming back on");
        }
    }
}

/// [246]: a press and drag that never reach the picture change nothing:
/// no pixels, no use spent, no undo step, nothing unsaved.
#[test]
fn a_stroke_that_never_reaches_the_picture_changes_nothing() {
    for (tool, mut studio) in every_brush(20.0) {
        let name = name(tool);
        let (before, unsaved) = (layer_state(&studio), studio.piece.unsaved);
        drag_stroke(&mut studio, (300.0, 300.0), (500.0, 1000.0), 30);
        assert!(layer_state(&studio) == before, "{name}: the picture as it was");
        assert_eq!(studio.budget.spent(tool), 0, "{name}: nothing spent");
        assert!(!studio.piece.can_undo(), "{name}: no step");
        assert_eq!(studio.piece.unsaved, unsaved, "{name}: nothing to save");
    }
}

/// [434]: a piece of one layer, `picture`, the canvas's size, with `kind`
/// in hand at `strength` (a hard 200 px dab, a 6 px blur) and its grain
/// `cell` pixels a side; with `keep`, kept from as it opens
/// (`keep_source`), the grain's seed fixed so two pieces share it.
fn dealt(picture: &RgbaImage, kind: Kind, strength: f32, keep: bool, cell: u32) -> Studio {
    let size = picture.dimensions();
    let mut studio = Canvas::new(&Kind::ALL, Counted::default(), size);
    let mut doc = zyme_format::Document::new(size.0, size.1);
    doc.layers.push(zyme_format::Layer::new("piece", picture.clone()));
    studio.open(doc, std::path::PathBuf::new());
    studio.tool = kind;
    studio.grain = cell;
    let zoom = studio.camera.zoom();
    *studio.settings_mut() = Settings { size: 200.0 * zoom, softness: 0.0, strength, radius: 6.0, ..studio.settings() };
    if keep {
        assert!(studio.keep_source(), "a layer to keep");
        if let Some(source) = &mut studio.source {
            source.seed = 434;
        }
    }
    studio
}

/// `strokes` dabs at (150, 150), each a stroke of its own, and the layer
/// they leave.
fn dabbed(studio: &mut Studio, strokes: usize) -> RgbaImage {
    for _ in 0..strokes {
        studio.press(150.0, 150.0);
        studio.release();
    }
    studio.piece.layer().map(|layer| layer.pixels().clone()).unwrap_or_default()
}

/// The most two pictures differ by in a channel where every dab covers
/// fully.
fn inside_differ(a: &RgbaImage, b: &RgbaImage) -> u8 {
    let inside = (120..180).flat_map(|y| (120..180).map(move |x| (x, y)));
    inside
        .flat_map(|(x, y)| (0..4).map(move |c| a.get_pixel(x, y)[c].abs_diff(b.get_pixel(x, y)[c])))
        .max()
        .unwrap_or(0)
}

/// Stripes wide enough that a blur of them blurred again is softer still.
fn stripes() -> RgbaImage {
    RgbaImage::from_fn(300, 300, |x, _| {
        if (x / 20) % 2 == 0 { image::Rgba([20, 40, 60, 255]) } else { image::Rgba([230, 200, 170, 255]) }
    })
}

/// [434], Zyme Draw's reveal (`brushCore.js`): kept from the piece as it
/// was dealt, a second Blur or Noise stroke over the first at full
/// strength leaves what one stroke did: blur over blur covers. Under full
/// strength strokes pile up towards the one effect, source-over, as Zyme
/// Draw's do: two at 70% are one at 91%. With nothing kept, the default
/// is as it was: a second stroke blurs the blur, and grains the grain.
#[test]
fn a_kept_source_covers_and_doesnt_compound() {
    for kind in [Kind::Blur, Kind::Noise] {
        let name = name(kind);
        let mut studio = dealt(&stripes(), kind, 1.0, true, 1);
        let one = dabbed(&mut studio, 1);
        let two = dabbed(&mut studio, 1);
        assert!(inside_differ(&one, &stripes()) > 30, "{name}: one stroke changes the piece");
        assert_eq!(inside_differ(&one, &two), 0, "{name}: a second covers the first exactly");
        let piled = dabbed(&mut dealt(&stripes(), kind, 0.7, true, 1), 2);
        let once = dabbed(&mut dealt(&stripes(), kind, 0.91, true, 1), 1);
        assert!(inside_differ(&piled, &once) <= 1, "{name}: two at 70% are one at 91%");
        let mut default = dealt(&stripes(), kind, 1.0, false, 1);
        let (one, two) = (dabbed(&mut default, 1), dabbed(&mut default, 1));
        assert!(inside_differ(&one, &two) > 10, "{name}: by default the second works on the first");
    }
}

/// [434]: the kept source is the piece's it was kept from, and only its
/// current layer's where it lay: a new piece lets it go.
#[test]
fn a_kept_source_goes_with_its_piece() {
    let mut studio = dealt(&stripes(), Kind::Blur, 1.0, true, 1);
    assert!(studio.keeps_source());
    studio.drop_source();
    assert!(!studio.keeps_source(), "dropped");
    assert!(studio.keep_source());
    let mut doc = zyme_format::Document::new(300, 300);
    doc.layers.push(zyme_format::Layer::new("piece", stripes()));
    studio.open(doc, std::path::PathBuf::new());
    assert!(!studio.keeps_source(), "a new piece lets it go");
    studio.clear((300, 300));
    assert!(!studio.keep_source(), "nothing to keep with no layer");
}

/// [434], `dust.jsx`: with the grain 3 pixels a side, each 3 × 3 square
/// (from the layer's corner) takes one offset, and the squares differ
/// from one another as pixels did. At 1, the grain is per pixel, as ever.
#[test]
fn grain_is_as_many_pixels_across_as_the_app_asks() {
    let grey = RgbaImage::from_pixel(300, 300, image::Rgba([128, 128, 128, 255]));
    for keep in [false, true] {
        let grained = dabbed(&mut dealt(&grey, Kind::Noise, 1.0, keep, 3), 1);
        let red = |x: u32, y: u32| grained.get_pixel(x, y)[0];
        let squares: Vec<(u32, u32)> = (40..60).flat_map(|y| (40..60).map(move |x| (3 * x, 3 * y))).collect();
        for &(x, y) in &squares {
            for (dx, dy) in (0..3).flat_map(|dy| (0..3).map(move |dx| (dx, dy))) {
                assert_eq!(red(x + dx, y + dy), red(x, y), "one offset to the square at ({x}, {y})");
            }
        }
        let differ = squares.iter().filter(|&&(x, y)| red(x, y) != red(x + 3, y)).count();
        assert!(differ > squares.len() * 9 / 10, "neighbouring squares differ: {differ}");
    }
    let fine = dabbed(&mut dealt(&grey, Kind::Noise, 1.0, true, 1), 1);
    let differ = (120..180).filter(|&x| fine.get_pixel(x, 150)[0] != fine.get_pixel(x + 1, 150)[0]).count();
    assert!(differ > 50, "per pixel at 1: {differ} of 60 neighbours differ");
}

/// [431]: a nudge moves the current layer by its step, whatever is in
/// hand and whether Move's handles show, as one undo step each; nothing
/// during a press or for no distance.
#[test]
fn a_nudge_moves_the_current_layer_one_step_each() {
    let (mut studio, _) = transforming(1.0);
    let before = state(&studio);
    let at = studio.piece.layer_rect();
    studio.tool = Kind::Noise;
    assert!(!studio.nudge(0, 0), "no distance");
    assert!(studio.nudge(3, 0));
    assert!(studio.nudge(0, -30));
    assert_eq!(studio.piece.layer_rect(), Rect::sized(at.x0 + 3, at.y0 - 30, 300, 240));
    assert!(studio.piece.unsaved);
    assert!(studio.undo());
    assert_eq!(studio.piece.layer_rect(), Rect::sized(at.x0 + 3, at.y0, 300, 240), "one step each");
    assert!(studio.undo());
    assert_eq!(state(&studio), before);
    studio.tool = Kind::Move;
    studio.pointer_down(10.0, 10.0, true);
    assert!(studio.pressing());
    assert!(!studio.nudge(1, 0), "not during a press");
}

/// [431]: a key's turn is a drag's turn: about the layer's centre,
/// clockwise on screen, mapped once from the kept pose (two eighth turns
/// are a quarter turn, no blur compounded), one undo step each, with
/// transforms on only.
#[test]
fn a_key_turn_is_a_drag_s_turn() {
    let (mut studio, source) = transforming(1.0);
    let before = state(&studio);
    let at = studio.piece.layer_rect();
    assert!(studio.rotate_by(90.0));
    let now = studio.piece.layer_rect();
    assert_eq!(now, Rect::sized(at.x0 + 30, at.y0 - 30, 240, 300), "about the centre");
    let turned = image::imageops::rotate90(&source);
    assert!(within_one(studio.piece.layer().expect("a layer").pixels(), &turned), "clockwise");
    assert!(studio.undo());
    assert_eq!(state(&studio), before, "one step");

    assert!(studio.rotate_by(45.0));
    assert!(studio.rotate_by(45.0));
    assert_eq!(studio.piece.layer_rect(), now);
    assert!(within_one(studio.piece.layer().expect("a layer").pixels(), &turned), "no blur compounded");
    assert!(studio.undo() && studio.undo());
    assert_eq!(state(&studio), before);
    assert!(!studio.rotate_by(0.0), "no turn");

    let (mut flat, _) = transforming(1.0);
    flat.transforms = false;
    assert!(!flat.rotate_by(15.0), "transforms off");
}

/// [431]: a key's scale takes the corners from the centre by its factor,
/// both ways, from the kept pose (2× then ½ is the layer again), one undo
/// step each; after a nudge it scales about the moved centre.
#[test]
fn a_key_scale_scales_about_the_centre() {
    let (mut studio, source) = transforming(1.0);
    let at = studio.piece.layer_rect();
    assert!(studio.scale_by(2.0));
    assert_eq!(studio.piece.layer_rect(), Rect::sized(at.x0 - 150, at.y0 - 120, 600, 480));
    assert!(studio.scale_by(0.5));
    assert_eq!(studio.piece.layer_rect(), at);
    assert!(within_one(studio.piece.layer().expect("a layer").pixels(), &source), "from the kept pose");
    assert!(studio.undo());
    assert_eq!(studio.piece.layer_rect().x1 - studio.piece.layer_rect().x0, 600, "one step each");
    assert!(!studio.scale_by(0.0) && !studio.scale_by(f32::NAN) && !studio.scale_by(1.0));
    assert!(studio.nudge(10, 20));
    assert!(studio.scale_by(0.5));
    assert_eq!(studio.piece.layer_rect(), Rect::sized(at.x0 + 10, at.y0 + 20, 300, 240));
}
