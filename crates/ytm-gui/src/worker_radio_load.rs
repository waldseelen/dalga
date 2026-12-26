//! Radio directory lists: cached copy first, network refresh when it is out of date.

use std::sync::Arc;
use std::sync::mpsc::Sender;

use eframe::egui;
use ytm_core::RADIO_COUNTRY_LIMIT;
use ytm_store::{CacheFreshness, RADIO_COUNTRY_TTL_SECS, RADIO_DIRECTORY_TTL_SECS};

use super::shared_radio_client;
use crate::state::WorkerEvent;

/// Send the cached country list at once, then refresh it when it is out of date.
pub(super) async fn load_countries_inner(
    store: &ytm_store::SqliteStore,
    tx: &Sender<WorkerEvent>,
    ctx: &egui::Context,
) {
    let now = chrono::Utc::now().timestamp();
    let fresh = store
        .radio_cache_freshness("countries", now, RADIO_DIRECTORY_TTL_SECS)
        .is_ok_and(|f| f == CacheFreshness::Fresh);
    let cached = store.load_radio_countries().unwrap_or_default();
    let have_cached = !cached.is_empty();
    if have_cached {
        let _ = tx.send(WorkerEvent::RadioCountriesLoaded(Ok(cached)));
        ctx.request_repaint();
        if fresh {
            return;
        }
    }
    let res = match shared_radio_client() {
        Ok(client) => {
            client.discover_mirrors().await;
            client.get_countries().await.map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    };
    match &res {
        Ok(list) => {
            let _ = store.replace_radio_countries(list, now);
        }
        Err(e) if have_cached => {
            tracing::warn!(error = %e, "radio country refresh failed; keeping the cached list");
            return;
        }
        Err(_) => {}
    }
    let _ = tx.send(WorkerEvent::RadioCountriesLoaded(res));
    ctx.request_repaint();
}

/// Send the cached stations at once (even when out of date), then refresh them if needed.
pub(super) async fn load_country_stations_inner(
    store: Arc<ytm_store::SqliteStore>,
    cc: String,
    req_id: u64,
    force_refresh: bool,
    tx: Sender<WorkerEvent>,
    ctx: egui::Context,
) {
    let now = chrono::Utc::now().timestamp();
    let key = format!("country:{cc}");
    let freshness = store
        .radio_cache_freshness(&key, now, RADIO_COUNTRY_TTL_SECS)
        .unwrap_or(CacheFreshness::Missing);
    let cached = store
        .load_radio_stations_for_country(&cc)
        .unwrap_or_default();
    let have_cached = !cached.is_empty();
    if have_cached {
        let _ = tx.send(WorkerEvent::RadioCountryStationsLoaded {
            req_id,
            country_code: cc.clone(),
            result: Ok(cached),
        });
        ctx.request_repaint();
        if !force_refresh && freshness == CacheFreshness::Fresh {
            return;
        }
    }

    let res = match shared_radio_client() {
        Ok(client) => client
            .get_stations_by_country(&cc, RADIO_COUNTRY_LIMIT)
            .await
            .map_err(|e| e.to_string()),
        Err(e) => Err(e.to_string()),
    };
    let final_res = match res {
        Ok(list) => {
            let _ = store.replace_radio_stations_for_country(&cc, &list, now);
            Ok(list)
        }
        Err(err) if have_cached => {
            let _ = tx.send(WorkerEvent::StatusToast {
                ok: false,
                message: format!("Radio refresh failed ({err}); showing cached {cc} stations."),
            });
            ctx.request_repaint();
            return;
        }
        Err(err) => Err(err),
    };
    let _ = tx.send(WorkerEvent::RadioCountryStationsLoaded {
        req_id,
        country_code: cc,
        result: final_res,
    });
    ctx.request_repaint();
}
