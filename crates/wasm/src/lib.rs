// SPDX-License-Identifier: GPL-3.0-or-later
use vt2umora_core::batch::{self, Assembled, BatchOptions, LineResult, OtoStyle, StreamPlan, WavMeta};
use vt2umora_core::consonant::ConsonantEditor;
use vt2umora_core::geometry::SpeakerGeometry;
use vt2umora_core::lf::{self, LfError, LfShape, VoiceParams};
use vt2umora_core::oto::OtoEntry;
use vt2umora_core::speaker::Speaker;
use wasm_bindgen::prelude::*;

/// Crate version, used by the UI to confirm the Wasm module loaded.
#[wasm_bindgen]
pub fn version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

/// Returns `[ra, rk, rg]` for a given Rd (Fant 2004 regression).
#[wasm_bindgen]
pub fn lf_shape_from_rd(rd: f64) -> Vec<f64> {
    let s = lf::shape_from_rd(rd);
    vec![s.ra, s.rk, s.rg]
}

fn err(e: LfError) -> JsError {
    match e {
        LfError::InvalidParams => JsError::new("invalid-params"),
        LfError::NoSolution => JsError::new("no-solution"),
    }
}

/// Result of an LF preview. Getters copy out typed arrays.
#[wasm_bindgen]
pub struct LfPreview {
    inner: lf::Preview,
}

#[wasm_bindgen]
impl LfPreview {
    /// One period of dUg/dt.
    pub fn dflow(&self) -> Vec<f64> { self.inner.dflow.clone() }
    /// One period of Ug.
    pub fn flow(&self) -> Vec<f64> { self.inner.flow.clone() }
    /// Spectrum (dB) of dUg/dt plus aspiration noise.
    pub fn spectrum_db(&self) -> Vec<f64> { self.inner.spectrum_db.clone() }
    #[wasm_bindgen(getter)]
    pub fn bin_hz(&self) -> f64 { self.inner.bin_hz }
    #[wasm_bindgen(getter)]
    pub fn tilt_db_per_oct(&self) -> f64 { self.inner.tilt_db_per_oct }
    #[wasm_bindgen(getter)]
    pub fn tilt_level_1k_db(&self) -> f64 { self.inner.tilt_level_1k_db }
    #[wasm_bindgen(getter)]
    pub fn h1_h2_db(&self) -> f64 { self.inner.h1_h2_db }
    #[wasm_bindgen(getter)]
    pub fn voiced(&self) -> bool { self.inner.voiced }
    /// Normalised Te (maximum closing instant), Tp (flow peak) and Ta (return time).
    #[wasm_bindgen(getter)]
    pub fn te(&self) -> f64 { self.inner.pulse.te }
    #[wasm_bindgen(getter)]
    pub fn tp(&self) -> f64 { self.inner.pulse.tp }
    #[wasm_bindgen(getter)]
    pub fn ta(&self) -> f64 { self.inner.pulse.ta }
}

/// LF preview. Errors are the strings `"invalid-params"` or `"no-solution"`.
#[wasm_bindgen]
pub fn lf_preview(
    f0: f64,
    ra: f64,
    rk: f64,
    rg: f64,
    breath_cmh2o: f64,
    aspiration: f64,
    sample_rate: f64,
    wave_points: u32,
) -> Result<LfPreview, JsError> {
    let params = VoiceParams {
        f0,
        shape: LfShape { ra, rk, rg },
        breath_cmh2o,
        aspiration,
    };
    lf::preview(&params, sample_rate, wave_points as usize)
        .map(|inner| LfPreview { inner })
        .map_err(err)
}

/// Clamps a speaker geometry and derives lengths and neutral-tract formants.
/// Returns `[tract_length_cm, oral_ratio, nasal_volume_scale, oral_cm, pharyngeal_cm, f1, f2, f3]`.
#[wasm_bindgen]
pub fn geometry_info(tract_length_cm: f64, oral_ratio: f64, nasal_volume_scale: f64) -> Vec<f64> {
    let g = SpeakerGeometry { tract_length_cm, oral_ratio, nasal_volume_scale }.clamped();
    let f = g.neutral_formants(3);
    vec![
        g.tract_length_cm,
        g.oral_ratio,
        g.nasal_volume_scale,
        g.oral_length_cm(),
        g.pharyngeal_length_cm(),
        f[0],
        f[1],
        f[2],
    ]
}

