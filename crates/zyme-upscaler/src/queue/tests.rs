use std::cell::RefCell;
use std::fs;
use std::sync::mpsc;

use image::Rgba;
use zyme_io::Config;
use zyme_upscaler::{Error, Network};

use super::*;

/// A stand-in body giving no features: the result is the picture enlarged
/// by nearest neighbour, which is all the queue's tests need, without the
/// model or ONNX Runtime.
struct Plain;

impl Network for Plain {
    fn features(&self, _input: Vec<f32>, height: usize, width: usize) -> Result<Vec<f32>, Error> {
        Ok(vec![0.0; 3 * 16 * height * width])
    }
}

fn plain(_denoise: f32) -> Result<Upscaler, Error> {
    Ok(Upscaler::with_network(Box::new(Plain)))
}

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("zyme-upscaler-queue-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("in")).expect("scratch");
        Scratch(dir)
    }

    /// A queue whose `io.json` and home are in the scratch folder: `Zyme`
    /// stands for `~/Zyme`, so the output is `Upscaler` beside it.
    fn queue(&self) -> Queue {
        let config = Config::at(self.0.join("io.json"), self.0.join("Zyme"));
        let (io, error) = config.join(crate::SLUG, true);
        assert!(error.is_none(), "{error:?}");
        Queue::new(Some(io))
    }

    fn picture(&self, name: &str, width: u32, height: u32) -> PathBuf {
        let path = self.0.join("in").join(name);
        RgbaImage::from_fn(width, height, |x, y| Rgba([(x * 9) as u8, (y * 7) as u8, 90, 255]))
            .save(&path)
            .expect("a picture");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Runs `jobs` through the worker on this thread, as the window's thread
/// would, the model first loaded at `denoise`, and gives back everything
/// it said.
fn worked_from(queue: &Queue, denoise: f32, jobs: Vec<Job>) -> Vec<Event> {
    let (send, receive) = mpsc::channel();
    for job in jobs {
        send.send(job).expect("sent");
    }
    drop(send);
    let heard = RefCell::new(Vec::new());
    work(&receive, &queue.batch, denoise, plain, |event| heard.borrow_mut().push(event));
    heard.into_inner()
}

#[test]
fn a_folder_dropped_in_waits_and_a_click_takes_one_out() {
    let scratch = Scratch::new("add");
    let mut queue = scratch.queue();
    for name in ["a.png", "b.png", "c.png"] {
        scratch.picture(name, 8, 6);
    }
    let looks = queue.add(&[scratch.0.join("in")]);
    assert_eq!(looks.len(), 3);
    assert_eq!(queue.waiting(), 3);
    assert!(queue.add(&[scratch.0.join("in/a.png")]).is_empty(), "not taken twice");
    assert_eq!(queue.status, "Nothing new to take in.");

    // The looker's word: each tile's small copy and size.
    let (send, receive) = mpsc::channel();
    for look in looks {
        send.send(look).expect("sent");
    }
    drop(send);
    let heard = RefCell::new(Vec::new());
    look(&receive, &queue.batch, |event| heard.borrow_mut().push(event));
    for event in heard.into_inner() {
        queue.heard(event);
    }
    assert!(queue.items.iter().all(|item| item.size == Some((8, 6)) && item.shown.is_some()));

    assert!(queue.remove(1), "a waiting one is taken out");
    let names: Vec<&str> = queue.items.iter().map(|item| item.name.as_str()).collect();
    assert_eq!(names, ["a", "c"]);
    assert_eq!(queue.status, "2 waiting. Click one to take it out, or Upscale them.");
    let jobs = queue.upscale();
    assert_eq!(jobs.len(), 2);
    assert!(!queue.remove(0), "a queued one stays");
    assert!(!queue.can_upscale() && !queue.can_clear(), "nothing waits, and a run is under way");
}

#[test]
fn the_queue_runs_in_order_and_a_failure_does_not_stop_the_rest() {
    let scratch = Scratch::new("order");
    let mut queue = scratch.queue();
    let a = scratch.picture("a.png", 10, 8);
    let broken = scratch.0.join("in/broken.png");
    fs::write(&broken, b"not a picture").expect("a file");
    let c = scratch.picture("c.png", 6, 6);
    queue.add(&[a, broken, c]);
    queue.scale = Scale::X4;
    queue.denoise = 0.25;
    let jobs = queue.upscale();
    let ids: Vec<u64> = jobs.iter().map(|job| job.id).collect();
    assert_eq!(ids, [0, 1, 2], "the grid's order");
    assert!(jobs.iter().all(|job| job.options.scale == Scale::X4 && job.options.denoise == 0.25));
    assert_eq!(queue.status, "Upscaling 1 of 3…");

    let events = worked_from(&queue, 0.25, jobs);
    // The engine first, then each picture started and done in turn.
    let mut order = Vec::new();
    for event in &events {
        order.push(match event {
            Event::Engine(Ok(())) => "engine".to_owned(),
            Event::Started { id, .. } => format!("start {id}"),
            Event::Done { id, result, .. } => format!("{} {id}", if result.is_ok() { "done" } else { "failed" }),
            other => panic!("{other:?}"),
        });
    }
    assert_eq!(order, ["engine", "start 0", "done 0", "start 1", "failed 1", "start 2", "done 2"]);

    let mut events = events.into_iter();
    queue.heard(events.next().expect("the engine"));
    assert_eq!(queue.engine_line(), "on ONNX Runtime");
    queue.heard(events.next().expect("started"));
    assert_eq!(queue.items[0].state, State::Running);
    assert_eq!(queue.items[1].state, State::Queued);
    for event in events {
        queue.heard(event);
    }
    assert!(matches!(&queue.items[0].state, State::Done { size: (40, 32), .. }));
    assert!(matches!(&queue.items[1].state, State::Failed(_)));
    assert!(matches!(&queue.items[2].state, State::Done { size: (24, 24), .. }));
    assert_eq!(queue.status, "2 upscaled, 1 couldn't be.");
    assert!(queue.can_clear());

    // Written into the output folder, with lineage.
    let out = scratch.0.join("Upscaler");
    let State::Done { file, .. } = &queue.items[0].state else { unreachable!() };
    assert_eq!(file.parent(), Some(out.as_path()));
    assert!(file.file_name().is_some_and(|name| name.to_string_lossy().ends_with("-x4.png")));
    let sidecar: serde_json::Value =
        serde_json::from_slice(&fs::read(out.join(zyme_io::LIBRARY_FILE)).expect("the sidecar")).expect("json");
    let derived = sidecar["derived"].as_object().expect("derived");
    assert_eq!(derived.len(), 2);
    assert!(derived.values().all(|entry| entry["how"] == "zyme-upscaler realesr-general-x4v3 x4 denoise 0.25"));

    queue.clear();
    assert!(queue.items.is_empty());
}

#[test]
fn a_changed_denoise_loads_the_model_again() {
    let scratch = Scratch::new("denoise");
    let mut queue = scratch.queue();
    queue.add(&[scratch.picture("a.png", 4, 4), scratch.picture("b.png", 4, 4)]);
    let mut jobs = queue.upscale();
    queue.add(&[scratch.picture("c.png", 4, 4)]);
    queue.denoise = 0.9;
    jobs.extend(queue.upscale());
    let loads = worked_from(&queue, 0.5, jobs).iter().filter(|event| matches!(event, Event::Engine(_))).count();
    assert_eq!(loads, 2, "once at open at 0.5, used for a and b, once for c's 0.9");
}

#[test]
fn a_very_large_result_is_warned_about_before_the_run() {
    let scratch = Scratch::new("large");
    let mut queue = scratch.queue();
    queue.add(&[scratch.picture("small.png", 8, 8), scratch.picture("wide.png", 8, 8)]);
    // As the looker would say: one picture 5000 × 3000.
    queue.items[1].size = Some((5000, 3000));
    queue.scale = Scale::X4;
    assert!(queue.upscale().is_empty(), "nothing sent yet");
    let warning = queue.warning.clone().expect("a warning");
    assert!(warning.contains("wide becomes 20000 × 12000 (about 5 min)"), "{warning}");
    assert!(!warning.contains("small"), "{warning}");
    assert!(!queue.can_upscale());
    queue.not_now();
    assert!(queue.warning.is_none() && queue.waiting() == 2);

    assert!(queue.upscale().is_empty());
    assert_eq!(queue.go_on().len(), 2, "the person went on");
    assert!(queue.warning.is_none());

    // At 2×, 4000 makes 8000: not over the line.
    let mut queue = scratch.queue();
    queue.add(&[scratch.picture("edge.png", 8, 8)]);
    queue.items[0].size = Some((4096, 4000));
    assert_eq!(queue.upscale().len(), 1);
}

#[test]
fn the_rough_time_is_20_s_a_megapixel() {
    assert_eq!(estimate(1000, 1000), 20);
    assert_eq!(estimate(2048, 2048), 84);
    assert_eq!(rough(3), "about 10 s");
    assert_eq!(rough(41), "about 50 s");
    assert_eq!(rough(300), "about 5 min");
    assert_eq!(rough(7200), "about 2 h 0 min");
}

#[test]
fn the_before_after_shows_the_same_place() {
    let source = RgbaImage::from_fn(100, 100, |x, y| Rgba([x as u8, y as u8, 0, 255]));
    let result = imageops::resize(&source, 400, 400, FilterType::Nearest);
    let shown = before_after(&source, &result, Scale::X4);
    assert_eq!(shown.dimensions(), (DETAIL, DETAIL));
    // From the result's middle (80 px in, whole source pixels): the left
    // half the source's pixels enlarged, the right half the result's.
    assert_eq!(shown.get_pixel(DETAIL / 2 - 4, 50).0, [49, 32, 0, 255]);
    assert_eq!(shown.get_pixel(DETAIL / 2 + 4, 50).0, [51, 32, 0, 255]);
    assert_eq!(shown.get_pixel(DETAIL / 2, 0).0, [0xe9, 0xe9, 0xe3, 255], "the line");
    // A result smaller than the detail is shown whole.
    let tiny = RgbaImage::from_pixel(5, 3, Rgba([1, 2, 3, 128]));
    assert_eq!(before_after(&tiny, &RgbaImage::new(10, 6), Scale::X2).dimensions(), (6, 6));
}

#[test]
fn the_engine_is_named() {
    let mut queue = Queue::new(None);
    assert_eq!(queue.engine_line(), "loading the model…");
    queue.heard(Event::Engine(Ok(())));
    assert_eq!(queue.engine_line(), "on ONNX Runtime");
    // Without ONNX Runtime: it can't run here, said plainly, why in full.
    let why = "the Upscaler can't run here: ONNX Runtime can't be loaded (libonnxruntime.so.1 not found)";
    queue.heard(Event::Engine(Err(Unloaded::NoRuntime(why.to_owned()))));
    assert_eq!(queue.engine_line(), "can't run here: ONNX Runtime isn't installed");
    assert_eq!(queue.engine_note(), why);
    queue.heard(Event::Engine(Err(Unloaded::Model("realesr-general-x4v3.onnx not found".to_owned()))));
    assert_eq!(queue.engine_line(), "the model couldn't load");
    // No home folder: nothing to write into, said so.
    queue.items.push(Item {
        id: 0,
        path: "a.png".into(),
        name: "a".into(),
        state: State::Waiting,
        size: Some((4, 4)),
        shown: None,
        revision: 0,
    });
    assert!(queue.upscale().is_empty());
    assert_eq!(queue.status, "No home folder to write into.");
}

/// Show in output folder ([418]): only a finished picture has a result to
/// show; Files is handed the result itself, or its folder once it's gone;
/// and where Files can't be started the status line says so. `start`
/// stands in for Files, so no program is started.
#[test]
fn a_finished_picture_is_shown_in_its_folder() {
    let scratch = Scratch::new("show");
    let mut queue = scratch.queue();
    let a = scratch.picture("a.png", 10, 8);
    let broken = scratch.0.join("in/broken.png");
    fs::write(&broken, b"not a picture").expect("a file");
    let c = scratch.picture("c.png", 6, 6);
    queue.add(&[a, broken, c]);
    let jobs = queue.upscale();
    for event in worked_from(&queue, queue.denoise, jobs) {
        queue.heard(event);
    }
    let waiting = scratch.picture("d.png", 4, 4);
    queue.add(&[waiting]);
    let status = queue.status.clone();

    // Only the finished ones have a result: not the failed one, nor the
    // one waiting.
    assert!(queue.result(0).is_some() && queue.result(2).is_some());
    assert!(queue.result(1).is_none() && queue.result(3).is_none() && queue.result(9).is_none());
    let handed = RefCell::new(Vec::new());
    let start = |path: &Path| {
        handed.borrow_mut().push(path.to_owned());
        Ok(())
    };
    queue.show_in_folder(1, start);
    queue.show_in_folder(3, start);
    assert!(handed.borrow().is_empty(), "no menu, so nothing is started");

    // The result itself, in the output folder: Files opens there with it
    // selected. Nothing else changes.
    let result = queue.result(0).expect("a result").to_owned();
    assert_eq!(result.parent(), Some(scratch.0.join("Upscaler").as_path()));
    queue.show_in_folder(0, start);
    assert_eq!(handed.borrow().as_slice(), std::slice::from_ref(&result));
    assert_eq!(queue.status, status);

    // Files can't be started: said in the status line.
    queue.show_in_folder(0, |_| Err(std::io::Error::new(std::io::ErrorKind::NotFound, "not found")));
    let name = result.file_name().expect("a name").to_string_lossy().into_owned();
    assert_eq!(queue.status, format!("Couldn't start Files to show {name}: not found"));
    assert_eq!(queue.items.len(), 4, "nothing else changes");

    // The result deleted since: Files opens on its folder, and the status
    // line says why it isn't selected.
    fs::remove_file(&result).expect("deleted");
    handed.borrow_mut().clear();
    queue.show_in_folder(0, start);
    assert_eq!(handed.borrow().as_slice(), [scratch.0.join("Upscaler")]);
    assert!(queue.status.starts_with(&format!("{name} isn't in ")), "{}", queue.status);
}

/// Without ONNX Runtime every picture of a run fails with the reason, and
/// the window's engine line says the Upscaler can't run here.
#[test]
fn without_onnx_runtime_each_picture_says_why() {
    let scratch = Scratch::new("no-runtime");
    let mut queue = scratch.queue();
    queue.add(&[scratch.picture("a.png", 4, 4), scratch.picture("b.png", 4, 4)]);
    let jobs = queue.upscale();
    let (send, receive) = mpsc::channel();
    for job in jobs {
        send.send(job).expect("sent");
    }
    drop(send);
    let missing = |_: f32| Err(Error::Unavailable(zyme_onnx::Unavailable::new("libonnxruntime.so.1 not found")));
    let heard = RefCell::new(Vec::new());
    work(&receive, &queue.batch, 0.5, missing, |event| heard.borrow_mut().push(event));
    for event in heard.into_inner() {
        if let Event::Done { result, .. } = &event {
            let Err(why) = result else { panic!("upscaled without ONNX Runtime") };
            assert!(why.contains("can't run here") && why.contains("libonnxruntime.so.1 not found"), "{why}");
        }
        queue.heard(event);
    }
    assert_eq!(queue.engine_line(), "can't run here: ONNX Runtime isn't installed");
}
