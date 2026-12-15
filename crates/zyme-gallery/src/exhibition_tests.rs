//! Tests of `.gal` files ([534]): a hanging saved and opened again hangs the
//! same in both spaces with its description, from the file alone; the input
//! folder is never touched; the visit's folder goes with it; and a hostile
//! zip is refused without writing anything outside its folder.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use gallery_core::exhibition::Exhibited;
use gallery_core::{Exhibition, Input, MemoryStore, PictureSource, Space, Tier};
use glam::{Quat, Vec3};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::exhibition::{self, Limits, Visit};
use crate::folder::FolderSource;
use crate::session::Session;

/// A scratch folder, removed when the test ends.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("zyme-gallery-gal-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// p000 hung in the room; p001 and p002 in the hall; p003 never hung.
const HUNG: &str = r#"{
  "version": 1,
  "canvases": {
    "p000.png": {
      "hung": true,
      "position": { "x": 0, "y": 1.5, "z": 9.555 },
      "rotation": { "x": 0, "y": 1, "z": 0, "w": 0 },
      "scale": 1
    }
  },
  "spaces": {
    "hall": {
      "canvases": {
        "p001.png": {
          "hung": true,
          "position": { "x": -6, "y": 1.6, "z": -9.555 },
          "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
          "scale": 1.25
        },
        "p002.png": {
          "hung": true,
          "position": { "x": 2, "y": 1.6, "z": 3.245 },
          "rotation": { "x": 0, "y": 0, "z": 0, "w": 1 },
          "scale": 1.5
        }
      }
    }
  }
}"#;

/// Four pictures in `folder`, of different shapes; p002 see-through.
fn pictures(folder: &Path) {
    fs::create_dir_all(folder).expect("folder");
    for (index, (w, h)) in [(300, 200), (200, 300), (240, 240), (320, 180)]
        .into_iter()
        .enumerate()
    {
        let path = folder.join(format!("p{index:03}.png"));
        if index == 2 {
            image::RgbaImage::from_pixel(w, h, image::Rgba([10, 200, 90, 128]))
                .save(path)
                .expect("picture");
        } else {
            image::RgbImage::from_pixel(w, h, image::Rgb([200, 40, 30 * index as u8]))
                .save(path)
                .expect("picture");
        }
    }
}

/// Every file in `folder`: its size and when it was changed.
fn listing(folder: &Path) -> BTreeMap<String, (u64, SystemTime)> {
    fs::read_dir(folder)
        .expect("lists")
        .filter_map(Result::ok)
        .map(|entry| {
            let meta = entry.metadata().expect("metadata");
            (
                entry.file_name().to_string_lossy().into_owned(),
                (meta.len(), meta.modified().expect("modified")),
            )
        })
        .collect()
}

fn close(a: &Exhibited, b: &Exhibited) -> bool {
    (a.width, a.height, a.scale) == (b.width, b.height, b.scale)
        && a.position.distance(b.position) < 1e-5
        && a.rotation.angle_between(b.rotation) < 1e-4
}

