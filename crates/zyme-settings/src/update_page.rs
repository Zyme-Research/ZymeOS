//! The Updates page ([464], Linux only): the installed Zyme OS version, a
//! **Check for updates** button, and after a check either "Zyme OS is up
//! to date" or what will change (package, from, to, size) with the
//! download and an **Update now** button.
//!
//! Nothing is checked until the button is pressed: opening the page reads
//! only the version. `zyme-update` (`update.rs`) runs on one worker thread,
//! as the other pages run their programs: the page sends [`Job`]s and takes
//! back [`Outcome`]s, here one at a time as they come, so an update's
//! progress shows line by line and the window stays usable throughout.
//!
//! **Update now checks first.** `zyme-update apply` installs what the last
//! check found without refreshing the lists, so [`Job::Update`] runs
//! `check` again just before `apply`, then once more after a good one, so
//! the page ends on what apt now says ("up to date") rather than on hope.
//!
//! **Closing mid-update says so.** While an update runs, closing the window
//! keeps it open and shows a sheet: closing would leave the upgrade half
//! done. The person can keep it open or have it close itself once the
//! update is over. A check can be closed on at any time.
//!
//! **A restart is offered, never taken.** After an update that replaced the
//! kernel, the session or the shell ([`Plan::needs_restart`]), the page says
//! a restart is needed and offers one, asked twice, since open apps close
//! without asking to save.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::update::{Event, Failure, Plan, Updater, human_size};
use crate::{App, Opened, UpdateRow};

/// How many of apt's latest lines the page shows while it updates.
pub const LOG_SHOWN: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Job {
    /// The installed version.
    Version,
    /// `zyme-update check`.
    Check,
    /// `check`, then `apply` if anything waits, then `check` again.
    Update,
    /// The computer restarted.
    Restart,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Version(String),
    Checked(Result<Plan, Failure>),
    /// A line of `apply`, as it comes.
    Event(Event),
    Applied(Result<(), Failure>),
    Restarted(Result<(), String>),
    /// A check, an update or a restart is over.
    Finished,
}

/// Runs `job`, handing each outcome to `emit` as it comes.
pub fn run(updater: &Updater, job: Job, emit: &mut dyn FnMut(Outcome)) {
    match job {
        Job::Version => {
            emit(Outcome::Version(updater.version()));
            return;
        }
        Job::Check => emit(Outcome::Checked(updater.check())),
        Job::Update => {
            let checked = updater.check();
            let waiting = matches!(&checked, Ok(plan) if !plan.is_empty());
            emit(Outcome::Checked(checked));
            if waiting {
                let applied = updater.apply(&mut |event| emit(Outcome::Event(event)));
                let ok = applied.is_ok();
                emit(Outcome::Applied(applied));
                if ok {
                    emit(Outcome::Checked(updater.check()));
                    emit(Outcome::Version(updater.version()));
                }
            }
        }
        Job::Restart => emit(Outcome::Restarted(updater.restart())),
    }
    emit(Outcome::Finished);
}

/// What runs now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Busy {
    Checking,
    Updating,
    Restarting,
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    /// The installed Zyme OS, "…" until read.
    pub version: String,
    version_asked: bool,
    pub busy: Option<Busy>,
    /// What the last check found; `None` before one, or after one failed.
    pub plan: Option<Plan>,
    /// Why the last check, update or restart failed.
    pub failure: Option<Failure>,
    /// While updating: the stage and apt's line, and its percent (0–100).
    pub progress: String,
    pub percent: f64,
    /// apt's latest lines while updating.
    pub log: VecDeque<String>,
    /// What an update in this run replaced that needs a restart.
    pub restart: Vec<&'static str>,
    /// Restart was pressed once: the page asks again.
    pub confirming_restart: bool,
    /// The window was asked to close mid-update: the sheet shows.
    pub closing: bool,
    /// Close the window once the update is over.
    pub close_when_done: bool,
    /// The list's rows need putting into the window again.
    rows_stale: bool,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            version: "…".to_owned(),
            version_asked: false,
            busy: None,
            plan: None,
            failure: None,
            progress: String::new(),
            percent: 0.0,
            log: VecDeque::new(),
            restart: Vec::new(),
            confirming_restart: false,
            closing: false,
            close_when_done: false,
            rows_stale: true,
        }
    }
}

impl Page {
    /// The page opened: the version, the first time only. Nothing is checked.
    pub fn open(&mut self) -> Option<Job> {
        if self.version_asked {
            return None;
        }
        self.version_asked = true;
        Some(Job::Version)
    }

    /// Check for updates, unless something runs.
    pub fn check(&mut self) -> Option<Job> {
        self.start(Busy::Checking)?;
        Some(Job::Check)
    }

