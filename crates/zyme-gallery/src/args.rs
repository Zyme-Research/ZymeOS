//! Command line.

use std::path::PathBuf;

use gallery_core::Space;
use zyme_settings::gallery::Quality;
use zyme_settings::theme::Look;

/// A fixed camera: position and yaw / pitch in radians.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub pitch: f32,
}

/// How benchmark frames reach (or do not reach) the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Present {
    /// Present to the window's surface, vertical sync off.
    Direct,
    /// Render to a texture and read the pixels back to the CPU every frame:
    /// what a host that cannot share a GPU surface has to do.
    Readback,
    /// Render to a texture and only wait for the GPU to finish.
    Offscreen,
}

/// Frames the benchmark's scripted walk lasts (20 s at 60 Hz).
pub const BENCH_FRAMES: u32 = 1200;
/// Default benchmark size: 1080p.
pub const BENCH_SIZE: (u32, u32) = (1920, 1080);

/// What to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    /// Open the window.
    Window,
    /// Render one frame off-screen to a PNG and exit.
    Screenshot { out: PathBuf, pose: Pose },
    /// Print the per-channel difference between two images and exit.
    Compare { a: PathBuf, b: PathBuf },
    /// Run the scripted walk and print frame-time statistics.
    Bench { present: Present, frames: u32 },
}

/// Parsed arguments.
#[derive(Debug, Clone, PartialEq)]
pub struct Args {
    pub command: Command,
    /// Window or off-screen size in pixels: 1280×720 unless given, 1920×1080
    /// for the benchmark.
    pub size: (u32, u32),
    /// The picture folder, if one was given.
    pub folder: Option<PathBuf>,
    /// An exhibition (`FILE.gal`, [534]) to visit as the window opens, or
    /// to draw with `--screenshot`.
    pub exhibition: Option<PathBuf>,
    /// Where cached 256 px and 1024 px copies go.
    pub cache: PathBuf,
    /// The saved-state file, if one was named.
    pub state: Option<PathBuf>,
    /// With `--screenshot` and a folder: pick up the first canvas and carry
    /// it to the pose, so a pose facing a wall shows the placement ghost.
    pub carry: bool,
    /// Samples per pixel, 4 or 1, if `--msaa` named them: they then stand
    /// in for the Quality level's.
    pub msaa: Option<u32>,
    /// `--quality`: the level for this run, instead of settings.json's.
    pub quality: Option<Quality>,
    /// `--space`: the space to open in, instead of the one last saved
    /// ([532]).
    pub space: Option<Space>,
    /// Open the room view-only: pictures hung on the walls by the binary
    /// acting as host, no grab, no piles, no saved state.
    pub view_only: bool,
    /// With `--carry`: click at the pose (hanging the canvas if a wall is in
    /// range) and scroll it one and a half notches larger.
    pub hang: bool,
    /// With `--screenshot`: draw the HUD as it looks with the pointer captured.
    pub hud: bool,
    /// With `--screenshot`: what of Gallery's own chrome to draw ([383]).
    pub shown: Shown,
}

/// What `--screenshot` draws over the room besides the HUD ([383]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Shown {
    /// `--frame <look>`: Gallery's own frame and bar in that look.
    pub frame: Option<Look>,
    /// `--card`: the start card, the pointer free.
    pub card: bool,
    /// `--menu`: Gallery's menu open on its Quality submenu.
    pub menu: bool,
}

/// The saved-state file for a FOLDER named on the command line: the one the
/// JavaScript build reads and writes. The io.json folder's room is kept in
/// `<config>/zyme` instead (`zyme::state`).
pub const DEFAULT_STATE: &str = "data/state.json";
/// The cache folder when there's no user cache folder (`zyme::cache`).
pub const DEFAULT_CACHE: &str = "data/derivatives-rs";

