//! Settings driven headless: the window made without a display, through
//! Slint's testing backend; the About page's readers; and the Displays
//! page's model and revert countdown, over a scratch `settings.json`; the
//! Network, Date & Time and Sound pages over fake `nmcli`, `timedatectl` and
//! `wpctl` scripts; and the
//! Background, Input and Windows & keys pages over a scratch
//! `settings.json`, with the ini the session would make from it; and the
//! Network page's Pull server over a scratch `settings.json` and a local
//! HTTP folder; and the Updates page over a stand-in `zyme-update`.

use slint::{ComponentHandle, Model};

use super::*;

/// The window, made with no event loop and no display.
fn opened() -> App {
    i_slint_backend_testing::init_no_event_loop();
    window().expect("window")
}

/// Asks that nothing is cut off at the window's minimum size
/// (`core/app-feel.md` §3.15), saying which state it was. It leaves the
/// window at its minimum, so a test asks it last.
#[track_caller]
fn fits(app: &App, what: &str) {
    let outside = zyme_app::testing::outside_at_minimum(app);
    let size = zyme_app::testing::minimum_size(app);

    assert!(outside.is_empty(), "{what}, at {} x {}, cuts off {outside:#?}", size.width, size.height);
    zyme_app::testing::assert_fits_at_minimum(app);
}

/// The same with the page `id` open, as the test that filled it left it.
#[track_caller]
fn fits_page(app: &App, id: &str) {
    let index = AREAS.iter().position(|(area, _)| *area == id).expect("an area here");
    app.set_current(i32::try_from(index).expect("few areas"));
    fits(app, id);
}

/// Every page as it opens, before anything is read into it, fits the
/// window at its minimum size; each page's own test asks again with the
/// page filled.
#[test]
fn every_page_fits_the_window_at_its_minimum_size() {
    let app = opened();
    for (index, (id, _)) in AREAS.iter().enumerate() {
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        fits(&app, id);
    }
}

#[test]
fn the_window_opens_on_its_first_area() {
    let app = opened();
    app.show().expect("show");
    assert!(app.window().is_visible());
    let names: Vec<SharedString> = app.get_areas().iter().map(|area| area.name).collect();
    #[cfg(target_os = "linux")]
    assert_eq!(
        names,
        [
            "Displays",
            "Network",
            "Bluetooth",
            "Date & Time",
            "Background & Themes",
            "Sound",
            "Input",
            "Windows & keys",
            "Gallery",
            "Updates",
            "About"
        ]
        .map(SharedString::from)
    );
    #[cfg(not(target_os = "linux"))]
    assert_eq!(names, ["Background & Themes", "About"].map(SharedString::from), "the host owns the displays and sound");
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

/// `--page ID` ([341]): the word after it, and that area's place; an id
/// that's none of them has none, so the window stays on its first.
#[test]
fn page_opens_the_area_it_names() {
    let args = |line: &str| line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(page_asked(args("--page background")), Some("background".to_owned()));
    assert_eq!(page_asked(args("--page")), None);
    assert_eq!(page_asked(args("")), None);
    assert_eq!(area_index("background"), AREAS.iter().position(|(id, _)| *id == "background"));
    #[cfg(target_os = "linux")]
    assert_eq!(area_index("network"), Some(1));
    assert_eq!(area_index("nowhere"), None);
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
        fits_page(&app, "displays");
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
        attach(&app, Rc::clone(&page), sink, &Opened::install(&app));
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
        fits_page(&app, "network");
    }
}

/// The Bluetooth page ([193]). The `show` and `devices` samples in
/// `fixtures/` follow bluez 5.82's `client/main.c` and `client/print.c`
/// (trixie's), and the pairing transcripts bluetoothctl's agent
/// (`client/agent.c`) under readline as `src/shared/shell.c` drives it,
/// colours and redraws included: no adapter was at hand to record them.
#[cfg(target_os = "linux")]
mod bluetooth {
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    use slint::Model;

    use super::*;
    use crate::bluetooth::{
        Action, Adapter, Bluetoothctl, Heard, NO_ADAPTER, NOT_RUNNING, Prompt, Reply, Snapshot, Transcript, clean,
        has_adapter, parse_devices, parse_show, plain,
    };
    use crate::bluetooth_page::{Job, Outcome, Page, Sink, Worker, apply, attach, show};

    const SHOW_ON: &str = include_str!("../fixtures/bluetoothctl-show-on.txt");
    const SHOW_BLOCKED: &str = include_str!("../fixtures/bluetoothctl-show-blocked.txt");
    const DEVICES: &str = include_str!("../fixtures/bluetoothctl-devices.txt");
    const PAIRED: &str = include_str!("../fixtures/bluetoothctl-devices-paired.txt");
    const CONNECTED: &str = include_str!("../fixtures/bluetoothctl-devices-connected.txt");
    const CONFIRM_1: &str = include_str!("../fixtures/bluetoothctl-pair-confirm-1.txt");
    const CONFIRM_2: &str = include_str!("../fixtures/bluetoothctl-pair-confirm-2.txt");
    const KEYBOARD: &str = include_str!("../fixtures/bluetoothctl-pair-keyboard.txt");
    const PIN_1: &str = include_str!("../fixtures/bluetoothctl-pair-pin-1.txt");
    const PIN_2: &str = include_str!("../fixtures/bluetoothctl-pair-pin-2.txt");
    const FAILED: &str = include_str!("../fixtures/bluetoothctl-pair-failed.txt");

    const HEADPHONES: &str = "28:11:A5:3C:9E:01";
    const SPEAKER: &str = "40:EF:4C:9B:22:10";
    const MOUSE: &str = "F4:73:35:12:6B:2A";

    fn snapshot() -> Snapshot {
        Snapshot::new(parse_show(SHOW_ON).expect("an adapter"), DEVICES, PAIRED, CONNECTED)
    }

    #[test]
    fn show_reads_the_adapter_on_off_or_blocked() {
        assert_eq!(parse_show(SHOW_ON), Some(Adapter { powered: true, blocked: false }));
        assert_eq!(parse_show(SHOW_BLOCKED), Some(Adapter { powered: false, blocked: true }));
        assert_eq!(parse_show("No default controller available\n"), None);
        assert_eq!(parse_show(""), None);
    }

    #[test]
    fn devices_read_paired_first_and_unnamed_ones_left_out_of_range() {
        assert_eq!(clean("\x1b[1;30mDevice A\x1b[0m\r\x1b[Kx\x01\x02"), "Device A\nx");
        let listed = parse_devices(DEVICES);
        assert_eq!(listed.len(), 6, "the grey (not discoverable) line too");
        assert_eq!(listed[3], ("6A:3F:0D:21:B4:9E".to_owned(), "6A-3F-0D-21-B4-9E".to_owned()));
        assert!(parse_devices("[NEW] Device 28:11:A5:3C:9E:01 X\nDevice nonsense here\n").is_empty());
        let snapshot = snapshot();
        let paired: Vec<(&str, bool)> = snapshot.paired().map(|d| (d.name.as_str(), d.connected)).collect();
        assert_eq!(paired, [("MX Master 3", true), ("WH-1000XM4", false)]);
        let nearby: Vec<&str> = snapshot.nearby().map(|d| d.name.as_str()).collect();
        assert_eq!(nearby, ["JBL Flip 5", "Keychron K2", "Pixel 7"], "by name, the unnamed one left out");
    }

    /// Feeds a transcript `size` bytes at a time.
    fn heard(text: &str, size: usize) -> Vec<Heard> {
        let mut transcript = Transcript::default();
        let bytes = text.as_bytes();
        bytes.chunks(size).flat_map(|chunk| transcript.feed(std::str::from_utf8(chunk).expect("ascii"))).collect()
    }

    #[test]
    fn pairing_transcripts_read_as_prompts_and_results_however_they_arrive() {
        let confirm = Heard::Prompt(Prompt::Confirm("048213".into()));
        let passkey = Heard::Prompt(Prompt::ShowPasskey("602914".into()));
        for size in [1, 3, 7, 64, 4096] {
            assert_eq!(heard(CONFIRM_1, size), [confirm.clone(), confirm.clone()], "redrawn once, size {size}");
            assert_eq!(heard(CONFIRM_2, size), [Heard::Paired], "the echoed yes isn't a prompt, size {size}");
            assert_eq!(heard(KEYBOARD, size), [passkey.clone(), passkey.clone(), passkey.clone(), Heard::Paired]);
            assert_eq!(heard(PIN_1, size), [Heard::Prompt(Prompt::Pin)]);
            assert_eq!(heard(PIN_2, size), [Heard::Paired]);
            assert_eq!(
                heard(FAILED, size),
                [Heard::Failed("The device turned pairing down, or the codes didn't match.".into())]
            );
        }
        let mut transcript = Transcript::default();
        assert_eq!(transcript.feed("[agent] Accept pairing (yes/no): "), [Heard::Prompt(Prompt::Accept)]);
        assert_eq!(transcript.feed("[agent] Enter passkey (number in 0-999999): "), [Heard::Prompt(Prompt::Passkey)]);
        assert_eq!(transcript.feed("[agent] PIN code: 4721\n"), [Heard::Prompt(Prompt::ShowPin("4721".into()))]);
        assert_eq!(
            transcript.feed("[agent] Authorize service 0000110d-0000-1000-8000-00805f9b34fb (yes/no): "),
            [Heard::Authorize]
        );
        assert_eq!(transcript.feed("Request canceled\n"), [Heard::Canceled]);
        assert_eq!(
            transcript.feed("Device 11:22:33:44:55:66 not available\n"),
            [Heard::Failed("The device isn't in range any more.".into())]
        );
        assert_eq!(transcript.feed("Failed to pair: org.bluez.Error.AlreadyExists\n"), [Heard::Paired]);
    }

    #[test]
    fn bluetoothctl_errors_read_in_plain_words() {
        let cases = [
            ("", NOT_RUNNING),
            ("Waiting to connect to bluetoothd...", NOT_RUNNING),
            ("No default controller available\n", NO_ADAPTER),
            (
                "Failed to set power on: org.bluez.Error.Blocked\n",
                "Bluetooth is turned off by a switch or airplane mode (rfkill).",
            ),
            ("Failed to pair: org.bluez.Error.NotReady\n", "Bluetooth is off."),
            (
                "Failed to pair: org.bluez.Error.AuthenticationRejected\n",
                "The device turned pairing down, or the codes didn't match.",
            ),
            ("Failed to pair: org.bluez.Error.AuthenticationCanceled\n", "Pairing was cancelled."),
            (
                "Failed to pair: org.bluez.Error.AuthenticationTimeout\n",
                "The device didn't answer. Check it's on and close by.",
            ),
            (
                "Attempting to connect to 28:11:A5:3C:9E:01\nFailed to connect: org.bluez.Error.Failed br-connection-page-timeout\n",
                "The device didn't answer. Check it's on and close by.",
            ),
            (
                "Failed to connect: org.bluez.Error.Failed br-connection-profile-unavailable\n",
                "This computer has nothing that can use that device.",
            ),
            (
                "Failed to connect: org.bluez.Error.Failed br-connection-key-missing\n",
                "The device has forgotten this computer. Forget it here and pair again.",
            ),
            (
                "Failed to pair: org.bluez.Error.InProgress\n",
                "Bluetooth is busy with that device. Try again in a moment.",
            ),
            (
                "Failed to connect: org.bluez.Error.Failed le-connection-abort-by-local\n",
                "The connection dropped before it was made. Try again.",
            ),
            ("Device 11:22:33:44:55:66 not available\n", "The device isn't in range any more."),
            ("Failed to remove device: org.bluez.Error.DoesNotExist\n", "The device isn't in range any more."),
            ("Failed to pair: org.bluez.Error.Failed\n", "Bluetooth failed (Failed)."),
        ];
        for (said, words) in cases {
            assert_eq!(plain(said), words, "{said:?}");
        }
    }

    #[test]
    fn prompts_are_said_for_the_device() {
        assert_eq!(Prompt::Confirm("048213".into()).words("WH-1000XM4"), "Does WH-1000XM4 show 048213?");
        assert_eq!(
            Prompt::ShowPasskey("602914".into()).words("Keychron K2"),
            "Type 602914 on Keychron K2, then Enter."
        );
        assert!(Prompt::Pin.typed() && Prompt::Passkey.typed() && !Prompt::Accept.typed());
        assert!(Prompt::Accept.yes_no() && !Prompt::ShowPin("0000".into()).yes_no());
    }

    /// A fake `bluetoothctl` in a scratch folder: one-shot commands print
    /// the samples; run with none, it plays a pairing session, taking
    /// `pair`, an answer if there's a second half, and `quit` on stdin.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, adapter: bool) -> Fake {
            let dir = std::env::temp_dir().join(format!("zyme-settings-bt-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("sys")).expect("scratch");
            if adapter {
                std::fs::create_dir_all(dir.join("sys").join("hci0")).expect("hci0");
            }
            for (file, text) in [("show", SHOW_ON), ("devices", DEVICES), ("paired", PAIRED), ("connected", CONNECTED)]
            {
                std::fs::write(dir.join(file), text).expect("sample");
            }
            let script = format!(
                r#"#!/bin/sh
d="{dir}"
echo "$*" >> "$d/calls"
if [ $# -eq 0 ]; then
  read -r line; echo "$line" >> "$d/session"
  cat "$d/pair-1"
  if [ -f "$d/pair-2" ]; then
    read -r line; echo "$line" >> "$d/session"
    cat "$d/pair-2"
  fi
  read -r line; echo "$line" >> "$d/session"
  exit 0
fi
case "$*" in
  show) cat "$d/show" ;;
  devices) cat "$d/devices" ;;
  "devices Paired") cat "$d/paired" ;;
  "devices Connected") cat "$d/connected" ;;
  "--timeout 60 scan on") exec sleep 30 ;;
  "connect "*)
    echo "Attempting to connect to $2"
    if [ -f "$d/connect-fails" ]; then
      echo "Failed to connect: org.bluez.Error.Failed br-connection-page-timeout"; exit 1
    fi
    echo "Connection successful" ;;
  "power off") printf 'Controller 00:1A:7D:DA:71:13 (public)\n\tPowered: no\n' > "$d/show"; echo "Changing power off succeeded" ;;
  *) ;;
