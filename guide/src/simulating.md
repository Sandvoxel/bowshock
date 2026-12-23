# Simulating flights

![Simulate: the flights on the left, plots in the middle, results on the right](images/simulate-plots.png)

The Simulate screen has the **flights** and their **conditions** on the left, a strip of key numbers and one large view in the middle, and the **results** on the right. The view switches between **Plots**, **Map**, **3D** and **Table**.

## Flights

A **flight** is a saved scenario: a name, a motor configuration, and launch conditions. Flights are stored in the rocket file; a new rocket has one, *Nominal*. The examples come with several, such as *Windy* and *Hot day*.

- **F5** (or **Run** in the top bar) flies every flight in the background; results appear as they finish. **Run selected** flies only the selected ones.
- A result whose rocket or conditions changed since it was flown is drawn **faint**: run it again.
- Click a flight to select it; **Cmd/Ctrl**-click and **Shift**-click select several, and the conditions then edit all of them at once.
- Tick up to four flights to **compare** them on every plot and in the results. One button flies every motor configuration and compares them.

## Conditions

- **Motor:** a configuration of the rocket, or a motor you pick for this flight.
- **Launch:** rail length and angle, and the **site**. The site list has launch sites across North America (search by name, club or state); any other place is *Custom*, and **Save as site…** keeps it under *My sites*. A site with a latitude and longitude also brings its satellite imagery and terrain.
- **Atmosphere:** the standard atmosphere at the site's altitude, with a temperature offset, and the size of the landing field.
- **Wind:** a ground wind (speed and the direction it comes from), a **wind profile** by altitude, and turbulence. **Fetch** fills them from the hourly forecast for a date and hour (Open-Meteo).

## Reading the results

The results column has apogee, time to apogee, maximum speed, Mach and acceleration, rail-exit speed, stability off the rail, descent rates, landing distance and the optimum ejection delay. Pointing at a number moves a crosshair to the moment it happened on every plot.

**90 % ranges.** Under the main numbers a faint line such as `874–985 m` gives the range that 90 % of 100 slightly different flights fell in: thrust, mass, the aerodynamic model's own error, wind, rail tilt and parachute drag are varied. It is computed in the background after the result appears. If some of those flights lost stability, a **Lost stability** line says how many: give the rocket more margin at its top speed.

**Outside the tested data.** When a flight goes where the model has little measured data (above Mach 2.5, unusual fins, and so on), a notice says so. The flight still runs; treat its numbers with extra care. See [Accuracy](accuracy.md).

**Past flights.** After you fly a rocket, type the apogee it really reached into **Real apogee** in the flight's conditions and press **Enter** (empty it to remove the record). The other flights of the same rocket then show a **From past flights** line under the apogee: the simulated apogee corrected by how far the model was off on the recorded flights. One recorded flight corrects by half of its difference, more flights by more. The headline, plots and exports stay the plain simulation. A recorded flight that follows the active configuration is tied to the configuration active when you record it.

### Plots

Every quantity the flight records can be plotted: position, velocity, acceleration, aerodynamics, forces, mass and balance, atmosphere, recovery. Click a panel's title to choose what it shows; **+ series** adds another line with the same unit. The layout presets (Flight profile, Aerodynamics, Forces, Stability, Roll) are a starting point; your layout is saved in the rocket file. Drag across a plot and press **Enter** to zoom; **Esc** steps back.

### Map

![The map: the flight track, the landing, and the dispersion ellipse](images/simulate-map.png)

The **Map** shows the ground track of every body that comes down (the rocket, dropped stages, separated sections), the pad, the wind and the landing field. **Run dispersion** flies the flight 100 times with small variations and draws where they land, with a 95 % ellipse. Where the site has a location, the map shows satellite imagery and the flight lands on the real terrain.

### 3D replay

![The 3D replay of a flight](images/simulate-3d.png)

The **3D** view replays the flight with the rocket's attitude, separations and canopies, over the site's terrain. The scrubber runs the replay forward and back.

### Table

![The per-phase table of a flight](images/simulate-table.png)

The **Table** breaks the flight into phases (boost, coast, each descent) with their times, speeds and drift.

## What the flight model is

A six-degree-of-freedom rigid body (pitch, yaw and roll), with the aerodynamics of the [Analyze](analyzing.md) screen and the thrust curve of the motor. Stages that drop off and pieces that separate under recovery are flown on their own to the ground.
