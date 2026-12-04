//! One-dimensional proton depth-dose profile analysis.
//!
//! This crate analyzes scored GATE/Geant4 energy-deposition profiles. It does
//! not simulate proton transport and it does not convert deposited energy to
//! absorbed dose in Gy. The supplied reference campaign scores MeV per primary
//! in each 1 mm longitudinal bin.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const PROFILE_HEADER: &str = "depth_mm,edep_MeV_per_primary_per_1mm_bin";
const ABS_TOLERANCE: f64 = 1.0e-8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthDoseBin {
    pub depth_mm: f64,
    pub edep_mev_per_primary_per_bin: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthDoseProfile {
    pub bins: Vec<DepthDoseBin>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProfileMetadata {
    pub energy_mev: f64,
    pub primaries: u64,
    pub seed: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthDoseMetrics {
    pub peak_depth_mm: f64,
    pub peak_edep_mev_per_primary_per_bin: f64,
    pub distal_r80_mm: f64,
    pub distal_r20_mm: f64,
    pub distal_falloff_80_20_mm: f64,
    pub integrated_edep_mev_per_primary: f64,
    pub fraction_initial_energy_scored: f64,
    pub peak_to_entrance_ratio: f64,
    pub bin_count: usize,
    pub bin_width_mm: f64,
}

#[derive(Debug, Clone, Copy)]
struct ReferenceRow {
    metadata: ProfileMetadata,
    peak_depth_mm: f64,
    distal_r80_mm: f64,
    distal_r20_mm: f64,
    distal_falloff_80_20_mm: f64,
    pstar_csda_mm: f64,
    integrated_edep_mev_per_primary: f64,
    fraction_initial_energy_scored: f64,
    peak_to_entrance_ratio: f64,
    bin_count: usize,
    bin_width_mm: f64,
}

impl DepthDoseProfile {
    /// Parse the two-column source CSV without accepting extra or reordered fields.
    pub fn from_csv_str(input: &str) -> Result<Self, String> {
        let mut lines = input
            .lines()
            .enumerate()
            .filter(|(_, line)| !line.trim().is_empty());
        let (_, header) = lines
            .next()
            .ok_or_else(|| "profile CSV is empty".to_string())?;
        if header.trim_start_matches('\u{feff}') != PROFILE_HEADER {
            return Err(format!(
                "unexpected profile CSV header: expected '{PROFILE_HEADER}', got '{header}'"
            ));
        }

        let mut bins = Vec::new();
        for (line_index, line) in lines {
            let fields: Vec<&str> = line.split(',').collect();
            if fields.len() != 2 {
                return Err(format!(
                    "profile CSV line {} must contain exactly 2 columns",
                    line_index + 1
                ));
            }
            let depth_mm = parse_f64(fields[0], line_index + 1, "depth_mm")?;
            let edep = parse_f64(
                fields[1],
                line_index + 1,
                "edep_MeV_per_primary_per_1mm_bin",
            )?;
            if edep < 0.0 {
                return Err(format!(
                    "profile CSV line {} has negative deposited energy",
                    line_index + 1
                ));
            }
            bins.push(DepthDoseBin {
                depth_mm,
                edep_mev_per_primary_per_bin: edep,
            });
        }

        let profile = Self { bins };
        profile.validate()?;
        Ok(profile)
    }

    pub fn from_csv_file(path: &Path) -> Result<Self, String> {
        let content = fs::read_to_string(path)
            .map_err(|error| format!("could not read {}: {error}", path.display()))?;
        Self::from_csv_str(&content)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.bins.len() < 5 {
            return Err(
                "a depth-dose profile requires at least 5 bins to define the entrance reference"
                    .to_string(),
            );
        }

        let first = self.bins[0].depth_mm;
        if !first.is_finite() {
            return Err("profile depth coordinates must be finite".to_string());
        }
        let width = self.bins[1].depth_mm - first;
        if !width.is_finite() || width <= 0.0 {
            return Err("profile depth coordinates must be strictly increasing".to_string());
        }
        if (width - 1.0).abs() > 1.0e-9 {
            return Err(format!(
                "this energy-deposition schema requires 1.0 mm bins; got {width} mm"
            ));
        }

        for (index, bin) in self.bins.iter().enumerate() {
            if !bin.depth_mm.is_finite() || !bin.edep_mev_per_primary_per_bin.is_finite() {
                return Err(format!("profile bin {} contains a non-finite value", index));
            }
            if bin.edep_mev_per_primary_per_bin < 0.0 {
                return Err(format!("profile bin {} contains negative energy", index));
            }
            if index > 0 {
                let spacing = bin.depth_mm - self.bins[index - 1].depth_mm;
                let tolerance = 1.0e-9 * width.abs().max(1.0);
                if (spacing - width).abs() > tolerance {
                    return Err(format!(
                        "profile spacing is not uniform at bin {}: expected {}, got {} mm",
                        index, width, spacing
                    ));
                }
            }
        }
        Ok(())
    }

    pub fn analyze(&self, metadata: ProfileMetadata) -> Result<DepthDoseMetrics, String> {
        self.validate()?;
        if !metadata.energy_mev.is_finite() || metadata.energy_mev <= 0.0 {
            return Err("incident proton energy must be finite and positive".to_string());
        }
        if metadata.primaries == 0 {
            return Err("primary history count must be nonzero".to_string());
        }

        let mut peak_index = 0usize;
        for (index, bin) in self.bins.iter().enumerate().skip(1) {
            if bin.edep_mev_per_primary_per_bin > self.bins[peak_index].edep_mev_per_primary_per_bin
            {
                peak_index = index;
            }
        }
        let peak_value = self.bins[peak_index].edep_mev_per_primary_per_bin;
        if peak_value <= 0.0 {
            return Err("profile has no positive energy-deposition peak".to_string());
        }

        let r80 = distal_crossing(&self.bins, peak_index, peak_value * 0.8)
            .ok_or_else(|| "profile has no distal 80% crossing after the peak".to_string())?;
        let r20 = distal_crossing(&self.bins, peak_index, peak_value * 0.2)
            .ok_or_else(|| "profile has no distal 20% crossing after the peak".to_string())?;
        if r20 < r80 {
            return Err("distal R20 is shallower than distal R80".to_string());
        }

        let integrated: f64 = self
            .bins
            .iter()
            .map(|bin| bin.edep_mev_per_primary_per_bin)
            .sum();
        if !integrated.is_finite() || integrated <= 0.0 {
            return Err("integrated deposited energy is not finite and positive".to_string());
        }
        // The upstream quantitative_metrics.csv peak_to_entrance_ratio is
        // reproduced by dividing the peak by the mean of the first five bins
        // (the first 5 mm for this 1 mm scoring grid), not by the first bin.
        let entrance_mean = self
            .bins
            .iter()
            .take(5)
            .map(|bin| bin.edep_mev_per_primary_per_bin)
            .sum::<f64>()
            / 5.0;
        if entrance_mean <= 0.0 {
            return Err(
                "mean entrance deposition over the first five bins must be positive".to_string(),
            );
        }
        let bin_width = self.bins[1].depth_mm - self.bins[0].depth_mm;

        Ok(DepthDoseMetrics {
            peak_depth_mm: self.bins[peak_index].depth_mm,
            peak_edep_mev_per_primary_per_bin: peak_value,
            distal_r80_mm: r80,
            distal_r20_mm: r20,
            distal_falloff_80_20_mm: r20 - r80,
            integrated_edep_mev_per_primary: integrated,
            fraction_initial_energy_scored: integrated / metadata.energy_mev,
            peak_to_entrance_ratio: peak_value / entrance_mean,
            bin_count: self.bins.len(),
            bin_width_mm: bin_width,
        })
    }
}

fn distal_crossing(bins: &[DepthDoseBin], peak_index: usize, threshold: f64) -> Option<f64> {
    for pair in bins[peak_index..].windows(2) {
        let left = pair[0];
        let right = pair[1];
        let y0 = left.edep_mev_per_primary_per_bin;
        let y1 = right.edep_mev_per_primary_per_bin;
        if y0 >= threshold && y1 <= threshold && y0 != y1 {
            let fraction = (threshold - y0) / (y1 - y0);
            return Some(left.depth_mm + fraction * (right.depth_mm - left.depth_mm));
        }
    }
    None
}

fn parse_f64(value: &str, line: usize, field: &str) -> Result<f64, String> {
    let parsed = value
        .trim()
        .parse::<f64>()
        .map_err(|error| format!("line {line}: invalid {field}: {error}"))?;
    if !parsed.is_finite() {
        return Err(format!("line {line}: {field} must be finite"));
    }
    Ok(parsed)
}

fn parse_u64(value: &str, line: usize, field: &str) -> Result<u64, String> {
    value
        .trim()
        .parse::<u64>()
        .map_err(|error| format!("line {line}: invalid {field}: {error}"))
}

fn parse_reference_csv(path: &Path) -> Result<Vec<ReferenceRow>, String> {
    let content = fs::read_to_string(path)
        .map_err(|error| format!("could not read {}: {error}", path.display()))?;
    let mut lines = content
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty());
    let (_, header) = lines
        .next()
        .ok_or_else(|| "reference metrics CSV is empty".to_string())?;
    let columns: Vec<&str> = header.trim_start_matches('\u{feff}').split(',').collect();
    let required = [
        "energy_MeV",
        "primaries",
        "seed",
        "peak_depth_mm",
        "distal_R80_mm",
        "distal_R20_mm",
        "distal_80_20_falloff_mm",
        "PSTAR_CSDA_mm_reference_not_R80",
        "integrated_Edep_MeV_per_primary",
        "fraction_of_initial_energy_scored",
        "peak_to_entrance_ratio",
        "nbins",
        "bin_width_mm",
    ];
    let mut indices = Vec::new();
    for name in required {
        let index = columns
            .iter()
            .position(|column| *column == name)
            .ok_or_else(|| format!("reference metrics CSV is missing column '{name}'"))?;
        indices.push(index);
    }

    let mut rows = Vec::new();
    for (line_index, line) in lines {
        let fields: Vec<&str> = line.split(',').collect();
        if fields.len() != columns.len() {
            return Err(format!(
                "reference metrics CSV line {} has {} columns; expected {}",
                line_index + 1,
                fields.len(),
                columns.len()
            ));
        }
        let value = |position: usize| fields[indices[position]].trim();
        rows.push(ReferenceRow {
            metadata: ProfileMetadata {
                energy_mev: parse_f64(value(0), line_index + 1, "energy_MeV")?,
                primaries: parse_u64(value(1), line_index + 1, "primaries")?,
                seed: parse_u64(value(2), line_index + 1, "seed")?,
            },
            peak_depth_mm: parse_f64(value(3), line_index + 1, "peak_depth_mm")?,
            distal_r80_mm: parse_f64(value(4), line_index + 1, "distal_R80_mm")?,
            distal_r20_mm: parse_f64(value(5), line_index + 1, "distal_R20_mm")?,
            distal_falloff_80_20_mm: parse_f64(
                value(6),
                line_index + 1,
                "distal_80_20_falloff_mm",
            )?,
            pstar_csda_mm: parse_f64(value(7), line_index + 1, "PSTAR_CSDA_mm_reference_not_R80")?,
            integrated_edep_mev_per_primary: parse_f64(
                value(8),
                line_index + 1,
                "integrated_Edep_MeV_per_primary",
            )?,
            fraction_initial_energy_scored: parse_f64(
                value(9),
                line_index + 1,
                "fraction_of_initial_energy_scored",
            )?,
            peak_to_entrance_ratio: parse_f64(value(10), line_index + 1, "peak_to_entrance_ratio")?,
            bin_count: parse_u64(value(11), line_index + 1, "nbins")? as usize,
            bin_width_mm: parse_f64(value(12), line_index + 1, "bin_width_mm")?,
        });
    }
    if rows.is_empty() {
        return Err("reference metrics CSV has no data rows".to_string());
    }
    rows.sort_by(|a, b| a.metadata.energy_mev.total_cmp(&b.metadata.energy_mev));
    Ok(rows)
}

fn compare_value(
    name: &str,
    calculated: f64,
    reference: f64,
    max_error: &mut f64,
) -> Result<(), String> {
    let error = (calculated - reference).abs();
    *max_error = max_error.max(error);
    if error > ABS_TOLERANCE {
        return Err(format!(
            "{name} mismatch: Rust={calculated:.15}, reference={reference:.15}, abs_error={error:.3e}, tolerance={ABS_TOLERANCE:.1e}"
        ));
    }
    Ok(())
}

/// Analyze four pinned GATE water profiles and compare Rust metrics to the
/// separately published quantitative-metrics CSV. The reference CSV is derived
/// from the same profile files, so this is an independent implementation check,
/// not independent experimental/physics validation.
pub fn run_reference_suite(data_dir: &Path, reference_csv: &Path) -> Result<String, String> {
    let references = parse_reference_csv(reference_csv)?;
    if references.len() != 4 {
        return Err(format!(
            "expected 4 reference-energy rows, found {}",
            references.len()
        ));
    }

    let mut seen_seeds = HashSet::new();
    let mut report_profiles = Vec::new();
    for reference in references {
        if !seen_seeds.insert(reference.metadata.seed) {
            return Err(format!(
                "duplicate seed {} in reference metrics",
                reference.metadata.seed
            ));
        }
        if reference.metadata.primaries != 50_000 {
            return Err(format!(
                "{} MeV profile does not declare 50,000 primaries",
                reference.metadata.energy_mev
            ));
        }
        let energy = reference.metadata.energy_mev as u32;
        let file_name = format!(
            "E{energy:03}_N{}_R0_profile.csv",
            reference.metadata.primaries
        );
        let mut path = PathBuf::from(data_dir);
        path.push(&file_name);
        let profile = DepthDoseProfile::from_csv_file(&path)?;
        let calculated = profile.analyze(reference.metadata)?;

        if calculated.bin_count != reference.bin_count {
            return Err(format!(
                "{file_name}: bin-count mismatch: Rust={}, reference={}",
                calculated.bin_count, reference.bin_count
            ));
        }
        let mut max_abs_error = 0.0_f64;
        compare_value(
            "bin_width_mm",
            calculated.bin_width_mm,
            reference.bin_width_mm,
            &mut max_abs_error,
        )?;
        compare_value(
            "peak_depth_mm",
            calculated.peak_depth_mm,
            reference.peak_depth_mm,
            &mut max_abs_error,
        )?;
        compare_value(
            "distal_R80_mm",
            calculated.distal_r80_mm,
            reference.distal_r80_mm,
            &mut max_abs_error,
        )?;
        compare_value(
            "distal_R20_mm",
            calculated.distal_r20_mm,
            reference.distal_r20_mm,
            &mut max_abs_error,
        )?;
        compare_value(
            "distal_80_20_falloff_mm",
            calculated.distal_falloff_80_20_mm,
            reference.distal_falloff_80_20_mm,
            &mut max_abs_error,
        )?;
        compare_value(
            "integrated_Edep_MeV_per_primary",
            calculated.integrated_edep_mev_per_primary,
            reference.integrated_edep_mev_per_primary,
            &mut max_abs_error,
        )?;
        compare_value(
            "fraction_of_initial_energy_scored",
            calculated.fraction_initial_energy_scored,
            reference.fraction_initial_energy_scored,
            &mut max_abs_error,
        )?;
        compare_value(
            "peak_to_entrance_ratio",
            calculated.peak_to_entrance_ratio,
            reference.peak_to_entrance_ratio,
            &mut max_abs_error,
        )?;

        report_profiles.push(format!(
            "    {{\"energy_MeV\":{},\"primaries\":{},\"seed\":{},\"profile_file\":\"{}\",\"bin_count\":{},\"bin_width_mm\":{:.12},\"peak_depth_mm\":{:.12},\"peak_edep_MeV_per_primary_per_bin\":{:.12},\"distal_R80_mm\":{:.12},\"distal_R20_mm\":{:.12},\"distal_80_20_falloff_mm\":{:.12},\"integrated_Edep_MeV_per_primary\":{:.12},\"fraction_of_initial_energy_scored\":{:.12},\"peak_to_entrance_ratio\":{:.12},\"PSTAR_CSDA_mm_reference_not_compared_as_R80\":{:.12},\"reference_match\":true,\"max_abs_error\":{:.3e}}}",
            energy,
            reference.metadata.primaries,
            reference.metadata.seed,
            file_name,
            calculated.bin_count,
            calculated.bin_width_mm,
            calculated.peak_depth_mm,
            calculated.peak_edep_mev_per_primary_per_bin,
            calculated.distal_r80_mm,
            calculated.distal_r20_mm,
            calculated.distal_falloff_80_20_mm,
            calculated.integrated_edep_mev_per_primary,
            calculated.fraction_initial_energy_scored,
            calculated.peak_to_entrance_ratio,
            reference.pstar_csda_mm,
            max_abs_error,
        ));
    }

    Ok(format!(
        "{{\n  \"suite\":\"phys_depth_dose_gate_water_profiles\",\n  \"status\":\"PASS\",\n  \"evidence_class\":\"external_Gate_Geant4_Monte_Carlo_profile_reanalysis_not_experimental_measurement\",\n  \"source_repository\":\"BurhanKARADUMAN/Proton-Therapy-GATE-Simulation\",\n  \"source_commit\":\"26c85c5d855f3a132cd164695ee64e091bbe9a83\",\n  \"simulation\":{{\"software\":\"GATE 9.4 / Geant4 11.2.2\",\"physics_configuration\":\"emstandard_opt3 (EM-only)\",\"geometry\":\"40 cm homogeneous water box\",\"beam_axis\":\"-x; depth axis reconstructed from entrance\",\"scoring\":\"energy deposition per primary per 1 mm bin; not absorbed dose in Gy\"}},\n  \"comparison\":{{\"implementation\":\"Rust phys-depth-dose\",\"reference\":\"upstream quantitative_metrics.csv\",\"absolute_tolerance\":{:.1e},\"matched_profiles\":4,\"checked_quantities\":[\"peak depth\",\"distal R80\",\"distal R20\",\"R80-R20 falloff\",\"integrated Edep per primary\",\"fraction of initial energy scored\",\"peak/entrance ratio\",\"bin width\",\"bin count\"]}},\n  \"profiles\":[\n{}\n  ],\n  \"limitations\":[\"One random seed per energy; no across-seed uncertainty estimate is available for these four profiles.\",\"R80 is a distal energy-deposition profile crossing, not CSDA range. The PSTAR CSDA values are reported as context and are not compared as like-for-like observables.\",\"The reference metrics CSV is derived from these same profile exports; the Rust comparison checks independent reimplementation and processing consistency, not independent physical truth.\",\"No experimental water-tank dose measurement or clinical dosimetry is represented.\",\"The selected GATE setup is electromagnetic-only and does not establish a hadronic-physics benchmark.\"]\n}}\n",
        ABS_TOLERANCE,
        report_profiles.join(",\n"),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_profile() -> DepthDoseProfile {
        DepthDoseProfile {
            bins: vec![
                DepthDoseBin {
                    depth_mm: 0.5,
                    edep_mev_per_primary_per_bin: 1.0,
                },
                DepthDoseBin {
                    depth_mm: 1.5,
                    edep_mev_per_primary_per_bin: 2.0,
                },
                DepthDoseBin {
                    depth_mm: 2.5,
                    edep_mev_per_primary_per_bin: 1.8,
                },
                DepthDoseBin {
                    depth_mm: 3.5,
                    edep_mev_per_primary_per_bin: 1.0,
                },
                DepthDoseBin {
                    depth_mm: 4.5,
                    edep_mev_per_primary_per_bin: 0.25,
                },
                DepthDoseBin {
                    depth_mm: 5.5,
                    edep_mev_per_primary_per_bin: 0.0,
                },
            ],
        }
    }

    #[test]
    fn parses_source_csv_and_computes_linear_distal_crossings() {
        let csv = concat!(
            "depth_mm,edep_MeV_per_primary_per_1mm_bin\n",
            "0.5,1.0\n1.5,2.0\n2.5,1.8\n3.5,1.0\n4.5,0.25\n5.5,0.0\n"
        );
        let profile = DepthDoseProfile::from_csv_str(csv).unwrap();
        let metrics = profile
            .analyze(ProfileMetadata {
                energy_mev: 10.0,
                primaries: 1000,
                seed: 7,
            })
            .unwrap();
        assert_eq!(metrics.peak_depth_mm, 1.5);
        assert!((metrics.distal_r80_mm - 2.75).abs() < 1.0e-12);
        assert!((metrics.distal_r20_mm - 4.3).abs() < 1.0e-12);
        assert!((metrics.distal_falloff_80_20_mm - 1.55).abs() < 1.0e-12);
        assert!((metrics.integrated_edep_mev_per_primary - 6.05).abs() < 1.0e-12);
        assert!((metrics.fraction_initial_energy_scored - 0.605).abs() < 1.0e-12);
        let expected_peak_to_entrance = 2.0 / ((1.0 + 2.0 + 1.8 + 1.0 + 0.25) / 5.0);
        assert!((metrics.peak_to_entrance_ratio - expected_peak_to_entrance).abs() < 1.0e-12);
    }

    #[test]
    fn rejects_uniform_non_one_mm_bin_width() {
        let mut profile = test_profile();
        for (index, bin) in profile.bins.iter_mut().enumerate() {
            bin.depth_mm = 0.5 + 2.0 * index as f64;
        }
        assert!(profile
            .validate()
            .unwrap_err()
            .contains("requires 1.0 mm bins"));
    }

    #[test]
    fn rejects_irregular_depth_spacing() {
        let mut profile = test_profile();
        profile.bins[3].depth_mm = 3.6;
        assert!(profile.validate().unwrap_err().contains("not uniform"));
    }

    #[test]
    fn rejects_negative_deposition() {
        let csv = concat!(
            "depth_mm,edep_MeV_per_primary_per_1mm_bin\n",
            "0.5,1.0\n1.5,2.0\n2.5,-0.1\n"
        );
        assert!(DepthDoseProfile::from_csv_str(csv)
            .unwrap_err()
            .contains("negative"));
    }

    #[test]
    fn rejects_non_finite_values() {
        let csv = concat!(
            "depth_mm,edep_MeV_per_primary_per_1mm_bin\n",
            "0.5,1.0\n1.5,NaN\n2.5,0.0\n"
        );
        assert!(DepthDoseProfile::from_csv_str(csv)
            .unwrap_err()
            .contains("finite"));
    }

    #[test]
    fn rejects_profile_without_distal_threshold_crossing() {
        let profile = DepthDoseProfile {
            bins: vec![
                DepthDoseBin {
                    depth_mm: 0.5,
                    edep_mev_per_primary_per_bin: 1.0,
                },
                DepthDoseBin {
                    depth_mm: 1.5,
                    edep_mev_per_primary_per_bin: 2.0,
                },
                DepthDoseBin {
                    depth_mm: 2.5,
                    edep_mev_per_primary_per_bin: 2.0,
                },
                DepthDoseBin {
                    depth_mm: 3.5,
                    edep_mev_per_primary_per_bin: 2.0,
                },
                DepthDoseBin {
                    depth_mm: 4.5,
                    edep_mev_per_primary_per_bin: 2.0,
                },
            ],
        };
        assert!(profile
            .analyze(ProfileMetadata {
                energy_mev: 10.0,
                primaries: 100,
                seed: 1
            })
            .unwrap_err()
            .contains("80% crossing"));
    }

    #[test]
    fn rejects_wrong_csv_header_and_wrong_column_count() {
        assert!(DepthDoseProfile::from_csv_str("x,y\n0.5,1\n1.5,2\n2.5,1\n").is_err());
        let csv = concat!(
            "depth_mm,edep_MeV_per_primary_per_1mm_bin\n",
            "0.5,1.0,extra\n1.5,2.0\n2.5,1.0\n"
        );
        assert!(DepthDoseProfile::from_csv_str(csv)
            .unwrap_err()
            .contains("exactly 2 columns"));
    }
}
