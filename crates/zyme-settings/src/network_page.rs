//! The Network page ([146], Linux only): the wired and Wi-Fi status, the
//! Wi-Fi switch, the networks in range, joining and forgetting.
//!
//! NetworkManager is asked through `nmcli` (`network.rs`) on one worker
//! thread, so calls run in the order they were made and never on the UI
//! thread. The page sends it [`Job`]s and takes back [`Outcome`]s; after
//! every action the worker reads everything again, so what's shown is what
//! NetworkManager has. While the page is open it rescans every
//! [`RESCAN_EVERY`].

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};

use crate::network::{Action, Nmcli, Snapshot};
use crate::{App, NetDevice, Opened, WifiRow};

/// How often the Wi-Fi list is scanned again while the page is open.
pub const RESCAN_EVERY: Duration = Duration::from_secs(10);

/// What the worker is asked to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Job {
    /// Read everything, asking for a fresh Wi-Fi scan first with `rescan`.
    Read { rescan: bool },
    /// Do this, then read everything again.
    Act(Action),
}

/// What the worker hands back.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Read(Result<Snapshot, String>),
    Done(Action, Result<(), String>),
}

/// Runs a job against nmcli; what comes back, in order.
pub fn run(nmcli: &Nmcli, job: Job) -> Vec<Outcome> {
    match job {
        Job::Read { rescan } => vec![Outcome::Read(nmcli.read(rescan))],
        Job::Act(action) => {
            let done = nmcli.act(&action);
            vec![Outcome::Done(action, done), Outcome::Read(nmcli.read(false))]
        }
    }
}

/// What the page shows.
#[derive(Debug)]
pub struct Page {
    pub snapshot: Snapshot,
    /// "" once read; else what it's doing, or why it can't read.
    pub status: String,
    /// The last action's failure, in plain words; "" for none.
    pub notice: String,
    /// What's being done now ("Joining Home…"); "" for nothing.
    pub busy: String,
    /// The secured network whose password field is open.
    pub asking: Option<String>,
    /// Under the password field: what's wrong with what was typed.
    pub password_error: String,
    /// A read is on its way: another isn't asked for.
    pub reading: bool,
}

impl Default for Page {
    fn default() -> Page {
        Page {
            snapshot: Snapshot::default(),
            status: "Reading the network…".to_owned(),
            notice: String::new(),
            busy: String::new(),
            asking: None,
            password_error: String::new(),
            reading: false,
        }
    }
}

impl Page {
    /// A read, unless one is on its way.
    pub fn read(&mut self, rescan: bool) -> Option<Job> {
        if self.reading {
            return None;
        }
        self.reading = true;
        Some(Job::Read { rescan })
    }

