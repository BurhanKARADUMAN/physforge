const $ = (id) => document.getElementById(id);

const LATEX_PRESETS = {
  "bug-hunt": `% Fizik Ödev Türetmesi — Kasıtlı 3 Hata İçerir!
% 1) Mekanik enerji türetmesinde 1/2 katsayısı düşürülüyor
\\begin{align}
E &= \\frac{1}{2} m v^2 + m g x \\\\
  &= m (\\frac{1}{2} v^2 + g x) \\\\
  &= m (v^2 + 2 g x)
\\end{align}

% 2) Görelilikte c^2 yerine c unutulmuş (Boyut hatası)
E = m c

% 3) Trigonometrik fonksiyonda zaman t unutulmuş (Boyutsuz değil)
x = A_0 \\sin(\\omega)
`,
  "relativity-qm": `% Doğru Görelilik & Kuantum İlişkileri
E^2 = (p c)^2 + (m c^2)^2

\\lambda = \\frac{h}{p}

% @dim \\Delta f: Hz
% @dim T_k: K
V_{rms} = \\sqrt{4 k_B T_k R \\Delta f}
`,
  "oscillator": `% Harmonik Salınıcı & İşaret Hatası Testi
% @dim k_s: N/m
\\begin{align}
\\omega &= \\sqrt{\\frac{k_s}{m}} \\\\
T &= \\frac{2 \\pi}{\\omega}
\\end{align}

% Ters işaretli geçiş (x_1 - x_2 -> x_2 - x_1)
\\begin{align}
d &= x_1 - x_2 \\\\
  &= x_2 - x_1
\\end{align}

% Radyoaktif / RC Üstel Sönümleme
I_1 = I_0 e^{-t / \\tau}
`,
};

export function initLatexLinterModule({ lintLatexDocument, setStatus }) {
  let isVisible = false;
  let customDims = [{ symbol: "k_s", unit: "N/m" }];

  function renderCustomDims() {
    const list = $("lintCustomList");
    list.innerHTML = "";
    customDims.forEach((item, idx) => {
      const row = document.createElement("div");
      row.className = "lint-dim-row";

      const symEl = document.createElement("input");
      symEl.type = "text";
      symEl.value = item.symbol;
      symEl.placeholder = "sembol";
      symEl.addEventListener("input", () => {
        customDims[idx].symbol = symEl.value.trim();
        runLint();
      });

      const unitEl = document.createElement("input");
      unitEl.type = "text";
      unitEl.value = item.unit;
      unitEl.placeholder = "N/m, J/K...";
      unitEl.addEventListener("input", () => {
        customDims[idx].unit = unitEl.value.trim();
        runLint();
      });

      const delBtn = document.createElement("button");
      delBtn.className = "btn-del";
      delBtn.textContent = "×";
      delBtn.addEventListener("click", () => {
        customDims.splice(idx, 1);
        renderCustomDims();
        runLint();
      });

      row.append(symEl, unitEl, delBtn);
      list.appendChild(row);
    });
  }

  function runLint() {
    const t0 = performance.now();
    const res = lintLatexDocument({
      source: $("lintEditor").value,
      custom_dims: customDims.filter((d) => d.symbol && d.unit),
    });
    const elapsed = performance.now() - t0;

    $("lintMTotal").textContent = `${res.diagnostics.length} satır`;
    $("lintMTime").textContent = `Denetim: ${elapsed.toFixed(2)} ms`;
    $("lintMOk").textContent = `${res.ok_count}`;
    $("lintMErr").textContent = `${res.error_count}`;
    $("lintMWarn").textContent = `${res.warning_count}`;

    const container = $("lintResults");
    container.innerHTML = "";

    if (res.diagnostics.length === 0) {
      container.innerHTML = `<div class="lint-empty">Denetlenecek denklem satırı bulunamadı.</div>`;
    } else {
      for (const d of res.diagnostics) {
        const card = document.createElement("div");
        card.className = `lint-row lint-${d.status}`;

        const icon = d.status === "ok" ? "✓" : d.status === "warning" ? "!" : "✕";
        const dimBadge =
          d.lhs_dim && d.rhs_dim
            ? `<span class="dim-pill">Sol: [${d.lhs_dim}] · Sağ: [${d.rhs_dim}]</span>`
            : d.rhs_dim
              ? `<span class="dim-pill">[${d.rhs_dim}]</span>`
              : "";
        const algBadge = d.algebra_check
          ? `<span class="alg-pill">${d.algebra_check}</span>`
          : "";

        card.innerHTML = `
          <div class="lint-head">
            <span class="lint-badge ${d.status}">${icon} Satır ${d.line_number}</span>
            <code class="lint-code"></code>
            <div class="lint-pills">${dimBadge}${algBadge}</div>
          </div>
          <div class="lint-msg"></div>
        `;
        card.querySelector(".lint-code").textContent = d.raw_line;
        card.querySelector(".lint-msg").textContent = d.message;
        container.appendChild(card);
      }
    }

    setStatus(`LaTeX Linter WASM · ${elapsed.toFixed(1)} ms (${res.error_count} hata)`);
  }

  $("lintEditor").value = LATEX_PRESETS["bug-hunt"];
  renderCustomDims();

  $("lintPreset").addEventListener("change", () => {
    $("lintEditor").value = LATEX_PRESETS[$("lintPreset").value];
    runLint();
  });

  $("lintEditor").addEventListener("input", runLint);

  $("btnLintAddDim").addEventListener("click", () => {
    customDims.push({ symbol: "alpha_0", unit: "m/s^2" });
    renderCustomDims();
    runLint();
  });

  return {
    setVisible(visible) {
      isVisible = visible;
      if (visible) runLint();
    },
  };
}