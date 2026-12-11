//! Formulas: a field of one part computed from fields of other parts, as an [`Expr`] over numbers and [`FieldRef`]s; SI throughout.
//! [`crate::Rocket::apply_formulas`] evaluates them in dependency order after each edit; a cycle is refused, a deleted referent keeps the last value.

mod field_ref;
mod formula;
#[cfg(test)]
mod tests;
mod text;
mod units;

use std::fmt;

use crate::Dim;

pub use field_ref::FieldRef;
pub(crate) use field_ref::{dim_from_key, dim_key};
pub use formula::{Formula, FormulaError, FormulaStatus, Value};

/// What a dimension measures, so a formula cannot add a length to an angle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// Metres.
    Length,
    /// Radians.
    Angle,
    /// A plain number (a nose shape parameter).
    Scalar,
}

impl Kind {
    /// The lower-case noun used in messages.
    fn noun(self) -> &'static str {
        match self {
            Kind::Length => "length",
            Kind::Angle => "angle",
            Kind::Scalar => "plain number",
        }
    }
}

/// What `dim` measures.
pub fn dim_kind(dim: Dim) -> Kind {
    match dim {
        Dim::Cant | Dim::Angle => Kind::Angle,
        Dim::Shape | Dim::BayRods => Kind::Scalar,
        _ => Kind::Length,
    }
}

/// A binary operator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// `+`
    Add,
    /// `-`
    Sub,
    /// `*`
    Mul,
    /// `/`
    Div,
}

impl Op {
    fn symbol(self) -> char {
        match self {
            Op::Add => '+',
            Op::Sub => '-',
            Op::Mul => '*',
            Op::Div => '/',
        }
    }

    fn precedence(self) -> u8 {
        match self {
            Op::Add | Op::Sub => 1,
            Op::Mul | Op::Div => 2,
        }
    }
}

/// An expression over numbers and references to other fields.
#[derive(Clone, Debug, PartialEq)]
pub enum Expr {
    /// A literal.
    Num(f64),
    /// The value of a field of a part.
    Ref(FieldRef),
    /// Unary minus.
    Neg(Box<Expr>),
    /// `lhs op rhs`.
    Bin(Box<Expr>, Op, Box<Expr>),
}

/// Why an expression is wrong.
#[derive(Clone, Debug, PartialEq)]
pub enum ExprError {
    /// The text does not parse (message, byte offset).
    Syntax(String, usize),
    /// The units do not work out ("Can't add a length and an angle.").
    Units(String),
}

impl fmt::Display for ExprError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExprError::Syntax(m, _) | ExprError::Units(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ExprError {}

/// Why an expression has no value.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EvalError {
    /// A reference whose part (or dimension) does not exist.
    Broken(FieldRef),
    /// Division by zero.
    DivideByZero,
    /// An overflow.
    NotFinite,
}

impl fmt::Display for EvalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EvalError::Broken(r) => write!(f, "Part {} has no {}", r.part, dim_key(r.dim)),
            EvalError::DivideByZero => f.write_str("Division by zero"),
            EvalError::NotFinite => f.write_str("Result is not a finite number"),
        }
    }
}

impl std::error::Error for EvalError {}

impl Expr {
    /// The references in the expression, in order of appearance, without repeats.
    pub fn refs(&self) -> Vec<FieldRef> {
        fn walk(e: &Expr, out: &mut Vec<FieldRef>) {
            match e {
                Expr::Num(_) => {}
                Expr::Ref(r) => {
                    if !out.contains(r) {
                        out.push(*r);
                    }
                }
                Expr::Neg(inner) => walk(inner, out),
                Expr::Bin(l, _, r) => {
                    walk(l, out);
                    walk(r, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(self, &mut out);
        out
    }

    /// The value, with `get` supplying each referenced field (`None` for one that does not exist).
    pub fn eval(&self, get: &dyn Fn(FieldRef) -> Option<f64>) -> Result<f64, EvalError> {
        let v = match self {
            Expr::Num(v) => *v,
            Expr::Ref(r) => get(*r).ok_or(EvalError::Broken(*r))?,
            Expr::Neg(e) => -e.eval(get)?,
            Expr::Bin(l, op, r) => {
                let (a, b) = (l.eval(get)?, r.eval(get)?);
                match op {
                    Op::Add => a + b,
                    Op::Sub => a - b,
                    Op::Mul => a * b,
                    Op::Div if b == 0.0 => return Err(EvalError::DivideByZero),
                    Op::Div => a / b,
                }
            }
        };
        if v.is_finite() {
            Ok(v)
        } else {
            Err(EvalError::NotFinite)
        }
    }
}
