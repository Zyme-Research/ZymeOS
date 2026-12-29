//! `libzyme_coredump.so`, preloaded into Wayfire alone, so a crash of it
//! leaves a core dump ([551]).
//!
//! Wayfire catches `SIGSEGV`, `SIGFPE` and `SIGABRT` itself: it writes a
//! backtrace to the log and calls `_Exit(-1)`. The kernel then sees an
//! ordinary exit, so nothing is dumped and the login sees code 255, not the
//! signal (its `print_trace` build option says so: "disables coredump").
//! This library's `_Exit` stands in for the C library's: called from that
//! handler, it lets the signal end the process as it would have, after the
//! backtrace is written. Any other `_Exit` is passed on unchanged.
#![cfg(target_os = "linux")]

use std::ffi::{c_char, c_int};

/// The signals Wayfire catches to print a backtrace: `SIGABRT`, `SIGFPE`,
/// `SIGSEGV`.
const CAUGHT: [c_int; 3] = [6, 8, 11];

const SIG_UNBLOCK: c_int = 1;
const SIG_DFL: usize = 0;

/// The C library's `sigset_t`, 1024 bits in glibc.
#[repr(C)]
struct SigSet([u64; 16]);

unsafe extern "C" {
    fn _exit(status: c_int) -> !;
    fn pthread_sigmask(how: c_int, set: *const SigSet, old: *mut SigSet) -> c_int;
    fn raise(signal: c_int) -> c_int;
    fn sigismember(set: *const SigSet, signal: c_int) -> c_int;
    fn signal(signal: c_int, handler: usize) -> usize;
    fn unsetenv(name: *const c_char) -> c_int;
}

/// Runs as the library is loaded, before Wayfire's `main`: what Wayfire
/// starts (the shell, the apps) mustn't be given the library too.
#[used]
#[unsafe(link_section = ".init_array")]
static FORGET_PRELOAD: extern "C" fn() = {
    extern "C" fn forget_preload() {
        // SAFETY: a valid C string, and no other thread is running yet.
        unsafe { unsetenv(c"LD_PRELOAD".as_ptr()) };
    }
    forget_preload
};

/// The C library's `_Exit`, but one from a crash handler ends the process by
/// the signal it was handling. That signal is the one blocked: the kernel
/// blocks a signal on its thread while its handler runs.
///
/// # Safety
/// As the C library's: it ends the process at once, running no destructors.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn _Exit(status: c_int) -> ! {
    if status == -1 {
        let mut blocked = SigSet([0; 16]);
        // SAFETY: async-signal-safe calls, on a set as big as glibc's that
        // outlives them. A null new set only reads the mask.
        unsafe {
            pthread_sigmask(SIG_UNBLOCK, std::ptr::null(), &mut blocked);
            if let Some(&caught) = CAUGHT.iter().find(|&&caught| sigismember(&blocked, caught) == 1) {
                signal(caught, SIG_DFL);
                // Raised while blocked, it is delivered by the unblocking.
                raise(caught);
                pthread_sigmask(SIG_UNBLOCK, &blocked, std::ptr::null_mut());
            }
        }
    }
    // SAFETY: always sound; it only ends the process.
    unsafe { _exit(status) }
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt;
    use std::process::{Command, ExitStatus};

    use super::*;

    const CRASH: &str = "ZYME_TEST_CRASH";

    /// As Wayfire's: ends the process from inside the handler.
    extern "C" fn handler(_: c_int) {
        // SAFETY: ends this process, which was started to crash.
        unsafe { _Exit(-1) }
    }

    /// Not a check of its own: the process the test below starts.
    #[test]
    fn crash_when_asked() {
        let Ok(asked) = std::env::var(CRASH) else { return };
        // SAFETY: the handler only calls `_Exit`; this process is the test's.
        unsafe {
            if let Ok(number) = asked.parse() {
                signal(number, handler as *const () as usize);
                raise(number);
            }
            _Exit(-1)
        }
    }

    fn crash(asked: &str) -> ExitStatus {
        // No core of its own left on the machine running the tests.
        Command::new("sh")
            .args(["-c", "ulimit -c 0; exec \"$0\" --exact tests::crash_when_asked"])
            .arg(std::env::current_exe().expect("this test"))
            .env(CRASH, asked)
            .status()
            .expect("sh runs")
    }

    #[test]
    fn an_exit_from_a_crash_handler_ends_by_the_signal() {
        for number in CAUGHT {
            assert_eq!(crash(&number.to_string()).signal(), Some(number));
        }
        assert_eq!(crash("no signal").code(), Some(255), "outside a handler it's an exit");
    }
}
