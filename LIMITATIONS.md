# PhysForge Known Limitations & Scope Boundaries

Copyright 2026 Burhan Karaduman (Apache-2.0)

This document explicitly records what PhysForge does **not** currently model so users do not over-interpret simulation or analysis outputs.

1. **No Level 5 Experimental Validation Yet:** All current validation uses analytical identities, numerical benchmarks, and synthetic data. PhysForge has not yet been benchmarked against real oscilloscope waveforms, physical PMT/SiPM MCA spectra, or clinical/industrial CT sinograms.
2. **Analog Frontend (`phys-signal-chain`):** The TIA is a simplified 1-pole RC/TIA model with Johnson-Nyquist thermal noise and dark-current shot noise. It does **not** provide SPICE-equivalent op-amp macromodels (no input voltage/current $1/f$ noise, feedback capacitance peaking, slew-rate limiting, or temperature drift).
3. **Ideal ADC Model:** `AdcParams` models an ideal uniform mid-tread quantizer with hard clipping. Differential/integral nonlinearity (DNL/INL), missing codes, and clock aperture jitter are not modelled.
4. **SiPM Microcell Approximation:** Microcell occupancy is tracked via an aggregate recovered-cell fraction rather than per-pixel 2D spatial arrays; nearest-neighbor optical crosstalk geometry is approximated by an occupancy-scaled branching probability.
5. **Gaussian Copula Correlations (`phys-uncertainty-graph`):** For correlated non-Gaussian marginals (`Uniform`, `LogNormal`, `Poisson`), user-specified $\rho_{ij}$ represents the latent Gaussian copula correlation, which can differ slightly from the realized Pearson correlation of skewed or discrete outputs.
6. **Tomography (`phys-reconstruction`):** Uses 2D parallel-beam ray marching with monochromatic Beer-Lambert attenuation (no beam hardening, scatter, or 3D cone-beam geometry). `evaluate_quality` computes global SSIM rather than windowed local SSIM.
7. **LaTeX Linter (`phys-latex-linter`):** Randomized numerical checking tests equivalence over finite multi-regime samples and is **not** a formal symbolic proof. Calculus and vector operators (`\int`, `\sum`, `\partial`, `\nabla`, matrices) are explicitly rejected rather than evaluated.
8. **Optical Reader (`phys-optical-reader`):** Fixed rectangular ROI without perspective homography correction; sensitive to strong glare, skew, and severe perspective distortion. Confidence scores are uncalibrated heuristic metrics, not calibrated probabilities. First-difference Type-A uncertainty removes constant linear drift but does not remove nonlinear drift or step changes.
9. **WebSerial DAQ (`phys-daq-dsp` / `apps/web`):** Browser display timing (`requestAnimationFrame`) is decoupled from hardware sampling; accurate frequency/time axes require timer-paced microcontroller sampling matching the configured `f_s`.
