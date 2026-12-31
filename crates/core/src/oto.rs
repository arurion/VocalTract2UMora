//! UTAU oto.ini entry. Times are in milliseconds.

#[derive(Debug, Clone, PartialEq)]
pub struct OtoEntry {
    pub wav: String,
    pub alias: String,
    /// Left blank (offset).
    pub offset: f64,
    /// Fixed (consonant) region.
    pub consonant: f64,
    /// Right blank; negative values are measured rightward from `offset` (`-(keep_end - offset)`),
    /// positive values leftward from the end of the WAV.
    pub cutoff: f64,
    /// Preutterance.
    pub preutterance: f64,
    pub overlap: f64,
}

impl OtoEntry {
    /// `wav=alias,offset,consonant,cutoff,preutterance,overlap`
    pub fn to_line(&self) -> String {
        format!(
            "{}={},{:.1},{:.1},{:.1},{:.1},{:.1}",
            self.wav, self.alias, self.offset, self.consonant, self.cutoff, self.preutterance, self.overlap
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_line() {
        let e = OtoEntry {
            wav: "ka.wav".into(), alias: "か".into(), offset: 10.0,
            consonant: 90.0, cutoff: -200.0, preutterance: 60.0, overlap: 20.0,
        };
        assert_eq!(e.to_line(), "ka.wav=か,10.0,90.0,-200.0,60.0,20.0");
    }
}

// ---------------------------------------------------------------------------------------
// Oto parameters from the physical events of a rendered mora
// ---------------------------------------------------------------------------------------

use crate::mora::{Manner, MoraTiming};
use crate::render::Rendered;

/// Physical moments of a rendered mora (seconds from the start of the file).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OtoEvents {
    /// First audible sound of the consonant (burst, frication, murmur ...).
    pub sound_s: f64,
    /// End of the closure (plosives, affricates, taps, nasals).
    pub release_s: Option<f64>,
    /// The vocal folds start to vibrate (strongly) after the consonant.
    pub voicing_onset_s: Option<f64>,
    /// The vowel has begun: the point where the consonant ends and the note starts.
    pub vowel_onset_s: f64,
    /// The previous sound ends and this mora's consonant begins (closure of the tract, or the
    /// start of the articulatory movement): the VC boundary of a VCV / CVVC unit.
    pub vowel_end_s: f64,
    /// Level of the steady vowel (RMS), the reference for the thresholds.
    pub vowel_rms: f64,
}

/// UTAU oto.ini times in milliseconds (`cutoff` is negative: `-width_from_offset`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OtoTimes {
    pub offset: f64,
    pub consonant: f64,
    pub cutoff: f64,
    pub preutterance: f64,
    pub overlap: f64,
}

/// Short-time RMS envelope with a 5 ms window every 1 ms.
fn envelope(audio: &[f64], fs: f64) -> Vec<f64> {
    let win = (0.005 * fs) as usize;
    let hop = (0.001 * fs) as usize;
    let mut env = vec![];
    let mut i = 0;
    while i + win <= audio.len() {
        env.push((audio[i..i + win].iter().map(|v| v * v).sum::<f64>() / win as f64).sqrt());
        i += hop;
    }
    env
}

pub const CLOSURE_AREA_CM2: f64 = 0.05;

