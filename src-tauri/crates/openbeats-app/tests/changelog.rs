use openbeats_app::changelog::{inline, parse, pretty_date};

#[test]
fn the_real_changelog_parses_into_entries_with_groups() {
    let text = include_str!("../../../../CHANGELOG.md");
    let entries = parse(text);
    assert!(entries.len() > 5);
    assert!(entries.iter().all(|e| !e.groups.is_empty()));
    let release = entries
        .iter()
        .find(|e| e.version.as_deref() == Some("1.1.1"))
        .unwrap();
    assert_eq!(release.date.as_deref(), Some("2026-12-02"));
    assert!(release.headline.starts_with("OpenBeats v1.1.1"));
    assert!(release.groups.iter().any(|g| g.0 == "Audio clips"));
}

#[test]
fn inline_marks_and_dates() {
    assert_eq!(
        inline("a **b** c `d`"),
        vec![
            ("a ".into(), false, false),
            ("b".into(), true, false),
            (" c ".into(), false, false),
            ("d".into(), false, true)
        ]
    );
    assert_eq!(inline("x ** y"), vec![("x ** y".into(), false, false)]);
    assert_eq!(pretty_date("2026-12-02"), "Dec 2, 2026");
    assert_eq!(pretty_date("soon"), "soon");
}
