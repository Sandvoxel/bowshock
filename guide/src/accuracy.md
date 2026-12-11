# Accuracy

Bowshock's numbers come from engineering methods, not from a wind tunnel. This chapter says how they compare with measurements,
what that means when you design a rocket, and where they are weakest. The full figures, with sources, are in the repository's
[docs/accuracy.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/accuracy.md) and
[docs/rasaero-head-to-head.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/rasaero-head-to-head.md).

## What the model is

- **Subsonic:** the Barrowman method for lift and centre of pressure, with body lift at angle of attack, and a component drag build-up
  (skin friction, pressure, base and fin drag).
- **Supersonic:** published methods for each part: exact cone solutions and NACA reports for the nose and the lift it carries onto
  the body, Busemann's second-order theory for fins, and the method of characteristics for boattail drag. Each was adopted only if
  it matched wind-tunnel data better than what it replaced.
- **Flight:** a six-degree-of-freedom rigid body, flown with the motor's thrust curve, then each separated piece flown to the ground
  under its canopy or tumbling.

## How it compares

Bowshock is checked against a registry of published wind-tunnel and free-flight measurements, and against flights with recorded
apogees. RASAero II, the tool most used for supersonic rockets, was run on the same cases.

| Comparison | Result |
| --- | --- |
| Wind-tunnel and free-flight cases (lift slope, centre of pressure, drag; 43 configuration–quantity cases) | Bowshock closer to the measurements in 30, level in 4, RASAero II closer in 9 |
| Centre of pressure in the cases where RASAero II is closer | Bowshock places the CP too far forward: it reports **less** stability than the rocket has, the safe direction |
| Flight apogees (21 flights) | Bowshock 6.0 % average error, RASAero II 5.2 % |
| Supersonic flight apogees (7 flights) | Bowshock 8.0 %, RASAero II 5.3 % |

## What this means for you

- **Stability:** comparing two designs of your own is where Bowshock is strongest. A margin difference between two fin sets is
  reliable even where the absolute margin is off by a few tenths of a caliber. Keep a healthy margin (the default limits are 1 to 3
  calibers) and check the margin at your top speed, not just on the pad: the **Analyze > Aerodynamics** plot shows it.
- **Apogee:** expect the real flight within about ±10 %, and wider for supersonic flights. A rough or bumpy finish, rail guides, and
  anything not in the design (camera shrouds, tape, decals) add drag the model cannot see. The **90 % range** under each result is
  the honest spread to plan with.
- **Descent and drift:** simpler than the ascent. Parachute drag varies from canopy to canopy by about 20 %; the descent-rate ranges
  show that.

## Where to be careful

Simulate marks a flight that goes **outside the tested data**: above Mach 2.5, airfoil fins above Mach 1.9, tube fins, fins on pods,
a boattail behind fins, or a motor exhaust the data do not cover. Bowshock still flies these, but treat the numbers with extra
caution and cross-check them.

Bowshock is pre-alpha. **Check the stability margin and the apogee with another tool or by hand before you fly**, and follow your
club's and your certification body's safety code.
