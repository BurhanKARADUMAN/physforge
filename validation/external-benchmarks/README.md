# PhysForge External Reference Benchmarks

This directory defines pinned, reproducible GATE/Geant4 Monte Carlo reference
inputs. The evidence is explicitly separated from experimental validation.

## Included datasets

| Dataset | Input | Recomputed / checked quantities | Important exclusions |
|---|---|---|---|
| RadiantDAQ fluorescence control | Four event-level CSV exports plus run metrics; 40,000 incident 511 keV gamma histories | Event counts, 400-440 keV and 490-520 keV windows, Wilson intervals, Fisher exact test | No optical collection, SiPM/PMT response, experimental resolution, or absolute detector efficiency |
| Proton GATE physics-list campaign | 36 run-level rows; 1.8 million proton histories | Group means, sample SD, SEM, Student-t intervals across three seeds | No raw MHD/RAW volumes or event-level secondaries; R80 is not CSDA range |
| Proton water depth profiles | Four 400-bin profiles at 70, 100, 150, 200 MeV; 50,000 primaries each; 1 mm bins | Rust recomputation of peak depth, distal R80/R20, falloff, integrated Edep, scored fraction, and peak/entrance ratio | One seed per energy; EM-only; not measured dose or clinical dosimetry |

The immutable source commit IDs, paths, SHA-256 values and Git blob IDs are in
`manifest.json`. `validation/fetch_external_benchmarks.py` downloads source
files only from those pinned commits and validates hashes before saving them.
The `validation/run_external_benchmarks.py` runner repeats the content-hash
checks before its statistical reaggregation.

## Run locally (Windows PowerShell)

From the PhysForge repository root:

```powershell
py -3 validation/fetch_external_benchmarks.py
py -3 validation/run_external_benchmarks.py --output validation/reports/external_benchmark_report.json
py -3 -m unittest discover -s validation -p "test_external_benchmarks.py"
cargo test -p phys-depth-dose
cargo run -p phys-depth-dose --bin proton-profile-benchmark -- validation/external-benchmarks/data/proton_water_50k validation/external-benchmarks/data/proton_water_50k/quantitative_metrics.csv validation/reports/proton_depth_dose_rust_report.json
```

Downloaded source CSVs are excluded from Git by `.gitignore` and are fetched
again in CI. The Proton GATE repository has no repository-level LICENSE at the
pinned commit; its CSVs are attributed to the source repository and are not
redistributed in this repository.

## Evidence and interpretation rules

- All three sources are GATE/Geant4 simulation exports, not independent
  laboratory measurements.
- RadiantDAQ native ROOT files and complete raw histories are not included in
  the public archive. Its fluorescence switch is a crystal-region override,
  not a global fluorescence-off test. The 327 selected ROI events are not an
  absolute detection efficiency.
- The 36-run proton physics-list campaign has three independent seeds for each
  physics/energy group, but only run-level summary rows are published. Its
  confidence intervals describe between-seed sampling and exclude systematic
  effects.
- The four water depth profiles are a separate EM-only (`emstandard_opt3`)
  campaign with one seed per energy. They contain energy deposition per
  primary per 1 mm scoring bin, not absorbed dose in Gy.
- The Rust `phys-depth-dose` crate independently reimplements the profile
  calculations and compares them with the source `quantitative_metrics.csv`.
  Because that summary was derived from the same profile exports, this is an
  implementation/processing consistency check, not an independent measurement
  or validation of Geant4 physics.
- R80 is the distal 80% crossing of the scored energy-deposition profile. It is
  not CSDA range. The companion PSTAR reference is reported only as context and
  is not used as a like-for-like validation target.
- These checks do not experimentally validate PhysForge's PMT, SiPM, TIA,
  optical-response or proton-transport physics models.

## CI

The feature-branch workflow fetches and verifies all pinned data, runs the
Python statistical reaggregation and tests, runs the Rust depth-profile
comparison, then uploads both JSON reports as the
`physforge-external-benchmark-report` Actions artifact.
