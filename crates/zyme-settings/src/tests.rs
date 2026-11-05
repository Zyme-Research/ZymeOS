//! Settings driven headless: the window made without a display, through
//! Slint's testing backend; the About page's readers; and the Displays
//! page's model and revert countdown, over a scratch `settings.json`.

use slint::{ComponentHandle, Model};

use super::*;

/// The window, made with no event loop and no display.
fn opened() -> App {
    i_slint_backend_testing::init_no_event_loop();
    window().expect("window")
}

#[test]
fn the_window_opens_on_its_first_area() {
    let app = opened();
    app.show().expect("show");
    assert!(app.window().is_visible());
    let names: Vec<SharedString> = app.get_areas().iter().map(|area| area.name).collect();
    #[cfg(target_os = "linux")]
    assert_eq!(names, ["Displays", "Network", "About"].map(SharedString::from));
    #[cfg(not(target_os = "linux"))]
    assert_eq!(names, ["About"].map(SharedString::from), "the host owns the displays");
    assert_eq!(app.get_current(), 0, "the first area is the page open");
    let labels: Vec<SharedString> = app.get_about().iter().map(|row| row.label).collect();
    assert_eq!(labels, ["Zyme", "zyme-desktop", "Hostname", "CPU", "Memory", "GPU"].map(SharedString::from));
    app.hide().expect("hide");
}

#[test]
fn a_sidebar_click_opens_its_page() {
    let app = opened();
    let last = i32::try_from(AREAS.len() - 1).expect("few areas");
    app.invoke_choose(last);
    assert_eq!(app.get_current(), last);
    app.invoke_choose(0);
    assert_eq!(app.get_current(), 0);
}

#[test]
fn cpu_names_come_from_x86_and_arm_cpuinfo() {
    let x86 = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD Ryzen 9 7950X 16-Core Processor\n";
    assert_eq!(about::cpu_name(x86).as_deref(), Some("AMD Ryzen 9 7950X 16-Core Processor"));
    let pi = "processor\t: 0\nBogoMIPS\t: 108.00\n\nHardware\t: BCM2835\nModel\t\t: Raspberry Pi 4 Model B Rev 1.4\n";
    assert_eq!(about::cpu_name(pi).as_deref(), Some("Raspberry Pi 4 Model B Rev 1.4"));
    assert_eq!(about::cpu_name("processor\t: 0\n"), None);
}

#[test]
fn memory_reads_mem_total_in_gigabytes() {
    let meminfo = "MemTotal:       16314040 kB\nMemFree:         1000 kB\n";
    assert_eq!(about::mem_total(meminfo), Some(16_314_040 * 1024));
    assert_eq!(about::gib(16_314_040 * 1024), "15.6 GB");
    assert_eq!(about::mem_total("MemFree: 1 kB\n"), None);
}

#[test]
fn every_fact_is_read_or_marked_unknown() {
    let facts = about::facts();
    let labels: Vec<&str> = facts.iter().map(|fact| fact.label).collect();
    let placeholders: Vec<&str> = about::placeholders().iter().map(|fact| fact.label).collect();
    assert_eq!(labels, placeholders, "the page's rows keep their places as they're filled");
    for fact in &facts {
        println!("{}: {}", fact.label, fact.value);
        assert!(!fact.value.is_empty(), "{} reads something", fact.label);
    }
}

#[cfg(target_os = "linux")]
mod displays {
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use serde_json::json;
    use slint::Model;
    use zyme_settings::Store;
    use zyme_settings::displays::{AREA, Displays, Mode, Position, parse_wlr_randr};
    use zyme_settings::wayfire::generate;

    use super::*;
    use crate::display_page::{Edit, Page, REVERT_AFTER, Revert, Tick, attach, show};