#[test]
fn a_hanging_saved_and_opened_hangs_the_same_in_both_spaces() {
    let scratch = Scratch::new("round");
    let input = scratch.0.join("Zyme");
    pictures(&input);
    let before = listing(&input);
    let source: Arc<dyn PictureSource> = Arc::new(FolderSource::new(
        input.clone(),
        scratch.0.join("cache"),
        1024,
    ));
    let out = scratch.0.join("Gallery");
    let visits = exhibition::visits(&scratch.0.join("cache"));

    for (space, hung) in [(Space::Room, 1), (Space::Hall, 2)] {
        let mut home = Session::arrange(
            Arc::clone(&source),
            Box::new(MemoryStore::with(HUNG)),
            7,
            Some(space),
        );
        for _ in 0..120 {
            home.gallery.frame(&Input::default(), 1.0 / 60.0);
        }
        let description = format!("The {} as hung\nsecond line", space.name());
        let shown = Exhibition::of(&home.gallery, &description);
        assert_eq!(shown.pictures.len(), hung, "only the hung pictures");

        let file = exhibition::save(&shown, source.as_ref(), &out).expect("saves");
        assert_eq!(file.parent(), Some(out.as_path()));
        assert!(
            file.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("exhibition-")),
            "{file:?}"
        );
        // The same exhibition again in the same second gets a name of its own.
        let again = exhibition::save(&shown, source.as_ref(), &out).expect("saves again");
        assert_ne!(again, file);

        let visit = Visit::open(&file, &visits).expect("opens");
        let opened = &visit.exhibition;
        assert_eq!(opened.space, space);
        assert_eq!(opened.description, description);
        assert_eq!(opened.pictures.len(), hung);
        for (saved, read) in shown.pictures.iter().zip(&opened.pictures) {
            assert!(close(saved, read), "{saved:?}\n{read:?}");
            // Renamed to the copy it holds, which is a picture of its own.
            assert!(read.file.starts_with('0'), "{}", read.file);
        }

        // The visit, from the file alone: the input folder's pictures could
        // be gone and it would look the same.
        let pictures = visit.source(1024);
        let mut room = Session::visit(opened, Arc::clone(&pictures));
        assert!(room.gallery.is_view_only());
        assert_eq!(room.gallery.space(), space);
        for _ in 0..60 {
            room.gallery.frame(&Input::default(), 1.0 / 60.0);
        }
        let mut canvases: Vec<_> = room.gallery.canvases().iter().collect();
        canvases.sort_by(|a, b| a.picture.id.as_str().cmp(b.picture.id.as_str()));
        assert_eq!(canvases.len(), hung);
        for (canvas, saved) in canvases.iter().zip(&shown.pictures) {
            assert!(canvas.hung);
            assert!(canvas.position.distance(saved.position) < 1e-5);
            assert!(canvas.rotation.angle_between(saved.rotation) < 1e-4);
            assert_eq!(canvas.scale, saved.scale);
            for tier in [Tier::Thumb, Tier::Full] {
                assert!(pictures.bytes(&canvas.picture.id, tier).is_ok());
            }
        }
        // Nothing the visit does reaches a store: there is none.
        room.gallery.flush();

        let folder = visit_folder(&visits);
        assert!(folder.join(exhibition::PICTURES).is_dir());
        drop(room);
        drop(visit);
        assert!(!folder.exists(), "the visit's folder goes with it");
    }
    // The input folder is as it was: nothing written, moved or changed.
    assert_eq!(listing(&input), before);
}

/// The one visit folder under `visits`.
fn visit_folder(visits: &Path) -> PathBuf {
    let mut found: Vec<PathBuf> = fs::read_dir(visits)
        .expect("visits")
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .collect();
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn png() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    image::RgbImage::from_pixel(2, 2, image::Rgb([1, 2, 3]))
        .write_to(&mut bytes, image::ImageFormat::Png)
        .expect("encodes");
    bytes.into_inner()
}

fn manifest(files: &[&str]) -> Vec<u8> {
    Exhibition {
        space: Space::Hall,
        description: "x".into(),
        pictures: files
            .iter()
            .map(|file| Exhibited {
                file: (*file).to_owned(),
                width: 2,
                height: 2,
                position: Vec3::new(-6.0, 1.6, -9.555),
                rotation: Quat::IDENTITY,
                scale: 1.0,
            })
            .collect(),
    }
    .to_json()
    .into_bytes()
}

/// A zip's entries: each name and its bytes.
type Entries<'a> = Vec<(&'a str, Vec<u8>)>;

/// A zip of `entries` (a name ending in `/` a folder), deflated.
fn zip_of(path: &Path, entries: &[(&str, Vec<u8>)]) {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    for (name, bytes) in entries {
        if name.ends_with('/') {
            zip.add_directory(*name, options).expect("folder");
        } else {
            zip.start_file(*name, options).expect("entry");
            zip.write_all(bytes).expect("bytes");
        }
    }
    let bytes = zip.finish().expect("finishes").into_inner();
    fs::write(path, bytes).expect("written");
}

#[test]
fn a_well_formed_gal_from_elsewhere_opens() {
    let scratch = Scratch::new("good");
    let file = scratch.0.join("good.gal");
    zip_of(
        &file,
        &[
            ("pictures/", Vec::new()),
            ("pictures/a.png", png()),
            ("manifest.json", manifest(&["a.png"])),
        ],
    );
    let into = scratch.0.join("visit");
    let opened = exhibition::unpack(&file, &into).expect("opens");
    assert_eq!(opened.pictures.len(), 1);
    assert!(into.join("pictures/a.png").is_file());
}