pub const USAGE: &str = "\
usage: zyme-gallery [options] [FOLDER] [FILE.gal]

  FOLDER              folder of pictures (PNG, JPEG, WebP). Default: the
                      io.json input `gallery` (~/Zyme), followed as it changes
  FILE.gal            an exhibition to visit, read-only, as the window opens
                      (with --screenshot: drawn in place of a folder)
  --cache <dir>       where cached 256 px / 1024 px copies go
                      (default ~/.cache/zyme/gallery)
  --state <file>      saved layout (default ~/.config/zyme/gallery-room.json;
                      with --screenshot nothing is read or written unless
                      this is given)
  --view-only         hang the folder's pictures on the walls and only look:
                      no grab, no piles, nothing saved; prints the picture the
                      player stands in front of and the one they click
  --screenshot <out.png> --pose <x,y,z,yaw,pitch>
                      render one frame off-screen and exit (radians); the
                      empty room unless FOLDER is given
  --carry             with --screenshot and FOLDER: carry the first canvas to
                      the pose (face a wall to see the placement ghost)
  --hang              with --carry: click at the pose to hang it, then resize it
  --hud               with --screenshot: draw the crosshair, hint and F3 text
  --frame <original|tight-bevel>
                      with --screenshot: draw Gallery's own frame and title
                      bar in that look, focused, in the Grey theme
  --card              with --screenshot: draw the start card (pointer free)
  --menu              with --screenshot: draw Gallery's menu, open on its
                      Quality levels
  --compare <a.png> <b.png>
                      print how far apart two same-sized images are
  --bench             run a scripted 20 s walk through FOLDER with vertical sync
                      off, print p50 / p95 / max frame time, and exit
  --readback          with --bench: no window; render to a texture and read
                      the pixels back every frame
  --offscreen         with --bench: no window; render to a texture and wait
                      for the GPU, without reading back
  --frames <n>        with --bench: frames to run (default 1200)
  --quality <auto|high|medium|low>
                      how much detail the room is drawn with, for this run:
                      antialiasing, the full-size copies, texture filtering
                      and the render scale. Default: the one chosen in
                      Gallery's menu (Esc), followed as it changes (auto until
                      one is); high for --bench and --screenshot. auto picks
                      from the graphics adapter
  --space <room|hall> the space to open in: the room or the skylit hall.
                      Default: the one last shown (Esc menu, Space); the room
                      for --bench, --screenshot and --view-only
  --msaa <1|4>        samples per pixel, instead of the quality level's (4 as
                      the JavaScript build; 1 turns antialiasing off)
  --size <WxH>        window or off-screen size in pixels (default 1280x720,
                      1920x1080 for --bench)
  -h, --help          this text

Set WGPU_BACKEND=gl or WGPU_BACKEND=vulkan to pick the backend.";

fn parse_pose(text: &str) -> Result<Pose, String> {
    let parts: Vec<f32> = text
        .split(',')
        .map(|p| {
            p.trim()
                .parse::<f32>()
                .map_err(|_| format!("bad number in --pose: {p:?}"))
        })
        .collect::<Result<_, _>>()?;
    match parts[..] {
        [x, y, z, yaw, pitch] => Ok(Pose {
            x,
            y,
            z,
            yaw,
            pitch,
        }),
        _ => Err("--pose takes x,y,z,yaw,pitch".into()),
    }
}

fn parse_size(text: &str) -> Result<(u32, u32), String> {
    let bad = || format!("--size takes WxH, got {text:?}");
    let (w, h) = text.split_once(['x', 'X']).ok_or_else(bad)?;
    let w: u32 = w.parse().map_err(|_| bad())?;
    let h: u32 = h.parse().map_err(|_| bad())?;
    if w == 0 || h == 0 {
        return Err(bad());
    }
    Ok((w, h))
}

