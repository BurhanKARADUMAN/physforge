# PhysForge Scientific Methods & Mathematical Formulations

Copyright 2026 Burhan Karaduman (Apache-2.0)

## 1. Physics Core (`phys-core`)
- **SI Dimensional Analysis:** Exponents `[L, M, T, I, Θ, N, J]` use checked `i8` arithmetic (`try_mul_dim`, `try_div_dim`, `try_powi`) to prevent silent overflow.
- **Uncertainty Propagation:** Standard first-order GUM (JCGM 100:2008) propagation is provided for both independent ($\rho = 0$) and linearly correlated ($\rho \in [-1, 1]$) binary operations.
- **Physical Constants:** All 11 constants follow **CODATA 2022 / NIST** (2019 SI exact definitions for $c, h, \hbar, e, k_B, N_A$; experimental values with standard uncertainties for $G, \varepsilon_0, \mu_0, m_e, m_p$).

## 2. Detector & Signal Chain (`phys-signal-chain`)
- **Photoelectron & Avalanche Gain Statistics:** Primary photoelectrons follow $N_{\text{pe}} \sim \text{Poisson}(\mu_{\text{pe}})$. Each photoelectron undergoes independent Polya/Gamma multiplication with mean 1 and relative spread $\sigma_g$, so total charge $Q / q_{1\text{pe}} \sim \text{Gamma}(N_{\text{pe}}/\sigma_g^2, \sigma_g^2)$, yielding exact compound mean $\mu_{\text{pe}}$ and variance $\mu_{\text{pe}}(1 + \sigma_g^2)$ (Excess Noise Factor $F = 1 + \sigma_g^2$).
- **Finite-Microcell SiPM Saturation:** Given $N_{\text{cells}}$ total microcells and recovered available cells $N_{\text{avail}}(t)$ recovering with $\tau_{\text{rec}}$, primary hits follow occupancy saturation $N_{\text{avail}}(1 - (1 - 1/N_{\text{cells}})^{N_{\text{pe}}})$. Optical crosstalk branching uses effective probability $p_{\text{eff}} = p_{\text{xt}} \cdot (N_{\text{rem}} / N_{\text{cells}})$, strictly bounded by $N_{\text{avail}}$.
- **Bi-Exponential Pulse:** $I(t) = \frac{Q}{\tau_d - \tau_r}(e^{-t/\tau_d} - e^{-t/\tau_r})$ with exact Gamma limit $(Q/\tau^2) t e^{-t/\tau}$ when $|\tau_d - \tau_r|/\max(\tau_r,\tau_d) < 10^{-6}$, guaranteeing $\int_0^\infty I(t)\,dt = Q$.
- **Analog TIA Noise:** Single-sided output PSD $S_v = 4 k_B T R_f + 2 e I_{\text{dark}} R_f^2$. Discrete-time white input variance is $S_v (f_s/2)$, passed through $y[n] = (1-\alpha)y[n-1] + \alpha x[n]$ ($\alpha = \Delta t/(\tau + \Delta t)$), giving exact discrete $\text{ENBW}_{\text{disc}} = \frac{f_s}{2}\frac{\alpha}{2-\alpha} \to \frac{\pi}{2}f_c$ as $f_s \gg f_c$.
- **Event Matching & Timing Resolution:** 1-to-1 causal matching bounds detection efficiency strictly in $[0, 1]$ and separates noise false triggers, dark counts, and afterpulses. Both direct histogram FWHM and explicitly labeled Gaussian-equivalent FWHM ($2.35482\sigma$) are reported.
- **Dead Time:** Knoll non-paralyzable $m = n/(1 + n\tau)$ and paralyzable $m = n e^{-n\tau}$ models with exact numerical inversion.

## 3. Uncertainty Graph (`phys-uncertainty-graph`)
- **Analytical Covariance Propagation:** $\sigma_f^2 = \sum_i (\partial f/\partial x_i)^2 \sigma_i^2 + 2\sum_{i<j} \rho_{ij}(\partial f/\partial x_i)(\partial f/\partial x_j)\sigma_i\sigma_j$ via reverse-mode automatic differentiation.
- **PSD Validation:** Cholesky factorization checks off-diagonal residuals at zero pivots and verifies $\|LL^T - R\|_\infty \le 10^{-7}$.
- **Correlated Monte Carlo:** Supports `Normal`, `Uniform`, `LogNormal`, and `Poisson` marginals via Gaussian copula ($u_i = \Phi((Lz)_i)$).

## 4. Tomography (`phys-reconstruction`)
- **Consistent Discrete Operators:** Forward Radon ($A$) and SART share `RAY_STEP_PIXELS = 0.5`; `adjoint_radon_operator` ($A^T$) satisfies $\langle Ax, y \rangle = \langle x, A^T y \rangle$ to floating-point precision.
- **Beer-Lambert Poisson Noise:** $I \sim \text{Poisson}(I_0 e^{-\mu_{\text{scale}} p})$. Zero-count bins use an audited Jeffreys-prior floor $0.5 / (I_0 + 0.5)$.
- **Metrics:** RMSE, PSNR ($10\log_{10}(L^2/\text{MSE})$ with explicit dynamic range $L$), and global SSIM.

## 5. Physics LaTeX Linter (`phys-latex-linter`)
- **Dimensional Inference:** Recursive AST evaluation with checked SI dimension arithmetic.
- **Numerical Consistency:** 48-trial multi-regime randomized evaluation (positive, mixed-sign, small-scale, large-scale) with deterministic seed; explicitly labeled as numerical consistency over the tested domain rather than formal symbolic proof.

## 6. Optical Reader (`phys-optical-reader`) & DAQ DSP (`phys-daq-dsp`)
- **Optical Uncertainty:** Type-B $\sigma_B = \Delta/\sqrt{12}$ (uniform quantization) combined in quadrature with first-difference Type-A $\sigma_A = \text{std}(x_i - x_{i-1})/\sqrt{2}$ (invariant to constant linear drift).
- **DAQ FFT & Filters:** Coherent-gain-corrected single-sided peak amplitude spectrum (`0 dB = 1.0`) and Direct Form II Transposed Biquad IIR filters verified by Jury stability and exact $|H(e^{j\omega})|$.

## References
1. E. Tiesinga, P. J. Mohr, D. B. Newell, and B. N. Taylor, *CODATA Recommended Values of the Fundamental Physical Constants: 2022*, NIST (2024).
2. JCGM 100:2008 (GUM), *Evaluation of measurement data — Guide to the expression of uncertainty in measurement*.
3. G. F. Knoll, *Radiation Detection and Measurement*, 4th ed., Wiley (2010).
4. A. C. Kak and M. Slaney, *Principles of Computerized Tomographic Imaging*, SIAM (2001).
5. G. Marsaglia and W. W. Tsang, *A Simple Method for Generating Gamma Variables*, ACM TOMS 26(3), 363–372 (2000).
