use crate::graph::{DerivedStep, UncertaintyGraph};
use phys_core::constants::{C, EPSILON_0, E_CHARGE, G, H, HBAR, K_B, MU_0, M_E, M_P, N_A};
use phys_core::Dimension;
use std::collections::BTreeSet;
use std::f64::consts::{E, PI};

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Ident(String),
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    LParen,
    RParen,
}

fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        match c {
            '+' => {
                tokens.push(Token::Plus);
                i += 1;
            }
            '-' => {
                tokens.push(Token::Minus);
                i += 1;
            }
            '*' => {
                tokens.push(Token::Star);
                i += 1;
            }
            '/' => {
                tokens.push(Token::Slash);
                i += 1;
            }
            '^' => {
                tokens.push(Token::Caret);
                i += 1;
            }
            '(' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                    i += 1;
                    if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                        i += 1;
                    }
                    while i < chars.len() && chars[i].is_ascii_digit() {
                        i += 1;
                    }
                }
                let s: String = chars[start..i].iter().collect();
                let val: f64 = s
                    .parse()
                    .map_err(|_| format!("Geçersiz sayı sabiti: '{}'", s))?;
                tokens.push(Token::Number(val));
            }
            c if c.is_ascii_alphabetic() || c == '_' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                tokens.push(Token::Ident(s));
            }
            other => return Err(format!("Beklenmeyen karakter: '{}'", other)),
        }
    }

    Ok(tokens)
}

fn lookup_builtin_constant(name: &str) -> Option<(f64, Dimension)> {
    match name {
        "pi" => Some((PI, Dimension::DIMENSIONLESS)),
        "e" => Some((E, Dimension::DIMENSIONLESS)),
        "c" => Some((C.value(), C.dimension())),
        "h" => Some((H.value(), H.dimension())),
        "hbar" => Some((HBAR.value(), HBAR.dimension())),
        "k_B" => Some((K_B.value(), K_B.dimension())),
        "e_charge" => Some((E_CHARGE.value(), E_CHARGE.dimension())),
        "eps0" => Some((EPSILON_0.value(), EPSILON_0.dimension())),
        "mu0" => Some((MU_0.value(), MU_0.dimension())),
        "G" => Some((G.value(), G.dimension())),
        "N_A" => Some((N_A.value(), N_A.dimension())),
        "m_e" => Some((M_E.value(), M_E.dimension())),
        "m_p" => Some((M_P.value(), M_P.dimension())),
        _ => None,
    }
}

struct Parser<'a> {
    tokens: Vec<Token>,
    pos: usize,
    graph: &'a mut UncertaintyGraph,
    deps: BTreeSet<String>,
}

impl<'a> Parser<'a> {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn parse_expr(&mut self) -> Result<usize, String> {
        let mut lhs = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    let rhs = self.parse_term()?;
                    lhs = self.graph.add_add(lhs, rhs)?;
                }
                Token::Minus => {
                    self.next();
                    let rhs = self.parse_term()?;
                    lhs = self.graph.add_sub(lhs, rhs)?;
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<usize, String> {
        let mut lhs = self.parse_unary()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Star => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = self.graph.add_mul(lhs, rhs);
                }
                Token::Slash => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = self.graph.add_div(lhs, rhs);
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<usize, String> {
        if let Some(Token::Minus) = self.peek() {
            self.next();
            let v = self.parse_unary()?;
            return Ok(self.graph.add_neg(v));
        }
        if let Some(Token::Plus) = self.peek() {
            self.next();
            return self.parse_unary();
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<usize, String> {
        let base = self.parse_primary()?;
        if let Some(Token::Caret) = self.peek() {
            self.next();
            let exp = self.parse_unary()?;
            return self.graph.add_pow(base, exp);
        }
        Ok(base)
    }

    fn parse_primary(&mut self) -> Result<usize, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(self.graph.add_const(n, Dimension::DIMENSIONLESS)),
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err("Kapanmamış parantez '('".to_string()),
                }
            }
            Some(Token::Ident(name)) => {
                if let Some(Token::LParen) = self.peek() {
                    self.next();
                    let arg = self.parse_expr()?;
                    match self.next() {
                        Some(Token::RParen) => self.graph.add_unary_fn(&name, arg),
                        _ => Err(format!("'{}(' fonksiyon parantezi kapatılmamış", name)),
                    }
                } else if let Some(&inp_idx) = self.graph.input_map.get(&name) {
                    self.deps.insert(name);
                    Ok(self.graph.inputs[inp_idx].node_id)
                } else if let Some(&node_id) = self.graph.derived_map.get(&name) {
                    self.deps.insert(name);
                    Ok(node_id)
                } else if let Some((val, dim)) = lookup_builtin_constant(&name) {
                    Ok(self.graph.add_const(val, dim))
                } else {
                    Err(format!("Tanımsız sembol: '{}'", name))
                }
            }
            Some(tok) => Err(format!("Beklenmeyen ifade öğesi: {:?}", tok)),
            None => Err("Beklenmeyen ifade sonu".to_string()),
        }
    }
}

/// Tek bir `hedef = ifade` satırını grafiğe ekler.
pub fn add_formula_step(
    graph: &mut UncertaintyGraph,
    name: &str,
    expression: &str,
) -> Result<usize, String> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err("Formül hedef adı boş olamaz".to_string());
    }
    let tokens = tokenize(expression)?;
    if tokens.is_empty() {
        return Err(format!("'{}' için boş ifade", trimmed_name));
    }

    let mut parser = Parser {
        tokens,
        pos: 0,
        graph,
        deps: BTreeSet::new(),
    };
    let node_id = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err(format!(
            "'{}' ifadesinde işlenmemiş fazlalık token var",
            trimmed_name
        ));
    }
    let deps: Vec<String> = parser.deps.into_iter().collect();

    graph.nodes[node_id].label = Some(trimmed_name.to_string());
    graph.derived_map.insert(trimmed_name.to_string(), node_id);
    graph.steps.push(DerivedStep {
        name: trimmed_name.to_string(),
        expression: expression.trim().to_string(),
        node_id,
        depends_on: deps,
    });
    Ok(node_id)
}

/// Çok satırlı formül metnini (`var = expr` satırları) sırayla grafiğe yükler.
pub fn parse_formula_script(graph: &mut UncertaintyGraph, script: &str) -> Result<(), String> {
    for (line_no, raw_line) in script.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let (lhs, rhs) = line.split_once('=').ok_or_else(|| {
            format!(
                "Satır {}: 'değişken = ifade' formatı bekleniyor -> '{}'",
                line_no + 1,
                line
            )
        })?;
        add_formula_step(graph, lhs, rhs)
            .map_err(|e| format!("Satır {} ({}): {}", line_no + 1, lhs.trim(), e))?;
    }
    Ok(())
}
