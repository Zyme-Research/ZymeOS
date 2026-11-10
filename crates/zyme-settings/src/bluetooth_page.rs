//! The Bluetooth page ([193], Linux only): the on/off switch, the paired
//! devices with Connect, Disconnect and Forget, the devices in range with
//! Pair, and pairing's PIN or confirmation asked inline.
//!
//! BlueZ is asked through `bluetoothctl` (`bluetooth.rs`) on one worker
//! thread, as the Network page asks nmcli: jobs run in the order they were
//! made and never on the UI thread, and after every action the worker reads
//! everything again. While the page is open the worker keeps a
//! `bluetoothctl scan on` running (so devices in range show) and the page
//! reads every [`READ_EVERY`]; leaving the page stops the scan. Pairing
//! holds the worker while it waits for the person: its prompts come back as
//! [`Outcome::Prompt`] and the answers go in as [`Job::Reply`], which the
//! worker takes while it pairs; other jobs wait their turn.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::process::Child;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::bluetooth::{Action, Bluetoothctl, Device, Prompt, Reply, Snapshot};
use crate::{App, BtRow, Opened};

/// How often the page reads the devices again while it's open.
pub const READ_EVERY: Duration = Duration::from_secs(5);

/// What the worker is asked to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Read everything; with `scan`, keep looking for devices while the
    /// adapter is on.
    Read { scan: bool },
    /// Stop looking (the page was left).
    Stop,
    /// Do this, then read everything again.
    Act(Action),
    /// An answer to pairing's prompt, or giving up.
    Reply(Reply),
}

/// What the worker hands back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    Read(Result<Snapshot, String>),
    Done(Action, Result<(), String>),
    /// Pairing asks this (None: it's answered or withdrawn).
    Prompt(Option<Prompt>),
}

/// The worker's side: bluetoothctl, and the scan kept running while the
/// page is open.
pub struct Worker {
    bluetoothctl: Bluetoothctl,
    scanner: Option<Child>,
}

impl Worker {
    pub fn new(bluetoothctl: Bluetoothctl) -> Worker {
        Worker { bluetoothctl, scanner: None }
    }

    /// A scan is running.
    pub fn scanning(&mut self) -> bool {
        self.scanner.as_mut().is_some_and(|child| matches!(child.try_wait(), Ok(None)))
    }

    /// Starts looking (again, once a `scan on` has run its time) or stops.
    fn look(&mut self, on: bool) {
        if on {
            if !self.scanning() {
                self.stop_looking();
                self.scanner = self.bluetoothctl.scan().ok();
            }
        } else {
            self.stop_looking();
        }
    }

    fn stop_looking(&mut self) {
        if let Some(mut child) = self.scanner.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Runs a job; what comes back goes to `out`, in order. Pairing takes
    /// its answers from `reply`.
    pub fn run(&mut self, job: Job, out: &mut dyn FnMut(Outcome), reply: &mut dyn FnMut() -> Option<Reply>) {
        match job {
            Job::Read { scan } => {
                let read = self.bluetoothctl.read();
                if scan {
                    self.look(read.as_ref().is_ok_and(|snapshot| snapshot.adapter.powered));
                }
                out(Outcome::Read(read));
            }
            Job::Stop => self.look(false),
            Job::Act(action) => {
                // Looking while connecting upsets some adapters; the next
                // read starts it again.
                self.look(false);
                let done = self.bluetoothctl.act(&action, &mut |prompt| out(Outcome::Prompt(prompt)), reply);
                out(Outcome::Done(action, done));
                out(Outcome::Read(self.bluetoothctl.read()));
            }
            // An answer with no pairing waiting for it.
            Job::Reply(_) => {}
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop_looking();
    }
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    pub snapshot: Snapshot,
    /// "" once read; else what it's doing, or why it can't read (no
    /// adapter, bluetoothd not running).
    pub status: String,
    /// The last action's failure, in plain words; "" for none.
    pub notice: String,
    /// What's being done now ("Pairing with Keyboard…"); "" for nothing.
    pub busy: String,
    /// The device being paired, by address.
    pub pairing: Option<String>,
    /// What pairing asks now.
    pub prompt: Option<Prompt>,
    /// Under the answer field: what's wrong with what was typed.
    pub answer_error: String,
    /// A read is on its way: another isn't asked for.
    pub reading: bool,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            snapshot: Snapshot::default(),
            status: "Reading Bluetooth…".to_owned(),
            notice: String::new(),
            busy: String::new(),
            pairing: None,
            prompt: None,
            answer_error: String::new(),
            reading: false,
        }
    }
}

impl Page {
    /// A read, unless one is on its way.
    pub fn read(&mut self, scan: bool) -> Option<Job> {
        if self.reading {
            return None;
        }
        self.reading = true;
        Some(Job::Read { scan })
    }

