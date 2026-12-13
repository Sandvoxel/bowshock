# Motors and configurations

A **configuration** is one choice of motor (and ejection delay) for every motor mount in the rocket. A rocket can have several, for example the same airframe on a J and on a K motor; the status bar shows the active one, and the stored flights each say which configuration they fly. Motor data comes from [ThrustCurve.org](https://www.thrustcurve.org): the catalogue ships with the app and works offline.

## The motor chooser

![The motor chooser with the motors that fit the L2 rocket's mount](images/motor-chooser.png)

**Cmd/Ctrl+L**, or **New configuration…** in the configuration menu of the status bar, opens the motor chooser. **Edit** on an existing configuration opens it on that configuration instead.

The chooser has three columns:

- **Filters** (left): a search box, the impulse classes (click one class, then another to choose a range), the size, maker, motor type, adjustable delay, and *Show discontinued*. The search is forgiving: `h128`, `at j`, `cti 38` and `estes c6` all work.
- **Size**: *Fits* lists motors of the mount's diameter; *+ Adapter* adds the motors one size down that an AeroPack adapter holds (24→29, 29→38, 38→54, 54→75 and 75→98 mm), marked with the adapter on their row; *Any* lists every size, the ones that do not fit faint with the reason. A rocket already flying a motor in an adapter opens on *+ Adapter*. A motor may be longer than its tube and stick out of the top into the airframe: it only has to stop short of a bulkhead it cannot pass, an avionics bay or the nose. A capped mount (a bulkhead cup over the tube) stops it at the tube's top.
- **Results** (middle): the motors that fit, best match first. Next to each motor's own numbers are what **your rocket** does with it: apogee, rail-exit speed and the margin off the rail, flown in the background as you scroll. A chip marks a rail exit under 15 m/s or a margin outside the rocket's limits. Click a column heading to sort.
- **Detail** (right): the highlighted motor's thrust curve, its specs, and its **ejection delay**: the delay it ships with, how much to drill off, and the optimum delay for this rocket (burnout to apogee), with **Apply** to use the nearest cut. **Plugged** removes the ejection charge (for electronic deployment).

**P** pins up to three motors to compare their curves and numbers side by side. **Enter** or a double click uses the highlighted motor; **Esc** cancels.

If a motor is not in the catalogue, type its name and choose **Search ThrustCurve.org for "…"**: the curve is downloaded and kept for offline use. **Load .eng / .rse…** adds your own motor files.

## Clusters and stages

A motor mount can be a **cluster** of identical tubes, set in the mount's inspector: in a row, a ring, a star (one in the middle, the rest around it) or a grid, with the spacing and rotation you choose. Every tube of the cluster holds the motor you pick for the mount.

A rocket with motor mounts in more than one stage gets one tab per stage in the chooser. Select a separation marker in the 3D view or the lanes to set when each stage separates and when the next one lights, per configuration.

## When a file names a motor you don't have

A `.bowshock` file carries a copy of every motor it uses, so it flies the same on any computer. If your catalogue has the same motor with a different curve, the rocket keeps its own copy and says so; pick the catalogue's version in the chooser if you want it.