esac
"#,
                dir = dir.display()
            );
            let program = dir.join("bluetoothctl");
            std::fs::write(&program, script).expect("script");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        /// The pairing session's output: before the answer, and after it.
        fn session(&self, before: &str, after: Option<&str>) {
            std::fs::write(self.0.join("pair-1"), before).expect("pair-1");
            if let Some(after) = after {
                std::fs::write(self.0.join("pair-2"), after).expect("pair-2");
            }
        }

        fn bluetoothctl(&self) -> Bluetoothctl {
            Bluetoothctl::at(self.0.join("bluetoothctl"), self.0.join("sys"))
        }

        fn lines(&self, file: &str) -> Vec<String> {
            std::fs::read_to_string(self.0.join(file)).unwrap_or_default().lines().map(str::to_owned).collect()
        }

        /// Runs a job as the worker would, answering each prompt with
        /// `answer` (None: nothing typed yet, so the prompt stays), and
        /// gives the page what comes back; returns it too.
        fn run(&self, page: &mut Page, job: Option<Job>, answer: Option<Reply>) -> Vec<Outcome> {
            let mut worker = Worker::new(self.bluetoothctl());
            let outcomes: RefCell<Vec<Outcome>> = RefCell::default();
            let asked = |outcomes: &RefCell<Vec<Outcome>>| {
                outcomes.borrow().iter().any(|o| matches!(o, Outcome::Prompt(Some(p)) if p.yes_no() || p.typed()))
            };
            let mut answer = answer;
            worker.run(job.expect("a job"), &mut |outcome| outcomes.borrow_mut().push(outcome), &mut || {
                if asked(&outcomes) { answer.take() } else { None }
            });
            let outcomes = outcomes.into_inner();
            for outcome in outcomes.clone() {
                apply(page, outcome);
            }
            outcomes
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// A page that has read the samples.
    fn read(fake: &Fake) -> Page {
        let mut page = Page::default();
        let job = page.read(false);
        assert_eq!(page.read(false), None, "one read at a time");
        fake.run(&mut page, job, None);
        page
    }

    #[test]
    fn the_page_reads_the_adapter_and_the_devices() {
        let fake = Fake::new("read", true);
        let page = read(&fake);
        assert_eq!(page.status, "");
        assert!(page.snapshot.adapter.powered);
        let paired: Vec<(String, bool)> =
            page.paired_rows().into_iter().map(|r| (r.name.to_string(), r.connected)).collect();
        assert_eq!(paired, [("MX Master 3".to_owned(), true), ("WH-1000XM4".to_owned(), false)]);
        assert_eq!(page.nearby_rows().len(), 3);
        assert_eq!(fake.lines("calls"), ["show", "devices", "devices Paired", "devices Connected"]);
    }

    #[test]
    fn no_adapter_says_so_without_asking_bluez() {
        let fake = Fake::new("none", false);
        let page = read(&fake);
        assert_eq!(page.status, NO_ADAPTER);
        assert!(fake.lines("calls").is_empty(), "bluetoothctl isn't run");
        assert!(!has_adapter(&fake.0.join("nowhere")));
        std::fs::write(fake.0.join("show"), "No default controller available\n").expect("show");
        std::fs::create_dir_all(fake.0.join("sys").join("hci0")).expect("hci0");
        let page = read(&fake);
        assert_eq!(page.status, NO_ADAPTER, "bluetoothd sees none either");
        let mut page = Page::default();
        let missing = Bluetoothctl::at("/nonexistent/bluetoothctl", fake.0.join("sys"));
        apply(&mut page, Outcome::Read(missing.read()));
        assert_eq!(page.status, "BlueZ isn't installed (no bluetoothctl).");
    }

    #[test]
    fn looking_runs_while_the_page_is_open_and_stops_after() {
        let fake = Fake::new("scan", true);
        let mut worker = Worker::new(fake.bluetoothctl());
        let mut out = |_| {};
        worker.run(Job::Read { scan: false }, &mut out, &mut || None);
        assert!(!worker.scanning(), "only while the page is open");
        worker.run(Job::Read { scan: true }, &mut out, &mut || None);
        assert!(worker.scanning());
        worker.run(Job::Act(Action::Power(false)), &mut out, &mut || None);
        assert!(!worker.scanning(), "stopped for an action");
        worker.run(Job::Read { scan: true }, &mut out, &mut || None);
        assert!(!worker.scanning(), "not while Bluetooth is off");
        std::fs::write(fake.0.join("show"), SHOW_ON).expect("show");
        worker.run(Job::Read { scan: true }, &mut out, &mut || None);
        assert!(worker.scanning());
        worker.run(Job::Stop, &mut out, &mut || None);
        assert!(!worker.scanning(), "the page was left");
    }

    #[test]
    fn pairing_confirms_the_number_then_trusts_and_connects() {
        let fake = Fake::new("confirm", true);
        fake.session(CONFIRM_1, Some(CONFIRM_2));
        let mut page = read(&fake);
        assert_eq!(page.pair(MOUSE), None, "already paired");
        let job = page.pair(SPEAKER);
        assert_eq!(page.busy, "Pairing with JBL Flip 5…");
        assert_eq!(page.pairing.as_deref(), Some(SPEAKER));
        let outcomes = fake.run(&mut page, job, Some(Reply::Answer("yes".into())));
        let prompts: Vec<&Outcome> = outcomes.iter().filter(|o| matches!(o, Outcome::Prompt(_))).collect();
        assert_eq!(
            prompts,
            [&Outcome::Prompt(Some(Prompt::Confirm("048213".into()))), &Outcome::Prompt(None)],
            "asked once, though readline drew it twice"
        );
        assert_eq!(fake.lines("session"), [format!("pair {SPEAKER}"), "yes".into(), "quit".into()]);
        let calls = fake.lines("calls");
        assert!(calls.contains(&format!("trust {SPEAKER}")), "{calls:?}");
        assert!(calls.contains(&format!("connect {SPEAKER}")), "{calls:?}");
        assert_eq!((page.busy.as_str(), page.notice.as_str()), ("", ""));
        assert_eq!((page.pairing.as_ref(), page.prompt.as_ref()), (None, None));
    }

    #[test]
    fn a_keyboard_shows_its_number_and_a_pin_is_typed() {
        let fake = Fake::new("keyboard", true);
        fake.session(KEYBOARD, None);
        let mut page = read(&fake);
        let job = page.pair("5C:E9:1E:88:04:C7");
        let outcomes = fake.run(&mut page, job, None);
        assert_eq!(
            outcomes.iter().filter(|o| matches!(o, Outcome::Prompt(Some(_)))).collect::<Vec<_>>(),
            [&Outcome::Prompt(Some(Prompt::ShowPasskey("602914".into())))],
            "shown once, though printed as each digit was typed"
        );
        assert_eq!(fake.lines("session"), ["pair 5C:E9:1E:88:04:C7", "quit"], "nothing typed here");
        assert_eq!(page.notice, "");

        let fake = Fake::new("pin", true);
        fake.session(PIN_1, Some(PIN_2));
        let mut page = read(&fake);
        let job = page.pair(SPEAKER);
        // The page checks what's typed before it goes.
        page.prompted(Some(Prompt::Pin));
        assert_eq!(page.answer(""), None);
        assert_eq!(page.answer_error, "A PIN is 1 to 16 characters.");
        assert_eq!(page.answer("0000"), Some(Job::Reply(Reply::Answer("0000".into()))));
        assert_eq!(page.answer_error, "");
        fake.run(&mut page, job, Some(Reply::Answer("0000".into())));
        assert_eq!(fake.lines("session"), [format!("pair {SPEAKER}"), "0000".into(), "quit".into()]);
        assert_eq!(page.notice, "");
        page.pairing = Some(SPEAKER.into());
        page.prompted(Some(Prompt::Passkey));
        assert_eq!(page.answer("12345a"), None);
        assert_eq!(page.answer_error, "The number is up to six digits.");
        assert_eq!(page.answer(" 048213 "), Some(Job::Reply(Reply::Answer("048213".into()))));
        page.prompted(Some(Prompt::Confirm("048213".into())));
        assert_eq!(page.answer("yes"), None, "a confirmation isn't typed");
        assert_eq!(page.confirm(false), Some(Job::Reply(Reply::Answer("no".into()))));
        assert_eq!(page.prompt, None);
    }

    #[test]
    fn pairing_turned_down_or_cancelled_says_so_and_calls_it_off() {
        let fake = Fake::new("failed", true);
        fake.session(FAILED, None);
        let mut page = read(&fake);
        let job = page.pair(SPEAKER);
        fake.run(&mut page, job, None);
        assert_eq!(page.notice, "The device turned pairing down, or the codes didn't match.");
        let calls = fake.lines("calls");
        assert!(calls.contains(&format!("cancel-pairing {SPEAKER}")), "{calls:?}");
        assert!(!calls.iter().any(|c| c.starts_with("trust")), "not trusted");

        let fake = Fake::new("cancel", true);
        fake.session(CONFIRM_1, None);
        let mut page = read(&fake);
        let job = page.pair(SPEAKER);
        assert_eq!(page.cancel(), Some(Job::Reply(Reply::Cancel)));
        page.pairing = Some(SPEAKER.into());
        fake.run(&mut page, job, Some(Reply::Cancel));
        assert_eq!(page.notice, "Pairing was cancelled.");
        assert_eq!(fake.lines("session"), [format!("pair {SPEAKER}"), "no".into()], "the number turned down");
        assert_eq!(page.pairing, None);
        assert_eq!(page.cancel(), None, "nothing to cancel");
    }

    #[test]
    fn connect_disconnect_and_forget_name_the_device() {
        let fake = Fake::new("actions", true);
        let mut page = read(&fake);
        assert_eq!(page.connect(MOUSE), None, "already connected");
        assert_eq!(page.disconnect(HEADPHONES), None, "not connected");
        assert_eq!(page.forget(SPEAKER), None, "not paired");
        let job = page.disconnect(MOUSE);
        assert_eq!(page.busy, "Disconnecting MX Master 3…");
        assert_eq!(page.connect(HEADPHONES), None, "one action at a time");
        fake.run(&mut page, job, None);
        let job = page.forget(MOUSE);
        fake.run(&mut page, job, None);
        std::fs::write(fake.0.join("connect-fails"), "").expect("flag");
        let job = page.connect(HEADPHONES);
        fake.run(&mut page, job, None);
        assert_eq!(page.notice, "The device didn't answer. Check it's on and close by.");
        let calls = fake.lines("calls");
        for call in [format!("disconnect {MOUSE}"), format!("remove {MOUSE}"), format!("connect {HEADPHONES}")] {
            assert!(calls.contains(&call), "{call} in {calls:?}");
        }
        assert_eq!(page.power(true), None, "already on");
        let job = page.power(false);
        fake.run(&mut page, job, None);
        assert!(!page.snapshot.adapter.powered);
        assert!(page.nearby_rows().len() == 3, "the list is kept; the page hides it while off");
    }

    #[test]
    fn the_window_shows_bluetooth_and_asks_inline() {
        let fake = Fake::new("window", true);
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink: Sink = {
            let jobs = Rc::clone(&jobs);
            Rc::new(move |job| jobs.borrow_mut().push(job))
        };
        attach(&app, Rc::clone(&page), sink, &Opened::install(&app));
        assert_eq!(app.get_bt_status(), "Reading Bluetooth…");
        app.invoke_choose(area("bluetooth"));
        assert_eq!(jobs.borrow().as_slice(), [Job::Read { scan: true }], "opening the page reads and looks");
        let job = jobs.borrow_mut().pop();
        fake.run(&mut page.borrow_mut(), job, None);
        show(&app, &page.borrow());
        assert_eq!(app.get_bt_status(), "");
        assert!(app.get_bt_powered());
        assert_eq!(app.get_bt_paired().row_count(), 2);
        assert_eq!(app.get_bt_nearby().row_data(0).map(|d| d.name), Some("JBL Flip 5".into()));

        app.invoke_bt_pair(SPEAKER.into());
        assert_eq!(app.get_bt_busy(), "Pairing with JBL Flip 5…");
        assert!(app.get_bt_pairing());
        assert!(matches!(jobs.borrow().as_slice(), [Job::Act(Action::Pair { .. })]));
        jobs.borrow_mut().clear();

        page.borrow_mut().prompted(Some(Prompt::Confirm("048213".into())));
        show(&app, &page.borrow());
        assert_eq!(app.get_bt_prompt(), "Does JBL Flip 5 show 048213?");
        assert_eq!(app.get_bt_prompt_kind(), "yes-no");
        app.invoke_bt_confirm(true);
        assert_eq!(jobs.borrow().as_slice(), [Job::Reply(Reply::Answer("yes".into()))]);
        assert_eq!(app.get_bt_prompt(), "", "answered");
        jobs.borrow_mut().clear();

        page.borrow_mut().prompted(Some(Prompt::Pin));
        show(&app, &page.borrow());
        assert_eq!(app.get_bt_prompt_kind(), "typed");
        app.set_bt_answer_text("x".repeat(17).into());
        app.invoke_bt_answer(app.get_bt_answer_text());
        assert_eq!(app.get_bt_answer_error(), "A PIN is 1 to 16 characters.");
        assert!(jobs.borrow().is_empty());
        app.set_bt_answer_text("0000".into());
        app.invoke_bt_answer(app.get_bt_answer_text());
        assert_eq!(jobs.borrow().as_slice(), [Job::Reply(Reply::Answer("0000".into()))]);
        assert_eq!(app.get_bt_answer_text(), "", "the field empties once it's sent");
        jobs.borrow_mut().clear();

        app.invoke_bt_cancel();
        assert_eq!(jobs.borrow().as_slice(), [Job::Reply(Reply::Cancel)]);
        jobs.borrow_mut().clear();
        app.invoke_choose(area("network"));
        assert!(jobs.borrow().contains(&Job::Stop), "leaving the page stops the looking");
        fits_page(&app, "bluetooth");
    }

    #[test]
    fn the_window_says_when_there_is_no_adapter() {
        let fake = Fake::new("window-none", false);
        let app = opened();
        let page = read(&fake);
        show(&app, &page);
        assert_eq!(app.get_bt_status(), NO_ADAPTER);
        assert_eq!(app.get_bt_paired().row_count(), 0);
        fits_page(&app, "bluetooth");
    }
}

mod background {
    use std::cell::RefCell;
    use std::path::{Path, PathBuf};
    use std::rc::Rc;

    use slint::Model;
    use zyme_settings::Store;
    use zyme_settings::background::{AREA, Background, Drawn, Fit, GROUND, Ground, LogoLook, LogoSize};

    use super::*;
    use crate::ThemeCard;
    use crate::background_page::{Page, attach};

    /// Renders the window on Qt in each look ([354]), to compare Original with
    /// master's and look at Tight bevel (`zyme_app::testing::render_each_look`):
    /// `ZYME_LOOK_SHOT=/tmp/shots QT_QPA_PLATFORM=offscreen cargo test -p zyme-settings -- --ignored the_window_rendered_in_each_look`.
    #[test]
    #[ignore = "renders on Qt, by hand"]
    fn the_window_rendered_in_each_look() {
        if std::env::var("ZYME_LOOK_SHOT").is_err() {
            return;
        }
        zyme_app::init("zyme-settings").expect("Qt");
        let app = window().expect("window");
        app.window().set_size(slint::LogicalSize::new(900.0, 640.0));
        let page = Rc::new(RefCell::new(Page::new(None)));
        attach(&app, page);
        zyme_app::testing::render_each_look(&app, "settings");
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        zyme_app::testing::render_each_look(&app, "settings-background");
    }

