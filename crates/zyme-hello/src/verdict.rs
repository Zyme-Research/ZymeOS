//! How an app will run on a machine: a plain function of what the app
//! declares (`zyme_io::installed::Needs`) and two hard facts about the
//! machine, its graphics and its RAM. No benchmark and no I/O, so the rules
//! are tested with stand-in machines (`apps/hello.md` §2).

use zyme_io::installed::{Lean, Needs};

/// A GiB, the "GB" a machine's memory is counted in.
pub const GIB: u64 = 1 << 30;

/// The best graphics the machine has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Graphics {
    /// A graphics card or chip: a real GPU.
    Real,
    /// Only a software renderer (llvmpipe, lavapipe): the CPU draws.
    Software,
    /// Nothing wgpu can draw on.
    None,
}

/// The facts the rules read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Machine {
    pub graphics: Graphics,
    /// Bytes of RAM, where it could be read. Unknown warns about nothing.
    pub ram: Option<u64>,
}

/// How an app will run, the last two with one line saying why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    RunsWell,
    MayBeSlow(String),
    WontRun(String),
}

impl Verdict {
    /// The verdict in the list's words.
    pub fn words(&self) -> &'static str {
        match self {
            Verdict::RunsWell => "runs well",
            Verdict::MayBeSlow(_) => "may be slow",
            Verdict::WontRun(_) => "won't run",
        }
    }

    /// Why, for the two that warn.
    pub fn reason(&self) -> &str {
        match self {
            Verdict::RunsWell => "",
            Verdict::MayBeSlow(reason) | Verdict::WontRun(reason) => reason,
        }
    }

    /// May be slow, or won't run.
    pub fn warns(&self) -> bool {
        *self != Verdict::RunsWell
    }

    /// Worst first: won't run, may be slow, runs well.
    pub fn order(&self) -> u8 {
        match self {
            Verdict::WontRun(_) => 0,
            Verdict::MayBeSlow(_) => 1,
            Verdict::RunsWell => 2,
        }
    }
}

/// Whether a machine reporting `ram` bytes counts as having `gb`. A floor is
/// a machine's nominal size ("a 4 GB machine"), and such a machine reports
/// less than that (firmware and built-in graphics keep some back: 3.7 GB of
/// 4, 7.6 of 8), so seven eighths of the floor is enough.
fn has_ram(ram: u64, gb: f64) -> bool {
    ram as f64 >= gb * GIB as f64 * 7.0 / 8.0
}

/// Bytes as GB, one decimal unless it's whole: `3.7 GB`, `16 GB`.
pub fn gb(bytes: u64) -> String {
    number(bytes as f64 / GIB as f64)
}

/// A count of GB: `8 GB`, `1.5 GB`.
fn number(gb: f64) -> String {
    let rounded = (gb * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 { format!("{rounded:.0} GB") } else { format!("{rounded:.1} GB") }
}

/// The verdict for an app with these needs on this machine. The worst
/// finding wins; two findings as bad as each other share the line.
pub fn verdict(needs: &Needs, machine: &Machine) -> Verdict {
    let (mut wont, mut slow) = (Vec::new(), Vec::new());
    match (needs.gpu, machine.graphics) {
        (Lean::No, _) | (_, Graphics::Real) => {}
        (_, Graphics::None) => wont.push("no graphics found: nothing to draw it with".to_owned()),
        (Lean::Needs, Graphics::Software) => wont.push("no graphics card: it needs one".to_owned()),
        (Lean::Wants, Graphics::Software) => slow.push("no graphics card: drawn in software".to_owned()),
    }
    if let Some(ram) = machine.ram {
        let short = |floor: Option<f64>| floor.filter(|floor| !has_ram(ram, *floor));
        if let Some(floor) = short(needs.needs_ram) {
            wont.push(format!("{} of memory: it needs {}", gb(ram), number(floor)));
        } else if let Some(floor) = short(needs.wants_ram) {
            slow.push(format!("{} of memory: it wants {}", gb(ram), number(floor)));
        }
    }
    if !wont.is_empty() {
        Verdict::WontRun(wont.join(" · "))
    } else if !slow.is_empty() {
        Verdict::MayBeSlow(slow.join(" · "))
    } else {
        Verdict::RunsWell
    }
}

/// One line of the list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: String,
    pub verdict: Verdict,
    /// Its core feature needs the network once to set up ([474]): said
    /// beside the verdict, never a warning.
    pub network: bool,
}

/// What a row says beside its verdict where the app needs the network once.
pub const NETWORK_NOTE: &str = "needs the network once, to set up";

impl Row {
    /// The note beside the verdict: the network one, or nothing.
    pub fn note(&self) -> &'static str {
        if self.network { NETWORK_NOTE } else { "" }
    }
}

/// Every app with its verdict: the ones that warn first, worst first, each
/// group keeping the order it came in (by name).
pub fn rows<'a>(apps: impl IntoIterator<Item = (&'a str, &'a Needs)>, machine: &Machine) -> Vec<Row> {
    let mut rows: Vec<Row> = apps
        .into_iter()
        .map(|(name, needs)| Row { name: name.to_owned(), verdict: verdict(needs, machine), network: needs.network })
        .collect();
    rows.sort_by_key(|row| row.verdict.order());
    rows
}

