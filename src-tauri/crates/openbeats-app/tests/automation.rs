use openbeats_app::automation::{normalize, point, preset, value_at, Preset};
use openbeats_app::model::{Project, ProjectFile};

fn demo() -> Project {
    ProjectFile::parse(include_str!("fixtures/demo.obeats"))
        .expect("demo loads")
        .project
}

#[test]
fn curves_interpolate_like_the_web_lane() {
    let lin = [point("a", 0., 0., "linear"), point("b", 8., 1., "linear")];
    assert_eq!(value_at(&lin, 4., 0.5), 0.5);
    assert_eq!(value_at(&lin, -3., 0.5), 0.0);
    assert_eq!(value_at(&lin, 20., 0.5), 1.0);
    let hold = [point("a", 0., 0.2, "hold"), point("b", 8., 1., "linear")];
    assert_eq!(value_at(&hold, 7., 0.5), 0.2);
    let smooth = [point("a", 0., 0., "smooth"), point("b", 8., 1., "linear")];
    assert!((value_at(&smooth, 2., 0.5) - 0.15625).abs() < 1e-9);
    assert_eq!(value_at(&[], 3., 0.7), 0.7);
}

#[test]
fn normalize_clamps_rounds_and_keeps_one_point_per_step() {
    let pts = normalize(
        "volume",
        &[
            point("x", 4.4, 3.0, "linear"),
            point("y", 0., -1., "hold"),
            point("z", 4., 0.5, "smooth"),
        ],
    );
    assert_eq!(pts.len(), 2);
    assert_eq!((pts[0].step, pts[0].value), (0., 0.));
    assert_eq!((pts[1].step, pts[1].value), (4., 0.5));
    assert_eq!(pts[1].curve.as_deref(), Some("smooth"));
    assert_eq!(
        normalize("pan", &[point("p", 1., -4., "linear")])[0].value,
        -1.
    );
}

#[test]
fn presets_are_tempo_synced_and_volume_only_where_the_web_says() {
    let fade = preset("volume", Preset::FadeIn, 128, 16);
    assert_eq!(
        fade.iter().map(|p| (p.step, p.value)).collect::<Vec<_>>(),
        vec![(0., 0.), (64., 1.)]
    );
    assert!(preset("pan", Preset::FadeIn, 128, 16).is_empty());
    assert!(preset("pan", Preset::Ducking, 128, 16).is_empty());
    let trem = preset("pan", Preset::Tremolo, 6, 16);
    assert_eq!(
        trem.iter().map(|p| (p.step, p.value)).collect::<Vec<_>>(),
        vec![(0., 0.8), (2., -0.8), (4., 0.8), (6., -0.8)]
    );
    let duck = preset("volume", Preset::Ducking, 8, 16);
    assert_eq!(
        duck.iter().map(|p| p.step).collect::<Vec<_>>(),
        vec![0., 1., 3., 4., 5., 7., 8.]
    );
}

#[test]
fn set_lane_replaces_one_lane_and_round_trips() {
    let mut p = demo();
    let id = p.strips[1].id;
    p.set_lane(id, "pan", &[point("a", 2., 0.5, "linear")]);
    p.set_lane(id, "pan", &[point("b", 6., -0.5, "hold")]);
    let lanes = p.strips[1]
        .automation
        .iter()
        .filter(|l| l.target == "pan")
        .count();
    assert_eq!(lanes, 1);
    let back = ProjectFile::parse(&ProjectFile::new(p).to_text())
        .unwrap()
        .project;
    let pts = back.lane_points(id, "pan");
    assert_eq!((pts[0].step, pts[0].value), (6., -0.5));
    assert_eq!(openbeats_app::automation::point_id(&pts[0]), "b");
}
