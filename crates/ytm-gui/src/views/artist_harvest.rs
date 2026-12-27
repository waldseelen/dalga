//! Calm Artist Harvest modal using V2 buttons and clamped viewport sizing.

use std::collections::HashMap;

use eframe::egui::{self, CornerRadius, RichText, Stroke};
use ytm_core::{ArtistHarvest, Playlist, PlaylistSummary, Track};
use ytm_ops::{ArtistHarvestConfig, plan_artist_harvest};

use crate::i18n::txt;
use crate::navigation::ToastState;
use crate::sync_queue::{StagedOp, SyncQueue};
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::{current_lang, title_font};

/// Destination chosen for an "All of Artist" harvest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtistHarvestTarget {
    NewPlaylist {
        title: String,
    },
    ExistingPlaylist {
        playlist_id: String,
        playlist_title: String,
    },
}

/// Editable preview state for a completed artist harvest.
pub struct ArtistHarvestModal {
    pub harvest: ArtistHarvest,
    pub include_features: bool,
    pub include_compilations: bool,
    pub target: ArtistHarvestTarget,
    pub new_title: String,
    pub existing_id: Option<String>,
    pub error: Option<String>,
}

impl ArtistHarvestModal {
    #[must_use]
    pub fn new(harvest: ArtistHarvest) -> Self {
        let new_title = format!("{} — All Songs", harvest.artist_name);
        Self {
            harvest,
            include_features: true,
            include_compilations: true,
            target: ArtistHarvestTarget::NewPlaylist {
                title: new_title.clone(),
            },
            new_title,
            existing_id: None,
            error: None,
        }
    }

    fn config(&self) -> ArtistHarvestConfig {
        ArtistHarvestConfig {
            include_features: self.include_features,
            include_compilations: self.include_compilations,
            skip_existing: true,
        }
    }

    fn resolved_target(&self) -> ArtistHarvestTarget {
        match &self.target {
            ArtistHarvestTarget::NewPlaylist { .. } => ArtistHarvestTarget::NewPlaylist {
                title: self.new_title.trim().to_string(),
            },
            ArtistHarvestTarget::ExistingPlaylist {
                playlist_id,
                playlist_title,
            } => ArtistHarvestTarget::ExistingPlaylist {
                playlist_id: playlist_id.clone(),
                playlist_title: playlist_title.clone(),
            },
        }
    }
}

/// Deduplicate and stage a harvest into the local Sync queue without touching the network.
pub fn stage_artist_harvest(
    queue: &mut SyncQueue,
    harvest: &ArtistHarvest,
    existing: &[Track],
    config: &ArtistHarvestConfig,
    target: &ArtistHarvestTarget,
) -> Result<usize, String> {
    let plan = plan_artist_harvest(harvest, existing, config);
    if plan.tracks.is_empty() {
        return Err("No new tracks to stage after filters and duplicate removal.".to_string());
    }
    let count = plan.track_count();
    match target {
        ArtistHarvestTarget::NewPlaylist { title } => {
            if title.trim().is_empty() {
                return Err("Playlist title cannot be empty.".to_string());
            }
            queue.push(StagedOp::CreatePlaylist {
                title: title.trim().to_string(),
                description: format!("All of Artist harvest: {}", harvest.artist_name),
                privacy: ytm_core::PlaylistPrivacy::Private,
                tracks: plan.tracks,
            });
        }
        ArtistHarvestTarget::ExistingPlaylist {
            playlist_id,
            playlist_title,
        } => {
            queue.push(StagedOp::AddTracks {
                playlist_id: playlist_id.clone(),
                playlist_title: playlist_title.clone(),
                tracks: plan.tracks,
                allow_duplicates: false,
            });
        }
    }
    Ok(count)
}

