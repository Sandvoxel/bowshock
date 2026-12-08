# Bowshock vs RASAero II: the full tables

Written by `tools/compare-rasaero/run.sh` (the `compare` step); the discussion is in [rasaero-comparison.md](rasaero-comparison.md). Per rocket: the conditions, the worst case
over Mach 0.1-2 in steps of 0.01, the static aerodynamics at Mach 0.3 / 0.8 / 1.2 / 2.0 with Bowshock's drag by source (friction / pressure / base / fins / lugs), and for the two
diagnosed rockets the drag with the launch guides, the fin thickness and the fins removed. Cd on the reference area; CP in inches from the nose tip; CNα per radian.
Bowshock is run on RASAero II's Reynolds number and the same roughness.


# dual_parachute

Bowshock import warnings: 6. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.0323e7, ISA sea level on the 58.15 in the rocket measures here 1.0323e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -34.0% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -34.0% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -31.2% | 2.00 |
| Cd power-off, mean \|Δ\| | 24.5 % | |
| Cd power-on | -36.1% | 0.10 |
| CNα, α = 0 | -29.3% | 1.05 |
| CNα, α = 0, Mach ≤ 0.8 | +4.8% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +17.9% | 1.46 |
| CP, α = 0 (cal) | +0.779 | 1.47 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.219 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.779 | 1.47 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 2.230 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1434 | 0.7994 | -30.1% | 1.1277 | 0.7614 | -32.5% | 14.621 | 14.711 | +0.6% | 17.093 | 47.39 | 47.43 | +0.018 | 0.365/0.000/0.132/0.251/0.051 |
| 0.8 | 1.0194 | 0.9133 | -10.4% | 0.9966 | 0.8548 | -14.2% | 14.621 | 15.327 | +4.8% | 17.709 | 47.39 | 47.88 | +0.219 | 0.345/0.005/0.203/0.282/0.079 |
| 1.2 | 1.3841 | 1.0585 | -23.5% | 1.3415 | 0.9985 | -25.6% | 23.026 | 20.561 | -10.7% | 23.049 | 49.41 | 49.90 | +0.216 | 0.293/0.126/0.208/0.303/0.129 |
| 2 | 1.1678 | 0.8035 | -31.2% | 1.1249 | 0.7675 | -31.8% | 19.582 | 18.063 | -7.8% | 20.509 | 48.36 | 49.53 | +0.524 | 0.214/0.050/0.125/0.303/0.112 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 |
|---|---|---|---|---|
| the rocket | 1.1434 \| 0.7994 (-30.1%) | 1.0194 \| 0.9133 (-10.4%) | 1.3841 \| 1.0585 (-23.5%) | 1.1678 \| 0.8035 (-31.2%) |
| halflug | 1.1434 \| 0.7994 (-30.1%) | 1.0194 \| 0.9133 (-10.4%) | 1.3841 \| 1.0585 (-23.5%) | 1.1678 \| 0.8035 (-31.2%) |
| nolugs | 0.9462 \| 0.7480 (-20.9%) | 0.7673 \| 0.8347 (+8.8%) | 1.0993 \| 0.9299 (-15.4%) | 0.9577 \| 0.6913 (-27.8%) |
| thinfins | 0.4376 \| 0.5842 (+33.5%) | 0.4281 \| 0.6371 (+48.8%) | 0.5902 \| 0.7011 (+18.8%) | 0.4311 \| 0.4466 (+3.6%) |
| bare | 0.4246 \| 0.4968 (+17.0%) | 0.4190 \| 0.5526 (+31.9%) | 0.5728 \| 0.6267 (+9.4%) | 0.4112 \| 0.3887 (-5.5%) |
| bare, smooth surface, laminar to turbulent | 0.3483 \| 0.4000 (+14.8%) | 0.3183 \| 0.4328 (+36.0%) | 0.4763 \| 0.5588 (+17.3%) | 0.3459 \| 0.3794 (+9.7%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.3651, pressure 0.0000, base 0.1317 (total 0.4968; RASAero II 0.4246)
- Mach 1.2: friction 0.2926, pressure 0.1258, base 0.2083 (total 0.6267; RASAero II 0.5728)
- Mach 2: friction 0.2142, pressure 0.0495, base 0.1250 (total 0.3887; RASAero II 0.4112)


# simple_conical_nose

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: RASAero II models exactly two launch lugs on a tube; this one has 1; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -52.2% | 2.00 |
| Cd power-off, Mach ≤ 0.8 | -52.0% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -52.2% | 2.00 |
| Cd power-off, mean \|Δ\| | 46.3 % | |
| Cd power-on | -53.0% | 0.10 |
| CNα, α = 0 | +29.3% | 1.45 |
| CNα, α = 0, Mach ≤ 0.8 | +6.4% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +29.3% | 1.45 |
| CP, α = 0 (cal) | +0.532 | 1.46 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.194 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.532 | 1.46 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1749 | 0.5801 | -50.6% | 1.1678 | 0.5630 | -51.8% | 11.876 | 11.970 | +0.8% | 13.335 | 12.71 | 12.72 | +0.016 | 0.275/0.012/0.132/0.128/0.033 |
| 0.8 | 1.1780 | 0.7600 | -35.5% | 1.1677 | 0.7336 | -37.2% | 11.876 | 12.636 | +6.4% | 14.001 | 12.71 | 12.90 | +0.194 | 0.260/0.020/0.203/0.241/0.036 |
| 1.2 | 1.7113 | 0.9322 | -45.5% | 1.6922 | 0.9052 | -46.5% | 18.951 | 17.594 | -7.2% | 19.051 | 13.48 | 13.59 | +0.114 | 0.221/0.152/0.208/0.311/0.040 |
| 2 | 1.4857 | 0.7102 | -52.2% | 1.4664 | 0.6940 | -52.7% | 16.547 | 15.918 | -3.8% | 17.338 | 13.28 | 13.57 | +0.294 | 0.161/0.068/0.125/0.313/0.043 |

# simple_model_rocket

Bowshock import warnings: 0. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 1 stage(s). Not carried over to RASAero II: RASAero II models exactly two launch lugs on a tube; this one has 1; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 2.7956e6, ISA sea level on the 15.75 in the rocket measures here 2.7956e6 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -52.4% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -52.4% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -51.9% | 2.00 |
| Cd power-off, mean \|Δ\| | 46.2 % | |
| Cd power-on | -53.4% | 0.10 |
| CNα, α = 0 | +27.5% | 1.45 |
| CNα, α = 0, Mach ≤ 0.8 | +6.4% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +27.5% | 1.45 |
| CP, α = 0 (cal) | +0.681 | 1.46 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.202 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.681 | 1.46 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 0.984 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.1868 | 0.5811 | -51.0% | 1.1797 | 0.5640 | -52.2% | 11.876 | 11.970 | +0.8% | 13.401 | 12.57 | 12.59 | +0.016 | 0.288/0.000/0.132/0.128/0.033 |
| 0.8 | 1.1896 | 0.7635 | -35.8% | 1.1794 | 0.7372 | -37.5% | 11.876 | 12.636 | +6.4% | 14.067 | 12.57 | 12.77 | +0.202 | 0.272/0.011/0.203/0.241/0.036 |
| 1.2 | 1.7090 | 0.9429 | -44.8% | 1.6898 | 0.9159 | -45.8% | 19.215 | 17.594 | -8.4% | 19.117 | 13.27 | 13.50 | +0.235 | 0.231/0.152/0.208/0.311/0.040 |
| 2 | 1.4929 | 0.7180 | -51.9% | 1.4736 | 0.7018 | -52.4% | 16.769 | 15.918 | -5.1% | 17.404 | 13.07 | 13.47 | +0.401 | 0.169/0.068/0.125/0.313/0.043 |

Where the drag difference lives: the same rocket with the launch lugs half as long, with no lugs, then also with fins 0.1 mm thick, then with no fins (Cd power-off, RASAero II | Bowshock):

| variant | Mach 0.3 | Mach 0.8 | Mach 1.2 | Mach 2.0 |
|---|---|---|---|---|
| the rocket | 1.1868 \| 0.5811 (-51.0%) | 1.1896 \| 0.7635 (-35.8%) | 1.7090 \| 0.9429 (-44.8%) | 1.4929 \| 0.7180 (-51.9%) |
| halflug | 1.1868 \| 0.5747 (-51.6%) | 1.1896 \| 0.7573 (-36.3%) | 1.7090 \| 0.9367 (-45.2%) | 1.4929 \| 0.7118 (-52.3%) |
| nolugs | 0.7360 \| 0.5485 (-25.5%) | 0.7388 \| 0.7275 (-1.5%) | 1.0456 \| 0.9028 (-13.7%) | 0.8133 \| 0.6753 (-17.0%) |
| thinfins | 0.3612 \| 0.5108 (+41.4%) | 0.3570 \| 0.5780 (+61.9%) | 0.5430 \| 0.6749 (+24.3%) | 0.3957 \| 0.4274 (+8.0%) |
| bare | 0.3414 \| 0.4202 (+23.1%) | 0.3369 \| 0.4864 (+44.4%) | 0.5185 \| 0.5919 (+14.1%) | 0.3760 \| 0.3624 (-3.6%) |
| bare, smooth surface, laminar to turbulent | 0.2586 \| 0.3116 (+20.5%) | 0.2492 \| 0.3735 (+49.8%) | 0.4317 \| 0.5214 (+20.8%) | 0.3188 \| 0.3406 (+6.8%) |

Bowshock's drag of the bare body by source:

- Mach 0.3: friction 0.2885, pressure 0.0000, base 0.1317 (total 0.4202; RASAero II 0.3414)
- Mach 1.2: friction 0.2312, pressure 0.1524, base 0.2083 (total 0.5919; RASAero II 0.5185)
- Mach 2: friction 0.1692, pressure 0.0681, base 0.1250 (total 0.3624; RASAero II 0.3760)


# spaceport_final

Bowshock import warnings: 5. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: RASAero II models exactly two rail guides on a tube; this one has 1; the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 3.4971e7, ISA sea level on the 197.00 in the rocket measures here 3.4971e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -31.6% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -31.6% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -27.9% | 2.00 |
| Cd power-off, mean \|Δ\| | 25.7 % | |
| Cd power-on | -34.0% | 0.10 |
| CNα, α = 0 | +47.4% | 1.45 |
| CNα, α = 0, Mach ≤ 0.8 | +5.0% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +47.4% | 1.45 |
| CP, α = 0 (cal) | +0.758 | 1.47 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.212 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.758 | 1.47 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 6.170 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.8628 | 0.6019 | -30.2% | 0.8491 | 0.5689 | -33.0% | 18.506 | 18.626 | +0.6% | 21.568 | 138.41 | 138.54 | +0.020 | 0.352/0.000/0.132/0.091/0.027 |
| 0.8 | 0.9460 | 0.7385 | -21.9% | 0.9262 | 0.6877 | -25.8% | 18.506 | 19.441 | +5.0% | 22.382 | 138.41 | 139.72 | +0.212 | 0.332/0.003/0.203/0.159/0.041 |
| 1.2 | 1.1087 | 0.8793 | -20.7% | 1.0717 | 0.8271 | -22.8% | 25.761 | 27.036 | +4.9% | 30.126 | 141.38 | 143.53 | +0.349 | 0.282/0.119/0.208/0.204/0.066 |
| 2 | 0.8985 | 0.6476 | -27.9% | 0.8613 | 0.6163 | -28.4% | 22.342 | 24.352 | +9.0% | 27.382 | 137.83 | 141.80 | +0.643 | 0.206/0.045/0.125/0.211/0.060 |

# spaceport_subscale_rev4

Bowshock import warnings: 3. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.6864e7, ISA sea level on the 95.00 in the rocket measures here 1.6864e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | +28.0% | 0.90 |
| Cd power-off, Mach ≤ 0.8 | -17.0% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -17.6% | 2.00 |
| Cd power-off, mean \|Δ\| | 13.2 % | |
| Cd power-on | +26.2% | 0.90 |
| CNα, α = 0 | -20.0% | 1.05 |
| CNα, α = 0, Mach ≤ 0.8 | +8.9% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | +10.3% | 1.46 |
| CP, α = 0 (cal) | +0.871 | 1.49 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.260 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.871 | 1.49 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 3.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 0.7226 | 0.6178 | -14.5% | 0.7157 | 0.6012 | -16.0% | 16.750 | 16.928 | +1.1% | 19.889 | 67.14 | 67.22 | +0.027 | 0.410/0.000/0.132/0.076/0.000 |
| 0.8 | 0.7559 | 0.8104 | +7.2% | 0.7459 | 0.7849 | +5.2% | 16.750 | 18.236 | +8.9% | 21.196 | 67.14 | 67.92 | +0.260 | 0.387/0.011/0.203/0.209/0.000 |
| 1.2 | 1.1373 | 0.9969 | -12.3% | 1.1187 | 0.9708 | -13.2% | 24.587 | 22.246 | -9.5% | 25.301 | 68.97 | 69.72 | +0.249 | 0.328/0.152/0.208/0.308/0.000 |
| 2 | 0.9429 | 0.7767 | -17.6% | 0.9242 | 0.7610 | -17.7% | 17.585 | 16.239 | -7.7% | 19.255 | 65.37 | 67.81 | +0.815 | 0.240/0.068/0.125/0.343/0.000 |

# two_stage

Bowshock import warnings: 10. Written to the `.CDX1` as: surface **Rough Camouflage Paint** (30.5 µm), 2 stage(s). Not carried over to RASAero II: the Regular paint finish (60 um) is written as RASAero II's Rough Camouflage Paint (30.5 um), the nearest roughness it offers.

Reynolds number at Mach 0.3: RASAero II 1.4335e7, ISA sea level on the 80.75 in the rocket measures here 1.4335e7 (+0.00 %); Bowshock is run on RASAero II's.

Worst case over Mach 0.1-2 (steps of 0.01):

| quantity | worst Δ (Bowshock vs RASAero II) | at Mach |
|---|---|---|
| Cd power-off | -39.8% | 0.10 |
| Cd power-off, Mach ≤ 0.8 | -39.8% | 0.10 |
| Cd power-off, Mach ≥ 1.2 | -37.4% | 2.00 |
| Cd power-off, mean \|Δ\| | 29.1 % | |
| Cd power-on | -40.0% | 0.10 |
| CNα, α = 0 | -31.2% | 1.07 |
| CNα, α = 0, Mach ≤ 0.8 | +17.2% | 0.80 |
| CNα, α = 0, Mach ≥ 1.2 | -20.0% | 1.20 |
| CP, α = 0 (cal) | +0.327 | 0.90 |
| CP, α = 0, Mach ≤ 0.8 (cal) | +0.233 | 0.80 |
| CP, α = 0, Mach ≥ 1.2 (cal) | +0.141 | 2.00 |

Static aerodynamics (ISA sea level, RASAero II's Reynolds number; CP in inches from the nose tip, CNα per radian on the reference area, 4.000 in diameter):

| Mach | Cd off RAS | Cd off BS | Δ | Cd on RAS | Cd on BS | Δ | CNα RAS | CNα BS | Δ | (BS at 4°) | CP RAS | CP BS | ΔCP (cal) | BS fr/pr/base/fins/lugs |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.3 | 1.3557 | 0.8727 | -35.6% | 1.3537 | 0.8681 | -35.9% | 28.536 | 29.064 | +1.9% | 30.930 | 60.64 | 60.72 | +0.020 | 0.270/0.000/0.132/0.440/0.032 |
| 0.8 | 1.1300 | 1.0320 | -8.7% | 1.1272 | 1.0249 | -9.1% | 28.536 | 33.435 | +17.2% | 35.301 | 60.64 | 61.57 | +0.233 | 0.255/0.022/0.203/0.504/0.048 |
| 1.2 | 1.7934 | 1.2512 | -30.2% | 1.7882 | 1.2439 | -30.4% | 48.725 | 38.979 | -20.0% | 40.969 | 62.57 | 62.56 | -0.001 | 0.216/0.189/0.208/0.560/0.078 |
| 2 | 1.6475 | 1.0316 | -37.4% | 1.6423 | 1.0272 | -37.5% | 25.632 | 20.729 | -19.1% | 22.669 | 59.20 | 59.77 | +0.141 | 0.158/0.095/0.125/0.584/0.069 |

## Summary

| rocket | worst CP Δ (cal), Mach ≤ 0.8 / ≥ 1.2 | worst CNα Δ, Mach ≤ 0.8 / ≥ 1.2 | worst Cd power-on Δ | worst Cd power-off Δ | mean \|Cd Δ\| | at Mach |
|---|---|---|---|---|---|---|
| dual_parachute | +0.219 / +0.779 | +4.8% / +17.9% | -36.1% | -34.0% (Mach ≤ 0.8: -34.0%; ≥ 1.2: -31.2%) | 24.5 % | 0.10 |
| simple_conical_nose | +0.194 / +0.532 | +6.4% / +29.3% | -53.0% | -52.2% (Mach ≤ 0.8: -52.0%; ≥ 1.2: -52.2%) | 46.3 % | 2.00 |
| simple_model_rocket | +0.202 / +0.681 | +6.4% / +27.5% | -53.4% | -52.4% (Mach ≤ 0.8: -52.4%; ≥ 1.2: -51.9%) | 46.2 % | 0.10 |
| spaceport_final | +0.212 / +0.758 | +5.0% / +47.4% | -34.0% | -31.6% (Mach ≤ 0.8: -31.6%; ≥ 1.2: -27.9%) | 25.7 % | 0.10 |
| spaceport_subscale_rev4 | +0.260 / +0.871 | +8.9% / +10.3% | +26.2% | +28.0% (Mach ≤ 0.8: -17.0%; ≥ 1.2: -17.6%) | 13.2 % | 0.90 |
| two_stage | +0.233 / +0.141 | +17.2% / -20.0% | -40.0% | -39.8% (Mach ≤ 0.8: -39.8%; ≥ 1.2: -37.4%) | 29.1 % | 0.10 |

## Three-way: OpenRocket | Bowshock | RASAero II (alpha 0, power-off)

| rocket | Mach | Cd (OR \| BS \| RAS) | CNα (OR \| BS \| RAS) | CP m (OR \| BS \| RAS) | BS vs OR (Cd) | BS vs RAS (Cd) | RAS vs OR (Cd) |
|---|---|---|---|---|---|---|---|
| dual_parachute | 0.3 | 0.8148 \| 0.7994 \| 1.1434 | 14.71 \| 14.71 \| 14.62 | 1.2047 \| 1.2047 \| 1.2037 | -1.9% | -30.1% | +40.3% |
| dual_parachute | 0.8 | 0.8969 \| 0.9133 \| 1.0194 | 15.33 \| 15.33 \| 14.62 | 1.2161 \| 1.2161 \| 1.2037 | +1.8% | -10.4% | +13.7% |
| dual_parachute | 1.2 | 0.9030 \| 1.0585 \| 1.3841 | 16.23 \| 20.56 \| 23.03 | 1.2347 \| 1.2674 \| 1.2551 | +17.2% | -23.5% | +53.3% |
| dual_parachute | 2 | 0.7008 \| 0.8035 \| 1.1678 | 10.03 \| 18.06 \| 19.58 | 1.1457 \| 1.2580 \| 1.2283 | +14.7% | -31.2% | +66.6% |
| simple_conical_nose | 0.3 | 0.6302 \| 0.5801 \| 1.1749 | 11.97 \| 11.97 \| 11.88 | 0.3231 \| 0.3232 \| 0.3227 | -8.0% | -50.6% | +86.4% |
| simple_conical_nose | 0.8 | 0.8091 \| 0.7600 \| 1.1780 | 12.64 \| 12.64 \| 11.88 | 0.3276 \| 0.3276 \| 0.3227 | -6.1% | -35.5% | +45.6% |
| simple_conical_nose | 1.2 | 0.9823 \| 0.9322 \| 1.7113 | 13.87 \| 17.59 \| 18.95 | 0.3357 \| 0.3452 \| 0.3424 | -5.1% | -45.5% | +74.2% |
| simple_conical_nose | 2 | 0.7412 \| 0.7102 \| 1.4857 | 8.96 \| 15.92 \| 16.55 | 0.3136 \| 0.3446 \| 0.3372 | -4.2% | -52.2% | +100.4% |
| simple_model_rocket | 0.3 | 0.6339 \| 0.5811 \| 1.1868 | 11.97 \| 11.97 \| 11.88 | 0.3198 \| 0.3198 \| 0.3194 | -8.3% | -51.0% | +87.2% |
| simple_model_rocket | 0.8 | 0.8046 \| 0.7635 \| 1.1896 | 12.64 \| 12.64 \| 11.88 | 0.3244 \| 0.3244 \| 0.3194 | -5.1% | -35.8% | +47.9% |
| simple_model_rocket | 1.2 | 0.8798 \| 0.9429 \| 1.7090 | 13.87 \| 17.59 \| 19.22 | 0.3327 \| 0.3429 \| 0.3371 | +7.2% | -44.8% | +94.3% |
| simple_model_rocket | 2 | 0.6821 \| 0.7180 \| 1.4929 | 8.96 \| 15.92 \| 16.77 | 0.3090 \| 0.3420 \| 0.3320 | +5.3% | -51.9% | +118.9% |
| spaceport_final | 0.3 | 0.6377 \| 0.6019 \| 0.8628 | 18.63 \| 18.63 \| 18.51 | 3.5186 \| 3.5188 \| 3.5157 | -5.6% | -30.2% | +35.3% |
| spaceport_final | 0.8 | 0.7549 \| 0.7385 \| 0.9460 | 19.44 \| 19.44 \| 18.51 | 3.5487 \| 3.5489 \| 3.5157 | -2.2% | -21.9% | +25.3% |
| spaceport_final | 1.2 | 0.7838 \| 0.8793 \| 1.1087 | 21.00 \| 27.04 \| 25.76 | 3.5822 \| 3.6457 \| 3.5910 | +12.2% | -20.7% | +41.5% |
| spaceport_final | 2 | 0.5849 \| 0.6476 \| 0.8985 | 13.18 \| 24.35 \| 22.34 | 3.3577 \| 3.6016 \| 3.5008 | +10.7% | -27.9% | +53.6% |
| spaceport_subscale_rev4 | 0.3 | 0.6842 \| 0.6178 \| 0.7226 | 16.93 \| 16.93 \| 16.75 | 1.7074 \| 1.7075 \| 1.7054 | -9.7% | -14.5% | +5.6% |
| spaceport_subscale_rev4 | 0.8 | 0.8625 \| 0.8104 \| 0.7559 | 18.24 \| 18.24 \| 16.75 | 1.7252 \| 1.7252 \| 1.7054 | -6.0% | +7.2% | -12.4% |
| spaceport_subscale_rev4 | 1.2 | 0.9348 \| 0.9969 \| 1.1373 | 18.59 \| 22.25 \| 24.59 | 1.7372 \| 1.7708 \| 1.7518 | +6.6% | -12.3% | +21.7% |
| spaceport_subscale_rev4 | 2 | 0.7472 \| 0.7767 \| 0.9429 | 9.12 \| 16.24 \| 17.59 | 1.5491 \| 1.7224 \| 1.6604 | +3.9% | -17.6% | +26.2% |
| two_stage | 0.3 | 0.8946 \| 0.8727 \| 1.3557 | 29.06 \| 29.06 \| 28.54 | 1.5423 \| 1.5423 \| 1.5403 | -2.5% | -35.6% | +51.5% |
| two_stage | 0.8 | 1.0142 \| 1.0320 \| 1.1300 | 33.43 \| 33.43 \| 28.54 | 1.5640 \| 1.5640 \| 1.5403 | +1.7% | -8.7% | +11.4% |
| two_stage | 1.2 | 1.0695 \| 1.2512 \| 1.7934 | 35.00 \| 38.98 \| 48.72 | 1.5824 \| 1.5891 \| 1.5892 | +17.0% | -30.2% | +67.7% |
| two_stage | 2 | 0.9115 \| 1.0316 \| 1.6475 | 11.36 \| 20.73 \| 25.63 | 1.3977 \| 1.5181 \| 1.5038 | +13.2% | -37.4% | +80.7% |

## Not compared

- pods_powered: Fin Spike Pod Set [R]: pods, strap-on boosters and tube fins have no RASAero II equivalent (1 copies left out)
- pods_winglets: Wing pods: pods, strap-on boosters and tube fins have no RASAero II equivalent (2 copies left out)
- tube_fin_rocket: Tube fin set: pods, strap-on boosters and tube fins have no RASAero II equivalent (6 copies left out)
