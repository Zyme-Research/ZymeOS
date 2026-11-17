//! Matte's window driven without a window or the model: pictures taken in
//! and waiting, some taken out, the rest cut by a stand-in mask after Cut, left out and kept, the edge moved, and Export
//! writing exactly the kept cut-outs, as `--run` writes them, into the
//! output folder or a cutout library with their lineage.

use std::fs;
use std::sync::atomic::Ordering;

use image::{GrayImage, Luma, Rgba, RgbaImage};
use zyme_io::Config;

use super::*;
use crate::SLUG;

fn scratch(name: &str) -> (Config, PathBuf) {
    let dir = std::env::temp_dir().join(format!("zyme-matte-review-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("scratch");
    let dir = dir.canonicalize().expect("canonical");
    (Config::at(dir.join("config/io.json"), dir.join("Zyme")), dir)
}

fn review(config: Config) -> Review {
    let (io, error) = config.join(SLUG, true);
    assert!(error.is_none(), "{error:?}");
    Review::new(Some(io))
}

/// A dark disc on a light ground.
fn disc(width: u32, height: u32) -> RgbaImage {
    let (cx, cy, r) = (width as f32 / 2.0, height as f32 / 2.0, width.min(height) as f32 / 4.0);
    RgbaImage::from_fn(width, height, |x, y| {
        if (x as f32 - cx).hypot(y as f32 - cy) < r { Rgba([170, 30, 30, 255]) } else { Rgba([235, 235, 230, 255]) }
    })
}

/// The stand-in model: the disc at 255, a soft ring round it out to half
/// its radius again at 40, and the model's haze at 8 everywhere else.
fn stand_in(image: &RgbaImage) -> Result<GrayImage, String> {
    let (width, height) = image.dimensions();
    let (cx, cy, r) = (width as f32 / 2.0, height as f32 / 2.0, width.min(height) as f32 / 4.0);
    Ok(GrayImage::from_fn(width, height, |x, y| {
        let d = (x as f32 - cx).hypot(y as f32 - cy);
        Luma([if d < r {
            255
        } else if d < 1.5 * r {
            40
        } else {
            8
        }])
    }))
}

/// A stand-in that finds nothing but haze.
fn nothing(image: &RgbaImage) -> Result<GrayImage, String> {
    Ok(GrayImage::from_pixel(image.width(), image.height(), Luma([8])))
}

/// What the worker would send for each job, cut with `mask`.
fn cut_jobs(review: &mut Review, jobs: Vec<Job>, mask: fn(&RgbaImage) -> Result<GrayImage, String>) {
    for job in jobs {
        let result = cut_one(&job.path, mask);
        review.heard(Event::Cut { batch: job.batch, id: job.id, result });
    }
}

/// Cut clicked, and the worker done with everything it sent.
fn cut_all(review: &mut Review, mask: fn(&RgbaImage) -> Result<GrayImage, String>) {
    let jobs = review.cut();
    cut_jobs(review, jobs, mask);
}

fn listing(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .expect("folder")
        .map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn sidecar(dir: &Path) -> serde_json::Value {
    serde_json::from_slice(&fs::read(dir.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json")
}

#[test]
fn cutouts_show_as_they_come_and_only_the_kept_ones_export_with_lineage() {
    let (config, root) = scratch("export");
    let pictures = root.join("pictures");
    fs::create_dir_all(pictures.join("sub")).expect("folders");
    for name in ["cat", "dog", "sub/owl"] {
        disc(200, 160).save(pictures.join(format!("{name}.png"))).expect("a picture");
    }
    let mut review = review(config);
    let output = review.folder().expect("Matte's output folder");
    assert_eq!(output, root.join("Matte"));

    let looks = review.add(std::slice::from_ref(&pictures));
    assert_eq!(looks.len(), 3, "the folder walked, subfolders too");
    assert_eq!(review.items.len(), 3);
    assert!(review.items.iter().all(|item| matches!(item.state, State::Waiting) && item.kept));
    assert_eq!(review.status, "3 waiting. Click one to take it out, or Cut them.");
    assert!(!review.can_export(), "nothing cut yet");
    assert!(review.can_cut());
    // The same folder again takes nothing twice.
    assert!(review.add(std::slice::from_ref(&pictures)).is_empty());
    assert_eq!(review.items.len(), 3);
    let jobs = review.cut();
    assert_eq!(review.status, "Cutting 1 of 3…");
    assert!(!review.can_cut(), "nothing left waiting");

    // One cut-out lands: its tile shows, on its own revision.
    let mut jobs = jobs.into_iter();
    let first = jobs.next().expect("a job");
    let at = review.items.iter().position(|item| item.id == first.id).expect("its tile");
    let before = review.items[at].revision;
    review.heard(Event::Cut { batch: first.batch, id: first.id, result: cut_one(&first.path, stand_in) });
    let shown = review.items[at].shown.as_ref().expect("its cut-out shows");
    assert!(review.items[at].revision > before);
    // Trimmed to the ring at the default edge, as --run trims.
    let (r, ring) = (40.0_f32, 60);
    assert!(shown.width() <= 2 * ring + 2 && shown.width() >= 2 * r as u32, "{:?}", shown.dimensions());
    assert_eq!(review.status, "Cutting 2 of 3…");
    cut_jobs(&mut review, jobs.collect(), stand_in);
    assert!(review.status.starts_with("3 cutouts"), "{}", review.status);

    // A click leaves the owl out, and a second puts it back, and a third out.
    let owl = review.items.iter().position(|item| item.name == "owl").expect("the owl");
    assert!(review.toggle(owl));
    assert!(!review.items[owl].kept);
    assert!(review.toggle(owl));
    assert!(review.items[owl].kept);
    assert!(review.toggle(owl));
    assert_eq!(review.kept().len(), 2);

    let job = review.export("20261110-120000".to_owned()).expect("an export");
    assert!(review.exporting && !review.can_export(), "one at a time");
    assert_eq!(job.folder, output);
    let done = job.run();
    review.exported(&job.folder, &done);
    assert!(!review.exporting);
    assert_eq!(done.cutouts, 2);
    assert!(done.failed.is_empty() && done.unrecorded.is_none(), "{done:?}");
    assert!(review.status.starts_with("Exported 2 cutouts to "), "{}", review.status);
    assert_eq!(
        listing(&output),
        [".zyme-library.json", "cat-20261110-120000.png", "dog-20261110-120000.png"],
        "the kept ones only, named as --run names them, no part-files"
    );
    let record = sidecar(&output);
    let cat = pictures.join("cat.png").display().to_string();
    assert_eq!(record["derived"]["cat-20261110-120000.png"]["from"], cat.as_str());
    assert_eq!(record["derived"]["cat-20261110-120000.png"]["how"], "zyme-matte u2netp");
    assert!(record["derived"].get("owl-20261110-120000.png").is_none());
    // What was written is the cut-out the tile showed, at full size.
    let written = image::open(output.join("cat-20261110-120000.png")).expect("a PNG").to_rgba8();
    let expected =
        zyme_matte::cut(&disc(200, 160), &stand_in(&disc(200, 160)).expect("mask"), true).expect("a cut-out");
    assert_eq!(written, expected, "at the default edge, --run's pixels");
    assert_eq!(written.get_pixel(0, 0).0[3], 8, "the haze in the trimmed corner is kept, as --run keeps it");
    assert!(written.pixels().any(|pixel| pixel.0[3] == 40), "the ring is kept");

    // Exporting again steps aside from the names taken, as --run does.
    let again = review.export("20261110-120000".to_owned()).expect("an export").run();
    assert_eq!(again.files, vec![output.join("cat-20261110-120000-2.png"), output.join("dog-20261110-120000-2.png")]);
}

#[test]
fn the_edge_redraws_from_the_kept_mask_and_a_picture_with_none_is_said() {
    let (config, root) = scratch("edge");
    disc(200, 160).save(root.join("cat.png")).expect("a picture");
    RgbaImage::from_pixel(50, 50, Rgba([235, 235, 230, 255])).save(root.join("blank.png")).expect("a picture");
    let mut review = review(config);
    review.add(&[root.join("cat.png")]);
    cut_all(&mut review, stand_in);
    review.add(&[root.join("blank.png")]);
    cut_all(&mut review, nothing);
    let (cat, blank) = (0, 1);

    assert!(review.items[blank].shown.is_none(), "no subject: no cut-out to show");
    assert!(!review.toggle(blank), "nothing to leave out");
    assert_eq!(review.kept().len(), 1);

    let wide = review.items[cat].shown.as_ref().expect("shown").dimensions();
    let revision = review.items[cat].revision;
    // Over the ring's 40: trimmed to the disc alone, redrawn, no model run.
    assert!(review.set_edge(41));
    assert!(!review.set_edge(41), "the same edge changes nothing");
    let tight = review.items[cat].shown.as_ref().expect("shown").dimensions();
    assert!(tight.0 < wide.0 && tight.1 < wide.1, "{tight:?} inside {wide:?}");
    assert!(review.items[cat].revision > revision);
    // Untrimmed, it's the picture's (small) size.
    assert!(review.set_trim(false));
    assert_eq!(review.items[cat].shown.as_ref().expect("shown").dimensions(), (200, 160));
    assert!(review.set_trim(true));

    // The mask written beside it is the edged one, at full size.
    review.mask = true;
    let done = review.export("20261110-130000".to_owned()).expect("an export").run();
    assert_eq!(done.cutouts, 1);
    let output = root.join("Matte");
    let mask = image::open(output.join("cat-20261110-130000-mask.png")).expect("the mask").to_luma8();
    assert_eq!(mask.dimensions(), (200, 160));
    assert_eq!(mask.get_pixel(0, 0).0[0], 0, "the haze dropped");
    assert_eq!(mask.get_pixel(100, 80).0[0], 255);
    assert!(mask.pixels().all(|value| value.0[0] == 0 || value.0[0] == 255), "the ring dropped under 41");
    let cutout = image::open(output.join("cat-20261110-130000.png")).expect("the cut-out").to_rgba8();
    assert_eq!(cutout.dimensions(), tight, "the small copy's trim is the full one's (no shrinking under 360)");
    assert_eq!(sidecar(&output)["derived"]["cat-20261110-130000-mask.png"]["how"], "zyme-matte u2netp mask");
    review.exported(&output, &done);
    review.mask = false;

    // Above the cat's peak, nothing's left to keep.
    assert!(review.set_edge(254));
    assert!(review.items[cat].shown.is_some(), "255 is still over 254");
    if let State::Cut(cutout) = &mut review.items[cat].state {
        cutout.peak = 200;
    }
    assert!(review.set_edge(201));
    assert!(review.items[cat].shown.is_none());
    assert!(review.export("x".to_owned()).is_none());
    assert_eq!(review.status, "Nothing kept to export.");
}

#[test]
fn export_goes_into_a_named_cutout_library() {
    let (config, root) = scratch("library");
    disc(120, 120).save(root.join("cat.png")).expect("a picture");
    let mut review = review(config);
    review.add(&[root.join("cat.png")]);
    cut_all(&mut review, stand_in);

    review.target = Target::Library;
    assert_eq!(review.folder(), Err("Name the cutout library first.".to_owned()));
    assert!(review.export("x".to_owned()).is_none());
    assert_eq!(review.status, "Name the cutout library first.");
    for name in ["a/b", "..", "."] {
        review.library = name.to_owned();
        assert!(review.folder().is_err(), "{name:?} is a path");
    }
    review.library = "birds".to_owned();
    let library = root.join("Zyme/cutouts/birds");
    assert_eq!(review.folder(), Ok(library.clone()));
    let job = review.export("20261110-140000".to_owned()).expect("an export");
    let done = job.run();
    assert_eq!(done.files, vec![library.join("cat-20261110-140000.png")]);
    assert_eq!(listing(&library), [".zyme-library.json", "cat-20261110-140000.png"], "made, and recorded in");
    let from = root.join("cat.png").display().to_string();
    assert_eq!(sidecar(&library)["derived"]["cat-20261110-140000.png"]["from"], from.as_str());
    assert!(!root.join("Matte/cat-20261110-140000.png").exists(), "not the output folder");
}

#[test]
fn clear_drops_what_the_worker_still_sends_and_import_draws_from_the_input() {
    let (config, root) = scratch("clear");
    let home = root.join("Zyme");
    fs::create_dir_all(&home).expect("home");
    disc(80, 80).save(home.join("drawn.png")).expect("a picture");
    let mut review = review(config);
    assert_eq!(review.import().len(), 1, "drawn from ~/Zyme, the default input");
    assert_eq!(review.items[0].path, home.join("drawn.png"));
    let jobs = review.cut();

    review.clear();
    assert!(review.items.is_empty());
    assert_eq!(review.batch.load(Ordering::Relaxed), 1);
    // The cut from before the clear arrives late, and is dropped.
    cut_jobs(&mut review, jobs, stand_in);
    assert!(review.items.is_empty());
    assert_eq!(review.export("x".to_owned()).map(|job| job.kept.len()), None, "nothing to export after a clear");

    // Matte's own output isn't taken in from a folder holding it.
    let output = review.folder().expect("output");
    fs::create_dir_all(&output).expect("output");
    disc(80, 80).save(output.join("drawn-20261110-120000.png")).expect("a cut-out");
    let jobs = review.add(std::slice::from_ref(&home));
    assert_eq!(jobs.iter().map(|job| job.path.clone()).collect::<Vec<_>>(), vec![home.join("drawn.png")]);
    assert_eq!(jobs[0].batch, 1);
    // A dropped file that isn't there is said, not a dead window.
    assert!(review.add(&[root.join("missing.png")]).is_empty());
    assert!(review.status.contains("isn't a file or a folder"), "{}", review.status);
}

#[test]
fn a_picture_that_cant_be_cut_says_why() {
    let (config, root) = scratch("failed");
    fs::write(root.join("broken.png"), b"not a png").expect("a broken file");
    let mut review = review(config);
    review.add(&[root.join("broken.png")]);
    cut_all(&mut review, stand_in);
    assert!(matches!(review.items[0].state, State::Failed(_)));
    assert!(review.status.starts_with("Couldn't cut broken"), "{}", review.status);
    assert!(cut_one(&root.join("broken.png"), |_| panic!("never masked")).is_err());
    // A mask of the wrong size is an error, not a cut-out.
    disc(40, 40).save(root.join("cat.png")).expect("a picture");
    assert!(cut_one(&root.join("cat.png"), |_| Ok(GrayImage::new(3, 3))).is_err());
}

#[test]
fn a_big_picture_is_shown_small() {
    let image = disc(1600, 900);
    let cutout = Cutout::new(&image, stand_in(&image).expect("mask"));
    assert_eq!(cutout.thumb.dimensions(), (THUMB, 202));
    assert_eq!(cutout.mask.dimensions(), (1600, 900), "the mask is kept at full size");
    assert_eq!(cutout.peak, 255);
    let shown = cutout.shown(false, FLOOR).expect("shown");
    assert_eq!(shown.dimensions(), (THUMB, 202));
    assert!(shown.pixels().all(|pixel| pixel.0[3] == 255), "on a checkerboard: opaque");
}

#[test]
fn a_dropped_folder_waits_uncut_and_cut_cuts_only_what_is_left() {
    let (config, root) = scratch("queue");
    let pictures = root.join("pictures");
    fs::create_dir_all(&pictures).expect("folders");
    for name in ["a", "b", "c", "d"] {
        disc(200, 160).save(pictures.join(format!("{name}.png"))).expect("a picture");
    }
    let mut review = review(config);
    let looks = review.add(std::slice::from_ref(&pictures));
    assert_eq!(review.waiting(), 4);

    // The looker's small uncut copies show in the waiting tiles.
    let (looker, looking) = std::sync::mpsc::channel();
    for job in looks {
        looker.send(job).expect("queued");
    }
    drop(looker);
    let heard = std::sync::Mutex::new(Vec::new());
    look(&looking, &review.batch, |event| heard.lock().expect("heard").push(event));
    for event in heard.into_inner().expect("heard") {
        review.heard(event);
    }
    for item in &review.items {
        let shown = item.shown.as_ref().expect("the uncut picture shows");
        assert_eq!(shown.dimensions(), (200, 160));
        assert_eq!(shown.get_pixel(0, 0).0, [235, 235, 230, 255], "uncut: the ground is still there");
        assert!(matches!(item.state, State::Waiting));
    }
    // Moving the edge leaves a waiting tile as it is.
    assert!(review.set_edge(41));
    assert!(review.items[0].shown.is_some());

    // Two taken out of the queue: they're gone, not cut.
    let b = review.items.iter().position(|item| item.name == "b").expect("b");
    assert!(review.click(b));
    let d = review.items.iter().position(|item| item.name == "d").expect("d");
    assert!(review.remove(d));
    assert_eq!(review.items.iter().map(|item| item.name.as_str()).collect::<Vec<_>>(), ["a", "c"]);
    assert_eq!(review.status, "2 waiting. Click one to take it out, or Cut them.");
    assert!(review.export("x".to_owned()).is_none(), "nothing cut: Export ignores waiting tiles");
    assert_eq!(review.status, "Nothing cut yet: Cut first.");

    let jobs = review.cut();
    let cut: Vec<&Path> = jobs.iter().map(|job| job.path.as_path()).collect();
    assert_eq!(cut, [pictures.join("a.png"), pictures.join("c.png")], "only what's left");
    assert!(review.items.iter().all(|item| matches!(item.state, State::Cutting)));
    assert!(!review.remove(0), "a picture being cut stays");
    assert!(!review.click(0), "and can't be left out yet");
    assert!(review.cut().is_empty() && !review.can_cut(), "nothing waits");
    cut_jobs(&mut review, jobs, stand_in);
    assert!(review.items.iter().all(|item| matches!(item.state, State::Cut(_)) && item.picture.is_none()));
    assert!(!review.remove(0), "a cut-out isn't taken out");
    assert!(review.click(0) && !review.items[0].kept, "a click on it leaves it out");
    assert_eq!(review.items.len(), 2);
}

#[test]
fn pictures_taken_in_during_a_cut_wait_for_the_next() {
    let (config, root) = scratch("during");
    for name in ["a", "b", "c"] {
        disc(80, 80).save(root.join(format!("{name}.png"))).expect("a picture");
    }
    let mut review = review(config);
    review.add(&[root.join("a.png"), root.join("b.png")]);
    let mut first = review.cut().into_iter();
    let a = first.next().expect("a");
    review.heard(Event::Cut { batch: a.batch, id: a.id, result: cut_one(&a.path, stand_in) });
    assert_eq!(review.status, "Cutting 2 of 2…");

    // Taken in while b is still being cut: it waits, and can be cut out of
    // the queue and Export left alone.
    review.add(&[root.join("c.png")]);
    assert!(matches!(review.items[2].state, State::Waiting));
    assert_eq!(review.status, "Cutting 2 of 2… 1 waits for Cut.");
    cut_jobs(&mut review, first.collect(), stand_in);
    assert!(matches!(review.items[2].state, State::Waiting), "the run didn't take it");
    assert_eq!(review.status, "2 cutouts. Click one to leave it out of the export. 1 waits for Cut.");
    assert!(review.can_cut());
    let job = review.export("20261117-120000".to_owned()).expect("an export");
    assert_eq!(job.kept.len(), 2, "the waiting one isn't exported");

    let next = review.cut();
    assert_eq!(next.iter().map(|job| job.path.clone()).collect::<Vec<_>>(), [root.join("c.png")]);
    assert_eq!(review.status, "Cutting 1 of 1…", "a new run counts from its own start");
    cut_jobs(&mut review, next, stand_in);
    assert!(review.status.starts_with("3 cutouts"), "{}", review.status);

    // Clear empties the queue too.
    review.add(&[root.join("missing.png")]);
    disc(80, 80).save(root.join("d.png")).expect("a picture");
    review.add(&[root.join("d.png")]);
    assert!(review.can_cut());
    review.clear();
    assert!(!review.can_cut() && review.items.is_empty());
}

// Needs the model's weights: downloaded into the platform cache the first
// time (4.6 MB). Run with `cargo test -p zyme-matte -- --ignored`.
#[test]
#[ignore = "downloads the model weights on first run"]
fn the_worker_cuts_one_after_another_with_the_model() {
    let (_, root) = scratch("worker");
    disc(400, 300).save(root.join("wide.png")).expect("a picture");
    disc(300, 400).save(root.join("tall.png")).expect("a picture");
    let (jobs, queue) = std::sync::mpsc::channel();
    for (index, name) in (0..).zip(["wide.png", "tall.png"]) {
        jobs.send(Job { batch: 0, id: index, path: root.join(name) }).expect("queued");
    }
    jobs.send(Job { batch: 7, id: 2, path: root.join("wide.png") }).expect("a stale job");
    drop(jobs);
    let heard = std::sync::Mutex::new(Vec::new());
    work(&queue, &AtomicU64::new(0), |event| heard.lock().expect("heard").push(event));
    let cuts: Vec<u64> = heard
        .into_inner()
        .expect("heard")
        .into_iter()
        .filter_map(|event| match event {
            Event::Cut { id, result: Ok(cutout), .. } if cutout.found(FLOOR) => Some(id),
            _ => None,
        })
        .collect();
    assert_eq!(cuts, [0, 1], "in order, and the stale job skipped");
}
