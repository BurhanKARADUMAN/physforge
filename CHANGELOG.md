# Changelog

## Unreleased — `quality/scientific-validation-upgrade`

### Critical Scientific Corrections
- **`phys-core`:** Added checked `i8` SI dimension arithmetic (`try_mul_dim`, `try_div_dim`, `try_powi`), explicit correlated `Quantity` arithmetic (`try_*_correlated`), overflow/NaN/Inf guards, and CODATA 2022 `CONSTANT_REGISTRY`.
- **`phys-uncertainty-graph`:** Fixed zero-pivot non-PSD bug in `cholesky_psd` with off-diagonal residual and $LL^T \approx R$ verification; rejected duplicate correlation pairs; added Gaussian-copula non-Gaussian Monte Carlo (`Uniform`, `LogNormal`, `Poisson`), singular-derivative autodiff guards, and negative-covariance LaTeX footnote.
- **`phys-signal-chain`:** Replaced Gaussian p.e. multiplier with separated Poisson primary photoelectron counting + Polya/Gamma avalanche gain; added finite-microcell SiPM occupancy saturation and bounded crosstalk; derived discrete-time TIA noise directly from PSD $S_v (f_s/2)$ and discrete ENBW; added 1-to-1 event-level trigger matching (bounding efficiency in $[0, 1]$) and direct histogram FWHM alongside explicitly labeled Gaussian-equivalent FWHM.
- **`phys-reconstruction`:** Unified forward Radon and SART ray step (`RAY_STEP_PIXELS = 0.5`); added exact discrete adjoint `adjoint_radon_operator` verified by $\langle Ax, y\rangle = \langle x, A^T y\rangle$; added `PhysicalAttenuationConfig`, audited Jeffreys-prior zero-photon regularization, and explicit PSNR dynamic range.
- **`phys-latex-linter`:** Replaced algebraic-proof wording with explicit randomized numerical consistency terminology; expanded randomized checking across 4 regimes (positive, mixed-sign, small-scale, large-scale); explicitly rejected unsupported calculus/vector operators instead of silently discarding them.
- **`phys-optical-reader`:** Added optional nonlinear tick calibration for analog gauges, zero-span safety guards, and documented Type-A/Type-B uncertainty assumptions.
- **`phys-daq-dsp` & `firmware/`:** Added Biquad Jury stability check, analytical frequency response, expanded FFT/window tests, `docs/WEBSERIAL_PROTOCOL.md`, and `firmware/stm32_uart_daq_example.c`.

### Infrastructure & Documentation
- Added `validation/` framework with executable `validation/run_numerical_validation.py` and JSON report.
- Added Node.js test suite (`tests/js/web_and_ext.test.mjs`) and upgraded `.github/workflows/deploy.yml` with `pull_request` triggers, `rustfmt`, `clippy`, Python validation, and Node.js tests.
- Added `docs/UPGRADE_BASELINE.md`, `ARCHITECTURE.md`, `SCIENTIFIC_METHODS.md`, `VALIDATION.md`, `LIMITATIONS.md`, `CONTRIBUTING.md`, and `CHANGELOG.md`.

## v1.0.0
- Initial release with 6 integrated Rust/WASM modules, TR/EN web workbench, and VS Code LaTeX linter extension.