/// Finds the events of a rendered mora from the traces and the audio.
pub fn detect_events(r: &Rendered, timing: &MoraTiming, manner: Manner, voiced: bool) -> OtoEvents {
    let fs = r.sample_rate;
    let env = envelope(&r.audio, fs);
    let time_of = |k: usize| k as f64 * 0.001 + 0.0025; // centre of the window
    // Level of the steady vowel: middle of the vowel hold.
    let (v0, v1) = (timing.consonant_end + 0.15, timing.total - 0.12);
    let vowel: Vec<f64> = env.iter().enumerate().filter(|(k, _)| time_of(*k) >= v0 && time_of(*k) <= v1).map(|(_, e)| *e).collect();
    let vowel_rms = if vowel.is_empty() { 1e-9 } else { vowel.iter().sum::<f64>() / vowel.len() as f64 };

    // First audible sound after the lung pressure starts.
    let sound_threshold = 0.08 * vowel_rms;
    let audible = env.iter().enumerate().find(|(k, e)| time_of(*k) >= timing.pressure_on && time_of(*k) <= timing.total && **e >= sound_threshold).map(|(k, _)| time_of(k));
    let audible = audible.unwrap_or(timing.consonant_end);

    // Closure: the first time the narrowest section is below the threshold, until it opens.
    let mut release_s = None;
    let mut closed_seen = false;
    let mut closure_start_s = None;
    for t in &r.traces {
        if t.t_s < timing.pressure_on - 0.05 { continue; }
        if t.t_s > timing.total { break; } // stay inside this mora's window (it may be one of many)
        if t.min_area_cm2 < CLOSURE_AREA_CM2 {
            if !closed_seen { closure_start_s = Some(t.t_s); }
            closed_seen = true;
        } else if closed_seen { release_s = Some(t.t_s); break; }
    }
    // The articulators start to move when the mora begins (pressure_on is 30 ms earlier).
    let vowel_end_s = closure_start_s.unwrap_or(timing.pressure_on + 0.03 + 0.015);

    // Voicing: strong vibration of the vocal folds after the consonant.
    let steady_amp = {
        let a: Vec<f64> = r.traces.iter().filter(|t| t.t_s >= v0 && t.t_s <= v1).map(|t| t.glottal_amplitude_cm).collect();
        if a.is_empty() { 1.0 } else { a.iter().sum::<f64>() / a.len() as f64 }
    };
    let from = release_s.unwrap_or(timing.pressure_on);
    let voicing_onset_s = r.traces.iter()
        .find(|t| t.t_s >= from && t.t_s <= timing.total && t.glottal_amplitude_cm >= 0.5 * steady_amp && t.lung_pressure_dpa > 1000.0)
        .map(|t| t.t_s);

    // The moment of the note start (preutterance) and of the first sound, by manner.
    let rel = release_s.unwrap_or(timing.consonant_end);
    let voice = voicing_onset_s.unwrap_or(timing.consonant_end);
    let (sound_s, vowel_onset_s) = match manner {
        Manner::Plosive if !voiced => (rel - 0.005, voice.max(rel)),
        Manner::Plosive => (rel - 0.010, rel + 0.020),
        Manner::Affricate => (rel - 0.005, voice.max(rel)),
        Manner::Tap => (rel - 0.015, rel + 0.010),
        Manner::Nasal => (audible, rel + 0.010),
        Manner::Fricative if !voiced => (audible, voice),
        Manner::Fricative => (audible, timing.consonant_end + 0.01),
        Manner::Glottal => (audible, voice),
        Manner::Glide => (audible, timing.consonant_end + 0.01),
        Manner::None | Manner::Rest => (audible, audible + 0.02),
    };
    let sound_s = sound_s.max(0.0);
    let vowel_onset_s = vowel_onset_s.max(sound_s + 0.010);
    OtoEvents { sound_s, release_s, voicing_onset_s, vowel_onset_s, vowel_end_s, vowel_rms }
}

/// Events of a moraic nasal ん that occupies `start_s..end_s` of the file. With a closure
/// (n, m, ng) the "note start" is the moment the tract closes, i.e. where the previous vowel
/// ends, as for a VC unit; the nasalised vowel N has no closure, so it is placed shortly after
/// the start of its gesture, when the velum is open. `vowel_rms` is the level of the nasal.
pub fn detect_moraic_nasal(r: &Rendered, start_s: f64, end_s: f64, closing: bool) -> OtoEvents {
    let env = envelope(&r.audio, r.sample_rate);
    let time_of = |k: usize| k as f64 * 0.001 + 0.0025;
    let closure_s = if closing {
        r.traces.iter().filter(|t| t.t_s >= start_s - 0.05 && t.t_s <= end_s).find(|t| t.min_area_cm2 < CLOSURE_AREA_CM2).map(|t| t.t_s)
    } else {
        None
    };
    let onset = closure_s.unwrap_or(start_s + 0.03);
    let (v0, v1) = (onset + 0.04, end_s - 0.02);
    let level: Vec<f64> = env.iter().enumerate().filter(|(k, _)| time_of(*k) >= v0 && time_of(*k) <= v1).map(|(_, e)| *e).collect();
    let vowel_rms = if level.is_empty() { 1e-9 } else { level.iter().sum::<f64>() / level.len() as f64 };
    OtoEvents { sound_s: (onset - 0.03).max(0.0), release_s: closure_s, voicing_onset_s: None, vowel_onset_s: onset, vowel_end_s: onset, vowel_rms }
}

