//! The on-device helpers: Fix My Mix (`lib/analysis.ts`), Inspire Me
//! (`lib/theory.ts`) and Hum to Melody (`audio/hum.ts`). No model and no
//! network: an FFT pass, music theory tables and autocorrelation.

// ---- Fix My Mix ----

/// (key, label shown in the bands list, low Hz, high Hz)
pub const BANDS: [(&str, &str, f64, f64); 7] = [
    ("sub", "Sub 20–60", 20.0, 60.0),
    ("bass", "Bass 60–140", 60.0, 140.0),
    ("lowmid", "Low-mid", 140.0, 400.0),
    ("mid", "Mid", 400.0, 1500.0),
    ("highmid", "High-mid", 1500.0, 5000.0),
    ("high", "High", 5000.0, 10000.0),
    ("air", "Air", 10000.0, 20000.0),
];

/// Typical energy share per band for a balanced mix, in dB.
const BAND_TARGETS: [f64; 7] = [-14.0, -13.0, -9.5, -6.5, -9.0, -13.0, -18.0];
/// The eq10 effect's band centres.
pub const EQ_CENTERS: [f64; 10] = [
    31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info,
    Warn,
    Fix,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub id: &'static str,
    pub severity: Severity,
    pub title: &'static str,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MixReport {
    pub peak_db: f64,
    pub rms_db: f64,
    pub loudness: f64,
    pub crest: f64,
    pub stereo: f64,
    pub clip_percent: f64,
    /// Energy share per `BANDS` entry, in dB (≤ 0).
    pub bands: [f64; 7],
    /// Ten graphic-EQ gains in dB.
    pub eq: [f64; 10],
    pub findings: Vec<Finding>,
    pub suggestion: String,
}

impl MixReport {
    pub fn has(&self, id: &str) -> bool {
        self.findings.iter().any(|f| f.id == id)
    }
}

/// Radix-2 FFT, in place (`re.len()` is a power of two).
fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        let (wr, wi) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for k in 0..len / 2 {
                let (a, b) = (i + k, i + k + len / 2);
                let vr = re[b] * cr - im[b] * ci;
                let vi = re[b] * ci + im[b] * cr;
                re[b] = re[a] - vr;
                im[b] = im[a] - vi;
                re[a] += vr;
                im[a] += vi;
                let ncr = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = ncr;
            }
        }
        len <<= 1;
    }
}

