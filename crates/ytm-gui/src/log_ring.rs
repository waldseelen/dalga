//! Bounded in-memory line ring used by the file logger for live Settings -> Logs reads.

use std::collections::VecDeque;

pub(crate) const MAX_RING_LINES: usize = 300;

pub(crate) struct RingBuffer {
    pub(crate) lines: VecDeque<String>,
    pending: String,
}

impl RingBuffer {
    pub(crate) fn new() -> Self {
        Self {
            lines: VecDeque::with_capacity(MAX_RING_LINES),
            pending: String::new(),
        }
    }

    pub(crate) fn push_str(&mut self, text: &str) {
        self.pending.push_str(text);
        while let Some(pos) = self.pending.find('\n') {
            let line = self.pending[..pos].trim_end_matches('\r').to_string();
            self.pending.drain(..=pos);
            if self.lines.len() >= MAX_RING_LINES {
                self.lines.pop_front();
            }
            self.lines.push_back(line);
        }
    }
}