    /// `wlr-randr --json`, trimmed: a laptop panel at 125% and a monitor
    /// beside it at 150%.
    const TWO: &str = r#"[
      {"name": "eDP-1", "description": "BOE 0x0BCA (eDP-1)", "make": "BOE", "model": "0x0BCA", "serial": null,
       "physical_size": {"width": 309, "height": 174}, "enabled": true,
       "modes": [
         {"width": 1920, "height": 1080, "refresh": 60.008000, "preferred": true, "current": true},
         {"width": 1920, "height": 1080, "refresh": 48.006000, "preferred": false, "current": false},
         {"width": 1280, "height": 720, "refresh": 59.855000, "preferred": false, "current": false}],
       "position": {"x": 0, "y": 0}, "transform": "normal", "scale": 1.250000, "adaptive_sync": false},
      {"name": "HDMI-A-1", "description": "Dell Inc. DELL U2720Q", "make": "Dell Inc.", "model": "DELL U2720Q",
       "serial": "X", "physical_size": {"width": 600, "height": 340}, "enabled": true,
       "modes": [
         {"width": 3840, "height": 2160, "refresh": 60.000000, "preferred": true, "current": true},
         {"width": 2560, "height": 1440, "refresh": 59.951000, "preferred": false, "current": false}],
       "position": {"x": 1536, "y": 0}, "transform": "normal", "scale": 1.500000, "adaptive_sync": false}
    ]"#;

    /// A scratch folder for a `settings.json`, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-settings-displays-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("zyme").join("settings.json"))
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn page(scratch: &Scratch, json: &str) -> Page {
        let mut page = Page::new(Some(scratch.store()));
        page.load(parse_wlr_randr(json.as_bytes()).map_err(|e| e.to_string()));
        page
    }

    fn stored(scratch: &Scratch) -> Displays {
        Displays::read(&scratch.store().read().expect("read"))
    }

    fn ini(scratch: &Scratch) -> String {
        generate("[core]\nplugins = x\n", &scratch.store().read().expect("read"))
    }

    #[test]
    fn the_page_starts_from_the_outputs_as_they_are_and_writes_nothing() {
        let scratch = Scratch::new("load");
        let page = page(&scratch, TWO);
        assert_eq!(page.status, "");
        let edp = &page.model.outputs["eDP-1"];
        assert_eq!(edp.mode, Some(Mode { width: 1920, height: 1080, refresh: 60_008 }));
        assert_eq!(edp.scale, 1.25);
        assert_eq!(page.model.outputs["HDMI-A-1"].position, Some(Position { x: 1536, y: 0 }));
        assert!(!scratch.store().file().exists(), "reading changes nothing");
        assert_eq!(page.primary(), Some("eDP-1"), "the first on, while none is chosen");
        let rows = page.rows();
        assert_eq!(rows[0].resolution, "1920 × 1080");
        assert_eq!(rows[0].refresh, "60.01 Hz");
        assert_eq!((rows[1].x, rows[1].w, rows[1].h), (1536.0, 2560.0, 1440.0), "3840 × 2160 at 150%");
        assert_eq!(page.bounds(), (4096.0, 1440.0));
    }

    #[test]
    fn a_resolution_change_is_written_as_wayfire_sections_and_waits_for_keep() {
        let scratch = Scratch::new("resolution");
        let mut page = page(&scratch, TWO);
        let now = Instant::now();
        page.edit(Edit::Resolution(1280, 720), now).expect("edit");
        let ini = ini(&scratch);
        assert!(ini.contains("[output:eDP-1]\nmode = 1280x720@59855\nposition = 0,0\nscale = 1.25\n"), "{ini}");
        assert!(ini.contains("[output:HDMI-A-1]\nmode = 3840x2160@60000\nposition = 1536,0\nscale = 1.5\n"), "{ini}");
        assert_eq!(page.revert.left(now), Some(15));
        page.keep();
        assert!(!page.revert.is_pending());
        assert_eq!(page.tick(now + REVERT_AFTER * 2).expect("tick"), None, "kept: nothing reverts");
        assert_eq!(stored(&scratch).outputs["eDP-1"].mode, Some(Mode { width: 1280, height: 720, refresh: 59_855 }));
    }

    #[test]
    fn the_count_running_out_writes_the_settings_from_before_back() {
        let scratch = Scratch::new("expire");
        let mut page = page(&scratch, TWO);
        let before = page.model.clone();
        let now = Instant::now();
        page.edit(Edit::Scale(Some(2.0)), now).expect("edit");
        assert_eq!(stored(&scratch).outputs["eDP-1"].scale, 2.0);
        assert_eq!(page.tick(now + Duration::from_millis(14_500)).expect("tick"), Some(1));
        assert_eq!(page.tick(now + REVERT_AFTER).expect("tick"), None);
        assert!(!page.revert.is_pending());
        assert_eq!(page.model, before);
        assert_eq!(stored(&scratch), before, "the layout from before, written back");
        assert!(ini(&scratch).contains("[output:eDP-1]\nmode = 1920x1080@60008\nposition = 0,0\nscale = 1.25\n"));
    }

    #[test]
    fn revert_restores_and_a_second_change_restarts_the_count() {
        let scratch = Scratch::new("cancel");
        let mut page = page(&scratch, TWO);
        let before = page.model.clone();
        let now = Instant::now();
        page.edit(Edit::Scale(Some(1.5)), now).expect("edit");
        page.edit(Edit::Refresh(48_006), now + Duration::from_secs(10)).expect("edit");
        assert_eq!(page.revert.left(now + Duration::from_secs(20)), Some(5), "counted from the second change");
        page.cancel().expect("cancel");
        assert_eq!(stored(&scratch), before, "back to before the first, not the second");
        assert!(!page.revert.is_pending());
    }

    #[test]
    fn auto_scale_off_and_primary() {
        let scratch = Scratch::new("auto");
        let mut page = page(&scratch, TWO);
        let now = Instant::now();
        page.selected = 1;
        page.edit(Edit::Scale(None), now).expect("auto");
        let hdmi = &stored(&scratch).outputs["HDMI-A-1"];
        assert!(hdmi.scale_auto);
        assert_eq!(hdmi.scale, 1.25, "3840 px over 600 mm");
        page.keep();
        page.edit(Edit::Primary, now).expect("primary");
        assert!(!page.revert.is_pending(), "choosing the primary isn't risky");
        assert_eq!(scratch.store().read().expect("read").get(AREA, "primary"), Some(&json!("HDMI-A-1")));
        page.edit(Edit::Enabled(false), now).expect("off");
        assert!(ini(&scratch).contains("[output:HDMI-A-1]\nmode = off\n"));
        assert!(page.revert.is_pending());
        assert_eq!(page.primary(), Some("eDP-1"), "the primary is off: the bars go on the one that's on");
        page.keep();
        page.selected = 0;
        page.edit(Edit::Enabled(false), now).expect("off");
        assert!(page.model.outputs["eDP-1"].enabled, "the last output on stays on");
        assert!(page.rows()[0].last_on);
    }

    #[test]
    fn a_dragged_output_snaps_and_the_layout_starts_at_zero() {
        let scratch = Scratch::new("arrange");
        let mut page = page(&scratch, TWO);
        page.selected = 1;
        page.edit(Edit::Moved { x: -2000, y: 10, pull: 50 }, Instant::now()).expect("move");
        let stored = stored(&scratch);
        assert_eq!(stored.outputs["HDMI-A-1"].position, Some(Position { x: 0, y: 0 }), "left of the panel, tops lined");
        assert_eq!(stored.outputs["eDP-1"].position, Some(Position { x: 2560, y: 0 }));
        assert!(page.revert.is_pending(), "an arrangement is risky");
    }

    #[test]
    fn ids_from_the_page_read_as_edits() {
        assert_eq!(Edit::from_id("res:1920x1080"), Some(Edit::Resolution(1920, 1080)));
        assert_eq!(Edit::from_id("hz:59951"), Some(Edit::Refresh(59_951)));
        assert_eq!(Edit::from_id("scale:auto"), Some(Edit::Scale(None)));
        assert_eq!(Edit::from_id("scale:1.75"), Some(Edit::Scale(Some(1.75))));
        assert_eq!(Edit::from_id("off"), Some(Edit::Enabled(false)));
        assert_eq!(Edit::from_id("res:big"), None);
        assert_eq!(Edit::from_id("nope"), None);
    }

    #[test]
    fn the_countdown_on_its_own() {
        let mut revert = Revert::default();
        let t = Instant::now();
        assert_eq!(revert.tick(t), Tick::Idle);
        revert.changed("before", t);
        assert_eq!(revert.tick(t), Tick::Counting(15));
        assert_eq!(revert.tick(t + Duration::from_millis(100)), Tick::Counting(15));
        assert_eq!(revert.tick(t + Duration::from_secs(14)), Tick::Counting(1));
        assert_eq!(revert.tick(t + Duration::from_secs(15)), Tick::Expired("before"));
        assert_eq!(revert.tick(t + Duration::from_secs(16)), Tick::Idle);
        revert.changed("again", t);
        assert!(revert.keep());
        assert_eq!(revert.cancel(), None, "kept: nothing to restore");
    }

    #[test]
    fn unreadable_outputs_say_why() {
        let mut page = Page::new(None);
        page.load(Err("Can't read the displays: wlr-randr isn't installed.".to_owned()));
        assert!(page.status.contains("wlr-randr"));
        assert!(page.rows().is_empty());
        page.load(Ok(Vec::new()));
        assert_eq!(page.status, "No displays found.");
    }

    #[test]
    fn the_window_shows_the_outputs_and_the_keep_bar() {
        let scratch = Scratch::new("window");
        let app = opened();
        let page = Rc::new(RefCell::new(page(&scratch, TWO)));
        attach(&app, Rc::clone(&page));
        show(&app, &page.borrow());
        assert_eq!(app.get_displays_status(), "");
        assert_eq!(app.get_outputs().row_count(), 2);
        let sizes: Vec<SharedString> = app.get_resolution_items().iter().map(|item| item.label).collect();
        assert_eq!(sizes, ["1920 × 1080", "1280 × 720"].map(SharedString::from));
        assert_eq!(app.get_resolution_items().row_data(0).map(|item| item.shortcut), Some("Preferred".into()));
        app.invoke_display_choose("res:1280x720".into());
        assert!(app.get_display_pending(), "Keep these display settings?");
        assert_eq!(app.get_display_countdown(), 15);
        assert_eq!(app.get_outputs().row_data(0).map(|row| row.resolution), Some("1280 × 720".into()));
        app.invoke_display_revert();
        assert!(!app.get_display_pending());
        assert_eq!(app.get_outputs().row_data(0).map(|row| row.resolution), Some("1920 × 1080".into()));
        app.invoke_display_select(1);
        assert_eq!(app.get_display(), 1);
        app.invoke_display_choose("scale:2".into());
        app.invoke_display_keep();
        assert!(!app.get_display_pending());
        assert_eq!(stored(&scratch).outputs["HDMI-A-1"].scale, 2.0);
    }
}

