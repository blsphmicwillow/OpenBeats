//! On-device stem separation by DSP, the same method as `src/audio/stems.ts`:
//! harmonic/percussive median filtering on a 2048-point STFT, then a bass
//! crossover and a centre-panned voice band split the harmonic part.
//! The four masks sum to one, so the stems add back up to the source.

use crate::clip_dsp::{fft, ClipAudio};
use crate::model::{uid, Project, Track};
use std::f64::consts::PI;

pub const STEM_NAMES: [&str; 4] = ["drums", "bass", "vocals", "other"];
pub const STEM_COLORS: [&str; 4] = ["#ff9f43", "#7b8cff", "#ff6b9a", "#4ecdc4"];

const SIZE: usize = 2048;
const HOP: usize = SIZE / 4;
const BINS: usize = SIZE / 2 + 1;
/// Median widths: about 0.2 s across time and 300 Hz across frequency.
const TIME_MEDIAN: usize = 17;
const FREQ_MEDIAN: usize = 17;

/// Raised-cosine step from 0 below `lo` Hz to 1 above `hi` Hz.
fn rise(f: f64, lo: f64, hi: f64) -> f64 {
    if f <= lo {
        0.0
    } else if f >= hi {
        1.0
    } else {
        0.5 - 0.5 * (PI * (f - lo) / (hi - lo)).cos()
    }
}

fn median(values: &mut [f32]) -> f32 {
    let mid = values.len() / 2;
    *values.select_nth_unstable_by(mid, |a, b| a.total_cmp(b)).1
}

struct Frame {
    re: Vec<Vec<f64>>,
    im: Vec<Vec<f64>>,
    mag: Vec<f32>,
    perc: Vec<f32>,
}

/// Splits `audio` into drums, bass, vocals and other, in `STEM_NAMES` order.
pub fn separate(audio: &ClipAudio) -> [ClipAudio; 4] {
    let channels: Vec<&[f32]> = if audio.channels.is_empty() {
        vec![&[]]
    } else {
        audio.channels.iter().map(|c| c.as_slice()).collect()
    };
    let len = channels[0].len();
    let sr = audio.sample_rate.max(1) as f64;
    let window: Vec<f64> = (0..SIZE)
        .map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / SIZE as f64).cos())
        .collect();
    let frame_count = (len + SIZE).div_ceil(HOP);
    let stereo = channels.len() >= 2;

    let mut bass_w = vec![0.0; BINS];
    let mut voice = vec![0.0; BINS];
    for b in 0..BINS {
        let f = b as f64 * sr / SIZE as f64;
        bass_w[b] = 1.0 - rise(f, 110.0, 200.0);
        voice[b] = rise(f, 180.0, 300.0) * (1.0 - rise(f, 7000.0, 10000.0));
    }

    let mut outputs = vec![vec![vec![0.0f64; len + 2 * SIZE]; channels.len()]; 4];
    let mut norm = vec![0.0f64; len + 2 * SIZE];

    let analyse = |f: isize| -> Option<Frame> {
        if f < 0 || f as usize >= frame_count {
            return None;
        }
        let offset = f * HOP as isize - SIZE as isize;
        let mut mag = vec![0.0f32; BINS];
        let (mut res, mut ims) = (Vec::new(), Vec::new());
        for data in &channels {
            let mut re = vec![0.0; SIZE];
            let mut im = vec![0.0; SIZE];
            for (n, v) in re.iter_mut().enumerate() {
                let idx = offset + n as isize;
                if idx >= 0 && (idx as usize) < len {
                    *v = data[idx as usize] as f64 * window[n];
                }
            }
            fft(&mut re, &mut im, false);
            for b in 0..BINS {
                mag[b] += re[b].hypot(im[b]) as f32;
            }
            res.push(re);
            ims.push(im);
        }
        // Percussive estimate: median across neighbouring frequencies.
        let hw = FREQ_MEDIAN / 2;
        let mut scratch = [0.0f32; FREQ_MEDIAN];
        let perc = (0..BINS)
            .map(|b| {
                for (k, s) in scratch.iter_mut().enumerate() {
                    let j = (b + k).saturating_sub(hw).min(BINS - 1);
                    *s = mag[j];
                }
                median(&mut scratch)
            })
            .collect();
        Some(Frame {
            re: res,
            im: ims,
            mag,
            perc,
        })
    };

    let half = TIME_MEDIAN / 2;
    let mut ring: std::collections::VecDeque<Option<Frame>> = (0..TIME_MEDIAN)
        .map(|k| analyse(k as isize - half as isize))
        .collect();
    let mut masks = [[0.0f64; BINS]; 4];
    let mut time = [0.0f32; TIME_MEDIAN];
    let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
    for f in 0..frame_count {
        if let Some(centre) = &ring[half] {
            for b in 0..BINS {
                // Harmonic estimate: median across neighbouring frames.
                for (k, t) in time.iter_mut().enumerate() {
                    *t = ring[k].as_ref().map_or(0.0, |fr| fr.mag[b]);
                }
                let harm = median(&mut time) as f64;
                let perc = centre.perc[b] as f64;
                let (h2, p2) = (harm * harm, perc * perc);
                let mp = if h2 + p2 > 1e-20 { p2 / (h2 + p2) } else { 0.0 };
                let mh = 1.0 - mp;
                let centreness = if stereo {
                    let (lr, li) = (centre.re[0][b], centre.im[0][b]);
                    let (rr, ri) = (centre.re[1][b], centre.im[1][b]);
                    let energy = lr * lr + li * li + rr * rr + ri * ri;
                    let sum = (lr + rr).powi(2) + (li + ri).powi(2);
                    // 1 when left and right agree, 0 when opposite or one-sided.
                    let c = if energy > 1e-20 {
                        (sum / (2.0 * energy) - 0.5).max(0.0) * 2.0
                    } else {
                        0.0
                    };
                    c * c
                } else {
                    1.0
                };
                let bass = mh * bass_w[b];
                let vocals = mh * (1.0 - bass_w[b]) * voice[b] * centreness;
                masks[0][b] = mp;
                masks[1][b] = bass;
                masks[2][b] = vocals;
                masks[3][b] = (1.0 - mp - bass - vocals).max(0.0);
            }
            let offset = f * HOP;
            #[allow(clippy::needless_range_loop)] // `c` indexes both the frame and the outputs
            for c in 0..channels.len() {
                for (s, mask) in masks.iter().enumerate() {
                    for b in 0..BINS {
                        re[b] = centre.re[c][b] * mask[b];
                        im[b] = centre.im[c][b] * mask[b];
                        if b > 0 && b < SIZE / 2 {
                            re[SIZE - b] = re[b];
                            im[SIZE - b] = -im[b];
                        }
                    }
                    fft(&mut re, &mut im, true);
                    let out = &mut outputs[s][c];
                    for n in 0..SIZE {
                        out[offset + n] += re[n] * window[n];
                    }
                }
            }
            for n in 0..SIZE {
                norm[offset + n] += window[n] * window[n];
            }
        }
        ring.pop_front();
        ring.push_back(analyse((f + half + 1) as isize));
    }

    let make = |lanes: &Vec<Vec<f64>>| ClipAudio {
        sample_rate: audio.sample_rate,
        channels: lanes
            .iter()
            .map(|data| {
                (0..len)
                    .map(|n| {
                        let w = norm[n + SIZE];
                        if w > 1e-6 {
                            (data[n + SIZE] / w) as f32
                        } else {
                            0.0
                        }
                    })
                    .collect()
            })
            .collect(),
    };
    [
        make(&outputs[0]),
        make(&outputs[1]),
        make(&outputs[2]),
        make(&outputs[3]),
    ]
}

