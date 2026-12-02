// SPDX-License-Identifier: GPL-3.0-or-later
//! Tube model: a chain of short tube sections (CGS units: cm, cm^2, cm^3).
//!
//! The layout and default values follow VocalTractLab's `Tube` (trachea, two glottal
//! sections, pharynx and mouth, the nasal cavity, piriform fossa and paranasal sinuses).

use crate::geometry::SpeakerGeometry;

pub const NUM_TRACHEA: usize = 23;
pub const NUM_GLOTTIS: usize = 2;
pub const NUM_PHARYNX: usize = 16;
pub const NUM_MOUTH: usize = 24;
pub const NUM_SUPRAGLOTTAL: usize = NUM_PHARYNX + NUM_MOUTH;

pub const FIRST_TRACHEA: usize = 0;
pub const LAST_TRACHEA: usize = NUM_TRACHEA - 1;
pub const LOWER_GLOTTIS: usize = NUM_TRACHEA;
pub const UPPER_GLOTTIS: usize = NUM_TRACHEA + 1;
pub const FIRST_PHARYNX: usize = NUM_TRACHEA + NUM_GLOTTIS;
pub const FIRST_MOUTH: usize = FIRST_PHARYNX + NUM_PHARYNX;
pub const LAST_MOUTH: usize = FIRST_MOUTH + NUM_MOUTH - 1;
pub const NUM_SECTIONS: usize = NUM_TRACHEA + NUM_GLOTTIS + NUM_SUPRAGLOTTAL;
/// Last pharynx section: the nasal cavity branches off here (as in VTL).
pub const LAST_PHARYNX: usize = FIRST_MOUTH - 1;
/// Index of the nasal sections in the acoustic simulation (after the oral chain).
pub const FIRST_NOSE: usize = NUM_SECTIONS;
pub const LAST_NOSE: usize = NUM_SECTIONS + NUM_NOSE - 1;

/// Nasal cavity: 19 sections of 0.6 cm each (VTL `Tube::initNasalCavity`).
pub const NUM_NOSE: usize = 19;
pub const NUM_FOSSA: usize = 5;
pub const NUM_SINUS: usize = 4;
pub const FIRST_FOSSA: usize = FIRST_NOSE + NUM_NOSE;
pub const LAST_FOSSA: usize = FIRST_FOSSA + NUM_FOSSA - 1;
pub const FIRST_SINUS: usize = FIRST_FOSSA + NUM_FOSSA;
pub const LAST_SINUS: usize = FIRST_SINUS + NUM_SINUS - 1;
/// Pharynx section (offset from `FIRST_PHARYNX`) where the piriform fossa branches off.
pub const FOSSA_COUPLING_SECTION: usize = 3;
/// Nose sections (offset from `FIRST_NOSE`) where the four paranasal sinuses branch off.
pub const SINUS_COUPLING_SECTION: [usize; NUM_SINUS] = [8, 9, 11, 12];
pub const DEFAULT_NASAL_CAVITY_LENGTH_CM: f64 = 11.4;
pub const DEFAULT_PIRIFORM_FOSSA_LENGTH_CM: f64 = 3.0;
pub const DEFAULT_PIRIFORM_FOSSA_VOLUME_CM3: f64 = 2.0;
/// Number of nasal sections whose area is interpolated from the velum opening.
const NUM_VELUM_COUPLED: usize = 4;
const NOSE_AREA_CM2: [f64; NUM_NOSE] = [
    1.63, 2.07, 2.72, 3.59, 4.24, 3.26, 3.04, 3.04, 2.72, 2.5, 2.39, 2.39, 1.85, 0.76, 1.41, 1.74, 1.30, 1.74, 0.76,
];
/// Paranasal sinus measurements from Dang & Honda (1994), Subject 1 (as in VTL).
const SINUS_VOLUME_CM3: [f64; NUM_SINUS] = [11.3, 6.8, 33.0, 6.2];
const SINUS_NECK_LENGTH_CM: [f64; NUM_SINUS] = [0.3, 0.3, 0.45, 1.0];
const SINUS_NECK_AREA_CM2: [f64; NUM_SINUS] = [0.185, 0.185, 0.145, 0.11];
const SINUS_WALL_RESISTANCE: f64 = 6500.0;

pub const MIN_AREA_CM2: f64 = 0.01e-2;
pub const STANDARD_WALL_MASS: f64 = 2.4;
pub const STANDARD_WALL_RESISTANCE: f64 = 5000.0;
pub const STANDARD_WALL_STIFFNESS: f64 = 100_000.0;