#[cfg(target_os = "linux")]
mod network {
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    use slint::Model;

    use super::*;
    use crate::network::{
        Action, Nmcli, Saved, fields, parse_devices, parse_saved, parse_wifi_list, parse_wifi_uuids, plain,
    };
    use crate::network_page::{Job, Page, Sink, apply, attach, run, show};

    /// `nmcli -t -f GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,
    /// GENERAL.CONNECTION,IP4.ADDRESS device show`, as a desktop with
    /// Docker and Tailscale gives it, plus a Wi-Fi card.
    const DEVICES: &str = "GENERAL.DEVICE:enp34s0
GENERAL.TYPE:ethernet
GENERAL.STATE:100 (connected)
GENERAL.CONNECTION:office-ethernet
IP4.ADDRESS[1]:192.168.1.179/24

GENERAL.DEVICE:tailscale0
GENERAL.TYPE:tun
GENERAL.STATE:100 (connected (externally))
GENERAL.CONNECTION:tailscale0
IP4.ADDRESS[1]:100.122.43.62/32

GENERAL.DEVICE:wlp3s0
GENERAL.TYPE:wifi
GENERAL.STATE:30 (disconnected)
GENERAL.CONNECTION:

GENERAL.DEVICE:lo
GENERAL.TYPE:loopback
GENERAL.STATE:100 (connected (externally))
GENERAL.CONNECTION:lo
IP4.ADDRESS[1]:127.0.0.1/8

GENERAL.DEVICE:docker0
GENERAL.TYPE:bridge
GENERAL.STATE:100 (connected (externally))
GENERAL.CONNECTION:docker0
IP4.ADDRESS[1]:172.17.0.1/16
";

