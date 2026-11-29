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

## What the simulation does with it (and does not yet)

The model derives from these choices the sections of the airframe, their masses, profile and fin areas, and the list of bodies that
fall together after each deploy event. **The flight simulation does not yet fly those separate bodies.** The descent is still the
intact rocket under the deployed canopies' drag area, with the airframe's own drag faded out as the canopies fill. Flying the
separated sections (tumble drag, drogueless descent) is planned: see
[docs/research/descent-and-drift.md](https://github.com/Sandvoxel/bowshock/blob/main/docs/research/descent-and-drift.md) and the
[roadmap](https://github.com/Sandvoxel/bowshock/blob/main/ROADMAP.md).

Dropped stages are flown on their own, from the separation to the ground, and are drawn with their flight in Simulate.