/// The one line over the list.
pub fn summary(rows: &[Row]) -> String {
    match rows.iter().filter(|row| row.verdict.warns()).count() {
        0 if rows.is_empty() => "No Zyme apps are installed.".to_owned(),
        0 => "Every app runs well on this machine.".to_owned(),
        1 => "1 app may run badly on this machine.".to_owned(),
        warned => format!("{warned} apps may run badly on this machine."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GALLERY: Needs = Needs { gpu: Lean::Wants, wants_ram: None, needs_ram: None, network: false };
    const Z: Needs = Needs { gpu: Lean::No, wants_ram: Some(8.0), needs_ram: Some(2.0), network: false };
    const FILES: Needs = Needs { gpu: Lean::No, wants_ram: None, needs_ram: None, network: false };

    /// A stand-in machine: its graphics, and its RAM in tenths of a GB.
    fn machine(graphics: Graphics, tenths: u64) -> Machine {
        Machine { graphics, ram: Some(tenths * GIB / 10) }
    }

    #[test]
    fn gallery_warns_on_a_machine_with_only_software_rendering() {
        let software = machine(Graphics::Software, 160);
        assert_eq!(verdict(&GALLERY, &software), Verdict::MayBeSlow("no graphics card: drawn in software".into()));
        assert_eq!(verdict(&GALLERY, &machine(Graphics::Real, 160)), Verdict::RunsWell);
        // Nothing to draw on at all: it can't open.
        assert!(matches!(verdict(&GALLERY, &machine(Graphics::None, 160)), Verdict::WontRun(_)));
        // An app that must have a card won't run in software.
        let must = Needs { gpu: Lean::Needs, ..GALLERY };
        assert_eq!(verdict(&must, &software), Verdict::WontRun("no graphics card: it needs one".into()));
    }

    #[test]
    fn an_app_that_declares_nothing_runs_well_anywhere() {
        for graphics in [Graphics::Real, Graphics::Software, Graphics::None] {
            assert_eq!(verdict(&FILES, &machine(graphics, 5)), Verdict::RunsWell);
            assert_eq!(verdict(&FILES, &Machine { graphics, ram: None }), Verdict::RunsWell);
        }
    }

    #[test]
    fn memory_under_a_floor_warns_and_says_how_much() {
        // An 8 GB machine reports about 7.6 and counts as 8.
        assert_eq!(verdict(&Z, &machine(Graphics::Real, 76)), Verdict::RunsWell);
        assert_eq!(verdict(&Z, &machine(Graphics::Real, 70)), Verdict::RunsWell);
        // A 4 GB one is under what Z wants, over what it needs.
        assert_eq!(
            verdict(&Z, &machine(Graphics::Real, 37)),
            Verdict::MayBeSlow("3.7 GB of memory: it wants 8 GB".into())
        );
        // A 1 GB one is under both: the worse verdict alone.
        assert_eq!(verdict(&Z, &machine(Graphics::Real, 10)), Verdict::WontRun("1 GB of memory: it needs 2 GB".into()));
        // Memory that couldn't be read warns about nothing.
        assert_eq!(verdict(&Z, &Machine { graphics: Graphics::Real, ram: None }), Verdict::RunsWell);
    }

    #[test]
    fn the_worst_finding_wins_and_equals_share_the_line() {
        let both = Needs { gpu: Lean::Wants, wants_ram: Some(8.0), needs_ram: Some(2.0), network: false };
        assert_eq!(
            verdict(&both, &machine(Graphics::Software, 37)),
            Verdict::MayBeSlow("no graphics card: drawn in software · 3.7 GB of memory: it wants 8 GB".into())
        );
        assert_eq!(
            verdict(&both, &machine(Graphics::Software, 10)),
            Verdict::WontRun("1 GB of memory: it needs 2 GB".into())
        );
    }

    #[test]
    fn warnings_come_first_and_a_machine_with_none_says_so() {
        let apps = [("Files", &FILES), ("Gallery", &GALLERY), ("Look", &FILES), ("Z", &Z)];
        let listed = |machine: &Machine| -> Vec<(String, &'static str)> {
            rows(apps, machine).into_iter().map(|row| (row.name, row.verdict.words())).collect()
        };
        let small = machine(Graphics::Software, 10);
        assert_eq!(
            listed(&small),
            [
                ("Z".to_owned(), "won't run"),
                ("Gallery".to_owned(), "may be slow"),
                ("Files".to_owned(), "runs well"),
                ("Look".to_owned(), "runs well"),
            ]
        );
        assert_eq!(summary(&rows(apps, &small)), "2 apps may run badly on this machine.");
        let big = machine(Graphics::Real, 310);
        assert!(listed(&big).iter().all(|(_, words)| *words == "runs well"));
        assert_eq!(listed(&big)[0].0, "Files", "in the order they came");
        assert_eq!(summary(&rows(apps, &big)), "Every app runs well on this machine.");
        assert_eq!(summary(&rows([("Gallery", &GALLERY)], &small)), "1 app may run badly on this machine.");
        assert_eq!(summary(&[]), "No Zyme apps are installed.");
    }

    /// [474]: an app whose core feature needs the network once says so
    /// beside its verdict; it's no warning, so the verdict, the order and
    /// the summary are as without it.
    #[test]
    fn needing_the_network_is_a_note_not_a_warning() {
        let lite = Needs { network: true, ..FILES };
        let big = machine(Graphics::Real, 310);
        let listed = rows([("Files", &FILES), ("Zyme Lite", &lite)], &big);
        let notes: Vec<_> = listed.iter().map(|row| (row.name.as_str(), row.verdict.words(), row.note())).collect();
        assert_eq!(notes, [("Files", "runs well", ""), ("Zyme Lite", "runs well", NETWORK_NOTE)]);
        assert_eq!(summary(&listed), "Every app runs well on this machine.");
    }
}
