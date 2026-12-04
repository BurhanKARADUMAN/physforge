const TR_TO_EN = {
  // Topbar tabs
  "5. Sinyal Zinciri Labı": "5. Signal Chain Lab",
  "6. Hata Bütçesi": "6. Error Budget",
  "3. Canlı WebSerial DAQ": "3. Live WebSerial DAQ",
  "1. Optik Okuyucu": "1. Optical Reader",
  "4. Ters Problem": "4. Inverse Problem",
  "2. LaTeX Linter": "2. LaTeX Linter",

  // Module 5: Signal Chain
  "Dedektör & Kaynak": "Detector & Source",
  "Sensör Tipi": "Sensor Type",
  "Hızlı Sintilatör + PMT": "Fast Scintillator + PMT",
  "SiPM (Crosstalk + Afterpulse + DCR)": "SiPM (Crosstalk + Afterpulse + DCR)",
  "Gerçek Çift Hızı": "True Coincidence Pair Rate",
  "Arka Plan (Singles/Kanal)": "Background (Singles/Channel)",
  "Uçuş Süresi Farkı (Δt₀)": "Time-of-Flight Offset (Δt₀)",
  "Genlik Dağılımı (σ/μ)": "Amplitude Spread (σ/μ)",
  "SiPM Crosstalk (p_xt)": "SiPM Crosstalk (p_xt)",
  "SiPM Afterpulse (p_ap)": "SiPM Afterpulse (p_ap)",
  "Analog Ön-Uç (TIA) & ADC": "Analog Front-End (TIA) & ADC",
  "TIA Direnci (R_f)": "TIA Feedback Resistance (R_f)",
  "Bant Genişliği (-3 dB)": "Analog Bandwidth (-3 dB)",
  "ADC Çözünürlüğü": "ADC Resolution",
  "Diskriminatör & Eşzamanlılık": "Discriminator & Coincidence",
  "CFD Aktif": "CFD Enabled",
  "(Time-walk iptali)": "(Time-walk cancellation)",
  "Osiloskopta CFD sinyalini çiz": "Overlay CFD trace on scope",
  "Tetikleme / Arm Eşiği": "Trigger / Arm Threshold",
  "CFD Kesri (f)": "CFD Fraction (f)",
  "CFD Gecikmesi (t_d)": "CFD Delay (t_d)",
  "Ölü Zaman (τ_dead)": "Dead Time (τ_dead)",
  "Eşzamanlılık Penceresi (±τ_w)": "Coincidence Window (±τ_w)",
  "Sonraki Eşzamanlılık": "Next Coincidence",
  "Yeni Tohum (Seed)": "New Seed",
  "Analitik Gürültü (RMS)": "Analytical Noise (RMS)",
  "Eşzamanlılık (Ölçülen / Tesadüfi)": "Coincidences (Measured / Accidental)",
  "Zamanlama Çözünürlüğü (Δt)": "Timing Resolution (Δt)",
  "Verimlilik & Pile-up": "Efficiency & Pile-up",
  "Canlı Dijital Osiloskop (1 GS/s)": "Live Digital Oscilloscope (1 GS/s)",
  "Eşik": "Threshold",
  "Eşzamanlılık Δt Histogramı": "Coincidence Δt Histogram",
  "t₂ − t₁ zaman farkı dağılımı ve tesadüfi zemin": "t₂ − t₁ timing distribution and accidental floor",
  "Knoll Ölü Zaman Eğrisi": "Knoll Dead-Time Curve",
  "Paralize edilemeyen vs. paralize edilebilir rollover": "Non-paralyzable vs. paralyzable rollover",
  "Mevcut Nokta": "Operating Point",

  // Module 6: Uncertainty Graph
  "Hazır Deney Senaryosu": "Experiment Preset",
  "Beer-Lambert Soğurma (Korelasyonlu I / I₀)": "Beer-Lambert Attenuation (Correlated I / I₀)",
  "RC + Johnson-Nyquist (kT/C İptal Soy Ağacı)": "RC + Johnson-Nyquist (kT/C Cancellation DAG)",
  "Basit Sarkaç ile Yerçekimi (g = 4π²L/T²)": "Simple Pendulum Gravity (g = 4π²L/T²)",
  "Doğrusal Olmayan Kırılım (1 / (x − y))": "Nonlinear Breakdown (1 / (x − y))",
  "Giriş Ölçümleri": "Input Measurements",
  "+ Ekle": "+ Add",
  "Ad": "Name",
  "Değer": "Value",
  "Birim": "Unit",
  "Korelasyonlar (ρ ∈ [-1, 1])": "Correlations (ρ ∈ [-1, 1])",
  "+ Çift": "+ Pair",
  "Deney Formülleri (Soy Ağacı)": "Experiment Formulas (Lineage)",
  "Sabitler: pi, e, c, h, hbar, k_B, e_charge, eps0, mu0, G · Fonksiyonlar: sqrt, ln, log10, exp, sin, cos, tan, abs":
    "Constants: pi, e, c, h, hbar, k_B, e_charge, eps0, mu0, G · Functions: sqrt, ln, log10, exp, sin, cos, tan, abs",
  "Monte Carlo Örnek": "Monte Carlo Samples",
  "Hesapla": "Evaluate",
  "LaTeX Tablo Kopyala": "Copy LaTeX Table",
  "JSON Manifest İndir": "Download JSON Manifest",
  "Analitik Sonuç (SI)": "Analytical Result (SI)",
  "Monte Carlo (Medyan · 68% CI)": "Monte Carlo (Median · 68% CI)",
  "Baskın Hata Kaynağı": "Dominant Error Source",
  "Korelasyon & Doğrusallık": "Correlation & Linearity",
  "Deney Soy Ağacı (Uncertainty DAG)": "Experiment Lineage (Uncertainty DAG)",
  "Giriş düğüm çerçeveleri hata katkısına göre renklenir · kesikli çizgiler korelasyon (ρ)":
    "Input borders reflect variance share · dashed arcs show correlation (ρ)",
  "Ölçüm": "Input",
  "Türetilmiş Adım": "Derived Step",
  "Hedef Çıktı": "Target Output",
  "Korelasyon ρ": "Correlation ρ",
  "Hata Bütçesi Röntgeni (Varyans Payı %)": "Error Budget X-Ray (Variance Share %)",
  "Pozitif katkı (mavi/kehribar) vs. negatif hata iptali (yeşil)":
    "Positive contribution (blue/amber) vs. negative error cancellation (green)",
  "Monte Carlo vs. Analitik Gauss Dağılımı": "Monte Carlo vs. Analytical Gaussian",
  "Doğrusal olmayan bozulma ve asimetri kontrolü": "Nonlinearity & skewness verification",
  "Analitik Gauss": "Analytical Gaussian",
  "Yayına Hazır LaTeX Hata Bütçesi Tablosu": "Publication-Ready LaTeX Uncertainty Table",
  "Doğrudan lab raporuna veya makaleye yapıştırılabilir": "Ready to paste directly into lab reports or papers",

  // Module 3: WebSerial DAQ
  "Veri Kaynağı": "Data Source",
  "Kaynak Modu": "Source Mode",
  "Sanal STM32 / Demo Akışı": "Virtual STM32 / Demo Stream",
  "Gerçek USB / WebSerial (UART)": "Real USB / WebSerial (UART)",
  "Örnekleme Hızı (f_s)": "Sample Rate (f_s)",
  "Sanal Sinyal Profili": "Virtual Signal Profile",
  "135 Hz Sinyal + 50 Hz Şebeke Gürültüsü": "135 Hz Signal + 50 Hz Mains Hum",
  "Çift Kanal Eşzamanlı Darbe Treni": "Dual-Channel Coincident Pulse Train",
  "Frekans Taraması (20–320 Hz Chirp)": "Frequency Sweep (20–320 Hz Chirp)",
  "Ch2 Gecikmesi (Δt)": "Ch2 Delay (Δt)",
  "Beyaz Gürültü (σ)": "White Noise (σ)",
  "Baud Hızı": "Baud Rate",
  "USB / Seri Porta Bağlan": "Connect USB / Serial Port",
  "Bağlı değil": "Disconnected",
  "Canlı DSP Filtre Zinciri": "Live DSP Filter Chain",
  "Notch Filtre": "Notch Filter",
  "(Şebeke gürültüsü iptali)": "(Mains hum rejection)",
  "Ana Biquad Filtre": "Main Biquad Filter",
  "Yok (Bypass)": "None (Bypass)",
  "Alçak Geçiren (Low-Pass)": "Low-Pass",
  "Yüksek Geçiren (High-Pass)": "High-Pass",
  "Bant Geçiren (Band-Pass)": "Band-Pass",
  "Kesim / Merkez Frekansı": "Cutoff / Center Frequency",
  "FFT Pencereleme": "FFT Window",
  "Ham sinyali arkada silik göster": "Overlay raw signal in background",
  "Tepe Yakalama & Eşzamanlılık": "Peak Detection & Coincidence",
  "Tepe Eşiği": "Peak Threshold",
  "Min Tepe Mesafesi": "Min Peak Distance",
  "Eşzamanlılık Penceresi": "Coincidence Window",
  "Duraklat": "Pause",
  "Devam Et": "Resume",
  "CSV Kaydı Başlat": "Start CSV Logging",
  "Kaydı Durdur & CSV İndir": "Stop & Download CSV",
  "DSP Şeması İndir": "Export DSP JSON",
  "Şema Yükle": "Import JSON",
  "Baskın Frekans (Ch1 FFT)": "Dominant Frequency (Ch1 FFT)",
  "Ch1 AC RMS & Vpp": "Ch1 AC RMS & Vpp",
  "Yakalanan Tepeler (Ch1/Ch2)": "Detected Peaks (Ch1/Ch2)",
  "Çapraz Korelasyon Gecikmesi": "Cross-Correlation Delay",
  "Canlı 2-Kanal Zaman Domaini Akışı (1024-Örnek Ring Buffer)": "Live 2-Channel Time-Domain Stream (1024-Sample Ring Buffer)",
  "WebSerial / Sanal STM32 → Rust WASM Biquad Filtre → Tepe Dedektörü": "WebSerial / Virtual STM32 → Rust WASM Biquad → Peak Detector",
  "Ch1 Filtreli": "Ch1 Filtered",
  "Ch2 Filtreli": "Ch2 Filtered",
  "Ch1 Tepeler": "Ch1 Peaks",
  "Canlı FFT Spektrumu (dB)": "Live FFT Spectrum (dB)",
  "Radix-2 FFT + koherent pencere kazancı düzeltmesi": "Radix-2 FFT + coherent window gain correction",
  "Çapraz Korelasyon R₁₂(Δt)": "Cross-Correlation R₁₂(Δt)",
  "Ch2'nin Ch1'e göre anlık zaman gecikmesi kestirimi": "Real-time lag estimation of Ch2 relative to Ch1",
  "Tepe Gecikme": "Peak Lag",

  // Module 1: Optical Reader
  "Görüntü Kaynağı & Cihaz Tipi": "Image Source & Instrument Type",
  "Kaynak": "Source",
  "Sanal Eski Lab Cihazı (Gerçek Piksel OCR)": "Virtual Legacy Instrument (Real Pixel OCR)",
  "Canlı Web Kamerası (WebRTC)": "Live Webcam (WebRTC)",
  "Kamerayı Başlat": "Start Camera",
  "Kamerayı Kapat": "Stop Camera",
  "Cihaz ekranını mavi ROI çerçevesinin içine hizalayın.": "Align the display inside the blue ROI frame.",
  "Okuma Modu": "Decoder Mode",
  "7-Segment Dijital Ekran (Multimetre / Vakum)": "7-Segment Digital Display (DMM / Vacuum)",
  "Analog İbreli Gösterge (Manometre / Ampermetre)": "Analog Needle Gauge (Pressure / Ammeter)",
  "Ölçüm Birimi": "Measurement Unit",
  "Sanal Kamera Gürültüsü / Titreşim": "Virtual Camera Noise / Jitter",
  "7-Segment ROI Kalibrasyonu": "7-Segment ROI Calibration",
  "Ekran Polaritesi": "Display Polarity",
  "Koyu Zemin / Parlak LED-VFD": "Dark Background / Bright LED-VFD",
  "Açık Zemin / Koyu LCD": "Light Background / Dark LCD",
  "Basamak Sayısı": "Digit Count",
  "Ondalık Basamak (Çözünürlük)": "Decimal Places (Resolution)",
  "ROI Genişlik": "ROI Width",
  "ROI Yükseklik": "ROI Height",
  "Analog Kadran Skalası (135°–405°)": "Analog Dial Scale (135°–405°)",
  "Skala Min": "Scale Min",
  "Skala Max": "Scale Max",
  "Grafiği Temizle": "Clear Plot",
  "Son Ölçümü 6. Hata Bütçesi'ne Aktar →": "Send Reading to 6. Error Budget →",
  "Canlı Optik Okuma": "Live Optical Reading",
  "Birleşik Belirsizlik (±1σ)": "Combined Uncertainty (±1σ)",
  "Çözümleme Güveni": "Decoder Confidence",
  "Algoritma & Gecikme": "Algorithm & Latency",
  "Canlı Kamera / Cihaz ROI Görünümü": "Live Camera / Instrument ROI View",
  "Ham RGBA pikselleri doğrudan Rust WASM optik çözücüye aktarılır": "Raw RGBA pixels are decoded directly by Rust WASM",
  "Zaman Damgalı Ölçüm & ±1σ Belirsizlik Bandı": "Timestamped Readings & ±1σ Uncertainty Band",
  "Çözünürlük (Tip-B) + Görsel Titreşim (Tip-A) birleşik hata zarfı": "Resolution (Type-B) + Drift-Free Jitter (Type-A) envelope",
  "Okuma ± 1σ": "Reading ± 1σ",

  // Module 4: Reconstruction
  "2B Nesne (Fantom) & Çizim": "2D Object (Phantom) & Painting",
  "Hazır Fantom": "Phantom Preset",
  "Shepp-Logan (Medikal BT)": "Shepp-Logan (Medical CT)",
  "Yüksek-Z Zırhlı Kasa (Müon / Endüstriyel BT)": "High-Z Shielded Cask (Muon / Industrial CT)",
  "Çözünürlük & Artefakt Test Izgarası": "Resolution & Artifact Test Grid",
  "Renk Haritası": "Colormap",
  "Inferno (Yüksek Kontrast)": "Inferno (High Contrast)",
  "Gri Ton (Klasik BT)": "Grayscale (Classic CT)",
  "Fırça Yarıçapı (Sol tık: çiz · Sağ tık: sil)": "Brush Radius (Left: draw · Right: erase)",
  "Fantomu Temizle (Serbest Çiz)": "Clear Phantom (Freehand Draw)",
  "Dedektör & Tarama Geometrisi": "Detector & Scan Geometry",
  "Projeksiyon Açısı Sayısı (N_θ)": "Number of Projection Angles (N_θ)",
  "Açısal Kapsama (Eksik Açı Testi)": "Angular Span (Limited-Angle Test)",
  "Foton Akısı (Poisson Dozu I₀)": "Photon Flux (Poisson Dose I₀)",
  "Geri-Çatım (Rekonstrüksiyon) Algoritması": "Reconstruction Algorithm",
  "Algoritma": "Algorithm",
  "FBP — Shepp-Logan Filtresi": "FBP — Shepp-Logan Filter",
  "FBP — Ram-Lak (Keskin Rampa)": "FBP — Ram-Lak (Sharp Ramp)",
  "İteratif SART (Cebirsel, μ ≥ 0)": "Iterative SART (Algebraic, μ ≥ 0)",
  "Filtresiz Geri-Projeksiyon (BP)": "Unfiltered Back-Projection (BP)",
  "SART İterasyon Sayısı": "SART Iterations",
  "Gevşetme Katsayısı (λ)": "Relaxation Factor (λ)",
  "1B Kesit Satırı (y)": "1D Profile Row (y)",
  "Yeni Poisson Gürültü Örneği": "New Poisson Noise Realization",
  "PSNR & Hata (RMSE)": "PSNR & Error (RMSE)",
  "Yapısal Benzerlik (SSIM)": "Structural Similarity (SSIM)",
  "Tarama Rejimi": "Scan Regime",
  "Çözüm Süresi (WASM)": "Solve Time (WASM)",
  "1. Gerçek Nesne (Fantom)": "1. Ground-Truth Phantom",
  "Üzerine sol tıkla çiz / sağ tıkla sil": "Left-click to paint / Right-click to erase",
  "2. Dedektör Sinogramı p(θ, s)": "2. Detector Sinogram p(θ, s)",
  "Yatay: dedektör · Dikey: projeksiyon açısı θ": "Horizontal: detector bin · Vertical: angle θ",
  "3. Geri-Çatım (Rekonstrüksiyon)": "3. Reconstruction",
  "Ters problem çözümü · mavi çizgi 1B kesit": "Inverse problem output · cyan line = 1D profile",
  "1B Kesit Yoğunluk Profili (Gerçek vs. Rekonstrüksiyon)": "1D Attenuation Profile (Truth vs. Reconstruction)",
  "Seçilen yatay satırda soğurma katsayısı μ(x) doğruluğu": "Linear attenuation μ(x) accuracy along selected row",
  "Gerçek Fantom": "Ground Truth",
  "Geri-Çatım": "Reconstruction",

  // Module 2: LaTeX Linter
  "Hazır Türetme Örneği": "Derivation Preset",
  "Hata Avı (Katsayı + Boyut + Aşkın Argüman)": "Bug Hunt (Factor + Dimension + Transcendental Arg)",
  "Görelilik, De Broglie & Johnson-Nyquist (Temiz)": "Relativity, De Broglie & Johnson-Nyquist (Clean)",
  "Harmonik Salınıcı & İşaret Terslenmesi": "Harmonic Oscillator & Sign Flip Test",
  "Özel Sembol Boyutları": "Custom Symbol Dimensions",
  "+ Sembol": "+ Symbol",
  "Yerleşik Sabitler & Semboller": "Built-in Constants & Symbols",
  "Denetlenen Satır": "Checked Lines",
  "Doğrulanan (Temiz)": "Verified (Clean)",
  "Boyut + Cebir tutarlı": "Dimension + Algebra consistent",
  "Yakalanan Hata": "Errors Caught",
  "Boyut veya cebir kırılması": "Dimension or algebra violation",
  "Uyarı": "Warnings",
  "Bağlam / tanım kümesi": "Context / domain notice",
  "Canlı Fizik LaTeX Editörü": "Live Physics LaTeX Editor",
  "Yazdıkça her tuşta boyut analizi + 16 noktalı rastgele sayısal denklik testi çalışır":
    "Real-time dimensional analysis + 16-point randomized numerical equivalence check",
  "Satır Bazlı Tanı Raporu": "Line-by-Line Diagnostic Report",
  "SI boyut vektörleri ve adım adım cebirsel geçiş teşhisi": "SI dimension vectors and step-by-step algebraic verification",
  "MC Hedef Olay Sayısı": "MC Target Events",
  "SiPM Mikrohücre (N_cells)": "SiPM Microcells (N_cells)",
  "Dağılım": "Dist.",
  "Doğrusal olmayan kalibrasyon noktaları": "Nonlinear tick calibration points",
  "Açı:Değer (örn. 135:1, 270:10, 405:100)": "Angle:Value (e.g. 135:1, 270:10, 405:100)",
  "Δt & Hızı 6. Hata Bütçesi'ne Aktar →": "Send Δt & Rate to 6. Error Budget →",
  "Ch1/Ch2 Dalga Formunu 3. DAQ'ta İncele →": "Inspect Ch1/Ch2 Waveforms in 3. DAQ →",
  "DAQ Ölçümünü 6. Hata Bütçesi'ne Aktar →": "Send DAQ Measurement to 6. Error Budget →",
  "Canlı Akışı 3. DAQ DSP'ye Gönder →": "Stream Live to 3. DAQ DSP →",
  "1. Optik Okuyucu Canlı Akışı": "1. Optical Reader Live Stream",
  "5. Sinyal Zinciri Dalga Formu": "5. Signal Chain Waveform",
  "Canlı MCA Spektrumu (Darbe Yüksekliği & Gauss Pik Uyumu)": "Live MCA Spectrum (Pulse Height & Gaussian Peak Fit)",
  "MCA Sayım": "MCA Counts",
  "Gauss Uyumu": "Gaussian Fit",
  "Harici Sinogram (CSV)": "External Sinogram (CSV)",
  "Sinogram CSV Yükle": "Load Sinogram CSV",
  "Sinogram CSV İndir": "Export Sinogram CSV",
  "Fantom Moduna Dön": "Return to Phantom Mode",
};

