//! The two IPC connections to mpv: one for events, one for commands.
//!
//! Windows serialises I/O on a synchronous pipe handle, duplicates included. With one connection,
//! a command written while the event reader sat in `read` waited until mpv sent something, which
//! an idle or paused mpv never does. So commands get their own connection: write one command,
//! read its one reply.
//!
//! A hung mpv with its pipe still open never replies, and a read cannot be interrupted. A thread
//! of its own therefore owns the connection, and the actor waits for it with a time limit.

use std::io::{BufRead, BufReader, ErrorKind};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::time::Duration;

use serde_json::{Value, json};

use crate::player_ipc::{IpcStream, connect_with_backoff, write_json_line};

/// A healthy mpv answers within a millisecond.
const REPLY_TIMEOUT: Duration = Duration::from_secs(5);

pub(crate) struct CommandPipe {
    requests: SyncSender<Value>,
    replies: Receiver<std::io::Result<()>>,
    reply_timeout: Duration,
    /// A reply ran out of time. The thread is still waiting, so nothing more may be asked of it.
    hung: bool,
}

impl CommandPipe {
    pub(crate) fn new(stream: IpcStream, reply_timeout: Duration) -> std::io::Result<Self> {
        let (requests, inbox) = mpsc::sync_channel::<Value>(1);
        let (outbox, replies) = mpsc::sync_channel(1);
        // Ends when this pipe is dropped, or, if stuck, when the killed mpv closes its end.
        std::thread::Builder::new()
            .name("mpv-commands".into())
            .spawn(move || {
                let mut pipe = BufReader::new(stream);
                for value in inbox {
                    if outbox.send(exchange(&mut pipe, &value)).is_err() {
                        break;
                    }
                }
            })?;
        Ok(Self {
            requests,
            replies,
            reply_timeout,
            hung: false,
        })
    }

    /// Send `value` and wait for mpv's answer, so replies never pile up unread. `TimedOut` means
    /// mpv is hung and has to be killed.
    pub(crate) fn send(&mut self, value: &Value) -> std::io::Result<()> {
        self.ask(value, self.reply_timeout)
    }

    fn ask(&mut self, value: &Value, limit: Duration) -> std::io::Result<()> {
        if self.hung {
            return Err(ErrorKind::TimedOut.into());
        }
        if self.requests.send(value.clone()).is_err() {
            return Err(ErrorKind::BrokenPipe.into());
        }
        match self.replies.recv_timeout(limit) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => {
                self.hung = true;
                Err(ErrorKind::TimedOut.into())
            }
            Err(RecvTimeoutError::Disconnected) => Err(ErrorKind::BrokenPipe.into()),
        }
    }

    /// Ask mpv to exit, waiting only briefly: the caller kills the process next, hung or not.
    pub(crate) fn quit(&mut self) {
        let _ = self.ask(&json!({ "command": ["quit"] }), Duration::from_millis(100));
    }
}

fn exchange(pipe: &mut BufReader<IpcStream>, value: &Value) -> std::io::Result<()> {
    write_json_line(pipe.get_mut(), value)?;
    let mut line = String::new();
    loop {
        line.clear();
        if pipe.read_line(&mut line)? == 0 {
            return Err(ErrorKind::UnexpectedEof.into());
        }
        let reply: Value = serde_json::from_str(&line).unwrap_or_default();
        // An event sent before `disable_event` took effect is not the answer.
        if reply.get("event").is_none() {
            if let Some(error) = reply["error"].as_str().filter(|e| *e != "success") {
                tracing::debug!(error, "mpv rejected a command");
            }
            return Ok(());
        }
    }
}

/// Connect to mpv: the stream to observe and read events on, and the command channel.
pub(crate) fn connect_mpv_ipc(
    endpoint: &str,
    timeout: Duration,
) -> std::io::Result<(IpcStream, CommandPipe)> {
    let events = connect_with_backoff(endpoint, timeout)?;
    let stream = connect_with_backoff(endpoint, timeout)?;
    let mut commands = CommandPipe::new(stream, REPLY_TIMEOUT)?;
    commands.send(&json!({ "command": ["disable_event", "all"] }))?;
    Ok((events, commands))
}

#[cfg(all(test, windows))]
#[path = "player_ipc_channel_tests.rs"]
pub(crate) mod tests;
