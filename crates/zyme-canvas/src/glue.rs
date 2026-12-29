//! The window glue every app on the canvas shares: putting a `Canvas` on
//! screen through `@zyme/canvas.slint`'s `CanvasState`, drawing the frames a
//! drag asks for, and answering the view's own callbacks (move, zoom,
//! resize, the navigation keys going up, focus loss, Shift and Alt held).
//!
//! It's a macro because the Slint types it fills are generated in each app
//! (`slint::include_modules!()`): `canvas_glue!(App, Studio)` writes these
//! functions into the app, against its own `App`, `CanvasState`, `Node`,
//! `Bounds`, `Loose` and `KeyPress`, which its `app.slint` exports from
//! `@zyme/canvas.slint`. `Studio` is the app's own state, with its canvas in
//! a field named `canvas`. What a press and a release mean (the status line,
//! a budget's word) stays the app's: it answers `CanvasState`'s `pressed` and
//! `released` itself.
//!
//! The functions:
//! - `redraw(app, canvas)`: the changed part of the piece, and what hangs
//!   off; it also keeps `CanvasState.canvas-width/height` on the piece's size.
//! - `show_view(app, canvas, shown)`: the view handed to the window ([178]),
//!   only what it shows at its own pixels, with where it goes and the
//!   camera it was made for, so the overlays move with it.
//! - `show_overhang`, `show_lattice`, `show_grips`, `show_camera` (the
//!   camera, and the view again when it moved),
//!   `show_size`, `show_tool` (whether the tool has a ring, and its size,
//!   and `show_clip`, Clip to canvas),
//!   `show_selection` (the marching ants, remade only when the selection
//!   or their dash length changed; `redraw`, `show_camera` and every
//!   frame call it, so Quick's selection follows its stroke),
//!   `show_outline` (the outline Marquee or Lasso is drawing, as ants of its
//!   own; `redraw` and every frame call it).
//! - `ask_frame(weak, studio)`: the frame a drag, a pan or a wheel's zoom
//!   asked for, paced (`pace`): at most one per displayed frame, never
//!   before Qt has painted the last. With the timings on (`perf`), each
//!   frame closes a row of the timing log.
//! - `key_press(press)`: the window's key-down, for the dispatcher.
//! - `wire_canvas(app, studio)`: hooks up `moved`, `zoomed`, `view-resized`,
//!   `nav-key`, `keys-lost`, `modifier-key`, `carries-files` and winit's modifiers. After a `moved` that changes only
//!   the camera or the size, the app has nothing to do; one that asks for a
//!   frame gets it.
//!
//! `studio_glue!(App, Studio, "Name", SLUG)` writes the scaffolding Z and
//! Promise share around the canvas, against the same `App` and a `Studio`
//! with `io: Option<AppIo>`, `asking_where`, `status`, `recent`
//! (`zyme_io::recent::Recent`) and the canvas, and the app's own
//! `show(app, studio)`, against an `App` with `recent-items`
//! (`ZSubmenuItem`s): `show_folders` (the settings panel's
//! folders and where Import draws from), `pretty` (a path with home as
//! `~`), `save`, `save_then` and `finish_save` (Save in place, or ask where
//! through Files; `save_then` follows a written save with more),
//! `choose_folder` (the input or output, set in `io.json`, asked for as
//! "Name draws from" or "Name saves to"), and `recall_clip`
//! and `toggle_clip` (Clip to canvas read from, and written to, the app's
//! own settings file, `<SLUG>.json`), and File ▸ Open recent's
//! `show_recent`, `recent_file` and `remember_opened` ([484]; a save
//! remembers the piece itself). `studio_glue!(App, Studio, "Name",
//! SLUG, saved: Studio::saved)` also calls `Studio::saved(&mut studio,
//! &path)` once a save is written (Promise's commitment line, [237]).
//!
//! `brush_glue!(App)` writes the two functions between a brush's
//! `Settings` and `@zyme/controls.slint`'s `ZBrush` ([286]), which the
//! options bar's Spacing and the brush settings panel (`ZBrushSettings`)
//! work: `show_brush(app, &settings)` fills it with a tool's spacing, flow
//! and dynamics, and `read_brush(app, &mut settings)` takes them back when
//! one moved. Z's and Promise's, so the two can't read a slider differently.

