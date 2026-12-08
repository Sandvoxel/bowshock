# Basic Finner (Army-Navy Basic Finner, "ANF") as used by ISL (wire-suspension model, D = 20 mm)

Source drawing: Franzmann, Leopold, Mundt (2022) Fig. 2 (page 3 of the PDF); all dimensions in calibers (D = 20 mm, 1 cal = D). Read from the drawing and printed dimension lines:

| item | value |
|---|---|
| overall length | 10.0 D (printed) |
| nose | cone, 20 deg included angle (10 deg half-angle), length 2.84 D (the drawing gives the 20 deg angle; length 2.84 D follows from tan(10 deg) with D/2 radius: 0.5/tan(10deg)=2.836) |
| nose tip | sharp (the original DREV/BRL model has R 0.004 D; not stated in this paper) |
| body | cylinder D = 1.0, from 2.84 D to 10 D |
| fins | 4 (cruciform), rectangular planform: chord 1.0 D, exposed span 1.0 D (measured from body surface), flush with the base (trailing edge at x = 10 D) |
| fin section | thickness 0.08 D at the trailing edge; wedge to a sharp leading edge (see DREV-TM-9703 sec. 3.1; this paper's drawing shows only the 0.08 D dimension) |
| centre of gravity = centre of rotation | 6.0 D from the nose (printed on the drawing) -- NOT the 5.5 D of the DREV range model |
| reference area / length | A = pi D^2/4 (3.14e-4 m^2), reference length D = 20 mm |
| roll | fins at 0 deg ("plus"), no cant |
| model | solid steel; a lighter aluminium model for the high-frequency tests |
| blockage | 0.26 % of the tunnel cross-section |
| mounting | eight 0.5 mm steel wires (suspension) so no sting; four central wires define the pitch axis |

The Mach numbers measured were 0.6-2.0 in the ISL trisonic tunnel (wind-on, 263 tests for the Basic Finner).
