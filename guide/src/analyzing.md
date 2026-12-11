# Analysis

![Analyze: the minimum-diameter rocket's stability and drag against Mach](images/analyze-aero.png)

The Analyze screen studies the rocket without flying it. Choose an analysis on the left; the plots in the middle share one
crosshair, and the values under it are listed on the right. Any change to the rocket or the conditions recomputes in the background.

## The analyses

| Analysis | Shows |
| --- | --- |
| **Aerodynamics** | the stability margin, CP and CG, and drag against Mach number |
| **Stability** | margin, CP, CG and normal force against angle of attack, at one Mach number |
| **Drag breakdown** | drag against Mach, split into skin friction, pressure, base, fins and the rest |
| **Altitude** | the same Mach sweep at several altitudes, to show how thinner air changes drag and stability |
| **Fin flutter** | the margin against fin flutter along the flight, for each fin set |
| **Dispersion** | where 50, 100 or 200 slightly different flights land, and the spread of apogee and speed |

![Fin flutter along the flight of the minimum-diameter rocket](images/analyze-flutter.png)

## Method and conditions

| Method | What it uses |
| --- | --- |
| **Extended** | Bowshock's full model: body lift, induced drag, and the supersonic methods described in [Accuracy](accuracy.md) |
| **Barrowman** | the classic Barrowman method only, at zero angle of attack, for comparison |
| **CFD table** | a table solved by the experimental CFD solver ([CFD](cfd.md)) |

The conditions set the Mach range, the angle of attack, the altitude, whether the CG is taken at lift-off or burnout, and a surface
**finish** that overrides every part's own (from polished to unfinished).

## Comparing with other tools

**Compare** overlays a CSV exported from OpenRocket (its simulation export or its aerodynamic tables) or from RASAero II (Aero
Plots). **Export > RASAero .CDX1** writes the rocket as a RASAero II file, so you can run the same design in both. **Export > CSV**
writes the curves on screen.
