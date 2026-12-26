use super::*;

#[test]
fn v2_default_enables_cover_artist_album_duration_and_hides_extra_fields() {
    let prefs = ColumnPreferences::default();
    let f = prefs.to_track_row_fields();
    assert!(f.cover);
    assert!(f.artist);
    assert!(f.album);
    assert!(f.duration);
    assert!(!f.compact);
    assert!(!f.media_type);
    assert!(!f.availability);
    assert!(!f.track_id);
    assert!(prefs.v2_schema);
}

#[test]
fn legacy_all_on_toml_migrates_to_new_v2_default() {
    let old = r#"
order = ["Index", "Title", "Artist", "Album", "Duration", "Type", "Status"]
visible = ["Index", "Title", "Artist", "Album", "Duration", "Type", "Status"]
"#;
    let prefs: ColumnPreferences = toml::from_str(old).expect("parse legacy all-on");
    let f = prefs.to_track_row_fields();
    assert!(f.cover && f.artist && f.album && f.duration);
    assert!(!f.media_type, "legacy all-on should turn off media type");
    assert!(
        !f.availability,
        "legacy all-on should turn off availability"
    );
    assert!(!f.track_id);
    assert!(!f.compact);
    assert!(prefs.v2_schema);
}

#[test]
fn legacy_custom_choice_is_preserved_verbatim() {
    let old = r#"
order = ["Index", "Title", "Artist", "Album", "Duration", "Type", "Status"]
visible = ["Index", "Title", "Artist", "Duration", "Type"]
"#;
    let prefs: ColumnPreferences = toml::from_str(old).expect("parse legacy custom");
    let f = prefs.to_track_row_fields();
    assert!(f.cover);
    assert!(f.artist);
    assert!(!f.album, "user hid album, must stay hidden");
    assert!(f.duration);
    assert!(f.media_type, "user kept media type, must stay visible");
    assert!(!f.availability, "user hid availability, must stay hidden");
}

#[test]
fn v2_explicit_all_on_round_trips_without_migrating_back() {
    let mut prefs = ColumnPreferences::default();
    prefs.toggle(TableColumnId::Type);
    prefs.toggle(TableColumnId::Status);
    prefs.track_id = true;
    prefs.compact = true;
    prefs.cover = false;

    let text = toml::to_string(&prefs).expect("serialize");
    let back: ColumnPreferences = toml::from_str(&text).expect("deserialize");
    let f = back.to_track_row_fields();
    assert!(!f.cover);
    assert!(f.media_type);
    assert!(f.availability);
    assert!(f.track_id);
    assert!(f.compact);
}

#[test]
fn empty_config_section_loads_v2_defaults_and_keeps_saved_widths() {
    let prefs: ColumnPreferences = toml::from_str("[widths]\nTitle = 320.0\n").expect("parse");
    assert_eq!(prefs.width_for(TableColumnId::Title), 320.0);
    let f = prefs.to_track_row_fields();
    assert!(f.cover && f.artist && f.album && f.duration);
    assert!(!f.media_type && !f.availability && !f.track_id && !f.compact);
}

#[test]
fn toggle_hide_and_reorder_preserve_title_and_clamp_widths() {
    let mut prefs = ColumnPreferences::default();
    assert!(!prefs.toggle(TableColumnId::Title));
    assert!(prefs.is_visible(TableColumnId::Title));

    assert!(prefs.toggle(TableColumnId::Type));
    assert!(prefs.toggle(TableColumnId::Status));
    assert!(prefs.is_visible(TableColumnId::Type));
    assert!(prefs.is_visible(TableColumnId::Status));

    let before = prefs.layout_hash();
    assert!(prefs.move_left(TableColumnId::Album));
    assert_ne!(before, prefs.layout_hash());

    assert!(prefs.set_width(TableColumnId::Title, 9999.0));
    assert_eq!(prefs.width_for(TableColumnId::Title), 720.0);

    prefs.reset_default();
    assert!(!prefs.is_visible(TableColumnId::Type));
    assert!(!prefs.is_visible(TableColumnId::Status));
}
