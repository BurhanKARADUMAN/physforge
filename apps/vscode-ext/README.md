# PhysForge Physics LaTeX Linter

Live SI dimensional analysis and multi-regime randomized numerical consistency checking for LaTeX physics derivations, powered by Rust/WebAssembly.

Created by **Burhan Karaduman** (Apache-2.0).

## Features
- SI dimensional verification across equations and `align` environments.
- Multi-regime numerical consistency checks to catch sign flips and dropped factors.
- Custom symbol dimensions via `% @dim symbol: unit` directives or `physforge.customDimensions`.
