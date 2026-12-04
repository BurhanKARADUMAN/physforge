import init, {
  run_signal_chain_sim,
  run_uncertainty_graph,
  process_daq_frame,
  read_optical_frame,
  run_reconstruction,
  lint_latex_document,
  get_provenance,
  verify_attribution,
} from "./pkg/phys_wasm_bridge.js";
import { initDaqModule } from "./modules/daq.js";
import { initOpticalModule } from "./modules/optical.js";
import { initReconstructionModule } from "./modules/reconstruction.js";
import { initLatexLinterModule } from "./modules/latex_linter.js";
import { initI18n, t } from "./modules/i18n.js";
import { mountEmbeddedProvenance } from "./modules/provenance.js";
import { createComputeClient } from "./modules/worker_client.js";
import { publish, subscribe, CHANNELS } from "./modules/bus.js";

let computeClient = null;

const $ = (id) => document.getElementById(id);

let activeTab = "signal-chain";
let focusIndex = 0;
let seed = 2026;
let lastSignalOutput = null;
let lastUncertaintyOutput = null;
let daqController = null;
let opticalController = null;
let reconController = null;
let latexController = null;

function setStatus(text, isError = false) {
  const el = $("statusText");
  el.textContent = text;
  el.style.color = isError ? "#f87171" : "#34d399";
}

function prepCanvas(canvas) {
  const dpr = window.devicePixelRatio || 1;
  const rect = canvas.getBoundingClientRect();
  const w = Math.max(300, Math.floor(rect.width));
  const h = Math.max(180, Math.floor(rect.height));
  if (canvas.width !== Math.floor(w * dpr) || canvas.height !== Math.floor(h * dpr)) {
    canvas.width = Math.floor(w * dpr);
    canvas.height = Math.floor(h * dpr);
  }
  const ctx = canvas.getContext("2d");
  ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
  ctx.fillStyle = "#080c12";
  ctx.fillRect(0, 0, w, h);
  return { ctx, w, h };
}

function drawGrid(ctx, pad, plotW, plotH, cols = 6, rows = 4) {
  ctx.strokeStyle = "#1b2636";
  ctx.lineWidth = 1;
  ctx.beginPath();
  for (let i = 0; i <= cols; i++) {
    const x = pad.left + (plotW * i) / cols;
    ctx.moveTo(x, pad.top);
    ctx.lineTo(x, pad.top + plotH);
  }
  for (let j = 0; j <= rows; j++) {
    const y = pad.top + (plotH * j) / rows;
    ctx.moveTo(pad.left, y);
    ctx.lineTo(pad.left + plotW, y);
  }
  ctx.stroke();
}

function fmtSci(v) {
  if (!Number.isFinite(v)) return "—";
  const a = Math.abs(v);
  if (a === 0) return "0";
  if (a >= 1e-2 && a < 1e4) return v.toPrecision(4);
  return v.toExponential(3);
}

// ============================================================================
// MODÜL 5: DEDEKTÖR & SİNYAL ZİNCİRİ LABI
// ============================================================================

function computeSignalDurationUs() {
  const pairKhz = Number($("truePairRate").value);
  const bgKhz = Number($("bgRate").value);
  const targetEvents = Math.max(10, Math.min(2000, Number($("scMcEvents")?.value) || 60));
  const totalKhz = Math.max(1, pairKhz + bgKhz);
  return Math.max(20.0, Math.min(2000.0, (targetEvents / totalKhz) * 1000.0));
}

function readSignalConfig() {
  return {
    detector_preset: $("detectorPreset").value,
    true_pair_rate_khz: Number($("truePairRate").value),
    bg_rate_khz: Number($("bgRate").value),
    flight_offset_ns: Number($("flightOffset").value),
    gain_spread_sigma: Number($("gainSpread").value),
    feedback_r_ohm: Number($("feedbackR").value),
    bandwidth_mhz: Number($("bandwidth").value),
    adc_bits: Number($("adcBits").value),
    use_cfd: $("useCfd").checked,
    threshold_mv: Number($("thresholdMv").value),
    cfd_fraction: Number($("cfdFraction").value),
    cfd_delay_ns: Number($("cfdDelay").value),
    dead_time_ns: Number($("deadTime").value),
    coincidence_window_ns: Number($("coincWindow").value),
    sipm_crosstalk: Number($("sipmCrosstalk").value),
    sipm_afterpulse: Number($("sipmAfterpulse").value),
    sipm_num_microcells: Number($("sipmCells")?.value || 3600),
    duration_us: computeSignalDurationUs(),
    focus_index: focusIndex,
    seed: BigInt(seed),
  };
}

function updateSignalReadouts() {
  $("outPairRate").textContent = `${$("truePairRate").value} kHz`;
  $("outBgRate").textContent = `${$("bgRate").value} kHz`;
  $("outOffset").textContent = `${Number($("flightOffset").value).toFixed(1)} ns`;
  $("outSpread").textContent = Number($("gainSpread").value).toFixed(2);
  $("outCrosstalk").textContent = `${Math.round(Number($("sipmCrosstalk").value) * 100)}%`;
  $("outAfterpulse").textContent = `${Math.round(Number($("sipmAfterpulse").value) * 100)}%`;
  if ($("outSipmCells")) $("outSipmCells").textContent = $("sipmCells").value;
  if ($("outSimDur")) $("outSimDur").textContent = `${computeSignalDurationUs().toFixed(0)} µs`;
  $("outRf").textContent = `${$("feedbackR").value} Ω`;
  $("outBw").textContent = `${$("bandwidth").value} MHz`;
  $("outBits").textContent = `${$("adcBits").value} bit`;
  $("outThresh").textContent = `${$("thresholdMv").value} mV`;
  $("outCfdFrac").textContent = Number($("cfdFraction").value).toFixed(2);
  $("outCfdDelay").textContent = `${Number($("cfdDelay").value).toFixed(1)} ns`;
  $("outDeadTime").textContent = `${$("deadTime").value} ns`;
  $("outWindow").textContent = `±${$("coincWindow").value} ns`;
  $("sipmControls").classList.toggle("hidden", $("detectorPreset").value !== "sipm");
}

