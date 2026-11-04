//! Shotgun's studio, driven without a window: holes always fit, the seed
//! makes a blast repeatable, aiming clusters it, and Export writes exactly
//! the blast on screen into Shotgun's own output folder.

use super::*;
use blast::{SIZES, fire, spread};

fn scratch(name: &str) -> (Config, PathBuf) {
    let dir = std::env::temp_dir().join(format!("zyme-shotgun-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch");
    (Config::at(dir.join("config/io.json"), dir.join("Zyme")), dir)
}

/// A picture whose every pixel is different, so a crop says where it was.
fn gradient(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        image::Rgba([(x % 256) as u8, (y % 256) as u8, ((x / 256 + y / 256) % 256) as u8, 255])
    })
}

fn studio_with(pixels: RgbaImage) -> Studio {
    let mut studio = Studio::new(None, fastrand::Rng::with_seed(49));
    assert!(studio.land(Path::new("/somewhere/collage.zyme"), Ok(pixels)));
    studio
}

fn inside(hole: &Hole, width: u32, height: u32) -> bool {
    hole.side >= 1 && hole.x + hole.side <= width && hole.y + hole.side <= height
}

#[test]
fn holes_fit_and_keep_to_their_sizes() {
    for (width, height) in [(800, 600), (300, 1200), (17, 17), (1, 50)] {
        for seed in 0..50 {
            let aim = Aim { count: 64, min_size: 10.0, max_size: 40.0, ..Aim::default() };
            let holes = fire(width, height, &aim, seed);
            assert_eq!(holes.len(), 64);
            let short = width.min(height) as f32;
            for hole in &holes {
                assert!(inside(hole, width, height), "{hole:?} in {width} × {height}");
                let side = hole.side as f32;
                assert!(
                    side >= (0.1 * short).round().max(1.0) && side <= (0.4 * short).round().max(1.0),
                    "{hole:?} of {short}"
                );
            }
            // Aimed anywhere, even off the picture, every hole still fits.
            for at in [(0.0, 0.0), (width as f32, height as f32), (width as f32 / 2.0, -500.0)] {
                for choke in [0.0, 0.5, 1.0] {
                    let aimed = Aim { at: Some(at), choke, ..aim };
                    assert!(fire(width, height, &aimed, seed).iter().all(|h| inside(h, width, height)));
                }
            }
        }
    }
    // The count is held to 1–64, and min and max either way round.
    assert_eq!(fire(100, 100, &Aim { count: 0, ..Aim::default() }, 1).len(), 1);
    assert_eq!(fire(100, 100, &Aim { count: 500, ..Aim::default() }, 1).len(), 64);
    let swapped = fire(100, 100, &Aim { min_size: 50.0, max_size: 20.0, ..Aim::default() }, 1);
    assert!(swapped.iter().all(|h| (20..=50).contains(&h.side)));
    let full = fire(100, 60, &Aim { min_size: 100.0, max_size: 100.0, ..Aim::default() }, 1);
    assert!(full.iter().all(|h| h.side == 60 && h.y == 0));
}

#[test]
fn the_seed_lays_the_same_blast() {
    let aim = Aim::default();
    assert_eq!(fire(640, 480, &aim, 7), fire(640, 480, &aim, 7));
    assert_ne!(fire(640, 480, &aim, 7), fire(640, 480, &aim, 8));

    let mut studio = studio_with(gradient(640, 480));
    assert!(studio.holes.is_empty(), "nothing shows before Fire");
    assert!(studio.fire());
    let first = studio.holes.clone();
    assert_eq!(first.len(), blast::COUNT as usize);
    // Fire again, and a setting nudged and put back: the same shot.
    studio.fire();
    assert_eq!(studio.holes, first);
    studio.set_aim(20.0, 10.0, 35.0, 0.5);
    assert_eq!(studio.holes.len(), 20);
    studio.set_aim(12.0, 10.0, 35.0, 0.5);
    assert_eq!(studio.holes, first, "the seed, not the settings, lays the shot");
    // Reroll is a new shot.
    studio.reroll();
    assert_ne!(studio.holes, first);
}

