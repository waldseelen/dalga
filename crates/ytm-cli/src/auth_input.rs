//! Reading credential text for `dalga-cli auth import` from a file or a (possibly UTF-16) pipe.

use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, bail};
use ytm_core::decode_text_bytes;

/// Largest credentials input the importer will read.
const MAX_AUTH_INPUT_BYTES: u64 = 1024 * 1024;

/// Read credential text from `file`, or from `stdin` when no file is given.
///
/// Bytes are decoded with BOM / UTF-16 awareness (PowerShell pipes emit UTF-16 by default).
pub fn read_auth_input(file: Option<&Path>, stdin: &mut dyn Read) -> Result<String> {
    let mut bytes = Vec::new();
    if let Some(path) = file {
        std::fs::File::open(path)
            .with_context(|| format!("reading auth file {}", path.display()))?
            .take(MAX_AUTH_INPUT_BYTES + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("reading auth file {}", path.display()))?;
    } else {
        stdin
            .take(MAX_AUTH_INPUT_BYTES + 1)
            .read_to_end(&mut bytes)
            .context("reading auth credentials from stdin")?;
    }
    if bytes.len() as u64 > MAX_AUTH_INPUT_BYTES {
        bail!("auth input is larger than 1 MiB; expected headers, a cookie string, or cookies.txt");
    }
    let text = decode_text_bytes(&bytes);
    if text.trim().is_empty() {
        let src = file.map_or_else(|| "stdin".to_string(), |p| p.display().to_string());
        bail!(
            "auth input from {src} is empty; pipe the copied request headers, a Cookie header, \
             or a cookies.txt into `dalga-cli auth import`, or pass --file <path>"
        );
    }
    Ok(text)
}