function drawScope(output) {
  const { ctx, w, h } = prepCanvas($("scopeCanvas"));
  const pad = { left: 52, right: 34, top: 14, bottom: 26 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  const { ch1_mv, ch2_mv, ch1_cfd_mv, t_start_ns, dt_ns, ch1_triggers_ns, ch2_triggers_ns } = output.scope;
  const showCfd = $("showCfdTrace").checked;
  const threshMv = Number($("thresholdMv").value);

  let yMin = showCfd ? -40 : -15;
  let yMax = Math.max(threshMv * 1.4, 80);
  for (let i = 0; i < ch1_mv.length; i++) {
    if (ch1_mv[i] > yMax) yMax = ch1_mv[i];
    if (ch2_mv[i] > yMax) yMax = ch2_mv[i];
    if (showCfd && ch1_cfd_mv[i] < yMin) yMin = ch1_cfd_mv[i];
    if (showCfd && ch1_cfd_mv[i] > yMax) yMax = ch1_cfd_mv[i];
  }
  yMax *= 1.12;
  yMin *= 1.15;

  const xOf = (idx) => pad.left + (idx / Math.max(1, ch1_mv.length - 1)) * plotW;
  const yOf = (val) => pad.top + plotH - ((val - yMin) / (yMax - yMin)) * plotH;

  drawGrid(ctx, pad, plotW, plotH, 6, 5);

  ctx.strokeStyle = "#334763";
  ctx.beginPath();
  ctx.moveTo(pad.left, yOf(0));
  ctx.lineTo(pad.left + plotW, yOf(0));
  ctx.stroke();

  ctx.save();
  ctx.setLineDash([5, 5]);
  ctx.strokeStyle = "#f87171";
  ctx.beginPath();
  ctx.moveTo(pad.left, yOf(threshMv));
  ctx.lineTo(pad.left + plotW, yOf(threshMv));
  ctx.stroke();
  ctx.restore();

  const trace = (arr, color, width = 1.6) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = width;
    ctx.beginPath();
    for (let i = 0; i < arr.length; i++) {
      const x = xOf(i);
      const y = yOf(arr[i]);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  };

  if (showCfd) trace(ch1_cfd_mv, "#e879f9", 1.3);
  trace(ch2_mv, "#f59e0b", 1.6);
  trace(ch1_mv, "#38bdf8", 1.8);

  const markTriggers = (tsList, color) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = 1.2;
    ctx.setLineDash([2, 3]);
    for (const tNs of tsList) {
      const idx = (tNs - t_start_ns) / dt_ns;
      const x = xOf(idx);
      ctx.beginPath();
      ctx.moveTo(x, pad.top);
      ctx.lineTo(x, pad.top + plotH);
      ctx.stroke();
    }
    ctx.setLineDash([]);
  };
  markTriggers(ch1_triggers_ns, "rgba(56,189,248,0.65)");
  markTriggers(ch2_triggers_ns, "rgba(245,158,11,0.65)");

  ctx.fillStyle = "#8ea0b8";
  ctx.font = "11px ui-monospace, Consolas, monospace";
  ctx.textAlign = "right";
  for (let j = 0; j <= 5; j++) {
    const val = yMax - ((yMax - yMin) * j) / 5;
    ctx.fillText(`${val.toFixed(0)}`, pad.left - 6, pad.top + (plotH * j) / 5 + 4);
  }
  ctx.textAlign = "center";
  for (let i = 0; i <= 6; i++) {
    const tLabel = t_start_ns + ((ch1_mv.length - 1) * dt_ns * i) / 6;
    ctx.fillText(`${(tLabel / 1000).toFixed(3)} µs`, pad.left + (plotW * i) / 6, h - 8);
  }

  $("scopeInfo").textContent =
    `Odak #${output.scope.focus_used + 1} / ${Math.max(1, output.scope.total_focus_targets)} · Pencere: ${(t_start_ns / 1000).toFixed(3)} µs (+300 ns)`;
}

