// SPDX-License-Identifier: GPL-3.0-or-later
//! Batch generation of a UTAU voicebank: a recording list is read line by line, every line is
//! synthesised as one breath, the oto.ini entries follow from the physical events of the
//! simulation, and everything is bundled into a ZIP archive.
//!
//! List format: one recording per line; a line is a run of kana (hiragana or katakana, spaces
//! allowed) spoken in one breath. Lines starting with `#` and empty lines are ignored.
//! A line with a single mora gives the usual one-file-per-mora voicebank; a line with many
//! morae gives a long continuous recording with one oto entry per mora.

use crate::consonant::ConsonantEditor;
use crate::glottis::VoiceDesign;
use crate::kana::{romaji, split_morae, to_shift_jis, Mora};
use crate::mora::{build_sequence, consonant_table, moraic_nasal_symbol, Manner, MoraItem, MoraOptions, MoraTiming};
use crate::oto::{compute_oto, compute_oto_steady, compute_oto_vc, compute_oto_vcv, detect_events, detect_moraic_nasal, OtoEntry, OtoEvents, STEADY_VOWEL_MS};
use crate::render::{render_score, wav_bytes, RenderOptions};
use crate::speaker::Speaker;
use crate::zip::ZipWriter;

/// Kind of voicebank, i.e. the alias scheme of the oto.ini.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtoStyle {
    /// CV single sounds: the alias is the bare kana (か, ん, ン). The first of equal aliases is kept.
    Single,
    /// Continuous (VCV): `a か` with the previous vowel (あ い う え お, or ん) and `- か` at the
    /// head of a line or after a rest.
    Vcv,
    /// CVVC: the bare kana as CV (か) and VC units (`a k`, `a ng`, `i sh`, `a n` ...) from the
    /// previous vowel into the consonant.
    Cvvc,
    /// Hybrid (Kurosu-style CVVC with continuous sections): rows whose consonant is absent,
    /// very short, or realised in several ways (vowels, h, r, z, j) get VCV entries, every
    /// other mora gets CVVC entries. The VC joint of a CVVC mora can be stretched in UTAU
    /// (that is how a sokuon is made), while the continuous rows stay smooth.
    Hybrid,
}

/// The style one mora is actually written in. Only `Hybrid` varies per mora.
fn effective_style(style: OtoStyle, consonant: &str) -> OtoStyle {
    match style {
        OtoStyle::Hybrid => match consonant {
            // No consonant, the h row (glottal/palatal/bilabial by vowel), the short r, and
            // z/j (affricate after silence or a nasal, fricative elsewhere).
            "" | "h" | "hy" | "f" | "r" | "z" | "j" => OtoStyle::Vcv,
            _ => OtoStyle::Cvvc,
        },
        s => s,
    }
}

#[derive(Debug, Clone)]
pub struct BatchOptions {
    pub style: OtoStyle,
    pub mora: MoraOptions,
    pub sample_rate: f64,
    /// Target RMS of the steady vowel (full scale = 1), so that all files have the same level.
    pub target_vowel_rms: f64,
    pub noise_seed: u64,
    /// Geometry step of the renderer (see `RenderOptions::geometry_stride`).
    pub geometry_stride: usize,
    /// Speaker geometry of the acoustic tube (`None`: the speaker file's own).
    pub speaker_geometry: Option<crate::geometry::SpeakerGeometry>,
    /// The designed voice colouring the modal phonation.
    pub voice: VoiceDesign,
}

