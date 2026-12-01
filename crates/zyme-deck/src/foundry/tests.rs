//! Foundry's steps with no window ([367]): the cast's rules alone, then
//! the studio working a cast from the opening page's door to a picture
//! placed, masked and put back under the plate, its work run inline.

use std::fs;
use std::path::{Path, PathBuf};

use image::{GrayImage, Luma, Rgba, RgbaImage};
use zyme_io::Config;

use super::commission::{self, Tier, TypeLine};
use super::setting::Slot;
use super::*;
use crate::card::{Control, Input};
use crate::registry::Kit;
use crate::studio::{SLUG, Studio, Work};

/// A folder of its own under the temp dir, gone at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("zyme-deck-foundry-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("scratch");
        Scratch(root)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn plate(id: &str) -> Plate {
    Plate { id: id.to_owned(), file: PathBuf::from(format!("/plates/{id}")) }
}

/// Every design, then the Coda and the Stash Return, each with the name,
/// type line and tier its face will print, from Deck's card data.
#[test]
fn every_design_and_the_two_ends_may_be_commissioned() {
    let all = commission::all();
    assert_eq!(all.len(), crate::cards::DESIGNS.len() + 2);
    let ids: Vec<&str> = all.iter().map(|c| c.id).collect();
    assert_eq!(&ids[..3], ["ghost", "stain", "stamp"], "Zyme Draw's order");
    assert_eq!(&ids[ids.len() - 2..], ["coda", "stashReturn"]);
    let ghost = commission::find("ghost").expect("ghost");
    assert_eq!((ghost.name, ghost.type_line.as_str(), ghost.tier()), ("Ghost", "image", Tier::Common));
    let fracture = commission::find("fracture").expect("fracture");
    assert_eq!(fracture.tier(), Tier::Scarce);
    let skim = commission::find("skim").expect("skim");
    assert_eq!((skim.type_line, skim.tier()), (TypeLine::Deck, Tier::Scarce));
    let coda = commission::find("coda").expect("coda");
    assert_eq!((coda.name, coda.type_line.as_str(), coda.tier()), ("Coda", "coda", Tier::Singular));
    let stash = commission::find("stashReturn").expect("stash");
    assert_eq!((stash.type_line.as_str(), stash.tier()), ("stash", Tier::Singular));
    assert!(commission::find("rack").is_none(), "a retired card isn't one");
    assert!(commission::find("lift").is_none(), "nor a parked one ([453])");
}

/// The rules, step by step: a commission chosen or dealt, the plates on
/// the table, the run set (a whole number, 1 or more) and fixed with the
/// plate, the panel's grid, a picture placed and put back; anything out
/// of turn refused and changing nothing.
#[test]
fn a_cast_runs_commission_plate_and_panel() {
    let mut cast = Cast::new(367);
    assert_eq!(cast.phase(), Phase::Commission);
    assert!(!cast.apply(Action::SetRunSize(3)), "no run before the plate deal");
    assert!(!cast.apply(Action::TakePlate("01.png".into())));
    assert!(!cast.apply(Action::ChooseCommission("rack".into())), "not a commission");
    assert!(cast.apply(Action::ChooseCommission("bruise".into())));
    assert_eq!(cast.phase(), Phase::PlateDeal);
    assert_eq!(cast.commission().map(|c| c.name), Some("Bruise"));
    assert!(!cast.apply(Action::DealCommission), "one commission a cast");

    assert!(cast.apply(Action::SetPlateOffer(vec![plate("01.png"), plate("02.png")])));
    assert_eq!(cast.run(), 1);
    assert!(cast.apply(Action::SetRunSize(3)));
    assert!(!cast.apply(Action::SetRunSize(0)) && !cast.apply(Action::SetRunSize(-2)), "1 or more");
    assert_eq!(cast.run(), 3);
    assert!(!cast.apply(Action::TakePlate("09.png".into())), "not on the table");
    assert!(cast.apply(Action::TakePlate("02.png".into())));
    assert_eq!((cast.phase(), cast.plate().map(|p| p.id.as_str())), (Phase::PanelPick, Some("02.png")));
    assert!(cast.plate_offer().is_empty(), "the table cleared");
    assert!(!cast.apply(Action::SetRunSize(5)), "fixed when the plate is taken");
    assert_eq!(cast.run(), 3);

    let grid: Vec<String> = (0..12).map(|n| format!("/in/{n}.png")).collect();
    assert!(cast.apply(Action::SetPanelGrid(grid.clone())));
    assert!(!cast.apply(Action::RepickPanel), "nothing to put back");
    assert!(!cast.apply(Action::PickPanel("/elsewhere.png".into())), "not in the grid");
    assert!(cast.apply(Action::PickPanel(grid[4].clone())));
    assert_eq!(cast.panel_art(), Some(grid[4].as_str()));
    assert!(cast.apply(Action::RepickPanel));
    assert_eq!((cast.panel_art(), cast.panel_grid()), (None, grid.as_slice()), "the same grid, nothing placed");
    assert!(cast.apply(Action::PickPanel(grid[7].clone())));
    assert_eq!(
        cast.history(),
        [
            Event::Commission { id: "bruise", dealt: false },
            Event::Plate { id: "02.png".into() },
            Event::Panel { file: grid[4].clone() },
            Event::Panel { file: grid[7].clone() },
        ]
    );
    assert!(cast.apply(Action::Restart));
    assert_eq!((cast.phase(), cast.run(), cast.history().len()), (Phase::Commission, 1, 0));
}

/// "Deal me a commission": the cast's own dice decide, so a seed deals the
/// same face, and every face can be dealt.
#[test]
fn a_dealt_commission_is_the_seed_s() {
    let dealt = |seed| {
        let mut cast = Cast::new(seed);
        assert!(cast.apply(Action::DealCommission));
        assert_eq!(cast.history(), [Event::Commission { id: cast.commission().expect("dealt").id, dealt: true }]);
        cast.commission().expect("dealt").id
    };
    assert_eq!(dealt(4), dealt(4));
    let seen: std::collections::HashSet<&str> = (0..2000).map(dealt).collect();
    assert_eq!(seen.len(), commission::all().len(), "every face is dealt by some seed");
}

/// Zyme Draw's eight plates ship with Deck: the folder lists them in
/// order, each its id its file name, and a folder with none says so.
#[test]
fn the_shipped_plates_are_zyme_draw_s_eight() {
    let shipped = plates::list(&plates::shipped()).expect("the plates");
    let ids: Vec<&str> = shipped.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["01.png", "02.png", "03.png", "04.png", "05.png", "06.png", "07.png", "08.png"]);
    let scratch = Scratch::new("no-plates");
    fs::write(scratch.0.join("notes.txt"), b"").expect("a file");
    assert_eq!(plates::list(&scratch.0), Err("No .png plates in the plates folder.".to_owned()));
    assert!(plates::list(&scratch.0.join("gone")).is_err_and(|e| e.starts_with("Cannot read plates folder")));
}

