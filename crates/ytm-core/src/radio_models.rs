use serde::{Deserialize, Deserializer, Serialize};

/// Country entry returned by Radio Browser `/json/countries`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioCountry {
    #[serde(alias = "iso_3166_1")]
    pub code: String,
    pub name: String,
    #[serde(alias = "stationcount", default)]
    pub station_count: u32,
}

/// Tag entry returned by Radio Browser `/json/tags`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioTag {
    pub name: String,
    #[serde(alias = "stationcount", default)]
    pub station_count: u32,
}

/// Radio station record from Radio Browser API or local SQLite cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RadioStation {
    pub stationuuid: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub url_resolved: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub favicon: String,
    #[serde(default)]
    pub countrycode: String,
    #[serde(default)]
    pub country: String,
    #[serde(default)]
    pub tags: String,
    #[serde(default)]
    pub codec: String,
    #[serde(default)]
    pub bitrate: u32,
    #[serde(default)]
    pub votes: i64,
    #[serde(default)]
    pub clickcount: i64,
    #[serde(default, deserialize_with = "deserialize_hls_bool")]
    pub hls: bool,
}

impl RadioStation {
    /// Returns `url_resolved` when non-empty, otherwise falls back to `url` (Task 27.4).
    #[must_use]
    pub fn effective_stream_url(&self) -> &str {
        let resolved = self.url_resolved.trim();
        if !resolved.is_empty() {
            resolved
        } else {
            self.url.trim()
        }
    }

    /// Split comma-separated tags into trimmed non-empty tokens.
    #[must_use]
    pub fn tag_list(&self) -> Vec<&str> {
        self.tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect()
    }
}

/// Radio Browser encodes `hls` as integer `0`/`1`, while local JSON may use `bool`.
fn deserialize_hls_bool<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum HlsField {
        Bool(bool),
        Int(i64),
        Str(String),
    }
    match HlsField::deserialize(deserializer)? {
        HlsField::Bool(b) => Ok(b),
        HlsField::Int(n) => Ok(n != 0),
        HlsField::Str(s) => Ok(matches!(s.trim(), "1" | "true" | "TRUE")),
    }
}
