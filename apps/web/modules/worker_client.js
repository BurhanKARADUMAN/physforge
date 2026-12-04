// PhysForge v2.0 — Latest-Only Async Worker Client (60 FPS UI Protection)
// Copyright 2026 Burhan Karaduman (Apache-2.0)

export function createComputeClient(fallbackFns = {}) {
  let worker = null;
  let workerFailed = false;
  let nextId = 1;
  const inflight = new Map();
  const channelState = new Map();

  function initWorker() {
    if (worker || workerFailed || typeof Worker === "undefined") return;
    try {
      worker = new Worker(new URL("../worker.js?v=2.1.0", import.meta.url), { type: "module" });
      worker.onmessage = (event) => {
        const { id, ok, result, elapsedMs, error } = event.data || {};
        const entry = inflight.get(id);
        if (!entry) return;
        inflight.delete(id);
        if (ok) {
          entry.resolve({ result, elapsedMs, viaWorker: true });
        } else {
          entry.reject(new Error(error || "Worker execution failed"));
        }
      };
      worker.onerror = () => {
        workerFailed = true;
        if (worker) {
          worker.terminate();
          worker = null;
        }
        for (const [, entry] of inflight) {
          entry.reject(new Error("__WORKER_FALLBACK__"));
        }
        inflight.clear();
      };
    } catch {
      workerFailed = true;
      worker = null;
    }
  }

  initWorker();

  function execRaw(fn, payload) {
    if (worker && !workerFailed) {
      const id = nextId++;
      return new Promise((resolve, reject) => {
        inflight.set(id, { resolve, reject });
        try {
          worker.postMessage({ id, fn, payload });
        } catch (err) {
          inflight.delete(id);
          reject(err);
        }
      }).catch((err) => {
        if (err && err.message === "__WORKER_FALLBACK__" && typeof fallbackFns[fn] === "function") {
          const t0 = performance.now();
          const result = fallbackFns[fn](payload);
          return { result, elapsedMs: performance.now() - t0, viaWorker: false };
        }
        throw err;
      });
    }

    if (typeof fallbackFns[fn] !== "function") {
      return Promise.reject(new Error(`No fallback function registered for ${fn}`));
    }
    try {
      const t0 = performance.now();
      const result = fallbackFns[fn](payload);
      return Promise.resolve({ result, elapsedMs: performance.now() - t0, viaWorker: false });
    } catch (err) {
      return Promise.reject(err);
    }
  }

  function getChannel(key) {
    if (!channelState.has(key)) {
      channelState.set(key, { running: false, latestSeq: 0, queued: null });
    }
    return channelState.get(key);
  }

  function callLatest(channelKey, fn, payload) {
    const ch = getChannel(channelKey);
    const seq = ++ch.latestSeq;

    return new Promise((resolve, reject) => {
      const task = { seq, fn, payload, resolve, reject };

      const pump = () => {
        if (ch.running || !ch.queued) return;
        const current = ch.queued;
        ch.queued = null;
        ch.running = true;

        execRaw(current.fn, current.payload)
          .then((res) => {
            ch.running = false;
            current.resolve({ ...res, stale: current.seq !== ch.latestSeq });
            pump();
          })
          .catch((err) => {
            ch.running = false;
            if (current.seq !== ch.latestSeq) {
              current.resolve({ stale: true });
            } else {
              current.reject(err);
            }
            pump();
          });
      };

      if (ch.queued) {
        ch.queued.resolve({ stale: true });
      }
      ch.queued = task;
      pump();
    });
  }

  return {
    callLatest,
    isWorkerActive: () => Boolean(worker && !workerFailed),
  };
}