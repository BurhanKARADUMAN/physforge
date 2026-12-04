# PhysForge Upgrade Baseline Audit (Phase 0)

- **Baseline Commit:** `a4dfaeb` (`fix: resolve provenance observer loop, silence warnings, add GitHub Pages CI`)
- **Source Branch:** `master`
- **Development Branch:** `quality/scientific-validation-upgrade`
- **Workspace Version:** `1.0.0` (Rust edition 2021, workspace resolver 2)
- **License & Attribution:** Apache-2.0 with mandatory `NOTICE` (Section 4(d)), author `Burhan Karaduman`.

## 1. Repository & Crate Inventory

| Crate | Purpose | External Dependencies | Baseline Tests in Source |
|---|---|---|---|
| `phys-core` | SI 7-base `Dimension`, `Quantity`, CODATA 2022 constants, `Unit`, `PhysicsError`, `attribution` | Optional `serde`, `wasm-bindgen` | 8 |
| `phys-signal-chain` | Module 5: PMT/SiPM, bi-exponential pulses, TIA noise, ADC, LE/CFD, coincidence, dead time | `phys-core` | 9 |
| `phys-uncertainty-graph` | Module 6: Reverse-mode autodiff DAG, correlated Cholesky MC, error budget, LaTeX export | `phys-core` | 7 |
| `phys-daq-dsp` | Module 3: Radix-2 FFT, Biquad IIR, peak detection, cross-correlation | None | 4 |
| `phys-optical-reader` | Module 1: 7-segment template matcher, analog gauge radial decoder, Type-A/B uncertainty | None | 4 |
| `phys-reconstruction` | Module 4: Phantoms, forward Radon + Poisson noise, BP, FBP, SART, RMSE/PSNR/SSIM | None | 3 |
| `phys-latex-linter` | Module 2: LaTeX AST parser, SI dimensional checker, 16-pt randomized numerical check | `phys-core` | 7 |
| `phys-wasm-bridge` | Unified `wasm-bindgen` facade + provenance bridge | All 7 crates + `serde`, `serde-wasm-bindgen`, `wasm-bindgen` | 5 |
| **Total** | | | **47** |

### Frontend & Extension Inventory
- `apps/web/`: Zero-bundler ES6 modules (`app.js`, `modules/{daq,optical,reconstruction,latex_linter,i18n,provenance}.js`), bilingual TR/EN UI.
- `apps/vscode-ext/`: VS Code Physics LaTeX Linter (`extension.js`, `package.json`, `engines.vscode: ^1.85.0`).
- `.github/workflows/deploy.yml`: Push-only CI (`master`/`main`) running `cargo test --workspace`, `wasm-pack build --target web`, and GitHub Pages deployment. Missing `pull_request` trigger, `cargo fmt --check`, `cargo clippy`, and Node/JS tests.

## 2. Execution Environment Note

In the offline audit environment, `cargo`, `rustc`, and `wasm-pack` are not installed (`node` and `python3` are available). Baseline Rust test counts (47 tests across 8 crates) were verified directly from source inspection. All upgraded Rust code is written to be strictly warning-free under `cargo clippy --workspace --all-targets -- -D warnings` and formatted per `rustfmt`, complemented by executable Python numerical validation scripts and Node.js integration tests run directly in this environment.

## 3. Critical Scientific & Engineering Defects Identified

### 3.1 `crates/core`
1. **Unchecked `i8` dimensional arithmetic:** `Dimension::mul_dim`, `div_dim`, and `powi` use unchecked `+`, `-`, `*` on `i8`, risking silent wrap-around in release builds or panics in debug builds.
2. **Unchecked `Quantity` constructors and operations:** `Quantity::exact` and `from_parts_unchecked` permit `NaN`, `Inf`, or negative uncertainties; arithmetic operations (`try_add`, `try_sub`, `mul_qty`, `try_div`, `scale`, `try_powi`, `try_exp`) do not guard against non-finite outputs or overflow, and independence assumptions are implicit rather than explicit.
3. **Physical constants documentation:** CODATA 2022 values are present in `constants.rs`, but lack per-constant source/year documentation and exact-vs-experimental annotations.