/// The panel's pictures: the panel-art folder's when it holds any, else
/// the input and output folders' together; twelve dealt from them, the
/// same for the same dice; a picture fitted whole inside the face.
#[test]
fn the_panel_deals_from_its_folder_or_the_input_and_output() {
    let scratch = Scratch::new("sources");
    let (input, output, art) = (scratch.0.join("in"), scratch.0.join("out"), scratch.0.join("art"));
    for (folder, count) in [(&input, 10), (&output, 4), (&art, 0)] {
        fs::create_dir_all(folder).expect("folder");
        for n in 0..count {
            RgbaImage::new(2, 2).save(folder.join(format!("{n}.png"))).expect("picture");
        }
    }
    let found = panel::sources(Some(&art), Some(&input), Some(&output), &[]);
    assert_eq!((found.files.len(), found.folder, found.error), (14, None, None), "an empty art folder falls back");
    RgbaImage::new(2, 2).save(art.join("a.png")).expect("art");
    let found = panel::sources(Some(&art), Some(&input), Some(&output), &[]);
    assert_eq!((found.files.len(), found.folder.as_deref()), (1, Some(art.as_path())));
    let none = panel::sources(None, Some(&scratch.0.join("gone")), None, &[]);
    assert!(none.files.is_empty() && none.error.is_some_and(|e| e.starts_with("Cannot read input folder")));
    let files = panel::sources(None, Some(&input), Some(&output), &[]).files;
    let deal = |seed| panel::deal(&files, PANEL_GRID, &mut fastrand::Rng::with_seed(seed));
    let dealt = deal(1);
    assert_eq!(dealt.len(), 12);
    assert_eq!(dealt, deal(1));
    let unique: std::collections::HashSet<&PathBuf> = dealt.iter().collect();
    assert_eq!(unique.len(), 12, "no picture twice");
    assert_eq!(panel::deal(&files[..3], PANEL_GRID, &mut fastrand::Rng::with_seed(1)).len(), 3);
    // Fitted inside the face, here at 1× so the resize is quick.
    assert_eq!(panel::contain(RgbaImage::new(100, 100), FACE).dimensions(), (745, 745), "enlarged to fit");
    assert_eq!(panel::contain(RgbaImage::new(1600, 1200), FACE).dimensions(), (745, 559), "shrunk to fit");
    assert_eq!(panel::contain(RgbaImage::new(745, 1040), FACE).dimensions(), FACE, "kept as it is");
}

/// Plates of the master's size, a frame of `colour` round a window of real
/// alpha, in a folder of their own.
fn plates_in(folder: &Path, colours: &[[u8; 4]]) {
    fs::create_dir_all(folder).expect("plates");
    for (n, colour) in colours.iter().enumerate() {
        let (width, height) = (60, 80);
        let plate = RgbaImage::from_fn(width, height, |x, y| {
            let window = (10..50).contains(&x) && (10..50).contains(&y);
            if window { Rgba([0, 0, 0, 0]) } else { Rgba(*colour) }
        });
        plate.save(folder.join(format!("{:02}.png", n + 1))).expect("plate");
    }
}

/// Stamp's cutter in the tests: the middle of the picture is the subject,
/// with no model.
fn stand_in(pixels: &RgbaImage) -> Result<GrayImage, String> {
    let (width, height) = pixels.dimensions();
    Ok(GrayImage::from_fn(width, height, |x, y| {
        let inside = (width / 4..width * 3 / 4).contains(&x) && (height / 4..height * 3 / 4).contains(&y);
        Luma([if inside { 255 } else { 0 }])
    }))
}

/// Deck at the opening page, its folders and its settings file in
/// `scratch`, Foundry's plates folder chosen there.
fn studio(scratch: &Scratch) -> Studio {
    let input = scratch.0.join("in");
    fs::create_dir_all(&input).expect("input");
    let mut rng = fastrand::Rng::with_seed(7);
    for n in 0..20 {
        let colour = Rgba([rng.u8(..), rng.u8(..), rng.u8(..), 255]);
        RgbaImage::from_pixel(30, 40, colour).save(input.join(format!("picture-{n:02}.png"))).expect("picture");
    }
    let config = Config::at(scratch.0.join("io.json"), scratch.0.join("Zyme"));
    let (mut io, error) = config.join(SLUG, true);
    assert!(error.is_none(), "{error:?}");
    io.set_input(input).expect("input");
    fs::create_dir_all(scratch.0.join("out")).expect("output");
    io.set_output(scratch.0.join("out")).expect("output");
    let plates = scratch.0.join("plates");
    plates_in(&plates, &[[200, 30, 30, 255], [30, 30, 200, 255]]);
    let settings = zyme_io::settings::beside(config.file(), SLUG).expect("deck.json");
    plates::choose(Some(&settings), &plates);
    let mut studio = Studio::new(Some(io), 367, Kit { cutter: stand_in, ..Kit::default() });
    studio.greet = false;
    studio.open_setup();
    studio
}

/// The work the studio asked for, run inline, and the work that leads to.
fn run(studio: &mut Studio, work: Option<Work>) {
    let mut work = work;
    while let Some(next) = work {
        work = studio.finish(next.run());
    }
}

/// The flattened face's pixel at master pixel (`x`, `y`).
fn at(studio: &Studio, x: u32, y: u32) -> [u8; 4] {
    zyme_format::flatten(&studio.canvas.piece.doc).get_pixel(x, y).0
}

/// The cast made on the face at 1× (745 × 1040) rather than the master's
/// 3×, so a test's flattens are a ninth of the size: Shift+R lays the face
/// again at that size, the cast back at its commission.
fn small_master(studio: &mut Studio) -> (u32, u32) {
    if let Some(foundry) = &mut studio.foundry {
        foundry.master = FACE;
    }
    studio.restart_pressed();
    assert_eq!(studio.canvas.piece.size(), FACE);
    FACE
}

/// The row of the panel whose key is `key`.
fn row(studio: &Studio, key: &str) -> Option<Control> {
    studio.panel().controls.into_iter().find(|control| control.key() == Some(key))
}

