use std::collections::HashSet;

use ytm_core::{RadioStation, validate_public_http_url};

/// Result of importing a radio playlist (M3U/M3U8/XSPF); malformed lines are reported, never fatal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RadioImportReport {
    pub stations: Vec<RadioStation>,
    pub duplicates_merged: usize,
    pub warnings: Vec<String>,
}

/// Export radio stations to M3U8 format.
#[must_use]
pub fn export_radio_m3u8(stations: &[RadioStation]) -> String {
    let mut out = String::from("#EXTM3U\n");
    for s in stations {
        let url = s.effective_stream_url();
        if url.is_empty() {
            continue;
        }
        let name = s.name.replace(['\r', '\n'], " ");
        out.push_str(&format!("#EXTINF:-1,{name}\n{url}\n"));
    }
    out
}

/// Export radio stations to XSPF XML format.
#[must_use]
pub fn export_radio_xspf(stations: &[RadioStation]) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <playlist version=\"1\" xmlns=\"http://xspf.org/ns/0/\">\n\
         \x20\x20<trackList>\n",
    );
    for s in stations {
        let url = s.effective_stream_url();
        if url.is_empty() {
            continue;
        }
        out.push_str("    <track>\n");
        out.push_str(&format!("      <title>{}</title>\n", escape_xml(&s.name)));
        out.push_str(&format!("      <location>{}</location>\n", escape_xml(url)));
        if !s.homepage.trim().is_empty() {
            out.push_str(&format!(
                "      <info>{}</info>\n",
                escape_xml(s.homepage.trim())
            ));
        }
        if !s.favicon.trim().is_empty() {
            out.push_str(&format!(
                "      <image>{}</image>\n",
                escape_xml(s.favicon.trim())
            ));
        }
        out.push_str("    </track>\n");
    }
    out.push_str("  </trackList>\n</playlist>\n");
    out
}

/// Import radio stations from M3U/M3U8 text, merging duplicate URLs and reporting malformed lines.
#[must_use]
pub fn import_radio_m3u8(raw: &str) -> RadioImportReport {
    let mut report = RadioImportReport::default();
    let mut seen_urls = HashSet::<String>::new();
    let mut pending_title: Option<String> = None;

    for (idx, line) in raw.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed == "#EXTM3U" {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("#EXTINF:") {
            if let Some((_, title)) = rest.split_once(',') {
                let clean = title.trim();
                if !clean.is_empty() {
                    pending_title = Some(clean.to_string());
                }
            } else {
                report
                    .warnings
                    .push(format!("Line {line_no}: malformed #EXTINF directive"));
            }
            continue;
        }
        if trimmed.starts_with('#') {
            continue;
        }
        if let Err(reason) = validate_public_http_url(trimmed) {
            report
                .warnings
                .push(format!("Line {line_no}: skipped URL ({reason})"));
            pending_title = None;
            continue;
        }
        let norm = trimmed.to_ascii_lowercase();
        if !seen_urls.insert(norm) {
            report.duplicates_merged += 1;
            pending_title = None;
            continue;
        }
        let title = pending_title
            .take()
            .unwrap_or_else(|| fallback_station_name(trimmed));
        report.stations.push(make_imported_station(title, trimmed));
    }

    report
}

/// Import radio stations from XSPF XML text, merging duplicate URLs and reporting malformed tracks.
#[must_use]
pub fn import_radio_xspf(raw: &str) -> RadioImportReport {
    let mut report = RadioImportReport::default();
    let mut seen_urls = HashSet::<String>::new();
    let mut cursor = raw;
    let mut track_idx = 0usize;

    while let Some(start) = cursor.find("<track>") {
        track_idx += 1;
        let after_start = &cursor[start + "<track>".len()..];
        let Some(end) = after_start.find("</track>") else {
            report
                .warnings
                .push(format!("Track {track_idx}: unclosed <track> element"));
            break;
        };
        let block = &after_start[..end];
        cursor = &after_start[end + "</track>".len()..];

        let Some(raw_loc) = extract_xml_tag(block, "location") else {
            report
                .warnings
                .push(format!("Track {track_idx}: missing <location>"));
            continue;
        };
        let loc = unescape_xml(&raw_loc);
        let trimmed = loc.trim();
        if let Err(reason) = validate_public_http_url(trimmed) {
            report
                .warnings
                .push(format!("Track {track_idx}: skipped URL ({reason})"));
            continue;
        }
        let norm = trimmed.to_ascii_lowercase();
        if !seen_urls.insert(norm) {
            report.duplicates_merged += 1;
            continue;
        }
        let title = extract_xml_tag(block, "title")
            .map(|t| unescape_xml(&t).trim().to_string())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| fallback_station_name(trimmed));
        let mut st = make_imported_station(title, trimmed);
        if let Some(info) = extract_xml_tag(block, "info") {
            st.homepage = unescape_xml(&info).trim().to_string();
        }
        if let Some(img) = extract_xml_tag(block, "image") {
            st.favicon = unescape_xml(&img).trim().to_string();
        }
        report.stations.push(st);
    }

    report
}

fn make_imported_station(name: String, url: &str) -> RadioStation {
    let is_hls = url.to_ascii_lowercase().contains(".m3u8");
    RadioStation {
        stationuuid: format!("import:{url}"),
        name,
        url: url.to_string(),
        url_resolved: url.to_string(),
        homepage: String::new(),
        favicon: String::new(),
        countrycode: String::new(),
        country: String::new(),
        tags: "imported".to_string(),
        codec: if is_hls { "HLS" } else { "STREAM" }.to_string(),
        bitrate: 0,
        votes: 0,
        clickcount: 0,
        hls: is_hls,
    }
}

fn fallback_station_name(url: &str) -> String {
    url.split('/')
        .rfind(|seg| !seg.is_empty())
        .unwrap_or(url)
        .to_string()
}

fn extract_xml_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let rest = &block[start..];
    let end = rest.find(&close)?;
    Some(rest[..end].to_string())
}

fn escape_xml(input: &str) -> String {
    input
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn unescape_xml(input: &str) -> String {
    input
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}
