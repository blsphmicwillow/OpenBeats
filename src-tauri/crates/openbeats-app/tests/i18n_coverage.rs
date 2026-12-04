//! Every literal passed to `tr(...)` / `trf(...)` in the GPUI interface needs a
//! translation in all 13 languages (the web app's coverage test, for Rust).
//! Add missing ones to `assets/i18n-gpui/*.json`.

use openbeats_app::i18n::translated_everywhere;

#[test]
fn every_interface_string_is_translated() {
    let mut missing = Vec::new();
    for entry in std::fs::read_dir("src/ui").unwrap() {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for call in ["tr(\"", "trf(\""] {
            for (i, _) in text.match_indices(call) {
                let rest = &text[i + call.len()..];
                let key = &rest[..rest.find('"').unwrap()];
                if !translated_everywhere(key) {
                    missing.push(format!("{}: {key}", path.display()));
                }
            }
        }
    }
    assert!(
        missing.is_empty(),
        "untranslated strings:\n{}",
        missing.join("\n")
    );
}
