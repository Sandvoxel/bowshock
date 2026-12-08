# AGARD-B standard model, 75 mm and 100 mm versions, DST Group Transonic Wind Tunnel (Melbourne)

Source drawing: Dawes-Lynch & Lee, AFMC 2018, Fig. 2 (PDF p2) and text. Everything below is PRINTED in that paper unless marked [computed] or [INFERENCE]. The paper gives the dimensions in units of the body diameter D; nothing was scaled from the drawing.

## Model dimensions (units of D; printed on Fig. 2)
- Two models: D = 75 mm (tested first, 2017) and D = 100 mm (second series, 2018). Standard AGARD-B proportions (AGARD Memorandum AG-4/M3 specification, ref [4] of the paper).
- Total length 8.5 D (printed). Ogive nose 3 D long (printed "3D"). Cylindrical body to the base, base plane at 8.5 D; D = 75 mm model length = 637.5 mm, 100 mm model = 850 mm [computed].
- Wing: "equilateral triangle delta wing with a symmetric circular arc profile" (text), span 4 D (printed "4D"), exposed root chord 2.598 D (printed) from the body-wing leading-edge junction at 4.5 D (= 3 D + 1.5 D) to the trailing edge; TE 1.402 D ahead of the base (printed "1.402D"). Therefore TE at 7.098 D from the nose, root chord (apex to TE) 3.464 D, apex at 3.634 D, planform area S_w = 6.928 D^2, MAC = 2.309 D [computed from the equilateral-triangle geometry; identical to the VTI/NACA AGARD-B description, see ../agardb_transonic_t38/geometry.md]. Wing thickness ratio 4 % (AGARD-B standard; not printed in this paper) [INFERENCE].
- Moment reference centre (MRC): 2.557 D upstream of the base (printed on Fig. 2) = 5.943 D from the nose [computed]; "coincident with the balance moment centre" for both models (text).
- Sting: tail sting joined to the six-component balance inside the base section of the model; sting diameter and length are NOT printed in the paper (Fig. 2 label only "STING"). Pitch/roll mount; sting column is translated vertically so the MRC stays on the tunnel centreline. [Not stated whether the standard 0.5 D sting was used.]
- Base-pressure taps: two tubes routed through the sting measuring base pressure at two locations 180 deg apart (ESP module +-5 psid).
- Protuberances / trips: none mentioned; transition conditions not stated.
- Blockage (frontal): D = 75 mm: 0.91 % at alpha = 0, 3.89 % at alpha = 15 deg; D = 100 mm: 1.21 % and 5.18 % (printed).

## Reference quantities
- The paper does not state S_ref or the moment reference length. The data reproduce the VTI/NAE/AEDC curves plotted on the same axes (CL 0.68 at 14 deg, CDf 0.011 at M=0.6, Cm slope 0.0049/deg at M=1.0), so the standard AGARD-B reference (wing planform area S_w = 6.928 D^2, mean chord 2.309 D, moment about 5.943 D, nose-up positive) is assumed [INFERENCE].
- In data.csv forces (CN, CNa, CD, CD0, CDb) are converted to S_ref = pi D^2/4: value_body = value_wing x 8.8213; Cm_body = Cm_published x 20.371 (= 8.8213 x 2.3094, reference S_body and D). Xcp in calibers from the nose tip, aft positive.
- Coefficients are wind-axis FOREBODY coefficients (CDf: base-pressure drag removed) except the explicitly labelled total CD in Fig. 6.
