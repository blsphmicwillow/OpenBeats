//! Destructive audio clip processing: stretch, pitch, noise reduction,
//! spectral gain, amplify, polarity and DC. Mirrors `src/audio/clipDsp.ts`.

use std::f64::consts::PI;

pub const MIN_STRETCH: f64 = 0.25;
pub const MAX_STRETCH: f64 = 4.0;
pub const MAX_PITCH_CENTS: f64 = 2400.0;
pub const NO_NOISE_PROFILE: &str =
    "the clip has no quiet section to learn the noise from — it needs a pause or a lead-in";

/// Planar audio: one buffer per channel.
#[derive(Clone, Debug, PartialEq)]
pub struct ClipAudio {
    pub sample_rate: u32,
    pub channels: Vec<Vec<f32>>,
}

impl ClipAudio {
    pub fn from_interleaved(samples: &[f32], channels: usize, sample_rate: u32) -> Self {
        let ch = channels.max(1);
        let mut out = vec![Vec::with_capacity(samples.len() / ch); ch];
        for frame in samples.chunks_exact(ch) {
            for (c, s) in frame.iter().enumerate() {
                out[c].push(*s);
            }
        }
        Self {
            sample_rate,
            channels: out,
        }
    }

    pub fn interleaved(&self) -> Vec<f32> {
        let n = self.frames();
        let mut out = Vec::with_capacity(n * self.channels.len());
        for i in 0..n {
            for c in &self.channels {
                out.push(c[i]);
            }
        }
        out
    }

    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    fn map(&self, f: impl Fn(&[f32]) -> Vec<f32>) -> Self {
        Self {
            sample_rate: self.sample_rate,
            channels: self.channels.iter().map(|c| f(c)).collect(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpectralRegion {
    pub start_sec: f64,
    pub end_sec: f64,
    pub low_hz: f64,
    pub high_hz: f64,
    pub gain_db: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ClipProcess {
    Spectral(SpectralRegion),
    Stretch(f64),
    Pitch(f64),
    Denoise {
        reduction_db: f64,
        sensitivity_db: f64,
    },
    Amplify(f64),
    Invert,
    Dc,
}

pub fn amplify(a: &ClipAudio, db: f64) -> ClipAudio {
    let g = 10f64.powf(db / 20.0) as f32;
    a.map(|d| d.iter().map(|s| s * g).collect())
}

pub fn invert_polarity(a: &ClipAudio) -> ClipAudio {
    a.map(|d| d.iter().map(|s| -s).collect())
}

pub fn remove_dc_offset(a: &ClipAudio) -> ClipAudio {
    a.map(|d| {
        if d.is_empty() {
            return Vec::new();
        }
        let mean = (d.iter().map(|&s| s as f64).sum::<f64>() / d.len() as f64) as f32;
        d.iter().map(|s| s - mean).collect()
    })
}

fn hann(size: usize) -> Vec<f64> {
    (0..size)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / size as f64).cos())
        .collect()
}

/// WSOLA time stretch: `ratio` > 1 is longer. Pitch is kept.
pub fn time_stretch(a: &ClipAudio, ratio: f64) -> ClipAudio {
    let r = ratio.clamp(MIN_STRETCH, MAX_STRETCH);
    let in_len = a.frames();
    if in_len == 0 || (r - 1.0).abs() < 1e-6 {
        return a.clone();
    }
    let sr = a.sample_rate as f64;
    let size = 64usize.max(2 * ((0.04 * sr) / 2.0).round() as usize);
    let synth_hop = size / 2;
    let analysis_hop = synth_hop as f64 / r;
    let tolerance = 8i64.max((0.01 * sr).round() as i64);
    let out_len = 1usize.max((in_len as f64 * r).round() as usize);
    let window = hann(size);
    let mut mono = vec![0f32; in_len];
    for ch in &a.channels {
        for (m, s) in mono.iter_mut().zip(ch) {
            *m += s;
        }
    }
    let at = |d: &[f32], i: i64| {
        if i >= 0 && (i as usize) < d.len() {
            d[i as usize]
        } else {
            0.0
        }
    };
    let correlate = |x: i64, y: i64, stride: usize| -> f64 {
        (0..size)
            .step_by(stride)
            .map(|i| at(&mono, x + i as i64) as f64 * at(&mono, y + i as i64) as f64)
            .sum()
    };
    let mut out = vec![vec![0f64; out_len + size]; a.channels.len()];
    let mut norm = vec![0f64; out_len + size];
    let mut prev: i64 = 0;
    let frame_count = out_len.div_ceil(synth_hop) + 1;
    for k in 0..frame_count {
        let out_pos = k * synth_hop;
        let nominal = (k as f64 * analysis_hop).round() as i64;
        let mut pos = nominal;
        if k > 0 {
            let target = prev + synth_hop as i64;
            let lo = 0.max(nominal - tolerance);
            let hi = (in_len as i64 - 1).min(nominal + tolerance);
            let mut best = f64::NEG_INFINITY;
            let mut p = lo;
            while p <= hi {
                let score = correlate(target, p, 8);
                if score > best {
                    best = score;
                    pos = p;
                }
                p += 4;
            }
            let coarse = pos;
            let mut fine = f64::NEG_INFINITY;
            for p in lo.max(coarse - 4)..=hi.min(coarse + 4) {
                let score = correlate(target, p, 2);
                if score > fine {
                    fine = score;
                    pos = p;
                }
            }
        }
        prev = pos;
        for (i, w) in window.iter().enumerate() {
            let o = out_pos + i;
            if o >= norm.len() {
                break;
            }
            norm[o] += w;
            for (c, ch) in a.channels.iter().enumerate() {
                out[c][o] += w * at(ch, pos + i as i64) as f64;
            }
        }
    }
    let channels = out
        .into_iter()
        .map(|d| {
            (0..out_len)
                .map(|i| {
                    if norm[i] > 1e-3 {
                        (d[i] / norm[i]) as f32
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    ClipAudio {
        sample_rate: a.sample_rate,
        channels,
    }
}

/// Catmull-Rom resample to an exact length.
pub fn resample_to_length(d: &[f32], length: usize) -> Vec<f32> {
    if d.is_empty() || length == 0 {
        return vec![0.0; length];
    }
    let step = d.len() as f64 / length as f64;
    let at = |i: i64| d[i.clamp(0, d.len() as i64 - 1) as usize] as f64;
    (0..length)
        .map(|n| {
            let x = n as f64 * step;
            let i = x.floor() as i64;
            let t = x - i as f64;
            let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            (p1 + 0.5
                * t
                * (p2 - p0
                    + t * (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3 + t * (3.0 * (p1 - p2) + p3 - p0))))
                as f32
        })
        .collect()
}

/// Pitch shift in cents, keeping the length: stretch, then resample.
pub fn pitch_shift(a: &ClipAudio, cents: f64) -> ClipAudio {
    let c = cents.clamp(-MAX_PITCH_CENTS, MAX_PITCH_CENTS);
    if c.abs() < 0.5 || a.frames() == 0 {
        return a.clone();
    }
    let stretched = time_stretch(a, 2f64.powf(c / 1200.0));
    let len = a.frames();
    stretched.map(|d| resample_to_length(d, len))
}

pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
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
        let angle = if inverse { 2.0 } else { -2.0 } * PI / len as f64;
        let (wr, wi) = (angle.cos(), angle.sin());
        for i in (0..n).step_by(len) {
            let (mut cr, mut ci) = (1.0, 0.0);
            for j in 0..len / 2 {
                let (a, b) = (i + j, i + j + len / 2);
                let tr = re[b] * cr - im[b] * ci;
                let ti = re[b] * ci + im[b] * cr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
                let next = cr * wr - ci * wi;
                ci = cr * wi + ci * wr;
                cr = next;
            }
        }
        len <<= 1;
    }
    if inverse {
        for v in re.iter_mut().chain(im.iter_mut()) {
            *v /= n as f64;
        }
    }
}

const STFT: usize = 2048;

/// Mirrors the positive bins so an inverse FFT is real.
fn mirror(re: &mut [f64], im: &mut [f64], b: usize) {
    if b > 0 && b < STFT / 2 {
        re[STFT - b] = re[b];
        im[STFT - b] = -im[b];
    }
}

/// Spectral gating from a noise profile learnt from the quietest frames.
pub fn reduce_noise(
    a: &ClipAudio,
    reduction_db: f64,
    sensitivity_db: f64,
) -> Result<ClipAudio, String> {
    let share = 0.1;
    let len = a.frames();
    let (size, hop) = (STFT, STFT / 4);
    if len < size {
        return Ok(a.clone());
    }
    let window = hann(size);
    let bins = size / 2 + 1;
    let frame_count = (len + size).div_ceil(hop);
    let start = -(size as i64);
    let floor = 10f64.powf(-reduction_db.max(0.0) / 20.0);
    let threshold = 10f64.powf(sensitivity_db / 20.0);
    let analyse = |d: &[f32]| {
        let mut mags = Vec::with_capacity(frame_count);
        let mut spectra = Vec::with_capacity(frame_count);
        for f in 0..frame_count {
            let offset = start + (f * hop) as i64;
            let mut re: Vec<f64> = (0..size)
                .map(|i| {
                    let idx = offset + i as i64;
                    if idx >= 0 && (idx as usize) < len {
                        d[idx as usize] as f64 * window[i]
                    } else {
                        0.0
                    }
                })
                .collect();
            let mut im = vec![0.0; size];
            fft(&mut re, &mut im, false);
            mags.push((0..bins).map(|b| re[b].hypot(im[b])).collect::<Vec<f64>>());
            spectra.push((re, im));
        }
        (mags, spectra)
    };
    let mut per: Vec<_> = a.channels.iter().map(|c| analyse(c)).collect();
    let mut energies: Vec<(usize, f64, bool)> = (0..frame_count)
        .map(|f| {
            let e: f64 = per
                .iter()
                .map(|(m, _)| m[f].iter().map(|v| v * v).sum::<f64>())
                .sum();
            let offset = start + (f * hop) as i64;
            (f, e, offset >= 0 && offset as usize + size <= len)
        })
        .collect();
    let usable: Vec<_> = energies
        .iter()
        .copied()
        .filter(|&(_, e, inside)| inside && e > 0.0)
        .collect();
    if !usable.is_empty() {
        energies = usable;
    }
    energies.sort_by(|x, y| x.1.total_cmp(&y.1));
    let quiet = &energies[..1.max((energies.len() as f64 * share) as usize)];
    let median = energies[energies.len() / 2].1;
    let quiet_mean = quiet.iter().map(|q| q.1).sum::<f64>() / quiet.len() as f64;
    if quiet_mean * 10.0 >= median {
        return Err(NO_NOISE_PROFILE.into());
    }
    let channels = per
        .iter_mut()
        .map(|(mags, spectra)| {
            let mut profile = vec![0.0; bins];
            for &(f, _, _) in quiet {
                for (p, m) in profile.iter_mut().zip(&mags[f]) {
                    *p += m;
                }
            }
            for p in &mut profile {
                *p = *p / quiet.len() as f64 * threshold;
            }
            let mut out = vec![0.0; len + 2 * size];
            let mut norm = vec![0.0; len + 2 * size];
            let mut prev = vec![1.0; bins];
            for f in 0..frame_count {
                let raw: Vec<f64> = (0..bins)
                    .map(|b| if mags[f][b] > profile[b] { 1.0 } else { floor })
                    .collect();
                let gain: Vec<f64> = (0..bins)
                    .map(|b| {
                        let lo = b.saturating_sub(2);
                        let hi = (b + 2).min(bins - 1);
                        let target = raw[lo..=hi].iter().sum::<f64>() / (hi - lo + 1) as f64;
                        if target >= prev[b] {
                            target
                        } else {
                            prev[b] + (target - prev[b]) * 0.5
                        }
                    })
                    .collect();
                let (re, im) = &mut spectra[f];
                for b in 0..bins {
                    re[b] *= gain[b];
                    im[b] *= gain[b];
                    mirror(re, im, b);
                }
                prev = gain;
                fft(re, im, true);
                for i in 0..size {
                    out[f * hop + i] += re[i] * window[i];
                    norm[f * hop + i] += window[i] * window[i];
                }
            }
            (0..len)
                .map(|i| {
                    if norm[i + size] > 1e-6 {
                        (out[i + size] / norm[i + size]) as f32
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    Ok(ClipAudio {
        sample_rate: a.sample_rate,
        channels,
    })
}

/// Boosts or cuts a time × frequency box, with soft edges.
pub fn spectral_gain(a: &ClipAudio, region: &SpectralRegion) -> ClipAudio {
    let len = a.frames();
    let (size, hop) = (STFT, STFT / 4);
    if len == 0 {
        return a.clone();
    }
    let sr = a.sample_rate as f64;
    let low = region.low_hz.min(region.high_hz).max(0.0);
    let high = region.low_hz.max(region.high_hz);
    let (t0, t1) = (
        region.start_sec.min(region.end_sec),
        region.start_sec.max(region.end_sec),
    );
    let target = 10f64.powf(region.gain_db / 20.0);
    let window = hann(size);
    let bins = size / 2 + 1;
    let frame_count = (len + size).div_ceil(hop);
    let start = -(size as i64);
    let (fade, octave) = (0.025, 1.0 / 6.0);
    let smooth = |x: f64| 0.5 - 0.5 * (PI * x.clamp(0.0, 1.0)).cos();
    let time_weight =
        |sec: f64| smooth((sec - (t0 - fade)) / fade) * smooth(((t1 + fade) - sec) / fade);
    let freq_weight: Vec<f64> = (0..bins)
        .map(|b| {
            let f = (b as f64 * sr / size as f64).max(1.0);
            let below = (f / low.max(1.0)).log2();
            let above = (high.max(1.0) / f).log2();
            let low_edge = if low <= 0.0 {
                1.0
            } else {
                smooth((below + octave) / octave)
            };
            low_edge * smooth((above + octave) / octave)
        })
        .collect();
    let channels = a
        .channels
        .iter()
        .map(|d| {
            let mut out = vec![0.0; len + 2 * size];
            let mut norm = vec![0.0; len + 2 * size];
            for f in 0..frame_count {
                let offset = start + (f * hop) as i64;
                let tw = time_weight((offset as f64 + size as f64 / 2.0) / sr);
                let mut re: Vec<f64> = (0..size)
                    .map(|i| {
                        let idx = offset + i as i64;
                        if idx >= 0 && (idx as usize) < len {
                            d[idx as usize] as f64 * window[i]
                        } else {
                            0.0
                        }
                    })
                    .collect();
                let mut im = vec![0.0; size];
                if tw > 0.0 {
                    fft(&mut re, &mut im, false);
                    for b in 0..bins {
                        let g = 1.0 + (target - 1.0) * tw * freq_weight[b];
                        re[b] *= g;
                        im[b] *= g;
                        mirror(&mut re, &mut im, b);
                    }
                    fft(&mut re, &mut im, true);
                }
                for i in 0..size {
                    out[f * hop + i] += re[i] * window[i];
                    norm[f * hop + i] += window[i] * window[i];
                }
            }
            (0..len)
                .map(|i| {
                    if norm[i + size] > 1e-6 {
                        (out[i + size] / norm[i + size]) as f32
                    } else {
                        0.0
                    }
                })
                .collect()
        })
        .collect();
    ClipAudio {
        sample_rate: a.sample_rate,
        channels,
    }
}

/// dB magnitudes, `columns × rows` (rows = 512 bins up to Nyquist).
pub struct Spectrogram {
    pub columns: usize,
    pub rows: usize,
    pub data: Vec<f32>,
    pub sample_rate: u32,
    pub duration_sec: f64,
}

pub fn spectrogram(a: &ClipAudio, max_columns: usize) -> Spectrogram {
    let len = a.frames();
    let size = 1024;
    let rows = size / 2;
    let columns = len.div_ceil(256).clamp(1, max_columns.max(1));
    let mut data = vec![-120f32; columns * rows];
    let window = hann(size);
    let gain = 2.0 / (size as f64 * 0.5 * a.channels.len().max(1) as f64);
    for c in 0..columns {
        let centre = (((c as f64 + 0.5) / columns as f64) * len as f64).round() as i64;
        let offset = centre - size as i64 / 2;
        let mut re: Vec<f64> = (0..size)
            .map(|i| {
                let idx = offset + i as i64;
                let v: f64 = if idx >= 0 && (idx as usize) < len {
                    a.channels.iter().map(|ch| ch[idx as usize] as f64).sum()
                } else {
                    0.0
                };
                v * window[i]
            })
            .collect();
        let mut im = vec![0.0; size];
        fft(&mut re, &mut im, false);
        for r in 0..rows {
            let mag = re[r].hypot(im[r]) * gain;
            data[c * rows + r] = if mag > 1e-6 {
                (20.0 * mag.log10()) as f32
            } else {
                -120.0
            };
        }
    }
    Spectrogram {
        columns,
        rows,
        data,
        sample_rate: a.sample_rate,
        duration_sec: len as f64 / a.sample_rate.max(1) as f64,
    }
}

pub fn apply(a: &ClipAudio, process: &ClipProcess) -> Result<ClipAudio, String> {
    Ok(match process {
        ClipProcess::Spectral(r) => spectral_gain(a, r),
        ClipProcess::Stretch(ratio) => time_stretch(a, *ratio),
        ClipProcess::Pitch(cents) => pitch_shift(a, *cents),
        ClipProcess::Denoise {
            reduction_db,
            sensitivity_db,
        } => reduce_noise(a, *reduction_db, *sensitivity_db)?,
        ClipProcess::Amplify(db) => amplify(a, *db),
        ClipProcess::Invert => invert_polarity(a),
        ClipProcess::Dc => remove_dc_offset(a),
    })
}

pub fn label(p: &ClipProcess) -> String {
    let signed = |v: f64, s: String| format!("{}{s}", if v > 0.0 { "+" } else { "" });
    let trim = |v: f64, places: usize| {
        let s = format!("{v:.places$}");
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s
        }
    };
    match p {
        ClipProcess::Spectral(r) => format!(
            "spectral {}",
            signed(r.gain_db, format!("{} dB", r.gain_db.round()))
        ),
        ClipProcess::Stretch(r) => format!("stretch ×{}", trim(*r, 3)),
        ClipProcess::Pitch(c) => format!("pitch {}", signed(*c, format!("{}c", c.round()))),
        ClipProcess::Denoise { .. } => "denoised".into(),
        ClipProcess::Amplify(db) => signed(*db, format!("{} dB", trim(*db, 1))),
        ClipProcess::Invert => "inverted".into(),
        ClipProcess::Dc => "DC removed".into(),
    }
}

/// `kick.wav` → `kick (stretch ×1.5).wav`; an earlier label is replaced.
pub fn processed_name(original: &str, p: &ClipProcess) -> String {
    let mut base = original.to_string();
    if let Some((stem, ext)) = base.rsplit_once('.') {
        if (2..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) {
            base = stem.to_string();
        }
    }
    // Drop earlier labels: any trailing " (…)" groups this module wrote.
    while let Some(open) = base.rfind(" (") {
        let inner = &base[open + 2..base.len().saturating_sub(1)];
        let ours = base.ends_with(')')
            && (inner.starts_with("spectral ")
                || inner.starts_with("stretch ×")
                || inner.starts_with("pitch ")
                || inner == "denoised"
                || inner == "inverted"
                || inner == "DC removed"
                || inner.ends_with(" dB"));
        if !ours {
            break;
        }
        base.truncate(open);
    }
    format!("{base} ({}).wav", label(p))
}

/// Decodes a Playlist clip's media as planar audio.
pub fn clip_audio(project: &crate::model::Project, clip_id: &str) -> Result<ClipAudio, String> {
    let clip = project
        .audio_clips
        .iter()
        .find(|c| c["id"] == clip_id)
        .ok_or("that audio clip no longer exists")?;
    let r = &clip["media_ref"];
    let ext = crate::media::extension(
        r["name"].as_str().unwrap_or(""),
        r["mime"].as_str().unwrap_or(""),
    )?;
    let d = crate::media::decoded(r["hash"].as_str().unwrap_or_default(), &ext)?;
    Ok(ClipAudio::from_interleaved(
        &d.samples,
        d.channels as usize,
        d.sample_rate,
    ))
}

/// Processes a clip's whole source file and caches the result as a float WAV.
pub fn render_process(
    project: &crate::model::Project,
    clip_id: &str,
    process: &ClipProcess,
) -> Result<crate::media::Imported, String> {
    let audio = clip_audio(project, clip_id)?;
    let out = apply(&audio, process)?;
    let name = project
        .audio_clips
        .iter()
        .find(|c| c["id"] == clip_id)
        .and_then(|c| c["media_ref"]["name"].as_str())
        .unwrap_or("clip.wav")
        .to_string();
    let wav = openbeats_audio::export::wav_f32_bytes(
        &out.interleaved(),
        out.sample_rate,
        out.channels.len() as u16,
    );
    crate::media::import_bytes(&processed_name(&name, process), wav)
}

impl crate::model::Project {
    /// Points the clip at its processed audio; a stretch scales its timing.
    pub fn apply_processed(
        &mut self,
        clip_id: &str,
        process: &ClipProcess,
        file: &crate::media::Imported,
    ) {
        let Some(clip) = self.audio_clips.iter_mut().find(|c| c["id"] == clip_id) else {
            return;
        };
        let Some(m) = clip.as_object_mut() else {
            return;
        };
        m.insert("media_ref".into(), file.media_ref.clone());
        m.insert("name".into(), file.name.clone().into());
        m.insert("sample_id".into(), crate::model::uid("smp").into());
        if let ClipProcess::Stretch(ratio) = process {
            let r = ratio.clamp(MIN_STRETCH, MAX_STRETCH);
            for key in ["length_ticks", "source_offset_ticks", "fade_in", "fade_out"] {
                let v = m.get(key).and_then(|v| v.as_f64()).unwrap_or(0.0);
                let scaled = (v * r).round();
                m.insert(
                    key.into(),
                    if key == "length_ticks" {
                        scaled.max(1.0)
                    } else {
                        scaled.max(0.0)
                    }
                    .into(),
                );
            }
        }
    }
}