/// Writes the canvas glue into an app: see the module's doc.
#[macro_export]
macro_rules! canvas_glue {
    ($app:ident, $studio:ty) => {
        /// The changed part of the piece, and what hangs off the canvas: a
        /// layer moved wholly off the canvas changes nothing on it, but
        /// still shows past its edge. The canvas's size on screen follows
        /// the piece's, set with the picture so the two never disagree
        /// (New at another size, Canvas size, an undo of it).
        #[allow(dead_code)]
        fn redraw<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &mut $crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            canvas.set_scale(app.window().scale_factor());
            if let Some(shown) = canvas.redraw() {
                show_view(app, canvas, shown);
            }
            show_overhang(app, canvas);
            show_selection(app, canvas);
            show_outline(app, canvas);
        }

        /// The view handed to the window ([178]): only the part of the
        /// canvas it shows, at its own pixels, drawn 1:1 where it goes
        /// (`view-x`, `view-y`, physical pixels), with the canvas's size
        /// and the camera it was made for, set together so the overlays
        /// (the matte, the ants, the handles, the lattice) move with it.
        #[allow(dead_code)]
        fn show_view<T: $crate::Tool, B: $crate::Budget<T>>(
            app: &$app,
            canvas: &$crate::Canvas<T, B>,
            shown: $crate::Shown,
        ) {
            use ::slint::ComponentHandle as _;
            let started = $crate::perf::start();
            let state = app.global::<CanvasState>();
            let (width, height) = canvas.piece.size();
            let (x, y) = canvas.camera.origin();
            state.set_canvas_width(width as i32);
            state.set_canvas_height(height as i32);
            state.set_zoom(canvas.camera.zoom());
            state.set_origin_x(x);
            state.set_origin_y(y);
            state.set_view_x(shown.at.0);
            state.set_view_y(shown.at.1);
            state.set_canvas(shown.image);
            $crate::pace::handed();
            $crate::perf::add($crate::perf::Phase::Hand, started);
        }

        /// The outline Marquee or Lasso is drawing, as ants of its own, and
        /// whether a polygon is open, so the view sends the pointer's moves
        /// between its clicks. Nothing is set while there's none and was
        /// none.
        #[allow(dead_code)]
        fn show_outline<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            if !canvas.outlining() && state.get_outline_even().is_empty() && state.get_outline_odd().is_empty() {
                return;
            }
            let [even, odd] = canvas.outline_dashes();
            state.set_outline_even(even.into());
            state.set_outline_odd(odd.into());
            state.set_tracing(canvas.tracing());
        }

        /// The selection's marching ants, made again only when the
        /// selection changed or the zoom wants another dash length, so a
        /// pan or a wheel turn costs two reads.
        #[allow(dead_code)]
        fn show_selection<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let changes = canvas.selection_changes() as i32;
            if state.get_ants_dash() == canvas.ants_dash() as i32 && state.get_ants_changes() == changes {
                return;
            }
            let (dash, [even, odd]) = canvas.ants();
            state.set_selected(canvas.selection().is_some());
            state.set_ants_even(even.into());
            state.set_ants_odd(odd.into());
            state.set_ants_dash(dash as i32);
            state.set_ants_changes(changes);
        }

        /// The layers that hang off the canvas, shown past its edge under
        /// the matte.
        #[allow(dead_code)]
        fn show_overhang<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &mut $crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let overhang: Vec<Loose> = canvas
                .piece
                .overhang()
                .into_iter()
                .map(|o| Loose {
                    image: o.image,
                    x: o.at.x0 as f32,
                    y: o.at.y0 as f32,
                    width: (o.at.x1 - o.at.x0) as f32,
                    height: (o.at.y1 - o.at.y0) as f32,
                    opacity: o.opacity,
                })
                .collect();
            app.global::<CanvasState>().set_overhang(::slint::ModelRc::new(::slint::VecModel::from(overhang)));
        }

        /// The warp lattice: its nodes and its lines along the surface; or a
        /// placed shape's handles, its frame and its knob.
        #[allow(dead_code)]
        fn show_lattice<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let nodes: Vec<Node> = canvas.nodes().into_iter().map(|(x, y)| Node { x, y }).collect();
            state.set_nodes(::slint::ModelRc::new(::slint::VecModel::from(nodes)));
            state.set_guides(canvas.guides().into());
        }

        /// The current layer's bounds and handles, while Move is the tool,
        /// and the handle being dragged (its index in `Handle::ALL`), or -1;
        /// with transforms on, its four corners and whether a turn is
        /// being dragged.
        #[allow(dead_code)]
        fn show_grips<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let grips = canvas.grips();
            state.set_grips(grips.is_some());
            let rect = grips.unwrap_or($crate::rect::Rect::sized(0, 0, 0, 0));
            state.set_bounds(Bounds { x0: rect.x0 as f32, y0: rect.y0 as f32, x1: rect.x1 as f32, y1: rect.y1 as f32 });
            let dragged =
                canvas.scaling().and_then(|handle| $crate::scale::Handle::ALL.iter().position(|&h| h == handle));
            state.set_scaling(dragged.map_or(-1, |i| i as i32));
            // The corners a turn or distort acts on ([90]), for the cursor.
            let corners: Vec<Node> = canvas.corners().into_iter().map(|(x, y)| Node { x, y }).collect();
            state.set_corners(::slint::ModelRc::new(::slint::VecModel::from(corners)));
            state.set_turning(canvas.turning());
        }

        /// Where the camera has the canvas (the view sampled again, if it
        /// moved, `show_view`), and whether the hand is out.
        #[allow(dead_code)]
        fn show_camera<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &mut $crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            canvas.set_scale(app.window().scale_factor());
            if let Some(shown) = canvas.redraw() {
                show_view(app, canvas, shown);
            }
            state.set_hand(canvas.hand_out());
            state.set_panning(canvas.panning());
            state.set_corner_mod(canvas.corner_mod());
            show_selection(app, canvas);
            // A placed shape's knob sits a screen distance off it.
            if canvas.placed() {
                show_lattice(app, canvas);
            }
        }

        /// The brush's size, and where a resize holds the ring.
        #[allow(dead_code)]
        fn show_size<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            state.set_size(canvas.settings().size);
            let at = canvas.resizing();
            state.set_resizing(at.is_some());
            let (x, y) = at.unwrap_or_default();
            state.set_ring_x(x);
            state.set_ring_y(y);
        }

        /// Whether the tool in hand has a ring (a brush, or Quick), and its
        /// size; and Clip to canvas, which every tool shares.
        #[allow(dead_code)]
        fn show_tool<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let kind = $crate::Tool::kind(canvas.tool());
            state.set_brush(kind.sized());
            state.set_selector(kind.makes_selection());
            state.set_size(canvas.settings().size);
            show_clip(app, canvas);
        }

        /// Clip to canvas ([150], `zyme_canvas::clip`): on, what hangs off
        /// the canvas is hidden; off, it shows dimmed under the matte. The
        /// options bar's button and Z's menu item read it too.
        #[allow(dead_code)]
        fn show_clip<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            app.global::<CanvasState>().set_clipped(canvas.clip);
        }

        /// Draws the frame a move, a pan or a wheel's zoom asked for, paced
        /// ([178], `zyme_canvas::pace`): no sooner than a displayed frame
        /// after the last began, nor before Qt has had the room to paint the
        /// last image, and after the moves already waiting have been
        /// handled. One frame is on its way at a time; it draws every
        /// change since the last. The borrow is taken only then; if a
        /// handler holds it, the frame is asked for again.
        #[allow(dead_code)]
        fn ask_frame(weak: ::slint::Weak<$app>, studio: ::std::rc::Rc<::std::cell::RefCell<$studio>>) {
            use ::slint::ComponentHandle as _;
            let Some(delay) = $crate::pace::ask() else { return };
            ::slint::Timer::single_shot(delay, move || {
                let Some(app) = weak.upgrade() else { return $crate::pace::cancel() };
                let Ok(mut s) = studio.try_borrow_mut() else {
                    $crate::pace::cancel();
                    return ask_frame(weak, ::std::rc::Rc::clone(&studio));
                };
                $crate::pace::begin();
                s.canvas.set_scale(app.window().scale_factor());
                if let Some(shown) = s.canvas.frame() {
                    show_view(&app, &s.canvas, shown);
                }
                // The hand, and a placed shape's knob, a screen distance
                // off it, as the camera has them.
                show_camera(&app, &mut s.canvas);
                show_overhang(&app, &mut s.canvas);
                show_outline(&app, &s.canvas);
                // Quick's selection follows its stroke.
                show_selection(&app, &s.canvas);
                // The lattice, a placed shape's handles, or a turned or
                // distorted layer's corners follow the drag.
                if s.canvas.warping() || s.canvas.placing() || s.canvas.posing() {
                    show_lattice(&app, &s.canvas);
                }
                // A move or a resize carries the handles with the layer.
                show_grips(&app, &s.canvas);
                // The frame's row in the timing log (`perf`).
                $crate::perf::frame(|| s.canvas.doing());
            });
        }

        /// A key-down as the window built it, for the canvas's dispatcher.
        #[allow(dead_code)]
        fn key_press(press: KeyPress) -> $crate::keys::KeyPress {
            $crate::keys::KeyPress {
                text: press.text.into(),
                command: press.command,
                shift: press.shift,
                alt: press.alt,
                repeat: press.repeat,
                typing: press.typing,
            }
        }

        /// Hooks up the view's callbacks that are the canvas's alone: a
        /// drag's move, Ctrl/Cmd + scroll, the view's size, Space or Ctrl/Cmd
        /// going up, the window losing the keys, and Shift and Alt held,
        /// from the window's key events (`modifier-key`, what Qt has) and
        /// winit's modifier state, which sees every release that Slint's key
        /// events miss (`zyme_canvas::keys::HeldKey`).
        #[allow(dead_code)]
        fn wire_canvas(app: &$app, studio: &::std::rc::Rc<::std::cell::RefCell<$studio>>) {
            use ::slint::ComponentHandle as _;
            use ::std::rc::Rc;
            let state = app.global::<CanvasState>();
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_moved(move |x, y| {
                    $crate::perf::event();
                    let started = $crate::perf::start();
                    let moved = studio.borrow_mut().canvas.pointer_moved(x, y);
                    $crate::perf::add($crate::perf::Phase::Stamp, started);
                    match moved {
                        // A pan samples the view again from the levels
                        // (`view`), in a paced frame like a drag's.
                        $crate::Moved::Camera | $crate::Moved::Frame => ask_frame(weak.clone(), Rc::clone(&studio)),
                        $crate::Moved::Size => {
                            if let Some(app) = weak.upgrade() {
                                show_size(&app, &studio.borrow().canvas);
                            }
                        }
                        $crate::Moved::Nothing => {}
                    }
                });
            }
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_zoomed(move |x, y, delta| {
                    // The view follows in a paced frame: a burst of wheel
                    // steps is one frame.
                    let mut s = studio.borrow_mut();
                    s.canvas.camera.wheel((x, y), delta);
                    s.canvas.view_moved();
                    drop(s);
                    ask_frame(weak.clone(), Rc::clone(&studio));
                });
            }
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_view_resized(move |width, height| {
                    let Some(app) = weak.upgrade() else { return };
                    let mut s = studio.borrow_mut();
                    if s.canvas.camera.set_view(width, height) {
                        if s.canvas.view_moved() {
                            ask_frame(weak.clone(), Rc::clone(&studio));
                        }
                        show_camera(&app, &mut s.canvas);
                    }
                });
            }
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_nav_key(move |space, down| {
                    let Some(app) = weak.upgrade() else { return };
                    let mut s = studio.borrow_mut();
                    let key = if space { $crate::camera::NavKey::Space } else { $crate::camera::NavKey::Control };
                    s.canvas.hand.key(key, down);
                    show_camera(&app, &mut s.canvas);
                });
            }
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_keys_lost(move || {
                    let Some(app) = weak.upgrade() else { return };
                    let mut s = studio.borrow_mut();
                    s.canvas.hand.drop_keys();
                    s.canvas.shift.lost();
                    s.canvas.alt.lost();
                    show_camera(&app, &mut s.canvas);
                });
            }
            {
                let studio = Rc::clone(studio);
                state.on_modifier_key(move |text, down| {
                    let Some((key, held)) = $crate::keys::modifier_key(&text, down) else { return };
                    let mut s = studio.borrow_mut();
                    match key {
                        $crate::keys::Modifier::Shift => s.canvas.shift.set(held),
                        $crate::keys::Modifier::Alt => s.canvas.alt.set(held),
                    }
                });
            }
            // Whether a drag over the view carries files; what a drop of
            // them means is the app's (`files-dropped`), where it takes them.
            state.on_carries_files(|data| data.has_file_paths());
            {
                let studio = Rc::clone(studio);
                $crate::keys::follow_winit_modifiers(app.window(), move |shift, alt| {
                    let mut s = studio.borrow_mut();
                    s.canvas.shift.set(shift);
                    s.canvas.alt.set(alt);
                });
            }
        }
    };
}

