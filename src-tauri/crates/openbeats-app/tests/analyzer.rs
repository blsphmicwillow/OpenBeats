use openbeats_app::analyzer::*;

fn sine(hz: f32, amp: f32, sr: f32, secs: f32) -> Vec<f32> {
    (0..(sr * secs) as usize)
        .map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / sr).sin())
        .collect()
}

#[test]
fn full_scale_1k_sine_in_both_channels_reads_about_minus_three_lufs() {
    // A 0 dBFS 997 Hz sine in one channel is -3.01 LUFS; in both it is ~0.
    let s = sine(997.0, 1.0, 48_000.0, 3.0);
    let one = integrated_loudness(&s, &vec![0.0; s.len()], 48_000.0);
    assert!((one + 3.01).abs() < 0.1, "{one}");
    let mut m = LoudnessMeter::default();
    m.push(&s, &s, 48_000.0);
    assert!(m.momentary().abs() < 0.2, "{}", m.momentary());
    assert!(m.integrated().abs() < 0.2);
    m.reset();
    assert!(m.integrated().is_infinite());
}

#[test]
fn silence_is_gated_out() {
    let z = vec![0.0; 48_000];
    assert!(integrated_loudness(&z, &z, 48_000.0).is_infinite());
}

#[test]
fn peak_correlation_and_spectrum() {
    let s = sine(1000.0, 0.5, 48_000.0, 0.2);
    assert!((peak_db(&s) + 6.02).abs() < 0.05);
    assert!((correlation(&s, &s) - 1.0).abs() < 1e-9);
    let inv: Vec<f32> = s.iter().map(|v| -v).collect();
    assert!((correlation(&s, &inv) + 1.0).abs() < 1e-9);
    let bands = spectrum_db(&s, 48_000.0, 96);
    let loudest = bands
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .unwrap()
        .0;
    let centre = 20.0 * (20_000f64 / 20.0).powf((loudest as f64 + 0.5) / 96.0);
    assert!((centre / 1000.0 - 1.0).abs() < 0.1, "{centre}");
    assert!((bands[loudest] + 6.0).abs() < 1.5, "{}", bands[loudest]);
    let (l, r) = split(&[1.0, 2.0, 3.0, 4.0]);
    assert_eq!((l, r), (vec![1.0, 3.0], vec![2.0, 4.0]));
}
