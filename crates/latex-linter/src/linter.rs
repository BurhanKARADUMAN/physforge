use crate::ast::Expr;
use crate::parser::parse_latex_expr;
use crate::symbols::{parse_dim_spec, SymbolTable};
use phys_core::Dimension;
use std::collections::{BTreeSet, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineStatus {
    Ok,
    Warning,
    Error,
}

#[derive(Debug, Clone)]
pub struct LineDiagnostic {
    pub line_number: usize,
    pub raw_line: String,
    pub status: LineStatus,
    pub lhs_dim: Option<String>,
    pub rhs_dim: Option<String>,
    pub algebra_check: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct LintReport {
    pub diagnostics: Vec<LineDiagnostic>,
    pub ok_count: usize,
    pub warning_count: usize,
    pub error_count: usize,
}

/// Performs SI dimensional inference on the parsed AST using checked dimension arithmetic.
pub fn infer_dimension(expr: &Expr, symbols: &SymbolTable) -> Result<Dimension, String> {
    match expr {
        Expr::Number(_) => Ok(Dimension::DIMENSIONLESS),
        Expr::Symbol(s) => symbols.lookup(s).ok_or_else(|| {
            format!(
                "Tanımsız sembol '{}': '% @dim {}: <birim>' ile tanımlayın",
                s, s
            )
        }),
        Expr::Neg(a) => infer_dimension(a, symbols),
        Expr::Add(a, b) => {
            let da = infer_dimension(a, symbols)?;
            let db = infer_dimension(b, symbols)?;
            if da != db {
                return Err(format!("Toplama boyut uyuşmazlığı: [{}] + [{}]", da, db));
            }
            Ok(da)
        }
        Expr::Sub(a, b) => {
            let da = infer_dimension(a, symbols)?;
            let db = infer_dimension(b, symbols)?;
            if da != db {
                return Err(format!("Çıkarma boyut uyuşmazlığı: [{}] - [{}]", da, db));
            }
            Ok(da)
        }
        Expr::Mul(a, b) => infer_dimension(a, symbols)?
            .try_mul_dim(infer_dimension(b, symbols)?)
            .map_err(|e| format!("Çarpma boyut taşması: {}", e)),
        Expr::Div(a, b) => infer_dimension(a, symbols)?
            .try_div_dim(infer_dimension(b, symbols)?)
            .map_err(|e| format!("Bölme boyut taşması: {}", e)),
        Expr::Sqrt(a) => {
            let da = infer_dimension(a, symbols)?;
            da.sqrt()
                .map_err(|e| format!("Karekök boyut hatası: {}", e))
        }
        Expr::Pow(base, exp) => {
            let db = infer_dimension(base, symbols)?;
            let de = infer_dimension(exp, symbols)?;
            if !de.is_dimensionless() {
                return Err(format!("Üs boyutsuz olmalıdır, gelen: [{}]", de));
            }
            let const_p = match exp.as_ref() {
                Expr::Number(n) => Some(*n),
                Expr::Neg(inner) => match inner.as_ref() {
                    Expr::Number(n) => Some(-*n),
                    _ => None,
                },
                Expr::Div(n, d) => match (n.as_ref(), d.as_ref()) {
                    (Expr::Number(nv), Expr::Number(dv)) if *dv != 0.0 => Some(*nv / *dv),
                    _ => None,
                },
                _ => None,
            };

            if let Some(p) = const_p {
                if (p - p.round()).abs() < 1e-12 && p.abs() <= 10.0 {
                    return db
                        .try_powi(p.round() as i8)
                        .map_err(|e| format!("Üs boyut taşması: {}", e));
                }
                if (p - 0.5).abs() < 1e-12 {
                    return db.sqrt().map_err(|e| format!("Üs 1/2 boyut hatası: {}", e));
                }
                if (p + 0.5).abs() < 1e-12 {
                    let h = db
                        .sqrt()
                        .map_err(|e| format!("Üs -1/2 boyut hatası: {}", e))?;
                    return Dimension::DIMENSIONLESS
                        .try_div_dim(h)
                        .map_err(|e| format!("Üs -1/2 boyut taşması: {}", e));
                }
            }
            if db.is_dimensionless() {
                Ok(Dimension::DIMENSIONLESS)
            } else {
                Err(format!(
                    "[{}] boyutunun bu üssü boyutsal olarak geçersiz",
                    db
                ))
            }
        }
        Expr::Func(name, arg) => {
            let da = infer_dimension(arg, symbols)?;
            if !da.is_dimensionless() {
                return Err(format!(
                    "\\{}() fonksiyonu boyutsuz argüman gerektirir, gelen: [{}]",
                    name, da
                ));
            }
            Ok(Dimension::DIMENSIONLESS)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum EquivalenceVerdict {
    /// Expressions agreed numerically across all valid randomized test points (not a symbolic proof).
    Equivalent,
    SignFlip,
    ConstantFactor(f64),
    ConstantOffset(f64),
    NotEquivalent,
    Undetermined,
}

#[derive(Debug, Clone)]
pub struct NumericalCheckReport {
    pub verdict: EquivalenceVerdict,
    pub valid_trials: usize,
    pub skipped_trials: usize,
    pub seed: u64,
}

/// Evaluates two expressions over multi-regime randomized points (positive, negative,
/// mixed-sign, small-scale, and large-scale) using a deterministic seed.
///
/// Important: Passing this check indicates numerical consistency over the tested domain;
/// it is NOT a formal symbolic proof of universal algebraic equivalence.
pub fn check_numerical_equivalence_detailed(
    prev: &Expr,
    curr: &Expr,
    seed: u64,
) -> NumericalCheckReport {
    let mut syms = BTreeSet::new();
    prev.collect_symbols(&mut syms);
    curr.collect_symbols(&mut syms);
    syms.remove("pi");
    syms.remove("\\pi");

    let mut state: u64 = seed ^ 0x517C_C1B7_2722_0A95;
    let mut next_u = || -> f64 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 11) as f64 / ((1u64 << 53) as f64)
    };

    let mut valid_trials = 0usize;
    let mut skipped_trials = 0usize;
    let mut all_equal = true;
    let mut ratios = Vec::new();
    let mut diffs = Vec::new();

    // 48 candidate trials spanning 4 regimes: positive nominal, mixed-sign, small-scale, large-scale
    for trial in 0..48 {
        let mut env = HashMap::new();
        for s in &syms {
            let u = next_u();
            let val = match trial % 4 {
                0 => 0.65 + 2.85 * u,       // positive nominal [0.65, 3.5]
                1 => (u * 2.0 - 1.0) * 4.0, // mixed-sign [-4, 4]
                2 => 0.05 + 0.45 * u,       // small positive [0.05, 0.5]
                _ => 5.0 + 45.0 * u,        // large scale [5, 50]
            };
            env.insert(s.clone(), val);
        }
        let (Some(a), Some(b)) = (prev.eval_numeric(&env), curr.eval_numeric(&env)) else {
            skipped_trials += 1;
            continue;
        };
        valid_trials += 1;
        let scale = 1.0_f64.max(a.abs()).max(b.abs());
        if (a - b).abs() > 1e-7 * scale {
            all_equal = false;
        }
        if a.abs() > 1e-9 {
            ratios.push(b / a);
        }
        diffs.push(b - a);
        if valid_trials >= 24 {
            break;
        }
    }

    let verdict = if valid_trials < 8 {
        EquivalenceVerdict::Undetermined
    } else if all_equal {
        EquivalenceVerdict::Equivalent
    } else if ratios.len() >= 6 {
        let r_mean = ratios.iter().sum::<f64>() / (ratios.len() as f64);
        let r_max_dev = ratios
            .iter()
            .map(|&r| (r - r_mean).abs())
            .fold(0.0_f64, f64::max);
        if r_max_dev < 1e-5 * 1.0_f64.max(r_mean.abs()) {
            if (r_mean + 1.0).abs() < 1e-5 {
                EquivalenceVerdict::SignFlip
            } else {
                EquivalenceVerdict::ConstantFactor(r_mean)
            }
        } else {
            check_offset_or_not_equiv(&diffs)
        }
    } else {
        check_offset_or_not_equiv(&diffs)
    };

    NumericalCheckReport {
        verdict,
        valid_trials,
        skipped_trials,
        seed,
    }
}

fn check_offset_or_not_equiv(diffs: &[f64]) -> EquivalenceVerdict {
    if diffs.len() >= 6 {
        let d_mean = diffs.iter().sum::<f64>() / (diffs.len() as f64);
        let d_max_dev = diffs
            .iter()
            .map(|&d| (d - d_mean).abs())
            .fold(0.0_f64, f64::max);
        if d_max_dev < 1e-5 * 1.0_f64.max(d_mean.abs()) {
            return EquivalenceVerdict::ConstantOffset(d_mean);
        }
    }
    EquivalenceVerdict::NotEquivalent
}

pub fn check_numerical_equivalence(prev: &Expr, curr: &Expr) -> EquivalenceVerdict {
    check_numerical_equivalence_detailed(prev, curr, 0x2026_0001).verdict
}

/// Checks multi-line LaTeX physics derivations for SI dimensional consistency
/// and randomized numerical consistency across steps.
pub fn lint_document(source: &str, extra_dims: &[(String, String)]) -> LintReport {
    let mut symbols = SymbolTable::new();
    for (sym, spec) in extra_dims {
        if let Ok(d) = parse_dim_spec(spec) {
            symbols.set_custom(sym, d);
        }
    }

    let mut diagnostics = Vec::new();
    let mut prev_lhs_key: Option<String> = None;
    let mut prev_lhs_dim: Option<Dimension> = None;
    let mut prev_rhs_expr: Option<Expr> = None;

    for (idx, raw) in source.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            prev_lhs_key = None;
            prev_lhs_dim = None;
            prev_rhs_expr = None;
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix('%') {
            let r = rest.trim();
            if let Some(dim_decl) = r.strip_prefix("@dim") {
                if let Some((sym, spec)) = dim_decl.split_once(':') {
                    match parse_dim_spec(spec) {
                        Ok(d) => {
                            symbols.set_custom(sym.trim(), d);
                        }
                        Err(e) => {
                            diagnostics.push(LineDiagnostic {
                                line_number: line_no,
                                raw_line: trimmed.to_string(),
                                status: LineStatus::Error,
                                lhs_dim: None,
                                rhs_dim: None,
                                algebra_check: None,
                                message: format!("@dim hatası: {}", e),
                            });
                        }
                    }
                }
            }
            continue;
        }

        if trimmed.starts_with("\\begin{") || trimmed.starts_with("\\end{") {
            prev_lhs_key = None;
            prev_lhs_dim = None;
            prev_rhs_expr = None;
            continue;
        }

        let cleaned = trimmed
            .split('%')
            .next()
            .unwrap_or("")
            .trim()
            .trim_end_matches("\\\\")
            .trim()
            .trim_matches('$')
            .trim();
        if cleaned.is_empty() {
            continue;
        }

        if let Some((lhs_raw, rhs_raw)) = cleaned.split_once('=') {
            let lhs_str = lhs_raw.replace('&', "").trim().to_string();
            let rhs_str = rhs_raw.replace('&', "").trim().to_string();
            let is_continuation = lhs_str.is_empty();

            let rhs_expr = match parse_latex_expr(&rhs_str) {
                Ok(e) => e,
                Err(e) => {
                    diagnostics.push(LineDiagnostic {
                        line_number: line_no,
                        raw_line: cleaned.to_string(),
                        status: LineStatus::Error,
                        lhs_dim: None,
                        rhs_dim: None,
                        algebra_check: None,
                        message: format!("Sağ taraf ayrıştırma hatası: {}", e),
                    });
                    continue;
                }
            };

            let rhs_dim_res = infer_dimension(&rhs_expr, &symbols);

            if is_continuation {
                let Some(prev_dim) = prev_lhs_dim else {
                    diagnostics.push(LineDiagnostic {
                        line_number: line_no,
                        raw_line: cleaned.to_string(),
                        status: LineStatus::Warning,
                        lhs_dim: None,
                        rhs_dim: rhs_dim_res.ok().map(|d| d.to_string()),
                        algebra_check: None,
                        message: "Devam satırı ('=') öncesinde bir ana denklem bulunamadı".into(),
                    });
                    continue;
                };

                let rhs_dim = match rhs_dim_res {
                    Ok(d) => d,
                    Err(e) => {
                        diagnostics.push(LineDiagnostic {
                            line_number: line_no,
                            raw_line: cleaned.to_string(),
                            status: LineStatus::Error,
                            lhs_dim: Some(prev_dim.to_string()),
                            rhs_dim: None,
                            algebra_check: None,
                            message: e,
                        });
                        continue;
                    }
                };

                if rhs_dim != prev_dim {
                    diagnostics.push(LineDiagnostic {
                        line_number: line_no,
                        raw_line: cleaned.to_string(),
                        status: LineStatus::Error,
                        lhs_dim: Some(prev_dim.to_string()),
                        rhs_dim: Some(rhs_dim.to_string()),
                        algebra_check: Some("Boyut kırıldı".into()),
                        message: format!(
                            "Türetmede boyut uyuşmazlığı: önceki satır [{}], bu satır [{}]",
                            prev_dim, rhs_dim
                        ),
                    });
                    continue;
                }

                let (status, alg_label, msg) = if let Some(ref prev_e) = prev_rhs_expr {
                    let chk = check_numerical_equivalence_detailed(prev_e, &rhs_expr, 0x2026_0001);
                    match chk.verdict {
                        EquivalenceVerdict::Equivalent => (
                            LineStatus::Ok,
                            Some(format!(
                                "Sayısal tutarlı ({} nokta; sembolik ispat değil)",
                                chk.valid_trials
                            )),
                            format!(
                                "Boyut [{}] tutarlı; test edilen alanda rastgele sayısal tutarlılık geçti ({} geçerli, {} atlanan nokta)",
                                rhs_dim, chk.valid_trials, chk.skipped_trials
                            ),
                        ),
                        EquivalenceVerdict::SignFlip => (
                            LineStatus::Error,
                            Some("İşaret hatası (× -1)".into()),
                            "Boyutlar tutarlı fakat önceki satıra göre işaret ters dönmüş (-1×)!".into(),
                        ),
                        EquivalenceVerdict::ConstantFactor(r) => (
                            LineStatus::Error,
                            Some(format!("Katsayı hatası ({:.3}×)", r)),
                            format!(
                                "Boyutlar tutarlı fakat sayısal oran sabit {:.4}× — düşürülen veya fazla katsayı!",
                                r
                            ),
                        ),
                        EquivalenceVerdict::ConstantOffset(d) => (
                            LineStatus::Error,
                            Some(format!("Sabit sapma ({:+.3})", d)),
                            format!(
                                "Boyutlar tutarlı fakat önceki satırdan {:+.4} sabit fark var!",
                                d
                            ),
                        ),
                        EquivalenceVerdict::NotEquivalent => (
                            LineStatus::Error,
                            Some("Sayısal tutarsızlık".into()),
                            "Boyutlar tutarlı fakat rastgele sayısal testte önceki satıra EŞİT DEĞİL!".into(),
                        ),
                        EquivalenceVerdict::Undetermined => (
                            LineStatus::Warning,
                            Some(format!("Yetersiz geçerli nokta ({})", chk.valid_trials)),
                            format!(
                                "Boyutlar tutarlı; tanım kümesi kısıtları nedeniyle yalnızca {} geçerli test noktası bulundu ({} atlandı)",
                                chk.valid_trials, chk.skipped_trials
                            ),
                        ),
                    }
                } else {
                    (LineStatus::Ok, None, format!("Boyut [{}] tutarlı", rhs_dim))
                };

                diagnostics.push(LineDiagnostic {
                    line_number: line_no,
                    raw_line: cleaned.to_string(),
                    status,
                    lhs_dim: Some(prev_dim.to_string()),
                    rhs_dim: Some(rhs_dim.to_string()),
                    algebra_check: alg_label,
                    message: msg,
                });
                prev_rhs_expr = Some(rhs_expr);
            } else {
                let lhs_expr = match parse_latex_expr(&lhs_str) {
                    Ok(e) => e,
                    Err(e) => {
                        diagnostics.push(LineDiagnostic {
                            line_number: line_no,
                            raw_line: cleaned.to_string(),
                            status: LineStatus::Error,
                            lhs_dim: None,
                            rhs_dim: None,
                            algebra_check: None,
                            message: format!("Sol taraf ayrıştırma hatası: {}", e),
                        });
                        continue;
                    }
                };

                let rhs_dim = match rhs_dim_res {
                    Ok(d) => d,
                    Err(e) => {
                        diagnostics.push(LineDiagnostic {
                            line_number: line_no,
                            raw_line: cleaned.to_string(),
                            status: LineStatus::Error,
                            lhs_dim: infer_dimension(&lhs_expr, &symbols)
                                .ok()
                                .map(|d| d.to_string()),
                            rhs_dim: None,
                            algebra_check: None,
                            message: e,
                        });
                        continue;
                    }
                };

                let lhs_dim = match infer_dimension(&lhs_expr, &symbols) {
                    Ok(d) => d,
                    Err(e) => {
                        if let Expr::Symbol(ref sym_name) = lhs_expr {
                            symbols.set_custom(sym_name, rhs_dim);
                            rhs_dim
                        } else {
                            diagnostics.push(LineDiagnostic {
                                line_number: line_no,
                                raw_line: cleaned.to_string(),
                                status: LineStatus::Error,
                                lhs_dim: None,
                                rhs_dim: Some(rhs_dim.to_string()),
                                algebra_check: None,
                                message: e,
                            });
                            continue;
                        }
                    }
                };

                if lhs_dim != rhs_dim {
                    diagnostics.push(LineDiagnostic {
                        line_number: line_no,
                        raw_line: cleaned.to_string(),
                        status: LineStatus::Error,
                        lhs_dim: Some(lhs_dim.to_string()),
                        rhs_dim: Some(rhs_dim.to_string()),
                        algebra_check: Some("Boyut uyuşmazlığı".into()),
                        message: format!(
                            "Eşitlik boyut uyuşmazlığı: sol [{}] ≠ sağ [{}]",
                            lhs_dim, rhs_dim
                        ),
                    });
                    prev_lhs_key = Some(lhs_str);
                    prev_lhs_dim = Some(lhs_dim);
                    prev_rhs_expr = None;
                    continue;
                }

                let same_lhs = prev_lhs_key.as_deref() == Some(lhs_str.as_str());
                let (status, alg_label, msg) = if same_lhs {
                    if let Some(ref prev_e) = prev_rhs_expr {
                        let chk =
                            check_numerical_equivalence_detailed(prev_e, &rhs_expr, 0x2026_0001);
                        match chk.verdict {
                            EquivalenceVerdict::Equivalent => (
                                LineStatus::Ok,
                                Some(format!(
                                    "Sayısal tutarlı ({} nokta; sembolik ispat değil)",
                                    chk.valid_trials
                                )),
                                format!(
                                    "Boyut [{}] tutarlı; test edilen alanda rastgele sayısal tutarlılık geçti",
                                    lhs_dim
                                ),
                            ),
                            EquivalenceVerdict::SignFlip => (
                                LineStatus::Error,
                                Some("İşaret hatası (× -1)".into()),
                                "Boyutlar tutarlı fakat önceki satıra göre işaret ters dönmüş (-1×)!".into(),
                            ),
                            EquivalenceVerdict::ConstantFactor(r) => (
                                LineStatus::Error,
                                Some(format!("Katsayı hatası ({:.3}×)", r)),
                                format!("Boyutlar tutarlı fakat katsayı {:.4}× saptı!", r),
                            ),
                            EquivalenceVerdict::NotEquivalent
                            | EquivalenceVerdict::ConstantOffset(_) => (
                                LineStatus::Error,
                                Some("Sayısal tutarsızlık".into()),
                                "Boyutlar tutarlı fakat önceki satırla sayısal olarak EŞİT DEĞİL!".into(),
                            ),
                            EquivalenceVerdict::Undetermined => (
                                LineStatus::Warning,
                                Some(format!("Yetersiz geçerli nokta ({})", chk.valid_trials)),
                                format!("Boyut [{}] tutarlı; sayısal kontrol yetersiz nokta nedeniyle sonuçsuz", lhs_dim),
                            ),
                        }
                    } else {
                        (LineStatus::Ok, None, format!("Boyut [{}] tutarlı", lhs_dim))
                    }
                } else {
                    (LineStatus::Ok, None, format!("Boyut [{}] tutarlı", lhs_dim))
                };

                diagnostics.push(LineDiagnostic {
                    line_number: line_no,
                    raw_line: cleaned.to_string(),
                    status,
                    lhs_dim: Some(lhs_dim.to_string()),
                    rhs_dim: Some(rhs_dim.to_string()),
                    algebra_check: alg_label,
                    message: msg,
                });

                prev_lhs_key = Some(lhs_str);
                prev_lhs_dim = Some(lhs_dim);
                prev_rhs_expr = Some(rhs_expr);
            }
        } else {
            match parse_latex_expr(cleaned).and_then(|e| infer_dimension(&e, &symbols)) {
                Ok(d) => diagnostics.push(LineDiagnostic {
                    line_number: line_no,
                    raw_line: cleaned.to_string(),
                    status: LineStatus::Ok,
                    lhs_dim: None,
                    rhs_dim: Some(d.to_string()),
                    algebra_check: None,
                    message: format!("İfade boyutsal olarak tutarlı: [{}]", d),
                }),
                Err(e) => diagnostics.push(LineDiagnostic {
                    line_number: line_no,
                    raw_line: cleaned.to_string(),
                    status: LineStatus::Error,
                    lhs_dim: None,
                    rhs_dim: None,
                    algebra_check: None,
                    message: e,
                }),
            }
        }
    }

    let ok_count = diagnostics
        .iter()
        .filter(|d| d.status == LineStatus::Ok)
        .count();
    let warning_count = diagnostics
        .iter()
        .filter(|d| d.status == LineStatus::Warning)
        .count();
    let error_count = diagnostics
        .iter()
        .filter(|d| d.status == LineStatus::Error)
        .count();

    LintReport {
        diagnostics,
        ok_count,
        warning_count,
        error_count,
    }
}