/// Done when ([367]): from the opening page Foundry opens on a white face;
/// a commission is chosen; the plates are on the table, a run set and the
/// plate taken; the plate lies over the face with its window real alpha;
/// twelve pictures are dealt, one chosen, placed under the plate and
/// masked; it's put back and the same twelve return; "← setup" goes back
/// to the opening page. All with no window.
#[test]
fn foundry_opens_casts_a_plate_and_places_a_picture_under_it() {
    let scratch = Scratch::new("cast");
    let mut studio = studio(&scratch);
    assert!(studio.opening.is_some());
    let work = studio.open_foundry();
    assert!(work.is_none() && studio.opening.is_none(), "Foundry opens in the same window");
    let foundry = studio.foundry.as_ref().expect("open");
    assert_eq!(foundry.cast.phase(), Phase::Commission);
    assert_eq!((studio.canvas.piece.size(), foundry.ppf()), (MASTER, 3.0), "the face at 3×");
    let master = small_master(&mut studio);
    assert_eq!(at(&studio, 500, 700), [255, 255, 255, 255], "white");
    assert_eq!(studio.panel().title, "THE COMMISSION");
    assert_eq!(studio.commission_view().map(|all| all.len()), Some(commission::all().len()));
    assert!(!studio.can_draw(), "there's no deck in Foundry");

    let ghost = commission::all().iter().position(|c| c.id == "ghost").expect("ghost");
    let work = studio.commission_chosen(ghost);
    assert!(matches!(work, Some(Work::Plates { .. })), "the plates' tiles read on the worker");
    run(&mut studio, work);
    assert!(studio.commission_view().is_none());
    let plates = studio.plates_view().expect("the plate deal");
    assert_eq!(plates.thumbs.len(), 2);
    assert!(plates.thumbs.iter().all(Option::is_some), "every tile read");
    assert!(plates.hint.starts_with("The full set of 2 plates"));
    assert_eq!(studio.foundry.as_ref().map(Foundry::note).as_deref(), Some("casting Ghost"));
    let panel = studio.panel();
    assert_eq!(panel.title, "THE PLATE");
    assert!(panel.lines[0].text.starts_with("Casting Ghost."));
    assert_eq!(row(&studio, "run"), Some(Control::Stepper { key: "run", label: "Run", value: 1, min: 1 }));
    studio.control(Input::Choose { key: "run", option: 1 });
    studio.control(Input::Choose { key: "run", option: 1 });
    studio.control(Input::Choose { key: "run", option: 0 });
    assert_eq!(studio.foundry.as_ref().map(|f| f.cast.run()), Some(2));
    assert_eq!(studio.foundry.as_ref().map(Foundry::note).as_deref(), Some("casting Ghost · impression 1 of 2"));

    let work = studio.plate_taken(1);
    assert!(matches!(work, Some(Work::Plate { .. })));
    assert_eq!(studio.panel().lines[0].text, panel::MOUNTING);
    run(&mut studio, work);
    // The plate over the white face, its window clear down to the ground.
    let (frame, window) = ((20, 20), (master.0 / 2, master.1 / 3));
    assert_eq!(at(&studio, frame.0, frame.1), [30, 30, 200, 255], "the plate's frame");
    assert_eq!(at(&studio, window.0, window.1), [255, 255, 255, 255], "white through the window");
    let grid = studio.grid.as_ref().expect("the panel's twelve");
    assert_eq!((grid.pictures.len(), grid.opening), (PANEL_GRID, false));
    assert!(grid.thumbs.iter().all(Option::is_some));
    assert_eq!(studio.grid_view().map(|view| view.title), Some("THE PANEL".to_owned()));
    assert!(studio.redeals());
    let dealt: Vec<PathBuf> = grid.pictures.iter().map(|drawn| drawn.path.clone()).collect();
    assert!(row(&studio, "redeal").is_some() && row(&studio, "art-folder").is_some());

    // The tint: live on the plate, the window untouched, no undo step.
    studio.control(Input::Slide { key: "plate-saturation", value: 0.0 });
    let grey = at(&studio, frame.0, frame.1);
    assert!(grey[0] == grey[1] && grey[1] == grey[2], "saturate(0): {grey:?}");
    assert_eq!(at(&studio, window.0, window.1), [255, 255, 255, 255]);
    assert!(row(&studio, "as-printed").is_some());
    studio.control(Input::Choose { key: "as-printed", option: 0 });
    assert_eq!(at(&studio, frame.0, frame.1), [30, 30, 200, 255]);
    assert!(row(&studio, "as-printed").is_none());

    // N's redeal: a fresh twelve from the same pool.
    let work = studio.redeal_panel();
    run(&mut studio, work);
    let grid = studio.grid.as_ref().expect("dealt again");
    assert_eq!(grid.pictures.len(), PANEL_GRID);
    let dealt_again: Vec<PathBuf> = grid.pictures.iter().map(|drawn| drawn.path.clone()).collect();
    assert_ne!(dealt, dealt_again, "a fresh hand");

    // One taken: read, fitted inside the face, placed under the plate.
    studio.tile(3);
    let work = studio.confirm_grid();
    assert!(matches!(work, Some(Work::Pictures { contain: Some(size), .. }) if size == master));
    run(&mut studio, work);
    let layers = &studio.canvas.piece.doc.layers;
    assert_eq!(layers.len(), 3, "the ground, the picture, the plate");
    assert_eq!(layers[2].props.name, "plate");
    assert_eq!(layers[1].pixels().dimensions(), (745, 993), "30 × 40 enlarged to fit inside");
    assert_ne!(at(&studio, window.0, window.1), [255, 255, 255, 255], "the picture through the window");
    assert_eq!(at(&studio, frame.0, frame.1), [30, 30, 200, 255], "the frame over it");
    assert_eq!(
        studio.foundry.as_ref().and_then(|f| f.cast.panel_art()),
        Some(dealt_again[3].to_string_lossy().as_ref())
    );
    assert!(studio.arrangeable(), "on Arrange, the picture can be moved");
    assert!(studio.panel().undo && row(&studio, "repick").is_some());

    // Erase, a stroke over the window: the ground shows there again.
    studio.control(Input::Key('e'));
    studio.control(Input::Slide { key: "size", value: 300.0 });
    let (sx, sy) = studio.canvas.camera.to_screen(window.0 as f32, window.1 as f32);
    studio.press(sx, sy, false);
    studio.moved(sx + 2.0, sy + 2.0);
    studio.release();
    assert_eq!(at(&studio, window.0, window.1), [255, 255, 255, 255], "erased through the window");
    assert!(studio.can_undo().0, "the stroke is an undo step");
    assert!(studio.undo(false));
    assert_ne!(at(&studio, window.0, window.1), [255, 255, 255, 255], "undone");

    // Put back: the picture gone, the same twelve on the table.
    assert!(studio.repick().is_none());
    assert_eq!(studio.canvas.piece.doc.layers.len(), 2, "the ground and the plate");
    let grid = studio.grid.as_ref().expect("the grid again");
    let returned: Vec<PathBuf> = grid.pictures.iter().map(|drawn| drawn.path.clone()).collect();
    assert_eq!(returned, dealt_again);
    assert!(grid.thumbs.iter().all(Option::is_some) && grid.takes.iter().all(Option::is_none));
    studio.tile(0);
    let work = studio.confirm_grid();
    run(&mut studio, work);
    assert_eq!(studio.canvas.piece.doc.layers.len(), 3, "another placed");

    // Shift+R: back to the commission on a white face.
    studio.restart_pressed();
    assert_eq!(studio.foundry.as_ref().map(|f| f.cast.phase()), Some(Phase::Commission));
    assert_eq!(studio.canvas.piece.doc.layers.len(), 1);
    assert!(studio.grid.is_none() && studio.tool().is_none());

    // "← setup": the opening page, the cast let go.
    studio.open_setup();
    assert!(studio.opening.is_some() && studio.foundry.is_none());
    assert_eq!(studio.canvas.piece.size(), crate::studio::SIZE, "a session's canvas again");
}

/// The Foundry door runs the same check as Begin session: a folder that
/// can't be used keeps the page, and says why.
#[test]
fn the_foundry_door_checks_the_folders_first() {
    let scratch = Scratch::new("door");
    let mut studio = studio(&scratch);
    let page = studio.opening.as_mut().expect("the page");
    page.edit(crate::opening::Field::Input, scratch.0.join("nowhere").display().to_string());
    assert!(studio.open_foundry().is_none());
    assert!(studio.opening.is_some() && studio.foundry.is_none());
    assert_eq!(
        studio.opening.as_ref().and_then(|page| page.input_error.clone()).as_deref(),
        Some("Folder does not exist.")
    );
}

/// A plates folder with none: the deal says why and where it looked, and
/// a folder chosen there puts its plates on the table and is kept.
#[test]
fn a_plates_folder_with_none_says_so_and_another_can_be_chosen() {
    let scratch = Scratch::new("empty-plates");
    let mut studio = studio(&scratch);
    let empty = scratch.0.join("empty");
    fs::create_dir_all(&empty).expect("empty");
    let settings = studio.settings_file();
    plates::choose(settings.as_deref(), &empty);
    studio.open_foundry();
    let work = studio.deal_commission();
    assert!(work.is_none(), "nothing to read");
    let view = studio.plates_view().expect("the deal");
    assert_eq!(view.error, "No .png plates in the plates folder.");
    assert_eq!(view.folder, empty.display().to_string());
    let others = scratch.0.join("others");
    plates_in(&others, &[[0, 0, 0, 255]; 3]);
    let work = studio.plates_folder_picked(Some(others.clone()));
    run(&mut studio, work);
    assert_eq!(studio.plates_view().map(|view| view.thumbs.len()), Some(3));
    assert_eq!(plates::folder(settings.as_deref()), others, "kept for next time");
}