// ---------------------------------------------------------------------------------------------
// Batch voicebank generation. Every Web Worker owns an `Engine` and renders whole lines;
// the main thread collects the results in an `Assembler` and gets the ZIP from it.
// ---------------------------------------------------------------------------------------------

const BUNDLED_SPEAKER: &str = include_str!("../../../resources/JD3.speaker");

fn parse_style(style: &str) -> Result<OtoStyle, JsError> {
    match style {
        "single" => Ok(OtoStyle::Single),
        "vcv" => Ok(OtoStyle::Vcv),
        "cvvc" => Ok(OtoStyle::Cvvc),
        "hybrid" => Ok(OtoStyle::Hybrid),
        s => Err(JsError::new(&format!("unknown style {s} (single, vcv, cvvc or hybrid)"))),
    }
}

/// The geometry of the speaker file's own neutral tube: `[length (cm), oral share, 1]`. A speaker
/// geometry equal to this changes nothing; others re-scale the acoustic tube from it.
/// With `speaker_xml` empty the bundled speaker (JD3) is used.
#[wasm_bindgen]
pub fn reference_geometry(speaker_xml: &str) -> Result<Vec<f64>, JsError> {
    let xml = if speaker_xml.trim().is_empty() { BUNDLED_SPEAKER } else { speaker_xml };
    let sp = Speaker::from_xml(xml).map_err(|e| JsError::new(&format!("speaker file: {e}")))?;
    let g = vt2umora_core::vocal_tract::VocalTract::from_speaker(&sp).reference_geometry;
    Ok(vec![g.tract_length_cm, g.oral_ratio, 1.0])
}

/// The built-in recording list (Kurosu 8-mora structure, 145 lines).
#[wasm_bindgen]
pub fn builtin_list() -> String {
    vt2umora_core::lists::kurosu_hybrid_list()
}

/// Suggests `"single"`, `"vcv"`, `"cvvc"` or `"hybrid"` from a recording list's structure.
#[wasm_bindgen]
pub fn suggest_list_style(text: &str) -> String {
    match batch::suggest_style(text) {
        OtoStyle::Single => "single",
        OtoStyle::Vcv => "vcv",
        OtoStyle::Cvvc => "cvvc",
        OtoStyle::Hybrid => "hybrid",
    }.to_string()
}

/// A recording list read line by line: which lines are usable and why the others are not.
#[wasm_bindgen]
pub struct ListPlan {
    lines: Vec<batch::ListLine>,
}

/// Reads a recording list (comments and empty lines dropped).
#[wasm_bindgen]
pub fn plan_list(text: &str) -> ListPlan {
    ListPlan { lines: batch::parse_list(text) }
}

#[wasm_bindgen]
impl ListPlan {
    #[wasm_bindgen(getter)]
    pub fn len(&self) -> usize { self.lines.len() }
    /// 1-based line number in the list text.
    pub fn line_no(&self, i: usize) -> usize { self.lines[i].line_no }
    pub fn text(&self, i: usize) -> String { self.lines[i].text.clone() }
    /// Number of morae of the line, 0 if it cannot be read.
    pub fn mora_count(&self, i: usize) -> usize { self.lines[i].morae.as_ref().map(|m| m.len()).unwrap_or(0) }
    /// Why the line cannot be read ("" if it can).
    pub fn error(&self, i: usize) -> String { self.lines[i].morae.as_ref().err().cloned().unwrap_or_default() }
}

/// Settings of a batch run.
#[wasm_bindgen]
pub struct BatchConfig {
    style: OtoStyle,
    inner: BatchOptions,
}

