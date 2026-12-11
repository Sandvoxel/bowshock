use std::fmt;

use super::*;

/// Expression AST. Numbers are in the display unit of the field being edited: the parser has already converted any
/// unit suffix into that unit.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    /// A literal number.
    Num(f64),
    /// A reference to another value, from a `{id}` token. The id is opaque to this module.
    Ref(String),
    /// Unary minus.
    Neg(Box<Expr>),
    /// A binary operation.
    BinOp(Box<Expr>, Op, Box<Expr>),
}

/// Binary operators.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    /// Addition.
    Add,
    /// Subtraction.
    Sub,
    /// Multiplication.
    Mul,
    /// Division.
    Div,
}

/// A syntax error with the byte offset in the input where it was detected.
#[derive(Debug, Clone, PartialEq)]
pub struct ParseError {
    /// User-presentable description.
    pub message: String,
    /// Byte offset into the parsed text.
    pub position: usize,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Why an expression could not be evaluated.
#[derive(Debug, Clone, PartialEq)]
pub enum EvalError {
    /// A `{id}` reference that the resolver does not know.
    UnknownRef(String),
    /// Division by zero.
    DivideByZero,
    /// The result overflowed or was otherwise not a finite number.
    NotFinite,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::UnknownRef(id) => write!(f, "Unknown reference '{id}'"),
            EvalError::DivideByZero => f.write_str("Division by zero"),
            EvalError::NotFinite => f.write_str("Result is not a finite number"),
        }
    }
}

impl std::error::Error for EvalError {}

/// Re-expresses `expr`, a value in unit `from`, in unit `to`. Literals fold into a single number.
fn convert(expr: Expr, from: &Unit, to: &Unit) -> Expr {
    if from.to_si == to.to_si && from.offset == to.offset {
        return expr;
    }
    if let Expr::Num(v) = expr {
        return Expr::Num(to.from_si(from.to_si(v)));
    }
    let scaled = Expr::BinOp(Box::new(expr), Op::Mul, Box::new(Expr::Num(from.to_si / to.to_si)));
    let shift = (from.offset - to.offset) / to.to_si;
    if shift == 0.0 {
        scaled
    } else {
        Expr::BinOp(Box::new(scaled), Op::Add, Box::new(Expr::Num(shift)))
    }
}

/// True for characters that continue a unit word (so `3 meters` is not read as `3 m` followed by `eters`).
fn is_unit_letter(c: char) -> bool {
    c.is_alphabetic() || c == '°'
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
    quantity: Quantity,
    unit: &'a Unit,
}

