//! The login hook, `zyme-session.sh`, run with stand-ins for the console and
//! Wayfire: how Wayfire ends reaches the log and the next login ([551]).
#![cfg(target_os = "linux")]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A home folder and a `bin` first on the PATH, made fresh.
struct Machine(PathBuf);

impl Machine {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("zyme-session-hook-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("bin")).expect("a bin folder");
        symlink(env!("CARGO_BIN_EXE_zyme-session"), dir.join("bin/zyme-session")).expect("zyme-session");
        let machine = Self(dir);
        machine.command("tty", "echo /dev/tty1");
        machine
    }

    fn command(&self, name: &str, script: &str) {
        let path = self.0.join("bin").join(name);
        fs::write(&path, format!("#!/bin/sh\n{script}\n")).expect("a script");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("made executable");
    }

    /// Logs in with a Wayfire that does `wayfire`; what the console shows.
    /// The shell must still be there afterwards.
    fn login(&self, wayfire: &str) -> String {
        self.command("wayfire", wayfire);
        let hook = Path::new(env!("CARGO_MANIFEST_DIR")).join("zyme-session.sh");
        let path = format!("{}:{}", self.0.join("bin").display(), std::env::var("PATH").unwrap_or_default());
        let output = Command::new("sh")
            // A hard limit of 0: the stand-in's crash leaves no core here.
            .args(["-c", "ulimit -c 0; . \"$0\"; echo back at the shell"])
            .arg(hook)
            .env_clear()
            .env("PATH", path)
            .env("HOME", &self.0)
            .output()
            .expect("sh runs");
        let console = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(console.ends_with("back at the shell\n"), "{console}");
        console
    }

    fn log(&self, name: &str) -> String {
        fs::read_to_string(self.0.join(".local/state/zyme").join(name)).unwrap_or_default()
    }
}

impl Drop for Machine {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_crash_is_in_the_old_log_and_said_at_the_next_login() {
    for (signal, name) in [("SEGV", "SIGSEGV"), ("ABRT", "SIGABRT")] {
        let machine = Machine::new(name);
        assert_eq!(machine.login(&format!("echo wayfire ran; kill -{signal} $$")), "back at the shell\n");
        let console = machine.login("exit 0");
        assert!(console.starts_with(&format!("The last session ended abnormally: Wayfire killed by {name}.")));
        assert!(console.contains("/session.log.1\n"), "{console}");
        let old = machine.log("session.log.1");
        assert!(old.starts_with("zyme-session: login "), "{old}");
        assert!(old.contains("wayfire ran\n"), "{old}");
        assert!(
            old.contains(&format!("abnormally: Wayfire killed by {name}; its core dump: coredumpctl info wayfire"))
        );
        assert_eq!(machine.login("exit 0"), "back at the shell\n", "said once");
    }
}

#[test]
fn quitting_and_shutting_down_are_not_crashes() {
    let machine = Machine::new("quit");
    for wayfire in ["exit 0", "kill -TERM $$", "kill -HUP $$"] {
        machine.login(wayfire);
        assert!(machine.log("session.log").ends_with("zyme-session: session ended normally\n"));
    }
    assert_eq!(machine.login("exit 0"), "back at the shell\n");
}

#[test]
fn other_consoles_keep_a_plain_shell() {
    let machine = Machine::new("tty2");
    machine.command("tty", "echo /dev/tty2");
    assert_eq!(machine.login("exit 0"), "back at the shell\n");
    assert_eq!(machine.log("session.log"), "");
}
