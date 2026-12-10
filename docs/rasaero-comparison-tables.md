# Bowshock vs RASAero II: the full tables

Written by `tools/compare-rasaero/run.sh` (the `compare` step); the discussion is in [rasaero-comparison.md](rasaero-comparison.md). Per rocket: the conditions, the worst case
over Mach 0.1-4 in steps of 0.01, the static aerodynamics at Mach 0.3 / 0.8 / 1.2 / 2.0 / 3.0 / 4.0 with Bowshock's drag by source (friction / pressure / base / fins / lugs), and for the two
diagnosed rockets the drag with the launch guides, the fin thickness and the fins removed. Cd on the reference area; CP in inches from the nose tip; CNα per radian.
Bowshock is run on RASAero II's Reynolds number and the same roughness.


# dual_parachute

Bowshock import warnings: 7. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.0323e7, ISA sea level on the 58.15 in the rocket measures here 1.0323e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -41.9% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -33.5% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -41.9% | 4.00 |
| Cd power-off, mean \|Δ\| | 32.6 % | |
| Cd power-on | -42.3% | 4.00 |
| CNα, α = 0 | +35.1% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +33.0% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -9.3% | 2.85 |
| CP, α = 0 (cal) | -1.268 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.394 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -1.268 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 2.230 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1434 | 0.7906 | -30.9% | 1.1277 | 0.7575 | -32.8% | 14.621 | 18.438 | +26.1% | 20.494 | 47.39 | 48.24 | +0.383 | 0.365/0.000/0.066/0.309/0.050 |
| 0.8 | 1.0194 | 0.7972 | -21.8% | 0.9966 | 0.7631 | -23.4% | 14.621 | 19.449 | +33.0% | 21.528 | 47.39 | 48.10 | +0.321 | 0.345/0.000/0.068/0.317/0.067 |
| 1.2 | 1.3841 | 1.0301 | -25.6% | 1.3415 | 1.0453 | -22.1% | 23.026 | 24.412 | +6.0% | 26.754 | 49.41 | 49.77 | +0.160 | 0.293/0.044/0.225/0.377/0.092 |
| 2 | 1.1678 | 0.8131 | -30.4% | 1.1249 | 0.8015 | -28.7% | 19.582 | 18.002 | -8.1% | 20.590 | 48.36 | 47.21 | -0.515 | 0.214/0.040/0.145/0.347/0.068 |
| 3 | 1.0319 | 0.6440 | -37.6% | 0.9963 | 0.6232 | -37.5% | 14.435 | 13.108 | -9.2% | 15.321 | 45.65 | 43.43 | -0.996 | 0.141/0.037/0.090/0.313/0.063 |
| 4 | 0.9496 | 0.5514 | -41.9% | 0.9248 | 0.5332 | -42.3% | 11.779 | 10.800 | -8.3% | 12.411 | 43.17 | 40.34 | -1.268 | 0.097/0.035/0.065/0.292/0.063 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 1.1434 \| 0.7906 (-30.9%) | 1.0194 \| 0.7972 (-21.8%) | 1.3841 \| 1.0301 (-25.6%) | 1.1678 \| 0.8131 (-30.4%) | 1.0319 \| 0.6440 (-37.6%) | 0.9496 \| 0.5514 (-41.9%) |
| halflug | 1.1434 \| 0.7906 (-30.9%) | 1.0194 \| 0.7972 (-21.8%) | 1.3841 \| 1.0301 (-25.6%) | 1.1678 \| 0.8131 (-30.4%) | 1.0319 \| 0.6440 (-37.6%) | 0.9496 \| 0.5514 (-41.9%) |
| nolugs | 0.9462 \| 0.7404 (-21.7%) | 0.7673 \| 0.7300 (-4.9%) | 1.0993 \| 0.9384 (-14.6%) | 0.9577 \| 0.7455 (-22.2%) | 0.8219 \| 0.5806 (-29.4%) | 0.7396 \| 0.4886 (-33.9%) |
| thinfins | 0.4376 \| 0.5702 (+30.3%) | 0.4281 \| 0.5452 (+27.4%) | 0.5902 \| 0.6787 (+15.0%) | 0.4311 \| 0.4875 (+13.1%) | 0.3105 \| 0.3296 (+6.2%) | 0.2470 \| 0.2418 (-2.1%) |
| bare | 0.4246 \| 0.4313 (+1.6%) | 0.4190 \| 0.4129 (-1.5%) | 0.5728 \| 0.5616 (-2.0%) | 0.4112 \| 0.3988 (-3.0%) | 0.2904 \| 0.2678 (-7.8%) | 0.2272 \| 0.1966 (-13.5%) |
| bare, smooth surface, laminar to turbulent | 0.3483 \| 0.3455 (-0.8%) | 0.3183 \| 0.3094 (-2.8%) | 0.4763 \| 0.4728 (-0.8%) | 0.3459 \| 0.3472 (+0.4%) | 0.2513 \| 0.2506 (-0.3%) | 0.1928 \| 0.1960 (+1.7%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.3651, pressure 0.0000, base 0.0662 (total 0.4313; RASAero II 0.4246)
- Mach 1.2: friction 0.2926, pressure 0.0440, base 0.2250 (total 0.5616; RASAero II 0.5728)
- Mach 2: friction 0.2142, pressure 0.0396, base 0.1450 (total 0.3988; RASAero II 0.4112)


# simple_conical_nose

Bowshock import warnings: 1. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.4% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -39.1% | 0.42 |
| Cd power-off, Mach ≥ 1.2 | -42.4% | 4.00 |
| Cd power-off, mean \|Δ\| | 37.2 % | |
| Cd power-on | -42.7% | 0.42 |
| CNα, α = 0 | +34.3% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +32.6% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -13.2% | 2.27 |
| CP, α = 0 (cal) | -0.948 | 3.62 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.234 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.948 | 3.62 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9495 | 0.5797 | -38.9% | 0.9424 | 0.5416 | -42.5% | 11.876 | 15.026 | +26.5% | 16.067 | 12.71 | 12.93 | +0.229 | 0.275/0.013/0.076/0.183/0.033 |
| 0.8 | 0.9525 | 0.6039 | -36.6% | 0.9423 | 0.5646 | -40.1% | 11.876 | 15.744 | +32.6% | 16.836 | 12.71 | 12.89 | +0.183 | 0.260/0.013/0.078/0.217/0.036 |
| 1.2 | 1.3797 | 0.9707 | -29.6% | 1.3605 | 1.0395 | -23.6% | 18.951 | 19.513 | +3.0% | 20.798 | 13.48 | 13.27 | -0.210 | 0.221/0.086/0.225/0.399/0.040 |
| 2 | 1.1459 | 0.7520 | -34.4% | 1.1266 | 0.7583 | -32.7% | 16.547 | 14.491 | -12.4% | 16.021 | 13.28 | 12.54 | -0.745 | 0.161/0.060/0.145/0.343/0.043 |
| 3 | 0.9850 | 0.6051 | -38.6% | 0.9690 | 0.5971 | -38.4% | 12.786 | 11.219 | -12.3% | 12.766 | 12.59 | 11.69 | -0.920 | 0.106/0.050/0.090/0.316/0.043 |
| 4 | 0.9068 | 0.5222 | -42.4% | 0.8956 | 0.5143 | -42.6% | 10.659 | 9.491 | -11.0% | 11.078 | 11.93 | 11.00 | -0.940 | 0.072/0.045/0.065/0.297/0.044 |

# simple_model_rocket

Bowshock import warnings: 1. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.1% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -40.0% | 0.42 |
| Cd power-off, Mach ≥ 1.2 | -42.1% | 4.00 |
| Cd power-off, mean \|Δ\| | 37.3 % | |
| Cd power-on | -43.4% | 0.42 |
| CNα, α = 0 | +34.3% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +32.6% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -14.4% | 2.63 |
| CP, α = 0 (cal) | -0.884 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.262 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.884 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9614 | 0.5786 | -39.8% | 0.9543 | 0.5414 | -43.3% | 11.876 | 15.026 | +26.5% | 16.117 | 12.57 | 12.83 | +0.256 | 0.288/0.000/0.074/0.183/0.033 |
| 0.8 | 0.9642 | 0.6019 | -37.6% | 0.9540 | 0.5636 | -40.9% | 11.876 | 15.744 | +32.6% | 16.888 | 12.57 | 12.79 | +0.215 | 0.272/0.000/0.077/0.217/0.036 |
| 1.2 | 1.3773 | 0.9665 | -29.8% | 1.3581 | 1.0353 | -23.8% | 19.215 | 19.513 | +1.6% | 20.860 | 13.27 | 13.19 | -0.080 | 0.231/0.071/0.225/0.399/0.040 |
| 2 | 1.1531 | 0.7599 | -34.1% | 1.1338 | 0.7663 | -32.4% | 16.769 | 14.491 | -13.6% | 16.093 | 13.07 | 12.43 | -0.648 | 0.169/0.061/0.145/0.343/0.043 |
| 3 | 0.9960 | 0.6152 | -38.2% | 0.9799 | 0.6072 | -38.0% | 13.052 | 11.219 | -14.0% | 12.838 | 12.36 | 11.54 | -0.828 | 0.111/0.055/0.090/0.316/0.043 |
| 4 | 0.9196 | 0.5327 | -42.1% | 0.9085 | 0.5248 | -42.2% | 11.027 | 9.491 | -13.9% | 11.150 | 11.71 | 10.84 | -0.884 | 0.075/0.052/0.065/0.297/0.044 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 0.9614 \| 0.5786 (-39.8%) | 0.9642 \| 0.6019 (-37.6%) | 1.3773 \| 0.9665 (-29.8%) | 1.1531 \| 0.7599 (-34.1%) | 0.9960 \| 0.6152 (-38.2%) | 0.9196 \| 0.5327 (-42.1%) |
| halflug | 0.9614 \| 0.5722 (-40.5%) | 0.9642 \| 0.5957 (-38.2%) | 1.3773 \| 0.9603 (-30.3%) | 1.1531 \| 0.7538 (-34.6%) | 0.9960 \| 0.6090 (-38.8%) | 0.9196 \| 0.5266 (-42.7%) |
| nolugs | 0.7360 \| 0.5461 (-25.8%) | 0.7388 \| 0.5659 (-23.4%) | 1.0456 \| 0.9265 (-11.4%) | 0.8133 \| 0.7173 (-11.8%) | 0.6562 \| 0.5717 (-12.9%) | 0.5810 \| 0.4891 (-15.8%) |
| thinfins | 0.3612 \| 0.4987 (+38.1%) | 0.3570 \| 0.4795 (+34.3%) | 0.5430 \| 0.6492 (+19.6%) | 0.3957 \| 0.4666 (+17.9%) | 0.2881 \| 0.3210 (+11.4%) | 0.2324 \| 0.2399 (+3.3%) |
| bare | 0.3414 \| 0.3629 (+6.3%) | 0.3369 \| 0.3491 (+3.6%) | 0.5185 \| 0.5272 (+1.7%) | 0.3760 \| 0.3748 (-0.3%) | 0.2700 \| 0.2562 (-5.1%) | 0.2150 \| 0.1920 (-10.7%) |
| bare, smooth surface, laminar to turbulent | 0.2586 \| 0.2742 (+6.0%) | 0.2492 \| 0.2597 (+4.2%) | 0.4317 \| 0.4418 (+2.3%) | 0.3188 \| 0.3226 (+1.2%) | 0.2361 \| 0.2341 (-0.9%) | 0.1857 \| 0.1861 (+0.2%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.2885, pressure 0.0000, base 0.0745 (total 0.3629; RASAero II 0.3414)
- Mach 1.2: friction 0.2312, pressure 0.0711, base 0.2250 (total 0.5272; RASAero II 0.5185)
- Mach 2: friction 0.1692, pressure 0.0606, base 0.1450 (total 0.3748; RASAero II 0.3760)


# spaceport_final

Bowshock import warnings: 8. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: this tube has 1 rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area; the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 3.4971e7, ISA sea level on the 197.00 in the rocket measures here 3.4971e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -54.2% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -34.9% | 0.80 |
| Cd power-off, Mach ≥ 1.2 | -54.2% | 4.00 |
| Cd power-off, mean \|Δ\| | 39.7 % | |
| Cd power-on | -55.1% | 4.00 |
| CNα, α = 0 | +42.5% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +40.5% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +28.8% | 1.31 |
| CP, α = 0 (cal) | +0.666 | 1.33 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.342 | 0.40 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.666 | 1.33 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 6.170 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.8252 | 0.6011 | -27.2% | 0.8115 | 0.5674 | -30.1% | 18.506 | 24.824 | +34.1% | 27.454 | 138.41 | 140.47 | +0.333 | 0.352/0.000/0.067/0.155/0.026 |
| 0.8 | 0.8980 | 0.5843 | -34.9% | 0.8782 | 0.5496 | -37.4% | 18.506 | 26.004 | +40.5% | 28.438 | 138.41 | 140.20 | +0.289 | 0.332/0.000/0.069/0.148/0.035 |
| 1.2 | 1.0545 | 0.7745 | -26.6% | 1.0175 | 0.8025 | -21.1% | 25.761 | 32.248 | +25.2% | 34.408 | 141.38 | 145.00 | +0.587 | 0.282/0.039/0.225/0.181/0.047 |
| 2 | 0.8586 | 0.5383 | -37.3% | 0.8213 | 0.5465 | -33.5% | 22.342 | 25.421 | +13.8% | 26.213 | 137.83 | 137.68 | -0.025 | 0.206/0.035/0.145/0.116/0.036 |
| 3 | 0.7097 | 0.3715 | -47.7% | 0.6788 | 0.3557 | -47.6% | 16.606 | 18.249 | +9.9% | 19.114 | 131.25 | 129.67 | -0.257 | 0.136/0.033/0.090/0.079/0.034 |
| 4 | 0.6279 | 0.2876 | -54.2% | 0.6063 | 0.2722 | -55.1% | 13.402 | 14.651 | +9.3% | 15.690 | 125.11 | 122.81 | -0.372 | 0.102/0.031/0.065/0.057/0.033 |

# spaceport_subscale_rev4

Bowshock import warnings: 4. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.6864e7, ISA sea level on the 95.00 in the rocket measures here 1.6864e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -55.9% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -23.1% | 0.80 |
| Cd power-off, Mach ≥ 1.2 | -55.9% | 4.00 |
| Cd power-off, mean \|Δ\| | 36.6 % | |
| Cd power-on | -56.3% | 4.00 |
| CNα, α = 0 | +50.6% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +46.5% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +29.2% | 1.20 |
| CP, α = 0 (cal) | -0.659 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.480 | 0.60 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.659 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 3.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.7226 | 0.6020 | -16.7% | 0.7157 | 0.5707 | -20.3% | 16.750 | 22.598 | +34.9% | 25.216 | 67.14 | 68.52 | +0.459 | 0.410/0.000/0.062/0.130/0.000 |
| 0.8 | 0.7559 | 0.5810 | -23.1% | 0.7459 | 0.5489 | -26.4% | 16.750 | 24.532 | +46.5% | 27.183 | 67.14 | 68.43 | +0.429 | 0.387/0.000/0.064/0.130/0.000 |
| 1.2 | 1.1373 | 0.8690 | -23.6% | 1.1187 | 0.9392 | -16.0% | 24.587 | 31.762 | +29.2% | 34.703 | 68.97 | 70.72 | +0.584 | 0.328/0.071/0.225/0.245/0.000 |
| 2 | 0.9429 | 0.5931 | -37.1% | 0.9242 | 0.6107 | -33.9% | 17.585 | 18.581 | +5.7% | 21.453 | 65.37 | 64.22 | -0.382 | 0.240/0.061/0.145/0.147/0.000 |
| 3 | 0.7897 | 0.4081 | -48.3% | 0.7742 | 0.4018 | -48.1% | 12.717 | 13.180 | +3.6% | 15.087 | 60.14 | 58.26 | -0.627 | 0.158/0.055/0.090/0.105/0.000 |
| 4 | 0.7052 | 0.3112 | -55.9% | 0.6943 | 0.3038 | -56.3% | 10.429 | 10.822 | +3.8% | 11.640 | 55.71 | 53.74 | -0.659 | 0.112/0.052/0.065/0.082/0.000 |

# two_stage

Bowshock import warnings: 13. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Custom (60 µm) finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.4335e7, ISA sea level on the 80.75 in the rocket measures here 1.4335e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -40.7% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -36.4% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -40.7% | 4.00 |
| Cd power-off, mean \|Δ\| | 33.5 % | |
| Cd power-on | -40.8% | 4.00 |
| CNα, α = 0 | +54.4% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +45.5% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -10.7% | 2.77 |
| CP, α = 0 (cal) | -0.715 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.237 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.715 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 4.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.3557 | 0.9054 | -33.2% | 1.3537 | 0.8669 | -36.0% | 28.536 | 35.840 | +25.6% | 37.404 | 60.64 | 61.17 | +0.133 | 0.270/0.000/0.077/0.528/0.031 |
| 0.8 | 1.1300 | 0.9354 | -17.2% | 1.1272 | 0.8958 | -20.5% | 28.536 | 41.515 | +45.5% | 43.095 | 60.64 | 61.59 | +0.237 | 0.255/0.000/0.079/0.560/0.041 |
| 1.2 | 1.7934 | 1.2888 | -28.1% | 1.7882 | 1.3895 | -22.3% | 48.725 | 48.965 | +0.5% | 50.653 | 62.57 | 62.65 | +0.020 | 0.216/0.104/0.225/0.688/0.056 |
| 2 | 1.6475 | 1.0934 | -33.6% | 1.6423 | 1.1021 | -32.9% | 25.632 | 23.130 | -9.8% | 24.603 | 59.20 | 57.52 | -0.421 | 0.158/0.090/0.145/0.659/0.042 |
| 3 | 1.5127 | 0.9300 | -38.5% | 1.5084 | 0.9287 | -38.4% | 17.738 | 15.854 | -10.6% | 16.394 | 55.58 | 53.28 | -0.574 | 0.104/0.082/0.090/0.615/0.039 |
| 4 | 1.4207 | 0.8419 | -40.7% | 1.4177 | 0.8399 | -40.8% | 13.986 | 12.726 | -9.0% | 13.303 | 53.07 | 50.21 | -0.715 | 0.073/0.078/0.065/0.588/0.039 |

## Summary

| rocket | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst Cd power-on Δ | worst Cd power-off Δ | mean \|Cd Δ\| | at Mach |
|---|---|---|---|---|---|---|
| dual_parachute | +0.394 / -1.268 | +33.0% / -9.3% | -42.3% | -41.9% (Mach ≤ 0.8: -33.5%; ≥ 1.2: -41.9%) | 32.6 % | 4.00 |
| simple_conical_nose | +0.234 / -0.948 | +32.6% / -13.2% | -42.7% | -42.4% (Mach ≤ 0.8: -39.1%; ≥ 1.2: -42.4%) | 37.2 % | 4.00 |
| simple_model_rocket | +0.262 / -0.884 | +32.6% / -14.4% | -43.4% | -42.1% (Mach ≤ 0.8: -40.0%; ≥ 1.2: -42.1%) | 37.3 % | 4.00 |
| spaceport_final | +0.342 / +0.666 | +40.5% / +28.8% | -55.1% | -54.2% (Mach ≤ 0.8: -34.9%; ≥ 1.2: -54.2%) | 39.7 % | 4.00 |
| spaceport_subscale_rev4 | +0.480 / -0.659 | +46.5% / +29.2% | -56.3% | -55.9% (Mach ≤ 0.8: -23.1%; ≥ 1.2: -55.9%) | 36.6 % | 4.00 |
| two_stage | +0.237 / -0.715 | +45.5% / -10.7% | -40.8% | -40.7% (Mach ≤ 0.8: -36.4%; ≥ 1.2: -40.7%) | 33.5 % | 4.00 |

## Three-way: OpenRocket | Bowshock | RASAero II (alpha 0, power-off)

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| dual_parachute | 0.3 | 0.8148 \| 0.7906 \| 1.1434 | 14.71 \| 18.44 \| 14.62 | 1.2047 \| 1.2254 \| 1.2037 | -3.0% | -30.9% | +40.3% |
| dual_parachute | 0.8 | 0.8969 \| 0.7972 \| 1.0194 | 15.33 \| 19.45 \| 14.62 | 1.2161 \| 1.2218 \| 1.2037 | -11.1% | -21.8% | +13.7% |
| dual_parachute | 1.2 | 0.9030 \| 1.0301 \| 1.3841 | 16.23 \| 24.41 \| 23.03 | 1.2347 \| 1.2642 \| 1.2551 | +14.1% | -25.6% | +53.3% |
| dual_parachute | 2 | 0.7008 \| 0.8131 \| 1.1678 | 10.03 \| 18.00 \| 19.58 | 1.1457 \| 1.1991 \| 1.2283 | +16.0% | -30.4% | +66.6% |
| dual_parachute | 3 | 0.5684 \| 0.6440 \| 1.0319 | 6.92 \| 13.11 \| 14.44 | 1.0340 \| 1.1032 \| 1.1596 | +13.3% | -37.6% | +81.5% |
| dual_parachute | 4 | 0.4822 \| 0.5514 \| 0.9496 | 5.59 \| 10.80 \| 11.78 | 0.9477 \| 1.0248 \| 1.0966 | +14.4% | -41.9% | +96.9% |
| simple_conical_nose | 0.3 | 0.6302 \| 0.5797 \| 0.9495 | 11.97 \| 15.03 \| 11.88 | 0.3231 \| 0.3285 \| 0.3227 | -8.0% | -38.9% | +50.7% |
| simple_conical_nose | 0.8 | 0.8091 \| 0.6039 \| 0.9525 | 12.64 \| 15.74 \| 11.88 | 0.3276 \| 0.3273 \| 0.3227 | -25.4% | -36.6% | +17.7% |
| simple_conical_nose | 1.2 | 0.9823 \| 0.9707 \| 1.3797 | 13.87 \| 19.51 \| 18.95 | 0.3357 \| 0.3371 \| 0.3424 | -1.2% | -29.6% | +40.4% |
| simple_conical_nose | 2 | 0.7412 \| 0.7520 \| 1.1459 | 8.96 \| 14.49 \| 16.55 | 0.3136 \| 0.3186 \| 0.3372 | +1.5% | -34.4% | +54.6% |
| simple_conical_nose | 3 | 0.6067 \| 0.6051 \| 0.9850 | 6.26 \| 11.22 \| 12.79 | 0.2839 \| 0.2968 \| 0.3198 | -0.3% | -38.6% | +62.4% |
| simple_conical_nose | 4 | 0.5285 \| 0.5222 \| 0.9068 | 5.11 \| 9.49 \| 10.66 | 0.2612 \| 0.2795 \| 0.3030 | -1.2% | -42.4% | +71.6% |
| simple_model_rocket | 0.3 | 0.6339 \| 0.5786 \| 0.9614 | 11.97 \| 15.03 \| 11.88 | 0.3198 \| 0.3258 \| 0.3194 | -8.7% | -39.8% | +51.7% |
| simple_model_rocket | 0.8 | 0.8046 \| 0.6019 \| 0.9642 | 12.64 \| 15.74 \| 11.88 | 0.3244 \| 0.3247 \| 0.3194 | -25.2% | -37.6% | +19.8% |
| simple_model_rocket | 1.2 | 0.8798 \| 0.9665 \| 1.3773 | 13.87 \| 19.51 \| 19.22 | 0.3327 \| 0.3351 \| 0.3371 | +9.9% | -29.8% | +56.6% |
| simple_model_rocket | 2 | 0.6821 \| 0.7599 \| 1.1531 | 8.96 \| 14.49 \| 16.77 | 0.3090 \| 0.3158 \| 0.3320 | +11.4% | -34.1% | +69.1% |
| simple_model_rocket | 3 | 0.5583 \| 0.6152 \| 0.9960 | 6.26 \| 11.22 \| 13.05 | 0.2774 \| 0.2932 \| 0.3139 | +10.2% | -38.2% | +78.4% |
| simple_model_rocket | 4 | 0.4841 \| 0.5327 \| 0.9196 | 5.11 \| 9.49 \| 11.03 | 0.2533 \| 0.2752 \| 0.2973 | +10.0% | -42.1% | +90.0% |
| spaceport_final | 0.3 | 0.6377 \| 0.6011 \| 0.8252 | 18.63 \| 24.82 \| 18.51 | 3.5186 \| 3.5679 \| 3.5157 | -5.7% | -27.2% | +29.4% |
| spaceport_final | 0.8 | 0.7549 \| 0.5843 \| 0.8980 | 19.44 \| 26.00 \| 18.51 | 3.5487 \| 3.5610 \| 3.5157 | -22.6% | -34.9% | +19.0% |
| spaceport_final | 1.2 | 0.7838 \| 0.7745 \| 1.0545 | 21.00 \| 32.25 \| 25.76 | 3.5822 \| 3.6830 \| 3.5910 | -1.2% | -26.6% | +34.5% |
| spaceport_final | 2 | 0.5849 \| 0.5383 \| 0.8586 | 13.18 \| 25.42 \| 22.34 | 3.3577 \| 3.4970 \| 3.5008 | -8.0% | -37.3% | +46.8% |
| spaceport_final | 3 | 0.4558 \| 0.3715 \| 0.7097 | 8.84 \| 18.25 \| 16.61 | 3.1025 \| 3.2935 \| 3.3339 | -18.5% | -47.7% | +55.7% |
| spaceport_final | 4 | 0.3767 \| 0.2876 \| 0.6279 | 7.00 \| 14.65 \| 13.40 | 2.8950 \| 3.1193 \| 3.1777 | -23.6% | -54.2% | +66.7% |
| spaceport_subscale_rev4 | 0.3 | 0.6842 \| 0.6020 \| 0.7226 | 16.93 \| 22.60 \| 16.75 | 1.7074 \| 1.7404 \| 1.7054 | -12.0% | -16.7% | +5.6% |
| spaceport_subscale_rev4 | 0.8 | 0.8625 \| 0.5810 \| 0.7559 | 18.24 \| 24.53 \| 16.75 | 1.7252 \| 1.7381 \| 1.7054 | -32.6% | -23.1% | -12.4% |
| spaceport_subscale_rev4 | 1.2 | 0.9348 \| 0.8690 \| 1.1373 | 18.59 \| 31.76 \| 24.59 | 1.7372 \| 1.7963 \| 1.7518 | -7.0% | -23.6% | +21.7% |
| spaceport_subscale_rev4 | 2 | 0.7472 \| 0.5931 \| 0.9429 | 9.12 \| 18.58 \| 17.59 | 1.5491 \| 1.6312 \| 1.6604 | -20.6% | -37.1% | +26.2% |
| spaceport_subscale_rev4 | 3 | 0.6144 \| 0.4081 \| 0.7897 | 6.36 \| 13.18 \| 12.72 | 1.3782 \| 1.4799 \| 1.5277 | -33.6% | -48.3% | +28.5% |
| spaceport_subscale_rev4 | 4 | 0.5325 \| 0.3112 \| 0.7052 | 5.18 \| 10.82 \| 10.43 | 1.2498 \| 1.3649 \| 1.4151 | -41.6% | -55.9% | +32.4% |
| two_stage | 0.3 | 0.8946 \| 0.9054 \| 1.3557 | 29.06 \| 35.84 \| 28.54 | 1.5423 \| 1.5538 \| 1.5403 | +1.2% | -33.2% | +51.5% |
| two_stage | 0.8 | 1.0142 \| 0.9354 \| 1.1300 | 33.43 \| 41.51 \| 28.54 | 1.5640 \| 1.5643 \| 1.5403 | -7.8% | -17.2% | +11.4% |
| two_stage | 1.2 | 1.0695 \| 1.2888 \| 1.7934 | 35.00 \| 48.97 \| 48.72 | 1.5824 \| 1.5912 \| 1.5892 | +20.5% | -28.1% | +67.7% |
| two_stage | 2 | 0.9115 \| 1.0934 \| 1.6475 | 11.36 \| 23.13 \| 25.63 | 1.3977 \| 1.4610 \| 1.5038 | +19.9% | -33.6% | +80.7% |
| two_stage | 3 | 0.8024 \| 0.9300 \| 1.5127 | 7.73 \| 15.85 \| 17.74 | 1.2733 \| 1.3533 \| 1.4116 | +15.9% | -38.5% | +88.5% |
| two_stage | 4 | 0.7325 \| 0.8419 \| 1.4207 | 6.19 \| 12.73 \| 13.99 | 1.1756 \| 1.2752 \| 1.3479 | +14.9% | -40.7% | +94.0% |

## Not compared

- pods_powered: Fin Spike Pod Set [R]: pods, strap-on boosters and tube fins have no RASAero II equivalent (1 copies left out)
- pods_winglets: Wing pods: pods, strap-on boosters and tube fins have no RASAero II equivalent (2 copies left out)
- tube_fin_rocket: Tube fin set: pods, strap-on boosters and tube fins have no RASAero II equivalent (6 copies left out)