    /// Update now: only with updates waiting, and nothing running.
    pub fn update(&mut self) -> Option<Job> {
        if !self.can_update() {
            return None;
        }
        self.start(Busy::Updating)?;
        self.log.clear();
        self.progress.clear();
        self.percent = 0.0;
        Some(Job::Update)
    }

    /// The first press of Restart: asked again.
    pub fn ask_restart(&mut self) {
        if !self.restart.is_empty() && self.busy.is_none() {
            self.confirming_restart = true;
        }
    }

    /// Restart now, the second press.
    pub fn restart_now(&mut self) -> Option<Job> {
        if !self.confirming_restart {
            return None;
        }
        self.confirming_restart = false;
        self.start(Busy::Restarting)?;
        Some(Job::Restart)
    }

    pub fn not_yet(&mut self) {
        self.confirming_restart = false;
    }

    fn start(&mut self, busy: Busy) -> Option<()> {
        if self.busy.is_some() {
            return None;
        }
        self.busy = Some(busy);
        self.failure = None;
        Some(())
    }

    /// Whether Update now is offered: a check found updates, and nothing runs.
    pub fn can_update(&self) -> bool {
        self.busy.is_none() && self.plan.as_ref().is_some_and(|plan| !plan.is_empty())
    }

    /// The window asked to close: `true` lets it. Mid-update it stays, and
    /// the sheet says why.
    pub fn close_requested(&mut self) -> bool {
        if self.busy == Some(Busy::Updating) {
            self.closing = true;
            return false;
        }
        true
    }

    /// The sheet's answers.
    pub fn keep_open(&mut self) {
        self.closing = false;
    }

    pub fn close_when_done(&mut self) {
        self.closing = false;
        self.close_when_done = true;
    }

    /// The window should go now: asked to close once the update was over,
    /// and it is.
    pub fn should_close(&self) -> bool {
        self.close_when_done && self.busy.is_none()
    }

    pub fn apply(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Version(version) => self.version = version,
            Outcome::Checked(Ok(plan)) => {
                self.plan = Some(plan);
                self.rows_stale = true;
            }
            Outcome::Checked(Err(failure)) => {
                self.plan = None;
                self.failure = Some(failure);
                self.rows_stale = true;
            }
            Outcome::Event(event) => self.event(event),
            Outcome::Applied(Ok(())) => {
                // The plan is still the one checked just before: what was
                // replaced.
                for what in self.plan.as_ref().map(Plan::needs_restart).unwrap_or_default() {
                    if !self.restart.contains(&what) {
                        self.restart.push(what);
                    }
                }
            }
            Outcome::Applied(Err(failure)) => self.failure = Some(failure),
            Outcome::Restarted(result) => {
                if let Err(why) = result {
                    self.failure = Some(Failure { words: why, detail: String::new() });
                }
            }
            Outcome::Finished => {
                self.busy = None;
                self.progress.clear();
            }
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Progress { stage, percent, message } => {
                let stage = if stage == "download" { "Downloading" } else { "Installing" };
                self.progress = if message.is_empty() { format!("{stage}…") } else { format!("{stage}: {message}") };
                self.percent = percent;
            }
            Event::Log(line) => self.log_line(line),
            Event::Error { message } => self.log_line(format!("Error: {message}")),
            Event::Done { .. } => {}
        }
    }

    fn log_line(&mut self, line: String) {
        self.log.push_back(line);
        while self.log.len() > LOG_SHOWN {
            self.log.pop_front();
        }
    }

    /// The page's one line saying where things stand.
    pub fn headline(&self) -> String {
        match self.busy {
            Some(Busy::Checking) => return "Checking for updates…".to_owned(),
            Some(Busy::Updating) if self.progress.is_empty() => return "Checking for updates first…".to_owned(),
            Some(Busy::Updating) => return self.progress.clone(),
            Some(Busy::Restarting) => return "Restarting…".to_owned(),
            None => {}
        }
        match &self.plan {
            None if self.failure.is_some() => String::new(),
            None => "Nothing checked yet. Zyme OS looks for updates only when you ask.".to_owned(),
            Some(plan) if plan.is_empty() => "Zyme OS is up to date.".to_owned(),
            Some(plan) => {
                let count = plan.changes.len();
                let noun = if count == 1 { "update" } else { "updates" };
                if plan.download == 0 {
                    format!("{count} {noun} waiting, nothing to download.")
                } else {
                    format!("{count} {noun} waiting, {} to download.", human_size(plan.download))
                }
            }
        }
    }

    /// The restart line: what was replaced; empty with nothing to restart for.
    pub fn restart_words(&self) -> String {
        let what = match self.restart.as_slice() {
            [] => return String::new(),
            [one] => (*one).to_owned(),
            [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        };
        format!("Restart to finish: the update replaced {what}.")
    }

    /// The changes as the list shows them; none while updating.
    pub fn rows(&self) -> Vec<UpdateRow> {
        let Some(plan) = &self.plan else { return Vec::new() };
        plan.changes
            .iter()
            .map(|change| UpdateRow {
                package: change.package.as_str().into(),
                versions: change.versions().into(),
                size: if change.size > 0 { human_size(change.size).into() } else { "".into() },
            })
            .collect()
    }
}

