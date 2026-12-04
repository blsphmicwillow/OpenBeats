use openbeats_app::clip_dsp::*;

const SR: u32 = 44_100;

fn tone(hz: f64, amp: f32, secs: f64) -> Vec<f32> {
    (0..(SR as f64 * secs) as usize)
        .map(|i| amp * (2.0 * std::f64::consts::PI * hz * i as f64 / SR as f64).sin() as f32)
        .collect()
}

fn mono(d: Vec<f32>) -> ClipAudio {
    ClipAudio {
        sample_rate: SR,
        channels: vec![d],
    }
}

fn crossings(d: &[f32]) -> usize {
    d.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
}

fn rms(d: &[f32]) -> f64 {
    (d.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / d.len().max(1) as f64).sqrt()
}

/// Energy of one frequency via a single DFT bin (Goertzel-style).
fn level_at(d: &[f32], hz: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * hz / SR as f64;
    let (re, im) = d.iter().enumerate().fold((0.0, 0.0), |(r, i), (n, v)| {
        (
            r + *v as f64 * (w * n as f64).cos(),
            i - *v as f64 * (w * n as f64).sin(),
        )
    });
    (re * re + im * im).sqrt() / d.len() as f64
}

#[test]
fn stretch_changes_length_not_pitch() {
    let a = mono(tone(440.0, 0.5, 1.0));
    let s = time_stretch(&a, 1.5);
    assert_eq!(s.frames(), (SR as f64 * 1.5) as usize);
    let per_sec = |d: &[f32]| crossings(d) as f64 / (d.len() as f64 / SR as f64);
    assert!(
        (per_sec(&s.channels[0]) - 440.0).abs() < 8.0,
        "{}",
        per_sec(&s.channels[0])
    );
    assert_eq!(
        time_stretch(&a, 9.0).frames(),
        SR as usize * 4,
        "clamped to 4x"
    );
}

#[test]
fn pitch_keeps_length_and_moves_frequency() {
    let a = mono(tone(220.0, 0.5, 1.0));
    let up = pitch_shift(&a, 1200.0);
    assert_eq!(up.frames(), a.frames());
    let c = crossings(&up.channels[0]) as f64;
    assert!((c - 440.0).abs() < 10.0, "{c}");
    assert_eq!(pitch_shift(&a, 0.2), a);
}

#[test]
fn gain_polarity_and_dc() {
    let a = mono(vec![0.25, -0.5, 0.1]);
    assert!((amplify(&a, 6.0206).channels[0][1] + 1.0).abs() < 1e-4);
    assert_eq!(invert_polarity(&a).channels[0], vec![-0.25, 0.5, -0.1]);
    let dc = remove_dc_offset(&mono(vec![1.2, 0.8, 1.0]));
    assert!(dc.channels[0].iter().sum::<f32>().abs() < 1e-6);
}

#[test]
fn denoise_learns_from_a_quiet_lead_in_and_refuses_without_one() {
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed as f32 / u32::MAX as f32 - 0.5) * 0.02
    };
    let mut d: Vec<f32> = (0..SR as usize / 2).map(|_| noise()).collect();
    d.extend(tone(440.0, 0.5, 1.0).into_iter().map(|v| v + noise()));
    let clean = reduce_noise(&mono(d.clone()), 18.0, 6.0).unwrap();
    let lead = SR as usize / 4;
    let before = rms(&d[2048..lead]);
    let after = rms(&clean.channels[0][2048..lead]);
    assert!(after < before * 0.3, "{before} -> {after}");
    let body = SR as usize;
    assert!(
        (rms(&clean.channels[0][body..body + 4096]) / rms(&d[body..body + 4096]) - 1.0).abs() < 0.1
    );
    let err = reduce_noise(&mono(tone(440.0, 0.5, 1.0)), 18.0, 6.0).unwrap_err();
    assert_eq!(err, NO_NOISE_PROFILE);
}

#[test]
fn spectral_gain_cuts_only_the_box() {
    let d: Vec<f32> = tone(200.0, 0.3, 1.0)
        .iter()
        .zip(tone(3000.0, 0.3, 1.0))
        .map(|(a, b)| a + b)
        .collect();
    let region = SpectralRegion {
        start_sec: 0.0,
        end_sec: 1.0,
        low_hz: 2000.0,
        high_hz: 4000.0,
        gain_db: -30.0,
    };
    let out = spectral_gain(&mono(d.clone()), &region);
    let mid = 11_025..33_075;
    let (o, i) = (&out.channels[0][mid.clone()], &d[mid]);
    assert!(level_at(o, 3000.0) < level_at(i, 3000.0) * 0.1);
    assert!((level_at(o, 200.0) / level_at(i, 200.0) - 1.0).abs() < 0.05);
}

#[test]
fn spectrogram_shape_and_labels() {
    let s = spectrogram(&mono(tone(1000.0, 0.5, 0.5)), 100);
    assert_eq!((s.columns, s.rows, s.data.len()), (87, 512, 87 * 512));
    let peak_row = (0..s.rows)
        .max_by(|a, b| s.data[40 * 512 + a].total_cmp(&s.data[40 * 512 + b]))
        .unwrap();
    assert_eq!(peak_row, (1000.0 * 1024.0 / SR as f64).round() as usize);
    assert_eq!(
        processed_name("kick.wav", &ClipProcess::Stretch(1.5)),
        "kick (stretch ×1.5).wav"
    );
    assert_eq!(
        processed_name("kick (stretch ×1.5).wav", &ClipProcess::Pitch(-300.0)),
        "kick (pitch -300c).wav"
    );
    assert_eq!(
        processed_name("vox.mp3", &ClipProcess::Amplify(3.0)),
        "vox (+3 dB).wav"
    );
    assert_eq!(label(&ClipProcess::Dc), "DC removed");
    let stereo = ClipAudio::from_interleaved(&[1.0, 2.0, 3.0, 4.0], 2, SR);
    assert_eq!(stereo.channels, vec![vec![1.0, 3.0], vec![2.0, 4.0]]);
    assert_eq!(stereo.interleaved(), vec![1.0, 2.0, 3.0, 4.0]);
}