/// Which articulator a section lies in (used later for fricative noise sources).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Articulator {
    VocalFolds,
    Tongue,
    LowerIncisors,
    LowerLip,
    #[default]
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Section {
    pub area_cm2: f64,
    pub length_cm: f64,
    pub wall_mass: f64,
    pub wall_resistance: f64,
    pub wall_stiffness: f64,
    pub articulator: Articulator,
}

impl Section {
    pub fn volume_cm3(&self) -> f64 {
        self.area_cm2 * self.length_cm
    }
}

/// One paranasal sinus modelled as a Helmholtz resonator coupled to a nasal section.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SinusSection {
    pub area_cm2: f64,
    pub length_cm: f64,
    pub volume_cm3: f64,
    pub wall_mass: f64,
    pub wall_resistance: f64,
    pub wall_stiffness: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tube {
    pub sections: Vec<Section>,
    /// Position of the upper incisors, measured from the upper end of the glottis (cm).
    pub teeth_position_cm: f64,
    /// Aspiration noise strength at the glottis (dB). VTL default: -40 dB.
    pub aspiration_strength_db: f64,
    /// Elevation of the tongue-tip sides: 1 = fricative-like, 0 = plosive-like, < 0 = lateral.
    pub tongue_tip_side_elevation: f64,
    /// Nasal cavity sections (first one is at the velum port).
    pub nose: Vec<Section>,
    /// Nasal cavity length (cm); the 0.6 cm section lengths scale with length / 11.4.
    pub nasal_cavity_length_cm: f64,
    /// Velum opening area (cm^2) last passed to `set_velum_opening`.
    pub velum_opening_cm2: f64,
    /// Factor on the areas of the nasal cavity (speaker geometry: nasal volume scale^(2/3)).
    pub nose_area_scale: f64,
    /// Piriform fossa side branch coupled to pharynx section `FOSSA_COUPLING_SECTION`.
    pub fossa: Vec<Section>,
    pub piriform_fossa_length_cm: f64,
    pub piriform_fossa_volume_cm3: f64,
    /// Four paranasal sinuses coupled to `SINUS_COUPLING_SECTION` in the nasal cavity.
    pub sinuses: Vec<SinusSection>,
}

impl Default for Tube {
    /// Default trachea (4, 3, then 2.5 cm^2, 1 cm per section), glottis 0.1 cm^2 x 0.3 cm,
    /// and a 16 cm supraglottal tube of 4 cm^2.
    fn default() -> Self {
        let mut sections = Vec::with_capacity(NUM_SECTIONS);
        for i in 0..NUM_TRACHEA {
            let area = match i { 0 => 4.0, 1 => 3.0, _ => 2.5 };
            sections.push(Section {
                area_cm2: area, length_cm: 1.0, wall_mass: 0.25, wall_resistance: 1000.0,
                wall_stiffness: STANDARD_WALL_STIFFNESS, articulator: Articulator::Other,
            });
        }
        for _ in 0..NUM_GLOTTIS {
            sections.push(Section {
                area_cm2: 0.1, length_cm: 0.3, wall_mass: STANDARD_WALL_MASS,
                wall_resistance: STANDARD_WALL_RESISTANCE, wall_stiffness: STANDARD_WALL_STIFFNESS,
                articulator: Articulator::VocalFolds,
            });
        }
        for _ in 0..NUM_SUPRAGLOTTAL {
            sections.push(Section {
                area_cm2: 4.0, length_cm: 16.0 / NUM_SUPRAGLOTTAL as f64, wall_mass: STANDARD_WALL_MASS,
                wall_resistance: STANDARD_WALL_RESISTANCE, wall_stiffness: STANDARD_WALL_STIFFNESS,
                articulator: Articulator::Other,
            });
        }
        let mut tube = Tube {
            sections, teeth_position_cm: 15.0, aspiration_strength_db: -40.0, tongue_tip_side_elevation: 0.0,
            nose: Vec::new(), nasal_cavity_length_cm: 0.0, velum_opening_cm2: 0.0, nose_area_scale: 1.0,
            fossa: Vec::new(), piriform_fossa_length_cm: 0.0, piriform_fossa_volume_cm3: 0.0,
            sinuses: Vec::new(),
        };
        tube.init_nasal_cavity(DEFAULT_NASAL_CAVITY_LENGTH_CM);
        tube.init_piriform_fossa(DEFAULT_PIRIFORM_FOSSA_LENGTH_CM, DEFAULT_PIRIFORM_FOSSA_VOLUME_CM3);
        tube.set_velum_opening(0.0);
        tube
    }
}