    /// `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list`: two
    /// access points for one name with a colon in it, an open one, an
    /// enterprise one, a hidden one.
    const WIFI: &str = r"*:Home\:Net:78:WPA2
 :Home\:Net:40:WPA2
 :Cafe:55:
 :Office:90:WPA2 802.1X
 :Neighbour:20:WPA1 WPA2
 ::60:WPA2
 :Back\\slash:5:--
";

    #[test]
    fn terse_fields_undo_nmclis_escapes() {
        assert_eq!(fields(r"*:Home\:Net:78:WPA2"), ["*", "Home:Net", "78", "WPA2"]);
        assert_eq!(fields(r"a\\:b"), [r"a\", "b"]);
        assert_eq!(fields(":"), ["", ""]);
    }

    #[test]
    fn devices_are_the_wired_and_wifi_ones_with_their_addresses() {
        let devices = parse_devices(DEVICES);
        let names: Vec<&str> = devices.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(names, ["enp34s0", "wlp3s0"], "no tunnels, bridges or loopback");
        assert!(devices[0].connected() && !devices[0].wifi);
        assert_eq!(devices[0].address, "192.168.1.179", "without its prefix length");
        assert_eq!(devices[0].connection, "office-ethernet");
        assert_eq!(devices[0].state_words(), "Connected");
        assert!(devices[1].wifi && !devices[1].connected());
        assert_eq!(devices[1].state_words(), "Not connected");
        assert_eq!(devices[1].address, "");
    }

    #[test]
    fn the_wifi_list_is_one_row_a_name_the_joined_one_first() {
        let networks = parse_wifi_list(WIFI);
        let names: Vec<&str> = networks.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, ["Home:Net", "Office", "Cafe", "Neighbour", r"Back\slash"], "hidden ones left out");
        let home = &networks[0];
        assert!(home.connected && home.secured());
        assert_eq!((home.signal, home.bars()), (78, 4), "the best of its access points");
        assert!(networks[1].enterprise());
        assert!(!networks[2].secured(), "Cafe is open");
        assert_eq!(networks[2].bars(), 3);
        assert_eq!(networks[3].security, "WPA1 WPA2");
        assert_eq!(networks[3].bars(), 1);
        assert!(!networks[4].secured(), "-- is no security");
    }

    #[test]
    fn saved_networks_are_read_by_uuid_and_name() {
        let list = "c1:802-3-ethernet\nw1:802-11-wireless\nw2:802-11-wireless\nlo:loopback\n";
        assert_eq!(parse_wifi_uuids(list), ["w1", "w2"]);
        let shown =
            "connection.uuid:w1\n802-11-wireless.ssid:Home\\:Net\n\nconnection.uuid:w2\n802-11-wireless.ssid:Cafe\n";
        assert_eq!(
            parse_saved(shown),
            [Saved { uuid: "w1".into(), ssid: "Home:Net".into() }, Saved { uuid: "w2".into(), ssid: "Cafe".into() }]
        );
    }

    #[test]
    fn nmcli_errors_read_in_plain_words() {
        let cases = [
            (
                "Error: Connection activation failed: Secrets were required, but not provided.",
                "The password was wrong, or the network didn't take it.",
            ),
            ("Error: No network with SSID 'Gone' found.", "The network isn't in range any more."),
            ("Error: NetworkManager is not running.", "NetworkManager isn't running."),
            (
                "Error: Failed to add/activate new connection: Not authorized to control networking.",
                "You aren't allowed to change the network.",
            ),
            ("Error: Timeout expired (45 seconds)", "The network didn't answer in time."),
            ("Error: Device 'wlan9' not found.", "There's no Wi-Fi device to use."),
            (
                "Error: Connection activation failed: IP configuration could not be reserved (no available address, timeout, etc.).",
                "Joined, but the network gave out no address.",
            ),
            ("Error: something new went wrong.", "Something new went wrong."),
            ("", "nmcli failed."),
        ];
        for (error, words) in cases {
            assert_eq!(plain(error), words, "{error}");
        }
    }

    /// A scratch folder with a fake `nmcli`: canned answers, and a log of
    /// every call's arguments and of what it read on stdin.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, fail_connect: bool) -> Fake {
            let dir = std::env::temp_dir().join(format!("zyme-settings-network-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            std::fs::write(dir.join("devices"), DEVICES).expect("devices");
            std::fs::write(dir.join("wifi"), WIFI).expect("wifi");
            let connect = if fail_connect {
                "echo 'Error: Connection activation failed: Secrets were required, but not provided.' >&2; exit 4"
            } else {
                "exit 0"
            };
            let script = format!(
                r#"#!/bin/sh
d="{dir}"
echo "$*" >> "$d/calls"
case "$*" in
  *--ask*) cat >> "$d/stdin" ;;
esac
case "$*" in
  *"device show") cat "$d/devices" ;;
  "-t radio wifi") cat "$d/radio" 2>/dev/null || echo enabled ;;
  "radio wifi off") echo disabled > "$d/radio" ;;
  *"device wifi rescan") ;;
  *"device wifi list"*) cat "$d/wifi" ;;
  "-t -f UUID,TYPE connection show") printf 'c1:802-3-ethernet\nw1:802-11-wireless\n' ;;
  *"connection show w1") printf 'connection.uuid:w1\n802-11-wireless.ssid:Neighbour\n' ;;
  *"device wifi connect"*) {connect} ;;
  *) ;;