/// Writes Z's and Promise's shared scaffolding into an app: see the
/// module's doc.
#[macro_export]
macro_rules! studio_glue {
    ($app:ident, $studio:ty, $name:literal, $slug:expr $(, saved: $saved:path)?) => {
        /// The app's own settings file, beside `io.json`; none without a
        /// home folder.
        // Promise has no Clip to canvas: its edge crops at the commit ([202]).
        #[allow(dead_code)]
        fn settings_file(studio: &$studio) -> Option<::std::path::PathBuf> {
            studio.io.as_ref().and_then(|io| ::zyme_io::settings::beside(io.config().file(), $slug))
        }

        /// Clip to canvas as the app left it last ([150]): on unless its
        /// settings file says off.
        // Promise has no Clip to canvas: its edge crops at the commit ([202]).
        #[allow(dead_code)]
        fn recall_clip(studio: &mut $studio) {
            studio.canvas.clip = settings_file(studio).as_deref().is_none_or($crate::clip::remembered);
        }

        /// Clip to canvas flipped, by its key (C), the options bar's button
        /// or Z's Image menu, all with any tool in hand, and written to the
        /// app's settings file at once.
        // Promise has no Clip to canvas: its edge crops at the commit ([202]).
        #[allow(dead_code)]
        fn toggle_clip(studio: &mut $studio) {
            studio.canvas.clip = !studio.canvas.clip;
            let Some(file) = settings_file(studio) else { return };
            if let Err(e) = $crate::clip::remember(&file, studio.canvas.clip) {
                studio.status = format!("Couldn't remember Clip to canvas: {e}");
            }
        }

        /// The settings panel's folders, and where the layers' hint says Import
        /// draws from.
        fn show_folders(app: &$app, studio: &$studio) {
            let Some(io) = &studio.io else {
                app.set_input_folder("no home folder".into());
                app.set_output_folder("no home folder".into());
                return;
            };
            let folders = io.folders();
            let input = io.input();
            // An input or output unlinked in Nodes reads as not set
            // (17 November 2026), and Choose… sets it again.
            app.set_input_folder(folders.input.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
            app.set_input_note(match &input {
                Some(::zyme_io::Input { folder, missing: true }) => ::zyme_io::missing_notice(&pretty(folder)).into(),
                None if io.takes_input() => "Not set: Import has nothing to draw from.".into(),
                _ => ::slint::SharedString::new(),
            });
            app.set_draws_from(
                input.map_or_else(|| "an input folder, once one is set".to_owned(), |input| pretty(&input.folder)).into(),
            );
            app.set_output_folder(folders.output.as_deref().map_or_else(|| "not set".to_owned(), pretty).into());
            app.set_output_note(match &folders.output {
                Some(output) if output.is_dir() => "Save opens here.".into(),
                Some(_) => "Missing: Save opens in the home folder.".into(),
                None => "Not set: Save opens in the home folder.".into(),
            });
        }

        /// A path as shown: the home folder as `~`.
        fn pretty(path: &::std::path::Path) -> String {
            match ::std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(::std::path::Path::to_owned))
            {
                Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
                Some(rest) => format!("~/{}", rest.display()),
                None => path.display().to_string(),
            }
        }

        /// Save saves in place once the piece has somewhere to go, and asks
        /// where the first time, offering `untitled.zyme` in the output
        /// folder. Save As (`ask`) always asks, offering where it is now; the
        /// piece then belongs to the new place.
        fn save(app: &$app, studio: &::std::rc::Rc<::std::cell::RefCell<$studio>>, ask: bool) {
            save_then(app, studio, ask, |_| {});
        }

        /// Save, then `then` once the piece is safely written (never when
        /// the choice of where is called off, or the write fails): Z's
        /// close sheet closes the window after it.
        #[allow(dead_code)]
        fn save_then(
            app: &$app,
            studio: &::std::rc::Rc<::std::cell::RefCell<$studio>>,
            ask: bool,
            then: impl FnOnce(&$app) + 'static,
        ) {
            use ::slint::ComponentHandle as _;
            let suggested = {
                let mut s = studio.borrow_mut();
                if s.asking_where {
                    return;
                }
                if s.canvas.piece.saved_to.is_some() && !ask {
                    let result = s.canvas.piece.save(None);
                    if finish_save(app, &mut s, result) {
                        then(app);
                    }
                    return;
                }
                s.asking_where = true;
                // A piece not yet saved opens in the output folder.
                if let Some(io) = &mut s.io {
                    io.refresh();
                }
                let output = s.io.as_ref().map(::zyme_io::AppIo::output);
                s.canvas.piece.suggested(output.as_deref())
            };
            let title = if ask { "Save the piece as" } else { "Save the piece" };
            let (app, studio) = (app.as_weak(), ::std::rc::Rc::clone(studio));
            let _ = ::slint::spawn_local(async move {
                let chosen = ::zyme_app::save_file(title, &suggested).await;
                let Some(app) = app.upgrade() else { return };
                let mut s = studio.borrow_mut();
                s.asking_where = false;
                let Some(path) = chosen else { return };
                let result = s.canvas.piece.save(Some(&path));
                if finish_save(&app, &mut s, result) {
                    then(&app);
                }
            });
        }

        /// Says how the save went; true if it was written.
        fn finish_save(app: &$app, studio: &mut $studio, result: Result<::std::path::PathBuf, String>) -> bool {
            let saved = result.is_ok();
            studio.status = match result {
                Ok(path) => {
                    $($saved(studio, &path);)?
                    let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                    // To the top of File ▸ Open recent, both apps' ([484]).
                    match studio.recent.remember(&path) {
                        Ok(()) => format!("Saved {name}"),
                        Err(e) => format!("Saved {name}, but couldn't remember it in Open recent: {e}"),
                    }
                }
                Err(e) => format!("Couldn't save: {e}"),
            };
            show_recent(app, studio);
            show(app, studio);
            saved
        }

        /// File ▸ Open recent ([484]): the pieces Z and Promise opened or
        /// saved lately, those that have gone dropped, each named by its
        /// file (and its folder where two names clash), then Clear list.
        /// Empty, the item greys. At launch, after a save or an open, and
        /// as the menu bar opens.
        fn show_recent(app: &$app, studio: &mut $studio) {
            let files = studio.recent.present().unwrap_or_else(|_| studio.recent.files());
            let mut items: Vec<ZSubmenuItem> = ::zyme_io::recent::labels(&files)
                .into_iter()
                .enumerate()
                .map(|(index, label)| ZSubmenuItem {
                    id: format!("file.recent.{index}").into(),
                    label: label.into(),
                    enabled: true,
                    ..ZSubmenuItem::default()
                })
                .collect();
            if !items.is_empty() {
                items.push(ZSubmenuItem { separator: true, ..ZSubmenuItem::default() });
                items.push(ZSubmenuItem { id: "file.recent-clear".into(), label: "Clear list".into(), enabled: true, ..ZSubmenuItem::default() });
            }
            app.set_recent_items(::slint::ModelRc::new(::slint::VecModel::from(items)));
        }

        /// The piece Open recent's entry `index` names, if it's still there.
        fn recent_file(studio: &$studio, index: usize) -> Option<::std::path::PathBuf> {
            studio.recent.files().into_iter().nth(index).filter(|path| path.exists())
        }

        /// A piece opened at `path`: to the top of Open recent ([484]).
        fn remember_opened(app: &$app, studio: &mut $studio, path: &::std::path::Path) {
            if let Err(e) = studio.recent.remember(path) {
                studio.status = format!("Couldn't remember it in Open recent: {e}");
            }
            show_recent(app, studio);
        }

        /// Asks for a folder and sets it as the input (`input`) or the
        /// output, in `io.json` at once.
        fn choose_folder(app: &$app, studio: &::std::rc::Rc<::std::cell::RefCell<$studio>>, input: bool) {
            use ::slint::ComponentHandle as _;
            let title = if input { concat!($name, " draws from") } else { concat!($name, " saves to") };
            let (app, studio) = (app.as_weak(), ::std::rc::Rc::clone(studio));
            let _ = ::slint::spawn_local(async move {
                let chosen = ::zyme_app::pick_folder(title).await;
                let (Some(app), Some(folder)) = (app.upgrade(), chosen) else { return };
                let mut s = studio.borrow_mut();
                let Some(io) = &mut s.io else { return };
                let set = if input { io.set_input(folder) } else { io.set_output(folder) };
                if let Err(e) = set {
                    s.status = format!("Couldn't change the settings: {e}");
                }
                show(&app, &mut s);
            });
        }
    };
}