#[test]
fn aiming_clusters_and_choke_tightens() {
    let (width, height) = (2000, 2000);
    let at = (1400.0, 600.0);
    let mean_distance = |aim: &Aim| {
        let holes: Vec<Hole> = (0..20).flat_map(|seed| fire(width, height, aim, seed)).collect();
        let total: f32 = holes
            .iter()
            .map(|h| {
                let (cx, cy) = (h.x as f32 + h.side as f32 / 2.0, h.y as f32 + h.side as f32 / 2.0);
                ((cx - at.0).powi(2) + (cy - at.1).powi(2)).sqrt()
            })
            .sum();
        total / holes.len() as f32
    };
    let small = Aim { count: 64, min_size: 2.0, max_size: 5.0, ..Aim::default() };
    let whole = mean_distance(&small);
    let loose = mean_distance(&Aim { at: Some(at), choke: 0.0, ..small });
    let tight = mean_distance(&Aim { at: Some(at), choke: 1.0, ..small });
    assert!(tight < loose && loose < whole, "tight {tight}, loose {loose}, whole {whole}");
    // Choke 1: about a twentieth of the short side (σ√(π/2) on average).
    assert!(tight < spread(2000.0, 1.0) * 1.6, "{tight}");

    // A click aims a new blast; Esc scatters it again with the same seed.
    let mut studio = studio_with(gradient(400, 300));
    assert!(studio.aim_at(100.0, 80.0));
    assert!(studio.fired);
    assert_eq!(studio.aim.at, Some((100.0, 80.0)));
    let seed = studio.seed;
    assert_eq!(studio.key("\u{1b}", false, false), Then::Show);
    assert_eq!(studio.aim.at, None);
    assert_eq!(studio.seed, seed);
    assert_eq!(studio.holes, fire(400, 300, &studio.aim, seed));
    assert_eq!(studio.key("\u{1b}", false, false), Then::Nothing, "nothing left to scatter");
    // A click past the edge aims at the edge.
    studio.aim_at(-50.0, 9000.0);
    assert_eq!(studio.aim.at, Some((0.0, 300.0)));
}

#[test]
fn keys() {
    let mut studio = Studio::new(None, fastrand::Rng::with_seed(1));
    assert_eq!(studio.key("i", false, false), Then::Import);
    assert_eq!(studio.key("o", true, false), Then::Open);
    assert_eq!(studio.key("e", true, false), Then::Export);
    assert_eq!(studio.key("\u{1b}", false, true), Then::CloseSettings);
    assert_eq!(studio.key("f", false, false), Then::Show);
    assert!(studio.status.starts_with("Import or open"), "{}", studio.status);
    assert_eq!(studio.key("x", false, false), Then::Nothing);
    assert_eq!(studio.key("o", false, false), Then::Nothing);
}

#[test]
fn crops_take_what_the_hole_covers() {
    let picture = gradient(600, 400);
    let hole = Hole { x: 37, y: 120, side: 80 };
    let same = blast::crop(&picture, hole, 80);
    assert_eq!(same.dimensions(), (80, 80));
    assert_eq!(same.get_pixel(0, 0), picture.get_pixel(37, 120));
    assert_eq!(same.get_pixel(79, 79), picture.get_pixel(116, 199));
    for size in SIZES {
        assert_eq!(blast::crop(&picture, hole, size).dimensions(), (size, size));
    }
}

