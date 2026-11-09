//! The Date & Time page ([174], Linux only): the date and time, ticking;
//! the time zone; network time on or off and whether the clock is
//! synchronised; and a searchable list of zones to choose from.
//!
//! timedated is asked through `timedatectl` (`datetime.rs`) on one worker
//! thread, as the Sound page asks wpctl: the page sends [`Job`]s, takes back
//! [`Outcome`]s, and after every action the worker reads `timedatectl show`
//! again, so what's shown is what timedated has. The zones are read once,
//! the first time the page opens. While it's open the clock ticks every
//! [`TICK`] from chrono's local time (which follows `/etc/localtime`, so a new
//! zone shows at the next tick) and the rest is read again every
//! [`REFRESH_EVERY`], so "Not synchronised yet" turns over by itself.

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, Timer, TimerMode, VecModel};

use crate::datetime::{Action, Clock, Timedatectl, city, matches};
use crate::{App, Opened, ZoneRow};

/// How often the clock on the page ticks.
pub const TICK: Duration = Duration::from_secs(1);
/// How often the page reads timedated again while it's open.
pub const REFRESH_EVERY: Duration = Duration::from_secs(5);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    Read,
    /// The zones timedatectl offers.
    Zones,
    /// Do this, then read again.
    Act(Action),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Read(Result<Clock, String>),
    Zones(Result<Vec<String>, String>),
    Done(Action, Result<(), String>),
}

/// Runs what's waiting, in order; every read (and the read after each
/// action) is one read at the end.
pub fn run(timedatectl: &Timedatectl, jobs: Vec<Job>) -> Vec<Outcome> {
    let mut outcomes = Vec::new();
    let mut read = false;
    for job in jobs {
        match job {
            Job::Read => read = true,
            Job::Zones => outcomes.push(Outcome::Zones(timedatectl.zones())),
            Job::Act(action) => {
                let result = timedatectl.act(&action);
                outcomes.push(Outcome::Done(action, result));
                read = true;
            }
        }
    }
    if read {
        outcomes.push(Outcome::Read(timedatectl.read()));
    }
    outcomes
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    pub clock: Clock,
    /// "" once read; else what it's doing, or why it can't read.
    pub status: String,
    /// The last action's failure, or why the zones couldn't be read; "" for
    /// none.
    pub notice: String,
    /// A read is on its way: another isn't asked for.
    pub reading: bool,
    /// Actions sent and not yet done.
    pub in_flight: usize,
    /// Network time as last asked for, shown in place of what was read until
    /// the asking is done.
    pub asked_ntp: Option<bool>,
    /// Every zone timedatectl offers, in its order (by ID).
    pub zones: Vec<String>,
    /// The zones have been asked for (once).
    pub zones_asked: bool,
    /// What's typed in the search.
    pub query: String,
    /// The list's rows need putting into the window again.
    rows_stale: bool,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            clock: Clock::default(),
            status: "Reading the clock…".to_owned(),
            notice: String::new(),
            reading: false,
            in_flight: 0,
            asked_ntp: None,
            zones: Vec::new(),
            zones_asked: false,
            query: String::new(),
            rows_stale: true,
        }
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

    /// The zones, the first time only.
    pub fn read_zones(&mut self) -> Option<Job> {
        if self.zones_asked {
            return None;
        }
        self.zones_asked = true;
        Some(Job::Zones)
    }

    pub fn loaded(&mut self, read: Result<Clock, String>) {
        self.reading = false;
        if self.in_flight == 0 {
            self.asked_ntp = None;
        }
        match read {
            Ok(clock) => {
                self.status.clear();
                if clock.zone != self.clock.zone {
                    self.rows_stale = true;
                }
                self.clock = clock;
            }
            Err(why) => {
                self.status = why;
                self.clock = Clock::default();
            }
        }
    }

    pub fn zones_loaded(&mut self, zones: Result<Vec<String>, String>) {
        match zones {
            Ok(zones) => self.zones = zones,
            Err(why) => self.notice = why,
        }
        self.rows_stale = true;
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

    /// The Automatic time switch: network time on or off.
    pub fn ntp(&mut self, on: bool) -> Option<Job> {
        if !self.clock.can_ntp || self.shown_ntp() == on {
            return None;
        }
        self.asked_ntp = Some(on);
        Some(self.act(Action::Ntp(on)))
    }

    /// A zone clicked: only one timedatectl offered, and not the current.
    pub fn choose(&mut self, zone: &str) -> Option<Job> {
        if zone == self.clock.zone || !self.zones.iter().any(|known| known == zone) {
            return None;
        }
        Some(self.act(Action::Zone(zone.to_owned())))
    }

    pub fn search(&mut self, query: &str) {
        query.clone_into(&mut self.query);
        self.rows_stale = true;
    }

    /// Network time as the switch shows it.
    pub fn shown_ntp(&self) -> bool {
        self.asked_ntp.unwrap_or(self.clock.ntp)
    }

    /// The zones the search finds, the current one marked.
    pub fn rows(&self) -> Vec<ZoneRow> {
        self.zones
            .iter()
            .filter(|zone| matches(zone, &self.query))
            .map(|zone| ZoneRow {
                id: zone.as_str().into(),
                city: city(zone).into(),
                current: *zone == self.clock.zone,
            })
            .collect()
    }

    /// The zone as the page names it.
    pub fn zone_words(&self) -> String {
        if self.clock.zone.is_empty() { "None set (UTC)".to_owned() } else { self.clock.zone.clone() }
    }
}

