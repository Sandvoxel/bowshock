//! Supersonic pressure drag and lift of noses and afterbodies: the Taylor-Maccoll cone and the shock-expansion method.
//! Cone flow after Taylor and Maccoll (1933); curved profiles after Syvertson and Dennis (NACA Rep. 1328, 1957).

mod afterbody;
mod carry_over;
mod cone;
mod shock_expansion;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(super) use afterbody::afterbody_pressure_cd;
pub(super) use afterbody::afterbody_tables;
pub(super) use carry_over::{carry_over_table, cone_cna, smootherstep};
pub(super) use shock_expansion::{nose_cd, Profile};
