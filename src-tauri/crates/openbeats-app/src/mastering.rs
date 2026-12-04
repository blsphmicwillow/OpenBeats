//! Export mastering targets (`src/lib/mastering.ts`): shelf tilt, glue
//! compressor, loudness match and limiter, then a safety trim to the ceiling.

use openbeats_audio::dsp::{Biquad, Compressor};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    /// Approximate integrated loudness in LUFS.
    pub lufs: f32,
    /// True-peak ceiling in dBFS.
    pub ceiling: f32,
    pub low: f32,
    pub high: f32,
    pub threshold: f32,
    pub ratio: f32,
}

#[allow(clippy::too_many_arguments)]
const fn t(
    id: &'static str,
    name: &'static str,
    blurb: &'static str,
    lufs: f32,
    ceiling: f32,
    low: f32,
    high: f32,
    threshold: f32,
    ratio: f32,
) -> Target {
    Target {
        id,
        name,
        blurb,
        lufs,
        ceiling,
        low,
        high,
        threshold,
        ratio,
    }
}

pub const TARGETS: [Target; 5] = [
    t(
        "none",
        "None",
        "Bounce the mix exactly as it plays.",
        0.0,
        -1.0,
        0.0,
        0.0,
        0.0,
        1.0,
    ),
    t(
        "spotify",
        "Spotify",
        "Streaming-safe −14 LUFS, −1 dBTP, gentle glue.",
        -14.0,
        -1.0,
        0.5,
        1.0,
        -18.0,
        2.5,
    ),
    t(
        "club",
        "Club",
        "Loud and forward, −9 LUFS with tight low end.",
        -9.0,
        -0.3,
        1.5,
        0.5,
        -14.0,
        4.0,
    ),
    t(
        "soundcloud",
        "SoundCloud",
        "−13 LUFS with a softer limiter for lossy playback.",
        -13.0,
        -1.2,
        0.5,
        0.8,
        -17.0,
        3.0,
    ),
    t(
        "youtube",
        "YouTube",
        "−14 LUFS and a −1 dBTP ceiling for video.",
        -14.0,
        -1.0,
        0.3,
        0.8,
        -18.0,
        2.5,
    ),
];

pub fn profile(id: &str) -> Target {
    TARGETS
        .iter()
        .copied()
        .find(|t| t.id == id)
        .unwrap_or(TARGETS[0])
}

fn rms(samples: &[f32]) -> f32 {
    let stride = (samples.len() / 400_000).max(1);
    let (mut sum, mut count) = (0.0f64, 0usize);
    for s in samples.iter().step_by(stride) {
        sum += (*s as f64) * (*s as f64);
        count += 1;
    }
    (sum / count.max(1) as f64).sqrt() as f32
}

/// The web's naive loudness estimate: RMS in dB minus 0.7.
pub fn lufs_of(samples: &[f32]) -> f32 {
    20.0 * rms(samples).max(1e-6).log10() - 0.7
}

/// Masters interleaved stereo in place. `none` leaves the audio untouched.
pub fn master(samples: &mut [f32], sample_rate: f32, id: &str) {
    let p = profile(id);
    if p.id == "none" || samples.is_empty() {
        return;
    }
    let gain = 10f32
        .powf((p.lufs - lufs_of(samples)) / 20.0)
        .clamp(0.25, 4.0);
    // Compressor attack/release are 0..1 controls: 1 ms + a·300 ms, 20 ms + r·800 ms.
    let glue = |sr| {
        let mut c = Compressor::new(sr);
        c.set_params(p.threshold, p.ratio, 0.007 / 0.3, 0.16 / 0.8, 6.0, 0.0);
        c
    };
    let limit = |sr| {
        let mut c = Compressor::new(sr);
        c.set_params(p.ceiling - 1.0, 20.0, 0.0, 0.06 / 0.8, 0.0, 0.0);
        c
    };
    for ch in 0..2 {
        let mut low = Biquad::low_shelf(sample_rate, 120.0, p.low);
        let mut high = Biquad::high_shelf(sample_rate, 6500.0, p.high);
        let mut comp = glue(sample_rate);
        let mut limiter = limit(sample_rate);
        for s in samples.iter_mut().skip(ch).step_by(2) {
            *s = limiter.process(comp.process(high.process(low.process(*s))) * gain);
        }
    }
    let peak = samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    let ceiling = 10f32.powf(p.ceiling / 20.0);
    if peak > ceiling {
        let scale = ceiling / peak;
        samples.iter_mut().for_each(|s| *s *= scale);
    }
}
