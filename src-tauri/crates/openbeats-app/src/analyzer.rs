//! Master metering: BS.1770 loudness, sample peak, correlation and a
//! log-spaced spectrum. Mirrors the web build's `audio/loudness.ts`.

#[derive(Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

fn k_weighting(sr: f64) -> [Biquad; 2] {
    let k = (std::f64::consts::PI * 1681.974450955533 / sr).tan();
    let q = 0.7071752369554196;
    let vh = 10f64.powf(3.999843853973347 / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let a0 = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    let k = (std::f64::consts::PI * 38.13547087602444 / sr).tan();
    let q = 0.5003270373238773;
    let a0 = 1.0 + k / q + k * k;
    let highpass = Biquad {
        b0: 1.0,
        b1: -2.0,
        b2: 1.0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    };
    [shelf, highpass]
}

fn run(input: &[f64], f: Biquad) -> Vec<f64> {
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    input
        .iter()
        .map(|&x| {
            let y = f.b0 * x + f.b1 * x1 + f.b2 * x2 - f.a1 * y1 - f.a2 * y2;
            x2 = x1;
            x1 = x;
            y2 = y1;
            y1 = y;
            y
        })
        .collect()
}

fn weighted(samples: &[f32], sr: f32) -> Vec<f64> {
    let [shelf, hp] = k_weighting(sr as f64);
    let x: Vec<f64> = samples.iter().map(|&s| s as f64).collect();
    run(&run(&x, shelf), hp)
}

fn weighted_power(samples: &[f32], sr: f32, seconds: f32) -> f64 {
    let w = weighted(samples, sr);
    if w.is_empty() {
        return 0.0;
    }
    let count = w.len().min(((sr * seconds).round() as usize).max(1));
    w[w.len() - count..].iter().map(|v| v * v).sum::<f64>() / count as f64
}

pub fn to_lufs(power: f64) -> f64 {
    if power > 0.0 {
        -0.691 + 10.0 * power.log10()
    } else {
        f64::NEG_INFINITY
    }
}

fn block_power(left: &[f32], right: &[f32], sr: f32) -> f64 {
    weighted_power(left, sr, 0.4) + weighted_power(right, sr, 0.4)
}

pub fn block_loudness(left: &[f32], right: &[f32], sr: f32) -> f64 {
    to_lufs(block_power(left, right, sr))
}

const ABSOLUTE_GATE: f64 = -70.0;
const RELATIVE_GATE: f64 = 10.0;
const SHORT_TERM_BLOCKS: usize = 30;
const MAX_BLOCKS: usize = 108_000;

fn gated(powers: &[f64]) -> f64 {
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let audible: Vec<f64> = powers
        .iter()
        .copied()
        .filter(|&p| to_lufs(p) > ABSOLUTE_GATE)
        .collect();
    if audible.is_empty() {
        return f64::NEG_INFINITY;
    }
    let gate = to_lufs(mean(&audible)) - RELATIVE_GATE;
    let kept: Vec<f64> = audible.into_iter().filter(|&p| to_lufs(p) > gate).collect();
    if kept.is_empty() {
        f64::NEG_INFINITY
    } else {
        to_lufs(mean(&kept))
    }
}

/// Running loudness: one 400 ms block per push.
#[derive(Default)]
pub struct LoudnessMeter {
    blocks: Vec<f64>,
}

impl LoudnessMeter {
    pub fn push(&mut self, left: &[f32], right: &[f32], sr: f32) {
        self.blocks.push(block_power(left, right, sr));
        if self.blocks.len() > MAX_BLOCKS {
            let extra = self.blocks.len() - MAX_BLOCKS;
            self.blocks.drain(..extra);
        }
    }
    pub fn reset(&mut self) {
        self.blocks.clear();
    }
    pub fn momentary(&self) -> f64 {
        to_lufs(self.blocks.last().copied().unwrap_or(0.0))
    }
    pub fn short_term(&self) -> f64 {
        let recent = &self.blocks[self.blocks.len().saturating_sub(SHORT_TERM_BLOCKS)..];
        if recent.is_empty() {
            return f64::NEG_INFINITY;
        }
        to_lufs(recent.iter().sum::<f64>() / recent.len() as f64)
    }
    pub fn integrated(&self) -> f64 {
        gated(&self.blocks)
    }
}

/// Gated integrated loudness of a whole buffer (400 ms blocks, 100 ms hop).
pub fn integrated_loudness(left: &[f32], right: &[f32], sr: f32) -> f64 {
    let (l, r) = (weighted(left, sr), weighted(right, sr));
    let n = l.len().min(r.len());
    let block = ((sr * 0.4).round() as usize).max(1);
    let hop = ((sr * 0.1).round() as usize).max(1);
    let mut sums = vec![0.0; n + 1];
    for i in 0..n {
        sums[i + 1] = sums[i] + l[i] * l[i] + r[i] * r[i];
    }
    let mut powers = Vec::new();
    let mut end = block.min(n);
    while end <= n && n > 0 {
        let start = end.saturating_sub(block);
        powers.push((sums[end] - sums[start]) / (end - start) as f64);
        if end == n {
            break;
        }
        end = (end + hop).min(n);
    }
    gated(&powers)
}

pub fn peak_db(samples: &[f32]) -> f64 {
    let peak = samples.iter().fold(0f32, |a, s| a.max(s.abs())) as f64;
    if peak > 0.0 {
        20.0 * peak.log10()
    } else {
        f64::NEG_INFINITY
    }
}

pub fn correlation(left: &[f32], right: &[f32]) -> f64 {
    let (mut lr, mut ll, mut rr) = (0.0f64, 0.0f64, 0.0f64);
    for (&l, &r) in left.iter().zip(right) {
        let (l, r) = (l as f64, r as f64);
        lr += l * r;
        ll += l * l;
        rr += r * r;
    }
    if ll > 0.0 && rr > 0.0 {
        lr / (ll * rr).sqrt()
    } else {
        0.0
    }
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * std::f64::consts::PI / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (ang * k as f64).sin_cos();
                let (a, b) = (start + k, start + k + len / 2);
                let tr = re[b] * c - im[b] * s;
                let ti = re[b] * s + im[b] * c;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        len <<= 1;
    }
}