    pub fn loaded(&mut self, read: Result<Snapshot, String>) {
        self.reading = false;
        match read {
            Ok(snapshot) => {
                self.status.clear();
                self.snapshot = snapshot;
            }
            Err(why) => {
                self.status = why;
                self.snapshot = Snapshot::default();
            }
        }
    }

    /// An action, unless another is running; it reads again after.
    fn act(&mut self, action: Action) -> Option<Job> {
        if !self.busy.is_empty() {
            return None;
        }
        self.busy = action.busy();
        self.notice.clear();
        self.reading = true;
        if let Action::Pair { address, .. } = &action {
            self.pairing = Some(address.clone());
        }
        Some(Job::Act(action))
    }

    pub fn done(&mut self, action: &Action, result: Result<(), String>) {
        self.busy.clear();
        if matches!(action, Action::Pair { .. }) {
            self.pairing = None;
            self.prompt = None;
            self.answer_error.clear();
        }
        if let Err(why) = result {
            self.notice = why;
        }
    }

    /// Pairing asks something, or stops asking.
    pub fn prompted(&mut self, prompt: Option<Prompt>) {
        self.prompt = prompt;
        self.answer_error.clear();
    }

    /// A device's address and name, for an action on it.
    fn target(&self, address: &str, wanted: impl Fn(&Device) -> bool) -> Option<(String, String)> {
        let device = self.snapshot.device(address).filter(|d| wanted(d))?;
        Some((device.address.clone(), device.name.clone()))
    }

    /// The switch.
    pub fn power(&mut self, on: bool) -> Option<Job> {
        if self.snapshot.adapter.powered == on || !self.status.is_empty() {
            return None;
        }
        self.act(Action::Power(on))
    }

    pub fn pair(&mut self, address: &str) -> Option<Job> {
        let (address, name) = self.target(address, |d| !d.paired)?;
        self.act(Action::Pair { address, name })
    }

    pub fn connect(&mut self, address: &str) -> Option<Job> {
        let (address, name) = self.target(address, |d| d.paired && !d.connected)?;
        self.act(Action::Connect { address, name })
    }

    pub fn disconnect(&mut self, address: &str) -> Option<Job> {
        let (address, name) = self.target(address, |d| d.connected)?;
        self.act(Action::Disconnect { address, name })
    }

    pub fn forget(&mut self, address: &str) -> Option<Job> {
        let (address, name) = self.target(address, |d| d.paired)?;
        self.act(Action::Forget { address, name })
    }

    /// Yes or No to a confirmation.
    pub fn confirm(&mut self, yes: bool) -> Option<Job> {
        self.prompt.take_if(|p| p.yes_no())?;
        Some(Job::Reply(Reply::Answer(if yes { "yes" } else { "no" }.to_owned())))
    }

    /// A PIN or passkey typed in.
    pub fn answer(&mut self, text: &str) -> Option<Job> {
        let text = text.trim();
        let prompt = self.prompt.as_ref().filter(|p| p.typed())?;
        let wrong = match prompt {
            Prompt::Passkey if text.is_empty() || text.len() > 6 || !text.chars().all(|c| c.is_ascii_digit()) => {
                Some("The number is up to six digits.")
            }
            Prompt::Pin if text.is_empty() || text.chars().count() > 16 => Some("A PIN is 1 to 16 characters."),
            _ => None,
        };
        if let Some(wrong) = wrong {
            self.answer_error = wrong.to_owned();
            return None;
        }
        self.prompt = None;
        self.answer_error.clear();
        Some(Job::Reply(Reply::Answer(text.to_owned())))
    }

    /// Gives up pairing.
    pub fn cancel(&mut self) -> Option<Job> {
        self.pairing.as_ref()?;
        self.prompt = None;
        self.answer_error.clear();
        Some(Job::Reply(Reply::Cancel))
    }

    /// What pairing asks, in words; "" for nothing.
    pub fn prompt_words(&self) -> String {
        let Some(prompt) = &self.prompt else { return String::new() };
        let name = self
            .pairing
            .as_deref()
            .and_then(|address| self.snapshot.device(address))
            .map_or("the device", |d| d.name.as_str());
        prompt.words(name)
    }

    fn rows<'a>(devices: impl Iterator<Item = &'a Device>) -> Vec<BtRow> {
        devices
            .map(|d| BtRow { address: d.address.as_str().into(), name: d.name.as_str().into(), connected: d.connected })
            .collect()
    }

    pub fn paired_rows(&self) -> Vec<BtRow> {
        Self::rows(self.snapshot.paired())
    }

    pub fn nearby_rows(&self) -> Vec<BtRow> {
        Self::rows(self.snapshot.nearby())
    }
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_bt_status(page.status.as_str().into());
    app.set_bt_notice(page.notice.as_str().into());
    app.set_bt_busy(page.busy.as_str().into());
    app.set_bt_powered(page.snapshot.adapter.powered);
    app.set_bt_blocked(page.snapshot.adapter.blocked);
    app.set_bt_paired(ModelRc::new(VecModel::from(page.paired_rows())));
    app.set_bt_nearby(ModelRc::new(VecModel::from(page.nearby_rows())));
    app.set_bt_pairing(page.pairing.is_some());
    app.set_bt_prompt(page.prompt_words().into());
    let kind = match &page.prompt {
        Some(p) if p.yes_no() => "yes-no",
        Some(p) if p.typed() => "typed",
        Some(_) => "shown",
        None => "",
    };
    app.set_bt_prompt_kind(kind.into());
    app.set_bt_answer_error(page.answer_error.as_str().into());
}

