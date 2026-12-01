//! `apply --json`: apt-get's output, line by line, as JSON a window can
//! follow. apt-get runs with `APT::Status-Fd=1`, so among its ordinary lines
//! come its machine-readable ones (`dlstatus:`, `pmstatus:`, `pmerror:`,
//! `pmconffile:`, `media-change:`), each `kind:item:percent:message`.

use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "event", rename_all = "lowercase")]
pub enum Event {
    /// How far along: `stage` is `download` or `install`, `percent` apt's
    /// own for that stage (0–100), `package` the one in hand while installing.
    Progress {
        stage: &'static str,
        percent: f64,
        #[serde(skip_serializing_if = "Option::is_none")]
        package: Option<String>,
        message: String,
    },
    /// dpkg failed on a package; apt-get goes on where it can and fails at the end.
    Error {
        #[serde(skip_serializing_if = "Option::is_none")]
        package: Option<String>,
        message: String,
    },
    /// Any other line apt-get or dpkg wrote.
    Log { line: String },
    /// The end, always the last line: `ok` when apt-get succeeded.
    Done { ok: bool, code: i32 },
}

/// One line of apt-get's output as an event. Blank lines are passed over.
pub fn event(line: &str) -> Option<Event> {
    let line = line.trim_end();
    if line.is_empty() {
        return None;
    }
    Some(status(line).unwrap_or_else(|| Event::Log { line: line.to_owned() }))
}

fn status(line: &str) -> Option<Event> {
    let mut fields = line.splitn(4, ':');
    let kind = fields.next()?;
    let item = fields.next()?;
    let percent: f64 = fields.next()?.parse().ok()?;
    let message = fields.next()?.to_owned();
    // dpkg's own steps carry the pseudo-package `dpkg-exec`; downloads carry
    // a file's number, not a package.
    let package = (kind.starts_with("pm") && item != "dpkg-exec").then(|| item.to_owned());
    match kind {
        "dlstatus" => Some(Event::Progress { stage: "download", percent, package: None, message }),
        "pmstatus" => Some(Event::Progress { stage: "install", percent, package, message }),
        "pmerror" => Some(Event::Error { package, message }),
        // Never asked with --force-confold, and nothing would answer it.
        "pmconffile" | "media-change" => Some(Event::Log { line: line.to_owned() }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Recorded from trixie's apt 3.0 in the build container while applying
    /// a newer `zhello` from a test repository (30 November 2026).
    const APPLY: &str = "\
Reading package lists...
The following packages will be upgraded:
  zhello
dlstatus:1:0.0000:Retrieving file 1 of 1
1 upgraded, 0 newly installed, 0 to remove and 0 not upgraded.
Get:1 file:/repo ./ zhello 1.1 [21.0 kB]
dlstatus:1:100.0000:Retrieving file 1 of 1
pmstatus:dpkg-exec:0.0000:Running dpkg
pmstatus:zhello:0.0000:Preparing zhello (amd64)
pmstatus:zhello:20.0000:Unpacking zhello (amd64)
pmstatus:zhello:80.0000:Installed zhello (amd64)
";

    #[test]
    fn the_recorded_apply_reads_as_progress_and_log() {
        let events: Vec<Event> = APPLY.lines().filter_map(event).collect();
        assert_eq!(events.len(), 11);
        assert_eq!(events[0], Event::Log { line: "Reading package lists...".into() });
        assert_eq!(
            events[3],
            Event::Progress {
                stage: "download",
                percent: 0.0,
                package: None,
                message: "Retrieving file 1 of 1".into()
            }
        );
        assert_eq!(
            events[7],
            Event::Progress { stage: "install", percent: 0.0, package: None, message: "Running dpkg".into() }
        );
        assert_eq!(
            events[9],
            Event::Progress {
                stage: "install",
                percent: 20.0,
                package: Some("zhello".into()),
                message: "Unpacking zhello (amd64)".into()
            }
        );
    }

    #[test]
    fn a_message_may_hold_colons() {
        assert_eq!(
            event(
                "pmerror:/var/cache/apt/archives/zhello_1.1_all.deb:40.0000:trying to overwrite '/usr/bin/x': in use"
            ),
            Some(Event::Error {
                package: Some("/var/cache/apt/archives/zhello_1.1_all.deb".into()),
                message: "trying to overwrite '/usr/bin/x': in use".into()
            })
        );
    }

    #[test]
    fn lines_that_only_look_like_status_are_log() {
        for line in ["E: Unable to locate package x", "W: Some index files failed: x:y:z", "dlstatus:1:soon:x"] {
            assert_eq!(event(line), Some(Event::Log { line: line.into() }));
        }
        assert_eq!(event("   "), None);
    }

    #[test]
    fn each_event_is_one_json_object_named_by_its_kind() {
        let line = |e: Event| serde_json::to_string(&e).expect("serialises");
        assert_eq!(
            line(Event::Progress { stage: "install", percent: 20.0, package: Some("z".into()), message: "m".into() }),
            r#"{"event":"progress","stage":"install","percent":20.0,"package":"z","message":"m"}"#
        );
        assert_eq!(line(Event::Log { line: "x".into() }), r#"{"event":"log","line":"x"}"#);
        assert_eq!(line(Event::Done { ok: true, code: 0 }), r#"{"event":"done","ok":true,"code":0}"#);
    }
}