impl Tube {
    /// (Re)builds the nasal cavity for the given length (VTL `initNasalCavity`): fixed area
    /// profile, 0.6 cm sections scaled by length / 11.4. Call `set_velum_opening` afterwards.
    pub fn init_nasal_cavity(&mut self, length_cm: f64) {
        self.nasal_cavity_length_cm = length_cm;
        let factor = length_cm / DEFAULT_NASAL_CAVITY_LENGTH_CM;
        self.nose = (0..NUM_NOSE)
            .map(|i| Section {
                area_cm2: NOSE_AREA_CM2[i] * self.nose_area_scale, length_cm: 0.6 * factor, wall_mass: STANDARD_WALL_MASS,
                wall_resistance: STANDARD_WALL_RESISTANCE, wall_stiffness: STANDARD_WALL_STIFFNESS,
                articulator: Articulator::Other,
            })
            .collect();
        let sinus_vol_scale = self.nose_area_scale * self.nose_area_scale.sqrt(); // (scale^(2/3))^(3/2)
        let sinus_len_scale = self.nose_area_scale.sqrt();
        self.sinuses = (0..NUM_SINUS)
            .map(|i| SinusSection {
                area_cm2: SINUS_NECK_AREA_CM2[i] * self.nose_area_scale,
                length_cm: SINUS_NECK_LENGTH_CM[i] * sinus_len_scale,
                volume_cm3: SINUS_VOLUME_CM3[i] * sinus_vol_scale,
                wall_mass: 0.0,
                wall_resistance: SINUS_WALL_RESISTANCE,
                wall_stiffness: STANDARD_WALL_STIFFNESS,
            })
            .collect();
        self.set_velum_opening(self.velum_opening_cm2);
    }

    /// (Re)builds the piriform fossa side branch (VTL `Tube::initPiriformFossa`): linearly
    /// tapering cross-sections over `NUM_FOSSA` sections.
    pub fn init_piriform_fossa(&mut self, length_cm: f64, volume_cm3: f64) {
        self.piriform_fossa_length_cm = length_cm;
        self.piriform_fossa_volume_cm3 = volume_cm3;
        let max_area_cm2 = 2.0 * volume_cm3 / length_cm;
        let section_length_cm = length_cm / NUM_FOSSA as f64;
        self.fossa = (0..NUM_FOSSA)
            .map(|i| Section {
                area_cm2: (max_area_cm2 * (1.0 - (i as f64 + 0.5) / NUM_FOSSA as f64)).max(MIN_AREA_CM2),
                length_cm: section_length_cm,
                wall_mass: STANDARD_WALL_MASS,
                wall_resistance: STANDARD_WALL_RESISTANCE,
                wall_stiffness: STANDARD_WALL_STIFFNESS,
                articulator: Articulator::Other,
            })
            .collect();
    }

    /// Length (cm) of the pharynx and of the oral cavity (lips included) of this tube.
    pub fn pharynx_oral_lengths(&self) -> (f64, f64) {
        let sum = |a: usize, b: usize| self.sections[a..=b].iter().map(|s| s.length_cm).sum::<f64>();
        (sum(FIRST_PHARYNX, LAST_PHARYNX), sum(FIRST_MOUTH, LAST_MOUTH))
    }

    /// The speaker geometry of this tube: total supraglottal length, oral share, nasal scale 1.
    pub fn measured_geometry(&self) -> SpeakerGeometry {
        let (p, o) = self.pharynx_oral_lengths();
        SpeakerGeometry { tract_length_cm: p + o, oral_ratio: o / (p + o), nasal_volume_scale: 1.0 }
    }

