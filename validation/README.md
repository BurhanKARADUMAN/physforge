# PhysForge Scientific Validation Framework

Copyright 2026 Burhan Karaduman (Apache-2.0)

This directory organizes PhysForge's verification and validation (V&V) hierarchy into five explicit levels:

| Level | Scope | Current Status |
|---|---|---|
| **Level 1 — Mathematical Validation** | Comparison of core equations against closed-form analytical identities (charge conservation, ENBW, Jury stability, discrete adjoint `<Ax,y> = <x,A^Ty>`, SI dimensional identities). | **Implemented & automated** (Rust unit tests + `run_numerical_validation.py`). |
| **Level 2 — Numerical Validation** | Convergence, floating-point stability, edge cases (`τ_r ≈ τ_d`, zero-pivot non-PSD matrices, overflow, zero-photon bins, non-Gaussian MC moments). | **Implemented & automated**. |
| **Level 3 — Reference Implementation Validation** | Cross-check of CODATA 2022 constants (NIST), Shepp-Logan phantom / FBP benchmarks, and Knoll dead-time curves. | **Implemented** (deterministic reference checks). |
| **Level 4 — Synthetic Measurement Validation** | End-to-end synthetic pipelines with known ground truth (coincident photon pairs, synthetic 7-segment / analog dial frames, limited-angle CT). | **Implemented**. |
| **Level 5 — Experimental Validation** | Comparison against independently acquired real laboratory measurements (oscilloscope traces, PMT/SiPM MCA spectra, real CT sinograms). | **Not yet performed** — `reference-data/` is structured to accept real datasets with provenance, licensing, units, and calibration metadata once acquired. |

## Running the Independent Numerical Validation Suite

```bash
python3 validation/run_numerical_validation.py
```

Outputs a reproducible JSON report to `validation/reports/numerical_validation_report.json`.
