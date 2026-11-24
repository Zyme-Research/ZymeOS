//! Brush Designer: builds brush masks from noise, image and shape sources
//! through a stack of operations, and saves them as `.zb` bundles
//! (`core/brush-format.md`). What a brush does when used is up to each app.

mod cards;
mod dynamics;
mod import;
mod recipe;
mod render;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use slint::{ComponentHandle, ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel};

use dynamics::Trial;
use import::Importer;
use recipe::{Op, Recipe, Source};
use render::Renderer;

slint::include_modules!();

const RECIPE: &str = "recipe.json";
const INPUTS: &str = "inputs";

/// The pictures an image source takes: what Z opens (its `OPENS`), a
/// `.zyme` piece flattened.
const OPENS: [&str; 5] = ["png", "jpg", "jpeg", "webp", zyme_format::EXTENSION];

/// A `.zyme` piece: a bundle (a directory), read flattened.
fn is_piece(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case(zyme_format::EXTENSION)) && path.is_dir()
}

/// The first of `paths` an image source can take, by its extension.
fn first_picture(paths: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    paths.into_iter().find(|path| {
        path.extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| OPENS.iter().any(|o| o.eq_ignore_ascii_case(ext)))
    })
}

struct Designer {
    recipe: Recipe,
    renderer: Renderer,
    mask: Vec<f32>,
    /// The bundle this brush was opened from or last saved to.
    bundle: Option<PathBuf>,
    /// The name it had when opened: saving under another name makes the
    /// new brush derive from it.
    opened_as: Option<String>,
    derived_from: Option<String>,
    library: Vec<PathBuf>,
    /// Where Import draws a picture from.
    importer: Importer,
    /// The recipe as last opened, saved or started afresh: the status
    /// rail's unsaved or saved ([337]) is whether `recipe` still is it.
    clean: Recipe,
    /// The brush's dynamics preset ([399]), the Dynamics tab's, saved
    /// into the bundle as `dynamics.json`; and the preset as last opened,
    /// saved or started, which `changed` compares it with as the sliders
    /// read (`dynamics::same`).
    preset: zyme_brush::Preset,
    clean_preset: zyme_brush::Preset,
    /// The Dynamics tab's test sheet.
    trial: Trial,
}

impl Designer {
    fn render(&mut self) -> Vec<String> {
        let render = self.renderer.render(&self.recipe, self.bundle.as_deref());
        self.mask = render.mask;
        self.trial.forget_tip();
        render.warnings
    }

    fn reset(&mut self) {
        self.recipe = Recipe::new();
        self.clean = self.recipe.clone();
        self.preset = zyme_brush::Preset::default();
        self.clean_preset = self.preset;
        self.bundle = None;
        self.opened_as = None;
        self.derived_from = None;
    }

    /// Whether there's work Save hasn't written: the recipe or the preset
    /// changed since it was opened, saved or started (the preset as its
    /// sliders read it), or its bundle deleted while open.
    fn changed(&self) -> bool {
        self.recipe != self.clean
            || !dynamics::same(&self.preset, &self.clean_preset)
            || self.bundle.as_deref().is_some_and(|bundle| !bundle.exists())
    }

    fn open(&mut self, dir: &Path) -> Result<String, String> {
        let brush = zyme_brush::load(dir).map_err(|e| e.to_string())?;
        let recipe = fs::read_to_string(dir.join(RECIPE))
            .map_err(|_| format!("{} has no recipe, so it can't be edited here", brush.manifest.name))?;
        self.recipe = serde_json::from_str(&recipe).map_err(|e| format!("recipe: {e}"))?;
        self.clean = self.recipe.clone();
        // A brush with no preset shows the defaults; one this build can't
        // read (a newer version) too, said on stderr, as Z reads it.
        self.preset = zyme_brush::load_preset(dir)
            .unwrap_or_else(|e| {
                eprintln!("zyme-brush-designer: {} without its preset: {e}", dir.display());
                None
            })
            .unwrap_or_default();
        self.clean_preset = self.preset;
        self.bundle = Some(dir.to_owned());
        self.opened_as = Some(brush.manifest.name.clone());
        self.derived_from = brush.manifest.derived_from;
        Ok(brush.manifest.name)
    }

    /// Writes the bundle into `brushes` (your brushes directory). It's built
    /// beside the target and swapped in, so a failed save leaves the old
    /// brush intact.
    fn save(&mut self, name: &str, brushes: &Path) -> Result<PathBuf, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("name the brush first".to_owned());
        }
        self.save_to(name, &brushes.join(format!("{}.{}", file_stem(name), zyme_brush::EXTENSION)))
    }

    /// Writes the bundle as `target`, built beside it and swapped in, with
    /// the brush's preset: a brush saved here always carries one.
    fn save_to(&mut self, name: &str, target: &Path) -> Result<PathBuf, String> {
        let staging = target.with_extension("zb-saving");
        if staging.exists() {
            fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(staging.join(INPUTS)).map_err(|e| e.to_string())?;

        // Image sources are copied into the bundle, so it travels whole and
        // opens after the picture it was made from is gone. A `.zyme` piece
        // goes in flattened, as a PNG. The first picture from outside names
        // what a brush with no other lineage came from.
        let mut recipe = self.recipe.clone();
        let mut picture = None;
        for (index, source) in sources_mut(&mut recipe).enumerate() {
            let Source::Image { file, .. } = source else { continue };
            if file.is_empty() {
                continue;
            }
            let from = match &self.bundle {
                Some(dir) if Path::new(file.as_str()).is_relative() => dir.join(file.as_str()),
                _ => {
                    let from = PathBuf::from(file.as_str());
                    if picture.is_none() {
                        picture = from.file_name().map(|name| name.to_string_lossy().into_owned());
                    }
                    from
                }
            };
            let cant = |e: &dyn std::fmt::Display| format!("can't copy {}: {e}", from.display());
            // A brush deleted while open: its pictures went to the trash with
            // it, but the renderer still holds them as read.
            let held = if from.exists() { None } else { self.renderer.picture(&from) };
            let inside = if let Some(held) = held {
                let inside = format!("{INPUTS}/{index}.png");
                held.save(staging.join(&inside)).map_err(|e| cant(&e))?;
                inside
            } else if is_piece(&from) {
                let inside = format!("{INPUTS}/{index}.png");
                let flat = render::read_picture(&from)?;
                flat.save(staging.join(&inside)).map_err(|e| cant(&e))?;
                inside
            } else {
                let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("img");
                let inside = format!("{INPUTS}/{index}.{extension}");
                fs::copy(&from, staging.join(&inside)).map_err(|e| cant(&e))?;
                inside
            };
            *file = inside;
        }
        let json = serde_json::to_string_pretty(&recipe).map_err(|e| e.to_string())?;
        fs::write(staging.join(RECIPE), json + "\n").map_err(|e| e.to_string())?;

        let derived_from = match &self.opened_as {
            Some(opened) if opened != name => Some(opened.clone()),
            _ => self.derived_from.clone().or(picture),
        };
        let brush = zyme_brush::Brush {
            manifest: zyme_brush::Manifest {
                zyme_brush: zyme_brush::VERSION,
                name: name.to_owned(),
                width: recipe.width,
                height: recipe.height,
                derived_from: derived_from.clone(),
            },
            mask: zyme_brush::Mask { width: recipe.width, height: recipe.height, data: dynamics::to_u16(&self.mask) },
        };
        zyme_brush::save(&staging, &brush).map_err(|e| e.to_string())?;
        // Into the new bundle before the swap, or the old one's preset
        // would go with it.
        zyme_brush::save_preset(&staging, &self.preset).map_err(|e| e.to_string())?;

        let old = target.with_extension("zb-old");
        if target.exists() {
            fs::rename(target, &old).map_err(|e| e.to_string())?;
        }
        fs::rename(&staging, target).map_err(|e| e.to_string())?;
        if old.exists() {
            fs::remove_dir_all(&old).map_err(|e| e.to_string())?;
        }

        self.clean = recipe.clone();
        self.recipe = recipe;
        self.clean_preset = self.preset;
        self.bundle = Some(target.to_owned());
        self.opened_as = Some(name.to_owned());
        self.derived_from = derived_from;
        Ok(target.to_owned())
    }
}

