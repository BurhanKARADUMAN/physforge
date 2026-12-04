// PhysForge v2.0 — Cross-Module Live Data Bus (1 -> 3 -> 6 & 5 -> 3/6)
// Copyright 2026 Burhan Karaduman (Apache-2.0)

const listeners = new Map();
const latestByChannel = new Map();

export const CHANNELS = {
  NAVIGATE_TAB: "nav:tab",
  UNCERTAINTY_INJECT: "uncertainty:inject",
  DAQ_INJECT_WAVEFORM: "daq:inject-waveform",
  OPTICAL_STREAM_SAMPLE: "optical:stream-sample",
  SIGNAL_RESULT: "signal:result",
  DAQ_RESULT: "daq:result",
  OPTICAL_RESULT: "optical:result",
  TOAST: "ui:toast",
};

export function publish(channel, payload) {
  latestByChannel.set(channel, payload);
  const subs = listeners.get(channel);
  if (!subs) return;
  for (const fn of subs) {
    try {
      fn(payload);
    } catch (err) {
      console.error(`[PhysForge Bus] listener error on '${channel}':`, err);
    }
  }
}

export function subscribe(channel, handler) {
  if (!listeners.has(channel)) {
    listeners.set(channel, new Set());
  }
  listeners.get(channel).add(handler);
  return () => listeners.get(channel)?.delete(handler);
}

export function getLatest(channel) {
  return latestByChannel.get(channel) ?? null;
}

export function notifyToast(message, tone = "info") {
  publish(CHANNELS.TOAST, { message, tone, ts: Date.now() });
}