//! Import (`I`, or the image card's **random picture**): a picture drawn at
//! random from the designer's input folder (`zyme_io::Draw`, as Shotgun's
//! Import does) lands as the source exactly as a chosen or dropped one does,
//! so the rest of the stack is kept and pressing it again runs another
//! picture through the same steps.

use std::path::{Path, PathBuf};

use zyme_io::{AppIo, Config, Draw, Folders};

use crate::cards;
use crate::recipe::Recipe;

/// The designer's slug in `io.json`.
pub const SLUG: &str = "brush-designer";

pub struct Importer {
    io: Option<AppIo>,
    draw: Draw,
}

impl Importer {
    /// Joins `io.json` with an input at the default (`~/Zyme`) and no output:
    /// a brush is saved into the brushes folder, so the default output
    /// folder `Config::join` would make (`~/Brush Designer`) would never be
    /// written to. An entry already there is kept as it is. The error, if
    /// any, is for the status line.
    pub fn join(config: &Config) -> (Importer, Option<String>) {
        let input = config.default_input();
        let first = config.change(|entries| {
            entries.entry(SLUG.to_owned()).or_insert_with(|| Folders { input: Some(input), output: None });
        });
        let (io, error) = config.join(SLUG, true);
        let error = first.err().or(error).map(|e| format!("Settings: {e}"));
        (Importer { io: Some(io), draw: Draw::new() }, error)
    }

    /// No home folder, so nothing to draw from.
    pub fn none() -> Importer {
        Importer { io: None, draw: Draw::new() }
    }

    /// Draws a picture from the input folder as `io.json` has it now, or
    /// from `~/Zyme` if that folder is missing, and makes it the recipe's
    /// source. Returns what the status line says: empty when a picture
    /// landed from the folder set; the recipe is left as it was when none
    /// did.
    pub fn import(&mut self, recipe: &mut Recipe) -> String {
        match self.pick() {
            Ok((Some(path), note)) => {
                cards::set_file(recipe, 0, &path);
                note
            }
            Ok((None, note)) => note,
            Err(why) => why,
        }
    }

