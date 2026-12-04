// PhysForge v2.0 — Dedicated WASM Compute Worker
// Copyright 2026 Burhan Karaduman (Apache-2.0)

import init, {
  run_signal_chain_sim,
  run_uncertainty_graph,
  run_reconstruction,
} from "./pkg/phys_wasm_bridge.js";

let initPromise = null;

function ensureInitialized() {
  if (!initPromise) {
    initPromise = init();
  }
  return initPromise;
}

self.onmessage = async (event) => {
  const { id, fn, payload } = event.data || {};
  try {
    await ensureInitialized();
    const t0 = performance.now();
    let result;
    if (fn === "run_signal_chain_sim") {
      result = run_signal_chain_sim(payload);
    } else if (fn === "run_uncertainty_graph") {
      result = run_uncertainty_graph(payload);
    } else if (fn === "run_reconstruction") {
      result = run_reconstruction(payload);
    } else {
      throw new Error(`Unknown worker function: ${fn}`);
    }
    const elapsedMs = performance.now() - t0;
    self.postMessage({ id, ok: true, result, elapsedMs });
  } catch (err) {
    const message = err instanceof Error ? err.message : String(err);
    self.postMessage({ id, ok: false, error: message });
  }
};