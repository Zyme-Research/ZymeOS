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
//! - `show_overhang`, `show_lattice`, `show_grips`, `show_camera`,
//!   `show_size`, `show_tool` (whether the tool has a ring, and its size),
//!   `show_selection` (the marching ants, remade only when the selection
//!   or their dash length changed; `redraw`, `show_camera` and every
//!   frame call it, so Quick's selection follows its stroke),
//!   `show_outline` (the outline Marquee or Lasso is drawing, as ants of its
//!   own; `redraw` and every frame call it).
//! - `ask_frame(weak, studio)`: the frame a drag asked for, on the next turn.
//! - `key_press(press)`: the window's key-down, for the dispatcher.
//! - `wire_canvas(app, studio)`: hooks up `moved`, `zoomed`, `view-resized`,
//!   `nav-key`, `keys-lost`, `modifier-key`, `carries-files` and winit's modifiers. After a `moved` that changes only
//!   the camera or the size, the app has nothing to do; one that asks for a
//!   frame gets it.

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
            let state = app.global::<CanvasState>();
            if let Some(image) = canvas.piece.redraw() {
                let (width, height) = canvas.piece.size();
                state.set_canvas_width(width as i32);
                state.set_canvas_height(height as i32);
                state.set_canvas(image);
            }
            show_overhang(app, canvas);
            show_selection(app, canvas);
            show_outline(app, canvas);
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

        /// Where the camera has the canvas, and whether the hand is out.
        #[allow(dead_code)]
        fn show_camera<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let (x, y) = canvas.camera.origin();
            state.set_zoom(canvas.camera.zoom());
            state.set_origin_x(x);
            state.set_origin_y(y);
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
        /// size; and whether what hangs off the canvas shows, which is
        /// Move's alone.
        #[allow(dead_code)]
        fn show_tool<T: $crate::Tool, B: $crate::Budget<T>>(app: &$app, canvas: &$crate::Canvas<T, B>) {
            use ::slint::ComponentHandle as _;
            let state = app.global::<CanvasState>();
            let kind = $crate::Tool::kind(canvas.tool());
            state.set_brush(kind.sized());
            state.set_selector(kind.makes_selection());
            state.set_overhang_shown(kind == $crate::Kind::Move);
            state.set_size(canvas.settings().size);
        }

        /// Draws the frame a move asked for on the next turn of the event
        /// loop, after the moves already waiting have been handled. The
        /// borrow is taken only then; if a handler holds it, the frame waits
        /// another turn.
        #[allow(dead_code)]
        fn ask_frame(weak: ::slint::Weak<$app>, studio: ::std::rc::Rc<::std::cell::RefCell<$studio>>) {
            use ::slint::ComponentHandle as _;
            ::slint::Timer::single_shot(::std::time::Duration::ZERO, move || {
                let Some(app) = weak.upgrade() else { return };
                let Ok(mut s) = studio.try_borrow_mut() else { return ask_frame(weak, ::std::rc::Rc::clone(&studio)) };
                if let Some(image) = s.canvas.frame() {
                    app.global::<CanvasState>().set_canvas(image);
                }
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
                    let moved = studio.borrow_mut().canvas.pointer_moved(x, y);
                    match moved {
                        $crate::Moved::Camera => {
                            if let Some(app) = weak.upgrade() {
                                show_camera(&app, &studio.borrow().canvas);
                            }
                        }
                        $crate::Moved::Size => {
                            if let Some(app) = weak.upgrade() {
                                show_size(&app, &studio.borrow().canvas);
                            }
                        }
                        $crate::Moved::Frame => ask_frame(weak.clone(), Rc::clone(&studio)),
                        $crate::Moved::Nothing => {}
                    }
                });
            }
            {
                let (weak, studio) = (app.as_weak(), Rc::clone(studio));
                state.on_zoomed(move |x, y, delta| {
                    let Some(app) = weak.upgrade() else { return };
                    let mut s = studio.borrow_mut();
                    s.canvas.camera.wheel((x, y), delta);
                    if s.canvas.view_moved() {
                        ask_frame(weak.clone(), Rc::clone(&studio));
                    }
                    show_camera(&app, &s.canvas);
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
                        show_camera(&app, &s.canvas);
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
                    show_camera(&app, &s.canvas);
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
                    show_camera(&app, &s.canvas);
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
