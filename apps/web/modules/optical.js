import { publish, subscribe, CHANNELS } from "./bus.js";
const $ = (id) => document.getElementById(id);

const SEG_SHAPES = [
  [0.20, 0.06, 0.80, 0.17], // a
  [0.77, 0.15, 0.91, 0.47], // b
  [0.77, 0.53, 0.91, 0.85], // c
  [0.20, 0.83, 0.80, 0.94], // d
  [0.09, 0.53, 0.23, 0.85], // e
  [0.09, 0.15, 0.23, 0.47], // f
  [0.20, 0.44, 0.80, 0.56], // g
];

const CHAR_MASKS = {
  "0": [1, 1, 1, 1, 1, 1, 0],
  "1": [0, 1, 1, 0, 0, 0, 0],
  "2": [1, 1, 0, 1, 1, 0, 1],
  "3": [1, 1, 1, 1, 0, 0, 1],
  "4": [0, 1, 1, 0, 0, 1, 1],
  "5": [1, 0, 1, 1, 0, 1, 1],
  "6": [1, 0, 1, 1, 1, 1, 1],
  "7": [1, 1, 1, 0, 0, 0, 0],
  "8": [1, 1, 1, 1, 1, 1, 1],
  "9": [1, 1, 1, 1, 0, 1, 1],
  "-": [0, 0, 0, 0, 0, 0, 1],
  " ": [0, 0, 0, 0, 0, 0, 0],
};

