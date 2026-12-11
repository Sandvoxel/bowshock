//! Delay drilling: shortening an adjustable motor's delay element (a tool marks the seconds *removed*), and the cut for a flight's optimum.
//! The motor's [`Motor::delays`] are the tool's stops; [`Tool::suggest`] rounds the optimum down, as a real flight reaches apogee sooner.

use bowshock_motors::Motor;

use bowshock_app_core::checks::DELAY_OK;

/// How close a delay must be to a stop to count as on it, s.
const ON_STOP: f64 = 1e-6;

/// The cuts one adjustable motor's drilling tool makes, from the delay it is supplied with.
#[derive(Clone, Debug, PartialEq)]
pub struct Tool {
    /// The delay the motor is supplied with, s.
    pub shipped: f64,
    /// Seconds the tool can remove, ascending from 0 (no drilling).
    removals: Vec<f64>,
}

/// Why a suggestion cannot reach the optimum.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Limit {
    /// The suggestion is the best the tool can do and within reach of the optimum.
    None,
    /// The optimum is earlier than the shortest cut: it would take `needs` s off, more than the tool removes.
    NeedsMore {
        /// Seconds the optimum would need removed from the supplied delay.
        needs: f64,
    },
    /// The optimum is later than the supplied delay: even undrilled the charge fires early; a longer-delay motor is needed.
    TooShort,
}

/// The cut [`Tool::suggest`] picks for an optimum delay.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Suggestion {
    /// Seconds to drill off the supplied delay (0: leave it).
    pub off: f64,
    /// The delay it fires at, s.
    pub fires: f64,
    /// The optimum minus `fires`, s: positive when the charge fires early, negative when late.
    pub early: f64,
    /// Whether the tool reaches the optimum.
    pub limit: Limit,
}

impl Tool {
    /// The tool of `motor` when it is delay-adjustable; `None` for fixed delays. `shipped` is the delay on the motor in hand when
    /// not the longest listed; cuts are measured from it and a cut leaving no delay is dropped.
    pub fn of(motor: &Motor, shipped: Option<f64>) -> Option<Tool> {
        let supplied = motor.shipped_delay()?;
        let shipped = shipped.filter(|s| s.is_finite() && *s > 0.0).unwrap_or(supplied);
        let mut removals: Vec<f64> = motor.delays.iter().map(|d| supplied - d).filter(|r| *r > -ON_STOP && shipped - r > ON_STOP).map(|r| r.max(0.0)).collect();
        removals.sort_by(f64::total_cmp);
        removals.dedup_by(|a, b| (*a - *b).abs() < ON_STOP);
        (!removals.is_empty()).then_some(Tool { shipped, removals })
    }

    /// The delays the tool can set, longest (undrilled) first, s.
    pub fn stops(&self) -> Vec<f64> {
        self.removals.iter().map(|r| self.shipped - r).collect()
    }

    /// The most the tool removes, s.
    pub fn max_off(&self) -> f64 {
        self.removals.last().copied().unwrap_or(0.0)
    }

    /// The shortest delay the tool sets, s.
    pub fn shortest(&self) -> f64 {
        self.shipped - self.max_off()
    }

    /// The amount drilled off when `delay` is one of the tool's stops; `None` between stops or beyond them.
    pub fn off(&self, delay: f64) -> Option<f64> {
        self.removals.iter().copied().find(|r| (self.shipped - r - delay).abs() < ON_STOP)
    }

    /// The next stop from `delay` toward a shorter delay (`more` drilled) or a longer one; `None` at the end of the range.
    pub fn step(&self, delay: f64, more: bool) -> Option<f64> {
        let stops = self.stops();
        if more {
            stops.into_iter().filter(|d| *d < delay - ON_STOP).max_by(f64::total_cmp)
        } else {
            stops.into_iter().filter(|d| *d > delay + ON_STOP).min_by(f64::total_cmp)
        }
    }

    /// The cut for an `optimum` delay (see the module docs for the rule).
    pub fn suggest(&self, optimum: f64) -> Suggestion {
        let ceiling = optimum + DELAY_OK + ON_STOP;
        let fires = self.stops().into_iter().filter(|d| *d <= ceiling).max_by(f64::total_cmp).unwrap_or_else(|| self.shortest());
        let off = self.shipped - fires;
        let early = optimum - fires;
        let limit = if fires > ceiling {
            Limit::NeedsMore { needs: self.shipped - optimum }
        } else if (fires - self.shipped).abs() < ON_STOP && early > DELAY_OK {
            Limit::TooShort
        } else {
            Limit::None
        };
        Suggestion { off, fires, early, limit }
    }
}

#[cfg(test)]
mod tests {
    use bowshock_motors::{Motor, ThrustCurveInfo};

    use super::*;

