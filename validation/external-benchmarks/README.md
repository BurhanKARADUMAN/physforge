# PhysForge external reference benchmarks (first tranche)

This folder defines a pinned, reproducible benchmark input set. It deliberately separates external simulation evidence from experimental validation.

## Included datasets

| Dataset | Input | What is recomputed | What it does **not** establish |
|---|---|---|---|
| RadiantDAQ fluorescence control | 4 event-level CSV exports (40,000 incident 511 keV gamma histories) + source run metrics | per-seed event counts, 400–440 keV and 490–520 keV counts, Wilson intervals, Fisher exact test | PMT/SiPM response, optical collection, experimental resolution, absolute detector efficiency, global fluorescence-off physics |
| Proton GATE physics-list campaign | 36 run-level rows (1.8 million proton histories) | group means, sample SD, SEM, Student-t intervals (df=2), comparison with rounded published means | Raw voxel/phase-space reproduction, CSDA range, measured dose, clinical dosimetry, systematic uncertainty |

The datasets and their source commit pins, paths and SHA-256 values are in `manifest.json`. Files are downloaded by `validation/fetch_external_benchmarks.py` and hash-checked before being saved. The benchmark runner repeats the hashes before analysis.

## Run locally (Windows PowerShell)

From the PhysForge repository root, on the dedicated feature branch:

```powershell
python validation/fetch_external_benchmarks.py
python validation/run_external_benchmarks.py --output validation/reports/external_benchmark_report.json
python -m unittest discover -s validation -p "test_external_benchmarks.py"
```

If the `python` command is not available but the Windows Python launcher is installed, use `py -3` in place of `python`.

## Evidence and interpretation rules

- Both sources are Monte Carlo simulation exports produced with GATE 9.4 / Geant4 11.2.2. They are **not** independent laboratory measurements.
- RadiantDAQ's source repository states that native ROOT files and complete raw histories are not part of the public archive; we can verify the published derived CSV exports, not byte-level reproduce the native ROOT contents.
- RadiantDAQ's 40k control changes crystal-region fluorescence flags. Do not call it a global fluorescence-off test. The 327 selected ROI tracks do not imply 100% detection efficiency.
- Proton GATE provides run-level summaries but not the original per-run MHD/RAW volumes, full logs or event-level secondaries. R80 is a distal profile crossing, not CSDA range.
- The Proton GATE repository did not contain a repository-level LICENSE file at the pinned commit. The dataset is attributed to the same author account. Do not redistribute it outside this project without confirming rights.
- These benchmarks validate provenance checks and independent statistical reaggregation. They do not turn PhysForge's simplified PMT/SiPM or TIA models into experimentally validated models.

## CI

The feature-branch workflow should run both:

```bash
python3 validation/run_external_benchmarks.py
python3 -m unittest discover -s validation -p "test_external_benchmarks.py"
```

The helper `apply_external_benchmarks.ps1` inserts those commands into the existing Python validation step without replacing or editing any existing dataset or source file.