    pub fn loaded(&mut self, read: Result<Snapshot, String>) {
        self.reading = false;
        match read {
            Ok(snapshot) => {
                self.status = if snapshot.devices.is_empty() {
                    "No wired or Wi-Fi device found.".to_owned()
                } else {
                    String::new()
                };
                if !snapshot.radio {
                    self.asking = None;
                }
                self.snapshot = snapshot;
            }
            Err(why) => {
                self.status = why;
                self.snapshot = Snapshot::default();
                self.asking = None;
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
        Some(Job::Act(action))
    }

    pub fn done(&mut self, action: &Action, result: Result<(), String>) {
        self.busy.clear();
        match result {
            Ok(()) => {
                if matches!(action, Action::Join { .. }) {
                    self.asking = None;
                }
            }
            Err(why) => {
                // A wrong password shows under its field, which stays open.
                if matches!(action, Action::Join { password: Some(_), .. }) && self.asking.is_some() {
                    self.password_error = why;
                } else {
                    self.notice = why;
                }
            }
        }
    }

    /// The Wi-Fi switch.
    pub fn radio(&mut self, on: bool) -> Option<Job> {
        if self.snapshot.radio == on {
            return None;
        }
        self.act(Action::Radio(on))
    }

    /// A network clicked: a saved or open one is joined; a secured one
    /// opens its password field first.
    pub fn choose(&mut self, ssid: &str) -> Option<Job> {
        let network = self.snapshot.networks.iter().find(|n| n.ssid == ssid)?.clone();
        if network.connected {
            return None;
        }
        if let Some(saved) = self.snapshot.saved_for(ssid).first() {
            let uuid = saved.uuid.clone();
            self.asking = None;
            return self.act(Action::Up { ssid: network.ssid, uuid });
        }
        if network.enterprise() {
            self.notice = format!("{ssid} needs a user name and certificate, which Settings can't set yet.");
            return None;
        }
        if network.secured() {
            self.asking = Some(network.ssid);
            self.password_error.clear();
            return None;
        }
        self.asking = None;
        let device = self.snapshot.wifi_device().map(|d| d.name.clone());
        self.act(Action::Join { ssid: network.ssid, password: None, device })
    }

    /// Join with the password typed into the open field.
    pub fn join(&mut self, password: &str) -> Option<Job> {
        let ssid = self.asking.clone()?;
        let wpa = self.snapshot.networks.iter().any(|n| n.ssid == ssid && n.security.contains("WPA"));
        if password.is_empty() {
            self.password_error = "Type the network's password.".to_owned();
            return None;
        }
        if wpa && !(8..=64).contains(&password.chars().count()) {
            self.password_error = "A Wi-Fi password is 8 to 63 characters.".to_owned();
            return None;
        }
        self.password_error.clear();
        let device = self.snapshot.wifi_device().map(|d| d.name.clone());
        self.act(Action::Join { ssid, password: Some(password.to_owned()), device })
    }

    /// Closes the password field.
    pub fn cancel(&mut self) {
        self.asking = None;
        self.password_error.clear();
    }

    /// Forgets a saved network.
    pub fn forget(&mut self, ssid: &str) -> Option<Job> {
        let uuids: Vec<String> = self.snapshot.saved_for(ssid).iter().map(|s| s.uuid.clone()).collect();
        if uuids.is_empty() {
            return None;
        }
        self.act(Action::Forget { ssid: ssid.to_owned(), uuids })
    }

    /// The status rows: each wired and Wi-Fi device.
    pub fn devices(&self) -> Vec<NetDevice> {
        self.snapshot
            .devices
            .iter()
            .map(|device| NetDevice {
                kind: if device.wifi { "WI-FI" } else { "WIRED" }.into(),
                name: device.name.as_str().into(),
                state: device.state_words().into(),
                connection: device.connection.as_str().into(),
                address: device.address.as_str().into(),
                connected: device.connected(),
            })
            .collect()
    }

    /// The Wi-Fi list, the connected one first.
    pub fn networks(&self) -> Vec<WifiRow> {
        self.snapshot
            .networks
            .iter()
            .map(|network| WifiRow {
                ssid: network.ssid.as_str().into(),
                bars: i32::try_from(network.bars()).unwrap_or(0),
                secured: network.secured(),
                connected: network.connected,
                saved: !self.snapshot.saved_for(&network.ssid).is_empty(),
            })
            .collect()
    }
}

/// Puts the page's state into the window.
pub fn show(app: &App, page: &Page) {
    app.set_network_status(page.status.as_str().into());
    app.set_network_notice(page.notice.as_str().into());
    app.set_network_busy(page.busy.as_str().into());
    app.set_network_devices(ModelRc::new(VecModel::from(page.devices())));
    app.set_wifi_present(page.snapshot.wifi_device().is_some());
    app.set_wifi_on(page.snapshot.radio);
    app.set_networks(ModelRc::new(VecModel::from(page.networks())));
    app.set_network_asking(page.asking.as_deref().map_or_else(SharedString::default, SharedString::from));
    app.set_network_password_error(page.password_error.as_str().into());
}

/// Applies what the worker handed back.
pub fn apply(page: &mut Page, outcome: Outcome) {
    match outcome {
        Outcome::Read(read) => page.loaded(read),
        Outcome::Done(action, result) => page.done(&action, result),
    }
}

/// Where the page's jobs go: the worker, or a list in the tests.
pub type Sink = Rc<dyn Fn(Job)>;

/// Starts the worker thread over `nmcli`: it runs each job in turn, hands
/// the outcomes over through a queue and wakes the page with
/// `network-ready`. Returns where to send jobs.
pub fn worker(app: &App, page: Rc<RefCell<Page>>, nmcli: Nmcli) -> Sink {
    let queue: Arc<Mutex<VecDeque<Outcome>>> = Arc::default();
    app.on_network_ready({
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
        for job in jobs {
            for outcome in run(&nmcli, job) {
                if let Ok(mut queue) = queue.lock() {
                    queue.push_back(outcome);
                }
                let _ = weak.upgrade_in_event_loop(|app| app.invoke_network_ready());
            }
        }
    });
    Rc::new(move |job| {
        let _ = send.send(job);
    })
}

/// Wires the page's callbacks, and the rescan timer, to `page`; jobs go to
/// `sink`. The timer runs only while the page is open (`area-opened`).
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
        move |id| {
            if id != "network" {
                timer.stop();
                return;
            }
            // The list NetworkManager has now, then a fresh scan every 10 s.
            ask(&|page| page.read(false));
            let ask = Rc::clone(&ask);
            timer.start(TimerMode::Repeated, RESCAN_EVERY, move || ask(&|page| page.read(true)));
        }
    });
    app.on_network_rescan({
        let ask = Rc::clone(&ask);
        move || ask(&|page| page.read(true))
    });
    app.on_network_radio({
        let ask = Rc::clone(&ask);
        move |on| ask(&|page| page.radio(on))
    });
    app.on_network_choose({
        let ask = Rc::clone(&ask);
        move |ssid| ask(&|page| page.choose(&ssid))
    });
    app.on_network_forget({
        let ask = Rc::clone(&ask);
        move |ssid| ask(&|page| page.forget(&ssid))
    });
    app.on_network_join({
        let ask = Rc::clone(&ask);
        let weak = app.as_weak();
        move |password| {
            ask(&|page| page.join(&password));
            // The field is emptied once the join is on its way.
            if let Some(app) = weak.upgrade()
                && app.get_network_busy() != ""
            {
                app.set_network_password(SharedString::default());
            }
        }
    });
    app.on_network_cancel({
        let ask = Rc::clone(&ask);
        let weak = app.as_weak();
        move || {
            ask(&|page| {
                page.cancel();
                None
            });
            if let Some(app) = weak.upgrade() {
                app.set_network_password(SharedString::default());
            }
        }
    });
}
