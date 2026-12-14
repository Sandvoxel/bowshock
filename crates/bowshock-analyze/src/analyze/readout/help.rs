//! The tooltip sentence of a readout row.

/// One plain sentence for a row label: what the quantity is and what moves it, shown as the row's tooltip (the drag sources'
/// sentences live here and nowhere else). `None` for labels that need no explanation (names of configurations, units).
pub(super) fn help(label: &str) -> Option<&'static str> {
    #[cfg(feature = "cfd")]
    let label = label.strip_suffix(bowshock_app_core::cfd_wording::LIFT_LABEL).unwrap_or(label);
    Some(match label {
        "Skin friction" => "Air rubbing along every outer surface. Grows with wetted area and a rougher finish.",
        "Pressure" => "Drag from the nose and transitions pushing air aside; rises sharply near Mach 1 as shocks form. Includes lugs and rail buttons.",
        "Base" => "Low-pressure wake behind the blunt aft end. Smaller while the motor burns (the exhaust fills the wake).",
        "Fins" => "The fins' own skin friction plus leading- and trailing-edge pressure drag.",
        "Other" => "Launch lugs and rail buttons sticking out into the airflow.",
        #[cfg(feature = "cfd")]
        "Cd band" => "Where the true drag coefficient is expected, from the measured errors of the CFD solve against free flight and tunnel data (a smooth fully turbulent model reads high, the transonic fin drag rise reads low, a boattail or a friction-dominated body reads high subsonically; plus the stop rule, the grid and the wall temperature). It does not include lugs and rail buttons that are not meshed: one lug raised the apogee drag of a model-scale rocket by 16 % when it was measured.",
        #[cfg(feature = "cfd")]
        "Not meshed" => "Launch lugs and rail buttons are not meshed by the CFD solve; the table adds the build-up method's drag for them. One lug changed the apogee of a model-scale rocket by +16 % when it was measured, so a rocket with large buttons is outside the Cd band.",
        #[cfg(feature = "cfd")]
        "Margin lower bound" => "The static margin if the centre of pressure is as far forward as the CFD comparison with free flight and tunnels allows (0.3 caliber). The solve puts the subsonic centre of pressure aft and the normal-force slope up to 21 % high, so it can overstate stability: judge the rocket by this number.",
        #[cfg(feature = "cfd")]
        "CNα band" => "Where the true normal-force slope is expected: the grid (5 %) and the measured bias of the solve, which reads high subsonically (11-21 %) and by -1 to +13 % supersonically.",
        #[cfg(feature = "cfd")]
        "Boattail" => "A boattail makes the base-wake solve over-predict the pressure drag at subsonic Mach numbers (by up to 0.01-0.02 of the reference area at Mach 0.6, more toward 0.9): the drag may read high, and the band's lower side is wider.",
        "Total Cd" => "Total drag coefficient: drag force divided by dynamic pressure and reference area. Lower is better.",
        "Static margin" => {
            "Distance from the centre of gravity back to the centre of pressure, in body diameters (calibers). Above about 1 the rocket flies straight."
        }
        "CP" => "Centre of pressure: where the air's side force acts, measured from the nose tip. It must sit behind the CG.",
        "CG liftoff" => "Centre of gravity from the nose tip with the motors loaded.",
        "CG burnout" => "Centre of gravity from the nose tip once the motors have burned out.",
        "CNα" => "How much side force the rocket makes per radian of angle of attack; higher = stronger restoring push.",
        "Cmq" => "Pitch damping derivative per radian of q d / (2 V) about the CG; more negative values damp pitch oscillations faster.",
        "Min margin" => "The least stable point of the range, and the Mach (or angle) where it happens. The summary of the section turns amber or red when it is marginal, unstable or over-stable.",
        "In flight" => "The Mach numbers this configuration's nominal flight reaches: the worst case is judged only there (the plots shade the rest).",
        "Sweep" => "The whole range of the sweep: the rocket's flight does not reach a Mach beyond it, so all of it counts.",
        "Nominal flight" => "Where the flight with every input at its stated value lands: the distance and bearing the map labels. The mean of the runs lies elsewhere because the spreads are not symmetric.",
        "Max margin" => "The most stable point of the sweep. Above about 3 calibers the rocket may weathercock into the wind.",
        "Peak Cd" => "The highest drag coefficient of the sweep, usually just above Mach 1 where the transonic drag rise peaks.",
        "Peak CNα" => "The highest normal-force slope of the sweep, usually near Mach 1.",
        "Normal force CN" => "Side-force coefficient at this angle of attack (CNα times the angle, plus body lift).",
        "Pitching moment Cm" => "Pitching-moment coefficient about the CG (−CN times static margin); negative slope with angle of attack means the rocket restores itself.",
        "Peak CN" => "The largest side-force coefficient of the sweep, at the largest angle.",
        "Lowest margin" => {
            "Flutter speed divided by the rocket's speed, at the worst moment of the flight up to apogee. 1.0 is the estimated flutter onset; keep it above the minimum in Preferences > Checks."
        }
        "Margin here" => "Flutter speed divided by the rocket's speed at the cursor.",
        "Flutter speed V_f" => "The speed at which the estimate says the fin starts to flutter, in the air at that moment (it rises as the air thins).",
        "Rocket speed V" => "The rocket's speed through the air.",
        "Aspect ratio AR" => "Span squared over the area of one fin panel. Slender fins flutter at lower speeds.",
        "Taper ratio λ" => "Tip chord over root chord.",
        "Thickness t" => "The mean thickness of the fin section (a rounded or airfoil edge removes some of the plate's thickness).",
        "Thickness ratio t/c" => "Thickness over root chord: flutter speed grows with its 1.5 power, so thickness is the strongest lever.",
        "Centroid offset ε" => "How far the panel's centre of area lies behind the root quarter chord, as a fraction of the root chord. Swept fins have a larger one and flutter sooner.",
        "D_N" => "Martin's denominator constant 24 ε κ p₀ / π.",
        "Sound speed a" => "Speed of sound in the air at that altitude.",
        "Pressure p/p₀" => "Static pressure over sea-level standard pressure; thin air raises the flutter speed.",
        "Shear modulus G" => "Stiffness of the fin stock in shear. Flutter speed grows with its square root.",
        "G from" => "Where the shear modulus comes from: the material's tabulated value, or the value set on the fin.",
        "Stock" => "The fin material the shear modulus is taken from (an imported material takes the table entry of its family, e.g. plywood for 'Aircraft plywood').",
        "Governing fin set" => "The fin set that decides the margin: the one with the lowest flutter speed at the worst moment.",
        "at time" => "When in the flight (seconds after liftoff) the margin is lowest.",
        "Mach" => "The rocket's Mach number at that moment.",
        "+10 % thickness" => "Flutter speed grows with the 1.5 power of thickness: a fin 10 % thicker flutters at about 15 % higher speed.",
        "+10 % shear modulus" => "Flutter speed grows with the square root of the shear modulus: 10 % stiffer stock gives about 5 % more speed.",
        l if l.starts_with("Thickness for") => "The fin thickness that brings the lowest margin up to the minimum, everything else unchanged.",
        "Max velocity" => "The highest speed of the configuration's nominal flight.",
        "CEP 50 %" => "Radius of the circle around the mean landing point that holds half of the landings.",
        "Ellipse major" => "Long axis of the ellipse that holds 95 % of the landings.",
        "Ellipse minor" => "Short axis of the ellipse that holds 95 % of the landings.",
        _ => return None,
    })
}