fn db(v: f64) -> f64 {
    20.0 * v.max(1e-9).log10()
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Measures an interleaved stereo render (`analyzeBuffer`).
pub fn analyze(stereo: &[f32], sample_rate: u32) -> MixReport {
    let n = stereo.len() / 2;
    let left = |i: usize| stereo.get(i * 2).copied().unwrap_or(0.0) as f64;
    let right = |i: usize| stereo.get(i * 2 + 1).copied().unwrap_or(0.0) as f64;
    let (mut peak, mut sum_sq, mut clipped) = (0.0f64, 0.0, 0usize);
    let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
    let stride = (n / 400_000).max(1);
    let mut i = 0;
    while i < n {
        let (l, r) = (left(i), right(i));
        let m = l.abs().max(r.abs());
        peak = peak.max(m);
        if m > 0.999 {
            clipped += 1;
        }
        sum_sq += (l * l + r * r) / 2.0;
        lr += l * r;
        ll += l * l;
        rr += r * r;
        i += stride;
    }
    let count = n.div_ceil(stride).max(1);
    let rms = (sum_sq / count as f64).sqrt();
    let peak_db = db(peak);
    let rms_db = db(rms);
    let loudness = (rms_db - 0.7).max(-60.0);
    let crest = peak_db - rms_db;
    let stereo_corr = if ll > 0.0 && rr > 0.0 {
        lr / (ll * rr).sqrt()
    } else {
        1.0
    };

    // Average spectrum over up to 48 evenly spaced windows.
    const SIZE: usize = 2048;
    let frames = (n / SIZE).clamp(1, 48);
    let mut energy = vec![0.0f64; SIZE / 2];
    let bin_hz = sample_rate as f64 / SIZE as f64;
    let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
    for f in 0..frames {
        let start = ((f as f64 / frames as f64) * n.saturating_sub(SIZE) as f64).floor() as usize;
        for k in 0..SIZE {
            let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * k as f64 / (SIZE - 1) as f64).cos();
            re[k] = (left(start + k) + right(start + k)) * 0.5 * w;
            im[k] = 0.0;
        }
        fft(&mut re, &mut im);
        for b in 1..SIZE / 2 {
            energy[b] += re[b].hypot(im[b]);
        }
    }
    let mut band_energy = [0.0f64; 7];
    for (i, (_, _, lo, hi)) in BANDS.iter().enumerate() {
        band_energy[i] = (1..SIZE / 2)
            .filter(|b| {
                let hz = *b as f64 * bin_hz;
                hz >= *lo && hz < *hi
            })
            .map(|b| energy[b])
            .sum();
    }
    let total: f64 = band_energy.iter().sum();
    let mut bands = [0.0; 7];
    for i in 0..7 {
        bands[i] = 10.0 * ((band_energy[i] + 1e-12) / (total + 1e-12)).log10();
    }
    let mut eq = [0.0; 10];
    for (i, hz) in EQ_CENTERS.iter().enumerate() {
        let band = BANDS
            .iter()
            .position(|(_, _, lo, hi)| hz >= lo && hz < hi)
            .unwrap_or(BANDS.len() - 1);
        let delta = bands[band] - BAND_TARGETS[band];
        let shaped = if delta.abs() < 2.0 { 0.0 } else { delta };
        eq[i] = round1((-shaped * 0.45).clamp(-6.0, 6.0));
    }

    let mut findings = Vec::new();
    if peak_db > -0.2 {
        findings.push(Finding {
            id: "clip",
            severity: Severity::Fix,
            title: "The master is clipping",
            detail: format!(
                "Peak is {peak_db:.1} dBFS with {clipped} samples over full scale. I would pull the master back 1.5 dB and set the limiter ceiling to −1 dB."
            ),
        });
    }
    if crest < 8.0 && rms_db > -12.0 {
        findings.push(Finding {
            id: "squash",
            severity: Severity::Warn,
            title: "The mix is over-compressed",
            detail: format!(
                "Crest factor is {crest:.1} dB, which is dense even for club music. Try easing the bus compressor threshold by 3 dB before adding more limiting."
            ),
        });
    }
    let ratio = |a: f64, b: f64| 10.0 * ((a + 1e-12) / (b + 1e-12)).log10();
    let low = ratio(
        band_energy[0] + band_energy[1],
        band_energy[3] + band_energy[4],
    );
    let high = ratio(
        band_energy[4] + band_energy[5],
        band_energy[2] + band_energy[3],
    );
    if low > 5.0 {
        findings.push(Finding {
            id: "lowend",
            severity: Severity::Fix,
            title: "Kick and bass are fighting in the low end",
            detail: format!(
                "Low end is {low:.1} dB above the midrange. I would trim 60–120 Hz and give the kick a short sidechain dip on the bass bus."
            ),
        });
    }
    if high > 2.0 {
        findings.push(Finding {
            id: "harsh",
            severity: Severity::Fix,
            title: "The highs are harsh",
            detail: format!(
                "High-mid and top are {high:.1} dB above the body of the mix. A cut over 1.5–5 kHz smooths it without dulling the air band."
            ),
        });
    }
    if stereo_corr.abs() < 0.15 && rms_db > -30.0 {
        findings.push(Finding {
            id: "mono",
            severity: Severity::Warn,
            title: "The mix is nearly mono",
            detail: "Left and right are almost identical. Wider pads or a short stereo delay on the lead opens the image without touching the low end.".into(),
        });
    }
    if rms_db < -20.0 {
        findings.push(Finding {
            id: "quiet",
            severity: Severity::Warn,
            title: "The master is quiet",
            detail: format!(
                "Integrated level is about {loudness:.0} LUFS. A mastering target will bring it up without crushing transients."
            ),
        });
    }
    if findings.is_empty() {
        eq = [0.0; 10];
        findings.push(Finding {
            id: "clean",
            severity: Severity::Info,
            title: "Nothing is fighting for space",
            detail: "Balance, crest factor and stereo width all look healthy. No corrective EQ is needed; a 0.5 dB high shelf is optional for air.".into(),
        });
    }
    let weighted: f64 = eq.iter().map(|g| g.abs()).sum();
    let suggestion = if weighted < 1.0 {
        "The mix is balanced — no corrective EQ needed.".to_string()
    } else {
        let parts: Vec<String> = eq
            .iter()
            .zip(EQ_CENTERS)
            .filter(|(g, _)| g.abs() >= 0.5)
            .take(4)
            .map(|(g, hz)| format!("{}{g:.1} dB at {hz} Hz", if *g > 0.0 { "+" } else { "" }))
            .collect();
        format!("I would apply a {}.", parts.join(", "))
    };
    MixReport {
        peak_db,
        rms_db,
        loudness,
        crest,
        stereo: stereo_corr,
        clip_percent: clipped as f64 / count as f64 * 100.0,
        bands,
        eq,
        findings,
        suggestion,
    }
}