#[test]
fn a_hostile_gal_is_refused_and_writes_nothing_outside() {
    let scratch = Scratch::new("hostile");
    let small = Limits {
        entries: 4,
        entry: 4096,
        manifest: 4096,
        total: 8192,
    };
    let padded = |size: usize| {
        let mut bytes = png();
        bytes.resize(size, 0);
        bytes
    };
    let cases: Vec<(&str, Entries, Limits)> = vec![
        (
            "climbs out",
            vec![("manifest.json", manifest(&[])), ("../evil.png", png())],
            Limits::GAL,
        ),
        (
            "climbs out of pictures",
            vec![
                ("manifest.json", manifest(&[])),
                ("pictures/../../evil.png", png()),
            ],
            Limits::GAL,
        ),
        (
            "absolute",
            vec![("manifest.json", manifest(&[])), ("/tmp/evil.png", png())],
            Limits::GAL,
        ),
        (
            "a folder in pictures",
            vec![
                ("manifest.json", manifest(&[])),
                ("pictures/sub/evil.png", png()),
            ],
            Limits::GAL,
        ),
        (
            "not a picture",
            vec![
                ("manifest.json", manifest(&[])),
                ("pictures/evil.sh", b"#!/bin/sh".to_vec()),
            ],
            Limits::GAL,
        ),
        (
            "a picture's name over something else",
            vec![
                ("manifest.json", manifest(&["a.png"])),
                ("pictures/a.png", b"#!/bin/sh\necho".to_vec()),
            ],
            Limits::GAL,
        ),
        ("no manifest", vec![("pictures/a.png", png())], Limits::GAL),
        (
            "a picture the manifest names is missing",
            vec![
                ("manifest.json", manifest(&["a.png", "b.png"])),
                ("pictures/a.png", png()),
            ],
            Limits::GAL,
        ),
        (
            "too many entries",
            vec![
                ("manifest.json", manifest(&[])),
                ("pictures/a.png", png()),
                ("pictures/b.png", png()),
                ("pictures/c.png", png()),
                ("pictures/d.png", png()),
            ],
            small,
        ),
        (
            "one too large",
            vec![
                ("manifest.json", manifest(&["a.png"])),
                ("pictures/a.png", padded(4097)),
            ],
            small,
        ),
        (
            "too large in all",
            vec![
                ("manifest.json", manifest(&["a.png", "b.png", "c.png"])),
                ("pictures/a.png", padded(3000)),
                ("pictures/b.png", padded(3000)),
                ("pictures/c.png", padded(3000)),
            ],
            small,
        ),
        (
            "a picture past the real limit",
            vec![
                ("manifest.json", manifest(&["a.png"])),
                ("pictures/a.png", padded(exhibition::MAX_ENTRY as usize + 1)),
            ],
            Limits::GAL,
        ),
    ];
    for (what, entries, limits) in cases {
        let file = scratch.0.join("hostile.gal");
        zip_of(&file, &entries);
        let into = scratch.0.join("visits").join("1-0");
        let refused = exhibition::unpack_within(&file, &into, &limits);
        assert!(refused.is_err(), "{what} was opened");
        assert!(!into.exists(), "{what} left its folder");
        for outside in [
            scratch.0.join("evil.png"),
            scratch.0.join("visits/evil.png"),
            scratch.0.join("visits/1-0/evil.png"),
            PathBuf::from("/tmp/evil.png"),
        ] {
            assert!(!outside.exists(), "{what} wrote {outside:?}");
        }
    }
    // Not a zip at all.
    let file = scratch.0.join("text.gal");
    fs::write(&file, "hello").expect("written");
    assert!(exhibition::unpack(&file, &scratch.0.join("v")).is_err());
}

#[test]
fn the_visits_of_a_gallery_no_longer_running_are_swept() {
    let scratch = Scratch::new("sweep");
    let visits = scratch.0.join("visits");
    // No process has pid 4294967; this one's own is kept.
    let gone = visits.join("4294967-0");
    let own = visits.join(format!("{}-99", std::process::id()));
    fs::create_dir_all(gone.join("pictures")).expect("gone");
    fs::create_dir_all(&own).expect("own");
    let file = scratch.0.join("good.gal");
    zip_of(
        &file,
        &[
            ("pictures/a.png", png()),
            ("manifest.json", manifest(&["a.png"])),
        ],
    );
    let visit = Visit::open(&file, &visits).expect("opens");
    if cfg!(target_os = "linux") {
        assert!(!gone.exists());
    }
    assert!(own.exists());
    assert_eq!(visit.name(), "good");
}
