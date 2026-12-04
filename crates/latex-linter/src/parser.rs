use crate::ast::Expr;

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Symbol(String),
    Func(String),
    Frac,
    Sqrt,
    Plus,
    Minus,
    Star,
    Slash,
    Caret,
    Underscore,
    LParen,
    RParen,
    LBrace,
    RBrace,
}

/// Commands that alter mathematical semantics and cannot be safely ignored or treated as scalar symbols.
const UNSUPPORTED_SEMANTIC_COMMANDS: &[&str] = &[
    "int", "iint", "iiint", "oint", "sum", "prod", "lim", "partial", "nabla", "grad", "div",
    "curl", "det", "matrix", "pmatrix", "bmatrix",
];

fn tokenize_latex(input: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    let mut tokens = Vec::new();

    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() || c == '&' {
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
            '_' => {
                tokens.push(Token::Underscore);
                i += 1;
            }
            '(' | '[' => {
                tokens.push(Token::LParen);
                i += 1;
            }
            ')' | ']' => {
                tokens.push(Token::RParen);
                i += 1;
            }
            '{' => {
                tokens.push(Token::LBrace);
                i += 1;
            }
            '}' => {
                tokens.push(Token::RBrace);
                i += 1;
            }
            '0'..='9' | '.' => {
                let start = i;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '.') {
                    i += 1;
                }
                let s: String = chars[start..i].iter().collect();
                let n: f64 = s.parse().map_err(|_| format!("Geçersiz sayı: '{}'", s))?;
                tokens.push(Token::Number(n));
            }
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                if !chars[i].is_ascii_alphabetic() {
                    i += 1;
                    continue;
                }
                let start = i;
                while i < chars.len() && chars[i].is_ascii_alphabetic() {
                    i += 1;
                }
                let cmd: String = chars[start..i].iter().collect();
                if UNSUPPORTED_SEMANTIC_COMMANDS.contains(&cmd.as_str()) {
                    return Err(format!(
                        "Desteklenmeyen matematiksel operatör '\\{}': anlam kaybını önlemek için otomatik atlanmadı",
                        cmd
                    ));
                }
                match cmd.as_str() {
                    "frac" | "dfrac" | "tfrac" => tokens.push(Token::Frac),
                    "sqrt" => tokens.push(Token::Sqrt),
                    "cdot" | "times" => tokens.push(Token::Star),
                    "sin" | "cos" | "tan" | "exp" | "ln" | "log" => tokens.push(Token::Func(cmd)),
                    "left" | "right" | "quad" | "qquad" | "displaystyle" | "mathrm" | "mathbf"
                    | "vec" | "hat" => {
                        // Purely visual formatting macro
                    }
                    "varepsilon" => tokens.push(Token::Symbol("\\epsilon".into())),
                    "varphi" => tokens.push(Token::Symbol("\\phi".into())),
                    other => tokens.push(Token::Symbol(format!("\\{}", other))),
                }
            }
            ch if ch.is_ascii_alphabetic() => {
                tokens.push(Token::Symbol(ch.to_string()));
                i += 1;
            }
            other => return Err(format!("Desteklenmeyen LaTeX karakteri: '{}'", other)),
        }
    }

    Ok(tokens)
}

fn can_start_implicit_mul(tok: &Token) -> bool {
    matches!(
        tok,
        Token::Number(_)
            | Token::Symbol(_)
            | Token::Func(_)
            | Token::Frac
            | Token::Sqrt
            | Token::LParen
    )
}

struct LatexParser {
    tokens: Vec<Token>,
    pos: usize,
}

impl LatexParser {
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