/// Applies what the worker handed back.
pub fn apply(page: &mut Page, outcome: Outcome) {
    match outcome {
        Outcome::Read(read) => page.loaded(read),
        Outcome::Done(action, result) => page.done(&action, result),
        Outcome::Prompt(prompt) => page.prompted(prompt),
    }
}

/// Where the page's jobs go: the worker, or a list in the tests.
pub type Sink = Rc<dyn Fn(Job)>;

/// Starts the worker thread over `bluetoothctl`: it runs each job in turn,
/// hands the outcomes over through a queue and wakes the page with
/// `bt-ready`. While it pairs it takes the replies that arrive and keeps
/// any other job for after. Returns where to send jobs.
pub fn worker(app: &App, page: Rc<RefCell<Page>>, bluetoothctl: Bluetoothctl) -> Sink {
    let queue: Arc<Mutex<VecDeque<Outcome>>> = Arc::default();
    app.on_bt_ready({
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
        let mut worker = Worker::new(bluetoothctl);
        let mut waiting: VecDeque<Job> = VecDeque::new();
        loop {
            let job = match waiting.pop_front() {
                Some(job) => job,
                None => match jobs.recv() {
                    Ok(job) => job,
                    Err(_) => break,
                },
            };
            let mut out = |outcome: Outcome| {
                if let Ok(mut queue) = queue.lock() {
                    queue.push_back(outcome);
                }
                let _ = weak.upgrade_in_event_loop(|app| app.invoke_bt_ready());
            };
            let mut reply = || loop {
                match jobs.try_recv() {
                    Ok(Job::Reply(reply)) => return Some(reply),
                    Ok(other) => waiting.push_back(other),
                    Err(_) => return None,
                }
            };
            worker.run(job, &mut out, &mut reply);
        }
    });
    Rc::new(move |job| {
        let _ = send.send(job);
    })
}

/// Wires the page's callbacks, and the read timer, to `page`; jobs go to
/// `sink`. The timer and the scan run only while the page is open
/// (`area-opened`).
pub fn attach(app: &App, page: Rc<RefCell<Page>>, sink: Sink, opened: &Opened) {
    show(app, &page.borrow());
    let timer = Rc::new(Timer::default());

    // Asks for a job from the page, sends it and shows the page.
    let ask = {
        let weak = app.as_weak();
        let page = Rc::clone(&page);
        let sink = Rc::clone(&sink);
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
        let timer = Rc::clone(&timer);
        let sink = Rc::clone(&sink);
        move |id| {
            if id != "bluetooth" {
                if timer.running() {
                    timer.stop();
                    sink(Job::Stop);
                }
                return;
            }
            ask(&|page| page.read(true));
            let ask = Rc::clone(&ask);
            timer.start(TimerMode::Repeated, READ_EVERY, move || ask(&|page| page.read(true)));
        }
    });
    app.on_bt_power({
        let ask = Rc::clone(&ask);
        move |on| ask(&|page| page.power(on))
    });
    app.on_bt_pair({
        let ask = Rc::clone(&ask);
        move |address| ask(&|page| page.pair(&address))
    });
    app.on_bt_connect({
        let ask = Rc::clone(&ask);
        move |address| ask(&|page| page.connect(&address))
    });
    app.on_bt_disconnect({
        let ask = Rc::clone(&ask);
        move |address| ask(&|page| page.disconnect(&address))
    });
    app.on_bt_forget({
        let ask = Rc::clone(&ask);
        move |address| ask(&|page| page.forget(&address))
    });
    app.on_bt_confirm({
        let ask = Rc::clone(&ask);
        move |yes| ask(&|page| page.confirm(yes))
    });
    app.on_bt_answer({
        let ask = Rc::clone(&ask);
        let weak = app.as_weak();
        move |text| {
            ask(&|page| page.answer(&text));
            // The field empties once the answer is on its way.
            if let Some(app) = weak.upgrade()
                && app.get_bt_answer_error() == ""
            {
                app.set_bt_answer_text(SharedString::default());
            }
        }
    });
    app.on_bt_cancel({
        let ask = Rc::clone(&ask);
        let weak = app.as_weak();
        move || {
            ask(&|page| page.cancel());
            if let Some(app) = weak.upgrade() {
                app.set_bt_answer_text(SharedString::default());
            }
        }
    });
}