/// Steady part of the vowel that is kept after the note start (ms).
pub const STEADY_VOWEL_MS: f64 = 250.0;
/// Left blank before the first sound (ms).
pub const LEFT_MARGIN_MS: f64 = 20.0;

/// oto.ini times from the events. `total_s` is the length of the file.
pub fn compute_oto(e: &OtoEvents, total_s: f64) -> OtoTimes {
    compute_oto_steady(e, total_s, STEADY_VOWEL_MS)
}

/// Like `compute_oto`, with the length of the steady part that is kept after the note start
/// (`steady_ms`): the right blank is placed so that the segment ends there.
pub fn compute_oto_steady(e: &OtoEvents, total_s: f64, steady_ms: f64) -> OtoTimes {
    compute_oto_from(e, total_s, steady_ms, (e.sound_s * 1000.0 - LEFT_MARGIN_MS).max(0.0))
}

/// Part of the previous vowel that a VCV / VC unit starts with (ms).
pub const VC_LEAD_MS: f64 = 110.0;

/// Oto of a VCV unit ("a か"): the segment starts inside the previous vowel (`VC_LEAD_MS`
/// before the consonant begins, but not before `floor_s`, e.g. the steady part of that vowel)
/// and the note starts, as for a CV, where the consonant ends.
pub fn compute_oto_vcv(e: &OtoEvents, total_s: f64, steady_ms: f64, floor_s: f64) -> OtoTimes {
    let offset = (e.vowel_end_s * 1000.0 - VC_LEAD_MS).max(floor_s * 1000.0).max(0.0);
    compute_oto_from(e, total_s, steady_ms, offset)
}

/// Oto of a VC unit ("a k"): from inside the previous vowel to the end of the consonant that
/// is part of it (the closure of a plosive, nasal, affricate or tap, up to the vowel for
/// fricatives); the following vowel is not part of the segment. The note starts where the
/// vowel ends, i.e. at the beginning of the consonant; the overlap is a third of that.
pub fn compute_oto_vc(e: &OtoEvents, total_s: f64, floor_s: f64) -> OtoTimes {
    let total_ms = total_s * 1000.0;
    let offset = (e.vowel_end_s * 1000.0 - VC_LEAD_MS).max(floor_s * 1000.0).max(0.0);
    let preutterance = (e.vowel_end_s * 1000.0 - offset).max(1.0);
    let overlap = (preutterance / 3.0).clamp(1.0, 40.0).min(preutterance - 0.5).max(0.0);
    let vc_end_s = e.release_s.unwrap_or(e.vowel_onset_s - 0.01).max(e.vowel_end_s + 0.02);
    let keep_end = (vc_end_s * 1000.0).min(total_ms - 10.0).max(offset + preutterance + 15.0).min(total_ms);
    // In UTAU oto.ini, a negative cutoff (right blank) is measured rightward from `offset`.
    let cutoff = -(keep_end - offset).max(0.0);
    let consonant = (preutterance + 40.0).min((keep_end - offset - 5.0).max(preutterance)).max(preutterance);
    OtoTimes { offset, consonant, cutoff, preutterance, overlap }
}

fn compute_oto_from(e: &OtoEvents, total_s: f64, steady_ms: f64, offset: f64) -> OtoTimes {
    let total_ms = total_s * 1000.0;
    let preutterance = (e.vowel_onset_s * 1000.0 - offset).max(1.0);
    let overlap = (preutterance / 3.0).clamp(5.0, 40.0).min(preutterance - 1.0).max(0.0);
    // The fixed (not stretched) region reaches a little into the vowel.
    let mut consonant = preutterance + 30.0;
    // The right blank keeps a steady vowel of `steady_ms` after the note start.
    let keep_end = (offset + preutterance + steady_ms).min(total_ms - 60.0).max(offset + consonant + 50.0).min(total_ms);
    // In UTAU oto.ini, a negative cutoff (right blank) is measured rightward from `offset`.
    let cutoff = -(keep_end - offset).max(0.0);
    consonant = consonant.min((keep_end - offset - 20.0).max(preutterance));
    OtoTimes { offset, consonant, cutoff, preutterance, overlap }
}