impl Default for BatchOptions {
    fn default() -> Self {
        BatchOptions { style: OtoStyle::Single, mora: MoraOptions::default(), sample_rate: 44100.0, target_vowel_rms: 0.10, noise_seed: 1, geometry_stride: 2, speaker_geometry: None, voice: VoiceDesign::default() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ListLine {
    /// 1-based line number in the list text.
    pub line_no: usize,
    pub text: String,
    pub morae: Result<Vec<Mora>, String>,
}

/// Suggests a voicebank style from a recording list's structure.
pub fn suggest_style(text: &str) -> OtoStyle {
    let mut header_hybrid = false;
    let mut header_cvvc = false;
    let mut header_vcv = false;
    let mut header_single = false;
    let mut valid_lines = 0usize;
    let mut single_mora_lines = 0usize;
    let mut has_ascii_coda = false;
    for raw in text.lines() {
        let t = raw.trim();
        if t.is_empty() { continue; }
        if let Some(comment) = t.strip_prefix('#') {
            let low = comment.to_ascii_lowercase();
            if low.contains("hybrid") || comment.contains("ハイブリッド") || comment.contains("連CVVC") { header_hybrid = true; }
            else if low.contains("cvvc") { header_cvvc = true; }
            else if low.contains("vcv") || comment.contains("連続音") { header_vcv = true; }
            else if low.contains("single") || comment.contains("単独音") { header_single = true; }
            continue;
        }
        // Detect trailing ASCII consonant cues such as Kurosu `…かんk` or VC `a k`.
        if t.chars().last().is_some_and(|c| c.is_ascii_alphabetic() && c != 'R') {
            has_ascii_coda = true;
        }
        if let Ok(morae) = split_morae(t) {
            valid_lines += 1;
            let count = morae.iter().filter(|m| m.kana != "_").count();
            if count <= 1 { single_mora_lines += 1; }
        }
    }
    if header_hybrid { return OtoStyle::Hybrid; }
    if has_ascii_coda || header_cvvc { return OtoStyle::Cvvc; }
    if valid_lines > 0 && single_mora_lines * 5 >= valid_lines * 4 { return OtoStyle::Single; }
    if valid_lines == 0 && header_single { return OtoStyle::Single; }
    if header_vcv || valid_lines > 0 { return OtoStyle::Vcv; }
    OtoStyle::Vcv
}

/// Reads a recording list (see the module documentation).
pub fn parse_list(text: &str) -> Vec<ListLine> {
    text.lines().enumerate().filter_map(|(i, raw)| {
        let t = raw.trim();
        if t.is_empty() || t.starts_with('#') { return None; }
        Some(ListLine { line_no: i + 1, text: t.to_string(), morae: split_morae(t).map_err(|e| e.to_string()) })
    }).collect()
}

#[derive(Debug, Clone)]
pub struct LineResult {
    pub wav_name: String,
    pub wav: Vec<u8>,
    pub frq: Vec<u8>,
    pub entries: Vec<OtoEntry>,
}

/// File name for a recording: running number and the romaji of the morae (ASCII).
pub fn wav_file_name(index: usize, morae: &[Mora]) -> String {
    let mut r: String = morae.iter().map(romaji).collect::<Vec<_>>().join("");
    r.truncate(40);
    format!("{:03}_{}.wav", index + 1, r)
}

/// What precedes a mora in its line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Context {
    /// Start of the line or after a rest.
    Head,
    /// A vowel: "a", "i", "u", "e" or "o".
    Vowel(&'static str),
    /// A moraic nasal.
    Nasal,
}

impl Context {
    /// Kana used in VCV aliases (`-`, あ い う え お, ん).
    pub fn kana(self) -> &'static str {
        match self { Context::Head => "-", Context::Nasal => "ん", Context::Vowel(v) => match v { "a" => "あ", "i" => "い", "u" => "う", "e" => "え", _ => "お" } }
    }
    /// Romaji used in VC aliases (`-`, a i u e o, n).
    pub fn romaji(self) -> &'static str {
        match self { Context::Head => "-", Context::Nasal => "n", Context::Vowel(v) => v }
    }
}

/// The context of mora `k` and the index of the mora before it (if not at the head).
pub fn context_of(morae: &[Mora], k: usize) -> (Context, Option<usize>) {
    if k == 0 { return (Context::Head, None); }
    let p = &morae[k - 1];
    if p.kana == "_" { (Context::Head, None) }
    else if p.consonant == "N" { (Context::Nasal, Some(k - 1)) }
    else { (Context::Vowel(p.vowel), Some(k - 1)) }
}

/// The consonant of every mora of a line (a moraic ん takes its articulation from the next mora).
pub fn build_items(morae: &[Mora]) -> Result<Vec<MoraItem>, String> {
    let table = consonant_table();
    let mut items = vec![];
    for (k, m) in morae.iter().enumerate() {
        let moraic_nasal = m.consonant == "N";
        let symbol = if moraic_nasal { moraic_nasal_symbol(morae.get(k + 1).map(|n| n.consonant)) } else { m.consonant };
        let spec = table.iter().find(|c| c.symbol == symbol).ok_or_else(|| format!("子音 {} は未対応です", m.consonant))?;
        items.push(MoraItem { consonant: spec.clone(), vowel: m.vowel.to_string(), palatalised: m.palatalised, moraic: moraic_nasal || m.coda });
    }
    if items.is_empty() { return Err("モーラがありません".to_string()); }
    Ok(items)
}

/// A line rendered for looking at: audio, traces and one sagittal frame per 400 Hz step, and
/// where each mora lies.
pub struct Preview {
    pub rendered: crate::render::Rendered,
    pub slots: Vec<crate::mora::Slot>,
    pub items: Vec<MoraItem>,
}

/// Renders a line with the geometry recorded (exact geometry step, no level normalisation).
pub fn render_preview(sp: &Speaker, editor: &ConsonantEditor, morae: &[Mora], opts: &BatchOptions) -> Result<Preview, String> {
    let items = build_items(morae)?;
    let (score, slots, _total) = build_sequence(&items, &opts.mora);
    let ropts = RenderOptions { sample_rate: opts.sample_rate, noise_seed: opts.noise_seed, record_geometry: true, geometry_stride: 1, speaker_geometry: opts.speaker_geometry, voice: opts.voice, ..RenderOptions::default() };
    let rendered = render_score(sp, editor, &score, &ropts);
    Ok(Preview { rendered, slots, items })
}

/// Renders one recording (a run of morae spoken in one breath) and derives its oto entries.
pub fn render_line(sp: &Speaker, editor: &ConsonantEditor, index: usize, morae: &[Mora], opts: &BatchOptions) -> Result<LineResult, String> {
    let items = build_items(morae)?;
    let (score, slots, total) = build_sequence(&items, &opts.mora);
    let ropts = RenderOptions { sample_rate: opts.sample_rate, noise_seed: opts.noise_seed + index as u64, geometry_stride: opts.geometry_stride, speaker_geometry: opts.speaker_geometry, voice: opts.voice, ..RenderOptions::default() };
    let r = render_score(sp, editor, &score, &ropts);

    // Level: the mean steady-vowel RMS of the line is brought to the target.
    let mut entries = vec![];
    let mut vowel_rms_sum = 0.0;
    let mut n = 0.0;
    let name = wav_file_name(index, morae);
    for (k, (m, slot)) in morae.iter().zip(&slots).enumerate() {
        let spec = &items[k].consonant;
        if spec.manner == Manner::Rest { continue; }
        let (ctx, prev) = context_of(morae, k);
        let head = ctx == Context::Head;
        // A VC / VCV segment starts no earlier than the steady part of the previous sound.
        let floor = prev.map(|j| if items[j].moraic { slots[j].start + 0.05 } else { slots[j].consonant_end + 0.03 }).unwrap_or(0.0);
        if m.coda {
            if !head && ((spec.symbol == "R" && opts.style != OtoStyle::Single) || matches!(opts.style, OtoStyle::Cvvc | OtoStyle::Hybrid)) {
                let closing = matches!(spec.manner, Manner::Plosive | Manner::Affricate | Manner::Tap | Manner::Nasal);
                let ev = detect_moraic_nasal(&r, slot.start, slot.end, closing);
                let vc = OtoEvents { release_s: Some(slot.end - 0.01), ..ev };
                entries.push(compute_oto_vc(&vc, total, floor).to_entry(&name, &format!("{} {}", ctx.romaji(), m.kana)));
            }
            continue;
        }
        if items[k].moraic {
            // ん (n m ng) or ン (nasalised vowel N): a segment of its own, ending with the nasal
            // so that the next mora is not part of it. Not used for the level of the line.
            let closing = spec.symbol != "N";
            let ev = detect_moraic_nasal(&r, slot.start, slot.end, closing);
            let steady_ms = (slot.end - ev.vowel_onset_s) * 1000.0 - 10.0;
            let nasal = if closing { "ん" } else { "ン" };
            match effective_style(opts.style, "N") {
                OtoStyle::Single => entries.push(compute_oto_steady(&ev, total, steady_ms).to_entry(&name, nasal)),
                OtoStyle::Vcv if head => entries.push(compute_oto_steady(&ev, total, steady_ms).to_entry(&name, &format!("- {nasal}"))),
                OtoStyle::Vcv => entries.push(compute_oto_vcv(&ev, total, steady_ms, floor).to_entry(&name, &format!("{} {nasal}", ctx.kana()))),
                OtoStyle::Hybrid => unreachable!("effective_style resolves Hybrid"),
                OtoStyle::Cvvc => {
                    if head {
                        entries.push(compute_oto_steady(&ev, total, steady_ms).to_entry(&name, &format!("- {nasal}")));
                    }
                    entries.push(compute_oto_steady(&ev, total, steady_ms).to_entry(&name, nasal));
                    if !head {
                        // "a n" / "a m" / "a ng" / "a N": the whole nasal is the VC unit.
                        let vc = OtoEvents { release_s: Some(slot.end - 0.01), ..ev };
                        entries.push(compute_oto_vc(&vc, total, floor).to_entry(&name, &format!("{} {}", ctx.romaji(), spec.symbol)));
                    }
                }
            }
            continue;
        }
        let timing = MoraTiming { pressure_on: (slot.start - 0.03).max(0.0), consonant_end: slot.consonant_end, total: slot.end };
        let ev = detect_events(&r, &timing, spec.manner, spec.voiced);
        vowel_rms_sum += ev.vowel_rms;
        n += 1.0;
        if m.kana == "ー" { continue; }
        let kana = m.kana.as_str();
        match effective_style(opts.style, spec.symbol) {
            OtoStyle::Single => entries.push(compute_oto(&ev, total).to_entry(&name, kana)),
            OtoStyle::Vcv if head => entries.push(compute_oto(&ev, total).to_entry(&name, &format!("- {kana}"))),
            OtoStyle::Vcv => entries.push(compute_oto_vcv(&ev, total, STEADY_VOWEL_MS, floor).to_entry(&name, &format!("{} {kana}", ctx.kana()))),
            OtoStyle::Hybrid => unreachable!("effective_style resolves Hybrid"),
            OtoStyle::Cvvc => {
                if head {
                    entries.push(compute_oto(&ev, total).to_entry(&name, &format!("- {kana}")));
                }
                entries.push(compute_oto(&ev, total).to_entry(&name, kana));
                if !head && spec.manner != Manner::None {
                    let pal_i = m.vowel == "i" && matches!(spec.symbol, "k" | "g" | "t" | "d" | "n" | "b" | "p" | "m" | "r");
                    let sym = if (m.palatalised || pal_i) && !matches!(spec.symbol, "sh" | "ch" | "j" | "hy" | "y") {
                        format!("{}y", spec.symbol)
                    } else {
                        spec.symbol.to_string()
                    };
                    entries.push(compute_oto_vc(&ev, total, floor).to_entry(&name, &format!("{} {sym}", ctx.romaji())));
                }
            }
        }
    }
    let mean_rms = (vowel_rms_sum / n).max(1e-9);
    let peak = r.audio.iter().fold(0.0f64, |a, v| a.max(v.abs())).max(1e-9);
    let gain = (opts.target_vowel_rms / mean_rms).min(0.95 / peak);
    let samples: Vec<f64> = r.audio.iter().map(|v| (v * gain).clamp(-1.0, 1.0)).collect();
    let frq = crate::frq::build_frq_from_traces(&samples, opts.sample_rate, &r.traces);
    Ok(LineResult { wav_name: name, wav: wav_bytes(&samples, opts.sample_rate as u32), frq, entries })
}

/// Keeps the first entry of every alias (UTAU uses the first match anyway).
pub fn dedupe_entries(entries: Vec<OtoEntry>) -> Vec<OtoEntry> {
    let mut seen = std::collections::HashSet::new();
    entries.into_iter().filter(|e| seen.insert(e.alias.clone())).collect()
}

/// A finished voicebank.
#[derive(Debug, Clone)]
pub struct BuildReport {
    pub zip: Vec<u8>,
    /// Lines that could not be read or rendered ("N行目「...」: reason").
    pub errors: Vec<String>,
    /// Entries in oto.ini and WAV files in the archive.
    pub entries: usize,
    pub files: usize,
}

/// A finished voicebank with the oto.ini as readable text (UTF-8) for previews.
#[derive(Debug, Clone)]
pub struct Assembled {
    pub report: BuildReport,
    pub oto_text: String,
}

fn dedupe_refs<'a, I>(entries: I) -> Vec<OtoEntry>
where
    I: IntoIterator<Item = &'a OtoEntry>,
{
    let mut seen = std::collections::HashSet::new();
    entries.into_iter().filter(|e| seen.insert(e.alias.clone())).cloned().collect()
}

fn assemble_inner(results: Vec<LineResult>, errors: Vec<String>, character_name: &str, with_text: bool) -> Result<Assembled, String> {
    let entries = dedupe_refs(results.iter().flat_map(|r| r.entries.iter()));
    let oto = oto_ini_bytes(&entries).map_err(|c| format!("alias に Shift_JIS で表せない文字「{c}」があります"))?;
    let oto_text = if with_text { entries.iter().map(|e| e.to_line() + "\n").collect() } else { String::new() };
    let used: std::collections::HashSet<String> = entries.iter().map(|e| e.wav.clone()).collect();
    let entry_count = entries.len();
    drop(entries);

    let char_bytes = format!("name={character_name}\r\n").into_bytes();
    let mut files = 0usize;
    let mut data_bytes = crate::zip::local_header_len("oto.ini") + oto.len()
        + crate::zip::local_header_len("character.txt") + char_bytes.len();
    let mut central_bytes = crate::zip::central_entry_len("oto.ini") + crate::zip::central_entry_len("character.txt");
    for r in &results {
        if used.contains(&r.wav_name) {
            files += 1;
            let frq_name = crate::frq::frq_file_name(&r.wav_name);
            data_bytes += crate::zip::local_header_len(&r.wav_name) + r.wav.len()
                + crate::zip::local_header_len(&frq_name) + r.frq.len();
            central_bytes += crate::zip::central_entry_len(&r.wav_name)
                + crate::zip::central_entry_len(&frq_name);
        }
    }
    let mut z = ZipWriter::with_capacity(data_bytes + central_bytes + crate::zip::EOCD_LEN, central_bytes);
    for r in results {
        if used.contains(&r.wav_name) {
            let frq_name = crate::frq::frq_file_name(&r.wav_name);
            z.add(&r.wav_name, &r.wav);
            z.add(&frq_name, &r.frq);
        }
        // Each `LineResult` is dropped here so its WAV buffer is released immediately.
    }
    z.add("oto.ini", &oto);
    z.add("character.txt", &char_bytes);
    let zip = z.finish();
    Ok(Assembled {
        report: BuildReport { zip, errors, entries: entry_count, files },
        oto_text,
    })
}

/// Like `assemble_voicebank`, and also returns the oto.ini text.
pub fn assemble_voicebank_with_text(results: Vec<LineResult>, errors: Vec<String>, character_name: &str) -> Result<Assembled, String> {
    assemble_inner(results, errors, character_name, true)
}

/// Bundles rendered lines into a voicebank: equal aliases are reduced to the first one, WAV files
/// without any remaining entry are left out. (The rendering of the lines can happen anywhere,
/// e.g. in parallel workers; `index` of `render_line` must be the position in `results`.)
pub fn assemble_voicebank(results: Vec<LineResult>, errors: Vec<String>, character_name: &str) -> Result<BuildReport, String> {
    assemble_inner(results, errors, character_name, false).map(|a| a.report)
}

/// Lightweight per-line metadata for streaming ZIP assembly without keeping WAV bytes in Rust/Wasm.
#[derive(Debug, Clone)]
pub struct WavMeta {
    pub index: usize,
    pub wav_name: String,
    pub size: u32,
    pub crc32: u32,
    pub frq_size: u32,
    pub frq_crc32: u32,
    pub entries: Vec<OtoEntry>,
}

/// Streaming ZIP manifest produced from `WavMeta` without buffering WAV bytes.
#[derive(Debug, Clone)]
pub struct StreamPlan {
    pub kept_indices: Vec<usize>,
    pub local_headers: Vec<Vec<u8>>,
    pub frq_headers: Vec<Vec<u8>>,
    pub trailer: Vec<u8>,
    pub oto_text: String,
    pub errors: Vec<String>,
    pub entries: usize,
    pub files: usize,
    pub total_bytes: u64,
}

/// Produces a byte-identical ZIP manifest (`local_headers` + external WAV bytes + `trailer`)
/// without holding WAV buffers in memory.
pub fn assemble_voicebank_stream(metas: Vec<WavMeta>, errors: Vec<String>, character_name: &str) -> Result<StreamPlan, String> {
    let entries = dedupe_refs(metas.iter().flat_map(|m| m.entries.iter()));
    let oto = oto_ini_bytes(&entries).map_err(|c| format!("alias に Shift_JIS で表せない文字「{c}」があります"))?;
    let oto_text: String = entries.iter().map(|e| e.to_line() + "\n").collect();
    let used: std::collections::HashSet<String> = entries.iter().map(|e| e.wav.clone()).collect();
    let entry_count = entries.len();
    drop(entries);

    let mut kept_indices = Vec::new();
    let mut local_headers = Vec::new();
    let mut frq_headers = Vec::new();
    let mut dir: Vec<(String, u32, u32, u32)> = Vec::new();
    let mut offset: u64 = 0;

    for m in metas {
        if used.contains(&m.wav_name) {
            let hdr = crate::zip::local_file_header(&m.wav_name, m.size, m.crc32);
            let frq_name = crate::frq::frq_file_name(&m.wav_name);
            dir.push((m.wav_name, m.size, m.crc32, offset as u32));
            offset += hdr.len() as u64 + m.size as u64;
            let frq_hdr = crate::zip::local_file_header(&frq_name, m.frq_size, m.frq_crc32);
            dir.push((frq_name, m.frq_size, m.frq_crc32, offset as u32));
            offset += frq_hdr.len() as u64 + m.frq_size as u64;
            kept_indices.push(m.index);
            local_headers.push(hdr);
            frq_headers.push(frq_hdr);
        }
    }

    let char_bytes = format!("name={character_name}\r\n").into_bytes();
    let oto_size = oto.len() as u32;
    let oto_crc = crate::zip::crc32(&oto);
    let oto_hdr = crate::zip::local_file_header("oto.ini", oto_size, oto_crc);
    dir.push(("oto.ini".to_string(), oto_size, oto_crc, offset as u32));
    offset += oto_hdr.len() as u64 + oto.len() as u64;

    let char_size = char_bytes.len() as u32;
    let char_crc = crate::zip::crc32(&char_bytes);
    let char_hdr = crate::zip::local_file_header("character.txt", char_size, char_crc);
    dir.push(("character.txt".to_string(), char_size, char_crc, offset as u32));
    offset += char_hdr.len() as u64 + char_bytes.len() as u64;

    let cd = crate::zip::central_directory_and_eocd(&dir, offset as u32);
    let mut trailer = Vec::with_capacity(oto_hdr.len() + oto.len() + char_hdr.len() + char_bytes.len() + cd.len());
    trailer.extend_from_slice(&oto_hdr);
    trailer.extend_from_slice(&oto);
    trailer.extend_from_slice(&char_hdr);
    trailer.extend_from_slice(&char_bytes);
    trailer.extend_from_slice(&cd);
    let total_bytes = offset + cd.len() as u64;
    let files = kept_indices.len();

    Ok(StreamPlan { kept_indices, local_headers, frq_headers, trailer, oto_text, errors, entries: entry_count, files, total_bytes })
}

/// Renders every line of a recording list one after the other and bundles the voicebank.
pub fn build_voicebank(sp: &Speaker, editor: &ConsonantEditor, list_text: &str, opts: &BatchOptions, character_name: &str) -> Result<BuildReport, String> {
    let mut results = vec![];
    let mut errors = vec![];
    for line in parse_list(list_text) {
        let fail = |e: String| format!("{}行目「{}」: {e}", line.line_no, line.text);
        match &line.morae {
            Err(e) => errors.push(fail(e.clone())),
            Ok(m) => match render_line(sp, editor, results.len(), m, opts) {
                Ok(r) => results.push(r),
                Err(e) => errors.push(fail(e)),
            },
        }
    }
    assemble_voicebank(results, errors, character_name)
}

/// oto.ini text (Shift_JIS bytes). `Err(char)` if an alias has a character that Shift_JIS
/// (as supported here) cannot represent.
pub fn oto_ini_bytes(entries: &[OtoEntry]) -> Result<Vec<u8>, char> {
    let text: String = entries.iter().map(|e| e.to_line() + "\r\n").collect();
    to_shift_jis(&text)
}

/// Bundles WAV files, `oto.ini` and `character.txt` into a ZIP archive.
pub fn voicebank_zip(files: &[(String, Vec<u8>)], oto_ini: &[u8], character_name: &str) -> Vec<u8> {
    let mut z = ZipWriter::new();
    for (name, data) in files { z.add(name, data); }
    z.add("oto.ini", oto_ini);
    z.add("character.txt", format!("name={character_name}\r\n").as_bytes());
    z.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    const JD3: &str = include_str!("../../../resources/JD3.speaker");

    #[test]
    fn parses_lines_comments_and_errors() {
        let l = parse_list("# comment\n\nかきくけこ\nさ し\nxyz\nきゃ\n");
        assert_eq!(l.len(), 4);
        assert_eq!(l[0].line_no, 3);
        assert_eq!(l[0].morae.as_ref().unwrap().len(), 5);
        assert_eq!(l[1].morae.as_ref().unwrap().len(), 2);
        assert!(l[2].morae.is_err());
        assert_eq!(l[3].morae.as_ref().unwrap().len(), 1);
    }

    #[test]
    fn file_names_are_ascii_and_numbered() {
        let m = split_morae("かしゃ").unwrap();
        assert_eq!(wav_file_name(0, &m), "001_kasha.wav");
        assert_eq!(wav_file_name(11, &m), "012_kasha.wav");
    }

    #[test]
    fn a_continuous_line_gives_one_wav_and_one_oto_entry_per_mora() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let morae = split_morae("かさた").unwrap();
        let r = render_line(&sp, &ed, 0, &morae, &BatchOptions::default()).unwrap();
        assert_eq!(&r.wav[0..4], b"RIFF");
        assert_eq!(r.entries.len(), 3);
        let total_ms = (r.wav.len() as f64 - 44.0) / 2.0 / 44.1;
        // The three morae follow one another in time, each with consistent oto values.
        let starts: Vec<f64> = r.entries.iter().map(|e| e.offset + e.preutterance).collect();
        assert!(starts.windows(2).all(|w| w[1] > w[0] + 200.0), "note starts {starts:?}");
        for e in &r.entries {
            assert!(e.overlap < e.preutterance && e.preutterance < e.consonant, "{e:?}");
            assert!(e.cutoff < 0.0 && e.consonant < -e.cutoff && e.offset - e.cutoff <= total_ms + 1.0, "{e:?} of {total_ms} ms");
            assert_eq!(e.wav, "001_kasata.wav");
        }
        assert_eq!(r.entries[1].alias, "さ");
    }

