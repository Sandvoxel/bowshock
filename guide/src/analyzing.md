# Analysis

![Analyze: the minimum-diameter rocket's stability and drag against Mach](images/analyze-aero.png)

The Analyze screen studies the rocket without flying it. Choose an analysis on the left; the plots in the middle share one crosshair, and the values under it are listed on the right. Any change to the rocket or the conditions recomputes in the background.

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

The conditions set the Mach range, the angle of attack, the altitude, whether the CG is taken at lift-off or burnout, and a surface **finish** that overrides every part's own (from polished to unfinished).

## Optimize

![Optimize on the L1 rocket: apogee against mass for every design tried, and the best one against the current rocket](images/analyze-optimize.png)

Optimize flies many variations of your rocket and finds the one that best meets a goal. Every design it tries is flown in full, as the flight chosen under **Flight** (at first, the one selected in Simulate).

1. **Goal:** maximize or minimize apogee, a target apogee, maximize or minimize top speed, a target stability margin, the shortest landing distance, or the lowest mass. **Best design** looks for the one design that meets it best; **Trade-off** looks for the best compromises between the goal and liftoff mass (**vs Mass**) or landing drift (**vs Drift**), so you can pick your own.
2. **Robust:** tick it to score each design over 8, 16 or 32 dispersed flights (the wind, launch angle, thrust, mass and drag spread of Dispersion, the same draws for every design) instead of the flight's own conditions. A design counts by what 90 % of its flights reach: the low apogee of its flights when maximizing, the long drift when minimizing, and each constraint has to hold in 90 % of them. Every design then costs that many flights.
3. **Variables:** the dimensions it may change, each a part, a dimension and a range (up to 12). It starts with the fin height, the fin sweep and the nose length. **Common sizes** keeps tube diameters and lengths, motor diameters and fin thicknesses to stock sizes.
4. **Motor:** tick **Optimize motor** to also try the motors that fit the mount, filtered by impulse class (A–G, H–J, K–L). Each is flown first with the current dimensions, and the dimensions are searched for the best few. In a Trade-off the motor is part of every design the search tries.
5. **Constraints:** limits every design must meet: minimum and maximum margin, minimum rail-exit speed, maximum Mach, minimum flutter margin and maximum apogee. A design that breaks one is shown but never picked. The minimum margin starts on, at the rocket's own stable limit (Inspector, Rocket, Stability limits), and so does the minimum flutter margin.
6. **Run.** For the best design, a broad sweep comes first, then a polish (CMA-ES, which learns how the variables work together) from the best few designs at once. A trade-off evolves a population of designs towards the best compromises (NSGA-II). Either way it stops at the number of **Evaluations** you allow, and the designs are flown on every core of the computer at once.

The plot shows every design tried: the goal's value (apogee, top speed, margin, drift or mass) against mass or landing drift, or the score of each design in turn. The best trade-offs are marked, the designs that no other design beats on both at once (the Pareto front). The table ranks the designs; click one to compare it with your rocket on the right. **Apply** changes the rocket to that design in one undo step.

## Comparing with other tools

**Compare** overlays a CSV exported from OpenRocket (its simulation export or its aerodynamic tables) or from RASAero II (Aero Plots). **Export > RASAero .CDX1** writes the rocket as a RASAero II file, so you can run the same design in both. **Export > CSV** writes the curves on screen.
