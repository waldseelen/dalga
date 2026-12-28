use super::*;

const TR: ResolvedLang = ResolvedLang::Tr;

#[test]
fn a_notice_keeps_its_values_and_changes_language() {
    let en = "Added 'One, Two' to Changes for 'Night'.";
    assert_eq!(localize(ResolvedLang::En, en), en);
    assert_eq!(
        localize(TR, en),
        "'One, Two' şarkısı 'Night' listesi için Değişiklikler'e eklendi."
    );
}

#[test]
fn an_error_inside_a_notice_is_translated_too() {
    assert_eq!(
        localize(TR, "Radio load failed: request timed out"),
        "Radyo yüklenemedi: istek zaman aşımına uğradı"
    );
    assert_eq!(
        localize(TR, "Radio load failed: something new"),
        "Radyo yüklenemedi: something new"
    );
}

#[test]
fn a_context_and_its_detail_are_translated_separately() {
    assert_eq!(
        localize(TR, "Auth import failed: Clipboard is empty."),
        "Oturum içe aktarılamadı: Pano boş."
    );
    assert_eq!(
        localize(
            TR,
            "Brave: no signed-in YouTube Music cookies were found; sign in to music.youtube.com in that browser first."
        ),
        "Brave: açık bir YouTube Music oturumu bulunamadı; önce o tarayıcıda music.youtube.com adresinde giriş yapın."
    );
}

#[test]
fn unknown_and_already_turkish_texts_stay_as_they_are() {
    for text in ["", "Bir şey oldu.", "Some future message"] {
        assert_eq!(localize(TR, text), text);
    }
}

#[test]
fn every_entry_has_both_languages_and_only_known_slots() {
    let lines = include_str!("notices_tr.txt")
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .count();
    assert_eq!(lines % 2, 0, "an entry misses its Turkish line");
    let slots = |t: &'static str| {
        let mut names: Vec<&str> = parts(t)
            .into_iter()
            .filter_map(|p| match p {
                Part::Slot(name) => Some(name),
                Part::Text(_) => None,
            })
            .collect();
        names.sort_unstable();
        names
    };
    for (en, tr) in pairs() {
        let (from, to) = (slots(en), slots(tr));
        for slot in to {
            let known =
                from.contains(&slot) || slot.parse::<usize>().is_ok_and(|index| index < from.len());
            assert!(known, "{{{slot}}} is not in: {en}");
        }
        assert_ne!(en, tr);
    }
}

/// An entry whose English text was reworded in the source would silently stop working.
#[test]
fn every_english_text_is_still_written_in_the_source() {
    fn collect(dir: &std::path::Path, out: &mut String) {
        for entry in std::fs::read_dir(dir).expect("source folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs")
                && !path.to_string_lossy().contains("test")
            {
                out.push_str(&std::fs::read_to_string(&path).expect("source file"));
            }
        }
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut raw = String::new();
    for name in [
        "ytm-core",
        "ytm-enrich",
        "ytm-gui",
        "ytm-media",
        "ytm-store",
    ] {
        collect(&crates.join(name).join("src"), &mut raw);
    }
    // Join string literals that continue on the next line.
    let mut source = String::with_capacity(raw.len());
    let mut lines = raw.lines();
    while let Some(line) = lines.next() {
        let mut line = line.to_string();
        while line.ends_with('\\') {
            line.pop();
            line.push_str(lines.next().unwrap_or_default().trim_start());
        }
        source.push_str(&line);
        source.push('\n');
    }
    let missing: Vec<&str> = pairs()
        .map(|(en, _)| en)
        .filter(|en| !source.contains(en))
        .collect();
    assert!(missing.is_empty(), "not in the source: {missing:#?}");
}