#[wasm_bindgen]
impl BatchConfig {
    /// `style`: "single", "vcv" or "cvvc".
    #[wasm_bindgen(constructor)]
    pub fn new(style: &str) -> Result<BatchConfig, JsError> {
        let style = parse_style(style)?;
        Ok(BatchConfig { style, inner: BatchOptions { style, ..BatchOptions::default() } })
    }
    pub fn set_f0_hz(&mut self, v: f64) { self.inner.mora.f0_hz = v.clamp(40.0, 600.0); }
    pub fn set_pressure_dpa(&mut self, v: f64) { self.inner.mora.pressure_dpa = v.clamp(500.0, 20000.0); }
    pub fn set_vowel_hold_s(&mut self, v: f64) { self.inner.mora.vowel_hold_s = v.clamp(0.15, 1.5); }
    pub fn set_moraic_nasal_s(&mut self, v: f64) { self.inner.mora.moraic_nasal_s = v.clamp(0.08, 0.6); }
    pub fn set_rest_s(&mut self, v: f64) { self.inner.mora.rest_s = v.clamp(0.1, 1.5); }
    pub fn set_sample_rate(&mut self, v: f64) { self.inner.sample_rate = v.clamp(16000.0, 96000.0); }
    pub fn set_target_vowel_rms(&mut self, v: f64) { self.inner.target_vowel_rms = v.clamp(0.01, 0.4); }
    /// Geometry step of the renderer: 1 is exact, 2 (default) and 4 are faster.
    pub fn set_geometry_stride(&mut self, v: u32) { self.inner.geometry_stride = (v as usize).clamp(1, 8); }
    /// Speaker geometry of the acoustic tube: supraglottal length (cm), oral share, nasal volume
    /// scale. Without it the tube of the speaker file is used.
    pub fn set_speaker_geometry(&mut self, length_cm: f64, oral_ratio: f64, nasal_volume_scale: f64) {
        self.inner.speaker_geometry = Some(vt2umora_core::geometry::SpeakerGeometry { tract_length_cm: length_cm, oral_ratio, nasal_volume_scale }.clamped());
    }
    pub fn clear_speaker_geometry(&mut self) { self.inner.speaker_geometry = None; }
    /// The designed voice: phonation (-1 pressed .. +1 breathy), aspiration (dB), flutter (%),
    /// double pulsing (0..1) and pulse skewness (-0.5..0.5). Defaults are the modal voice.
    pub fn set_voice(&mut self, phonation: f64, aspiration_db: f64, flutter: f64, double_pulsing: f64, pulse_skewness: f64) {
        self.inner.voice = vt2umora_core::glottis::VoiceDesign { phonation, aspiration_db, flutter, double_pulsing, pulse_skewness }.clamped();
    }
    pub fn set_noise_seed(&mut self, v: u32) { self.inner.noise_seed = v as u64; }
    #[wasm_bindgen(getter)]
    pub fn style(&self) -> String {
        match self.style { OtoStyle::Single => "single", OtoStyle::Vcv => "vcv", OtoStyle::Cvvc => "cvvc", OtoStyle::Hybrid => "hybrid" }.to_string()
    }
}

/// The synthesiser of one worker: a speaker and its consonant targets.
#[wasm_bindgen]
pub struct Engine {
    speaker: Speaker,
    editor: ConsonantEditor,
}

#[wasm_bindgen]
impl Engine {
    /// With `speaker_xml` empty the bundled speaker (JD3) is used.
    #[wasm_bindgen(constructor)]
    pub fn new(speaker_xml: &str) -> Result<Engine, JsError> {
        let xml = if speaker_xml.trim().is_empty() { BUNDLED_SPEAKER } else { speaker_xml };
        let speaker = Speaker::from_xml(xml).map_err(|e| JsError::new(&format!("speaker file: {e}")))?;
        let editor = ConsonantEditor::from_speaker(&speaker).ok_or_else(|| JsError::new("speaker file has no consonant shapes"))?;
        Ok(Engine { speaker, editor })
    }

    /// Applies the consonant editor's state (`ConsonantModel::state_text`): edited reference
    /// shapes and hand-made targets. An empty text restores the defaults of the speaker file.
    pub fn apply_consonant_state(&mut self, text: &str) -> Result<(), JsError> {
        let mut fresh = ConsonantEditor::from_speaker(&self.speaker).ok_or_else(|| JsError::new("speaker file has no consonant shapes"))?;
        fresh.apply_text(text).map_err(|e| JsError::new(&e))?;
        self.editor = fresh;
        Ok(())
    }

