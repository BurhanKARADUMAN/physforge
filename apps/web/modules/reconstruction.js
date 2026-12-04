const $ = (id) => document.getElementById(id);

function colormapRgb(val, mode) {
  const v = Math.max(0, Math.min(1, val));
  if (mode === "gray") {
    const g = Math.round(v * 255);
    return [g, g, g];
  }
  // Bilimsel Inferno-benzeri yüksek kontrast renk haritası
  const r = Math.round(255 * Math.min(1, Math.pow(v, 0.65) * 1.15));
  const g = Math.round(255 * Math.max(0, Math.min(1, (v - 0.25) * 1.35)));
  const b = Math.round(255 * Math.max(0, Math.sin(v * Math.PI * 0.9) * (1 - 0.55 * v)));
  return [r, g, b];
}

function renderMatrixToCanvas(canvas, data, width, height, minV, maxV, cmap, sliceRow = null) {
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const ctx = canvas.getContext("2d");
  const img = ctx.createImageData(width, height);
  const span = Math.max(1e-9, maxV - minV);

  for (let i = 0; i < width * height; i++) {
    const norm = (data[i] - minV) / span;
    const [r, g, b] = colormapRgb(norm, cmap);
    const p = i * 4;
    img.data[p] = r;
    img.data[p + 1] = g;
    img.data[p + 2] = b;
    img.data[p + 3] = 255;
  }
  ctx.putImageData(img, 0, 0);

  if (sliceRow !== null && sliceRow >= 0 && sliceRow < height) {
    ctx.strokeStyle = "rgba(56, 189, 248, 0.85)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(0, sliceRow + 0.5);
    ctx.lineTo(width, sliceRow + 0.5);
    ctx.stroke();
  }
}

