//! The canvas every Zyme image-making app is built on (`apps/z.md`),
//! extracted from Promise: everything in it that isn't an opinion.
//!
//! - `camera`: the canvas as a page on a pasteboard, zoom and pan, and the
//!   hand (the navigation keys).
//! - `piece`: the `.zyme` document being worked, which layer is current, the
//!   flatten of only what changed, the layers under a gesture held flat, and
//!   what hangs off the canvas. Adjustment layers ([133]) live in its stack
//!   when an app turns them on (`Canvas::adjustments`): their masks painted
//!   by every brush, their settings changed live, the redraw kept exact
//!   around a blur's reach.
//! - `brush`, `reveal`, `smudge`: the brush engine (blur, noise and erase
//!   reveal an effect made once; smudge picks up and lays down). A
//!   revealing brush's dab is round or a Brushes mask, its tip
//!   ([185], `Canvas::set_tip`), scaled once per stroke. Its dabs fall
//!   along a curve through the pointer's samples, spaced, flowed, turned,
//!   sized and scattered by its `Settings` ([286], `brush::Trail`).
//! - `warp`: a 3 × 3 lattice per layer, kept between drags.
//! - `scale`: the resize handles and the resample.
//! - `rect`: rectangles of changed pixels.
//! - `keys`: the key dispatcher's machinery, the canvas's own keys, and
//!   Shift from winit.
//! - `tool`: the kinds of gesture, and how an app maps its tools onto them
//!   and limits them (`Tool`, `Budget`).
//! - `canvas`: the gesture state machine (`Canvas`).
//! - `history`: undo, a switch each app throws (`Canvas::with_undo`).
//! - `mask`: layer masks as the canvas works them: painted by every brush
//!   through a grey stand-in, carried by resize and warp, and their
//!   commands (`MaskOp`).
//! - `selection`: a whole-canvas greyscale mask, its operations and its
//!   marching ants (`Canvas::select` and the rest).
//! - `outline`: the hand-made selection tools, Marquee (rectangle,
//!   ellipse) and Lasso (freehand, polygon): their outlines, the masks
//!   they fill, and their settings.
//! - `magnetic`: Lasso's magnetic mode ([84]), a live wire that snaps
//!   the outline to the layer's edges between anchors that drop as the
//!   pointer moves.
//! - `select`: the selection tools as one Select tool's kinds ([166]),
//!   moved from Z so Promise's Select is Z's ([208]).
//! - `region`: the selection tools that read the layer, Quick (a brush
//!   whose dabs grow over similar colour to strong edges) and Wand (a
//!   click selects by colour), and their settings.
//! - `shapes`: mask shapes ([88]), primitives and brush masks dragged
//!   out, moved, scaled and turned with handles, and committed as a
//!   selection; and shapes made from a layer's alpha or brightness or
//!   from the selection.
//! - `library`: the Shape tool's picker ([88], Z's; Promise's since
//!   [225]), the primitives and the `.zb` shape library, and new shapes
//!   saved into it.
//! - `size`: the canvas sizes New offers ([223], Z's): presets, limits,
//!   a typed size, and the last one remembered.
//! - `tips`: brush tips ([185]), the Brushes menu's list and each tool's
//!   tip, spacing, flow and dynamics in the app's settings file, Z's and
//!   Promise's.
//! - `sheet`: a test sheet ([399], Brushes' Dynamics tab): a
//!   brush stroked on a plain buffer with no document, through the same
//!   trail, tip and preset a revealing brush takes, cleared at the release.
//! - `export`: Export as PNG and Export layer as PNG, Z's and Promise's
//!   ([127], [91], [204]): the piece flattened or a layer's part, encoded
//!   and written straight into the output folder on a worker thread.
//! - `drag`: a drag out of the app as PNGs ([117], Z's; Promise's picture
//!   in hand since [224]): the file a press offers, named and written on a
//!   thread by the time the drag starts, and what the drag carries.
//! - `mirror`: Mirror ([89]), linked twins across the canvas's centre,
//!   kept mirrored by flipping each gesture's result onto them; off
//!   unless an app turns it on.
//! - `transform`: rotate, distort and flip on Move ([90]): a layer's four
//!   corners turned about its centre or moved one by one (a projective
//!   map), baked into its pixels at the release from a pose kept beside
//!   it, so repeated transforms don't compound; off unless an app turns
//!   it on.
//! - `clip`: Clip to canvas ([150]), one display state for every tool
//!   (`Canvas::clip`), remembered in each app's own settings file.
//! - `view`: the canvas on screen ([178]): only what the view shows, at its
//!   own pixels, sampled from the flatten and its halvings, drawn 1:1.
//! - `overlay`: drags at the view's own pixels ([179]): a Move, resize,
//!   turn, distort or warp drawn over pictures of what's below and above
//!   it, flattened at full resolution once, at the release.
//! - `pace`: frame pacing, at most one frame per displayed frame.
//! - `glue`: `canvas_glue!`, the window glue every app shares.
//! - `tools`, `hints`, `effects`, `layers`, `thumb` ([556]): Z's words and
//!   rows, shared with Impress: the tools' names and keys, the options bar's
//!   lines, the adjustment layers' settings, and LAYERS' rows with their
//!   thumbnails (`layers_glue!`).
//!
//! No `.slint` here: the canvas on screen (the picture, the matte, the
//! lattice, the handles, the ring and the pointer) is zyme-app's
//! `@zyme/canvas.slint` (`CanvasView`, filled through its `CanvasState`), and
//! `canvas_glue!` writes the Rust that fills it into each app. Each app draws
//! its own panels around it. Plain Rust over Slint's Rust API (images, keys)
//! and winit, so it keeps to the portability rule.

pub(crate) mod brush;
pub mod camera;
pub mod canvas;
pub mod clip;
pub mod drag;
pub mod effects;
pub mod export;
mod glue;
pub mod hints;
pub(crate) mod history;
pub mod keys;
pub mod layers;
pub mod library;
pub(crate) mod magnetic;
pub(crate) mod mask;
pub(crate) mod mirror;
pub(crate) mod outline;
pub(crate) mod overlay;
pub mod pace;
pub mod perf;
pub mod piece;
pub mod rect;
pub(crate) mod region;
pub(crate) mod reveal;
pub mod scale;
pub mod select;
pub mod selection;
pub mod shapes;
pub mod sheet;
pub mod size;
pub(crate) mod smudge;
pub mod thumb;
pub(crate) mod tiles;
pub mod tips;
pub(crate) mod tool;
pub mod tools;
pub mod transform;
pub mod view;
pub(crate) mod warp;

pub use brush::{Dynamics, MAX_SCATTER, MAX_SIZE, MAX_SPACING, MIN_FLOW, MIN_SIZE, MIN_SPACING, SPACING, Settings};
pub use canvas::{Canvas, Moved, Pressed};
pub use history::Cap;
pub use keys::SelectKey;
pub use magnetic::Magnet;
pub use mask::{Greys, MaskOp};
pub use mirror::{Axis, Flip, Mirror};
pub use outline::{Finish, Lasso, Marquee, Shape, Trace};
pub use piece::{Arrange, Merge};
pub use region::{Quick, Wand};
pub use selection::{Combine, Selection};
pub use shapes::{Framing, Placement, Primitive, Stencil};
pub use tool::{Budget, Kind, Tool, Unlimited};
pub use view::{Ground, Shown, Sight};