    #[test]
    fn levels_are_normalised_and_nasals_render() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions::default();
        let loud = render_line(&sp, &ed, 0, &split_morae("あ").unwrap(), &o).unwrap();
        let peak = |w: &[u8]| w[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]).unsigned_abs()).max().unwrap();
        assert!(peak(&loud.wav) < 32767);
        // Nasals need the nasal cavity: the murmur makes the closure clearly audible.
        let nasal = render_line(&sp, &ed, 0, &split_morae("なま").unwrap(), &o).unwrap();
        println!("{:#?}", nasal.entries);
        assert_eq!(nasal.entries.len(), 2);
        let samples: Vec<f64> = nasal.wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
        let rms = |a: usize, b: usize| (samples[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt();
        let e = &nasal.entries[0];
        let sr = o.sample_rate;
        let at = |ms: f64| ((ms / 1000.0 * sr) as usize).min(samples.len() - 1);
        // From the left blank to the end of the consonant part (closure + release) of "な".
        let closure = rms(at(e.offset + 0.3 * e.preutterance), at(e.offset + e.preutterance - 5.0).max(at(e.offset + 0.3 * e.preutterance) + 10));
        let vowel = rms(at(e.offset + e.consonant + 40.0), at(e.offset + e.consonant + 80.0));
        println!("closure rms {closure:.0}, vowel rms {vowel:.0}");
        assert!(closure > 0.03 * vowel, "no murmur: closure {closure} vs vowel {vowel}");
    }

    #[test]
    fn the_designed_voice_changes_the_sound_and_keeps_the_oto() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let morae = split_morae("あかさ").unwrap();
        let modal = render_line(&sp, &ed, 0, &morae, &BatchOptions::default()).unwrap();
        // The default voice is the modal voice, explicitly spelled out.
        let explicit = BatchOptions { voice: VoiceDesign::default(), ..BatchOptions::default() };
        assert_eq!(render_line(&sp, &ed, 0, &morae, &explicit).unwrap().wav, modal.wav);
        for voice in [
            VoiceDesign { phonation: -1.0, aspiration_db: -30.0, ..VoiceDesign::default() },
            VoiceDesign { phonation: 1.0, aspiration_db: 0.0, ..VoiceDesign::default() },
            VoiceDesign { flutter: 90.0, double_pulsing: 0.6, pulse_skewness: 0.3, ..VoiceDesign::default() },
        ] {
            let o = BatchOptions { voice, ..BatchOptions::default() };
            let r = render_line(&sp, &ed, 0, &morae, &o).unwrap();
            assert_ne!(r.wav, modal.wav, "voice {voice:?} did not change the sound");
            assert_eq!(r.entries.len(), modal.entries.len());
            let total_ms = (r.wav.len() as f64 - 44.0) / 2.0 / 44.1;
            for e in &r.entries {
                assert!(e.overlap < e.preutterance && e.preutterance < e.consonant, "{voice:?} {e:?}");
                assert!(e.cutoff < 0.0 && e.offset - e.cutoff <= total_ms + 1.0, "{voice:?} {e:?}");
            }
            // Still a voiced, audible recording, not silence or clipping.
            let samples: Vec<f64> = r.wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64 / 32768.0).collect();
            let rms = (samples.iter().map(|v| v * v).sum::<f64>() / samples.len() as f64).sqrt();
            assert!(rms > 0.01, "voice {voice:?} is nearly silent: rms {rms}");
        }
    }

    #[test]
    fn moraic_nasals_assimilate_and_get_their_own_segments() {
        use crate::mora::moraic_nasal_symbol as sym;
        assert_eq!(sym(Some("m")), "m");
        assert_eq!(sym(Some("b")), "m");
        assert_eq!(sym(Some("k")), "ng");
        assert_eq!(sym(Some("t")), "n");
        assert_eq!(sym(Some("")), "N");
        assert_eq!(sym(Some("s")), "N");
        assert_eq!(sym(None), "N");

        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions::default();
        // ん before か (ng), before ま (m), before あ (N) and at the end (N).
        let line = render_line(&sp, &ed, 0, &split_morae("かんかあんまあんあん").unwrap(), &o).unwrap();
        println!("{:#?}", line.entries.iter().map(|e| (e.alias.clone(), e.offset.round(), e.preutterance.round(), e.overlap.round(), e.consonant.round(), e.cutoff.round())).collect::<Vec<_>>());
        let aliases: Vec<&str> = line.entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(aliases, ["か", "ん", "か", "あ", "ん", "ま", "あ", "ン", "あ", "ン"]);
        let total_ms = (line.wav.len() as f64 - 44.0) / 2.0 / 44.1;
        for e in &line.entries {
            assert!(e.offset >= 0.0 && e.preutterance >= 1.0 && e.overlap >= 0.0 && e.overlap < e.preutterance, "{e:?}");
            assert!(e.cutoff < 0.0 && e.consonant < -e.cutoff && e.offset - e.cutoff <= total_ms + 1.0, "{e:?} of {total_ms} ms");
        }
        // Every ん / ン is audible: its steady part has a level comparable to the vowels.
        let samples: Vec<f64> = line.wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
        let rms = |from_ms: f64, to_ms: f64| {
            let (a, b) = ((from_ms * 44.1) as usize, ((to_ms * 44.1) as usize).min(samples.len()));
            (samples[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt()
        };
        let vowel_level = rms(line.entries[0].offset + line.entries[0].preutterance + 100.0, line.entries[0].offset + line.entries[0].preutterance + 250.0);
        for e in line.entries.iter().filter(|e| e.alias == "ん" || e.alias == "ン") {
            let on = e.offset + e.preutterance;
            let level = rms(on + 50.0, on + 140.0);
            println!("{} at {on:.0} ms: level {level:.0} (vowel {vowel_level:.0})", e.alias);
            assert!(level > 0.15 * vowel_level, "{} is nearly silent: {level} vs {vowel_level}", e.alias);
        }
        // The nasal segments end with the nasal: the right blank does not reach the next mora.
        let nasal = &line.entries[1];
        let next = &line.entries[2];
        assert!(nasal.offset - nasal.cutoff <= next.offset + next.preutterance, "{nasal:?} {next:?}");
    }

    /// A line of the Kurosu 8-mora structure (one consonant per section, vowels rotated; a
    /// moraic nasal in the third place), written down after his published description.
    fn kurosu8_line(c: &str, shift: usize) -> String {
        let pattern: [Option<usize>; 8] = [Some(0), Some(0), None, Some(1), Some(0), Some(2), Some(0), Some(1)];
        let row: [[&str; 5]; 4] = [["か", "き", "く", "け", "こ"], ["さ", "すぃ", "す", "せ", "そ"], ["ふぁ", "ふぃ", "ふ", "ふぇ", "ふぉ"], ["ヴぁ", "ヴぃ", "ヴ", "ヴぇ", "ヴぉ"]];
        let r = match c { "k" => 0, "s" => 1, "f" => 2, _ => 3 };
        let mut out = String::from("_");
        for p in pattern { match p { None => out.push('ん'), Some(x) => out.push_str(row[r][(x + shift) % 5]) } }
        out
    }

    #[test]
    fn kurosu_style_lines_with_rests_and_special_kana_render() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions::default();
        for (c, shift) in [("k", 0), ("s", 2), ("f", 0), ("v", 1)] {
            let text = kurosu8_line(c, shift);
            let morae = split_morae(&text).unwrap();
            let t0 = std::time::Instant::now();
            let r = render_line(&sp, &ed, 0, &morae, &o).unwrap();
            let secs = (r.wav.len() as f64 - 44.0) / 2.0 / o.sample_rate;
            println!("{text}: {} morae, {} entries, {secs:.1} s of audio in {:.2} s", morae.len(), r.entries.len(), t0.elapsed().as_secs_f64());
            assert_eq!(r.entries.len(), morae.len());
            assert!(r.entries.iter().any(|e| e.alias == "ん" || e.alias == "ン"));
        }
        // A rest is silent and is not an oto entry.
        let line = render_line(&sp, &ed, 0, &split_morae("あ_い").unwrap(), &o).unwrap();
        assert_eq!(line.entries.iter().map(|e| e.alias.as_str()).collect::<Vec<_>>(), ["あ", "い"]);
        let samples: Vec<f64> = line.wav[44..].chunks(2).map(|c| i16::from_le_bytes([c[0], c[1]]) as f64).collect();
        let rms = |a_s: f64, b_s: f64| { let (a, b) = ((a_s * 44100.0) as usize, (b_s * 44100.0) as usize); (samples[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt() };
        // lead 0.05 + あ (0.02 + 0.40) = 0.47 s; the rest lasts 0.30 s from there.
        let (vowel, rest) = (rms(0.30, 0.45), rms(0.55, 0.75));
        println!("vowel rms {vowel:.0}, rest rms {rest:.0}");
        assert!(rest < 0.05 * vowel, "the rest is not silent: {rest} vs {vowel}");
    }

    fn aliases(style: OtoStyle, text: &str) -> (Vec<OtoEntry>, f64) {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions { style, ..BatchOptions::default() };
        let r = render_line(&sp, &ed, 0, &split_morae(text).unwrap(), &o).unwrap();
        let total_ms = (r.wav.len() as f64 - 44.0) / 2.0 / 44.1;
        (r.entries, total_ms)
    }

    fn sane(e: &OtoEntry, total_ms: f64) {
        assert!(e.offset >= 0.0 && e.preutterance >= 1.0 && e.overlap >= 0.0 && e.overlap < e.preutterance, "{e:?}");
        assert!(e.cutoff < 0.0 && e.consonant < -e.cutoff && e.offset - e.cutoff <= total_ms + 1.0, "{e:?} of {total_ms} ms");
        assert!(e.consonant >= e.preutterance - 1e-9, "{e:?}");
    }

    #[test]
    fn vcv_aliases_use_the_previous_vowel() {
        let (entries, total) = aliases(OtoStyle::Vcv, "_あかいかんまあ_さ");
        let names: Vec<&str> = entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(names, ["- あ", "あ か", "あ い", "い か", "あ ん", "ん ま", "あ あ", "- さ"]);
        for e in &entries { sane(e, total); }
        // A VCV unit starts inside the previous vowel: a long preutterance (vowel part + consonant).
        let (ka, head) = (&entries[1], &entries[0]);
        assert!(ka.preutterance > 90.0, "{ka:?}");
        assert!(ka.preutterance > head.preutterance + 50.0, "{ka:?} {head:?}");
        // The segment of "あ ん" ends with the nasal.
        let nasal = &entries[4];
        let len = -nasal.cutoff; // the kept part of the segment from offset
        assert!(nasal.preutterance > 90.0 && (250.0..420.0).contains(&len), "{nasal:?}: {len} ms kept");
    }

    #[test]
    fn cvvc_has_cv_and_vc_units() {
        let (entries, total) = aliases(OtoStyle::Cvvc, "_あかさんな");
        let names: Vec<&str> = entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(names, ["- あ", "あ", "か", "a k", "さ", "a s", "ん", "a n", "な", "n n"]);
        for e in &entries { sane(e, total); }
        // The VC unit ends before the following vowel: much shorter than the CV unit.
        let vc = entries.iter().find(|e| e.alias == "a k").unwrap();
        let cv = entries.iter().find(|e| e.alias == "か").unwrap();
        assert!(vc.preutterance < 130.0 && vc.overlap <= vc.preutterance / 3.0 + 0.5, "{vc:?}");
        assert!(vc.offset - vc.cutoff < cv.offset + cv.preutterance + 5.0, "VC reaches into the vowel: {vc:?} {cv:?}");
    }

    #[test]
    fn cvvc_palatalises_i_row_and_keeps_hy_without_doubling() {
        let (entries, total) = aliases(OtoStyle::Cvvc, "_あきてぃすぃひひゃ");
        let names: Vec<&str> = entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(names, [
            "- あ", "あ",
            "き", "a ky",
            "てぃ", "i ty",
            "すぃ", "i s",
            "ひ", "i hy",
            "ひゃ", "i hy",
        ]);
        for e in &entries { sane(e, total); }
    }

    #[test]
    fn built_in_list_covers_every_context() {
        let list = crate::lists::kurosu8_list();
        let lines = parse_list(&list);
        assert_eq!(lines.len(), 29 * 5);
        let mut seen = std::collections::HashSet::new();
        for l in &lines {
            let m = l.morae.as_ref().unwrap_or_else(|e| panic!("{}: {e}", l.text));
            for k in 0..m.len() {
                if m[k].consonant == "N" { continue; }
                seen.insert((context_of(&m, k).0.kana(), m[k].kana.clone()));
            }
        }
        for ctx in ["-", "あ", "い", "う", "え", "お", "ん"] {
            for kana in ["あ", "か", "き", "し", "ちゃ", "つぁ", "ふぇ", "ゔぉ", "いぇ", "うぃ", "ぴょ", "てぃ"] {
                assert!(seen.contains(&(ctx, kana.to_string())), "missing {ctx} {kana}");
            }
        }
    }

    #[test]
    fn voicebank_is_assembled_without_duplicates() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions::default();
        let rep = build_voicebank(&sp, &ed, "# test\nあか\nかあ\nxyz\n", &o, "テスト").unwrap();
        // Single: あ, か from the first line; the second line only repeats them.
        assert_eq!((rep.entries, rep.files), (2, 1));
        assert_eq!(rep.errors.len(), 1);
        assert!(rep.errors[0].starts_with("4行目「xyz」"), "{:?}", rep.errors);
        assert!(rep.zip.len() > 1000 && &rep.zip[..2] == b"PK");
        let vcv = BatchOptions { style: OtoStyle::Vcv, ..BatchOptions::default() };
        let rep = build_voicebank(&sp, &ed, "_あか\n_かあ\n", &vcv, "テスト").unwrap();
        // - あ, あ か, - か, か あ
        assert_eq!((rep.entries, rep.files), (4, 2));
    }

    #[test]
    fn a_coarser_geometry_step_keeps_the_oto_and_the_level() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let line = split_morae("かさたなはまらが").unwrap();
        let mut results = vec![];
        for stride in [1usize, 2, 4] {
            let o = BatchOptions { style: OtoStyle::Vcv, geometry_stride: stride, ..BatchOptions::default() };
            let t0 = std::time::Instant::now();
            let r = render_line(&sp, &ed, 0, &line, &o).unwrap();
            println!("stride {stride}: {:.2} s", t0.elapsed().as_secs_f64());
            results.push(r);
        }
        let worst = |a: &LineResult, b: &LineResult| {
            assert_eq!(a.entries.len(), b.entries.len());
            a.entries.iter().zip(&b.entries).flat_map(|(x, y)| [(x.offset - y.offset).abs(), (x.preutterance - y.preutterance).abs(), (x.overlap - y.overlap).abs(), (x.consonant - y.consonant).abs()]).fold(0.0f64, f64::max)
        };
        let (d2, d4) = (worst(&results[0], &results[1]), worst(&results[0], &results[2]));
        println!("largest oto difference: stride 2 {d2:.1} ms, stride 4 {d4:.1} ms");
        assert!(d2 < 12.0, "stride 2 moves an oto value by {d2} ms");
        assert!(d4 < 25.0, "stride 4 moves an oto value by {d4} ms");
    }

    #[test]
    fn oto_ini_is_shift_jis_and_the_zip_bundles_everything() {
        let e = OtoEntry { wav: "001_ka.wav".into(), alias: "か".into(), offset: 10.0, consonant: 90.0, cutoff: -100.0, preutterance: 60.0, overlap: 20.0 };
        let ini = oto_ini_bytes(&[e]).unwrap();
        assert_eq!(&ini[..11], b"001_ka.wav=");
        assert_eq!(&ini[11..13], &[0x82, 0xA9]); // か in Shift_JIS
        let z = voicebank_zip(&[("001_ka.wav".to_string(), vec![1, 2, 3])], &ini, "test");
        assert_eq!(&z[0..4], b"PK\x03\x04");
        assert!(z.windows(7).any(|w| w == b"oto.ini"));
        assert!(z.windows(13).any(|w| w == b"character.txt"));
    }

    #[test]
    fn suggests_style_from_list_contents() {
        assert_eq!(suggest_style("あ\nい\nう\nか\nき\n"), OtoStyle::Single);
        assert_eq!(suggest_style(&crate::lists::kurosu8_list()), OtoStyle::Vcv);
        assert_eq!(suggest_style("_あかいかんk\n_さしすせそ\n"), OtoStyle::Cvvc);
        assert_eq!(suggest_style("# CVVC 録音リスト\n_あかさたな\n"), OtoStyle::Cvvc);
        // Edge cases (Claude): empty and comment-only lists, a mixed list, a Single list with rests.
        assert_eq!(suggest_style(""), OtoStyle::Vcv);
        assert_eq!(suggest_style("# 単独音\n"), OtoStyle::Single);
        assert_eq!(suggest_style("あ\nい\n_あかさ\n"), OtoStyle::Vcv);
        assert_eq!(suggest_style("_あ\n_い\n_う\n_え\n_お\n"), OtoStyle::Single);
    }

    #[test]
    fn hybrid_writes_continuous_rows_as_vcv_and_the_rest_as_cvvc() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let o = BatchOptions { style: OtoStyle::Hybrid, ..BatchOptions::default() };
        // か is CVVC (bare CV + VC joint), は and ら are continuous, ん is CVVC.
        let r = render_line(&sp, &ed, 0, &split_morae("_あかはらんか").unwrap(), &o).unwrap();
        let aliases: Vec<&str> = r.entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(aliases, ["- あ", "か", "a k", "あ は", "あ ら", "ん", "a ng", "か", "n k"], "{aliases:?}");
        // The built-in hybrid list: 76 lines, suggested as hybrid, and every row covered.
        let list = crate::lists::kurosu_hybrid_list();
        assert_eq!(suggest_style(&list), OtoStyle::Hybrid);
        let lines = parse_list(&list);
        assert_eq!(lines.len(), 76);
        let mut kana_seen = std::collections::HashSet::new();
        for l in &lines {
            for m in l.morae.as_ref().unwrap_or_else(|e| panic!("{}: {e}", l.text)) {
                kana_seen.insert(m.kana.clone());
            }
        }
        for kana in ["あ", "か", "し", "ちゃ", "つぁ", "ふぇ", "ゔぉ", "いぇ", "うぃ", "ぴょ", "てぃ", "じゃ", "りゃ"] {
            assert!(kana_seen.contains(kana), "missing {kana}");
        }
    }

    #[test]
    fn stream_plan_concatenation_matches_assemble_voicebank_byte_for_byte() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let opts = BatchOptions { style: OtoStyle::Single, ..BatchOptions::default() };
        let r0 = render_line(&sp, &ed, 0, &split_morae("あか").unwrap(), &opts).unwrap();
        let r1 = render_line(&sp, &ed, 1, &split_morae("かあ").unwrap(), &opts).unwrap(); // repeats あ, か -> dropped
        let r2 = render_line(&sp, &ed, 2, &split_morae("さた").unwrap(), &opts).unwrap();
        let raw_wavs = [r0.wav.clone(), r1.wav.clone(), r2.wav.clone()];
        let raw_frqs = [r0.frq.clone(), r1.frq.clone(), r2.frq.clone()];
        let metas: Vec<WavMeta> = [(&r0, 0), (&r1, 1), (&r2, 2)]
            .into_iter()
            .map(|(r, idx)| WavMeta {
                index: idx,
                wav_name: r.wav_name.clone(),
                size: r.wav.len() as u32,
                crc32: crate::zip::crc32(&r.wav),
                frq_size: r.frq.len() as u32,
                frq_crc32: crate::zip::crc32(&r.frq),
                entries: r.entries.clone(),
            })
            .collect();

        let assembled = assemble_voicebank_with_text(vec![r0, r1, r2], vec!["err1".into()], "テスト").unwrap();
        let plan = assemble_voicebank_stream(metas, vec!["err1".into()], "テスト").unwrap();

        assert_eq!(plan.kept_indices, vec![0, 2]);
        assert_eq!(plan.files, assembled.report.files);
        assert_eq!(plan.entries, assembled.report.entries);
        assert_eq!(plan.oto_text, assembled.oto_text);
        assert!(assembled.report.zip.windows(15).any(|w| w == b"001_aka_wav.frq"));
        assert!(assembled.report.zip.windows(8).any(|w| w == b"FREQ0003"));

        let mut stitched = Vec::new();
        for ((hdr, fhdr), &idx) in plan.local_headers.iter().zip(&plan.frq_headers).zip(&plan.kept_indices) {
            stitched.extend_from_slice(hdr);
            stitched.extend_from_slice(&raw_wavs[idx]);
            stitched.extend_from_slice(fhdr);
            stitched.extend_from_slice(&raw_frqs[idx]);
        }
        stitched.extend_from_slice(&plan.trailer);
        assert_eq!(stitched.len() as u64, plan.total_bytes);
        assert_eq!(stitched, assembled.report.zip);
    }

    #[test]
    fn line_render_generates_utau_frq_matching_wav_length_and_f0() {
        let sp = Speaker::from_xml(JD3).unwrap();
        let ed = ConsonantEditor::from_speaker(&sp).unwrap();
        let opts = BatchOptions { mora: crate::mora::MoraOptions { f0_hz: 196.0, ..crate::mora::MoraOptions::default() }, ..BatchOptions::default() };
        let r = render_line(&sp, &ed, 0, &split_morae("_あか").unwrap(), &opts).unwrap();
        let sample_count = (r.wav.len() - 44) / 2;
        let expected_frames = sample_count / crate::frq::FRQ_PER_SAMPLES + 1;
        assert_eq!(r.frq.len(), 40 + expected_frames * 16);
        assert_eq!(&r.frq[0..8], b"FREQ0003");
        let avg = f64::from_le_bytes(r.frq[12..20].try_into().unwrap());
        assert!((avg - 196.0).abs() < 5.0, "avg f0={avg}");
        // Expect some unvoiced (0.0) frames in the silent/consonant parts and voiced frames near 196 Hz.
        let freqs: Vec<f64> = (0..expected_frames)
            .map(|i| f64::from_le_bytes(r.frq[40 + i * 16..48 + i * 16].try_into().unwrap()))
            .collect();
        assert!(freqs.iter().any(|&f| f == 0.0), "expected unvoiced frames in _あか");
        assert!(freqs.iter().any(|&f| (f - 196.0).abs() < 5.0), "expected voiced frames near 196 Hz");
    }

    #[test]
    fn coda_consonants_and_breath_r_render_with_vc_oto() {
        let (entries, total) = aliases(OtoStyle::Cvvc, "_あかいかんk");
        let names: Vec<&str> = entries.iter().map(|e| e.alias.as_str()).collect();
        assert_eq!(names, ["- あ", "あ", "か", "a k", "い", "か", "i k", "ん", "a ng", "n k"]);
        for e in &entries { sane(e, total); }
        let (r_entries, r_total) = aliases(OtoStyle::Vcv, "_あR");
        assert_eq!(r_entries.iter().map(|e| e.alias.as_str()).collect::<Vec<_>>(), ["- あ", "a R"]);
        for e in &r_entries { sane(e, r_total); }
    }
}
