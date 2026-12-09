# Bowshock vs RASAero II: the full tables

Written by `tools/compare-rasaero/run.sh` (the `compare` step); the discussion is in [rasaero-comparison.md](rasaero-comparison.md). Per rocket: the conditions, the worst case
over Mach 0.1-4 in steps of 0.01, the static aerodynamics at Mach 0.3 / 0.8 / 1.2 / 2.0 / 3.0 / 4.0 with Bowshock's drag by source (friction / pressure / base / fins / lugs), and for the two
diagnosed rockets the drag with the launch guides, the fin thickness and the fins removed. Cd on the reference area; CP in inches from the nose tip; CNα per radian.
Bowshock is run on RASAero II's Reynolds number and the same roughness.

# dual_parachute

Bowshock import warnings: 6. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.0323e7, ISA sea level on the 58.15 in the rocket measures here 1.0323e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -41.9% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -35.1% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -41.9% | 4.00 |
| Cd power-off, mean \|Δ\| | 32.7 % | |
| Cd power-on | -42.3% | 4.00 |
| CNα, α = 0 | +34.7% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +32.6% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -9.8% | 2.87 |
| CP, α = 0 (cal) | -1.253 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.414 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -1.253 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 2.230 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1434 | 0.7734 | -32.4% | 1.1277 | 0.7489 | -33.6% | 14.621 | 18.377 | +25.7% | 20.433 | 47.39 | 48.29 | +0.404 | 0.365/0.000/0.049/0.309/0.050 |
| 0.8 | 1.0194 | 0.8057 | -21.0% | 0.9966 | 0.7674 | -23.0% | 14.621 | 19.387 | +32.6% | 21.467 | 47.39 | 48.15 | +0.340 | 0.345/0.000/0.077/0.317/0.067 |
| 1.2 | 1.3841 | 1.0301 | -25.6% | 1.3415 | 1.0453 | -22.1% | 23.026 | 24.350 | +5.8% | 26.693 | 49.41 | 49.81 | +0.178 | 0.293/0.044/0.225/0.377/0.092 |
| 2 | 1.1678 | 0.8131 | -30.4% | 1.1249 | 0.8015 | -28.7% | 19.582 | 17.941 | -8.4% | 20.529 | 48.36 | 47.25 | -0.495 | 0.214/0.040/0.145/0.347/0.068 |
| 3 | 1.0319 | 0.6440 | -37.6% | 0.9963 | 0.6232 | -37.5% | 14.435 | 13.047 | -9.6% | 15.259 | 45.65 | 43.47 | -0.978 | 0.141/0.037/0.090/0.313/0.063 |
| 4 | 0.9496 | 0.5514 | -41.9% | 0.9248 | 0.5332 | -42.3% | 11.779 | 10.739 | -8.8% | 12.350 | 43.17 | 40.38 | -1.253 | 0.097/0.035/0.065/0.292/0.063 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 1.1434 \| 0.7734 (-32.4%) | 1.0194 \| 0.8057 (-21.0%) | 1.3841 \| 1.0301 (-25.6%) | 1.1678 \| 0.8131 (-30.4%) | 1.0319 \| 0.6440 (-37.6%) | 0.9496 \| 0.5514 (-41.9%) |
| halflug | 1.1434 \| 0.7734 (-32.4%) | 1.0194 \| 0.8057 (-21.0%) | 1.3841 \| 1.0301 (-25.6%) | 1.1678 \| 0.8131 (-30.4%) | 1.0319 \| 0.6440 (-37.6%) | 0.9496 \| 0.5514 (-41.9%) |
| nolugs | 0.9462 \| 0.7231 (-23.6%) | 0.7673 \| 0.7385 (-3.8%) | 1.0993 \| 0.9384 (-14.6%) | 0.9577 \| 0.7455 (-22.2%) | 0.8219 \| 0.5806 (-29.4%) | 0.7396 \| 0.4886 (-33.9%) |
| thinfins | 0.4376 \| 0.5530 (+26.4%) | 0.4281 \| 0.5537 (+29.3%) | 0.5902 \| 0.6787 (+15.0%) | 0.4311 \| 0.4875 (+13.1%) | 0.3105 \| 0.3296 (+6.2%) | 0.2470 \| 0.2418 (-2.1%) |
| bare | 0.4246 \| 0.4140 (-2.5%) | 0.4190 \| 0.4214 (+0.6%) | 0.5728 \| 0.5616 (-2.0%) | 0.4112 \| 0.3988 (-3.0%) | 0.2904 \| 0.2678 (-7.8%) | 0.2272 \| 0.1966 (-13.5%) |
| bare, smooth surface, laminar to turbulent | 0.3483 \| 0.3248 (-6.7%) | 0.3183 \| 0.3167 (-0.5%) | 0.4763 \| 0.4728 (-0.8%) | 0.3459 \| 0.3472 (+0.4%) | 0.2513 \| 0.2506 (-0.3%) | 0.1928 \| 0.1960 (+1.7%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.3651, pressure 0.0000, base 0.0489 (total 0.4140; RASAero II 0.4246)
- Mach 1.2: friction 0.2926, pressure 0.0440, base 0.2250 (total 0.5616; RASAero II 0.5728)
- Mach 2: friction 0.2142, pressure 0.0396, base 0.1450 (total 0.3988; RASAero II 0.4112)


# simple_conical_nose

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.4% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -41.3% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -42.4% | 4.00 |
| Cd power-off, mean \|Δ\| | 37.4 % | |
| Cd power-on | -43.7% | 0.10 |
| CNα, α = 0 | +33.9% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +32.3% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -13.4% | 2.27 |
| CP, α = 0 (cal) | -0.943 | 3.65 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.242 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.943 | 3.65 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9495 | 0.5594 | -41.1% | 0.9424 | 0.5314 | -43.6% | 11.876 | 14.988 | +26.2% | 16.029 | 12.71 | 12.94 | +0.237 | 0.275/0.013/0.056/0.183/0.033 |
| 0.8 | 0.9525 | 0.6118 | -35.8% | 0.9423 | 0.5686 | -39.7% | 11.876 | 15.706 | +32.3% | 16.798 | 12.71 | 12.89 | +0.190 | 0.260/0.013/0.086/0.217/0.036 |
| 1.2 | 1.3797 | 0.9707 | -29.6% | 1.3605 | 1.0395 | -23.6% | 18.951 | 19.476 | +2.8% | 20.761 | 13.48 | 13.28 | -0.204 | 0.221/0.086/0.225/0.399/0.040 |
| 2 | 1.1459 | 0.7520 | -34.4% | 1.1266 | 0.7583 | -32.7% | 16.547 | 14.454 | -12.6% | 15.984 | 13.28 | 12.55 | -0.738 | 0.161/0.060/0.145/0.343/0.043 |
| 3 | 0.9850 | 0.6051 | -38.6% | 0.9690 | 0.5971 | -38.4% | 12.786 | 11.182 | -12.5% | 12.728 | 12.59 | 11.69 | -0.913 | 0.106/0.050/0.090/0.316/0.043 |
| 4 | 0.9068 | 0.5222 | -42.4% | 0.8956 | 0.5143 | -42.6% | 10.659 | 9.454 | -11.3% | 11.040 | 11.93 | 11.01 | -0.935 | 0.072/0.045/0.065/0.297/0.044 |

# simple_model_rocket

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.1% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -42.1% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -42.1% | 4.00 |
| Cd power-off, mean \|Δ\| | 37.4 % | |
| Cd power-on | -44.4% | 0.10 |
| CNα, α = 0 | +33.9% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +32.3% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -14.7% | 2.63 |
| CP, α = 0 (cal) | -0.880 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.269 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.880 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9614 | 0.5588 | -41.9% | 0.9543 | 0.5315 | -44.3% | 11.876 | 14.988 | +26.2% | 16.079 | 12.57 | 12.83 | +0.264 | 0.288/0.000/0.055/0.183/0.033 |
| 0.8 | 0.9642 | 0.6100 | -36.7% | 0.9540 | 0.5677 | -40.5% | 11.876 | 15.706 | +32.3% | 16.851 | 12.57 | 12.79 | +0.222 | 0.272/0.000/0.085/0.217/0.036 |
| 1.2 | 1.3773 | 0.9665 | -29.8% | 1.3581 | 1.0353 | -23.8% | 19.215 | 19.476 | +1.4% | 20.823 | 13.27 | 13.20 | -0.074 | 0.231/0.071/0.225/0.399/0.040 |
| 2 | 1.1531 | 0.7599 | -34.1% | 1.1338 | 0.7663 | -32.4% | 16.769 | 14.454 | -13.8% | 16.055 | 13.07 | 12.44 | -0.641 | 0.169/0.061/0.145/0.343/0.043 |
| 3 | 0.9960 | 0.6152 | -38.2% | 0.9799 | 0.6072 | -38.0% | 13.052 | 11.182 | -14.3% | 12.800 | 12.36 | 11.55 | -0.822 | 0.111/0.055/0.090/0.316/0.043 |
| 4 | 0.9196 | 0.5327 | -42.1% | 0.9085 | 0.5248 | -42.2% | 11.027 | 9.454 | -14.3% | 11.113 | 11.71 | 10.84 | -0.880 | 0.075/0.052/0.065/0.297/0.044 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 0.9614 \| 0.5588 (-41.9%) | 0.9642 \| 0.6100 (-36.7%) | 1.3773 \| 0.9665 (-29.8%) | 1.1531 \| 0.7599 (-34.1%) | 0.9960 \| 0.6152 (-38.2%) | 0.9196 \| 0.5327 (-42.1%) |
| halflug | 0.9614 \| 0.5524 (-42.5%) | 0.9642 \| 0.6038 (-37.4%) | 1.3773 \| 0.9603 (-30.3%) | 1.1531 \| 0.7538 (-34.6%) | 0.9960 \| 0.6090 (-38.8%) | 0.9196 \| 0.5266 (-42.7%) |
| nolugs | 0.7360 \| 0.5263 (-28.5%) | 0.7388 \| 0.5740 (-22.3%) | 1.0456 \| 0.9265 (-11.4%) | 0.8133 \| 0.7173 (-11.8%) | 0.6562 \| 0.5717 (-12.9%) | 0.5810 \| 0.4891 (-15.8%) |
| thinfins | 0.3612 \| 0.4789 (+32.6%) | 0.3570 \| 0.4876 (+36.6%) | 0.5430 \| 0.6492 (+19.6%) | 0.3957 \| 0.4666 (+17.9%) | 0.2881 \| 0.3210 (+11.4%) | 0.2324 \| 0.2399 (+3.3%) |
| bare | 0.3414 \| 0.3431 (+0.5%) | 0.3369 \| 0.3572 (+6.0%) | 0.5185 \| 0.5272 (+1.7%) | 0.3760 \| 0.3748 (-0.3%) | 0.2700 \| 0.2562 (-5.1%) | 0.2150 \| 0.1920 (-10.7%) |
| bare, smooth surface, laminar to turbulent | 0.2586 \| 0.2477 (-4.2%) | 0.2492 \| 0.2644 (+6.1%) | 0.4317 \| 0.4418 (+2.3%) | 0.3188 \| 0.3226 (+1.2%) | 0.2361 \| 0.2341 (-0.9%) | 0.1857 \| 0.1861 (+0.2%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.2885, pressure 0.0000, base 0.0547 (total 0.3431; RASAero II 0.3414)
- Mach 1.2: friction 0.2312, pressure 0.0711, base 0.2250 (total 0.5272; RASAero II 0.5185)
- Mach 2: friction 0.1692, pressure 0.0606, base 0.1450 (total 0.3748; RASAero II 0.3760)


# spaceport_final

Bowshock import warnings: 5. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: this tube has 1 rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 3.4971e7, ISA sea level on the 197.00 in the rocket measures here 3.4971e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -35.1% | 0.93 |
| Cd power-off, Mach ≤ 0.8 | -32.2% | 0.70 |
| Cd power-off, Mach ≥ 1.2 | -28.5% | 3.50 |
| Cd power-off, mean \|Δ\| | 25.3 % | |
| Cd power-on | -39.2% | 0.93 |
| CNα, α = 0 | +42.1% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +40.1% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +28.5% | 1.31 |
| CP, α = 0 (cal) | +0.677 | 1.33 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.355 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.677 | 1.33 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 6.170 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.8252 | 0.5861 | -29.0% | 0.8115 | 0.5612 | -30.8% | 18.506 | 24.749 | +33.7% | 27.379 | 138.41 | 140.54 | +0.345 | 0.352/0.000/0.050/0.158/0.026 |
| 0.8 | 0.8980 | 0.6166 | -31.3% | 0.8782 | 0.5777 | -34.2% | 18.506 | 25.929 | +40.1% | 28.363 | 138.41 | 140.27 | +0.300 | 0.332/0.000/0.078/0.172/0.035 |
| 1.2 | 1.0545 | 0.8680 | -17.7% | 1.0175 | 0.8960 | -11.9% | 25.761 | 32.173 | +24.9% | 34.333 | 141.38 | 145.07 | +0.599 | 0.282/0.039/0.225/0.275/0.047 |
| 2 | 0.8586 | 0.6789 | -20.9% | 0.8213 | 0.6871 | -16.3% | 22.342 | 25.346 | +13.4% | 26.138 | 137.83 | 137.74 | -0.014 | 0.206/0.035/0.145/0.256/0.036 |
| 3 | 0.7097 | 0.5271 | -25.7% | 0.6788 | 0.5114 | -24.7% | 16.606 | 18.174 | +9.4% | 19.039 | 131.25 | 129.73 | -0.247 | 0.136/0.033/0.090/0.235/0.034 |
| 4 | 0.6279 | 0.4496 | -28.4% | 0.6063 | 0.4342 | -28.4% | 13.402 | 14.576 | +8.8% | 15.615 | 125.11 | 122.85 | -0.366 | 0.102/0.031/0.065/0.219/0.033 |

# spaceport_subscale_rev4

Bowshock import warnings: 3. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.6864e7, ISA sea level on the 95.00 in the rocket measures here 1.6864e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -18.8% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -18.8% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -14.0% | 3.62 |
| Cd power-off, mean \|Δ\| | 10.8 % | |
| Cd power-on | -21.1% | 0.10 |
| CNα, α = 0 | +50.1% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +46.0% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +28.9% | 1.20 |
| CP, α = 0 (cal) | -0.658 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.496 | 0.60 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.658 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 3.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.7226 | 0.5937 | -17.8% | 0.7157 | 0.5705 | -20.3% | 16.750 | 22.524 | +34.5% | 25.142 | 67.14 | 68.57 | +0.476 | 0.410/0.000/0.046/0.137/0.000 |
| 0.8 | 0.7559 | 0.6746 | -10.8% | 0.7459 | 0.6382 | -14.4% | 16.750 | 24.457 | +46.0% | 27.109 | 67.14 | 68.47 | +0.444 | 0.387/0.000/0.073/0.215/0.000 |
| 1.2 | 1.1373 | 1.0865 | -4.5% | 1.1187 | 1.1566 | +3.4% | 24.587 | 31.688 | +28.9% | 34.629 | 68.97 | 70.76 | +0.598 | 0.328/0.071/0.225/0.462/0.000 |
| 2 | 0.9429 | 0.8643 | -8.3% | 0.9242 | 0.8819 | -4.6% | 17.585 | 18.507 | +5.2% | 21.379 | 65.37 | 64.26 | -0.368 | 0.240/0.061/0.145/0.418/0.000 |
| 3 | 0.7897 | 0.6997 | -11.4% | 0.7742 | 0.6934 | -10.4% | 12.717 | 13.105 | +3.1% | 15.012 | 60.14 | 58.29 | -0.618 | 0.158/0.055/0.090/0.397/0.000 |
| 4 | 0.7052 | 0.6104 | -13.4% | 0.6943 | 0.6030 | -13.2% | 10.429 | 10.747 | +3.1% | 11.566 | 55.71 | 53.74 | -0.658 | 0.112/0.052/0.065/0.381/0.000 |

# two_stage

Bowshock import warnings: 10. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.4335e7, ISA sea level on the 80.75 in the rocket measures here 1.4335e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -40.7% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -38.0% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -40.7% | 4.00 |
| Cd power-off, mean \|Δ\| | 33.6 % | |
| Cd power-on | -40.8% | 4.00 |
| CNα, α = 0 | +54.2% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +45.3% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -11.0% | 2.78 |
| CP, α = 0 (cal) | -0.712 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.241 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.712 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 4.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.3557 | 0.8848 | -34.7% | 1.3537 | 0.8566 | -36.7% | 28.536 | 35.793 | +25.4% | 37.357 | 60.64 | 61.19 | +0.138 | 0.270/0.000/0.056/0.528/0.031 |
| 0.8 | 1.1300 | 0.9433 | -16.5% | 1.1272 | 0.8997 | -20.2% | 28.536 | 41.467 | +45.3% | 43.048 | 60.64 | 61.61 | +0.241 | 0.255/0.000/0.087/0.560/0.041 |
| 1.2 | 1.7934 | 1.2888 | -28.1% | 1.7882 | 1.3895 | -22.3% | 48.725 | 48.918 | +0.4% | 50.606 | 62.57 | 62.66 | +0.024 | 0.216/0.104/0.225/0.688/0.056 |
| 2 | 1.6475 | 1.0934 | -33.6% | 1.6423 | 1.1021 | -32.9% | 25.632 | 23.082 | -9.9% | 24.555 | 59.20 | 57.54 | -0.415 | 0.158/0.090/0.145/0.659/0.042 |
| 3 | 1.5127 | 0.9300 | -38.5% | 1.5084 | 0.9287 | -38.4% | 17.738 | 15.806 | -10.9% | 16.347 | 55.58 | 53.30 | -0.569 | 0.104/0.082/0.090/0.615/0.039 |
| 4 | 1.4207 | 0.8419 | -40.7% | 1.4177 | 0.8399 | -40.8% | 13.986 | 12.678 | -9.3% | 13.256 | 53.07 | 50.22 | -0.712 | 0.073/0.078/0.065/0.588/0.039 |

## Summary

| rocket | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst Cd power-on Δ | worst Cd power-off Δ | mean \|Cd Δ\| | at Mach |
|---|---|---|---|---|---|---|
| dual_parachute | +0.414 / -1.253 | +32.6% / -9.8% | -42.3% | -41.9% (Mach ≤ 0.8: -35.1%; ≥ 1.2: -41.9%) | 32.7 % | 4.00 |
| simple_conical_nose | +0.242 / -0.943 | +32.3% / -13.4% | -43.7% | -42.4% (Mach ≤ 0.8: -41.3%; ≥ 1.2: -42.4%) | 37.4 % | 4.00 |
| simple_model_rocket | +0.269 / -0.880 | +32.3% / -14.7% | -44.4% | -42.1% (Mach ≤ 0.8: -42.1%; ≥ 1.2: -42.1%) | 37.4 % | 0.10 |
| spaceport_final | +0.355 / +0.677 | +40.1% / +28.5% | -39.2% | -35.1% (Mach ≤ 0.8: -32.2%; ≥ 1.2: -28.5%) | 25.3 % | 0.93 |
| spaceport_subscale_rev4 | +0.496 / -0.658 | +46.0% / +28.9% | -21.1% | -18.8% (Mach ≤ 0.8: -18.8%; ≥ 1.2: -14.0%) | 10.8 % | 0.10 |
| two_stage | +0.241 / -0.712 | +45.3% / -11.0% | -40.8% | -40.7% (Mach ≤ 0.8: -38.0%; ≥ 1.2: -40.7%) | 33.6 % | 4.00 |

## Three-way: OpenRocket | Bowshock | RASAero II (alpha 0, power-off)

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| dual_parachute | 0.3 | 0.8148 \| 0.7734 \| 1.1434 | 14.71 \| 18.38 \| 14.62 | 1.2047 \| 1.2265 \| 1.2037 | -5.1% | -32.4% | +40.3% |
| dual_parachute | 0.8 | 0.8969 \| 0.8057 \| 1.0194 | 15.33 \| 19.39 \| 14.62 | 1.2161 \| 1.2229 \| 1.2037 | -10.2% | -21.0% | +13.7% |
| dual_parachute | 1.2 | 0.9030 \| 1.0301 \| 1.3841 | 16.23 \| 24.35 \| 23.03 | 1.2347 \| 1.2652 \| 1.2551 | +14.1% | -25.6% | +53.3% |
| dual_parachute | 2 | 0.7008 \| 0.8131 \| 1.1678 | 10.03 \| 17.94 \| 19.58 | 1.1457 \| 1.2002 \| 1.2283 | +16.0% | -30.4% | +66.6% |
| dual_parachute | 3 | 0.5684 \| 0.6440 \| 1.0319 | 6.92 \| 13.05 \| 14.44 | 1.0340 \| 1.1042 \| 1.1596 | +13.3% | -37.6% | +81.5% |
| dual_parachute | 4 | 0.4822 \| 0.5514 \| 0.9496 | 5.59 \| 10.74 \| 11.78 | 0.9477 \| 1.0256 \| 1.0966 | +14.4% | -41.9% | +96.9% |
| simple_conical_nose | 0.3 | 0.6302 \| 0.5594 \| 0.9495 | 11.97 \| 14.99 \| 11.88 | 0.3231 \| 0.3287 \| 0.3227 | -11.2% | -41.1% | +50.7% |
| simple_conical_nose | 0.8 | 0.8091 \| 0.6118 \| 0.9525 | 12.64 \| 15.71 \| 11.88 | 0.3276 \| 0.3275 \| 0.3227 | -24.4% | -35.8% | +17.7% |
| simple_conical_nose | 1.2 | 0.9823 \| 0.9707 \| 1.3797 | 13.87 \| 19.48 \| 18.95 | 0.3357 \| 0.3373 \| 0.3424 | -1.2% | -29.6% | +40.4% |
| simple_conical_nose | 2 | 0.7412 \| 0.7520 \| 1.1459 | 8.96 \| 14.45 \| 16.55 | 0.3136 \| 0.3188 \| 0.3372 | +1.5% | -34.4% | +54.6% |
| simple_conical_nose | 3 | 0.6067 \| 0.6051 \| 0.9850 | 6.26 \| 11.18 \| 12.79 | 0.2839 \| 0.2970 \| 0.3198 | -0.3% | -38.6% | +62.4% |
| simple_conical_nose | 4 | 0.5285 \| 0.5222 \| 0.9068 | 5.11 \| 9.45 \| 10.66 | 0.2612 \| 0.2796 \| 0.3030 | -1.2% | -42.4% | +71.6% |
| simple_model_rocket | 0.3 | 0.6339 \| 0.5588 \| 0.9614 | 11.97 \| 14.99 \| 11.88 | 0.3198 \| 0.3260 \| 0.3194 | -11.9% | -41.9% | +51.7% |
| simple_model_rocket | 0.8 | 0.8046 \| 0.6100 \| 0.9642 | 12.64 \| 15.71 \| 11.88 | 0.3244 \| 0.3249 \| 0.3194 | -24.2% | -36.7% | +19.8% |
| simple_model_rocket | 1.2 | 0.8798 \| 0.9665 \| 1.3773 | 13.87 \| 19.48 \| 19.22 | 0.3327 \| 0.3352 \| 0.3371 | +9.9% | -29.8% | +56.6% |
| simple_model_rocket | 2 | 0.6821 \| 0.7599 \| 1.1531 | 8.96 \| 14.45 \| 16.77 | 0.3090 \| 0.3160 \| 0.3320 | +11.4% | -34.1% | +69.1% |
| simple_model_rocket | 3 | 0.5583 \| 0.6152 \| 0.9960 | 6.26 \| 11.18 \| 13.05 | 0.2774 \| 0.2934 \| 0.3139 | +10.2% | -38.2% | +78.4% |
| simple_model_rocket | 4 | 0.4841 \| 0.5327 \| 0.9196 | 5.11 \| 9.45 \| 11.03 | 0.2533 \| 0.2753 \| 0.2973 | +10.0% | -42.1% | +90.0% |
| spaceport_final | 0.3 | 0.6377 \| 0.5861 \| 0.8252 | 18.63 \| 24.75 \| 18.51 | 3.5186 \| 3.5698 \| 3.5157 | -8.1% | -29.0% | +29.4% |
| spaceport_final | 0.8 | 0.7549 \| 0.6166 \| 0.8980 | 19.44 \| 25.93 \| 18.51 | 3.5487 \| 3.5628 \| 3.5157 | -18.3% | -31.3% | +19.0% |
| spaceport_final | 1.2 | 0.7838 \| 0.8680 \| 1.0545 | 21.00 \| 32.17 \| 25.76 | 3.5822 \| 3.6848 \| 3.5910 | +10.7% | -17.7% | +34.5% |
| spaceport_final | 2 | 0.5849 \| 0.6789 \| 0.8586 | 13.18 \| 25.35 \| 22.34 | 3.3577 \| 3.4987 \| 3.5008 | +16.1% | -20.9% | +46.8% |
| spaceport_final | 3 | 0.4558 \| 0.5271 \| 0.7097 | 8.84 \| 18.17 \| 16.61 | 3.1025 \| 3.2951 \| 3.3339 | +15.6% | -25.7% | +55.7% |
| spaceport_final | 4 | 0.3767 \| 0.4496 \| 0.6279 | 7.00 \| 14.58 \| 13.40 | 2.8950 \| 3.1204 \| 3.1777 | +19.4% | -28.4% | +66.7% |
| spaceport_subscale_rev4 | 0.3 | 0.6842 \| 0.5937 \| 0.7226 | 16.93 \| 22.52 \| 16.75 | 1.7074 \| 1.7417 \| 1.7054 | -13.2% | -17.8% | +5.6% |
| spaceport_subscale_rev4 | 0.8 | 0.8625 \| 0.6746 \| 0.7559 | 18.24 \| 24.46 \| 16.75 | 1.7252 \| 1.7393 \| 1.7054 | -21.8% | -10.8% | -12.4% |
| spaceport_subscale_rev4 | 1.2 | 0.9348 \| 1.0865 \| 1.1373 | 18.59 \| 31.69 \| 24.59 | 1.7372 \| 1.7974 \| 1.7518 | +16.2% | -4.5% | +21.7% |
| spaceport_subscale_rev4 | 2 | 0.7472 \| 0.8643 \| 0.9429 | 9.12 \| 18.51 \| 17.59 | 1.5491 \| 1.6323 \| 1.6604 | +15.7% | -8.3% | +26.2% |
| spaceport_subscale_rev4 | 3 | 0.6144 \| 0.6997 \| 0.7897 | 6.36 \| 13.11 \| 12.72 | 1.3782 \| 1.4806 \| 1.5277 | +13.9% | -11.4% | +28.5% |
| spaceport_subscale_rev4 | 4 | 0.5325 \| 0.6104 \| 0.7052 | 5.18 \| 10.75 \| 10.43 | 1.2498 \| 1.3649 \| 1.4151 | +14.6% | -13.4% | +32.4% |
| two_stage | 0.3 | 0.8946 \| 0.8848 \| 1.3557 | 29.06 \| 35.79 \| 28.54 | 1.5423 \| 1.5543 \| 1.5403 | -1.1% | -34.7% | +51.5% |
| two_stage | 0.8 | 1.0142 \| 0.9433 \| 1.1300 | 33.43 \| 41.47 \| 28.54 | 1.5640 \| 1.5648 \| 1.5403 | -7.0% | -16.5% | +11.4% |
| two_stage | 1.2 | 1.0695 \| 1.2888 \| 1.7934 | 35.00 \| 48.92 \| 48.72 | 1.5824 \| 1.5916 \| 1.5892 | +20.5% | -28.1% | +67.7% |
| two_stage | 2 | 0.9115 \| 1.0934 \| 1.6475 | 11.36 \| 23.08 \| 25.63 | 1.3977 \| 1.4616 \| 1.5038 | +19.9% | -33.6% | +80.7% |
| two_stage | 3 | 0.8024 \| 0.9300 \| 1.5127 | 7.73 \| 15.81 \| 17.74 | 1.2733 \| 1.3538 \| 1.4116 | +15.9% | -38.5% | +88.5% |
| two_stage | 4 | 0.7325 \| 0.8419 \| 1.4207 | 6.19 \| 12.68 \| 13.99 | 1.1756 \| 1.2756 \| 1.3479 | +14.9% | -40.7% | +94.0% |

## Not compared

- pods_powered: Fin Spike Pod Set [R]: pods, strap-on boosters and tube fins have no RASAero II equivalent (1 copies left out)
- pods_winglets: Wing pods: pods, strap-on boosters and tube fins have no RASAero II equivalent (2 copies left out)
- tube_fin_rocket: Tube fin set: pods, strap-on boosters and tube fins have no RASAero II equivalent (6 copies left out)