    /// Re-scales the tube from the speaker it was made for (`reference`, as measured from its
    /// neutral tube) to another speaker geometry: the lengths of pharynx and oral cavity
    /// separately, the cross-sections with the overall size (to the first power), and the nasal
    /// cavity by its volume. The resonances then move with 1/length (measured: within 2 % for
    /// 14.8 and 11.5 cm from 16.9 cm). A fully similar shape (cross-sections with the square of
    /// the size) is not used: the glottis is not scaled, so a short tract would become narrow
    /// compared with it and get a spurious low resonance (a Helmholtz resonance at the glottis).
    pub fn apply_geometry(&mut self, reference: &SpeakerGeometry, target: &SpeakerGeometry) {
        let size = target.tract_length_cm / reference.tract_length_cm;
        let f_pharynx = target.pharyngeal_length_cm() / reference.pharyngeal_length_cm();
        let f_oral = target.oral_length_cm() / reference.oral_length_cm();
        for (a, b, f) in [(FIRST_PHARYNX, LAST_PHARYNX, f_pharynx), (FIRST_MOUTH, LAST_MOUTH, f_oral)] {
            for sec in &mut self.sections[a..=b] {
                sec.length_cm *= f;
                sec.area_cm2 = (sec.area_cm2 * size).max(MIN_AREA_CM2);
            }
        }
        if (f_pharynx - 1.0).abs() > 1e-12 || (size - 1.0).abs() > 1e-12 {
            self.init_piriform_fossa(
                self.piriform_fossa_length_cm * f_pharynx,
                self.piriform_fossa_volume_cm3 * f_pharynx * size,
            );
        }
        let k = target.nasal_volume_scale / reference.nasal_volume_scale;
        if (k - 1.0).abs() > 1e-12 || self.nose_area_scale != 1.0 {
            self.nose_area_scale = k.powf(2.0 / 3.0);
            self.init_nasal_cavity(self.nasal_cavity_length_cm * k.cbrt());
        }
    }

    /// Sets the velo-pharyngeal port area (VTL `setVelumOpening`): the first four nasal
    /// sections are interpolated quadratically from the opening to the area of section 4.
    pub fn set_velum_opening(&mut self, opening_cm2: f64) {
        self.velum_opening_cm2 = opening_cm2;
        let n = NUM_VELUM_COUPLED;
        let target = NOSE_AREA_CM2[n] * self.nose_area_scale;
        for i in 0..n {
            let a = opening_cm2 + (i * i) as f64 * (target - opening_cm2) / (n * n) as f64;
            self.nose[i].area_cm2 = a.max(MIN_AREA_CM2);
        }
    }

    /// Sets both glottal sections to the same area.
    pub fn set_glottis_area(&mut self, area_cm2: f64) {
        for i in [LOWER_GLOTTIS, UPPER_GLOTTIS] {
            self.sections[i].area_cm2 = area_cm2.max(MIN_AREA_CM2);
            self.sections[i].length_cm = 0.3;
        }
    }

    /// Sets the lengths and areas of the two glottal sections (from the glottis model).
    pub fn set_glottis_geometry(&mut self, length_cm: [f64; 2], area_cm2: [f64; 2]) {
        for (k, i) in [LOWER_GLOTTIS, UPPER_GLOTTIS].into_iter().enumerate() {
            self.sections[i].length_cm = length_cm[k];
            self.sections[i].area_cm2 = area_cm2[k].max(MIN_AREA_CM2);
        }
    }

    /// Sets the 40 supraglottal sections (pharynx then mouth).
    pub fn set_supraglottal(&mut self, length_cm: &[f64], area_cm2: &[f64]) {
        assert_eq!(length_cm.len(), NUM_SUPRAGLOTTAL);
        assert_eq!(area_cm2.len(), NUM_SUPRAGLOTTAL);
        for k in 0..NUM_SUPRAGLOTTAL {
            let s = &mut self.sections[FIRST_PHARYNX + k];
            s.length_cm = length_cm[k];
            s.area_cm2 = area_cm2[k].max(MIN_AREA_CM2);
        }
    }

    /// Assigns the articulator of each of the 40 supraglottal sections (used to place noise sources).
    pub fn set_articulators(&mut self, tags: &[Articulator]) {
        assert_eq!(tags.len(), NUM_SUPRAGLOTTAL);
        for k in 0..NUM_SUPRAGLOTTAL {
            self.sections[FIRST_PHARYNX + k].articulator = tags[k];
        }
    }

    /// Section start positions (cm) along the tract, as in VTL: 0 is the upper end of the
    /// glottis, positions increase towards the lips and are negative in the glottis and trachea.
    pub fn positions(&self) -> Vec<f64> {
        let mut pos = vec![0.0; NUM_SECTIONS];
        let mut p = 0.0;
        for i in (0..FIRST_PHARYNX).rev() {
            p -= self.sections[i].length_cm;
            pos[i] = p;
        }
        let mut p = 0.0;
        for i in FIRST_PHARYNX..NUM_SECTIONS {
            pos[i] = p;
            p += self.sections[i].length_cm;
        }
        pos
    }