export function initOpticalModule({ readOpticalFrame, prepCanvas, drawGrid, setStatus, onSendToUncertainty }) {
  const FRAME_W = 480;
  const FRAME_H = 280;

  // Ham kaynak (kamera veya sanal cihaz) bu gizli tuvale çizilip Rust WASM'e RGBA olarak verilir
  const srcCanvas = document.createElement("canvas");
  srcCanvas.width = FRAME_W;
  srcCanvas.height = FRAME_H;
  const srcCtx = srcCanvas.getContext("2d", { willReadFrequently: true });

  const videoEl = document.createElement("video");
  videoEl.autoplay = true;
  videoEl.playsInline = true;
  videoEl.muted = true;

  let mediaStream = null;
  let isVisible = false;
  let streamToDaq = false;
  let animId = null;
  let lastFrameTs = 0;
  let startTimeMs = performance.now();

  let history = []; // { t_s, val, sigma, conf }
  let recording = false;
  let csvRows = [];
  let lastResult = null;
  let lastTrueValue = null;

    function parseCalibrationTicks() {
    if (!$("optUseTicks")?.checked) return [];
    const raw = $("optTicksInput")?.value || "";
    const ticks = [];
    for (const part of raw.split(",")) {
      const [aStr, vStr] = part.split(":");
      const angle_deg = Number(aStr?.trim());
      const value = Number(vStr?.trim());
      if (Number.isFinite(angle_deg) && Number.isFinite(value)) {
        ticks.push({ angle_deg, value });
      }
    }
    return ticks;
  }

  function updateReadouts() {
    const mode = $("optMode").value;
    const src = $("optSource").value;
    $("optSevenSegPanel").classList.toggle("hidden", mode !== "seven-seg");
    $("optAnalogPanel").classList.toggle("hidden", mode !== "analog");
    $("optCameraPanel").classList.toggle("hidden", src !== "camera");
    if ($("optTicksField")) $("optTicksField").classList.toggle("hidden", !$("optUseTicks")?.checked);

    $("outOptRoiX").textContent = `${$("optRoiX").value} px`;
    $("outOptRoiY").textContent = `${$("optRoiY").value} px`;
    $("outOptRoiW").textContent = `${$("optRoiW").value} px`;
    $("outOptRoiH").textContent = `${$("optRoiH").value} px`;
    $("outOptDigits").textContent = $("optDigits").value;
    $("outOptDec").textContent = $("optDecimals").value;
    $("outOptNoise").textContent = `${$("optCamNoise").value}%`;
  }

  async function startCamera() {
    if (!navigator.mediaDevices?.getUserMedia) {
      setStatus("Tarayıcı kamera erişimini (WebRTC) desteklemiyor", true);
      return;
    }
    try {
      mediaStream = await navigator.mediaDevices.getUserMedia({
        video: { facingMode: "environment", width: { ideal: FRAME_W }, height: { ideal: FRAME_H } },
        audio: false,
      });
      videoEl.srcObject = mediaStream;
      await videoEl.play();
      $("btnOptCamera").textContent = "Kamerayı Kapat";
      setStatus("Kamera aktif — ROI kutusunu ekrana hizalayın");
    } catch (err) {
      setStatus(`Kamera hatası: ${err.message || err}`, true);
    }
  }

  function stopCamera() {
    if (mediaStream) {
      mediaStream.getTracks().forEach((t) => t.stop());
      mediaStream = null;
    }
    videoEl.srcObject = null;
    $("btnOptCamera").textContent = "Kamerayı Başlat";
  }

  function drawVirtualSevenSeg(tSec) {
    const brightOnDark = $("optPolarity").value === "bright";
    const numDigits = Number($("optDigits").value);
    const dec = Number($("optDecimals").value);
    const noiseLvl = Number($("optCamNoise").value);

    // Gerçekçi eski masaüstü multimetre gövdesi
    srcCtx.fillStyle = "#1a2029";
    srcCtx.fillRect(0, 0, FRAME_W, FRAME_H);

    // Cihaz çerçevesi ve ekran penceresi
    srcCtx.fillStyle = "#262f3d";
    srcCtx.fillRect(24, 24, FRAME_W - 48, FRAME_H - 48);
    srcCtx.strokeStyle = "#3c4b61";
    srcCtx.lineWidth = 3;
    srcCtx.strokeRect(24, 24, FRAME_W - 48, FRAME_H - 48);

    // Ekran paneli
    const lcdX = 56, lcdY = 66, lcdW = 368, lcdH = 148;
    srcCtx.fillStyle = brightOnDark ? "#081410" : "#9db394";
    srcCtx.fillRect(lcdX, lcdY, lcdW, lcdH);

    // Cihaz etiketi
    srcCtx.fillStyle = "#94a3b8";
    srcCtx.font = "bold 11px ui-monospace, Consolas, monospace";
    srcCtx.fillText("KEITHLEY-SIM 197A · AUTO-ZERO · DC VOLTS", 56, 52);

    // Zamanla yavaş sürüklenen + hafif ölçüm gürültülü fiziksel değer (ör. soğuyan/ısınan deney)
    const maxInt = Math.pow(10, numDigits) - 1;
    const base = numDigits >= 4 ? 12.45 : 4.2;
    const trueVal = base + 1.85 * Math.sin(tSec * 0.45) + 0.14 * Math.sin(tSec * 2.7) + (Math.random() - 0.5) * 0.04;
    const clamped = Math.max(0, Math.min(maxInt / Math.pow(10, dec), trueVal));
    lastTrueValue = clamped;

    const intVal = Math.round(clamped * Math.pow(10, dec));
    const digitStr = String(intVal).padStart(numDigits, "0").slice(-numDigits);

    // Hafif el/tripod kamera titreşimi (1-2 px)
    const jx = (Math.random() - 0.5) * (noiseLvl * 0.15);
    const jy = (Math.random() - 0.5) * (noiseLvl * 0.15);

    const areaX = 76 + jx;
    const areaY = 82 + jy;
    const areaW = 328;
    const areaH = 116;
    const cellW = areaW / numDigits;

    for (let i = 0; i < numDigits; i++) {
      const ch = digitStr[i];
      const mask = CHAR_MASKS[ch] || CHAR_MASKS[" "];
      const cx0 = areaX + i * cellW;
      for (let s = 0; s < 7; s++) {
        const [fx0, fy0, fx1, fy1] = SEG_SHAPES[s];
        const on = mask[s] === 1;
        if (brightOnDark) {
          srcCtx.fillStyle = on ? "#39ff9c" : "rgba(40, 80, 65, 0.16)";
        } else {
          srcCtx.fillStyle = on ? "#162116" : "rgba(30, 50, 30, 0.11)";
        }
        srcCtx.fillRect(
          cx0 + fx0 * cellW,
          areaY + fy0 * areaH,
          (fx1 - fx0) * cellW,
          (fy1 - fy0) * areaH
        );
      }

      // Ondalık nokta
      if (dec > 0 && i === numDigits - dec - 1) {
        srcCtx.fillStyle = brightOnDark ? "#39ff9c" : "#162116";
        srcCtx.beginPath();
        srcCtx.arc(cx0 + cellW * 0.96, areaY + areaH * 0.90, 4.5, 0, Math.PI * 2);
        srcCtx.fill();
      }
    }

    // Gerçekçi sensör gürültüsü ekle
    if (noiseLvl > 0) {
      const img = srcCtx.getImageData(0, 0, FRAME_W, FRAME_H);
      const d = img.data;
      const amp = noiseLvl * 2.2;
      for (let i = 0; i < d.length; i += 4) {
        const n = (Math.random() - 0.5) * amp;
        d[i] = Math.max(0, Math.min(255, d[i] + n));
        d[i + 1] = Math.max(0, Math.min(255, d[i + 1] + n));
        d[i + 2] = Math.max(0, Math.min(255, d[i + 2] + n));
      }
      srcCtx.putImageData(img, 0, 0);
    }
  }

  function drawVirtualAnalogGauge(tSec) {
    const cx = FRAME_W / 2;
    const cy = FRAME_H / 2 + 12;
    const R = 104;
    const noiseLvl = Number($("optCamNoise").value);

    srcCtx.fillStyle = "#141a22";
    srcCtx.fillRect(0, 0, FRAME_W, FRAME_H);

    // Metal kasa + beyaz kadran
    srcCtx.beginPath();
    srcCtx.arc(cx, cy, R + 12, 0, Math.PI * 2);
    srcCtx.fillStyle = "#334155";
    srcCtx.fill();

    srcCtx.beginPath();
    srcCtx.arc(cx, cy, R, 0, Math.PI * 2);
    srcCtx.fillStyle = "#e8edf3";
    srcCtx.fill();

    // Skala çizgileri (135° .. 405°, 0..100 mbar)
    for (let v = 0; v <= 100; v += 5) {
      const deg = 135 + (v / 100) * 270;
      const rad = (deg * Math.PI) / 180;
      const isMajor = v % 20 === 0;
      const r0 = isMajor ? R - 16 : R - 9;
      srcCtx.strokeStyle = "#64748b";
      srcCtx.lineWidth = isMajor ? 2 : 1;
      srcCtx.beginPath();
      srcCtx.moveTo(cx + r0 * Math.cos(rad), cy + r0 * Math.sin(rad));
      srcCtx.lineTo(cx + (R - 2) * Math.cos(rad), cy + (R - 2) * Math.sin(rad));
      srcCtx.stroke();
    }

    // Yavaş değişen vakum/basınç değeri
    const valMin = Number($("optValMin").value);
    const valMax = Number($("optValMax").value);
    const norm = 0.52 + 0.34 * Math.sin(tSec * 0.55) + 0.03 * Math.sin(tSec * 3.1);
    const trueVal = valMin + norm * (valMax - valMin);
    lastTrueValue = trueVal;

    const needleDeg = 135 + norm * 270 + (Math.random() - 0.5) * (noiseLvl * 0.08);
    const rad = (needleDeg * Math.PI) / 180;

    // Koyu kalın ibre
    srcCtx.strokeStyle = "#0f172a";
    srcCtx.lineWidth = 5;
    srcCtx.lineCap = "round";
    srcCtx.beginPath();
    srcCtx.moveTo(cx - 12 * Math.cos(rad), cy - 12 * Math.sin(rad));
    srcCtx.lineTo(cx + (R - 18) * Math.cos(rad), cy + (R - 18) * Math.sin(rad));
    srcCtx.stroke();

    srcCtx.beginPath();
    srcCtx.arc(cx, cy, 8, 0, Math.PI * 2);
    srcCtx.fillStyle = "#1e293b";
    srcCtx.fill();
  }

  function drawPreviewAndOverlay(res) {
    const canvas = $("optPreviewCanvas");
    if (canvas.width !== FRAME_W || canvas.height !== FRAME_H) {
      canvas.width = FRAME_W;
      canvas.height = FRAME_H;
    }
    const ctx = canvas.getContext("2d");
    ctx.drawImage(srcCanvas, 0, 0);

    const mode = $("optMode").value;
    if (mode === "seven-seg") {
      const rx = Number($("optRoiX").value);
      const ry = Number($("optRoiY").value);
      const rw = Number($("optRoiW").value);
      const rh = Number($("optRoiH").value);
      const nDig = Number($("optDigits").value);

      ctx.strokeStyle = "#38bdf8";
      ctx.lineWidth = 2;
      ctx.strokeRect(rx, ry, rw, rh);

      // Her basamak kutusu ve çözülen karakter üst etiketi
      const cw = rw / nDig;
      ctx.font = "bold 13px ui-monospace, Consolas, monospace";
      ctx.textAlign = "center";
      for (let i = 0; i < nDig; i++) {
        const x0 = rx + i * cw;
        ctx.strokeStyle = "rgba(56, 189, 248, 0.45)";
        ctx.lineWidth = 1;
        ctx.strokeRect(x0, ry, cw, rh);

        const ch = res?.digit_chars?.[i] ?? "?";
        ctx.fillStyle = "#080c12";
        ctx.fillRect(x0 + cw / 2 - 10, ry - 20, 20, 17);
        ctx.fillStyle = "#34d399";
        ctx.fillText(ch, x0 + cw / 2, ry - 7);
      }
    } else {
      const cx = FRAME_W / 2;
      const cy = FRAME_H / 2 + 12;
      ctx.strokeStyle = "rgba(56, 189, 248, 0.65)";
      ctx.lineWidth = 1.5;
      ctx.setLineDash([4, 4]);
      ctx.beginPath();
      ctx.arc(cx, cy, 80, (135 * Math.PI) / 180, (405 * Math.PI) / 180);
      ctx.stroke();
      ctx.setLineDash([]);

      if (res?.angle_deg != null) {
        const rad = (res.angle_deg * Math.PI) / 180;
        ctx.strokeStyle = "#34d399";
        ctx.lineWidth = 2.5;
        ctx.beginPath();
        ctx.moveTo(cx, cy);
        ctx.lineTo(cx + 88 * Math.cos(rad), cy + 88 * Math.sin(rad));
        ctx.stroke();
      }
    }
  }

  function drawTimeSeries() {
    const { ctx, w, h } = prepCanvas($("optChartCanvas"));
    const pad = { left: 52, right: 20, top: 14, bottom: 26 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;

    drawGrid(ctx, pad, plotW, plotH, 5, 4);
    if (history.length < 2) return;

    let yMin = Infinity, yMax = -Infinity;
    for (const p of history) {
      if (p.val - p.sigma < yMin) yMin = p.val - p.sigma;
      if (p.val + p.sigma > yMax) yMax = p.val + p.sigma;
    }
    const spanY = Math.max(0.2, yMax - yMin);
    yMin -= spanY * 0.12;
    yMax += spanY * 0.12;

    const tMin = history[0].t_s;
    const tMax = Math.max(tMin + 1.0, history[history.length - 1].t_s);
    const xOf = (t) => pad.left + ((t - tMin) / (tMax - tMin)) * plotW;
    const yOf = (v) => pad.top + plotH - ((v - yMin) / (yMax - yMin)) * plotH;

    // ±1σ belirsizlik bandı
    ctx.fillStyle = "rgba(56, 189, 248, 0.22)";
    ctx.beginPath();
    for (let i = 0; i < history.length; i++) {
      const x = xOf(history[i].t_s);
      const y = yOf(history[i].val + history[i].sigma);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    for (let i = history.length - 1; i >= 0; i--) {
      ctx.lineTo(xOf(history[i].t_s), yOf(history[i].val - history[i].sigma));
    }
    ctx.closePath();
    ctx.fill();

    // Okuma eğrisi
    ctx.strokeStyle = "#38bdf8";
    ctx.lineWidth = 2;
    ctx.beginPath();
    for (let i = 0; i < history.length; i++) {
      const x = xOf(history[i].t_s);
      const y = yOf(history[i].val);
      if (i === 0) ctx.moveTo(x, y);
      else ctx.lineTo(x, y);
    }
    ctx.stroke();

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    for (let j = 0; j <= 4; j++) {
      const v = yMax - ((yMax - yMin) * j) / 4;
      ctx.fillText(v.toFixed(2), pad.left - 6, pad.top + (plotH * j) / 4 + 4);
    }
    ctx.textAlign = "center";
    for (let i = 0; i <= 5; i++) {
      const t = tMin + ((tMax - tMin) * i) / 5;
      ctx.fillText(`${t.toFixed(1)} s`, pad.left + (plotW * i) / 5, h - 8);
    }
  }

  function stepOptical(nowTs) {
    const tSec = (nowTs - startTimeMs) / 1000.0;
    const srcMode = $("optSource").value;
    const mode = $("optMode").value;

    if (srcMode === "camera" && mediaStream && videoEl.readyState >= 2) {
      srcCtx.drawImage(videoEl, 0, 0, FRAME_W, FRAME_H);
      lastTrueValue = null;
    } else if (mode === "seven-seg") {
      drawVirtualSevenSeg(tSec);
    } else {
      drawVirtualAnalogGauge(tSec);
    }

    const imgData = srcCtx.getImageData(0, 0, FRAME_W, FRAME_H);
    const recentVals = history.slice(-15).map((p) => p.val);

    const t0 = performance.now();
    const res = readOpticalFrame(imgData.data, FRAME_W, FRAME_H, {
      mode,
      roi_x: Number($("optRoiX").value),
      roi_y: Number($("optRoiY").value),
      roi_w: Number($("optRoiW").value),
      roi_h: Number($("optRoiH").value),
      num_digits: Number($("optDigits").value),
      decimal_places: Number($("optDecimals").value),
      bright_on_dark: $("optPolarity").value === "bright",
      allow_negative: true,
      center_x: FRAME_W / 2,
      center_y: FRAME_H / 2 + 12,
      r_inner: 18,
      r_outer: 82,
      start_deg: 135,
      end_deg: 405,
      val_min: Number($("optValMin").value),
      val_max: Number($("optValMax").value),
      dark_needle: true,
      recent_readings: recentVals,
      calibration_ticks: parseCalibrationTicks(),
    });
    const elapsed = performance.now() - t0;
    lastResult = res;

    const unit = $("optUnit").value;
    if (res.value !== null && Number.isFinite(res.value)) {
      history.push({ t_s: tSec, val: res.value, sigma: res.total_sigma, conf: res.confidence });
      publish(CHANNELS.OPTICAL_STREAM_SAMPLE, { value: res.value, sigma: res.total_sigma, t_s: tSec, unit });
      if (history.length > 160) history.shift();

      if (recording) {
        csvRows.push(
          `${tSec.toFixed(3)},${res.value.toFixed(5)},${res.total_sigma.toFixed(5)},${res.confidence.toFixed(3)}`
        );
      }

      $("optMValue").textContent = `${res.text} ${unit}`;
      $("optMTrue").textContent =
        lastTrueValue !== null
          ? `Sanal Gerçek: ${lastTrueValue.toFixed(2)} ${unit}`
          : "Canlı Kamera Okuması";
    } else {
      $("optMValue").textContent = "Okunamadı";
      $("optMTrue").textContent = "ROI hizasını veya polariteyi kontrol edin";
    }

    $("optMSigma").textContent = `±${res.total_sigma.toFixed(4)} ${unit}`;
    $("optMSigmaSplit").textContent = `Tip-B (çöz.): ${res.type_b_sigma.toFixed(4)} · Tip-A (titr.): ${res.type_a_sigma.toFixed(4)}`;
    $("optMConf").textContent = `${(res.confidence * 100).toFixed(0)}%`;
    $("optMSamples").textContent = `Kayıtlı Nokta: ${recording ? csvRows.length - 1 : history.length}`;
    $("optMType").textContent = mode === "seven-seg" ? "7-Segment OCR" : `İbre (${res.angle_deg?.toFixed(1) ?? "—"}°)`;
    $("optMTime").textContent = `WASM Çözümleme: ${elapsed.toFixed(2)} ms`;

    drawPreviewAndOverlay(res);
    drawTimeSeries();
    setStatus(`Optik WASM · ${elapsed.toFixed(1)} ms${recording ? ` · REC (${csvRows.length - 1})` : ""}`);
  }

  function loop(ts) {
    if (!isVisible && !streamToDaq) {
      animId = null;
      return;
    }
    if (ts - lastFrameTs >= 120) { // ~8 FPS canlı okuma
      lastFrameTs = ts;
      stepOptical(ts);
    }
    animId = requestAnimationFrame(loop);
  }

  updateReadouts();

  $("optSource").addEventListener("change", () => {
    if ($("optSource").value !== "camera") stopCamera();
    updateReadouts();
  });

  $("optMode").addEventListener("change", () => {
    history = [];
    updateReadouts();
  });

  $("btnOptCamera").addEventListener("click", () => {
    if (mediaStream) stopCamera();
    else startCamera();
  });

  $("btnOptClear").addEventListener("click", () => {
    history = [];
    drawTimeSeries();
  });

  $("btnOptRecord").addEventListener("click", () => {
    if (!recording) {
      csvRows = ["# PhysForge v1.0 by Burhan Karaduman\ntime_s,value,uncertainty,confidence"];
      recording = true;
      $("btnOptRecord").textContent = "Kaydı Durdur & CSV İndir";
      $("btnOptRecord").classList.add("primary");
    } else {
      recording = false;
      $("btnOptRecord").textContent = "CSV Kaydı Başlat";
      $("btnOptRecord").classList.remove("primary");
      const blob = new Blob([csvRows.join("\n")], { type: "text/csv" });
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `physforge-optical-${Date.now()}.csv`;
      a.click();
      URL.revokeObjectURL(url);
    }
  });

  $("btnOptSendToBudget").addEventListener("click", () => {
    if (!lastResult || lastResult.value === null) return;
    onSendToUncertainty({
      name: "V_opt",
      value: Number(lastResult.value.toFixed(4)),
      uncertainty: Number(Math.max(1e-5, lastResult.total_sigma).toFixed(5)),
      unit: $("optUnit").value,
    });
  });

  subscribe("optical:stream-control", ({ enabled }) => {
    streamToDaq = Boolean(enabled);
    if (streamToDaq && !animId) {
      lastFrameTs = 0;
      animId = requestAnimationFrame(loop);
    }
  });

  $("btnOptStreamDaq")?.addEventListener("click", () => {
    streamToDaq = true;
    if (!animId) {
      lastFrameTs = 0;
      animId = requestAnimationFrame(loop);
    }
    publish(CHANNELS.NAVIGATE_TAB, { tab: "daq", daqSource: "optical" });
  });

  document.querySelectorAll("#view-optical input, #view-optical select").forEach((el) => {
    el.addEventListener("input", updateReadouts);
  });

  return {
    setVisible(visible) {
      isVisible = visible;
      if (visible && !animId) {
        lastFrameTs = 0;
        animId = requestAnimationFrame(loop);
      }
    },
    redraw() {
      if (isVisible) drawTimeSeries();
    },
  };
}