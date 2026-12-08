# Zero-lift nose pressure drag, Stoney (NASA TR R-100)

**Split:** training

## Source

W. E. Stoney Jr., "Collection of Zero-Lift Drag Data on Bodies of Revolution from Free-Flight Investigations", NASA TR R-100 (1961), NTRS 19630004995, Figure 12 (page 16): (a) free-flight models, configurations 56 to 63, Mach 0.8 to 2.0, with wind-tunnel points (ref. 30, NACA RM A53) and second-order-theory points (ref. 29, Van Dyke's method); (b) wind tunnel (ref. 30), Mach 0.8 to 3.6. The values are not tabulated in the report: digitised from the 600 dpi page images against a drawn grid (calibrated on the printed axes) and stored in `tests/data/stoney_r100_fig12.csv`, from which this file is derived.

## Quantity and mapping

`CD_nose`: the nose pressure drag on its base area at zero lift. The report's shapes map onto the model's as: cone, K = 1 parabola for the tangent ogive (tip angles 18.4 and 18.9 degrees), K = 1/2 parabola, von Karman, ellipsoid; all fineness ratio 3. `kind=flight` is the faired free-flight curve, `wind_tunnel` a ref. 30 point, `theory` a ref. 29 point (second-order theory, not a measurement: `use=reference`, in no statistic).

## Uncertainty

0.004 in `CD,N` on the flat part of a curve (and 0.01 in Mach, not propagated), 0.02 on the steep drag rise between Mach 0.9 and 1.07 where the curves overlap and the dashed line styles are ambiguous. The free-flight `CD,N` is itself the measured total drag less skin friction, base and afterbody-and-fin drag (the report: CD and Mach accurate to 0.01), so it is not a pressure integral to better than that.

## Status

**Circular by construction:** the model's transonic nose-drag table (`aero/tables.rs`) *is* this data, joined to the theory above the Mach number where it applies. It is training: it checks that the table is reproduced, not that the model predicts.