    /// Renders a line to look at: audio, traces (smallest cross-section, glottis, ...) and the
    /// sagittal contours of every 400 Hz step. Takes as long as the audio lasts or more.
    pub fn preview(&self, line_text: &str, config: &BatchConfig) -> Result<Preview, JsError> {
        let morae = vt2umora_core::kana::split_morae(line_text).map_err(|e| JsError::new(&e.to_string()))?;
        let inner = batch::render_preview(&self.speaker, &self.editor, &morae, &config.inner).map_err(|e| JsError::new(&e))?;
        let labels = morae.iter().map(|m| m.kana.clone()).collect();
        Ok(Preview { inner, labels })
    }

    /// Renders one line of a list (text of the line, `index` = position among the readable
    /// lines, which also numbers the WAV file).
    pub fn render_line(&self, line_text: &str, index: usize, config: &BatchConfig) -> Result<RenderedLine, JsError> {
        let morae = vt2umora_core::kana::split_morae(line_text).map_err(|e| JsError::new(&e.to_string()))?;
        let r = batch::render_line(&self.speaker, &self.editor, index, &morae, &config.inner).map_err(|e| JsError::new(&e))?;
        Ok(RenderedLine { inner: r })
    }
}

/// One rendered line: the WAV file and its oto entries.
#[wasm_bindgen]
pub struct RenderedLine {
    inner: LineResult,
}

#[wasm_bindgen]
impl RenderedLine {
    #[wasm_bindgen(getter)]
    pub fn wav_name(&self) -> String { self.inner.wav_name.clone() }
    #[wasm_bindgen(getter)]
    pub fn wav_crc32(&self) -> u32 { vt2umora_core::zip::crc32(&self.inner.wav) }
    pub fn wav(&self) -> Vec<u8> { self.inner.wav.clone() }
    #[wasm_bindgen(getter)]
    pub fn frq_crc32(&self) -> u32 { vt2umora_core::zip::crc32(&self.inner.frq) }
    pub fn frq(&self) -> Vec<u8> { self.inner.frq.clone() }
    #[wasm_bindgen(getter)]
    pub fn entry_count(&self) -> usize { self.inner.entries.len() }
    pub fn entry_alias(&self, k: usize) -> String { self.inner.entries[k].alias.clone() }
    /// `[offset, consonant, cutoff, preutterance, overlap]` in ms.
    pub fn entry_times(&self, k: usize) -> Vec<f64> {
        let e: &OtoEntry = &self.inner.entries[k];
        vec![e.offset, e.consonant, e.cutoff, e.preutterance, e.overlap]
    }
}

/// Collects the rendered lines (in list order) and builds the voicebank.
#[wasm_bindgen]
pub struct Assembler {
    results: Vec<LineResult>,
    metas: Vec<WavMeta>,
    errors: Vec<String>,
    built: Option<Assembled>,
}

#[wasm_bindgen]
pub fn new_assembler() -> Assembler {
    Assembler { results: vec![], metas: vec![], errors: vec![], built: None }
}

/// Streaming ZIP manifest built without copying WAV bytes into Wasm memory.
#[wasm_bindgen]
pub struct StreamArchive {
    inner: StreamPlan,
}

#[wasm_bindgen]
impl StreamArchive {
    #[wasm_bindgen(getter)]
    pub fn kept_count(&self) -> usize { self.inner.kept_indices.len() }
    pub fn kept_index(&self, k: usize) -> usize { self.inner.kept_indices[k] }
    pub fn local_header(&mut self, k: usize) -> Vec<u8> { std::mem::take(&mut self.inner.local_headers[k]) }
    pub fn frq_header(&mut self, k: usize) -> Vec<u8> { std::mem::take(&mut self.inner.frq_headers[k]) }
    pub fn trailer(&mut self) -> Vec<u8> { std::mem::take(&mut self.inner.trailer) }
    #[wasm_bindgen(getter)]
    pub fn entries(&self) -> usize { self.inner.entries }
    #[wasm_bindgen(getter)]
    pub fn files(&self) -> usize { self.inner.files }
    #[wasm_bindgen(getter)]
    pub fn total_bytes(&self) -> f64 { self.inner.total_bytes as f64 }
    pub fn oto_text(&self) -> String { self.inner.oto_text.clone() }
    pub fn errors(&self) -> Vec<String> { self.inner.errors.clone() }
}

