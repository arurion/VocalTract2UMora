// SPDX-License-Identifier: GPL-3.0-or-later
//! Listening samples for the designed-voice presets and a hybrid voicebank with .frq tables.
//!
//!   cargo run --release --example voice_samples -- <out_dir>

use vt2umora_core::batch::{build_voicebank, render_line, BatchOptions, OtoStyle};
use vt2umora_core::consonant::ConsonantEditor;
use vt2umora_core::glottis::VoiceDesign;
use vt2umora_core::kana::split_morae;
use vt2umora_core::speaker::Speaker;

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "samples".to_string());
    std::fs::create_dir_all(&out).expect("out dir");
    let sp = Speaker::from_xml(include_str!("../../../resources/JD3.speaker")).expect("speaker");
    let ed = ConsonantEditor::from_speaker(&sp).expect("consonants");

    let presets: [(&str, VoiceDesign); 4] = [
        ("pressed", VoiceDesign { phonation: -0.8, aspiration_db: -25.0, flutter: 15.0, double_pulsing: 0.02, pulse_skewness: 0.0 }),
        ("modal", VoiceDesign::default()),
        ("breathy", VoiceDesign { phonation: 0.8, aspiration_db: -3.0, flutter: 35.0, double_pulsing: 0.05, pulse_skewness: 0.0 }),
        ("rough", VoiceDesign { phonation: 0.2, aspiration_db: -12.0, flutter: 80.0, double_pulsing: 0.45, pulse_skewness: 0.1 }),
    ];
    let morae = split_morae("あかさたなはまやらわ").expect("morae");
    for (name, voice) in presets {
        let opts = BatchOptions { voice, ..BatchOptions::default() };
        let r = render_line(&sp, &ed, 0, &morae, &opts).expect("render");
        std::fs::write(format!("{out}/{name}.wav"), &r.wav).expect("write wav");
        eprintln!("{name}.wav {} bytes", r.wav.len());
    }

    // A full hybrid bank with the modal voice: .frq tables included, for UTAU playback checks.
    let opts = BatchOptions { style: OtoStyle::Hybrid, ..BatchOptions::default() };
    let rep = build_voicebank(&sp, &ed, &vt2umora_core::lists::kurosu_hybrid_list(), &opts, "VT2UMora").expect("build");
    std::fs::write(format!("{out}/VT2UMora-hybrid.zip"), &rep.zip).expect("write zip");
    eprintln!("bank: {} entries, {} files, {} bytes", rep.entries, rep.files, rep.zip.len());
}
