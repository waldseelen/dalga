//! Pure parser for `DALGA_PROGRESS` lines emitted by `yt-dlp --progress-template`.

use crate::args::PROGRESS_PREFIX;

/// Structured download progress snapshot parsed from one stdout line.
#[derive(Debug, Clone, PartialEq)]
pub struct Progress {
    pub status: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub speed_bps: Option<f64>,
    pub eta_sec: Option<u64>,
}

fn parse_opt_u64(raw: &str) -> Option<u64> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("na") || s.eq_ignore_ascii_case("none") {
        return None;
    }
    s.parse::<u64>().ok().or_else(|| {
        s.parse::<f64>()
            .ok()
            .filter(|v| *v >= 0.0)
            .map(|v| v as u64)
    })
}

fn parse_opt_f64(raw: &str) -> Option<f64> {
    let s = raw.trim();
    if s.is_empty() || s.eq_ignore_ascii_case("na") || s.eq_ignore_ascii_case("none") {
        return None;
    }
    s.parse::<f64>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

/// Parse a `DALGA_PROGRESS status|downloaded|total|estimate|speed|eta` line.
#[must_use]
pub fn parse_progress_line(line: &str) -> Option<Progress> {
    let body = line.trim().strip_prefix(PROGRESS_PREFIX)?;
    let mut parts = body.split('|');
    let status = parts.next()?.trim().to_string();
    let downloaded = parse_opt_u64(parts.next()?).unwrap_or(0);
    let total_exact = parse_opt_u64(parts.next()?);
    let total_est = parse_opt_u64(parts.next()?);
    let speed_bps = parse_opt_f64(parts.next()?);
    let eta_sec = parse_opt_u64(parts.next()?);
    Some(Progress {
        status,
        downloaded,
        total: total_exact.or(total_est),
        speed_bps,
        eta_sec,
    })
}

/// Compute normalized progress fraction in `0.0..=1.0`, or `None` when total is unknown/zero.
#[must_use]
pub fn percent(p: &Progress) -> Option<f32> {
    let total = p.total.filter(|&t| t > 0)?;
    Some((p.downloaded as f64 / total as f64).clamp(0.0, 1.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_normal_and_na_progress_lines() {
        let p = parse_progress_line("DALGA_PROGRESS downloading|500|1000|NA|250.5|2")
            .expect("valid line");
        assert_eq!(p.status, "downloading");
        assert_eq!(p.downloaded, 500);
        assert_eq!(p.total, Some(1000));
        assert_eq!(p.speed_bps, Some(250.5));
        assert_eq!(p.eta_sec, Some(2));
        assert_eq!(percent(&p), Some(0.5));

        let est = parse_progress_line("DALGA_PROGRESS downloading|250|NA|1000|NA|NA")
            .expect("estimate fallback");
        assert_eq!(est.total, Some(1000));
        assert_eq!(percent(&est), Some(0.25));

        let zero = Progress {
            status: "downloading".into(),
            downloaded: 0,
            total: Some(0),
            speed_bps: None,
            eta_sec: None,
        };
        assert_eq!(percent(&zero), None);
        assert_eq!(parse_progress_line("[download] random text"), None);
    }
}