// ---- Inspire Me ----

pub const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];
pub const MODES: [&str; 5] = ["minor", "major", "dorian", "mixolydian", "phrygian"];
/// (id, label)
pub const MOODS: [(&str, &str); 5] = [
    ("dark", "Dark"),
    ("uplifting", "Uplifting"),
    ("dreamy", "Dreamy"),
    ("aggressive", "Aggressive"),
    ("chill", "Chill"),
];

fn scale(mode: &str) -> [i32; 7] {
    match mode {
        "major" => [0, 2, 4, 5, 7, 9, 11],
        "dorian" => [0, 2, 3, 5, 7, 9, 10],
        "mixolydian" => [0, 2, 4, 5, 7, 9, 10],
        "phrygian" => [0, 1, 3, 5, 7, 8, 10],
        _ => [0, 2, 3, 5, 7, 8, 10],
    }
}

/// (bpm, degree patterns, sevenths)
fn mood(id: &str) -> (u32, [[usize; 4]; 3], bool) {
    match id {
        "uplifting" => (126, [[0, 4, 5, 3], [0, 5, 3, 4], [0, 3, 4, 5]], false),
        "dreamy" => (96, [[0, 5, 3, 4], [0, 3, 0, 4], [0, 4, 5, 2]], true),
        "aggressive" => (150, [[0, 1, 5, 6], [0, 6, 5, 6], [0, 3, 1, 6]], false),
        "chill" => (88, [[0, 3, 5, 4], [0, 5, 1, 4], [0, 2, 5, 4]], true),
        _ => (140, [[0, 5, 3, 4], [0, 3, 5, 4], [0, 6, 5, 4]], true),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chord {
    pub pitches: Vec<i32>,
    pub name: String,
    pub start: f64,
    pub len: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Progression {
    pub chords: Vec<Chord>,
    pub bpm: u32,
    pub scale: String,
}

fn chord_name(p: &[i32], seventh: bool) -> String {
    let letter = NOTE_NAMES[p[0].rem_euclid(12) as usize];
    let third = p[1] - p[0];
    let minor = if third == 3 { "m" } else { "" };
    if !seventh {
        return format!("{letter}{minor}");
    }
    if third == 4 && p[3] - p[0] == 11 {
        return format!("{letter}maj7");
    }
    format!("{letter}{minor}7")
}

/// Four voice-led chords in `root` (0–11) and `mode`, shaped by `mood`.
pub fn generate_progression(root: i32, mode: &str, mood_id: &str, seed: u32) -> Progression {
    let bars = 4;
    let (bpm, patterns, seventh) = mood(mood_id);
    let degrees = patterns[seed as usize % patterns.len()];
    let sc = scale(mode);
    let pick = |d: usize| root + 12 * (d / 7) as i32 + sc[d % 7];
    let chords = (0..bars)
        .map(|i| {
            let d = degrees[i % 4];
            let mut pitches = vec![pick(d), pick(d + 2), pick(d + 4)];
            if seventh {
                pitches.push(pick(d + 6));
            }
            Chord {
                name: chord_name(&pitches, seventh),
                pitches,
                start: i as f64 * 16.0,
                len: 16.0,
            }
        })
        .collect();
    Progression {
        chords,
        bpm,
        scale: format!("{} {mode}", NOTE_NAMES[root.rem_euclid(12) as usize]),
    }
}

/// (pitch, start, len, vel) notes for the piano roll.
pub type NoteSpec = (f64, f64, f64, f64);

pub fn progression_notes(chords: &[Chord]) -> Vec<NoteSpec> {
    chords
        .iter()
        .flat_map(|c| {
            c.pitches
                .iter()
                .map(move |p| (*p as f64, c.start, (c.len - 1.0).max(2.0), 0.8))
        })
        .collect()
}

pub fn bass_line(chords: &[Chord]) -> Vec<NoteSpec> {
    chords
        .iter()
        .map(|c| {
            (
                ((c.pitches[0] - 12).max(24)) as f64,
                c.start,
                (c.len - 2.0).max(2.0),
                0.85,
            )
        })
        .collect()
}

// ---- Hum to Melody ----

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HumFrame {
    pub time: f64,
    pub hz: f64,
    pub clarity: f64,
    pub level: f64,
}

/// Pitch and clarity of one window by autocorrelation (65 Hz – 1 kHz).
fn autocorrelate(buf: &[f32], rate: f64) -> (f64, f64) {
    let rms =
        (buf.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / buf.len().max(1) as f64).sqrt();
    if rms < 0.008 {
        return (0.0, 0.0);
    }
    let threshold = 0.2 * rms;
    let mut start = 0;
    let mut end = buf.len() - 1;
    while start < end && (buf[start] as f64).abs() < threshold {
        start += 1;
    }
    while end > start && (buf[end] as f64).abs() < threshold {
        end -= 1;
    }
    let s = &buf[start..end];
    if s.len() < 128 {
        return (0.0, 0.0);
    }
    let corr = |lag: usize| -> f64 {
        (0..s.len().saturating_sub(lag))
            .map(|i| s[i] as f64 * s[i + lag] as f64)
            .sum()
    };
    let max_lag = (s.len() - 1).min((rate / 65.0) as usize);
    let min_lag = ((rate / 1000.0) as usize).max(2);
    let (mut best_lag, mut best) = (None, 0.0);
    for lag in min_lag..=max_lag {
        let c = corr(lag);
        if c > best {
            best = c;
            best_lag = Some(lag);
        }
    }
    let Some(lag) = best_lag else {
        return (0.0, 0.0);
    };
    let (y1, y3) = (corr(lag - 1), corr(lag + 1));
    let denom = 2.0 * (2.0 * best - y1 - y3);
    let offset = if denom != 0.0 { (y3 - y1) / denom } else { 0.0 };
    let lag = lag as f64 + offset.clamp(-1.0, 1.0);
    let energy: f64 = s.iter().map(|v| (*v as f64).powi(2)).sum();
    (rate / lag, (best / energy.max(1e-9)).min(1.0))
}

/// Tracks pitch over a recording, one 2048-sample window per 1/60 s (the
/// web tracker reads the analyser once per animation frame).
pub fn track_pitch(samples: &[f32], rate: u32, channels: u16) -> Vec<HumFrame> {
    let ch = channels.max(1) as usize;
    let mono: Vec<f32> = samples
        .chunks(ch)
        .map(|f| f.iter().sum::<f32>() / ch as f32)
        .collect();
    let hop = (rate as usize / 60).max(1);
    let mut frames = Vec::new();
    let mut at = 0;
    while at + 2048 <= mono.len() {
        let win = &mono[at..at + 2048];
        let level = (win.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / 2048.0).sqrt();
        let (hz, clarity) = autocorrelate(win, rate as f64);
        frames.push(HumFrame {
            time: (at + 2048) as f64 / rate as f64,
            hz,
            clarity,
            level,
        });
        at += hop;
    }
    frames
}

/// Merges a pitch contour into quantised notes (`humToNotes`, snap 1 step).
pub fn hum_to_notes(frames: &[HumFrame], bpm: f64) -> Vec<NoteSpec> {
    let step_sec = 60.0 / bpm / 4.0;
    let mut notes = Vec::new();
    let midi = |hz: f64| (69.0 + 12.0 * (hz / 440.0).log2()).round();
    let emit = |c: &(f64, f64, f64, f64), notes: &mut Vec<NoteSpec>, vel: Option<f64>| {
        let (m, from, to, level) = *c;
        if to - from >= 0.1 {
            let start = (from / step_sec).round();
            let end = (to / step_sec).round();
            notes.push((
                m.clamp(24.0, 108.0),
                start,
                (end - start).max(1.0),
                vel.unwrap_or((0.45 + level * 3.0).clamp(0.35, 1.0)),
            ));
        }
    };
    // (midi, from, to, level)
    let mut current: Option<(f64, f64, f64, f64)> = None;
    for f in frames
        .iter()
        .filter(|f| f.hz > 60.0 && f.hz < 1200.0 && f.clarity > 0.5 && f.level > 0.008)
    {
        let m = midi(f.hz);
        match current.as_mut() {
            Some(c) if (m - c.0).abs() <= 1.0 && f.time - c.2 <= 0.12 => {
                c.2 = f.time;
                c.3 = c.3.max(f.level);
            }
            _ => {
                if let Some(c) = current {
                    emit(&c, &mut notes, None);
                }
                current = Some((m, f.time, f.time, f.level));
            }
        }
    }
    if let Some(c) = current {
        emit(&c, &mut notes, Some(0.8));
    }
    notes
}

pub fn note_label(pitch: f64) -> String {
    let p = pitch as i32;
    format!(
        "{}{}",
        NOTE_NAMES[p.rem_euclid(12) as usize],
        p.div_euclid(12) - 1
    )
}
