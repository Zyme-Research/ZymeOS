//! `.gal` files ([534], `apps/gallery.md` §2): an exhibition, a space's
//! hanging made to be shared, opened elsewhere as a read-only visit that
//! never touches the visitor's own folder or room.
//!
//! The file is a zip of `manifest.json` (`gallery_core::exhibition`: the
//! space, the description, where each picture hangs) and `pictures/`,
//! Gallery's own copies of the hung pictures: the full-size copies it hangs
//! at the Quality level in use (1024 px, 512 at Low), JPEG or PNG as it
//! made them, stored as they are (they're compressed already; the manifest
//! is deflated). It's written into memory, then whole into the output
//! folder (`zyme_io::write_whole`), named `exhibition-<stamp>.gal`.
//!
//! Opening one unpacks it into a visit folder of its own,
//! `<cache>/visits/<pid>-<n>` (the copies' cache, `~/.cache/zyme/gallery`,
//! or `--cache`), with the visit's own copies beside it; the folder goes
//! when the visit is left or Gallery closes ([`Visit`]'s drop), and one left
//! behind by a Gallery that's no longer running is swept the next time an
//! exhibition is opened. A `.gal` comes from anywhere, so it's read as
//! untrusted: every entry's name is checked before anything is written (only
//! `manifest.json`, the `pictures/` folder and bare picture names in it, so
//! nothing can land outside the visit folder), at most [`MAX_ENTRIES`]
//! entries, [`MAX_ENTRY`] a picture, [`MAX_MANIFEST`] the manifest and
//! [`MAX_TOTAL`] in all, counted as they're read rather than as the zip
//! claims, each picture must start like a PNG, JPEG or WebP, and every
//! picture the manifest names must be there. Anything else refuses the
//! whole file and leaves no folder behind.

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gallery_core::exhibition::{self, Exhibition};
use gallery_core::{PictureSource, Tier};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

use crate::folder::FolderSource;

/// An exhibition's extension.
pub const EXTENSION: &str = "gal";
/// The manifest's name in the zip.
pub const MANIFEST: &str = "manifest.json";
/// The folder the pictures are in, in the zip and in a visit's folder.
pub const PICTURES: &str = "pictures";
/// The most entries a `.gal` may hold: the manifest, the pictures' folder
/// and as many pictures as a manifest may list.
pub const MAX_ENTRIES: usize = exhibition::MAX_PICTURES + 2;
/// The largest picture, unpacked: far more than a 1024 px copy needs.
pub const MAX_ENTRY: u64 = 32 << 20;
/// The largest manifest, unpacked.
pub const MAX_MANIFEST: u64 = 1 << 20;
/// The most a `.gal` may unpack to in all.
pub const MAX_TOTAL: u64 = 512 << 20;

/// Whether `path` names an exhibition by its extension.
pub fn is_exhibition(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case(EXTENSION))
}

/// What kind of picture `bytes` start like, as its extension; `None` for
/// anything that isn't a PNG, JPEG or WebP.
fn picture_kind(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

/// The `.gal` for `exhibition`, as bytes: each picture's full-size copy
/// from `source` (named by its id in `exhibition`), renamed `001.jpg`,
/// `002.png`… in the order hung, and the manifest naming them so.
pub fn pack(exhibition: &Exhibition, source: &dyn PictureSource) -> Result<Vec<u8>, String> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    let mut named = exhibition.clone();
    for (index, picture) in named.pictures.iter_mut().enumerate() {
        let id = gallery_core::PictureId::new(&picture.file);
        let bytes = source
            .bytes(&id, Tier::Full)
            .map_err(|err| format!("couldn't copy {}: {err}", picture.file))?;
        let kind = picture_kind(&bytes)
            .ok_or_else(|| format!("{}'s copy isn't a picture", picture.file))?;
        picture.file = format!("{:03}.{kind}", index + 1);
        zip.start_file(format!("{PICTURES}/{}", picture.file), stored)
            .and_then(|()| zip.write_all(&bytes).map_err(Into::into))
            .map_err(|err| format!("couldn't write the exhibition: {err}"))?;
    }
    let deflated = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(MANIFEST, deflated)
        .and_then(|()| {
            zip.write_all(named.to_json().as_bytes())
                .map_err(Into::into)
        })
        .map_err(|err| format!("couldn't write the exhibition: {err}"))?;
    zip.finish()
        .map(Cursor::into_inner)
        .map_err(|err| format!("couldn't write the exhibition: {err}"))
}

/// Writes `exhibition` into `folder` as `exhibition-<stamp>.gal` (a stamp
/// taken moves on to `-2`…), made if missing. Returns the file written.
pub fn save(
    exhibition: &Exhibition,
    source: &dyn PictureSource,
    folder: &Path,
) -> Result<PathBuf, String> {
    let bytes = pack(exhibition, source)?;
    fs::create_dir_all(folder)
        .map_err(|err| format!("couldn't make {}: {err}", folder.display()))?;
    let name = |stamp: &str| format!("exhibition-{stamp}.{EXTENSION}");
    let stamp = zyme_io::unclaimed(&zyme_io::stamp_now(), |stamp| {
        folder.join(name(stamp)).exists()
    });
    let file = folder.join(name(&stamp));
    zyme_io::write_whole(&file, &bytes)
        .map_err(|err| format!("couldn't write {}: {err}", file.display()))?;
    Ok(file)
}