    /// A scratch folder for a `settings.json`, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-settings-background-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            Scratch(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.join("zyme").join("settings.json"))
        }

        fn stored(&self) -> Background {
            self.store().read().expect("read").area(AREA)
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn each_choice_is_written_at_once() {
        let scratch = Scratch::new("page");
        let mut page = Page::new(Some(scratch.store()));
        assert_eq!(page.mode(), "colour", "nothing saved: the ground");
        assert!(page.background.logo, "with the logo");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        page.pick(Path::new("/pictures/sea.png")).expect("pick");
        page.pick(Path::new("/pictures/dunes.jpg")).expect("pick");
        assert_eq!(page.mode(), "picture");
        page.fit("tile").expect("fit");
        assert_eq!(
            scratch.stored().drawn(GROUND).ground,
            Ground::Picture { path: "/pictures/dunes.jpg".into(), fit: Fit::Tile, colour: [0x1a, 0x1a, 0x1a] }
        );

        assert!(page.colour("#2A2A28").expect("colour"));
        assert_eq!(page.mode(), "colour");
        assert_eq!(scratch.stored().drawn(GROUND).ground, Ground::Colour([0x2a, 0x2a, 0x28]));
        assert!(!page.colour("teal").expect("not a colour"), "not a colour: nothing changes");
        assert_eq!(scratch.stored().hex(GROUND), "#2a2a28");

        // A recent picture again: the colour stays as its ground.
        page.recent(1).expect("recent");
        assert_eq!(
            scratch.stored().drawn(GROUND).ground,
            Ground::Picture { path: "/pictures/sea.png".into(), fit: Fit::Tile, colour: [0x2a, 0x2a, 0x28] }
        );
        assert_eq!(scratch.stored().recent, [PathBuf::from("/pictures/sea.png"), PathBuf::from("/pictures/dunes.jpg")]);

        page.logo(false).expect("logo");
        assert!(!scratch.stored().drawn(GROUND).logo, "the logo off over the picture");
        assert_eq!(page.mode(), "picture");
        assert_eq!(Page::new(Some(scratch.store())).background, page.background, "it reads back as written");
    }

    #[test]
    fn a_hand_edit_made_meanwhile_is_kept() {
        let scratch = Scratch::new("hand");
        let mut page = Page::new(Some(scratch.store()));
        scratch.store().change(|s| s.set(AREA, "recent", serde_json::json!(["/elsewhere/a.png"]))).expect("hand edit");
        page.fit("centre").expect("fit");
        assert_eq!(scratch.stored().recent, [PathBuf::from("/elsewhere/a.png")], "read afresh before writing");
        assert_eq!(scratch.stored().fit, Fit::Centre);
    }

    #[test]
    fn the_window_shows_the_background_and_writes_its_choices() {
        let scratch = Scratch::new("window");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        page.borrow_mut().pick(Path::new("/nonexistent/one.png")).expect("pick");
        attach(&app, Rc::clone(&page));
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        assert_eq!(app.get_background_mode(), "picture");
        assert_eq!(app.get_background_picture(), "/nonexistent/one.png");
        assert_eq!(app.get_swatches().row_count(), 6);
        assert_eq!(app.get_swatches().row_data(0).map(|s| s.hex), Some("#1a1a1a".into()), "the theme's ground first");
        let recent = app.get_recent_pictures();
        assert_eq!(recent.row_count(), 1);
        assert!(recent.row_data(0).is_some_and(|r| r.current && r.name == "one.png"));

        app.invoke_background_fit_chosen("fit".into());
        assert_eq!(app.get_background_fit(), "fit");
        app.invoke_background_colour_chosen("#3d3f3b".into());
        assert_eq!(app.get_background_mode(), "colour");
        assert_eq!(app.get_background_hex(), "#3d3f3b");
        assert_eq!(scratch.stored().drawn(GROUND).ground, Ground::Colour([0x3d, 0x3f, 0x3b]));
        app.invoke_background_recent(0);
        assert_eq!(app.get_background_mode(), "picture");

        // The Logo switch, over the picture and over the colour.
        assert!(app.get_background_logo(), "on until switched off");
        app.invoke_background_logo_set(false);
        assert!(!app.get_background_logo());
        assert!(!scratch.stored().logo);
        assert_eq!(app.get_background_mode(), "picture", "the picture stays");
        app.invoke_background_colour_chosen("#3d3f3b".into());
        let plain = |logo, logo_size| Drawn {
            ground: Ground::Colour([0x3d, 0x3f, 0x3b]),
            logo,
            logo_size,
            logo_look: LogoLook::Light,
        };
        assert_eq!(scratch.stored().drawn(GROUND), plain(false, LogoSize::Medium));
        app.invoke_background_logo_set(true);
        assert_eq!(scratch.stored().drawn(GROUND), plain(true, LogoSize::Medium));

        // Its size, Medium until chosen; each written at once and shown lit.
        assert_eq!(app.get_background_logo_size(), "medium");
        for size in LogoSize::ALL {
            app.invoke_background_logo_size_chosen(size.name().into());
            assert_eq!(app.get_background_logo_size(), size.name());
            assert_eq!(scratch.stored().drawn(GROUND), plain(true, size));
        }
        app.invoke_background_logo_size_chosen("huge".into());
        assert_eq!(scratch.stored().logo_size, LogoSize::Large, "not a size: nothing changes");

        // Its look, Light until chosen; each written at once beside the
        // rest and shown lit, with every size ([238]).
        assert_eq!(app.get_background_logo_look(), "light");
        for look in LogoLook::ALL {
            app.invoke_background_logo_look_chosen(look.name().into());
            assert_eq!(app.get_background_logo_look(), look.name());
            let drawn = scratch.stored().drawn(GROUND);
            assert_eq!((drawn.logo_look, drawn.logo_size, drawn.logo), (look, LogoSize::Large, true));
        }
        app.invoke_background_logo_look_chosen("frosted".into());
        assert_eq!(scratch.stored().logo_look, LogoLook::Glass, "not a look: nothing changes");
        app.invoke_background_logo_size_chosen("small".into());
        assert_eq!(scratch.stored().drawn(GROUND).logo_look, LogoLook::Glass, "a size keeps the look");
        fits_page(&app, "background");
    }

    #[test]
    fn the_bars_transparency_is_written_held_and_read_back() {
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("bars");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> Transparency { scratch.store().read().expect("read").area(transparency::AREA) };
        assert!((app.get_transparency_bars() - 100.0).abs() < f32::EPSILON, "nothing saved: solid");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        app.invoke_transparency_bars_chosen(73.0);
        assert_eq!(stored().bars_opacity, Some(73));
        assert!((app.get_transparency_bars() - 73.0).abs() < f32::EPSILON);
        assert_eq!(Page::new(Some(scratch.store())).transparency, stored(), "it reads back as written");
        assert_eq!(scratch.stored(), Background::default(), "the background is left alone");

        app.invoke_transparency_bars_chosen(20.0);
        assert_eq!(stored().bars_opacity, Some(50), "nothing below half is stored");
        assert!((app.get_transparency_bars() - 50.0).abs() < f32::EPSILON);
        app.invoke_transparency_bars_chosen(100.0);
        assert_eq!(stored().bars(), 100, "solid again");
        fits_page(&app, "background");
    }

    #[test]
    fn the_windows_transparency_is_written_held_and_taken_at_once() {
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("windows");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> Transparency { scratch.store().read().expect("read").area(transparency::AREA) };
        let theme = || app.global::<crate::Theme>();
        assert!((app.get_transparency_windows() - 100.0).abs() < f32::EPSILON, "nothing saved: solid");
        assert!((theme().get_windows_opacity() - 1.0).abs() < f32::EPSILON);
        assert_eq!(theme().get_window_ground(), theme().get_ground(), "solid is the ground as it was");

        app.invoke_transparency_bars_chosen(80.0);
        app.invoke_transparency_windows_chosen(64.0);
        assert_eq!((stored().bars_opacity, stored().windows_opacity), (Some(80), Some(64)), "each its own field");
        assert!((app.get_transparency_windows() - 64.0).abs() < f32::EPSILON);
        // Settings' own window takes it at once, as it takes the theme.
        assert!((theme().get_windows_opacity() - 0.64).abs() < 1e-6);
        assert_eq!(theme().get_window_ground().alpha(), 163, "the ground at 64%");

        app.invoke_transparency_windows_chosen(10.0);
        assert_eq!(stored().windows_opacity, Some(50), "nothing below half is stored");
        assert_eq!(theme().get_window_ground().alpha(), 127, "half, as Slint rounds it down");
        assert_eq!(theme().get_ground().alpha(), 255, "the ground itself stays solid, for menus and pictures");
        app.invoke_transparency_windows_chosen(100.0);
        assert_eq!(theme().get_window_ground(), theme().get_ground(), "solid again");
        fits_page(&app, "background");
    }

    #[test]
    fn the_blur_switch_is_off_until_set_and_keeps_the_sliders() {
        use i_slint_backend_testing::ElementHandle;
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("blur");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> Transparency { scratch.store().read().expect("read").area(transparency::AREA) };
        assert!(!app.get_transparency_blur(), "nothing saved: off");
        assert_eq!(app.get_transparency_blur_shown(), cfg!(target_os = "linux"), "the Linux session's only");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        app.invoke_transparency_windows_chosen(80.0);
        app.invoke_transparency_blur_set(true);
        assert!(app.get_transparency_blur());
        assert_eq!((stored().blur(), stored().windows_opacity), (true, Some(80)), "beside the slider's");
        assert_eq!(Page::new(Some(scratch.store())).transparency, stored(), "it reads back as written");
        // What the session makes of it: Wayfire's blur plugin, loaded.
        let base = include_str!("../../zyme-session/wayfire.ini");
        let ini = |scratch: &Scratch| zyme_settings::wayfire::generate(base, &scratch.store().read().expect("read"));
        assert!(ini(&scratch).contains(" vswitch blur\n"), "on: loaded after the base's plugins");

        app.invoke_transparency_blur_set(false);
        assert!(!app.get_transparency_blur());
        assert_eq!((stored().blur(), stored().windows_opacity), (false, Some(80)));
        assert!(!ini(&scratch).contains(" blur\n"), "off: not loaded");

        // The row is there where the session is, and nowhere else.
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        // TRANSPARENCY is the page's last section: scrolled into view.
        ElementHandle::find_by_element_id(&app, "App::background-scroll")
            .next()
            .expect("the page")
            .scroll(0.0, -1000.0);
        let row = |label: &str| ElementHandle::find_by_accessible_label(&app, label).next().is_some();
        assert!(row("WINDOWS"), "the slider it sits beside");
        assert_eq!(row("WINDOWS BLUR"), cfg!(target_os = "linux"));
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    #[test]
    fn the_own_title_bars_switch_is_off_until_set_and_tells_the_apps_and_wayfire() {
        use i_slint_backend_testing::ElementHandle;
        use zyme_settings::theme::Look;
        use zyme_settings::title_bars::{self, TitleBars};
        let scratch = Scratch::new("title-bars");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> TitleBars { scratch.store().read().expect("read").area(title_bars::AREA) };
        let base = include_str!("../../zyme-session/wayfire.ini");
        let ini = || zyme_settings::wayfire::generate(base, &scratch.store().read().unwrap_or_default());
        let decoration = |ini: &str| {
            let start = ini.find("\n[decoration]\n").expect("the base's [decoration]");
            let end = ini[start + 1..].find("\n[").map_or(ini.len(), |end| start + 1 + end);
            ini[start..end].to_owned()
        };
        assert!(!app.get_title_bars_own(), "nothing saved: off");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");
        let off = decoration(&ini());

        app.invoke_title_bars_own_set(true);
        assert!(app.get_title_bars_own());
        assert!(stored().own(Look::Original));
        assert_eq!(Page::new(Some(scratch.store())).title_bars, stored(), "it reads back as written");
        // What every app reads as its window opens.
        assert!(zyme_app::title_bar::stored(scratch.store().file()), "the field zyme_app reads");
        // What the session makes of it: Wayfire's bar off for Zyme's apps.
        let on = decoration(&ini());
        assert!(on.contains(&format!("\nignore_views = {}\n", title_bars::ignore_views())), "{on}");

        app.invoke_title_bars_own_set(false);
        assert!(!app.get_title_bars_own());
        assert!(!stored().own(Look::Original));
        assert!(!zyme_app::title_bar::stored(scratch.store().file()));
        assert_eq!(decoration(&ini()), off, "off: Wayfire's bar for every window, as before");

        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        ElementHandle::find_by_element_id(&app, "App::background-scroll")
            .next()
            .expect("the page")
            .scroll(0.0, -1000.0);
        assert!(ElementHandle::find_by_accessible_label(&app, "OWN TITLE BARS").next().is_some());
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    /// The THEME gallery ([488]): Original and Tight bevel first, then the
    /// custom themes, then New theme last ([489]); clicking a custom one
    /// chooses it and the custom look, live in Settings' own window, shown
    /// as made until its Tint is on, when its thumbnail is tinted too.
    #[test]
    fn the_gallery_chooses_built_in_and_custom_themes_and_tint_is_off_until_on() {
        use zyme_app::testing::FIXTURE_THEME;
        use zyme_settings::theme::Look;
        zyme_app::testing::fixture_themes();
        let scratch = Scratch::new("custom-theme");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        let cards: Vec<ThemeCard> = app.get_theme_cards().iter().collect();
        assert_eq!(cards[0].id, "original");
        assert_eq!(cards[1].id, "tight-bevel");
        assert!(cards[0].builtin && cards[1].builtin && cards[0].chosen, "Original until another is chosen");
        let last = cards.last().expect("cards");
        assert!(last.new && last.id.is_empty() && last.name == "New theme", "New theme, last");
        assert_eq!(cards.iter().filter(|card| card.new).count(), 1);
        let fixture = cards.iter().find(|card| card.id == FIXTURE_THEME).expect("in the test themes folder");
        assert!(!fixture.builtin && !fixture.chosen && !fixture.new);
        assert_eq!((fixture.picture.size().width, fixture.picture.size().height), (112, 70), "its mini desktop");
        assert_eq!(app.get_theme_custom_chosen(), "", "nothing for Edit while a built-in is chosen");

        app.invoke_theme_picked(FIXTURE_THEME.into());
        assert_eq!(app.get_look(), "custom");
        let theme: zyme_settings::theme::Theme = scratch.store().read().expect("read").area(zyme_settings::theme::AREA);
        assert_eq!((theme.look(), theme.custom_theme()), (Look::Custom, Some(FIXTURE_THEME)));
        assert_eq!(app.get_theme_custom_chosen(), FIXTURE_THEME);
        assert!(app.get_theme_cards().iter().any(|card| card.id == FIXTURE_THEME && card.chosen), "outlined");
        assert_eq!(zyme_app::look::stored(scratch.store().file()), zyme_app::look::Look::Custom, "what apps read");
        assert_eq!(zyme_app::look::shown(&app), zyme_app::look::Look::Custom, "Settings' own window, at once");
        assert!(zyme_app::custom_theme::shown(&app).iter().all(|shown| shown.width > 0), "with the pictures");
        assert!(
            app.get_title_bars_own(),
            "a custom theme keeps its own title bars, for the title bar's picture ([490])"
        );
        // Tint: off, nothing recorded, the theme as made, and its line
        // says so ([489]).
        let says = |app: &App| {
            i_slint_backend_testing::ElementHandle::find_by_element_id(app, "App::tint-says")
                .next()
                .and_then(|text| text.accessible_label())
                .map(|label| label.to_string())
                .expect("the Tint's line")
        };
        // The thumbnail's app ground, in the middle of its window: the
        // sheet's paper, not the ground.
        let thumb = |app: &App| {
            let card = app.get_theme_cards().iter().find(|card| card.id == FIXTURE_THEME).expect("the card");
            let pixels = card.picture.to_rgba8().expect("pixels");
            let at = pixels.as_slice()[34 * pixels.width() as usize + 48];
            [at.r, at.g, at.b]
        };
        assert!(!app.get_theme_tint() && theme.made_with(FIXTURE_THEME).is_none());
        assert!(says(&app).starts_with("Shows your theme exactly as you made it."));
        let as_made = thumb(&app);
        // Another colour first, so the Tint has a turn to make.
        app.invoke_theme_colour_chosen("#0047ab".into());
        assert_eq!(thumb(&app), as_made, "Tint off: the thumbnail as made, whatever the colour");
        app.invoke_theme_tint_set(true);
        let theme: zyme_settings::theme::Theme = scratch.store().read().expect("read").area(zyme_settings::theme::AREA);
        assert!(app.get_theme_tint());
        assert_eq!(theme.made_with(FIXTURE_THEME), Some(theme.ground()), "the ground it was switched on with");
        assert!(says(&app).starts_with("Recolours your theme's pictures"));
        app.invoke_theme_colour_chosen("#8a3b2e".into());
        assert_ne!(thumb(&app), as_made, "Tint on: the thumbnail tinted for the new colour");
        app.invoke_theme_tint_set(false);
        assert!(!app.get_theme_tint());
        assert_eq!(thumb(&app), as_made, "off again: as made");
        // A theme that isn't installed changes nothing.
        app.invoke_theme_picked("nowhere".into());
        assert_eq!(
            scratch.store().read().expect("read").get(zyme_settings::theme::AREA, "custom"),
            Some(&serde_json::json!(FIXTURE_THEME))
        );
        app.invoke_theme_picked("tight-bevel".into());
        assert_eq!(app.get_look(), "tight-bevel");
        assert!(zyme_app::custom_theme::shown(&app).iter().all(|shown| shown.width == 0), "no pictures");
        app.invoke_theme_picked("original".into());
        assert_eq!(app.get_look(), "original");
        app.hide().expect("hide");
    }

    /// [489]: each gallery card's outline is one rectangle round the whole
    /// card, chosen or not: its thumbnail (or the New card's "+") and its
    /// name sit inside it, clear of its 2px border, and nothing in the card
    /// reaches past it; the chosen card is the size of the others.
    #[test]
    fn each_card_s_outline_encloses_its_thumbnail_and_name() {
        use i_slint_backend_testing::ElementHandle;
        zyme_app::testing::fixture_themes();
        let scratch = Scratch::new("theme-card-outline");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        for chosen in ["original", zyme_app::testing::FIXTURE_THEME] {
            app.invoke_theme_picked(chosen.into());
            let mut thumbs = 0;
            let cards = ElementHandle::find_by_element_type_name(&app, "ThemeCardTile").collect::<Vec<_>>();
            assert_eq!(cards.len(), app.get_theme_cards().row_count(), "a tile per card, New theme too");
            let sizes: Vec<_> = cards.iter().map(|card| (card.size().width, card.size().height)).collect();
            assert!(sizes.windows(2).all(|pair| pair[0] == pair[1]), "{chosen}: every card one size: {sizes:?}");
            for card in &cards {
                let (at, size) = (card.absolute_position(), card.size());
                let label = card.accessible_label().unwrap_or_default();
                let inside = |element: &ElementHandle, margin: f32| {
                    let (from, extent) = (element.absolute_position(), element.size());
                    from.x >= at.x + margin - 0.01
                        && from.y >= at.y + margin - 0.01
                        && from.x + extent.width <= at.x + size.width - margin + 0.01
                        && from.y + extent.height <= at.y + size.height - margin + 0.01
                };
                let parts = card.query_descendants().match_predicate(|_| true).find_all();
                let outline = parts
                    .iter()
                    .find(|part| part.id().as_deref() == Some("ThemeCardTile::outline"))
                    .expect("the outline");
                assert_eq!(
                    (outline.absolute_position(), outline.size()),
                    (at, size),
                    "{chosen}: {label}'s outline is the whole card"
                );
                for part in &parts {
                    assert!(inside(part, 0.0), "{chosen}: {label}: {:?} reaches past the outline", part.id());
                }
                let named = |id: &str| parts.iter().find(|part| part.id().as_deref() == Some(id));
                let name = named("ThemeCardTile::name").expect("the name");
                assert!(inside(name, 2.0), "{chosen}: {label}: the name under the outline's border");
                if let Some(thumb) = named("ThemeCardTile::thumb") {
                    thumbs += 1;
                    assert!(inside(thumb, 2.0), "{chosen}: {label}: the thumbnail under the outline's border");
                }
            }
            assert!(thumbs >= 1, "{chosen}: the fixture's thumbnail checked");
        }
        app.hide().expect("hide");
    }

    /// [488]: at the default window size, nothing on the Background &
    /// Themes page reaches under its scroll bar or past its right edge, in
    /// each look, with a custom theme chosen (TINT's row shown).
    #[test]
    fn background_and_themes_fits_the_default_size_clear_of_the_scroll_bar() {
        use i_slint_backend_testing::ElementHandle;
        let scratch = Scratch::new("background-default-size");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));
        zyme_app::testing::fixture_themes();
        for id in ["original", "tight-bevel", zyme_app::testing::FIXTURE_THEME] {
            app.invoke_theme_picked(id.into());
            let scroll = ElementHandle::find_by_element_id(&app, "App::background-scroll").next().expect("the page");
            let edge = scroll.absolute_position().x + scroll.size().width - 8.0;
            let page = ElementHandle::find_by_element_id(&app, "App::background-page").next().expect("its column");
            let mut over = Vec::new();
            for element in page.query_descendants().match_predicate(|_| true).find_all() {
                let right = element.absolute_position().x + element.size().width;
                if element.size().width > 0.0 && right > edge + 0.5 {
                    over.push((element.type_name(), element.accessible_label(), right));
                }
            }
            assert!(over.is_empty(), "{id}: past {edge}: {over:#?}");
        }
        app.hide().expect("hide");
    }

    /// A theme chosen in the file elsewhere (by hand) is picked up.
    #[test]
    fn a_theme_chosen_elsewhere_is_picked_up() {
        let scratch = Scratch::new("custom-elsewhere");
        let mut page = Page::new(Some(scratch.store()));
        assert!(!page.reread_theme(), "nothing changed");
        scratch
            .store()
            .change(|settings| {
                let _ = settings.set_area(
                    zyme_settings::theme::AREA,
                    &serde_json::json!({"look": "custom", "custom": "rust-paper"}),
                );
            })
            .expect("written by hand");
        assert!(page.reread_theme());
        assert_eq!(page.theme.custom_theme(), Some("rust-paper"));
        assert_eq!(page.theme.look(), zyme_settings::theme::Look::Custom);
    }

    /// Making a theme in Z ([482], [488]): New opens Z on a fresh copy of
    /// the template in ~/Themes, its guides on a guide layer; Edit opens a
    /// theme's own `.zyme` there, made from its PNG over the guides the
    /// first time; Duplicate copies it and chooses the copy; Delete takes
    /// only one's own, to the Trash, and forgets it.
    #[test]
    fn new_edit_duplicate_and_delete_act_in_the_themes_folder() {
        let scratch = Scratch::new("custom-sheets");
        let themes = scratch.0.join("Themes");
        let mut page = Page::new(Some(scratch.store()));
        let opened = RefCell::new(Vec::new());
        let open = |piece: &std::path::Path| {
            opened.borrow_mut().push(piece.to_owned());
            Ok(())
        };
        page.new_theme(&themes, open);
        page.new_theme(&themes, open);
        assert_eq!(page.notice, "");
        let made = opened.borrow().clone();
        assert_eq!(made.len(), 2);
        assert_ne!(made[0], made[1], "a fresh copy each time");
        assert_eq!(made[0].parent(), Some(themes.as_path()), "in ~/Themes, made on first use");
        let name = made[0].file_name().and_then(|name| name.to_str()).expect("a name").to_owned();
        assert!(name.starts_with("theme-") && name.ends_with(".zyme"), "{name}");
        let doc = zyme_format::load(&made[0]).expect("the template");
        assert_eq!((doc.width, doc.height), zyme_app::custom_theme::SHEET);
        assert_eq!(doc.layers.len(), 2);
        let paper = &doc.layers[0];
        assert!(!paper.props.guide && paper.props.name == zyme_format::PAPER, "Z's Paper ([485])");
        assert_eq!(paper.pixels().get_pixel(0, 0).0, zyme_format::PAPER_COLOUR);
        assert!(doc.layers[1].props.guide, "the guides, never exported");
        assert_eq!(zyme_format::flatten(&doc.without_guides()).get_pixel(300, 300).0, zyme_format::PAPER_COLOUR);

        // Edit: the test theme (in the test themes folder, [489]).
        zyme_app::testing::fixture_themes();
        opened.borrow_mut().clear();
        page.edit_theme_sheet("fixture", &themes, open);
        let sheet = themes.join("fixture.zyme");
        assert_eq!(*opened.borrow(), std::slice::from_ref(&sheet), "{}", page.notice);
        let doc = zyme_format::load(&sheet).expect("the fixture's sheet");
        assert_eq!(doc.layers[0].props.name, "fixture");
        assert!(doc.has_guides());
        // Again: the same piece, left as it is.
        std::fs::write(sheet.join("touched"), b"").expect("mark");
        page.edit_theme_sheet("fixture", &themes, open);
        assert!(sheet.join("touched").exists());
        page.edit_theme_sheet("nowhere", &themes, open);
        assert_eq!(page.notice, "No theme called nowhere is installed.");

        // Duplicate: the PNG and the piece, as "fixture copy", the copy
        // chosen (it's in this scratch folder, not ~/Themes, so it isn't
        // installed: choosing it is left to the gallery).
        page.duplicate_theme("fixture", &themes).expect("written");
        assert!(themes.join("fixture copy.png").is_file() && themes.join("fixture copy.zyme/touched").exists());

        // Delete: not a theme elsewhere; one's own, both files, to the Trash.
        let trashed = RefCell::new(Vec::new());
        let trash = |paths: &[std::path::PathBuf]| {
            trashed.borrow_mut().extend_from_slice(paths);
            Ok(())
        };
        page.delete_theme("fixture", &scratch.0.join("elsewhere"), trash).expect("written");
        assert!(trashed.borrow().is_empty(), "{}", page.notice);
        page.theme.set_custom_theme("fixture copy");
        page.theme.set_tint(true);
        page.delete_theme("fixture copy", &themes, trash).expect("written");
        assert_eq!(*trashed.borrow(), [themes.join("fixture copy.png"), themes.join("fixture copy.zyme")]);
        assert_eq!(page.theme.custom_theme(), None, "forgotten");
        assert_eq!(page.theme.look(), zyme_settings::theme::Look::Original, "Original in its place ([490])");
        assert_eq!(page.theme.made_with("fixture copy"), None);
    }

    #[test]
    fn the_own_title_bars_switch_is_on_until_switched_off_in_tight_bevel_and_tells_the_apps_and_wayfire() {
        use i_slint_backend_testing::ElementHandle;
        use zyme_settings::theme::Look;
        use zyme_settings::title_bars::{self, TitleBars};
        let scratch = Scratch::new("title-bars-bevel");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> TitleBars { scratch.store().read().expect("read").area(title_bars::AREA) };
        let base = include_str!("../../zyme-session/wayfire.ini");
        let ini = || zyme_settings::wayfire::generate(base, &scratch.store().read().unwrap_or_default());
        let decoration = |ini: &str| {
            let start = ini.find("\n[decoration]\n").expect("the base's [decoration]");
            let end = ini[start + 1..].find("\n[").map_or(ini.len(), |end| start + 1 + end);
            ini[start..end].to_owned()
        };
        assert!(!app.get_title_bars_own(), "nothing saved: Original, off");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");
        // Tight bevel chosen, the switch untouched: its default is on ([335]).
        app.invoke_theme_picked("tight-bevel".into());
        assert_eq!(app.get_look(), "tight-bevel");
        let theme: zyme_settings::theme::Theme = scratch.store().read().expect("read").area(zyme_settings::theme::AREA);
        assert_eq!(theme.look(), Look::TightBevel, "written beside the theme's colours");
        assert_eq!(zyme_app::look::stored(scratch.store().file()), zyme_app::look::Look::TightBevel, "what apps read");
        assert_eq!(zyme_app::look::shown(&app), zyme_app::look::Look::TightBevel, "Settings' own window, at once");
        assert!(app.get_title_bars_own(), "Tight bevel, nothing else saved: on");
        assert!(zyme_app::title_bar::stored(scratch.store().file()), "what the apps read: on");
        // What the session makes of it: Wayfire's bar off for Zyme's apps.
        let on = decoration(&ini());
        assert!(on.contains(&format!("\nignore_views = {}\n", title_bars::ignore_views())), "{on}");

        app.invoke_title_bars_own_set(false);
        assert!(!app.get_title_bars_own());
        assert!(!stored().own(Look::TightBevel));
        assert_eq!(Page::new(Some(scratch.store())).title_bars, stored(), "it reads back as written");
        // What every app reads as its window opens.
        assert!(!zyme_app::title_bar::stored(scratch.store().file()), "the field zyme_app reads");
        let off = decoration(&ini());
        assert!(off.contains("\nignore_views = none\n"), "off: Wayfire's bar for every window, {off}");

        app.invoke_title_bars_own_set(true);
        assert!(app.get_title_bars_own());
        assert!(stored().own(Look::TightBevel));
        assert!(zyme_app::title_bar::stored(scratch.store().file()));
        assert_eq!(decoration(&ini()), on, "on again: as nothing saved");

        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        ElementHandle::find_by_element_id(&app, "App::background-scroll")
            .next()
            .expect("the page")
            .scroll(0.0, -1000.0);
        assert!(ElementHandle::find_by_accessible_label(&app, "OWN TITLE BARS").next().is_some());
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    #[test]
    fn the_bars_blur_switch_is_off_until_set_and_keeps_the_rest() {
        use i_slint_backend_testing::ElementHandle;
        use zyme_settings::transparency::{self, Transparency};
        let scratch = Scratch::new("bars-blur");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let stored = || -> Transparency { scratch.store().read().expect("read").area(transparency::AREA) };
        assert!(!app.get_transparency_bars_blur(), "nothing saved: off");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        app.invoke_transparency_bars_chosen(70.0);
        app.invoke_transparency_blur_set(true);
        app.invoke_transparency_bars_blur_set(true);
        assert!(app.get_transparency_bars_blur());
        assert_eq!((stored().bars_blur, stored().bars_opacity), (Some(true), Some(70)), "beside the slider's");
        assert!(stored().bars_frosted(), "on and see-through: the shell frosts them");
        assert!(stored().blur(), "the windows' switch is its own");
        assert_eq!(Page::new(Some(scratch.store())).transparency, stored(), "it reads back as written");
        assert_eq!(scratch.stored(), Background::default(), "the background is left alone");

        // Solid bars: the switch stays on and does nothing.
        app.invoke_transparency_bars_chosen(100.0);
        assert!(app.get_transparency_bars_blur());
        assert!(!stored().bars_frosted());

        app.invoke_transparency_bars_blur_set(false);
        assert!(!app.get_transparency_bars_blur());
        assert_eq!(stored().bars_blur, Some(false), "written as off, not left out");
        assert!(stored().blur(), "the windows' is kept");
        // The blur is the shell's own: the switch loads no compositor plugin.
        let base = include_str!("../../zyme-session/wayfire.ini");
        app.invoke_transparency_blur_set(false);
        app.invoke_transparency_bars_blur_set(true);
        let ini = zyme_settings::wayfire::generate(base, &scratch.store().read().expect("read"));
        assert!(!ini.contains(" blur\n"), "nothing of Wayfire's");

        // The row is there on every platform, between the two sliders.
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.show().expect("show");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        ElementHandle::find_by_element_id(&app, "App::background-scroll")
            .next()
            .expect("the page")
            .scroll(0.0, -1000.0);
        let top = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label).next().map(|row| row.absolute_position().y)
        };
        let (bars, blur, windows) = (top("BARS"), top("BARS BLUR"), top("WINDOWS"));
        assert!(bars.is_some() && blur.is_some() && windows.is_some(), "{bars:?} {blur:?} {windows:?}");
        assert!(bars < blur && blur < windows, "between the two sliders: {bars:?} {blur:?} {windows:?}");
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    #[test]
    fn every_background_control_is_in_reach_at_the_default_size() {
        use i_slint_backend_testing::ElementHandle;
        let scratch = Scratch::new("reach");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        page.borrow_mut().pick(Path::new("/nonexistent/one.png")).expect("pick");
        attach(&app, Rc::clone(&page));
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));
        app.show().expect("show");
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.invoke_choose(i32::try_from(index).expect("few areas"));

        // THEME first ([488]): its gallery, what's done to the themes and
        // the colour show as the page opens.
        let labels = ["THEME", "Original theme", "Tight bevel theme", "New theme", "Show in Files", "COLOUR"];
        // BACKGROUND's rows and then TRANSPARENCY ([243], [244]), below the
        // edge until scrolled.
        let middle = ["BACKGROUND", "SHOW", "Picture…", "PICTURE", "FIT", "LOGO", "Large"];
        let last = ["TRANSPARENCY", "BARS", "WINDOWS"];
        let scroll = || ElementHandle::find_by_element_id(&app, "App::background-scroll").next().expect("the page");
        let bar = || ElementHandle::find_by_element_id(&app, "PageScroll::bar").find(|bar| bar.size().height > 0.0);
        let inside = |label: &str| {
            let (top, bottom) =
                (scroll().absolute_position().y, scroll().absolute_position().y + scroll().size().height);
            // Clipped out of the page altogether, it isn't found.
            ElementHandle::find_by_accessible_label(&app, label).next().is_some_and(|found| {
                let y = found.absolute_position().y;
                y >= top && y + found.size().height <= bottom
            })
        };
        assert!((scroll().size().height - 412.0).abs() < 1.0, "the column's height less its padding");
        for label in labels {
            assert!(inside(label), "{label} shows at the default size");
        }
        assert!(bar().is_some(), "the bar shows that it scrolls");
        assert!(!last.iter().all(|label| inside(label)), "TRANSPARENCY below the edge at first");
        // A third of the way: BACKGROUND's rows.
        scroll().scroll(0.0, -260.0);
        for label in middle {
            assert!(inside(label), "scrolled, {label} shows");
        }
        // To the end: the recent tile, the logo's look and TRANSPARENCY.
        let tile = || ElementHandle::find_by_accessible_label(&app, "one.png").next().expect("the recent tile");
        let bottom = || scroll().absolute_position().y + scroll().size().height;
        scroll().scroll(0.0, -1000.0);
        assert!(tile().absolute_position().y + tile().size().height <= bottom(), "scrolled, the tile shows");
        for label in last {
            assert!(inside(label), "scrolled, {label} shows");
        }
        assert!(inside("OWN TITLE BARS"), "and the page's last row: nothing past the end of the scroll");
        // Back at the top the page's first rows show again: the whole page,
        // THEME included, is in reach.
        scroll().scroll(0.0, 1000.0);
        assert!(inside("THEME") && inside("Tight bevel theme"), "the top again");
        scroll().scroll(0.0, -1000.0);
        scroll().scroll(0.0, 1000.0);

        // In the smallest window the page scrolls, and says so: the bar is
        // there, and scrolling brings the last of it into view.
        app.window().set_size(slint::LogicalSize::new(520.0, 320.0));
        assert!(!inside("RECENT"), "below the edge at first");
        assert!(bar().is_some(), "the bar shows that it scrolls");
        scroll().scroll(0.0, -1000.0);
        assert!(inside("BARS") && inside("WINDOWS"), "scrolled to the end");
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    #[test]
    fn a_theme_of_ones_own_grounds_settings_and_is_stored() {
        use zyme_settings::theme::{self, Theme};
        let scratch = Scratch::new("theme-own");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let custom = |app: &App| app.get_themes().row_data(theme::CUSTOM_INDEX).expect("Custom");
        assert_eq!(app.get_theme_custom(), slint::Color::from_rgb_u8(0x2e, 0x5e, 0x3a), "Custom's first colour");

        app.invoke_theme_colour_chosen("#8A3B2E".into());
        let rust = slint::Color::from_rgb_u8(0x8a, 0x3b, 0x2e);
        let stored: Theme = scratch.store().read().expect("read").area(theme::AREA);
        assert_eq!(stored.ground.as_deref(), Some("#8a3b2e"), "the ground, as a shipped one is stored");
        assert_eq!(stored.own_colour.as_deref(), Some("#8a3b2e"), "and kept as Custom's");
        assert_eq!(app.global::<crate::Theme>().get_ground(), rust, "Settings itself is that colour now");
        assert_eq!(app.get_theme_custom(), rust);
        assert!(custom(&app).current && custom(&app).colour == rust, "Custom lit, in its colour");
        assert!(app.get_themes().iter().filter(|t| t.current).count() == 1, "and nothing else");
        assert_eq!(app.get_background_hex(), "#8a3b2e", "the plain background follows it");
        // An app opened afterwards reads it as zyme_app::init does.
        let file = scratch.store().file().to_owned();
        assert_eq!(zyme_app::theme::stored_ground(&file), Some(rust));

        app.invoke_theme_colour_chosen("reddish".into());
        assert_eq!(app.get_theme_custom(), rust, "not a colour: nothing changes");

        // Grey and Research blue are there, unchanged, and Custom comes back.
        app.invoke_theme_chosen(0);
        assert_eq!(app.global::<crate::Theme>().get_ground(), slint::Color::from_rgb_u8(0x1a, 0x1a, 0x1a));
        assert!(!custom(&app).current && custom(&app).colour == rust, "Custom kept, unlit");
        app.invoke_theme_chosen(1);
        assert_eq!(app.global::<crate::Theme>().get_ground(), slint::Color::from_rgb_u8(0x00, 0x47, 0xab));
        let shipped: Vec<_> = app.get_themes().iter().map(|t| (t.name.to_string(), t.colour)).collect();
        assert_eq!(
            shipped[..2],
            [
                ("Grey".to_owned(), slint::Color::from_rgb_u8(0x1a, 0x1a, 0x1a)),
                ("Research blue".to_owned(), slint::Color::from_rgb_u8(0x00, 0x47, 0xab))
            ]
        );
        app.invoke_theme_chosen(i32::try_from(theme::CUSTOM_INDEX).expect("small"));
        assert_eq!(app.global::<crate::Theme>().get_ground(), rust, "Custom as it was left");
        assert_eq!(zyme_app::theme::stored_ground(&file), Some(rust));
        // A shipped one picked is that theme, lit.
        app.invoke_theme_colour_chosen("#0047ab".into());
        assert!(app.get_themes().row_data(1).is_some_and(|t| t.current));
        fits_page(&app, "background");
    }

    #[test]
    fn the_colour_picker_sets_a_colour_by_dragging_and_by_hex() {
        use i_slint_backend_testing::{ElementHandle, ElementRoot};
        use slint::platform::{Key, PointerEventButton, WindowEvent};
        use zyme_settings::theme::{self, Theme};

        // The fixture theme, once any test has asked for it, is in every
        // later test's gallery: ask for it here too, so the page is the same
        // whichever ran first.
        zyme_app::testing::fixture_themes();
        let scratch = Scratch::new("picker");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        // Tall enough for the background's swatches under a gallery with a
        // custom theme in it: the search finds only what's in view.
        app.window().set_size(slint::LogicalSize::new(760.0, 640.0));
        app.show().expect("show");
        let index = AREAS.iter().position(|(id, _)| *id == "background").expect("shown everywhere");
        app.invoke_choose(i32::try_from(index).expect("few areas"));

        let send = |event| app.window().dispatch_event(event);
        let button = PointerEventButton::Left;
        let centre = |element: &ElementHandle| {
            let (at, size) = (element.absolute_position(), element.size());
            slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0)
        };
        let click = |position| {
            send(WindowEvent::PointerPressed { position, button });
            send(WindowEvent::PointerReleased { position, button });
        };
        // What isn't found says what is, and which page is open, so a
        // failure on another machine explains itself.
        let find = |label: &str| {
            ElementHandle::find_by_accessible_label(&app, label).next().unwrap_or_else(|| {
                let seen: Vec<String> = app
                    .root_element()
                    .query_descendants()
                    .find_all()
                    .iter()
                    .filter_map(|element| element.accessible_label().map(|text| text.to_string()))
                    .collect();
                panic!("no {label:?} on page {}; labelled: {seen:?}", app.get_current())
            })
        };
        let ground = || {
            let stored: Theme = scratch.store().read().expect("read").area(theme::AREA);
            stored.ground
        };
        let shown = |label: &str| find(label).accessible_value().unwrap_or_default().to_string();
        let open = || app.get_colour_picker_open();

        // Custom's swatch chooses Custom, at its first colour, and opens
        // the picker there.
        assert!(!open());
        click(centre(&find("Custom colour")));
        assert!(open(), "the picker opened");
        assert_eq!(ground().as_deref(), Some("#2e5e3a"));
        assert_eq!(shown("Hue"), "135");

        // A drag along the hue strip, past its left end: red's hue, taken
        // when it's let go.
        let strip = find("Hue");
        let (at, size) = (strip.absolute_position(), strip.size());
        let y = at.y + size.height / 2.0;
        send(WindowEvent::PointerPressed { position: centre(&strip), button });
        send(WindowEvent::PointerMoved { position: slint::LogicalPosition::new(at.x - 40.0, y) });
        assert_eq!(shown("Hue"), "0");
        assert_eq!(ground().as_deref(), Some("#2e5e3a"), "nothing taken mid-drag");
        send(WindowEvent::PointerReleased { position: slint::LogicalPosition::new(at.x - 40.0, y), button });
        assert_eq!(ground().as_deref(), Some("#5e2e2e"), "the same saturation and lightness, red's hue");

        // A drag in the square to its right edge, half way down: full
        // saturation, half lightness, pure red.
        let square = find("Saturation and lightness");
        let (at, size) = (square.absolute_position(), square.size());
        let middle = slint::LogicalPosition::new(at.x + size.width + 30.0, at.y + size.height / 2.0);
        send(WindowEvent::PointerPressed { position: centre(&square), button });
        send(WindowEvent::PointerMoved { position: middle });
        send(WindowEvent::PointerReleased { position: middle, button });
        assert_eq!(ground().as_deref(), Some("#ff0000"));
        assert_eq!(shown("Saturation and lightness"), "100% saturation, 50% lightness");
        assert_eq!(app.global::<crate::Theme>().get_ground(), slint::Color::from_rgb_u8(0xff, 0, 0));

        // A third of the way along the strip: green.
        let strip = find("Hue");
        let (at, size) = (strip.absolute_position(), strip.size());
        let third = slint::LogicalPosition::new(at.x + size.width / 3.0, at.y + size.height / 2.0);
        click(third);
        assert_eq!((ground().as_deref(), shown("Hue").as_str()), (Some("#00ff00"), "120"));

        // Hex typed over the field (selected after each choice) and Enter:
        // the square and the strip move to it.
        for text in ["#", "3", "3", "6", "6", "9", "9"] {
            send(WindowEvent::KeyPressed { text: text.into() });
            send(WindowEvent::KeyReleased { text: text.into() });
        }
        send(WindowEvent::KeyPressed { text: Key::Return.into() });
        send(WindowEvent::KeyReleased { text: Key::Return.into() });
        assert_eq!(ground().as_deref(), Some("#336699"));
        assert_eq!(shown("Hue"), "210");
        assert_eq!(shown("Saturation and lightness"), "50% saturation, 40% lightness");
        assert!(app.get_themes().row_data(theme::CUSTOM_INDEX).is_some_and(|t| t.current));

        // Escape closes it; the background's own swatch opens it on the
        // background's colour, and what's picked there is the background's.
        send(WindowEvent::KeyPressed { text: Key::Escape.into() });
        send(WindowEvent::KeyReleased { text: Key::Escape.into() });
        assert!(!open(), "Escape closed it");
        assert!(!app.get_background_own(), "the background follows the theme: its first swatch");
        click(centre(&find("Another colour")));
        assert!(open());
        assert_eq!(shown("Hue"), "210", "the background's colour, the theme's ground");
        let square = find("Saturation and lightness");
        let (at, size) = (square.absolute_position(), square.size());
        let bottom = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height + 30.0);
        send(WindowEvent::PointerPressed { position: centre(&square), button });
        send(WindowEvent::PointerMoved { position: bottom });
        send(WindowEvent::PointerReleased { position: bottom, button });
        assert_eq!(scratch.stored().hex(GROUND), "#000000", "lightness 0 is black");
        assert_eq!(ground().as_deref(), Some("#336699"), "the theme is left alone");
        assert!(app.get_background_own(), "a colour of its own, the picker's swatch lit");

        // A press outside closes it.
        click(slint::LogicalPosition::new(5.0, 450.0));
        assert!(!open());
        app.hide().expect("hide");
        fits_page(&app, "background");
    }

    #[test]
    fn ink_flips_on_a_light_ground_and_muted_holds_its_contrast() {
        use zyme_settings::theme::{DARK_INK, INK, contrast, ink, is_light};
        let app = opened();
        let rgb = |c: slint::Color| [c.red(), c.green(), c.blue()];
        let theme = app.global::<crate::Theme>();
        let mut seen = Vec::new();
        let mut check = |ground: [u8; 3]| {
            theme.set_ground(slint::Color::from_rgb_u8(ground[0], ground[1], ground[2]));
            let (ink_now, muted) = (rgb(theme.get_ink()), rgb(theme.get_muted()));
            assert_eq!(ink_now, ink(ground), "Theme and zyme_settings::theme agree on {ground:?}");
            assert_eq!(theme.get_light(), is_light(ground));
            let ratio = contrast(muted, ground);
            assert!(ratio >= 4.5, "muted {muted:?} on {ground:?} is {ratio:.2}:1");
            seen.push((ground, ink_now, muted, contrast(ink_now, ground), ratio));
        };
        // Grey, Research blue, a light colour and a dark green of one's own.
        for ground in [[0x1a, 0x1a, 0x1a], [0x00, 0x47, 0xab], [0xe8, 0xe4, 0xd8], [0x1f, 0x3d, 0x2b]] {
            check(ground);
        }
        // And every grey, and a spread of colours, the hard middle among them.
        for level in 0..=255u8 {
            check([level; 3]);
        }
        for r in (0..=255u8).step_by(51) {
            for g in (0..=255u8).step_by(51) {
                for b in (0..=255u8).step_by(51) {
                    check([r, g, b]);
                }
            }
        }
        for (ground, ink_now, muted, ink_ratio, muted_ratio) in &seen[..4] {
            eprintln!("{ground:02x?}: ink {ink_now:02x?} {ink_ratio:.2}:1, muted {muted:02x?} {muted_ratio:.2}:1");
        }
        // Grey's ink and muted are as they always were.
        assert_eq!(seen[0].1, INK);
        assert_eq!(seen[0].2, [0x8f, 0x8f, 0x8a]);
        assert_eq!(seen[2].1, DARK_INK, "dark ink on the light colour");
        fits_page(&app, "background");
    }

    #[test]
    fn a_theme_chosen_paints_settings_at_once_and_the_plain_background_follows() {
        use zyme_settings::theme::{self, RESEARCH_BLUE, Theme};
        let scratch = Scratch::new("theme");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        let blue = slint::Color::from_rgb_u8(0x00, 0x47, 0xab);
        let names: Vec<_> = app.get_themes().iter().map(|t| (t.name.to_string(), t.current)).collect();
        assert_eq!(
            names,
            [("Grey".to_owned(), true), ("Research blue".to_owned(), false), ("Custom".to_owned(), false)],
            "absent is Grey"
        );
        assert_eq!(app.global::<crate::Theme>().get_ground(), slint::Color::from_rgb_u8(0x1a, 0x1a, 0x1a));

        app.invoke_theme_chosen(1);
        let stored: Theme = scratch.store().read().expect("read").area(theme::AREA);
        assert_eq!(stored.ground(), RESEARCH_BLUE.ground, "written at once");
        assert!(app.get_themes().row_data(1).is_some_and(|t| t.current), "and lit");
        assert_eq!(app.global::<crate::Theme>().get_ground(), blue, "Settings itself is blue now");
        assert_eq!(app.get_background_hex(), "#0047ab", "the plain background is the theme's ground");
        assert_eq!(app.get_swatches().row_data(0).map(|s| s.hex), Some("#0047ab".into()));
        assert!(!scratch.store().read().expect("read").areas().contains_key(AREA), "no colour was chosen");

        // The theme's own ground, picked as the colour, stays the theme's.
        app.invoke_background_colour_chosen("#0047ab".into());
        assert_eq!(scratch.stored().colour, None);
        // A colour of one's own stays, through a change of theme.
        app.invoke_background_colour_chosen("#3d3f3b".into());
        app.invoke_theme_chosen(0);
        assert_eq!(app.global::<crate::Theme>().get_ground(), slint::Color::from_rgb_u8(0x1a, 0x1a, 0x1a));
        assert_eq!(app.get_background_hex(), "#3d3f3b");
        fits_page(&app, "background");
    }
}

