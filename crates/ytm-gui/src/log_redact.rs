//! Redacting `Write` adapter used for every tracing sink that is not the log file itself.

use std::io::{self, Write};

/// Redacts each write with [`ytm_core::redact_secrets`] before handing it to `inner`.
pub(crate) struct RedactingWriter<W: Write> {
    pub(crate) inner: W,
}

impl<W: Write> Write for RedactingWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let text = String::from_utf8_lossy(buf);
        self.inner
            .write_all(ytm_core::redact_secrets(&text).as_bytes())?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

/// `MakeWriter` for the stderr tracing layer (active on Linux and in Windows debug builds).
#[derive(Clone, Copy)]
pub(crate) struct RedactingStderr;

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for RedactingStderr {
    type Writer = RedactingWriter<io::Stderr>;

    fn make_writer(&'a self) -> Self::Writer {
        RedactingWriter {
            inner: io::stderr(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writer_redacts_before_the_sink_sees_bytes() {
        let mut w = RedactingWriter { inner: Vec::new() };
        let line = "WARN yt-dlp: Cookie: SAPISID=stderrsecret; __Secure-1PSIDRTS=rts\n";
        assert_eq!(w.write(line.as_bytes()).expect("write"), line.len());
        let sunk = String::from_utf8(w.inner).expect("utf8");
        assert!(
            !sunk.contains("stderrsecret") && !sunk.contains("=rts"),
            "{sunk}"
        );
        assert!(sunk.starts_with("WARN yt-dlp: Cookie: [REDACTED]"));
    }
}