/// Zyme Draw's seven faces ship with Deck, each with its licence beside
/// it: three styles, each with a title and a body face.
#[test]
fn the_shipped_fonts_are_zyme_draw_s_seven_with_their_licences() {
    let catalog = fonts::catalog(&fonts::shipped());
    let names: Vec<(&str, &str)> = catalog.iter().map(|face| (face.style.as_str(), face.name.as_str())).collect();
    assert_eq!(
        names,
        [
            ("jp", "Kosugi-Regular"),
            ("jp", "MPLUSRounded1c-Bold"),
            ("mtg", "EBGaramond-Regular"),
            ("mtg", "Cinzel-Bold"),
            ("pk", "Hind-Regular"),
            ("pk", "Jost-Regular"),
            ("pk", "Cabin-Bold"),
        ]
    );
    for face in &catalog {
        let folder = face.file.parent().expect("its folder");
        let licence = fs::read_dir(folder)
            .expect("its folder")
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "txt"))
            .map(|entry| fs::read_to_string(entry.path()).expect("a licence"))
            .collect::<String>()
            .to_uppercase();
        let wanted = if face.name.starts_with("Kosugi") { "APACHE LICENSE" } else { "SIL OPEN FONT LICENSE" };
        assert!(licence.contains(wanted), "{}'s licence", face.name);
        assert!(fonts::load(face).is_ok(), "{} reads", face.name);
    }
}

/// The deal is a style pairing (`dealTypeFonts`): a style, its title face
/// and a body face from it; the same dice deal the same pair, and every
/// style and both of `pk`'s bodies are dealt by some seed.
#[test]
fn the_fonts_are_dealt_as_a_style_pair() {
    let catalog = fonts::catalog(&fonts::shipped());
    let deal = |seed| fonts::deal(&catalog, &mut fastrand::Rng::with_seed(seed)).expect("a pair");
    assert_eq!(deal(9), deal(9));
    let mut seen = std::collections::BTreeSet::new();
    for seed in 0..200 {
        let pair = deal(seed);
        assert_eq!((pair.title.style.as_str(), pair.body.style.as_str()), (pair.style.as_str(), pair.style.as_str()));
        assert_eq!((pair.title.role, pair.body.role), (fonts::Role::Title, fonts::Role::Body));
        let title = match pair.style.as_str() {
            "mtg" => "Cinzel-Bold",
            "pk" => "Cabin-Bold",
            _ => "MPLUSRounded1c-Bold",
        };
        assert_eq!(pair.title.name, title);
        seen.insert((pair.style.clone(), pair.body.name.clone()));
    }
    let seen: Vec<(&str, &str)> = seen.iter().map(|(s, b)| (s.as_str(), b.as_str())).collect();
    assert_eq!(
        seen,
        [("jp", "Kosugi-Regular"), ("mtg", "EBGaramond-Regular"), ("pk", "Hind-Regular"), ("pk", "Jost-Regular")]
    );
    // A catalog with no style holding both roles can't set type.
    let titles: Vec<fonts::Face> = catalog.iter().filter(|f| f.role == fonts::Role::Title).cloned().collect();
    assert!(fonts::deal(&titles, &mut fastrand::Rng::with_seed(1)).is_none());
}

type Faces = (std::sync::Arc<ab_glyph::FontVec>, std::sync::Arc<ab_glyph::FontVec>);

/// The mtg pairing, loaded, for the slot model's tests.
fn mtg() -> (fonts::Pair, Faces) {
    let catalog = fonts::catalog(&fonts::shipped());
    let face = |name: &str| catalog.iter().find(|face| face.name == name).cloned().expect(name);
    let pair = fonts::Pair { style: "mtg".to_owned(), title: face("Cinzel-Bold"), body: face("EBGaramond-Regular") };
    let loaded = (fonts::load(&pair.title).expect("title"), fonts::load(&pair.body).expect("body"));
    (pair, loaded)
}

fn setting_for(id: &str, learned: &[Option<setting::Home>; 4], seed: u64) -> setting::Setting {
    let commission = commission::find(id).expect(id);
    let description = crate::cards::design(id).map_or("", |design| design.description);
    let (pair, faces) = mtg();
    setting::Setting::new(&commission, description, pair, faces, learned, &mut fastrand::Rng::with_seed(seed))
}

/// Fabric's text wrap: words onto a line while they fit, a word too long
/// for any line alone on its own, each paragraph its own lines.
#[test]
fn the_description_wraps_by_words() {
    let measure = |text: &str| text.chars().count() as f32;
    assert_eq!(setting::wrap("aa bb cc dd", 5.0, &measure), ["aa bb", "cc dd"]);
    assert_eq!(setting::wrap("aa bbbbbbb cc", 5.0, &measure), ["aa", "bbbbbbb", "cc"]);
    assert_eq!(setting::wrap("aa\nbb cc", 9.0, &measure), ["aa", "bb cc"]);
    assert_eq!(setting::wrap("", 9.0, &measure), [""]);
}

/// The slots mount at Zyme Draw's homes: the name at (50, 48), the type
/// line's right edge at 695, the description a 645-wide box at (50, 660)
/// that wraps the card's text, the mark centred on (646, 987). Their text
/// is the commission's, the description Deck's card text.
#[test]
fn the_slots_mount_at_their_homes_with_the_commission_s_words() {
    let none = [None; 4];
    let setting = setting_for("smieer", &none, 1);
    assert_eq!(setting.text(Slot::Name), "Smieer");
    assert_eq!(setting.text(Slot::TypeLine), "image");
    assert_eq!(setting.text(Slot::Description), crate::cards::design("smieer").expect("smieer").description);
    let name = setting.bounds(Slot::Name);
    assert_eq!((name[0], name[1]), (50.0, 48.0));
    assert!((name[3] - name[1] - 40.0 * 1.13).abs() < 1e-3, "one line, 1.13 of its size: {name:?}");
    let type_line = setting.bounds(Slot::TypeLine);
    assert_eq!((type_line[2], type_line[1]), (695.0, 56.0), "anchored by its right edge");
    let description = setting.bounds(Slot::Description);
    assert_eq!((description[0], description[1], description[2]), (50.0, 660.0, 695.0));
    assert!(description[3] - description[1] > 2.0 * 26.0 * 1.13, "the text wraps: {description:?}");
    let mark = setting.bounds(Slot::Mark);
    assert!(((mark[0] + mark[2]) / 2.0 - 646.0).abs() < 1e-3 && ((mark[1] + mark[3]) / 2.0 - 987.0).abs() < 1e-3);
    // The Coda's mark is the singular diamond.
    let coda = commission::find("coda").expect("coda");
    let (pair, faces) = mtg();
    let coda = setting::Setting::new(
        &coda,
        crate::cards::CODA_DESCRIPTION,
        pair,
        faces,
        &none,
        &mut fastrand::Rng::with_seed(1),
    );
    assert_eq!((coda.tier(), coda.text(Slot::Description)), (Tier::Singular, crate::cards::CODA_DESCRIPTION));
    let diamond = coda.bounds(Slot::Mark);
    assert!((diamond[2] - diamond[0] - 28.0 * std::f32::consts::SQRT_2).abs() < 1e-3, "a 28 px square turned 45°");
}

