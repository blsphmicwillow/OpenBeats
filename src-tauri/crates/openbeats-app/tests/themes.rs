use openbeats_app::settings::Settings;
use openbeats_app::themes::{self, Palette, THEMES};

#[test]
fn themes_match_the_web_list_and_round_trip_as_json() {
    assert_eq!(THEMES.len(), 11);
    assert_eq!(THEMES[0].palette, Palette::CHARCOAL);
    assert!(THEMES.iter().any(|t| t.id == "blueprint" || !t.dark));
    let text = serde_json::to_string(&THEMES[1].palette).unwrap();
    assert!(text.contains("\"accentText\":\"#"));
    let back: Palette = serde_json::from_str(&text).unwrap();
    assert_eq!(back, THEMES[1].palette);
    assert_eq!(themes::parse_hex("#fa1"), Some(0xffaa11));
    assert_eq!(themes::parse_hex("zz"), None);
}

#[test]
fn settings_pick_the_custom_palette_only_when_it_exists() {
    let mut s = Settings::default();
    assert_eq!(s.palette(), Palette::CHARCOAL);
    s.theme = "custom".into();
    assert_eq!(s.palette(), Palette::CHARCOAL);
    let mut p = THEMES[2].palette;
    p.accent = 0x123456;
    s.custom_theme = Some(p);
    assert_eq!(s.palette().accent, 0x123456);
    s.theme = THEMES[3].id.into();
    assert_eq!(s.palette(), THEMES[3].palette);
}
