use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::{RADIO_SEARCH_LIMIT, RADIO_TOP_TAGS_LIMIT, RadioBrowserClient, RadioStation};
use ytm_store::{
    MAX_RADIO_FAVORITES, export_radio_m3u8, export_radio_xspf, import_radio_m3u8_capped,
    import_radio_xspf_capped,
};

use crate::i18n::{ResolvedLang, resolve_lang, txt};
use crate::state::{WorkerCmd, WorkerEvent};
use crate::worker::BackendState;

#[path = "worker_radio_load.rs"]
mod load;
use load::{load_countries_inner, load_country_stations_inner};

/// Process-wide Radio Browser client: one HTTP stack and one mirror-failover state for all radio
/// commands (previously every command built a fresh `reqwest::Client`).
fn shared_radio_client() -> Result<Arc<RadioBrowserClient>, ytm_core::RadioClientError> {
    static SHARED: std::sync::OnceLock<Arc<RadioBrowserClient>> = std::sync::OnceLock::new();
    if let Some(client) = SHARED.get() {
        return Ok(Arc::clone(client));
    }
    let built = Arc::new(RadioBrowserClient::new_live()?);
    Ok(Arc::clone(SHARED.get_or_init(|| built)))
}

/// Largest radio playlist file read into memory, and most stations imported from one file.
const MAX_RADIO_IMPORT_BYTES: u64 = 5 * 1024 * 1024;
const MAX_RADIO_IMPORT_STATIONS: usize = 5_000;

/// Dispatch Radio Browser & radio playlist worker commands. Returns `Some(cmd)` if not a radio command.
pub(crate) fn handle_radio_cmd(
    state: &mut BackendState,
    cmd: WorkerCmd,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) -> Option<WorkerCmd> {
    match cmd {
        WorkerCmd::VetRadioStream {
            token,
            url,
            allow_lan,
        } => {
            crate::worker_radio_vet::spawn_vet(tx, ctx, token, url, allow_lan);
            None
        }
        WorkerCmd::RadioOpenTab {
            req_id,
            country_code,
        } => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            let cc = country_code.trim().to_ascii_uppercase();
            tokio::spawn(async move {
                let favs = store.load_radio_favorites().unwrap_or_default();
                let recent = store.load_radio_recent().unwrap_or_default();
                let _ = tx.send(WorkerEvent::RadioFavoritesLoaded(favs));
                let _ = tx.send(WorkerEvent::RadioRecentLoaded(recent));

                ctx.request_repaint();
                // Independent requests: the station list never waits for the country list.
                tokio::join!(
                    load_countries_inner(&store, &tx, &ctx),
                    load_country_stations_inner(
                        Arc::clone(&store),
                        cc,
                        req_id,
                        false,
                        tx.clone(),
                        ctx.clone(),
                    ),
                );
            });
            None
        }
        WorkerCmd::RadioSelectCountry {
            req_id,
            country_code,
            force_refresh,
        } => {
            let cc = country_code.trim().to_ascii_uppercase();
            if state.config.radio_country != cc {
                state.config.radio_country = cc.clone();
                crate::worker_config::save_config(&state.paths, &state.config, tx);
            }
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                load_country_stations_inner(store, cc, req_id, force_refresh, tx, ctx).await;
            });
            None
        }
        WorkerCmd::RadioLoadTopTags => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = match shared_radio_client() {
                    Ok(client) => client
                        .get_top_tags(RADIO_TOP_TAGS_LIMIT)
                        .await
                        .map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = tx.send(WorkerEvent::RadioTopTagsLoaded(res));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::RadioSearchGlobal { req_id, query } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let res = match shared_radio_client() {
                    Ok(client) => client
                        .search_stations(&query, RADIO_SEARCH_LIMIT)
                        .await
                        .map_err(|e| e.to_string()),
                    Err(e) => Err(e.to_string()),
                };
                let _ = tx.send(WorkerEvent::RadioGlobalSearchLoaded {
                    req_id,
                    result: res,
                });
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::RadioToggleFavorite(station) => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let now = chrono::Utc::now().timestamp();
                let _ = store.toggle_radio_favorite(&station, now);
                let favs = store.load_radio_favorites().unwrap_or_default();
                let _ = tx.send(WorkerEvent::RadioFavoritesLoaded(favs));
                ctx.request_repaint();
            });
            None
        }
        WorkerCmd::RadioStationPlayed(station) => {
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                let now = chrono::Utc::now().timestamp();
                let _ = store.record_radio_recent(&station, now);
                let recent = store.load_radio_recent().unwrap_or_default();
                let _ = tx.send(WorkerEvent::RadioRecentLoaded(recent));
                ctx.request_repaint();

                // Fire-and-forget click counter at most once per station per day (R7).
                if !station.stationuuid.starts_with("import:")
                    && store
                        .claim_daily_radio_click(&station.stationuuid, now)
                        .unwrap_or(false)
                    && let Ok(client) = shared_radio_client()
                {
                    let _ = client.register_click(&station.stationuuid).await;
                }
            });
            None
        }
        WorkerCmd::RadioImportFile(path) => {
            let lang = resolve_lang(state.config.ui_lang);
            let store = Arc::clone(&state.store);
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                import_radio_file_inner(store, path, lang, tx, ctx).await;
            });
            None
        }
        WorkerCmd::RadioExportFile { path, stations } => {
            let tx = tx.clone();
            let ctx = ctx.clone();
            tokio::spawn(async move {
                export_radio_file_inner(path, stations, tx, ctx).await;
            });
            None
        }
        other => Some(other),
    }
}