impl Parser<'_> {
    fn err<T>(&self, message: String, position: usize) -> Result<T, ParseError> {
        Err(ParseError { message, position })
    }

    fn rest(&self) -> &str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) {
        if let Some(c) = self.peek() {
            self.pos += c.len_utf8();
        }
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    fn unexpected<T>(&self) -> Result<T, ParseError> {
        match self.peek() {
            Some(c) => self.err(format!("Unexpected '{c}' at position {}", self.pos), self.pos),
            None => self.err("Unexpected end of expression".to_string(), self.src.len()),
        }
    }

    fn expr(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.term()?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('+') => Op::Add,
                Some('-' | '−') => Op::Sub,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.term()?;
            lhs = Expr::BinOp(Box::new(lhs), op, Box::new(rhs));
        }
    }

    fn term(&mut self) -> Result<Expr, ParseError> {
        let mut lhs = self.unary()?;
        loop {
            self.skip_ws();
            let op = match self.peek() {
                Some('*' | '×') => Op::Mul,
                Some('/' | '÷') => Op::Div,
                _ => return Ok(lhs),
            };
            self.bump();
            let rhs = self.unary()?;
            lhs = Expr::BinOp(Box::new(lhs), op, Box::new(rhs));
        }
    }

    fn unary(&mut self) -> Result<Expr, ParseError> {
        self.skip_ws();
        match self.peek() {
            Some('-' | '−') => {
                self.bump();
                Ok(Expr::Neg(Box::new(self.unary()?)))
            }
            Some('+') => {
                self.bump();
                self.unary()
            }
            _ => self.primary(),
        }
    }

    fn primary(&mut self) -> Result<Expr, ParseError> {
        self.skip_ws();
        match self.peek() {
            Some(c) if c.is_ascii_digit() || c == '.' => self.number_with_units(),
            Some('(') => {
                let open = self.pos;
                self.bump();
                let inner = self.expr()?;
                self.skip_ws();
                if self.peek() != Some(')') {
                    return self.err("Missing ')'".to_string(), self.src.len().max(open));
                }
                self.bump();
                match self.suffix()? {
                    Some(index) => Ok(convert(inner, &self.quantity.units()[index], self.unit)),
                    None => Ok(inner),
                }
            }
            Some('{') => {
                let open = self.pos;
                let Some(len) = self.rest().find('}') else {
                    return self.err("Unclosed '{'".to_string(), open);
                };
                let id = self.rest()[1..len].trim().to_string();
                if id.is_empty() {
                    return self.err(format!("Empty reference at position {open}"), open);
                }
                self.pos += len + 1;
                Ok(Expr::Ref(id))
            }
            _ => self.unexpected(),
        }
    }

    /// A number, optionally with a unit suffix, optionally followed by more suffixed numbers that add (`5ft 3in`).
    fn number_with_units(&mut self) -> Result<Expr, ParseError> {
        let first = self.number()?;
        let Some(index) = self.suffix()? else {
            return Ok(Expr::Num(first));
        };
        let units = self.quantity.units();
        let mut total = convert(Expr::Num(first), &units[index], self.unit);
        loop {
            let save = self.pos;
            self.skip_ws();
            if !self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                self.pos = save;
                return Ok(total);
            }
            let start = self.pos;
            let value = self.number()?;
            let Some(index) = self.suffix()? else {
                return self.err(format!("Missing unit for '{}' at position {start}", &self.src[start..self.pos]), start);
            };
            let part = convert(Expr::Num(value), &units[index], self.unit);
            total = Expr::BinOp(Box::new(total), Op::Add, Box::new(part));
        }
    }

    fn number(&mut self) -> Result<f64, ParseError> {
        let start = self.pos;
        let bytes = self.src.as_bytes();
        let mut end = start;
        let mut digits = 0;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            end += 1;
            digits += 1;
        }
        if end < bytes.len() && bytes[end] == b'.' {
            end += 1;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
                digits += 1;
            }
        }
        if digits == 0 {
            return self.unexpected();
        }
        if end < bytes.len() && (bytes[end] == b'e' || bytes[end] == b'E') {
            let mut e = end + 1;
            if e < bytes.len() && (bytes[e] == b'+' || bytes[e] == b'-') {
                e += 1;
            }
            if e < bytes.len() && bytes[e].is_ascii_digit() {
                while e < bytes.len() && bytes[e].is_ascii_digit() {
                    e += 1;
                }
                end = e;
            }
        }
        let text = &self.src[start..end];
        match text.parse::<f64>() {
            Ok(v) if v.is_finite() => {
                self.pos = end;
                Ok(v)
            }
            _ => self.err(format!("Number '{text}' out of range at position {start}"), start),
        }
    }

    /// Parses an optional unit suffix (after optional whitespace) and returns its index in `quantity.units()`.
    /// Consumes nothing when there is no suffix. Letters that are not a unit of this quantity are an error.
    fn suffix(&mut self) -> Result<Option<usize>, ParseError> {
        let save = self.pos;
        self.skip_ws();
        let start = self.pos;
        let rest = &self.src[start..];
        let Some(first) = rest.chars().next() else {
            self.pos = save;
            return Ok(None);
        };
        let mut found = self.match_unit(rest, false).or_else(|| self.match_unit(rest, true));
        if let Some((len, _)) = found {
            // Whole-word match: `3 meters` must not read as `3 m` + `eters`.
            if rest[..len].chars().next_back().is_some_and(is_unit_letter) && rest[len..].chars().next().is_some_and(is_unit_letter) {
                found = None;
            }
        }
        if let Some((len, index)) = found {
            self.pos = start + len;
            return Ok(Some(index));
        }
        if is_unit_letter(first) || first == 'µ' {
            let len = rest.find(|c: char| !(is_unit_letter(c) || c == 'µ')).unwrap_or(rest.len());
            return self.err(format!("Unknown unit '{}' for {:?}", &rest[..len], self.quantity), start);
        }
        if matches!(first, '"' | '\'' | '%' | '″' | '′') {
            return self.err(format!("Unknown unit '{first}' for {:?}", self.quantity), start);
        }
        self.pos = save;
        Ok(None)
    }

    /// Longest unit symbol or alias that `rest` starts with, as `(byte length, unit index)`.
    fn match_unit(&self, rest: &str, ignore_case: bool) -> Option<(usize, usize)> {
        let starts = |candidate: &str| -> bool {
            if ignore_case {
                let mut chars = rest.chars();
                candidate.chars().all(|c| chars.next().is_some_and(|r| r.to_lowercase().eq(c.to_lowercase())))
            } else {
                rest.starts_with(candidate)
            }
        };
        let byte_len = |candidate: &str| -> usize {
            if ignore_case {
                rest.chars().take(candidate.chars().count()).map(char::len_utf8).sum()
            } else {
                candidate.len()
            }
        };
        let symbols = self.quantity.units().iter().enumerate().map(|(i, u)| (u.symbol, i));
        let aliases = self.quantity.aliases().iter().copied();
        symbols.chain(aliases).filter(|(text, _)| starts(text)).map(|(text, i)| (byte_len(text), i)).max_by_key(|&(len, _)| len)
    }
}

/// Parses `text` into an [`Expr`] for a field showing `quantity` in `unit`: `+ - * /`, parentheses, unary minus, decimals,
/// `{ref}` tokens and unit suffixes (`3in`, `1' 2"` adds, `(2+3)in` converts the group). Unsuffixed numbers are already in `unit`.
pub fn parse_expr(text: &str, quantity: Quantity, unit: &Unit) -> Result<Expr, ParseError> {
    if text.trim().is_empty() {
        return Err(ParseError { message: "Empty expression".to_string(), position: 0 });
    }
    let mut parser = Parser { src: text, pos: 0, quantity, unit };
    let expr = parser.expr()?;
    parser.skip_ws();
    if parser.pos < text.len() {
        return parser.unexpected();
    }
    Ok(expr)
}

