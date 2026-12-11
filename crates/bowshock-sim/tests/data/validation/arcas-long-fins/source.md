# Arcas long model, fins on

**Split:** training

Basic facts. Model: half-scale Arcas sounding rocket, long (53.5 in), fins on. Tunnel: Langley Unitary Plan (supersonic) and 8-ft transonic pressure tunnels. Fully turbulent (transition strips).

## Source

* J. C. Ferris, NASA TN D-4013 (1967), Mach 0.60-1.20, Langley 8-ft transonic pressure tunnel, T0 = 322 K, Re = 9.8e6 /m (<https://ntrs.nasa.gov/citations/19670020050>); C. D. Babb and D. E. Fuller, NASA TN D-4014 (1967), Mach 1.50-4.63, Langley Unitary Plan tunnel, T0 = 339 K, Re = 9.84e6 /m (<https://ntrs.nasa.gov/citations/19670020031>).
* Values are the digitised figure readings committed in `crates/bowshock-gasdynamics/src/arcas.rs` and `arcas_stab.rs` (see their docs for the figure, page, pixel calibration and reading procedure); they are copied here, not re-read.

## Quantities

`Xcp_cal` and `CA_nobase`. The long model's CNa (Mach 1.8 to 4.63) was added from the D-4014 Fig. 6 readings of AeroData (see below).

## Uncertainty

`CNa` +-0.9 /rad (+-1.2 at Mach 1.00 and 1.20 and at Mach >= 2.96 fins on, +-1.3 fins off at Mach >= 2.96); `Xcp_cal` +-0.09 cal (short), +-0.12 cal (long), +-0.27 / +-0.36 cal at Mach 0.95-1.00 (and Mach 1.10-1.20 long), +-0.17 cal long supersonic; `CA_nobase` +-0.005 on the flat parts, +-0.02 at Mach 0.90-1.00, +-0.012 supersonic. These are the digitisation and reading uncertainties of the reference modules; the tunnel's own balance accuracy is not stated in the committed sources.

## Long-model CNa (added)

`CNa` of the long model, fins on, Mach 1.8-4.63, secant over alpha = 0 to 4 degrees (D-4014 Fig. 6(b)), digitised by AeroData (`/tmp/aero-data/arcas-long`: the curves are stacked with a one-unit CN offset, markers read at alpha = 0 and 4 degrees; no long-model value at Mach 1.5; the reading error is 0.8-0.9 per rad). Its fins-on/fins-off increment rows and the short-model comparison are not rows here.

## Known model-geometry gaps

The nose has tabulated ordinates in the report; here it is a tangent ogive of the 10.6 in station of the shoulder (up to 7 % thicker in radius than the real profile). Reflex lip of the base, sting and the base flow it disturbs, fin anchors and the fin section (double wedge taken; not stated in the sources) are not modelled. `CA_nobase` excludes the base-annulus pressure force and is compared with the model's `total - base`.

## Split

Used for tuning of the supersonic fin normal force (`w`) and the fin drag; see `docs/validation.md`.