    fn parse_expr(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_term()?;
        while let Some(tok) = self.peek() {
            match tok {
                Token::Plus => {
                    self.next();
                    let rhs = self.parse_term()?;
                    lhs = Expr::Add(Box::new(lhs), Box::new(rhs));
                }
                Token::Minus => {
                    self.next();
                    let rhs = self.parse_term()?;
                    lhs = Expr::Sub(Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_term(&mut self) -> Result<Expr, String> {
        let mut lhs = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Token::Star) => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = Expr::Mul(Box::new(lhs), Box::new(rhs));
                }
                Some(Token::Slash) => {
                    self.next();
                    let rhs = self.parse_unary()?;
                    lhs = Expr::Div(Box::new(lhs), Box::new(rhs));
                }
                Some(tok) if can_start_implicit_mul(tok) => {
                    let rhs = self.parse_power()?;
                    lhs = Expr::Mul(Box::new(lhs), Box::new(rhs));
                }
                _ => break,
            }
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, String> {
        if let Some(Token::Minus) = self.peek() {
            self.next();
            let v = self.parse_unary()?;
            return Ok(Expr::Neg(Box::new(v)));
        }
        if let Some(Token::Plus) = self.peek() {
            self.next();
            return self.parse_unary();
        }
        self.parse_power()
    }

    fn parse_power(&mut self) -> Result<Expr, String> {
        let base = self.parse_atom()?;
        if let Some(Token::Caret) = self.peek() {
            self.next();
            let exp = self.parse_group_or_atom()?;
            if let Expr::Symbol(ref s) = base {
                if s == "e" {
                    return Ok(Expr::Func("exp".into(), Box::new(exp)));
                }
            }
            return Ok(Expr::Pow(Box::new(base), Box::new(exp)));
        }
        Ok(base)
    }

    fn parse_braced_group(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Token::LBrace) => {
                let e = self.parse_expr()?;
                match self.next() {
                    Some(Token::RBrace) => Ok(e),
                    _ => Err("Kapanmamış '{' grubu".into()),
                }
            }
            _ => Err("'{' bekleniyordu".into()),
        }
    }

    fn parse_group_or_atom(&mut self) -> Result<Expr, String> {
        if let Some(Token::LBrace) = self.peek() {
            self.parse_braced_group()
        } else if let Some(Token::Minus) = self.peek() {
            self.next();
            Ok(Expr::Neg(Box::new(self.parse_atom()?)))
        } else {
            self.parse_atom()
        }
    }

    fn read_subscript_text(&mut self) -> Result<String, String> {
        match self.next() {
            Some(Token::LBrace) => {
                let mut sub = String::new();
                while let Some(tok) = self.next() {
                    match tok {
                        Token::RBrace => return Ok(sub),
                        Token::Symbol(s) => sub.push_str(&s),
                        Token::Number(n) => sub.push_str(&format!("{}", n)),
                        _ => {}
                    }
                }
                Err("Alt indiste kapanmamış '{'".into())
            }
            Some(Token::Symbol(s)) => Ok(s),
            Some(Token::Number(n)) => Ok(format!("{}", n)),
            _ => Err("'_' sonrasında geçersiz alt indis".into()),
        }
    }

    fn parse_atom(&mut self) -> Result<Expr, String> {
        match self.next() {
            Some(Token::Number(n)) => Ok(Expr::Number(n)),
            Some(Token::Symbol(mut name)) => {
                if let Some(Token::Underscore) = self.peek() {
                    self.next();
                    let sub = self.read_subscript_text()?;
                    name = format!("{}_{}", name, sub);
                }
                Ok(Expr::Symbol(name))
            }
            Some(Token::Frac) => {
                let num = self.parse_group_or_atom()?;
                let den = self.parse_group_or_atom()?;
                Ok(Expr::Div(Box::new(num), Box::new(den)))
            }
            Some(Token::Sqrt) => {
                let inner = self.parse_group_or_atom()?;
                Ok(Expr::Sqrt(Box::new(inner)))
            }
            Some(Token::Func(fname)) => {
                let fn_power = if let Some(Token::Caret) = self.peek() {
                    self.next();
                    Some(self.parse_group_or_atom()?)
                } else {
                    None
                };

                let arg = match self.peek() {
                    Some(Token::LParen) => {
                        self.next();
                        let e = self.parse_expr()?;
                        match self.next() {
                            Some(Token::RParen) => e,
                            _ => return Err(format!("\\{}( parantezi kapatılmamış", fname)),
                        }
                    }
                    Some(Token::LBrace) => self.parse_braced_group()?,
                    _ => self.parse_power()?,
                };

                let call = Expr::Func(fname, Box::new(arg));
                if let Some(p) = fn_power {
                    Ok(Expr::Pow(Box::new(call), Box::new(p)))
                } else {
                    Ok(call)
                }
            }
            Some(Token::LParen) => {
                let inner = self.parse_expr()?;
                match self.next() {
                    Some(Token::RParen) => Ok(inner),
                    _ => Err("Kapanmamış '(' parantezi".into()),
                }
            }
            Some(Token::LBrace) => {
                let inner = self.parse_expr()?;
                match self.next() {
                    Some(Token::RBrace) => Ok(inner),
                    _ => Err("Kapanmamış '{' grubu".into()),
                }
            }
            Some(tok) => Err(format!("Beklenmeyen LaTeX öğesi: {:?}", tok)),
            None => Err("Eksik ifade sonu".into()),
        }
    }
}

pub fn parse_latex_expr(input: &str) -> Result<Expr, String> {
    let tokens = tokenize_latex(input)?;
    if tokens.is_empty() {
        return Err("Boş matematik ifadesi".into());
    }
    let mut parser = LatexParser { tokens, pos: 0 };
    let expr = parser.parse_expr()?;
    if parser.pos < parser.tokens.len() {
        return Err("İfadenin sonunda işlenemeyen fazlalık karakterler var".into());
    }
    Ok(expr)
}
