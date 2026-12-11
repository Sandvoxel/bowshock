//! Formulas stored in the document, their file form, and the [`Rocket`] methods that set and evaluate them.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;

use serde::{Deserialize, Serialize};

use super::{dim_from_key, dim_key, dim_kind, EvalError, Expr, ExprError, FieldRef};
use crate::{Dim, PartId, Rocket};

/// Most passes [`Rocket::apply_formulas`] makes while a write to one field moves another (a diameter carried to a neighbour).
const MAX_PASSES: usize = 6;

/// The value of a field: a plain number or a formula.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    /// A number.
    Plain(f64),
    /// A formula.
    Expr(Expr),
}

/// A formula in the document: the field it computes, the expression, and the names its references had when it was written (so
/// a reference to a deleted part can still be shown).
#[derive(Clone, Debug, PartialEq)]
pub struct Formula {
    /// The field the formula computes.
    pub target: FieldRef,
    /// The expression, in SI.
    pub expr: Expr,
    /// The last known name of each referenced part.
    pub names: BTreeMap<PartId, String>,
}

/// The file form of a [`Formula`].
#[derive(Serialize, Deserialize)]
struct FormulaRepr {
    part: PartId,
    dim: String,
    expr: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    names: BTreeMap<PartId, String>,
}

impl Serialize for Formula {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let name = |p: PartId| self.names.get(&p).cloned();
        FormulaRepr { part: self.target.part, dim: dim_key(self.target.dim), expr: self.expr.to_text(&name), names: self.names.clone() }.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Formula {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let repr = FormulaRepr::deserialize(d)?;
        let dim = dim_from_key(&repr.dim).ok_or_else(|| D::Error::custom(format!("unknown dimension '{}'", repr.dim)))?;
        let expr = Expr::parse(&repr.expr).map_err(D::Error::custom)?;
        Ok(Formula { target: FieldRef { part: repr.part, dim }, expr, names: repr.names })
    }
}

/// Why a formula was not accepted.
#[derive(Clone, Debug, PartialEq)]
pub enum FormulaError {
    /// The target part has no such dimension, or the formula refers to one that does not exist.
    NoSuchField(FieldRef),
    /// `referenced` already depends on `target` (or is it): the formula would make a field depend on itself.
    Circular {
        /// The field the formula is for.
        target: FieldRef,
        /// The referenced field that already uses it.
        referenced: FieldRef,
    },
    /// The expression has no value now.
    Eval(EvalError),
    /// The units of the expression do not work out.
    Units(String),
}