/// A slot is taken by a press on it, the picked one's handles first; its
/// body drags, its corner sizes it from the opposite corner, the
/// description's side widens its box; the arranging keys nudge and scale
/// it; a press off every slot takes none.
#[test]
fn a_slot_is_picked_dragged_sized_and_nudged() {
    let mut setting = setting_for("bruise", &[None; 4], 2);
    let name = setting.bounds(Slot::Name);
    let grab = setting.hit((name[0] + 5.0, name[1] + 5.0), 4.0).expect("the name");
    assert_eq!(grab, setting::Grab::Body(Slot::Name));
    let drag = setting.begin(grab, (60.0, 60.0));
    assert_eq!(setting.selected, Some(Slot::Name));
    setting.drag(&drag, (70.0, 40.0));
    assert_eq!((setting.home(Slot::Name).left, setting.home(Slot::Name).top), (60.0, 28.0));

    // The bottom right corner, dragged out: twice the size, the top left
    // where it was.
    let [x0, y0, x1, y1] = setting.bounds(Slot::Name);
    let grab = setting.hit((x1 + 2.0, y1 + 2.0), 4.0).expect("a handle");
    assert_eq!(grab, setting::Grab::Handle(Slot::Name, setting::Handle::Corner(2)));
    let drag = setting.begin(grab, (x1, y1));
    setting.drag(&drag, (x0 + (x1 - x0) * 2.0, y0 + (y1 - y0) * 2.0));
    let sized = setting.bounds(Slot::Name);
    assert!((setting.home(Slot::Name).scale - 2.0).abs() < 1e-3);
    assert!((sized[0] - x0).abs() < 1e-3 && (sized[1] - y0).abs() < 1e-3, "{sized:?}");
    // The type line's top left corner, dragged in: it shrinks to its
    // bottom right.
    let type_line = setting.bounds(Slot::TypeLine);
    let grab = setting::Grab::Handle(Slot::TypeLine, setting::Handle::Corner(0));
    let drag = setting.begin(grab, (type_line[0], type_line[1]));
    setting.drag(&drag, ((type_line[0] + type_line[2]) / 2.0, (type_line[1] + type_line[3]) / 2.0));
    let shrunk = setting.bounds(Slot::TypeLine);
    assert!((shrunk[2] - 695.0).abs() < 1e-3 && (shrunk[3] - type_line[3]).abs() < 1e-3, "{shrunk:?}");
    assert!((setting.home(Slot::TypeLine).scale - 0.5).abs() < 1e-3);

    // The description's right side: a narrower box, its text rewrapped
    // onto more lines, its scale kept.
    let before = setting.bounds(Slot::Description);
    let grab = setting::Grab::Handle(Slot::Description, setting::Handle::Right);
    let drag = setting.begin(grab, (before[2], before[1]));
    setting.drag(&drag, (before[2] - 300.0, before[1]));
    let after = setting.bounds(Slot::Description);
    assert_eq!(setting.home(Slot::Description).width, 345.0);
    assert!(after[3] > before[3], "more lines: {before:?} {after:?}");
    assert_eq!(setting.home(Slot::Description).scale, 1.0);

    // The keys: a nudge and a scale.
    let home = setting.home(Slot::Description);
    assert!(setting.arrange((1.0, -10.0), 1.02));
    let nudged = setting.home(Slot::Description);
    assert_eq!((nudged.left, nudged.top), (home.left + 1.0, home.top - 10.0));
    assert!((nudged.scale - 1.02).abs() < 1e-6);
    assert!(setting.hit((5.0, 5.0), 4.0).is_none(), "off every slot");
    assert!(setting.deselect() && !setting.arrange((1.0, 0.0), 1.0));
}

/// The ink: the slot picked alone, or every slot with none picked; the
/// name and type line stay single lines; the mark's blot is the dice's,
/// filled for a scarce card and an open ring for a common one.
#[test]
fn the_type_is_inked_edited_and_its_mark_seeded() {
    let mut setting = setting_for("fracture", &[None; 4], 3);
    assert_eq!(setting.tier(), Tier::Scarce);
    setting.ink_with(setting::BONE);
    assert!(Slot::ALL.iter().all(|&slot| setting.ink(slot) == setting::BONE));
    setting.begin(setting::Grab::Body(Slot::TypeLine), (0.0, 0.0));
    setting.ink_with(setting::INK);
    assert_eq!((setting.ink(Slot::TypeLine), setting.ink(Slot::Name)), (setting::INK, setting::BONE));
    setting.set_text(Slot::Name, "Fracture\nagain");
    assert_eq!(setting.text(Slot::Name), "Fracture again");
    setting.set_text(Slot::Description, "One\nTwo");
    assert_eq!(setting.text(Slot::Description), "One\nTwo");
    let blot = |id, seed| {
        let setting = setting_for(id, &[None; 4], seed);
        let drawn = setting.draw(Slot::Mark, 3.0);
        let [x0, y0, x1, y1] = setting.bounds(Slot::Mark);
        let centre = (((x0 + x1) / 2.0 * 3.0) as i32 - drawn.at.0, ((y0 + y1) / 2.0 * 3.0) as i32 - drawn.at.1);
        (setting.bounds(Slot::Mark), drawn.pixels.get_pixel(centre.0 as u32, centre.1 as u32).0[3])
    };
    assert_eq!(blot("fracture", 5), blot("fracture", 5));
    assert_ne!(blot("fracture", 5).0, blot("fracture", 6).0);
    assert_eq!(blot("fracture", 5).1, 255, "scarce: a filled blot");
    assert_eq!(blot("ghost", 5).1, 0, "common: an open ring");
    // A text slot draws in its ink.
    let drawn = setting.draw(Slot::Name, 1.0);
    let inked = drawn.pixels.pixels().find(|pixel| pixel.0[3] == 255).expect("glyphs");
    assert_eq!(inked.0[..3], setting::BONE);
}

/// The homes learned for a plate come back for that plate alone, from
/// Deck's settings file, beside other plates' and Foundry's folders.
#[test]
fn slot_homes_are_remembered_per_plate() {
    let scratch = Scratch::new("homes");
    let settings = scratch.0.join("deck.json");
    panel::choose(Some(&settings), &scratch.0);
    assert_eq!(setting::learned(Some(&settings), "01.png"), [None; 4], "never sealed");
    let mut setting = setting_for("ghost", &[None; 4], 4);
    let drag = setting.begin(setting::Grab::Body(Slot::Name), (0.0, 0.0));
    setting.drag(&drag, (12.0, 30.0));
    setting::remember(Some(&settings), "01.png", setting.learned());
    let other = setting_for("ghost", &[None; 4], 4);
    setting::remember(Some(&settings), "02.png", other.learned());
    let learned = setting::learned(Some(&settings), "01.png");
    assert_eq!(learned[0], Some(setting.home(Slot::Name)));
    assert_eq!(learned[2], Some(setting.home(Slot::Description)));
    assert_eq!(learned[3], None, "the mark isn't remembered");
    assert_eq!(setting::learned(Some(&settings), "02.png")[0], Some(setting::default_home(Slot::Name)));
    assert_eq!(panel::folder(Some(&settings)), Some(scratch.0.clone()), "the folders kept beside them");
    let back = setting_for("stain", &learned, 4);
    assert_eq!(back.home(Slot::Name), setting.home(Slot::Name), "the next cast on the plate spawns there");
}

