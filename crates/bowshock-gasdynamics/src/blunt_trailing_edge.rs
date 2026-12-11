//! Base drag of the blunt trailing edge of a wing or fin section (a thickened or cut-off trailing edge of height `h`), referenced to the
//! base area `h x span`, from published two-dimensional base-drag data. Subsonic and supersonic branches are joined by a bridge.
//!
//! # Subsonic: Hoerner, *Fluid-Dynamic Drag* (1965), ch. III, "Drag due to blunt trailing edges", eq. 39 and fig. 39
//!
//! `C_DB = 0.135 / (C_fB)^(1/3)` with `C_fB = C_Ds c / h` the viscous (friction) drag of the section, on the chord, over the trailing-edge
//! height: the thicker the boundary layer ahead of the edge relative to the step, the smaller the suction. `C_Ds` is the section's friction
//! drag coefficient `2 C_f (1 + 2 t/c)` (Hoerner's profile form). Fig. 39 collects airfoil sections with blunt trailing edges (Junkers, AVA,
//! Tokyo, Muenchen, DVL, NACA and ARC sections, `C_fB` from about 0.03 to 1.6) and shows the curve `0.14 / C_fB^(1/3)` through them (the
//! text prints 0.135, eq. 39; the sheet-metal joints without a vortex street follow `0.10 / C_fB^(1/3)`). The figure is cited, not
//! digitised: the closed form is the source's own. The data cover `C_fB` 0.03-1.6; the argument is clamped to that range.
//!
//! # Supersonic: E. S. Love, NACA TN 3819 (1957), fig. 5, two-dimensional airfoils with turbulent boundary layers
//!
//! Love's fig. 5 plots the base pressure coefficient `P_B = Cp_b` of two-dimensional blunt bases against the free-stream Mach number 1-4
//! (fully turbulent boundary layer ahead of the base; "once a fully turbulent boundary layer exists ahead of the base, the variation in base
//! pressure with increasing Reynolds number is small", p. 3). It carries two estimates from the peak-pressure-rise analogy: the basic curve
//! "from `P_r`" and the curve "from `P_r + 0.06`" (p. 7: "slightly lower base pressures"), and the hatched band of the experimental
//! compilation of his ref. 25 (blunt-trailing-edge wings of finite span, Mach 1.15-3.1), which lies between the two. The drag coefficient on
//! the base area is `-Cp_b`.
//!
//! *Digitising.* The figure (NTRS scan 19930084517, page 36 of the PDF) was read from the 2262 x 3094 px scan: the gridlines (0.04 in `Cp`,
//! 0.2 in Mach) were located automatically and both estimate curves were read at 0.2 Mach steps against a calibrated overlay (see
//! `LOVE_BASIC` and `LOVE_UPPER`); reading uncertainty about +-0.005 in `Cp` (line width and the overlapping hatching), +-0.01 near Mach
//! 1.0-1.4 where the two dashed curves cross the hatched band. The coefficient used is the mean of the two estimates, smoothed with a
//! four-term fit in `1/M` (rms 0.002, at most 0.005 from the readings) and tabulated at the 0.2 Mach grid: it follows the centre of the experimental
//! band, the spread of the data about it being +-0.015 to +-0.03 (3 to 8 %). Below Mach 1 the curve is clamped; above Mach 4, beyond the
//! figure, the ratio to the vacuum limit `2/(gamma M^2)` is held at its Mach 4 value (0.70, the ratio is constant to within 0.01 from Mach
//! 2.4 to 4).
//!
//! # Bridge
//!
//! Hoerner (ch. XVI, p. 16-11) finds for two-dimensional sections no constant transonic base-drag level: the base drag has a "supersonic
//! character" and rises through Mach 1; Love's theory and data begin at Mach 1.0 and 1.15. Between Mach 0.9, where the subsonic relation
//! is taken to hold (Hoerner's p. 3-22: the subsonic results hold to Mach 0.7-0.9), and Mach 1.15, where the data begin, the two are
//! joined by a cubic smoothstep: **own estimate** (no published curve was found for this range).

use crate::GAMMA;

/// Coefficient of Hoerner eq. 39.
const HOERNER_K: f64 = 0.135;
/// Range of the data of Hoerner fig. 39 in `C_fB`.
const C_FB_RANGE: (f64, f64) = (0.03, 1.6);
/// Mach number up to which the subsonic relation is used, and from which the supersonic data are used.
const BRIDGE: (f64, f64) = (0.9, 1.15);

/// Smoothed `-Cp_b` of Love's fig. 5 at Mach 1.0, 1.2, ..., 4.0 (`MACH_STEP` apart).
const LOVE_TABLE: [f64; 16] = [0.4764, 0.4139, 0.3533, 0.3002, 0.2557, 0.2189, 0.1885, 0.1634, 0.1425, 0.1250, 0.1102, 0.0977, 0.0870, 0.0778, 0.0698, 0.0629];
const MACH_STEP: f64 = 0.2;

/// Raw readings of Love's basic curve ("from `P_r`") of fig. 5 at Mach 1.0, 1.2, ..., 4.0 (`-Cp_b`).
#[cfg(test)]
const LOVE_BASIC: [f64; 16] = [0.446, 0.397, 0.335, 0.2815, 0.2415, 0.2085, 0.184, 0.1594, 0.139, 0.1252, 0.107, 0.0933, 0.0812, 0.0718, 0.0641, 0.0574];
/// Raw readings of Love's upper curve ("from `P_r + 0.06`") of fig. 5 (`-Cp_b`); the 0.318 is a reading, not 1/pi.
#[cfg(test)]
#[allow(clippy::approx_constant)]
const LOVE_UPPER: [f64; 16] = [0.505, 0.44, 0.361, 0.318, 0.271, 0.226, 0.200, 0.1676, 0.148, 0.1313, 0.111, 0.099, 0.0904, 0.0836, 0.075, 0.0675];

