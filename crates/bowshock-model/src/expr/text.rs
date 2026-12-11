//! Text form of an expression, `0.5 * {body_tube#3.od} + 0.002`: SI numbers and `{name#id.key}` references (only id and key are read back).

use std::fmt;

use super::{Expr, ExprError, FieldRef, Op};
use crate::PartId;

impl Expr {
    /// The text form, with each reference token carrying the name `name(part)` gives (a part that is not known gets none).
    pub fn to_text(&self, name: &dyn Fn(PartId) -> Option<String>) -> String {
        let mut out = String::new();
        self.write_text(&mut out, 0, name);
        out
    }

    fn write_text(&self, out: &mut String, parent: u8, name: &dyn Fn(PartId) -> Option<String>) {
        match self {
            Expr::Num(v) => out.push_str(&format!("{v}")),
            Expr::Ref(r) => {
                out.push('{');
                out.push_str(&r.token(&name(r.part).unwrap_or_default()));
                out.push('}');
            }
            Expr::Neg(e) => {
                out.push('-');
                if matches!(**e, Expr::Bin(..)) {
                    out.push('(');
                    e.write_text(out, 0, name);
                    out.push(')');
                } else {
                    e.write_text(out, 3, name);
                }
            }
            Expr::Bin(l, op, r) => {
                let p = op.precedence();
                let wrap = p < parent;
                if wrap {
                    out.push('(');
                }
                l.write_text(out, p, name);
                out.push(' ');
                out.push(op.symbol());
                out.push(' ');
                // The right operand of an operator of the same rank keeps its parentheses, so the text reads back as the same tree.
                r.write_text(out, p + 1, name);
                if wrap {
                    out.push(')');
                }
            }
        }
    }

    /// Reads the text form (SI numbers, `{name#id.key}` references; `+ - * /`, parentheses, unary minus).
    pub fn parse(text: &str) -> Result<Expr, ExprError> {
        let mut p = TextParser { src: text, pos: 0 };
        let e = p.expr()?;
        p.skip_ws();
        if p.pos < text.len() {
            return p.fail("Unexpected text");
        }
        Ok(e)
    }
}

impl fmt::Display for Expr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_text(&|_| None))
    }
}

struct TextParser<'a> {
    src: &'a str,
    pos: usize,
}

impl TextParser<'_> {
    fn fail<T>(&self, message: &str) -> Result<T, ExprError> {
        Err(ExprError::Syntax(message.to_string(), self.pos))
    }

    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.pos += self.peek().map_or(0, char::len_utf8);
        }
    }

    fn expr(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.term()?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('+') => Op::Add,
                Some('-') => Op::Sub,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            lhs = Expr::Bin(Box::new(lhs), op, Box::new(self.term()?));
        }
    }

    fn term(&mut self) -> Result<Expr, ExprError> {
        let mut lhs = self.unary()?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('*') => Op::Mul,
                Some('/') => Op::Div,
                _ => return Ok(lhs),
            };
            self.pos += 1;
            lhs = Expr::Bin(Box::new(lhs), op, Box::new(self.unary()?));
        }
    }

    fn unary(&mut self) -> Result<Expr, ExprError> {
        self.skip_ws();
        match self.peek() {
            Some('-') => {
                self.pos += 1;
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some('(') => {
                self.pos += 1;
                let inner = self.expr()?;
                self.skip_ws();
                if self.peek() != Some(')') {
                    return self.fail("Missing ')'");
                }
                self.pos += 1;
                Ok(inner)
            }
            Some('{') => {
                let Some(len) = self.src[self.pos..].find('}') else {
                    return self.fail("Unclosed '{'");
                };
                let token = &self.src[self.pos + 1..self.pos + len];
                let Some((r, _)) = FieldRef::from_token(token) else {
                    return self.fail("Not a reference");
                };
                self.pos += len + 1;
                Ok(Expr::Ref(r))
            }
            Some(c) if c.is_ascii_digit() || c == '.' => {
                let rest = &self.src[self.pos..];
                let mut end = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
                // An exponent: `1e-7`.
                if rest[end..].starts_with(['e', 'E']) {
                    let tail = &rest[end + 1..];
                    let sign = usize::from(tail.starts_with(['+', '-']));
                    let digits = tail[sign..].find(|c: char| !c.is_ascii_digit()).unwrap_or(tail.len() - sign);
                    if digits > 0 {
                        end += 1 + sign + digits;
                    }
                }
                match rest[..end].parse::<f64>() {
                    Ok(v) if v.is_finite() => {
                        self.pos += end;
                        Ok(Expr::Num(v))
                    }
                    _ => self.fail("Not a number"),
                }
            }
            _ => self.fail("Expected a number or a reference"),
        }
    }
}