#[wasm_bindgen]
impl Assembler {
    /// Adds a line rendered by a worker. Lines must be added in list order.
    pub fn add_line(&mut self, line: &RenderedLine) {
        self.results.push(line.inner.clone());
    }
    /// Adds a line from its parts (when the result came over `postMessage`): returns its index.
    pub fn add_wav(&mut self, wav_name: &str, wav: Vec<u8>) -> usize {
        self.results.push(LineResult { wav_name: wav_name.to_string(), wav, frq: vec![], entries: vec![] });
        self.results.len() - 1
    }
    /// `times` = `[offset, consonant, cutoff, preutterance, overlap]`.
    pub fn add_entry(&mut self, line: usize, alias: &str, times: &[f64]) {
        if times.len() != 5 { return; }
        let wav = self.results[line].wav_name.clone();
        self.results[line].entries.push(OtoEntry { wav, alias: alias.to_string(), offset: times[0], consonant: times[1], cutoff: times[2], preutterance: times[3], overlap: times[4] });
    }
    /// Registers only metadata (`wav_name`, `size`, `crc32`, `frq_size`, `frq_crc32`) for streaming ZIP assembly.
    pub fn add_wav_meta(&mut self, wav_name: &str, size: u32, crc32: u32, frq_size: u32, frq_crc32: u32) -> usize {
        let index = self.metas.len();
        self.metas.push(WavMeta { index, wav_name: wav_name.to_string(), size, crc32, frq_size, frq_crc32, entries: vec![] });
        index
    }
    /// Adds an oto entry for a line registered via `add_wav_meta`.
    pub fn add_meta_entry(&mut self, line: usize, alias: &str, times: &[f64]) {
        if times.len() != 5 { return; }
        let wav = self.metas[line].wav_name.clone();
        self.metas[line].entries.push(OtoEntry { wav, alias: alias.to_string(), offset: times[0], consonant: times[1], cutoff: times[2], preutterance: times[3], overlap: times[4] });
    }
    /// A line that could not be rendered ("N行目「...」: reason").
    pub fn add_error(&mut self, message: &str) { self.errors.push(message.to_string()); }
    /// Builds the streaming ZIP headers and trailer without holding WAV data in Wasm.
    pub fn finish_stream(&mut self, character_name: &str) -> Result<StreamArchive, JsError> {
        let plan = batch::assemble_voicebank_stream(std::mem::take(&mut self.metas), std::mem::take(&mut self.errors), character_name).map_err(|e| JsError::new(&e))?;
        Ok(StreamArchive { inner: plan })
    }
    /// Builds the voicebank; afterwards `zip`, `entries`, `files` and `oto_text` can be read.
    pub fn finish(&mut self, character_name: &str) -> Result<(), JsError> {
        let r = batch::assemble_voicebank_with_text(std::mem::take(&mut self.results), std::mem::take(&mut self.errors), character_name).map_err(|e| JsError::new(&e))?;
        self.built = Some(r);
        Ok(())
    }
    pub fn zip(&self) -> Vec<u8> { self.built.as_ref().map(|b| b.report.zip.clone()).unwrap_or_default() }
    /// Moves the built ZIP bytes out without cloning.
    pub fn take_zip(&mut self) -> Vec<u8> { self.built.as_mut().map(|b| std::mem::take(&mut b.report.zip)).unwrap_or_default() }
    #[wasm_bindgen(getter)]
    pub fn entries(&self) -> usize { self.built.as_ref().map(|b| b.report.entries).unwrap_or(0) }
    #[wasm_bindgen(getter)]
    pub fn files(&self) -> usize { self.built.as_ref().map(|b| b.report.files).unwrap_or(0) }
    /// The oto.ini as text (UTF-8, for the preview; the ZIP has it in Shift_JIS).
    pub fn oto_text(&self) -> String { self.built.as_ref().map(|b| b.oto_text.clone()).unwrap_or_default() }
    /// Lines that could not be rendered, one per entry.
    pub fn errors(&self) -> Vec<String> { self.built.as_ref().map(|b| b.report.errors.clone()).unwrap_or_default() }
}

/// Area (cm^2) below which the tract counts as closed.
#[wasm_bindgen]
pub fn closure_area_cm2() -> f64 {
    vt2umora_core::oto::CLOSURE_AREA_CM2
}

