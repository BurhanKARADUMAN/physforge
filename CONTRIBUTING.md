# Contributing to PhysForge

Copyright 2026 Burhan Karaduman (Apache-2.0)

## Development Standards
1. **Pure Rust Core Isolation:** Never introduce `wasm-bindgen`, `web-sys`, or browser dependencies into the 7 physics crates. Keep all JS/WASM bindings in `crates/wasm-bridge`.
2. **Scientific Honesty:** Every physics upgrade must include analytical or numerical regression tests and update `SCIENTIFIC_METHODS.md`, `VALIDATION.md`, and `LIMITATIONS.md` accordingly.
3. **Attribution & Licensing:** All contributions are licensed under Apache-2.0 and must preserve `NOTICE` and embedded attribution.
4. **Pre-PR Checklist:**
   ```bash
   cargo fmt --all -- --check
   cargo clippy --workspace --all-targets --all-features -- -D warnings
   cargo test --workspace
   python3 validation/run_numerical_validation.py
   node --test tests/js/*.test.mjs
   ```