async fn import_radio_file_inner(
    store: Arc<ytm_store::SqliteStore>,
    path: PathBuf,
    lang: ResolvedLang,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    let too_big = tokio::fs::metadata(&path)
        .await
        .is_ok_and(|m| m.len() > MAX_RADIO_IMPORT_BYTES);
    let raw = if too_big {
        Err(std::io::Error::other("file is larger than 5 MiB"))
    } else {
        tokio::fs::read_to_string(&path).await
    };
    let raw = match raw {
        Ok(s) => s,
        Err(e) => {
            let _ = tx.send(WorkerEvent::StatusToast {
                ok: false,
                message: format!("Radio import failed: {e}"),
            });
            ctx.request_repaint();
            return;
        }
    };
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let report = if ext == "xspf" {
        import_radio_xspf_capped(&raw, MAX_RADIO_IMPORT_STATIONS)
    } else {
        import_radio_m3u8_capped(&raw, MAX_RADIO_IMPORT_STATIONS)
    };
    let now = chrono::Utc::now().timestamp();
    let mut known: std::collections::HashSet<String> = store
        .load_radio_favorites()
        .unwrap_or_default()
        .into_iter()
        .map(|f| f.stationuuid)
        .collect();
    let mut added = 0usize;
    let mut over_capacity = 0usize;
    for st in &report.stations {
        if known.contains(&st.stationuuid) {
            continue;
        }
        // The favorites table keeps at most MAX_RADIO_FAVORITES rows and evicts by age; stop
        // before an import silently pushes out existing favorites.
        if known.len() >= MAX_RADIO_FAVORITES {
            over_capacity += 1;
            continue;
        }
        known.insert(st.stationuuid.clone());
        let _ = store.toggle_radio_favorite(st, now);
        added += 1;
    }
    let favs = store.load_radio_favorites().unwrap_or_default();
    let _ = tx.send(WorkerEvent::RadioFavoritesLoaded(favs));
    let _ = tx.send(WorkerEvent::StatusToast {
        ok: true,
        message: import_summary(lang, added, over_capacity, &report),
    });
    ctx.request_repaint();
}

/// Truthful import toast: what was actually added, what was merged/skipped, and whether the
/// station limit stopped the read early.
fn import_summary(
    lang: ResolvedLang,
    added: usize,
    over_capacity: usize,
    report: &ytm_store::RadioImportReport,
) -> String {
    let already = report.stations.len().saturating_sub(added + over_capacity);
    let mut msg = match lang {
        ResolvedLang::Tr => format!("{added} radyo istasyonu içe aktarıldı"),
        ResolvedLang::En => format!("Imported {added} radio stations"),
    };
    let mut notes = Vec::new();
    if already > 0 {
        notes.push(format!(
            "{already} {}",
            txt(lang, "zaten favorilerde", "already in favorites")
        ));
    }
    if report.duplicates_merged > 0 {
        notes.push(format!(
            "{} {}",
            report.duplicates_merged,
            txt(lang, "tekrar birleştirildi", "duplicates merged")
        ));
    }
    if report.warning_count() > 0 {
        notes.push(format!(
            "{} {}",
            report.warning_count(),
            txt(lang, "uyarı", "warnings")
        ));
    }
    if over_capacity > 0 {
        notes.push(match lang {
            ResolvedLang::Tr => {
                format!("{over_capacity} alınamadı: en çok {MAX_RADIO_FAVORITES} favori olabilir")
            }
            ResolvedLang::En => format!(
                "{over_capacity} not imported: favorites are limited to {MAX_RADIO_FAVORITES}"
            ),
        });
    }
    if !notes.is_empty() {
        msg.push_str(&format!(" ({})", notes.join(", ")));
    }
    if report.limit_reached {
        msg.push_str(&match lang {
            ResolvedLang::Tr => format!(
                "; {MAX_RADIO_IMPORT_STATIONS} istasyon sınırında duruldu, dosyanın kalanı alınmadı"
            ),
            ResolvedLang::En => format!(
                "; stopped at the {MAX_RADIO_IMPORT_STATIONS}-station limit, the rest of the file was not imported"
            ),
        });
    }
    msg.push('.');
    msg
}

async fn export_radio_file_inner(
    path: PathBuf,
    stations: Vec<RadioStation>,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    let content = if ext == "xspf" {
        export_radio_xspf(&stations)
    } else {
        export_radio_m3u8(&stations)
    };
    let msg = match tokio::fs::write(&path, content).await {
        Ok(()) => (
            true,
            format!(
                "Exported {} stations to {}.",
                stations.len(),
                path.display()
            ),
        ),
        Err(e) => (false, format!("Radio export failed: {e}")),
    };
    let _ = tx.send(WorkerEvent::StatusToast {
        ok: msg.0,
        message: msg.1,
    });
    ctx.request_repaint();
}

#[cfg(test)]
#[path = "worker_radio_tests.rs"]
mod tests;