/// Writes the brush settings' glue into an app ([286]): see the module's
/// doc. The app's `app.slint` exports `ZBrush` from `@zyme/controls.slint`.
#[macro_export]
macro_rules! brush_glue {
    ($app:ident) => {
        /// `ZBrush` shows `settings`' spacing, flow and dynamics, as its
        /// sliders read: percents, and degrees.
        fn show_brush(app: &$app, settings: &$crate::Settings) {
            use ::slint::ComponentHandle as _;
            let (brush, dynamics) = (app.global::<ZBrush>(), settings.dynamics);
            let percent = |share: f32| (share * 100.0).round();
            brush.set_spacing(percent(settings.spacing));
            brush.set_flow(percent(settings.flow));
            brush.set_angle(dynamics.angle.round());
            brush.set_angle_jitter(percent(dynamics.angle_jitter));
            brush.set_follow(dynamics.follow);
            brush.set_size_jitter(percent(dynamics.size_jitter));
            brush.set_scatter(percent(dynamics.scatter));
            brush.set_flow_jitter(percent(dynamics.flow_jitter));
        }

        /// `settings` take the spacing, flow and dynamics `ZBrush` shows.
        fn read_brush(app: &$app, settings: &mut $crate::Settings) {
            use ::slint::ComponentHandle as _;
            let brush = app.global::<ZBrush>();
            settings.spacing = brush.get_spacing() / 100.0;
            settings.flow = brush.get_flow() / 100.0;
            settings.dynamics = $crate::Dynamics {
                angle: brush.get_angle(),
                angle_jitter: brush.get_angle_jitter() / 100.0,
                follow: brush.get_follow(),
                size_jitter: brush.get_size_jitter() / 100.0,
                scatter: brush.get_scatter() / 100.0,
                flow_jitter: brush.get_flow_jitter() / 100.0,
            };
        }
    };
}

