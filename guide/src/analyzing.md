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
| **Optimize** | searches the rocket's dimensions, and optionally its motor, for the design that best meets a goal (see below) |

![Fin flutter along the flight of the minimum-diameter rocket](images/analyze-flutter.png)

## Method and conditions

| Method | What it uses |
| --- | --- |
| **Extended** | Bowshock's full model: body lift, induced drag, and the supersonic methods described in [Accuracy](accuracy.md) |
| **Barrowman** | the classic Barrowman method only, at zero angle of attack, for comparison |
| **CFD table** | a table solved by the experimental CFD solver ([CFD](cfd.md)) |

The conditions set the Mach range, the angle of attack, the altitude, whether the CG is taken at lift-off or burnout, and a surface
**finish** that overrides every part's own (from polished to unfinished).

## Optimize

![Optimize on the L1 rocket: apogee against mass for every design tried, and the best one against the current rocket](images/analyze-optimize.png)

Optimize flies many variations of your rocket and finds the one that best meets a goal. Every design it tries is flown in full, as the
flight chosen under **Flight** (at first, the one selected in Simulate).

1. **Goal:** maximize or minimize apogee, a target apogee, maximize or minimize top speed, a target stability margin, the
   shortest landing distance, or the lowest mass.
2. **Variables:** the dimensions it may change, each a part, a dimension and a range (up to 12). It starts with the fin height, the
   fin sweep and the nose length. **Common sizes** keeps tube diameters and lengths, motor diameters and fin thicknesses to stock
   sizes.
3. **Motor:** tick **Optimize motor** to also try every motor that fits the mount, filtered by impulse class (A–G, H–J, K–L).
4. **Constraints:** limits every design must meet: minimum and maximum margin, minimum rail-exit speed, maximum Mach, minimum
   flutter margin and maximum apogee. A design that breaks one is shown but never picked. The minimum margin starts on, at the
   rocket's own stable limit (Inspector, Rocket, Stability limits), and so does the minimum flutter margin.
5. **Run.** A broad sweep comes first, then a polish around the best designs, up to the number of **Evaluations** you allow.

The plot shows every design tried, apogee against mass (or landing drift, or the goal's score), with the best trade-offs marked.
The table ranks them; click one to compare it with your rocket on the right. **Apply** changes the rocket to that design in one
undo step.

## Comparing with other tools

**Compare** overlays a CSV exported from OpenRocket (its simulation export or its aerodynamic tables) or from RASAero II (Aero
Plots). **Export > RASAero .CDX1** writes the rocket as a RASAero II file, so you can run the same design in both. **Export > CSV**
writes the curves on screen.