### 3.2 `crates/signal-chain` (Highest Scientific Priority)
1. **Conflated photoelectron & gain statistics:** `generate_poisson_events` and `generate_coincident_pair_events` sample `pe = mean_photoelectrons * Normal(1.0, gain_spread_sigma).max(0.1)` rather than sampling integer primary photoelectrons $N_{\text{pe}} \sim \text{Poisson}(\mu)$ followed by an independent avalanche gain distribution (Gamma/Polya per photoelectron).
2. **Infinite-cell SiPM model:** Crosstalk uses an unbounded geometric cascade (capped arbitrarily at 64) with no finite microcell count $N_{\text{cells}}$, no microcell occupancy/saturation at high flux, and no stateful recovery tracking.
3. **Misleading efficiency metric:** `DeadTimeAnalysis::observed_efficiency = measured_count / true_count` can exceed 100% when dark counts, afterpulses, or noise triggers are present. No event-level matching exists between injected signal events and detected triggers.
4. **Gaussian-only FWHM assumption:** `wasm-bridge` reports `fwhm_dt_ns = 2.35482 * std_ns` as if all $\Delta t$ distributions were Gaussian, rather than computing histogram-based FWHM alongside explicitly labeled Gaussian-equivalent FWHM.
5. **Analog frontend & ADC transparency:** `TiaParams` lacks configurable feedback capacitance, input voltage/current noise density, baseline offset, and explicit discrete-time ENBW derivation; `AdcParams` lacks input offset, saturation/clipping accounting, and explicit ideal-ADC documentation.

### 3.3 `crates/uncertainty-graph`
1. **Broken PSD validation in `cholesky_psd`:** When `l[j][j] <= 1e-12`, off-diagonal `l[i][j]` is silently set to `0.0` without verifying `|r[i][j] - sum| <= tol`. Non-PSD matrices such as $R = \begin{pmatrix}1 & 1 & 0\\ 1 & 1 & 0.5\\ 0 & 0.5 & 1\end{pmatrix}$ erroneously pass!
2. **Duplicate correlations:** Calling `add_correlation` twice for the same pair silently overwrites the first entry in the matrix while keeping both in `correlations`.
3. **Gaussian-only Monte Carlo:** All inputs are sampled as Normal distributions; no Uniform, LogNormal, or Poisson support exists, nor convergence / low-valid-sample diagnostics.
4. **Autodiff edge cases:** `Pow(a, b)` with `vals[a] <= 0.0`, `Sqrt(a)` at `vals[a] == 0.0`, `Abs(0.0)`, and `Tan` near poles need explicit boundary handling.

### 3.4 `crates/reconstruction`
1. **Forward vs. SART ray-step mismatch:** `forward_radon` uses `dl = 0.5` while `reconstruct_sart` uses `dl = 0.75`, breaking discrete operator consistency ($A_{\text{SART}} \neq A_{\text{forward}}$) and the discrete adjoint identity $\langle Ax, y \rangle = \langle x, A^T y \rangle$.
2. **Arbitrary attenuation scaling & zero-photon bias:** `mu_scale = 2.2 / n` is undocumented and conflates normalized synthetic phantoms with physical linear attenuation coefficients; zero Poisson photon counts are clamped via `.max(0.5)` without documenting bias or offering statistically defensible handling.
3. **Image quality metric conventions:** `psnr_db` assumes fixed dynamic range `1.0` and `ssim` computes global SSIM rather than standard windowed local SSIM, without explicit labeling.

### 3.5 `crates/latex-linter`
1. **Overstated equivalence wording:** 16-point randomized numerical evaluation on `[0.65, 3.50]` is reported as `"Cebirsel denk (16/16)"`, which implies algebraic proof.
2. **Narrow positive-only test domain:** Randomized testing never tests negative values, small/large scales, or mixed-sign inputs, and does not record domain-skip reasons.
3. **Silent discarding of LaTeX commands:** Unknown or unsupported commands/macros can alter semantics if silently dropped.

### 3.6 `crates/optical-reader`
1. **Linear-only analog gauge mapping:** Assumes strictly linear angle-to-value scaling and does not guard against zero angular span or out-of-bounds radii.
2. **Confidence score & uncertainty assumptions:** Heuristic template confidence is not labeled as uncalibrated; Type-B $\Delta/\sqrt{12}$ and first-difference Type-A drift-invariance assumptions are undocumented.

### 3.7 `crates/daq-dsp` & WebSerial
1. **FFT & Biquad documentation/validation:** Non-power-of-two truncation, single-sided scaling, DC removal, and dB reference (`0 dB = 1.0` peak amplitude) need explicit documentation and edge-case tests.
2. **WebSerial protocol & firmware:** No formal serial protocol specification or reference STM32/Arduino firmware exists, and browser frame timing vs. hardware sampling rate is not explicitly separated.

## 4. Backwards Compatibility Strategy
- Preserve all existing public struct fields and WASM function signatures (`run_signal_chain_sim`, `run_uncertainty_graph`, `process_daq_frame`, `read_optical_frame`, `run_reconstruction`, `lint_latex_document`, `get_provenance`, `verify_attribution`).
- Add new optional config fields using `#[serde(default)]` so existing JavaScript payloads remain 100% compatible.
- Keep all 47 baseline unit tests passing while adding regression and scientific validation tests.
