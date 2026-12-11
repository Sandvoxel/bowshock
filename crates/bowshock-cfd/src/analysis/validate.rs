//! Input checks shared by the legacy and 3D routes of [`Analysis::run`].

use super::Analysis;
use crate::engine::meshing::Wake;
use crate::error::Error;
use crate::spec::MotorSpec;

/// Errors unless `mach` is finite and in `range`; `what` closes the message.
pub(super) fn check_mach(mach: f64, range: (f64, f64), what: &str) -> Result<(), Error> {
    if !(mach.is_finite() && (range.0..=range.1).contains(&mach)) {
        return Err(Error::InvalidInput(format!("Mach number {mach} is outside [{}, {}]{what}", range.0, range.1)));
    }
    Ok(())
}

impl Analysis {
    /// The `grid_mach` of [`Analysis::grid_mach`], when set, lies in the Mach range of a zero-incidence condition.
    pub(super) fn check_grid_mach(&self) -> Result<(), Error> {
        if let Some(m) = self.grid_mach {
            if !(m.is_finite() && (super::MACH_RANGE.0..=super::MACH_RANGE.1).contains(&m)) {
                return Err(Error::InvalidInput(format!("grid Mach number {m} is outside [{}, {}]", super::MACH_RANGE.0, super::MACH_RANGE.1)));
            }
        }
        Ok(())
    }

    pub(super) fn check_reference_diameter(&self) -> Result<(), Error> {
        if !(self.d_ref.is_finite() && self.d_ref > 0.0) {
            return Err(Error::InvalidInput(format!("reference diameter {} must be finite and > 0", self.d_ref)));
        }
        Ok(())
    }

    pub(super) fn check_roughness_range(&self) -> Result<(), Error> {
        if !(self.roughness_m.is_finite() && self.roughness_m >= 0.0 && self.roughness_m < 0.01 * self.d_nose) {
            return Err(Error::InvalidInput(format!(
                "roughness {} m must be finite, >= 0 and below 1% of the nose diameter ({} m)",
                self.roughness_m,
                0.01 * self.d_nose
            )));
        }
        Ok(())
    }

    /// The motor needs the base wake and a dimensional body and must fit the base.
    pub(super) fn check_motor(&self, m: &MotorSpec) -> Result<(), Error> {
        if self.wake == Some(Wake::Sting) {
            return Err(Error::InvalidInput("motor-on analysis needs the base wake".into()));
        }
        if !self.dimensional {
            return Err(Error::InvalidInput("motor-on analysis needs a dimensional BodySpec".into()));
        }
        m.validate(self.body.base_radius() * 2.0 * self.d_nose)?;
        Ok(())
    }
}