    /// The picture drawn, and a note on where the folder was missing.
    fn pick(&mut self) -> Result<(Option<PathBuf>, String), String> {
        let Some(io) = &mut self.io else { return Err("no home folder to draw from".to_owned()) };
        io.refresh();
        let Some(input) = io.input() else { return Err("no input folder".to_owned()) };
        let drawn = self
            .draw
            .draw(&input.folder, &io.config().skipped())
            .map_err(|e| format!("can't read {}: {e}", pretty(&input.folder)))?;
        let note = match (&drawn, &input.missing) {
            (None, None) => format!("Nothing to import: put pictures in {}.", pretty(&input.folder)),
            (None, Some(missing)) => {
                format!("Nothing to import: {} is missing, and {} is empty.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), Some(missing)) => {
                format!("{} is missing: drawing from {}.", pretty(missing), pretty(&input.folder))
            }
            (Some(_), None) => String::new(),
        };
        Ok((drawn.map(|drawn| drawn.path), note))
    }
}

/// A path as shown: the home folder as `~`.
fn pretty(path: &Path) -> String {
    match std::env::home_dir().and_then(|home| path.strip_prefix(home).ok().map(Path::to_owned)) {
        Some(rest) if rest.as_os_str().is_empty() => "~".to_owned(),
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::recipe::{Op, Source};

    fn scratch(name: &str) -> (Config, PathBuf) {
        let dir = std::env::temp_dir().join(format!("zyme-brush-designer-import-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch dir");
        (Config::at(dir.join("io.json"), dir.join("Zyme")), dir)
    }

    fn picture(path: &Path) {
        image::GrayImage::from_pixel(8, 8, image::Luma([200])).save(path).expect("test picture");
    }

    fn file(recipe: &Recipe) -> &str {
        let Source::Image { file, .. } = &recipe.source else { panic!("an image source") };
        file
    }

    /// The designer joins with an input and no output, and makes no output folder.
    #[test]
    fn joins_with_an_input_and_no_output() {
        let (config, dir) = scratch("join");
        let (_, error) = Importer::join(&config);
        assert_eq!(error, None);
        let entry = &config.read().expect("read")[SLUG];
        assert_eq!(entry.input, Some(dir.join("Zyme")));
        assert_eq!(entry.output, None);
        assert!(!dir.join("Brush Designer").exists(), "no output folder made");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A drawn picture is the source on an empty stack (with a threshold),
    /// and again on a stack with steps, which are all kept.
    #[test]
    fn a_drawn_picture_lands_as_the_source() {
        let (config, dir) = scratch("lands");
        let (mut importer, _) = Importer::join(&config);
        picture(&dir.join("Zyme/a.png"));
        picture(&dir.join("Zyme/b.png"));

        let mut recipe = Recipe::new();
        assert!(matches!(recipe.source, Source::Shape { .. }));
        assert_eq!(importer.import(&mut recipe), "");
        let first = file(&recipe).to_owned();
        assert!(first.ends_with("a.png") || first.ends_with("b.png"), "{first}");
        assert!(matches!(recipe.steps.as_slice(), [Op::Threshold { .. }]), "a cutout on an empty stack");

        recipe.steps.extend(Op::new("blur"));
        recipe.steps.extend(Op::new("warp"));
        let before = recipe.steps.clone();
        assert_eq!(importer.import(&mut recipe), "");
        assert_ne!(file(&recipe), first, "the other picture: none is drawn twice in a round");
        assert_eq!(recipe.steps, before, "the rest of the stack is kept");
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// An empty input folder leaves the recipe as it was, and says so; so
    /// does one with no input set. Another app's output is never drawn.
    #[test]
    fn nothing_drawn_leaves_the_recipe() {
        let (config, dir) = scratch("empty");
        let (mut importer, _) = Importer::join(&config);
        let mut recipe = Recipe::new();
        recipe.steps.extend(Op::new("blur"));
        let before = recipe.clone();
        let said = importer.import(&mut recipe);
        assert_eq!(said, format!("Nothing to import: put pictures in {}.", pretty(&dir.join("Zyme"))));
        assert_eq!(recipe, before);

        config
            .change(|entries| {
                entries.insert("z".to_owned(), Folders { input: None, output: Some(dir.join("Zyme/results")) });
            })
            .expect("z joins");
        fs::create_dir_all(dir.join("Zyme/results")).expect("results");
        picture(&dir.join("Zyme/results/made.png"));
        let said = importer.import(&mut recipe);
        assert!(said.starts_with("Nothing to import"), "{said}");
        assert_eq!(recipe, before);

        // The input unlinked in Nodes.
        config.change(|entries| entries.get_mut(SLUG).expect("entry").input = None).expect("unlink");
        assert_eq!(importer.import(&mut recipe), "no input folder");
        assert_eq!(recipe, before);
        assert_eq!(Importer::none().import(&mut recipe), "no home folder to draw from");
        assert_eq!(recipe, before);
        fs::remove_dir_all(&dir).expect("cleanup");
    }

    /// A chosen folder that is missing falls back to `~/Zyme`, saying so.
    #[test]
    fn a_missing_folder_falls_back() {
        let (config, dir) = scratch("missing");
        let (mut importer, _) = Importer::join(&config);
        let gone = dir.join("gone");
        config.change(|entries| entries.get_mut(SLUG).expect("entry").input = Some(gone.clone())).expect("set");
        picture(&dir.join("Zyme/a.png"));
        let mut recipe = Recipe::new();
        let said = importer.import(&mut recipe);
        assert_eq!(said, format!("{} is missing: drawing from {}.", pretty(&gone), pretty(&dir.join("Zyme"))));
        assert!(file(&recipe).ends_with("a.png"));
        fs::remove_dir_all(&dir).expect("cleanup");
    }
}
