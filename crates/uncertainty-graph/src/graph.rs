use crate::rng::Rng;
use crate::units::parse_unit;
use phys_core::Dimension;
use std::collections::HashMap;

#[derive(Debug, Clone)]
pub struct InputVar {
    pub name: String,
    /// SI birimindeki değer
    pub value_si: f64,
    /// SI birimindeki 1-sigma standart belirsizlik
    pub uncertainty_si: f64,
    /// Kullanıcının girdiği birim etiketi
    pub unit: String,
    /// Birimden SI'ya dönüşüm çarpanı
    pub unit_scale: f64,
    pub dimension: Dimension,
    pub node_id: usize,
}

#[derive(Debug, Clone)]
pub struct CorrelationPair {
    pub var_a: String,
    pub var_b: String,
    pub rho: f64,
}

#[derive(Debug, Clone)]
pub enum Op {
    Input(usize),
    Const(f64),
    Add(usize, usize),
    Sub(usize, usize),
    Mul(usize, usize),
    Div(usize, usize),
    Neg(usize),
    PowConst(usize, f64),
    Pow(usize, usize),
    Sqrt(usize),
    Ln(usize),
    Log10(usize),
    Exp(usize),
    Sin(usize),
    Cos(usize),
    Tan(usize),
    Abs(usize),
}

#[derive(Debug, Clone)]
pub struct Node {
    pub op: Op,
    pub dimension: Dimension,
    pub label: Option<String>,
}

#[derive(Debug, Clone)]
pub struct DerivedStep {
    pub name: String,
    pub expression: String,
    pub node_id: usize,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DirectBudgetItem {
    pub name: String,
    pub value_si: f64,
    pub uncertainty_si: f64,
    pub sensitivity: f64,
    pub sigma_component: f64,
    pub variance_contribution: f64,
    pub share_pct: f64,
    /// Bu değişkenin belirsizliği yarıya indirilirse toplam σ_f yüzde kaç azalır?
    pub halving_reduction_pct: f64,
}

#[derive(Debug, Clone)]
pub struct CovarianceBudgetItem {
    pub var_a: String,
    pub var_b: String,
    pub rho: f64,
    pub covariance_term: f64,
    pub share_pct: f64,
}

#[derive(Debug, Clone)]
pub struct MonteCarloResult {
    pub samples: usize,
    pub valid_samples: usize,
    pub mean: f64,
    pub std_dev: f64,
    pub p025: f64,
    pub p16: f64,
    pub median: f64,
    pub p84: f64,
    pub p975: f64,
    pub skewness: f64,
    pub hist_centers: Vec<f64>,
    pub hist_density: Vec<f64>,
}

#[derive(Debug, Clone)]
pub struct StepEvaluation {
    pub name: String,
    pub expression: String,
    pub value_si: f64,
    pub uncertainty_si: f64,
    pub dimension: Dimension,
    pub depends_on: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct GraphEvaluation {
    pub target_name: String,
    pub value_si: f64,
    pub analytic_sigma_si: f64,
    pub uncorrelated_sigma_si: f64,
    pub dimension: Dimension,
    pub direct_budget: Vec<DirectBudgetItem>,
    pub covariance_budget: Vec<CovarianceBudgetItem>,
    pub steps: Vec<StepEvaluation>,
    pub monte_carlo: MonteCarloResult,
    pub nonlinearity_ratio_pct: f64,
    pub latex_table: String,
}

#[derive(Debug, Default)]
pub struct UncertaintyGraph {
    pub inputs: Vec<InputVar>,
    pub input_map: HashMap<String, usize>,
    pub nodes: Vec<Node>,
    pub derived_map: HashMap<String, usize>,
    pub steps: Vec<DerivedStep>,
    pub correlations: Vec<CorrelationPair>,
}

impl UncertaintyGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_input(
        &mut self,
        name: &str,
        value: f64,
        uncertainty: f64,
        unit: &str,
    ) -> Result<usize, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("Değişken adı boş olamaz".to_string());
        }
        if !value.is_finite() || !uncertainty.is_finite() {
            return Err(format!("'{}' sonlu sayılar içermelidir", trimmed));
        }
        if uncertainty < 0.0 {
            return Err(format!("'{}' için belirsizlik negatif olamaz", trimmed));
        }
        if self.input_map.contains_key(trimmed) {
            return Err(format!("'{}' değişkeni birden fazla tanımlanmış", trimmed));
        }

