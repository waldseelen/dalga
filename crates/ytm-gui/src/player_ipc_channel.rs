//! The two IPC connections to mpv: one for events, one for commands.
//!
//! Windows serialises I/O on a synchronous pipe handle, duplicates included. With one connection,
//! a command written while the event reader sat in `read` waited until mpv sent something, which
//! an idle or paused mpv never does. So commands get their own connection, and only the actor
//! thread touches it: write one command, read its one reply.

use std::io::{BufRead, BufReader};
use std::time::Duration;

use serde_json::{Value, json};

use crate::player_ipc::{IpcStream, connect_with_backoff, write_json_line};

pub(crate) struct CommandPipe(BufReader<IpcStream>);

impl CommandPipe {
    /// Send `value` and wait for mpv's answer, so replies never pile up unread.
    pub(crate) fn send(&mut self, value: &Value) -> std::io::Result<()> {
        write_json_line(self.0.get_mut(), value)?;
        let mut line = String::new();
        loop {
            line.clear();
            if self.0.read_line(&mut line)? == 0 {
                return Err(std::io::ErrorKind::UnexpectedEof.into());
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

    /// Ask mpv to exit without waiting: the caller kills the process next, hung or not.
    pub(crate) fn quit(&mut self) {
        let _ = write_json_line(self.0.get_mut(), &json!({ "command": ["quit"] }));
    }
}

/// Connect to mpv: the stream to observe and read events on, and the command channel.
pub(crate) fn connect_mpv_ipc(
    endpoint: &str,
    timeout: Duration,
) -> std::io::Result<(IpcStream, CommandPipe)> {
    let events = connect_with_backoff(endpoint, timeout)?;
    let mut commands = CommandPipe(BufReader::new(connect_with_backoff(endpoint, timeout)?));
    commands.send(&json!({ "command": ["disable_event", "all"] }))?;
    Ok((events, commands))
}

#[cfg(all(test, windows))]
#[path = "player_ipc_channel_tests.rs"]
mod tests;
