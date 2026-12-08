# Cone surface pressure, Sims (NASA SP-3004)

**Split:** training

## Source

J. L. Sims, "Tables for Supersonic Flow Around Right Circular Cones at Zero Angle of Attack", NASA SP-3004 (1964), Table 9 (page 14), NTRS 19640009035; the Taylor-Maccoll solution (Kopal, MIT Tech. Rep. 1, 1947, gamma = 1.4). Transcribed by eye from the printed table (eight digits, 300 dpi, cell by cell); cells whose last digits could not be read with confidence are omitted. The full transcription is `tests/data/sims_sp3004_table9.csv` (the older `nose_validation.rs` test uses it); this folder holds the cells at which the model's nose table is built from the theory (Mach 1.5, 2, 2.5, 3, 3.5, 4, 4.5, 5, 6, 7, 8, 10) and whose conical flow is attached (Mach above the half angle's minimum of Table 1: surface flow supersonic).

## Quantity

`CD_nose`: a cone's pressure drag on its base area is its surface `Cp`. Each half angle is a variant of `geometry.toml` (`vehicle=cone_<angle>`).

## Uncertainty

Sims states an integration error below 5e-6; an independent converged integration of the same equation is 2e-5 (Mach 1.5) to 5e-6 (Mach 4) below the printed values, i.e. 0.2 % of Cp at 2.5 degrees. The stated uncertainty is the tolerance of `nose_validation.rs`: `3e-5 + 2e-4 Cp`.

## Status

This is **theory** (exact solution of an equation, not a measurement) and the nose tables are built from it, so it verifies the implementation rather than the physics; it is training by the split rule and the table is exact at these Mach numbers (any error is a code error or the interpolation).