impl OtoTimes {
    pub fn to_entry(&self, wav: &str, alias: &str) -> OtoEntry {
        OtoEntry { wav: wav.to_string(), alias: alias.to_string(), offset: self.offset, consonant: self.consonant, cutoff: self.cutoff, preutterance: self.preutterance, overlap: self.overlap }
    }
}

#[cfg(test)]
mod oto_event_tests {
    use super::*;
    use crate::consonant::ConsonantEditor;
    use crate::mora::{build_mora, consonant_table, MoraOptions};
    use crate::render::{render_score, RenderOptions};
    use crate::speaker::Speaker;

    fn mora_events(c: &str, v: &str) -> (OtoEvents, OtoTimes, f64) {
        let sp = Speaker::from_xml(include_str!("../../../resources/JD3.speaker")).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let t = consonant_table();
        let spec = t.iter().find(|x| x.symbol == c).unwrap();
        let (score, timing) = build_mora(spec, v, &MoraOptions::default());
        let r = render_score(&sp, &ed, &score, &RenderOptions::default());
        let ev = detect_events(&r, &timing, spec.manner, spec.voiced);
        let oto = compute_oto(&ev, timing.total);
        (ev, oto, timing.total)
    }

    #[test]
    fn a_voiceless_stop_has_burst_before_voicing_and_consistent_oto() {
        let (ev, oto, total) = mora_events("k", "a");
        let rel = ev.release_s.expect("closure release");
        let voice = ev.voicing_onset_s.expect("voicing onset");
        let vot_ms = (voice - rel) * 1000.0;
        println!("k: sound {:.3} release {rel:.3} voicing {voice:.3} (VOT {vot_ms:.0} ms) vowel {:.3}; {oto:?}", ev.sound_s, ev.vowel_onset_s);
        assert!(ev.sound_s <= rel && rel <= ev.vowel_onset_s, "ordering");
        assert!(vot_ms > 15.0 && vot_ms < 120.0, "VOT {vot_ms}");
        // The oto fields are ordered like UTAU expects them.
        assert!(oto.offset >= 0.0 && oto.offset < ev.sound_s * 1000.0 + 1e-9);
        assert!(oto.overlap < oto.preutterance && oto.preutterance < oto.consonant, "{oto:?}");
        assert!(oto.cutoff < 0.0 && oto.consonant < -oto.cutoff && oto.offset - oto.cutoff <= total * 1000.0 + 1e-9, "{oto:?} of {} ms", total * 1000.0);
        // The preutterance lands on the voicing onset (the note start).
        assert!((oto.offset + oto.preutterance - ev.vowel_onset_s * 1000.0).abs() < 1.0);
    }

    #[test]
    fn a_voiceless_stop_reaches_the_vowel_quickly_after_the_burst() {
        // Reference recordings reach full vowel level ~30 ms after the release. The closure
        // itself is silent, so this is measured from the first sound (the burst).
        let (ke, k, _) = mora_events("k", "a");
        let part_ms = (ke.vowel_onset_s - ke.sound_s) * 1000.0;
        println!("k burst-to-vowel {part_ms:.0} ms (pre {:.0})", k.preutterance);
        assert!(part_ms < 60.0, "slow attack after the burst: {part_ms} ms");
    }


    #[test]
    fn a_fricative_starts_with_noise_long_before_voicing() {
        let (ev, oto, _) = mora_events("s", "a");
        assert!(ev.release_s.is_none(), "no closure for /s/");
        assert!(ev.vowel_onset_s - ev.sound_s > 0.05, "frication lasts {:.0} ms", (ev.vowel_onset_s - ev.sound_s) * 1000.0);
        assert!(oto.preutterance > 60.0, "{oto:?}");
    }
}