impl fmt::Display for FormulaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FormulaError::NoSuchField(r) => write!(f, "Part {} has no {}", r.part, dim_key(r.dim)),
            FormulaError::Circular { .. } => f.write_str("Circular reference"),
            FormulaError::Eval(e) => e.fmt(f),
            FormulaError::Units(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for FormulaError {}

/// Whether a formula can be evaluated.
#[derive(Clone, Debug, PartialEq)]
pub enum FormulaStatus {
    /// Every reference resolves.
    Ok,
    /// These references point at parts (or dimensions) that no longer exist; the field keeps its last valid value.
    Broken(Vec<FieldRef>),
}

impl Rocket {
    /// The formulas of the document, in the order they were written.
    pub fn formulas(&self) -> &[Formula] {
        &self.formulas
    }

    /// The formula that computes `dim` of `part`, if it has one.
    pub fn formula(&self, part: PartId, dim: Dim) -> Option<&Formula> {
        self.formulas.iter().find(|f| f.target == FieldRef { part, dim })
    }

    /// The value of `dim` of `part`: its formula if it has one, else the number. `None` if the part has no such dimension.
    pub fn value(&self, part: PartId, dim: Dim) -> Option<Value> {
        let plain = self.dim(part, dim)?;
        Some(self.formula(part, dim).map_or(Value::Plain(plain), |f| Value::Expr(f.expr.clone())))
    }

    /// The fields whose formulas refer to `dim` of `part`.
    pub fn dependants(&self, part: PartId, dim: Dim) -> Vec<FieldRef> {
        let source = FieldRef { part, dim };
        self.formulas.iter().filter(|f| f.expr.refs().contains(&source)).map(|f| f.target).collect()
    }

    /// Whether every reference of the formula on `dim` of `part` resolves (`Ok` for a field without a formula).
    pub fn formula_status(&self, part: PartId, dim: Dim) -> FormulaStatus {
        let Some(f) = self.formula(part, dim) else {
            return FormulaStatus::Ok;
        };
        let broken: Vec<FieldRef> = f.expr.refs().into_iter().filter(|r| self.dim(r.part, r.dim).is_none()).collect();
        if broken.is_empty() {
            FormulaStatus::Ok
        } else {
            FormulaStatus::Broken(broken)
        }
    }

    /// The name a formula remembers for `part`, else its name in the document, else `None`.
    pub fn formula_name(&self, formula: &Formula, part: PartId) -> Option<String> {
        self.part_label(part).or_else(|| formula.names.get(&part).cloned())
    }

    /// Whether `from` depends on `to`, directly or through other formulas (a field depends on itself).
    fn depends_on(&self, from: FieldRef, to: FieldRef) -> bool {
        let mut seen: BTreeSet<(PartId, String)> = BTreeSet::new();
        let mut stack = vec![from];
        while let Some(at) = stack.pop() {
            if at == to {
                return true;
            }
            if !seen.insert((at.part, dim_key(at.dim))) {
                continue;
            }
            if let Some(f) = self.formula(at.part, at.dim) {
                stack.extend(f.expr.refs());
            }
        }
        false
    }

    /// Makes `dim` of `part` the formula `expr` (SI) and applies it, replacing any it had. Refused, document unchanged, if the field or a
    /// reference does not exist, a reference already depends on this field (a cycle), or the expression has no value.
    pub fn set_formula(&mut self, part: PartId, dim: Dim, expr: Expr) -> Result<(), FormulaError> {
        let target = FieldRef { part, dim };
        if self.dim(part, dim).is_none() {
            return Err(FormulaError::NoSuchField(target));
        }
        let kind = dim_kind(dim);
        if let Err(ExprError::Units(m)) = expr.scaled(kind, 1.0) {
            return Err(FormulaError::Units(m));
        }
        for r in expr.refs() {
            if self.dim(r.part, r.dim).is_none() {
                return Err(FormulaError::NoSuchField(r));
            }
            if self.depends_on(r, target) {
                return Err(FormulaError::Circular { target, referenced: r });
            }
        }
        expr.eval(&|r| self.dim(r.part, r.dim)).map_err(FormulaError::Eval)?;
        let names = expr.refs().into_iter().filter_map(|r| self.kind_of(r.part).map(|p| (r.part, p.name()))).collect();
        self.formulas.retain(|f| f.target != target);
        self.formulas.push(Formula { target, expr, names });
        self.apply_formulas();
        Ok(())
    }

    /// Turns the formula of `dim` of `part` into a plain number (the value it has now). Returns whether there was one.
    pub fn clear_formula(&mut self, part: PartId, dim: Dim) -> bool {
        let before = self.formulas.len();
        self.formulas.retain(|f| f.target != FieldRef { part, dim });
        self.formulas.len() != before
    }

    /// The order to evaluate the formulas in: every formula after the formulas of the fields it refers to. Formulas caught in a
    /// cycle (only a hand-edited file can have one) are left out.
    fn formula_order(&self) -> Vec<usize> {
        let index: HashMap<FieldRef, usize> = self.formulas.iter().enumerate().map(|(i, f)| (f.target, i)).collect();
        // 0 unvisited, 1 in progress, 2 done.
        let mut state = vec![0u8; self.formulas.len()];
        let mut order = Vec::with_capacity(self.formulas.len());
        fn visit(i: usize, rocket: &Rocket, index: &HashMap<FieldRef, usize>, state: &mut [u8], order: &mut Vec<usize>) -> bool {
            match state[i] {
                2 => return true,
                1 => return false,
                _ => {}
            }
            state[i] = 1;
            let mut acyclic = true;
            for r in rocket.formulas[i].expr.refs() {
                if let Some(&j) = index.get(&r) {
                    acyclic &= visit(j, rocket, index, state, order);
                }
            }
            state[i] = 2;
            if acyclic {
                order.push(i);
            }
            acyclic
        }
        for i in 0..self.formulas.len() {
            visit(i, self, &index, &mut state, &mut order);
        }
        order
    }

    /// Evaluates every formula in topological order and writes the results, limited as [`set_dim`](Self::set_dim) limits them; a formula
    /// with a broken reference or no value is skipped (its field keeps its last value). Refreshes remembered names; call after every edit.
    pub fn apply_formulas(&mut self) {
        if self.formulas.is_empty() {
            return;
        }
        let order = self.formula_order();
        for _ in 0..MAX_PASSES {
            let mut moved = false;
            for &i in &order {
                let (target, expr) = (self.formulas[i].target, self.formulas[i].expr.clone());
                let Ok(value) = expr.eval(&|r| self.dim(r.part, r.dim)) else {
                    continue;
                };
                let Some(current) = self.dim(target.part, target.dim) else {
                    continue;
                };
                if (current - value).abs() <= 1e-12 * value.abs().max(1.0) {
                    continue;
                }
                if self.set_dim(target.part, target.dim, value).is_some() && self.dim(target.part, target.dim).is_some_and(|now| now != current) {
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        for i in 0..self.formulas.len() {
            for r in self.formulas[i].expr.refs() {
                if let Some(name) = self.part_label(r.part) {
                    if self.formulas[i].names.get(&r.part) != Some(&name) {
                        self.formulas[i].names.insert(r.part, name);
                    }
                }
            }
        }
    }

    /// Drops the formulas of parts that no longer exist (call after an edit that is not a drag).
    pub fn prune_formulas(&mut self) {
        let keep: Vec<bool> = self.formulas.iter().map(|f| self.dim(f.target.part, f.target.dim).is_some()).collect();
        let mut keep = keep.into_iter();
        self.formulas.retain(|_| keep.next().unwrap_or(true));
    }

    /// Makes loaded formulas consistent: one per field, none for a field that does not exist, none in a cycle.
    pub(crate) fn repair_formulas(&mut self) {
        let mut seen: BTreeSet<(PartId, String)> = BTreeSet::new();
        let formulas = std::mem::take(&mut self.formulas);
        self.formulas = formulas
            .into_iter()
            .filter(|f| f.expr.scaled(dim_kind(f.target.dim), 1.0).is_ok())
            .filter(|f| self.dim(f.target.part, f.target.dim).is_some() && seen.insert((f.target.part, dim_key(f.target.dim))))
            .collect();
        let ordered: BTreeSet<usize> = self.formula_order().into_iter().collect();
        let mut i = 0;
        self.formulas.retain(|_| {
            i += 1;
            ordered.contains(&(i - 1))
        });
        self.apply_formulas();
    }
}