#[cfg(target_os = "linux")]
mod sound {
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    use slint::Model;

    use super::*;
    use crate::sound::{Action, Device, Side, Wpctl, parse_status, plain};
    use crate::sound_page::{Job, Page, Sink, apply, attach, run, show};

    /// `wpctl status` from a desktop (WirePlumber 1.6.9): one output, two
    /// inputs, a filter and video devices that aren't audio.
    const DESKTOP: &str = include_str!("../fixtures/wpctl-status-desktop.txt");
    /// As a VM would show it (trixie's 0.5 layout): two outputs, the default
    /// muted, a muted input and a stream.
    const VM: &str = include_str!("../fixtures/wpctl-status-vm.txt");
    /// A dummy output with nothing marked default, no inputs, a camera.
    const SILENT: &str = include_str!("../fixtures/wpctl-status-silent.txt");

    fn device(id: u32, name: &str, default: bool, volume: f32, muted: bool) -> Device {
        Device { id, name: name.to_owned(), default, volume, muted }
    }

    #[test]
    fn status_reads_as_outputs_and_inputs_with_the_default_marked() {
        let desktop = parse_status(DESKTOP);
        assert_eq!(desktop.outputs, [device(66, "M Series Headphone + Monitor Out", true, 1.0, false)]);
        assert_eq!(
            desktop.inputs,
            [
                device(62, "HD Webcam eMeet C960 Analog Stereo", true, 0.67, false),
                device(67, "M Series 0", false, 1.0, false)
            ],
            "the filters and the camera's video source aren't inputs"
        );

        let vm = parse_status(VM);
        assert_eq!(
            vm.outputs,
            [
                device(51, "Built-in Audio Digital Stereo (HDMI)", false, 0.74, false),
                device(52, "Built-in Audio Analog Stereo", true, 0.40, true)
            ]
        );
        assert_eq!(vm.inputs, [device(53, "Built-in Audio Analog Stereo", true, 1.0, true)]);
        assert_eq!(vm.default_device(Side::Output).map(|d| d.id), Some(52));

        let silent = parse_status(SILENT);
        assert_eq!(silent.outputs, [device(30, "Dummy Output", false, 1.0, false)]);
        assert!(silent.inputs.is_empty());
        assert_eq!(silent.default_device(Side::Output).map(|d| d.id), Some(30), "none marked: the first");
        assert_eq!(silent.default_device(Side::Input), None);

        assert_eq!(parse_status("").outputs, []);
        assert_eq!(parse_status("Audio\n ├─ Sinks:\n │  *   x. no id [vol: 1.00]\n").outputs, []);
    }

    #[test]
    fn wpctl_errors_read_in_plain_words() {
        assert_eq!(plain("Could not connect to PipeWire\n"), "PipeWire isn't running.");
        assert_eq!(plain("Error: Object '99' not found\n"), "Object '99' not found");
        assert_eq!(plain(""), "wpctl failed.");
    }