/// Puts the page's state into the window; the list only when it changed.
pub fn show(app: &App, page: &mut Page) {
    app.set_updates_version(page.version.as_str().into());
    app.set_updates_busy(page.busy.is_some());
    app.set_updates_updating(page.busy == Some(Busy::Updating));
    app.set_updates_can_update(page.can_update());
    app.set_updates_headline(page.headline().into());
    let (words, detail) = page.failure.as_ref().map_or(("", ""), |f| (f.words.as_str(), f.detail.as_str()));
    app.set_updates_failure(words.into());
    app.set_updates_detail(detail.into());
    app.set_updates_percent((page.percent / 100.0) as f32);
    let log: Vec<&str> = page.log.iter().map(String::as_str).collect();
    app.set_updates_log(log.join("\n").into());
    app.set_updates_restart(page.restart_words().into());
    app.set_updates_confirming_restart(page.confirming_restart);
    app.set_updates_closing(page.closing);
    if page.rows_stale {
        page.rows_stale = false;
        app.set_updates_changes(ModelRc::new(VecModel::from(page.rows())));
    }
}

/// Where the page's jobs go: the worker, or a list in the tests.
pub type Sink = Rc<dyn Fn(Job)>;

/// Starts the worker thread over `zyme-update`: it runs each job in turn
/// ([`run`]), handing every outcome over through a queue as it comes and
/// waking the page with `updates-ready`. Returns where to send jobs.
pub fn worker(app: &App, page: Rc<RefCell<Page>>, updater: Updater) -> Sink {
    let queue: Arc<Mutex<VecDeque<Outcome>>> = Arc::default();
    app.on_updates_ready({
        let weak = app.as_weak();
        let queue = Arc::clone(&queue);
        move || {
            let Some(app) = weak.upgrade() else { return };
            let outcomes: Vec<Outcome> = queue.lock().map(|mut q| q.drain(..).collect()).unwrap_or_default();
            let mut page = page.borrow_mut();
            for outcome in outcomes {
                page.apply(outcome);
            }
            show(&app, &mut page);
            if page.should_close() {
                let _ = app.hide();
            }
        }
    });
    let (send, jobs) = mpsc::channel::<Job>();
    let weak = app.as_weak();
    std::thread::spawn(move || {
        while let Ok(job) = jobs.recv() {
            run(&updater, job, &mut |outcome| {
                if let Ok(mut queue) = queue.lock() {
                    queue.push_back(outcome);
                }
                let _ = weak.upgrade_in_event_loop(|app| app.invoke_updates_ready());
            });
        }
    });
    Rc::new(move |job| {
        let _ = send.send(job);
    })
}

/// Wires the page's buttons, and the window's close, to `page`; jobs go to
/// `sink`.
pub fn attach(app: &App, page: Rc<RefCell<Page>>, sink: Sink, opened: &Opened) {
    show(app, &mut page.borrow_mut());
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
    // A button's change with no job.
    let just = |change: fn(&mut Page)| {
        move |page: &mut Page| -> Option<Job> {
            change(page);
            None
        }
    };

    opened.add({
        let ask = Rc::clone(&ask);
        move |id| {
            if id == "updates" {
                ask(&Page::open);
            }
        }
    });
    app.on_updates_check({
        let ask = Rc::clone(&ask);
        move || ask(&Page::check)
    });
    app.on_updates_update({
        let ask = Rc::clone(&ask);
        move || ask(&Page::update)
    });
    app.on_updates_restart_ask({
        let ask = Rc::clone(&ask);
        move || ask(&just(Page::ask_restart))
    });
    app.on_updates_restart_now({
        let ask = Rc::clone(&ask);
        move || ask(&Page::restart_now)
    });
    app.on_updates_not_yet({
        let ask = Rc::clone(&ask);
        move || ask(&just(Page::not_yet))
    });
    app.on_updates_keep_open({
        let ask = Rc::clone(&ask);
        move || ask(&just(Page::keep_open))
    });
    app.on_updates_close_when_done({
        let ask = Rc::clone(&ask);
        move || ask(&just(Page::close_when_done))
    });
    app.window().on_close_requested({
        let weak = app.as_weak();
        move || {
            let Some(app) = weak.upgrade() else { return slint::CloseRequestResponse::HideWindow };
            let mut page = page.borrow_mut();
            let close = page.close_requested();
            show(&app, &mut page);
            if close { slint::CloseRequestResponse::HideWindow } else { slint::CloseRequestResponse::KeepWindowShown }
        }
    });
}
