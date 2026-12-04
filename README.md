# PhysForge

**Modular, zero-install open-source physics & hardware laboratory workbench compiled from Rust to WebAssembly.**

Created by **Burhan Karaduman** — Department of Physics, Middle East Technical University (ODTÜ / METU).

---

## Modules (6 Integrated Workbenches)

| # | Module | Crate | Key Capabilities |
|---|---|---|---|
| **1** | **Optical Instrument Reader** | `phys-optical-reader` | Live WebRTC camera / legacy 7-segment & analog gauge decoder → timestamped CSV with combined Type-B resolution and drift-invariant Type-A jitter uncertainty. |
| **2** | **Physics LaTeX Linter** | `phys-latex-linter` | Live SI dimensional analysis (`\frac`, `\sqrt`, `\sin^2`, `e^{-t/\tau}`, `\begin{align}`) + 16-point randomized numerical equivalence check for catching sign flips & dropped factors. Includes a VS Code extension (`apps/vscode-ext`). |
| **3** | **Live WebSerial DAQ & DSP** | `phys-daq-dsp` | Zero-install browser DAQ for STM32/Arduino via WebSerial (plus virtual hardware simulator), Radix-2 FFT, 50/60 Hz Notch + Biquad IIR filter chain, peak coincidence counting, cross-correlation delay estimation, and JSON pipeline export. |
| **4** | **Inverse Problem & Tomography Lab** | `phys-reconstruction` | 2D phantom painting + presets (Shepp-Logan, High-Z Shielded Cask, Resolution Grid), forward Radon sinogram with limited-angle & Poisson photon noise, comparing BP, FBP (Ram-Lak / Shepp-Logan), and iterative SART with PSNR/SSIM & 1D slice profiles. |
| **5** | **Detector & Signal Chain Lab** | `phys-signal-chain` | End-to-end PMT / SiPM (crosstalk, afterpulsing, DCR) → Johnson-Nyquist + shot-noise TIA → $N$-bit ADC → Leading-Edge vs. Constant Fraction Discriminator (CFD) → dual-channel $\Delta t$ coincidence histogram & Knoll dead-time rollover. |
| **6** | **Uncertainty Graph & Error Budget** | `phys-uncertainty-graph` | Reverse-mode autodiff DAG with dimensional checking, correlated systematic uncertainties ($\rho_{ij}$ via Cholesky Monte Carlo), variance-share X-ray (highlighting negative error cancellation), nonlinearity detection, and publication-ready LaTeX tables. |

---

## Architecture

```text
physforge/
├── crates/
│   ├── core/                 # SI Dimensions, Quantity, CODATA 2022 constants, embedded provenance
│   ├── signal-chain/         # Module 5: PMT/SiPM, TIA noise, ADC, CFD, Knoll dead-time
│   ├── uncertainty-graph/    # Module 6: Autodiff DAG, correlated Monte Carlo, LaTeX export
│   ├── daq-dsp/              # Module 3: Radix-2 FFT, Biquad IIR, peak/xcorr analysis
│   ├── optical-reader/       # Module 1: 7-segment & analog needle pixel decoders
│   ├── reconstruction/       # Module 4: Radon projection, FBP, iterative SART
│   ├── latex-linter/         # Module 2: LaTeX AST, dimensional checker, algebraic equivalence
│   └── wasm-bridge/          # Unified wasm-bindgen API for Web & VS Code
└── apps/
    ├── web/                  # Zero-bundler bilingual (TR / EN) web workbench
    └── vscode-ext/           # VS Code Physics LaTeX Linter extension