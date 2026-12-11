//! Unit checking of an [`Expr`] and its conversion between a field's display unit and SI.

use super::{dim_kind, Expr, ExprError, Kind, Op};

/// What a sub-expression is, for the unit check.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ty {
    /// A bare literal: takes the unit its neighbour has.
    Free,
    /// A plain number (a ratio, a factor).
    Scalar,
    /// A quantity of this kind.
    Of(Kind),
}

/// Which unit literals are in where they stand: a plain number, or the quantity of the field with this factor.
#[derive(Clone, Copy, Debug)]
enum Want {
    Scalar,
    Unit(f64),
    /// The unit of a quantity of this kind, which the field is not: a literal here cannot be converted.
    Unknown(Kind),
}

impl Expr {
    fn infer(&self) -> Result<Ty, ExprError> {
        let units = |m: String| Err(ExprError::Units(m));
        Ok(match self {
            Expr::Num(_) => Ty::Free,
            Expr::Ref(r) => Ty::Of(dim_kind(r.dim)),
            Expr::Neg(e) => e.infer()?,
            Expr::Bin(l, op, r) => {
                let (a, b) = (l.infer()?, r.infer()?);
                match (op, a, b) {
                    (Op::Add | Op::Sub, Ty::Free, t) | (Op::Add | Op::Sub, t, Ty::Free) => t,
                    (Op::Add | Op::Sub, Ty::Scalar, Ty::Scalar) => Ty::Scalar,
                    (Op::Add | Op::Sub, Ty::Of(x), Ty::Of(y)) if x == y => Ty::Of(x),
                    (Op::Add | Op::Sub, Ty::Of(x), Ty::Of(y)) => return units(format!("Can't add a {} and a {}.", x.noun(), y.noun())),
                    (Op::Add | Op::Sub, Ty::Of(x), Ty::Scalar) | (Op::Add | Op::Sub, Ty::Scalar, Ty::Of(x)) => {
                        return units(format!("Can't add a plain number to a {}.", x.noun()))
                    }
                    (Op::Mul, Ty::Of(x), Ty::Of(_)) => return units(format!("Can't multiply two values with units ({}).", x.noun())),
                    (Op::Mul, Ty::Of(x), _) | (Op::Mul, _, Ty::Of(x)) => Ty::Of(x),
                    (Op::Mul, Ty::Scalar, Ty::Scalar) => Ty::Scalar,
                    (Op::Mul, _, _) => Ty::Free,
                    (Op::Div, Ty::Of(x), Ty::Of(y)) if x == y => Ty::Scalar,
                    (Op::Div, Ty::Of(x), Ty::Of(y)) => return units(format!("Can't divide a {} by a {}.", x.noun(), y.noun())),
                    (Op::Div, _, Ty::Of(x)) => return units(format!("Can't divide a number by a {}.", x.noun())),
                    (Op::Div, t, _) => t,
                }
            }
        })
    }

    /// The expression with literals that stand for a `target`-kind quantity scaled by `factor` (`si_per_unit`, or its inverse to go back).
    /// Literals that are factors or divisors stay; `Err` if the units do not work out or the result is not of the `target` kind.
    pub fn scaled(&self, target: Kind, factor: f64) -> Result<Expr, ExprError> {
        let ty = self.infer()?;
        let ok = match ty {
            Ty::Free => true,
            Ty::Scalar => target == Kind::Scalar,
            Ty::Of(k) => k == target,
        };
        if !ok {
            return Err(ExprError::Units(match ty {
                Ty::Scalar => format!("The result is a ratio, not a {}.", target.noun()),
                Ty::Of(k) => format!("The result is a {}, not a {}.", k.noun(), target.noun()),
                Ty::Free => String::new(),
            }));
        }
        let want = if target == Kind::Scalar { Want::Scalar } else { Want::Unit(factor) };
        self.scale(target, factor, want)
    }

    fn scale(&self, target: Kind, factor: f64, want: Want) -> Result<Expr, ExprError> {
        // What a literal beside a part of type `t` stands for: the unit of what it sits next to, `outer` when it has no say.
        let beside = |t: Ty, outer: Want| -> Want {
            match t {
                Ty::Free => outer,
                Ty::Scalar | Ty::Of(Kind::Scalar) => Want::Scalar,
                Ty::Of(k) if k == target => Want::Unit(factor),
                Ty::Of(k) => Want::Unknown(k),
            }
        };
        Ok(match self {
            Expr::Num(v) => Expr::Num(match want {
                Want::Scalar => *v,
                Want::Unit(f) => v * f,
                Want::Unknown(k) => return Err(ExprError::Units(format!("Give the number next to a {} a unit.", k.noun()))),
            }),
            Expr::Ref(r) => Expr::Ref(*r),
            Expr::Neg(e) => Expr::Neg(Box::new(e.scale(target, factor, want)?)),
            Expr::Bin(l, op, r) => {
                let (tl, tr) = (l.infer()?, r.infer()?);
                let (wl, wr) = match op {
                    Op::Add | Op::Sub => {
                        let w = match (tl, tr) {
                            (Ty::Of(_), _) => beside(tl, want),
                            (_, Ty::Of(_)) => beside(tr, want),
                            (Ty::Scalar, _) | (_, Ty::Scalar) => Want::Scalar,
                            _ => want,
                        };
                        (w, w)
                    }
                    Op::Mul => match (tl, tr) {
                        (Ty::Of(_), _) => (beside(tl, want), Want::Scalar),
                        (_, Ty::Of(_)) => (Want::Scalar, beside(tr, want)),
                        (Ty::Scalar, Ty::Scalar) => (Want::Scalar, Want::Scalar),
                        (Ty::Scalar, _) => (Want::Scalar, want),
                        _ => (want, Want::Scalar),
                    },
                    Op::Div => (beside(tl, want), if matches!(tr, Ty::Of(_)) { beside(tr, want) } else { Want::Scalar }),
                };
                Expr::Bin(Box::new(l.scale(target, factor, wl)?), *op, Box::new(r.scale(target, factor, wr)?))
            }
        })
    }
}