    /// A motor with `delays`, flagged adjustable or not (a ThrustCurve single-use listing).
    fn motor(maker: &str, kind: &str, flagged: bool, delays: &[f64]) -> Motor {
        let info = ThrustCurveInfo { motor_type: kind.into(), delay_adjustable: flagged, ..Default::default() };
        Motor {
            id: "tc:x".into(),
            thrustcurve: Some(info),
            designation: "X".into(),
            manufacturer: maker.into(),
            common_name: "X".into(),
            diameter: 0.054,
            length: 0.3,
            delays: delays.to_vec(),
            propellant_mass: 0.5,
            total_mass: 1.0,
            points: vec![(0.0, 100.0), (1.0, 0.0)],
            approximated: false,
            comments: vec![],
            offers: vec![],
        }
    }

    fn dms() -> Tool {
        Tool::of(&motor("AeroTech", "SU", true, &[6.0, 8.0, 10.0, 12.0, 14.0]), None).unwrap()
    }

    #[test]
    fn a_14_s_dms_motor_is_drilled_in_2_s_steps_up_to_8_s() {
        let tool = dms();
        assert_eq!((tool.shipped, tool.max_off(), tool.shortest()), (14.0, 8.0, 6.0));
        assert_eq!(tool.stops(), vec![14.0, 12.0, 10.0, 8.0, 6.0]);
        assert_eq!((tool.off(10.0), tool.off(14.0), tool.off(11.0), tool.off(4.0)), (Some(4.0), Some(0.0), None, None));
        // The stepper walks the stops and stops at the ends.
        assert_eq!((tool.step(10.0, true), tool.step(10.0, false)), (Some(8.0), Some(12.0)));
        assert_eq!((tool.step(6.0, true), tool.step(14.0, false)), (None, None));
        // From between stops it goes to the neighbour on that side.
        assert_eq!((tool.step(11.0, true), tool.step(11.0, false)), (Some(10.0), Some(12.0)));
    }

    #[test]
    fn the_cut_is_the_longest_delay_not_more_than_half_a_second_late() {
        let tool = dms();
        // 9.6 s optimum: drill 4 s off the 14 s motor, fires at 10 s, 0.4 s late.
        let s = tool.suggest(9.6);
        assert_eq!((s.off, s.fires, s.limit), (4.0, 10.0, Limit::None));
        assert!((s.early + 0.4).abs() < 1e-9, "{}", s.early);
        // 9.4 s: 10 s would be 0.6 s late, so round down to 8 s (1.4 s early).
        let s = tool.suggest(9.4);
        assert_eq!((s.off, s.fires), (6.0, 8.0));
        assert!((s.early - 1.4).abs() < 1e-9);
        // Exactly on a stop, and right at the half-second tolerance.
        assert_eq!(tool.suggest(12.0).fires, 12.0);
        assert_eq!(tool.suggest(9.5).fires, 10.0);
        // No drilling when the supplied delay is the right one.
        let s = tool.suggest(14.2);
        assert_eq!((s.off, s.fires, s.limit), (0.0, 14.0, Limit::None));
    }

    #[test]
    fn an_optimum_the_tool_cannot_reach_is_flagged() {
        let tool = dms();
        // 3 s would take 11 s off; the tool stops at 8 s off (6 s delay).
        let s = tool.suggest(3.0);
        assert_eq!((s.off, s.fires), (8.0, 6.0));
        assert_eq!(s.limit, Limit::NeedsMore { needs: 11.0 });
        assert!((s.early + 3.0).abs() < 1e-9);
        // 18 s is longer than the motor offers even undrilled.
        let s = tool.suggest(18.0);
        assert_eq!((s.off, s.fires, s.limit), (0.0, 14.0, Limit::TooShort));
    }

    #[test]
    fn only_adjustable_motors_have_a_tool_and_a_recorded_supplied_delay_moves_the_cuts() {
        assert!(Tool::of(&motor("AeroTech", "SU", false, &[5.0, 7.0]), None).is_none());
        assert!(Tool::of(&motor("Loki", "reload", false, &[6.0, 10.0]), None).is_none());
        assert!(Tool::of(&motor("AeroTech", "SU", true, &[]), None).is_none());
        // An RMS reload lists the cuts of the RMS tool: 10 s supplied, 4 s at the shortest.
        let rms = Tool::of(&motor("AeroTech", "reload", false, &[4.0, 6.0, 8.0, 10.0]), None).unwrap();
        assert_eq!((rms.shipped, rms.shortest()), (10.0, 4.0));
        // A flyer with a 14 s motor from the same list: the same 0/2/4/6 s cuts from 14 s.
        let longer = Tool::of(&motor("AeroTech", "reload", false, &[4.0, 6.0, 8.0, 10.0]), Some(14.0)).unwrap();
        assert_eq!(longer.stops(), vec![14.0, 12.0, 10.0, 8.0]);
        assert_eq!(longer.suggest(9.6).off, 4.0);
        // A Cesaroni Pro38 has irregular cuts: 0, 3, 5, 7 and 9 s off a 12 s delay.
        let pro = Tool::of(&motor("Cesaroni", "reload", true, &[3.0, 5.0, 7.0, 9.0, 12.0]), None).unwrap();
        assert_eq!(pro.stops(), vec![12.0, 9.0, 7.0, 5.0, 3.0]);
        assert_eq!(pro.suggest(8.0).fires, 7.0);
    }
}
