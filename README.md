# PhysForge

**Modular, zero-install open-source physics & hardware laboratory workbench compiled from Rust to WebAssembly.**

Created by **Burhan Karaduman** — Department of Physics, Middle East Technical University (ODTÜ / METU).

**Live Workbench (GitHub Pages):** [https://burhankaraduman.github.io/physforge/](https://burhankaraduman.github.io/physforge/)

**Related project:** [DetForge Studio](https://github.com/BurhanKARADUMAN/detforge-studio): desktop workbench for simulating particle detectors together with their readout electronics. [![DOI](https://zenodo.org/badge/DOI/10.5281/zenodo.25344485.svg)](https://doi.org/10.5281/zenodo.25344485)

## Modules (6 Integrated Workbenches)

| # | Module | Crate | Key Capabilities |
|---|---|---|---|
| **1** | **Optical Instrument Reader** | `phys-optical-reader` | 7-segment & analog needle decoder (with optional nonlinear tick calibration) -> timestamped CSV with Type-B resolution ($\Delta/\sqrt{12}$) and linear-drift-invariant first-difference Type-A jitter uncertainty. |
| **2** | **Physics LaTeX Linter** | `phys-latex-linter` | SI dimensional analysis (`\frac`, `\sqrt`, `\sin^2`, `e^{-t/\tau}`, `\begin{align}`) + multi-regime randomized numerical consistency checking (not a symbolic proof) + VS Code extension (`apps/vscode-ext`). |
| **3** | **Live WebSerial DAQ & DSP** | `phys-daq-dsp` | Browser DAQ for STM32/Arduino via WebSerial (`docs/WEBSERIAL_PROTOCOL.md`, `firmware/stm32_uart_daq_example.c`), Radix-2 FFT with coherent window gain, Biquad IIR filters, peak coincidence counting, and cross-correlation. |
| **4** | **Inverse Problem & Tomography Lab** | `phys-reconstruction` | 2D phantoms, consistent forward/adjoint Radon operators, Beer-Lambert Poisson noise with audited zero-photon regularization, BP, FBP (Ram-Lak / Shepp-Logan), iterative SART, and RMSE/PSNR/global-SSIM metrics. |
| **5** | **Detector & Signal Chain Lab** | `phys-signal-chain` | PMT / finite-microcell SiPM (Poisson p.e. + Polya/Gamma gain, saturation, crosstalk, afterpulsing, DCR) -> 1-pole TIA noise (continuous & discrete ENBW) -> ideal N-bit ADC -> LE/CFD -> event-matched efficiency, histogram & Gaussian-equiv FWHM, and Knoll dead-time models. |
| **6** | **Uncertainty Graph & Error Budget** | `phys-uncertainty-graph` | Reverse-mode autodiff DAG, checked SI dimensions, zero-pivot-safe Cholesky PSD validation, correlated Monte Carlo (Normal + Gaussian-copula Uniform/LogNormal/Poisson), variance-share budget, and LaTeX table export. |

## Quick Start & Testing

```bash
# 1. Format, lint, and run Rust test suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace

# 2. Run independent Python numerical validation & Node.js tests
python3 validation/run_numerical_validation.py
node --test tests/js/*.test.mjs

# 3. Build WebAssembly bundles (web + VS Code extension)
wasm-pack build crates/wasm-bridge --target web --out-dir ../../apps/web/pkg
wasm-pack build crates/wasm-bridge --target nodejs --out-dir ../../apps/vscode-ext/wasm

# 4. Serve locally (open http://localhost:8080)
python3 -m http.server 8080 -d apps/web
```

## Scientific Transparency & Documentation
- [ARCHITECTURE.md](ARCHITECTURE.md) — Crate boundaries and design principles
- [SCIENTIFIC_METHODS.md](SCIENTIFIC_METHODS.md) — Mathematical models, equations, and references
- [VALIDATION.md](VALIDATION.md) — Validation hierarchy (Levels 1–4 verified; Level 5 experimental data pending)
- [LIMITATIONS.md](LIMITATIONS.md) — Explicit scope boundaries and model approximations
- [CONTRIBUTING.md](CONTRIBUTING.md) — Engineering and scientific standards
- [CHANGELOG.md](CHANGELOG.md) — Release and upgrade history

## License & Attribution

Licensed under the **Apache License, Version 2.0** (see `LICENSE` and `NOTICE`).
Copyright 2026 **Burhan Karaduman**. All redistributions must retain the `NOTICE` attribution under Apache-2.0 Section 4(d).
