# Army-Navy Basic Finner (ANF)

**Split:** training

## Source

* A. Dupuis, DRDC Valcartier TM 2002-136 (wind tunnel and free flight), and A. Dupuis and W. Hathaway, DREV-TM-9703 (DTIC ADA636861, <https://archive.org/details/DTIC_ADA636861>); the stability points are digitised from Yayla (2021, METU thesis) Figs. 3.10 and 4.4, the subsonic free-flight drag from the replot in Bhagwandin and Sahu, ARL-TR-6725 Fig. 5 (DTIC ADA592550).
* The numbers are the ones committed in `crates/bowshock-gasdynamics/src/anf.rs` (read its module docs for the digitisation, the geometry check and the cold-wall bias); they are copied here, not re-read.

## Quantities

* `CNa`: normal-force slope per radian on pi d^2/4, small-incidence slope, evaluated at `alpha_deg = 0`. `Xcp_cal`: `x_cg - Cm_a / CN_a` with the CG at 5.5 cal, calibres from the nose tip, small incidence (`alpha_deg = 0`).
* `CD0`: zero-incidence drag, base included, zero-cant free-flight single fits (Mach 1.056 to 2.970) and the one subsonic pooled point (Mach 0.766). Rows tagged `use=reference` (the sting-mounted tunnel points: sting interference; the pooled fits of mixed cants) are not scored.
* Rows are tagged `kind=wind_tunnel` / `free_flight`: two measurement sets of the same model, kept as separate rows.

## Uncertainty

* `CNa`: +-3 % (digitisation of `C_N_a` and `C_m_a`), +-8 % between Mach 0.9 and 1.4 where the individual shots differ by up to 0.05 /deg. The 11 % tunnel-to-tunnel spread of Dupuis and Berner (ISBS 2001) is NOT in the stated uncertainty.
* `Xcp_cal`: +-0.1 cal (ratio of two +-3 % numbers at 3 cal of lever arm), +-0.2 cal between Mach 0.9 and 1.4.
* `CD0`: the printed probable errors round to 0 %; 2 % is the spread between the two Mach 3 shots and is used for the supersonic points, 1 % the standard error of the subsonic one. The range models flew with a cold wall: the data friction is about 12-14 % above the adiabatic-wall value of the model (a bias of the reference, not an uncertainty).

## Known model-geometry gaps

Fin section: see the comment in `geometry.toml`. Fin cant (2 degrees on the data shots) is roll only and ignored. Nose tip radius 0.004 cal taken as sharp.

## Split

Used for tuning (`w`, fin drag); see `docs/validation.md`.
