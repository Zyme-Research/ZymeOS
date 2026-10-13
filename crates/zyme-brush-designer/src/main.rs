//! Brush Designer: builds brush masks from noise, image and shape sources
//! through a stack of operations, and saves them as `.zbrush` bundles
//! (`core/brush-format.md`). What a brush does when used is up to each app.

mod cards;
mod recipe;
mod render;

use std::cell::RefCell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::{Rc, Weak};

use slint::{ModelRc, Rgb8Pixel, SharedPixelBuffer, SharedString, VecModel};

use recipe::{Op, Recipe, Source};
use render::Renderer;

slint::include_modules!();

const RECIPE: &str = "recipe.json";
const INPUTS: &str = "inputs";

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
}

impl Designer {
    fn render(&mut self) -> Vec<String> {
        let render = self.renderer.render(&self.recipe, self.bundle.as_deref());
        self.mask = render.mask;
        render.warnings
    }

    fn reset(&mut self) {
        self.recipe = Recipe::new();
        self.bundle = None;
        self.opened_as = None;
        self.derived_from = None;
    }

    fn open(&mut self, dir: &Path) -> Result<String, String> {
        let brush = zyme_brush::load(dir).map_err(|e| e.to_string())?;
        let recipe = fs::read_to_string(dir.join(RECIPE))
            .map_err(|_| format!("{} has no recipe, so it can't be edited here", brush.manifest.name))?;
        self.recipe = serde_json::from_str(&recipe).map_err(|e| format!("recipe: {e}"))?;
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
        let target = brushes.join(format!("{}.{}", file_stem(name), zyme_brush::EXTENSION));
        let staging = target.with_extension("zbrush-saving");
        if staging.exists() {
            fs::remove_dir_all(&staging).map_err(|e| e.to_string())?;
        }
        fs::create_dir_all(staging.join(INPUTS)).map_err(|e| e.to_string())?;

        // Image sources are copied into the bundle, so it travels whole.
        let mut recipe = self.recipe.clone();
        for (index, source) in sources_mut(&mut recipe).enumerate() {
            let Source::Image { file, .. } = source else { continue };
            if file.is_empty() {
                continue;
            }
            let from = match &self.bundle {
                Some(dir) if Path::new(file.as_str()).is_relative() => dir.join(file.as_str()),
                _ => PathBuf::from(file.as_str()),
            };
            let extension = from.extension().and_then(|e| e.to_str()).unwrap_or("img");
            let inside = format!("{INPUTS}/{index}.{extension}");
            fs::copy(&from, staging.join(&inside)).map_err(|e| format!("can't copy {}: {e}", from.display()))?;
            *file = inside;
        }
        let json = serde_json::to_string_pretty(&recipe).map_err(|e| e.to_string())?;
        fs::write(staging.join(RECIPE), json + "\n").map_err(|e| e.to_string())?;

        let derived_from = match &self.opened_as {
            Some(opened) if opened != name => Some(opened.clone()),
            _ => self.derived_from.clone(),
        };
        let brush = zyme_brush::Brush {
            manifest: zyme_brush::Manifest {
                zyme_brush: zyme_brush::VERSION,
                name: name.to_owned(),
                width: recipe.width,
                height: recipe.height,
                derived_from: derived_from.clone(),
            },
            mask: zyme_brush::Mask {
                width: recipe.width,
                height: recipe.height,
                data: self.mask.iter().map(|v| (v.clamp(0.0, 1.0) * f32::from(u16::MAX)).round() as u16).collect(),
            },
        };
        zyme_brush::save(&staging, &brush).map_err(|e| e.to_string())?;

        let old = target.with_extension("zbrush-old");
        if target.exists() {
            fs::rename(&target, &old).map_err(|e| e.to_string())?;
        }
        fs::rename(&staging, &target).map_err(|e| e.to_string())?;
        if old.exists() {
            fs::remove_dir_all(&old).map_err(|e| e.to_string())?;
        }

        self.recipe = recipe;
        self.bundle = Some(target.clone());
        self.opened_as = Some(name.to_owned());
        self.derived_from = derived_from;
        Ok(target)
    }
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

/// Pushes everything to the window: cards, library and the mask.
fn show(app: &App, designer: &mut Designer, structure: bool) {
    let warnings = designer.render();
    let recipe = &designer.recipe;
    app.set_mask(preview(&designer.mask, recipe.width, recipe.height));
    app.set_size_label(format!("{} × {}", recipe.width, recipe.height).into());
    if let Some(warning) = warnings.into_iter().next() {
        app.set_status(warning.into());
    }
    if structure {
        app.set_cards(ModelRc::new(VecModel::from(cards::cards(&designer.recipe))));
        designer.library = zyme_brush::list();
        let names: Vec<SharedString> = designer
            .library
            .iter()
            .map(|path| path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default().into())
            .collect();
        let current = designer
            .bundle
            .as_ref()
            .and_then(|bundle| designer.library.iter().position(|path| path == bundle))
            .map_or(-1, |index| index as i32);
        app.set_brushes(ModelRc::new(VecModel::from(names)));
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
        let (Some(app), Some(designer)) = (self.app.upgrade(), self.designer.upgrade()) else { return };
        let mut designer = designer.borrow_mut();
        app.set_status(SharedString::new());
        change(&app, &mut designer);
        show(&app, &mut designer, structure);
    }
}

/// Slint passes indices as i32; a negative one matches nothing.
fn at(index: i32) -> usize {
    usize::try_from(index).unwrap_or(usize::MAX)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    zyme_app::init(env!("CARGO_PKG_NAME"))?;
    let renderer = Renderer::new()?;
    let app = App::new()?;
    let designer = Rc::new(RefCell::new(Designer {
        recipe: Recipe::new(),
        renderer,
        mask: Vec::new(),
        bundle: None,
        opened_as: None,
        derived_from: None,
        library: Vec::new(),
    }));
    show(&app, &mut designer.borrow_mut(), true);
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
            let chosen = zyme_app::pick_file("Choose an image", "Images", &["png", "jpg", "jpeg"]).await;
            task.apply(true, |app, d| match chosen {
                Some(path) => cards::set_file(&mut d.recipe, at(card), &path),
                None => app.set_status("No image chosen. (Zyme's own file browser isn't built yet.)".into()),
            });
        });
        if let Err(why) = picked {
            h.apply(false, |app, _| app.set_status(why.to_string().into()));
        }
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
    let h = handles;
    app.on_save(move || {
        h.apply(true, |app, d| match zyme_brush::user_dir() {
            None => app.set_status("no home directory to save into".into()),
            Some(brushes) => match d.save(&app.get_brush_name(), &brushes) {
                Ok(path) => app.set_status(format!("saved {}", path.display()).into()),
                Err(why) => app.set_status(why.into()),
            },
        })
    });

    app.run()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use recipe::{Mode, NoiseKind};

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
        let image = Source::Image { file: photo.display().to_string(), vignette: 0.3 };
        recipe.steps.push(Op::Combine { mode: Mode::Max, source: image });

        let mut designer = Designer {
            recipe,
            renderer,
            mask: Vec::new(),
            bundle: None,
            opened_as: Some("ancestor".to_owned()),
            derived_from: None,
            library: Vec::new(),
        };
        assert!(designer.render().is_empty(), "no warnings");
        assert_eq!(designer.mask.len(), 512 * 512);
        assert!(designer.mask.iter().all(|v| (0.0..=1.0).contains(v)));
        let first = designer.mask.clone();
        assert!(first.iter().any(|&v| v != first[0]), "not a flat mask");

        let saved = designer.save("Torn Edge #2", &dir).expect("save");
        assert_eq!(saved, dir.join("torn-edge-2.zbrush"));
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
        };
        assert!(designer.render().is_empty());
        let (w, h) = (512, 512);
        for (x, y) in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1), (w / 2, 0), (0, h / 2)] {
            assert_eq!(designer.mask[y * w + x], 0.0, "edge at {x},{y}");
        }
        assert!(designer.mask[(h / 2) * w + w / 2] > 0.0, "the centre keeps the noise");
    }

    #[test]
    fn stems() {
        assert_eq!(file_stem("Torn Edge #2"), "torn-edge-2");
        assert_eq!(file_stem("  ?? "), "brush");
    }
}