/// A brush of yours: a bundle directly in your brushes directory. Every
/// other one the library lists is shipped with the image.
fn is_yours(bundle: &Path, yours: Option<&Path>) -> bool {
    yours.is_some_and(|yours| bundle.parent() == Some(yours))
}

/// Moves a brush of yours (`yours` is your brushes directory) to the trash,
/// the way Files deletes, so it can be restored from there. Returns its name.
/// A shipped brush is refused: it belongs to the image. One of yours that hid
/// a shipped brush of the same file name lets the shipped one show again.
fn trash_brush(bundle: &Path, yours: Option<&Path>) -> Result<String, String> {
    let name = zyme_brush::load(bundle).map_or_else(|_| display_name(bundle), |brush| brush.manifest.name);
    if !is_yours(bundle, yours) {
        return Err(format!("{name} came with Zyme OS, so it can't be deleted"));
    }
    zyme_filing::ops::trash(&[bundle.to_owned()])?;
    Ok(name)
}

/// The recipe's source and every combine step's source.
fn sources_mut(recipe: &mut Recipe) -> impl Iterator<Item = &mut Source> {
    std::iter::once(&mut recipe.source).chain(recipe.steps.iter_mut().filter_map(|op| match op {
        Op::Combine { source, .. } => Some(source),
        _ => None,
    }))
}

/// "Torn Edge #2" → "torn-edge-2".
fn file_stem(name: &str) -> String {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    if words.is_empty() { "brush".to_owned() } else { words.join("-") }
}

fn preview(mask: &[f32], width: u32, height: u32) -> slint::Image {
    let mut pixels = SharedPixelBuffer::<Rgb8Pixel>::new(width, height);
    for (pixel, value) in pixels.make_mut_slice().iter_mut().zip(mask) {
        let grey = (value.clamp(0.0, 1.0) * 255.0).round() as u8;
        *pixel = Rgb8Pixel { r: grey, g: grey, b: grey };
    }
    slint::Image::from_rgb8(pixels)
}

/// The Dynamics tab's sliders show `preset` ([399]).
fn show_preset(app: &App, preset: &zyme_brush::Preset) {
    let [spacing, flow, size_jitter, scatter, flow_jitter, angle, angle_jitter, follow] = dynamics::shown(preset);
    app.set_d_spacing(spacing);
    app.set_d_flow(flow);
    app.set_d_size_jitter(size_jitter);
    app.set_d_scatter(scatter);
    app.set_d_flow_jitter(flow_jitter);
    app.set_d_angle(angle);
    app.set_d_angle_jitter(angle_jitter);
    app.set_d_follow(follow != 0.0);
}

/// Pushes everything to the window: cards, library and the mask, and on a
/// change of structure (a brush opened, started or saved among them) the
/// preset.
fn show(app: &App, designer: &mut Designer, structure: bool) {
    let warnings = designer.render();
    let recipe = &designer.recipe;
    app.set_mask(preview(&designer.mask, recipe.width, recipe.height));
    app.set_size_label(format!("{} × {}", recipe.width, recipe.height).into());
    app.set_steps(i32::try_from(recipe.steps.len()).unwrap_or(i32::MAX));
    app.set_changed(designer.changed());
    app.set_saved_name(designer.bundle.as_ref().and(designer.opened_as.as_deref()).unwrap_or_default().into());
    if let Some(warning) = warnings.into_iter().next() {
        app.set_status(warning.into());
    }
    if structure {
        show_preset(app, &designer.preset);
        app.set_cards(ModelRc::new(VecModel::from(cards::cards(&designer.recipe))));
        designer.library = zyme_brush::list();
        let yours = zyme_brush::user_dir();
        let rows: Vec<BrushRow> = designer
            .library
            .iter()
            .map(|path| BrushRow {
                name: path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default().into(),
                yours: is_yours(path, yours.as_deref()),
            })
            .collect();
        let current = designer
            .bundle
            .as_ref()
            .and_then(|bundle| designer.library.iter().position(|path| path == bundle))
            .map_or(-1, |index| index as i32);
        app.set_brushes(ModelRc::new(VecModel::from(rows)));
        app.set_current(current);
    }
}

/// What every callback holds: weak handles, so the window and the designer
/// don't keep each other alive.
#[derive(Clone)]
struct Handles {
    app: slint::Weak<App>,
    designer: Weak<RefCell<Designer>>,
}

impl Handles {
    /// Applies an edit and redraws. `structure` says whether the cards need
    /// rebuilding; a slider drag must not rebuild them, or the slider being
    /// dragged would be replaced under the pointer.
    fn apply(&self, structure: bool, change: impl FnOnce(&App, &mut Designer)) {
        self.with(|app, designer| {
            app.set_status(SharedString::new());
            change(app, designer);
            show(app, designer, structure);
        });
    }

    /// Works the designer with no redraw of the mask: the Dynamics tab's
    /// sliders and its sheet's strokes, which mustn't re-render the recipe.
    fn with(&self, work: impl FnOnce(&App, &mut Designer)) {
        let (Some(app), Some(designer)) = (self.app.upgrade(), self.designer.upgrade()) else { return };
        work(&app, &mut designer.borrow_mut());
    }

    /// A stroke on the test sheet: the sheet's picture shows what `draw`
    /// changed.
    fn stroke(&self, draw: impl FnOnce(&App, &mut Designer) -> bool) {
        self.with(|app, designer| {
            if draw(app, designer) {
                app.set_sheet(designer.trial.sheet.picture());
            }
        });
    }
}

/// Save: the brush under the name typed, into your brushes. True if it
/// was written.
fn save_brush(app: &App, designer: &mut Designer) -> bool {
    let Some(brushes) = zyme_brush::user_dir() else {
        app.set_status("no home directory to save into".into());
        return false;
    };
    match designer.save(&app.get_brush_name(), &brushes) {
        Ok(path) => {
            app.set_status(format!("saved {}", path.display()).into());
            true
        }
        Err(why) => {
            app.set_status(why.into());
            false
        }
    }
}

/// Logical pixels on the sheet as the sheet's own (the window's), at
/// least one.
fn pixels(length: f32, scale: f32) -> u32 {
    (length * scale).round().max(1.0) as u32
}

