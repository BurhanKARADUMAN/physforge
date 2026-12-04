use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Number(f64),
    Symbol(String),
    Add(Box<Expr>, Box<Expr>),
    Sub(Box<Expr>, Box<Expr>),
    Mul(Box<Expr>, Box<Expr>),
    Div(Box<Expr>, Box<Expr>),
    Neg(Box<Expr>),
    Pow(Box<Expr>, Box<Expr>),
    Sqrt(Box<Expr>),
    Func(String, Box<Expr>),
}

impl Expr {
    pub fn collect_symbols(&self, out: &mut BTreeSet<String>) {
        match self {
            Expr::Number(_) => {}
            Expr::Symbol(s) => {
                out.insert(s.clone());
            }
            Expr::Add(a, b)
            | Expr::Sub(a, b)
            | Expr::Mul(a, b)
            | Expr::Div(a, b)
            | Expr::Pow(a, b) => {
                a.collect_symbols(out);
                b.collect_symbols(out);
            }
            Expr::Neg(a) | Expr::Sqrt(a) | Expr::Func(_, a) => {
                a.collect_symbols(out);
            }
        }
    }

    pub fn eval_numeric(&self, env: &std::collections::HashMap<String, f64>) -> Option<f64> {
        let v = match self {
            Expr::Number(n) => *n,
            Expr::Symbol(s) => match s.as_str() {
                "pi" | "\\pi" => std::f64::consts::PI,
                _ => *env.get(s)?,
            },
            Expr::Add(a, b) => a.eval_numeric(env)? + b.eval_numeric(env)?,
            Expr::Sub(a, b) => a.eval_numeric(env)? - b.eval_numeric(env)?,
            Expr::Mul(a, b) => a.eval_numeric(env)? * b.eval_numeric(env)?,
            Expr::Div(a, b) => {
                let d = b.eval_numeric(env)?;
                if d.abs() < 1e-15 {
                    return None;
                }
                a.eval_numeric(env)? / d
            }
            Expr::Neg(a) => -a.eval_numeric(env)?,
            Expr::Pow(a, b) => {
                let base = a.eval_numeric(env)?;
                let exp = b.eval_numeric(env)?;
                if (exp - exp.round()).abs() < 1e-12 && exp.abs() <= 20.0 {
                    base.powi(exp.round() as i32)
                } else {
                    if base < 0.0 {
                        return None;
                    }
                    base.powf(exp)
                }
            }
            Expr::Sqrt(a) => {
                let val = a.eval_numeric(env)?;
                if val < 0.0 {
                    return None;
                }
                val.sqrt()
            }
            Expr::Func(name, a) => {
                let val = a.eval_numeric(env)?;
                match name.as_str() {
                    "sin" => val.sin(),
                    "cos" => val.cos(),
                    "tan" => val.tan(),
                    "exp" => val.exp(),
                    "ln" => {
                        if val <= 0.0 {
                            return None;
                        }
                        val.ln()
                    }
                    "log" => {
                        if val <= 0.0 {
                            return None;
                        }
                        val.log10()
                    }
                    "abs" => val.abs(),
                    _ => return None,
                }
            }
        };
        if v.is_finite() {
            Some(v)
        } else {
            None
        }
    }
}