/// Shotgun joins io.json as `shotgun`; Import draws from its input, a
/// `.zyme` flattened; nothing is written before Export, and Export writes
/// the blast on screen into `~/Zyme/shotgun_output`, sorted together.
#[test]
fn exports_the_blast_into_its_own_output_folder() {
    let (config, dir) = scratch("export");
    let (io, error) = config.join(SLUG, true);
    assert!(error.is_none());
    let entry = &config.read().expect("read")[SLUG];
    assert_eq!(entry.input, Some(dir.join("Zyme/Default")));
    let output = dir.join("Zyme/shotgun_output");
    assert_eq!(entry.output, output);
    assert!(output.is_dir(), "joining makes the output folder");

    let mut piece = zyme_format::Document::new(320, 240);
    piece.layers.push(zyme_format::Layer::new("ground", gradient(320, 240)));
    let piece_at = dir.join("Zyme/Default/mine.zyme");
    zyme_format::save_as(&piece_at, &mut piece).expect("save");

    let mut studio = Studio::new(Some(io), fastrand::Rng::with_seed(83));
    let drawn = studio.draw().expect("draw").expect("the piece");
    assert_eq!(drawn.path, piece_at);
    assert!(studio.land(&drawn.path, read(&drawn.path)));
    let source = studio.source.as_ref().expect("source");
    assert_eq!(source.name, "mine");
    assert_eq!(source.pixels.get_pixel(10, 20), gradient(320, 240).get_pixel(10, 20), "the piece flattened");

    assert!(studio.export("x".to_owned()).is_none(), "nothing to export before Fire");
    assert!(studio.status.starts_with("Fire first"));
    studio.set_aim(7.0, 10.0, 30.0, 0.5);
    studio.fire();
    studio.size = 512;
    let job = studio.export("20261025-120000".to_owned()).expect("a job");
    assert!(studio.export("again".to_owned()).is_none(), "one export at a time");
    assert_eq!(job.folder, output);
    let result = job.run();
    let exported = result.clone().expect("written");
    assert_eq!(exported.unrecorded, None);
    let written = exported.written;
    studio.exported(&job.folder, result);
    assert!(!studio.exporting);
    assert!(studio.status.starts_with("Exported 7 to"), "{}", studio.status);

    let mut names: Vec<String> = std::fs::read_dir(&output)
        .expect("output")
        .map(|e| e.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    let mut expected: Vec<String> = (1..=7).map(|n| format!("mine-20261025-120000-{n:02}.png")).collect();
    expected.insert(0, zyme_io::LIBRARY_FILE.to_owned());
    assert_eq!(names, expected);

    // Each crop records the piece it was shot from, and which hole.
    let sidecar: serde_json::Value =
        serde_json::from_slice(&std::fs::read(output.join(zyme_io::LIBRARY_FILE)).expect("sidecar")).expect("json");
    let first = &sidecar["derived"]["mine-20261025-120000-01.png"];
    let piece_from = piece_at.canonicalize().expect("canonical").display().to_string();
    assert_eq!(first["from"], piece_from.as_str());
    let hole = studio.holes[0];
    assert_eq!(first["how"], format!("zyme-shotgun crop {},{} {}px", hole.x, hole.y, hole.side).as_str());
    assert_eq!(sidecar["derived"].as_object().map(serde_json::Map::len), Some(7));
    for (path, &hole) in written.iter().zip(&studio.holes) {
        let crop = image::open(path).expect("png").to_rgba8();
        assert_eq!(crop.dimensions(), (512, 512));
        assert_eq!(crop, blast::crop(&studio.source.as_ref().expect("source").pixels, hole, 512), "the hole on screen");
    }

    // The same second again: the stamp steps aside rather than overwrite.
    let again = studio.export("20261025-120000".to_owned()).expect("a job").run().expect("written").written;
    assert_eq!(again[0].file_name().and_then(|n| n.to_str()), Some("mine-20261025-120000-2-01.png"));
    assert_eq!(std::fs::read_dir(&output).expect("output").count(), 15, "14 crops and the sidecar");

    // A missing output folder is made again, not swapped for home.
    std::fs::remove_dir_all(&output).expect("remove");
    studio.exporting = false;
    let job = studio.export("20261025-120001".to_owned()).expect("a job");
    assert_eq!(job.folder, output);
    assert_eq!(job.run().expect("written").written.len(), 7);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_wont_read_says_so() {
    let mut studio = Studio::new(None, fastrand::Rng::with_seed(2));
    let missing = Path::new("/nowhere/at-all.png");
    assert!(!studio.land(missing, read(missing)));
    assert!(studio.source.is_none());
    assert!(studio.status.starts_with("Couldn't read at-all"), "{}", studio.status);
}
