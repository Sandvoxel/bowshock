# Pre-registration: the airframe's broadside drag under a drogue

Written and committed on 2026-12-10, before any model was run on the flights it names. The commit that adds this file is the timestamp.

## Hypothesis

Under a drogue alone (a device that opens at apogee or ejection, before any main canopy), a rocket's airframe hangs across the flow, not end-on. Its drag area is then `Cd A = 0.56 A_profile + 1.42 A_fin` (Niskanen 2013, OpenRocket's measured drop-test constants: `TUMBLE_CD_BODY`, `TUMBLE_CD_FIN` in `crates/bowshock-model/src/recovery.rs`). That replaces the end-on hanging drag (`HANGING_CD` = 0.5 on the frontal area, an own estimate). Once a main canopy is open the end-on drag is kept.

- **H0**: the model as shipped at commit `1366126`.
- **H1**: H0 with the drogue-phase airframe drag area replaced as above. This is the diagnostic `tumble_cda` of `crates/bowshock-sim/tests/scorecard/descent.rs`, unchanged.

Origin: `docs/research/descent.md`. H1 was formed after seeing the training drogue errors (+34 to +82 %) and was then evaluated on the existing holdout, where it did worse on three flights whose masses are doubtful. Those flights therefore cannot decide it.

## The test

**Flights.** The new holdout flights added in the commit after this one, whose drogue rate is scored (`measured.descent` with a drogue rate and a known canopy):
- `vk-angelfire-2005-m1939w`
- `vk-angelfire-2006-m1419w`
- `vk-angelfire-2007-m1419w-a`
- `vk-angelfire-2007-m1419w-b`
- `vk-angelfire-2008-m2500gg`
- `toledo-astraeus-2026-vdf`

None of their descents has been flown by any model. All six have a recorded launch weight.

**Inputs.**
- Canopy drag areas come from the maker's published chart (`cd_basis: "manufacturer"`), fixed in the fixtures before the run.
- Everything else is as the fixtures state.

**Measure.** For each flight, the drogue-rate error `e = model / measured − 1`, under H0 and under H1.

**Decision rule, fixed now:**
- **H1 is adopted** into the model if, on these six flights, its mean |e| is lower than H0's **and** its |mean e| (bias) is lower than H0's.
- **H1 is rejected** if both are higher.
- Otherwise the result is **undecided**: the model is unchanged and the result is reported.

The descent time is reported but does not decide, because the main phase dominates it.

**One run.** The comparison is run once. Whatever it shows is reported in `docs/research/descent.md` and `docs/aero-changelog.md`, including a rejection.
