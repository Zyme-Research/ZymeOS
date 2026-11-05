//! Settings driven headless: the window made without a display, through
//! Slint's testing backend; and the About page's readers.

use slint::{ComponentHandle, Model};

use super::*;

/// The window, made with no event loop and no display.
fn opened() -> App {
    i_slint_backend_testing::init_no_event_loop();
    window().expect("window")
}

#[test]
fn the_window_opens_on_about() {
    let app = opened();
    app.show().expect("show");
    assert!(app.window().is_visible());
    let areas = app.get_areas();
    assert_eq!(areas.row_count(), 1);
    assert_eq!(areas.row_data(0).map(|area| area.name), Some("About".into()));
    assert_eq!(app.get_current(), 0, "About is the page open");
    let labels: Vec<SharedString> = app.get_about().iter().map(|row| row.label).collect();
    assert_eq!(labels, ["Zyme", "zyme-desktop", "Hostname", "CPU", "Memory", "GPU"].map(SharedString::from));
    app.hide().expect("hide");
}

#[test]
fn a_sidebar_click_opens_its_page() {
    let app = opened();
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
