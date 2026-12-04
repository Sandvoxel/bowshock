# Recovery

Recovery gear lives in the **Recovery** category of the parts bin: parachutes, streamers and shock cord. Place them inside a tube
like any internal part.

## Deployment

Each parachute or streamer has a **deployment**: an event and a delay. The events are apogee, ejection (the motor's ejection
charge), time from launch, altitude on descent, air speed below a value, and tilt above an angle. A parachute's drag area follows its
diameter and Cd (default 0.8); a streamer's follows its length, width and Cd.

## Where the rocket splits

A device **opens one joint** of the airframe when it deploys: by default the end of its tube nearer to it, never a joint a coupler
runs through and never one inside an assembly. In the inspector's *Recovery* rows you can choose another joint or let the device
deploy without separating anything, choose what the device **hangs from**, and say whether an opened joint is **tethered** (held by
a shock cord) or lets go. A shock cord has *Ties* rows saying which joint it holds, and an airframe part has an *Aft joint* row.
A joint can also be set to separate with no canopy at all (drogueless dual deploy).

Station Lanes draws opened joints as dashed lines with a canopy (and cord) glyph and the event label. The warnings list reports a
device that opens no joint, a device not at its joint, and a section that would come down loose.

## Ejection charges and shear pins

An **Ejection charge** is a part: add it from the parts bin to a body tube, typically on the bulkhead the joint's gas pushes
against. It is a planning tool: the flight, the deploy events and the recovery plan never read it, so a rocket flies the same
with or without charges (only the charge's few grams, the powder and its holder, count in mass and CG). Select a charge to
see its calculator, the pins check, the flight load and the ground-test plan. It is a starting point for ground testing, never a
substitute for it.

* **Joint** is the end of its tube the charge fires: the joint a parachute packed in the tube opens, else the end at an avionics
  bay, else the nearer end; pick the other end if you like. The gas fills the tube from the joint (or from the end of a coupler
  that runs through it) to the nearest bulkhead, solid centering ring or coupler, else the tube's far end.
* **Charge** is the black powder (FFFFg). Left automatic it is the charge for the sizing: `mass = P V / (R T)` with the constants
  every published calculator uses (`R = 22.16 ft lbf/(lbm degR)`, `T = 3307 degR`, so `R T` is 219 J per gram). **Size by** is a
  target pressure (default 15 psi above ambient; hobby practice is 10 to 20) or the force the pins need times a margin
  (`(pins at their upper bound + the friction hold) x margin`, default 1.5). The force on the bulkhead is the pressure times
  the tube's inner area; the chip on it is that over what the pins hold, and warns below 1.4: B. Fetter (*Using Black Powder for
  Parachute Deployment*, 2025) puts the margin that shears the pins in an energetic deployment about 40 % above the minimum.
  The grams are not scaled for altitude (the calculator is for pressure above ambient, as Fusion Space's *Charge* is), but a
  charge that fires above 3 km warns: Fetter measured *less* pressure from black powder at altitude than at sea level, by more than
  his model. Add some charge and ground test. The packed gear is not taken out of the volume: the parachute and its blanket
  absorb much of the charge's energy (Fetter), so test it packed as it will fly (**Packing**, a blanket or a piston, only
  changes the note).
* A **Backup** charge is sized `max(1.2 x primary, primary + 0.5 g)` (the NASA Student Launch teams' convention), follows the
  pins and sizing of the joint's primary charge, and is fired by the second altimeter.
* **Shear pins**: a count and a type, with two strengths each. The pins must *hold* in flight: the lower bound is 9 600 psi on
  the thread's minor area (2-56 nylon 31 lbf, 4-40 50 lbf, 6-32 75 lbf; Fetter's Table 6-1). The charge must *break* the
  strongest plausible pins: the upper bound is Feretich's 10 500 psi on the pitch-diameter area (46, 76 and 114 lbf), what sizing
  and the margin use. Measured pins scatter between and around them; a *Custom* strength is both bounds.