/// Where a `.gal`'s entry goes in a visit's folder, or why it's refused.
#[derive(Debug, PartialEq, Eq)]
enum Place {
    Manifest,
    /// The pictures' folder itself.
    Folder,
    Picture(String),
}

/// Checks an entry's name: only the manifest, the pictures' folder and a
/// bare picture name in it.
fn place(name: &str) -> Result<Place, String> {
    if name == MANIFEST {
        return Ok(Place::Manifest);
    }
    if name == format!("{PICTURES}/") {
        return Ok(Place::Folder);
    }
    match name
        .strip_prefix(PICTURES)
        .and_then(|rest| rest.strip_prefix('/'))
    {
        Some(file) if exhibition::is_picture_name(file) => Ok(Place::Picture(file.to_owned())),
        _ => Err(format!("it holds {name:?}, which isn't a picture")),
    }
}

/// Unpacks the `.gal` at `file` into `into` (made afresh: anything there is
/// removed first) and reads its manifest, under the module's limits. On
/// any refusal `into` is removed again.
pub fn unpack(file: &Path, into: &Path) -> Result<Exhibition, String> {
    unpack_within(file, into, &Limits::GAL)
}

/// How much a `.gal` may hold and unpack to.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub entries: usize,
    pub entry: u64,
    pub manifest: u64,
    pub total: u64,
}

impl Limits {
    /// The module's limits.
    pub const GAL: Limits = Limits {
        entries: MAX_ENTRIES,
        entry: MAX_ENTRY,
        manifest: MAX_MANIFEST,
        total: MAX_TOTAL,
    };
}

/// [`unpack`] under `limits`.
pub fn unpack_within(file: &Path, into: &Path, limits: &Limits) -> Result<Exhibition, String> {
    let result = unpack_checked(file, into, limits);
    if result.is_err() {
        let _ = fs::remove_dir_all(into);
    }
    result
}

fn unpack_checked(file: &Path, into: &Path, limits: &Limits) -> Result<Exhibition, String> {
    let opened = fs::File::open(file).map_err(|err| format!("couldn't open it: {err}"))?;
    let mut zip = ZipArchive::new(opened).map_err(|err| format!("it isn't a .gal: {err}"))?;
    if zip.len() > limits.entries {
        return Err(format!(
            "it holds too many files ({}; at most {})",
            zip.len(),
            limits.entries
        ));
    }
    // Every name and the sizes the zip claims, before anything is written.
    let mut places = Vec::with_capacity(zip.len());
    let mut claimed: u64 = 0;
    for index in 0..zip.len() {
        let entry = zip
            .by_index(index)
            .map_err(|err| format!("it isn't readable: {err}"))?;
        let name = entry
            .name()
            .map_err(|err| format!("it isn't readable: {err}"))?
            .into_owned();
        let place = place(&name)?;
        if entry.encrypted() || entry.is_symlink() || entry.enclosed_name().is_none() {
            return Err(format!("it holds {name:?}, which can't be unpacked"));
        }
        if (place == Place::Folder) != entry.is_dir() {
            return Err(format!("it holds {name:?}, which isn't what it says"));
        }
        let limit = if place == Place::Manifest {
            limits.manifest
        } else {
            limits.entry
        };
        if entry.size() > limit {
            return Err(format!("{name:?} is too large"));
        }
        claimed = claimed.saturating_add(entry.size());
        if claimed > limits.total {
            return Err("it unpacks to too much".into());
        }
        if places.contains(&place) && place != Place::Folder {
            return Err(format!("it holds {name:?} twice"));
        }
        places.push(place);
    }
    if !places.contains(&Place::Manifest) {
        return Err("it has no manifest".into());
    }

    let _ = fs::remove_dir_all(into);
    let pictures = into.join(PICTURES);
    fs::create_dir_all(&pictures).map_err(|err| format!("couldn't unpack it: {err}"))?;
    let mut manifest = None;
    let mut unpacked: u64 = 0;
    for (index, place) in places.iter().enumerate() {
        let limit = match place {
            Place::Folder => continue,
            Place::Manifest => limits.manifest,
            Place::Picture(_) => limits.entry,
        };
        let entry = zip
            .by_index(index)
            .map_err(|err| format!("it isn't readable: {err}"))?;
        // Read no more than the limit allows, whatever the zip claimed.
        let mut bytes = Vec::new();
        entry
            .take(limit + 1)
            .read_to_end(&mut bytes)
            .map_err(|err| format!("it isn't readable: {err}"))?;
        let size = bytes.len() as u64;
        unpacked += size;
        if size > limit || unpacked > limits.total {
            return Err("it unpacks to too much".into());
        }
        match place {
            Place::Manifest => {
                let text =
                    String::from_utf8(bytes).map_err(|_| "its manifest isn't text".to_owned())?;
                manifest = Some(Exhibition::parse(&text)?);
            }
            Place::Picture(name) => {
                if picture_kind(&bytes).is_none() {
                    return Err(format!("{name} isn't a picture"));
                }
                fs::write(pictures.join(name), &bytes)
                    .map_err(|err| format!("couldn't unpack it: {err}"))?;
            }
            Place::Folder => {}
        }
    }
    let exhibition = manifest.ok_or("it has no manifest")?;
    for picture in &exhibition.pictures {
        if !places.contains(&Place::Picture(picture.file.clone())) {
            return Err(format!("{} is missing from it", picture.file));
        }
    }
    Ok(exhibition)
}

