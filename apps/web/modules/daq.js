import { publish, subscribe, CHANNELS } from "./bus.js";

const $ = (id) => document.getElementById(id);

export function initDaqModule({ processDaqFrame, prepCanvas, drawGrid, setStatus }) {
  const BUF_LEN = 1024;
  let ch1Buf = new Float64Array(BUF_LEN);
  let ch2Buf = new Float64Array(BUF_LEN);
  let sampleIdx = 0;

  let isVisible = false;
  let running = true;
  let sourceMode = "virtual"; // "virtual" | "webserial"
  let animId = null;
  let lastFrameTs = 0;
  let lastOutput = null;

  // CSV kayıt tamponu
  let recording = false;
  let recordedRows = [];

  // WebSerial durumu
  let serialPort = null;
  let serialReader = null;
  let serialAbort = false;

  function readDspConfig() {
    return {
      sample_rate_hz: Number($("daqFs").value),
      notch_enabled: $("daqNotch").checked,
      notch_freq_hz: Number($("daqNotchFreq").value),
      notch_q: Number($("daqNotchQ").value),
      filter_kind: $("daqFilterKind").value,
      filter_cutoff_hz: Number($("daqCutoff").value),
      filter_q: 0.707,
      window_type: $("daqWindow").value,
      peak_threshold: Number($("daqPeakThresh").value),
      peak_min_distance_ms: Number($("daqPeakDist").value),
      coinc_window_ms: Number($("daqCoincWin").value),
    };
  }

  function updateReadouts() {
    $("outDaqFs").textContent = `${$("daqFs").value} Hz`;
    $("outDaqCutoff").textContent = `${$("daqCutoff").value} Hz`;
    $("outDaqNotchQ").textContent = Number($("daqNotchQ").value).toFixed(1);
    $("outDaqPeakThresh").textContent = `${Number($("daqPeakThresh").value).toFixed(2)} V`;
    $("outDaqPeakDist").textContent = `${$("daqPeakDist").value} ms`;
    $("outDaqCoincWin").textContent = `±${$("daqCoincWin").value} ms`;
    $("outDaqDelay").textContent = `${$("daqVirtualDelay").value} ms`;
    $("outDaqNoise").textContent = `${Number($("daqVirtualNoise").value).toFixed(2)} V`;
    $("daqVirtualPanel").classList.toggle("hidden", sourceMode !== "virtual");
    $("daqSerialPanel").classList.toggle("hidden", sourceMode !== "webserial");
  }

  function pushSample(v1, v2) {
    ch1Buf.copyWithin(0, 1);
    ch2Buf.copyWithin(0, 1);
    ch1Buf[BUF_LEN - 1] = v1;
    ch2Buf[BUF_LEN - 1] = v2;
    sampleIdx += 1;

    if (recording) {
      const fs = Number($("daqFs").value);
      const tMs = (sampleIdx * 1000.0) / fs;
      recordedRows.push(`${tMs.toFixed(3)},${v1.toFixed(6)},${v2.toFixed(6)}`);
      if (recordedRows.length > 100_000) recordedRows.shift();
    }
  }

  function randNormal() {
    const u1 = Math.max(1e-9, Math.random());
    const u2 = Math.random();
    return Math.sqrt(-2.0 * Math.log(u1)) * Math.cos(2.0 * Math.PI * u2);
  }

  function stepVirtualHardware(nNew) {
    const fs = Number($("daqFs").value);
    const mode = $("daqVirtualPreset").value;
    const delayMs = Number($("daqVirtualDelay").value);
    const noiseStd = Number($("daqVirtualNoise").value);
    const delaySec = delayMs * 1e-3;

    for (let k = 0; k < nNew; k++) {
      const t = sampleIdx / fs;
      const t2 = t - delaySec;
      let s1 = 0;
      let s2 = 0;

      if (mode === "hum-sine") {
        const hum = 0.75 * Math.sin(2 * Math.PI * 50.0 * t);
        s1 = 1.1 * Math.sin(2 * Math.PI * 135.0 * t) + 0.35 * Math.sin(2 * Math.PI * 290.0 * t) + hum;
        s2 = 0.9 * Math.sin(2 * Math.PI * 135.0 * t2) + 0.55 * hum;
      } else if (mode === "pulses") {
        // Periyodik + hafif jitterlı çift kanal sintilatör/sensör darbeleri + 50 Hz dip gürültüsü
        const period = 0.08; // 12.5 Hz darbe treni
        const ph1 = ((t % period) + period) % period;
        const ph2 = ((t2 % period) + period) % period;
        const p1 = 2.4 * Math.exp(-Math.pow((ph1 - 0.015) / 0.0022, 2));
        const p2 = 2.1 * Math.exp(-Math.pow((ph2 - 0.015) / 0.0024, 2));
        const hum = 0.30 * Math.sin(2 * Math.PI * 50.0 * t);
        s1 = p1 + hum;
        s2 = p2 + 0.25 * hum;
      } else {
        // Frekans taraması (20 Hz -> 320 Hz chirp)
        const fInst = 20.0 + 300.0 * ((t * 0.25) % 1.0);
        s1 = 1.3 * Math.sin(2 * Math.PI * fInst * t) + 0.5 * Math.sin(2 * Math.PI * 50.0 * t);
        s2 = 1.1 * Math.sin(2 * Math.PI * fInst * t2);
      }

      pushSample(s1 + noiseStd * randNormal(), s2 + noiseStd * randNormal());
    }
  }

  async function connectWebSerial() {
    if (!("serial" in navigator)) {
      setStatus("Bu tarayıcı WebSerial desteklemiyor (Chrome/Edge kullanın)", true);
      return;
    }
    try {
      serialPort = await navigator.serial.requestPort();
      const baudRate = Number($("daqBaud").value);
      await serialPort.open({ baudRate });
      serialAbort = false;
      $("daqSerialBadge").textContent = `Bağlı @ ${baudRate} baud`;
      $("daqSerialBadge").style.color = "#34d399";
      $("btnConnectSerial").textContent = "Bağlantıyı Kes";

      const decoder = new TextDecoderStream();
      serialPort.readable.pipeTo(decoder.writable).catch(() => {});
      serialReader = decoder.readable.getReader();

      let partial = "";
      while (!serialAbort) {
        const { value, done } = await serialReader.read();
        if (done) break;
        partial += value;
        const lines = partial.split(/\r?\n/);
        partial = lines.pop() ?? "";
        for (const line of lines) {
          const parts = line.trim().split(/[,\s;]+/);
          if (parts.length >= 1) {
            const v1 = Number(parts[0]);
            const v2 = parts.length >= 2 ? Number(parts[1]) : 0.0;
            if (Number.isFinite(v1) && Number.isFinite(v2)) {
              pushSample(v1, v2);
            }
          }
        }
      }
    } catch (err) {
      setStatus(`WebSerial: ${err.message || err}`, true);
    }
  }

  async function disconnectWebSerial() {
    serialAbort = true;
    try {
      if (serialReader) {
        await serialReader.cancel();
        serialReader.releaseLock();
      }
      if (serialPort) await serialPort.close();
    } catch (_) {}
    serialReader = null;
    serialPort = null;
    $("daqSerialBadge").textContent = "Bağlı değil";
    $("daqSerialBadge").style.color = "#8ea0b8";
    $("btnConnectSerial").textContent = "USB / Seri Porta Bağlan";
  }

  function drawDaqScope(out) {
    const { ctx, w, h } = prepCanvas($("daqScopeCanvas"));
    const pad = { left: 48, right: 24, top: 14, bottom: 26 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;

    const fs = Number($("daqFs").value);
    const ch1F = out.ch1_filtered;
    const ch2F = out.ch2_filtered;
    const showRaw = $("daqShowRaw").checked;
    const thresh = Number($("daqPeakThresh").value);

    let yMin = -1.0;
    let yMax = Math.max(1.0, thresh * 1.2);
    for (let i = 0; i < ch1F.length; i++) {
      if (ch1F[i] < yMin) yMin = ch1F[i];
      if (ch1F[i] > yMax) yMax = ch1F[i];
      if (ch2F[i] < yMin) yMin = ch2F[i];
      if (ch2F[i] > yMax) yMax = ch2F[i];
    }
    const margin = (yMax - yMin) * 0.12 + 0.1;
    yMin -= margin;
    yMax += margin;

    const n = ch1F.length;
    const xOf = (i) => pad.left + (i / (n - 1)) * plotW;
    const yOf = (v) => pad.top + plotH - ((v - yMin) / (yMax - yMin)) * plotH;

    drawGrid(ctx, pad, plotW, plotH, 6, 4);

    // 0 V çizgisi
    ctx.strokeStyle = "#334763";
    ctx.beginPath();
    ctx.moveTo(pad.left, yOf(0));
    ctx.lineTo(pad.left + plotW, yOf(0));
    ctx.stroke();

    // Tepe eşiği
    ctx.save();
    ctx.setLineDash([5, 4]);
    ctx.strokeStyle = "#f87171";
    ctx.beginPath();
    ctx.moveTo(pad.left, yOf(thresh));
    ctx.lineTo(pad.left + plotW, yOf(thresh));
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

    if (showRaw) {
      trace(ch1Buf, "rgba(56, 189, 248, 0.25)", 1.0);
    }
    trace(ch2F, "#f59e0b", 1.5);
    trace(ch1F, "#38bdf8", 1.8);

    // Yakalanan tepeleri işaretle
    const markPeaks = (indices, arr, color) => {
      ctx.fillStyle = color;
      for (const idx of indices) {
        if (idx >= arr.length) continue;
        ctx.beginPath();
        ctx.arc(xOf(idx), yOf(arr[idx]), 3.5, 0, Math.PI * 2);
        ctx.fill();
      }
    };
    markPeaks(out.ch1_peak_indices, ch1F, "#34d399");
    markPeaks(out.ch2_peak_indices, ch2F, "#e879f9");

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    for (let j = 0; j <= 4; j++) {
      const v = yMax - ((yMax - yMin) * j) / 4;
      ctx.fillText(`${v.toFixed(2)}`, pad.left - 6, pad.top + (plotH * j) / 4 + 4);
    }
    ctx.textAlign = "center";
    const spanMs = ((n - 1) * 1000.0) / fs;
    for (let i = 0; i <= 6; i++) {
      const ms = (spanMs * i) / 6;
      ctx.fillText(`${ms.toFixed(0)} ms`, pad.left + (plotW * i) / 6, h - 8);
    }
  }

  function drawFft(out) {
    const { ctx, w, h } = prepCanvas($("daqFftCanvas"));
    const pad = { left: 48, right: 24, top: 14, bottom: 26 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;

    const freqs = out.spectrum_freqs_hz;
    const db1 = out.spectrum_ch1_db;
    const db2 = out.spectrum_ch2_db;
    if (freqs.length < 2) return;

    const fMax = freqs[freqs.length - 1];
    const yMin = -90;
    const yMax = 15;

    const xOf = (f) => pad.left + (f / fMax) * plotW;
    const yOf = (db) => pad.top + plotH - ((Math.max(yMin, Math.min(yMax, db)) - yMin) / (yMax - yMin)) * plotH;

    drawGrid(ctx, pad, plotW, plotH, 5, 4);

    // Notch frekansı işaretçisi
    if ($("daqNotch").checked) {
      const nf = Number($("daqNotchFreq").value);
      ctx.save();
      ctx.setLineDash([4, 4]);
      ctx.strokeStyle = "rgba(248, 113, 113, 0.7)";
      ctx.beginPath();
      ctx.moveTo(xOf(nf), pad.top);
      ctx.lineTo(xOf(nf), pad.top + plotH);
      ctx.stroke();
      ctx.restore();
    }

    const traceDb = (arr, color, width) => {
      ctx.strokeStyle = color;
      ctx.lineWidth = width;
      ctx.beginPath();
      for (let i = 1; i < freqs.length; i++) {
        const x = xOf(freqs[i]);
        const y = yOf(arr[i]);
        if (i === 1) ctx.moveTo(x, y);
        else ctx.lineTo(x, y);
      }
      ctx.stroke();
    };

    traceDb(db2, "rgba(245, 158, 11, 0.65)", 1.3);
    traceDb(db1, "#38bdf8", 1.7);

    // Baskın frekans işareti
    if (out.ch1_peak_freq_hz > 0) {
      const px = xOf(out.ch1_peak_freq_hz);
      const py = yOf(20 * Math.log10(Math.max(1e-9, out.ch1_peak_mag)));
      ctx.fillStyle = "#34d399";
      ctx.beginPath();
      ctx.arc(px, py, 4, 0, Math.PI * 2);
      ctx.fill();
    }

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    for (let j = 0; j <= 4; j++) {
      const v = yMax - ((yMax - yMin) * j) / 4;
      ctx.fillText(`${v.toFixed(0)} dB`, pad.left - 6, pad.top + (plotH * j) / 4 + 4);
    }
    ctx.textAlign = "center";
    for (let i = 0; i <= 5; i++) {
      const f = (fMax * i) / 5;
      ctx.fillText(`${f.toFixed(0)} Hz`, pad.left + (plotW * i) / 5, h - 8);
    }
  }

  function drawXcorr(out) {
    const { ctx, w, h } = prepCanvas($("daqXcorrCanvas"));
    const pad = { left: 44, right: 24, top: 14, bottom: 26 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;

    const lags = out.xcorr_lags_ms;
    const vals = out.xcorr_values;
    if (lags.length < 2) return;

    const minL = lags[0];
    const maxL = lags[lags.length - 1];
    const xOf = (l) => pad.left + ((l - minL) / (maxL - minL)) * plotW;
    const yOf = (r) => pad.top + plotH - ((r + 1.0) / 2.0) * plotH;

    drawGrid(ctx, pad, plotW, plotH, 4, 4);

    // 0 eksenleri
    ctx.strokeStyle = "#334763";
    ctx.beginPath();
    ctx.moveTo(pad.left, yOf(0));
    ctx.lineTo(pad.left + plotW, yOf(0));
    ctx.moveTo(xOf(0), pad.top);
    ctx.lineTo(xOf(0), pad.top + plotH);
    ctx.stroke();

    ctx.strokeStyle = "#e879f9";
    ctx.lineWidth = 1.8;
    ctx.beginPath();
    for (let i = 0; i < lags.length; i++) {
      const x = xOf(lags[i]);
      const y = yOf(vals[i]);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();

    // Tepe gecikme noktası
    ctx.fillStyle = "#34d399";
    ctx.beginPath();
    ctx.arc(xOf(out.best_lag_ms), yOf(out.peak_corr), 4.5, 0, Math.PI * 2);
    ctx.fill();

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    for (let j = 0; j <= 4; j++) {
      const v = 1.0 - (2.0 * j) / 4;
      ctx.fillText(v.toFixed(1), pad.left - 6, pad.top + (plotH * j) / 4 + 4);
    }
    ctx.textAlign = "center";
    for (let i = 0; i <= 4; i++) {
      const l = minL + ((maxL - minL) * i) / 4;
      ctx.fillText(`${l.toFixed(0)} ms`, pad.left + (plotW * i) / 4, h - 8);
    }
  }

  function renderMetrics(out) {
    $("daqMPeakFreq").textContent = `${out.ch1_peak_freq_hz.toFixed(1)} Hz`;
    $("daqMPeakMag").textContent = `Genlik: ${out.ch1_peak_mag.toFixed(3)} V`;

    $("daqMRms").textContent = `${out.ch1_stats.rms_ac.toFixed(3)} V`;
    $("daqMVpp").textContent = `Vpp: ${out.ch1_stats.vpp.toFixed(2)} V · Ch2 RMS: ${out.ch2_stats.rms_ac.toFixed(3)} V`;

    $("daqMPeaks").textContent = `${out.ch1_peak_indices.length} / ${out.ch2_peak_indices.length}`;
    $("daqMCoinc").textContent = `Eşzamanlılık: ${out.coincidence_count} (pencere içinde)`;

    $("daqMLag").textContent = `${out.best_lag_ms >= 0 ? "+" : ""}${out.best_lag_ms.toFixed(1)} ms`;
    $("daqMCorr").textContent = `Maks Korelasyon r = ${out.peak_corr.toFixed(3)}`;
  }

  function processAndDraw() {
    const t0 = performance.now();
    const cfg = readDspConfig();
    lastOutput = processDaqFrame({
      ch1: Array.from(ch1Buf),
      ch2: Array.from(ch2Buf),
      ...cfg,
    });
    const elapsed = performance.now() - t0;

    renderMetrics(lastOutput);
    drawDaqScope(lastOutput);
    drawFft(lastOutput);
    drawXcorr(lastOutput);
    setStatus(`DAQ WASM · ${elapsed.toFixed(1)} ms${recording ? ` · REC (${recordedRows.length})` : ""}`);
  }

  function loop(ts) {
    if (!isVisible) {
      animId = null;
      return;
    }
    if (ts - lastFrameTs >= 50) { // ~20 FPS canlı DSP güncellemesi
      const dtSec = Math.min(0.1, (ts - lastFrameTs) / 1000.0 || 0.05);
      lastFrameTs = ts;
      if (running && sourceMode === "virtual") {
        const fs = Number($("daqFs").value);
        const nNew = Math.max(8, Math.min(256, Math.round(fs * dtSec)));
        stepVirtualHardware(nNew);
      }
      processAndDraw();
    }
    animId = requestAnimationFrame(loop);
  }

  // İlk açılışta tamponu sanal veriyle doldur
  stepVirtualHardware(BUF_LEN);
  updateReadouts();

  // Olay dinleyicileri
  async function setSourceMode(mode) {
    sourceMode = mode;
    if ($("daqSourceMode")) $("daqSourceMode").value = mode;
    if (sourceMode !== "webserial" && serialPort) {
      await disconnectWebSerial();
    }
    if (sourceMode === "optical" && !running) {
      running = true;
      if ($("btnDaqPause")) $("btnDaqPause").textContent = "Duraklat";
    }
    publish("optical:stream-control", { enabled: sourceMode === "optical" });
    updateReadouts();
  }

  subscribe(CHANNELS.OPTICAL_STREAM_SAMPLE, (sample) => {
    if (sourceMode === "optical" && running && sample && Number.isFinite(sample.value)) {
      pushSample(sample.value, Number.isFinite(sample.sigma) ? sample.sigma : 0.0);
    }
  });

  subscribe(CHANNELS.DAQ_INJECT_WAVEFORM, ({ ch1, ch2, label }) => {
    if (!Array.isArray(ch1) || ch1.length < 2) return;
    const nIn = ch1.length;
    for (let i = 0; i < BUF_LEN; i++) {
      const pos = (i / (BUF_LEN - 1)) * (nIn - 1);
      const i0 = Math.floor(pos);
      const i1 = Math.min(nIn - 1, i0 + 1);
      const frac = pos - i0;
      ch1Buf[i] = ch1[i0] * (1 - frac) + ch1[i1] * frac;
      const b2 = Array.isArray(ch2) && ch2.length === nIn ? ch2 : ch1;
      ch2Buf[i] = b2[i0] * (1 - frac) + b2[i1] * frac;
    }
    setSourceMode("signal-chain");
    running = false;
    if ($("btnDaqPause")) $("btnDaqPause").textContent = "Devam Et";
    processAndDraw();
    if (label) setStatus(`${label} → 3. DAQ DSP tamponuna aktarıldı`);
  });

  $("daqSourceMode").addEventListener("change", async () => {
    await setSourceMode($("daqSourceMode").value);
  });

  $("btnDaqSendBudget")?.addEventListener("click", () => {
    if (!lastOutput) return;
    const fs = Number($("daqFs").value) || 1000;
    const df = fs / BUF_LEN;
    const items = [
      {
        name: "V_daq",
        value: Number(lastOutput.ch1_stats.mean.toFixed(5)),
        uncertainty: Number(Math.max(1e-5, lastOutput.ch1_stats.rms_ac).toFixed(5)),
        unit: "V",
        distribution: "normal",
      },
      {
        name: "f_daq",
        value: Number(lastOutput.ch1_peak_freq_hz.toFixed(3)),
        uncertainty: Number(Math.max(0.01, df / Math.sqrt(12)).toFixed(4)),
        unit: "Hz",
        distribution: "uniform",
      },
    ];
    publish(CHANNELS.UNCERTAINTY_INJECT, {
      items,
      note: `Modül 3 (DAQ DSP) ölçümü 6. Hata Bütçesi'ne aktarıldı (V_daq, f_daq)`,
    });
  });

  $("btnConnectSerial").addEventListener("click", async () => {
    if (serialPort) await disconnectWebSerial();
    else await connectWebSerial();
  });

  $("btnDaqPause").addEventListener("click", () => {
    running = !running;
    $("btnDaqPause").textContent = running ? "Duraklat" : "Devam Et";
  });

  $("btnDaqRecord").addEventListener("click", () => {
    if (!recording) {
      recordedRows = ["# PhysForge v1.0 by Burhan Karaduman\ntime_ms,ch1_raw,ch2_raw"];
      recording = true;
      $("btnDaqRecord").textContent = "Kaydı Durdur & CSV İndir";
      $("btnDaqRecord").classList.add("primary");
    } else {
      recording = false;
      $("btnDaqRecord").textContent = "CSV Kaydı Başlat";
      $("btnDaqRecord").classList.remove("primary");
      const blob = new Blob([recordedRows.join("\n")], { type: "text/csv" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `physforge-daq-${Date.now()}.csv`;
      a.click();
      URL.revokeObjectURL(url);
    }
  });

  $("btnDaqExportJson").addEventListener("click", () => {
    const schema = {
      schema: "physforge.daq-dsp/v1",
      dsp: readDspConfig(),
      virtual: {
        preset: $("daqVirtualPreset").value,
        delay_ms: Number($("daqVirtualDelay").value),
        noise_v: Number($("daqVirtualNoise").value),
      },
    };
    const blob = new Blob([JSON.stringify(schema, null, 2)], { type: "application/json" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = "physforge-dsp-pipeline.json";
    a.click();
    URL.revokeObjectURL(url);
  });

  $("daqImportFile").addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const data = JSON.parse(await file.text());
      if (data.dsp) {
        $("daqFs").value = data.dsp.sample_rate_hz ?? 1000;
        $("daqNotch").checked = !!data.dsp.notch_enabled;
        $("daqNotchFreq").value = data.dsp.notch_freq_hz ?? 50;
        $("daqNotchQ").value = data.dsp.notch_q ?? 12;
        $("daqFilterKind").value = data.dsp.filter_kind ?? "none";
        $("daqCutoff").value = data.dsp.filter_cutoff_hz ?? 200;
        $("daqWindow").value = data.dsp.window_type ?? "hann";
        $("daqPeakThresh").value = data.dsp.peak_threshold ?? 1.0;
        $("daqPeakDist").value = data.dsp.peak_min_distance_ms ?? 25;
        $("daqCoincWin").value = data.dsp.coinc_window_ms ?? 10;
        updateReadouts();
        processAndDraw();
        setStatus("DSP şeması JSON'dan yüklendi");
      }
    } catch (err) {
      setStatus(`JSON yükleme hatası: ${err}`, true);
    }
  });

  document.querySelectorAll("#view-daq input, #view-daq select").forEach((el) => {
    el.addEventListener("input", () => {
      updateReadouts();
      if (isVisible) processAndDraw();
    });
  });

  return {
    setSourceMode,
    setVisible(visible) {
      isVisible = visible;
      if (visible && !animId) {
        lastFrameTs = 0;
        animId = requestAnimationFrame(loop);
      }
    },
    redraw() {
      if (isVisible && lastOutput) {
        drawDaqScope(lastOutput);
        drawFft(lastOutput);
        drawXcorr(lastOutput);
      }
    },
  };
}