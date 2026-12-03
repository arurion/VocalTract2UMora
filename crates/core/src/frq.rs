// SPDX-License-Identifier: GPL-3.0-or-later
//! UTAU frequency table (`*_wav.frq`, `FREQ0003`) writer.
//!
//! Layout (all integers and floats little-endian):
//! - `0..8`:   `"FREQ0003"`
//! - `8..12`:  `u32` samples per frame (256)
//! - `12..20`: `f64` average f0 over voiced frames (0.0 if none)
//! - `20..36`: 16-byte creator tag (`"VT2UMora\0..."`)
//! - `36..40`: `u32` number of frames `N = samples.len() / 256`
//! - `40..`:   `N` pairs of `(f0_hz: f64, amplitude: f64)`

use crate::render::TraceSample;

pub const FRQ_PER_SAMPLES: usize = 256;
pub const VOICED_GLOTTAL_AMPLITUDE_CM: f64 = 0.01;
const CREATOR_TAG: &[u8; 16] = b"VT2UMora\0\0\0\0\0\0\0\0";

/// Returns `<stem>_wav.frq` for a WAV filename such as `001_ka.wav`.
pub fn frq_file_name(wav_name: &str) -> String {
    match wav_name.strip_suffix(".wav") {
        Some(stem) => format!("{stem}_wav.frq"),
        None => format!("{wav_name}_wav.frq"),
    }
}

fn is_voiced_trace(tr: &TraceSample) -> bool {
    tr.glottal_amplitude_cm >= VOICED_GLOTTAL_AMPLITUDE_CM
        && tr.lung_pressure_dpa > 0.0
        && tr.f0_hz.is_finite()
        && tr.f0_hz > 0.0
}

/// Builds a `FREQ0003` binary from normalized mono samples (`-1..1`) and render traces.
pub fn build_frq_from_traces(samples: &[f64], sample_rate: f64, traces: &[TraceSample]) -> Vec<u8> {
    let count = samples.len() / FRQ_PER_SAMPLES;
    let fs = if sample_rate > 0.0 { sample_rate } else { 44100.0 };
    let frame_dt = FRQ_PER_SAMPLES as f64 / fs;

    let mut f0_vals = Vec::with_capacity(count);
    let mut amp_vals = Vec::with_capacity(count);
    let mut ti = 0usize;
    let mut voiced_sum = 0.0f64;
    let mut voiced_count = 0usize;

    for i in 0..count {
        let t0 = i as f64 * frame_dt;
        let t1 = (i + 1) as f64 * frame_dt;
        while ti < traces.len() && traces[ti].t_s < t0 {
            ti += 1;
        }
        let mut j = ti;
        let mut f_sum = 0.0f64;
        let mut f_cnt = 0usize;
        let mut in_win = 0usize;
        while j < traces.len() && traces[j].t_s < t1 {
            let tr = &traces[j];
            in_win += 1;
            if is_voiced_trace(tr) {
                f_sum += tr.f0_hz;
                f_cnt += 1;
            }
            j += 1;
        }
        let f0 = if f_cnt > 0 {
            f_sum / f_cnt as f64
        } else if in_win == 0 && !traces.is_empty() {
            let mid = 0.5 * (t0 + t1);
            let cand = [ti.checked_sub(1), Some(ti).filter(|&k| k < traces.len())]
                .into_iter()
                .flatten()
                .map(|k| &traces[k])
                .min_by(|a, b| (a.t_s - mid).abs().partial_cmp(&(b.t_s - mid).abs()).unwrap_or(std::cmp::Ordering::Equal));
            match cand {
                Some(tr) if (tr.t_s - mid).abs() <= frame_dt && is_voiced_trace(tr) => tr.f0_hz,
                _ => 0.0,
            }
        } else {
            0.0
        };
        if f0 > 0.0 {
            voiced_sum += f0;
            voiced_count += 1;
        }
        let chunk = &samples[i * FRQ_PER_SAMPLES..(i + 1) * FRQ_PER_SAMPLES];
        let amp = chunk.iter().map(|s| s.abs()).sum::<f64>() / FRQ_PER_SAMPLES as f64;
        f0_vals.push(f0);
        amp_vals.push(amp);
    }

    let frq_avg = if voiced_count > 0 { voiced_sum / voiced_count as f64 } else { 0.0 };
    let mut out = Vec::with_capacity(40 + count * 16);
    out.extend_from_slice(b"FREQ0003");
    out.extend_from_slice(&(FRQ_PER_SAMPLES as u32).to_le_bytes());
    out.extend_from_slice(&frq_avg.to_le_bytes());
    out.extend_from_slice(CREATOR_TAG);
    out.extend_from_slice(&(count as u32).to_le_bytes());
    for (f0, amp) in f0_vals.into_iter().zip(amp_vals) {
        out.extend_from_slice(&f0.to_le_bytes());
        out.extend_from_slice(&amp.to_le_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_freq0003_layout_with_voiced_and_unvoiced_frames() {
        let samples: Vec<f64> = (0..1024)
            .map(|i| if i < 512 { 0.5 } else { 0.02 })
            .collect();
        let fs = 44100.0;
        let traces = vec![
            TraceSample { t_s: 0.002, glottal_amplitude_cm: 0.09, lung_pressure_dpa: 8000.0, f0_hz: 220.0, ..TraceSample::default() },
            TraceSample { t_s: 0.008, glottal_amplitude_cm: 0.09, lung_pressure_dpa: 8000.0, f0_hz: 240.0, ..TraceSample::default() },
            TraceSample { t_s: 0.014, glottal_amplitude_cm: 0.002, lung_pressure_dpa: 8000.0, f0_hz: 240.0, ..TraceSample::default() },
            TraceSample { t_s: 0.020, glottal_amplitude_cm: 0.0, lung_pressure_dpa: 0.0, f0_hz: 240.0, ..TraceSample::default() },
        ];
        let frq = build_frq_from_traces(&samples, fs, &traces);
        assert_eq!(frq.len(), 40 + 4 * 16);
        assert_eq!(&frq[0..8], b"FREQ0003");
        assert_eq!(u32::from_le_bytes(frq[8..12].try_into().unwrap()), 256);
        assert_eq!(&frq[20..28], b"VT2UMora");
        assert_eq!(u32::from_le_bytes(frq[36..40].try_into().unwrap()), 4);
        let avg = f64::from_le_bytes(frq[12..20].try_into().unwrap());
        assert!((avg - 230.0).abs() < 1e-9, "avg={avg}");

        let f0_0 = f64::from_le_bytes(frq[40..48].try_into().unwrap());
        let amp_0 = f64::from_le_bytes(frq[48..56].try_into().unwrap());
        let f0_2 = f64::from_le_bytes(frq[40 + 32..48 + 32].try_into().unwrap());
        let amp_2 = f64::from_le_bytes(frq[48 + 32..56 + 32].try_into().unwrap());
        assert!((f0_0 - 220.0).abs() < 1e-9);
        assert!((amp_0 - 0.5).abs() < 1e-9);
        assert_eq!(f0_2, 0.0);
        assert!((amp_2 - 0.02).abs() < 1e-9);
    }

    #[test]
    fn maps_wav_name_to_utau_frq_name() {
        assert_eq!(frq_file_name("001_ka.wav"), "001_ka_wav.frq");
    }
}
