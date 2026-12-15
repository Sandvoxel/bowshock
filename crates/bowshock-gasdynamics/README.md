# bowshock-gasdynamics

Gas-dynamics solutions [Bowshock](https://github.com/Sandvoxel/bowshock)'s aerodynamics uses, and the reference solutions and
wind-tunnel data it is validated against:

- `blunt_nose`, `blunt_trailing_edge`, `fin_wave`: nose bluntness, blunt trailing edges and fin wave drag, used by the model;
- `taylor_maccoll`: supersonic cone flow (Taylor-Maccoll equation);
- `shock_expansion`: tangent-cone and shock-expansion theory for ogives;
- `arcas`, `arcas_stab`: geometry, axial-force and stability data of the half-scale Arcas sounding rocket (NASA TN D-4013 / D-4014);
- `anf`: the ANF validation data;
- `tp2005`: base pressure with cold air jets (NASA TP-2005).

Each module documents its sources, figure readings and uncertainties.

License: AGPL-3.0-or-later (see the repository's `LICENSE`).
