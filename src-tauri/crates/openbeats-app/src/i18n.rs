//! Translations, exported from `src/i18n/locales` (kept equal by
//! `src/lib/gpuiParity.test.ts`). Keys are the English strings, so a missing
//! translation falls back to English, as `translate()` does in the web app.

use serde::Deserialize;
use std::collections::HashMap;
use std::sync::OnceLock;

#[derive(Clone, Debug, Deserialize)]
pub struct Language {
    pub code: String,
    pub name: String,
}

const SOURCES: &[(&str, &str)] = &[
    ("de", include_str!("../assets/i18n/de.json")),
    ("es", include_str!("../assets/i18n/es.json")),
    ("fr", include_str!("../assets/i18n/fr.json")),
    ("it", include_str!("../assets/i18n/it.json")),
    ("ja", include_str!("../assets/i18n/ja.json")),
    ("ko", include_str!("../assets/i18n/ko.json")),
    ("nl", include_str!("../assets/i18n/nl.json")),
    ("pl", include_str!("../assets/i18n/pl.json")),
    ("pt-BR", include_str!("../assets/i18n/pt-BR.json")),
    ("pt-PT", include_str!("../assets/i18n/pt-PT.json")),
    ("ru", include_str!("../assets/i18n/ru.json")),
    ("tr", include_str!("../assets/i18n/tr.json")),
    ("zh-CN", include_str!("../assets/i18n/zh-CN.json")),
];

/// Strings only the GPUI app uses, translated by hand (the rest come from
/// the web app's dictionaries).
const GPUI_SOURCES: &[(&str, &str)] = &[
    ("de", include_str!("../assets/i18n-gpui/de.json")),
    ("es", include_str!("../assets/i18n-gpui/es.json")),
    ("fr", include_str!("../assets/i18n-gpui/fr.json")),
    ("it", include_str!("../assets/i18n-gpui/it.json")),
    ("ja", include_str!("../assets/i18n-gpui/ja.json")),
    ("ko", include_str!("../assets/i18n-gpui/ko.json")),
    ("nl", include_str!("../assets/i18n-gpui/nl.json")),
    ("pl", include_str!("../assets/i18n-gpui/pl.json")),
    ("pt-BR", include_str!("../assets/i18n-gpui/pt-BR.json")),
    ("pt-PT", include_str!("../assets/i18n-gpui/pt-PT.json")),
    ("ru", include_str!("../assets/i18n-gpui/ru.json")),
    ("tr", include_str!("../assets/i18n-gpui/tr.json")),
    ("zh-CN", include_str!("../assets/i18n-gpui/zh-CN.json")),
];

fn dictionaries() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static DICTS: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    DICTS.get_or_init(|| {
        let mut all: HashMap<&'static str, HashMap<String, String>> = SOURCES
            .iter()
            .map(|(code, json)| (*code, serde_json::from_str(json).expect("locale parses")))
            .collect();
        for (code, json) in GPUI_SOURCES {
            let extra: HashMap<String, String> =
                serde_json::from_str(json).expect("gpui locale parses");
            all.entry(code).or_default().extend(extra);
        }
        all
    })
}

/// True when every language has a translation for `key`.
pub fn translated_everywhere(key: &str) -> bool {
    SOURCES
        .iter()
        .all(|(code, _)| dictionaries()[code].contains_key(key))
}

pub fn languages() -> &'static [Language] {
    static LANGS: OnceLock<Vec<Language>> = OnceLock::new();
    LANGS.get_or_init(|| {
        serde_json::from_str(include_str!("../assets/i18n/languages.json"))
            .expect("languages parse")
    })
}

/// The text for `key` in `language`, or `key` itself.
pub fn t<'a>(language: &str, key: &'a str) -> std::borrow::Cow<'a, str> {
    match dictionaries().get(language).and_then(|d| d.get(key)) {
        Some(text) => std::borrow::Cow::Owned(text.clone()),
        None => std::borrow::Cow::Borrowed(key),
    }
}

/// `t` with `{name}` placeholders filled from `vars`; unknown names stay.
pub fn tf(language: &str, key: &str, vars: &[(&str, String)]) -> String {
    let text = t(language, key);
    let mut out = String::with_capacity(text.len());
    let mut rest = text.as_ref();
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        match after.find('}') {
            Some(close)
                if after[..close]
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '_') =>
            {
                let name = &after[..close];
                match vars.iter().find(|(n, _)| *n == name) {
                    Some((_, v)) => out.push_str(v),
                    None => {
                        out.push('{');
                        out.push_str(name);
                        out.push('}');
                    }
                }
                rest = &after[close + 1..];
            }
            _ => {
                out.push('{');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn falls_back_to_english_and_fills_placeholders() {
        assert_eq!(t("en", "Play"), "Play");
        assert_eq!(t("de", "no such key"), "no such key");
        assert_eq!(languages().len(), SOURCES.len() + 1);
        assert_eq!(
            tf(
                "en",
                "{a} and {b} {c}",
                &[("a", "1".into()), ("b", "2".into())]
            ),
            "1 and 2 {c}"
        );
        for (code, _) in SOURCES {
            assert!(!dictionaries()[code].is_empty(), "{code} is empty");
        }
    }
}