    /// A scratch folder with a fake `wpctl`: `status` prints a sample, and
    /// every call's arguments are logged.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str) -> Fake {
            let dir = std::env::temp_dir().join(format!("zyme-settings-sound-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            std::fs::write(dir.join("status"), VM).expect("status");
            let script = format!(
                r#"#!/bin/sh
d="{dir}"
echo "$*" >> "$d/calls"
case "$1" in
  status) cat "$d/status" ;;
  set-default|set-volume|set-mute) ;;
  *) echo "Error: unknown command $1" >&2; exit 1 ;;
esac
"#,
                dir = dir.display()
            );
            let program = dir.join("wpctl");
            std::fs::write(&program, script).expect("script");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        fn wpctl(&self) -> Wpctl {
            Wpctl::at(self.0.join("wpctl"))
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.0.join("calls")).unwrap_or_default().lines().map(str::to_owned).collect()
        }

        fn run(&self, page: &mut Page, job: Option<Job>) {
            for outcome in run(&self.wpctl(), vec![job.expect("a job")]) {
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
    fn the_page_sets_the_default_the_volume_and_mute() {
        let fake = Fake::new("set");
        let mut page = Page::default();
        let job = page.read();
        assert_eq!(page.read(), None, "one read at a time");
        fake.run(&mut page, job);
        assert_eq!(page.status, "");
        assert_eq!(page.rows(Side::Output).iter().filter(|row| row.default).count(), 1);
        assert!((page.shown_volume(Side::Output) - 0.40).abs() < 1e-6);
        assert!(page.muted(Side::Output));

        assert_eq!(page.choose(Side::Output, 52), None, "already the default");
        let default = page.choose(Side::Output, 51);
        fake.run(&mut page, default);
        let volume = page.volume(Side::Output, 0.5);
        assert_eq!(volume, Some(Job::Act(Action::Volume(52, 0.5))), "the default's volume");
        fake.run(&mut page, volume);
        assert_eq!(page.mute(Side::Output, true), None, "already muted");
        let unmute = page.mute(Side::Output, false);
        fake.run(&mut page, unmute);
        let input = page.volume(Side::Input, 1.7);
        fake.run(&mut page, input);
        assert_eq!(
            fake.calls(),
            [
                "status",
                "set-default 51",
                "status",
                "set-volume 52 0.50",
                "status",
                "set-mute 52 0",
                "status",
                "set-volume 53 1.00",
                "status"
            ],
            "every action reads again after"
        );
        assert_eq!(page.in_flight, 0);
        assert_eq!(page.notice, "");
    }

    #[test]
    fn a_dragged_slider_runs_only_its_last_volume_and_does_not_jump_back() {
        let fake = Fake::new("drag");
        let mut page = Page::default();
        let job = page.read();
        fake.run(&mut page, job);
        let jobs: Vec<Job> = [0.1, 0.2, 0.3].iter().filter_map(|v| page.volume(Side::Output, *v)).collect();
        assert_eq!(jobs.len(), 3);
        // A refresh read landing mid-drag keeps the slider where it was dragged.
        apply(&mut page, crate::sound_page::Outcome::Read(Ok(parse_status(VM))));
        assert!((page.shown_volume(Side::Output) - 0.3).abs() < 1e-6);
        for outcome in run(&fake.wpctl(), jobs) {
            apply(&mut page, outcome);
        }
        assert_eq!(fake.calls(), ["status", "set-volume 52 0.30", "status"]);
        assert_eq!(page.in_flight, 0);
        assert!((page.shown_volume(Side::Output) - 0.40).abs() < 1e-6, "then what PipeWire has");
    }

    #[test]
    fn no_wpctl_says_so() {
        let mut page = Page::default();
        let job = page.read().expect("job");
        for outcome in run(&Wpctl::at("/nonexistent/wpctl"), vec![job]) {
            apply(&mut page, outcome);
        }
        assert_eq!(page.status, "PipeWire isn't installed (no wpctl).");
        assert!(page.rows(Side::Output).is_empty());
        assert_eq!(page.volume(Side::Output, 0.5), None, "no device, no volume");
    }

    #[test]
    fn the_window_lists_the_devices_and_sends_the_slider() {
        let fake = Fake::new("window");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink: Sink = {
            let jobs = Rc::clone(&jobs);
            Rc::new(move |job| jobs.borrow_mut().push(job))
        };
        attach(&app, Rc::clone(&page), sink, &Opened::install(&app));
        assert_eq!(app.get_sound_status(), "Reading the sound devices…");
        let index = AREAS.iter().position(|(id, _)| *id == "sound").expect("on Linux");
        app.invoke_choose(i32::try_from(index).expect("few areas"));
        assert_eq!(jobs.borrow().as_slice(), [Job::Read], "opening the page reads it");
        let job = jobs.borrow_mut().pop();
        fake.run(&mut page.borrow_mut(), job);
        show(&app, &page.borrow());
        assert_eq!(app.get_sound_status(), "");
        assert_eq!(app.get_sound_outputs().row_count(), 2);
        assert_eq!(app.get_sound_outputs().row_data(1).map(|d| (d.id, d.default)), Some((52, true)));
        assert_eq!(app.get_sound_inputs().row_count(), 1);
        assert!((app.get_output_volume() - 40.0).abs() < 1e-3);
        assert!(app.get_output_muted());

        app.invoke_sound_volume(false, 55.0);
        assert_eq!(jobs.borrow_mut().pop(), Some(Job::Act(Action::Volume(52, 0.55))));
        assert!((app.get_output_volume() - 55.0).abs() < 1e-3, "the slider stays where it was put");
        app.invoke_sound_mute(false, false);
        assert_eq!(jobs.borrow_mut().pop(), Some(Job::Act(Action::Mute(52, false))));
        app.invoke_sound_choose(true, 53);
        assert!(jobs.borrow().is_empty(), "the input is already the default");
        fits_page(&app, "sound");
    }
}

#[cfg(target_os = "linux")]
mod datetime {
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    use slint::Model;

    use super::*;
    use crate::datetime::{Action, Clock, Timedatectl, city, matches, parse_show, parse_zones, plain};
    use crate::datetime_page::{Job, Page, Sink, apply, attach, run, show};

    /// `timedatectl show` on a desktop (systemd 262): New York, synchronised.
    const DESKTOP: &str = include_str!("../fixtures/timedatectl-show-desktop.txt");
    /// As the live system starts (trixie's 257): UTC, network time on, not
    /// synchronised yet.
    const LIVE: &str = include_str!("../fixtures/timedatectl-show-live.txt");
    /// No network time service and no zone set.
    const NO_NTP: &str = include_str!("../fixtures/timedatectl-show-no-ntp.txt");
    /// `timedatectl list-timezones` (tzdata 2025): 598 zones.
    const ZONES: &str = include_str!("../fixtures/timedatectl-list-timezones.txt");

    #[test]
    fn show_reads_the_zone_and_network_time() {
        let desktop = parse_show(DESKTOP);
        assert_eq!(desktop, Clock { zone: "America/New_York".to_owned(), can_ntp: true, ntp: true, synced: true });
        assert_eq!(desktop.sync_words(), "Synchronised");
        let live = parse_show(LIVE);
        assert_eq!(live.zone, "Etc/UTC");
        assert_eq!(live.sync_words(), "Not synchronised yet");
        let off = Clock { ntp: false, ..live };
        assert_eq!(off.sync_words(), "Off");
        let none = parse_show(NO_NTP);
        assert_eq!(none, Clock::default());
        assert_eq!(none.sync_words(), "No network time service is installed.");
        assert_eq!(parse_show("garbage\nNTP=maybe\n"), Clock::default());
    }

    #[test]
    fn the_zones_read_and_filter_by_city_region_or_id() {
        let zones = parse_zones(ZONES);
        assert_eq!(zones.len(), 598);
        assert_eq!(zones.first().map(String::as_str), Some("Africa/Abidjan"));
        assert!(zones.iter().any(|zone| zone == "UTC"));
        assert_eq!(city("America/Port_of_Spain"), "Port of Spain");
        assert_eq!(city("America/Argentina/Buenos_Aires"), "Buenos Aires");
        assert_eq!(city("UTC"), "UTC");

        let found = |query: &str| -> Vec<&str> {
            zones.iter().filter(|zone| matches(zone, query)).map(String::as_str).collect()
        };
        assert_eq!(found("london"), ["Europe/London"], "a city, any case");
        assert_eq!(found("New York"), ["America/New_York"], "a space for the underscore");
        assert_eq!(found(" new_york "), ["America/New_York"], "the ID's own spelling, trimmed");
        assert_eq!(found("Europe/Lisbon"), ["Europe/Lisbon"], "the whole ID");
        let australia = found("australia");
        assert!(australia.len() > 5 && australia.iter().all(|zone| zone.starts_with("Australia/")), "a region");
        assert_eq!(found("").len(), 598, "nothing typed is every zone");
        assert!(found("atlantis").is_empty());
    }

    #[test]
    fn timedatectl_errors_read_in_plain_words() {
        let refused = "This account isn't allowed to change the time (polkit refused).";
        assert_eq!(plain("Failed to set time zone: Access denied\n"), refused);
        assert_eq!(plain("Failed to set ntp: Interactive authentication required.\n"), refused);
        assert_eq!(
            plain("Failed to set time zone: Invalid or not installed time zone 'Foo/Bar'\n"),
            "That time zone isn't installed."
        );
        assert_eq!(plain("Failed to set ntp: NTP not supported\n"), "No network time service is installed.");
        let away = "The time service isn't running (systemd-timedated can't be reached).";
        assert_eq!(plain("Failed to connect to bus: No such file or directory\n"), away);
        assert_eq!(plain("System has not been booted with systemd as init system (PID 1). Can't operate.\n"), away);
        assert_eq!(plain("Failed to query server: Connection timed out\n"), "The time service didn't answer.");
        assert_eq!(plain("Failed to set time zone: Something new\n"), "Something new");
        assert_eq!(plain(""), "timedatectl failed.");
    }

    /// A scratch folder with a fake `timedatectl`: `show` prints the zone and
    /// network time it was last set to, `list-timezones` the sample, and
    /// every call's arguments are logged. A `deny` file makes every change
    /// fail as polkit's refusal does.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str) -> Fake {
            let dir = std::env::temp_dir().join(format!("zyme-settings-datetime-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            std::fs::write(dir.join("zones"), ZONES).expect("zones");
            std::fs::write(dir.join("zone"), "Etc/UTC").expect("zone");
            std::fs::write(dir.join("ntp"), "yes").expect("ntp");
            let script = format!(
                r#"#!/bin/sh
d="{dir}"
echo "$*" >> "$d/calls"
[ "$1" = --no-ask-password ] && shift
case "$1" in
  show) printf 'Timezone=%s\nCanNTP=yes\nNTP=%s\nNTPSynchronized=no\n' "$(cat "$d/zone")" "$(cat "$d/ntp")" ;;
  list-timezones) cat "$d/zones" ;;
  set-timezone|set-ntp)
    if [ -e "$d/deny" ]; then echo "Failed to set time zone: Access denied" >&2; exit 1; fi
    if [ "$1" = set-timezone ]; then printf '%s' "$2" > "$d/zone";
    elif [ "$2" = true ]; then echo yes > "$d/ntp"; else echo no > "$d/ntp"; fi ;;
  *) echo "Unknown command verb $1." >&2; exit 1 ;;
esac
"#,
                dir = dir.display()
            );
            let program = dir.join("timedatectl");
            std::fs::write(&program, script).expect("script");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        fn timedatectl(&self) -> Timedatectl {
            Timedatectl::at(self.0.join("timedatectl"))
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.0.join("calls")).unwrap_or_default().lines().map(str::to_owned).collect()
        }

        fn deny(&self) {
            std::fs::write(self.0.join("deny"), "").expect("deny");
        }

        fn run(&self, page: &mut Page, jobs: Vec<Job>) {
            for outcome in run(&self.timedatectl(), jobs) {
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
    fn the_page_sets_the_zone_and_network_time_and_reads_again() {
        let fake = Fake::new("set");
        let mut page = Page::default();
        let jobs: Vec<Job> = [page.read(), page.read_zones()].into_iter().flatten().collect();
        assert_eq!(jobs, [Job::Read, Job::Zones]);
        assert_eq!(page.read(), None, "one read at a time");
        assert_eq!(page.read_zones(), None, "the zones are read once");
        fake.run(&mut page, jobs);
        assert_eq!(page.status, "");
        assert_eq!(page.clock.zone, "Etc/UTC");
        assert_eq!(
            page.rows().iter().filter(|row| row.current).map(|row| row.id.to_string()).collect::<Vec<_>>(),
            ["Etc/UTC"]
        );

        assert_eq!(page.choose("Etc/UTC"), None, "already the zone");
        assert_eq!(page.choose("Atlantis/Lost"), None, "not one timedatectl offers");
        let london = page.choose("Europe/London").expect("a job");
        assert_eq!(london, Job::Act(Action::Zone("Europe/London".to_owned())));
        fake.run(&mut page, vec![london]);
        assert_eq!(page.clock.zone, "Europe/London", "read back from timedated");

        assert_eq!(page.ntp(true), None, "already on");
        let off = page.ntp(false).expect("a job");
        assert!(!page.shown_ntp(), "the switch shows what was asked at once");
        fake.run(&mut page, vec![off]);
        assert!(!page.clock.ntp);
        assert_eq!(page.clock.sync_words(), "Off");

        page.search("lond");
        assert_eq!(
            page.rows().iter().map(|row| (row.city.to_string(), row.current)).collect::<Vec<_>>(),
            [("London".to_owned(), true)]
        );
        assert_eq!(
            fake.calls(),
            [
                "--no-ask-password list-timezones",
                "--no-ask-password show",
                "--no-ask-password set-timezone Europe/London",
                "--no-ask-password show",
                "--no-ask-password set-ntp false",
                "--no-ask-password show",
            ],
            "every action reads again after"
        );
        assert_eq!(page.in_flight, 0);
        assert_eq!(page.notice, "");
    }

    #[test]
    fn a_refusal_is_said_and_nothing_moves() {
        let fake = Fake::new("deny");
        let mut page = Page::default();
        let jobs: Vec<Job> = [page.read(), page.read_zones()].into_iter().flatten().collect();
        fake.run(&mut page, jobs);
        fake.deny();
        let paris = page.choose("Europe/Paris").expect("a job");
        fake.run(&mut page, vec![paris]);
        assert_eq!(page.notice, "This account isn't allowed to change the time (polkit refused).");
        assert_eq!(page.clock.zone, "Etc/UTC");
        let off = page.ntp(false).expect("a job");
        fake.run(&mut page, vec![off]);
        assert!(page.shown_ntp(), "back to what timedated has");
    }

    #[test]
    fn no_timedatectl_says_so() {
        let mut page = Page::default();
        let jobs: Vec<Job> = [page.read(), page.read_zones()].into_iter().flatten().collect();
        for outcome in run(&Timedatectl::at("/nonexistent/timedatectl"), jobs) {
            apply(&mut page, outcome);
        }
        assert_eq!(page.status, "systemd's timedatectl isn't installed.");
        assert!(page.rows().is_empty());
        assert_eq!(page.ntp(false), None, "nothing read, nothing to switch");
    }

    #[test]
    fn the_zone_list_takes_what_the_window_leaves() {
        use i_slint_backend_testing::ElementHandle;

        let fake = Fake::new("layout");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        {
            let mut page = page.borrow_mut();
            let jobs = [page.read(), page.read_zones()].into_iter().flatten().collect();
            fake.run(&mut page, jobs);
        }
        attach(&app, Rc::clone(&page), Rc::new(|_| {}), &Opened::install(&app));
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));
        app.show().expect("show");
        app.invoke_choose(area("datetime"));
        let list = ElementHandle::find_by_element_id(&app, "App::zone-list").next().expect("the list");
        let (at, size) = (list.absolute_position(), list.size());
        assert!((at.y + size.height - 436.0).abs() < 1.0, "down to the padding: {at:?} {size:?}");
        assert!(size.height >= 90.0, "three rows at least at 760 × 460: {size:?}");
        app.hide().expect("hide");
        fits_page(&app, "datetime");
    }

    #[test]
    fn the_window_shows_the_clock_and_sends_a_zone() {
        let fake = Fake::new("window");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink: Sink = {
            let jobs = Rc::clone(&jobs);
            Rc::new(move |job| jobs.borrow_mut().push(job))
        };
        attach(&app, Rc::clone(&page), sink, &Opened::install(&app));
        assert_eq!(app.get_datetime_status(), "Reading the clock…");
        assert!(!app.get_datetime_time().is_empty(), "the clock shows at once");
        app.invoke_choose(area("datetime"));
        assert_eq!(jobs.borrow().as_slice(), [Job::Read, Job::Zones], "opening the page reads it");
        let asked = std::mem::take(&mut *jobs.borrow_mut());
        fake.run(&mut page.borrow_mut(), asked);
        show(&app, &mut page.borrow_mut());
        assert_eq!(app.get_datetime_status(), "");
        assert_eq!(app.get_datetime_zone(), "Etc/UTC");
        assert!(app.get_datetime_can_ntp());
        assert!(app.get_datetime_ntp());
        assert_eq!(app.get_datetime_sync(), "Not synchronised yet");
        assert!(app.get_datetime_zones_read());
        assert_eq!(app.get_datetime_zones().row_count(), 598);

        app.invoke_datetime_search("tokyo".into());
        let zones = app.get_datetime_zones();
        assert_eq!(zones.row_count(), 1);
        assert_eq!(
            zones.row_data(0).map(|row| (row.id, row.city, row.current)),
            Some(("Asia/Tokyo".into(), "Tokyo".into(), false))
        );
        assert!(jobs.borrow().is_empty(), "a search asks nothing of timedated");
        app.invoke_datetime_zone_chosen("Asia/Tokyo".into());
        assert_eq!(jobs.borrow_mut().pop(), Some(Job::Act(Action::Zone("Asia/Tokyo".to_owned()))));
        app.invoke_datetime_ntp_set(false);
        assert_eq!(jobs.borrow_mut().pop(), Some(Job::Act(Action::Ntp(false))));
        assert!(!app.get_datetime_ntp(), "the switch moves at once");
        fits_page(&app, "datetime");
    }
}

/// A scratch folder for a `settings.json`, gone after.
#[cfg(target_os = "linux")]
struct Scratch(std::path::PathBuf);

#[cfg(target_os = "linux")]
impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("zyme-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch");
        Scratch(dir)
    }

    fn store(&self) -> zyme_settings::Store {
        zyme_settings::Store::at(self.0.join("zyme").join("settings.json"))
    }

    /// The Wayfire config the session would make from the base and this
    /// `settings.json`.
    fn ini(&self) -> String {
        let settings = self.store().read().expect("read");
        zyme_settings::wayfire::generate(include_str!("../../zyme-session/wayfire.ini"), &settings)
    }
}

#[cfg(target_os = "linux")]
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Where `id` is in the sidebar.
#[cfg(target_os = "linux")]
fn area(id: &str) -> i32 {
    let index = AREAS.iter().position(|(area, _)| *area == id).expect("on Linux");
    i32::try_from(index).expect("few areas")
}

#[cfg(target_os = "linux")]
mod input {
    use std::cell::RefCell;
    use std::rc::Rc;

    use slint::Model;
    use zyme_settings::input::{AREA, Input, has_touchpad, parse_layouts};

    use super::*;
    use crate::input_page::{Page, attach};

    fn loaded(scratch: &Scratch, touchpad: bool) -> Page {
        let mut page = Page::new(Some(scratch.store()));
        page.load(parse_layouts(include_str!("../fixtures/evdev-lst.txt")), touchpad);
        page
    }

    fn stored(scratch: &Scratch) -> Input {
        scratch.store().read().expect("read").area(AREA)
    }

    #[test]
    fn each_change_is_written_at_once_as_input_keys() {
        let scratch = Scratch::new("input-page");
        let mut page = loaded(&scratch, true);
        assert_eq!(page.layout_label(), "English (US) · us", "nothing saved: Wayfire's us");
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        page.layout("gb").expect("layout");
        page.variant("dvorak").expect("variant");
        assert_eq!(page.layout_label(), "English (UK) · gb, English (UK, Dvorak)");
        page.variant("colemak_dh_wide_iso").expect("not gb's");
        assert_eq!(stored(&scratch).variant(), "dvorak", "a variant of another layout changes nothing");
        page.layout("xx").expect("unknown");
        assert_eq!(stored(&scratch).layout(), "gb", "a layout XKB doesn't list changes nothing");
        page.repeat_delay(250).expect("delay");
        page.repeat_rate(30).expect("rate");
        page.pointer_speed(0.4).expect("speed");
        page.toggle("mouse", true).expect("natural");
        page.toggle("tap", false).expect("tap");
        page.toggle("touchpad", true).expect("touchpad natural");

        let ini = scratch.ini();
        let input = &ini[ini.find("[input]\n").expect("an [input]")..];
        assert_eq!(
            input,
            "[input]\nxkb_layout = gb\nxkb_variant = dvorak\nkb_repeat_delay = 250\nkb_repeat_rate = 30\n\
             mouse_cursor_speed = 0.4\ntouchpad_cursor_speed = 0.4\nmouse_natural_scroll = true\n\
             tap_to_click = false\nnatural_scroll = true\n"
        );
        assert_eq!(Page::new(Some(scratch.store())).input, page.input, "it reads back as written");

        page.layout("fr").expect("layout");
        assert!(scratch.ini().contains("xkb_layout = fr\nxkb_variant = \n"), "a new layout starts plain");
    }