/// Evaluates `expr`; `resolve` returns referenced values in the field's display unit. Fails on an unresolved reference,
/// division by zero or a non-finite result.
pub fn eval(expr: &Expr, resolve: &dyn Fn(&str) -> Option<f64>) -> Result<f64, EvalError> {
    let value = match expr {
        Expr::Num(v) => *v,
        Expr::Ref(id) => resolve(id).ok_or_else(|| EvalError::UnknownRef(id.clone()))?,
        Expr::Neg(inner) => -eval(inner, resolve)?,
        Expr::BinOp(lhs, op, rhs) => {
            let a = eval(lhs, resolve)?;
            let b = eval(rhs, resolve)?;
            match op {
                Op::Add => a + b,
                Op::Sub => a - b,
                Op::Mul => a * b,
                Op::Div if b == 0.0 => return Err(EvalError::DivideByZero),
                Op::Div => a / b,
            }
        }
    };
    if value.is_finite() {
        Ok(value)
    } else {
        Err(EvalError::NotFinite)
    }
}

/// All references in `expr`, in order of appearance, without duplicates (for dependency tracking and cycle detection).
#[cfg(test)]
pub fn refs(expr: &Expr) -> Vec<String> {
    fn walk(expr: &Expr, out: &mut Vec<String>) {
        match expr {
            Expr::Num(_) => {}
            Expr::Ref(id) => {
                if !out.contains(id) {
                    out.push(id.clone());
                }
            }
            Expr::Neg(inner) => walk(inner, out),
            Expr::BinOp(lhs, _, rhs) => {
                walk(lhs, out);
                walk(rhs, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(expr, &mut out);
    out
}

/// One-shot: parses and evaluates `text` for a field showing `unit`, returning SI. `resolve_si` supplies references in SI;
/// errors are user-presentable strings.
pub fn parse_quantity(text: &str, quantity: Quantity, unit: &Unit, resolve_si: &dyn Fn(&str) -> Option<f64>) -> Result<f64, String> {
    let expr = parse_expr(text, quantity, unit).map_err(|e| e.to_string())?;
    let shown = eval(&expr, &|id| resolve_si(id).map(|si| unit.from_si(si))).map_err(|e| e.to_string())?;
    Ok(unit.to_si(shown))
}

/// The kind of value a formula can compute for a field showing `quantity` (`None` for the quantities no dimension has).
pub fn formula_kind(quantity: Quantity) -> Option<bowshock_model::Kind> {
    match quantity {
        Quantity::Length => Some(bowshock_model::Kind::Length),
        Quantity::Angle => Some(bowshock_model::Kind::Angle),
        Quantity::Scalar | Quantity::Count => Some(bowshock_model::Kind::Scalar),
        _ => None,
    }
}

/// Parses `text` typed in a field showing `quantity` in `unit` as a document formula: `{name#id.key}` bind to part ids and
/// numbers become SI. Errors are user-presentable.
pub fn parse_formula(text: &str, quantity: Quantity, unit: &Unit) -> Result<bowshock_model::Expr, String> {
    use bowshock_model::{Expr as Model, FieldRef, Op as ModelOp};
    fn convert(e: &Expr) -> Result<Model, String> {
        Ok(match e {
            Expr::Num(v) => Model::Num(*v),
            Expr::Ref(token) => Model::Ref(FieldRef::from_token(token).ok_or_else(|| format!("Unknown reference '{token}'"))?.0),
            Expr::Neg(inner) => Model::Neg(Box::new(convert(inner)?)),
            Expr::BinOp(l, op, r) => {
                let op = match op {
                    Op::Add => ModelOp::Add,
                    Op::Sub => ModelOp::Sub,
                    Op::Mul => ModelOp::Mul,
                    Op::Div => ModelOp::Div,
                };
                Model::Bin(Box::new(convert(l)?), op, Box::new(convert(r)?))
            }
        })
    }
    let kind = formula_kind(quantity).ok_or_else(|| "This value cannot be a formula".to_string())?;
    let parsed = parse_expr(text, quantity, unit).map_err(|e| e.to_string())?;
    convert(&parsed)?.scaled(kind, unit.to_si).map_err(|e| e.to_string())
}

/// The text of a stored formula as it is edited in a field showing `quantity` in `unit`: references as tokens with the name
/// `name(part)` gives, numbers in `unit`. `None` if the formula does not fit the quantity.
pub fn formula_text(expr: &bowshock_model::Expr, quantity: Quantity, unit: &Unit, name: &dyn Fn(bowshock_model::PartId) -> Option<String>) -> Option<String> {
    let kind = formula_kind(quantity)?;
    Some(expr.scaled(kind, 1.0 / unit.to_si).ok()?.to_text(name))
}