/// Peak magnitude in dBFS for `bands` log-spaced bands from 20 Hz up.
pub fn spectrum_db(samples: &[f32], sr: f32, bands: usize) -> Vec<f64> {
    let mut size = 1;
    while size * 2 <= samples.len().min(8192) {
        size *= 2;
    }
    let mut re = vec![0.0; size];
    let mut im = vec![0.0; size];
    let offset = samples.len() - size.min(samples.len());
    let mut window_sum = 0.0;
    for (i, slot) in re.iter_mut().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / size as f64).cos();
        window_sum += w;
        *slot = samples.get(offset + i).copied().unwrap_or(0.0) as f64 * w;
    }
    if size >= 2 {
        fft(&mut re, &mut im);
    }
    let bins = size / 2;
    let mag: Vec<f64> = (0..bins)
        .map(|k| 2.0 * re[k].hypot(im[k]) / window_sum.max(1e-9))
        .collect();
    let (low, high) = (20.0f64, (sr as f64 / 2.0).min(20_000.0));
    let bin_hz = sr as f64 / size.max(1) as f64;
    (0..bands)
        .map(|b| {
            let f0 = low * (high / low).powf(b as f64 / bands as f64);
            let f1 = low * (high / low).powf((b + 1) as f64 / bands as f64);
            let k0 = ((f0 / bin_hz).floor() as usize).max(1);
            let k1 = ((f1 / bin_hz).ceil() as usize)
                .max(k0)
                .min(bins.saturating_sub(1));
            let best = (k0..=k1)
                .filter_map(|k| mag.get(k))
                .fold(0.0f64, |a, &m| a.max(m));
            if best > 0.0 {
                20.0 * best.log10()
            } else {
                f64::NEG_INFINITY
            }
        })
        .collect()
}

/// Splits an interleaved stereo buffer.
pub fn split(interleaved: &[f32]) -> (Vec<f32>, Vec<f32>) {
    interleaved.chunks_exact(2).map(|f| (f[0], f[1])).unzip()
}
