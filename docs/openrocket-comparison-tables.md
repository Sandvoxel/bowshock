
# dual_parachute

OpenRocket 23.09 — 1 stage(s); import warnings: 6.

- import: material "Ripstop nylon, lightweight, 3 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Spectra #200 [Round 1.5 mm, 1/16 in]" (0.000656168 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Ripstop Nylon, 1.9 oz 5 mil" (0.058906483 kg/m²) is not in the model's table: using Ripstop nylon (0.067) and scaling the part masses to match
- import: material "0555 Nylon webbing #440 [flat 1/2 x 3/64 in (12.7 x 1 mm)]" (0.004090114 kg/m) is not in the model's table: using Nylon elastic cord (flat 6 mm, 1/4 in) (0.0045) and scaling the part masses to match
- import: material "Delrin" (1420 kg/m³) is not in the model's table: using Blue tube (1300) and scaling the part masses to match
- import: material "Fiberglass" (40.827859344 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [H669-P] | 1.613 | 1.613 | -0.0% | 0.9629 | 0.9639 | 0.018 | 1.517 | 1.517 | 0.9344 | 0.9355 |
| [H242-P] | 1.626 | 1.626 | -0.0% | 0.9666 | 0.9675 | 0.015 | 1.511 | 1.511 | 0.9326 | 0.9336 |
| [J570-P] | 2.247 | 2.247 | -0.0% | 1.0257 | 1.0264 | 0.013 | 1.699 | 1.699 | 0.9532 | 0.9542 |
| [H999-P] | 1.692 | 1.692 | -0.0% | 0.9790 | 0.9799 | 0.017 | 1.548 | 1.548 | 0.9409 | 0.9419 |
| [I1299-P] | 1.783 | 1.783 | -0.0% | 0.9944 | 0.9953 | 0.016 | 1.591 | 1.591 | 0.9497 | 0.9507 |
| [G64-P] | 1.512 | 1.512 | -0.0% | 0.9343 | 0.9353 | 0.019 | 1.449 | 1.449 | 0.9130 | 0.9141 |

## Static aerodynamics, α = 0° (configuration [H669-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.2037 | 1.2038 | +0.001 | 14.631 | 14.631 | -0.0% | 0.8018 | 0.9157 | +14.2% | 0.514/0.167/0.121 | 0.794/0.000/0.121 |
| 0.30 | 1.2047 | 1.2047 | +0.001 | 14.711 | 14.711 | -0.0% | 0.8148 | 0.9286 | +14.0% | 0.509/0.174/0.132 | 0.797/0.000/0.132 |
| 0.50 | 1.2066 | 1.2066 | +0.001 | 14.879 | 14.879 | -0.0% | 0.8388 | 0.9515 | +13.4% | 0.501/0.185/0.152 | 0.799/0.000/0.152 |
| 0.80 | 1.2161 | 1.2161 | +0.001 | 15.327 | 15.327 | -0.0% | 0.8969 | 1.0110 | +12.7% | 0.481/0.212/0.203 | 0.808/0.000/0.203 |
| 0.90 | 1.2208 | 1.2209 | +0.001 | 15.543 | 15.543 | -0.0% | 0.9224 | 1.0436 | +13.1% | 0.472/0.225/0.225 | 0.813/0.006/0.225 |
| 1.00 | 1.2260 | 1.2103 | -0.278 | 15.802 | 17.687 | +11.9% | 0.9359 | 1.1160 | +19.2% | 0.447/0.239/0.250 | 0.827/0.039/0.250 |
| 1.20 | 1.2347 | 1.2665 | +0.561 | 16.230 | 23.815 | +46.7% | 0.9030 | 1.1078 | +22.7% | 0.408/0.286/0.208 | 0.856/0.043/0.208 |
| 1.50 | 1.2198 | 1.2779 | +1.027 | 14.443 | 22.450 | +55.4% | 0.7947 | 1.0149 | +27.7% | 0.366/0.262/0.167 | 0.808/0.040/0.167 |
| 2.00 | 1.1457 | 1.2479 | +1.805 | 10.032 | 18.234 | +81.8% | 0.7008 | 0.8806 | +25.6% | 0.299/0.277/0.125 | 0.716/0.040/0.125 |
| 3.00 | 1.0340 | 1.1268 | +1.638 | 6.918 | 13.801 | +99.5% | 0.5684 | 0.7135 | +25.5% | 0.196/0.289/0.083 | 0.593/0.037/0.083 |

## Static aerodynamics, α = 2° (configuration [H669-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.1721 | 1.1779 | +0.103 | 15.823 | 15.591 | -1.5% | 0.8110 | 0.9262 | +14.2% | 0.514/0.167/0.121 | 0.803/0.000/0.123 |
| 0.30 | 1.1731 | 1.1778 | +0.083 | 15.904 | 15.715 | -1.2% | 0.8241 | 0.9393 | +14.0% | 0.509/0.174/0.132 | 0.806/0.000/0.133 |
| 0.50 | 1.1752 | 1.1793 | +0.072 | 16.072 | 15.907 | -1.0% | 0.8484 | 0.9624 | +13.4% | 0.501/0.185/0.152 | 0.808/0.000/0.154 |
| 0.80 | 1.1849 | 1.1889 | +0.070 | 16.520 | 16.359 | -1.0% | 0.9072 | 1.0226 | +12.7% | 0.481/0.212/0.203 | 0.817/0.000/0.206 |
| 0.90 | 1.1897 | 1.1937 | +0.070 | 16.736 | 16.576 | -1.0% | 0.9330 | 1.0556 | +13.1% | 0.472/0.225/0.225 | 0.822/0.006/0.228 |
| 1.00 | 1.1951 | 1.1868 | -0.147 | 17.000 | 18.721 | +10.1% | 0.9466 | 1.1288 | +19.2% | 0.447/0.239/0.250 | 0.837/0.039/0.253 |
| 1.20 | 1.2049 | 1.2440 | +0.690 | 17.524 | 24.978 | +42.5% | 0.9134 | 1.1205 | +22.7% | 0.408/0.286/0.208 | 0.866/0.044/0.211 |
| 1.50 | 1.1907 | 1.2511 | +1.067 | 15.957 | 23.774 | +49.0% | 0.8039 | 1.0265 | +27.7% | 0.366/0.262/0.167 | 0.817/0.041/0.169 |
| 2.00 | 1.1120 | 1.2172 | +1.857 | 11.412 | 19.551 | +71.3% | 0.7089 | 0.8907 | +25.6% | 0.299/0.277/0.125 | 0.724/0.040/0.126 |
| 3.00 | 1.0053 | 1.0977 | +1.632 | 8.275 | 15.122 | +82.8% | 0.5750 | 0.7216 | +25.5% | 0.196/0.289/0.083 | 0.600/0.038/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4141 \| 0.4180 | 0.0010 \| 0.0000 | 0.1317 \| 0.1317 | 0.0878 \| 0.3275 | 0.0023 \| 0.0513 | 0.6369 \| 0.9286 |
| 0.90 | 0.3840 \| 0.3876 | 0.0010 \| 0.0055 | 0.2253 \| 0.2253 | 0.1011 \| 0.3366 | 0.0044 \| 0.0885 | 0.7158 \| 1.0436 |
| 1.00 | 0.3636 \| 0.3670 | 0.0010 \| 0.0386 | 0.2500 \| 0.2500 | 0.1038 \| 0.3593 | 0.0049 \| 0.1011 | 0.7233 \| 1.1160 |
| 1.20 | 0.3318 \| 0.3350 | 0.0378 \| 0.0430 | 0.2083 \| 0.2083 | 0.1043 \| 0.3928 | 0.0061 \| 0.1286 | 0.6883 \| 1.1078 |
| 2.00 | 0.2429 \| 0.2452 | 0.0003 \| 0.0397 | 0.1250 \| 0.1250 | 0.1032 \| 0.3583 | 0.0115 \| 0.1123 | 0.4829 \| 0.8806 |
| 3.00 | 0.1595 \| 0.1610 | 0.0002 \| 0.0371 | 0.0833 \| 0.0833 | 0.0982 \| 0.3205 | 0.0154 \| 0.1115 | 0.3566 \| 0.7135 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 593.509 | 565.620 | -4.7% | 565.620 | -4.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 593.509 | 565.181 | -4.8% | 565.181 | -4.8% |
| Simulation 1 | max velocity (m/s) | 135.494 | 135.264 | -0.2% | 135.264 | -0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.494 | 135.180 | -0.2% | 135.180 | -0.2% |
| Simulation 1 | max Mach | 0.398 | 0.398 | -0.1% | 0.398 | -0.1% |
| Simulation 1 | time to apogee (s) | 10.329 | 10.007 | -3.1% | 10.007 | -3.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.292 | +0.7% | 53.292 | +0.7% |
| Simulation 1 | stability off rail (cal) | 4.465 | 4.429 | -0.8% | 4.429 | -0.8% |
| Simulation 1 | ground-hit velocity (m/s) | 4.171 | 4.185 | +0.3% | 4.185 | +0.3% |
| Simulation 1 | flight time (s) | 61.761 | 63.671 | +3.1% | 63.671 | +3.1% |
| Simulation 2 | apogee (m) | 698.305 | 664.430 | -4.9% | 664.430 | -4.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 698.305 | 663.475 | -5.0% | 663.475 | -5.0% |
| Simulation 2 | max velocity (m/s) | 140.840 | 140.164 | -0.5% | 140.164 | -0.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.840 | 140.034 | -0.6% | 140.034 | -0.6% |
| Simulation 2 | max Mach | 0.414 | 0.412 | -0.5% | 0.412 | -0.5% |
| Simulation 2 | time to apogee (s) | 11.440 | 11.089 | -3.1% | 11.089 | -3.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.207 | +0.2% | 29.207 | +0.2% |
| Simulation 2 | stability off rail (cal) | 4.309 | 4.285 | -0.5% | 4.285 | -0.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.198 | 4.177 | -0.5% | 4.177 | -0.5% |
| Simulation 2 | flight time (s) | 68.955 | 69.060 | +0.2% | 69.060 | +0.2% |
| Simulation 3 | apogee (m) | 2224.955 | 2053.236 | -7.7% | 2053.236 | -7.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.955 | 2033.297 | -8.6% | 2033.297 | -8.6% |
| Simulation 3 | max velocity (m/s) | 388.651 | 381.200 | -1.9% | 381.200 | -1.9% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.651 | 377.733 | -2.8% | 377.733 | -2.8% |
| Simulation 3 | max Mach | 1.147 | 1.125 | -1.9% | 1.125 | -1.9% |
| Simulation 3 | time to apogee (s) | 17.383 | 16.503 | -5.1% | 16.503 | -5.1% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.003 | +0.5% | 54.003 | +0.5% |
| Simulation 3 | stability off rail (cal) | 3.276 | 3.253 | -0.7% | 3.253 | -0.7% |
| Simulation 3 | ground-hit velocity (m/s) | 4.471 | 4.430 | -0.9% | 4.430 | -0.9% |
| Simulation 3 | flight time (s) | 129.644 | 124.666 | -3.8% | 124.602 | -3.9% |
| Simulation 4 | apogee (m) | 898.191 | 845.034 | -5.9% | 845.034 | -5.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 898.191 | 844.221 | -6.0% | 844.221 | -6.0% |
| Simulation 4 | max velocity (m/s) | 190.929 | 190.564 | -0.2% | 190.564 | -0.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.929 | 190.388 | -0.3% | 190.388 | -0.3% |
| Simulation 4 | max Mach | 0.561 | 0.560 | -0.2% | 0.560 | -0.2% |
| Simulation 4 | time to apogee (s) | 12.219 | 11.737 | -3.9% | 11.737 | -3.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.146 | +0.8% | 63.146 | +0.8% |
| Simulation 4 | stability off rail (cal) | 4.207 | 4.168 | -0.9% | 4.168 | -0.9% |
| Simulation 4 | ground-hit velocity (m/s) | 4.139 | 4.228 | +2.1% | 4.228 | +2.1% |
| Simulation 4 | flight time (s) | 76.647 | 76.472 | -0.2% | 76.472 | -0.2% |
| Simulation 5 | apogee (m) | 1159.623 | 1082.489 | -6.7% | 1082.489 | -6.7% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1159.623 | 1081.139 | -6.8% | 1081.139 | -6.8% |
| Simulation 5 | max velocity (m/s) | 242.545 | 242.334 | -0.1% | 242.334 | -0.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.545 | 242.025 | -0.2% | 242.025 | -0.2% |
| Simulation 5 | max Mach | 0.713 | 0.712 | -0.1% | 0.712 | -0.1% |
| Simulation 5 | time to apogee (s) | 13.462 | 12.887 | -4.3% | 12.887 | -4.3% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.654 | +0.4% | 69.654 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.940 | 3.899 | -1.0% | 3.899 | -1.0% |
| Simulation 5 | ground-hit velocity (m/s) | 4.291 | 4.286 | -0.1% | 4.286 | -0.1% |
| Simulation 5 | flight time (s) | 87.043 | 86.391 | -0.7% | 86.380 | -0.8% |
| Simulation 6 | apogee (m) | 227.408 | 222.718 | -2.1% | 222.718 | -2.1% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 227.408 | 222.511 | -2.2% | 222.511 | -2.2% |
| Simulation 6 | max velocity (m/s) | 58.536 | 58.218 | -0.5% | 58.218 | -0.5% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.536 | 58.195 | -0.6% | 58.195 | -0.6% |
| Simulation 6 | max Mach | 0.172 | 0.171 | -0.5% | 0.171 | -0.5% |
| Simulation 6 | time to apogee (s) | 7.310 | 7.238 | -1.0% | 7.238 | -1.0% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.911 | -0.0% | 18.911 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.865 | 4.841 | -0.5% | 4.841 | -0.5% |
| Simulation 6 | ground-hit velocity (m/s) | 4.080 | 4.091 | +0.3% | 4.091 | +0.3% |
| Simulation 6 | flight time (s) | 45.225 | 47.090 | +4.1% | 47.090 | +4.1% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 592.768 | 565.043 | -4.7% | 565.447 | -4.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 592.768 | 564.604 | -4.8% | 565.007 | -4.7% |
| Simulation 1 | max velocity (m/s) | 135.383 | 135.239 | -0.1% | 135.251 | -0.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.383 | 135.155 | -0.2% | 135.167 | -0.2% |
| Simulation 1 | max Mach | 0.398 | 0.398 | -0.1% | 0.398 | -0.1% |
| Simulation 1 | time to apogee (s) | 10.321 | 10.000 | -3.1% | 10.007 | -3.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.292 | +0.7% | 53.292 | +0.7% |
| Simulation 1 | stability off rail (cal) | 3.923 | 4.429 | +12.9% | 3.941 | +0.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.193 | 4.639 | +10.6% | 4.639 | +10.6% |
| Simulation 1 | flight time (s) | 63.854 | 63.720 | -0.2% | 63.693 | -0.3% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 2.104 | 0.000 | -100.0% | 2.149 | +2.2% |
| Simulation 1 | landing distance from the pad (m) | 96.645 | 78.476 | -18.8% | 100.095 | +3.6% |
| Simulation 2 | apogee (m) | 697.095 | 661.427 | -5.1% | 663.573 | -4.8% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 697.095 | 660.475 | -5.3% | 662.618 | -4.9% |
| Simulation 2 | max velocity (m/s) | 140.825 | 140.105 | -0.5% | 140.115 | -0.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.825 | 139.975 | -0.6% | 139.985 | -0.6% |
| Simulation 2 | max Mach | 0.414 | 0.413 | -0.4% | 0.412 | -0.5% |
| Simulation 2 | time to apogee (s) | 11.436 | 11.059 | -3.3% | 11.089 | -3.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.207 | +0.2% | 29.207 | +0.2% |
| Simulation 2 | stability off rail (cal) | 3.362 | 4.285 | +27.4% | 3.442 | +2.4% |
| Simulation 2 | ground-hit velocity (m/s) | 4.166 | 4.631 | +11.2% | 4.631 | +11.2% |
| Simulation 2 | flight time (s) | 68.535 | 69.012 | +0.7% | 69.085 | +0.8% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 3.899 | 0.000 | -100.0% | 3.917 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 70.855 | 31.842 | -55.1% | 80.140 | +13.1% |
| Simulation 3 | apogee (m) | 2224.143 | 2050.819 | -7.8% | 2052.514 | -7.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.143 | 2030.900 | -8.7% | 2032.581 | -8.6% |
| Simulation 3 | max velocity (m/s) | 388.631 | 381.151 | -1.9% | 381.169 | -1.9% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.631 | 377.684 | -2.8% | 377.702 | -2.8% |
| Simulation 3 | max Mach | 1.147 | 1.125 | -1.9% | 1.125 | -1.9% |
| Simulation 3 | time to apogee (s) | 17.352 | 16.490 | -5.0% | 16.502 | -4.9% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.003 | +0.5% | 54.003 | +0.5% |
| Simulation 3 | stability off rail (cal) | 2.734 | 3.253 | +19.0% | 2.771 | +1.3% |
| Simulation 3 | ground-hit velocity (m/s) | 4.445 | 4.860 | +9.3% | 4.860 | +9.3% |
| Simulation 3 | flight time (s) | 129.348 | 124.608 | -3.7% | 124.656 | -3.6% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 2.095 | 0.000 | -100.0% | 2.121 | +1.2% |
| Simulation 3 | landing distance from the pad (m) | 175.225 | 118.279 | -32.5% | 176.959 | +1.0% |
| Simulation 4 | apogee (m) | 897.620 | 844.385 | -5.9% | 844.822 | -5.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 897.620 | 843.573 | -6.0% | 844.008 | -6.0% |
| Simulation 4 | max velocity (m/s) | 190.849 | 190.541 | -0.2% | 190.547 | -0.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.849 | 190.364 | -0.3% | 190.370 | -0.3% |
| Simulation 4 | max Mach | 0.561 | 0.560 | -0.1% | 0.560 | -0.1% |
| Simulation 4 | time to apogee (s) | 12.208 | 11.731 | -3.9% | 11.737 | -3.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.145 | +0.8% | 63.145 | +0.8% |
| Simulation 4 | stability off rail (cal) | 3.745 | 4.168 | +11.3% | 3.752 | +0.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.224 | 4.677 | +10.7% | 4.677 | +10.7% |
| Simulation 4 | flight time (s) | 76.515 | 76.488 | -0.0% | 76.489 | -0.0% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 1.772 | 0.000 | -100.0% | 1.814 | +2.4% |
| Simulation 4 | landing distance from the pad (m) | 116.185 | 97.293 | -16.3% | 120.927 | +4.1% |
| Simulation 5 | apogee (m) | 1158.713 | 1081.793 | -6.6% | 1082.281 | -6.6% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1158.713 | 1080.443 | -6.8% | 1080.930 | -6.7% |
| Simulation 5 | max velocity (m/s) | 242.772 | 242.311 | -0.2% | 242.318 | -0.2% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.772 | 242.002 | -0.3% | 242.009 | -0.3% |
| Simulation 5 | max Mach | 0.714 | 0.713 | -0.2% | 0.712 | -0.2% |
| Simulation 5 | time to apogee (s) | 13.460 | 12.882 | -4.3% | 12.887 | -4.3% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.654 | +0.4% | 69.654 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.521 | 3.899 | +10.7% | 3.520 | -0.0% |
| Simulation 5 | ground-hit velocity (m/s) | 4.351 | 4.730 | +8.7% | 4.730 | +8.7% |
| Simulation 5 | flight time (s) | 86.811 | 86.429 | -0.4% | 86.414 | -0.5% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 1.602 | 0.000 | -100.0% | 1.645 | +2.7% |
| Simulation 5 | landing distance from the pad (m) | 135.114 | 112.105 | -17.0% | 139.123 | +3.0% |
| Simulation 6 | apogee (m) | 226.361 | 219.987 | -2.8% | 221.959 | -1.9% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 226.361 | 219.782 | -2.9% | 221.753 | -2.0% |
| Simulation 6 | max velocity (m/s) | 58.447 | 58.156 | -0.5% | 58.150 | -0.5% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.447 | 58.133 | -0.5% | 58.128 | -0.5% |
| Simulation 6 | max Mach | 0.172 | 0.172 | -0.3% | 0.171 | -0.5% |
| Simulation 6 | time to apogee (s) | 7.326 | 7.192 | -1.8% | 7.237 | -1.2% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.910 | -0.0% | 18.910 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.482 | 4.841 | +39.0% | 3.621 | +4.0% |
| Simulation 6 | ground-hit velocity (m/s) | 3.955 | 4.554 | +15.1% | 4.554 | +15.1% |
| Simulation 6 | flight time (s) | 44.905 | 47.093 | +4.9% | 47.138 | +5.0% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 5.947 | 0.000 | -100.0% | 6.037 | +1.5% |
| Simulation 6 | landing distance from the pad (m) | 44.022 | 20.098 | -54.3% | 53.446 | +21.4% |

# pods_powered

OpenRocket 23.09 — 2 stage(s); import warnings: 18.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Nylon" (212.73036595434928 kg/m³) is not in the model's table: using Balsa (170) and scaling the part masses to match
- import: material "Fiber, bulk" (657 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: Parachute, plastic, preassembled, 10 in., PN 2262: deployment "never" is not modelled; it deploys 1e6 s after launch
- import: material "Elastic rubber band (flat 3.2 mm, 1/8 in)" (0.00297638 kg/m) is not in the model's table: using Kevlar line (1/8 in) (0.0035) and scaling the part masses to match
- import: Side Motor Tube: the body tube is its own motor mount; imported as a massless inner tube of its bore (13.1 mm)
- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Elastic rubber band (flat 3.2 mm, 1/8 in)" (0.00297638 kg/m) is not in the model's table: using Kevlar line (1/8 in) (0.0035) and scaling the part masses to match
- import: material "Pine" (530 kg/m³) is not in the model's table: using Basswood (500) and scaling the part masses to match
- import: Sustainer Motor Tube: its motor reaches 6.4 mm past a stage joint; the motor was moved that far forward so the stage separates at the joint
- import: stage 1 separation "never" is not modelled; it separates at burnout

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [C6-7; 217A3-4,B6-0] | 0.148 | 0.150 | +1.6% | 0.5708 | 0.5716 | 0.022 | 0.125 | 0.127 | 0.5407 | 0.5427 |
| [C6-7; B6-0] | 0.131 | 0.133 | +1.8% | 0.5430 | 0.5443 | 0.039 | 0.114 | 0.117 | 0.5185 | 0.5211 |
| [C6-5; None] | 0.112 | 0.115 | +2.0% | 0.5050 | 0.5073 | 0.068 | 0.102 | 0.104 | 0.4864 | 0.4900 |
| [None; 217A10-3,B6-4] | 0.118 | 0.120 | +2.0% | 0.5376 | 0.5404 | 0.082 | 0.105 | 0.107 | 0.5069 | 0.5107 |

## Static aerodynamics, α = 0° (configuration [C6-7; 217A3-4,B6-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.6664 | 0.6665 | +0.005 | 26.015 | 26.015 | +0.0% | 1.2567 | 1.4495 | +15.3% | 0.656/0.521/0.080 | 1.289/0.082/0.078 |
| 0.30 | 0.6669 | 0.6671 | +0.005 | 26.296 | 26.296 | +0.0% | 1.2810 | 1.4652 | +14.4% | 0.651/0.544/0.086 | 1.291/0.089/0.085 |
| 0.50 | 0.6680 | 0.6681 | +0.005 | 26.898 | 26.898 | +0.0% | 1.3294 | 1.4955 | +12.5% | 0.640/0.589/0.100 | 1.293/0.104/0.099 |
| 0.80 | 0.5339 | 0.6732 | +4.091 | 28.652 | 28.652 | -0.0% | 1.4491 | 1.5720 | +8.5% | 0.614/0.701/0.133 | 1.303/0.138/0.131 |
| 0.90 | 0.4644 | 0.6757 | +6.209 | 29.590 | 29.590 | -0.0% | 1.5020 | 1.6137 | +7.4% | 0.603/0.751/0.148 | 1.307/0.161/0.146 |
| 1.00 | 0.3816 | 0.6760 | +8.649 | 30.753 | 36.367 | +18.3% | 1.5421 | 1.7586 | +14.0% | 0.571/0.807/0.164 | 1.373/0.223/0.162 |
| 1.20 | -0.0491 | 0.6976 | +21.939 | 32.730 | 45.512 | +39.1% | 1.4954 | 1.7974 | +20.2% | 0.521/0.837/0.137 | 1.461/0.201/0.135 |
| 1.50 | -0.6342 | 0.6947 | +39.043 | 28.840 | 38.721 | +34.3% | 1.3481 | 1.6481 | +22.3% | 0.467/0.771/0.109 | 1.371/0.169/0.108 |
| 2.00 | 0.6909 | 0.6801 | -0.317 | 19.075 | 30.672 | +60.8% | 1.2152 | 1.4374 | +18.3% | 0.382/0.751/0.082 | 1.218/0.138/0.081 |
| 3.00 | 0.6013 | 0.6431 | +1.230 | 12.182 | 23.403 | +92.1% | 1.0296 | 1.1733 | +14.0% | 0.251/0.724/0.055 | 1.013/0.107/0.054 |

## Static aerodynamics, α = 2° (configuration [C6-7; 217A3-4,B6-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.6577 | 0.6595 | +0.054 | 27.228 | 26.971 | -0.9% | 1.2711 | 1.4662 | +15.3% | 0.656/0.521/0.080 | 1.303/0.083/0.079 |
| 0.30 | 0.6583 | 0.6601 | +0.054 | 27.509 | 27.253 | -0.9% | 1.2957 | 1.4821 | +14.4% | 0.651/0.544/0.086 | 1.305/0.090/0.086 |
| 0.50 | 0.6595 | 0.6610 | +0.045 | 28.111 | 27.898 | -0.8% | 1.3447 | 1.5126 | +12.5% | 0.640/0.589/0.100 | 1.308/0.105/0.100 |
| 0.80 | 0.5314 | 0.6661 | +3.959 | 29.865 | 29.675 | -0.6% | 1.4657 | 1.5901 | +8.5% | 0.614/0.701/0.133 | 1.318/0.140/0.133 |
| 0.90 | 0.4647 | 0.6688 | +5.998 | 30.804 | 30.615 | -0.6% | 1.5193 | 1.6322 | +7.4% | 0.603/0.751/0.148 | 1.322/0.163/0.147 |
| 1.00 | 0.3847 | 0.6703 | +8.392 | 31.977 | 37.392 | +16.9% | 1.5598 | 1.7788 | +14.0% | 0.571/0.807/0.164 | 1.389/0.226/0.164 |
| 1.20 | -0.0359 | 0.6919 | +21.384 | 34.165 | 46.673 | +36.6% | 1.5126 | 1.8180 | +20.2% | 0.521/0.837/0.137 | 1.478/0.204/0.136 |
| 1.50 | -0.5909 | 0.6875 | +37.558 | 30.764 | 40.071 | +30.3% | 1.3635 | 1.6670 | +22.3% | 0.467/0.771/0.109 | 1.387/0.171/0.109 |
| 2.00 | 0.6796 | 0.6716 | -0.234 | 20.703 | 32.001 | +54.6% | 1.2291 | 1.4539 | +18.3% | 0.382/0.751/0.082 | 1.232/0.140/0.082 |
| 3.00 | 0.5928 | 0.6341 | +1.213 | 13.757 | 24.752 | +79.9% | 1.0415 | 1.1868 | +14.0% | 0.251/0.724/0.055 | 1.024/0.108/0.055 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4772 \| 0.4801 | 0.0950 \| 0.0894 | 0.0858 \| 0.0852 | 0.3163 \| 0.7873 | 0.0010 \| 0.0231 | 0.9753 \| 1.4652 |
| 0.90 | 0.4425 \| 0.4453 | 0.1594 \| 0.1607 | 0.1468 \| 0.1457 | 0.3795 \| 0.8234 | 0.0019 \| 0.0386 | 1.1301 \| 1.6137 |
| 1.00 | 0.4190 \| 0.4216 | 0.1764 \| 0.2235 | 0.1629 \| 0.1617 | 0.3936 \| 0.9080 | 0.0021 \| 0.0439 | 1.1539 \| 1.7586 |
| 1.20 | 0.3824 \| 0.3848 | 0.1974 \| 0.2013 | 0.1358 \| 0.1348 | 0.3855 \| 1.0201 | 0.0025 \| 0.0565 | 1.1036 \| 1.7974 |
| 2.00 | 0.2799 \| 0.2817 | 0.0922 \| 0.1384 | 0.0815 \| 0.0809 | 0.3626 \| 0.8851 | 0.0042 \| 0.0514 | 0.8204 \| 1.4374 |
| 3.00 | 0.1838 \| 0.1849 | 0.0641 \| 0.1068 | 0.0543 \| 0.0539 | 0.3365 \| 0.7767 | 0.0069 \| 0.0510 | 0.6456 \| 1.1733 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 182.044 | 321.931 | +76.8% | 321.931 | +76.8% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 182.044 | 320.885 | +76.3% | 320.885 | +76.3% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 88.672 | 86.946 | -1.9% | 86.946 | -1.9% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 88.672 | 86.587 | -2.4% | 86.587 | -2.4% |
| Powered Pods with Recovery Devices | max Mach | 0.261 | 0.256 | -1.9% | 0.256 | -1.9% |
| Powered Pods with Recovery Devices | time to apogee (s) | 3.346 | 7.845 | +134.4% | 7.845 | +134.4% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 2.868 | 2.841 | -0.9% | 2.841 | -0.9% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.584 | 4.573 | -0.3% | 4.573 | -0.3% |
| Powered Pods with Recovery Devices | flight time (s) | 38.577 | 74.697 | +93.6% | 74.697 | +93.6% |
| Unpowered Pods | apogee (m) | 100.965 | 265.849 | +163.3% | 265.849 | +163.3% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 100.965 | 265.097 | +162.6% | 265.097 | +162.6% |
| Unpowered Pods | max velocity (m/s) | 73.255 | 79.890 | +9.1% | 79.890 | +9.1% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 73.255 | 79.620 | +8.7% | 79.620 | +8.7% |
| Unpowered Pods | max Mach | 0.215 | 0.235 | +9.1% | 0.235 | +9.1% |
| Unpowered Pods | time to apogee (s) | 2.590 | 7.530 | +190.8% | 7.530 | +190.8% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.191 | -1.6% | 15.191 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 3.805 | 3.763 | -1.1% | 3.763 | -1.1% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.560 | 4.573 | +0.3% | 4.573 | +0.3% |
| Unpowered Pods | flight time (s) | 19.096 | 61.698 | +223.1% | 61.698 | +223.1% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 130.994 | 202.200 | +54.4% | 202.200 | +54.4% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 130.994 | 201.731 | +54.0% | 201.731 | +54.0% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.423 | 69.956 | +38.7% | 69.956 | +38.7% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.423 | 69.783 | +38.4% | 69.783 | +38.4% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.206 | +38.8% | 0.206 | +38.8% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.417 | 6.402 | +18.2% | 6.402 | +18.2% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.601 | +20.8% | 21.601 | +20.8% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.883 | 1.968 | -59.7% | 1.968 | -59.7% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.573 | -13.4% | 4.573 | -13.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.744 | 50.375 | +69.4% | 50.375 | +69.4% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.636 | 113.341 | -2.0% | 113.341 | -2.0% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.636 | 113.204 | -2.1% | 113.204 | -2.1% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.688 | 50.808 | -3.6% | 50.808 | -3.6% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.688 | 50.768 | -3.6% | 50.768 | -3.6% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.149 | -3.5% | 0.149 | -3.5% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.697 | 4.689 | -0.2% | 4.689 | -0.2% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.453 | -2.0% | 30.453 | -2.0% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 4.226 | 4.100 | -3.0% | 4.100 | -3.0% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.479 | 34.947 | +680.2% | 34.947 | +680.2% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.161 | 10.050 | -66.7% | 10.050 | -66.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 342.387 | 248.576 | -27.4% | 318.623 | -6.9% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 342.387 | 247.702 | -27.7% | 317.584 | -7.2% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.331 | 87.701 | -5.0% | 86.782 | -6.0% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.331 | 87.329 | -5.4% | 86.422 | -6.4% |
| Powered Pods with Recovery Devices | max Mach | 0.272 | 0.262 | -4.0% | 0.256 | -6.0% |
| Powered Pods with Recovery Devices | time to apogee (s) | 8.100 | 6.923 | -14.5% | 7.851 | -3.1% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.022 | -0.7% | 5.022 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 1.190 | 2.841 | +138.8% | 1.266 | +6.4% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.458 | 4.991 | +11.9% | 4.991 | +11.9% |
| Powered Pods with Recovery Devices | flight time (s) | 81.968 | 54.699 | -33.3% | 75.083 | -8.4% |
| Powered Pods with Recovery Devices | peak AoA in the 2 s after rail exit (deg) | 20.576 | 0.000 | -100.0% | 21.713 | +5.5% |
| Powered Pods with Recovery Devices | landing distance from the pad (m) | 100.142 | 176.254 | +76.0% | 86.910 | -13.2% |
| Unpowered Pods | apogee (m) | 289.449 | 257.771 | -10.9% | 262.732 | -9.2% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 289.449 | 257.033 | -11.2% | 261.985 | -9.5% |
| Unpowered Pods | max velocity (m/s) | 84.356 | 79.736 | -5.5% | 79.722 | -5.5% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 84.356 | 79.464 | -5.8% | 79.452 | -5.8% |
| Unpowered Pods | max Mach | 0.249 | 0.236 | -5.2% | 0.235 | -5.4% |
| Unpowered Pods | time to apogee (s) | 7.879 | 7.405 | -6.0% | 7.536 | -4.4% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.187 | -1.6% | 15.187 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 2.999 | 3.763 | +25.5% | 3.067 | +2.3% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.532 | 4.991 | +10.1% | 4.991 | +10.1% |
| Unpowered Pods | flight time (s) | 69.875 | 59.449 | -14.9% | 62.174 | -11.0% |
| Unpowered Pods | peak AoA in the 2 s after rail exit (deg) | 7.382 | 0.000 | -100.0% | 7.502 | +1.6% |
| Unpowered Pods | landing distance from the pad (m) | 83.806 | 21.321 | -74.6% | 65.338 | -22.0% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 129.615 | 200.147 | +54.4% | 201.357 | +55.4% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 129.615 | 199.680 | +54.1% | 200.888 | +55.0% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.091 | 69.838 | +39.4% | 69.847 | +39.4% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.091 | 69.665 | +39.1% | 69.673 | +39.1% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.206 | +39.3% | 0.206 | +39.1% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.432 | 6.363 | +17.1% | 6.404 | +17.9% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.599 | +20.8% | 21.599 | +20.8% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.164 | 1.968 | -52.7% | 1.376 | -67.0% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.991 | -5.4% | 4.991 | -5.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.797 | 50.012 | +67.8% | 50.280 | +68.7% |
| Sustainer Only [Turn Off Booster] | peak AoA in the 2 s after rail exit (deg) | 6.346 | 0.000 | -100.0% | 5.290 | -16.6% |
| Sustainer Only [Turn Off Booster] | landing distance from the pad (m) | 29.897 | 58.672 | +96.2% | 74.467 | +149.1% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.274 | 112.963 | -2.0% | 113.034 | -1.9% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.274 | 112.826 | -2.1% | 112.897 | -2.1% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.581 | 50.753 | -3.5% | 50.730 | -3.5% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.581 | 50.714 | -3.6% | 50.690 | -3.6% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.4% | 0.149 | -3.5% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.669 | 4.679 | +0.2% | 4.689 | +0.4% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.451 | -2.0% | 30.451 | -2.0% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 3.780 | 4.100 | +8.5% | 3.726 | -1.4% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.571 | 34.913 | +663.7% | 34.690 | +658.9% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.104 | 10.032 | -66.7% | 10.487 | -65.2% |
| BoosterOnly [Turn off Sustainer] | peak AoA in the 2 s after rail exit (deg) | 3.664 | 0.000 | -100.0% | 3.758 | +2.6% |
| BoosterOnly [Turn off Sustainer] | landing distance from the pad (m) | 47.558 | 3.604 | -92.4% | 11.175 | -76.5% |

# pods_winglets

OpenRocket 23.09 — 1 stage(s); import warnings: 8.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Elastic braided cord (flat 3.2 mm, 1/8 in)" (0.00106 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Pod tail: a flipped nose cone (tail cone) is imported as a conical transition to a point
- import: material "Balsa, bulk, 7lb/ft3" (112 kg/m³) is not in the model's table: using Balsa (170) and scaling the part masses to match
- import: material "Fiber, bulk" (657 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [A8-3] | 0.073 | 0.072 | -0.9% | 0.2506 | 0.2494 | -0.034 | 0.069 | 0.068 | 0.2415 | 0.2402 |
| [B6-4] | 0.077 | 0.076 | -0.8% | 0.2597 | 0.2587 | -0.030 | 0.071 | 0.071 | 0.2477 | 0.2465 |
| [C6-5] | 0.082 | 0.081 | -0.8% | 0.2688 | 0.2680 | -0.026 | 0.071 | 0.070 | 0.2470 | 0.2457 |
| [C12-6] | 0.082 | 0.082 | -0.8% | 0.2687 | 0.2678 | -0.026 | 0.072 | 0.071 | 0.2485 | 0.2473 |
| [D16-6] | 0.084 | 0.084 | -0.7% | 0.2720 | 0.2711 | -0.025 | 0.072 | 0.071 | 0.2483 | 0.2471 |

## Static aerodynamics, α = 0° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3421 | 0.3425 | +0.011 | 22.835 | 22.853 | +0.1% | 0.7965 | 0.8946 | +12.3% | 0.430/0.245/0.121 | 0.733/0.040/0.121 |
| 0.30 | 0.3424 | 0.3427 | +0.011 | 23.070 | 23.087 | +0.1% | 0.8183 | 0.9057 | +10.7% | 0.427/0.260/0.132 | 0.730/0.044/0.132 |
| 0.50 | 0.3430 | 0.3433 | +0.011 | 23.572 | 23.587 | +0.1% | 0.8652 | 0.9291 | +7.4% | 0.420/0.293/0.152 | 0.726/0.051/0.152 |
| 0.80 | 0.3478 | 0.3483 | +0.015 | 25.022 | 25.032 | +0.0% | 1.0045 | 0.9867 | -1.8% | 0.403/0.398/0.203 | 0.716/0.068/0.203 |
| 0.90 | 0.3504 | 0.3509 | +0.017 | 25.789 | 25.794 | +0.0% | 1.1024 | 1.0348 | -6.1% | 0.396/0.481/0.225 | 0.712/0.098/0.225 |
| 1.00 | 0.3529 | 0.3621 | +0.273 | 26.637 | 25.121 | -5.7% | 1.1109 | 1.1924 | +7.3% | 0.375/0.486/0.250 | 0.736/0.206/0.250 |
| 1.20 | 0.3558 | 0.3606 | +0.143 | 26.533 | 19.955 | -24.8% | 1.0861 | 1.1735 | +8.0% | 0.342/0.536/0.208 | 0.759/0.206/0.208 |
| 1.50 | 0.3502 | 0.3530 | +0.084 | 20.028 | 18.489 | -7.7% | 0.9510 | 1.0476 | +10.2% | 0.306/0.478/0.167 | 0.696/0.185/0.167 |
| 2.00 | 0.3360 | 0.3611 | +0.746 | 13.637 | 19.813 | +45.3% | 0.8443 | 0.8949 | +6.0% | 0.250/0.469/0.125 | 0.602/0.168/0.125 |
| 3.00 | 0.3123 | 0.3528 | +1.203 | 9.126 | 19.597 | +114.7% | 0.7028 | 0.7073 | +0.6% | 0.164/0.455/0.083 | 0.475/0.149/0.083 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3398 | 0.3408 | +0.029 | 23.487 | 23.321 | -0.7% | 0.8056 | 0.9049 | +12.3% | 0.430/0.245/0.121 | 0.741/0.041/0.123 |
| 0.30 | 0.3401 | 0.3411 | +0.029 | 23.722 | 23.555 | -0.7% | 0.8277 | 0.9161 | +10.7% | 0.427/0.260/0.132 | 0.739/0.044/0.133 |
| 0.50 | 0.3407 | 0.3416 | +0.026 | 24.224 | 24.076 | -0.6% | 0.8752 | 0.9398 | +7.4% | 0.420/0.293/0.152 | 0.734/0.051/0.154 |
| 0.80 | 0.3456 | 0.3466 | +0.029 | 25.674 | 25.532 | -0.6% | 1.0161 | 0.9981 | -1.8% | 0.403/0.398/0.203 | 0.724/0.069/0.206 |
| 0.90 | 0.3481 | 0.3492 | +0.031 | 26.441 | 26.296 | -0.5% | 1.1150 | 1.0466 | -6.1% | 0.396/0.481/0.225 | 0.720/0.099/0.228 |
| 1.00 | 0.3507 | 0.3601 | +0.278 | 27.296 | 25.623 | -6.1% | 1.1236 | 1.2060 | +7.3% | 0.375/0.486/0.250 | 0.745/0.208/0.253 |
| 1.20 | 0.3537 | 0.3577 | +0.118 | 27.330 | 20.555 | -24.8% | 1.0986 | 1.1870 | +8.0% | 0.342/0.536/0.208 | 0.768/0.208/0.211 |
| 1.50 | 0.3481 | 0.3496 | +0.044 | 21.145 | 19.211 | -9.1% | 0.9619 | 1.0596 | +10.2% | 0.306/0.478/0.167 | 0.704/0.187/0.169 |
| 2.00 | 0.3335 | 0.3576 | +0.716 | 14.561 | 20.531 | +41.0% | 0.8540 | 0.9052 | +6.0% | 0.250/0.469/0.125 | 0.608/0.170/0.126 |
| 3.00 | 0.3107 | 0.3497 | +1.157 | 10.015 | 20.333 | +103.0% | 0.7108 | 0.7154 | +0.6% | 0.164/0.455/0.083 | 0.480/0.151/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.2744 \| 0.2955 | 0.0236 \| 0.0439 | 0.1317 \| 0.1317 | 0.2433 \| 0.4225 | 0.0107 \| 0.0121 | 0.6836 \| 0.9057 |
| 0.90 | 0.2545 \| 0.2740 | 0.0392 \| 0.0979 | 0.2253 \| 0.2253 | 0.3496 \| 0.4246 | 0.0110 \| 0.0130 | 0.8796 \| 1.0348 |
| 1.00 | 0.2409 \| 0.2594 | 0.0433 \| 0.2059 | 0.2500 \| 0.2500 | 0.3483 \| 0.4638 | 0.0112 \| 0.0133 | 0.8937 \| 1.1924 |
| 1.20 | 0.2199 \| 0.2368 | 0.0792 \| 0.2058 | 0.2083 \| 0.2083 | 0.3469 \| 0.5091 | 0.0154 \| 0.0136 | 0.8697 \| 1.1735 |
| 2.00 | 0.1610 \| 0.1733 | 0.0213 \| 0.1684 | 0.1250 \| 0.1250 | 0.3376 \| 0.4141 | 0.0081 \| 0.0141 | 0.6530 \| 0.8949 |
| 3.00 | 0.1057 \| 0.1138 | 0.0142 \| 0.1491 | 0.0833 \| 0.0833 | 0.3197 \| 0.3467 | 0.0064 \| 0.0143 | 0.5293 \| 0.7073 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 32.217 | 31.976 | -0.7% | 31.976 | -0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 32.217 | 31.963 | -0.8% | 31.963 | -0.8% |
| Simulation 1 | max velocity (m/s) | 24.886 | 25.050 | +0.7% | 25.050 | +0.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.886 | 25.043 | +0.6% | 25.043 | +0.6% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +0.7% | 0.074 | +0.7% |
| Simulation 1 | time to apogee (s) | 2.814 | 2.777 | -1.3% | 2.777 | -1.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.201 | +0.8% | 15.201 | +0.8% |
| Simulation 1 | stability off rail (cal) | 2.884 | 2.922 | +1.3% | 2.922 | +1.3% |
| Simulation 1 | ground-hit velocity (m/s) | 4.286 | 4.291 | +0.1% | 4.291 | +0.1% |
| Simulation 1 | flight time (s) | 10.252 | 9.925 | -3.2% | 9.925 | -3.2% |
| Simulation 2 | apogee (m) | 90.589 | 87.590 | -3.3% | 87.590 | -3.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 90.589 | 87.490 | -3.4% | 87.490 | -3.4% |
| Simulation 2 | max velocity (m/s) | 45.701 | 45.693 | -0.0% | 45.693 | -0.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.701 | 45.651 | -0.1% | 45.651 | -0.1% |
| Simulation 2 | max Mach | 0.134 | 0.134 | +0.0% | 0.134 | +0.0% |
| Simulation 2 | time to apogee (s) | 4.329 | 4.229 | -2.3% | 4.229 | -2.3% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.089 | +0.5% | 17.089 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.570 | 2.604 | +1.3% | 2.604 | +1.3% |
| Simulation 2 | ground-hit velocity (m/s) | 4.369 | 4.371 | +0.0% | 4.371 | +0.0% |
| Simulation 2 | flight time (s) | 24.981 | 24.064 | -3.7% | 24.064 | -3.7% |
| Simulation 3 | apogee (m) | 199.750 | 189.842 | -5.0% | 189.842 | -5.0% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 199.750 | 189.421 | -5.2% | 189.421 | -5.2% |
| Simulation 3 | max velocity (m/s) | 72.072 | 70.620 | -2.0% | 70.620 | -2.0% |
| Simulation 3 | max velocity (m/s), BS without the credit | 72.072 | 70.437 | -2.3% | 70.437 | -2.3% |
| Simulation 3 | max Mach | 0.212 | 0.208 | -2.0% | 0.208 | -2.0% |
| Simulation 3 | time to apogee (s) | 6.212 | 6.006 | -3.3% | 6.006 | -3.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.535 | +0.6% | 17.535 | +0.6% |
| Simulation 3 | stability off rail (cal) | 2.286 | 2.318 | +1.4% | 2.318 | +1.4% |
| Simulation 3 | ground-hit velocity (m/s) | 4.334 | 4.361 | +0.6% | 4.361 | +0.6% |
| Simulation 3 | flight time (s) | 51.413 | 48.961 | -4.8% | 48.961 | -4.8% |
| Simulation 4 | apogee (m) | 207.521 | 195.295 | -5.9% | 195.295 | -5.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 207.521 | 194.983 | -6.0% | 194.983 | -6.0% |
| Simulation 4 | max velocity (m/s) | 102.743 | 102.133 | -0.6% | 102.133 | -0.6% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.743 | 101.993 | -0.7% | 101.993 | -0.7% |
| Simulation 4 | max Mach | 0.302 | 0.300 | -0.6% | 0.300 | -0.6% |
| Simulation 4 | time to apogee (s) | 5.757 | 5.510 | -4.3% | 5.510 | -4.3% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.051 | +0.7% | 17.051 | +0.7% |
| Simulation 4 | stability off rail (cal) | 2.276 | 2.302 | +1.1% | 2.302 | +1.1% |
| Simulation 4 | ground-hit velocity (m/s) | 4.419 | 4.392 | -0.6% | 4.392 | -0.6% |
| Simulation 4 | flight time (s) | 51.902 | 48.502 | -6.6% | 48.502 | -6.6% |
| Simulation 5 | apogee (m) | 245.732 | 230.452 | -6.2% | 230.452 | -6.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 245.732 | 230.053 | -6.4% | 230.053 | -6.4% |
| Simulation 5 | max velocity (m/s) | 127.060 | 126.118 | -0.7% | 126.118 | -0.7% |
| Simulation 5 | max velocity (m/s), BS without the credit | 127.060 | 125.912 | -0.9% | 125.912 | -0.9% |
| Simulation 5 | max Mach | 0.373 | 0.371 | -0.7% | 0.371 | -0.7% |
| Simulation 5 | time to apogee (s) | 5.972 | 5.705 | -4.5% | 5.705 | -4.5% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.624 | +0.9% | 19.624 | +0.9% |
| Simulation 5 | stability off rail (cal) | 2.177 | 2.206 | +1.3% | 2.206 | +1.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.365 | 4.389 | +0.5% | 4.389 | +0.5% |
| Simulation 5 | flight time (s) | 60.950 | 57.149 | -6.2% | 57.149 | -6.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 31.793 | 31.580 | -0.7% | 31.671 | -0.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 31.793 | 31.567 | -0.7% | 31.658 | -0.4% |
| Simulation 1 | max velocity (m/s) | 24.704 | 24.960 | +1.0% | 24.904 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.704 | 24.954 | +1.0% | 24.897 | +0.8% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.2% | 0.074 | +0.8% |
| Simulation 1 | time to apogee (s) | 2.804 | 2.758 | -1.6% | 2.779 | -0.9% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.197 | +0.8% | 15.197 | +0.8% |
| Simulation 1 | stability off rail (cal) | 2.627 | 2.922 | +11.2% | 2.730 | +3.9% |
| Simulation 1 | ground-hit velocity (m/s) | 4.295 | 4.838 | +12.6% | 4.838 | +12.6% |
| Simulation 1 | flight time (s) | 10.242 | 9.836 | -4.0% | 10.020 | -2.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 8.299 | 0.000 | -100.0% | 8.367 | +0.8% |
| Simulation 1 | landing distance from the pad (m) | 12.423 | 8.444 | -32.0% | 12.014 | -3.3% |
| Simulation 2 | apogee (m) | 89.595 | 86.238 | -3.7% | 86.819 | -3.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 89.595 | 86.140 | -3.9% | 86.720 | -3.2% |
| Simulation 2 | max velocity (m/s) | 45.562 | 45.561 | -0.0% | 45.532 | -0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.562 | 45.518 | -0.1% | 45.490 | -0.2% |
| Simulation 2 | max Mach | 0.135 | 0.135 | +0.2% | 0.134 | -0.1% |
| Simulation 2 | time to apogee (s) | 4.320 | 4.190 | -3.0% | 4.233 | -2.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.087 | +0.5% | 17.087 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.340 | 2.604 | +11.3% | 2.430 | +3.8% |
| Simulation 2 | ground-hit velocity (m/s) | 4.365 | 4.909 | +12.5% | 4.909 | +12.5% |
| Simulation 2 | flight time (s) | 24.870 | 23.771 | -4.4% | 24.042 | -3.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.362 | 0.000 | -100.0% | 7.453 | +1.2% |
| Simulation 2 | landing distance from the pad (m) | 35.132 | 26.547 | -24.4% | 33.894 | -3.5% |
| Simulation 3 | apogee (m) | 197.087 | 186.065 | -5.6% | 187.645 | -4.8% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 197.087 | 185.649 | -5.8% | 187.227 | -5.0% |
| Simulation 3 | max velocity (m/s) | 71.863 | 70.418 | -2.0% | 70.419 | -2.0% |
| Simulation 3 | max velocity (m/s), BS without the credit | 71.863 | 70.234 | -2.3% | 70.236 | -2.3% |
| Simulation 3 | max Mach | 0.212 | 0.208 | -1.9% | 0.208 | -2.0% |
| Simulation 3 | time to apogee (s) | 6.207 | 5.936 | -4.4% | 6.003 | -3.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.533 | +0.6% | 17.533 | +0.6% |
| Simulation 3 | stability off rail (cal) | 2.060 | 2.318 | +12.5% | 2.149 | +4.3% |
| Simulation 3 | ground-hit velocity (m/s) | 4.356 | 4.900 | +12.5% | 4.900 | +12.5% |
| Simulation 3 | flight time (s) | 50.904 | 48.034 | -5.6% | 48.554 | -4.6% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 7.265 | 0.000 | -100.0% | 7.265 | +0.0% |
| Simulation 3 | landing distance from the pad (m) | 70.129 | 54.372 | -22.5% | 68.208 | -2.7% |
| Simulation 4 | apogee (m) | 206.108 | 192.299 | -6.7% | 194.041 | -5.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 206.108 | 191.990 | -6.8% | 193.729 | -6.0% |
| Simulation 4 | max velocity (m/s) | 102.605 | 101.964 | -0.6% | 101.976 | -0.6% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.605 | 101.823 | -0.8% | 101.835 | -0.7% |
| Simulation 4 | max Mach | 0.302 | 0.301 | -0.5% | 0.300 | -0.6% |
| Simulation 4 | time to apogee (s) | 5.729 | 5.457 | -4.7% | 5.514 | -3.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.049 | +0.7% | 17.049 | +0.7% |
| Simulation 4 | stability off rail (cal) | 2.054 | 2.302 | +12.1% | 2.128 | +3.6% |
| Simulation 4 | ground-hit velocity (m/s) | 4.486 | 4.928 | +9.9% | 4.928 | +9.9% |
| Simulation 4 | flight time (s) | 51.706 | 47.681 | -7.8% | 48.476 | -6.2% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 7.147 | 0.000 | -100.0% | 7.469 | +4.5% |
| Simulation 4 | landing distance from the pad (m) | 81.478 | 57.343 | -29.6% | 77.026 | -5.5% |
| Simulation 5 | apogee (m) | 244.461 | 227.925 | -6.8% | 229.367 | -6.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 244.461 | 227.529 | -6.9% | 228.969 | -6.3% |
| Simulation 5 | max velocity (m/s) | 126.937 | 125.961 | -0.8% | 125.977 | -0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.937 | 125.754 | -0.9% | 125.771 | -0.9% |
| Simulation 5 | max Mach | 0.374 | 0.371 | -0.7% | 0.371 | -0.7% |
| Simulation 5 | time to apogee (s) | 5.955 | 5.665 | -4.9% | 5.710 | -4.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.622 | +0.8% | 19.622 | +0.8% |
| Simulation 5 | stability off rail (cal) | 1.975 | 2.206 | +11.7% | 2.052 | +3.9% |
| Simulation 5 | ground-hit velocity (m/s) | 4.507 | 4.925 | +9.3% | 4.925 | +9.3% |
| Simulation 5 | flight time (s) | 60.821 | 56.512 | -7.1% | 57.138 | -6.1% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.450 | 0.000 | -100.0% | 6.499 | +0.7% |
| Simulation 5 | landing distance from the pad (m) | 102.557 | 80.020 | -22.0% | 98.182 | -4.3% |

# simple_conical_nose

OpenRocket 23.09 — 1 stage(s); import warnings: 0.


## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [A8-3] | 0.062 | 0.062 | -0.3% | 0.2568 | 0.2564 | -0.014 | 0.058 | 0.058 | 0.2502 | 0.2498 |
| [B4-4] | 0.064 | 0.064 | -0.3% | 0.2614 | 0.2611 | -0.013 | 0.058 | 0.058 | 0.2499 | 0.2495 |
| [C6-3] | 0.069 | 0.068 | -0.3% | 0.2682 | 0.2679 | -0.011 | 0.058 | 0.058 | 0.2486 | 0.2482 |
| [C6-5] | 0.069 | 0.068 | -0.3% | 0.2682 | 0.2679 | -0.011 | 0.058 | 0.058 | 0.2486 | 0.2482 |
| [C6-7] | 0.069 | 0.068 | -0.3% | 0.2682 | 0.2679 | -0.011 | 0.058 | 0.058 | 0.2486 | 0.2482 |

## Static aerodynamics, α = 0° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3228 | 0.3228 | +0.000 | 11.886 | 11.886 | -0.0% | 0.6137 | 0.6840 | +11.5% | 0.418/0.074/0.121 | 0.550/0.013/0.121 |
| 0.30 | 0.3231 | 0.3232 | +0.000 | 11.970 | 11.970 | -0.0% | 0.6302 | 0.6946 | +10.2% | 0.415/0.084/0.132 | 0.550/0.013/0.132 |
| 0.50 | 0.3239 | 0.3239 | +0.000 | 12.147 | 12.147 | -0.0% | 0.6681 | 0.7183 | +7.5% | 0.408/0.108/0.152 | 0.553/0.013/0.152 |
| 0.80 | 0.3276 | 0.3276 | +0.000 | 12.636 | 12.636 | -0.0% | 0.8091 | 0.7846 | -3.0% | 0.392/0.214/0.203 | 0.569/0.013/0.203 |
| 0.90 | 0.3295 | 0.3295 | +0.000 | 12.880 | 12.880 | -0.0% | 0.9535 | 0.8293 | -13.0% | 0.385/0.344/0.225 | 0.581/0.023/0.225 |
| 1.00 | 0.3316 | 0.3254 | -0.248 | 13.186 | 15.067 | +14.3% | 1.0068 | 0.9291 | -7.7% | 0.364/0.393/0.250 | 0.607/0.072/0.250 |
| 1.20 | 0.3357 | 0.3387 | +0.123 | 13.875 | 18.922 | +36.4% | 0.9823 | 1.0028 | +2.1% | 0.332/0.442/0.208 | 0.709/0.086/0.208 |
| 1.50 | 0.3335 | 0.3451 | +0.465 | 12.781 | 18.487 | +44.6% | 0.8490 | 0.8754 | +3.1% | 0.298/0.384/0.167 | 0.638/0.071/0.167 |
| 2.00 | 0.3136 | 0.3364 | +0.914 | 8.959 | 15.064 | +68.1% | 0.7412 | 0.7677 | +3.6% | 0.243/0.373/0.125 | 0.582/0.060/0.125 |
| 3.00 | 0.2839 | 0.3053 | +0.856 | 6.262 | 12.104 | +93.3% | 0.6067 | 0.6219 | +2.5% | 0.160/0.364/0.083 | 0.488/0.050/0.083 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3174 | 0.3187 | +0.053 | 12.570 | 12.396 | -1.4% | 0.6208 | 0.6919 | +11.5% | 0.418/0.074/0.121 | 0.556/0.013/0.123 |
| 0.30 | 0.3178 | 0.3191 | +0.052 | 12.654 | 12.480 | -1.4% | 0.6375 | 0.7026 | +10.2% | 0.415/0.084/0.132 | 0.557/0.013/0.133 |
| 0.50 | 0.3186 | 0.3199 | +0.052 | 12.831 | 12.657 | -1.4% | 0.6758 | 0.7266 | +7.5% | 0.408/0.108/0.152 | 0.560/0.013/0.154 |
| 0.80 | 0.3223 | 0.3234 | +0.043 | 13.320 | 13.176 | -1.1% | 0.8183 | 0.7936 | -3.0% | 0.392/0.214/0.203 | 0.575/0.013/0.206 |
| 0.90 | 0.3242 | 0.3252 | +0.042 | 13.564 | 13.423 | -1.0% | 0.9645 | 0.8388 | -13.0% | 0.385/0.344/0.225 | 0.588/0.023/0.228 |
| 1.00 | 0.3263 | 0.3218 | -0.178 | 13.875 | 15.612 | +12.5% | 1.0184 | 0.9398 | -7.7% | 0.364/0.393/0.250 | 0.614/0.073/0.253 |
| 1.20 | 0.3307 | 0.3350 | +0.171 | 14.646 | 19.562 | +33.6% | 0.9936 | 1.0143 | +2.1% | 0.332/0.442/0.208 | 0.717/0.087/0.211 |
| 1.50 | 0.3290 | 0.3405 | +0.459 | 13.743 | 19.246 | +40.0% | 0.8587 | 0.8855 | +3.1% | 0.298/0.384/0.167 | 0.645/0.072/0.169 |
| 2.00 | 0.3085 | 0.3312 | +0.908 | 9.805 | 15.814 | +61.3% | 0.7497 | 0.7765 | +3.6% | 0.243/0.373/0.125 | 0.589/0.061/0.126 |
| 3.00 | 0.2801 | 0.3007 | +0.823 | 7.087 | 12.861 | +81.5% | 0.6136 | 0.6290 | +2.5% | 0.160/0.364/0.083 | 0.494/0.051/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3065 \| 0.3151 | 0.0123 \| 0.0126 | 0.1317 \| 0.1317 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5363 \| 0.6946 |
| 0.90 | 0.2843 \| 0.2922 | 0.0433 \| 0.0227 | 0.2253 \| 0.2253 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.7167 \| 0.8293 |
| 1.00 | 0.2691 \| 0.2767 | 0.1240 \| 0.0720 | 0.2500 \| 0.2500 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.7960 \| 0.9291 |
| 1.20 | 0.2457 \| 0.2525 | 0.1524 \| 0.0859 | 0.2083 \| 0.2083 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.7683 \| 1.0028 |
| 2.00 | 0.1798 \| 0.1849 | 0.0681 \| 0.0604 | 0.1250 \| 0.1250 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.5276 \| 0.7677 |
| 3.00 | 0.1181 \| 0.1214 | 0.0542 \| 0.0502 | 0.0833 \| 0.0833 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.4036 \| 0.6219 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 55.273 | 54.652 | -1.1% | 54.652 | -1.1% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 55.273 | 54.587 | -1.2% | 54.587 | -1.2% |
| Simulation 1 | max velocity (m/s) | 30.819 | 30.933 | +0.4% | 30.933 | +0.4% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.819 | 30.911 | +0.3% | 30.911 | +0.3% |
| Simulation 1 | max Mach | 0.091 | 0.091 | +0.4% | 0.091 | +0.4% |
| Simulation 1 | time to apogee (s) | 3.569 | 3.560 | -0.3% | 3.560 | -0.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.743 | +0.4% | 15.743 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.769 | 2.773 | +0.1% | 2.773 | +0.1% |
| Simulation 1 | ground-hit velocity (m/s) | 4.056 | 4.045 | -0.3% | 4.045 | -0.3% |
| Simulation 1 | flight time (s) | 17.426 | 16.553 | -5.0% | 16.553 | -5.0% |
| Simulation 2 | apogee (m) | 143.814 | 140.129 | -2.6% | 140.129 | -2.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 143.814 | 139.819 | -2.8% | 139.819 | -2.8% |
| Simulation 2 | max velocity (m/s) | 55.671 | 55.643 | -0.1% | 55.643 | -0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.671 | 55.544 | -0.2% | 55.544 | -0.2% |
| Simulation 2 | max Mach | 0.164 | 0.164 | -0.0% | 0.164 | -0.0% |
| Simulation 2 | time to apogee (s) | 5.331 | 5.387 | +1.1% | 5.387 | +1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.119 | +0.7% | 18.119 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.588 | 2.593 | +0.2% | 2.593 | +0.2% |
| Simulation 2 | ground-hit velocity (m/s) | 4.134 | 4.040 | -2.3% | 4.040 | -2.3% |
| Simulation 2 | flight time (s) | 40.891 | 40.234 | -1.6% | 40.234 | -1.6% |
| Simulation 3 - too short delay | apogee (m) | 288.033 | 283.343 | -1.6% | 283.343 | -1.6% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 288.033 | 282.329 | -2.0% | 282.329 | -2.0% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.510 | 97.563 | -1.0% | 97.563 | -1.0% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.510 | 97.109 | -1.4% | 97.109 | -1.4% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.287 | -0.9% | 0.287 | -0.9% |
| Simulation 3 - too short delay | time to apogee (s) | 5.492 | 5.585 | +1.7% | 5.585 | +1.7% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.804 | +0.2% | 17.804 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.292 | 2.295 | +0.1% | 2.295 | +0.1% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.063 | 4.019 | -1.1% | 4.019 | -1.1% |
| Simulation 3 - too short delay | flight time (s) | 76.460 | 75.899 | -0.7% | 75.899 | -0.7% |
| Simulation 4 | apogee (m) | 327.388 | 315.354 | -3.7% | 315.354 | -3.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 327.388 | 314.087 | -4.1% | 314.087 | -4.1% |
| Simulation 4 | max velocity (m/s) | 98.510 | 97.563 | -1.0% | 97.563 | -1.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.510 | 97.109 | -1.4% | 97.109 | -1.4% |
| Simulation 4 | max Mach | 0.290 | 0.287 | -0.9% | 0.287 | -0.9% |
| Simulation 4 | time to apogee (s) | 7.336 | 7.456 | +1.6% | 7.456 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.804 | +0.2% | 17.804 | +0.2% |
| Simulation 4 | stability off rail (cal) | 2.292 | 2.295 | +0.1% | 2.295 | +0.1% |
| Simulation 4 | ground-hit velocity (m/s) | 4.018 | 4.019 | +0.0% | 4.019 | +0.0% |
| Simulation 4 | flight time (s) | 87.990 | 85.622 | -2.7% | 85.622 | -2.7% |
| Simulation 5 | apogee (m) | 330.640 | 316.087 | -4.4% | 316.087 | -4.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 330.640 | 314.772 | -4.8% | 314.772 | -4.8% |
| Simulation 5 | max velocity (m/s) | 98.510 | 97.563 | -1.0% | 97.563 | -1.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.510 | 97.109 | -1.4% | 97.109 | -1.4% |
| Simulation 5 | max Mach | 0.290 | 0.287 | -0.9% | 0.287 | -0.9% |
| Simulation 5 | time to apogee (s) | 7.860 | 7.632 | -2.9% | 7.632 | -2.9% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.804 | +0.2% | 17.804 | +0.2% |
| Simulation 5 | stability off rail (cal) | 2.292 | 2.295 | +0.1% | 2.295 | +0.1% |
| Simulation 5 | ground-hit velocity (m/s) | 3.986 | 4.019 | +0.8% | 4.019 | +0.8% |
| Simulation 5 | flight time (s) | 88.655 | 84.545 | -4.6% | 84.545 | -4.6% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 54.723 | 54.014 | -1.3% | 54.288 | -0.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 54.723 | 53.949 | -1.4% | 54.222 | -0.9% |
| Simulation 1 | max velocity (m/s) | 30.794 | 30.853 | +0.2% | 30.836 | +0.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.794 | 30.830 | +0.1% | 30.812 | +0.1% |
| Simulation 1 | max Mach | 0.091 | 0.091 | +0.4% | 0.091 | +0.1% |
| Simulation 1 | time to apogee (s) | 3.593 | 3.538 | -1.5% | 3.558 | -1.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.742 | +0.4% | 15.742 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.140 | 2.773 | +29.6% | 2.247 | +5.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.002 | 4.512 | +12.8% | 4.512 | +12.8% |
| Simulation 1 | flight time (s) | 17.311 | 17.027 | -1.6% | 16.991 | -1.8% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.023 | 0.000 | -100.0% | 7.241 | +3.1% |
| Simulation 1 | landing distance from the pad (m) | 22.134 | 16.303 | -26.3% | 20.958 | -5.3% |
| Simulation 2 | apogee (m) | 142.582 | 138.413 | -2.9% | 139.230 | -2.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 142.582 | 138.107 | -3.1% | 138.921 | -2.6% |
| Simulation 2 | max velocity (m/s) | 55.679 | 55.549 | -0.2% | 55.534 | -0.3% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.679 | 55.450 | -0.4% | 55.435 | -0.4% |
| Simulation 2 | max Mach | 0.164 | 0.164 | -0.1% | 0.164 | -0.2% |
| Simulation 2 | time to apogee (s) | 5.306 | 5.337 | +0.6% | 5.366 | +1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.118 | +0.7% | 18.118 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.020 | 2.593 | +28.4% | 2.126 | +5.3% |
| Simulation 2 | ground-hit velocity (m/s) | 4.043 | 4.508 | +11.5% | 4.508 | +11.5% |
| Simulation 2 | flight time (s) | 40.596 | 39.826 | -1.9% | 40.040 | -1.4% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.318 | 0.000 | -100.0% | 6.299 | -0.3% |
| Simulation 2 | landing distance from the pad (m) | 57.351 | 47.307 | -17.5% | 56.461 | -1.6% |
| Simulation 3 - too short delay | apogee (m) | 286.380 | 280.119 | -2.2% | 281.901 | -1.6% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 286.380 | 279.110 | -2.5% | 280.889 | -1.9% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.521 | 97.439 | -1.1% | 97.443 | -1.1% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.521 | 96.984 | -1.6% | 96.988 | -1.6% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.287 | -1.0% | 0.287 | -1.1% |
| Simulation 3 - too short delay | time to apogee (s) | 5.457 | 5.564 | +2.0% | 5.576 | +2.2% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.803 | +0.2% | 17.803 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.729 | 2.295 | +32.7% | 1.821 | +5.3% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 3.974 | 4.489 | +13.0% | 4.489 | +13.0% |
| Simulation 3 - too short delay | flight time (s) | 76.095 | 75.094 | -1.3% | 75.540 | -0.7% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.410 | +1.2% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 118.543 | 101.235 | -14.6% | 118.471 | -0.1% |
| Simulation 4 | apogee (m) | 324.986 | 310.515 | -4.5% | 313.205 | -3.6% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 324.986 | 309.256 | -4.8% | 311.942 | -4.0% |
| Simulation 4 | max velocity (m/s) | 98.604 | 97.439 | -1.2% | 97.443 | -1.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.604 | 96.984 | -1.6% | 96.988 | -1.6% |
| Simulation 4 | max Mach | 0.291 | 0.287 | -1.1% | 0.287 | -1.2% |
| Simulation 4 | time to apogee (s) | 7.312 | 7.335 | +0.3% | 7.391 | +1.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.803 | +0.2% | 17.803 | +0.2% |
| Simulation 4 | stability off rail (cal) | 1.729 | 2.295 | +32.7% | 1.821 | +5.3% |
| Simulation 4 | ground-hit velocity (m/s) | 4.123 | 4.489 | +8.9% | 4.489 | +8.9% |
| Simulation 4 | flight time (s) | 87.382 | 84.346 | -3.5% | 85.052 | -2.7% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.410 | +1.2% |
| Simulation 4 | landing distance from the pad (m) | 129.712 | 103.783 | -20.0% | 126.718 | -2.3% |
| Simulation 5 | apogee (m) | 328.176 | 311.354 | -5.1% | 314.089 | -4.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 328.176 | 310.052 | -5.5% | 312.778 | -4.7% |
| Simulation 5 | max velocity (m/s) | 98.605 | 97.439 | -1.2% | 97.443 | -1.2% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.605 | 96.984 | -1.6% | 96.988 | -1.6% |
| Simulation 5 | max Mach | 0.291 | 0.287 | -1.1% | 0.287 | -1.2% |
| Simulation 5 | time to apogee (s) | 7.864 | 7.564 | -3.8% | 7.626 | -3.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.803 | +0.2% | 17.803 | +0.2% |
| Simulation 5 | stability off rail (cal) | 1.729 | 2.295 | +32.7% | 1.821 | +5.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.065 | 4.489 | +10.4% | 4.489 | +10.4% |
| Simulation 5 | flight time (s) | 88.235 | 83.214 | -5.7% | 84.219 | -4.6% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.410 | +1.2% |
| Simulation 5 | landing distance from the pad (m) | 122.639 | 89.584 | -27.0% | 118.573 | -3.3% |

# simple_model_rocket

OpenRocket 23.09 — 1 stage(s); import warnings: 0.


## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [A8-3] | 0.065 | 0.064 | -0.3% | 0.2480 | 0.2476 | -0.014 | 0.061 | 0.061 | 0.2412 | 0.2409 |
| [B4-4] | 0.067 | 0.067 | -0.3% | 0.2527 | 0.2524 | -0.013 | 0.061 | 0.061 | 0.2409 | 0.2405 |
| [C6-3] | 0.071 | 0.071 | -0.2% | 0.2598 | 0.2595 | -0.011 | 0.060 | 0.060 | 0.2396 | 0.2392 |
| [C6-5] | 0.071 | 0.071 | -0.2% | 0.2598 | 0.2595 | -0.011 | 0.060 | 0.060 | 0.2396 | 0.2392 |
| [C6-7] | 0.071 | 0.071 | -0.2% | 0.2598 | 0.2595 | -0.011 | 0.060 | 0.060 | 0.2396 | 0.2392 |

## Static aerodynamics, α = 0° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3194 | 0.3194 | +0.000 | 11.886 | 11.886 | -0.0% | 0.6176 | 0.6867 | +11.2% | 0.433/0.063/0.121 | 0.565/0.000/0.121 |
| 0.30 | 0.3198 | 0.3198 | +0.000 | 11.970 | 11.970 | -0.0% | 0.6339 | 0.6972 | +10.0% | 0.430/0.073/0.132 | 0.565/0.000/0.132 |
| 0.50 | 0.3206 | 0.3206 | +0.000 | 12.147 | 12.147 | -0.0% | 0.6716 | 0.7207 | +7.3% | 0.423/0.096/0.152 | 0.568/0.000/0.152 |
| 0.80 | 0.3244 | 0.3244 | +0.000 | 12.636 | 12.636 | -0.0% | 0.8046 | 0.7863 | -2.3% | 0.406/0.196/0.203 | 0.583/0.000/0.203 |
| 0.90 | 0.3263 | 0.3263 | +0.000 | 12.880 | 12.880 | -0.0% | 0.9252 | 0.8296 | -10.3% | 0.398/0.302/0.225 | 0.595/0.009/0.225 |
| 1.00 | 0.3285 | 0.3227 | -0.233 | 13.186 | 15.067 | +14.3% | 0.8970 | 0.9335 | +4.1% | 0.377/0.270/0.250 | 0.620/0.063/0.250 |
| 1.20 | 0.3327 | 0.3366 | +0.155 | 13.875 | 18.922 | +36.4% | 0.8798 | 0.9994 | +13.6% | 0.344/0.327/0.208 | 0.721/0.070/0.208 |
| 1.50 | 0.3303 | 0.3429 | +0.504 | 12.781 | 18.487 | +44.6% | 0.7724 | 0.8806 | +14.0% | 0.308/0.297/0.167 | 0.649/0.065/0.167 |
| 2.00 | 0.3090 | 0.3337 | +0.987 | 8.959 | 15.064 | +68.1% | 0.6821 | 0.7768 | +13.9% | 0.252/0.305/0.125 | 0.591/0.061/0.125 |
| 3.00 | 0.2774 | 0.3019 | +0.981 | 6.262 | 12.104 | +93.3% | 0.5583 | 0.6327 | +13.3% | 0.165/0.310/0.083 | 0.494/0.055/0.083 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3135 | 0.3149 | +0.057 | 12.603 | 12.420 | -1.4% | 0.6247 | 0.6946 | +11.2% | 0.433/0.063/0.121 | 0.572/0.000/0.123 |
| 0.30 | 0.3139 | 0.3153 | +0.057 | 12.687 | 12.504 | -1.4% | 0.6412 | 0.7052 | +10.0% | 0.430/0.073/0.132 | 0.572/0.000/0.133 |
| 0.50 | 0.3147 | 0.3162 | +0.057 | 12.864 | 12.682 | -1.4% | 0.6793 | 0.7289 | +7.3% | 0.423/0.096/0.152 | 0.575/0.000/0.154 |
| 0.80 | 0.3186 | 0.3197 | +0.047 | 13.353 | 13.202 | -1.1% | 0.8138 | 0.7953 | -2.3% | 0.406/0.196/0.203 | 0.590/0.000/0.206 |
| 0.90 | 0.3205 | 0.3217 | +0.046 | 13.597 | 13.449 | -1.1% | 0.9358 | 0.8391 | -10.3% | 0.398/0.302/0.225 | 0.602/0.009/0.228 |
| 1.00 | 0.3227 | 0.3188 | -0.157 | 13.908 | 15.638 | +12.4% | 0.9073 | 0.9442 | +4.1% | 0.377/0.270/0.250 | 0.628/0.064/0.253 |
| 1.20 | 0.3273 | 0.3325 | +0.206 | 14.679 | 19.593 | +33.5% | 0.8899 | 1.0108 | +13.6% | 0.344/0.327/0.208 | 0.729/0.071/0.211 |
| 1.50 | 0.3254 | 0.3379 | +0.498 | 13.776 | 19.282 | +40.0% | 0.7812 | 0.8907 | +14.0% | 0.308/0.297/0.167 | 0.656/0.066/0.169 |
| 2.00 | 0.3035 | 0.3280 | +0.980 | 9.838 | 15.849 | +61.1% | 0.6899 | 0.7857 | +13.9% | 0.252/0.305/0.125 | 0.598/0.061/0.126 |
| 3.00 | 0.2734 | 0.2968 | +0.940 | 7.120 | 12.897 | +81.1% | 0.5648 | 0.6399 | +13.3% | 0.165/0.310/0.083 | 0.500/0.056/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3213 \| 0.3303 | 0.0012 \| 0.0000 | 0.1317 \| 0.1317 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5400 \| 0.6972 |
| 0.90 | 0.2980 \| 0.3063 | 0.0012 \| 0.0090 | 0.2253 \| 0.2253 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.6883 \| 0.8296 |
| 1.00 | 0.2821 \| 0.2900 | 0.0012 \| 0.0630 | 0.2500 \| 0.2500 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.6861 \| 0.9335 |
| 1.20 | 0.2575 \| 0.2647 | 0.0379 \| 0.0702 | 0.2083 \| 0.2083 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.6658 \| 0.9994 |
| 2.00 | 0.1885 \| 0.1938 | 0.0004 \| 0.0606 | 0.1250 \| 0.1250 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.4685 \| 0.7768 |
| 3.00 | 0.1238 \| 0.1272 | 0.0002 \| 0.0551 | 0.0833 \| 0.0833 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.3553 \| 0.6327 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 51.111 | 50.628 | -0.9% | 50.628 | -0.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 51.111 | 50.572 | -1.1% | 50.572 | -1.1% |
| Simulation 1 | max velocity (m/s) | 29.334 | 29.387 | +0.2% | 29.387 | +0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.334 | 29.368 | +0.1% | 29.368 | +0.1% |
| Simulation 1 | max Mach | 0.086 | 0.086 | +0.2% | 0.086 | +0.2% |
| Simulation 1 | time to apogee (s) | 3.480 | 3.450 | -0.9% | 3.450 | -0.9% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.310 | +0.2% | 15.310 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.991 | 2.995 | +0.1% | 2.995 | +0.1% |
| Simulation 1 | ground-hit velocity (m/s) | 4.127 | 4.139 | +0.3% | 4.139 | +0.3% |
| Simulation 1 | flight time (s) | 15.999 | 15.505 | -3.1% | 15.505 | -3.1% |
| Simulation 2 | apogee (m) | 136.516 | 133.223 | -2.4% | 133.223 | -2.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 136.516 | 132.946 | -2.6% | 132.946 | -2.6% |
| Simulation 2 | max velocity (m/s) | 53.307 | 53.206 | -0.2% | 53.206 | -0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.307 | 53.119 | -0.4% | 53.119 | -0.4% |
| Simulation 2 | max Mach | 0.157 | 0.156 | -0.2% | 0.156 | -0.2% |
| Simulation 2 | time to apogee (s) | 5.317 | 5.301 | -0.3% | 5.301 | -0.3% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.576 | +0.1% | 17.576 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.808 | 2.809 | +0.0% | 2.809 | +0.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.098 | 4.134 | +0.9% | 4.134 | +0.9% |
| Simulation 2 | flight time (s) | 38.325 | 37.647 | -1.8% | 37.647 | -1.8% |
| Simulation 3 - too short delay | apogee (m) | 280.501 | 276.498 | -1.4% | 276.498 | -1.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 280.501 | 275.559 | -1.8% | 275.559 | -1.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.334 | 94.395 | -1.0% | 94.395 | -1.0% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.334 | 93.986 | -1.4% | 93.986 | -1.4% |
| Simulation 3 - too short delay | max Mach | 0.280 | 0.278 | -1.0% | 0.278 | -1.0% |
| Simulation 3 - too short delay | time to apogee (s) | 5.441 | 5.597 | +2.9% | 5.597 | +2.9% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.527 | +0.7% | 17.527 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.498 | 2.502 | +0.2% | 2.502 | +0.2% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.122 | 4.114 | -0.2% | 4.114 | -0.2% |
| Simulation 3 - too short delay | flight time (s) | 73.099 | 72.661 | -0.6% | 72.661 | -0.6% |
| Simulation 4 | apogee (m) | 319.372 | 308.290 | -3.5% | 308.290 | -3.5% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 319.372 | 307.104 | -3.8% | 307.104 | -3.8% |
| Simulation 4 | max velocity (m/s) | 95.334 | 94.395 | -1.0% | 94.395 | -1.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.334 | 93.986 | -1.4% | 93.986 | -1.4% |
| Simulation 4 | max Mach | 0.280 | 0.278 | -1.0% | 0.278 | -1.0% |
| Simulation 4 | time to apogee (s) | 7.346 | 7.460 | +1.6% | 7.460 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.527 | +0.7% | 17.527 | +0.7% |
| Simulation 4 | stability off rail (cal) | 2.498 | 2.502 | +0.2% | 2.502 | +0.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.231 | 4.114 | -2.8% | 4.114 | -2.8% |
| Simulation 4 | flight time (s) | 84.253 | 82.145 | -2.5% | 82.145 | -2.5% |
| Simulation 5 | apogee (m) | 322.470 | 308.996 | -4.2% | 308.996 | -4.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 322.470 | 307.763 | -4.6% | 307.763 | -4.6% |
| Simulation 5 | max velocity (m/s) | 95.334 | 94.395 | -1.0% | 94.395 | -1.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.334 | 93.986 | -1.4% | 93.986 | -1.4% |
| Simulation 5 | max Mach | 0.280 | 0.278 | -1.0% | 0.278 | -1.0% |
| Simulation 5 | time to apogee (s) | 7.859 | 7.630 | -2.9% | 7.630 | -2.9% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.527 | +0.7% | 17.527 | +0.7% |
| Simulation 5 | stability off rail (cal) | 2.498 | 2.502 | +0.2% | 2.502 | +0.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.007 | 4.114 | +2.7% | 4.114 | +2.7% |
| Simulation 5 | flight time (s) | 84.842 | 81.088 | -4.4% | 81.088 | -4.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 50.564 | 50.012 | -1.1% | 50.272 | -0.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 50.564 | 49.957 | -1.2% | 50.216 | -0.7% |
| Simulation 1 | max velocity (m/s) | 29.236 | 29.306 | +0.2% | 29.286 | +0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.236 | 29.286 | +0.2% | 29.266 | +0.1% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.5% | 0.087 | +0.2% |
| Simulation 1 | time to apogee (s) | 3.462 | 3.428 | -1.0% | 3.448 | -0.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.309 | +0.2% | 15.309 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.284 | 2.995 | +31.1% | 2.408 | +5.4% |
| Simulation 1 | ground-hit velocity (m/s) | 4.072 | 4.597 | +12.9% | 4.597 | +12.9% |
| Simulation 1 | flight time (s) | 15.894 | 15.606 | -1.8% | 15.612 | -1.8% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.298 | 0.000 | -100.0% | 7.443 | +2.0% |
| Simulation 1 | landing distance from the pad (m) | 19.372 | 13.723 | -29.2% | 18.443 | -4.8% |
| Simulation 2 | apogee (m) | 135.296 | 131.488 | -2.8% | 132.330 | -2.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 135.296 | 131.213 | -3.0% | 132.053 | -2.4% |
| Simulation 2 | max velocity (m/s) | 53.201 | 53.112 | -0.2% | 53.097 | -0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.201 | 53.024 | -0.3% | 53.009 | -0.4% |
| Simulation 2 | max Mach | 0.157 | 0.157 | -0.0% | 0.157 | -0.2% |
| Simulation 2 | time to apogee (s) | 5.263 | 5.258 | -0.1% | 5.287 | +0.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.575 | +0.1% | 17.575 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.188 | 2.809 | +28.4% | 2.286 | +4.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.170 | 4.593 | +10.1% | 4.593 | +10.1% |
| Simulation 2 | flight time (s) | 38.024 | 37.319 | -1.9% | 37.522 | -1.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.265 | 0.000 | -100.0% | 6.492 | +3.6% |
| Simulation 2 | landing distance from the pad (m) | 52.242 | 41.861 | -19.9% | 51.183 | -2.0% |
| Simulation 3 - too short delay | apogee (m) | 278.783 | 273.185 | -2.0% | 274.997 | -1.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 278.783 | 272.250 | -2.3% | 274.060 | -1.7% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.291 | 94.276 | -1.1% | 94.275 | -1.1% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.291 | 93.865 | -1.5% | 93.865 | -1.5% |
| Simulation 3 - too short delay | max Mach | 0.281 | 0.278 | -0.9% | 0.278 | -1.0% |
| Simulation 3 - too short delay | time to apogee (s) | 5.415 | 5.575 | +3.0% | 5.587 | +3.2% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.526 | +0.7% | 17.526 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.868 | 2.502 | +34.0% | 1.978 | +5.9% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.179 | 4.574 | +9.5% | 4.574 | +9.5% |
| Simulation 3 - too short delay | flight time (s) | 72.680 | 71.852 | -1.1% | 72.295 | -0.5% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.510 | -0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 111.099 | 94.369 | -15.1% | 111.509 | +0.4% |
| Simulation 4 | apogee (m) | 316.857 | 303.293 | -4.3% | 306.042 | -3.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 316.857 | 302.116 | -4.7% | 304.860 | -3.8% |
| Simulation 4 | max velocity (m/s) | 95.319 | 94.276 | -1.1% | 94.275 | -1.1% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.319 | 93.865 | -1.5% | 93.865 | -1.5% |
| Simulation 4 | max Mach | 0.281 | 0.278 | -1.0% | 0.278 | -1.1% |
| Simulation 4 | time to apogee (s) | 7.289 | 7.333 | +0.6% | 7.392 | +1.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.526 | +0.7% | 17.526 | +0.7% |
| Simulation 4 | stability off rail (cal) | 1.868 | 2.502 | +34.0% | 1.978 | +5.9% |
| Simulation 4 | ground-hit velocity (m/s) | 4.130 | 4.574 | +10.8% | 4.574 | +10.8% |
| Simulation 4 | flight time (s) | 83.628 | 80.855 | -3.3% | 81.560 | -2.5% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.510 | -0.3% |
| Simulation 4 | landing distance from the pad (m) | 121.103 | 95.924 | -20.8% | 118.846 | -1.9% |
| Simulation 5 | apogee (m) | 319.896 | 304.112 | -4.9% | 306.909 | -4.1% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 319.896 | 302.892 | -5.3% | 305.681 | -4.4% |
| Simulation 5 | max velocity (m/s) | 95.314 | 94.276 | -1.1% | 94.275 | -1.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.314 | 93.865 | -1.5% | 93.865 | -1.5% |
| Simulation 5 | max Mach | 0.281 | 0.278 | -1.0% | 0.278 | -1.1% |
| Simulation 5 | time to apogee (s) | 7.819 | 7.559 | -3.3% | 7.623 | -2.5% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.526 | +0.7% | 17.526 | +0.7% |
| Simulation 5 | stability off rail (cal) | 1.868 | 2.502 | +34.0% | 1.978 | +5.9% |
| Simulation 5 | ground-hit velocity (m/s) | 4.147 | 4.574 | +10.3% | 4.574 | +10.3% |
| Simulation 5 | flight time (s) | 84.351 | 79.742 | -5.5% | 80.738 | -4.3% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.510 | -0.3% |
| Simulation 5 | landing distance from the pad (m) | 113.471 | 81.334 | -28.3% | 110.391 | -2.7% |

# spaceport_final

OpenRocket 23.09 — 2 stage(s); import warnings: 5.

- import: material "Fiberglass, G10, bulk" (1800 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Kevlar 12-strand (10 mm, 3/8 in)" (0.05952655 kg/m) is not in the model's table: using Tubular nylon (11 mm, 7/16 in) (0.013) and scaling the part masses to match
- import: material "Ripstop nylon, ultra lightweight, 2 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Spectra #200 [Round 1.5 mm, 1/16 in]" (0.000656168 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Kevlar 12-strand (11 mm, 7/16 in)" (0.07440819 kg/m) is not in the model's table: using Tubular nylon (11 mm, 7/16 in) (0.013) and scaling the part masses to match

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [M1939-P; O5500-P] | 53.408 | 53.408 | +0.0% | 3.1438 | 3.1436 | -0.002 | 37.973 | 37.973 | 2.9353 | 2.9349 |
| [N1000-P; O5500-P] | 57.196 | 57.196 | +0.0% | 3.0748 | 3.0746 | -0.002 | 39.492 | 39.492 | 2.9043 | 2.9039 |
| [M1800-4; O5500-P] | 52.479 | 52.479 | +0.0% | 3.1161 | 3.1170 | 0.006 | 37.101 | 37.101 | 2.8928 | 2.8930 |

## Static aerodynamics, α = 0° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.5158 | 3.5160 | +0.002 | 18.519 | 18.519 | +0.0% | 0.6255 | 0.7314 | +16.9% | 0.502/0.002/0.121 | 0.610/0.000/0.121 |
| 0.30 | 3.5186 | 3.5188 | +0.002 | 18.626 | 18.626 | +0.0% | 0.6377 | 0.7422 | +16.4% | 0.498/0.008/0.132 | 0.610/0.000/0.132 |
| 0.50 | 3.5243 | 3.5246 | +0.002 | 18.848 | 18.848 | +0.0% | 0.6638 | 0.7625 | +14.9% | 0.490/0.022/0.152 | 0.610/0.000/0.153 |
| 0.80 | 3.5487 | 3.5489 | +0.001 | 19.441 | 19.441 | +0.0% | 0.7549 | 0.8173 | +8.3% | 0.470/0.082/0.203 | 0.614/0.000/0.203 |
| 0.90 | 3.5609 | 3.5611 | +0.001 | 19.727 | 19.727 | +0.0% | 0.8378 | 0.8485 | +1.3% | 0.462/0.151/0.225 | 0.618/0.005/0.225 |
| 1.00 | 3.5736 | 3.5698 | -0.024 | 20.090 | 23.726 | +18.1% | 0.8119 | 0.9546 | +17.6% | 0.437/0.125/0.250 | 0.670/0.034/0.250 |
| 1.20 | 3.5822 | 3.6807 | +0.629 | 21.003 | 31.541 | +50.2% | 0.7838 | 0.9284 | +18.5% | 0.399/0.177/0.208 | 0.682/0.038/0.208 |
| 1.50 | 3.5196 | 3.6777 | +1.009 | 19.314 | 31.030 | +60.7% | 0.6783 | 0.8437 | +24.4% | 0.357/0.154/0.167 | 0.641/0.036/0.167 |
| 2.00 | 3.3577 | 3.6008 | +1.551 | 13.176 | 25.565 | +94.0% | 0.5849 | 0.7259 | +24.1% | 0.292/0.168/0.125 | 0.566/0.035/0.125 |
| 3.00 | 3.1025 | 3.3465 | +1.557 | 8.844 | 18.783 | +112.4% | 0.4558 | 0.5743 | +26.0% | 0.192/0.181/0.083 | 0.458/0.033/0.083 |

## Static aerodynamics, α = 2° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.4511 | 3.4604 | +0.059 | 19.993 | 19.772 | -1.1% | 0.6327 | 0.7398 | +16.9% | 0.502/0.002/0.121 | 0.617/0.000/0.123 |
| 0.30 | 3.4540 | 3.4611 | +0.046 | 20.099 | 19.931 | -0.8% | 0.6450 | 0.7507 | +16.4% | 0.498/0.008/0.132 | 0.618/0.000/0.133 |
| 0.50 | 3.4601 | 3.4668 | +0.043 | 20.321 | 20.160 | -0.8% | 0.6714 | 0.7713 | +14.9% | 0.490/0.022/0.152 | 0.617/0.000/0.154 |
| 0.80 | 3.4845 | 3.4910 | +0.041 | 20.914 | 20.761 | -0.7% | 0.7636 | 0.8267 | +8.3% | 0.470/0.082/0.203 | 0.621/0.000/0.206 |
| 0.90 | 3.4967 | 3.5032 | +0.041 | 21.200 | 21.047 | -0.7% | 0.8474 | 0.8582 | +1.3% | 0.462/0.151/0.225 | 0.625/0.005/0.228 |
| 1.00 | 3.5098 | 3.5206 | +0.069 | 21.570 | 25.047 | +16.1% | 0.8212 | 0.9656 | +17.6% | 0.437/0.125/0.250 | 0.678/0.035/0.253 |
| 1.20 | 3.5224 | 3.6344 | +0.715 | 22.615 | 33.005 | +45.9% | 0.7928 | 0.9391 | +18.5% | 0.399/0.177/0.208 | 0.690/0.039/0.211 |
| 1.50 | 3.4660 | 3.6291 | +1.041 | 21.233 | 32.602 | +53.5% | 0.6861 | 0.8534 | +24.4% | 0.357/0.154/0.167 | 0.649/0.036/0.169 |
| 2.00 | 3.2959 | 3.5519 | +1.634 | 14.910 | 26.964 | +80.8% | 0.5916 | 0.7342 | +24.1% | 0.292/0.168/0.125 | 0.572/0.036/0.126 |
| 3.00 | 3.0546 | 3.3158 | +1.666 | 10.544 | 19.690 | +86.7% | 0.4611 | 0.5809 | +26.0% | 0.192/0.181/0.083 | 0.463/0.033/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3999 \| 0.4030 | 0.0009 \| 0.0000 | 0.1317 \| 0.1317 | 0.0259 \| 0.1806 | 0.0015 \| 0.0269 | 0.5599 \| 0.7422 |
| 0.90 | 0.3708 \| 0.3737 | 0.0009 \| 0.0049 | 0.2253 \| 0.2253 | 0.0595 \| 0.1994 | 0.0028 \| 0.0452 | 0.6593 \| 0.8485 |
| 1.00 | 0.3511 \| 0.3538 | 0.0009 \| 0.0343 | 0.2500 \| 0.2500 | 0.0517 \| 0.2651 | 0.0031 \| 0.0514 | 0.6568 \| 0.9546 |
| 1.20 | 0.3205 \| 0.3229 | 0.0377 \| 0.0382 | 0.2083 \| 0.2083 | 0.0534 \| 0.2928 | 0.0037 \| 0.0661 | 0.6236 \| 0.9284 |
| 2.00 | 0.2346 \| 0.2364 | 0.0003 \| 0.0353 | 0.1250 \| 0.1250 | 0.0547 \| 0.2696 | 0.0063 \| 0.0596 | 0.4209 \| 0.7259 |
| 3.00 | 0.1540 \| 0.1552 | 0.0002 \| 0.0330 | 0.0833 \| 0.0833 | 0.0521 \| 0.2436 | 0.0099 \| 0.0592 | 0.2995 \| 0.5743 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9087.899 | 8699.005 | -4.3% | 8699.005 | -4.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9087.899 | 8595.671 | -5.4% | 8595.671 | -5.4% |
| Simulation 1 | max velocity (m/s) | 442.014 | 429.634 | -2.8% | 429.634 | -2.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 442.014 | 425.235 | -3.8% | 425.235 | -3.8% |
| Simulation 1 | max Mach | 1.370 | 1.331 | -2.9% | 1.331 | -2.9% |
| Simulation 1 | time to apogee (s) | 43.818 | 42.759 | -2.4% | 42.759 | -2.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.475 | +0.2% | 36.475 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.514 | 2.506 | -0.3% | 2.506 | -0.3% |
| Simulation 1 | ground-hit velocity (m/s) | 7.045 | 7.034 | -0.2% | 7.034 | -0.2% |
| Simulation 1 | flight time (s) | 371.180 | 368.352 | -0.8% | 368.352 | -0.8% |
| Simulation 2 | apogee (m) | 10718.493 | 10374.381 | -3.2% | 10374.381 | -3.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10718.493 | 10189.954 | -4.9% | 10189.954 | -4.9% |
| Simulation 2 | max velocity (m/s) | 409.962 | 401.516 | -2.1% | 401.516 | -2.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.962 | 396.387 | -3.3% | 396.387 | -3.3% |
| Simulation 2 | max Mach | 1.282 | 1.253 | -2.3% | 1.253 | -2.3% |
| Simulation 2 | time to apogee (s) | 48.482 | 47.582 | -1.9% | 47.582 | -1.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.697 | +0.4% | 14.697 | +0.4% |
| Simulation 2 | stability off rail (cal) | 2.874 | 2.871 | -0.1% | 2.871 | -0.1% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.301 | -0.2% | 7.301 | -0.2% |
| Simulation 2 | flight time (s) | 402.540 | 402.095 | -0.1% | 402.095 | -0.1% |
| Simulation 4 | apogee (m) | 8045.253 | 7768.695 | -3.4% | 7768.695 | -3.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8045.253 | 7686.869 | -4.5% | 7686.869 | -4.5% |
| Simulation 4 | max velocity (m/s) | 430.057 | 421.635 | -2.0% | 421.635 | -2.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 430.057 | 417.573 | -2.9% | 417.573 | -2.9% |
| Simulation 4 | max Mach | 1.323 | 1.296 | -2.0% | 1.296 | -2.0% |
| Simulation 4 | time to apogee (s) | 39.964 | 39.087 | -2.2% | 39.087 | -2.2% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.178 | +0.1% | 23.178 | +0.1% |
| Simulation 4 | stability off rail (cal) | 2.638 | 2.627 | -0.4% | 2.627 | -0.4% |
| Simulation 4 | ground-hit velocity (m/s) | 7.086 | 7.075 | -0.2% | 7.075 | -0.2% |
| Simulation 4 | flight time (s) | 338.203 | 337.606 | -0.2% | 337.606 | -0.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9078.989 | 8637.353 | -4.9% | 8691.304 | -4.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9078.989 | 8534.474 | -6.0% | 8588.036 | -5.4% |
| Simulation 1 | max velocity (m/s) | 441.944 | 429.570 | -2.8% | 429.583 | -2.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 441.944 | 425.166 | -3.8% | 425.183 | -3.8% |
| Simulation 1 | max Mach | 1.370 | 1.331 | -2.9% | 1.331 | -2.9% |
| Simulation 1 | time to apogee (s) | 43.818 | 42.575 | -2.8% | 42.753 | -2.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.475 | +0.2% | 36.475 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.935 | 2.506 | +29.5% | 1.951 | +0.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.044 | 7.312 | +3.8% | 7.312 | +3.8% |
| Simulation 1 | flight time (s) | 371.748 | 366.787 | -1.3% | 368.220 | -0.9% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 3.049 | 0.000 | -100.0% | 3.139 | +2.9% |
| Simulation 1 | landing distance from the pad (m) | 275.493 | 494.940 | +79.7% | 288.163 | +4.6% |
| Simulation 2 | apogee (m) | 10702.156 | 9812.610 | -8.3% | 10360.161 | -3.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10702.156 | 9637.815 | -9.9% | 10175.980 | -4.9% |
| Simulation 2 | max velocity (m/s) | 409.874 | 401.856 | -2.0% | 401.457 | -2.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.874 | 396.708 | -3.2% | 396.327 | -3.3% |
| Simulation 2 | max Mach | 1.282 | 1.254 | -2.2% | 1.253 | -2.3% |
| Simulation 2 | time to apogee (s) | 48.482 | 46.076 | -5.0% | 47.569 | -1.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.697 | +0.4% | 14.697 | +0.4% |
| Simulation 2 | stability off rail (cal) | 1.668 | 2.871 | +72.1% | 1.683 | +0.9% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.570 | +3.5% | 7.570 | +3.5% |
| Simulation 2 | flight time (s) | 401.580 | 388.175 | -3.3% | 401.798 | +0.1% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.443 | 0.000 | -100.0% | 7.749 | +4.1% |
| Simulation 2 | landing distance from the pad (m) | 117.041 | 3029.624 | +2488.5% | 142.845 | +22.0% |
| Simulation 4 | apogee (m) | 8036.632 | 7649.320 | -4.8% | 7761.403 | -3.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8036.632 | 7568.430 | -5.8% | 7679.623 | -4.4% |
| Simulation 4 | max velocity (m/s) | 429.987 | 421.615 | -1.9% | 421.583 | -2.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 429.987 | 417.549 | -2.9% | 417.520 | -2.9% |
| Simulation 4 | max Mach | 1.323 | 1.297 | -2.0% | 1.296 | -2.0% |
| Simulation 4 | time to apogee (s) | 39.914 | 38.723 | -3.0% | 39.081 | -2.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.178 | +0.1% | 23.178 | +0.1% |
| Simulation 4 | stability off rail (cal) | 1.784 | 2.627 | +47.2% | 1.803 | +1.1% |
| Simulation 4 | ground-hit velocity (m/s) | 7.085 | 7.352 | +3.8% | 7.352 | +3.8% |
| Simulation 4 | flight time (s) | 338.674 | 334.280 | -1.3% | 337.433 | -0.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 4.863 | 0.000 | -100.0% | 4.932 | +1.4% |
| Simulation 4 | landing distance from the pad (m) | 236.693 | 941.391 | +297.7% | 256.888 | +8.5% |

# spaceport_subscale_rev4

OpenRocket 23.09 — 2 stage(s); import warnings: 3.

- import: material "Ripstop nylon, lightweight, 3 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Spectra #200 [Round 1.5 mm, 1/16 in]" (0.000656168 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Ripstop nylon, ultra lightweight, 2 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [J425-14; K535-14] | 9.132 | 9.176 | +0.5% | 1.3416 | 1.3450 | 0.043 | 8.023 | 8.067 | 1.2614 | 1.2656 |
| [H550-14; K535-14] | 8.817 | 8.861 | +0.5% | 1.3464 | 1.3498 | 0.045 | 7.896 | 7.940 | 1.2623 | 1.2666 |
| [H550-14; J425-14] | 8.184 | 8.228 | +0.5% | 1.2778 | 1.2818 | 0.053 | 7.644 | 7.688 | 1.2303 | 1.2349 |
| [I500-P; I500-P] | 8.397 | 8.441 | +0.5% | 1.2693 | 1.2733 | 0.053 | 7.901 | 7.945 | 1.2385 | 1.2430 |
| [H550-14; J1799-P] | 8.664 | 8.708 | +0.5% | 1.3349 | 1.3360 | 0.015 | 7.897 | 7.941 | 1.2646 | 1.2677 |
| [H550-14; K2050-0] | 8.836 | 8.880 | +0.5% | 1.3484 | 1.3499 | 0.019 | 8.034 | 8.078 | 1.2791 | 1.2821 |
| [H550-14; J800-18] | 8.639 | 8.683 | +0.5% | 1.3306 | 1.3343 | 0.049 | 7.849 | 7.894 | 1.2578 | 1.2622 |
| [H550-14; K2050-0] | 8.836 | 8.880 | +0.5% | 1.3484 | 1.3499 | 0.019 | 8.034 | 8.078 | 1.2791 | 1.2821 |

## Static aerodynamics, α = 0° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.7056 | 1.7056 | +0.001 | 16.769 | 16.769 | +0.0% | 0.6682 | 0.7441 | +11.4% | 0.544/0.002/0.121 | 0.623/0.000/0.121 |
| 0.30 | 1.7074 | 1.7075 | +0.001 | 16.928 | 16.928 | +0.0% | 0.6842 | 0.7572 | +10.7% | 0.540/0.012/0.132 | 0.625/0.000/0.132 |
| 0.50 | 1.7113 | 1.7114 | +0.001 | 17.267 | 17.267 | +0.0% | 0.7206 | 0.7858 | +9.0% | 0.531/0.037/0.152 | 0.633/0.000/0.152 |
| 0.80 | 1.7252 | 1.7252 | +0.001 | 18.236 | 18.236 | +0.0% | 0.8625 | 0.8787 | +1.9% | 0.510/0.149/0.203 | 0.676/0.000/0.203 |
| 0.90 | 1.7320 | 1.7320 | +0.001 | 18.740 | 18.740 | +0.0% | 1.0058 | 0.9499 | -5.6% | 0.501/0.280/0.225 | 0.716/0.009/0.225 |
| 1.00 | 1.7387 | 1.7453 | +0.086 | 19.262 | 23.463 | +21.8% | 0.9542 | 1.2404 | +30.0% | 0.474/0.230/0.250 | 0.927/0.063/0.250 |
| 1.20 | 1.7372 | 1.8040 | +0.877 | 18.587 | 30.718 | +65.3% | 0.9348 | 1.1316 | +21.1% | 0.433/0.294/0.208 | 0.853/0.070/0.208 |
| 1.50 | 1.6663 | 1.7790 | +1.479 | 13.029 | 24.768 | +90.1% | 0.8371 | 1.0152 | +21.3% | 0.388/0.282/0.167 | 0.783/0.065/0.167 |
| 2.00 | 1.5491 | 1.7160 | +2.191 | 9.119 | 18.090 | +98.4% | 0.7472 | 0.8901 | +19.1% | 0.317/0.305/0.125 | 0.705/0.061/0.125 |
| 3.00 | 1.3782 | 1.5023 | +1.628 | 6.360 | 13.006 | +104.5% | 0.6144 | 0.7231 | +17.7% | 0.208/0.323/0.083 | 0.585/0.055/0.083 |

## Static aerodynamics, α = 2° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.6691 | 1.6751 | +0.079 | 18.252 | 17.990 | -1.4% | 0.6759 | 0.7527 | +11.4% | 0.544/0.002/0.121 | 0.630/0.000/0.123 |
| 0.30 | 1.6711 | 1.6753 | +0.055 | 18.411 | 18.230 | -1.0% | 0.6921 | 0.7659 | +10.7% | 0.540/0.012/0.132 | 0.633/0.000/0.133 |
| 0.50 | 1.6754 | 1.6793 | +0.052 | 18.750 | 18.577 | -0.9% | 0.7289 | 0.7948 | +9.0% | 0.531/0.037/0.152 | 0.641/0.000/0.154 |
| 0.80 | 1.6899 | 1.6937 | +0.049 | 19.718 | 19.550 | -0.9% | 0.8724 | 0.8888 | +1.9% | 0.510/0.149/0.203 | 0.683/0.000/0.206 |
| 0.90 | 1.6971 | 1.7008 | +0.048 | 20.223 | 20.057 | -0.8% | 1.0174 | 0.9608 | -5.6% | 0.501/0.280/0.225 | 0.724/0.009/0.228 |
| 1.00 | 1.7043 | 1.7192 | +0.196 | 20.749 | 24.782 | +19.4% | 0.9651 | 1.2546 | +30.0% | 0.474/0.230/0.250 | 0.938/0.064/0.253 |
| 1.20 | 1.7027 | 1.7790 | +1.002 | 20.158 | 32.186 | +59.7% | 0.9455 | 1.1446 | +21.1% | 0.433/0.294/0.208 | 0.863/0.071/0.211 |
| 1.50 | 1.6305 | 1.7471 | +1.530 | 14.796 | 26.417 | +78.5% | 0.8467 | 1.0268 | +21.3% | 0.388/0.282/0.167 | 0.792/0.066/0.169 |
| 2.00 | 1.5148 | 1.6785 | +2.148 | 10.768 | 19.722 | +83.2% | 0.7558 | 0.9004 | +19.1% | 0.317/0.305/0.125 | 0.713/0.061/0.126 |
| 3.00 | 1.3659 | 1.4765 | +1.451 | 7.987 | 14.591 | +82.7% | 0.6215 | 0.7314 | +17.7% | 0.208/0.323/0.083 | 0.591/0.056/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4657 \| 0.4693 | 0.0012 \| 0.0000 | 0.1317 \| 0.1317 | 0.0214 \| 0.1562 | 0.0000 \| 0.0000 | 0.6200 \| 0.7572 |
| 0.90 | 0.4319 \| 0.4352 | 0.0012 \| 0.0090 | 0.2253 \| 0.2253 | 0.0869 \| 0.2804 | 0.0000 \| 0.0000 | 0.7452 \| 0.9499 |
| 1.00 | 0.4089 \| 0.4121 | 0.0012 \| 0.0630 | 0.2500 \| 0.2500 | 0.0735 \| 0.5153 | 0.0000 \| 0.0000 | 0.7336 \| 1.2404 |
| 1.20 | 0.3732 \| 0.3761 | 0.0379 \| 0.0702 | 0.2083 \| 0.2083 | 0.0788 \| 0.4769 | 0.0000 \| 0.0000 | 0.6983 \| 1.1316 |
| 2.00 | 0.2732 \| 0.2753 | 0.0004 \| 0.0606 | 0.1250 \| 0.1250 | 0.0872 \| 0.4292 | 0.0000 \| 0.0000 | 0.4857 \| 0.8901 |
| 3.00 | 0.1794 \| 0.1808 | 0.0002 \| 0.0551 | 0.0833 \| 0.0833 | 0.0879 \| 0.4039 | 0.0000 \| 0.0000 | 0.3508 \| 0.7231 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2219.892 | 2174.977 | -2.0% | 2174.977 | -2.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2219.892 | 2170.786 | -2.2% | 2170.786 | -2.2% |
| Simulation 1 | max velocity (m/s) | 197.187 | 195.939 | -0.6% | 195.939 | -0.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.187 | 195.603 | -0.8% | 195.603 | -0.8% |
| Simulation 1 | max Mach | 0.585 | 0.581 | -0.6% | 0.581 | -0.6% |
| Simulation 1 | time to apogee (s) | 24.250 | 24.006 | -1.0% | 24.006 | -1.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.909 | -0.2% | 16.909 | -0.2% |
| Simulation 1 | stability off rail (cal) | 4.904 | 4.852 | -1.1% | 4.852 | -1.1% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.471 | -0.9% | 7.471 | -0.9% |
| Simulation 1 | flight time (s) | 176.785 | 175.899 | -0.5% | 175.899 | -0.5% |
| Simulation 2 | apogee (m) | 1572.458 | 1538.821 | -2.1% | 1538.821 | -2.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1572.458 | 1536.358 | -2.3% | 1536.358 | -2.3% |
| Simulation 2 | max velocity (m/s) | 143.991 | 142.507 | -1.0% | 142.507 | -1.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.991 | 142.318 | -1.2% | 142.318 | -1.2% |
| Simulation 2 | max Mach | 0.427 | 0.422 | -1.0% | 0.422 | -1.0% |
| Simulation 2 | time to apogee (s) | 20.081 | 19.878 | -1.0% | 19.878 | -1.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.251 | -0.3% | 17.251 | -0.3% |
| Simulation 2 | stability off rail (cal) | 4.842 | 4.790 | -1.1% | 4.790 | -1.1% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 2 | flight time (s) | 137.680 | 136.742 | -0.7% | 136.742 | -0.7% |
| Simulation 3 | apogee (m) | 645.574 | 636.592 | -1.4% | 636.592 | -1.4% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 645.574 | 636.243 | -1.4% | 636.243 | -1.4% |
| Simulation 3 | max velocity (m/s) | 89.526 | 89.101 | -0.5% | 89.101 | -0.5% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.526 | 89.065 | -0.5% | 89.065 | -0.5% |
| Simulation 3 | max Mach | 0.264 | 0.263 | -0.5% | 0.263 | -0.5% |
| Simulation 3 | time to apogee (s) | 14.731 | 14.649 | -0.6% | 14.649 | -0.6% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.177 | -0.2% | 14.177 | -0.2% |
| Simulation 3 | stability off rail (cal) | 5.739 | 5.680 | -1.0% | 5.680 | -1.0% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 3 | flight time (s) | 76.471 | 76.748 | +0.4% | 76.748 | +0.4% |
| Simulation 4 | apogee (m) | 1104.149 | 1073.876 | -2.7% | 1073.876 | -2.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1104.149 | 1072.743 | -2.8% | 1072.743 | -2.8% |
| Simulation 4 | max velocity (m/s) | 137.331 | 136.076 | -0.9% | 136.076 | -0.9% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.331 | 135.970 | -1.0% | 135.970 | -1.0% |
| Simulation 4 | max Mach | 0.405 | 0.401 | -0.9% | 0.401 | -0.9% |
| Simulation 4 | time to apogee (s) | 18.770 | 18.593 | -0.9% | 18.593 | -0.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.353 | -0.6% | 16.353 | -0.6% |
| Simulation 4 | stability off rail (cal) | 5.830 | 5.768 | -1.1% | 5.768 | -1.1% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.526 | -0.8% | 7.526 | -0.8% |
| Simulation 4 | flight time (s) | 106.814 | 105.683 | -1.1% | 105.683 | -1.1% |
| Simulation 5 | apogee (m) | 1222.485 | 1199.842 | -1.9% | 1199.842 | -1.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1222.485 | 1198.597 | -2.0% | 1198.597 | -2.0% |
| Simulation 5 | max velocity (m/s) | 133.724 | 132.789 | -0.7% | 132.789 | -0.7% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.724 | 132.679 | -0.8% | 132.679 | -0.8% |
| Simulation 5 | max Mach | 0.395 | 0.392 | -0.7% | 0.392 | -0.7% |
| Simulation 5 | time to apogee (s) | 17.085 | 16.907 | -1.0% | 16.907 | -1.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.377 | +0.1% | 32.377 | +0.1% |
| Simulation 5 | stability off rail (cal) | 5.118 | 5.075 | -0.8% | 5.075 | -0.8% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 5 | flight time (s) | 113.645 | 113.487 | -0.1% | 113.487 | -0.1% |
| Simulation 6 | apogee (m) | 1635.273 | 1598.366 | -2.3% | 1598.366 | -2.3% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1635.273 | 1596.144 | -2.4% | 1596.144 | -2.4% |
| Simulation 6 | max velocity (m/s) | 160.793 | 159.177 | -1.0% | 159.177 | -1.0% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.793 | 158.992 | -1.1% | 158.992 | -1.1% |
| Simulation 6 | max Mach | 0.476 | 0.471 | -1.0% | 0.471 | -1.0% |
| Simulation 6 | time to apogee (s) | 18.935 | 18.696 | -1.3% | 18.696 | -1.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.634 | -0.0% | 32.634 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.883 | 4.845 | -0.8% | 4.845 | -0.8% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 6 | flight time (s) | 140.371 | 139.105 | -0.9% | 139.105 | -0.9% |
| Simulation 7 | apogee (m) | 1413.527 | 1385.022 | -2.0% | 1385.022 | -2.0% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1413.527 | 1383.115 | -2.2% | 1383.115 | -2.2% |
| Simulation 7 | max velocity (m/s) | 138.612 | 137.395 | -0.9% | 137.395 | -0.9% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.612 | 137.242 | -1.0% | 137.242 | -1.0% |
| Simulation 7 | max Mach | 0.410 | 0.407 | -0.9% | 0.407 | -0.9% |
| Simulation 7 | time to apogee (s) | 18.873 | 18.669 | -1.1% | 18.669 | -1.1% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.072 | -0.1% | 20.072 | -0.1% |
| Simulation 7 | stability off rail (cal) | 5.066 | 5.004 | -1.2% | 5.004 | -1.2% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 7 | flight time (s) | 127.189 | 126.371 | -0.6% | 126.371 | -0.6% |
| Simulation 8 | apogee (m) | 1639.328 | 1604.184 | -2.1% | 1604.184 | -2.1% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1639.328 | 1601.606 | -2.3% | 1601.606 | -2.3% |
| Simulation 8 | max velocity (m/s) | 181.315 | 180.062 | -0.7% | 180.062 | -0.7% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.315 | 179.825 | -0.8% | 179.825 | -0.8% |
| Simulation 8 | max Mach | 0.536 | 0.532 | -0.7% | 0.532 | -0.7% |
| Simulation 8 | time to apogee (s) | 18.265 | 18.046 | -1.2% | 18.046 | -1.2% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.634 | -0.0% | 32.634 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.883 | 4.845 | -0.8% | 4.845 | -0.8% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 8 | flight time (s) | 139.688 | 138.803 | -0.6% | 138.803 | -0.6% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2206.661 | 2067.801 | -6.3% | 2162.992 | -2.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2206.661 | 2063.698 | -6.5% | 2158.808 | -2.2% |
| Simulation 1 | max velocity (m/s) | 197.166 | 196.892 | -0.1% | 195.933 | -0.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.166 | 196.550 | -0.3% | 195.596 | -0.8% |
| Simulation 1 | max Mach | 0.586 | 0.586 | +0.0% | 0.582 | -0.6% |
| Simulation 1 | time to apogee (s) | 24.200 | 23.380 | -3.4% | 23.958 | -1.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.909 | -0.2% | 16.909 | -0.2% |
| Simulation 1 | stability off rail (cal) | 3.628 | 4.852 | +33.8% | 3.695 | +1.8% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.734 | +2.6% | 7.734 | +2.6% |
| Simulation 1 | flight time (s) | 176.327 | 169.689 | -3.8% | 175.410 | -0.5% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.620 | 0.000 | -100.0% | 6.745 | +1.9% |
| Simulation 1 | landing distance from the pad (m) | 19.072 | 558.597 | +2828.8% | 26.648 | +39.7% |
| Simulation 2 | apogee (m) | 1566.063 | 1486.939 | -5.1% | 1533.213 | -2.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1566.063 | 1484.511 | -5.2% | 1530.751 | -2.3% |
| Simulation 2 | max velocity (m/s) | 143.956 | 143.155 | -0.6% | 142.485 | -1.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.956 | 142.965 | -0.7% | 142.295 | -1.2% |
| Simulation 2 | max Mach | 0.427 | 0.426 | -0.3% | 0.423 | -1.0% |
| Simulation 2 | time to apogee (s) | 20.081 | 19.513 | -2.8% | 19.859 | -1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.251 | -0.4% | 17.251 | -0.4% |
| Simulation 2 | stability off rail (cal) | 3.574 | 4.790 | +34.0% | 3.651 | +2.2% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 2 | flight time (s) | 137.487 | 133.745 | -2.7% | 136.593 | -0.6% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.578 | 0.000 | -100.0% | 6.613 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 67.336 | 294.944 | +338.0% | 72.144 | +7.1% |
| Simulation 3 | apogee (m) | 635.636 | 554.105 | -12.8% | 627.564 | -1.3% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 635.636 | 553.752 | -12.9% | 627.210 | -1.3% |
| Simulation 3 | max velocity (m/s) | 89.514 | 90.832 | +1.5% | 89.088 | -0.5% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.514 | 90.795 | +1.4% | 89.052 | -0.5% |
| Simulation 3 | max Mach | 0.265 | 0.271 | +2.2% | 0.264 | -0.5% |
| Simulation 3 | time to apogee (s) | 14.681 | 13.696 | -6.7% | 14.569 | -0.8% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.177 | -0.2% | 14.177 | -0.2% |
| Simulation 3 | stability off rail (cal) | 4.259 | 5.680 | +33.4% | 4.354 | +2.2% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 3 | flight time (s) | 75.834 | 71.194 | -6.1% | 76.360 | +0.7% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 8.008 | 0.000 | -100.0% | 8.030 | +0.3% |
| Simulation 3 | landing distance from the pad (m) | 28.764 | 312.602 | +986.8% | 23.586 | -18.0% |
| Simulation 4 | apogee (m) | 1083.241 | 890.414 | -17.8% | 1054.194 | -2.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1083.241 | 889.368 | -17.9% | 1053.073 | -2.8% |
| Simulation 4 | max velocity (m/s) | 137.316 | 138.001 | +0.5% | 136.079 | -0.9% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.316 | 137.889 | +0.4% | 135.972 | -1.0% |
| Simulation 4 | max Mach | 0.406 | 0.410 | +1.0% | 0.402 | -0.9% |
| Simulation 4 | time to apogee (s) | 18.670 | 17.091 | -8.5% | 18.456 | -1.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.353 | -0.6% | 16.353 | -0.6% |
| Simulation 4 | stability off rail (cal) | 4.518 | 5.768 | +27.7% | 4.580 | +1.4% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.787 | +2.6% | 7.787 | +2.6% |
| Simulation 4 | flight time (s) | 105.209 | 93.842 | -10.8% | 104.701 | -0.5% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.853 | 0.000 | -100.0% | 6.973 | +1.7% |
| Simulation 4 | landing distance from the pad (m) | 104.121 | 619.569 | +495.0% | 99.724 | -4.2% |
| Simulation 5 | apogee (m) | 1221.423 | 1192.507 | -2.4% | 1199.079 | -1.8% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1221.423 | 1191.265 | -2.5% | 1197.832 | -1.9% |
| Simulation 5 | max velocity (m/s) | 133.585 | 132.788 | -0.6% | 132.760 | -0.6% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.585 | 132.678 | -0.7% | 132.650 | -0.7% |
| Simulation 5 | max Mach | 0.395 | 0.393 | -0.5% | 0.392 | -0.6% |
| Simulation 5 | time to apogee (s) | 17.077 | 16.849 | -1.3% | 16.905 | -1.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.377 | +0.1% | 32.377 | +0.1% |
| Simulation 5 | stability off rail (cal) | 4.387 | 5.075 | +15.7% | 4.403 | +0.4% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 5 | flight time (s) | 113.644 | 113.212 | -0.4% | 113.458 | -0.2% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 3.472 | 0.000 | -100.0% | 3.535 | +1.8% |
| Simulation 5 | landing distance from the pad (m) | 154.298 | 18.318 | -88.1% | 151.888 | -1.6% |
| Simulation 6 | apogee (m) | 1622.009 | 1512.613 | -6.7% | 1588.030 | -2.1% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1622.009 | 1510.462 | -6.9% | 1585.799 | -2.2% |
| Simulation 6 | max velocity (m/s) | 160.181 | 159.125 | -0.7% | 158.858 | -0.8% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.181 | 158.935 | -0.8% | 158.670 | -0.9% |
| Simulation 6 | max Mach | 0.476 | 0.477 | +0.1% | 0.472 | -0.8% |
| Simulation 6 | time to apogee (s) | 18.902 | 18.129 | -4.1% | 18.648 | -1.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.634 | -0.0% | 32.634 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.022 | 4.845 | +60.3% | 3.029 | +0.2% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 9.960 | +34.1% | 9.960 | +34.1% |
| Simulation 6 | flight time (s) | 139.685 | 133.958 | -4.1% | 138.678 | -0.7% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 11.494 | 0.000 | -100.0% | 11.612 | +1.0% |
| Simulation 6 | landing distance from the pad (m) | 636.586 | 163.191 | -74.4% | 644.925 | +1.3% |
| Simulation 7 | apogee (m) | 1409.425 | 1355.462 | -3.8% | 1381.469 | -2.0% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1409.425 | 1353.573 | -4.0% | 1379.562 | -2.1% |
| Simulation 7 | max velocity (m/s) | 138.564 | 137.692 | -0.6% | 137.360 | -0.9% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.564 | 137.537 | -0.7% | 137.206 | -1.0% |
| Simulation 7 | max Mach | 0.410 | 0.409 | -0.4% | 0.407 | -0.9% |
| Simulation 7 | time to apogee (s) | 18.873 | 18.451 | -2.2% | 18.660 | -1.1% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.071 | -0.1% | 20.071 | -0.1% |
| Simulation 7 | stability off rail (cal) | 3.973 | 5.004 | +26.0% | 3.995 | +0.6% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 7 | flight time (s) | 127.069 | 124.764 | -1.8% | 126.314 | -0.6% |
| Simulation 7 | peak AoA in the 2 s after rail exit (deg) | 5.486 | 0.000 | -100.0% | 5.690 | +3.7% |
| Simulation 7 | landing distance from the pad (m) | 92.892 | 167.499 | +80.3% | 96.039 | +3.4% |
| Simulation 8 | apogee (m) | 1637.692 | 1597.199 | -2.5% | 1603.372 | -2.1% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1637.692 | 1594.629 | -2.6% | 1600.794 | -2.3% |
| Simulation 8 | max velocity (m/s) | 181.079 | 180.033 | -0.6% | 180.036 | -0.6% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.079 | 179.795 | -0.7% | 179.798 | -0.7% |
| Simulation 8 | max Mach | 0.535 | 0.532 | -0.5% | 0.532 | -0.6% |
| Simulation 8 | time to apogee (s) | 18.273 | 18.000 | -1.5% | 18.044 | -1.3% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.634 | -0.0% | 32.634 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.153 | 4.845 | +16.6% | 4.177 | +0.6% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 8 | flight time (s) | 139.571 | 138.535 | -0.7% | 138.749 | -0.6% |
| Simulation 8 | peak AoA in the 2 s after rail exit (deg) | 3.470 | 0.000 | -100.0% | 3.507 | +1.1% |
| Simulation 8 | landing distance from the pad (m) | 194.849 | 53.594 | -72.5% | 195.038 | +0.1% |

# tube_fin_rocket

OpenRocket 23.09 — 1 stage(s); import warnings: 5.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Paper" (1121.2924380000002 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: Body tube: the body tube is its own motor mount; imported as a massless inner tube of its bore (24.1 mm)

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [D12-7] | 0.076 | 0.077 | +0.2% | 0.4528 | 0.4529 | 0.003 | 0.055 | 0.055 | 0.4163 | 0.4165 |

## Static aerodynamics, α = 0° (configuration [D12-7], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.4966 | 0.4966 | +0.000 | 39.847 | 39.847 | +0.0% | 1.7931 | 1.7977 | +0.3% | 0.636/1.036/0.121 | 1.676/0.000/0.121 |
| 0.30 | 0.4966 | 0.4966 | +0.000 | 39.847 | 39.847 | +0.0% | 1.7811 | 1.7867 | +0.3% | 0.631/1.018/0.132 | 1.655/0.000/0.132 |
| 0.50 | 0.4966 | 0.4966 | +0.000 | 39.847 | 39.847 | +0.0% | 1.8140 | 1.8200 | +0.3% | 0.621/1.041/0.152 | 1.667/0.000/0.152 |
| 0.80 | 0.4785 | 0.4966 | +0.730 | 39.847 | 39.847 | +0.0% | 1.9104 | 1.9169 | +0.3% | 0.596/1.111/0.203 | 1.714/0.000/0.203 |
| 0.90 | 0.4785 | 0.4966 | +0.730 | 39.847 | 39.847 | +0.0% | 1.9546 | 1.9673 | +0.6% | 0.585/1.144/0.225 | 1.736/0.006/0.225 |
| 1.00 | 0.4785 | 0.4966 | +0.730 | 39.847 | 39.847 | +0.0% | 1.9860 | 2.0349 | +2.5% | 0.554/1.182/0.250 | 1.743/0.042/0.250 |
| 1.20 | 0.4785 | 0.4966 | +0.730 | 39.847 | 39.847 | +0.0% | 2.2060 | 1.9848 | -10.0% | 0.506/1.492/0.208 | 1.729/0.047/0.208 |
| 1.50 | 0.4785 | 0.4966 | +0.730 | 39.847 | 39.847 | +0.0% | 1.8244 | 1.9247 | +5.5% | 0.453/1.205/0.167 | 1.714/0.044/0.167 |
| 2.00 | 0.3878 | 0.4949 | +4.320 | 39.847 | 40.049 | +0.5% | 1.5839 | 1.8316 | +15.6% | 0.370/1.089/0.125 | 1.663/0.043/0.125 |
| 3.00 | 0.4992 | 0.4879 | -0.455 | 39.847 | 41.144 | +3.3% | 1.3317 | 1.6785 | +26.0% | 0.243/1.005/0.083 | 1.556/0.039/0.083 |

## Static aerodynamics, α = 2° (configuration [D12-7], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.4918 | 0.4927 | +0.040 | 40.906 | 40.687 | -0.5% | 1.8137 | 1.8183 | +0.3% | 0.636/1.036/0.121 | 1.696/0.000/0.123 |
| 0.30 | 0.4918 | 0.4927 | +0.040 | 40.906 | 40.687 | -0.5% | 1.8016 | 1.8072 | +0.3% | 0.631/1.018/0.132 | 1.674/0.000/0.133 |
| 0.50 | 0.4918 | 0.4927 | +0.040 | 40.906 | 40.687 | -0.5% | 1.8348 | 1.8409 | +0.3% | 0.621/1.041/0.152 | 1.687/0.000/0.154 |
| 0.80 | 0.4741 | 0.4925 | +0.742 | 40.906 | 40.737 | -0.4% | 1.9323 | 1.9389 | +0.3% | 0.596/1.111/0.203 | 1.733/0.000/0.206 |
| 0.90 | 0.4741 | 0.4925 | +0.741 | 40.906 | 40.742 | -0.4% | 1.9770 | 1.9899 | +0.6% | 0.585/1.144/0.225 | 1.756/0.006/0.228 |
| 1.00 | 0.4741 | 0.4925 | +0.740 | 40.906 | 40.744 | -0.4% | 2.0088 | 2.0582 | +2.5% | 0.554/1.182/0.250 | 1.763/0.043/0.253 |
| 1.20 | 0.4741 | 0.4919 | +0.718 | 40.906 | 40.865 | -0.1% | 2.2314 | 2.0075 | -10.0% | 0.506/1.492/0.208 | 1.749/0.048/0.211 |
| 1.50 | 0.4741 | 0.4914 | +0.696 | 40.906 | 40.986 | +0.2% | 1.8454 | 1.9468 | +5.5% | 0.453/1.205/0.167 | 1.734/0.044/0.169 |
| 2.00 | 0.3858 | 0.4898 | +4.194 | 40.906 | 41.190 | +0.7% | 1.6021 | 1.8526 | +15.6% | 0.370/1.089/0.125 | 1.682/0.044/0.126 |
| 3.00 | 0.4942 | 0.4830 | -0.453 | 40.906 | 42.290 | +3.4% | 1.3470 | 1.6977 | +26.0% | 0.243/1.005/0.083 | 1.574/0.040/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4441 \| 0.4488 | 0.0010 \| 0.0000 | 0.1317 \| 0.1317 | 0.1970 \| 1.1817 | 0.0220 \| 0.0245 | 0.7959 \| 1.7867 |
| 0.90 | 0.4119 \| 0.4162 | 0.0010 \| 0.0060 | 0.2253 \| 0.2253 | 0.2156 \| 1.2936 | 0.0226 \| 0.0261 | 0.8764 \| 1.9673 |
| 1.00 | 0.3899 \| 0.3941 | 0.0010 \| 0.0422 | 0.2500 \| 0.2500 | 0.2204 \| 1.3220 | 0.0228 \| 0.0266 | 0.8842 \| 2.0349 |
| 1.20 | 0.3559 \| 0.3597 | 0.0378 \| 0.0470 | 0.2083 \| 0.2083 | 0.2620 \| 1.3426 | 0.0319 \| 0.0271 | 0.8959 \| 1.9848 |
| 2.00 | 0.2606 \| 0.2633 | 0.0003 \| 0.0434 | 0.1250 \| 0.1250 | 0.1970 \| 1.3718 | 0.0163 \| 0.0281 | 0.5991 \| 1.8316 |
| 3.00 | 0.1711 \| 0.1729 | 0.0002 \| 0.0394 | 0.0833 \| 0.0833 | 0.1774 \| 1.3544 | 0.0126 \| 0.0284 | 0.4446 \| 1.6785 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.921 | 283.777 | +0.3% | 283.777 | +0.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.921 | 282.324 | -0.2% | 282.324 | -0.2% |
| Simulation 1 | max velocity (m/s) | 119.334 | 120.118 | +0.7% | 120.118 | +0.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.334 | 119.227 | -0.1% | 119.227 | -0.1% |
| Simulation 1 | max Mach | 0.351 | 0.354 | +0.7% | 0.354 | +0.7% |
| Simulation 1 | time to apogee (s) | 5.901 | 5.928 | +0.4% | 5.928 | +0.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.579 | +0.2% | 18.579 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.883 | 1.865 | -1.0% | 1.865 | -1.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.904 | 3.883 | -0.5% | 3.883 | -0.5% |
| Simulation 1 | flight time (s) | 75.440 | 71.876 | -4.7% | 71.876 | -4.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.294 | 281.071 | -0.4% | 283.296 | +0.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.294 | 279.628 | -0.9% | 281.845 | -0.2% |
| Simulation 1 | max velocity (m/s) | 119.241 | 119.925 | +0.6% | 120.031 | +0.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.241 | 119.033 | -0.2% | 119.140 | -0.1% |
| Simulation 1 | max Mach | 0.351 | 0.354 | +0.7% | 0.354 | +0.7% |
| Simulation 1 | time to apogee (s) | 5.926 | 5.892 | -0.6% | 5.928 | +0.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.578 | +0.2% | 18.578 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.386 | 1.865 | +34.6% | 1.404 | +1.3% |
| Simulation 1 | ground-hit velocity (m/s) | 3.867 | 4.368 | +13.0% | 4.368 | +13.0% |
| Simulation 1 | flight time (s) | 75.532 | 71.026 | -6.0% | 76.140 | +0.8% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.057 | 0.000 | -100.0% | 6.145 | +1.4% |
| Simulation 1 | landing distance from the pad (m) | 129.595 | 88.941 | -31.4% | 144.077 | +11.2% |

# two_stage

OpenRocket 23.09 — 2 stage(s); import warnings: 10.

- import: material "Paper, kraft glassine, LOC tube avg" (855.2 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Paper, kraft, LOC coupler avg" (789.6 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Birch" (680.8 kg/m³) is not in the model's table: using Birch plywood (630) and scaling the part masses to match
- import: material "Nylon fabric, ripstop, 1.9 oz actual" (0.0589 kg/m²) is not in the model's table: using Ripstop nylon (0.067) and scaling the part masses to match
- import: material "Paper, kraft, LOC coupler stiffener avg" (603.3 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Delrin" (1420 kg/m³) is not in the model's table: using Blue tube (1300) and scaling the part masses to match
- import: material "Nylon Paracord, 110 lb, 1/16 in. dia." (0.0016 kg/m) is not in the model's table: using Nylon elastic cord (2 mm, 1/16 in) (0.0018) and scaling the part masses to match
- import: material "[material:Aircraft plywood (LOC)]" (724.9956534840001 kg/m³) is not in the model's table: using Aircraft plywood (630) and scaling the part masses to match
- import: material "Plywood, Baltic birch, bulk" (680 kg/m³) is not in the model's table: using Birch plywood (630) and scaling the part masses to match
- import: stage 1 separation at the ignition of the upper stage is approximated by burnout

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [H148R-0; H148R-0] | 2.574 | 2.572 | -0.1% | 1.3302 | 1.3306 | 0.004 | 2.279 | 2.277 | 1.2878 | 1.2882 |
| [I59WN-P; I357T-14] | 2.793 | 2.791 | -0.1% | 1.3300 | 1.3304 | 0.004 | 2.341 | 2.339 | 1.2861 | 1.2865 |

## Static aerodynamics, α = 0° (configuration [H148R-0; H148R-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.5404 | 1.5404 | +0.000 | 28.592 | 28.592 | -0.0% | 0.8769 | 1.0064 | +14.8% | 0.416/0.339/0.121 | 0.885/0.000/0.121 |
| 0.30 | 1.5423 | 1.5423 | +0.000 | 29.064 | 29.064 | +0.0% | 0.8946 | 1.0215 | +14.2% | 0.413/0.350/0.132 | 0.890/0.000/0.132 |
| 0.50 | 1.5463 | 1.5463 | +0.000 | 30.105 | 30.105 | -0.0% | 0.9292 | 1.0502 | +13.0% | 0.406/0.370/0.152 | 0.898/0.000/0.152 |
| 0.80 | 1.5640 | 1.5640 | +0.000 | 33.435 | 33.435 | +0.0% | 1.0142 | 1.1235 | +10.8% | 0.390/0.421/0.203 | 0.920/0.000/0.203 |
| 0.90 | 1.5735 | 1.5735 | +0.000 | 35.450 | 35.450 | -0.0% | 1.0520 | 1.1700 | +11.2% | 0.383/0.444/0.225 | 0.931/0.013/0.225 |
| 1.00 | 1.5830 | 1.5892 | +0.061 | 37.659 | 52.047 | +38.2% | 1.0822 | 1.3127 | +21.3% | 0.363/0.470/0.250 | 0.970/0.093/0.250 |
| 1.20 | 1.5824 | 1.6006 | +0.180 | 34.995 | 48.145 | +37.6% | 1.0695 | 1.3454 | +25.8% | 0.331/0.530/0.208 | 1.033/0.104/0.208 |
| 1.50 | 1.4791 | 1.5705 | +0.900 | 16.507 | 32.675 | +97.9% | 0.9824 | 1.2631 | +28.6% | 0.297/0.519/0.167 | 1.000/0.097/0.167 |
| 2.00 | 1.3977 | 1.5136 | +1.140 | 11.364 | 22.284 | +96.1% | 0.9115 | 1.1381 | +24.9% | 0.242/0.544/0.125 | 0.923/0.090/0.125 |
| 3.00 | 1.2733 | 1.3550 | +0.804 | 7.735 | 15.471 | +100.0% | 0.8024 | 0.9773 | +21.8% | 0.159/0.560/0.083 | 0.812/0.082/0.083 |

## Static aerodynamics, α = 2° (configuration [H148R-0; H148R-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.5258 | 1.5290 | +0.032 | 29.527 | 29.320 | -0.7% | 0.8869 | 1.0179 | +14.8% | 0.416/0.339/0.121 | 0.895/0.000/0.123 |
| 0.30 | 1.5278 | 1.5302 | +0.024 | 29.999 | 29.843 | -0.5% | 0.9049 | 1.0333 | +14.2% | 0.413/0.350/0.132 | 0.900/0.000/0.133 |
| 0.50 | 1.5322 | 1.5345 | +0.023 | 31.040 | 30.888 | -0.5% | 0.9398 | 1.0623 | +13.0% | 0.406/0.370/0.152 | 0.908/0.000/0.154 |
| 0.80 | 1.5507 | 1.5528 | +0.020 | 34.369 | 34.222 | -0.4% | 1.0259 | 1.1364 | +10.8% | 0.390/0.421/0.203 | 0.931/0.000/0.206 |
| 0.90 | 1.5607 | 1.5627 | +0.019 | 36.385 | 36.239 | -0.4% | 1.0640 | 1.1834 | +11.2% | 0.383/0.444/0.225 | 0.942/0.013/0.228 |
| 1.00 | 1.5708 | 1.5815 | +0.106 | 38.599 | 52.837 | +36.9% | 1.0946 | 1.3278 | +21.3% | 0.363/0.470/0.250 | 0.981/0.094/0.253 |
| 1.20 | 1.5695 | 1.5910 | +0.211 | 36.047 | 49.051 | +36.1% | 1.0818 | 1.3608 | +25.8% | 0.331/0.530/0.208 | 1.045/0.105/0.211 |
| 1.50 | 1.4619 | 1.5557 | +0.924 | 17.817 | 33.739 | +89.4% | 0.9937 | 1.2776 | +28.6% | 0.297/0.519/0.167 | 1.011/0.098/0.169 |
| 2.00 | 1.3785 | 1.4947 | +1.144 | 12.518 | 23.322 | +86.3% | 0.9220 | 1.1511 | +24.9% | 0.242/0.544/0.125 | 0.934/0.091/0.126 |
| 3.00 | 1.2611 | 1.3404 | +0.781 | 8.860 | 16.381 | +84.9% | 0.8116 | 0.9885 | +21.8% | 0.159/0.560/0.083 | 0.821/0.083/0.084 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3049 \| 0.3086 | 0.0015 \| 0.0000 | 0.1317 \| 0.1317 | 0.1512 \| 0.5497 | 0.0014 \| 0.0315 | 0.5908 \| 1.0215 |
| 0.90 | 0.2828 \| 0.2862 | 0.0015 \| 0.0133 | 0.2253 \| 0.2253 | 0.1789 \| 0.5909 | 0.0028 \| 0.0542 | 0.6913 \| 1.1700 |
| 1.00 | 0.2677 \| 0.2710 | 0.0015 \| 0.0932 | 0.2500 \| 0.2500 | 0.1856 \| 0.6367 | 0.0031 \| 0.0619 | 0.7079 \| 1.3127 |
| 1.20 | 0.2443 \| 0.2473 | 0.0382 \| 0.1038 | 0.2083 \| 0.2083 | 0.1903 \| 0.7075 | 0.0039 \| 0.0783 | 0.6850 \| 1.3454 |
| 2.00 | 0.1789 \| 0.1811 | 0.0004 \| 0.0900 | 0.1250 \| 0.1250 | 0.1974 \| 0.6730 | 0.0075 \| 0.0690 | 0.5092 \| 1.1381 |
| 3.00 | 0.1174 \| 0.1189 | 0.0003 \| 0.0821 | 0.0833 \| 0.0833 | 0.1945 \| 0.6245 | 0.0089 \| 0.0685 | 0.4044 \| 0.9773 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 678.667 | 639.203 | -5.8% | 639.203 | -5.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 678.667 | 638.207 | -6.0% | 638.207 | -6.0% |
| Simulation 1 | max velocity (m/s) | 158.852 | 154.760 | -2.6% | 154.760 | -2.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 158.852 | 154.476 | -2.8% | 154.476 | -2.8% |
| Simulation 1 | max Mach | 0.468 | 0.456 | -2.6% | 0.456 | -2.6% |
| Simulation 1 | time to apogee (s) | 11.089 | 10.690 | -3.6% | 10.690 | -3.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.777 | -0.5% | 19.777 | -0.5% |
| Simulation 1 | stability off rail (cal) | 2.185 | 2.166 | -0.9% | 2.166 | -0.9% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 5.919 | -0.3% | 5.919 | -0.3% |
| Simulation 1 | flight time (s) | 63.426 | 62.885 | -0.9% | 62.875 | -0.9% |
| Simulation 2 | apogee (m) | 1382.508 | 1318.594 | -4.6% | 1318.594 | -4.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1382.508 | 1313.866 | -5.0% | 1313.866 | -5.0% |
| Simulation 2 | max velocity (m/s) | 175.716 | 171.365 | -2.5% | 171.365 | -2.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.716 | 170.988 | -2.7% | 170.988 | -2.7% |
| Simulation 2 | max Mach | 0.518 | 0.505 | -2.5% | 0.505 | -2.5% |
| Simulation 2 | time to apogee (s) | 16.250 | 15.897 | -2.2% | 15.897 | -2.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.309 | +0.3% | 15.309 | +0.3% |
| Simulation 2 | stability off rail (cal) | 2.128 | 2.118 | -0.5% | 2.118 | -0.5% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.042 | -0.3% | 6.042 | -0.3% |
| Simulation 2 | flight time (s) | 102.068 | 102.043 | -0.0% | 102.043 | -0.0% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 652.231 | 630.080 | -3.4% | 636.726 | -2.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 652.231 | 629.094 | -3.5% | 635.733 | -2.5% |
| Simulation 1 | max velocity (m/s) | 153.112 | 154.629 | +1.0% | 154.654 | +1.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 153.112 | 154.344 | +0.8% | 154.370 | +0.8% |
| Simulation 1 | max Mach | 0.452 | 0.456 | +1.0% | 0.456 | +0.9% |
| Simulation 1 | time to apogee (s) | 10.995 | 10.600 | -3.6% | 10.700 | -2.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.776 | -0.6% | 19.776 | -0.6% |
| Simulation 1 | stability off rail (cal) | 1.845 | 2.166 | +17.4% | 1.843 | -0.1% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 6.248 | +5.2% | 6.248 | +5.2% |
| Simulation 1 | flight time (s) | 61.501 | 62.450 | +1.5% | 62.868 | +2.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 5.513 | 0.000 | -100.0% | 5.770 | +4.7% |
| Simulation 1 | landing distance from the pad (m) | 31.800 | 22.569 | -29.0% | 46.132 | +45.1% |
| Simulation 2 | apogee (m) | 1376.065 | 1277.697 | -7.1% | 1313.219 | -4.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1376.065 | 1273.037 | -7.5% | 1308.501 | -4.9% |
| Simulation 2 | max velocity (m/s) | 175.580 | 171.225 | -2.5% | 171.271 | -2.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.580 | 170.847 | -2.7% | 170.894 | -2.7% |
| Simulation 2 | max Mach | 0.518 | 0.506 | -2.4% | 0.506 | -2.5% |
| Simulation 2 | time to apogee (s) | 16.257 | 15.594 | -4.1% | 15.910 | -2.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.309 | +0.3% | 15.309 | +0.3% |
| Simulation 2 | stability off rail (cal) | 1.700 | 2.118 | +24.6% | 1.711 | +0.6% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.364 | +5.0% | 6.364 | +5.0% |
| Simulation 2 | flight time (s) | 102.421 | 99.918 | -2.4% | 101.907 | -0.5% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.199 | 0.000 | -100.0% | 7.437 | +3.3% |
| Simulation 2 | landing distance from the pad (m) | 33.611 | 187.799 | +458.7% | 55.150 | +64.1% |

## Summary

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ (M≤2) | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +1.878 | +99.9% | +28.1% | -7.7% | -1.9% |
| pods_powered | +40.216 | +113.2% | +23.8% | +163.3% | +38.7% |
| pods_winglets | +1.488 | +136.0% | +12.3% | -6.2% | -2.0% |
| simple_conical_nose | +1.022 | +94.5% | -13.0% | -4.4% | -1.0% |
| simple_model_rocket | +1.176 | +94.5% | +14.8% | -4.2% | -1.0% |
| spaceport_final | +1.786 | +112.4% | +29.2% | -4.3% | -2.8% |
| spaceport_subscale_rev4 | +2.191 | +104.9% | +30.0% | -2.7% | -1.0% |
| tube_fin_rocket | +4.320 | +3.9% | -33.0% | +0.3% | +0.7% |
| two_stage | +1.144 | +100.4% | +29.9% | -5.8% | -2.6% |
