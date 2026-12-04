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

/// AST üzerinde boyut analizi yürütür; ilk boyut hatasında açıklayıcı mesaj döner.
pub fn infer_dimension(expr: &Expr, symbols: &SymbolTable) -> Result<Dimension, String> {
    match expr {
        Expr::Number(_) => Ok(Dimension::DIMENSIONLESS),
        Expr::Symbol(s) => symbols
            .lookup(s)
            .ok_or_else(|| format!("Tanımsız sembol '{}': '% @dim {}: <birim>' ile tanımlayın", s, s)),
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
        Expr::Mul(a, b) => Ok(infer_dimension(a, symbols)? * infer_dimension(b, symbols)?),
        Expr::Div(a, b) => Ok(infer_dimension(a, symbols)? / infer_dimension(b, symbols)?),
        Expr::Sqrt(a) => {
            let da = infer_dimension(a, symbols)?;
            da.sqrt().map_err(|e| format!("Karekök boyut hatası: {}", e))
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
                    return Ok(db.powi(p.round() as i8));
                }
                if (p - 0.5).abs() < 1e-12 {
                    return db.sqrt().map_err(|e| format!("Üs 1/2 boyut hatası: {}", e));
                }
                if (p + 0.5).abs() < 1e-12 {
                    let h = db.sqrt().map_err(|e| format!("Üs -1/2 boyut hatası: {}", e))?;
                    return Ok(Dimension::DIMENSIONLESS / h);
                }
            }
            if db.is_dimensionless() {
                Ok(Dimension::DIMENSIONLESS)
            } else {
                Err(format!("[{}] boyutunun bu üssü boyutsal olarak geçersiz", db))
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
    Equivalent,
    SignFlip,
    ConstantFactor(f64),
    ConstantOffset(f64),
    NotEquivalent,
    Undetermined,
}

/// İki ifadenin cebirsel olarak eşdeğer olup olmadığını 16 rastgele sayısal noktada sınar.
pub fn check_numerical_equivalence(prev: &Expr, curr: &Expr) -> EquivalenceVerdict {
    let mut syms = BTreeSet::new();
    prev.collect_symbols(&mut syms);
    curr.collect_symbols(&mut syms);
    syms.remove("pi");
    syms.remove("\\pi");

    let mut state: u64 = 0x517C_C1B7_2722_0A95;
    let mut next_val = || -> f64 {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let u = ((z ^ (z >> 31)) >> 11) as f64 / ((1u64 << 53) as f64);
        0.65 + 2.85 * u // (0.65 .. 3.50) pozitif güvenli tanım aralığı
    };

    let mut valid_trials = 0usize;
    let mut all_equal = true;
    let mut ratios = Vec::new();
    let mut diffs = Vec::new();

    for _ in 0..24 {
        let mut env = HashMap::new();
        for s in &syms {
            env.insert(s.clone(), next_val());
        }
        let (Some(a), Some(b)) = (prev.eval_numeric(&env), curr.eval_numeric(&env)) else {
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
        if valid_trials >= 16 {
            break;
        }
    }

    if valid_trials < 4 {
        return EquivalenceVerdict::Undetermined;
    }
    if all_equal {
        return EquivalenceVerdict::Equivalent;
    }

    if ratios.len() >= 4 {
        let r_mean = ratios.iter().sum::<f64>() / (ratios.len() as f64);
        let r_max_dev = ratios
            .iter()
            .map(|&r| (r - r_mean).abs())
            .fold(0.0_f64, f64::max);
        if r_max_dev < 1e-5 * 1.0_f64.max(r_mean.abs()) {
            if (r_mean + 1.0).abs() < 1e-5 {
                return EquivalenceVerdict::SignFlip;
            }
            return EquivalenceVerdict::ConstantFactor(r_mean);
        }
    }

    if diffs.len() >= 4 {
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

/// Çok satırlı LaTeX fizik türetmesini satır satır boyutsal ve cebirsel olarak denetler.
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
            // Boş satır yeni türetme bloğunu başlatır
            prev_lhs_key = None;
            prev_lhs_dim = None;
            prev_rhs_expr = None;
            continue;
        }

        // Yönerge kontrolü: % @dim sembol: birim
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

        // Ortam etiketlerini ve $ sarmalayıcılarını temizle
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

        // Eşitlik bölümü: "LHS = RHS", "&= RHS" veya "= RHS"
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
                // Önceki satırın devamı (= RHS)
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

                // Boyutlar tutarlı -> Şimdi rastgele sayısal cebir denkliği testi!
                let (status, alg_label, msg) = if let Some(ref prev_e) = prev_rhs_expr {
                    match check_numerical_equivalence(prev_e, &rhs_expr) {
                        EquivalenceVerdict::Equivalent => (
                            LineStatus::Ok,
                            Some("Cebirsel denk (16/16)".into()),
                            format!("Boyut [{}] ve cebirsel geçiş doğrulandı", rhs_dim),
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
                                "Boyutlar tutarlı fakat cebirsel oran sabit {:.4}× — düşürülen veya fazla katsayı!",
                                r
                            ),
                        ),
                        EquivalenceVerdict::ConstantOffset(d) => (
                            LineStatus::Error,
                            Some(format!("Sabit sapma ({:+.3})", d)),
                            format!("Boyutlar tutarlı fakat önceki satırdan {:+.4} sabit fark var!", d),
                        ),
                        EquivalenceVerdict::NotEquivalent => (
                            LineStatus::Error,
                            Some("Cebir hatası".into()),
                            "Boyutlar tutarlı fakat rastgele sayısal testte önceki satıra EŞİT DEĞİL!".into(),
                        ),
                        EquivalenceVerdict::Undetermined => (
                            LineStatus::Warning,
                            Some("Test edilemedi".into()),
                            "Boyutlar tutarlı; sayısal denklik tanım kümesi nedeniyle doğrulanamadı".into(),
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
                // Tam denklem: LHS = RHS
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
                            lhs_dim: infer_dimension(&lhs_expr, &symbols).ok().map(|d| d.to_string()),
                            rhs_dim: None,
                            algebra_check: None,
                            message: e,
                        });
                        continue;
                    }
                };

                // Eğer LHS yeni tek bir sembolse boyutunu RHS'den çıkarıp kaydet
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

                // Aynı LHS tekrar yazıldıysa önceki satırla cebirsel denklik kontrolü yap
                let same_lhs = prev_lhs_key.as_deref() == Some(lhs_str.as_str());
                let (status, alg_label, msg) = if same_lhs {
                    if let Some(ref prev_e) = prev_rhs_expr {
                        match check_numerical_equivalence(prev_e, &rhs_expr) {
                            EquivalenceVerdict::Equivalent => (
                                LineStatus::Ok,
                                Some("Cebirsel denk (16/16)".into()),
                                format!("Boyut [{}] ve cebirsel geçiş doğrulandı", lhs_dim),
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
                            EquivalenceVerdict::NotEquivalent | EquivalenceVerdict::ConstantOffset(_) => (
                                LineStatus::Error,
                                Some("Cebir hatası".into()),
                                "Boyutlar tutarlı fakat önceki satırla cebirsel olarak EŞİT DEĞİL!".into(),
                            ),
                            EquivalenceVerdict::Undetermined => (
                                LineStatus::Ok,
                                None,
                                format!("Boyut [{}] tutarlı", lhs_dim),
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
            // Tekil ifade (eşitlik yok) — sadece iç boyut tutarlılığını denetle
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

    let ok_count = diagnostics.iter().filter(|d| d.status == LineStatus::Ok).count();
    let warning_count = diagnostics.iter().filter(|d| d.status == LineStatus::Warning).count();
    let error_count = diagnostics.iter().filter(|d| d.status == LineStatus::Error).count();

    LintReport {
        diagnostics,
        ok_count,
        warning_count,
        error_count,
    }
}