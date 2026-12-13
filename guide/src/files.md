# Files, import and export

## Bowshock files

| File | What it is |
| --- | --- |
| `.bowshock` | a rocket: parts, materials, motor configurations, recovery plan, stored flights and plot layouts |
| `.bowasm` | one [assembly](assemblies.md), such as an avionics bay or a fin can |

A `.bowshock` file carries a copy of every motor, material and catalogue product it uses, so it opens and flies the same on any computer, and it stores a small picture of the rocket that file browsers can show. Files from older versions of Bowshock always open. A file saved by a newer version usually opens too; if it uses something this version does not understand, Bowshock says which version you need, and **Save** asks for a new file name so the original is left untouched.

Double-click a `.bowshock` or `.bowasm` file to open it, or drag it onto the window.

## Nothing is lost if Bowshock closes unexpectedly

While you work, Bowshock keeps a recovery copy of any unsaved changes. If the app or the computer stops before you save, the next launch brings the rocket back as it was, with its undo history. Quitting normally still asks whether to save.

Undo history is also kept for saved files, on your computer only: reopen a file you saved and **Undo** still works, as long as the file has not been changed elsewhere in the meantime. The history is never stored in the `.bowshock` file itself, so files you share don't carry your deleted work.

## Importing from OpenRocket

**File > Import > OpenRocket (.ork)…**, or opening an `.ork` file, loads an OpenRocket design as a new unsaved rocket. Anything Bowshock cannot represent exactly is listed in a warning, so nothing is dropped silently. Motors stored in the file come with it; others are looked up in the catalogue and on ThrustCurve.org.

From a terminal: `bowshock import design.ork rocket.bowshock`.

## Exporting

| Menu item | Writes |
| --- | --- |
| **File > Export > OpenRocket (.ork)…** | the rocket as an OpenRocket design (what OpenRocket cannot hold is listed) |
| **File > Export > 3D model…** | an OBJ or STL model in millimetres, optionally with the internal parts |
| **File > Print / export PDF…** (**Cmd/Ctrl+P**) | a design report and full-size templates |
| **File > Export > Cutouts of selection (PDF)…** | full-size templates of the selected parts only |
| Analyze: **Export** | the curves on screen as CSV, or the rocket as a RASAero II `.CDX1` file |

The PDF has the parts list, a side view with the CG and CP, the configurations and flights, and the health warnings, followed by **templates at 1:1**: fin outlines, centering rings and bulkheads, flat patterns for cones and transitions, and a fin-marking guide for the tube. Large templates are split across pages with a 10 mm overlap. To join two sheets, cut the first along its solid **cut along this line** seam, lay the cut edge on the next sheet's dashed **lay the cut edge here** line so the numbered ticks meet, and tape. Every page has a 25 mm and a 1 in square so you can check the scale. Print at 100 %.

The **fin marking guide** is a band you wrap round the tube, left edge on the +Y side and bottom edge on the tube's aft end (or at the distance it states), with a 10 mm overlap to tape under the start. It has a line at each fin, rail button and lug. Each through-the-wall fin's slot is drawn to size as a solid outline: cut the slots out of the paper and use the band to mark or cut the tube. Surface-mounted fins' roots are dashed. The **fin marking table** lists the same marks for a flexible tape measure: measured round the tube from the first fin (fin A is always 0): each one's angle and distance from it, the distance to the next mark, and where its slot or root lies from the aft end.

To print only some templates, select those parts (Shift-click to add more) and choose **File > Export > Cutouts of selection (PDF)…**, or **Print cutouts…** in the part's **⋯** menu in the inspector. Fins, a nose, a tapered transition, a bulkhead or a bay's closures each have a cutout; selecting fins also prints the marking guide of the tube they're on. The option is greyed out when nothing selected has a cutout.

## Where Bowshock keeps things

Your files live where you save them. Bowshock's own files are in `~/.config/bowshock/` (on Windows, `%USERPROFILE%\.config\bowshock`):

| Folder or file | Holds |
| --- | --- |
| `settings.json` | your [preferences](preferences.md) |
| `recent.txt` | the recent-files list |
| `motors/` | motors downloaded from ThrustCurve.org, and any `.eng` or `.rse` files you put there |
| `assemblies/` | your assembly library |
| `presets/` | parts you saved as presets |
| `sites.toml` | your own launch sites |
| `recovery/` | recovery copies of unsaved work |
| `history/` | undo history of saved files |

Downloaded satellite imagery and terrain are kept in your system's cache folder. **Preferences > Storage** shows each place and its size, opens it, and clears the caches.

Bowshock works offline. It goes online only to search and download motors, fetch a wind forecast, download imagery and terrain, and check for updates.