    /// Linear interpolation of the supraglottal sections between two tubes (the glottal
    /// sections stay as they are). Areas and lengths are interpolated; the articulator of the
    /// nearer tube is used.
    pub fn interpolate_supraglottal(&mut self, left: &Tube, right: &Tube, ratio: f64) {
        let ratio1 = 1.0 - ratio;
        for i in FIRST_PHARYNX..NUM_SECTIONS {
            let (l, r) = (&left.sections[i], &right.sections[i]);
            let s = &mut self.sections[i];
            s.area_cm2 = (ratio1 * l.area_cm2 + ratio * r.area_cm2).max(MIN_AREA_CM2);
            s.length_cm = ratio1 * l.length_cm + ratio * r.length_cm;
            s.articulator = if ratio < 0.5 { l.articulator } else { r.articulator };
        }
        self.set_velum_opening(ratio1 * left.velum_opening_cm2 + ratio * right.velum_opening_cm2);
        self.init_piriform_fossa(
            ratio1 * left.piriform_fossa_length_cm + ratio * right.piriform_fossa_length_cm,
            ratio1 * left.piriform_fossa_volume_cm3 + ratio * right.piriform_fossa_volume_cm3,
        );
        self.teeth_position_cm = ratio1 * left.teeth_position_cm + ratio * right.teeth_position_cm;
        self.tongue_tip_side_elevation = ratio1 * left.tongue_tip_side_elevation + ratio * right.tongue_tip_side_elevation;
    }

    /// A uniform supraglottal tube of the given total length and area.
    pub fn set_uniform_supraglottal(&mut self, total_length_cm: f64, area_cm2: f64) {
        let l = vec![total_length_cm / NUM_SUPRAGLOTTAL as f64; NUM_SUPRAGLOTTAL];
        let a = vec![area_cm2; NUM_SUPRAGLOTTAL];
        self.set_supraglottal(&l, &a);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn geometry_scaling_sets_the_lengths_and_the_areas() {
        let mut tube = Tube::default();
        tube.set_uniform_supraglottal(16.9, 4.0);
        let reference = tube.measured_geometry();
        assert!((reference.tract_length_cm - 16.9).abs() < 1e-9);
        let target = SpeakerGeometry { tract_length_cm: 12.0, oral_ratio: 0.4, nasal_volume_scale: 0.5 };
        let mut t = tube.clone();
        t.apply_geometry(&reference, &target);
        let g = t.measured_geometry();
        assert!((g.tract_length_cm - 12.0).abs() < 1e-9 && (g.oral_ratio - 0.4).abs() < 1e-9, "{g:?}");
        let size = 12.0 / 16.9;
        assert!((t.sections[FIRST_MOUTH].area_cm2 - 4.0 * size).abs() < 1e-9);
        // The nasal cavity: volume scale 0.5 -> volume 0.5 (lengths ^1/3, areas ^2/3), port untouched.
        let volume = |t: &Tube| t.nose.iter().skip(4).map(|s| s.area_cm2 * s.length_cm).sum::<f64>();
        assert!((volume(&t) / volume(&tube) - 0.5).abs() < 1e-9, "{} vs {}", volume(&t), volume(&tube));
        t.set_velum_opening(0.8);
        assert!((t.nose[0].area_cm2 - 0.8).abs() < 1e-9, "the velum port keeps its area");
        // The reference itself leaves the tube unchanged.
        let mut same = tube.clone();
        same.apply_geometry(&reference, &reference);
        assert_eq!(same, tube);
    }

    #[test]
    fn piriform_fossa_and_sinuses_initialise_with_vtl_defaults() {
        let mut tube = Tube::default();
        assert_eq!(tube.fossa.len(), NUM_FOSSA);
        assert_eq!(tube.sinuses.len(), NUM_SINUS);
        let fossa_vol: f64 = tube.fossa.iter().map(|s| s.volume_cm3()).sum();
        assert!((fossa_vol - DEFAULT_PIRIFORM_FOSSA_VOLUME_CM3).abs() < 1e-12);
        tube.init_piriform_fossa(2.5, 1.5);
        let fossa_vol2: f64 = tube.fossa.iter().map(|s| s.volume_cm3()).sum();
        assert!((fossa_vol2 - 1.5).abs() < 1e-12);
        assert!((tube.fossa[0].area_cm2 - 1.08).abs() < 1e-12);
    }
}