/// Slint passes indices as i32; a negative one matches nothing.
fn at(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

/// `--render <recipe.json> <out.zb>`: renders a recipe with the designer's
/// own renderer and writes the bundle, with no window. It's how the shipped
/// brushes (`brushes/`) are made, so each checked-in mask is what its recipe
/// gives. The brush is named after the bundle's file ("soft-round.zb" →
/// "Soft round"), or keeps the name an existing bundle there already has.
fn render_headless(recipe: &Path, out: &Path) -> Result<PathBuf, String> {
    let json = fs::read_to_string(recipe).map_err(|e| format!("{}: {e}", recipe.display()))?;
    let recipe_read: Recipe = serde_json::from_str(&json).map_err(|e| format!("recipe: {e}"))?;
    let existing = zyme_brush::load(out).ok().map(|brush| brush.manifest);
    // An existing bundle's preset stays: the shipped ones' `dynamics.json`.
    let preset = zyme_brush::load_preset(out).ok().flatten().unwrap_or_default();
    let name = match &existing {
        Some(manifest) => manifest.name.clone(),
        None => display_name(out),
    };
    let mut designer = Designer {
        recipe: recipe_read,
        renderer: Renderer::new()?,
        mask: Vec::new(),
        // Relative image files are found beside the recipe, as in a bundle.
        bundle: recipe.parent().map(Path::to_owned),
        opened_as: Some(name.clone()),
        derived_from: existing.and_then(|manifest| manifest.derived_from),
        library: Vec::new(),
        importer: Importer::none(),
        clean: Recipe::new(),
        preset,
        clean_preset: preset,
        trial: Trial::new(),
    };
    if let Some(warning) = designer.render().into_iter().next() {
        return Err(warning);
    }
    designer.save_to(&name, out)
}

/// The window goes, and with it the app.
fn close(app: &App) {
    if let Err(why) = app.hide() {
        eprintln!("zyme-brush-designer: couldn't close: {why}");
    }
}

/// "torn-edge.zb" → "Torn edge".
fn display_name(bundle: &Path) -> String {
    let stem = bundle.file_stem().map(|s| s.to_string_lossy().replace(['-', '_'], " ")).unwrap_or_default();
    let mut letters = stem.trim().chars();
    match letters.next() {
        Some(first) => first.to_uppercase().chain(letters).collect(),
        None => "Brush".to_owned(),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|arg| arg == "--render") {
        let [_, recipe, out] = args.as_slice() else {
            return Err("usage: zyme-brush-designer --render <recipe.json> <out.zb>".into());
        };
        let saved = render_headless(Path::new(recipe), Path::new(out))?;
        println!("{}", saved.display());
        return Ok(());
    }
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let renderer = Renderer::new()?;
    let app = App::new()?;
    // The theme, before the window shows and whenever Settings changes it
    // (`zyme_app::theme`).
    zyme_app::theme::follow(&app, |app, ground| app.global::<Theme>().set_ground(ground));
    // And the windows' transparency, the same way (`zyme_app::transparency`).
    zyme_app::transparency::follow(&app, |app, opacity| app.global::<Theme>().set_windows_opacity(opacity));
    // Joining adds the designer's entry in io.json at the defaults the first
    // time: an input, no output (a brush is saved into your brushes).
    let (importer, joined) = match zyme_io::Config::open() {
        Some(config) => Importer::join(&config),
        None => (Importer::none(), None),
    };
    let designer = Rc::new(RefCell::new(Designer {
        recipe: Recipe::new(),
        renderer,
        mask: Vec::new(),
        bundle: None,
        opened_as: None,
        derived_from: None,
        library: Vec::new(),
        importer,
        clean: Recipe::new(),
        preset: zyme_brush::Preset::default(),
        clean_preset: zyme_brush::Preset::default(),
        trial: Trial::new(),
    }));
    show(&app, &mut designer.borrow_mut(), true);
    if let Some(why) = joined {
        eprintln!("zyme-brush-designer: {why}");
        app.set_status(why.into());
    }
    let handles = Handles { app: app.as_weak(), designer: Rc::downgrade(&designer) };

    let h = handles.clone();
    app.on_param_changed(move |card, index, value| {
        h.apply(false, |_, d| cards::set_param(&mut d.recipe, at(card), at(index), value));
    });
    let h = handles.clone();
    app.on_select(move |card, choice, option| {
        h.apply(true, |_, d| cards::select(&mut d.recipe, at(card), at(choice), at(option)))
    });
    let h = handles.clone();
    app.on_reroll(move |card| h.apply(true, |_, d| cards::reroll(&mut d.recipe, at(card))));
    let h = handles.clone();
    app.on_remove(move |card| h.apply(true, |_, d| cards::remove(&mut d.recipe, at(card))));
    let h = handles.clone();
    app.on_shift(move |card, by| h.apply(true, |_, d| cards::shift(&mut d.recipe, at(card), by)));
    let h = handles.clone();
    app.on_choose_image(move |card| {
        let task = h.clone();
        // The picker runs while the window keeps drawing; the choice lands
        // back here on the event loop.
        let picked = slint::spawn_local(async move {
            // Files' picker: pulled pictures are files in its folders.
            let chosen = zyme_app::pick_file("Choose a picture", "pictures", &OPENS).await;
            if let Some(path) = chosen {
                task.apply(true, |_, d| cards::set_file(&mut d.recipe, at(card), &path));
            }
        });
        if let Err(why) = picked {
            h.apply(false, |app, _| app.set_status(why.to_string().into()));
        }
    });
    // A picture dropped on the window, from Files, the desktop or Z, is the
    // recipe's source, as the source card's picker would make it. Slint's Qt
    // backend brings drops from other programs (`core/drag-and-drop.md`).
    app.on_carries_files(|data| data.has_file_paths());
    let h = handles.clone();
    app.on_files_dropped(move |data| {
        let paths: Vec<PathBuf> =
            data.file_paths().map(|paths| paths.map(Path::to_owned).collect()).unwrap_or_default();
        h.apply(true, |app, d| match first_picture(paths) {
            Some(path) => cards::set_file(&mut d.recipe, 0, &path),
            None => app.set_status(format!("only pictures make a source: {}", OPENS.join(", ")).into()),
        });
    });
    // Import: a picture at random from the input folder is the source, as a
    // chosen one is, and the steps already on the stack stay.
    let h = handles.clone();
    app.on_import(move || {
        h.apply(true, |app, d| {
            let said = d.importer.import(&mut d.recipe);
            app.set_status(said.into());
        })
    });
    let h = handles.clone();
    app.on_add(move |kind| {
        h.apply(true, |_, d| {
            if let Some(op) = Op::new(&kind) {
                d.recipe.steps.push(op);
            }
        })
    });
    let h = handles.clone();
    app.on_new_brush(move || {
        h.apply(true, |app, d| {
            d.reset();
            app.set_brush_name(SharedString::new());
        })
    });
    let h = handles.clone();
    app.on_open(move |index| {
        h.apply(true, |app, d| {
            let Some(dir) = d.library.get(at(index)).cloned() else { return };
            match d.open(&dir) {
                Ok(name) => app.set_brush_name(name.into()),
                Err(why) => app.set_status(why.into()),
            }
        })
    });
    // No question: it goes to the trash, so a slip is restored from there.
    // An open brush deleted stays in the designer as unsaved work; saving
    // it puts it back.
    let h = handles.clone();
    app.on_delete(move |index| {
        h.apply(true, |app, d| {
            let Some(bundle) = d.library.get(at(index)) else { return };
            match trash_brush(bundle, zyme_brush::user_dir().as_deref()) {
                Ok(name) => app.set_status(format!("moved {name} to the trash").into()),
                Err(why) => app.set_status(why.into()),
            }
        })
    });
    let h = handles.clone();
    app.on_save(move || {
        h.apply(true, |app, d| {
            save_brush(app, d);
        })
    });

    // The Dynamics tab ([399]): a slider moved sets its own value of the
    // preset, seen on the next stroke; the mask isn't rendered again.
    let h = handles.clone();
    app.on_dynamic_changed(move |index, value| {
        h.with(|app, d| {
            dynamics::set(&mut d.preset, at(index), value);
            app.set_status(SharedString::new());
            app.set_changed(d.changed());
        })
    });
    // The test sheet: a press starts a stroke of the open mask at the test
    // size, in the window's own pixels, a move lays its dabs and the
    // release clears it.
    let h = handles.clone();
    app.on_sheet_pressed(move |x, y, width, height| {
        h.stroke(|app, d| {
            let scale = app.window().scale_factor();
            let mask = dynamics::Mask { width: d.recipe.width, height: d.recipe.height, data: &d.mask };
            let sheet = (pixels(width, scale), pixels(height, scale));
            d.trial.press(&mask, &d.preset, app.get_test_size() * scale, (x * scale, y * scale), sheet)
        })
    });
    let h = handles.clone();
    app.on_sheet_moved(move |x, y| {
        h.stroke(|app, d| {
            let scale = app.window().scale_factor();
            d.trial.sheet.to(x * scale, y * scale)
        })
    });
    let h = handles.clone();
    app.on_sheet_released(move || {
        h.stroke(|_, d| {
            d.trial.sheet.release();
            true
        })
    });

    // Closing with work unsaved (the stack, the preset or the name) asks
    // first, through `@zyme`'s close sheet; with nothing to save it closes.
    let weak = app.as_weak();
    app.window().on_close_requested(move || {
        let Some(app) = weak.upgrade().filter(App::get_unsaved) else {
            return slint::CloseRequestResponse::HideWindow;
        };
        app.set_closing_open(true);
        slint::CloseRequestResponse::KeepWindowShown
    });
    let h = handles;
    app.on_closing_save(move || {
        let mut saved = false;
        h.apply(true, |app, d| saved = save_brush(app, d));
        if saved {
            h.with(|app, _| close(app));
        }
    });
    let weak = app.as_weak();
    app.on_closing_discard(move || {
        if let Some(app) = weak.upgrade() {
            close(&app);
        }
    });

    app.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use recipe::{Mode, NoiseKind};

    /// Renders the window on Qt in each look ([354]), to compare Original with
    /// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
    /// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-brush-designer -- --ignored the_window_rendered_in_each_look`.
    #[test]
    #[ignore = "renders on Qt, by hand"]
    fn the_window_rendered_in_each_look() {
        if std::env::var("ZYME_LOOK_SHOT").is_err() {
            return;
        }
        zyme_app::init("zyme-brush-designer").expect("Qt");
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
        app.set_size_label("512 × 512".into());
        app.set_status("Opened Torn edge".into());
        app.set_brush_name("Torn edge".into());
        zyme_app::testing::render_each_look(&app, "brush-designer");
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("zyme-brush-designer-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("scratch dir");
        dir
    }

    /// Every step, an image source and a save → open round trip, on the real
    /// GPU path. Skipped where there's no adapter.
    #[test]
    fn renders_saves_and_reopens() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("roundtrip");
        let photo = dir.join("scan.png");
        image::GrayImage::from_fn(64, 32, |x, _| image::Luma([(x * 4) as u8])).save(&photo).expect("test image");

        let mut recipe = Recipe::new();
        recipe.source = Source::Noise { noise: NoiseKind::Value, scale: 32.0, octaves: 3, seed: 7, vignette: 0.4 };
        recipe.steps = ["levels", "threshold", "blur", "invert", "warp"].into_iter().filter_map(Op::new).collect();
        let image = Source::Image {
            file: photo.display().to_string(),
            vignette: 0.3,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        };
        recipe.steps.push(Op::Combine { mode: Mode::Max, source: image });

        let mut designer = Designer {
            recipe,
            renderer,
            mask: Vec::new(),
            bundle: None,
            opened_as: Some("ancestor".to_owned()),
            derived_from: None,
            library: Vec::new(),
            importer: Importer::none(),
            clean: Recipe::new(),
            preset: zyme_brush::Preset::default(),
            clean_preset: zyme_brush::Preset::default(),
            trial: Trial::new(),
        };
        assert!(designer.render().is_empty(), "no warnings");
        assert_eq!(designer.mask.len(), 512 * 512);
        assert!(designer.mask.iter().all(|v| (0.0..=1.0).contains(v)));
        let first = designer.mask.clone();
        assert!(first.iter().any(|&v| v != first[0]), "not a flat mask");

        let saved = designer.save("Torn Edge #2", &dir).expect("save");
        assert_eq!(saved, dir.join("torn-edge-2.zb"));
        assert!(saved.join("inputs/1.png").exists(), "image copied in");

        let mut reopened = Designer { bundle: None, opened_as: None, ..designer };
        assert_eq!(reopened.open(&saved).expect("open"), "Torn Edge #2");
        assert_eq!(reopened.derived_from.as_deref(), Some("ancestor"));
        assert!(reopened.render().is_empty(), "image found inside the bundle");
        assert_eq!(reopened.mask, first, "a recipe renders the same mask every time");

        let brush = zyme_brush::load(&saved).expect("load");
        assert_eq!((brush.mask.width, brush.mask.height), (512, 512));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// With a vignette, noise fades to black at the mask's corners.
    #[test]
    fn vignette_clears_the_corners() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let mut recipe = Recipe::new();
        recipe.source = Source::Noise { noise: NoiseKind::Perlin, scale: 16.0, octaves: 1, seed: 1, vignette: 0.5 };
        let mut designer = Designer {
            recipe,
            renderer,
            mask: Vec::new(),
            bundle: None,
            opened_as: None,
            derived_from: None,
            library: Vec::new(),
            importer: Importer::none(),
            clean: Recipe::new(),
            preset: zyme_brush::Preset::default(),
            clean_preset: zyme_brush::Preset::default(),
            trial: Trial::new(),
        };
        assert!(designer.render().is_empty());
        let (w, h) = (512, 512);
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1), (w / 2, 0), (0, h / 2)] {
            assert_eq!(designer.mask[y * w + x], 0.0, "edge at {x},{y}");
        }
        assert!(designer.mask[(h / 2) * w + w / 2] > 0.0, "the centre keeps the noise");
    }

    /// The starter set `brushes/`, which the package installs to
    /// `/usr/share/zyme/brushes`.
    fn shipped() -> Vec<PathBuf> {
        zyme_brush::bundles(&Path::new(env!("CARGO_MANIFEST_DIR")).join("brushes"))
    }

    /// Every shipped bundle loads, its manifest matches its mask, its
    /// recipe reads back at the same size, so it can be reopened here, and
    /// its preset is the plain defaults.
    #[test]
    fn shipped_brushes_load() {
        let bundles = shipped();
        assert_eq!(bundles.len(), 8, "the starter set");
        for bundle in bundles {
            let brush = zyme_brush::load(&bundle).unwrap_or_else(|e| panic!("{}: {e}", bundle.display()));
            let (manifest, mask) = (&brush.manifest, &brush.mask);
            assert_eq!((manifest.width, manifest.height), (mask.width, mask.height), "{}", bundle.display());
            assert_eq!(mask.data.len(), (mask.width * mask.height) as usize);
            assert!(mask.data.iter().any(|&v| v > 0), "{} isn't blank", manifest.name);
            let recipe: Recipe =
                serde_json::from_str(&fs::read_to_string(bundle.join(RECIPE)).expect("recipe")).expect("parses");
            assert_eq!((recipe.width, recipe.height), (manifest.width, manifest.height));
            // Each has a dynamics preset at the plain defaults ([398]),
            // so nothing changes until a brush is given its own.
            let preset = zyme_brush::load_preset(&bundle).unwrap_or_else(|e| panic!("{}: {e}", bundle.display()));
            assert_eq!(preset, Some(zyme_brush::Preset::default()), "{}", manifest.name);
        }
    }

    /// Re-rendering each shipped recipe headlessly gives its checked-in mask,
    /// within what another GPU's float rounding moves. Skipped with no adapter.
    #[test]
    fn shipped_masks_are_what_their_recipes_give() {
        if Renderer::new().is_err() {
            eprintln!("no GPU adapter; skipping");
            return;
        }
        let dir = scratch("shipped");
        for bundle in shipped() {
            let shipped = zyme_brush::load(&bundle).expect("load");
            let out = dir.join(bundle.file_name().expect("a name"));
            render_headless(&bundle.join(RECIPE), &out).expect("render");
            let rendered = zyme_brush::load(&out).expect("reload");
            assert_eq!(rendered.manifest.name, display_name(&bundle));
            assert_eq!(rendered.manifest, shipped.manifest);
            let off: f64 = shipped
                .mask
                .data
                .iter()
                .zip(&rendered.mask.data)
                .map(|(&a, &b)| f64::from(a.abs_diff(b)) / f64::from(u16::MAX))
                .sum::<f64>()
                / shipped.mask.data.len() as f64;
            assert!(off < 0.002, "{} is {off} off its recipe", shipped.manifest.name);
        }
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A shipped brush opens with its recipe, and changed and saved under a
    /// new name it lands in your folder as a brush of its own, derived from it.
    #[test]
    fn a_shipped_brush_saves_as_your_own() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let torn = Path::new(env!("CARGO_MANIFEST_DIR")).join("brushes/torn-edge.zb");
        let before = fs::read(torn.join("mask.png")).expect("shipped mask");
        let mut designer = Designer {
            recipe: Recipe::new(),
            renderer,
            mask: Vec::new(),
            bundle: None,
            opened_as: None,
            derived_from: None,
            library: Vec::new(),
            importer: Importer::none(),
            clean: Recipe::new(),
            preset: zyme_brush::Preset::default(),
            clean_preset: zyme_brush::Preset::default(),
            trial: Trial::new(),
        };
        assert_eq!(designer.open(&torn).expect("open"), "Torn edge");
        designer.recipe.steps.extend(Op::new("blur"));
        assert!(designer.render().is_empty());
        let yours = scratch("yours");
        let saved = designer.save("Torn Soft", &yours).expect("save");
        assert_eq!(saved, yours.join("torn-soft.zb"));
        let brush = zyme_brush::load(&saved).expect("load");
        assert_eq!(brush.manifest.derived_from.as_deref(), Some("Torn edge"));
        assert_eq!(fs::read(torn.join("mask.png")).expect("shipped mask"), before, "the shipped one is untouched");
        fs::remove_dir_all(&yours).expect("cleanup");
    }

    fn fresh(renderer: Renderer) -> Designer {
        Designer {
            recipe: Recipe::new(),
            renderer,
            mask: Vec::new(),
            bundle: None,
            opened_as: None,
            derived_from: None,
            library: Vec::new(),
            importer: Importer::none(),
            clean: Recipe::new(),
            preset: zyme_brush::Preset::default(),
            clean_preset: zyme_brush::Preset::default(),
            trial: Trial::new(),
        }
    }

    /// A "pulled picture": bright on the left half, dark on the right, with a
    /// mid-grey square at the top left.
    fn pulled_picture(path: &Path) {
        image::RgbImage::from_fn(300, 200, |x, y| {
            let v = if x < 50 && y < 50 {
                128
            } else if x < 150 {
                230
            } else {
                20
            };
            image::Rgb([v, v, v])
        })
        .save(path)
        .expect("test picture");
    }

    /// A recipe from before placement reads with the picture unscaled and
    /// centred, so it renders as it did.
    #[test]
    fn an_old_image_recipe_reads_unplaced() {
        let json = r#"{"recipe":1,"width":512,"height":512,"source":{"kind":"image","file":"inputs/0.png","vignette":0.4},"steps":[]}"#;
        let recipe: Recipe = serde_json::from_str(json).expect("parses");
        let Source::Image { scale, offset_x, offset_y, vignette, .. } = recipe.source else { panic!("an image") };
        assert_eq!((scale, offset_x, offset_y, vignette), (1.0, 0.0, 0.0, 0.4));
    }

    /// A picture chosen or dropped on an empty stack comes in thresholded,
    /// replacing a shape or noise source; on a stack with steps, nothing is
    /// added.
    #[test]
    fn a_new_picture_comes_in_as_a_cutout() {
        let mut recipe = Recipe::new();
        assert!(matches!(recipe.source, Source::Shape { .. }));
        cards::set_file(&mut recipe, 0, Path::new("/pictures/pulled.jpg"));
        let Source::Image { ref file, scale, .. } = recipe.source else { panic!("the picture is the source") };
        assert_eq!((file.as_str(), scale), ("/pictures/pulled.jpg", 1.0));
        assert!(matches!(recipe.steps.as_slice(), [Op::Threshold { level: 0.5, .. }]));

        cards::set_param(&mut recipe, 0, 0, 2.0);
        recipe.steps.extend(Op::new("blur"));
        cards::set_file(&mut recipe, 0, Path::new("/pictures/other.png"));
        let Source::Image { scale, .. } = recipe.source else { panic!("an image") };
        assert_eq!(scale, 1.0, "a new picture comes in unframed");
        assert_eq!(recipe.steps.len(), 2, "nothing added to a stack with steps");
    }

    #[test]
    fn only_pictures_are_taken_from_a_drop() {
        let dropped = ["notes.txt", "scan.TIFF", "pulled.JPG", "b.png"].map(PathBuf::from);
        assert_eq!(first_picture(dropped), Some(PathBuf::from("pulled.JPG")));
        assert_eq!(first_picture([PathBuf::from("notes.txt")]), None);
    }

    /// The Done-when path, headless: a pulled picture as the source shows
    /// thresholded, framing it changes the mask, and it saves into the
    /// bundle, which reopens with its picture after the original is gone.
    #[test]
    fn a_pulled_picture_frames_saves_and_outlives_its_file() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("pulled");
        let photo = dir.join("pulled-0412.png");
        pulled_picture(&photo);
        let mut designer = fresh(renderer);
        cards::set_file(&mut designer.recipe, 0, &photo);
        cards::set_param(&mut designer.recipe, 0, 3, 0.0); // no vignette, to read the edges
        assert!(designer.render().is_empty(), "no warnings");
        assert!(designer.mask.iter().all(|&v| v < 0.01 || v > 0.99), "a black and white cutout");
        let at = |mask: &[f32], x: usize, y: usize| mask[y * 512 + x];
        // Covered: the picture is 300 × 200 placed 768 × 512, cropped about
        // its centre; its bright half ends at the mask's middle.
        assert!(at(&designer.mask, 100, 256) > 0.99 && at(&designer.mask, 400, 256) < 0.01);
        let covered = designer.mask.clone();

        // Half as large: a black border above and below, its aspect kept.
        cards::set_param(&mut designer.recipe, 0, 0, 0.5);
        assert!(designer.render().is_empty());
        assert!(at(&designer.mask, 200, 40) < 0.01, "black where the picture doesn't reach");
        assert!(at(&designer.mask, 200, 256) > 0.99);

        // Framed: twice as large and moved right and down a quarter of itself.
        cards::set_param(&mut designer.recipe, 0, 0, 2.0);
        cards::set_param(&mut designer.recipe, 0, 1, 0.25);
        cards::set_param(&mut designer.recipe, 0, 2, 0.25);
        assert!(designer.render().is_empty());
        assert_ne!(designer.mask, covered, "framing moves the picture");
        let framed = designer.mask.clone();

        let saved = designer.save("Pulled", &dir).expect("save");
        assert!(saved.join("inputs/0.png").exists(), "the picture copied in");
        fs::remove_file(&photo).expect("the original goes");
        let brush = zyme_brush::load(&saved).expect("load");
        assert_eq!(brush.manifest.derived_from.as_deref(), Some("pulled-0412.png"));

        let Designer { renderer, .. } = designer;
        let mut reopened = fresh(renderer);
        assert_eq!(reopened.open(&saved).expect("open"), "Pulled");
        assert!(reopened.render().is_empty(), "its picture is inside the bundle");
        assert_eq!(reopened.mask, framed, "it opens framed as it was saved");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// At scale 1 and no offset a picture fills and crops as before placement.
    #[test]
    fn unplaced_is_the_old_fill() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("unplaced");
        let photo = dir.join("p.png");
        pulled_picture(&photo);
        let mut designer = fresh(renderer);
        designer.recipe.source = Source::Image {
            file: photo.display().to_string(),
            vignette: 0.0,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        };
        assert!(designer.render().is_empty());
        let old = image::open(&photo)
            .expect("read")
            .resize_to_fill(512, 512, image::imageops::FilterType::Triangle)
            .to_luma32f()
            .into_raw();
        assert_eq!(designer.mask, old);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A `.zyme` piece is a picture too: read flattened, saved in as a PNG.
    #[test]
    fn a_piece_goes_in_flattened() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("piece");
        let piece = dir.join("collage.zyme");
        let mut doc = zyme_format::Document::new(64, 64);
        let white = image::RgbaImage::from_pixel(64, 64, image::Rgba([255, 255, 255, 255]));
        doc.layers.push(zyme_format::Layer::new("white", white));
        zyme_format::save(&piece, &mut doc).expect("piece");
        let mut designer = fresh(renderer);
        cards::set_file(&mut designer.recipe, 0, &piece);
        assert!(designer.render().is_empty());
        assert!(designer.mask[256 * 512 + 256] > 0.99);
        let saved = designer.save("Collage", &dir).expect("save");
        assert!(saved.join("inputs/0.png").is_file());
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// The data folders the delete tests use: a scratch `XDG_DATA_HOME` (your
    /// brushes and the trash) and `XDG_DATA_DIRS` (the shipped brushes), set
    /// once for the whole test process before anything is listed or trashed,
    /// so the real brushes, the real trash and `/usr/share` are never
    /// touched. It's under the temp folder, as the bundles trashed are, so
    /// the `trash` crate puts them in this trash, not a per-disk one.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn scratch_data() -> &'static Path {
        static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        DATA.get_or_init(|| {
            let data = std::env::temp_dir().join(format!("zyme-brush-designer-data-{}", std::process::id()));
            let _ = fs::remove_dir_all(&data);
            fs::create_dir_all(&data).expect("scratch data");
            // SAFETY: set once, before any test reads them, and only ever to
            // these values; nothing else in these tests reads the variables.
            unsafe {
                std::env::set_var("XDG_DATA_HOME", &data);
                std::env::set_var("XDG_DATA_DIRS", data.join("system"));
            }
            data
        })
    }

    /// A small bundle named `name` in `dir`, as `zyme_brush::save` writes it.
    #[cfg(all(unix, not(target_os = "macos")))]
    fn small_brush(dir: &Path, name: &str) -> PathBuf {
        let bundle = dir.join(format!("{}.{}", file_stem(name), zyme_brush::EXTENSION));
        let brush = zyme_brush::Brush {
            manifest: zyme_brush::Manifest {
                zyme_brush: zyme_brush::VERSION,
                name: name.to_owned(),
                width: 4,
                height: 4,
                derived_from: None,
            },
            mask: zyme_brush::Mask { width: 4, height: 4, data: vec![u16::MAX; 16] },
        };
        zyme_brush::save(&bundle, &brush).expect("bundle");
        bundle
    }

    /// The Done-when path: a brush of yours goes to the trash and is gone
    /// from the library (and so from Z's Brushes menu, which lists the same);
    /// yours hiding a shipped one lets it show again; a shipped one stays.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn yours_go_to_the_trash_and_shipped_ones_stay() {
        let data = scratch_data();
        let yours = zyme_brush::user_dir().expect("your brushes");
        assert!(yours.starts_with(data), "the scratch folder, never the real one");
        let shipped = small_brush(&data.join("system/zyme/brushes"), "Soft round");
        let hiding = small_brush(&yours, "Soft round");
        let torn = small_brush(&yours, "Torn Soft");
        assert_eq!(zyme_brush::list(), [hiding.clone(), torn.clone()]);
        assert!(is_yours(&torn, Some(&yours)) && !is_yours(&shipped, Some(&yours)));

        assert_eq!(trash_brush(&torn, Some(&yours)), Ok("Torn Soft".to_owned()));
        assert!(!torn.exists());
        assert!(data.join("Trash/files/torn-soft.zb/mask.png").is_file(), "in the trash, whole");
        let trashed = zyme_filing::ops::trashed().expect("the trash");
        assert!(trashed.iter().any(|item| item.original_parent == yours && item.name == "torn-soft.zb"));
        assert_eq!(zyme_brush::list(), std::slice::from_ref(&hiding));

        assert_eq!(trash_brush(&hiding, Some(&yours)), Ok("Soft round".to_owned()));
        assert_eq!(zyme_brush::list(), std::slice::from_ref(&shipped), "the shipped one shows again");

        let refused = trash_brush(&shipped, Some(&yours)).expect_err("a shipped brush");
        assert_eq!(refused, "Soft round came with Zyme OS, so it can't be deleted");
        assert!(shipped.join("mask.png").is_file(), "the shipped one stays");
        assert_eq!(zyme_brush::list(), [shipped]);
    }

    /// An open brush deleted stays as unsaved work: it renders on, its
    /// pictures held as read, and saving it puts it back with them.
    #[cfg(all(unix, not(target_os = "macos")))]
    #[test]
    fn an_open_brush_deleted_stays_as_unsaved_work() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        scratch_data();
        let dir = scratch("deleted-open");
        let photo = dir.join("pulled.png");
        pulled_picture(&photo);
        let mut designer = fresh(renderer);
        cards::set_file(&mut designer.recipe, 0, &photo);
        assert!(designer.render().is_empty());
        let yours = dir.join("yours");
        let saved = designer.save("Pulled", &yours).expect("save");
        // The window re-renders after a save, reading the bundle's copy.
        assert!(designer.render().is_empty());
        let mask = designer.mask.clone();

        assert_eq!(trash_brush(&saved, Some(&yours)), Ok("Pulled".to_owned()));
        assert!(!saved.exists());
        assert!(designer.render().is_empty(), "its picture is still held");
        assert_eq!(designer.mask, mask);
        let again = designer.save("Pulled", &yours).expect("saved again");
        assert_eq!(again, saved);
        assert!(saved.join("inputs/0.png").is_file(), "its picture saved back in");
        let Designer { renderer, .. } = designer;
        let mut reopened = fresh(renderer);
        reopened.open(&saved).expect("open");
        assert!(reopened.render().is_empty());
        assert_eq!(reopened.mask, mask);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    #[test]
    fn display_names() {
        assert_eq!(display_name(Path::new("brushes/torn-edge.zb")), "Torn edge");
        assert_eq!(display_name(Path::new("streak.zb")), "Streak");
    }

    #[test]
    fn stems() {
        assert_eq!(file_stem("Torn Edge #2"), "torn-edge-2");
        assert_eq!(file_stem("  ?? "), "brush");
    }

    /// The window stops at its minimum size and nothing is cut off there
    /// (`core/app-feel.md` §3.15): a new brush, then every kind of step on
    /// an image source with more brushes than the list holds.
    #[test]
    fn nothing_is_cut_off_at_the_minimum_size() {
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let mut recipe = Recipe::new();
        app.set_cards(ModelRc::new(VecModel::from(cards::cards(&recipe))));
        app.set_size_label("512 × 512".into());
        zyme_app::testing::assert_fits_at_minimum(&app);

        recipe.source = Source::Image {
            file: "/a folder with a long name/a picture with a very long name that runs on.png".into(),
            vignette: 0.3,
            scale: 1.0,
            offset_x: 0.0,
            offset_y: 0.0,
        };
        recipe.steps =
            ["levels", "threshold", "blur", "invert", "warp", "combine"].into_iter().filter_map(Op::new).collect();
        app.set_cards(ModelRc::new(VecModel::from(cards::cards(&recipe))));
        let rows: Vec<BrushRow> = (0..40)
            .map(|index| BrushRow {
                name: format!("a brush with a very long name that runs past its row {index}").into(),
                yours: index % 2 == 0,
            })
            .collect();
        app.set_brushes(ModelRc::new(VecModel::from(rows)));
        app.set_current(3);
        app.set_brush_name("a brush with a very long name that runs past the field it is typed in".into());
        app.set_status("Couldn't read a picture with a very long name that runs on and on past the mask".into());
        zyme_app::testing::assert_fits_at_minimum(&app);
        app.set_brushes(ModelRc::default());
        zyme_app::testing::assert_fits_at_minimum(&app);
        // The Dynamics tab ([399]) at the same minimum: the window doesn't
        // change size with the tab.
        let minimum = zyme_app::testing::minimum_size(&app);
        app.set_tab(1);
        assert_eq!(zyme_app::testing::minimum_size(&app), minimum, "the same minimum on either tab");
        zyme_app::testing::assert_fits_at_minimum(&app);
    }

    /// The STACK panel fits its width ([384]): the panel is its 380px, and
    /// every step's card, the ADD A STEP rows and all they hold are placed
    /// inside it, with every kind of source and step, in both looks, so the
    /// stack never scrolls sideways. A row that needs more than the panel
    /// either widens it or runs past its right edge, and fails here.
    #[test]
    fn the_stack_panel_fits_its_width() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        let steps = || ["levels", "threshold", "blur", "invert", "warp", "combine"].into_iter().filter_map(Op::new);
        let image =
            |file: &str| Source::Image { file: file.into(), vignette: 0.3, scale: 1.0, offset_x: 0.0, offset_y: 0.0 };
        let long = "/a folder/a picture with a very long name that runs on and on past its card.png";
        let recipes = [
            ("an image source, no file yet", image(""), Source::noise()),
            ("an image source with a long name", image(long), Source::noise()),
            ("a noise source", Source::noise(), image(long)),
            ("a shape source", Source::shape(), Source::shape()),
        ];
        for look in [zyme_app::look::Look::Original, zyme_app::look::Look::TightBevel] {
            zyme_app::look::show(&app, look);
            for (case, source, combined) in &recipes {
                let mut recipe = Recipe::new();
                recipe.source = source.clone();
                recipe.steps = steps().collect();
                // A combine step of each source kind: its card carries its
                // source's choices and, for an image, its file row.
                recipe.steps.push(Op::Combine { mode: Mode::Screen, source: combined.clone() });
                app.set_cards(ModelRc::new(VecModel::from(cards::cards(&recipe))));
                // A window tall enough to show the whole stack, where every card is
                // walked, and at its minimum, where the panel keeps its width (and
                // only the cards the short stack shows are walked).
                for (size, cards_walked) in
                    [(slint::LogicalSize::new(1180.0, 4000.0), 300), (zyme_app::testing::minimum_size(&app), 0)]
                {
                    app.window().set_size(size);
                    let panel = ElementHandle::find_by_element_id(&app, "App::recipe").next().expect("the panel");
                    let left = panel.absolute_position().x;
                    let right = left + panel.size().width;
                    // The column widens rather than cut a row off; it
                    // shouldn't have to.
                    assert_eq!(panel.size().width, 380.0, "{look:?}, {case}, at {size:?}: the panel's width");
                    let mut seen = 0;
                    for element in panel.query_descendants().find_all() {
                        let x = element.absolute_position().x;
                        let width = element.size().width;
                        seen += 1;
                        assert!(
                            x >= left - 0.5 && x + width <= right + 0.5,
                            "{look:?}, {case}, at {size:?}: {} ({}) runs from {x} to {}, past the panel's {left}..{right}",
                            element.id().unwrap_or_default(),
                            element.type_name().unwrap_or_default(),
                            x + width,
                        );
                    }
                    assert!(seen > cards_walked, "{look:?}, {case}, at {size:?}: the cards walked ({seen} elements)");
                }
            }
        }
    }

    /// The status rail ([337]) says the brush's name, its steps and its
    /// size, with saved or unsaved on the right; what the last thing done
    /// said takes their place.
    #[test]
    fn the_status_rail_says_the_brush_steps_and_size() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
        zyme_app::title_bar::show(&app, true);
        app.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
        let shows = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0)
        };
        app.set_size_label("512 × 512".into());
        assert!(shows("UNTITLED · 0 STEPS · 512 × 512"), "a new brush");
        assert!(!shows("SAVED") && !shows("UNSAVED"), "nothing to save yet");

        app.set_steps(1);
        app.set_changed(true);
        assert!(shows("UNTITLED · 1 STEP · 512 × 512"));
        assert!(shows("UNSAVED"));

        app.set_brush_name("Torn edge".into());
        app.set_saved_name("Torn edge".into());
        app.set_changed(false);
        assert!(shows("TORN EDGE · 1 STEP · 512 × 512"));
        assert!(shows("SAVED") && !shows("UNSAVED"));
        app.set_brush_name("Torn soft".into());
        assert!(shows("UNSAVED"), "a new name not yet saved");

        app.set_status("saved /home/user/brushes/torn-soft.zb".into());
        assert!(shows("SAVED /HOME/USER/BRUSHES/TORN-SOFT.ZB"));
        assert!(!shows("TORN SOFT · 1 STEP · 512 × 512"), "in their place");
    }

    /// Under Original ([354]) there is no rail: the status and the size
    /// are on the line under the mask, as they always were, and follow a
    /// change of look at once.
    #[test]
    fn under_original_the_status_line_says_what_the_rail_would() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        app.window().set_size(slint::LogicalSize::new(1180.0, 760.0));
        let shows = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0)
        };
        app.set_size_label("512 × 512".into());
        app.set_status("saved /home/user/brushes/torn-soft.zb".into());
        assert!(shows("saved /home/user/brushes/torn-soft.zb") && shows("512 × 512"), "the line, as written");
        assert!(!shows("SAVED /HOME/USER/BRUSHES/TORN-SOFT.ZB"), "no rail");
        zyme_app::title_bar::show(&app, true);
        zyme_app::look::show(&app, zyme_app::look::Look::TightBevel);
        assert!(shows("SAVED /HOME/USER/BRUSHES/TORN-SOFT.ZB"), "Tight bevel: on the rail");
        assert!(!shows("512 × 512"), "and the line gone");
        zyme_app::look::show(&app, zyme_app::look::Look::Original);
        assert!(shows("512 × 512"), "back");
    }

    /// Changed is the recipe since it was started, opened or saved, or
    /// its bundle gone from under it.
    #[test]
    fn a_brush_is_changed_until_saved() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let mut designer = fresh(renderer);
        designer.reset();
        assert!(!designer.changed(), "a new brush, untouched");
        designer.recipe.steps.extend(Op::new("blur"));
        assert!(designer.changed());
        assert!(designer.render().is_empty());
        let dir = scratch("changed");
        let saved = designer.save("Changed", &dir).expect("save");
        assert!(!designer.changed(), "saved");
        fs::remove_dir_all(&saved).expect("deleted while open");
        assert!(designer.changed(), "deleted while open: unsaved work");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A preset off the sliders' grid, and every dynamic set.
    const GRIT: zyme_brush::Preset = zyme_brush::Preset {
        spacing: 0.333,
        flow: 0.4,
        angle: 45.0,
        angle_jitter: 1.0,
        follow: true,
        size_jitter: 0.5,
        scatter: 2.5,
        flow_jitter: 0.25,
    };

    /// The Done-when path for the preset ([399]): set on the tab, it's
    /// saved into the `.zb` with the mask, read back as written on open,
    /// and is what Z's list reads for that brush (`zyme_canvas::tips`). A
    /// slider moved is a change until saved; a value only shown rounded is
    /// none.
    #[test]
    fn the_preset_round_trips_through_the_zb() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("preset");
        let mut designer = fresh(renderer);
        assert_eq!(designer.preset, zyme_brush::Preset::default(), "a new brush has the defaults");
        designer.preset = GRIT;
        assert!(designer.changed(), "a preset set is unsaved work");
        assert!(designer.render().is_empty());
        let saved = designer.save("Grit", &dir).expect("save");
        assert!(!designer.changed());
        assert_eq!(zyme_brush::load_preset(&saved).expect("read"), Some(GRIT), "written as set");
        let found = zyme_canvas::tips::read(std::slice::from_ref(&saved));
        assert_eq!(found.iter().map(|found| found.preset).collect::<Vec<_>>(), [GRIT], "what Z reads");

        let Designer { renderer, .. } = designer;
        let mut reopened = fresh(renderer);
        reopened.open(&saved).expect("open");
        assert_eq!(reopened.preset, GRIT, "read back as written, 0.333 and all");
        assert!(!reopened.changed(), "shown rounded is no change");
        dynamics::set(&mut reopened.preset, dynamics::SPACING, 33.0);
        assert!(!reopened.changed(), "set to the 33 it shows");
        dynamics::set(&mut reopened.preset, dynamics::FLOW, 55.0);
        assert!(reopened.changed(), "moved");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// [398]'s gap closed: a save builds a fresh bundle and swaps it in,
    /// and an opened brush's preset goes into it, untouched by a change to
    /// the stack. A brush with no preset opens at the defaults and saves
    /// them, so a brush saved here always carries one.
    #[test]
    fn an_opened_brushes_preset_survives_a_save() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let dir = scratch("survives");
        let mut designer = fresh(renderer);
        assert!(designer.render().is_empty());
        let saved = designer.save("Kept", &dir).expect("save");
        zyme_brush::save_preset(&saved, &GRIT).expect("a preset set elsewhere");

        let Designer { renderer, .. } = designer;
        let mut opened = fresh(renderer);
        opened.open(&saved).expect("open");
        opened.recipe.steps.extend(Op::new("blur"));
        assert!(opened.render().is_empty());
        opened.save("Kept", &dir).expect("saved again");
        assert_eq!(zyme_brush::load_preset(&saved).expect("read"), Some(GRIT), "the preset survives the swap");
        let renamed = opened.save("Kept too", &dir).expect("saved as");
        assert_eq!(zyme_brush::load_preset(&renamed).expect("read"), Some(GRIT), "and goes with a new name");

        zyme_brush::remove_preset(&saved).expect("no preset");
        let Designer { renderer, .. } = opened;
        let mut bare = fresh(renderer);
        bare.preset = GRIT;
        bare.open(&saved).expect("open");
        assert_eq!(bare.preset, zyme_brush::Preset::default(), "no preset: the defaults");
        assert!(bare.render().is_empty());
        bare.save("Kept", &dir).expect("save");
        assert_eq!(zyme_brush::load_preset(&saved).expect("read"), Some(zyme_brush::Preset::default()));
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A stroke on the test sheet lays the open mask, at the test size, by
    /// the preset; a changed slider is seen on the next stroke, and the
    /// release clears it.
    #[test]
    fn a_stroke_on_the_sheet_lays_the_brush() {
        let Ok(renderer) = Renderer::new() else {
            eprintln!("no GPU adapter; skipping");
            return;
        };
        let mut designer = fresh(renderer);
        assert!(designer.render().is_empty());
        let covered = |d: &mut Designer, preset: &zyme_brush::Preset| {
            let mask = dynamics::Mask { width: d.recipe.width, height: d.recipe.height, data: &d.mask };
            assert!(d.trial.press(&mask, preset, 40.0, (40.0, 100.0), (400, 200)));
            for x in [120.0, 200.0, 280.0, 360.0] {
                d.trial.sheet.to(x, 100.0);
            }
            let cover = d.trial.sheet.cover();
            let along = cover[100 * 400 + 200];
            let total: f32 = cover.iter().sum();
            d.trial.sheet.release();
            assert!(d.trial.sheet.cover().iter().all(|&c| c == 0.0), "the release clears it");
            (along, total)
        };
        let (along, plain) = covered(&mut designer, &zyme_brush::Preset::default());
        assert!(along > 0.9, "the round shape's middle, laid white: {along}");
        let (_, thin) = covered(&mut designer, &zyme_brush::Preset { flow: 0.2, spacing: 1.0, ..Default::default() });
        assert!(thin < plain / 2.0, "a lower flow and wider spacing lay less: {thin} against {plain}");
    }

    /// The Dynamics tab ([399]): the test sheet fills the middle, and the
    /// panel keeps the stack's 380px with all its controls inside it, in
    /// both looks, tall and at the minimum.
    #[test]
    fn the_dynamics_tab_fits_its_width() {
        use i_slint_backend_testing::ElementHandle;
        i_slint_backend_testing::init_no_event_loop();
        let app = App::new().expect("window");
        app.set_tab(1);
        for look in [zyme_app::look::Look::Original, zyme_app::look::Look::TightBevel] {
            zyme_app::look::show(&app, look);
            for size in [slint::LogicalSize::new(1180.0, 1400.0), zyme_app::testing::minimum_size(&app)] {
                app.window().set_size(size);
                let sheet = ElementHandle::find_by_element_id(&app, "App::test-sheet").next().expect("the sheet");
                assert!(sheet.size().width >= 160.0 && sheet.size().height >= 160.0, "{look:?}: {:?}", sheet.size());
                let panel = ElementHandle::find_by_element_id(&app, "App::recipe").next().expect("the panel");
                assert_eq!(panel.size().width, 380.0, "{look:?}, at {size:?}: the panel's width");
                let (left, right) = (panel.absolute_position().x, panel.absolute_position().x + panel.size().width);
                assert!(sheet.absolute_position().x + sheet.size().width <= left, "the sheet beside the panel");
                for element in panel.query_descendants().find_all() {
                    let (x, width) = (element.absolute_position().x, element.size().width);
                    assert!(
                        x >= left - 0.5 && x + width <= right + 0.5,
                        "{look:?}, at {size:?}: {} ({}) runs from {x} to {}, past the panel's {left}..{right}",
                        element.id().unwrap_or_default(),
                        element.type_name().unwrap_or_default(),
                        x + width,
                    );
                }
            }
            let shows = |label: &str| {
                ElementHandle::find_by_accessible_label(&app, label).any(|element| element.size().width > 0.0)
            };
            app.window().set_size(slint::LogicalSize::new(1180.0, 1400.0));
            for label in ["Mask", "Dynamics", "Spacing", "Angle jitter", "Follow stroke", "TEST SHEET"] {
                assert!(shows(label), "{look:?}: {label}");
            }
            assert!(!shows("STACK"), "the stack is the other tab's");
        }
    }
}
