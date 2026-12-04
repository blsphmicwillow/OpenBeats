use openbeats_app::media::Overview;

#[test]
fn peak_finds_a_single_spike_at_any_zoom() {
    let mut s = vec![0.0f32; 48_000];
    s[30_000] = -0.8;
    let o = Overview::build(&s, 1, 48_000);
    assert_eq!(o.frames, 48_000);
    assert!((o.peak(0.0, 1.0) - 0.8).abs() < 1e-6);
    assert!((o.peak(0.62, 0.63) - 0.8).abs() < 1e-6);
    assert_eq!(o.peak(0.0, 0.5), 0.0);
    assert_eq!(o.peak(2.0, 3.0), 0.0);
}

#[test]
fn stereo_frames_are_counted_once() {
    let s = vec![0.25f32; 2 * 4_410];
    let o = Overview::build(&s, 2, 44_100);
    assert!((o.duration() - 0.1).abs() < 1e-9);
    assert!((o.peak(0.01, 0.02) - 0.25).abs() < 1e-6);
}