        let (scale, dimension) = parse_unit(unit)?;
        let input_idx = self.inputs.len();
        let node_id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Input(input_idx),
            dimension,
            label: Some(trimmed.to_string()),
        });
        self.inputs.push(InputVar {
            name: trimmed.to_string(),
            value_si: value * scale,
            uncertainty_si: uncertainty * scale,
            unit: unit.trim().to_string(),
            unit_scale: scale,
            dimension,
            node_id,
        });
        self.input_map.insert(trimmed.to_string(), input_idx);
        Ok(node_id)
    }

    pub fn add_correlation(&mut self, var_a: &str, var_b: &str, rho: f64) -> Result<(), String> {
        let a = var_a.trim();
        let b = var_b.trim();
        if a == b {
            return Err("Bir değişken kendisiyle korelasyon çifti oluşturamaz".to_string());
        }
        if !self.input_map.contains_key(a) {
            return Err(format!("Korelasyonda bilinmeyen değişken: '{}'", a));
        }
        if !self.input_map.contains_key(b) {
            return Err(format!("Korelasyonda bilinmeyen değişken: '{}'", b));
        }
        if !rho.is_finite() || !(-1.0..=1.0).contains(&rho) {
            return Err(format!("Korelasyon katsayısı ρ ∈ [-1, 1] olmalıdır (gelen: {})", rho));
        }
        self.correlations.push(CorrelationPair {
            var_a: a.to_string(),
            var_b: b.to_string(),
            rho,
        });
        Ok(())
    }

    pub fn add_const(&mut self, value: f64, dimension: Dimension) -> usize {
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Const(value),
            dimension,
            label: None,
        });
        id
    }

    pub fn add_add(&mut self, a: usize, b: usize) -> Result<usize, String> {
        let da = self.nodes[a].dimension;
        let db = self.nodes[b].dimension;
        if da != db {
            return Err(format!("Toplama boyut uyuşmazlığı: [{}] + [{}]", da, db));
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Add(a, b),
            dimension: da,
            label: None,
        });
        Ok(id)
    }

    pub fn add_sub(&mut self, a: usize, b: usize) -> Result<usize, String> {
        let da = self.nodes[a].dimension;
        let db = self.nodes[b].dimension;
        if da != db {
            return Err(format!("Çıkarma boyut uyuşmazlığı: [{}] - [{}]", da, db));
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Sub(a, b),
            dimension: da,
            label: None,
        });
        Ok(id)
    }

    pub fn add_mul(&mut self, a: usize, b: usize) -> usize {
        let dim = self.nodes[a].dimension * self.nodes[b].dimension;
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Mul(a, b),
            dimension: dim,
            label: None,
        });
        id
    }

    pub fn add_div(&mut self, a: usize, b: usize) -> usize {
        let dim = self.nodes[a].dimension / self.nodes[b].dimension;
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Div(a, b),
            dimension: dim,
            label: None,
        });
        id
    }

    pub fn add_neg(&mut self, a: usize) -> usize {
        let dim = self.nodes[a].dimension;
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Neg(a),
            dimension: dim,
            label: None,
        });
        id
    }

    pub fn add_pow(&mut self, base: usize, exp: usize) -> Result<usize, String> {
        let exp_dim = self.nodes[exp].dimension;
        if !exp_dim.is_dimensionless() {
            return Err(format!("Üs boyutsuz olmalıdır, gelen: [{}]", exp_dim));
        }

        // Sabit üs durumunu yakala: x^2, x^-2, x^0.5
        let const_exp = match self.nodes[exp].op {
            Op::Const(v) => Some(v),
            Op::Neg(inner) => match self.nodes[inner].op {
                Op::Const(v) => Some(-v),
                _ => None,
            },
            _ => None,
        };

        let base_dim = self.nodes[base].dimension;
        if let Some(p) = const_exp {
            let out_dim = if (p - p.round()).abs() < 1e-12 && p.abs() <= 10.0 {
                base_dim.powi(p.round() as i8)
            } else if (p - 0.5).abs() < 1e-12 {
                base_dim
                    .sqrt()
                    .map_err(|e| format!("Üs 0.5 boyut hatası: {}", e))?
            } else if (p + 0.5).abs() < 1e-12 {
                let half = base_dim
                    .sqrt()
                    .map_err(|e| format!("Üs -0.5 boyut hatası: {}", e))?;
                Dimension::DIMENSIONLESS / half
            } else if base_dim.is_dimensionless() {
                Dimension::DIMENSIONLESS
            } else {
                return Err(format!(
                    "[{}] boyutlu niceliğin kesirli üssü (^{}) desteklenmiyor",
                    base_dim, p
                ));
            };

            let id = self.nodes.len();
            self.nodes.push(Node {
                op: Op::PowConst(base, p),
                dimension: out_dim,
                label: None,
            });
            return Ok(id);
        }

        if !base_dim.is_dimensionless() {
            return Err(format!(
                "Değişken üssün tabanı boyutsuz olmalıdır, gelen: [{}]",
                base_dim
            ));
        }
        let id = self.nodes.len();
        self.nodes.push(Node {
            op: Op::Pow(base, exp),
            dimension: Dimension::DIMENSIONLESS,
            label: None,
        });
        Ok(id)
    }

    pub fn add_unary_fn(&mut self, fn_name: &str, arg: usize) -> Result<usize, String> {
        let arg_dim = self.nodes[arg].dimension;
        let (op, dim) = match fn_name {
            "sqrt" => {
                let d = arg_dim
                    .sqrt()
                    .map_err(|e| format!("sqrt boyut hatası: {}", e))?;
                (Op::Sqrt(arg), d)
            }
            "abs" => (Op::Abs(arg), arg_dim),
            "ln" | "log10" | "exp" | "sin" | "cos" | "tan" => {
                if !arg_dim.is_dimensionless() {
                    return Err(format!(
                        "'{}' fonksiyonu boyutsuz argüman gerektirir, gelen: [{}]",
                        fn_name, arg_dim
                    ));
                }
                let op = match fn_name {
                    "ln" => Op::Ln(arg),
                    "log10" => Op::Log10(arg),
                    "exp" => Op::Exp(arg),
                    "sin" => Op::Sin(arg),
                    "cos" => Op::Cos(arg),
                    "tan" => Op::Tan(arg),
                    _ => unreachable!(),
                };
                (op, Dimension::DIMENSIONLESS)
            }
            other => return Err(format!("Bilinmeyen fonksiyon: '{}'", other)),
        };

        let id = self.nodes.len();
        self.nodes.push(Node {
            op,
            dimension: dim,
            label: None,
        });
        Ok(id)
    }

    /// Forward değerlendirme (herhangi bir giriş vektörü için).
    fn eval_forward(&self, input_vals: &[f64], buf: &mut [f64]) -> bool {
        for (i, node) in self.nodes.iter().enumerate() {
            let v = match node.op {
                Op::Input(idx) => input_vals[idx],
                Op::Const(c) => c,
                Op::Add(a, b) => buf[a] + buf[b],
                Op::Sub(a, b) => buf[a] - buf[b],
                Op::Mul(a, b) => buf[a] * buf[b],
                Op::Div(a, b) => {
                    if buf[b] == 0.0 {
                        return false;
                    }
                    buf[a] / buf[b]
                }
                Op::Neg(a) => -buf[a],
                Op::PowConst(a, p) => {
                    if (p - p.round()).abs() < 1e-12 {
                        buf[a].powi(p.round() as i32)
                    } else {
                        buf[a].powf(p)
                    }
                }
                Op::Pow(a, b) => buf[a].powf(buf[b]),
                Op::Sqrt(a) => {
                    if buf[a] < 0.0 {
                        return false;
                    }
                    buf[a].sqrt()
                }
                Op::Ln(a) => {
                    if buf[a] <= 0.0 {
                        return false;
                    }
                    buf[a].ln()
                }
                Op::Log10(a) => {
                    if buf[a] <= 0.0 {
                        return false;
                    }
                    buf[a].log10()
                }
                Op::Exp(a) => buf[a].exp(),
                Op::Sin(a) => buf[a].sin(),
                Op::Cos(a) => buf[a].cos(),
                Op::Tan(a) => buf[a].tan(),
                Op::Abs(a) => buf[a].abs(),
            };
            if !v.is_finite() {
                return false;
            }
            buf[i] = v;
        }
        true
    }

    /// Reverse-mode autodiff ile target_node'un tüm giriş değişkenlerine göre kısmi türevlerini döner.
    fn compute_gradients(&self, target_node: usize, vals: &[f64]) -> Vec<f64> {
        let mut adj = vec![0.0_f64; self.nodes.len()];
        adj[target_node] = 1.0;

        for i in (0..=target_node).rev() {
            let g = adj[i];
            if g == 0.0 {
                continue;
            }
            match self.nodes[i].op {
                Op::Input(_) | Op::Const(_) => {}
                Op::Add(a, b) => {
                    adj[a] += g;
                    adj[b] += g;
                }
                Op::Sub(a, b) => {
                    adj[a] += g;
                    adj[b] -= g;
                }
                Op::Mul(a, b) => {
                    adj[a] += g * vals[b];
                    adj[b] += g * vals[a];
                }
                Op::Div(a, b) => {
                    adj[a] += g / vals[b];
                    adj[b] -= g * vals[a] / (vals[b] * vals[b]);
                }
                Op::Neg(a) => {
                    adj[a] -= g;
                }
                Op::PowConst(a, p) => {
                    let deriv = if p == 0.0 {
                        0.0
                    } else if (p - 1.0).abs() < 1e-12 {
                        1.0
                    } else if (p - 2.0).abs() < 1e-12 {
                        2.0 * vals[a]
                    } else if (p - p.round()).abs() < 1e-12 {
                        p * vals[a].powi((p.round() as i32) - 1)
                    } else {
                        p * vals[a].powf(p - 1.0)
                    };
                    adj[a] += g * deriv;
                }
                Op::Pow(a, b) => {
                    adj[a] += g * vals[b] * vals[a].powf(vals[b] - 1.0);
                    adj[b] += g * vals[i] * vals[a].ln();
                }
                Op::Sqrt(a) => {
                    if vals[i] > 0.0 {
                        adj[a] += g / (2.0 * vals[i]);
                    }
                }
                Op::Ln(a) => {
                    adj[a] += g / vals[a];
                }
                Op::Log10(a) => {
                    adj[a] += g / (vals[a] * std::f64::consts::LN_10);
                }
                Op::Exp(a) => {
                    adj[a] += g * vals[i];
                }
                Op::Sin(a) => {
                    adj[a] += g * vals[a].cos();
                }
                Op::Cos(a) => {
                    adj[a] -= g * vals[a].sin();
                }
                Op::Tan(a) => {
                    let c = vals[a].cos();
                    adj[a] += g / (c * c);
                }
                Op::Abs(a) => {
                    adj[a] += g * vals[a].signum();
                }
            }
        }

        self.inputs.iter().map(|inp| adj[inp.node_id]).collect()
    }

    fn build_correlation_matrix(&self) -> Result<Vec<Vec<f64>>, String> {
        let m = self.inputs.len();
        let mut mat = vec![vec![0.0_f64; m]; m];
        for i in 0..m {
            mat[i][i] = 1.0;
        }
        for c in &self.correlations {
            let i = *self
                .input_map
                .get(&c.var_a)
                .ok_or_else(|| format!("Bilinmeyen değişken: {}", c.var_a))?;
            let j = *self
                .input_map
                .get(&c.var_b)
                .ok_or_else(|| format!("Bilinmeyen değişken: {}", c.var_b))?;
            mat[i][j] = c.rho;
            mat[j][i] = c.rho;
        }
        Ok(mat)
    }

    /// Korelasyon matrisi R için Cholesky çarpanı L (L * L^T = R).
    /// Pozitif yarı-tanımlı (PSD, ör. ρ = ±1) matrisleri de kararlı biçimde destekler.
    fn cholesky_psd(r: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, String> {
        let m = r.len();
        let mut l = vec![vec![0.0_f64; m]; m];

        for i in 0..m {
            for j in 0..=i {
                let mut sum = 0.0;
                for k in 0..j {
                    sum += l[i][k] * l[j][k];
                }
                if i == j {
                    let diag = r[i][i] - sum;
                    if diag < -1e-8 {
                        return Err(
                            "Korelasyon matrisi fiziksel olarak geçersiz (pozitif yarı-tanımlı değil)"
                                .to_string(),
                        );
                    }
                    l[i][j] = diag.max(0.0).sqrt();
                } else if l[j][j] > 1e-12 {
                    l[i][j] = (r[i][j] - sum) / l[j][j];
                } else {
                    l[i][j] = 0.0;
                }
            }
        }
        Ok(l)
    }

    fn variance_from_grads(&self, grads: &[f64], corr_mat: &[Vec<f64>]) -> (f64, f64) {
        let m = self.inputs.len();
        let mut uncorr_var = 0.0;
        for i in 0..m {
            let s = grads[i] * self.inputs[i].uncertainty_si;
            uncorr_var += s * s;
        }
        let mut total_var = uncorr_var;
        for i in 0..m {
            for j in (i + 1)..m {
                let rho = corr_mat[i][j];
                if rho != 0.0 {
                    let si = grads[i] * self.inputs[i].uncertainty_si;
                    let sj = grads[j] * self.inputs[j].uncertainty_si;
                    total_var += 2.0 * rho * si * sj;
                }
            }
        }
        (total_var.max(0.0), uncorr_var.max(0.0))
    }

    /// Grafiği değerlendirir: analitik korelasyonlu hata bütçesi + ara adımlar + Monte Carlo + LaTeX tablo.
    pub fn evaluate(
        &self,
        target_name: Option<&str>,
        mc_samples: usize,
        seed: u64,
    ) -> Result<GraphEvaluation, String> {
        if self.steps.is_empty() {
            return Err("En az bir formül adımı tanımlanmalıdır".to_string());
        }

        let target_step = match target_name {
            Some(name) => self
                .steps
                .iter()
                .find(|s| s.name == name)
                .ok_or_else(|| format!("Hedef değişken bulunamadı: '{}'", name))?,
            None => self.steps.last().unwrap(),
        };

        let nominal_inputs: Vec<f64> = self.inputs.iter().map(|i| i.value_si).collect();
        let mut vals = vec![0.0_f64; self.nodes.len()];
        if !self.eval_forward(&nominal_inputs, &mut vals) {
            return Err("Nominal değerlerde tanımsız işlem (sıfıra bölme, negatif kök veya log<=0)".to_string());
        }

        let corr_mat = self.build_correlation_matrix()?;
        let chol = Self::cholesky_psd(&corr_mat)?;

        // Her ara adımın değer ve belirsizliğini hesapla (Soy ağacı için)
        let mut step_evals = Vec::with_capacity(self.steps.len());
        for step in &self.steps {
            let g = self.compute_gradients(step.node_id, &vals);
            let (var, _) = self.variance_from_grads(&g, &corr_mat);
            step_evals.push(StepEvaluation {
                name: step.name.clone(),
                expression: step.expression.clone(),
                value_si: vals[step.node_id],
                uncertainty_si: var.sqrt(),
                dimension: self.nodes[step.node_id].dimension,
                depends_on: step.depends_on.clone(),
            });
        }

        // Hedef düğümün tam bütçe analizi
        let target_node = target_step.node_id;
        let grads = self.compute_gradients(target_node, &vals);
        let (total_var, uncorr_var) = self.variance_from_grads(&grads, &corr_mat);
        let total_sigma = total_var.sqrt();
        let uncorr_sigma = uncorr_var.sqrt();

        let m = self.inputs.len();
        let mut direct_budget = Vec::with_capacity(m);
        for i in 0..m {
            let sigma_comp = grads[i] * self.inputs[i].uncertainty_si;
            let var_i = sigma_comp * sigma_comp;
            let share_pct = if total_var > 0.0 {
                (var_i / total_var) * 100.0
            } else {
                0.0
            };

            // "Bu değişkenin belirsizliğini yarıya indirirsem toplam σ_f yüzde kaç azalır?"
            let halving_reduction_pct = if total_sigma > 0.0 {
                let mut new_var = 0.0;
                for a in 0..m {
                    let sa_factor = if a == i { 0.5 } else { 1.0 };
                    let sa = grads[a] * self.inputs[a].uncertainty_si * sa_factor;
                    new_var += sa * sa;
                    for b in (a + 1)..m {
                        let rho = corr_mat[a][b];
                        if rho != 0.0 {
                            let sb_factor = if b == i { 0.5 } else { 1.0 };
                            let sb = grads[b] * self.inputs[b].uncertainty_si * sb_factor;
                            new_var += 2.0 * rho * sa * sb;
                        }
                    }
                }
                let new_sigma = new_var.max(0.0).sqrt();
                ((total_sigma - new_sigma) / total_sigma) * 100.0
            } else {
                0.0
            };

            direct_budget.push(DirectBudgetItem {
                name: self.inputs[i].name.clone(),
                value_si: self.inputs[i].value_si,
                uncertainty_si: self.inputs[i].uncertainty_si,
                sensitivity: grads[i],
                sigma_component: sigma_comp.abs(),
                variance_contribution: var_i,
                share_pct,
                halving_reduction_pct,
            });
        }
        direct_budget.sort_by(|a, b| {
            b.variance_contribution
                .total_cmp(&a.variance_contribution)
        });

        let mut covariance_budget = Vec::new();
        for i in 0..m {
            for j in (i + 1)..m {
                let rho = corr_mat[i][j];
                if rho != 0.0 {
                    let si = grads[i] * self.inputs[i].uncertainty_si;
                    let sj = grads[j] * self.inputs[j].uncertainty_si;
                    let cov_term = 2.0 * rho * si * sj;
                    let share_pct = if total_var > 0.0 {
                        (cov_term / total_var) * 100.0
                    } else {
                        0.0
                    };
                    covariance_budget.push(CovarianceBudgetItem {
                        var_a: self.inputs[i].name.clone(),
                        var_b: self.inputs[j].name.clone(),
                        rho,
                        covariance_term: cov_term,
                        share_pct,
                    });
                }
            }
        }
        covariance_budget.sort_by(|a, b| {
            b.covariance_term
                .abs()
                .total_cmp(&a.covariance_term.abs())
        });

        // Korelasyonlu Monte Carlo örneklemesi
        let n_mc = mc_samples.clamp(500, 100_000);
        let mut rng = Rng::new(seed);
        let mut z = vec![0.0_f64; m];
        let mut sample_inputs = vec![0.0_f64; m];
        let mut sample_buf = vec![0.0_f64; self.nodes.len()];
        let mut outputs = Vec::with_capacity(n_mc);

        for _ in 0..n_mc {
            for val in &mut z {
                *val = rng.next_standard_normal();
            }
            for i in 0..m {
                let mut corr_z = 0.0;
                for k in 0..=i {
                    corr_z += chol[i][k] * z[k];
                }
                sample_inputs[i] = self.inputs[i].value_si + self.inputs[i].uncertainty_si * corr_z;
            }
            if self.eval_forward(&sample_inputs, &mut sample_buf) {
                outputs.push(sample_buf[target_node]);
            }
        }

        if outputs.len() < 10 {
            return Err("Monte Carlo örneklerinin çoğu tanım kümesi dışına çıktı".to_string());
        }

        let valid_n = outputs.len();
        let mean = outputs.iter().sum::<f64>() / (valid_n as f64);
        let var_mc = outputs
            .iter()
            .map(|&x| (x - mean).powi(2))
            .sum::<f64>()
            / ((valid_n - 1).max(1) as f64);
        let std_mc = var_mc.sqrt();
        let skewness = if std_mc > 0.0 {
            let m3 = outputs
                .iter()
                .map(|&x| ((x - mean) / std_mc).powi(3))
                .sum::<f64>()
                / (valid_n as f64);
            m3
        } else {
            0.0
        };

        outputs.sort_by(|a, b| a.total_cmp(b));
        let quantile = |q: f64| -> f64 {
            let pos = q * ((valid_n - 1) as f64);
            let idx = pos.floor() as usize;
            let frac = pos - (idx as f64);
            if idx + 1 < valid_n {
                outputs[idx] * (1.0 - frac) + outputs[idx + 1] * frac
            } else {
                outputs[idx]
            }
        };

        let p025 = quantile(0.025);
        let p16 = quantile(0.15865);
        let median = quantile(0.5);
        let p84 = quantile(0.84135);
        let p975 = quantile(0.975);

        // Histogram (36 kutu, %0.5 .. %99.5 aralığında aykırı uçları kırparak)
        let n_bins = 36usize;
        let lo = quantile(0.004);
        let hi = quantile(0.996);
        let span = (hi - lo).max(1e-18);
        let bw = span / (n_bins as f64);
        let mut counts = vec![0usize; n_bins];
        for &x in &outputs {
            if x >= lo && x <= hi {
                let idx = (((x - lo) / bw).floor() as usize).min(n_bins - 1);
                counts[idx] += 1;
            }
        }
        let hist_centers: Vec<f64> = (0..n_bins)
            .map(|i| lo + ((i as f64) + 0.5) * bw)
            .collect();
        let hist_density: Vec<f64> = counts
            .iter()
            .map(|&c| (c as f64) / ((valid_n as f64) * bw))
            .collect();

        let nonlinearity_ratio_pct = if total_sigma > 0.0 {
            ((std_mc - total_sigma).abs() / total_sigma) * 100.0
        } else {
            0.0
        };

        let target_dim = self.nodes[target_node].dimension;
        let latex_table = format_latex_table(
            &target_step.name,
            vals[target_node],
            total_sigma,
            target_dim,
            &direct_budget,
            &covariance_budget,
        );

        Ok(GraphEvaluation {
            target_name: target_step.name.clone(),
            value_si: vals[target_node],
            analytic_sigma_si: total_sigma,
            uncorrelated_sigma_si: uncorr_sigma,
            dimension: target_dim,
            direct_budget,
            covariance_budget,
            steps: step_evals,
            monte_carlo: MonteCarloResult {
                samples: n_mc,
                valid_samples: valid_n,
                mean,
                std_dev: std_mc,
                p025,
                p16,
                median,
                p84,
                p975,
                skewness,
                hist_centers,
                hist_density,
            },
            nonlinearity_ratio_pct,
            latex_table,
        })
    }
}