export function initReconstructionModule({ runReconstruction, runReconstructionAsync, prepCanvas, drawGrid, setStatus }) {
  const GRID = 64;
  let customPhantom = null;
  let externalSinogram = null;
  let lastOutput = null;
  let seed = 42;
  let painting = false;
  let paintErase = false;
  let isVisible = false;

  function photonCountFromSlider() {
    const exp = Number($("recPhotonExp").value); // 0 = gürültüsüz, 1.7..5.5 = 10^exp
    if (exp >= 5.5) return 0.0;
    return Math.pow(10, exp);
  }


  function parseSinogramCsv(text, filename) {
    const lines = text
      .split(/\r?\n/)
      .map((l) => l.trim())
      .filter((l) => l.length > 0 && !l.startsWith("#"));
    const rows = [];
    for (const line of lines) {
      const parts = line.split(/[,;\t\s]+/).filter(Boolean);
      const nums = parts.map(Number);
      if (nums.length >= 8 && nums.every((x) => Number.isFinite(x))) {
        rows.push(nums);
      }
    }
    if (rows.length < 4) {
      throw new Error("CSV en az 4 açı satırı ve her satırda en az 8 sayısal sütun içermelidir.");
    }
    const cols = rows[0].length;
    if (!rows.every((r) => r.length === cols)) {
      throw new Error("CSV dikdörtgen matris olmalıdır (tüm satırlar eşit sütun sayısında).");
    }
    const flat = new Float64Array(rows.length * cols);
    for (let r = 0; r < rows.length; r++) {
      for (let c = 0; c < cols; c++) {
        flat[r * cols + c] = rows[r][c];
      }
    }
    return { data: flat, numAngles: rows.length, numBins: cols, filename };
  }

  function updateExternalBanner() {
    const banner = $("recExtBanner");
    const info = $("recExtInfo");
    if (!banner || !info) return;
    if (externalSinogram) {
      info.textContent = `Harici CSV: ${externalSinogram.filename} (${externalSinogram.numAngles}×${externalSinogram.numBins})`;
      banner.classList.remove("hidden");
    } else {
      banner.classList.add("hidden");
    }
  }

  function updateReadouts() {
    $("outRecAngles").textContent = `${$("recAngles").value} açı`;
    $("outRecSpan").textContent = `${$("recSpan").value}°`;
    const p = photonCountFromSlider();
    $("outRecPhotons").textContent = p === 0 ? "İdeal (∞)" : `${Math.round(p).toLocaleString()} foton`;
    $("outRecIters").textContent = `${$("recIters").value} iter`;
    $("outRecRelax").textContent = Number($("recRelax").value).toFixed(2);
    $("outRecSlice").textContent = `Satır ${$("recSlice").value}`;
    $("recSartPanel").classList.toggle("hidden", $("recAlgo").value !== "sart");
  }

  function drawSliceProfile(out) {
    const { ctx, w, h } = prepCanvas($("recSliceCanvas"));
    const pad = { left: 46, right: 20, top: 14, bottom: 26 };
    const plotW = w - pad.left - pad.right;
    const plotH = h - pad.top - pad.bottom;

    const truth = out.slice_truth;
    const recon = out.slice_recon;
    const n = truth.length;
    let yMax = 1.05;
    for (let i = 0; i < n; i++) {
      if (truth[i] > yMax) yMax = truth[i];
      if (recon[i] > yMax) yMax = recon[i];
    }
    yMax *= 1.08;

    const xOf = (i) => pad.left + (i / (n - 1)) * plotW;
    const yOf = (v) => pad.top + plotH - (Math.max(0, v) / yMax) * plotH;

    drawGrid(ctx, pad, plotW, plotH, 6, 4);

    const trace = (arr, color, width, dash = []) => {
      ctx.save();
      ctx.setLineDash(dash);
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
      ctx.restore();
    };

    trace(truth, "#34d399", 2.0, [5, 3]);
    trace(recon, "#38bdf8", 2.0);

    ctx.fillStyle = "#8ea0b8";
    ctx.font = "11px ui-monospace, Consolas, monospace";
    ctx.textAlign = "right";
    for (let j = 0; j <= 4; j++) {
      const v = yMax * (1 - j / 4);
      ctx.fillText(v.toFixed(2), pad.left - 6, pad.top + (plotH * j) / 4 + 4);
    }
    ctx.textAlign = "center";
    for (let i = 0; i <= 6; i++) {
      const px = Math.round(((n - 1) * i) / 6);
      ctx.fillText(`x=${px}`, pad.left + (plotW * i) / 6, h - 8);
    }
  }

  async function runAndRender() {
    const sliceRow = Number($("recSlice").value);
    const cfg = {
      grid_size: GRID,
      preset: $("recPreset").value,
      custom_phantom: customPhantom ? Array.from(customPhantom) : null,
      custom_sinogram: externalSinogram ? Array.from(externalSinogram.data) : null,
      custom_sinogram_angles: externalSinogram ? externalSinogram.numAngles : null,
      custom_sinogram_bins: externalSinogram ? externalSinogram.numBins : null,
      num_angles: Number($("recAngles").value),
      max_angle_deg: Number($("recSpan").value),
      photon_count: photonCountFromSlider(),
      algorithm: $("recAlgo").value,
      sart_iterations: Number($("recIters").value),
      sart_relaxation: Number($("recRelax").value),
      slice_row: sliceRow,
      seed: BigInt(seed),
    };

    let elapsed = 0;
    if (runReconstructionAsync) {
      const res = await runReconstructionAsync(cfg);
      if (res.stale) return;
      lastOutput = res.result;
      elapsed = res.elapsedMs;
    } else {
      const t0 = performance.now();
      lastOutput = runReconstruction(cfg);
      elapsed = performance.now() - t0;
    }
    if (!customPhantom && !lastOutput.used_external_sinogram) {
      customPhantom = Float64Array.from(lastOutput.phantom);
    }

    const cmap = $("recColormap").value;
    renderMatrixToCanvas($("recPhantomCanvas"), lastOutput.phantom, GRID, GRID, 0.0, 1.0, cmap, sliceRow);

    const maxSino = Math.max(1e-6, ...lastOutput.sinogram);
    renderMatrixToCanvas(
      $("recSinoCanvas"),
      lastOutput.sinogram,
      lastOutput.num_bins,
      lastOutput.num_angles,
      0.0,
      maxSino,
      cmap,
      null
    );

    const maxRec = Math.max(1.0, ...lastOutput.recon);
    renderMatrixToCanvas($("recOutCanvas"), lastOutput.recon, GRID, GRID, 0.0, maxRec, cmap, sliceRow);

    drawSliceProfile(lastOutput);

    if (lastOutput.used_external_sinogram) {
      $("recMPsnr").textContent = "Harici CSV";
      $("recMRmse").textContent = `Artık RMSE: ${lastOutput.sinogram_residual_rmse.toFixed(4)}`;
      $("recMSsim").textContent = "— (Ref. yok)";
    } else {
      $("recMPsnr").textContent = `${lastOutput.psnr_db.toFixed(2)} dB`;
      $("recMRmse").textContent = `RMSE: ${lastOutput.rmse.toFixed(4)} · Sino: ${lastOutput.sinogram_residual_rmse.toFixed(3)}`;
      $("recMSsim").textContent = `${lastOutput.ssim.toFixed(3)}`;
    }
    $("recMSino").textContent = `Sinogram: ${lastOutput.num_angles}×${lastOutput.num_bins}`;

    const span = Number($("recSpan").value);
    $("recMScan").textContent = span < 175 ? `Eksik Açı (${span}°)` : "Tam Tarama (180°)";
    $("recMNoise").textContent =
      cfg.photon_count === 0 ? "Gürültüsüz (İdeal)" : `Poisson I₀=${Math.round(cfg.photon_count)}` + (lastOutput.zero_photon_bins > 0 ? ` · ${lastOutput.zero_photon_bins} sıfır-foton (Jeffreys)` : "");
    $("recMTime").textContent = `${elapsed.toFixed(1)} ms`;
    $("recMAlgo").textContent = $("recAlgo").selectedOptions[0].textContent;

    setStatus(`Ters Problem WASM · ${elapsed.toFixed(1)} ms`);
  }

  // Fantom tuvalinde fareyle canlı yoğunluk çizme / silme
  function paintAtEvent(e) {
    if (!customPhantom) return;
    const canvas = $("recPhantomCanvas");
    const rect = canvas.getBoundingClientRect();
    const gx = Math.floor(((e.clientX - rect.left) / rect.width) * GRID);
    const gy = Math.floor(((e.clientY - rect.top) / rect.height) * GRID);
    const brushR = Number($("recBrush").value);
    const val = paintErase ? 0.0 : 0.95;

    for (let dy = -brushR; dy <= brushR; dy++) {
      for (let dx = -brushR; dx <= brushR; dx++) {
        if (dx * dx + dy * dy <= brushR * brushR) {
          const x = gx + dx;
          const y = gy + dy;
          if (x >= 0 && x < GRID && y >= 0 && y < GRID) {
            customPhantom[y * GRID + x] = val;
          }
        }
      }
    }
    runAndRender();
  }

  const pCanvas = $("recPhantomCanvas");
  pCanvas.addEventListener("contextmenu", (e) => e.preventDefault());
  pCanvas.addEventListener("mousedown", (e) => {
    painting = true;
    paintErase = e.button === 2 || e.shiftKey;
    paintAtEvent(e);
  });
  window.addEventListener("mouseup", () => { painting = false; });
  pCanvas.addEventListener("mousemove", (e) => {
    if (painting) paintAtEvent(e);
  });

  $("recPreset").addEventListener("change", () => {
    externalSinogram = null;
    customPhantom = null;
    updateExternalBanner();
    runAndRender();
  });

  $("btnRecClearPhantom").addEventListener("click", () => {
    externalSinogram = null;
    customPhantom = new Float64Array(GRID * GRID);
    updateExternalBanner();
    runAndRender();
  });

  $("recSinoFile")?.addEventListener("change", async (e) => {
    const file = e.target.files?.[0];
    if (!file) return;
    try {
      const text = await file.text();
      externalSinogram = parseSinogramCsv(text, file.name);
      updateExternalBanner();
      setStatus(`Harici sinogram yüklendi: ${file.name} (${externalSinogram.numAngles}×${externalSinogram.numBins})`);
      await runAndRender();
    } catch (err) {
      setStatus(`Sinogram CSV hatası: ${err.message || err}`);
    } finally {
      e.target.value = "";
    }
  });

  $("btnRecClearSino")?.addEventListener("click", () => {
    externalSinogram = null;
    updateExternalBanner();
    runAndRender();
  });

  $("btnRecExportSino")?.addEventListener("click", () => {
    if (!lastOutput?.sinogram) return;
    const rows = [
      `# PhysForge Sinogram CSV (${lastOutput.num_angles} angles x ${lastOutput.num_bins} bins, span=${$("recSpan").value} deg)`
    ];
    for (let a = 0; a < lastOutput.num_angles; a++) {
      const start = a * lastOutput.num_bins;
      const slice = lastOutput.sinogram.slice(start, start + lastOutput.num_bins);
      rows.push(slice.map((v) => v.toFixed(6)).join(","));
    }
    const blob = new Blob([rows.join("\n") + "\n"], { type: "text/csv" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `physforge-sinogram-${lastOutput.num_angles}x${lastOutput.num_bins}.csv`;
    a.click();
    URL.revokeObjectURL(url);
  });

  $("btnRecReseed").addEventListener("click", () => {
    seed = Math.floor(Math.random() * 100000) + 1;
    runAndRender();
  });

  document.querySelectorAll("#view-reconstruction input, #view-reconstruction select").forEach((el) => {
    if (el.id === "recPreset" || el.id === "recSinoFile") return;
    el.addEventListener("input", () => {
      updateReadouts();
      if (isVisible) runAndRender();
    });
  });

  updateReadouts();

  return {
    setVisible(visible) {
      isVisible = visible;
      if (visible) runAndRender();
    },
    redraw() {
      if (isVisible && lastOutput) drawSliceProfile(lastOutput);
    },
  };
}