/// Vacuum limit of the base pressure coefficient, `-2/(gamma M^2)`, as a positive number.
fn vacuum(mach: f64) -> f64 {
    2.0 / (GAMMA * mach * mach)
}

/// Base drag coefficient `-Cp_b` of a two-dimensional blunt base with a turbulent boundary layer at Mach `mach` (Love, NACA TN 3819 fig. 5,
/// see the module docs): linear in the table of 0.2 Mach steps over Mach 1-4, the value at Mach 1 below it, and the Mach 4 fraction of the
/// vacuum limit above it.
pub fn supersonic_base_drag(mach: f64) -> f64 {
    let last = LOVE_TABLE.len() - 1;
    let top = 1.0 + MACH_STEP * last as f64;
    if mach >= top {
        return LOVE_TABLE[last] / vacuum(top) * vacuum(mach);
    }
    let u = (mach.max(1.0) - 1.0) / MACH_STEP;
    let i = (u.floor() as usize).min(last - 1);
    LOVE_TABLE[i] + (LOVE_TABLE[i + 1] - LOVE_TABLE[i]) * (u - i as f64)
}

/// Subsonic base drag coefficient `0.135 / C_fB^(1/3)` of a blunt trailing edge (Hoerner eq. 39), `c_fb = C_Ds c / h` the section's friction
/// drag over the trailing-edge height (clamped to the range 0.03-1.6 of the data).
pub fn subsonic_base_drag(c_fb: f64) -> f64 {
    HOERNER_K / c_fb.clamp(C_FB_RANGE.0, C_FB_RANGE.1).cbrt()
}

/// Base drag coefficient (on the base area `h x span`) of the blunt trailing edge of a section at Mach `mach`, `c_fb = C_Ds c / h` its viscous
/// forebody coefficient (see the module docs): Hoerner's relation to Mach 0.9, Love's curve from Mach 1.15, and a cubic smoothstep between.
pub fn blunt_trailing_edge_drag(mach: f64, c_fb: f64) -> f64 {
    let sup = supersonic_base_drag(mach);
    if mach >= BRIDGE.1 {
        return sup;
    }
    let sub = subsonic_base_drag(c_fb);
    if mach <= BRIDGE.0 {
        return sub;
    }
    let x = (mach - BRIDGE.0) / (BRIDGE.1 - BRIDGE.0);
    let s = x * x * (3.0 - 2.0 * x);
    sub + (sup - sub) * s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_is_the_smoothed_mean_of_the_two_readings() {
        for i in 0..LOVE_TABLE.len() {
            let mean = 0.5 * (LOVE_BASIC[i] + LOVE_UPPER[i]);
            assert!((LOVE_TABLE[i] - mean).abs() < 0.006, "Mach {}: {} vs mean {mean}", 1.0 + MACH_STEP * i as f64, LOVE_TABLE[i]);
        }
    }

    #[test]
    fn supersonic_curve_is_monotone_and_below_vacuum() {
        let mut prev = f64::INFINITY;
        for k in 0..=800 {
            let m = 1.0 + k as f64 * 0.01;
            let c = supersonic_base_drag(m);
            assert!(c < prev && c > 0.0, "Mach {m}");
            assert!(c < vacuum(m) || m <= 1.0, "Mach {m}: {c} above vacuum {}", vacuum(m));
            prev = c;
        }
    }

    #[test]
    fn supersonic_curve_is_continuous_at_the_end_of_the_table() {
        assert!((supersonic_base_drag(4.0 - 1e-9) - supersonic_base_drag(4.0 + 1e-9)).abs() < 1e-8);
        assert!((supersonic_base_drag(8.0) / vacuum(8.0) - supersonic_base_drag(4.0) / vacuum(4.0)).abs() < 1e-12);
    }

    #[test]
    fn hoerner_relation_follows_its_closed_form() {
        for c_fb in [0.05, 0.4, 1.0] {
            assert!((subsonic_base_drag(c_fb) - 0.135 / c_fb.powf(1.0 / 3.0)).abs() < 1e-14);
        }
        // fig. 39 at C_fB = 0.4: the curve passes through 0.18-0.19
        assert!((subsonic_base_drag(0.4) - 0.183).abs() < 0.002);
        // the data range clamps the argument
        assert_eq!(subsonic_base_drag(1e-6), subsonic_base_drag(0.03));
        assert_eq!(subsonic_base_drag(50.0), subsonic_base_drag(1.6));
    }

    #[test]
    fn trailing_edge_drag_is_continuous_through_the_transonic_range() {
        for c_fb in [0.1, 0.5, 1.2] {
            let mut prev = blunt_trailing_edge_drag(0.5, c_fb);
            assert_eq!(prev, subsonic_base_drag(c_fb));
            for k in 1..=3000 {
                let m = 0.5 + k as f64 * 0.001;
                let c = blunt_trailing_edge_drag(m, c_fb);
                assert!((c - prev).abs() < 0.01, "jump at Mach {m}: {prev} -> {c}");
                prev = c;
            }
            assert_eq!(blunt_trailing_edge_drag(1.15, c_fb), supersonic_base_drag(1.15));
            assert_eq!(blunt_trailing_edge_drag(2.0, c_fb), supersonic_base_drag(2.0));
        }
    }
}