/// A line rendered for the scrub view.
#[wasm_bindgen]
pub struct Preview {
    inner: batch::Preview,
    labels: Vec<String>,
}

fn flat(points: &[vt2umora_core::geom::P2]) -> Vec<f64> {
    points.iter().flat_map(|p| [p.x, p.y]).collect()
}

#[wasm_bindgen]
impl Preview {
    #[wasm_bindgen(getter)]
    pub fn sample_rate(&self) -> f64 { self.inner.rendered.sample_rate }
    #[wasm_bindgen(getter)]
    pub fn duration_s(&self) -> f64 { self.inner.rendered.audio.len() as f64 / self.inner.rendered.sample_rate }
    /// The audio (mono, -1..1) for playback.
    pub fn audio(&self) -> Vec<f32> { self.inner.rendered.audio.iter().map(|v| *v as f32).collect() }

    // sagittal frames (one per 400 Hz step)
    #[wasm_bindgen(getter)]
    pub fn frame_count(&self) -> usize { self.inner.rendered.frames.len() }
    pub fn frame_times(&self) -> Vec<f64> { self.inner.rendered.frames.iter().map(|f| f.t_s).collect() }
    /// Contours as x0, y0, x1, y1, ... in cm.
    pub fn frame_tongue(&self, i: usize) -> Vec<f64> { flat(&self.inner.rendered.frames[i].tongue) }
    pub fn frame_upper(&self, i: usize) -> Vec<f64> { flat(&self.inner.rendered.frames[i].upper) }
    pub fn frame_lower(&self, i: usize) -> Vec<f64> { flat(&self.inner.rendered.frames[i].lower) }
    /// Indices into the tongue contour of the points that touch the palate or the teeth.
    pub fn frame_contact(&self, i: usize) -> Vec<u32> { self.inner.rendered.frames[i].contact.iter().map(|k| *k as u32).collect() }
    /// Smallest distance between the tongue and the upper outline (cm).
    pub fn frame_gap(&self, i: usize) -> f64 { self.inner.rendered.frames[i].tongue_palate_gap_cm }
    /// `[min x, min y, max x, max y]` over all contours of all frames (cm).
    pub fn bounds(&self) -> Vec<f64> {
        let (mut x0, mut y0, mut x1, mut y1) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for f in &self.inner.rendered.frames {
            for p in f.tongue.iter().chain(&f.upper).chain(&f.lower) {
                x0 = x0.min(p.x); y0 = y0.min(p.y); x1 = x1.max(p.x); y1 = y1.max(p.y);
            }
        }
        vec![x0, y0, x1, y1]
    }

    // traces (about every millisecond)
    pub fn trace_times(&self) -> Vec<f64> { self.inner.rendered.traces.iter().map(|t| t.t_s).collect() }
    /// Narrowest cross-section of the supraglottal tract (cm^2).
    pub fn trace_min_area(&self) -> Vec<f64> { self.inner.rendered.traces.iter().map(|t| t.min_area_cm2).collect() }
    /// Opening of the glottis (cm^2).
    pub fn trace_glottal_area(&self) -> Vec<f64> { self.inner.rendered.traces.iter().map(|t| t.glottal_area_cm2).collect() }
    /// Vibration amplitude of the vocal folds (cm): 0 = no voicing.
    pub fn trace_glottal_amplitude(&self) -> Vec<f64> { self.inner.rendered.traces.iter().map(|t| t.glottal_amplitude_cm).collect() }
    pub fn trace_pressure(&self) -> Vec<f64> { self.inner.rendered.traces.iter().map(|t| t.lung_pressure_dpa).collect() }

    // the morae
    #[wasm_bindgen(getter)]
    pub fn mora_count(&self) -> usize { self.labels.len() }
    pub fn mora_label(&self, k: usize) -> String { self.labels[k].clone() }
    /// Symbol of the consonant as realised (a moraic ん shows as n, m, ng or N).
    pub fn mora_consonant(&self, k: usize) -> String { self.inner.items[k].consonant.symbol.to_string() }
    pub fn mora_start(&self, k: usize) -> f64 { self.inner.slots[k].start }
    pub fn mora_consonant_end(&self, k: usize) -> f64 { self.inner.slots[k].consonant_end }
    pub fn mora_end(&self, k: usize) -> f64 { self.inner.slots[k].end }
}