/// Done when ([458]): the description's side handles reshape its box.
/// Narrowed, its text takes more lines at the same size, at every scale;
/// it stops at one em; a word longer than the box stands out past it,
/// whole; the editing field shows the face's lines; and a home learned
/// before, narrower than the text's longest word, opens as it did.
#[test]
fn the_description_box_reshapes_and_its_text_rewraps() {
    let mut setting = setting_for("bruise", &[None; 4], 2);
    let size = setting.size(Slot::Description);
    let (before, lines) = (setting.bounds(Slot::Description), setting.lines(Slot::Description));
    let grab = setting::Grab::Handle(Slot::Description, setting::Handle::Left);
    let drag = setting.begin(grab, (before[0], before[1]));
    setting.drag(&drag, (before[0] + 300.0, before[1]));
    let after = setting.bounds(Slot::Description);
    let narrowed = setting.lines(Slot::Description);
    assert!(narrowed.len() > lines.len(), "{lines:?} {narrowed:?}");
    assert_eq!(setting.size(Slot::Description), size, "the same type size");
    assert!((after[2] - before[2]).abs() < 1e-3 && (after[0] - before[0] - 300.0).abs() < 1e-3, "{after:?}");
    assert!(after[3] > before[3], "the height follows the lines");
    assert_eq!(narrowed.join(" "), lines.join(" "), "the same words, broken at spaces");

    // At twice the size the box is twice as wide and the lines the same.
    let [x0, y0, x1, y1] = after;
    let grab = setting::Grab::Handle(Slot::Description, setting::Handle::Corner(2));
    let drag = setting.begin(grab, (x1, y1));
    setting.drag(&drag, (x0 + (x1 - x0) * 2.0, y0 + (y1 - y0) * 2.0));
    assert_eq!(setting.lines(Slot::Description), narrowed, "the wrap is the scale's own");
    let drawn = [setting.draw(Slot::Description, 1.0), setting.draw(Slot::Description, 3.0)];
    let (one, three) = (drawn[0].pixels.width() as f32, drawn[1].pixels.width() as f32);
    assert!((three / one - 3.0).abs() < 0.05, "the face's picture and the master's alike: {one} {three}");

    // As narrow as it goes: one em, each word alone, the long ones past
    // the edge.
    let home = setting.home(Slot::Description);
    let bounds = setting.bounds(Slot::Description);
    let drag = setting.begin(setting::Grab::Handle(Slot::Description, setting::Handle::Right), (bounds[2], bounds[1]));
    setting.drag(&drag, (bounds[0] - 500.0, bounds[1]));
    assert_eq!(setting.home(Slot::Description).width, setting::MIN_WIDTH);
    assert_eq!(setting.home(Slot::Description).left, home.left, "the left side stays");
    let words: Vec<String> =
        setting.text(Slot::Description).split(' ').filter(|w| !w.is_empty()).map(str::to_owned).collect();
    assert_eq!(setting.lines(Slot::Description), words, "a word a line, none split");
    let [x0, _, x1, _] = setting.bounds(Slot::Description);
    let pad = 0.6 * 26.0 * home.scale;
    let picture = setting.draw(Slot::Description, 1.0);
    assert!(picture.pixels.width() as f32 > x1 - x0 + 2.0 * pad + 2.0, "the longest word drawn past the box");

    // The field shows the face's lines, each wrap a soft break, and gives
    // back the text with its spaces.
    let shown = setting.shown(Slot::Description);
    assert_eq!(shown.split(setting::SOFT_BREAK).collect::<Vec<_>>(), words);
    assert_eq!(setting::plain(&shown), setting.text(Slot::Description));
    let first = words[0].len();
    assert_eq!(setting::plain_offset(&shown, first + 3), first + 1, "past the break: the space's byte");
    assert_eq!(setting::shown_offset(&shown, first + 1), first + 3, "the space's byte: the next line's start");
    let mut hard = setting_for("bruise", &[None; 4], 2);
    hard.set_text(Slot::Description, "aa bb\ncc");
    assert_eq!(hard.shown(Slot::Description), "aa bb\ncc", "a paragraph's own break kept");

    // A home learned narrower than the longest word opens at that word.
    let old = setting::Home { width: 1.0, ..setting::default_home(Slot::Description) };
    let opened = setting_for("bruise", &[None, None, Some(old), None], 2);
    let [x0, _, x1, _] = opened.bounds(Slot::Description);
    assert!(opened.home(Slot::Description).width > setting::MIN_WIDTH);
    let picture = opened.draw(Slot::Description, 1.0);
    assert!(picture.pixels.width() as f32 <= x1 - x0 + 2.0 * 0.6 * 26.0 + 2.0, "no word past the box");
}

/// Done when ([458]): in the window, the description's right handle drags
/// its box narrower; the field edits the face's lines; the Press seals the
/// face as drawn.
#[test]
fn a_narrowed_description_is_pressed_as_drawn() {
    let scratch = Scratch::new("reshape");
    let mut studio = studio(&scratch);
    studio.open_foundry();
    small_master(&mut studio);
    to_the_panel(&mut studio, 1);
    assert!(studio.draw_pressed().is_none(), "Enter: Continue to the type");
    let box_ = the_setting(&studio).bounds(Slot::Description);
    let lines = the_setting(&studio).lines(Slot::Description).len();
    let size = the_setting(&studio).size(Slot::Description);
    // Picked by a press on its body, then its right side dragged in.
    let (sx, sy) = studio.canvas.camera.to_screen(box_[0] + 4.0, box_[1] + 4.0);
    studio.press(sx, sy, false);
    studio.release();
    let mid = (box_[1] + box_[3]) / 2.0;
    let (sx, sy) = studio.canvas.camera.to_screen(box_[2], mid);
    studio.press(sx, sy, false);
    let (tx, ty) = studio.canvas.camera.to_screen(box_[2] - 320.0, mid);
    studio.moved(tx, ty);
    studio.release();
    let setting = the_setting(&studio);
    assert!(setting.lines(Slot::Description).len() > lines, "more lines");
    assert_eq!(setting.size(Slot::Description), size, "the same size");

    // The field: the face's lines, and a word typed into them.
    let (sx, sy) = studio.canvas.camera.to_screen(box_[0] + 4.0, box_[1] + 4.0);
    assert!(studio.type_double_clicked(sx, sy));
    let shown = studio.type_view().and_then(|view| view.editing).map(|editing| editing.text).expect("editing");
    assert!(shown.contains(setting::SOFT_BREAK), "{shown:?}");
    let typed = format!("Bruised {shown}");
    let caret = studio.type_edited(&typed, "Bruised ".len());
    let text = the_setting(&studio).text(Slot::Description).to_owned();
    assert!(text.starts_with("Bruised ") && !text.contains(setting::SOFT_BREAK));
    let shown = the_setting(&studio).shown(Slot::Description);
    assert_eq!(setting::plain_offset(&shown, caret), "Bruised ".len(), "the caret where it was typed");
    assert!(studio.end_edit());

    // The Press: the master is the face as drawn.
    let view = studio.type_view().expect("the type");
    let expected = crate::studio::laid(&zyme_format::flatten(&studio.canvas.piece.doc), view.drawn);
    assert!(studio.primary().is_none());
    let layers = &studio.canvas.piece.doc.layers;
    assert!(layers[0].pixels().as_raw() == expected.as_raw(), "the cast is the face as drawn");
}

/// A cast taken to the panel with a picture placed on plate `plate`, on
/// the 1× face, from the commission.
fn to_the_panel(studio: &mut Studio, plate: usize) {
    let work = studio.commission_chosen(3);
    run(studio, work);
    let work = studio.plate_taken(plate);
    run(studio, work);
    studio.tile(0);
    let work = studio.confirm_grid();
    run(studio, work);
}

fn the_setting(studio: &Studio) -> &setting::Setting {
    studio.foundry.as_ref().and_then(|foundry| foundry.setting.as_ref()).expect("the type set")
}

