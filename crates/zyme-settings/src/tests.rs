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
    assert_eq!(names, ["Displays", "About"].map(SharedString::from));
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
