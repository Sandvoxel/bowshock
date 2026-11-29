# CFD (experimental)

Bowshock can replace its engineering drag model with a table solved by CFD. **This is experimental**: it is off in a normal build,
its numbers have known limits ([Validation](library/validation.md)), and it is expected to change while the underlying solver
matures.

## Switching it on

CFD has two switches, and both must be on:

1. **Build with the `cfd` cargo feature**, which compiles in the GPU solver (Luma, through wgpu), remote compute and the flow viewer:

   ```sh
   cargo run --release -p bowshock --features cfd
   ```

   A plain build has no GPU stack and no CFD screens.
2. **Tick Preferences > Experimental > CFD.** Until then the CFD controls stay hidden, even in a build that has the feature. (For a
   headless run, set `BOWSHOCK_EXPERIMENTAL_CFD=1`.)

Documents that hold CFD tables load and save unchanged either way, and the readout's uncertainty bands keep working from a stored table
in a build without CFD.

## What it computes

Choosing the **CFD table** method on Analyze (and **CFD table** as the drag source on Simulate) solves, off the UI thread and one
Mach number at a time:

- the zero-incidence drag at each Mach node (axisymmetric RANS, k-omega SST, fully turbulent), and
- unless the Conditions turn *angles* off, the normal force and centre of pressure at an angle of attack at sparser stability nodes
  (the 3D Euler solver).

The result is stored in the document as a table (a cache: not an edit, not in undo). Fins are an empirical add-on to the body solve,
not part of the flow. What the mapping from your rocket could not solve as drawn (elliptical noses, freeform fins, fin sets beyond the
first, lugs and rail buttons, which come from the build-up method) is listed under the table's provenance line. Geometry the solver
cannot take at all (pods, steps in diameter, no nose cone) is refused with the reason.

The buttons: **Quick** (a draft grid) and **Refine** (a finer grid than the default), **Re-solve** (primary while the stored table is stale, that is, the
rocket changed after it was solved), **Cancel** and **Discard**. While a solve runs the plots are replaced by the solve screen:
progress, the curve filling in, and the point in flight with its monitor trace.

**Flow field** opens the flow viewer for a solved table: a meridian plane or a 3D scene, with Mach, pressure coefficient and
schlieren views. Export buttons write **CSV** and **OpenRocket CFD** lookup tables ([Import and export](import-export.md)).

## Where it runs

**Preferences > Compute** (listed while CFD is on) lists the machines that solve: this computer and any remote GPU machine you add
over SSH, each with a switch and a connection test. Solves use one machine or share the work: every machine that is on takes the next
Mach number when it is free. The remote machine runs the `bowshock-worker` process, which the app provisions on first use.
Without a usable GPU the solver falls back to the CPU, which is much slower.

## Status

The solver itself is the library [`bowshock-core`](library/index.md) (and `bowshock-cfd` under it). It runs on Luma, which this
project pins to a git revision; maturing the CFD path is tracked in the [roadmap](https://github.com/Sandvoxel/bowshock/blob/main/ROADMAP.md)
and is waiting on Luma. Treat every CFD number as a cross-check on the engineering model, not a replacement for it.
