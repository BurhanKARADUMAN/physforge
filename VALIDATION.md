# PhysForge Validation Status

Copyright 2026 Burhan Karaduman (Apache-2.0)

## Validation Hierarchy Summary

| Level | Description | Evidence in Repository | Status |
|---|---|---|---|
| **Level 1 — Mathematical** | Analytical conservation laws, SI identities, discrete adjoint `<Ax,y> = <x,A^Ty>`, Jury stability, ENBW convergence | Rust unit tests + `validation/run_numerical_validation.py` | **Verified** |
| **Level 2 — Numerical** | Zero-pivot non-PSD rejection, `τ_r ≈ τ_d` limit, compound Poisson-Gamma moments, non-Gaussian MC moments, overflow guards | Rust regression tests + `validation/reports/numerical_validation_report.json` | **Verified** |
| **Level 3 — Reference** | CODATA 2022 constants, Knoll dead-time curves, Shepp-Logan FBP benchmark | Rust unit tests | **Verified** |
| **Level 4 — Synthetic** | Synthetic coincident detector pipeline, synthetic 7-segment & analog dial frames, limited-angle CT | Rust integration tests | **Verified** |
| **Level 5 — Experimental** | Comparison against independently acquired real laboratory hardware data | `validation/reference-data/` (ready for datasets) | **Harness ready; awaiting real lab data** |

## Test Inventory
- **Rust Workspace Tests:** 64 unit & integration tests passing across 8 crates (`phys-core`: 13, `phys-signal-chain`: 10, `phys-uncertainty-graph`: 11, `phys-daq-dsp`: 6, `phys-optical-reader`: 5, `phys-reconstruction`: 5, `phys-latex-linter`: 9, `phys-wasm-bridge`: 5).
- **Independent Python Numerical Validation:** 5/5 checks passed (`validation/run_numerical_validation.py`, report saved in `validation/reports/numerical_validation_report.json`).
- **JavaScript / Extension Checks:** 4/4 tests passed (`node --test tests/js/*.test.mjs`).

## Reproducing All Checks

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace
python3 validation/run_numerical_validation.py
python3 validation/run_level5_validation.py --validate-templates
node --test tests/js/*.test.mjs
```
