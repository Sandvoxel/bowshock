# Bowshock vs RASAero II: the full tables

Written by `tools/compare-rasaero/run.sh` (the `compare` step); the discussion is in [rasaero-comparison.md](rasaero-comparison.md). Per rocket: the conditions, the worst case
over Mach 0.1-4 in steps of 0.01, the static aerodynamics at Mach 0.3 / 0.8 / 1.2 / 2.0 / 3.0 / 4.0 with Bowshock's drag by source (friction / pressure / base / fins / lugs), and for the two
diagnosed rockets the drag with the launch guides, the fin thickness and the fins removed. Cd on the reference area; CP in inches from the nose tip; CNα per radian.
Bowshock is run on RASAero II's Reynolds number and the same roughness.


# dual_parachute

Bowshock import warnings: 6. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.0323e7, ISA sea level on the 58.15 in the rocket measures here 1.0323e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -36.9% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -28.8% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -36.9% | 4.00 |
| Cd power-off, mean \|Δ\| | 27.8 % | |
| Cd power-on | -37.2% | 4.00 |
| CNα, α = 0 | -17.9% | 1.05 |
| CNα, α = 0, Mach ≤ 0.8 | +4.8% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -7.0% | 2.09 |
| CP, α = 0 (cal) | -0.837 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.219 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.837 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 2.230 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1434 | 0.8573 | -25.0% | 1.1277 | 0.8193 | -27.3% | 14.621 | 14.711 | +0.6% | 16.767 | 47.39 | 47.43 | +0.018 | 0.365/0.000/0.132/0.309/0.051 |
| 0.8 | 1.0194 | 0.9437 | -7.4% | 0.9966 | 0.8852 | -11.2% | 14.621 | 15.327 | +4.8% | 17.407 | 47.39 | 47.88 | +0.219 | 0.345/0.000/0.203/0.317/0.079 |
| 1.2 | 1.3841 | 1.0494 | -24.2% | 1.3415 | 0.9894 | -26.2% | 23.026 | 23.815 | +3.4% | 26.158 | 49.41 | 49.86 | +0.200 | 0.293/0.043/0.208/0.377/0.129 |
| 2 | 1.1678 | 0.8378 | -28.3% | 1.1249 | 0.8018 | -28.7% | 19.582 | 18.234 | -6.9% | 20.827 | 48.36 | 49.13 | +0.347 | 0.214/0.040/0.125/0.347/0.112 |
| 3 | 1.0319 | 0.6854 | -33.6% | 0.9963 | 0.6614 | -33.6% | 14.435 | 13.801 | -4.4% | 16.021 | 45.65 | 44.36 | -0.579 | 0.141/0.037/0.083/0.313/0.111 |
| 4 | 0.9496 | 0.5987 | -36.9% | 0.9248 | 0.5807 | -37.2% | 11.779 | 11.170 | -5.2% | 12.791 | 43.17 | 41.31 | -0.837 | 0.097/0.035/0.062/0.292/0.113 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 1.1434 \| 0.8573 (-25.0%) | 1.0194 \| 0.9437 (-7.4%) | 1.3841 \| 1.0494 (-24.2%) | 1.1678 \| 0.8378 (-28.3%) | 1.0319 \| 0.6854 (-33.6%) | 0.9496 \| 0.5987 (-36.9%) |
| halflug | 1.1434 \| 0.8573 (-25.0%) | 1.0194 \| 0.9437 (-7.4%) | 1.3841 \| 1.0494 (-24.2%) | 1.1678 \| 0.8378 (-28.3%) | 1.0319 \| 0.6854 (-33.6%) | 0.9496 \| 0.5987 (-36.9%) |
| nolugs | 0.9462 \| 0.8059 (-14.8%) | 0.7673 \| 0.8651 (+12.7%) | 1.0993 \| 0.9208 (-16.2%) | 0.9577 \| 0.7256 (-24.2%) | 0.8219 \| 0.5739 (-30.2%) | 0.7396 \| 0.4861 (-34.3%) |
| thinfins | 0.4376 \| 0.6357 (+45.3%) | 0.4281 \| 0.6803 (+58.9%) | 0.5902 \| 0.6610 (+12.0%) | 0.4311 \| 0.4676 (+8.5%) | 0.3105 \| 0.3230 (+4.0%) | 0.2470 \| 0.2393 (-3.1%) |
| bare | 0.4246 \| 0.4968 (+17.0%) | 0.4190 \| 0.5480 (+30.8%) | 0.5728 \| 0.5439 (-5.0%) | 0.4112 \| 0.3789 (-7.9%) | 0.2904 \| 0.2611 (-10.1%) | 0.2272 \| 0.1941 (-14.6%) |
| bare, smooth surface, laminar to turbulent | 0.3483 \| 0.4000 (+14.8%) | 0.3183 \| 0.4283 (+34.6%) | 0.4763 \| 0.4760 (-0.1%) | 0.3459 \| 0.3696 (+6.9%) | 0.2513 \| 0.3066 (+22.0%) | 0.1928 \| 0.2680 (+39.0%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.3651, pressure 0.0000, base 0.1317 (total 0.4968; RASAero II 0.4246)
- Mach 1.2: friction 0.2926, pressure 0.0430, base 0.2083 (total 0.5439; RASAero II 0.5728)
- Mach 2: friction 0.2142, pressure 0.0397, base 0.1250 (total 0.3789; RASAero II 0.4112)


# simple_conical_nose

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.7% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -34.2% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -42.7% | 4.00 |
| Cd power-off, mean \|Δ\| | 35.8 % | |
| Cd power-on | -42.9% | 4.00 |
| CNα, α = 0 | -12.7% | 1.05 |
| CNα, α = 0, Mach ≤ 0.8 | +6.4% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -9.1% | 2.07 |
| CP, α = 0 (cal) | -0.649 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.194 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.649 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9495 | 0.6352 | -33.1% | 0.9424 | 0.6181 | -34.4% | 11.876 | 11.970 | +0.8% | 13.011 | 12.71 | 12.72 | +0.016 | 0.275/0.013/0.132/0.183/0.033 |
| 0.8 | 0.9525 | 0.7286 | -23.5% | 0.9423 | 0.7023 | -25.5% | 11.876 | 12.636 | +6.4% | 13.728 | 12.71 | 12.90 | +0.194 | 0.260/0.013/0.203/0.217/0.036 |
| 1.2 | 1.3797 | 0.9540 | -30.8% | 1.3605 | 0.9270 | -31.9% | 18.951 | 18.922 | -0.2% | 20.207 | 13.48 | 13.34 | -0.146 | 0.221/0.086/0.208/0.399/0.040 |
| 2 | 1.1459 | 0.7320 | -36.1% | 1.1266 | 0.7158 | -36.5% | 16.547 | 15.064 | -9.0% | 16.601 | 13.28 | 13.24 | -0.033 | 0.161/0.060/0.125/0.343/0.043 |
| 3 | 0.9850 | 0.5984 | -39.2% | 0.9690 | 0.5876 | -39.4% | 12.786 | 12.104 | -5.3% | 13.658 | 12.59 | 12.02 | -0.583 | 0.106/0.050/0.083/0.316/0.043 |
| 4 | 0.9068 | 0.5197 | -42.7% | 0.8956 | 0.5116 | -42.9% | 10.659 | 9.943 | -6.7% | 11.539 | 11.93 | 11.29 | -0.649 | 0.072/0.045/0.062/0.297/0.044 |

# simple_model_rocket

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: this tube has 1 launch lug(s); RASAero II always models two, so the diameter written is that of a pair with the same total frontal area; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -42.3% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -34.9% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -42.3% | 4.00 |
| Cd power-off, mean \|Δ\| | 35.8 % | |
| Cd power-on | -42.5% | 4.00 |
| CNα, α = 0 | -13.5% | 1.05 |
| CNα, α = 0, Mach ≤ 0.8 | +6.4% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -10.2% | 2.06 |
| CP, α = 0 (cal) | -0.586 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.202 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.586 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.9614 | 0.6358 | -33.9% | 0.9543 | 0.6188 | -35.2% | 11.876 | 11.970 | +0.8% | 13.061 | 12.57 | 12.59 | +0.016 | 0.288/0.000/0.132/0.183/0.033 |
| 0.8 | 0.9642 | 0.7285 | -24.4% | 0.9540 | 0.7022 | -26.4% | 11.876 | 12.636 | +6.4% | 13.781 | 12.57 | 12.77 | +0.202 | 0.272/0.000/0.203/0.217/0.036 |
| 1.2 | 1.3773 | 0.9490 | -31.1% | 1.3581 | 0.9220 | -32.1% | 19.215 | 18.922 | -1.5% | 20.269 | 13.27 | 13.25 | -0.019 | 0.231/0.070/0.208/0.399/0.040 |
| 2 | 1.1531 | 0.7399 | -35.8% | 1.1338 | 0.7237 | -36.2% | 16.769 | 15.064 | -10.2% | 16.673 | 13.07 | 13.14 | +0.068 | 0.169/0.061/0.125/0.343/0.043 |
| 3 | 0.9960 | 0.6085 | -38.9% | 0.9799 | 0.5977 | -39.0% | 13.052 | 12.104 | -7.3% | 13.730 | 12.36 | 11.89 | -0.481 | 0.111/0.055/0.083/0.316/0.043 |
| 4 | 0.9196 | 0.5302 | -42.3% | 0.9085 | 0.5221 | -42.5% | 11.027 | 9.943 | -9.8% | 11.611 | 11.71 | 11.13 | -0.586 | 0.075/0.052/0.062/0.297/0.044 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 | Mach 3.0 | Mach 4.0 |
|---|---|---|---|---|---|---|
| the rocket | 0.9614 \| 0.6358 (-33.9%) | 0.9642 \| 0.7285 (-24.4%) | 1.3773 \| 0.9490 (-31.1%) | 1.1531 \| 0.7399 (-35.8%) | 0.9960 \| 0.6085 (-38.9%) | 0.9196 \| 0.5302 (-42.3%) |
| halflug | 0.9614 \| 0.6295 (-34.5%) | 0.9642 \| 0.7223 (-25.1%) | 1.3773 \| 0.9429 (-31.5%) | 1.1531 \| 0.7338 (-36.4%) | 0.9960 \| 0.6024 (-39.5%) | 0.9196 \| 0.5241 (-43.0%) |
| nolugs | 0.7360 \| 0.6033 (-18.0%) | 0.7388 \| 0.6924 (-6.3%) | 1.0456 \| 0.9090 (-13.1%) | 0.8133 \| 0.6973 (-14.3%) | 0.6562 \| 0.5651 (-13.9%) | 0.5810 \| 0.4866 (-16.2%) |
| thinfins | 0.3612 \| 0.5560 (+53.9%) | 0.3570 \| 0.6060 (+69.8%) | 0.5430 \| 0.6317 (+16.3%) | 0.3957 \| 0.4466 (+12.9%) | 0.2881 \| 0.3143 (+9.1%) | 0.2324 \| 0.2374 (+2.2%) |
| bare | 0.3414 \| 0.4202 (+23.1%) | 0.3369 \| 0.4757 (+41.2%) | 0.5185 \| 0.5097 (-1.7%) | 0.3760 \| 0.3548 (-5.6%) | 0.2700 \| 0.2495 (-7.6%) | 0.2150 \| 0.1895 (-11.9%) |
| bare, smooth surface, laminar to turbulent | 0.2586 \| 0.3116 (+20.5%) | 0.2492 \| 0.3627 (+45.5%) | 0.4317 \| 0.4393 (+1.8%) | 0.3188 \| 0.3330 (+4.5%) | 0.2361 \| 0.2725 (+15.4%) | 0.1857 \| 0.2373 (+27.8%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.2885, pressure 0.0000, base 0.1317 (total 0.4202; RASAero II 0.3414)
- Mach 1.2: friction 0.2312, pressure 0.0702, base 0.2083 (total 0.5097; RASAero II 0.5185)
- Mach 2: friction 0.1692, pressure 0.0606, base 0.1250 (total 0.3548; RASAero II 0.3760)


# spaceport_final

Bowshock import warnings: 5. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: this tube has 1 rail guide(s); RASAero II always models two, so the dimensions written are those of a pair with the same total frontal area; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 3.4971e7, ISA sea level on the 197.00 in the rocket measures here 3.4971e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -24.6% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -20.0% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -24.6% | 4.00 |
| Cd power-off, mean \|Δ\| | 20.9 % | |
| Cd power-on | -25.7% | 0.95 |
| CNα, α = 0 | +25.6% | 1.30 |
| CNα, α = 0, Mach ≤ 0.8 | +5.0% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +25.6% | 1.30 |
| CP, α = 0 (cal) | +0.677 | 1.76 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.212 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.677 | 1.76 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 6.170 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.8252 | 0.6686 | -19.0% | 0.8115 | 0.6357 | -21.7% | 18.506 | 18.626 | +0.6% | 21.256 | 138.41 | 138.54 | +0.020 | 0.352/0.000/0.132/0.158/0.027 |
| 0.8 | 0.8980 | 0.7479 | -16.7% | 0.8782 | 0.6970 | -20.6% | 18.506 | 19.441 | +5.0% | 21.875 | 138.41 | 139.72 | +0.212 | 0.332/0.000/0.203/0.172/0.041 |
| 1.2 | 1.0545 | 0.8695 | -17.5% | 1.0175 | 0.8173 | -19.7% | 25.761 | 31.541 | +22.4% | 33.701 | 141.38 | 144.91 | +0.573 | 0.282/0.038/0.208/0.275/0.066 |
| 2 | 0.8586 | 0.6827 | -20.5% | 0.8213 | 0.6514 | -20.7% | 22.342 | 25.565 | +14.4% | 26.363 | 137.83 | 141.76 | +0.638 | 0.206/0.035/0.125/0.256/0.060 |
| 3 | 0.7097 | 0.5460 | -23.1% | 0.6788 | 0.5251 | -22.6% | 16.606 | 18.783 | +13.1% | 19.655 | 131.25 | 131.75 | +0.081 | 0.136/0.033/0.083/0.235/0.059 |
| 4 | 0.6279 | 0.4733 | -24.6% | 0.6063 | 0.4577 | -24.5% | 13.402 | 14.721 | +9.8% | 15.767 | 125.11 | 124.55 | -0.089 | 0.102/0.031/0.063/0.219/0.059 |

# spaceport_subscale_rev4

Bowshock import warnings: 3. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.6864e7, ISA sea level on the 95.00 in the rocket measures here 1.6864e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | +19.9% | 1.00 |
| Cd power-off, Mach ≤ 0.8 | -8.2% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -13.9% | 3.63 |
| Cd power-off, mean \|Δ\| | 9.9 % | |
| Cd power-on | +18.7% | 1.00 |
| CNα, α = 0 | +28.2% | 1.15 |
| CNα, α = 0, Mach ≤ 0.8 | +8.9% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +24.9% | 1.20 |
| CP, α = 0 (cal) | +0.818 | 1.78 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.260 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.818 | 1.78 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 3.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.7226 | 0.6790 | -6.0% | 0.7157 | 0.6625 | -7.4% | 16.750 | 16.928 | +1.1% | 19.547 | 67.14 | 67.22 | +0.027 | 0.410/0.000/0.132/0.137/0.000 |
| 0.8 | 0.7559 | 0.8049 | +6.5% | 0.7459 | 0.7794 | +4.5% | 16.750 | 18.236 | +8.9% | 20.888 | 67.14 | 67.92 | +0.260 | 0.387/0.000/0.203/0.215/0.000 |
| 1.2 | 1.1373 | 1.0690 | -6.0% | 1.1187 | 1.0428 | -6.8% | 24.587 | 30.718 | +24.9% | 33.660 | 68.97 | 71.02 | +0.685 | 0.328/0.070/0.208/0.462/0.000 |
| 2 | 0.9429 | 0.8443 | -10.5% | 0.9242 | 0.8286 | -10.3% | 17.585 | 18.090 | +2.9% | 20.965 | 65.37 | 67.56 | +0.731 | 0.240/0.061/0.125/0.418/0.000 |
| 3 | 0.7897 | 0.6930 | -12.2% | 0.7742 | 0.6825 | -11.8% | 12.717 | 13.006 | +2.3% | 14.915 | 60.14 | 59.15 | -0.333 | 0.158/0.055/0.083/0.397/0.000 |
| 4 | 0.7052 | 0.6079 | -13.8% | 0.6943 | 0.6001 | -13.6% | 10.429 | 10.402 | -0.3% | 11.219 | 55.71 | 54.13 | -0.528 | 0.112/0.052/0.062/0.381/0.000 |

# two_stage

Bowshock import warnings: 10. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.4335e7, ISA sea level on the 80.75 in the rocket measures here 1.4335e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-4 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -38.8% | 4.00 |
| Cd power-off, Mach ≤ 0.8 | -33.2% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -38.8% | 4.00 |
| Cd power-off, mean \|Δ\| | 30.9 % | |
| Cd power-on | -38.8% | 4.00 |
| CNα, α = 0 | +24.2% | 0.90 |
| CNα, α = 0, Mach ≤ 0.8 | +17.2% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -13.6% | 2.20 |
| CP, α = 0 (cal) | -0.780 | 4.00 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.233 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | -0.780 | 4.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 4.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.3557 | 0.9608 | -29.1% | 1.3537 | 0.9562 | -29.4% | 28.536 | 29.064 | +1.9% | 30.628 | 60.64 | 60.72 | +0.020 | 0.270/0.000/0.132/0.528/0.032 |
| 0.8 | 1.1300 | 1.0664 | -5.6% | 1.1272 | 1.0593 | -6.0% | 28.536 | 33.435 | +17.2% | 35.015 | 60.64 | 61.57 | +0.233 | 0.255/0.000/0.203/0.560/0.048 |
| 1.2 | 1.7934 | 1.2945 | -27.8% | 1.7882 | 1.2872 | -28.0% | 48.725 | 48.145 | -1.2% | 49.833 | 62.57 | 63.02 | +0.113 | 0.216/0.104/0.208/0.688/0.078 |
| 2 | 1.6475 | 1.1008 | -33.2% | 1.6423 | 1.0964 | -33.2% | 25.632 | 22.284 | -13.1% | 23.760 | 59.20 | 59.59 | +0.097 | 0.158/0.090/0.125/0.659/0.069 |
| 3 | 1.5127 | 0.9529 | -37.0% | 1.5084 | 0.9500 | -37.0% | 17.738 | 15.471 | -12.8% | 16.010 | 55.58 | 53.35 | -0.557 | 0.104/0.082/0.083/0.615/0.069 |
| 4 | 1.4207 | 0.8700 | -38.8% | 1.4177 | 0.8678 | -38.8% | 13.986 | 12.214 | -12.7% | 12.787 | 53.07 | 49.95 | -0.780 | 0.073/0.078/0.062/0.588/0.069 |

## Summary

| rocket | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst Cd power-on Δ | worst Cd power-off Δ | mean \|Cd Δ\| | at Mach |
|---|---|---|---|---|---|---|
| dual_parachute | +0.219 / -0.837 | +4.8% / -7.0% | -37.2% | -36.9% (Mach ≤ 0.8: -28.8%; ≥ 1.2: -36.9%) | 27.8 % | 4.00 |
| simple_conical_nose | +0.194 / -0.649 | +6.4% / -9.1% | -42.9% | -42.7% (Mach ≤ 0.8: -34.2%; ≥ 1.2: -42.7%) | 35.8 % | 4.00 |
| simple_model_rocket | +0.202 / -0.586 | +6.4% / -10.2% | -42.5% | -42.3% (Mach ≤ 0.8: -34.9%; ≥ 1.2: -42.3%) | 35.8 % | 4.00 |
| spaceport_final | +0.212 / +0.677 | +5.0% / +25.6% | -25.7% | -24.6% (Mach ≤ 0.8: -20.0%; ≥ 1.2: -24.6%) | 20.9 % | 4.00 |
| spaceport_subscale_rev4 | +0.260 / +0.818 | +8.9% / +24.9% | +18.7% | +19.9% (Mach ≤ 0.8: -8.2%; ≥ 1.2: -13.9%) | 9.9 % | 1.00 |
| two_stage | +0.233 / -0.780 | +17.2% / -13.6% | -38.8% | -38.8% (Mach ≤ 0.8: -33.2%; ≥ 1.2: -38.8%) | 30.9 % | 4.00 |

## Three-way: OpenRocket | Bowshock | RASAero II (alpha 0, power-off)

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| dual_parachute | 0.3 | 0.8148 \| 0.8573 \| 1.1434 | 14.71 \| 14.71 \| 14.62 | 1.2047 \| 1.2047 \| 1.2037 | +5.2% | -25.0% | +40.3% |
| dual_parachute | 0.8 | 0.8969 \| 0.9437 \| 1.0194 | 15.33 \| 15.33 \| 14.62 | 1.2161 \| 1.2161 \| 1.2037 | +5.2% | -7.4% | +13.7% |
| dual_parachute | 1.2 | 0.9030 \| 1.0494 \| 1.3841 | 16.23 \| 23.82 \| 23.03 | 1.2347 \| 1.2665 \| 1.2551 | +16.2% | -24.2% | +53.3% |
| dual_parachute | 2 | 0.7008 \| 0.8378 \| 1.1678 | 10.03 \| 18.23 \| 19.58 | 1.1457 \| 1.2479 \| 1.2283 | +19.6% | -28.3% | +66.6% |
| dual_parachute | 3 | 0.5684 \| 0.6854 \| 1.0319 | 6.92 \| 13.80 \| 14.44 | 1.0340 \| 1.1268 \| 1.1596 | +20.6% | -33.6% | +81.5% |
| dual_parachute | 4 | 0.4822 \| 0.5987 \| 0.9496 | 5.59 \| 11.17 \| 11.78 | 0.9477 \| 1.0491 \| 1.0966 | +24.2% | -36.9% | +96.9% |
| simple_conical_nose | 0.3 | 0.6302 \| 0.6352 \| 0.9495 | 11.97 \| 11.97 \| 11.88 | 0.3231 \| 0.3232 \| 0.3227 | +0.8% | -33.1% | +50.7% |
| simple_conical_nose | 0.8 | 0.8091 \| 0.7286 \| 0.9525 | 12.64 \| 12.64 \| 11.88 | 0.3276 \| 0.3276 \| 0.3227 | -9.9% | -23.5% | +17.7% |
| simple_conical_nose | 1.2 | 0.9823 \| 0.9540 \| 1.3797 | 13.87 \| 18.92 \| 18.95 | 0.3357 \| 0.3387 \| 0.3424 | -2.9% | -30.8% | +40.4% |
| simple_conical_nose | 2 | 0.7412 \| 0.7320 \| 1.1459 | 8.96 \| 15.06 \| 16.55 | 0.3136 \| 0.3364 \| 0.3372 | -1.2% | -36.1% | +54.6% |
| simple_conical_nose | 3 | 0.6067 \| 0.5984 \| 0.9850 | 6.26 \| 12.10 \| 12.79 | 0.2839 \| 0.3053 \| 0.3198 | -1.4% | -39.2% | +62.4% |
| simple_conical_nose | 4 | 0.5285 \| 0.5197 \| 0.9068 | 5.11 \| 9.94 \| 10.66 | 0.2612 \| 0.2868 \| 0.3030 | -1.7% | -42.7% | +71.6% |
| simple_model_rocket | 0.3 | 0.6339 \| 0.6358 \| 0.9614 | 11.97 \| 11.97 \| 11.88 | 0.3198 \| 0.3198 \| 0.3194 | +0.3% | -33.9% | +51.7% |
| simple_model_rocket | 0.8 | 0.8046 \| 0.7285 \| 0.9642 | 12.64 \| 12.64 \| 11.88 | 0.3244 \| 0.3244 \| 0.3194 | -9.5% | -24.4% | +19.8% |
| simple_model_rocket | 1.2 | 0.8798 \| 0.9490 \| 1.3773 | 13.87 \| 18.92 \| 19.22 | 0.3327 \| 0.3366 \| 0.3371 | +7.9% | -31.1% | +56.6% |
| simple_model_rocket | 2 | 0.6821 \| 0.7399 \| 1.1531 | 8.96 \| 15.06 \| 16.77 | 0.3090 \| 0.3337 \| 0.3320 | +8.5% | -35.8% | +69.1% |
| simple_model_rocket | 3 | 0.5583 \| 0.6085 \| 0.9960 | 6.26 \| 12.10 \| 13.05 | 0.2774 \| 0.3019 \| 0.3139 | +9.0% | -38.9% | +78.4% |
| simple_model_rocket | 4 | 0.4841 \| 0.5302 \| 0.9196 | 5.11 \| 9.94 \| 11.03 | 0.2533 \| 0.2827 \| 0.2973 | +9.5% | -42.3% | +90.0% |
| spaceport_final | 0.3 | 0.6377 \| 0.6686 \| 0.8252 | 18.63 \| 18.63 \| 18.51 | 3.5186 \| 3.5188 \| 3.5157 | +4.8% | -19.0% | +29.4% |
| spaceport_final | 0.8 | 0.7549 \| 0.7479 \| 0.8980 | 19.44 \| 19.44 \| 18.51 | 3.5487 \| 3.5489 \| 3.5157 | -0.9% | -16.7% | +19.0% |
| spaceport_final | 1.2 | 0.7838 \| 0.8695 \| 1.0545 | 21.00 \| 31.54 \| 25.76 | 3.5822 \| 3.6807 \| 3.5910 | +10.9% | -17.5% | +34.5% |
| spaceport_final | 2 | 0.5849 \| 0.6827 \| 0.8586 | 13.18 \| 25.57 \| 22.34 | 3.3577 \| 3.6008 \| 3.5008 | +16.7% | -20.5% | +46.8% |
| spaceport_final | 3 | 0.4558 \| 0.5460 \| 0.7097 | 8.84 \| 18.78 \| 16.61 | 3.1025 \| 3.3465 \| 3.3339 | +19.8% | -23.1% | +55.7% |
| spaceport_final | 4 | 0.3767 \| 0.4733 \| 0.6279 | 7.00 \| 14.72 \| 13.40 | 2.8950 \| 3.1637 \| 3.1777 | +25.7% | -24.6% | +66.7% |
| spaceport_subscale_rev4 | 0.3 | 0.6842 \| 0.6790 \| 0.7226 | 16.93 \| 16.93 \| 16.75 | 1.7074 \| 1.7075 \| 1.7054 | -0.8% | -6.0% | +5.6% |
| spaceport_subscale_rev4 | 0.8 | 0.8625 \| 0.8049 \| 0.7559 | 18.24 \| 18.24 \| 16.75 | 1.7252 \| 1.7252 \| 1.7054 | -6.7% | +6.5% | -12.4% |
| spaceport_subscale_rev4 | 1.2 | 0.9348 \| 1.0690 \| 1.1373 | 18.59 \| 30.72 \| 24.59 | 1.7372 \| 1.8040 \| 1.7518 | +14.4% | -6.0% | +21.7% |
| spaceport_subscale_rev4 | 2 | 0.7472 \| 0.8443 \| 0.9429 | 9.12 \| 18.09 \| 17.59 | 1.5491 \| 1.7160 \| 1.6604 | +13.0% | -10.5% | +26.2% |
| spaceport_subscale_rev4 | 3 | 0.6144 \| 0.6930 \| 0.7897 | 6.36 \| 13.01 \| 12.72 | 1.3782 \| 1.5023 \| 1.5277 | +12.8% | -12.2% | +28.5% |
| spaceport_subscale_rev4 | 4 | 0.5325 \| 0.6079 \| 0.7052 | 5.18 \| 10.40 \| 10.43 | 1.2498 \| 1.3748 \| 1.4151 | +14.2% | -13.8% | +32.4% |
| two_stage | 0.3 | 0.8946 \| 0.9608 \| 1.3557 | 29.06 \| 29.06 \| 28.54 | 1.5423 \| 1.5423 \| 1.5403 | +7.4% | -29.1% | +51.5% |
| two_stage | 0.8 | 1.0142 \| 1.0664 \| 1.1300 | 33.43 \| 33.43 \| 28.54 | 1.5640 \| 1.5640 \| 1.5403 | +5.1% | -5.6% | +11.4% |
| two_stage | 1.2 | 1.0695 \| 1.2945 \| 1.7934 | 35.00 \| 48.14 \| 48.72 | 1.5824 \| 1.6006 \| 1.5892 | +21.0% | -27.8% | +67.7% |
| two_stage | 2 | 0.9115 \| 1.1008 \| 1.6475 | 11.36 \| 22.28 \| 25.63 | 1.3977 \| 1.5136 \| 1.5038 | +20.8% | -33.2% | +80.7% |
| two_stage | 3 | 0.8024 \| 0.9529 \| 1.5127 | 7.73 \| 15.47 \| 17.74 | 1.2733 \| 1.3550 \| 1.4116 | +18.8% | -37.0% | +88.5% |
| two_stage | 4 | 0.7325 \| 0.8700 \| 1.4207 | 6.19 \| 12.21 \| 13.99 | 1.1756 \| 1.2687 \| 1.3479 | +18.8% | -38.8% | +94.0% |

## Not compared

- pods_powered: Fin Spike Pod Set [R]: pods, strap-on boosters and tube fins have no RASAero II equivalent (1 copies left out)
- pods_winglets: Wing pods: pods, strap-on boosters and tube fins have no RASAero II equivalent (2 copies left out)
- tube_fin_rocket: Tube fin set: pods, strap-on boosters and tube fins have no RASAero II equivalent (6 copies left out)