// ---------------------------------------------------------------------------------------------
// Consonant phoneme editor: the three reference shapes of every consonant, the interpolation by
// the position of the context vowel in the vowel triangle, and hand-made targets.
// ---------------------------------------------------------------------------------------------

type ParamArray = [f64; vt2umora_core::speaker::NUM_PARAMS];

fn to_params(values: &[f64]) -> Result<ParamArray, JsError> {
    let mut p: ParamArray = [0.0; vt2umora_core::speaker::NUM_PARAMS];
    if values.len() != p.len() || values.iter().any(|v| !v.is_finite()) {
        return Err(JsError::new(&format!("{} finite values are needed", p.len())));
    }
    p.copy_from_slice(values);
    Ok(p)
}

/// A static vocal tract shape for looking at.
#[wasm_bindgen]
pub struct ShapeView {
    frame: vt2umora_core::render::GeometryFrame,
    min_area: f64,
}

#[wasm_bindgen]
impl ShapeView {
    pub fn tongue(&self) -> Vec<f64> { flat(&self.frame.tongue) }
    pub fn upper(&self) -> Vec<f64> { flat(&self.frame.upper) }
    pub fn lower(&self) -> Vec<f64> { flat(&self.frame.lower) }
    pub fn contact(&self) -> Vec<u32> { self.frame.contact.iter().map(|k| *k as u32).collect() }
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> f64 { self.frame.tongue_palate_gap_cm }
    /// Narrowest cross-section of the supraglottal tract (cm^2).
    #[wasm_bindgen(getter)]
    pub fn min_area(&self) -> f64 { self.min_area }
}

#[wasm_bindgen]
pub struct ConsonantModel {
    speaker: Speaker,
    vt: vt2umora_core::vocal_tract::VocalTract,
    defaults: ConsonantEditor,
    editor: ConsonantEditor,
}

#[wasm_bindgen]
impl ConsonantModel {
    /// With `speaker_xml` empty the bundled speaker (JD3) is used.
    #[wasm_bindgen(constructor)]
    pub fn new(speaker_xml: &str) -> Result<ConsonantModel, JsError> {
        let xml = if speaker_xml.trim().is_empty() { BUNDLED_SPEAKER } else { speaker_xml };
        let speaker = Speaker::from_xml(xml).map_err(|e| JsError::new(&format!("speaker file: {e}")))?;
        let defaults = ConsonantEditor::from_speaker(&speaker).ok_or_else(|| JsError::new("speaker file has no consonant shapes"))?;
        let vt = vt2umora_core::vocal_tract::VocalTract::from_speaker(&speaker);
        Ok(ConsonantModel { speaker, vt, editor: defaults.clone(), defaults })
    }

    // the 19 articulatory parameters
    #[wasm_bindgen(getter)]
    pub fn param_count(&self) -> usize { vt2umora_core::speaker::NUM_PARAMS }
    pub fn param_name(&self, j: usize) -> String { self.speaker.params[j].name.clone() }
    pub fn param_description(&self, j: usize) -> String { self.speaker.params[j].description.clone() }
    pub fn param_unit(&self, j: usize) -> String { self.speaker.params[j].unit.clone() }
    pub fn param_min(&self, j: usize) -> f64 { self.speaker.params[j].min }
    pub fn param_max(&self, j: usize) -> f64 { self.speaker.params[j].max }

    // consonants
    #[wasm_bindgen(getter)]
    pub fn consonant_count(&self) -> usize { self.editor.consonants.len() }
    pub fn consonant_name(&self, i: usize) -> String { self.editor.consonants[i].name.clone() }
    /// How many reference shapes and context vowels of consonant `i` were changed by hand.
    pub fn edit_count(&self, i: usize) -> usize {
        let def = &self.editor.consonants[i];
        let d = &self.defaults.consonants[i];
        [(&def.in_a, &d.in_a), (&def.in_i, &d.in_i), (&def.in_u, &d.in_u)].iter().filter(|(a, b)| a != b).count()
            + self.editor.overrides.iter().filter(|o| o.consonant == def.name).count()
    }

