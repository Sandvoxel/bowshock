# OpenRocket reference harness

`Harness.java` is a single-file Java program that runs OpenRocket's own code headless and writes what Bowshock is compared
against (see `docs/openrocket-comparison.md`).

```sh
tools/openrocket-harness/run.sh <file.ork> <outdir>
# = java -Djava.awt.headless=true -cp OpenRocket.jar Harness.java <file.ork> <outdir>
```

The jar is the one inside `/Applications/OpenRocket.app` (`OPENROCKET_JAR` overrides it; Java 17+). It writes
`<outdir>/<name>.json` and `<outdir>/motors/*.eng`.

JSON contents, per flight configuration:

* `launch_mass_kg`, `launch_cg_x`, `burnout_*`, `structure_*`: `MassCalculator`, CG from the nose tip.
* `aero`: `BarrowmanCalculator` at alpha = 0 and 2 deg, Mach 0.1, 0.15 .. 4.0 (ISA sea level): `cp_x`, `cna`, `cn`, `cd`, `cd_axial`
  (what the flight simulation uses off axis), `cd_friction`/`cd_pressure`/`cd_base`.
* `aero_components`: the same per component at Mach 0.1 to 1.2 by 0.1, 1.5, 2 and 3. A component's row is **one instance** of it (one fin of a fin set, one rail button, one pod);
  `instances` is how many the rocket has (the component's count times its parents'), and the `Rocket` row is the sum over all of them.
* `motors`: designation, mount, ignition, delay, and `eng_file`, the thrust curve exported as RASP `.eng` from OpenRocket's
  database (so Bowshock flies the identical curve; the file name carries the database digest because two database entries
  can share a designation).

`simulations`: every stored simulation run four ways (five with `HARNESS_SITE`, below), `stored` (the file's conditions), `wind` (the stored mean wind with the random gusts
switched off: a deterministic reference for flights with wind), `calm` (no wind or turbulence) and
`calm_fine` (calm, 2 ms step: OpenRocket's 50 ms step overshoots the rail end, which inflates its rail-exit speed by about 2 %).
Each has apogee, max velocity/Mach/acceleration, time to apogee, rail-exit velocity, stability off the rail, ground-hit velocity,
descent rate, flight time, the peak angle of attack in the 2 s after the rail (`peak_aoa_2s_after_rail_rad`), the landing distance from the pad,
events and a decimated time series. `components` lists every component with its effective mass
(`getMass`, overrides included), CG, absolute position and radii, for checking the importer.

`HARNESS_SITE='sim=<name>;altitude_m=..;temperature_K=..;pressure_Pa=..;wind_ms=..;rod_length_m=..;rod_angle_deg=..'` adds a fifth variant, `fixture`, of the stored simulation called `<name>`: the same flight in those conditions (the
flight's own day, no gusts), `isa` off. `tools/flight-comparison/run.sh` sets it from the flight fixtures. The `series` rows also carry `temp` and `pres` (the atmosphere OpenRocket flew).

`-Dopenrocket.*` is not needed; `OPENROCKET_JAVA_OPTS` is passed to `java` by `run.sh`.

Three more environment variables serve the `.ork` exporter (`File > Export OpenRocket`, `bowshock export-ork`; `tools/flight-comparison/ork-roundtrip.sh` and
`tools/flight-comparison/openrocket-on-rasaero.sh`):

* `HARNESS_MOTORS=<dir>` adds the RASP/RSE files of `<dir>` to OpenRocket's motor database, for motors it does not ship (the exported RASAero II fixtures fly the thrust curve Bowshock flies).
* `HARNESS_RESOLVE_MOTORS=1` gives every `<motor>` of the design that has no `<digest>` the digest and type of the database's motor of that name (a file from `HARNESS_MOTORS` first).
  OpenRocket 23.09 finds a motor only by a digest of its thrust curve, which only OpenRocket computes; Bowshock's export names a motor by designation and manufacturer, so
  without this OpenRocket reports the motor missing and flies none.
* `HARNESS_VARIANTS=stored` (comma list of `stored`, `wind`, `calm`, `calm_fine`) flies only those variants of each stored simulation (default: all four).

