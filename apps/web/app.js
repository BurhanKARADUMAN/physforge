import init, { run_signal_chain_sim } from "./pkg/phys_wasm_bridge.js";

const $ = (id) => document.getElementById(id);

let focusIndex = 0;
let seed = 2026;
let lastOutput = null;

function readConfig() {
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
    duration_us: 200.0,
    focus_index: focusIndex,
    seed: BigInt(seed),
  };
}

function updateReadouts() {
  $("outPairRate").textContent = `${$("truePairRate").value} kHz`;
  $("outBgRate").textContent = `${$("bgRate").value} kHz`;
  $("outOffset").textContent = `${Number($("flightOffset").value).toFixed(1)} ns`;
  $("outSpread").textContent = Number($("gainSpread").value).toFixed(2);
  $("outCrosstalk").textContent = `${Math.round(Number($("sipmCrosstalk").value) * 100)}%`;
  $("outAfterpulse").textContent = `${Math.round(Number($("sipmAfterpulse").value) * 100)}%`;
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

function drawScope(output) {
  const { ctx, w, h } = prepCanvas($("scopeCanvas"));
  const pad = { left: 52, right: 16, top: 14, bottom: 26 };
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

  // 0 mV referans çizgisi
  ctx.strokeStyle = "#334763";
  ctx.beginPath();
  ctx.moveTo(pad.left, yOf(0));
  ctx.lineTo(pad.left + plotW, yOf(0));
  ctx.stroke();

  // Eşik çizgisi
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

  // Tetikleme işaretçileri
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

  // Eksen etiketleri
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
  const pad = { left: 42, right: 14, top: 14, bottom: 26 };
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

  // Teorik tesadüfi zemin çizgisi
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

  // Eksenler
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
  const pad = { left: 48, right: 14, top: 14, bottom: 26 };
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

  // Mevcut çalışma noktası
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

function renderMetrics(m) {
  $("mNoise").textContent = `${m.analytical_noise_rms_uv.toFixed(1)} µV`;
  $("mLsb").textContent = `ADC LSB: ${m.adc_lsb_mv.toFixed(3)} mV`;

  $("mCoinc").textContent = `${m.coincidences} / ${m.expected_accidentals.toFixed(1)}`;
  $("mTriggers").textContent = `Ch1: ${m.ch1_triggers} · Ch2: ${m.ch2_triggers} (200 µs)`;

  if (m.std_dt_ns !== null && m.fwhm_dt_ns !== null) {
    $("mTiming").textContent = `σ=${(m.std_dt_ns * 1000).toFixed(0)} ps`;
    $("mMeanDt").textContent = `μ=${m.mean_dt_ns.toFixed(2)} ns · FWHM=${(m.fwhm_dt_ns * 1000).toFixed(0)} ps`;
  } else {
    $("mTiming").textContent = "Yetersiz olay";
    $("mMeanDt").textContent = "Eşiği düşürün veya hızı artırın";
  }

  $("mEff").textContent = `${m.efficiency_pct.toFixed(1)}% · ${m.pileup_fraction_pct.toFixed(1)}% PU`;
  $("mCorrected").textContent = m.corrected_rate_khz
    ? `Düzeltilmiş Hız: ${m.corrected_rate_khz.toFixed(0)} kHz`
    : "Doyum bölgesinde (m·τ ≥ 1)";
}

function runAndRender() {
  const t0 = performance.now();
  const cfg = readConfig();
  lastOutput = run_signal_chain_sim(cfg);
  const elapsed = performance.now() - t0;

  renderMetrics(lastOutput.metrics);
  drawScope(lastOutput);
  drawHistogram(lastOutput);
  drawDeadTimeCurve(lastOutput);
  $("statusText").textContent = `WASM hazır · ${elapsed.toFixed(1)} ms`;
}

async function boot() {
  try {
    await init();
    updateReadouts();
    runAndRender();

    const inputs = document.querySelectorAll("input, select");
    inputs.forEach((el) => {
      el.addEventListener("input", () => {
        updateReadouts();
        if (el.id === "showCfdTrace" && lastOutput) {
          drawScope(lastOutput);
        } else {
          runAndRender();
        }
      });
    });

    $("btnNextEvent").addEventListener("click", () => {
      focusIndex += 1;
      runAndRender();
    });

    $("btnReseed").addEventListener("click", () => {
      seed = Math.floor(Math.random() * 100000) + 1;
      focusIndex = 0;
      runAndRender();
    });

    window.addEventListener("resize", () => {
      if (lastOutput) {
        drawScope(lastOutput);
        drawHistogram(lastOutput);
        drawDeadTimeCurve(lastOutput);
      }
    });
  } catch (err) {
    $("statusText").textContent = `Hata: ${err}`;
    $("statusText").style.color = "#f87171";
  }
}

boot();