    // shapes of the context vowels
    /// The shape of a vowel of the speaker file (a i u e o); empty if there is none.
    pub fn vowel_params(&self, vowel: &str) -> Vec<f64> {
        self.speaker.shape(vowel).map(|s| s.params.to_vec()).unwrap_or_default()
    }
    /// Position of the vowel in the vowel triangle: tongue α, tongue β, lips α, lips β.
    pub fn coords(&self, vowel: &str) -> Vec<f64> {
        let Some(s) = self.speaker.shape(vowel) else { return vec![] };
        let c = self.editor.vowel_coords(&s.params);
        vec![c.alpha_tongue, c.beta_tongue, c.alpha_lips, c.beta_lips]
    }

    // reference shapes: which = 0 (in /a/), 1 (in /i/), 2 (in /u/)
    pub fn proto(&self, i: usize, which: u32) -> Vec<f64> {
        let d = &self.editor.consonants[i];
        match which { 0 => d.in_a.to_vec(), 1 => d.in_i.to_vec(), _ => d.in_u.to_vec() }
    }
    pub fn set_proto(&mut self, i: usize, which: u32, values: &[f64]) -> Result<(), JsError> {
        let p = to_params(values)?;
        let d = &mut self.editor.consonants[i];
        match which { 0 => d.in_a = p, 1 => d.in_i = p, _ => d.in_u = p }
        Ok(())
    }
    pub fn reset_proto(&mut self, i: usize, which: u32) {
        let w = &self.defaults.consonants[i];
        let d = &mut self.editor.consonants[i];
        match which { 0 => d.in_a = w.in_a, 1 => d.in_i = w.in_i, _ => d.in_u = w.in_u }
    }
    pub fn proto_is_edited(&self, i: usize, which: u32) -> bool {
        self.proto(i, which) != {
            let w = &self.defaults.consonants[i];
            match which { 0 => w.in_a.to_vec(), 1 => w.in_i.to_vec(), _ => w.in_u.to_vec() }
        }
    }

    // targets in the context of a vowel
    /// The target shape: the hand-made one if there is one, else the interpolation.
    pub fn target(&self, i: usize, vowel: &str) -> Vec<f64> {
        let name = &self.editor.consonants[i].name;
        let Some(s) = self.speaker.shape(vowel) else { return vec![] };
        self.editor.target(name, vowel, &s.params).map(|t| t.params.to_vec()).unwrap_or_default()
    }
    /// The interpolation alone, ignoring a hand-made target.
    pub fn interpolated(&self, i: usize, vowel: &str) -> Vec<f64> {
        let def = &self.editor.consonants[i];
        let Some(s) = self.speaker.shape(vowel) else { return vec![] };
        let c = self.editor.vowel_coords(&s.params);
        vt2umora_core::consonant::interpolate_consonant(&def.in_a, &def.in_i, &def.in_u, c).to_vec()
    }
    pub fn is_override(&self, i: usize, vowel: &str) -> bool {
        self.editor.override_for(&self.editor.consonants[i].name, vowel).is_some()
    }
    pub fn set_override(&mut self, i: usize, vowel: &str, values: &[f64]) -> Result<(), JsError> {
        let p = to_params(values)?;
        let name = self.editor.consonants[i].name.clone();
        self.editor.set_override(&name, vowel, p);
        Ok(())
    }
    pub fn clear_override(&mut self, i: usize, vowel: &str) -> bool {
        let name = self.editor.consonants[i].name.clone();
        self.editor.clear_override(&name, vowel)
    }

    // looking at a shape
    pub fn view(&mut self, values: &[f64]) -> Result<ShapeView, JsError> {
        let p = to_params(values)?;
        let (frame, min_area) = vt2umora_core::render::view_shape(&mut self.vt, &p);
        Ok(ShapeView { frame, min_area })
    }

    // state
    /// Everything that differs from the speaker file, as text for `Engine::apply_consonant_state`.
    pub fn state_text(&self) -> String { self.editor.to_text(&self.defaults) }
    pub fn apply_state_text(&mut self, text: &str) -> Result<(), JsError> {
        let mut fresh = self.defaults.clone();
        fresh.apply_text(text).map_err(|e| JsError::new(&e))?;
        self.editor = fresh;
        Ok(())
    }
    pub fn reset_all(&mut self) { self.editor = self.defaults.clone(); }
}
