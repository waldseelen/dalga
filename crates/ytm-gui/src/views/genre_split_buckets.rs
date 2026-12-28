//! Genre bucket cards for `views::genre_split`.

use eframe::egui::{self, RichText};
use ytm_enrich::{GenreBucket, GenreSplitPlan};

use crate::i18n::{ResolvedLang, txt};
use crate::icons::Icon;
use crate::state::GenreSplitForm;
use crate::theme::Palette;
use crate::tokens;
use crate::views::buttons;
use crate::views::tool_frame::calm_card;

pub(super) fn render_bucket_list(
    ui: &mut egui::Ui,
    lang: ResolvedLang,
    pal: &Palette,
    buckets: &[GenreBucket],
    plan: &GenreSplitPlan,
    form: &mut GenreSplitForm,
    is_small: bool,
) {
    for bucket in buckets {
        let mut included = !form.excluded_buckets.contains(&bucket.genre);
        let expanded = form.expanded_buckets.contains(&bucket.genre);
        let action = if bucket.existing_playlist_id.is_some() {
            txt(lang, "var olan listeye", "to an existing playlist")
        } else {
            txt(lang, "yeni liste", "new playlist")
        };
        let active_cnt = bucket
            .tracks_to_add
            .iter()
            .filter(|t| !form.excluded_video_ids.contains(&t.video_id))
            .count();

        calm_card(ui, pal, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.checkbox(&mut included, "").changed() {
                    if included {
                        form.excluded_buckets.remove(&bucket.genre);
                    } else {
                        form.excluded_buckets.insert(bucket.genre.clone());
                    }
                }
                if buttons::icon_button(
                    ui,
                    pal,
                    if expanded {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    txt(lang, "Şarkıları göster/gizle", "Show or hide songs"),
                    false,
                    true,
                )
                .clicked()
                {
                    if expanded {
                        form.expanded_buckets.remove(&bucket.genre);
                    } else {
                        form.expanded_buckets.insert(bucket.genre.clone());
                    }
                }
                ui.label(RichText::new(&bucket.genre).color(pal.text_primary));
                ui.label(RichText::new("→").small().color(pal.text_subtle));
                ui.label(RichText::new(&bucket.target_playlist_title).color(pal.text_muted));
                let small_tag = if is_small {
                    txt(lang, " · küçük grup", " · small group")
                } else {
                    ""
                };
                ui.label(
                    RichText::new(format!(
                        "{action} · +{active_cnt} · {} {}{small_tag}",
                        bucket.already_present_count,
                        txt(lang, "zaten var", "already there")
                    ))
                    .small()
                    .color(pal.text_subtle),
                );
            });
            if expanded {
                ui.separator();
                if bucket.tracks_to_add.is_empty() {
                    ui.label(
                        RichText::new(txt(
                            lang,
                            "Bu türdeki tüm şarkılar hedef listede zaten var.",
                            "All tracks in this genre are already in the target playlist.",
                        ))
                        .small()
                        .color(pal.text_subtle),
                    );
                } else {
                    for track in &bucket.tracks_to_add {
                        let mut track_on = !form.excluded_video_ids.contains(&track.video_id);
                        ui.horizontal_wrapped(|ui| {
                            ui.add_space(tokens::SPACE_XL);
                            if ui.checkbox(&mut track_on, "").changed() {
                                if track_on {
                                    form.excluded_video_ids.remove(&track.video_id);
                                } else {
                                    form.excluded_video_ids.insert(track.video_id.clone());
                                }
                            }
                            ui.label(
                                RichText::new(format!(
                                    "{} — {}",
                                    track.title,
                                    track.primary_artist_name().unwrap_or("-")
                                ))
                                .small()
                                .color(pal.text_primary),
                            );
                            if let Some(info) = plan.track_details.get(&track.video_id) {
                                let tags = if info.raw_tags.is_empty() {
                                    "-".to_string()
                                } else {
                                    info.raw_tags
                                        .iter()
                                        .take(3)
                                        .cloned()
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                };
                                ui.label(
                                    RichText::new(format!("({}: {tags})", info.source.as_str()))
                                        .small()
                                        .color(pal.text_subtle),
                                );
                            }
                        });
                    }
                }
            }
        });
        ui.add_space(tokens::SPACE_XS);
    }
}
