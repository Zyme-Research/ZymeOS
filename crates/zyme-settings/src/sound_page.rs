//! The Sound page ([147], Linux only): the output and input devices with
//! the default marked, and the default's volume and mute for each.
//!
//! PipeWire is asked through `wpctl` (`sound.rs`) on one worker thread, as
//! the Network page asks nmcli: the page sends [`Job`]s, takes back
//! [`Outcome`]s, and after every action the worker reads `wpctl status`
//! again, so what's shown is what PipeWire has. A slider dragged sends a
//! volume per step; the worker runs only the newest of those still waiting
//! for a device. While the page is open it reads again every
//! [`REFRESH_EVERY`], so a device plugged in, or a volume changed by a key,
//! shows.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use crate::sound::{Action, Side, Snapshot, Wpctl};
use crate::{App, Opened, SoundDevice};

/// How often the page reads PipeWire again while it's open.
pub const REFRESH_EVERY: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    Read,
    /// Do this, then read again.
    Act(Action),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Read(Result<Snapshot, String>),
    Done(Action, Result<(), String>),
}

/// Runs what's waiting, in order, but a volume for a device that's set
/// again later in the batch is skipped (a slider's drag), and every read
/// is one read at the end.
pub fn run(wpctl: &Wpctl, jobs: Vec<Job>) -> Vec<Outcome> {
    let actions: Vec<&Action> = jobs
        .iter()
        .filter_map(|job| match job {
            Job::Act(action) => Some(action),
            Job::Read => None,
        })
        .collect();
    let mut outcomes = Vec::new();
    for (i, action) in actions.iter().enumerate() {
        let superseded = matches!(action, Action::Volume(id, _)
            if actions[i + 1..].iter().any(|later| matches!(later, Action::Volume(other, _) if other == id)));
        let result = if superseded { Ok(()) } else { wpctl.act(action) };
        outcomes.push(Outcome::Done((*action).clone(), result));
    }
    if !jobs.is_empty() {
        outcomes.push(Outcome::Read(wpctl.read()));
    }
    outcomes
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    pub snapshot: Snapshot,
    /// "" once read; else what it's doing, or why it can't read.
    pub status: String,
    /// The last action's failure; "" for none.
    pub notice: String,
    /// A read is on its way: another isn't asked for.
    pub reading: bool,
    /// Actions sent and not yet done.
    pub in_flight: usize,
    /// The volume last asked for, each side, shown in place of what was
    /// read until the asking is done (so a dragged slider doesn't jump
    /// back to a read from before it moved).
    pub asked: [Option<f32>; 2],
}

impl Default for Page {
    fn default() -> Page {
        Page {
            snapshot: Snapshot::default(),
            status: "Reading the sound devices…".to_owned(),
            notice: String::new(),
            reading: false,
            in_flight: 0,
            asked: [None, None],
        }
    }
}

fn slot(side: Side) -> usize {
    match side {
        Side::Output => 0,
        Side::Input => 1,
    }
}

impl Page {
    /// A read, unless one is on its way.
    pub fn read(&mut self) -> Option<Job> {
        if self.reading {
            return None;
        }
        self.reading = true;
        Some(Job::Read)
    }

    pub fn loaded(&mut self, read: Result<Snapshot, String>) {
        self.reading = false;
        if self.in_flight == 0 {
            self.asked = [None, None];
        }
        match read {
            Ok(snapshot) => {
                self.status = if snapshot.outputs.is_empty() && snapshot.inputs.is_empty() {
                    "No sound devices found.".to_owned()
                } else {
                    String::new()
                };
                self.snapshot = snapshot;
            }
            Err(why) => {
                self.status = why;
                self.snapshot = Snapshot::default();
            }
        }
    }

    fn act(&mut self, action: Action) -> Job {
        self.in_flight += 1;
        self.notice.clear();
        self.reading = true;
        Job::Act(action)
    }

    pub fn done(&mut self, result: Result<(), String>) {
        self.in_flight = self.in_flight.saturating_sub(1);
        if let Err(why) = result {
            self.notice = why;
        }
    }

    /// A device clicked: where sound goes (or comes from) now.
    pub fn choose(&mut self, side: Side, id: u32) -> Option<Job> {
        let device = self.snapshot.devices(side).iter().find(|device| device.id == id)?;
        if device.default {
            return None;
        }
        Some(self.act(Action::Default(id)))
    }

    /// The default device's volume, 0.0 to 1.0.
    pub fn volume(&mut self, side: Side, volume: f32) -> Option<Job> {
        let id = self.snapshot.default_device(side)?.id;
        let volume = volume.clamp(0.0, 1.0);
        self.asked[slot(side)] = Some(volume);
        Some(self.act(Action::Volume(id, volume)))
    }

