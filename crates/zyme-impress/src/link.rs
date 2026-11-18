//! What both ends of a connection share: the writer thread, and how long
//! quiet means gone.
//!
//! Each connection has a reader thread, blocked on the next frame, and a
//! writer thread fed by a channel, so a slow machine taking a deal never
//! holds up the host's table. A writer with nothing to send says
//! [`ToHost::Ping`](crate::wire::ToHost::Ping) or its host twin every
//! [`PING`]; a reader that hears nothing for [`SILENCE`] takes the other
//! end as gone, which catches a machine switched off mid-round, whose TCP
//! connection never says it closed.

use std::net::{Shutdown, TcpStream};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Duration;

use serde::Serialize;

use crate::wire::{self, Frame};

/// How often a quiet connection says it's there.
pub const PING: Duration = Duration::from_secs(2);
/// How long without a word before the other end counts as gone.
pub const SILENCE: Duration = Duration::from_secs(10);

/// Writes what comes down `frames` to `stream`, a ping when nothing does;
/// once the channel closes, or a write fails, shuts the connection both
/// ways, which also wakes this end's reader.
pub fn writer<T: Serialize + Clone>(mut stream: TcpStream, frames: Receiver<Frame<T>>, ping: T) {
    let quiet = Frame::bare(ping);
    loop {
        let sent = match frames.recv_timeout(PING) {
            Ok(frame) => wire::write(&mut stream, &frame),
            Err(RecvTimeoutError::Timeout) => wire::write(&mut stream, &quiet),
            Err(RecvTimeoutError::Disconnected) => break,
        };
        if sent.is_err() {
            break;
        }
    }
    let _ = stream.shutdown(Shutdown::Both);
}

/// Makes `stream` ready for frames: sent at once, and timed out on quiet.
pub fn ready(stream: &TcpStream) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_read_timeout(Some(SILENCE))?;
    stream.set_write_timeout(Some(SILENCE))
}