/// Render the artist harvest preview dialog and stage the chosen plan.
pub fn show_artist_harvest_modal(
    ctx: &egui::Context,
    modal: &mut Option<ArtistHarvestModal>,
    playlists: &[PlaylistSummary],
    playlist_cache: &HashMap<String, Playlist>,
    queue: &mut SyncQueue,
    toast: &mut Option<ToastState>,
) {
    let Some(state) = modal.as_mut() else {
        return;
    };
    let lang = current_lang(ctx);
    let pal = ctx
        .data(|d| d.get_temp::<crate::theme::Palette>(egui::Id::new("dalga_ui_palette_ctx")))
        .unwrap_or_else(|| {
            crate::theme::Palette::ultra_dark(crate::contracts::AccentPalette::Emerald)
        });

    let mut close =
        ctx.input(|i| i.key_pressed(egui::Key::Escape)) && !ctx.memory(|m| m.any_popup_open());
    let mut stage = false;
    let max_w = (ctx.screen_rect().width() - 32.0).clamp(260.0, 520.0);

    egui::Window::new(format!(
        "{}: {}",
        txt(lang, "Sanatçının tüm şarkıları", "All of artist"),
        state.harvest.artist_name
    ))
    .id(egui::Id::new("artist_harvest_modal"))
    .collapsible(false)
    .resizable(false)
    .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
    .frame(
        egui::Frame::window(&ctx.style())
            .fill(pal.bg_floating)
            .stroke(Stroke::new(1.0_f32, pal.border_subtle))
            .corner_radius(CornerRadius::same(tokens::RADIUS_OVERLAY))
            .inner_margin(egui::Margin::symmetric(
                tokens::SPACE_XL as i8,
                tokens::SPACE_XL as i8,
            )),
    )
    .show(ctx, |ui| {
        ui.set_width(max_w);
        ui.spacing_mut().item_spacing.y = tokens::SPACE_MD;
        ui.add(
            egui::Label::new(
                RichText::new(state.harvest.artist_name.as_str())
                    .font(title_font(tokens::FONT_SECTION, ui))
                    .color(pal.text_primary),
            )
            .wrap(),
        );
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{} {} · {} {}",
                    state.harvest.releases.len(),
                    txt(lang, "yayın", "releases"),
                    state.harvest.tracks.len(),
                    txt(lang, "aday şarkı", "track candidates")
                ))
                .small()
                .color(pal.text_muted),
            )
            .wrap(),
        );

        ui.checkbox(
            &mut state.include_features,
            txt(
                lang,
                "Düet ve konuk kayıtlar",
                "Include featured appearances",
            ),
        );
        ui.checkbox(
            &mut state.include_compilations,
            txt(
                lang,
                "Derlemeler ve film müzikleri",
                "Include compilations / soundtracks",
            ),
        );
        ui.separator();

        let new_selected = matches!(state.target, ArtistHarvestTarget::NewPlaylist { .. });
        if ui
            .radio(
                new_selected,
                txt(lang, "Yeni liste oluştur", "Create a new playlist"),
            )
            .clicked()
            && !new_selected
        {
            state.target = ArtistHarvestTarget::NewPlaylist {
                title: state.new_title.clone(),
            };
        }
        if new_selected {
            ui.add(egui::TextEdit::singleline(&mut state.new_title).desired_width(f32::INFINITY));
        }

        let existing_selected = !new_selected;
        if ui
            .radio(
                existing_selected,
                txt(lang, "Var olan listeye ekle", "Add to an existing playlist"),
            )
            .clicked()
            && !existing_selected
        {
            state.target = ArtistHarvestTarget::ExistingPlaylist {
                playlist_id: String::new(),
                playlist_title: String::new(),
            };
        }
        if existing_selected {
            let current = state.existing_id.clone().unwrap_or_default();
            let selected_title = playlists
                .iter()
                .find(|p| p.id == current)
                .map_or(txt(lang, "Liste seç…", "Select playlist…"), |p| {
                    p.title.as_str()
                });
            egui::ComboBox::from_id_salt("artist_harvest_target_playlist")
                .selected_text(selected_title)
                .show_ui(ui, |ui| {
                    for playlist in playlists {
                        if ui
                            .selectable_label(current == playlist.id, &playlist.title)
                            .clicked()
                        {
                            state.existing_id = Some(playlist.id.clone());
                            state.target = ArtistHarvestTarget::ExistingPlaylist {
                                playlist_id: playlist.id.clone(),
                                playlist_title: playlist.title.clone(),
                            };
                        }
                    }
                });
        }

        let existing: &[Track] = state
            .existing_id
            .as_deref()
            .and_then(|id| playlist_cache.get(id))
            .map_or(&[], |p| p.tracks.as_slice());
        let plan = plan_artist_harvest(&state.harvest, existing, &state.config());
        ui.separator();
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "{}: {} ({} {}, {} {}, {} {})",
                    txt(lang, "Eklenecek", "Preview"),
                    plan.track_count(),
                    plan.duplicates_removed,
                    txt(lang, "tekrar", "duplicates"),
                    plan.skipped_existing,
                    txt(lang, "mevcut", "already present"),
                    plan.filtered_features + plan.filtered_compilations,
                    txt(lang, "filtrelendi", "filtered")
                ))
                .small()
                .color(pal.text_muted),
            )
            .wrap(),
        );
        if let Some(err) = &state.error {
            ui.colored_label(pal.status_err, err);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = tokens::GAP_BUTTONS;
            let can_stage = plan.track_count() > 0
                && match &state.target {
                    ArtistHarvestTarget::NewPlaylist { .. } => !state.new_title.trim().is_empty(),
                    ArtistHarvestTarget::ExistingPlaylist { playlist_id, .. } => {
                        !playlist_id.is_empty()
                    }
                };
            if buttons::primary(
                ui,
                &pal,
                None,
                txt(lang, "Değişikliklere ekle", "Add to changes"),
                can_stage,
            )
            .clicked()
            {
                stage = true;
            }
            if buttons::quiet(ui, &pal, None, txt(lang, "Vazgeç", "Cancel"), true).clicked() {
                close = true;
            }
        });
    });

    if stage {
        let target = state.resolved_target();
        let existing: &[Track] = state
            .existing_id
            .as_deref()
            .and_then(|id| playlist_cache.get(id))
            .map_or(&[], |p| p.tracks.as_slice());
        match stage_artist_harvest(queue, &state.harvest, existing, &state.config(), &target) {
            Ok(count) => {
                *toast = Some(ToastState::info(
                    true,
                    format!("Added {count} harvested track(s) to Changes."),
                ));
                close = true;
            }
            Err(err) => state.error = Some(err),
        }
    }
    if close {
        *modal = None;
    }
}