    pub fn mute(&mut self, side: Side, muted: bool) -> Option<Job> {
        let device = self.snapshot.default_device(side)?;
        if device.muted == muted {
            return None;
        }
        let id = device.id;
        Some(self.act(Action::Mute(id, muted)))
    }

    /// The default device's volume as the slider shows it, 0.0 to 1.0
    /// (more than 100% shows as 100%).
    pub fn shown_volume(&self, side: Side) -> f32 {
        self.asked[slot(side)]
            .or_else(|| self.snapshot.default_device(side).map(|device| device.volume))
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
    }

    pub fn muted(&self, side: Side) -> bool {
        self.snapshot.default_device(side).is_some_and(|device| device.muted)
    }

    pub fn rows(&self, side: Side) -> Vec<SoundDevice> {
        let default = self.snapshot.default_device(side).map(|device| device.id);
        self.snapshot
            .devices(side)
            .iter()
            .map(|device| SoundDevice {
                id: i32::try_from(device.id).unwrap_or(-1),
                name: device.name.as_str().into(),
                default: Some(device.id) == default,
            })
            .collect()
    }
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_sound_status(page.status.as_str().into());
    app.set_sound_notice(page.notice.as_str().into());
    app.set_sound_outputs(ModelRc::new(VecModel::from(page.rows(Side::Output))));
    app.set_sound_inputs(ModelRc::new(VecModel::from(page.rows(Side::Input))));
    app.set_output_volume(page.shown_volume(Side::Output) * 100.0);
    app.set_input_volume(page.shown_volume(Side::Input) * 100.0);
    app.set_output_muted(page.muted(Side::Output));
    app.set_input_muted(page.muted(Side::Input));
}

pub fn apply(page: &mut Page, outcome: Outcome) {
    match outcome {
        Outcome::Read(read) => page.loaded(read),
        Outcome::Done(_, result) => page.done(result),
    }
}

/// Where the page's jobs go: the worker, or a list in the tests.
pub type Sink = Rc<dyn Fn(Job)>;

/// Starts the worker thread over `wpctl`: it takes every job waiting, runs
/// them ([`run`]), hands the outcomes over through a queue and wakes the
/// page with `sound-ready`. Returns where to send jobs.
pub fn worker(app: &App, page: Rc<RefCell<Page>>, wpctl: Wpctl) -> Sink {
    let queue: Arc<Mutex<VecDeque<Outcome>>> = Arc::default();
    app.on_sound_ready({
        let weak = app.as_weak();
        let queue = Arc::clone(&queue);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let outcomes: Vec<Outcome> = queue.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
            let mut page = page.borrow_mut();
            for outcome in outcomes {
                apply(&mut page, outcome);
            }
            show(&app, &page);
        }
    });
    let (send, jobs) = mpsc::channel::<Job>();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        while let Ok(first) = jobs.recv() {
            let mut batch = vec![first];
            batch.extend(jobs.try_iter());
            let outcomes = run(&wpctl, batch);
            if let Ok(mut queue) = queue.lock() {
                queue.extend(outcomes);
            }
            let _ = weak.upgrade_in_event_loop(|app| app.invoke_sound_ready());
        }
    });
    Rc::new(move |job| {
        let _ = send.send(job);
    })
}

/// Which side a callback's `input` flag means.
fn side(input: bool) -> Side {
    if input { Side::Input } else { Side::Output }
}

/// Wires the page's callbacks, and its refresh timer, to `page`; jobs go to
/// `sink`. The timer runs only while the page is open.
pub fn attach(app: &App, page: Rc<RefCell<Page>>, sink: Sink, opened: &Opened) {
    show(app, &page.borrow());
    let timer = Rc::new(Timer::default());

    let ask = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |make: &dyn Fn(&mut Page) -> Option<Job>| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            let job = make(&mut page);
            show(&app, &page);
            if let Some(job) = job {
                sink(job);
            }
        }
    };
    let ask = Rc::new(ask);

    opened.add({
        let ask = Rc::clone(&ask);
        move |id| {
            if id != "sound" {
                timer.stop();
                return;
            }
            ask(&Page::read);
            let ask = Rc::clone(&ask);
            timer.start(TimerMode::Repeated, REFRESH_EVERY, move || ask(&Page::read));
        }
    });
    app.on_sound_choose({
        let ask = Rc::clone(&ask);
        move |input, id| {
            let Ok(id) = u32::try_from(id) else { return };
            ask(&|page| page.choose(side(input), id));
        }
    });
    app.on_sound_volume({
        let ask = Rc::clone(&ask);
        move |input, percent| ask(&|page| page.volume(side(input), percent / 100.0))
    });
    app.on_sound_mute({
        let ask = Rc::clone(&ask);
        move |input, muted| ask(&|page| page.mute(side(input), muted))
    });
}