esac
"#,
                dir = dir.display()
            );
            let program = dir.join("nmcli");
            std::fs::write(&program, script).expect("script");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        fn nmcli(&self) -> Nmcli {
            Nmcli::at(self.0.join("nmcli"))
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.0.join("calls")).unwrap_or_default().lines().map(str::to_owned).collect()
        }

        fn stdin(&self) -> String {
            std::fs::read_to_string(self.0.join("stdin")).unwrap_or_default()
        }

        /// Runs a job as the worker would and gives the page its outcomes.
        fn run(&self, page: &mut Page, job: Option<Job>) {
            for outcome in run(&self.nmcli(), job.expect("a job")) {
                apply(page, outcome);
            }
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_page_reads_status_networks_and_saved_ones() {
        let fake = Fake::new("read", false);
        let mut page = Page::default();
        let job = page.read(true);
        assert_eq!(page.read(true), None, "one read at a time");
        fake.run(&mut page, job);
        assert_eq!(page.status, "");
        let devices = page.devices();
        assert_eq!((devices[0].kind.as_str(), devices[0].address.as_str()), ("WIRED", "192.168.1.179"));
        assert!(page.snapshot.radio);
        let rows = page.networks();
        assert_eq!(rows[0].ssid, "Home:Net");
        assert!(rows[0].connected);
        assert!(rows.iter().any(|r| r.ssid == "Neighbour" && r.saved));
        assert!(fake.calls().iter().any(|c| c == "device wifi rescan"), "a fresh scan was asked for");
    }

    #[test]
    fn joining_an_open_network_and_a_secured_one() {
        let fake = Fake::new("join", false);
        let mut page = Page::default();
        let job = page.read(false);
        fake.run(&mut page, job);
        assert_eq!(page.choose("Home:Net"), None, "already joined");
        let open = page.choose("Cafe");
        assert_eq!(page.busy, "Joining Cafe…");
        fake.run(&mut page, open);
        assert!(fake.calls().iter().any(|c| c == "-w 45 device wifi connect Cafe ifname wlp3s0"), "{:?}", fake.calls());
        assert_eq!(page.busy, "");
        assert_eq!(page.choose("Office"), None);
        assert!(page.notice.contains("certificate"), "enterprise networks aren't joined");
        // A secured one asks first; the password goes on stdin, never in the arguments.
        page.snapshot.networks.iter_mut().for_each(|n| {
            if n.ssid == r"Back\slash" {
                n.security = "WPA2".into();
            }
        });
        assert_eq!(page.choose(r"Back\slash"), None);
        assert_eq!(page.asking.as_deref(), Some(r"Back\slash"));
        assert_eq!(page.join("short"), None);
        assert_eq!(page.password_error, "A Wi-Fi password is 8 to 63 characters.");
        let join = page.join("correct horse");
        fake.run(&mut page, join);
        let connect = fake.calls().into_iter().find(|c| c.contains("--ask")).expect("joined with --ask");
        assert_eq!(connect, r"-w 45 --ask device wifi connect Back\slash ifname wlp3s0");
        assert!(!connect.contains("correct horse"));
        assert_eq!(fake.stdin(), "correct horse\n");
        assert_eq!(page.asking, None, "the field closes once joined");
    }

    #[test]
    fn a_wrong_password_shows_under_its_field() {
        let fake = Fake::new("wrong", true);
        let mut page = Page::default();
        let job = page.read(false);
        fake.run(&mut page, job);
        // Home:Net is WPA2 and not saved: mark it not joined to ask for it.
        page.snapshot.networks[0].connected = false;
        assert_eq!(page.choose("Home:Net"), None);
        let join = page.join("not the password");
        fake.run(&mut page, join);
        assert_eq!(page.password_error, "The password was wrong, or the network didn't take it.");
        assert_eq!(page.asking.as_deref(), Some("Home:Net"), "the field stays open to try again");
        assert_eq!(page.notice, "");
    }

    #[test]
    fn saved_networks_rejoin_by_uuid_and_can_be_forgotten() {
        let fake = Fake::new("saved", false);
        let mut page = Page::default();
        let job = page.read(false);
        fake.run(&mut page, job);
        let up = page.choose("Neighbour");
        assert_eq!(up, Some(Job::Act(Action::Up { ssid: "Neighbour".into(), uuid: "w1".into() })));
        fake.run(&mut page, up);
        let forget = page.forget("Neighbour");
        fake.run(&mut page, forget);
        assert!(fake.calls().iter().any(|c| c == "-w 45 connection up uuid w1"));
        assert!(fake.calls().iter().any(|c| c == "connection delete uuid w1"));
        assert_eq!(page.forget("Cafe"), None, "nothing saved to forget");
    }

    #[test]
    fn the_wifi_switch_turns_the_radio_off() {
        let fake = Fake::new("radio", false);
        let mut page = Page::default();
        let job = page.read(false);
        fake.run(&mut page, job);
        assert_eq!(page.radio(true), None, "already on");
        let off = page.radio(false);
        fake.run(&mut page, off);
        assert!(fake.calls().iter().any(|c| c == "radio wifi off"));
        assert!(!page.snapshot.radio);
        assert!(page.snapshot.networks.is_empty(), "no list while the radio is off");
    }

    #[test]
    fn no_nmcli_says_so() {
        let mut page = Page::default();
        for outcome in run(&Nmcli::at("/nonexistent/nmcli"), page.read(false).expect("job")) {
            apply(&mut page, outcome);
        }
        assert_eq!(page.status, "NetworkManager isn't installed (no nmcli).");
        assert!(page.devices().is_empty());
    }

    #[test]
    fn the_window_shows_the_network_and_asks_for_a_password() {
        let fake = Fake::new("window", false);
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink: Sink = {
            let jobs = Rc::clone(&jobs);
            Rc::new(move |job| jobs.borrow_mut().push(job))
        };
        attach(&app, Rc::clone(&page), sink);
        assert_eq!(app.get_network_status(), "Reading the network…");
        app.invoke_choose(1);
        assert_eq!(jobs.borrow().as_slice(), [Job::Read { rescan: false }], "opening the page reads it");
        let job = jobs.borrow_mut().pop();
        fake.run(&mut page.borrow_mut(), job);
        show(&app, &page.borrow());
        assert_eq!(app.get_network_status(), "");
        assert_eq!(app.get_network_devices().row_data(0).map(|d| d.address), Some("192.168.1.179".into()));
        assert!(app.get_wifi_present() && app.get_wifi_on());
        assert_eq!(app.get_networks().row_count(), 5);
        page.borrow_mut().snapshot.networks[0].connected = false;
        app.invoke_network_choose("Home:Net".into());
        assert_eq!(app.get_network_asking(), "Home:Net");
        assert!(jobs.borrow().is_empty(), "a secured network asks first");
        app.set_network_password("correct horse".into());
        app.invoke_network_join(app.get_network_password());
        assert_eq!(app.get_network_busy(), "Joining Home:Net…");
        assert_eq!(app.get_network_password(), "", "the field is emptied once the join is sent");
        assert!(matches!(jobs.borrow().as_slice(), [Job::Act(Action::Join { password: Some(_), .. })]));
        app.invoke_choose(0);
        app.invoke_network_rescan();
        assert_eq!(jobs.borrow().len(), 1, "a read is already on its way with the join");
    }
}