/// Done when ([368]): after the panel, Continue (or Enter) sets the type
/// in a dealt pair; it can be picked, dragged, edited, re-dealt and
/// inked; the Press seals a flat master that is the screen's type laid
/// over the art and plate, keeps it as the base, and remembers the homes,
/// which the next cast on the same plate starts from.
#[test]
fn the_type_is_set_and_the_press_seals_what_was_on_screen() {
    let scratch = Scratch::new("type");
    let mut studio = studio(&scratch);
    studio.open_foundry();
    small_master(&mut studio);
    to_the_panel(&mut studio, 1);
    assert_eq!(studio.panel().primary, crate::studio::CONTINUE);
    assert!(studio.draw_pressed().is_none(), "Enter: Continue to the type");
    assert!(!studio.selected() && studio.canvas.grips().is_none(), "nothing framed: the picture was never picked");
    let foundry = studio.foundry.as_ref().expect("open");
    assert_eq!(foundry.cast.phase(), Phase::TypeSetting);
    let pair = foundry.cast.type_fonts().cloned().expect("dealt");
    let panel = studio.panel();
    assert_eq!((panel.title.as_str(), panel.primary.as_str()), ("THE TYPE", crate::studio::PRESS));
    assert!(row(&studio, "refont").is_some() && row(&studio, "ink").is_some() && row(&studio, "plate-hue").is_some());
    let style = format!("Dealt style: {}", pair.style);
    assert!(panel.controls.iter().any(|row| matches!(row, Control::Hint(text) if text.starts_with(&style))));
    assert_eq!(studio.type_view().expect("the type").drawn.len(), 4, "name, type line, description, mark");
    assert!(!studio.undo(false), "the type has no undo");

    // A press on the name picks it, and a drag takes it 10 face pixels on.
    let name = the_setting(&studio).bounds(Slot::Name);
    let (sx, sy) = studio.canvas.camera.to_screen(name[0] + 4.0, name[1] + 4.0);
    studio.press(sx, sy, false);
    let (tx, ty) = studio.canvas.camera.to_screen(name[0] + 14.0, name[1] + 4.0);
    studio.moved(tx, ty);
    studio.release();
    assert_eq!(the_setting(&studio).selected, Some(Slot::Name));
    assert!((the_setting(&studio).home(Slot::Name).left - 60.0).abs() < 0.01);
    assert!(studio.selected() && studio.arrangeable());
    assert!(studio.arrange_key(crate::studio::Arranging::Nudge(0, 2)));
    assert!((the_setting(&studio).home(Slot::Name).top - 50.0).abs() < 0.01);
    // A double-click edits it; the field's text comes back.
    let (sx, sy) = studio.canvas.camera.to_screen(name[0] + 14.0, name[1] + 8.0);
    assert!(studio.type_double_clicked(sx, sy));
    assert!(studio.type_view().and_then(|view| view.editing).is_some_and(|editing| !editing.lines));
    studio.type_edited("Ghost of a ghost", 0);
    assert!(studio.end_edit());
    // Ink the name bone, alone.
    studio.control(Input::Choose { key: "ink-bone", option: 0 });
    let setting = the_setting(&studio);
    assert_eq!(setting.text(Slot::Name), "Ghost of a ghost");
    assert_eq!((setting.ink(Slot::Name), setting.ink(Slot::TypeLine)), (setting::BONE, setting::INK));
    let home = setting.home(Slot::Name);
    // N: the faces dealt again until they change, the slots kept.
    let redealt = (0..20).any(|_| {
        assert!(studio.redeal_fonts());
        studio.foundry.as_ref().and_then(|foundry| foundry.cast.type_fonts()) != Some(&pair)
    });
    assert!(redealt, "another pair dealt");
    assert_eq!(
        (the_setting(&studio).home(Slot::Name), the_setting(&studio).text(Slot::Name)),
        (home, "Ghost of a ghost")
    );

    // The Press: the screen's pictures laid over the art and the plate.
    let view = studio.type_view().expect("the type");
    let expected = crate::studio::laid(&zyme_format::flatten(&studio.canvas.piece.doc), view.drawn);
    assert!(studio.primary().is_none());
    let foundry = studio.foundry.as_ref().expect("open");
    assert_eq!(foundry.cast.phase(), Phase::Working);
    assert_eq!(foundry.cast.history().last(), Some(&Event::Press));
    assert!(studio.type_view().is_none() && foundry.setting.is_none());
    let layers = &studio.canvas.piece.doc.layers;
    assert_eq!(layers.len(), 1, "one flat raster");
    assert!(layers[0].pixels().as_raw() == expected.as_raw(), "the master is what was on screen");
    assert!(foundry.base.as_ref().is_some_and(|base| base.as_raw() == expected.as_raw()), "the base kept");
    assert!(!studio.can_undo().0, "no history past the Press");
    assert_eq!(studio.panel().title, "THE WORKING DECK");
    let bone =
        (0..60).any(|dy| expected.get_pixel((home.left + 12.0) as u32, home.top as u32 + dy).0[..3] == setting::BONE);
    assert!(bone, "the bone name pressed into the face");

    // The next cast on the same plate starts the name where it was sealed;
    // another plate starts at the default.
    for (plate, wanted) in [(1, home), (0, setting::default_home(Slot::Name))] {
        studio.restart_pressed();
        to_the_panel(&mut studio, plate);
        studio.primary();
        assert_eq!(the_setting(&studio).home(Slot::Name), wanted);
    }
}

/// The working deck's make-up (`FOUNDRY_CARDS`): 14 cards, Stamp at three,
/// Char and Rails at two, the rest at one, shuffled at the Press from the
/// cast's dice. Nothing is dealt before the Press; a deal with a card in
/// hand is refused; a commit with none is.
#[test]
fn the_working_deck_is_fourteen_graffiti_cards() {
    let mut cast = pressed(369);
    assert_eq!(cast.phase(), Phase::Working);
    assert_eq!(cast.remaining(), 14);
    let mut counts: Vec<(&str, usize)> =
        WORKING_DECK.iter().map(|&(id, _)| (id, cast.deck.iter().filter(|&&card| card == id).count())).collect();
    counts.sort_unstable();
    let mut wanted = WORKING_DECK.to_vec();
    wanted.sort_unstable();
    assert_eq!(counts, wanted);
    assert_eq!(WORKING_DECK.iter().map(|&(_, copies)| copies).sum::<usize>(), 14);
    assert!(!cast.deck.contains(&PROOF), "no Proof before the third round");
    assert_eq!(pressed(369).deck, cast.deck, "a seed shuffles the same deck");
    assert!(!cast.apply(Action::Commit), "nothing in hand");
    assert!(cast.apply(Action::Deal));
    assert!(cast.current().is_some() && !cast.apply(Action::Deal), "one card in hand");
    assert_eq!(cast.progress().as_deref(), Some("round 1 of 3"));

    let mut early = Cast::new(1);
    assert!(!early.apply(Action::Deal) && !early.apply(Action::Commit), "no rounds before the Press");
}

/// A cast taken through the Press by its rules alone, for a run of two.
fn pressed(seed: u64) -> Cast {
    let mut cast = Cast::new(seed);
    cast.apply(Action::ChooseCommission("ghost".into()));
    cast.apply(Action::SetPlateOffer(vec![plate("01.png")]));
    cast.apply(Action::SetRunSize(2));
    cast.apply(Action::TakePlate("01.png".into()));
    cast.apply(Action::SetPanelGrid(vec!["/in/a.png".into()]));
    cast.apply(Action::PickPanel("/in/a.png".into()));
    cast.apply(Action::EndPanel);
    assert!(cast.apply(Action::Press));
    cast
}

/// The Proofs (`COMMIT`): after the third round two are shuffled into
/// what remains, and from there the first dealt ends the cast at once.
/// The run goes on to its next impression with a fresh deck, and no
/// further than its size.
#[test]
fn the_proofs_go_in_after_round_three_and_end_the_cast() {
    for seed in 0..20 {
        let mut cast = pressed(seed);
        for round in 1..=3 {
            assert!(!cast.proofs_shuffled());
            assert!(cast.apply(Action::Deal));
            let card = cast.current().expect("a card");
            assert_ne!(card, PROOF);
            assert!(cast.apply(Action::Commit));
            assert_eq!(cast.history().last(), Some(&Event::Card { id: card }));
            assert_eq!(cast.rounds(), round);
        }
        assert!(cast.proofs_shuffled());
        assert_eq!(cast.remaining(), 14 - 3 + PROOFS);
        assert_eq!(cast.deck.iter().filter(|&&card| card == PROOF).count(), PROOFS);
        assert_eq!(cast.progress().as_deref(), Some("late: the Proofs are in the deck"));
        let mut deals = 0;
        while cast.phase() == Phase::Working {
            assert!(cast.apply(Action::Deal));
            deals += 1;
            if cast.phase() == Phase::Working {
                assert!(cast.apply(Action::Commit));
            }
        }
        assert!(deals <= 14 - 3 + 1, "a Proof comes up before the deck runs out");
        assert_eq!((cast.phase(), cast.current()), (Phase::Complete, Some(PROOF)));
        assert_eq!(cast.history().last(), Some(&Event::Proof));
        assert!(!cast.apply(Action::Deal) && !cast.apply(Action::Commit), "the cast is over");

        // The run of two: the next impression, a fresh deck, then no more.
        assert_eq!((cast.impression(), cast.run()), (1, 2));
        assert!(cast.apply(Action::NextImpression));
        assert_eq!((cast.phase(), cast.impression(), cast.rounds(), cast.remaining()), (Phase::Working, 2, 0, 14));
        assert!(!cast.proofs_shuffled() && cast.current().is_none());
        assert_eq!(cast.history().last(), Some(&Event::Impression { index: 2 }));
        while cast.phase() == Phase::Working {
            cast.apply(Action::Deal);
            if cast.phase() == Phase::Working {
                cast.apply(Action::Commit);
            }
        }
        assert!(!cast.apply(Action::NextImpression), "the run is complete");
    }
}

