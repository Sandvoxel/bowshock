# Measured pressures on tangent ogives, Syvertson and Dennis (NACA Report 1328)

**Split:** holdout

## Source

C. A. Syvertson and D. H. Dennis, "A Second-Order Shock-Expansion Method Applicable to Bodies of Revolution Near Zero Lift", NACA Report 1328 (1957), Figure 6 (page 8), NTRS 19930091011; the experiments are ref. 3 of the report (Ames 10- by 14-inch supersonic tunnel, 1-inch-base polished steel models, Reynolds number 0.15e6 to 0.79e6 on the base diameter, laminar). Read by eye from the 300 dpi page image against the printed grid (Cp ticks every 0.04 or 0.1, x/l every 0.2): 0.002 in Cp and 0.01 in x/l; five pressure taps per model (raw readings: `tests/data/syvertson_dennis_fig6.csv`).

## Quantity

`CD_nose` is DERIVED: `integral of Cp d(r^2/R^2)` over the circular-arc ogive profile with Cp linear between the five taps (the pressure drag on the base area), as `nose_validation.rs` computes it. Fineness 3 and 5 at Mach 3.00, 4.24, 5.05.

## Uncertainty

`hypot(0.002, 0.03 CD,N)`: the Cp reading error (the profile integral of `d(r^2/R^2)` is 1) and the integral from five taps (good to about 3 %). The laminar low-Reynolds-number tests carry a viscous pressure rise (boundary-layer displacement) that the inviscid method does not: a systematic difference, not in the uncertainty.

## Split

Holdout: the model's nose method is the authors' second-order shock-expansion *method*, not tuned on their measurements. It is the only measured (not theoretical, not tuned) nose pressure data of the registry. Not a finned configuration.