impl Args {
    /// Parse the arguments after the program name. `Ok(None)` means help was
    /// asked for.
    pub fn parse(args: impl IntoIterator<Item = String>) -> Result<Option<Self>, String> {
        let mut args = args.into_iter();
        let mut size = None;
        let mut bench = None;
        let mut frames = BENCH_FRAMES;
        let mut screenshot = None;
        let mut pose = None;
        let mut compare = None;
        let mut folder = None;
        let mut exhibition = None;
        let mut cache = crate::zyme::cache().unwrap_or_else(|| PathBuf::from(DEFAULT_CACHE));
        let mut state = None;
        let (mut carry, mut hang, mut hud) = (false, false, false);
        let mut view_only = false;
        let mut msaa = None;
        let mut quality = None;
        let mut space = None;
        let mut shown = Shown::default();
        while let Some(arg) = args.next() {
            let mut value = |name: &str| args.next().ok_or_else(|| format!("{name} needs a value"));
            match arg.as_str() {
                "-h" | "--help" => return Ok(None),
                "--size" => size = Some(parse_size(&value("--size")?)?),
                "--bench" => bench = bench.or(Some(Present::Direct)),
                "--readback" => bench = Some(Present::Readback),
                "--offscreen" => bench = Some(Present::Offscreen),
                "--frames" => {
                    frames = value("--frames")?
                        .parse()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or("--frames takes a positive number")?;
                }
                "--screenshot" => screenshot = Some(PathBuf::from(value("--screenshot")?)),
                "--pose" => pose = Some(parse_pose(&value("--pose")?)?),
                "--compare" => {
                    let a = PathBuf::from(value("--compare")?);
                    let b = PathBuf::from(value("--compare")?);
                    compare = Some((a, b));
                }
                "--cache" => cache = PathBuf::from(value("--cache")?),
                "--state" => state = Some(PathBuf::from(value("--state")?)),
                "--view-only" => view_only = true,
                "--msaa" => {
                    msaa = match value("--msaa")?.as_str() {
                        "1" => Some(1),
                        "4" => Some(4),
                        other => return Err(format!("--msaa takes 1 or 4, got {other:?}")),
                    };
                }
                "--quality" => {
                    let name = value("--quality")?;
                    quality = Some(Quality::named(&name).ok_or_else(|| {
                        format!("--quality takes auto, high, medium or low, got {name:?}")
                    })?);
                }
                "--space" => {
                    let name = value("--space")?;
                    space = Some(
                        Space::from_slug(&name)
                            .ok_or_else(|| format!("--space takes room or hall, got {name:?}"))?,
                    );
                }
                "--carry" => carry = true,
                "--hang" => {
                    carry = true;
                    hang = true;
                }
                "--hud" => hud = true,
                "--frame" => {
                    shown.frame = Some(match value("--frame")?.as_str() {
                        "original" => Look::Original,
                        "tight-bevel" => Look::TightBevel,
                        other => {
                            return Err(format!(
                                "--frame takes original or tight-bevel, got {other:?}"
                            ));
                        }
                    });
                }
                "--card" => shown.card = true,
                "--menu" => shown.menu = true,
                other if other.starts_with('-') => {
                    return Err(format!("unknown argument {other:?}"));
                }
                other
                    if exhibition.is_none()
                        && crate::exhibition::is_exhibition(std::path::Path::new(other)) =>
                {
                    exhibition = Some(PathBuf::from(other));
                }
                other if folder.is_none() => folder = Some(PathBuf::from(other)),
                other => return Err(format!("unexpected extra argument {other:?}")),
            }
        }
        if let Some(present) = bench {
            if folder.is_none() {
                return Err("--bench needs a FOLDER".into());
            }
            return Ok(Some(Self {
                command: Command::Bench { present, frames },
                size: size.unwrap_or(BENCH_SIZE),
                folder,
                exhibition,
                cache,
                state,
                msaa,
                quality,
                space,
                view_only,
                carry,
                hang,
                hud,
                shown,
            }));
        }
        let size = size.unwrap_or((1280, 720));
        if let Some((a, b)) = compare {
            return Ok(Some(Self {
                command: Command::Compare { a, b },
                size,
                folder,
                exhibition,
                cache,
                state,
                msaa,
                quality,
                space,
                view_only,
                carry,
                hang,
                hud,
                shown,
            }));
        }
        let command = match (screenshot, pose) {
            (Some(out), Some(pose)) => Command::Screenshot { out, pose },
            (Some(_), None) => return Err("--screenshot needs --pose".into()),
            (None, Some(_)) => return Err("--pose needs --screenshot".into()),
            (None, None) => Command::Window,
        };
        Ok(Some(Self {
            command,
            size,
            folder,
            exhibition,
            cache,
            state,
            msaa,
            quality,
            space,
            view_only,
            carry,
            hang,
            hud,
            shown,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Option<Args>, String> {
        Args::parse(text.split_whitespace().map(String::from))
    }

    #[test]
    fn defaults_to_a_window() {
        let args = parse("").expect("parses").expect("not help");
        assert_eq!(args.command, Command::Window);
        assert_eq!(args.size, (1280, 720));
    }

    #[test]
    fn screenshot_needs_a_pose() {
        assert!(parse("--screenshot a.png").is_err());
        let args = parse("--screenshot a.png --pose 0,1.5,8,0,-0.1 --size 640x360")
            .expect("parses")
            .expect("not help");
        assert_eq!(args.size, (640, 360));
        assert_eq!(
            args.command,
            Command::Screenshot {
                out: PathBuf::from("a.png"),
                pose: Pose {
                    x: 0.0,
                    y: 1.5,
                    z: 8.0,
                    yaw: 0.0,
                    pitch: -0.1
                },
            }
        );
    }

    #[test]
    fn folder_and_cache() {
        let args = parse("pics --cache /tmp/c")
            .expect("parses")
            .expect("not help");
        assert_eq!(args.folder, Some(PathBuf::from("pics")));
        assert_eq!(args.cache, PathBuf::from("/tmp/c"));
        assert_eq!(args.state, None);
        let args = parse("--state s.json").expect("parses").expect("not help");
        assert_eq!(args.state, Some(PathBuf::from("s.json")));
        assert_eq!(parse("").expect("parses").expect("not help").folder, None);
        assert!(parse("one two").is_err());
    }

    #[test]
    fn bench_modes() {
        let args = parse("--bench pics").expect("parses").expect("not help");
        assert_eq!(
            args.command,
            Command::Bench {
                present: Present::Direct,
                frames: BENCH_FRAMES
            }
        );
        assert_eq!(args.size, BENCH_SIZE);
        let args = parse("pics --bench --readback --frames 60 --size 640x360")
            .expect("parses")
            .expect("not help");
        assert_eq!(
            args.command,
            Command::Bench {
                present: Present::Readback,
                frames: 60
            }
        );
        assert_eq!(args.size, (640, 360));
        assert!(parse("--bench").is_err());
        assert_eq!(args.msaa, None);
        let args = parse("--bench pics --msaa 1")
            .expect("parses")
            .expect("not help");
        assert_eq!(args.msaa, Some(1));
        assert!(parse("--msaa 2").is_err());
        assert!(parse("--bench pics --frames 0").is_err());
    }

    #[test]
    fn quality_names_a_level_for_the_run() {
        let args = parse("").expect("parses").expect("not help");
        assert_eq!(args.quality, None);
        for (name, quality) in [
            ("auto", Quality::Auto),
            ("high", Quality::High),
            ("medium", Quality::Medium),
            ("low", Quality::Low),
        ] {
            let args = parse(&format!("--quality {name}"))
                .expect("parses")
                .expect("not help");
            assert_eq!(args.quality, Some(quality));
        }
        let args = parse("--bench pics --quality low --msaa 4")
            .expect("parses")
            .expect("not help");
        assert_eq!((args.quality, args.msaa), (Some(Quality::Low), Some(4)));
        assert!(parse("--quality").is_err());
        assert!(parse("--quality ultra").is_err());
        assert!(parse("--quality High").is_err());
    }

    #[test]
    fn space_names_where_to_open() {
        let args = parse("").expect("parses").expect("not help");
        assert_eq!(args.space, None);
        let args = parse("--bench pics --offscreen --space hall")
            .expect("parses")
            .expect("not help");
        assert_eq!(args.space, Some(Space::Hall));
        let args = parse("--space room").expect("parses").expect("not help");
        assert_eq!(args.space, Some(Space::Room));
        assert!(parse("--space").is_err());
        assert!(parse("--space corridor").is_err());
    }

    #[test]
    fn a_gal_file_is_an_exhibition_to_visit() {
        let args = parse("summer.gal").expect("parses").expect("not help");
        assert_eq!(args.exhibition, Some(PathBuf::from("summer.gal")));
        assert_eq!(args.folder, None);
        let args = parse("pics Summer.GAL").expect("parses").expect("not help");
        assert_eq!(args.folder, Some(PathBuf::from("pics")));
        assert_eq!(args.exhibition, Some(PathBuf::from("Summer.GAL")));
        assert_eq!(
            parse("").expect("parses").expect("not help").exhibition,
            None
        );
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse("--size 0x10").is_err());
        assert!(parse("--pose 1,2,3").is_err());
        assert!(parse("--nope").is_err());
        assert_eq!(parse("--help"), Ok(None));
    }
}