* **Fit and friction hold**: how snug the joint's coupler or shoulder sits (*Tight*, *Normal*, *Loose*, normal by default; a
  backup follows its primary). The fit gives the **friction hold** that keeps the joint shut without pins, as a taped friction
  fit does on a low flight (STAR's *Tube Attachment* guide: friction fits for low and mid power, a layer of masking tape at a
  time): 20, 10 and 5 lbf for a tight, normal and loose fit. That is the model's own estimate, in the 5 to 20 lbf range of a
  masking-tape fit; pull the joint with a scale and type the number over it, and a badge returns it to the fit's. The friction
  hold adds to the pins in what the joint holds and in what the charge has to break.
* **Flight load** (needs a flown rocket, flown here with the default launch): the peak force that tries to pull the joint apart
  before it opens, from the simulated flight, with its cause: drag separation (a heavy, slick nose on a draggy tail is pulled
  back by it), the trapped air of a bay with no vent holes (below), the **burnout** transient when the thrust stops (the ICLR wiki
  estimates half the mass times the drop in acceleration), the **opening shock** of an earlier canopy on what is on the far side
  of the joint (the descent model inflates the canopy over 0.2 to 1.5 s, so it is the deceleration it records times that mass),
  and the weight hanging below a canopy. **Pins needed** says what holds the peak load with a factor of two: when the friction
  hold alone does, *friction fit is enough (no shear pins)*; otherwise the pins that hold it together with the friction, at the
  pins' lower bound, never fewer than two (they sit opposite each other so the joint does not cock).
* **Ground test** lists the shots to fire at 70, 85, 100 and 115 % of the estimate, and keeps a small log of your shots (date,
  grams, pass or fail, note) in the document.

## Vent holes

A body tube or coupler has a **Vent holes** checkbox with a count and a diameter. The inspector suggests the usual port for an
altimeter's static pressure, a ¼ inch hole's area per 100 in³ of bay (V. Knowles, vernk.com *Altimeter Port Sizing*) spread over
at least three holes, and says whether the holes you have reach it. That rule is about the altimeter's pressure lag, a
different question from the load on the joint, which is worked out from the bay's air: it is integrated along the flight through
the holes (compressible orifice flow, discharge coefficient 0.62), and the over-pressure on the bulkhead before the joint opens
is the trapped-air load, shown in the charge's inspector with the fewest holes that keep it under half a psi.

No bay is airtight: the joint's fit leaks through its seam, the tape and the fastener holes. The model adds a leak area to the
holes, a tenth of the joint's circumference open with a gap of 0.03, 0.075 and 0.2 mm for a tight, normal and loose fit (the
model's own estimate, calibrated so that a normal fit leaves about 0.8 psi in a 5 litre bay in a Mach 1 climb), so a bay with
no holes still bleeds on a slow climb and builds a load only on a fast one.

Simulate's *Recovery* card repeats it in one row per joint (the charge, the load and its cause, the pins needed). With no charge
part the parachute's inspector shows the calculator's suggestion for the joint. In the 3D replay the charge, or the suggestion
when there is none, gives the two sides of a joint a separation impulse: the adiabatic work of the gas over the length the
coupler or shoulder is engaged in the bay, less the pins and the fit, of which a fifth goes into the sections' motion (the rest
heats the gas and the packed parachute), shared between the sides by their masses so that momentum is kept. It is purely visual.

## What the simulation does with it (and does not yet)

The model derives from these choices the sections of the airframe, their masses, profile and fin areas, and the list of bodies that
fall together after each deploy event. **The flight simulation does not yet fly those separate bodies.** The descent is still the
intact rocket under the deployed canopies' drag area, with the airframe's own drag faded out as the canopies fill. Flying the
separated sections (tumble drag, drogueless descent) is planned: see
[docs/research/descent-and-drift.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/research/descent-and-drift.md) and the
[roadmap](https://github.com/Sandvoxel/bowshock/blob/main/ROADMAP.md).

Dropped stages are flown on their own, from the separation to the ground, and are drawn with their flight in Simulate.