fn format_latex_table(
    target_name: &str,
    val: f64,
    sigma: f64,
    dim: Dimension,
    direct: &[DirectBudgetItem],
    covs: &[CovarianceBudgetItem],
) -> String {
    let mut out = String::new();
    out.push_str(&format!("% Generated by {}\n", phys_core::attribution::signature_line()));
    out.push_str("\\begin{table}[htbp]\n");
    out.push_str("\\centering\n");
    out.push_str(&format!(
        "\\caption{{Uncertainty budget for ${} = ({:.4e} \\pm {:.2e})\\,[\\mathrm{{{}}}]$}}\n",
        target_name, val, sigma, dim
    ));
    out.push_str("\\begin{tabular}{lccc}\n\\hline\n");
    out.push_str("Source & Value $\\pm \\sigma$ (SI) & $|\\partial f / \\partial x_i| \\sigma_i$ & Variance Share (\\%) \\\\\n\\hline\n");

    for d in direct {
        out.push_str(&format!(
            "${}$ & ${:.4e} \\pm {:.2e}$ & ${:.3e}$ & {:.1}\\% \\\\\n",
            d.name, d.value_si, d.uncertainty_si, d.sigma_component, d.share_pct
        ));
    }
    for c in covs {
        out.push_str(&format!(
            "$\\mathrm{{Cov}}({}, {})$ ($\\rho={:+.2}$) & --- & --- & {:+.1}\\% \\\\\n",
            c.var_a, c.var_b, c.rho, c.share_pct
        ));
    }
    out.push_str("\\hline\n");
    out.push_str(&format!(
        "\\textbf{{Total}} (${}$) & ${:.4e} \\pm {:.2e}$ & --- & 100.0\\% \\\\\n",
        target_name, val, sigma
    ));
    out.push_str("\\hline\n\\end{tabular}\n\\end{table}");
    out
}