/// A clip's file name without its extension, the stems' base name.
pub fn base_name(clip: &serde_json::Value) -> String {
    let name = clip["media_ref"]["name"]
        .as_str()
        .filter(|n| !n.is_empty())
        .or(clip["name"].as_str())
        .unwrap_or("clip");
    match name.rsplit_once('.') {
        Some((stem, ext))
            if (2..=5).contains(&ext.len()) && ext.chars().all(|c| c.is_ascii_alphanumeric()) =>
        {
            stem.to_string()
        }
        _ => name.to_string(),
    }
}

/// Separates a clip's source and caches each stem as a float WAV.
pub fn render_stems(
    project: &Project,
    clip_id: &str,
) -> Result<Vec<crate::media::Imported>, String> {
    let audio = crate::clip_dsp::clip_audio(project, clip_id)?;
    let clip = project
        .audio_clips
        .iter()
        .find(|c| c["id"] == clip_id)
        .ok_or("that audio clip no longer exists")?;
    let base = base_name(clip);
    separate(&audio)
        .iter()
        .zip(STEM_NAMES)
        .map(|(stem, name)| {
            let wav = openbeats_audio::export::wav_f32_bytes(
                &stem.interleaved(),
                stem.sample_rate,
                stem.channels.len() as u16,
            );
            crate::media::import_bytes(&format!("{base} ({name}).wav"), wav)
        })
        .collect()
}

impl Project {
    /// Replaces a clip with one clip per stem, each on a new coloured track.
    pub fn apply_stems(&mut self, clip_id: &str, files: &[crate::media::Imported]) -> bool {
        let Some(i) = self.audio_clips.iter().position(|c| c["id"] == clip_id) else {
            return false;
        };
        let original = self.audio_clips.remove(i);
        let base = base_name(&original);
        for ((file, name), color) in files.iter().zip(STEM_NAMES).zip(STEM_COLORS) {
            let track = self.tracks.len();
            self.tracks.push(Track {
                id: uid("tr"),
                name: format!("{base} · {name}"),
                color: color.into(),
                mute: false,
                solo: false,
                height: 92.0,
                extra: Default::default(),
            });
            let mut clip = original.clone();
            if let Some(m) = clip.as_object_mut() {
                m.insert("id".into(), uid("ac").into());
                m.insert("sample_id".into(), uid("smp").into());
                m.insert("media_ref".into(), file.media_ref.clone());
                m.insert("name".into(), file.name.clone().into());
                m.insert("track".into(), track.into());
            }
            self.audio_clips.push(clip);
        }
        true
    }
}
