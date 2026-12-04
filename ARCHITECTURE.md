# PhysForge Architecture

Copyright 2026 Burhan Karaduman (Apache-2.0)

## Workspace Structure

PhysForge separates deterministic, platform-independent physics kernels from WebAssembly bindings and browser/editor interfaces:

- **`crates/core` (`phys-core`)**: Seven-base SI `Dimension` (`[i8; 7]`) with checked overflow arithmetic, `Quantity` with explicit independent and correlated uncertainty propagation, CODATA 2022 physical constants (`CONSTANT_REGISTRY`), `Unit`, `PhysicsError`, and embedded attribution (`attribution.rs`).
- **`crates/signal-chain` (`phys-signal-chain`)**: Module 5 — Poisson primary photoelectron counting + Polya/Gamma avalanche gain, finite-microcell SiPM saturation/crosstalk/afterpulsing/DCR, double-exponential pulse shaping, first-order TIA noise (continuous and discrete ENBW), ideal N-bit ADC, Leading-Edge & CFD discriminators, event-level trigger matching, coincidence timing resolution (histogram & Gaussian-equivalent FWHM), and Knoll dead-time models.
- **`crates/uncertainty-graph` (`phys-uncertainty-graph`)**: Module 6 — Reverse-mode autodiff DAG, SI dimensional validation, formula parser, zero-pivot-safe Cholesky PSD verification, correlated Monte Carlo (Normal + Gaussian-copula Uniform/LogNormal/Poisson), variance-share error budget, and LaTeX table export.
- **`crates/daq-dsp` (`phys-daq-dsp`)**: Module 3 — Zero-dependency Radix-2 FFT with coherent window gain, Direct Form II Transposed Biquad IIR filters with Jury stability & analytical frequency response, peak detection, coincidence counting, and normalized cross-correlation.
- **`crates/optical-reader` (`phys-optical-reader`)**: Module 1 — Adaptive-contrast 7-segment decoder, radial-projection analog gauge decoder with optional nonlinear tick calibration, and combined Type-B + drift-invariant first-difference Type-A uncertainty.
- **`crates/reconstruction` (`phys-reconstruction`)**: Module 4 — Synthetic phantoms, discrete forward & exact adjoint Radon operators (`RAY_STEP_PIXELS = 0.5`), Beer-Lambert Poisson transmission with audited zero-photon Jeffreys regularization, BP, FBP (Ram-Lak / Shepp-Logan), iterative SART, and RMSE/PSNR/global-SSIM metrics.
- **`crates/latex-linter` (`phys-latex-linter`)**: Module 2 — LaTeX expression parser with explicit rejection of unsupported calculus/vector operators, SI dimensional inference, and multi-regime randomized numerical consistency checking.
- **`crates/wasm-bridge` (`phys-wasm-bridge`)**: Unified `wasm-bindgen` + `serde-wasm-bindgen` facade exposing all six modules and provenance verification to `apps/web` and `apps/vscode-ext`.

## Isolation & Portability Rules
- All 7 physics crates are pure Rust with zero browser/WASM runtime dependencies and deterministic PRNGs (SplitMix64).
- `apps/web` uses zero-bundler ES6 modules + HTML5 Canvas with bilingual TR/EN support.
- `apps/vscode-ext` loads the Node.js WASM build (`wasm-pack --target nodejs`).