    #[test]
    fn a_hand_edit_made_meanwhile_is_kept() {
        let scratch = Scratch::new("input-hand");
        let mut page = loaded(&scratch, false);
        scratch.store().change(|s| s.set(AREA, "repeat_rate", serde_json::json!(25))).expect("hand edit");
        page.pointer_speed(-1.5).expect("speed");
        assert_eq!(stored(&scratch).repeat_rate, Some(25), "read afresh before writing");
        assert_eq!(stored(&scratch).pointer_speed, Some(-1.0), "clamped");
    }

    #[test]
    fn the_page_scrolls_in_what_the_window_leaves() {
        use i_slint_backend_testing::ElementHandle;

        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(None)));
        page.borrow_mut().load(parse_layouts(include_str!("../fixtures/evdev-lst.txt")), true);
        attach(&app, Rc::clone(&page));
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));
        app.show().expect("show");
        app.invoke_choose(area("input"));
        let scroll = ElementHandle::find_by_element_id(&app, "App::input-scroll").next().expect("the page");
        let (at, size) = (scroll.absolute_position(), scroll.size());
        assert!((at.y - 24.0).abs() < 1.0, "under the padding: {at:?}");
        assert!((size.height - 412.0).abs() < 1.0, "the column's height less its padding: {size:?}");
        app.hide().expect("hide");
        fits_page(&app, "input");
    }

    #[test]
    fn the_search_and_the_variants() {
        let scratch = Scratch::new("input-search");
        let mut page = loaded(&scratch, false);
        page.query = "english".into();
        let found: Vec<(String, bool)> = page.found().iter().map(|row| (row.name.to_string(), row.chosen)).collect();
        assert_eq!(found, [("gb".to_owned(), false), ("us".to_owned(), true)]);
        let variants = page.variants();
        assert_eq!(variants.len(), 21, "us's plain form and its 20 variants");
        assert!(variants[0].name.is_empty() && variants[0].chosen);
        page.layout("se").expect("layout");
        assert_eq!(page.variants().len(), 1, "Swedish has none in the fixture");
    }

    #[test]
    fn the_window_shows_the_input_page_and_writes_its_changes() {
        let scratch = Scratch::new("input-window");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        app.invoke_choose(area("input"));
        assert!(!app.get_input_layouts_read(), "until the list is read");
        assert!(!app.get_touchpad());

        page.borrow_mut().load(
            parse_layouts(include_str!("../fixtures/evdev-lst.txt")),
            has_touchpad(include_str!("../fixtures/proc-input-laptop.txt")),
        );
        crate::input_page::show(&app, &page.borrow());
        assert!(app.get_input_layouts_read());
        assert!(app.get_touchpad(), "the laptop's touchpad shows its switches");
        assert_eq!(app.get_input_layouts().row_count(), 8);
        assert_eq!(app.get_input_layout(), "English (US) · us");

        app.invoke_input_search("germ".into());
        assert_eq!(app.get_input_layouts().row_count(), 1);
        app.invoke_input_layout_chosen("de".into());
        assert_eq!(app.get_input_layout(), "German · de");
        assert_eq!(app.get_input_variants().row_count(), 1, "the fixture lists no German variants");
        app.invoke_input_repeat_delay(600.0);
        app.invoke_input_repeat_rate(20.0);
        app.invoke_input_pointer_speed(-50.0);
        app.invoke_input_toggle("tap".into(), false);
        assert!((app.get_pointer_speed() + 50.0).abs() < 1e-3);
        assert!(!app.get_tap_to_click());
        let ini = scratch.ini();
        for line in [
            "xkb_layout = de\n",
            "kb_repeat_delay = 600\n",
            "kb_repeat_rate = 20\n",
            "mouse_cursor_speed = -0.5\n",
            "tap_to_click = false\n",
        ] {
            assert!(ini.contains(line), "the ini has `{}`", line.trim());
        }
        fits_page(&app, "input");
    }
}

#[cfg(target_os = "linux")]
mod keys {
    use std::cell::RefCell;
    use std::rc::Rc;

    use slint::Model;
    use zyme_settings::keys::{AREA, Keys};

    use super::*;
    use crate::keys_page::{Page, attach};

    fn stored(scratch: &Scratch) -> Keys {
        scratch.store().read().expect("read").area(AREA)
    }

    #[test]
    fn a_pressed_combo_is_written_and_a_clash_refused() {
        let scratch = Scratch::new("keys-page");
        let mut page = Page::new(Some(scratch.store()));
        let combos: Vec<String> = page.rows().iter().map(|row| row.combo.to_string()).collect();
        assert_eq!(
            combos,
            [
                "Super+Space",
                "Super+/",
                "Print",
                "Super+Shift+S",
                "Shift+Print",
                "Super+Shift+A",
                "Alt+F4",
                "Ctrl+Q",
                "Alt+Tab",
                "Super+Left",
                "Super+Right",
                "Super+E",
                "Super+T",
                "Super+Z",
                "Super+B",
                "Super+D",
                "Super+H",
                "Super+G",
                "Super+I",
                "Super+L",
                "Super+Shift+L",
                "Super+M",
                "Super+N",
                "Super+O",
                "Super+R",
                "Super+P",
                "Super+S",
                "Super+X",
                "Super+U",
                "Super+V",
                "Super+W",
                "Super+1",
                "Super+2",
                "Super+3",
                "Super+4",
                "Super+5",
                "Super+Shift+1",
                "Super+Shift+2",
                "Super+Shift+3",
                "Super+Shift+4",
                "Super+Shift+5",
                "Brightness Up",
                "Brightness Down",
                "Volume Up",
                "Volume Down",
                "Mute",
            ],
            "the base's"
        );
        assert!(!scratch.store().file().exists(), "opening the page writes nothing");

        // The start menu to Super+Alt+Space: Super goes down first, then Space.
        page.capture("start");
        page.pressed("\u{17}", false, false, false, true).expect("Super alone");
        assert_eq!(page.capturing, Some("start"), "still waiting for the key");
        page.pressed(" ", false, true, false, true).expect("Super+Alt+Space");
        assert_eq!(page.capturing, None);
        assert_eq!(page.notice, "");
        assert!(
            scratch
                .ini()
                .contains("\nbinding_start = <super> <alt> KEY_SPACE\ncommand_start = pkill -USR1 -x zyme-shell\n")
        );

        // Files to Super+T, which is the terminal's: refused and named.
        page.capture("files");
        page.pressed("t", false, false, false, true).expect("Super+T");
        assert_eq!(page.notice, "Super+T is already Open Terminal.");
        assert_eq!(page.capturing, None);
        assert!(!stored(&scratch).binds.contains_key("files"), "nothing written");
        assert!(scratch.ini().contains("\nbinding_files = <super> KEY_E\n"));

        // Ctrl+E is apps': taken with a warning.
        page.capture("files");
        page.pressed("E", true, false, false, false).expect("Ctrl+E");
        assert!(page.notice.starts_with("Ctrl+E is a key apps commonly use"), "{}", page.notice);
        assert!(scratch.ini().contains("\nbinding_files = <ctrl> KEY_E\n"));

        // Esc alone stops waiting and changes nothing.
        page.capture("z");
        page.pressed("\u{1b}", false, false, false, false).expect("Esc");
        assert_eq!(page.capturing, None);
        assert!(!stored(&scratch).binds.contains_key("z"));

        page.placement("cascade").expect("placement");
        assert!(scratch.ini().contains("[place]\nmode = cascade\n"));
    }

    /// Tiled offered, as `"offer_tiled": true` turns it on ([466]).
    fn offer_tiled(scratch: &Scratch) {
        scratch.store().change(|settings| settings.set("mode", "offer_tiled", true.into())).expect("offer Tiled");
    }

    /// The mode ([355]), with Tiled offered: written to the `"mode"` area
    /// Hello's welcome writes, read back by a page opened later, and a
    /// stray word ignored.
    #[test]
    fn the_mode_is_written_where_hello_writes_it() {
        use zyme_settings::mode::{Mode, Preset};
        let scratch = Scratch::new("keys-mode");
        offer_tiled(&scratch);
        let mut page = Page::new(Some(scratch.store()));
        assert!(page.tiled_offered);
        assert_eq!(page.mode, Preset::Floating, "nothing saved");
        let tiled = |ini: &str| ini.lines().any(|line| line.starts_with("plugins = ") && line.contains(" simple-tile"));
        page.mode("tiled").expect("mode");
        assert_eq!(Mode::read(&scratch.store().read().expect("read")).preset(), Preset::Tiled);
        assert!(tiled(&scratch.ini()));
        assert_eq!(Page::new(Some(scratch.store())).mode, Preset::Tiled, "a page opened later shows it");
        page.mode("sideways").expect("ignored");
        assert_eq!(page.mode, Preset::Tiled);
        page.mode("floating").expect("mode");
        assert!(!tiled(&scratch.ini()));
        assert!(stored(&scratch).binds.is_empty(), "the binds untouched");
    }

    /// 1.0 ships Floating only ([466]): with Tiled not offered, the page
    /// shows Floating whatever is saved, refuses Tiled, writes no
    /// simple-tile, and leaves a saved Tiled in the file.
    #[test]
    fn without_tiled_offered_the_mode_stays_floating() {
        use zyme_settings::mode::{Mode, Preset};
        let scratch = Scratch::new("keys-mode-held");
        let mut page = Page::new(Some(scratch.store()));
        assert!(!page.tiled_offered, "off by default");
        page.mode("tiled").expect("refused quietly");
        assert_eq!(page.mode, Preset::Floating);
        assert_eq!(Mode::read(&scratch.store().read().expect("read")).saved(), Preset::Floating, "nothing written");

        scratch.store().change(|settings| settings.set("mode", "preset", "tiled".into())).expect("a saved Tiled");
        let mut page = Page::new(Some(scratch.store()));
        assert_eq!(page.mode, Preset::Floating, "a saved Tiled shows Floating");
        page.mode("floating").expect("mode");
        let ini = scratch.ini();
        assert!(!ini.contains("\n[simple-tile]\n"), "no section");
        assert!(!ini.lines().any(|line| line.starts_with("plugins = ") && line.contains("simple-tile")), "no plugin");
        assert_eq!(page.mode, Preset::Floating);
    }

    #[test]
    fn restore_defaults_writes_the_bases_binds_back() {
        let scratch = Scratch::new("keys-restore");
        let mut page = Page::new(Some(scratch.store()));
        for (id, key) in [("start", "a"), ("close", "q"), ("switch", "\t")] {
            page.capture(id);
            page.pressed(key, false, false, false, true).expect("a combo");
        }
        assert!(scratch.ini().contains("activate = <super> KEY_TAB\nactivate_backward = <super> <shift> KEY_TAB\n"));
        page.restore().expect("restore");
        assert!(stored(&scratch).binds.is_empty());
        let base = include_str!("../../zyme-session/wayfire.ini");
        assert_eq!(scratch.ini(), zyme_settings::wayfire::generate(base, &zyme_settings::Settings::default()));
    }

    #[test]
    fn the_window_captures_a_combo_and_shows_a_refusal() {
        let scratch = Scratch::new("keys-window");
        let app = opened();
        let held = Page::new(Some(scratch.store()));
        attach(&app, Rc::new(RefCell::new(held)));
        assert!(!app.get_tiled_offered(), "1.0: no MODE row ([466])");
        offer_tiled(&scratch);
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        assert!(app.get_tiled_offered());
        app.invoke_choose(area("keys"));
        assert_eq!(app.get_binds().row_count(), 46);
        assert_eq!(app.get_binds().row_data(0).map(|row| row.combo), Some("Super+Space".into()));
        assert!(!app.get_keys_changed(), "Restore defaults has nothing to do");

        app.invoke_keys_capture("start".into());
        assert_eq!(app.get_capturing(), "start");
        app.invoke_keys_pressed(" ".into(), false, true, false, true);
        assert_eq!(app.get_capturing(), "");
        assert_eq!(
            app.get_binds().row_data(0).map(|row| (row.combo, row.changed)),
            Some(("Super+Alt+Space".into(), true))
        );
        assert!(app.get_keys_changed());

        app.invoke_keys_capture("z".into());
        app.invoke_keys_pressed("e".into(), false, false, false, true);
        assert_eq!(app.get_keys_notice(), "Super+E is already Open Files.");
        assert_eq!(app.get_binds().row_data(13).map(|row| row.combo), Some("Super+Z".into()));

        // Snap right to Super+Left, which is Snap left's: refused and named.
        app.invoke_keys_capture("snap_right".into());
        app.invoke_keys_pressed("\u{F702}".into(), false, false, false, true);
        assert_eq!(app.get_keys_notice(), "Super+Left is already Snap left.");
        assert_eq!(app.get_binds().row_data(10).map(|row| row.combo), Some("Super+Right".into()));

        app.invoke_keys_placement("cascade".into());
        assert_eq!(app.get_placement(), "cascade");

        // The mode: Floating until chosen, Tiled loading simple-tile.
        assert_eq!(app.get_mode(), "floating");
        app.invoke_keys_mode("tiled".into());
        assert_eq!(app.get_mode(), "tiled");
        assert!(scratch.ini().lines().any(|line| line.starts_with("plugins = ") && line.ends_with(" simple-tile")));
        app.invoke_keys_restore();
        assert_eq!(app.get_mode(), "tiled", "Restore defaults is the binds'");
        assert_eq!(app.get_binds().row_data(0).map(|row| row.combo), Some("Super+Space".into()));
        assert!(!app.get_keys_changed());
        assert_eq!(app.get_placement(), "cascade", "Restore defaults is the binds'");
        fits_page(&app, "keys");
    }

    #[test]
    fn a_combo_clicked_and_typed_in_the_window_is_bound() {
        use i_slint_backend_testing::ElementHandle;
        use slint::platform::{Key, PointerEventButton, WindowEvent};

        let scratch = Scratch::new("keys-event");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(scratch.store()))));
        attach(&app, Rc::clone(&page));
        app.window().set_size(slint::LogicalSize::new(760.0, 520.0));
        app.show().expect("show");
        app.invoke_choose(area("keys"));

        // The binds are taller than the window: the page fills the
        // column under its padding and scrolls, as Input's does.
        let scroll = ElementHandle::find_by_element_id(&app, "App::keys-scroll").next().expect("the page");
        assert!((scroll.size().height - 472.0).abs() < 1.0, "the column's height less its padding");

        // A click on Terminal's combo waits for keys and takes the keyboard.
        let combo = ElementHandle::find_by_accessible_label(&app, "Super+T").next().expect("Terminal's combo");
        let (at, size) = (combo.absolute_position(), combo.size());
        let position = slint::LogicalPosition::new(at.x + size.width / 2.0, at.y + size.height / 2.0);
        let button = PointerEventButton::Left;
        app.window().dispatch_event(WindowEvent::PointerPressed { position, button });
        app.window().dispatch_event(WindowEvent::PointerReleased { position, button });
        assert_eq!(app.get_capturing(), "terminal");

        // Super, then Return with it held, as the keyboard sends them.
        let send = |event| app.window().dispatch_event(event);
        send(WindowEvent::KeyPressed { text: Key::Meta.into() });
        assert_eq!(app.get_capturing(), "terminal", "Super alone waits for the key");
        send(WindowEvent::KeyPressed { text: Key::Return.into() });
        send(WindowEvent::KeyReleased { text: Key::Return.into() });
        send(WindowEvent::KeyReleased { text: Key::Meta.into() });
        assert_eq!(app.get_capturing(), "");
        assert_eq!(stored(&scratch).binds.get("terminal").map(String::as_str), Some("<super> KEY_ENTER"));
        assert!(scratch.ini().contains("\nbinding_terminal = <super> KEY_ENTER\ncommand_terminal = zyme-terminal\n"));
        app.hide().expect("hide");
        fits_page(&app, "keys");
    }
}

#[cfg(target_os = "linux")]
mod pull {
    use std::cell::RefCell;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::path::PathBuf;
    use std::rc::Rc;
    use std::time::Duration;

    use zyme_settings::Store;
    use zyme_settings::pull::{DEFAULT, server_in};

    use super::*;
    use crate::pull_page::{Page, attach, count};

    /// A scratch folder for a `settings.json`, gone after.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(name: &str) -> Scratch {
            let dir = std::env::temp_dir().join(format!("zyme-settings-pull-{name}-{}", std::process::id()));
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

    /// A local HTTP folder answering every request with `status` and, for
    /// its listing, links to `files` (no `index.json`). Its address.
    fn serve(status: &'static str, files: &[&str]) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}/pictures/", listener.local_addr().expect("address"));
        let links: String = files.iter().map(|name| format!("<a href=\"{name}\">{name}</a>\n")).collect();
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let (status, body) =
                    if path == "/pictures/" { (status, links.clone()) } else { ("404 Not Found", String::new()) };
                let mut stream = &stream;
                let _ =
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        address
    }