/// One visit's folder in a row this process has opened.
static VISITS: AtomicU32 = AtomicU32::new(0);

/// An exhibition being visited, unpacked into a folder of its own that goes
/// with it.
#[derive(Debug)]
pub struct Visit {
    /// The `.gal` it came from.
    pub file: PathBuf,
    pub exhibition: Exhibition,
    /// The visit's folder: `pictures/`, and `copies/` for the copies the
    /// room makes of them.
    dir: PathBuf,
}

impl Visit {
    /// Unpacks `file` into a new folder under `visits`, sweeping folders
    /// left there by a Gallery that's no longer running.
    pub fn open(file: &Path, visits: &Path) -> Result<Visit, String> {
        sweep(visits);
        let n = VISITS.fetch_add(1, Ordering::Relaxed);
        let dir = visits.join(format!("{}-{n}", std::process::id()));
        let exhibition = unpack(file, &dir)?;
        eprintln!(
            "[gallery] exhibition {}: {} picture(s) in the {}",
            file.display(),
            exhibition.pictures.len(),
            exhibition.space.name().to_lowercase()
        );
        Ok(Visit {
            file: file.to_owned(),
            exhibition,
            dir,
        })
    }

    /// The pictures, read from the visit's folder, with the room's own
    /// copies of them made beside it at `full_edge`.
    pub fn source(&self, full_edge: u32) -> Arc<dyn PictureSource> {
        Arc::new(FolderSource::new(
            self.dir.join(PICTURES),
            self.dir.join("copies"),
            full_edge,
        ))
    }

    /// The `.gal`'s name, for the rail.
    pub fn name(&self) -> String {
        self.file
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
    }
}

impl Drop for Visit {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Asks for a `.gal` in Zyme's file browser, as every app chooses a file
/// (`zyme_app::pick_file`, which Gallery can't link: no Slint in the
/// binary): `zyme-files --pick`, opening in `start`, waited for. `Ok(None)`
/// when the person cancels; an error only if Files can't be started. Call
/// it off the window's thread.
pub fn pick(start: &Path) -> std::io::Result<Option<PathBuf>> {
    let name = format!("zyme-files{}", std::env::consts::EXE_SUFFIX);
    let program = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(&name)))
        .filter(|sibling| sibling.is_file())
        .unwrap_or_else(|| PathBuf::from(name));
    let out = std::process::Command::new(program)
        .args([
            "--pick",
            "--title",
            "Open exhibition",
            "--kind",
            "Exhibition",
        ])
        .args(["--ext", EXTENSION])
        .arg(start)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .output()?;
    // It prints the path and exits 0, or exits 1 on cancel.
    let mut bytes = out.stdout;
    if !out.status.success() || bytes.is_empty() {
        return Ok(None);
    }
    if bytes.last() == Some(&b'\n') {
        bytes.pop();
    }
    #[cfg(unix)]
    let path = {
        use std::os::unix::ffi::OsStringExt;
        PathBuf::from(std::ffi::OsString::from_vec(bytes))
    };
    #[cfg(not(unix))]
    let path = PathBuf::from(String::from_utf8_lossy(&bytes).into_owned());
    Ok(Some(path))
}

/// `<cache>/visits`: where visits are unpacked.
pub fn visits(cache: &Path) -> PathBuf {
    cache.join("visits")
}

/// Removes the visits' folders whose Gallery is no longer running (on
/// Linux, no `/proc/<pid>`; elsewhere, a folder a day old).
fn sweep(visits: &Path) {
    let Ok(entries) = fs::read_dir(visits) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(pid) = name
            .split('-')
            .next()
            .and_then(|pid| pid.parse::<u32>().ok())
        else {
            continue;
        };
        let gone = if cfg!(target_os = "linux") {
            pid != std::process::id() && !Path::new("/proc").join(pid.to_string()).exists()
        } else {
            entry
                .metadata()
                .and_then(|meta| meta.modified())
                .ok()
                .and_then(|at| at.elapsed().ok())
                .is_some_and(|age| age.as_secs() > 86_400)
        };
        if gone {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}