/// The casts' names (the server's `/api/foundry/export`): `<id>_<stamp>`,
/// with `_i<N>` only in a run larger than one, each face beside its
/// `_master`; an id that isn't plain is `card`; the drop-in name is the
/// card's own face, or its copy's past the first impression. The casts
/// folder is the one named, else `foundry/` in the output folder.
#[test]
fn a_cast_is_named_by_its_id_impression_and_moment() {
    let stamp = "20261129_143005";
    assert_eq!(casts::stem("ghost", 1, 1, stamp), "ghost_20261129_143005");
    assert_eq!(casts::stem("stashReturn", 2, 3, stamp), "stashReturn_i2_20261129_143005");
    assert_eq!(casts::stem("../x", 1, 1, stamp), "card_20261129_143005");
    assert_eq!(
        casts::names("ghost_i1_20261129_143005"),
        ("ghost_i1_20261129_143005.png".to_owned(), "ghost_i1_20261129_143005_master.png".to_owned())
    );
    assert_eq!((casts::drop_in("ghost", 1), casts::drop_in("ghost", 2)), ("ghost.png".into(), "ghost.2.png".into()));
    let scratch = Scratch::new("casts-folder");
    let settings = scratch.0.join("deck.json");
    let output = scratch.0.join("out");
    assert_eq!(casts::folder(Some(&settings), &output, None), output.join("foundry"), "by default");
    panel::store(Some(&settings), "casts", zyme_io::settings::Value::from("~/Casts"));
    assert_eq!(casts::folder(Some(&settings), &output, Some(&scratch.0)), scratch.0.join("Casts"));
}

/// The corner cut (`cardCorners.js`): a radius of 5% of the width, each
/// corner's pixels kept by how much the rounded rectangle covers them,
/// the rest untouched.
#[test]
fn a_cast_s_corners_are_cut_at_five_percent() {
    let mut face = RgbaImage::from_pixel(200, 280, Rgba([10, 20, 30, 255]));
    casts::round_corners(&mut face);
    let alpha = |x, y| face.get_pixel(x, y).0[3];
    for (x, y) in [(0, 0), (199, 0), (0, 279), (199, 279), (1, 1)] {
        assert_eq!(alpha(x, y), 0, "({x}, {y}) is cut");
    }
    let edge = alpha(2, 3);
    assert!(edge > 0 && edge < 255, "a smooth edge: {edge}");
    for (x, y) in [(10, 0), (0, 10), (100, 140), (5, 5), (185, 279)] {
        assert_eq!(alpha(x, y), 255, "({x}, {y}) is kept");
    }
    assert_eq!(face.get_pixel(100, 140).0[..3], [10, 20, 30]);
}

/// Done when ([369]): a pressed face is worked through rounds, one card
/// a round from the working deck, each baked into the face, until a Proof
/// ends it; the face and its master land in the casts folder with the
/// right names and cut corners; a run of 2 gives two impressions from one
/// base, then another cast. On the 1× face, so it runs in moments.
#[test]
fn a_pressed_face_is_worked_to_a_proof_and_cast() {
    let scratch = Scratch::new("rounds");
    let mut studio = studio(&scratch);
    studio.open_foundry();
    small_master(&mut studio);
    let work = studio.commission_chosen(0);
    run(&mut studio, work);
    studio.control(Input::Choose { key: "run", option: 1 });
    let work = studio.plate_taken(1);
    run(&mut studio, work);
    studio.tile(0);
    let work = studio.confirm_grid();
    run(&mut studio, work);
    studio.primary();
    studio.primary();
    let base = studio.foundry.as_ref().and_then(|foundry| foundry.base.clone()).expect("the base");
    let casts = scratch.0.join("out").join("foundry");

    for impression in 1..=2 {
        let panel = studio.panel();
        assert_eq!((panel.title.as_str(), panel.lines[0].text.as_str()), ("THE WORKING DECK", "round 1 of 3"));
        let dock = studio.dock();
        assert!(dock.shown && dock.enabled && dock.face.is_none());
        assert_eq!((dock.count.as_str(), dock.action.as_str()), ("14 cards remain", "Draw the next card"));
        assert!(zyme_format::flatten(&studio.canvas.piece.doc).as_raw() == base.as_raw(), "from the base");
        let mut rounds = 0;
        for _ in 0..40 {
            // A card's grid takes its first picture; else the deck is drawn.
            if studio.grid.is_some() {
                studio.tile(0);
                let work = studio.confirm_grid();
                run(&mut studio, work);
                continue;
            }
            if studio.proofed() {
                break;
            }
            if let Some(card) = studio.dealt() {
                let panel = studio.panel();
                assert_eq!((panel.title.as_str(), panel.name.as_str()), ("THIS ROUND", card.name()));
                assert_eq!(studio.dock().face.map(|face| face.id), Some(card.id), "face up beside the deck");
                assert!(WORKING_DECK.iter().any(|&(id, _)| id == card.id));
                rounds += 1;
            }
            assert!(studio.can_draw(), "the round can be committed");
            let work = studio.draw_pressed();
            run(&mut studio, work);
            assert_eq!(studio.canvas.piece.size(), FACE);
        }
        assert!(studio.proofed(), "a Proof came up");
        assert!(rounds >= 3, "three rounds before any Proof: {rounds}");
        let cast = &studio.foundry.as_ref().expect("open").cast;
        assert_eq!(cast.impression(), impression);
        let panel = studio.panel();
        assert_eq!(panel.title, format!("THE PROOF · {impression} OF 2"));
        assert_eq!(panel.card.map(|face| face.id), Some(PROOF));
        assert!(!studio.dock().shown, "no dock on the Proof");
        let saved = panel.saved.clone().expect("written");
        let name = saved.file_name().and_then(|name| name.to_str()).expect("a name").to_owned();
        let id = cast.commission().expect("commissioned").id;
        assert!(name.starts_with(&format!("{id}_i{impression}_")) && name.ends_with(".png"), "{name}");
        assert_eq!(saved.parent(), Some(casts.as_path()), "the casts folder");
        let master = casts.join(name.replace(".png", "_master.png"));
        assert!(master.is_file(), "the master beside it");
        for file in [&saved, &master] {
            let written = image::open(file).expect("a PNG").to_rgba8();
            assert_eq!(written.dimensions(), FACE, "the 1× face, and its master at 1×");
            assert_eq!(written.get_pixel(0, 0).0[3], 0, "the corner cut");
            assert_eq!(written.get_pixel(372, 520).0[3], 255);
        }
        let drop_in = if impression == 1 { format!("{id}.png") } else { format!("{id}.2.png") };
        assert!(panel.saved_note.contains(&drop_in), "{}", panel.saved_note);
        assert!(studio.cast_thumb().is_some());
        let wanted = if impression == 1 { crate::studio::NEXT_IMPRESSION } else { crate::studio::CAST_ANOTHER };
        assert_eq!(panel.primary, wanted);
        // Enter is the primary here.
        assert!(studio.draw_pressed().is_none());
    }
    let written = fs::read_dir(&casts).expect("casts").count();
    assert_eq!(written, 4, "two impressions, two files each");
    let phase = studio.foundry.as_ref().map(|foundry| foundry.cast.phase());
    assert_eq!(phase, Some(Phase::Commission), "then another cast");
}