function drawHistogram(output) {
  const { ctx, w, h } = prepCanvas($("histCanvas"));
  const pad = { left: 42, right: 28, top: 14, bottom: 26 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  const { bin_centers_ns, counts, expected_accidental_per_bin } = output.histogram;
  const maxC = Math.max(4, expected_accidental_per_bin * 1.5, ...counts);

  drawGrid(ctx, pad, plotW, plotH, 6, 4);

  const barW = plotW / counts.length;
  ctx.fillStyle = "rgba(56, 189, 248, 0.78)";
  for (let i = 0; i < counts.length; i++) {
    const bh = (counts[i] / maxC) * plotH;
    ctx.fillRect(pad.left + i * barW + 1, pad.top + plotH - bh, Math.max(1, barW - 2), bh);
  }

  const accY = pad.top + plotH - (expected_accidental_per_bin / maxC) * plotH;
  ctx.save();
  ctx.setLineDash([4, 4]);
  ctx.strokeStyle = "#f87171";
  ctx.lineWidth = 1.5;
  ctx.beginPath();
  ctx.moveTo(pad.left, accY);
  ctx.lineTo(pad.left + plotW, accY);
  ctx.stroke();
  ctx.restore();

  ctx.fillStyle = "#8ea0b8";
  ctx.font = "11px ui-monospace, Consolas, monospace";
  ctx.textAlign = "right";
  for (let j = 0; j <= 4; j++) {
    const v = maxC * (1 - j / 4);
    ctx.fillText(v.toFixed(0), pad.left - 6, pad.top + (plotH * j) / 4 + 4);
  }
  ctx.textAlign = "center";
  const minX = bin_centers_ns[0];
  const maxX = bin_centers_ns[bin_centers_ns.length - 1];
  for (let i = 0; i <= 4; i++) {
    const val = minX + ((maxX - minX) * i) / 4;
    ctx.fillText(`${val.toFixed(1)} ns`, pad.left + (plotW * i) / 4, h - 8);
  }
}

function drawDeadTimeCurve(output) {
  const { ctx, w, h } = prepCanvas($("deadTimeCanvas"));
  const pad = { left: 48, right: 32, top: 14, bottom: 26 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  const { true_rate_mhz, non_paralyzable_mhz, paralyzable_mhz, operating_true_mhz, operating_measured_mhz } =
    output.deadtime_curve;

  const xMax = Math.max(0.5, true_rate_mhz[true_rate_mhz.length - 1]);
  const yMax = Math.max(0.5, ...non_paralyzable_mhz, operating_measured_mhz) * 1.12;

  const xOf = (r) => pad.left + (r / xMax) * plotW;
  const yOf = (m) => pad.top + plotH - (m / yMax) * plotH;

  drawGrid(ctx, pad, plotW, plotH, 5, 4);

  const plotLine = (ys, color) => {
    ctx.strokeStyle = color;
    ctx.lineWidth = 2;
    ctx.beginPath();
    for (let i = 0; i < true_rate_mhz.length; i++) {
      const x = xOf(true_rate_mhz[i]);
      const y = yOf(ys[i]);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();
  };

  plotLine(non_paralyzable_mhz, "#38bdf8");
  plotLine(paralyzable_mhz, "#f59e0b");

  const ox = xOf(operating_true_mhz);
  const oy = yOf(operating_measured_mhz);
  ctx.fillStyle = "#34d399";
  ctx.beginPath();
  ctx.arc(ox, oy, 5.5, 0, Math.PI * 2);
  ctx.fill();
  ctx.strokeStyle = "#080c12";
  ctx.lineWidth = 1.5;
  ctx.stroke();

  ctx.fillStyle = "#8ea0b8";
  ctx.font = "11px ui-monospace, Consolas, monospace";
  ctx.textAlign = "right";
  for (let j = 0; j <= 4; j++) {
    const v = yMax * (1 - j / 4);
    ctx.fillText(`${v.toFixed(1)}`, pad.left - 6, pad.top + (plotH * j) / 4 + 4);
  }
  ctx.textAlign = "center";
  for (let i = 0; i <= 5; i++) {
    const v = (xMax * i) / 5;
    ctx.fillText(`${v.toFixed(1)} MHz`, pad.left + (plotW * i) / 5, h - 8);
  }
}

function renderSignalMetrics(m) {
  const discNoise = m.discrete_noise_rms_uv ?? m.analytical_noise_rms_uv;
  $("mNoise").textContent = `${discNoise.toFixed(1)} µV`;
  $("mLsb").textContent = `Cont: ${m.analytical_noise_rms_uv.toFixed(1)} µV · LSB: ${m.adc_lsb_mv.toFixed(3)} mV`;

  const durUs = computeSignalDurationUs();
  $("mCoinc").textContent = `${m.coincidences} / ${m.expected_accidentals.toFixed(1)}`;
  $("mTriggers").textContent = `Ch1: ${m.ch1_triggers} · Ch2: ${m.ch2_triggers} (${durUs.toFixed(0)} µs)`;

  if (m.std_dt_ns !== null && m.fwhm_dt_ns !== null) {
    const gFwhmPs = ((m.gaussian_equiv_fwhm_dt_ns ?? (2.35482 * m.std_dt_ns)) * 1000).toFixed(0);
    $("mTiming").textContent = `σ=${(m.std_dt_ns * 1000).toFixed(0)} ps`;
    $("mMeanDt").textContent = `μ=${m.mean_dt_ns.toFixed(2)} ns · FWHM=${(m.fwhm_dt_ns * 1000).toFixed(0)} (G:${gFwhmPs}) ps`;
  } else {
    $("mTiming").textContent = "Yetersiz olay";
    $("mMeanDt").textContent = "Eşiği düşürün veya olay sayısını artırın";
  }

  $("mEff").textContent = `${m.efficiency_pct.toFixed(1)}% · ${m.pileup_fraction_pct.toFixed(1)}% PU`;
  const matchInfo =
    m.matched_signal_events !== undefined
      ? `M:${m.matched_signal_events} L:${m.missed_signal_events} F:${m.false_noise_triggers}`
      : "";
  const rateInfo = m.corrected_rate_khz
    ? `${m.corrected_rate_khz.toFixed(0)} kHz`
    : "m·τ ≥ 1";
  $("mCorrected").textContent = matchInfo ? `${matchInfo} · ${rateInfo}` : `Düzeltilmiş: ${rateInfo}`;
}


function drawMcaSpectrum(out) {
  const canvas = $("mcaCanvas");
  if (!canvas || !out?.mca) return;
  const { ctx, w, h } = prepCanvas(canvas);
  const pad = { left: 46, right: 16, top: 14, bottom: 26 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  const mca = out.mca;
  const sub = $("mcaSubtitle");
  if (!mca.counts || mca.counts.length === 0) {
    drawGrid(ctx, pad, plotW, plotH, 5, 4);
    ctx.fillStyle = "#94a3b8";
    ctx.font = "12px monospace";
    ctx.fillText("MCA spektrumu için yeterli tetikleme yok", pad.left + 12, pad.top + 28);
    if (sub) sub.textContent = "Yeterli tetikleme yok — eşiği düşürün veya MC olay sayısını artırın";
    return;
  }

  const maxBar = Math.max(1, ...mca.counts);
  const maxFit = mca.fit_curve ? Math.max(0, ...mca.fit_curve) : 0;
  const yMax = Math.max(maxBar, maxFit) * 1.15;

  drawGrid(ctx, pad, plotW, plotH, 5, 4);

  const n = mca.counts.length;
  const barW = plotW / n;

  ctx.fillStyle = "rgba(56, 189, 248, 0.58)";
  ctx.strokeStyle = "rgba(56, 189, 248, 0.9)";
  ctx.lineWidth = 1;
  for (let i = 0; i < n; i++) {
    const bh = (mca.counts[i] / yMax) * plotH;
    const x = pad.left + i * barW;
    const y = pad.top + plotH - bh;
    ctx.fillRect(x + 0.5, y, Math.max(1, barW - 1), bh);
  }

  if (mca.peak_mean_mv !== null && mca.fit_curve && mca.fit_curve.length === n) {
    ctx.strokeStyle = "#f59e0b";
    ctx.lineWidth = 2.2;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      const x = pad.left + (i + 0.5) * barW;
      const y = pad.top + plotH - (mca.fit_curve[i] / yMax) * plotH;
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();

    const xMin = mca.bin_centers_mv[0];
    const xMax = mca.bin_centers_mv[n - 1];
    const span = Math.max(1e-6, xMax - xMin);
    const frac = (mca.peak_mean_mv - xMin) / span;
    if (frac >= 0 && frac <= 1) {
      const mx = pad.left + (0.5 / n + frac * (1 - 1 / n)) * plotW;
      ctx.save();
      ctx.strokeStyle = "#fde68a";
      ctx.setLineDash([4, 4]);
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(mx, pad.top);
      ctx.lineTo(mx, pad.top + plotH);
      ctx.stroke();
      ctx.restore();
    }

    if (sub) {
      sub.textContent = `N=${mca.total_counts} · μ=${mca.peak_mean_mv.toFixed(1)} ± ${mca.peak_mean_err_mv.toFixed(2)} mV · FWHM=${mca.peak_fwhm_mv.toFixed(1)} mV · R=${mca.resolution_pct.toFixed(1)}% · R²=${mca.fit_r2.toFixed(3)}`;
    }
  } else if (sub) {
    sub.textContent = `N=${mca.total_counts} olay (Gauss pik uyumu için MC olay sayısını artırın)`;
  }

  ctx.fillStyle = "#94a3b8";
  ctx.font = "11px monospace";
  for (let i = 0; i <= 4; i++) {
    const val = (yMax * (4 - i)) / 4;
    ctx.fillText(Math.round(val).toString(), 6, pad.top + (plotH * i) / 4 + 4);
  }
  const xMin = mca.bin_centers_mv[0];
  const xMax = mca.bin_centers_mv[n - 1];
  for (let i = 0; i <= 5; i++) {
    const v = xMin + ((xMax - xMin) * i) / 5;
    const tx = pad.left + (plotW * i) / 5;
    ctx.fillText(`${v.toFixed(0)} mV`, Math.max(pad.left, Math.min(w - 48, tx - 14)), h - 8);
  }
}

async function runAndRenderSignal() {
  const cfg = readSignalConfig();
  try {
    let out;
    let elapsed;
    let engine = "WASM";
    if (computeClient) {
      const res = await computeClient.callLatest("signal", "run_signal_chain_sim", cfg);
      if (res.stale) return;
      out = res.result;
      elapsed = res.elapsedMs;
      engine = res.viaWorker ? "Worker WASM" : "WASM";
    } else {
      const t0 = performance.now();
      out = run_signal_chain_sim(cfg);
      elapsed = performance.now() - t0;
    }
    lastSignalOutput = out;
    publish(CHANNELS.SIGNAL_RESULT, out);
    renderSignalMetrics(lastSignalOutput.metrics);
    drawScope(lastSignalOutput);
    drawHistogram(lastSignalOutput);
    drawDeadTimeCurve(lastSignalOutput);
    drawMcaSpectrum(lastSignalOutput);
    setStatus(`${engine} hazır · ${elapsed.toFixed(1)} ms`);
  } catch (err) {
    setStatus(`Simülasyon hatası: ${err}`);
  }
}

// ============================================================================
// MODÜL 6: HATA BÜTÇESİ & DENEY SOY AĞACI MOTORU
// ============================================================================

const DIST_OPTIONS = [
  { value: "normal", label: "Normal" },
  { value: "uniform", label: "Uniform" },
  { value: "lognormal", label: "LogNorm" },
  { value: "poisson", label: "Poisson" },
];

const UNIT_OPTIONS = [
  "1", "counts", "m", "cm", "mm", "um", "nm",
  "s", "ms", "us", "ns", "kg", "g",
  "Hz", "kHz", "MHz", "V", "mV", "A", "mA",
  "Ohm", "kOhm", "F", "nF", "pF", "K", "Pa", "eV", "keV", "MeV"
];

const UNCERTAINTY_PRESETS = {
  "beer-lambert": {
    inputs: [
      { name: "I", value: 420, uncertainty: 22, unit: "counts" },
      { name: "I0", value: 1000, uncertainty: 45, unit: "counts" },
      { name: "d", value: 2.5, uncertainty: 0.04, unit: "cm" },
    ],
    correlations: [{ var_a: "I", var_b: "I0", rho: 0.85 }],
    script: "T = I / I0\nmu = -ln(T) / d",
  },
  "ktc-noise": {
    inputs: [
      { name: "R", value: 10, uncertainty: 0.5, unit: "kOhm" },
      { name: "C", value: 100, uncertainty: 5, unit: "pF" },
      { name: "T", value: 300, uncertainty: 1.5, unit: "K" },
    ],
    correlations: [],
    script: "tau = R * C\nenbw = 1 / (4 * tau)\nv_rms = sqrt(4 * k_B * T * R * enbw)",
  },
  "pendulum": {
    inputs: [
      { name: "L", value: 100.0, uncertainty: 0.2, unit: "cm" },
      { name: "T", value: 2.006, uncertainty: 0.008, unit: "s" },
    ],
    correlations: [],
    script: "omega = 2 * pi / T\ng = omega^2 * L",
  },
  "nonlinear": {
    inputs: [
      { name: "x", value: 12.0, uncertainty: 0.6, unit: "mm" },
      { name: "y", value: 9.5, uncertainty: 0.5, unit: "mm" },
    ],
    correlations: [{ var_a: "x", var_b: "y", rho: 0.0 }],
    script: "delta = x - y\ninv_d = 1 / delta",
  },
};

let uState = structuredClone(UNCERTAINTY_PRESETS["beer-lambert"]);

function renderUncertaintyEditors() {
  const inpContainer = $("uInputsList");
  inpContainer.innerHTML = "";

  uState.inputs.forEach((inp, idx) => {
    const row = document.createElement("div");
    row.className = "u-input-row";

    const nameEl = document.createElement("input");
    nameEl.type = "text";
    nameEl.value = inp.name;
    nameEl.addEventListener("change", () => {
      uState.inputs[idx].name = nameEl.value.trim();
      renderUncertaintyEditors();
      runAndRenderUncertainty();
    });

    const valEl = document.createElement("input");
    valEl.type = "number";
    valEl.step = "any";
    valEl.value = inp.value;
    valEl.addEventListener("input", () => {
      uState.inputs[idx].value = Number(valEl.value);
      runAndRenderUncertainty();
    });

    const uncEl = document.createElement("input");
    uncEl.type = "number";
    uncEl.step = "any";
    uncEl.min = "0";
    uncEl.value = inp.uncertainty;
    uncEl.addEventListener("input", () => {
      uState.inputs[idx].uncertainty = Math.max(0, Number(uncEl.value));
      runAndRenderUncertainty();
    });

    const unitEl = document.createElement("select");
    for (const u of UNIT_OPTIONS) {
      const opt = document.createElement("option");
      opt.value = u;
      opt.textContent = u;
      if (u === inp.unit) opt.selected = true;
      unitEl.appendChild(opt);
    }
    unitEl.addEventListener("change", () => {
      uState.inputs[idx].unit = unitEl.value;
      runAndRenderUncertainty();
    });

    const delBtn = document.createElement("button");
    delBtn.className = "btn-del";
    delBtn.textContent = "×";
    delBtn.addEventListener("click", () => {
      const removed = uState.inputs[idx].name;
      uState.inputs.splice(idx, 1);
      uState.correlations = uState.correlations.filter((c) => c.var_a !== removed && c.var_b !== removed);
      renderUncertaintyEditors();
      runAndRenderUncertainty();
    });

        const distEl = document.createElement("select");
    for (const d of DIST_OPTIONS) {
      const opt = document.createElement("option");
      opt.value = d.value;
      opt.textContent = d.label;
      if (d.value === (inp.distribution || "normal")) opt.selected = true;
      distEl.appendChild(opt);
    }
    distEl.addEventListener("change", () => {
      uState.inputs[idx].distribution = distEl.value;
      runAndRenderUncertainty();
    });

    row.append(nameEl, valEl, uncEl, unitEl, distEl, delBtn);
    inpContainer.appendChild(row);
  });

  const corrContainer = $("uCorrList");
  corrContainer.innerHTML = "";
  const names = uState.inputs.map((i) => i.name).filter(Boolean);

  uState.correlations.forEach((c, idx) => {
    const row = document.createElement("div");
    row.className = "u-corr-row";

    const selA = document.createElement("select");
    const selB = document.createElement("select");
    for (const n of names) {
      const oA = document.createElement("option");
      oA.value = n; oA.textContent = n;
      if (n === c.var_a) oA.selected = true;
      selA.appendChild(oA);

      const oB = document.createElement("option");
      oB.value = n; oB.textContent = n;
      if (n === c.var_b) oB.selected = true;
      selB.appendChild(oB);
    }
    selA.addEventListener("change", () => { uState.correlations[idx].var_a = selA.value; runAndRenderUncertainty(); });
    selB.addEventListener("change", () => { uState.correlations[idx].var_b = selB.value; runAndRenderUncertainty(); });

    const slider = document.createElement("input");
    slider.type = "range";
    slider.min = "-1";
    slider.max = "1";
    slider.step = "0.05";
    slider.value = c.rho;

    const out = document.createElement("output");
    out.textContent = Number(c.rho).toFixed(2);

    slider.addEventListener("input", () => {
      const val = Number(slider.value);
      uState.correlations[idx].rho = val;
      out.textContent = val.toFixed(2);
      runAndRenderUncertainty();
    });

    const delBtn = document.createElement("button");
    delBtn.className = "btn-del";
    delBtn.textContent = "×";
    delBtn.addEventListener("click", () => {
      uState.correlations.splice(idx, 1);
      renderUncertaintyEditors();
      runAndRenderUncertainty();
    });

    row.append(selA, selB, slider, out, delBtn);
    corrContainer.appendChild(row);
  });

  $("uScript").value = uState.script;
}

function drawDag(output) {
  const { ctx, w, h } = prepCanvas($("dagCanvas"));
  const inputs = uState.inputs;
  const steps = output.steps;

  const depthMap = new Map();
  inputs.forEach((inp) => depthMap.set(inp.name, 0));
  steps.forEach((st) => {
    let maxD = 0;
    for (const dep of st.depends_on) {
      maxD = Math.max(maxD, depthMap.get(dep) ?? 0);
    }
    depthMap.set(st.name, maxD + 1);
  });

  const maxDepth = Math.max(1, ...depthMap.values());
  const layers = Array.from({ length: maxDepth + 1 }, () => []);

  const shareMap = new Map();
  output.direct_budget.forEach((b) => shareMap.set(b.name, b.share_pct));

  inputs.forEach((inp) => {
    layers[0].push({
      name: inp.name,
      sub: `${inp.value} ± ${inp.uncertainty} ${inp.unit}`,
      kind: "input",
      share: shareMap.get(inp.name) ?? 0,
    });
  });

  steps.forEach((st, idx) => {
    const d = depthMap.get(st.name) ?? 1;
    layers[d].push({
      name: st.name,
      sub: `${fmtSci(st.value_si)} ± ${fmtSci(st.uncertainty_si)}`,
      expr: st.expression,
      kind: idx === steps.length - 1 ? "target" : "step",
      deps: st.depends_on,
    });
  });

  const padX = 115;
  const boxW = 148;
  const boxH = 44;
  const posMap = new Map();

  layers.forEach((nodes, col) => {
    const x = maxDepth === 0 ? w / 2 : padX + ((w - 2 * padX) * col) / maxDepth;
    const n = nodes.length;
    nodes.forEach((node, row) => {
      const y = ((row + 1) * h) / (n + 1);
      posMap.set(node.name, { x, y, node });
    });
  });

  for (const c of uState.correlations) {
    if (c.rho === 0) continue;
    const pA = posMap.get(c.var_a);
    const pB = posMap.get(c.var_b);
    if (!pA || !pB) continue;
    ctx.save();
    ctx.strokeStyle = c.rho > 0 ? "#34d399" : "#f87171";
    ctx.lineWidth = 1.6;
    ctx.setLineDash([4, 3]);
    ctx.beginPath();
    const ctrlX = Math.max(12, pA.x - boxW / 2 - 36);
    ctx.moveTo(pA.x - boxW / 2, pA.y);
    ctx.quadraticCurveTo(ctrlX, (pA.y + pB.y) / 2, pB.x - boxW / 2, pB.y);
    ctx.stroke();
    ctx.setLineDash([]);
    ctx.fillStyle = c.rho > 0 ? "#34d399" : "#f87171";
    ctx.font = "10px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    ctx.fillText(`ρ=${c.rho.toFixed(2)}`, ctrlX + 16, (pA.y + pB.y) / 2 + 3);
    ctx.restore();
  }

  for (const st of steps) {
    const dst = posMap.get(st.name);
    if (!dst) continue;
    for (const dep of st.depends_on) {
      const src = posMap.get(dep);
      if (!src) continue;
      ctx.strokeStyle = "#334763";
      ctx.lineWidth = 1.5;
      const x1 = src.x + boxW / 2;
      const y1 = src.y;
      const x2 = dst.x - boxW / 2;
      const y2 = dst.y;
      const midX = (x1 + x2) / 2;
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.bezierCurveTo(midX, y1, midX, y2, x2, y2);
      ctx.stroke();

      ctx.fillStyle = "#5b779e";
      ctx.beginPath();
      ctx.moveTo(x2, y2);
      ctx.lineTo(x2 - 6, y2 - 3.5);
      ctx.lineTo(x2 - 6, y2 + 3.5);
      ctx.closePath();
      ctx.fill();
    }
  }

  for (const { x, y, node } of posMap.values()) {
    const rx = x - boxW / 2;
    const ry = y - boxH / 2;
    ctx.fillStyle = "#121923";
    let border = "#38bdf8";
    if (node.kind === "input") {
      border = node.share > 50 ? "#f59e0b" : "#38bdf8";
    } else if (node.kind === "step") {
      border = "#e879f9";
    } else {
      border = "#34d399";
    }
    ctx.strokeStyle = border;
    ctx.lineWidth = node.kind === "target" ? 2.2 : 1.5;

    ctx.beginPath();
    ctx.roundRect(rx, ry, boxW, boxH, 7);
    ctx.fill();
    ctx.stroke();

    ctx.fillStyle = "#e6edf7";
    ctx.font = "bold 12px ui-monospace, Consolas, monospace";
    ctx.textAlign = "left";
    const title = node.kind === "input" ? `${node.name} (${node.share.toFixed(0)}%)` : node.name;
    ctx.fillText(title, rx + 8, ry + 17);

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "10px ui-monospace, Consolas, monospace";
    ctx.fillText(node.sub.slice(0, 22), rx + 8, ry + 33);
  }
}

function drawBudgetBars(output) {
  const { ctx, w, h } = prepCanvas($("budgetCanvas"));
  const items = [];
  for (const d of output.direct_budget) {
    items.push({ label: d.name, pct: d.share_pct, kind: "direct" });
  }
  for (const c of output.covariance_budget) {
    items.push({
      label: `Cov(${c.var_a},${c.var_b})`,
      pct: c.share_pct,
      kind: c.share_pct < 0 ? "cancel" : "cov_pos",
    });
  }
  if (items.length === 0) return;

  const pad = { left: 105, right: 58, top: 16, bottom: 24 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  let minV = Math.min(0, ...items.map((i) => i.pct));
  let maxV = Math.max(100, ...items.map((i) => i.pct));
  if (minV < 0) minV *= 1.15;
  const span = Math.max(10, maxV - minV);
  const xOf = (v) => pad.left + ((v - minV) / span) * plotW;
  const zeroX = xOf(0);

  drawGrid(ctx, pad, plotW, plotH, 5, Math.max(2, items.length));

  ctx.strokeStyle = "#4b6282";
  ctx.lineWidth = 1.4;
  ctx.beginPath();
  ctx.moveTo(zeroX, pad.top);
  ctx.lineTo(zeroX, pad.top + plotH);
  ctx.stroke();

  const rowH = plotH / items.length;
  const barH = Math.min(26, rowH * 0.62);

  items.forEach((item, i) => {
    const cy = pad.top + (i + 0.5) * rowH;
    const xVal = xOf(item.pct);
    const bx = Math.min(zeroX, xVal);
    const bw = Math.max(2, Math.abs(xVal - zeroX));

    ctx.fillStyle =
      item.kind === "cancel" ? "#34d399" : item.kind === "cov_pos" ? "#f59e0b" : "#38bdf8";
    ctx.fillRect(bx, cy - barH / 2, bw, barH);

    ctx.fillStyle = "#e6edf7";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    ctx.fillText(item.label, pad.left - 8, cy + 4);

    if (item.pct < 0 && bw > 56) {
      ctx.fillStyle = "#080c12";
      ctx.textAlign = "left";
      ctx.fillText(`${item.pct.toFixed(1)}%`, bx + 6, cy + 4);
    } else {
      ctx.fillStyle = item.kind === "cancel" ? "#34d399" : "#cbd5e1";
      ctx.textAlign = "left";
      ctx.fillText(`${item.pct >= 0 ? "+" : ""}${item.pct.toFixed(1)}%`, Math.max(zeroX, xVal) + 6, cy + 4);
    }
  });

  ctx.fillStyle = "#8ea0b8";
  ctx.font = "10px ui-monospace, Consolas, monospace";
  ctx.textAlign = "center";
  for (let i = 0; i <= 5; i++) {
    const v = minV + (span * i) / 5;
    ctx.fillText(`${v.toFixed(0)}%`, pad.left + (plotW * i) / 5, h - 6);
  }
}

function drawMcChart(output) {
  const { ctx, w, h } = prepCanvas($("mcCanvas"));
  const pad = { left: 44, right: 26, top: 14, bottom: 26 };
  const plotW = w - pad.left - pad.right;
  const plotH = h - pad.top - pad.bottom;

  const mc = output.monte_carlo;
  const xs = mc.hist_centers;
  const ys = mc.hist_density;
  if (xs.length < 2) return;

  const mu = output.value_si;
  const sig = output.analytic_sigma_si;
  const gauss = (x) => {
    if (sig <= 0) return 0;
    const z = (x - mu) / sig;
    return Math.exp(-0.5 * z * z) / (sig * Math.sqrt(2 * Math.PI));
  };

  const gaussPeak = sig > 0 ? gauss(mu) : 0;
  const maxY = Math.max(1e-12, gaussPeak, ...ys) * 1.12;
  const minX = xs[0];
  const maxX = xs[xs.length - 1];
  const spanX = Math.max(1e-18, maxX - minX);

  const xOf = (x) => pad.left + ((x - minX) / spanX) * plotW;
  const yOf = (y) => pad.top + plotH - (y / maxY) * plotH;

  drawGrid(ctx, pad, plotW, plotH, 5, 4);

  const barW = plotW / xs.length;
  ctx.fillStyle = "rgba(56, 189, 248, 0.55)";
  for (let i = 0; i < xs.length; i++) {
    const bh = (ys[i] / maxY) * plotH;
    ctx.fillRect(pad.left + i * barW + 1, pad.top + plotH - bh, Math.max(1, barW - 2), bh);
  }

  if (sig > 0) {
    ctx.strokeStyle = "#f59e0b";
    ctx.lineWidth = 2;
    ctx.beginPath();
    const nCurve = 120;
    for (let i = 0; i <= nCurve; i++) {
      const x = minX + (spanX * i) / nCurve;
      const px = xOf(x);
      const py = yOf(gauss(x));
      if (i === 0) ctx.moveTo(px, py);
      else ctx.lineTo(px, py);
    }
    ctx.stroke();
  }

  ctx.fillStyle = "#8ea0b8";
  ctx.font = "10px ui-monospace, Consolas, monospace";
  ctx.textAlign = "center";
  for (let i = 0; i <= 4; i++) {
    const v = minX + (spanX * i) / 4;
    ctx.fillText(fmtSci(v), pad.left + (plotW * i) / 4, h - 8);
  }
}

function renderUncertaintyMetrics(out) {
  $("uResLabel").textContent = `Analitik Sonuç (${out.target_name})`;
  $("uAnalytic").textContent = `${fmtSci(out.value_si)} ± ${fmtSci(out.analytic_sigma_si)}`;
  $("uDim").textContent = `SI Boyut: [${out.dimension}]`;

  const mc = out.monte_carlo;
  const plus = mc.p84 - mc.median;
  const minus = mc.median - mc.p16;
  $("uMc").textContent = `${fmtSci(mc.median)} (+${fmtSci(plus)}/−${fmtSci(minus)})`;
  $("uSkew").textContent = `σ_MC=${fmtSci(mc.std_dev)} · Skew=${mc.skewness.toFixed(2)}`;

  const top = out.direct_budget[0];
  if (top) {
    $("uDominant").textContent = `${top.name} (${top.share_pct.toFixed(1)}%)`;
    $("uAction").textContent = `${top.name} hatasını yarıya indir → toplam σ %${top.halving_reduction_pct.toFixed(1)} düşer`;
  } else {
    $("uDominant").textContent = "—";
    $("uAction").textContent = "—";
  }

  if (out.uncorrelated_sigma_si > 0) {
    const corrPct = ((out.analytic_sigma_si - out.uncorrelated_sigma_si) / out.uncorrelated_sigma_si) * 100.0;
    $("uCorrEffect").textContent =
      Math.abs(corrPct) < 0.05
        ? "Korelasyon yok (0%)"
        : `${corrPct > 0 ? "+" : ""}${corrPct.toFixed(1)}% ${corrPct < 0 ? "hata iptali" : "artış"}`;
  } else {
    $("uCorrEffect").textContent = "Kesin (σ = 0)";
  }

    if (out.monte_carlo.uses_gaussian_copula) {
    $("uCorrEffect").textContent += " · Copula";
  }
  const warnBox = $("uWarnBox");
  if (warnBox) {
    if (out.monte_carlo.convergence_warning) {
      warnBox.textContent = out.monte_carlo.convergence_warning;
      warnBox.classList.remove("hidden");
    } else {
      warnBox.classList.add("hidden");
    }
  }
  const nl = out.nonlinearity_ratio_pct;
  $("uNonlin").textContent =
    nl > 10.0
      ? `⚠ Doğrusal olmayan sapma: %${nl.toFixed(1)}`
      : `Analitik vs MC farkı: %${nl.toFixed(2)} (Doğrusal)`;

  $("uLatexPreview").textContent = out.latex_table;
}

async function runAndRenderUncertainty() {
  uState.script = $("uScript").value;
  const errBox = $("uErrorBox");

  try {
    const cfg = {
      inputs: uState.inputs.map((i) => ({ ...i, distribution: i.distribution || "normal" })),
      correlations: uState.correlations,
      script: uState.script,
      mc_samples: Math.max(100, Math.min(500000, Math.round(Number($("uMcSamples").value) || 20000))),
      seed: BigInt(seed),
    };
    let out;
    let elapsed;
    let engine = "WASM";
    if (computeClient) {
      const res = await computeClient.callLatest("uncertainty", "run_uncertainty_graph", cfg);
      if (res.stale) return;
      out = res.result;
      elapsed = res.elapsedMs;
      engine = res.viaWorker ? "Worker WASM" : "WASM";
    } else {
      const t0 = performance.now();
      out = run_uncertainty_graph(cfg);
      elapsed = performance.now() - t0;
    }
    lastUncertaintyOutput = out;

    errBox.classList.add("hidden");
    renderUncertaintyMetrics(lastUncertaintyOutput);
    drawDag(lastUncertaintyOutput);
    drawBudgetBars(lastUncertaintyOutput);
    drawMcChart(lastUncertaintyOutput);
    setStatus(`${engine} hazır · ${elapsed.toFixed(1)} ms`);
  } catch (err) {
    errBox.textContent = String(err);
    errBox.classList.remove("hidden");
  }
}

function injectToUncertainty(items, note) {
  const list = Array.isArray(items) ? items : [items];
  for (const m of list) {
    if (!m || !m.name || !Number.isFinite(m.value)) continue;
    const existing = uState.inputs.find((i) => i.name === m.name);
    if (existing) {
      existing.value = m.value;
      existing.uncertainty = m.uncertainty;
      existing.unit = m.unit;
      existing.distribution = m.distribution || existing.distribution || "normal";
    } else {
      uState.inputs.push({
        name: m.name,
        value: m.value,
        uncertainty: m.uncertainty,
        unit: m.unit,
        distribution: m.distribution || "normal",
      });
    }
  }
  if (note && !uState.script.includes(note)) {
    uState.script = `${uState.script}
# ${note}`;
  }
  renderUncertaintyEditors();
  switchTab("uncertainty");
  if (note) setStatus(note);
}

// ============================================================================
// SEKME YÖNETİMİ & BAŞLATMA
// ============================================================================

function switchTab(tabId) {
  activeTab = tabId;
  document.querySelectorAll(".tab[data-tab]").forEach((btn) => {
    btn.classList.toggle("active", btn.dataset.tab === tabId);
  });
  document.querySelectorAll(".tab-view").forEach((view) => {
    view.classList.toggle("active", view.id === `view-${tabId}`);
  });

  if (daqController) daqController.setVisible(tabId === "daq");
  if (opticalController) opticalController.setVisible(tabId === "optical");
  if (reconController) reconController.setVisible(tabId === "reconstruction");
  if (latexController) latexController.setVisible(tabId === "latex-linter");

  if (tabId === "signal-chain") runAndRenderSignal();
  else if (tabId === "uncertainty") runAndRenderUncertainty();
}

async function boot() {
  try {
    await init();
    const provenance = mountEmbeddedProvenance({
      getProvenance: get_provenance,
      verifyAttribution: verify_attribution,
    });
    initI18n(document.getElementById("btnLangToggle"), () => {
      if (activeTab === "signal-chain") runAndRenderSignal();
      else if (activeTab === "uncertainty") runAndRenderUncertainty();
    });
    updateSignalReadouts();
    renderUncertaintyEditors();

    computeClient = createComputeClient({
      run_signal_chain_sim,
      run_uncertainty_graph,
      run_reconstruction,
    });

    subscribe(CHANNELS.UNCERTAINTY_INJECT, ({ items, note }) => {
      injectToUncertainty(items, note);
    });

    subscribe(CHANNELS.NAVIGATE_TAB, ({ tab, daqSource }) => {
      if (daqSource && daqController?.setSourceMode) {
        daqController.setSourceMode(daqSource);
      }
      if (tab) switchTab(tab);
    });

    daqController = initDaqModule({
      processDaqFrame: process_daq_frame,
      prepCanvas,
      drawGrid,
      setStatus,
    });

    opticalController = initOpticalModule({
      readOpticalFrame: read_optical_frame,
      prepCanvas,
      drawGrid,
      setStatus,
      onSendToUncertainty(measurement) {
        injectToUncertainty(
          [measurement],
          `Optik okuma (${measurement.name} = ${measurement.value} ± ${measurement.uncertainty} ${measurement.unit}) 6. sekmeye aktarıldı`
        );
      },
    });

    reconController = initReconstructionModule({
      runReconstruction: run_reconstruction,
      runReconstructionAsync: (cfg) => computeClient.callLatest("recon", "run_reconstruction", cfg),
      prepCanvas,
      drawGrid,
      setStatus,
    });

    latexController = initLatexLinterModule({
      lintLatexDocument: lint_latex_document,
  get_provenance,
  verify_attribution,
      setStatus,
    });

    runAndRenderSignal();

    document.querySelectorAll(".tab[data-tab]").forEach((btn) => {
      btn.addEventListener("click", () => switchTab(btn.dataset.tab));
    });

    document.querySelectorAll("#view-signal-chain input, #view-signal-chain select").forEach((el) => {
      el.addEventListener("input", () => {
        updateSignalReadouts();
        if (el.id === "showCfdTrace" && lastSignalOutput) drawScope(lastSignalOutput);
        else runAndRenderSignal();
      });
    });

    $("btnNextEvent").addEventListener("click", () => { focusIndex += 1; runAndRenderSignal(); });
    $("btnReseed").addEventListener("click", () => {
      seed = Math.floor(Math.random() * 100000) + 1;
      focusIndex = 0;
      runAndRenderSignal();
    });

    $("btnSigSendBudget")?.addEventListener("click", () => {
      if (!lastSignalOutput?.metrics) return;
      const m = lastSignalOutput.metrics;
      const items = [];
      if (m.mean_dt_ns !== null && m.std_dt_ns !== null) {
        items.push({
          name: "dt_coinc",
          value: Number(m.mean_dt_ns.toFixed(4)),
          uncertainty: Number(Math.max(1e-4, m.std_dt_ns).toFixed(4)),
          unit: "ns",
          distribution: "normal",
        });
      }
      if (m.corrected_rate_khz !== null && Number.isFinite(m.corrected_rate_khz)) {
        const relSigma = 1.0 / Math.sqrt(Math.max(1, m.ch1_triggers));
        items.push({
          name: "R_corr",
          value: Number(m.corrected_rate_khz.toFixed(3)),
          uncertainty: Number(Math.max(1e-3, m.corrected_rate_khz * relSigma).toFixed(3)),
          unit: "kHz",
          distribution: "normal",
        });
      }
      const mca = lastSignalOutput.mca;
      if (mca && mca.peak_mean_mv !== null && mca.peak_mean_err_mv !== null) {
        items.push({
          name: "V_mca",
          value: Number(mca.peak_mean_mv.toFixed(3)),
          uncertainty: Number(Math.max(1e-3, mca.peak_mean_err_mv).toFixed(4)),
          unit: "mV",
          distribution: "normal",
        });
      }
      if (items.length > 0) {
        publish(CHANNELS.UNCERTAINTY_INJECT, {
          items,
          note: `Modül 5 (Sinyal Zinciri) ölçümü 6. Hata Bütçesi'ne aktarıldı (${items.map((x) => x.name).join(", ")})`,
        });
      }
    });

    $("btnSigSendDaq")?.addEventListener("click", () => {
      if (!lastSignalOutput?.scope) return;
      const s = lastSignalOutput.scope;
      publish(CHANNELS.DAQ_INJECT_WAVEFORM, {
        ch1: s.ch1_mv.map((v) => v * 1e-3),
        ch2: s.ch2_mv.map((v) => v * 1e-3),
        label: "Modül 5 (1 GS/s Sinyal Zinciri)",
      });
      switchTab("daq");
    });

    $("uPreset").addEventListener("change", () => {
      uState = structuredClone(UNCERTAINTY_PRESETS[$("uPreset").value]);
      renderUncertaintyEditors();
      runAndRenderUncertainty();
    });
    $("btnAddInput").addEventListener("click", () => {
      const idx = uState.inputs.length + 1;
      uState.inputs.push({ name: `x${idx}`, value: 1.0, uncertainty: 0.1, unit: "1", distribution: "normal" });
      renderUncertaintyEditors();
    });
    $("btnAddCorr").addEventListener("click", () => {
      if (uState.inputs.length < 2) return;
      uState.correlations.push({ var_a: uState.inputs[0].name, var_b: uState.inputs[1].name, rho: 0.5 });
      renderUncertaintyEditors();
      runAndRenderUncertainty();
    });
    $("btnEvalUncertainty").addEventListener("click", runAndRenderUncertainty);
    $("uMcSamples").addEventListener("change", runAndRenderUncertainty);
    $("uMcSamples").addEventListener("keydown", (e) => { if (e.key === "Enter") runAndRenderUncertainty(); }); // uMcSamplesKeyBound

    $("btnCopyLatex").addEventListener("click", async () => {
      if (!lastUncertaintyOutput) return;
      await navigator.clipboard.writeText(lastUncertaintyOutput.latex_table);
      setStatus("LaTeX tablo panoya kopyalandı");
    });

    $("btnDownloadJson").addEventListener("click", () => {
      if (!lastUncertaintyOutput) return;
      const manifest = {
        schema: "physforge.uncertainty-graph/v1", author: provenance.author, fingerprint: provenance.fingerprint,
        timestamp: new Date().toISOString(),
        config: uState,
        result: lastUncertaintyOutput,
      };
      const blob = new Blob([JSON.stringify(manifest, null, 2)], { type: "application/json" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `physforge-${lastUncertaintyOutput.target_name}-manifest.json`;
      a.click();
      URL.revokeObjectURL(url);
    });

    window.addEventListener("resize", () => {
      if (activeTab === "signal-chain" && lastSignalOutput) {
        drawScope(lastSignalOutput);
        drawHistogram(lastSignalOutput);
        drawDeadTimeCurve(lastSignalOutput);
    drawMcaSpectrum(lastSignalOutput);
      } else if (activeTab === "uncertainty" && lastUncertaintyOutput) {
        drawDag(lastUncertaintyOutput);
        drawBudgetBars(lastUncertaintyOutput);
        drawMcChart(lastUncertaintyOutput);
      } else if (activeTab === "daq" && daqController) {
        daqController.redraw();
      } else if (activeTab === "optical" && opticalController) {
        opticalController.redraw();
      } else if (activeTab === "reconstruction" && reconController) {
        reconController.redraw();
      }
    });
  } catch (err) {
    setStatus(`Hata: ${err}`, true);
  }
}

boot();