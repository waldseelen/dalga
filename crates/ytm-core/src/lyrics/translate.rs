//! On-demand translation and romanization core. Nothing here runs unless the caller invokes
//! [`translate_lines`], and no network backend is wired: the pipeline holds no translator, so the
//! UI exposes no translate control. Which service (if any) backs [`TranslationProvider`] is an
//! owner decision (see the PROGRESS "Needs owner" list); an unofficial endpoint is not shipped.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::http::LyricsHttpError;

/// Raw UTF-8 bytes of lyrics text sent per request, and the most requests per action.
const CHUNK_BYTES: usize = 1_200;
const MAX_CHUNKS: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TranslationMode {
    Translate,
    Romanize,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum TranslateError {
    #[error("network: {0}")]
    Http(#[from] LyricsHttpError),
    #[error("service answered HTTP {0}")]
    Status(u16),
    #[error("unexpected response shape")]
    Shape,
    #[error("line count changed ({sent} sent, {got} received)")]
    Misaligned { sent: usize, got: usize },
    #[error("nothing to translate")]
    Empty,
    #[error("text too long for one request batch")]
    TooLong,
}

/// A translation backend. `lines` are the non-blank source lines of one chunk; the answer must
/// hold exactly one output line per input line (a misaligned answer is refused).
#[async_trait]
pub trait TranslationProvider: Send + Sync {
    async fn translate(
        &self,
        lines: &[String],
        target: &str,
        mode: TranslationMode,
    ) -> Result<Vec<String>, TranslateError>;
}

/// Cached result stored in `lyrics_meta.translated_json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranslationResult {
    pub mode: TranslationMode,
    /// Target language (`"en"`, `"tr"`) or `"rom"` for romanization.
    pub lang: String,
    /// Hash of the source lines; a changed source invalidates the cache.
    pub source_hash: u64,
    pub lines: Vec<String>,
}

/// FNV-1a over the source lines (stable across runs, unlike `DefaultHasher`).
#[must_use]
pub fn source_hash(lines: &[String]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for l in lines {
        for b in l.bytes().chain(std::iter::once(b'\n')) {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
    }
    h
}

/// Split into request-sized runs of whole lines (a line longer than a chunk travels alone).
#[must_use]
pub fn plan_chunks(lines: &[String]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut bytes) = (0usize, 0usize);
    for (i, l) in lines.iter().enumerate() {
        if bytes > 0 && bytes + l.len() + 1 > CHUNK_BYTES {
            out.push(start..i);
            start = i;
            bytes = 0;
        }
        bytes += l.len() + 1;
    }
    if start < lines.len() {
        out.push(start..lines.len());
    }
    out
}

/// Translate (or romanize) `lines`. Blank lines are kept in place and never sent. Cost is one
/// provider call per [`plan_chunks`] run, at most [`MAX_CHUNKS`].
pub async fn translate_lines(
    provider: &dyn TranslationProvider,
    lines: &[String],
    target: &str,
    mode: TranslationMode,
) -> Result<TranslationResult, TranslateError> {
    // Blank lines carry timing only; compact the rest and put them back afterwards.
    let sendable: Vec<(usize, &String)> = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .collect();
    if sendable.is_empty() {
        return Err(TranslateError::Empty);
    }
    let compact: Vec<String> = sendable.iter().map(|(_, l)| (*l).clone()).collect();
    let chunks = plan_chunks(&compact);
    if chunks.len() > MAX_CHUNKS {
        return Err(TranslateError::TooLong);
    }
    let mut out = vec![String::new(); lines.len()];
    for range in chunks {
        let picked = provider
            .translate(&compact[range.clone()], target, mode)
            .await?;
        if picked.len() != range.len() {
            return Err(TranslateError::Misaligned {
                sent: range.len(),
                got: picked.len(),
            });
        }
        for (slot, text) in range.zip(picked) {
            out[sendable[slot].0] = text;
        }
    }
    Ok(TranslationResult {
        mode,
        lang: match mode {
            TranslationMode::Translate => target.to_string(),
            TranslationMode::Romanize => "rom".to_string(),
        },
        source_hash: source_hash(lines),
        lines: out,
    })
}