const originalTextMap = new WeakMap();
const SKIP_TAGS = new Set(["SCRIPT", "STYLE", "TEXTAREA", "PRE", "CODE", "OUTPUT"]);

let currentLang = localStorage.getItem("physforge.lang") || "tr";

function applyLanguageToDom(lang) {
  document.documentElement.lang = lang;
  document.title =
    lang === "en"
      ? "PhysForge — Open-Source Physics Laboratory Workbench"
      : "PhysForge — Açık Kaynak Fizik Çalışma Tezgâhı";

  const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
  let node;
  while ((node = walker.nextNode())) {
    const parent = node.parentElement;
    if (!parent || SKIP_TAGS.has(parent.tagName) || parent.id === "statusText" || parent.id === "authorSignature") {
      continue;
    }
    const raw = node.nodeValue;
    if (!raw || !raw.trim()) continue;

    if (!originalTextMap.has(node)) {
      originalTextMap.set(node, raw);
    }
    const orig = originalTextMap.get(node);
    const trimmed = orig.trim();

    if (lang === "en") {
      const translated = TR_TO_EN[trimmed];
      if (translated) {
        const leading = orig.match(/^\s*/)[0];
        const trailing = orig.match(/\s*$/)[0];
        node.nodeValue = `${leading}${translated}${trailing}`;
      }
    } else {
      node.nodeValue = orig;
    }
  }
}

export function getLang() {
  return currentLang;
}

export function t(trText, enText) {
  return currentLang === "en" ? enText : trText;
}

export function initI18n(buttonEl, onChange) {
  const syncButton = () => {
    buttonEl.textContent = currentLang === "tr" ? "TR / EN" : "EN / TR";
    buttonEl.title = currentLang === "tr" ? "Switch to English" : "Türkçe'ye geç";
  };

  applyLanguageToDom(currentLang);
  syncButton();

  buttonEl.addEventListener("click", () => {
    currentLang = currentLang === "tr" ? "en" : "tr";
    localStorage.setItem("physforge.lang", currentLang);
    applyLanguageToDom(currentLang);
    syncButton();
    if (onChange) onChange(currentLang);
  });
}