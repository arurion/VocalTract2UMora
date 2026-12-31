//! VocalTract2UMora core: pure-Rust, dependency-free DSP / physics.
//!
//! Module map (see docs/ARCHITECTURE.md):
//! - `lf`        LF glottal flow model, Rd mapping, editor preview (implemented)
//! - `fft`       radix-2 FFT                                     (implemented)
//! - `geometry`  speaker skeleton scalers                       (scaffold)
//! - `oto`       UTAU oto.ini entry model                       (scaffold)
//! - `tract`, `consonant`, `batch` are planned; see roadmap.

pub mod batch;
pub mod consonant;
pub mod fft;
pub mod frq;
pub mod geom;
pub mod gesture;
pub mod geometry;
pub mod glottis;
pub mod iir;
pub mod kana;
pub mod lf;
pub mod lists;
pub mod mora;
pub mod oto;
pub mod render;
pub mod speaker;
pub mod splines;
pub mod surface;
pub mod synth;
pub mod tds;
pub mod tube;
pub mod vocal_tract;
pub mod xml;
pub mod zip;
