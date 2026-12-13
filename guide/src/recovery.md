# Recovery

Recovery parts live in the **Recovery** category of the parts bin: parachutes, streamers, shock cord and ejection charges. Put them inside a tube like any internal part.

## When each device deploys

Every parachute and streamer has a **deployment event** and an optional delay:

| Event | Deploys |
| --- | --- |
| Apogee | at the top of the flight |
| Ejection | when the motor's ejection charge fires |
| Altitude | at a height on the way down (the usual main-parachute setting) |
| Time | a set time after launch |
| Speed | when the air speed drops below a value |
| Tilt | when the rocket tilts past an angle |

A parachute's drag comes from its diameter and drag coefficient (default 0.8); a streamer's from its length, width and drag coefficient.

## Where the rocket splits

When a device deploys it **opens a joint** in the airframe: by default the end of its tube nearest to it. A joint a coupler runs through stays closed. In the device's inspector you can pick another joint, let it deploy without separating anything, choose what it **hangs from**, and set whether the opened joint stays **tethered** by a shock cord or lets go. A joint can also be set to open with no canopy at all, for a drogueless descent.

The rocket then comes down as separate **bodies**: each piece that is no longer tied to the others is flown on its own, under its canopy or tumbling. Station Lanes draws opened joints as dashed lines with the event, and the health checks warn about a device that opens no joint or a piece that would come down loose.

## Ejection charges and shear pins

![An ejection charge selected: the sizing, shear pins, flight load and ground-test plan](images/charge.png)

An **ejection charge** is a part you add to the bay whose joint it opens, usually against the bulkhead the gas pushes on. It is a planning tool: the flight does not depend on it (only its few grams count toward mass). Select it to see:

- **Charge:** the black powder (FFFFg) needed, sized either for a target pressure in the bay (15 psi by default; 10–20 psi is common practice) or for the force that breaks the shear pins times a margin (1.5 by default). The bay volume is measured from the joint to the nearest bulkhead.
- **Shear pins:** count and size (2-56, 4-40, 6-32 nylon, or a custom strength). Bowshock checks both that the pins **hold** in flight and that the charge **breaks** them, using the weakest and strongest plausible strength of each pin.
- **Fit:** how snug the joint is (tight, normal, loose), which adds friction that the pins and the charge also have to overcome. You can type a measured pull-apart force instead.
- **Flight load:** the largest force the flight puts on the joint before it is meant to open (drag separation, burnout, trapped air, an earlier canopy opening), and the number of **pins needed** to hold it with a factor of two.
- **Backup:** a backup charge is sized at 1.2× the primary (at least 0.5 g more), for the second altimeter.
- **Ground test:** the shots to fire at 70, 85, 100 and 115 % of the estimate, and a log for your own results. **View > Ground tests…** (**Shift+Cmd/Ctrl+T**), or the button in the rocket's **Recovery** section, shows the plan and log of every charge in one window, each marked Tested or Untested. Clicking a step logs a shot, **Use** puts a passing charge on the rocket, and **Copy sheet** copies a printable checklist for the field.

**The calculator is a starting point, never a substitute for ground testing.** Test the charge with the parachute packed as it will fly.

### Vent holes

Body tubes and couplers have a **Vent holes** setting (count and diameter). Bowshock suggests the usual size for an altimeter's static port and works out whether air trapped in a bay with too few holes could push the joint open on a fast climb.

## In the simulation

Simulate's **Recovery** card lists each joint that opened, with its charge and whether the pins hold the load the flight put on them. Each separated body is flown to the ground and shown on the map with its own landing point. In the 3D replay the charge pushes the two halves apart (for show only).