/// Writes `show_layers(app, piece)` into an app whose window has
/// `@zyme/workspace.slint`'s `LayerRow` in a `layers` property.
#[macro_export]
macro_rules! layers_glue {
    ($app:ty) => {
        /// LAYERS' rows on the window. They're changed in place when their
        /// number didn't, so a row's drag under way ([117]) keeps its row
        /// and finishes.
        fn show_layers(app: &$app, piece: &$crate::piece::Piece) {
            use slint::Model as _;
            let rows = $crate::layers::rows(piece).into_iter().map(|row| LayerRow {
                name: row.name.into(),
                blend: row.blend.into(),
                current: row.current,
                selected: row.selected,
                visible: row.visible,
                thumb: row.thumb,
                has_mask: row.has_mask,
                mask_thumb: row.mask_thumb,
                mask_on: row.mask_on,
                on_mask: row.on_mask,
                twin: row.twin,
                adjusted: row.adjusted,
                adjustment: row.adjustment,
            });
            let shown = app.get_layers();
            match shown.as_any().downcast_ref::<slint::VecModel<LayerRow>>() {
                Some(model) if model.row_count() == rows.len() => {
                    for (index, row) in rows.enumerate() {
                        model.set_row_data(index, row);
                    }
                }
                _ => app.set_layers(slint::ModelRc::new(rows.collect::<slint::VecModel<_>>())),
            }
        }
    };
}