/// Puts the date and time into the window: chrono's local time, which
/// follows `/etc/localtime`.
pub fn tick(app: &App) {
    let now = chrono::Local::now();
    app.set_datetime_time(now.format("%H:%M:%S").to_string().into());
    app.set_datetime_date(now.format("%A %-d %B %Y").to_string().into());
    app.set_datetime_offset(now.format("UTC%:z").to_string().into());
}

/// Puts the page's state into the window; the list only when it changed.
pub fn show(app: &App, page: &mut Page) {
    app.set_datetime_status(page.status.as_str().into());
    app.set_datetime_notice(page.notice.as_str().into());
    app.set_datetime_zone(page.zone_words().into());
    app.set_datetime_can_ntp(page.clock.can_ntp);
    app.set_datetime_ntp(page.shown_ntp());
    app.set_datetime_sync(page.clock.sync_words().into());
    app.set_datetime_zones_read(!page.zones.is_empty());
    if page.rows_stale {
        page.rows_stale = false;
        app.set_datetime_zones(ModelRc::new(VecModel::from(page.rows())));
    }
    tick(app);
}

pub fn apply(page: &mut Page, outcome: Outcome) {
    match outcome {
        Outcome::Read(read) => page.loaded(read),
        Outcome::Zones(zones) => page.zones_loaded(zones),
        Outcome::Done(_, result) => page.done(result),
    }
}

/// Where the page's jobs go: the worker, or a list in the tests.
pub type Sink = Rc<dyn Fn(Job)>;

/// Starts the worker thread over `timedatectl`: it takes every job waiting,
/// runs them ([`run`]), hands the outcomes over through a queue and wakes the
/// page with `datetime-ready`. Returns where to send jobs.
pub fn worker(app: &App, page: Rc<RefCell<Page>>, timedatectl: Timedatectl) -> Sink {
    let queue: Arc<Mutex<VecDeque<Outcome>>> = Arc::default();
    app.on_datetime_ready({
        let weak = app.as_weak();
        let queue = Arc::clone(&queue);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let outcomes: Vec<Outcome> = queue.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
            let mut page = page.borrow_mut();
            for outcome in outcomes {
                apply(&mut page, outcome);
            }
            show(&app, &mut page);
        }
    });
    let (send, jobs) = mpsc::channel::<Job>();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        while let Ok(first) = jobs.recv() {
            let mut batch = vec![first];
            batch.extend(jobs.try_iter());
            let outcomes = run(&timedatectl, batch);
            if let Ok(mut queue) = queue.lock() {
                queue.extend(outcomes);
            }
            let _ = weak.upgrade_in_event_loop(|app| app.invoke_datetime_ready());
        }
    });
    Rc::new(move |job| {
        let _ = send.send(job);
    })
}

/// Wires the page's callbacks, and its clock, to `page`; jobs go to `sink`.
/// The clock ticks only while the page is open, and every
/// [`REFRESH_EVERY`]'s worth of ticks reads timedated again.
pub fn attach(app: &App, page: Rc<RefCell<Page>>, sink: Sink, opened: &Opened) {
    show(app, &mut page.borrow_mut());
    let timer = Rc::new(Timer::default());

    let ask = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        move |make: &dyn Fn(&mut Page) -> Option<Job>| {
            let Some(app) = weak.upgrade() else { return };
            let mut page = page.borrow_mut();
            let job = make(&mut page);
            show(&app, &mut page);
            if let Some(job) = job {
                sink(job);
            }
        }
    };
    let ask = Rc::new(ask);

    opened.add({
        let ask = Rc::clone(&ask);
        let weak = app.as_weak();
        move |id| {
            if id != "datetime" {
                timer.stop();
                return;
            }
            ask(&Page::read);
            ask(&Page::read_zones);
            let ask = Rc::clone(&ask);
            let weak = weak.clone();
            let ticks = Cell::new(0u32);
            let every = u32::try_from(REFRESH_EVERY.as_secs() / TICK.as_secs()).unwrap_or(1).max(1);
            timer.start(TimerMode::Repeated, TICK, move || {
                if let Some(app) = weak.upgrade() {
                    tick(&app);
                }
                ticks.set((ticks.get() + 1) % every);
                if ticks.get() == 0 {
                    ask(&Page::read);
                }
            });
        }
    });
    app.on_datetime_ntp_set({
        let ask = Rc::clone(&ask);
        move |on| ask(&|page| page.ntp(on))
    });
    app.on_datetime_zone_chosen({
        let ask = Rc::clone(&ask);
        move |zone| ask(&|page| page.choose(&zone))
    });
    app.on_datetime_search({
        let ask = Rc::clone(&ask);
        move |query| {
            ask(&|page| {
                page.search(&query);
                None
            })
        }
    });
}