    #[test]
    fn the_default_is_preloaded_and_a_server_is_saved_and_reset() {
        let scratch = Scratch::new("save");
        let store = scratch.store();
        std::fs::create_dir_all(store.file().parent().expect("dir")).expect("dir");
        std::fs::write(store.file(), br#"{"network": {"kept": true}}"#).expect("settings");
        let mut page = Page::new(Some(store.clone()));
        assert_eq!(page.server, DEFAULT);

        assert!(page.save(" http://127.0.0.1:8000/pics/ "));
        assert_eq!(server_in(Some(&store)), "http://127.0.0.1:8000/pics/");
        assert!(!page.save("http://127.0.0.1:8000/pics/"), "the same again writes nothing");
        assert_eq!(store.read().expect("read").get("network", "kept"), Some(&true.into()), "other areas kept");

        assert!(!page.save("ftp://elsewhere/"));
        assert_eq!(page.status, "A server address starts with http:// or https://.");
        assert_eq!(server_in(Some(&store)), "http://127.0.0.1:8000/pics/", "not saved");

        page.reset();
        assert_eq!(page.server, DEFAULT);
        assert_eq!(page.status, "Back to the default server.");
        assert_eq!(store.read().expect("read").get("pull", "server"), None, "the default saves as nothing");
        assert_eq!(server_in(Some(&store)), DEFAULT);

        page.save("http://127.0.0.1:8000/pics/");
        assert!(page.save(""), "an emptied field is the default");
        assert_eq!(server_in(Some(&store)), DEFAULT);
    }

    #[test]
    fn a_test_counts_the_pictures_or_says_why_not() {
        let server = serve("200 OK", &["a.jpg", "b.png", "notes.txt", "../c.jpg"]);
        assert_eq!(count(&server, Duration::from_secs(5)), Ok(2));
        assert_eq!(count(&serve("200 OK", &[]), Duration::from_secs(5)), Ok(0));
        assert_eq!(
            count(&serve("404 Not Found", &[]), Duration::from_secs(5)),
            Err("Couldn't read the server: nothing is at that address (404).".to_owned())
        );
        assert_eq!(
            count("http://127.0.0.1:9/", Duration::from_secs(5)),
            Err("Couldn't read the server: the server refused the connection.".to_owned())
        );

        let mut page = Page::new(None);
        assert_eq!(page.test("nonsense"), None);
        assert_eq!(page.status, "A server address starts with http:// or https://.");
        assert_eq!(page.test(&server).as_deref(), Some(server.as_str()));
        assert_eq!(page.test(&server), None, "one test at a time");
        page.tested(Ok(2));
        assert_eq!(page.status, "Found 2 pictures.");
        page.test(&server);
        page.tested(Ok(0));
        assert_eq!(page.status, "Reached the server, but it lists no pictures.");
    }

    /// A local sharded server: its `pool.json` and nothing else, so a shard
    /// read would 404. Its address, and every path asked of it.
    fn serve_pool(pool: &'static str) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let address = format!("http://{}/pictures/", listener.local_addr().expect("address"));
        let asked = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log = std::sync::Arc::clone(&asked);
        std::thread::spawn(move || {
            for stream in listener.incoming().filter_map(Result::ok) {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                let _ = reader.read_line(&mut line);
                let path = line.split_whitespace().nth(1).unwrap_or("/").to_owned();
                while reader.read_line(&mut line).is_ok_and(|n| n > 2) {
                    line.clear();
                }
                let (status, body) =
                    if path == "/pictures/pool.json" { ("200 OK", pool) } else { ("404 Not Found", "") };
                if let Ok(mut log) = log.lock() {
                    log.push(path);
                }
                let mut stream = &stream;
                let _ =
                    write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = stream.write_all(body.as_bytes());
            }
        });
        (address, asked)
    }

    #[test]
    fn a_sharded_server_is_counted_from_its_pool_alone() {
        let (server, asked) = serve_pool(r#"{"v": 1, "count": 398389, "shards": ["00", "01", "ff"]}"#);
        assert_eq!(count(&server, Duration::from_secs(5)), Ok(398389));
        assert_eq!(*asked.lock().expect("log"), ["/pictures/pool.json"], "no shard read");
        let mut page = Page::new(None);
        page.test(&server);
        page.tested(count(&server, Duration::from_secs(5)));
        assert_eq!(page.status, "Found 398389 pictures.");
    }

    #[test]
    fn the_window_saves_resets_and_says_what_a_test_found() {
        let scratch = Scratch::new("window");
        let store = scratch.store();
        let app = opened();
        let page = Rc::new(RefCell::new(Page::new(Some(store.clone()))));
        attach(&app, Rc::clone(&page));
        assert_eq!(app.get_pull_server(), DEFAULT, "the default preloaded");

        let server = serve("200 OK", &["a.jpg", "b.jpg", "c.webp"]);
        app.invoke_pull_server_accepted(server.as_str().into());
        assert_eq!(app.get_pull_server(), server.as_str());
        assert_eq!(server_in(Some(&store)), server, "what Files' next pull reads");

        app.invoke_pull_server_test(server.as_str().into());
        assert!(app.get_pull_testing());
        assert_eq!(app.get_pull_status(), "Testing…");
        // The thread's answer, as it lands on the UI thread (no event loop
        // runs here; `count` itself is tested above).
        app.invoke_pull_tested(3, "".into());
        assert!(!app.get_pull_testing());
        assert_eq!(app.get_pull_status(), "Found 3 pictures.");
        app.invoke_pull_server_test(server.as_str().into());
        app.invoke_pull_tested(-1, "Couldn't read the server: no server has that name.".into());
        assert_eq!(app.get_pull_status(), "Couldn't read the server: no server has that name.");

        app.invoke_pull_server_reset();
        assert_eq!(app.get_pull_server(), DEFAULT);
        assert_eq!(server_in(Some(&store)), DEFAULT);
        fits_page(&app, "network");
    }

    /// A server address longer than any field at the default size.
    const LONG: &str = "https://a-much-longer-server-name.example.org:8443/favorites/of-the-whole-class/2026/";

    /// The Network page open in a window of `width` by 460, as a person
    /// sees it, with the Pull server field and its text.
    #[cfg(target_os = "linux")]
    struct Shown {
        app: App,
    }

    #[cfg(target_os = "linux")]
    impl Shown {
        fn new(width: f32, look: zyme_app::look::Look) -> Shown {
            let app = opened();
            zyme_app::look::show(&app, look);
            let page = Rc::new(RefCell::new(Page::new(None)));
            attach(&app, page);
            app.window().set_size(slint::LogicalSize::new(width, 460.0));
            app.show().expect("show");
            let index = AREAS.iter().position(|(id, _)| *id == "network").expect("Linux has Network");
            app.invoke_choose(i32::try_from(index).expect("few areas"));
            Shown { app }
        }

        fn field(&self) -> i_slint_backend_testing::ElementHandle {
            i_slint_backend_testing::ElementHandle::find_by_accessible_label(&self.app, "Pull server")
                .next()
                .expect("the field")
        }

        /// The text inside the field: the one `ZField` input that starts
        /// within the field's height.
        fn text(&self) -> i_slint_backend_testing::ElementHandle {
            let field = self.field();
            let top = field.absolute_position().y;
            i_slint_backend_testing::ElementHandle::find_by_element_id(&self.app, "ZField::input")
                .find(|input| (input.absolute_position().y - top).abs() < 1.0)
                .expect("the field's text")
        }

        /// How far `ZField`'s text sits in from each side of the field:
        /// none under Original, its `pad` inside the channel under Tight
        /// bevel ([336]).
        fn pad(&self) -> f32 {
            if zyme_app::look::shown(&self.app).bevel() { 6.0 } else { 0.0 }
        }

        /// Where the text starts against the left edge of the room it has
        /// in the field (`pad` in from each side): 0 while its start shows,
        /// below 0 once scrolled.
        fn scrolled(&self) -> f32 {
            self.text().absolute_position().x - self.field().absolute_position().x - self.pad()
        }

        /// How far the text's end is from the right edge of that room: at
        /// or under 0 when the end shows.
        fn end_past(&self) -> f32 {
            let (text, field) = (self.text(), self.field());
            text.absolute_position().x + text.size().width - field.absolute_position().x - field.size().width
                + self.pad()
        }

        fn centre(&self) -> slint::LogicalPosition {
            let field = self.field();
            slint::LogicalPosition::new(
                field.absolute_position().x + field.size().width / 2.0,
                field.absolute_position().y + field.size().height / 2.0,
            )
        }

        fn send(&self, event: slint::platform::WindowEvent) {
            self.app.window().dispatch_event(event);
        }

        fn key(&self, key: slint::platform::Key) {
            self.send(slint::platform::WindowEvent::KeyPressed { text: key.into() });
            self.send(slint::platform::WindowEvent::KeyReleased { text: key.into() });
        }

        /// Puts `server` in the field, as when Rust has saved it: the
        /// field follows on the next event.
        fn put(&self, server: &str) {
            self.app.set_pull_server(server.into());
            self.send(slint::platform::WindowEvent::PointerMoved { position: self.away() });
        }

        /// Somewhere off the field, over the page's heading.
        fn away(&self) -> slint::LogicalPosition {
            slint::LogicalPosition::new(self.centre().x, 30.0)
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_field_takes_the_column_and_the_default_shows_whole() {
        the_field_takes_the_column_and_the_default_shows_whole_in(zyme_app::look::Look::Original);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_field_takes_the_column_and_the_default_shows_whole_in_tight_bevel() {
        the_field_takes_the_column_and_the_default_shows_whole_in(zyme_app::look::Look::TightBevel);
    }

    #[cfg(target_os = "linux")]
    fn the_field_takes_the_column_and_the_default_shows_whole_in(look: zyme_app::look::Look) {
        let shown = Shown::new(760.0, look);
        let field = shown.field();
        let heading = i_slint_backend_testing::ElementHandle::find_by_accessible_label(&shown.app, "PULL SERVER")
            .next()
            .expect("the heading");
        // The column: the window less the 200px sidebar, its hairline and
        // 24px of padding each side. Until [239] the field was 280px wide,
        // after a 120px label.
        assert!((field.absolute_position().x - heading.absolute_position().x).abs() < 1.0, "under the heading");
        assert!((field.absolute_position().x - 225.0).abs() < 1.0, "from the column's left edge");
        assert!((field.size().width - (760.0 - 201.0 - 48.0)).abs() < 1.0, "the column's whole width");
        assert_eq!(shown.app.get_pull_server(), DEFAULT);
        assert!(shown.scrolled().abs() < 0.5, "the start shows");
        assert!(shown.end_past() <= 0.0, "and so does the end: the default shows whole");

        // A longer one overflows, so the measure above measured something.
        shown.put(LONG);
        assert!(shown.end_past() > 0.0, "the long address runs past the field");

        // A wider window widens the field.
        shown.app.window().set_size(slint::LogicalSize::new(1000.0, 460.0));
        assert!((shown.field().size().width - (1000.0 - 201.0 - 48.0)).abs() < 1.0, "it follows the window");

        // The buttons stay in reach at the smallest size, under the field.
        shown.app.window().set_size(slint::LogicalSize::new(520.0, 320.0));
        let field = shown.field();
        assert!((field.size().width - (520.0 - 201.0 - 48.0)).abs() < 1.0);
        for label in ["Reset", "Test"] {
            let button = i_slint_backend_testing::ElementHandle::find_by_accessible_label(&shown.app, label)
                .next()
                .expect(label);
            let (at, size) = (button.absolute_position(), button.size());
            assert!(at.x >= field.absolute_position().x && at.x + size.width <= 520.0 - 24.0, "{label} in the column");
            assert!(
                at.y >= field.absolute_position().y + field.size().height && at.y + size.height <= 320.0,
                "{label} under the field, in the window"
            );
        }
        shown.app.hide().expect("hide");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_long_address_is_reached_end_to_end_with_the_keys_and_shown_on_hover() {
        a_long_address_is_reached_end_to_end_with_the_keys_and_shown_on_hover_in(zyme_app::look::Look::Original);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_long_address_is_reached_end_to_end_with_the_keys_and_shown_on_hover_in_tight_bevel() {
        a_long_address_is_reached_end_to_end_with_the_keys_and_shown_on_hover_in(zyme_app::look::Look::TightBevel);
    }

    #[cfg(target_os = "linux")]
    fn a_long_address_is_reached_end_to_end_with_the_keys_and_shown_on_hover_in(look: zyme_app::look::Look) {
        use slint::platform::{Key, PointerEventButton, WindowEvent};
        let shown = Shown::new(760.0, look);
        shown.put(LONG);
        let (centre, away) = (shown.centre(), shown.away());

        // Hovering the field shows the whole address in a tip under it,
        // inside the window; moving off takes it away.
        shown.send(WindowEvent::PointerMoved { position: centre });
        assert_eq!(shown.app.get_pull_tip(), LONG, "the whole address while hovered");
        let tip = i_slint_backend_testing::ElementHandle::find_by_element_id(&shown.app, "App::pull-tip-text")
            .next()
            .expect("the tip");
        let field = shown.field();
        assert!(tip.absolute_position().y >= field.absolute_position().y + field.size().height, "under the field");
        assert!(tip.absolute_position().x + tip.size().width <= 760.0, "inside the window");
        shown.send(WindowEvent::PointerMoved { position: away });
        assert_eq!(shown.app.get_pull_tip(), "", "gone once the pointer leaves");

        // Clicked into, the caret's keys reach both ends.
        shown.send(WindowEvent::PointerPressed { position: centre, button: PointerEventButton::Left });
        shown.send(WindowEvent::PointerReleased { position: centre, button: PointerEventButton::Left });
        shown.key(Key::Home);
        assert!(shown.scrolled().abs() < 0.5, "Home: the start shows");
        for _ in 0..LONG.len() {
            shown.key(Key::RightArrow);
        }
        assert!(shown.scrolled() < 0.0, "walked right, the text scrolled");
        assert!(shown.end_past() <= 0.5, "and its end shows");
        shown.key(Key::Home);
        assert!(shown.scrolled().abs() < 0.5, "Home again: the start");
        shown.key(Key::End);
        assert!(shown.scrolled() < 0.0 && shown.end_past() <= 0.5, "End: the end");
        assert_eq!(shown.app.get_pull_server(), LONG, "nothing saved by the keys");

        // An address that fits shows no tip.
        shown.put(DEFAULT);
        shown.send(WindowEvent::PointerMoved { position: centre });
        assert_eq!(shown.app.get_pull_tip(), "", "the default fits");
        shown.app.hide().expect("hide");
    }
}

#[cfg(target_os = "linux")]
mod gallery {
    use std::cell::RefCell;
    use std::rc::Rc;

    use zyme_settings::gallery::{AREA, Level, Quality, quality};

    use super::*;
    use crate::gallery_page::{Page, Picked, attach};

    #[test]
    fn auto_is_chosen_until_a_level_is_and_each_click_is_saved() {
        let scratch = Scratch::new("gallery-save");
        let store = scratch.store();
        std::fs::create_dir_all(store.file().parent().expect("dir")).expect("dir");
        std::fs::write(store.file(), br#"{"network": {"kept": true}}"#).expect("settings");
        let mut page = Page::with(Some(store.clone()), None, None);
        assert_eq!(page.quality, Quality::Auto, "nothing saved");

        page.choose("low");
        assert_eq!(page.quality, Quality::Low);
        assert_eq!(store.read().expect("read").get(AREA, "quality"), Some(&"low".into()));
        assert_eq!(Page::new(Some(store.clone())).quality, Quality::Low, "read back when Settings opens again");
        assert_eq!(store.read().expect("read").get("network", "kept"), Some(&true.into()), "other areas kept");

        page.choose("ultra");
        assert_eq!(page.quality, Quality::Low, "not a level: nothing changes");
        page.choose("medium");
        page.choose("high");
        assert_eq!(quality(&store.read().expect("read")), Quality::High);

        page.choose("auto");
        assert_eq!(page.quality, Quality::Auto);
        assert!(!store.read().expect("read").areas().contains_key(AREA), "Auto saves as nothing");
        assert_eq!(page.status, "");
    }

    /// A scratch home with `Zyme/` in it and an `io.json` beside, as a
    /// session has.
    fn homed(scratch: &Scratch) -> (zyme_io::Config, std::path::PathBuf) {
        let home = scratch.0.join("home");
        std::fs::create_dir_all(home.join("Zyme")).expect("home");
        (zyme_io::Config::at(scratch.0.join("config/zyme/io.json"), home.join("Zyme")), home)
    }

    fn input_of(config: &zyme_io::Config) -> Option<std::path::PathBuf> {
        config.read().expect("io.json").get("gallery").and_then(|folders| folders.input.clone())
    }

    #[test]
    fn a_folder_typed_is_written_as_gallerys_input() {
        let scratch = Scratch::new("gallery-folder");
        let (config, home) = homed(&scratch);
        std::fs::create_dir_all(home.join("Pictures/trip")).expect("folder");
        config
            .change(|entries| {
                entries.insert("gallery".into(), zyme_io::Folders { input: Some(home.join("Zyme")), output: None });
                entries.insert(
                    "z".into(),
                    zyme_io::Folders { input: Some(home.join("Zyme")), output: Some(home.join("Z")) },
                );
            })
            .expect("seed");
        let mut page = Page::with(None, Some(config.clone()), Some(home.clone()));
        assert_eq!(page.folder, home.join("Zyme").display().to_string(), "shows what io.json has");

        assert!(page.set_folder("~/Pictures/trip/"), "~ read, a trailing slash dropped");
        assert_eq!(input_of(&config), Some(home.join("Pictures/trip")));
        assert_eq!(page.folder, home.join("Pictures/trip").display().to_string());
        assert!(page.folder_status.starts_with("Gallery draws from"));
        let entries = config.read().expect("io.json");
        assert_eq!(entries["gallery"].output, None, "its output stays unlinked");
        assert_eq!(entries["z"].input, Some(home.join("Zyme")), "other apps' entries kept");

        assert!(!page.set_folder(&home.join("Pictures/trip").display().to_string()), "the same: no write");
        assert_eq!(page.folder_status, "");

        let other = scratch.0.join("elsewhere");
        std::fs::create_dir_all(&other).expect("folder");
        assert!(page.set_folder(&other.display().to_string()), "an absolute path");
        assert_eq!(input_of(&config), Some(other));
    }

    #[test]
    fn a_path_that_is_not_a_readable_folder_is_refused_and_nothing_is_written() {
        let scratch = Scratch::new("gallery-folder-refused");
        let (config, home) = homed(&scratch);
        std::fs::write(home.join("a-file.png"), b"x").expect("file");
        let mut page = Page::with(None, Some(config.clone()), Some(home.clone()));
        assert!(!config.file().exists(), "nothing written yet");
        for text in ["~/nowhere", "~/a-file.png", "pictures", "../up"] {
            assert!(!page.set_folder(text), "{text}");
            assert_ne!(page.folder_status, "", "{text} is said");
            assert!(!config.file().exists(), "{text}: no io.json written");
        }
        assert!(page.folder_status.contains("whole path"));
        assert!(!page.set_folder("~/a-file.png"));
        assert!(page.folder_status.contains("isn't a folder Gallery can read"));

        // A linked input stays as it was through a refusal.
        assert!(page.set_folder("~/Zyme"));
        let before = std::fs::read(config.file()).expect("io.json");
        assert!(!page.set_folder("~/nowhere"));
        assert_eq!(std::fs::read(config.file()).expect("io.json"), before);
        assert_eq!(input_of(&config), Some(home.join("Zyme")));
    }

    #[test]
    fn no_home_means_no_tilde_and_an_unlinked_input_is_empty() {
        let scratch = Scratch::new("gallery-folder-unlinked");
        let (config, home) = homed(&scratch);
        let mut page = Page::with(None, Some(config.clone()), None);
        assert_eq!(page.folder, "", "no io.json: nothing to show");
        assert!(!page.set_folder("~/Zyme"));
        assert!(page.folder_status.contains("home folder"));

        let mut page = Page::with(None, Some(config.clone()), Some(home.clone()));
        assert!(page.set_folder("~"), "~ alone is the home");
        assert_eq!(input_of(&config), Some(home.clone()));
        assert!(page.set_folder(""), "empty unlinks");
        assert_eq!(input_of(&config), None);
        assert_eq!(page.folder, "");
        assert!(page.folder_status.contains("unlinked"));
        assert!(config.read().expect("io.json").contains_key("gallery"), "the entry stays, unlinked");
        assert!(!page.set_folder(""), "already unlinked: no write");
        assert_eq!(Page::with(None, Some(config), Some(home)).folder, "", "an unlinked input shows empty");
        assert!(!Page::with(None, None, None).set_folder("/tmp"), "no config folder is said, not a panic");
    }

    #[test]
    fn the_folder_field_applies_in_the_window() {
        let scratch = Scratch::new("gallery-folder-window");
        let (config, home) = homed(&scratch);
        std::fs::create_dir_all(home.join("Pictures")).expect("folder");
        let app = opened();
        let page = Page::with(Some(scratch.store()), Some(config.clone()), Some(home.clone()));
        attach(&app, Rc::new(RefCell::new(page)));
        app.invoke_choose(area("gallery"));
        assert_eq!(app.get_gallery_folder(), "");

        app.invoke_gallery_folder_accepted("~/Pictures".into());
        assert_eq!(app.get_gallery_folder(), home.join("Pictures").display().to_string());
        assert_eq!(input_of(&config), Some(home.join("Pictures")));
        assert!(app.get_gallery_folder_status().starts_with("Gallery draws from"));

        app.invoke_gallery_folder_accepted("~/missing".into());
        assert!(app.get_gallery_folder_status().contains("nothing was changed"));
        assert_eq!(app.get_gallery_folder(), home.join("Pictures").display().to_string(), "the saved one still shows");
        assert_eq!(input_of(&config), Some(home.join("Pictures")));
        fits_page(&app, "gallery");
    }

    #[test]
    fn the_page_says_what_auto_picks_here() {
        let mut page = Page::new(None);
        assert_eq!(page.auto_line(), "Auto: looking at this computer's graphics…");
        page.picked = Some(Some(Picked { level: Level::Medium, adapter: "Intel(R) Iris(R) Plus Graphics".to_owned() }));
        assert_eq!(page.auto_line(), "Auto picks Medium on this computer (Intel(R) Iris(R) Plus Graphics).");
        page.picked = Some(None);
        assert_eq!(page.auto_line(), "Auto: no graphics adapter was found, so Gallery decides when it opens.");
    }

    #[test]
    fn a_level_clicked_in_the_window_is_lit_and_stored() {
        let scratch = Scratch::new("gallery-window");
        let store = scratch.store();
        let app = opened();
        attach(&app, Rc::new(RefCell::new(Page::new(Some(store.clone())))));
        app.invoke_choose(area("gallery"));
        assert_eq!(app.get_gallery_quality(), "auto");
        assert_eq!(app.get_gallery_auto(), "Auto: looking at this computer's graphics…");

        app.invoke_gallery_quality_chosen("low".into());
        assert_eq!(app.get_gallery_quality(), "low");
        assert_eq!(quality(&store.read().expect("read")), Quality::Low);

        // What the thread that asked the adapter hands back.
        app.invoke_gallery_probed("High".into(), "NVIDIA GeForce RTX 3090 Ti".into());
        assert_eq!(app.get_gallery_auto(), "Auto picks High on this computer (NVIDIA GeForce RTX 3090 Ti).");
        app.invoke_gallery_probed("".into(), "".into());
        assert_eq!(app.get_gallery_auto(), "Auto: no graphics adapter was found, so Gallery decides when it opens.");

        app.invoke_gallery_quality_chosen("auto".into());
        assert_eq!(app.get_gallery_quality(), "auto");
        assert_eq!(quality(&store.read().expect("read")), Quality::Auto);
        fits_page(&app, "gallery");
    }
}

/// The Updates page ([464]) over a stand-in for `zyme-update`: a script in a
/// scratch folder under `target/`, which also answers for dpkg-query and
/// the restart. The real `zyme-update`, sudo, apt and systemctl are never
/// run.
#[cfg(target_os = "linux")]
mod updates {
    use std::cell::RefCell;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;
    use std::rc::Rc;

    use slint::Model;

    use super::*;
    use crate::update::{Event, Failure, Plan, Updater, human_size, parse_check, parse_event, plain};
    use crate::update_page::{Busy, Job, Outcome, Page, Sink, attach, run, show};

    /// Two updates waiting: the shell (which needs a restart) and tzdata.
    const TWO: &str = r#"{"changes":[{"package":"zyme-shell","action":"upgrade","installed":"0.30.0","new":"0.31.0","size":1200000},{"package":"tzdata","action":"upgrade","installed":"2025a-1","new":"2025b-0+deb13u1","size":260000}],"download":1460000,"status":"updates"}"#;

    /// `apply --json` as zyme-update writes it, shortened from the
    /// container run recorded in `zyme-update`'s `status.rs`.
    const APPLIED: &str = r#"{"event":"log","line":"Reading package lists..."}
{"event":"progress","stage":"download","percent":0.0,"message":"Retrieving file 1 of 2"}
{"event":"log","line":"Get:1 file:/repo ./ zyme-shell 0.31.0 [1200 kB]"}
{"event":"progress","stage":"download","percent":100.0,"message":"Retrieving file 2 of 2"}
{"event":"progress","stage":"install","percent":20.0,"package":"zyme-shell","message":"Unpacking zyme-shell (amd64)"}
{"event":"progress","stage":"install","percent":80.0,"package":"tzdata","message":"Installed tzdata (all)"}
{"event":"done","ok":true,"code":0}"#;

    const SCRIPT: &str = r#"#!/bin/sh
d="@DIR@"
echo "$*" >> "$d/calls"
if [ -e "$d/sudo" ]; then echo "sudo: a password is required" >&2; exit 1; fi
case "$1" in
  -W) if [ -e "$d/applied" ]; then printf '0.40.0'; else printf '0.39.0'; fi ;;
  restart) ;;
  check)
    if [ -e "$d/check" ]; then cat "$d/check"; exit 1; fi
    if [ -e "$d/applied" ]; then echo '{"changes":[],"download":0,"status":"none"}'; exit 0; fi
    cat "$d/two"; exit 10 ;;
  apply)
    if [ -e "$d/apply" ]; then cat "$d/apply"; echo '{"event":"done","ok":false,"code":100}'; exit 1; fi
    cat "$d/applied.json"; touch "$d/applied" ;;
  *) echo "zyme-update: unknown $1" >&2; exit 2 ;;
esac
"#;

    /// The stand-in, in a folder of its own under `target/`, gone after.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str) -> Fake {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../target/scratch-tests")
                .join(format!("zyme-settings-updates-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).expect("scratch");
            std::fs::write(dir.join("two"), format!("{TWO}\n")).expect("two");
            std::fs::write(dir.join("applied.json"), format!("{APPLIED}\n")).expect("applied");
            let program = dir.join("zyme-update");
            std::fs::write(&program, SCRIPT.replace("@DIR@", &dir.display().to_string())).expect("script");
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("chmod");
            Fake(dir)
        }

        fn updater(&self) -> Updater {
            Updater::at(self.0.join("zyme-update"))
        }

        fn calls(&self) -> Vec<String> {
            std::fs::read_to_string(self.0.join("calls")).unwrap_or_default().lines().map(str::to_owned).collect()
        }

        /// `check` fails with zyme-update's message (apt's lines).
        fn check_fails(&self, message: &str) {
            let line = serde_json::json!({"status": "error", "message": message});
            std::fs::write(self.0.join("check"), format!("{line}\n")).expect("check");
        }

        /// `apply` fails, apt saying `line`.
        fn apply_fails(&self, line: &str) {
            let line = serde_json::json!({"event": "log", "line": line});
            std::fs::write(self.0.join("apply"), format!("{line}\n")).expect("apply");
        }

        fn sudo_refuses(&self) {
            std::fs::write(self.0.join("sudo"), "").expect("sudo");
        }

        fn run(&self, page: &mut Page, job: Job) {
            run(&self.updater(), job, &mut |outcome| page.apply(outcome));
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn checks_json_reads_as_a_plan_or_its_message() {
        let plan = parse_check(TWO).expect("an object").expect("a plan");
        assert_eq!(plan.changes.len(), 2);
        assert_eq!(plan.download, 1_460_000);
        assert_eq!(plan.changes[1].versions(), "2025a-1 → 2025b-0+deb13u1");
        let none = parse_check(r#"{"changes":[],"download":0,"status":"none"}"#).expect("an object");
        assert_eq!(none, Ok(Plan::default()));
        assert_eq!(
            parse_check("Refreshing…\n{\"status\":\"error\",\"message\":\"E: x\"}\n"),
            Some(Err("E: x".to_owned()))
        );
        assert_eq!(parse_check("sudo: a password is required"), None);
        let install = parse_check(
            r#"{"status":"updates","changes":[{"package":"libnew1","action":"install","installed":null,"new":"2.0","size":0},{"package":"old","action":"remove","installed":"3.1","new":null,"size":0}],"download":0}"#,
        )
        .expect("an object")
        .expect("a plan");
        let versions: Vec<String> = install.changes.iter().map(|change| change.versions()).collect();
        assert_eq!(versions, ["new, 2.0", "3.1, removed"]);
    }

    #[test]
    fn applys_lines_read_as_events() {
        let events: Vec<Event> = APPLIED.lines().filter_map(parse_event).collect();
        assert_eq!(events.len(), 7);
        assert_eq!(events[0], Event::Log("Reading package lists...".to_owned()));
        assert_eq!(
            events[4],
            Event::Progress {
                stage: "install".to_owned(),
                percent: 20.0,
                message: "Unpacking zyme-shell (amd64)".to_owned()
            }
        );
        assert_eq!(events[6], Event::Done { ok: true });
        assert_eq!(parse_event("  "), None);
        assert_eq!(parse_event("not json"), Some(Event::Log("not json".to_owned())));
        assert_eq!(
            parse_event(r#"{"event":"error","package":"x","message":"trying to overwrite"}"#),
            Some(Event::Error { message: "trying to overwrite".to_owned() })
        );
    }

    /// Each failure the issue names, from the lines apt (trixie's 3.0) and
    /// sudo write for it, in plain words.
    #[test]
    fn each_failure_is_said_plainly() {
        let cases = [
            (
                "apt-get couldn't refresh the package lists:\nW: Failed to fetch http://deb.debian.org/debian/dists/trixie/InRelease  Temporary failure resolving 'deb.debian.org'\nE: Some index files failed to download. They have been ignored, or old ones used instead.",
                "This computer isn't online. Connect in Settings ▸ Network, then check again.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nW: Failed to fetch https://stewratt.github.io/ZymeOS/apt/dists/release/InRelease  Could not connect to stewratt.github.io:443 (185.199.108.153), connection timed out\nE: Some index files failed to download.",
                "The update server can't be reached. It may be down for a while; try again later.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: Failed to fetch https://stewratt.github.io/ZymeOS/apt/dists/release/InRelease  404  Not Found",
                "The update server can't be reached. It may be down for a while; try again later.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nW: GPG error: https://stewratt.github.io/ZymeOS/apt release InRelease: The following signatures couldn't be verified because the public key is not available: NO_PUBKEY 0123456789ABCDEF\nE: The repository 'https://stewratt.github.io/ZymeOS/apt release InRelease' is not signed.",
                "The repository isn't trusted: what it sent doesn't match its signature. Nothing was changed.",
            ),
            (
                "E: Failed to fetch file:/repo/zhello_1.1_all.deb  Hash Sum mismatch",
                "The repository isn't trusted: what it sent doesn't match its signature. Nothing was changed.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: Release file for http://deb.debian.org/debian/dists/trixie/InRelease is not valid yet (invalid for another 3d 2h). Updates for this repository will not be applied.",
                "This computer's clock looks wrong, so the repository's signature can't be checked. Check Settings ▸ Date & Time.",
            ),
            (
                "E: Could not get lock /var/lib/dpkg/lock-frontend. It is held by process 4242 (apt-get)\nE: Unable to acquire the dpkg frontend lock (/var/lib/dpkg/lock-frontend), is another process using it?",
                "Another program is installing or updating software. Try again when it has finished.",
            ),
            (
                "E: You don't have enough free space in /var/cache/apt/archives/.",
                "The disk is full: there's no room for the updates. Free some space and try again.",
            ),
            (
                "dpkg: error processing archive /var/cache/apt/archives/zyme-z_0.9.0_amd64.deb (--unpack):\n cannot copy extracted data for './usr/bin/zyme-z' to '/usr/bin/zyme-z.dpkg-new': failed to write (No space left on device)",
                "The disk is full: there's no room for the updates. Free some space and try again.",
            ),
            (
                "E: dpkg was interrupted, you must manually run 'dpkg --configure -a' to correct the problem.",
                "An earlier update was stopped half way. Run sudo dpkg --configure -a in Terminal, then check again.",
            ),
            ("sudo: a password is required", "This account isn't allowed to update Zyme OS: sudo refused."),
            (
                "sudo: /usr/sbin/zyme-update: command not found",
                "zyme-update isn't installed, so Settings can't update Zyme OS.",
            ),
            ("E: Something new went wrong.", "The update didn't finish."),
        ];
        for (said, words) in cases {
            assert_eq!(plain(said), words, "for {said:?}");
        }
    }

    #[test]
    fn a_restart_is_needed_for_the_kernel_the_session_and_the_shell() {
        let plan = |packages: &[(&str, &str)]| Plan {
            changes: packages
                .iter()
                .map(|(package, action)| crate::update::Change {
                    package: (*package).to_owned(),
                    action: (*action).to_owned(),
                    installed: Some("1".to_owned()),
                    new: Some("2".to_owned()),
                    size: 0,
                })
                .collect(),
            download: 0,
        };
        assert!(plan(&[("tzdata", "upgrade"), ("zyme-z", "upgrade")]).needs_restart().is_empty());
        assert_eq!(plan(&[("zyme-shell", "upgrade")]).needs_restart(), ["the shell"]);
        assert_eq!(
            plan(&[
                ("wayfire:amd64", "upgrade"),
                ("linux-image-6.12.48+deb13-amd64", "install"),
                ("zyme-shell", "upgrade")
            ])
            .needs_restart(),
            ["the kernel", "the session", "the shell"]
        );
        assert!(plan(&[("linux-image-6.1.0-9-amd64", "remove")]).needs_restart().is_empty(), "an old kernel removed");
        assert_eq!(human_size(999), "999 B");
        assert_eq!(human_size(1_460_000), "1.5 MB");
    }

    /// Done when: with the stand-in reporting two updates the page lists
    /// them, and Update now runs to "up to date".
    #[test]
    fn two_updates_are_listed_and_update_now_runs_to_up_to_date() {
        let fake = Fake::new("two");
        let mut page = Page::default();
        assert_eq!(page.headline(), "Nothing checked yet. Zyme OS looks for updates only when you ask.");
        let opened = page.open().expect("the version");
        assert_eq!(opened, Job::Version);
        assert_eq!(page.open(), None, "once");
        fake.run(&mut page, opened);
        assert_eq!(page.version, "0.39.0");
        assert_eq!(fake.calls(), ["-W -f ${Version} zyme-desktop"], "opening the page checks nothing");
        assert_eq!(page.update(), None, "nothing checked: nothing to update");

        let check = page.check().expect("a check");
        assert_eq!(page.headline(), "Checking for updates…");
        assert_eq!(page.check(), None, "one at a time");
        fake.run(&mut page, check);
        assert_eq!(page.busy, None);
        assert_eq!(page.headline(), "2 updates waiting, 1.5 MB to download.");
        let rows: Vec<(String, String, String)> =
            page.rows().into_iter().map(|row| (row.package.into(), row.versions.into(), row.size.into())).collect();
        assert_eq!(
            rows,
            [
                ("zyme-shell".to_owned(), "0.30.0 → 0.31.0".to_owned(), "1.2 MB".to_owned()),
                ("tzdata".to_owned(), "2025a-1 → 2025b-0+deb13u1".to_owned(), "260.0 kB".to_owned()),
            ]
        );
        assert!(page.can_update());
        assert!(page.restart_words().is_empty(), "nothing replaced yet");

        let update = page.update().expect("an update");
        assert_eq!(page.busy, Some(Busy::Updating));
        assert_eq!(page.headline(), "Checking for updates first…");
        assert!(!page.can_update());
        let mut seen = Vec::new();
        run(&fake.updater(), update, &mut |outcome| {
            page.apply(outcome);
            seen.push(page.headline());
        });
        assert!(seen.contains(&"Downloading: Retrieving file 1 of 2".to_owned()), "progress as it comes: {seen:?}");
        assert!(seen.contains(&"Installing: Unpacking zyme-shell (amd64)".to_owned()));
        assert_eq!(page.headline(), "Zyme OS is up to date.");
        assert!(page.rows().is_empty());
        assert_eq!(page.failure, None);
        assert_eq!(page.version, "0.40.0", "read again after");
        assert_eq!(page.log.back().map(String::as_str), Some("Get:1 file:/repo ./ zyme-shell 0.31.0 [1200 kB]"));
        assert_eq!(page.restart_words(), "Restart to finish: the update replaced the shell.");
        assert_eq!(
            fake.calls()[1..],
            ["check --json", "check --json", "apply --json", "check --json", "-W -f ${Version} zyme-desktop"],
            "a check just before apply, and one after"
        );

        // The restart is asked twice, then run.
        assert_eq!(page.restart_now(), None, "not before it's asked");
        page.ask_restart();
        assert!(page.confirming_restart);
        page.not_yet();
        assert!(!page.confirming_restart);
        page.ask_restart();
        let restart = page.restart_now().expect("a restart");
        fake.run(&mut page, restart);
        assert_eq!(fake.calls().last().map(String::as_str), Some("restart"));
    }

    /// With the stand-in failing, each failure's words show, and nothing
    /// is offered to update.
    #[test]
    fn a_failing_check_says_why() {
        let fake = Fake::new("fail");
        for (said, words) in [
            (
                "apt-get couldn't refresh the package lists:\nE: Failed to fetch http://deb.debian.org/debian/dists/trixie/InRelease  Temporary failure resolving 'deb.debian.org'",
                "This computer isn't online. Connect in Settings ▸ Network, then check again.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: Failed to fetch https://stewratt.github.io/ZymeOS/apt/dists/release/InRelease  Could not connect to stewratt.github.io:443",
                "The update server can't be reached. It may be down for a while; try again later.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: The repository 'https://stewratt.github.io/ZymeOS/apt release InRelease' is not signed.",
                "The repository isn't trusted: what it sent doesn't match its signature. Nothing was changed.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: Could not get lock /var/lib/apt/lists/lock. It is held by process 4242 (apt-get)",
                "Another program is installing or updating software. Try again when it has finished.",
            ),
            (
                "apt-get couldn't refresh the package lists:\nE: Write error - write (28: No space left on device)",
                "The disk is full: there's no room for the updates. Free some space and try again.",
            ),
        ] {
            fake.check_fails(said);
            let mut page = Page::default();
            let check = page.check().expect("a check");
            fake.run(&mut page, check);
            let failure = page.failure.clone().expect("a failure");
            assert_eq!(failure.words, words);
            assert_eq!(failure.detail, said, "apt's own lines under the words");
            assert_eq!(page.plan, None);
            assert_eq!(page.headline(), "", "the words say it");
            assert!(!page.can_update());
        }
    }

    #[test]
    fn a_failing_update_says_why_and_sudo_and_a_missing_program_too() {
        let fake = Fake::new("apply-fail");
        let mut page = Page::default();
        let check = page.check().expect("a check");
        fake.run(&mut page, check);
        fake.apply_fails("E: You don't have enough free space in /var/cache/apt/archives/.");
        let update = page.update().expect("an update");
        fake.run(&mut page, update);
        assert_eq!(
            page.failure.as_ref().map(|failure| failure.words.as_str()),
            Some("The disk is full: there's no room for the updates. Free some space and try again.")
        );
        assert!(page.restart_words().is_empty(), "nothing was replaced");
        assert_eq!(page.busy, None);
        assert!(page.can_update(), "still waiting, to try again");
        assert_eq!(fake.calls().iter().filter(|call| *call == "check --json").count(), 2, "no check after a failure");

        fake.sudo_refuses();
        let check = page.check().expect("a check");
        fake.run(&mut page, check);
        assert_eq!(
            page.failure,
            Some(Failure {
                words: "This account isn't allowed to update Zyme OS: sudo refused.".to_owned(),
                detail: "sudo: a password is required".to_owned()
            })
        );

        let mut page = Page::default();
        let check = page.check().expect("a check");
        run(&Updater::at("/nonexistent/zyme-update"), check, &mut |outcome| page.apply(outcome));
        assert_eq!(
            page.failure.map(|failure| failure.words),
            Some("sudo isn't installed, so Settings can't update Zyme OS.".to_owned())
        );
    }

    #[test]
    fn closing_mid_update_says_so_and_can_wait_for_the_end() {
        let mut page = Page::default();
        assert!(page.close_requested(), "nothing running: it closes");
        page.busy = Some(Busy::Checking);
        assert!(page.close_requested(), "a check can be closed on");
        page.busy = None;
        page.plan = parse_check(TWO).and_then(Result::ok);
        page.update().expect("an update");
        assert!(!page.close_requested(), "an update can't be closed on unasked");
        assert!(page.closing);
        page.keep_open();
        assert!(!page.closing);
        assert!(!page.close_requested());
        page.close_when_done();
        assert!(!page.closing);
        assert!(!page.should_close(), "not while it runs");
        page.apply(Outcome::Finished);
        assert!(page.should_close());
    }

    #[test]
    fn the_window_checks_only_when_asked_and_lists_what_waits() {
        use i_slint_backend_testing::ElementHandle;

        let fake = Fake::new("window");
        let app = opened();
        let page = Rc::new(RefCell::new(Page::default()));
        let jobs: Rc<RefCell<Vec<Job>>> = Rc::default();
        let sink: Sink = {
            let jobs = Rc::clone(&jobs);
            Rc::new(move |job| jobs.borrow_mut().push(job))
        };
        attach(&app, Rc::clone(&page), sink, &Opened::install(&app));
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));
        app.show().expect("show");
        app.invoke_choose(area("updates"));
        assert_eq!(jobs.borrow().as_slice(), [Job::Version], "opening reads the version and checks nothing");
        assert_eq!(app.get_updates_headline(), "Nothing checked yet. Zyme OS looks for updates only when you ask.");
        let take = || std::mem::take(&mut *jobs.borrow_mut());
        let feed = |job: Job| {
            fake.run(&mut page.borrow_mut(), job);
            show(&app, &mut page.borrow_mut());
        };
        for job in take() {
            feed(job);
        }
        assert_eq!(app.get_updates_version(), "0.39.0");

        let check = ElementHandle::find_by_accessible_label(&app, "Check for updates").next().expect("the button");
        check.invoke_accessible_default_action();
        assert_eq!(jobs.borrow().as_slice(), [Job::Check]);
        assert!(app.get_updates_busy());
        assert_eq!(app.get_updates_headline(), "Checking for updates…");
        for job in take() {
            feed(job);
        }
        assert_eq!(app.get_updates_headline(), "2 updates waiting, 1.5 MB to download.");
        assert_eq!(app.get_updates_changes().row_count(), 2);
        assert!(app.get_updates_can_update());
        let list = ElementHandle::find_by_element_id(&app, "App::update-list").next().expect("the list");
        let (at, size) = (list.absolute_position(), list.size());
        assert!((at.y + size.height - 436.0).abs() < 1.0, "down to the padding: {at:?} {size:?}");
        assert!(ElementHandle::find_by_accessible_label(&app, "zyme-shell").next().is_some());
        fits_page(&app, "updates");
        app.window().set_size(slint::LogicalSize::new(760.0, 460.0));

        let update = ElementHandle::find_by_accessible_label(&app, "Update now").next().expect("the button");
        update.invoke_accessible_default_action();
        assert_eq!(jobs.borrow().as_slice(), [Job::Update]);
        assert!(app.get_updates_updating());

        // Closing mid-update keeps the window and shows the sheet.
        app.window().dispatch_event(slint::platform::WindowEvent::CloseRequested);
        assert!(app.window().is_visible(), "not closed into a half-finished upgrade");
        assert!(app.get_updates_closing());
        assert!(ElementHandle::find_by_accessible_label(&app, "Close when done").next().is_some());
        app.invoke_updates_keep_open();
        assert!(!app.get_updates_closing());

        for job in take() {
            feed(job);
        }
        assert_eq!(app.get_updates_headline(), "Zyme OS is up to date.");
        assert_eq!(app.get_updates_changes().row_count(), 0);
        assert!(!app.get_updates_can_update());
        assert_eq!(app.get_updates_version(), "0.40.0");
        assert_eq!(app.get_updates_restart(), "Restart to finish: the update replaced the shell.");
        app.invoke_updates_restart_ask();
        assert!(app.get_updates_confirming_restart());
        assert!(jobs.borrow().is_empty(), "asked twice");
        app.invoke_updates_restart_now();
        assert_eq!(jobs.borrow().as_slice(), [Job::Restart]);
        app.hide().expect("hide");
        fits_page(&app, "updates");
    }
}
