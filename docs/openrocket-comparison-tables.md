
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
| 0.10 | 1.2037 | 1.2259 | +0.391 | 14.631 | 18.277 | +24.9% | 0.8018 | 0.7398 | -7.7% | 0.514/0.167/0.121 | 0.692/0.000/0.048 |
| 0.30 | 1.2047 | 1.2265 | +0.386 | 14.711 | 18.377 | +24.9% | 0.8148 | 0.7357 | -9.7% | 0.509/0.174/0.132 | 0.685/0.000/0.051 |
| 0.50 | 1.2066 | 1.2266 | +0.353 | 14.879 | 18.612 | +25.1% | 0.8388 | 0.7425 | -11.5% | 0.501/0.185/0.152 | 0.686/0.000/0.056 |
| 0.80 | 1.2161 | 1.2229 | +0.121 | 15.327 | 19.387 | +26.5% | 0.8969 | 0.7712 | -14.0% | 0.481/0.212/0.203 | 0.692/0.000/0.079 |
| 0.90 | 1.2208 | 1.2242 | +0.060 | 15.543 | 19.695 | +26.7% | 0.9224 | 0.8007 | -13.2% | 0.472/0.225/0.225 | 0.694/0.003/0.104 |
| 1.00 | 1.2260 | 1.2118 | -0.251 | 15.802 | 19.747 | +25.0% | 0.9359 | 0.9397 | +0.4% | 0.447/0.239/0.250 | 0.708/0.022/0.210 |
| 1.20 | 1.2347 | 1.2652 | +0.539 | 16.230 | 24.350 | +50.0% | 0.9030 | 0.9975 | +10.5% | 0.408/0.286/0.208 | 0.729/0.044/0.225 |
| 1.50 | 1.2198 | 1.2647 | +0.793 | 14.443 | 23.388 | +61.9% | 0.7947 | 0.9104 | +14.6% | 0.366/0.262/0.167 | 0.682/0.040/0.188 |
| 2.00 | 1.1457 | 1.2002 | +0.963 | 10.032 | 17.941 | +78.8% | 0.7008 | 0.7893 | +12.6% | 0.299/0.277/0.125 | 0.605/0.040/0.145 |
| 3.00 | 1.0340 | 1.1042 | +1.239 | 6.918 | 13.047 | +88.6% | 0.5684 | 0.6284 | +10.5% | 0.196/0.289/0.083 | 0.501/0.037/0.090 |

## Static aerodynamics, α = 2° (configuration [H669-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.1721 | 1.2038 | +0.560 | 15.823 | 19.237 | +21.6% | 0.8110 | 0.7483 | -7.7% | 0.514/0.167/0.121 | 0.699/0.000/0.049 |
| 0.30 | 1.1731 | 1.2036 | +0.539 | 15.904 | 19.381 | +21.9% | 0.8241 | 0.7442 | -9.7% | 0.509/0.174/0.132 | 0.693/0.000/0.051 |
| 0.50 | 1.1752 | 1.2034 | +0.498 | 16.072 | 19.640 | +22.2% | 0.8484 | 0.7510 | -11.5% | 0.501/0.185/0.152 | 0.694/0.000/0.057 |
| 0.80 | 1.1849 | 1.2008 | +0.280 | 16.520 | 20.419 | +23.6% | 0.9072 | 0.7800 | -14.0% | 0.481/0.212/0.203 | 0.700/0.000/0.080 |
| 0.90 | 1.1897 | 1.2023 | +0.222 | 16.736 | 20.728 | +23.9% | 0.9330 | 0.8099 | -13.2% | 0.472/0.225/0.225 | 0.702/0.003/0.105 |
| 1.00 | 1.1951 | 1.1905 | -0.080 | 17.000 | 20.780 | +22.2% | 0.9466 | 0.9505 | +0.4% | 0.447/0.239/0.250 | 0.716/0.022/0.212 |
| 1.20 | 1.2049 | 1.2433 | +0.677 | 17.524 | 25.513 | +45.6% | 0.9134 | 1.0090 | +10.5% | 0.408/0.286/0.208 | 0.737/0.045/0.228 |
| 1.50 | 1.1907 | 1.2397 | +0.864 | 15.957 | 24.713 | +54.9% | 0.8039 | 0.9208 | +14.6% | 0.366/0.262/0.167 | 0.690/0.041/0.190 |
| 2.00 | 1.1120 | 1.1723 | +1.063 | 11.412 | 19.256 | +68.7% | 0.7089 | 0.7983 | +12.6% | 0.299/0.277/0.125 | 0.612/0.040/0.147 |
| 3.00 | 1.0053 | 1.0756 | +1.242 | 8.275 | 14.366 | +73.6% | 0.5750 | 0.6356 | +10.5% | 0.196/0.289/0.083 | 0.507/0.038/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4141 \| 0.3356 | 0.0010 \| 0.0000 | 0.1317 \| 0.0509 | 0.0878 \| 0.2990 | 0.0023 \| 0.0502 | 0.6369 \| 0.7357 |
| 0.90 | 0.3840 \| 0.3112 | 0.0010 \| 0.0028 | 0.2253 \| 0.1037 | 0.1011 \| 0.3105 | 0.0044 \| 0.0726 | 0.7158 \| 0.8007 |
| 1.00 | 0.3636 \| 0.2946 | 0.0010 \| 0.0221 | 0.2500 \| 0.2100 | 0.1038 \| 0.3338 | 0.0049 \| 0.0793 | 0.7233 \| 0.9397 |
| 1.20 | 0.3318 \| 0.2689 | 0.0378 \| 0.0440 | 0.2083 \| 0.2250 | 0.1043 \| 0.3680 | 0.0061 \| 0.0916 | 0.6883 \| 0.9975 |
| 2.00 | 0.2429 \| 0.1969 | 0.0003 \| 0.0396 | 0.1250 \| 0.1450 | 0.1032 \| 0.3402 | 0.0115 \| 0.0676 | 0.4829 \| 0.7893 |
| 3.00 | 0.1595 \| 0.1292 | 0.0002 \| 0.0371 | 0.0833 \| 0.0900 | 0.0982 \| 0.3086 | 0.0154 \| 0.0634 | 0.3566 \| 0.6284 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 593.509 | 614.002 | +3.5% | 614.002 | +3.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 593.509 | 613.662 | +3.4% | 613.662 | +3.4% |
| Simulation 1 | max velocity (m/s) | 135.494 | 135.661 | +0.1% | 135.661 | +0.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.494 | 135.604 | +0.1% | 135.604 | +0.1% |
| Simulation 1 | max Mach | 0.398 | 0.399 | +0.1% | 0.399 | +0.1% |
| Simulation 1 | time to apogee (s) | 10.329 | 10.540 | +2.0% | 10.540 | +2.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.309 | +0.7% | 53.309 | +0.7% |
| Simulation 1 | stability off rail (cal) | 4.465 | 4.819 | +7.9% | 4.819 | +7.9% |
| Simulation 1 | ground-hit velocity (m/s) | 4.171 | 4.185 | +0.3% | 4.185 | +0.3% |
| Simulation 1 | flight time (s) | 61.761 | 66.221 | +7.2% | 66.221 | +7.2% |
| Simulation 2 | apogee (m) | 698.305 | 726.714 | +4.1% | 726.714 | +4.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 698.305 | 724.791 | +3.8% | 724.791 | +3.8% |
| Simulation 2 | max velocity (m/s) | 140.840 | 141.953 | +0.8% | 141.953 | +0.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.840 | 141.724 | +0.6% | 141.724 | +0.6% |
| Simulation 2 | max Mach | 0.414 | 0.418 | +0.8% | 0.418 | +0.8% |
| Simulation 2 | time to apogee (s) | 11.440 | 11.717 | +2.4% | 11.717 | +2.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.216 | +0.3% | 29.216 | +0.3% |
| Simulation 2 | stability off rail (cal) | 4.309 | 4.675 | +8.5% | 4.675 | +8.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.198 | 4.177 | -0.5% | 4.177 | -0.5% |
| Simulation 2 | flight time (s) | 68.955 | 72.303 | +4.9% | 72.303 | +4.9% |
| Simulation 3 | apogee (m) | 2225.034 | 2347.427 | +5.5% | 2347.427 | +5.5% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2225.034 | 2346.253 | +5.4% | 2346.253 | +5.4% |
| Simulation 3 | max velocity (m/s) | 388.659 | 390.182 | +0.4% | 390.182 | +0.4% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.659 | 389.491 | +0.2% | 389.491 | +0.2% |
| Simulation 3 | max Mach | 1.147 | 1.152 | +0.4% | 1.152 | +0.4% |
| Simulation 3 | time to apogee (s) | 17.402 | 18.047 | +3.7% | 18.047 | +3.7% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.016 | +0.5% | 54.016 | +0.5% |
| Simulation 3 | stability off rail (cal) | 3.276 | 3.642 | +11.2% | 3.642 | +11.2% |
| Simulation 3 | ground-hit velocity (m/s) | 4.509 | 4.430 | -1.8% | 4.430 | -1.8% |
| Simulation 3 | flight time (s) | 129.558 | 136.984 | +5.7% | 136.996 | +5.7% |
| Simulation 4 | apogee (m) | 898.191 | 944.398 | +5.1% | 944.398 | +5.1% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 898.191 | 943.756 | +5.1% | 943.756 | +5.1% |
| Simulation 4 | max velocity (m/s) | 190.929 | 191.364 | +0.2% | 191.364 | +0.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.929 | 191.247 | +0.2% | 191.247 | +0.2% |
| Simulation 4 | max Mach | 0.561 | 0.563 | +0.3% | 0.563 | +0.3% |
| Simulation 4 | time to apogee (s) | 12.219 | 12.579 | +3.0% | 12.579 | +3.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.166 | +0.8% | 63.166 | +0.8% |
| Simulation 4 | stability off rail (cal) | 4.207 | 4.557 | +8.3% | 4.557 | +8.3% |
| Simulation 4 | ground-hit velocity (m/s) | 4.139 | 4.228 | +2.1% | 4.228 | +2.1% |
| Simulation 4 | flight time (s) | 76.647 | 81.418 | +6.2% | 81.467 | +6.3% |
| Simulation 5 | apogee (m) | 1159.623 | 1235.024 | +6.5% | 1235.024 | +6.5% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1159.623 | 1233.928 | +6.4% | 1233.928 | +6.4% |
| Simulation 5 | max velocity (m/s) | 242.545 | 243.650 | +0.5% | 243.650 | +0.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.545 | 243.449 | +0.4% | 243.449 | +0.4% |
| Simulation 5 | max Mach | 0.713 | 0.716 | +0.5% | 0.716 | +0.5% |
| Simulation 5 | time to apogee (s) | 13.462 | 13.975 | +3.8% | 13.975 | +3.8% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.675 | +0.4% | 69.675 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.940 | 4.287 | +8.8% | 4.287 | +8.8% |
| Simulation 5 | ground-hit velocity (m/s) | 4.291 | 4.286 | -0.1% | 4.286 | -0.1% |
| Simulation 5 | flight time (s) | 87.043 | 93.658 | +7.6% | 93.581 | +7.5% |
| Simulation 6 | apogee (m) | 227.408 | 230.607 | +1.4% | 230.607 | +1.4% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 227.408 | 229.927 | +1.1% | 229.927 | +1.1% |
| Simulation 6 | max velocity (m/s) | 58.536 | 58.788 | +0.4% | 58.788 | +0.4% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.536 | 58.716 | +0.3% | 58.716 | +0.3% |
| Simulation 6 | max Mach | 0.172 | 0.173 | +0.5% | 0.173 | +0.5% |
| Simulation 6 | time to apogee (s) | 7.310 | 7.390 | +1.1% | 7.390 | +1.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.915 | +0.0% | 18.915 | +0.0% |
| Simulation 6 | stability off rail (cal) | 4.865 | 5.232 | +7.5% | 5.232 | +7.5% |
| Simulation 6 | ground-hit velocity (m/s) | 4.080 | 4.091 | +0.3% | 4.091 | +0.3% |
| Simulation 6 | flight time (s) | 45.225 | 47.588 | +5.2% | 47.588 | +5.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 592.769 | 613.382 | +3.5% | 613.792 | +3.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 592.769 | 613.041 | +3.4% | 613.451 | +3.5% |
| Simulation 1 | max velocity (m/s) | 135.384 | 135.637 | +0.2% | 135.644 | +0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.384 | 135.580 | +0.1% | 135.588 | +0.2% |
| Simulation 1 | max Mach | 0.398 | 0.399 | +0.2% | 0.399 | +0.2% |
| Simulation 1 | time to apogee (s) | 10.321 | 10.533 | +2.1% | 10.540 | +2.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.309 | +0.7% | 53.309 | +0.7% |
| Simulation 1 | stability off rail (cal) | 3.923 | 4.819 | +22.8% | 4.402 | +12.2% |
| Simulation 1 | ground-hit velocity (m/s) | 4.194 | 4.639 | +10.6% | 4.639 | +10.6% |
| Simulation 1 | flight time (s) | 63.856 | 66.258 | +3.8% | 66.241 | +3.7% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 2.104 | 0.000 | -100.0% | 2.149 | +2.1% |
| Simulation 1 | landing distance from the pad (m) | 96.648 | 78.866 | -18.4% | 100.549 | +4.0% |
| Simulation 2 | apogee (m) | 697.096 | 723.420 | +3.8% | 725.682 | +4.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 697.096 | 721.503 | +3.5% | 723.760 | +3.8% |
| Simulation 2 | max velocity (m/s) | 140.823 | 141.896 | +0.8% | 141.903 | +0.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.823 | 141.667 | +0.6% | 141.674 | +0.6% |
| Simulation 2 | max Mach | 0.414 | 0.418 | +0.8% | 0.418 | +0.8% |
| Simulation 2 | time to apogee (s) | 11.436 | 11.685 | +2.2% | 11.719 | +2.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.215 | +0.3% | 29.215 | +0.3% |
| Simulation 2 | stability off rail (cal) | 3.362 | 4.675 | +39.1% | 3.949 | +17.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.167 | 4.631 | +11.2% | 4.631 | +11.2% |
| Simulation 2 | flight time (s) | 68.538 | 72.240 | +5.4% | 72.333 | +5.5% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 3.899 | 0.000 | -100.0% | 3.916 | +0.4% |
| Simulation 2 | landing distance from the pad (m) | 70.863 | 27.118 | -61.7% | 77.018 | +8.7% |
| Simulation 3 | apogee (m) | 2224.077 | 2344.565 | +5.4% | 2346.470 | +5.5% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.077 | 2343.403 | +5.4% | 2345.301 | +5.5% |
| Simulation 3 | max velocity (m/s) | 388.616 | 390.132 | +0.4% | 390.148 | +0.4% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.616 | 389.443 | +0.2% | 389.458 | +0.2% |
| Simulation 3 | max Mach | 1.147 | 1.152 | +0.4% | 1.152 | +0.4% |
| Simulation 3 | time to apogee (s) | 17.379 | 18.032 | +3.8% | 18.047 | +3.8% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.016 | +0.5% | 54.016 | +0.5% |
| Simulation 3 | stability off rail (cal) | 2.734 | 3.642 | +33.2% | 3.231 | +18.2% |
| Simulation 3 | ground-hit velocity (m/s) | 4.477 | 4.860 | +8.6% | 4.860 | +8.6% |
| Simulation 3 | flight time (s) | 129.451 | 136.993 | +5.8% | 137.000 | +5.8% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 2.095 | 0.000 | -100.0% | 2.120 | +1.2% |
| Simulation 3 | landing distance from the pad (m) | 175.421 | 121.552 | -30.7% | 184.726 | +5.3% |
| Simulation 4 | apogee (m) | 897.621 | 943.675 | +5.1% | 944.137 | +5.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 897.621 | 943.033 | +5.1% | 943.494 | +5.1% |
| Simulation 4 | max velocity (m/s) | 190.849 | 191.341 | +0.3% | 191.345 | +0.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.849 | 191.225 | +0.2% | 191.228 | +0.2% |
| Simulation 4 | max Mach | 0.561 | 0.563 | +0.3% | 0.563 | +0.3% |
| Simulation 4 | time to apogee (s) | 12.204 | 12.573 | +3.0% | 12.579 | +3.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.166 | +0.8% | 63.166 | +0.8% |
| Simulation 4 | stability off rail (cal) | 3.745 | 4.557 | +21.7% | 4.203 | +12.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.234 | 4.677 | +10.5% | 4.677 | +10.5% |
| Simulation 4 | flight time (s) | 76.529 | 81.484 | +6.5% | 81.436 | +6.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 1.772 | 0.000 | -100.0% | 1.814 | +2.3% |
| Simulation 4 | landing distance from the pad (m) | 116.212 | 100.106 | -13.9% | 124.587 | +7.2% |
| Simulation 5 | apogee (m) | 1158.712 | 1234.227 | +6.5% | 1234.762 | +6.6% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1158.712 | 1233.132 | +6.4% | 1233.666 | +6.5% |
| Simulation 5 | max velocity (m/s) | 242.771 | 243.628 | +0.4% | 243.634 | +0.4% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.771 | 243.427 | +0.3% | 243.432 | +0.3% |
| Simulation 5 | max Mach | 0.714 | 0.716 | +0.4% | 0.716 | +0.4% |
| Simulation 5 | time to apogee (s) | 13.465 | 13.969 | +3.7% | 13.975 | +3.8% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.675 | +0.4% | 69.675 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.521 | 4.287 | +21.8% | 3.965 | +12.6% |
| Simulation 5 | ground-hit velocity (m/s) | 4.333 | 4.730 | +9.2% | 4.730 | +9.2% |
| Simulation 5 | flight time (s) | 86.983 | 93.604 | +7.6% | 93.582 | +7.6% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 1.602 | 0.000 | -100.0% | 1.644 | +2.7% |
| Simulation 5 | landing distance from the pad (m) | 135.451 | 117.233 | -13.5% | 146.250 | +8.0% |
| Simulation 6 | apogee (m) | 226.361 | 227.802 | +0.6% | 229.756 | +1.5% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 226.361 | 227.128 | +0.3% | 229.075 | +1.2% |
| Simulation 6 | max velocity (m/s) | 58.447 | 58.730 | +0.5% | 58.716 | +0.5% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.447 | 58.658 | +0.4% | 58.645 | +0.3% |
| Simulation 6 | max Mach | 0.172 | 0.173 | +0.7% | 0.173 | +0.5% |
| Simulation 6 | time to apogee (s) | 7.326 | 7.343 | +0.2% | 7.391 | +0.9% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.915 | +0.0% | 18.915 | +0.0% |
| Simulation 6 | stability off rail (cal) | 3.482 | 5.232 | +50.2% | 4.169 | +19.7% |
| Simulation 6 | ground-hit velocity (m/s) | 3.955 | 4.554 | +15.1% | 4.554 | +15.1% |
| Simulation 6 | flight time (s) | 44.904 | 47.562 | +5.9% | 47.632 | +6.1% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 5.947 | 0.000 | -100.0% | 6.036 | +1.5% |
| Simulation 6 | landing distance from the pad (m) | 44.021 | 17.491 | -60.3% | 50.236 | +14.1% |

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
| 0.10 | 0.6664 | 0.6710 | +0.137 | 26.015 | 33.813 | +30.0% | 1.2567 | 1.2730 | +1.3% | 0.656/0.521/0.080 | 1.159/0.082/0.032 |
| 0.30 | 0.6669 | 0.6714 | +0.133 | 26.296 | 34.068 | +29.6% | 1.2810 | 1.2715 | -0.7% | 0.651/0.544/0.086 | 1.149/0.089/0.033 |
| 0.50 | 0.6680 | 0.6719 | +0.115 | 26.898 | 34.643 | +28.8% | 1.3294 | 1.2931 | -2.7% | 0.640/0.589/0.100 | 1.153/0.104/0.037 |
| 0.80 | 0.5339 | 0.6729 | +4.084 | 28.652 | 36.454 | +27.2% | 1.4491 | 1.3537 | -6.6% | 0.614/0.701/0.133 | 1.165/0.138/0.051 |
| 0.90 | 0.4644 | 0.6742 | +6.164 | 29.590 | 37.287 | +26.0% | 1.5020 | 1.3934 | -7.2% | 0.603/0.751/0.148 | 1.170/0.158/0.065 |
| 1.00 | 0.3816 | 0.6775 | +8.692 | 30.753 | 39.682 | +29.0% | 1.5421 | 1.5820 | +2.6% | 0.571/0.807/0.164 | 1.238/0.209/0.136 |
| 1.20 | -0.0491 | 0.6984 | +21.961 | 32.730 | 46.182 | +41.1% | 1.4954 | 1.6704 | +11.7% | 0.521/0.837/0.137 | 1.323/0.202/0.146 |
| 1.50 | -0.6342 | 0.6954 | +39.064 | 28.840 | 39.555 | +37.2% | 1.3481 | 1.5314 | +13.6% | 0.467/0.771/0.109 | 1.241/0.169/0.121 |
| 2.00 | 0.6909 | 0.6765 | -0.423 | 19.075 | 31.264 | +63.9% | 1.2152 | 1.3402 | +10.3% | 0.382/0.751/0.082 | 1.108/0.138/0.094 |
| 3.00 | 0.6013 | 0.6468 | +1.339 | 12.182 | 23.182 | +90.3% | 1.0296 | 1.0968 | +6.5% | 0.251/0.724/0.055 | 0.932/0.107/0.058 |

## Static aerodynamics, α = 2° (configuration [C6-7; 217A3-4,B6-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.6577 | 0.6655 | +0.229 | 27.228 | 34.770 | +27.7% | 1.2711 | 1.2876 | +1.3% | 0.656/0.521/0.080 | 1.172/0.083/0.032 |
| 0.30 | 0.6583 | 0.6659 | +0.224 | 27.509 | 35.024 | +27.3% | 1.2957 | 1.2861 | -0.7% | 0.651/0.544/0.086 | 1.162/0.090/0.034 |
| 0.50 | 0.6595 | 0.6662 | +0.197 | 28.111 | 35.643 | +26.8% | 1.3447 | 1.3079 | -2.7% | 0.640/0.589/0.100 | 1.166/0.105/0.037 |
| 0.80 | 0.5314 | 0.6674 | +3.995 | 29.865 | 37.477 | +25.5% | 1.4657 | 1.3692 | -6.6% | 0.614/0.701/0.133 | 1.178/0.140/0.051 |
| 0.90 | 0.4647 | 0.6687 | +5.994 | 30.804 | 38.311 | +24.4% | 1.5193 | 1.4094 | -7.2% | 0.603/0.751/0.148 | 1.184/0.160/0.066 |
| 1.00 | 0.3847 | 0.6722 | +8.448 | 31.977 | 40.707 | +27.3% | 1.5598 | 1.6002 | +2.6% | 0.571/0.807/0.164 | 1.252/0.211/0.137 |
| 1.20 | -0.0359 | 0.6927 | +21.408 | 34.165 | 47.343 | +38.6% | 1.5126 | 1.6896 | +11.7% | 0.521/0.837/0.137 | 1.338/0.205/0.147 |
| 1.50 | -0.5909 | 0.6883 | +37.583 | 30.764 | 40.906 | +33.0% | 1.3635 | 1.5490 | +13.6% | 0.467/0.771/0.109 | 1.255/0.171/0.123 |
| 2.00 | 0.6796 | 0.6683 | -0.331 | 20.703 | 32.593 | +57.4% | 1.2291 | 1.3556 | +10.3% | 0.382/0.751/0.082 | 1.121/0.140/0.095 |
| 3.00 | 0.5928 | 0.6375 | +1.313 | 13.757 | 24.531 | +78.3% | 1.0415 | 1.1094 | +6.5% | 0.251/0.724/0.055 | 0.943/0.108/0.059 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4772 \| 0.3854 | 0.0950 \| 0.0894 | 0.0858 \| 0.0333 | 0.3163 \| 0.7408 | 0.0010 \| 0.0226 | 0.9753 \| 1.2715 |
| 0.90 | 0.4425 \| 0.3574 | 0.1594 \| 0.1582 | 0.1468 \| 0.0648 | 0.3795 \| 0.7814 | 0.0019 \| 0.0316 | 1.1301 \| 1.3934 |
| 1.00 | 0.4190 \| 0.3384 | 0.1764 \| 0.2086 | 0.1629 \| 0.1358 | 0.3936 \| 0.8648 | 0.0021 \| 0.0344 | 1.1539 \| 1.5820 |
| 1.20 | 0.3824 \| 0.3089 | 0.1974 \| 0.2022 | 0.1358 \| 0.1455 | 0.3855 \| 0.9736 | 0.0025 \| 0.0402 | 1.1036 \| 1.6704 |
| 2.00 | 0.2799 \| 0.2261 | 0.0922 \| 0.1384 | 0.0815 \| 0.0938 | 0.3626 \| 0.8510 | 0.0042 \| 0.0309 | 0.8204 \| 1.3402 |
| 3.00 | 0.1838 \| 0.1484 | 0.0641 \| 0.1068 | 0.0543 \| 0.0582 | 0.3365 \| 0.7543 | 0.0069 \| 0.0290 | 0.6456 \| 1.0968 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 111.211 | 372.309 | +234.8% | 372.309 | +234.8% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 111.211 | 368.174 | +231.1% | 368.174 | +231.1% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 79.876 | 95.719 | +19.8% | 95.719 | +19.8% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 79.876 | 94.397 | +18.2% | 94.397 | +18.2% |
| Powered Pods with Recovery Devices | max Mach | 0.235 | 0.282 | +20.0% | 0.282 | +20.0% |
| Powered Pods with Recovery Devices | time to apogee (s) | 2.307 | 8.481 | +267.7% | 8.481 | +267.7% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 2.868 | 2.974 | +3.7% | 2.974 | +3.7% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.523 | 4.573 | +1.1% | 4.573 | +1.1% |
| Powered Pods with Recovery Devices | flight time (s) | 20.740 | 87.976 | +324.2% | 87.976 | +324.2% |
| Unpowered Pods | apogee (m) | 100.748 | 304.701 | +202.4% | 304.701 | +202.4% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 100.748 | 301.725 | +199.5% | 301.725 | +199.5% |
| Unpowered Pods | max velocity (m/s) | 72.969 | 86.279 | +18.2% | 86.279 | +18.2% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 72.969 | 85.319 | +16.9% | 85.319 | +16.9% |
| Unpowered Pods | max Mach | 0.215 | 0.254 | +18.3% | 0.254 | +18.3% |
| Unpowered Pods | time to apogee (s) | 2.585 | 8.091 | +213.0% | 8.091 | +213.0% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.199 | -1.6% | 15.199 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 3.805 | 3.895 | +2.4% | 3.895 | +2.4% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.508 | 4.573 | +1.4% | 4.573 | +1.4% |
| Unpowered Pods | flight time (s) | 19.335 | 72.427 | +274.6% | 72.427 | +274.6% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 130.994 | 228.975 | +74.8% | 228.975 | +74.8% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 130.994 | 227.149 | +73.4% | 227.149 | +73.4% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.423 | 73.953 | +46.7% | 73.953 | +46.7% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.423 | 73.362 | +45.5% | 73.362 | +45.5% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.218 | +46.7% | 0.218 | +46.7% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.417 | 6.861 | +26.7% | 6.861 | +26.7% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.640 | +21.1% | 21.640 | +21.1% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.883 | 2.449 | -49.8% | 2.449 | -49.8% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.573 | -13.4% | 4.573 | -13.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.744 | 56.486 | +89.9% | 56.486 | +89.9% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.636 | 123.093 | +6.4% | 123.093 | +6.4% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.636 | 123.006 | +6.4% | 123.006 | +6.4% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.688 | 51.671 | -1.9% | 51.671 | -1.9% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.688 | 51.649 | -2.0% | 51.649 | -2.0% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.152 | -1.9% | 0.152 | -1.9% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.697 | 4.936 | +5.1% | 4.936 | +5.1% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.496 | -1.8% | 30.496 | -1.8% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 4.226 | 4.232 | +0.2% | 4.232 | +0.2% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.479 | 38.047 | +749.4% | 38.047 | +749.4% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.161 | 10.444 | -65.4% | 10.444 | -65.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 342.384 | 286.512 | -16.3% | 367.835 | +7.4% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 342.384 | 283.142 | -17.3% | 363.740 | +6.2% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.335 | 96.793 | +4.8% | 95.566 | +3.5% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.335 | 95.419 | +3.3% | 94.241 | +2.1% |
| Powered Pods with Recovery Devices | max Mach | 0.272 | 0.288 | +5.8% | 0.282 | +3.6% |
| Powered Pods with Recovery Devices | time to apogee (s) | 8.089 | 7.479 | -7.5% | 8.487 | +4.9% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 1.190 | 2.974 | +149.9% | 1.651 | +38.8% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.475 | 4.991 | +11.5% | 4.991 | +11.5% |
| Powered Pods with Recovery Devices | flight time (s) | 81.967 | 65.731 | -19.8% | 87.403 | +6.6% |
| Powered Pods with Recovery Devices | peak AoA in the 2 s after rail exit (deg) | 20.576 | 0.000 | -100.0% | 21.713 | +5.5% |
| Powered Pods with Recovery Devices | landing distance from the pad (m) | 100.117 | 192.653 | +92.4% | 96.098 | -4.0% |
| Unpowered Pods | apogee (m) | 289.451 | 295.363 | +2.0% | 300.922 | +4.0% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 289.451 | 292.452 | +1.0% | 297.974 | +2.9% |
| Unpowered Pods | max velocity (m/s) | 84.369 | 86.167 | +2.1% | 86.126 | +2.1% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 84.369 | 85.201 | +1.0% | 85.164 | +0.9% |
| Unpowered Pods | max Mach | 0.249 | 0.255 | +2.4% | 0.254 | +2.1% |
| Unpowered Pods | time to apogee (s) | 7.887 | 7.957 | +0.9% | 8.099 | +2.7% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.196 | -1.6% | 15.196 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 2.999 | 3.895 | +29.9% | 3.332 | +11.1% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.527 | 4.991 | +10.2% | 4.991 | +10.2% |
| Unpowered Pods | flight time (s) | 69.883 | 69.981 | +0.1% | 72.079 | +3.1% |
| Unpowered Pods | peak AoA in the 2 s after rail exit (deg) | 7.382 | 0.000 | -100.0% | 7.498 | +1.6% |
| Unpowered Pods | landing distance from the pad (m) | 83.837 | 31.310 | -62.7% | 74.844 | -10.7% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 129.615 | 226.654 | +74.9% | 227.892 | +75.8% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 129.615 | 224.838 | +73.5% | 226.069 | +74.4% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.087 | 73.850 | +47.4% | 73.844 | +47.4% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.087 | 73.256 | +46.3% | 73.251 | +46.2% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.218 | +47.3% | 0.218 | +47.1% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.432 | 6.820 | +25.6% | 6.869 | +26.5% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.638 | +21.1% | 21.638 | +21.1% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.164 | 2.449 | -41.2% | 1.885 | -54.7% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.991 | -5.4% | 4.991 | -5.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.797 | 56.462 | +89.5% | 56.659 | +90.1% |
| Sustainer Only [Turn Off Booster] | peak AoA in the 2 s after rail exit (deg) | 6.346 | 0.000 | -100.0% | 5.281 | -16.8% |
| Sustainer Only [Turn Off Booster] | landing distance from the pad (m) | 29.895 | 67.148 | +124.6% | 81.020 | +171.0% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.270 | 122.688 | +6.4% | 122.773 | +6.5% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.270 | 122.602 | +6.4% | 122.686 | +6.4% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.581 | 51.618 | -1.8% | 51.596 | -1.9% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.581 | 51.596 | -1.9% | 51.574 | -1.9% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.152 | -1.8% | 0.152 | -1.8% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.660 | 4.925 | +5.7% | 4.938 | +6.0% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.493 | -1.8% | 30.493 | -1.8% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 3.780 | 4.232 | +12.0% | 3.934 | +4.1% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.544 | 38.002 | +736.4% | 37.824 | +732.4% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.103 | 10.427 | -65.4% | 10.804 | -64.1% |
| BoosterOnly [Turn off Sustainer] | peak AoA in the 2 s after rail exit (deg) | 3.664 | 0.000 | -100.0% | 3.753 | +2.4% |
| BoosterOnly [Turn off Sustainer] | landing distance from the pad (m) | 47.554 | 5.558 | -88.3% | 8.871 | -81.3% |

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
| 0.10 | 0.3421 | 0.3310 | -0.329 | 22.835 | 27.776 | +21.6% | 0.7965 | 0.7491 | -5.9% | 0.430/0.245/0.121 | 0.648/0.040/0.061 |
| 0.30 | 0.3424 | 0.3311 | -0.334 | 23.070 | 27.982 | +21.3% | 0.8183 | 0.7465 | -8.8% | 0.427/0.260/0.132 | 0.639/0.044/0.063 |
| 0.50 | 0.3430 | 0.3312 | -0.350 | 23.572 | 28.451 | +20.7% | 0.8652 | 0.7570 | -12.5% | 0.420/0.293/0.152 | 0.637/0.051/0.070 |
| 0.80 | 0.3478 | 0.3332 | -0.435 | 25.022 | 29.930 | +19.6% | 1.0045 | 0.7947 | -20.9% | 0.403/0.398/0.203 | 0.631/0.068/0.096 |
| 0.90 | 0.3504 | 0.3343 | -0.476 | 25.789 | 30.575 | +18.6% | 1.1024 | 0.8462 | -23.2% | 0.396/0.481/0.225 | 0.628/0.096/0.122 |
| 1.00 | 0.3529 | 0.3515 | -0.042 | 26.637 | 26.162 | -1.8% | 1.1109 | 1.0576 | -4.8% | 0.375/0.486/0.250 | 0.655/0.192/0.210 |
| 1.20 | 0.3558 | 0.3509 | -0.147 | 26.533 | 19.699 | -25.8% | 1.0861 | 1.1127 | +2.4% | 0.342/0.536/0.208 | 0.681/0.207/0.225 |
| 1.50 | 0.3502 | 0.3408 | -0.279 | 20.028 | 18.911 | -5.6% | 0.9510 | 0.9985 | +5.0% | 0.306/0.478/0.167 | 0.626/0.185/0.187 |
| 2.00 | 0.3360 | 0.3475 | +0.341 | 13.637 | 19.644 | +44.0% | 0.8443 | 0.8576 | +1.6% | 0.250/0.469/0.125 | 0.544/0.168/0.145 |
| 3.00 | 0.3123 | 0.3451 | +0.973 | 9.126 | 18.025 | +97.5% | 0.7028 | 0.6763 | -3.8% | 0.164/0.455/0.083 | 0.437/0.149/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3398 | 0.3298 | -0.297 | 23.487 | 28.244 | +20.3% | 0.8056 | 0.7577 | -5.9% | 0.430/0.245/0.121 | 0.656/0.041/0.061 |
| 0.30 | 0.3401 | 0.3299 | -0.302 | 23.722 | 28.450 | +19.9% | 0.8277 | 0.7551 | -8.8% | 0.427/0.260/0.132 | 0.647/0.044/0.064 |
| 0.50 | 0.3407 | 0.3300 | -0.320 | 24.224 | 28.940 | +19.5% | 0.8752 | 0.7657 | -12.5% | 0.420/0.293/0.152 | 0.644/0.051/0.070 |
| 0.80 | 0.3456 | 0.3320 | -0.405 | 25.674 | 30.431 | +18.5% | 1.0161 | 0.8039 | -20.9% | 0.403/0.398/0.203 | 0.638/0.069/0.098 |
| 0.90 | 0.3481 | 0.3331 | -0.446 | 26.441 | 31.076 | +17.5% | 1.1150 | 0.8559 | -23.2% | 0.396/0.481/0.225 | 0.635/0.097/0.124 |
| 1.00 | 0.3507 | 0.3498 | -0.028 | 27.296 | 26.664 | -2.3% | 1.1236 | 1.0697 | -4.8% | 0.375/0.486/0.250 | 0.663/0.194/0.212 |
| 1.20 | 0.3537 | 0.3482 | -0.164 | 27.330 | 20.299 | -25.7% | 1.0986 | 1.1255 | +2.4% | 0.342/0.536/0.208 | 0.689/0.209/0.228 |
| 1.50 | 0.3481 | 0.3379 | -0.304 | 21.145 | 19.632 | -7.2% | 0.9619 | 1.0100 | +5.0% | 0.306/0.478/0.167 | 0.633/0.188/0.190 |
| 2.00 | 0.3335 | 0.3444 | +0.324 | 14.561 | 20.360 | +39.8% | 0.8540 | 0.8674 | +1.6% | 0.250/0.469/0.125 | 0.550/0.170/0.147 |
| 3.00 | 0.3107 | 0.3419 | +0.927 | 10.015 | 18.757 | +87.3% | 0.7108 | 0.6840 | -3.8% | 0.164/0.455/0.083 | 0.442/0.151/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.2744 \| 0.2372 | 0.0236 \| 0.0439 | 0.1317 \| 0.0633 | 0.2433 \| 0.3900 | 0.0107 \| 0.0121 | 0.6836 \| 0.7465 |
| 0.90 | 0.2545 \| 0.2199 | 0.0392 \| 0.0956 | 0.2253 \| 0.1225 | 0.3496 \| 0.3951 | 0.0110 \| 0.0130 | 0.8796 \| 0.8462 |
| 1.00 | 0.2409 \| 0.2082 | 0.0433 \| 0.1922 | 0.2500 \| 0.2100 | 0.3483 \| 0.4338 | 0.0112 \| 0.0133 | 0.8937 \| 1.0576 |
| 1.20 | 0.2199 \| 0.1901 | 0.0792 \| 0.2066 | 0.2083 \| 0.2250 | 0.3469 \| 0.4775 | 0.0154 \| 0.0136 | 0.8697 \| 1.1127 |
| 2.00 | 0.1610 \| 0.1391 | 0.0213 \| 0.1684 | 0.1250 \| 0.1450 | 0.3376 \| 0.3910 | 0.0081 \| 0.0141 | 0.6530 \| 0.8576 |
| 3.00 | 0.1057 \| 0.0913 | 0.0142 \| 0.1491 | 0.0833 \| 0.0900 | 0.3197 \| 0.3315 | 0.0064 \| 0.0143 | 0.5293 \| 0.6763 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 32.217 | 32.655 | +1.4% | 32.655 | +1.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 32.217 | 32.611 | +1.2% | 32.611 | +1.2% |
| Simulation 1 | max velocity (m/s) | 24.886 | 25.146 | +1.0% | 25.146 | +1.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.886 | 25.123 | +1.0% | 25.123 | +1.0% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.1% | 0.074 | +1.1% |
| Simulation 1 | time to apogee (s) | 2.814 | 2.810 | -0.1% | 2.810 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.210 | +0.9% | 15.210 | +0.9% |
| Simulation 1 | stability off rail (cal) | 2.884 | 2.582 | -10.5% | 2.582 | -10.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.286 | 4.291 | +0.1% | 4.291 | +0.1% |
| Simulation 1 | flight time (s) | 10.252 | 10.149 | -1.0% | 10.149 | -1.0% |
| Simulation 2 | apogee (m) | 90.589 | 93.281 | +3.0% | 93.281 | +3.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 90.589 | 92.888 | +2.5% | 92.888 | +2.5% |
| Simulation 2 | max velocity (m/s) | 45.701 | 46.517 | +1.8% | 46.517 | +1.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.701 | 46.364 | +1.5% | 46.364 | +1.5% |
| Simulation 2 | max Mach | 0.134 | 0.137 | +1.8% | 0.137 | +1.8% |
| Simulation 2 | time to apogee (s) | 4.329 | 4.383 | +1.2% | 4.383 | +1.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.099 | +0.5% | 17.099 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.570 | 2.264 | -11.9% | 2.264 | -11.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.368 | 4.371 | +0.1% | 4.371 | +0.1% |
| Simulation 2 | flight time (s) | 24.981 | 25.599 | +2.5% | 25.599 | +2.5% |
| Simulation 3 | apogee (m) | 199.750 | 209.007 | +4.6% | 209.007 | +4.6% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 199.750 | 207.221 | +3.7% | 207.221 | +3.7% |
| Simulation 3 | max velocity (m/s) | 72.072 | 74.490 | +3.4% | 74.490 | +3.4% |
| Simulation 3 | max velocity (m/s), BS without the credit | 72.072 | 73.772 | +2.4% | 73.772 | +2.4% |
| Simulation 3 | max Mach | 0.212 | 0.219 | +3.4% | 0.219 | +3.4% |
| Simulation 3 | time to apogee (s) | 6.212 | 6.323 | +1.8% | 6.323 | +1.8% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.544 | +0.7% | 17.544 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.286 | 1.978 | -13.4% | 1.978 | -13.4% |
| Simulation 3 | ground-hit velocity (m/s) | 4.349 | 4.361 | +0.3% | 4.361 | +0.3% |
| Simulation 3 | flight time (s) | 51.414 | 53.910 | +4.9% | 53.910 | +4.9% |
| Simulation 4 | apogee (m) | 207.522 | 218.225 | +5.2% | 218.225 | +5.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 207.522 | 216.928 | +4.5% | 216.928 | +4.5% |
| Simulation 4 | max velocity (m/s) | 102.743 | 104.990 | +2.2% | 104.990 | +2.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.743 | 104.471 | +1.7% | 104.471 | +1.7% |
| Simulation 4 | max Mach | 0.302 | 0.309 | +2.2% | 0.309 | +2.2% |
| Simulation 4 | time to apogee (s) | 5.756 | 5.866 | +1.9% | 5.867 | +1.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.059 | +0.8% | 17.059 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.276 | 1.962 | -13.8% | 1.962 | -13.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.412 | 4.392 | -0.5% | 4.392 | -0.5% |
| Simulation 4 | flight time (s) | 51.902 | 54.695 | +5.4% | 54.697 | +5.4% |
| Simulation 5 | apogee (m) | 245.757 | 260.149 | +5.9% | 260.149 | +5.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 245.757 | 258.491 | +5.2% | 258.491 | +5.2% |
| Simulation 5 | max velocity (m/s) | 127.092 | 130.293 | +2.5% | 130.293 | +2.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 127.092 | 129.528 | +1.9% | 129.528 | +1.9% |
| Simulation 5 | max Mach | 0.374 | 0.383 | +2.5% | 0.383 | +2.5% |
| Simulation 5 | time to apogee (s) | 5.973 | 6.109 | +2.3% | 6.109 | +2.3% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.634 | +0.9% | 19.634 | +0.9% |
| Simulation 5 | stability off rail (cal) | 2.177 | 1.866 | -14.3% | 1.866 | -14.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.375 | 4.389 | +0.3% | 4.389 | +0.3% |
| Simulation 5 | flight time (s) | 60.956 | 64.784 | +6.3% | 64.784 | +6.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 31.793 | 32.261 | +1.5% | 32.353 | +1.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 31.793 | 32.217 | +1.3% | 32.308 | +1.6% |
| Simulation 1 | max velocity (m/s) | 24.704 | 25.059 | +1.4% | 24.994 | +1.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.704 | 25.035 | +1.3% | 24.971 | +1.1% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.6% | 0.074 | +1.2% |
| Simulation 1 | time to apogee (s) | 2.804 | 2.791 | -0.5% | 2.816 | +0.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.206 | +0.8% | 15.206 | +0.8% |
| Simulation 1 | stability off rail (cal) | 2.627 | 2.582 | -1.7% | 2.444 | -7.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.293 | 4.838 | +12.7% | 4.838 | +12.7% |
| Simulation 1 | flight time (s) | 10.242 | 10.067 | -1.7% | 10.254 | +0.1% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 8.299 | 0.000 | -100.0% | 8.362 | +0.8% |
| Simulation 1 | landing distance from the pad (m) | 12.422 | 8.720 | -29.8% | 12.363 | -0.5% |
| Simulation 2 | apogee (m) | 89.595 | 91.858 | +2.5% | 92.483 | +3.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 89.595 | 91.468 | +2.1% | 92.091 | +2.8% |
| Simulation 2 | max velocity (m/s) | 45.562 | 46.392 | +1.8% | 46.358 | +1.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.562 | 46.237 | +1.5% | 46.204 | +1.4% |
| Simulation 2 | max Mach | 0.135 | 0.137 | +2.0% | 0.137 | +1.8% |
| Simulation 2 | time to apogee (s) | 4.320 | 4.343 | +0.5% | 4.393 | +1.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.096 | +0.5% | 17.096 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.340 | 2.264 | -3.3% | 2.139 | -8.6% |
| Simulation 2 | ground-hit velocity (m/s) | 4.362 | 4.909 | +12.5% | 4.909 | +12.5% |
| Simulation 2 | flight time (s) | 24.870 | 25.347 | +1.9% | 25.590 | +2.9% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.362 | 0.000 | -100.0% | 7.449 | +1.2% |
| Simulation 2 | landing distance from the pad (m) | 35.133 | 28.673 | -18.4% | 36.309 | +3.3% |
| Simulation 3 | apogee (m) | 197.086 | 204.850 | +3.9% | 206.629 | +4.8% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 197.086 | 203.085 | +3.0% | 204.855 | +3.9% |
| Simulation 3 | max velocity (m/s) | 71.869 | 74.309 | +3.4% | 74.298 | +3.4% |
| Simulation 3 | max velocity (m/s), BS without the credit | 71.869 | 73.587 | +2.4% | 73.578 | +2.4% |
| Simulation 3 | max Mach | 0.212 | 0.220 | +3.5% | 0.219 | +3.4% |
| Simulation 3 | time to apogee (s) | 6.209 | 6.249 | +0.7% | 6.325 | +1.9% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.542 | +0.7% | 17.542 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.060 | 1.978 | -4.0% | 1.857 | -9.9% |
| Simulation 3 | ground-hit velocity (m/s) | 4.366 | 4.900 | +12.2% | 4.900 | +12.2% |
| Simulation 3 | flight time (s) | 50.904 | 53.002 | +4.1% | 53.530 | +5.2% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 7.265 | 0.000 | -100.0% | 7.261 | -0.0% |
| Simulation 3 | landing distance from the pad (m) | 70.131 | 61.325 | -12.6% | 75.845 | +8.1% |
| Simulation 4 | apogee (m) | 206.104 | 214.859 | +4.2% | 216.842 | +5.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 206.104 | 213.575 | +3.6% | 215.550 | +4.6% |
| Simulation 4 | max velocity (m/s) | 102.614 | 104.831 | +2.2% | 104.836 | +2.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.614 | 104.310 | +1.7% | 104.315 | +1.7% |
| Simulation 4 | max Mach | 0.302 | 0.309 | +2.3% | 0.309 | +2.2% |
| Simulation 4 | time to apogee (s) | 5.725 | 5.810 | +1.5% | 5.877 | +2.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.057 | +0.8% | 17.057 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.054 | 1.962 | -4.5% | 1.837 | -10.6% |
| Simulation 4 | ground-hit velocity (m/s) | 4.478 | 4.928 | +10.0% | 4.928 | +10.0% |
| Simulation 4 | flight time (s) | 51.706 | 53.860 | +4.2% | 54.559 | +5.5% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 7.147 | 0.000 | -100.0% | 7.466 | +4.4% |
| Simulation 4 | landing distance from the pad (m) | 81.476 | 66.798 | -18.0% | 87.906 | +7.9% |
| Simulation 5 | apogee (m) | 244.490 | 257.278 | +5.2% | 258.943 | +5.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 244.490 | 255.632 | +4.6% | 257.290 | +5.2% |
| Simulation 5 | max velocity (m/s) | 126.925 | 130.144 | +2.5% | 130.154 | +2.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.925 | 129.378 | +1.9% | 129.389 | +1.9% |
| Simulation 5 | max Mach | 0.374 | 0.383 | +2.6% | 0.383 | +2.6% |
| Simulation 5 | time to apogee (s) | 5.949 | 6.066 | +2.0% | 6.119 | +2.9% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.633 | +0.9% | 19.633 | +0.9% |
| Simulation 5 | stability off rail (cal) | 1.975 | 1.866 | -5.5% | 1.756 | -11.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.507 | 4.925 | +9.3% | 4.925 | +9.3% |
| Simulation 5 | flight time (s) | 60.828 | 64.130 | +5.4% | 64.687 | +6.3% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.450 | 0.000 | -100.0% | 6.495 | +0.7% |
| Simulation 5 | landing distance from the pad (m) | 102.566 | 92.394 | -9.9% | 111.107 | +8.3% |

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
| 0.10 | 0.3228 | 0.3285 | +0.229 | 11.886 | 14.925 | +25.6% | 0.6137 | 0.5330 | -13.2% | 0.418/0.074/0.121 | 0.465/0.013/0.056 |
| 0.30 | 0.3231 | 0.3287 | +0.220 | 11.970 | 14.988 | +25.2% | 0.6302 | 0.5286 | -16.1% | 0.415/0.084/0.132 | 0.458/0.013/0.058 |
| 0.50 | 0.3239 | 0.3286 | +0.187 | 12.147 | 15.146 | +24.7% | 0.6681 | 0.5390 | -19.3% | 0.408/0.108/0.152 | 0.462/0.013/0.064 |
| 0.80 | 0.3276 | 0.3275 | -0.004 | 12.636 | 15.706 | +24.3% | 0.8091 | 0.5838 | -27.8% | 0.392/0.214/0.203 | 0.482/0.013/0.089 |
| 0.90 | 0.3295 | 0.3279 | -0.065 | 12.880 | 15.907 | +23.5% | 0.9535 | 0.6335 | -33.6% | 0.385/0.344/0.225 | 0.496/0.023/0.115 |
| 1.00 | 0.3316 | 0.3250 | -0.265 | 13.186 | 16.580 | +25.7% | 1.0068 | 0.8075 | -19.8% | 0.364/0.393/0.250 | 0.526/0.072/0.210 |
| 1.20 | 0.3357 | 0.3373 | +0.066 | 13.875 | 19.476 | +40.4% | 0.9823 | 0.9435 | -4.0% | 0.332/0.442/0.208 | 0.633/0.086/0.225 |
| 1.50 | 0.3335 | 0.3317 | -0.069 | 12.781 | 17.721 | +38.7% | 0.8490 | 0.8282 | -2.4% | 0.298/0.384/0.167 | 0.570/0.071/0.188 |
| 2.00 | 0.3136 | 0.3188 | +0.209 | 8.959 | 14.454 | +61.3% | 0.7412 | 0.7321 | -1.2% | 0.243/0.373/0.125 | 0.527/0.060/0.145 |
| 3.00 | 0.2839 | 0.2970 | +0.526 | 6.262 | 11.182 | +78.6% | 0.6067 | 0.5920 | -2.4% | 0.160/0.364/0.083 | 0.452/0.050/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3174 | 0.3251 | +0.306 | 12.570 | 15.435 | +22.8% | 0.6208 | 0.5391 | -13.2% | 0.418/0.074/0.121 | 0.470/0.013/0.056 |
| 0.30 | 0.3178 | 0.3252 | +0.297 | 12.654 | 15.498 | +22.5% | 0.6375 | 0.5347 | -16.1% | 0.415/0.084/0.132 | 0.463/0.013/0.059 |
| 0.50 | 0.3186 | 0.3252 | +0.264 | 12.831 | 15.655 | +22.0% | 0.6758 | 0.5452 | -19.3% | 0.408/0.108/0.152 | 0.468/0.013/0.065 |
| 0.80 | 0.3223 | 0.3241 | +0.071 | 13.320 | 16.246 | +22.0% | 0.8183 | 0.5905 | -27.8% | 0.392/0.214/0.203 | 0.487/0.013/0.090 |
| 0.90 | 0.3242 | 0.3244 | +0.011 | 13.564 | 16.450 | +21.3% | 0.9645 | 0.6408 | -33.6% | 0.385/0.344/0.225 | 0.502/0.023/0.116 |
| 1.00 | 0.3263 | 0.3217 | -0.182 | 13.875 | 17.124 | +23.4% | 1.0184 | 0.8168 | -19.8% | 0.364/0.393/0.250 | 0.532/0.073/0.212 |
| 1.20 | 0.3307 | 0.3337 | +0.119 | 14.646 | 20.116 | +37.4% | 0.9936 | 0.9543 | -4.0% | 0.332/0.442/0.208 | 0.640/0.087/0.228 |
| 1.50 | 0.3290 | 0.3275 | -0.060 | 13.743 | 18.478 | +34.5% | 0.8587 | 0.8377 | -2.4% | 0.298/0.384/0.167 | 0.576/0.072/0.190 |
| 2.00 | 0.3085 | 0.3142 | +0.230 | 9.805 | 15.202 | +55.0% | 0.7497 | 0.7405 | -1.2% | 0.243/0.373/0.125 | 0.533/0.061/0.147 |
| 3.00 | 0.2801 | 0.2926 | +0.499 | 7.087 | 11.937 | +68.4% | 0.6136 | 0.5988 | -2.4% | 0.160/0.364/0.083 | 0.457/0.051/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3065 \| 0.2530 | 0.0123 \| 0.0126 | 0.1317 \| 0.0581 | 0.0470 \| 0.1724 | 0.0388 \| 0.0325 | 0.5363 \| 0.5286 |
| 0.90 | 0.2843 \| 0.2346 | 0.0433 \| 0.0227 | 0.2253 \| 0.1150 | 0.1184 \| 0.2239 | 0.0454 \| 0.0373 | 0.7167 \| 0.6335 |
| 1.00 | 0.2691 \| 0.2221 | 0.1240 \| 0.0720 | 0.2500 \| 0.2100 | 0.1054 \| 0.2647 | 0.0473 \| 0.0387 | 0.7960 \| 0.8075 |
| 1.20 | 0.2457 \| 0.2027 | 0.1524 \| 0.0859 | 0.2083 \| 0.2250 | 0.1070 \| 0.3899 | 0.0550 \| 0.0400 | 0.7683 \| 0.9435 |
| 2.00 | 0.1798 \| 0.1484 | 0.0681 \| 0.0604 | 0.1250 \| 0.1450 | 0.1068 \| 0.3357 | 0.0479 \| 0.0426 | 0.5276 \| 0.7321 |
| 3.00 | 0.1181 \| 0.0974 | 0.0542 \| 0.0502 | 0.0833 \| 0.0900 | 0.1015 \| 0.3111 | 0.0464 \| 0.0434 | 0.4036 \| 0.5920 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 55.273 | 56.248 | +1.8% | 56.248 | +1.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 55.273 | 56.127 | +1.5% | 56.127 | +1.5% |
| Simulation 1 | max velocity (m/s) | 30.819 | 31.138 | +1.0% | 31.138 | +1.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.819 | 31.098 | +0.9% | 31.098 | +0.9% |
| Simulation 1 | max Mach | 0.091 | 0.092 | +1.1% | 0.092 | +1.1% |
| Simulation 1 | time to apogee (s) | 3.569 | 3.621 | +1.4% | 3.621 | +1.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.747 | +0.4% | 15.747 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.769 | 3.004 | +8.5% | 3.004 | +8.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.056 | 4.045 | -0.3% | 4.045 | -0.3% |
| Simulation 1 | flight time (s) | 17.426 | 17.081 | -2.0% | 17.081 | -2.0% |
| Simulation 2 | apogee (m) | 143.814 | 151.213 | +5.1% | 151.213 | +5.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 143.814 | 150.593 | +4.7% | 150.593 | +4.7% |
| Simulation 2 | max velocity (m/s) | 55.671 | 56.719 | +1.9% | 56.719 | +1.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.671 | 56.536 | +1.6% | 56.536 | +1.6% |
| Simulation 2 | max Mach | 0.164 | 0.167 | +1.9% | 0.167 | +1.9% |
| Simulation 2 | time to apogee (s) | 5.331 | 5.576 | +4.6% | 5.576 | +4.6% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.124 | +0.8% | 18.124 | +0.8% |
| Simulation 2 | stability off rail (cal) | 2.588 | 2.824 | +9.1% | 2.824 | +9.1% |
| Simulation 2 | ground-hit velocity (m/s) | 4.134 | 4.040 | -2.3% | 4.040 | -2.3% |
| Simulation 2 | flight time (s) | 40.891 | 43.159 | +5.5% | 43.159 | +5.5% |
| Simulation 3 - too short delay | apogee (m) | 288.033 | 309.363 | +7.4% | 309.363 | +7.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 288.033 | 307.239 | +6.7% | 307.239 | +6.7% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.510 | 102.722 | +4.3% | 102.722 | +4.3% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.510 | 101.831 | +3.4% | 101.831 | +3.4% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.302 | +4.3% | 0.302 | +4.3% |
| Simulation 3 - too short delay | time to apogee (s) | 5.492 | 5.598 | +1.9% | 5.598 | +1.9% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.292 | 2.525 | +10.2% | 2.525 | +10.2% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.063 | 4.019 | -1.1% | 4.019 | -1.1% |
| Simulation 3 - too short delay | flight time (s) | 76.460 | 82.295 | +7.6% | 82.295 | +7.6% |
| Simulation 4 | apogee (m) | 327.388 | 354.730 | +8.4% | 354.730 | +8.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 327.388 | 352.027 | +7.5% | 352.027 | +7.5% |
| Simulation 4 | max velocity (m/s) | 98.510 | 102.722 | +4.3% | 102.722 | +4.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.510 | 101.831 | +3.4% | 101.831 | +3.4% |
| Simulation 4 | max Mach | 0.290 | 0.302 | +4.3% | 0.302 | +4.3% |
| Simulation 4 | time to apogee (s) | 7.336 | 7.513 | +2.4% | 7.513 | +2.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 4 | stability off rail (cal) | 2.292 | 2.525 | +10.2% | 2.525 | +10.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.018 | 4.019 | +0.0% | 4.019 | +0.0% |
| Simulation 4 | flight time (s) | 87.990 | 95.321 | +8.3% | 95.321 | +8.3% |
| Simulation 5 | apogee (m) | 330.640 | 360.394 | +9.0% | 360.394 | +9.0% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 330.640 | 357.421 | +8.1% | 357.421 | +8.1% |
| Simulation 5 | max velocity (m/s) | 98.510 | 102.722 | +4.3% | 102.722 | +4.3% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.510 | 101.831 | +3.4% | 101.831 | +3.4% |
| Simulation 5 | max Mach | 0.290 | 0.302 | +4.3% | 0.302 | +4.3% |
| Simulation 5 | time to apogee (s) | 7.860 | 8.226 | +4.7% | 8.226 | +4.7% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 5 | stability off rail (cal) | 2.292 | 2.525 | +10.2% | 2.525 | +10.2% |
| Simulation 5 | ground-hit velocity (m/s) | 3.934 | 4.019 | +2.2% | 4.019 | +2.2% |
| Simulation 5 | flight time (s) | 88.657 | 96.896 | +9.3% | 96.896 | +9.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 54.723 | 55.607 | +1.6% | 55.883 | +2.1% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 54.723 | 55.488 | +1.4% | 55.761 | +1.9% |
| Simulation 1 | max velocity (m/s) | 30.794 | 31.060 | +0.9% | 31.046 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.794 | 31.020 | +0.7% | 31.005 | +0.7% |
| Simulation 1 | max Mach | 0.091 | 0.092 | +1.1% | 0.092 | +0.8% |
| Simulation 1 | time to apogee (s) | 3.594 | 3.599 | +0.1% | 3.621 | +0.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.746 | +0.4% | 15.746 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.140 | 3.004 | +40.3% | 2.548 | +19.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.002 | 4.512 | +12.8% | 4.512 | +12.8% |
| Simulation 1 | flight time (s) | 17.311 | 17.518 | +1.2% | 17.478 | +1.0% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.023 | 0.000 | -100.0% | 7.239 | +3.1% |
| Simulation 1 | landing distance from the pad (m) | 22.134 | 16.848 | -23.9% | 21.367 | -3.5% |
| Simulation 2 | apogee (m) | 142.581 | 149.268 | +4.7% | 150.105 | +5.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 142.581 | 148.656 | +4.3% | 149.488 | +4.8% |
| Simulation 2 | max velocity (m/s) | 55.678 | 56.632 | +1.7% | 56.613 | +1.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.678 | 56.448 | +1.4% | 56.429 | +1.3% |
| Simulation 2 | max Mach | 0.164 | 0.167 | +1.9% | 0.167 | +1.7% |
| Simulation 2 | time to apogee (s) | 5.306 | 5.482 | +3.3% | 5.519 | +4.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.124 | +0.7% | 18.124 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.020 | 2.824 | +39.8% | 2.420 | +19.8% |
| Simulation 2 | ground-hit velocity (m/s) | 4.043 | 4.508 | +11.5% | 4.508 | +11.5% |
| Simulation 2 | flight time (s) | 40.596 | 42.621 | +5.0% | 42.854 | +5.6% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.318 | 0.000 | -100.0% | 6.297 | -0.3% |
| Simulation 2 | landing distance from the pad (m) | 57.352 | 51.436 | -10.3% | 60.351 | +5.2% |
| Simulation 3 - too short delay | apogee (m) | 286.373 | 305.965 | +6.8% | 307.714 | +7.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 286.373 | 303.851 | +6.1% | 305.594 | +6.7% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.173 | 102.618 | +4.5% | 102.607 | +4.5% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.173 | 101.723 | +3.6% | 101.714 | +3.6% |
| Simulation 3 - too short delay | max Mach | 0.289 | 0.303 | +4.6% | 0.302 | +4.5% |
| Simulation 3 - too short delay | time to apogee (s) | 5.456 | 5.580 | +2.3% | 5.589 | +2.4% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.729 | 2.525 | +46.1% | 2.116 | +22.4% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.020 | 4.489 | +11.7% | 4.489 | +11.7% |
| Simulation 3 - too short delay | flight time (s) | 76.091 | 81.450 | +7.0% | 81.886 | +7.6% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 118.535 | 110.225 | -7.0% | 127.292 | +7.4% |
| Simulation 4 | apogee (m) | 324.983 | 349.772 | +7.6% | 352.354 | +8.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 324.983 | 347.079 | +6.8% | 349.654 | +7.6% |
| Simulation 4 | max velocity (m/s) | 98.633 | 102.618 | +4.0% | 102.607 | +4.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.633 | 101.723 | +3.1% | 101.714 | +3.1% |
| Simulation 4 | max Mach | 0.291 | 0.303 | +4.2% | 0.302 | +4.1% |
| Simulation 4 | time to apogee (s) | 7.313 | 7.447 | +1.8% | 7.478 | +2.3% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 4 | stability off rail (cal) | 1.729 | 2.525 | +46.1% | 2.116 | +22.4% |
| Simulation 4 | ground-hit velocity (m/s) | 4.133 | 4.489 | +8.6% | 4.489 | +8.6% |
| Simulation 4 | flight time (s) | 87.381 | 94.062 | +7.6% | 94.717 | +8.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 4 | landing distance from the pad (m) | 129.712 | 117.774 | -9.2% | 140.769 | +8.5% |
| Simulation 5 | apogee (m) | 328.175 | 354.949 | +8.2% | 357.915 | +9.1% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 328.175 | 352.008 | +7.3% | 354.955 | +8.2% |
| Simulation 5 | max velocity (m/s) | 98.417 | 102.618 | +4.3% | 102.607 | +4.3% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.417 | 101.723 | +3.4% | 101.714 | +3.4% |
| Simulation 5 | max Mach | 0.290 | 0.303 | +4.4% | 0.302 | +4.3% |
| Simulation 5 | time to apogee (s) | 7.854 | 8.154 | +3.8% | 8.220 | +4.7% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 5 | stability off rail (cal) | 1.729 | 2.525 | +46.1% | 2.116 | +22.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.048 | 4.489 | +10.9% | 4.489 | +10.9% |
| Simulation 5 | flight time (s) | 88.233 | 95.600 | +8.3% | 96.435 | +9.3% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 5 | landing distance from the pad (m) | 122.638 | 106.127 | -13.5% | 134.451 | +9.6% |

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
| 0.10 | 0.3194 | 0.3258 | +0.257 | 11.886 | 14.925 | +25.6% | 0.6176 | 0.5315 | -13.9% | 0.433/0.063/0.121 | 0.477/0.000/0.054 |
| 0.30 | 0.3198 | 0.3260 | +0.248 | 11.970 | 14.988 | +25.2% | 0.6339 | 0.5269 | -16.9% | 0.430/0.073/0.132 | 0.470/0.000/0.057 |
| 0.50 | 0.3206 | 0.3259 | +0.213 | 12.147 | 15.146 | +24.7% | 0.6716 | 0.5370 | -20.0% | 0.423/0.096/0.152 | 0.474/0.000/0.063 |
| 0.80 | 0.3244 | 0.3249 | +0.021 | 12.636 | 15.706 | +24.3% | 0.8046 | 0.5810 | -27.8% | 0.406/0.196/0.203 | 0.493/0.000/0.088 |
| 0.90 | 0.3263 | 0.3253 | -0.041 | 12.880 | 15.907 | +23.5% | 0.9252 | 0.6269 | -32.2% | 0.398/0.302/0.225 | 0.507/0.007/0.113 |
| 1.00 | 0.3285 | 0.3225 | -0.240 | 13.186 | 16.580 | +25.7% | 0.8970 | 0.7958 | -11.3% | 0.377/0.270/0.250 | 0.536/0.050/0.210 |
| 1.20 | 0.3327 | 0.3352 | +0.099 | 13.875 | 19.476 | +40.4% | 0.8798 | 0.9385 | +6.7% | 0.344/0.327/0.208 | 0.642/0.071/0.225 |
| 1.50 | 0.3303 | 0.3295 | -0.033 | 12.781 | 17.721 | +38.7% | 0.7724 | 0.8314 | +7.6% | 0.308/0.297/0.167 | 0.578/0.066/0.188 |
| 2.00 | 0.3090 | 0.3160 | +0.278 | 8.959 | 14.454 | +61.3% | 0.6821 | 0.7394 | +8.4% | 0.252/0.305/0.125 | 0.534/0.061/0.145 |
| 3.00 | 0.2774 | 0.2934 | +0.640 | 6.262 | 11.182 | +78.6% | 0.5583 | 0.6017 | +7.8% | 0.165/0.310/0.083 | 0.457/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3135 | 0.3220 | +0.341 | 12.603 | 15.460 | +22.7% | 0.6247 | 0.5376 | -13.9% | 0.433/0.063/0.121 | 0.483/0.000/0.055 |
| 0.30 | 0.3139 | 0.3222 | +0.331 | 12.687 | 15.523 | +22.4% | 0.6412 | 0.5330 | -16.9% | 0.430/0.073/0.132 | 0.476/0.000/0.057 |
| 0.50 | 0.3147 | 0.3221 | +0.297 | 12.864 | 15.680 | +21.9% | 0.6793 | 0.5431 | -20.0% | 0.423/0.096/0.152 | 0.480/0.000/0.063 |
| 0.80 | 0.3186 | 0.3211 | +0.102 | 13.353 | 16.272 | +21.9% | 0.8138 | 0.5877 | -27.8% | 0.406/0.196/0.203 | 0.499/0.000/0.089 |
| 0.90 | 0.3205 | 0.3215 | +0.041 | 13.597 | 16.476 | +21.2% | 0.9358 | 0.6341 | -32.2% | 0.398/0.302/0.225 | 0.513/0.007/0.114 |
| 1.00 | 0.3227 | 0.3190 | -0.150 | 13.908 | 17.150 | +23.3% | 0.9073 | 0.8049 | -11.3% | 0.377/0.270/0.250 | 0.542/0.050/0.212 |
| 1.20 | 0.3273 | 0.3312 | +0.157 | 14.679 | 20.147 | +37.3% | 0.8899 | 0.9492 | +6.7% | 0.344/0.327/0.208 | 0.650/0.072/0.228 |
| 1.50 | 0.3254 | 0.3248 | -0.025 | 13.776 | 18.514 | +34.4% | 0.7812 | 0.8409 | +7.6% | 0.308/0.297/0.167 | 0.585/0.066/0.190 |
| 2.00 | 0.3035 | 0.3110 | +0.298 | 9.838 | 15.237 | +54.9% | 0.6899 | 0.7479 | +8.4% | 0.252/0.305/0.125 | 0.540/0.061/0.147 |
| 3.00 | 0.2734 | 0.2885 | +0.604 | 7.120 | 11.973 | +68.2% | 0.5648 | 0.6086 | +7.8% | 0.165/0.310/0.083 | 0.462/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3213 \| 0.2652 | 0.0012 \| 0.0000 | 0.1317 \| 0.0568 | 0.0470 \| 0.1724 | 0.0388 \| 0.0325 | 0.5400 \| 0.5269 |
| 0.90 | 0.2980 \| 0.2459 | 0.0012 \| 0.0068 | 0.2253 \| 0.1131 | 0.1184 \| 0.2239 | 0.0454 \| 0.0373 | 0.6883 \| 0.6269 |
| 1.00 | 0.2821 \| 0.2328 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.1054 \| 0.2647 | 0.0473 \| 0.0387 | 0.6861 \| 0.7958 |
| 1.20 | 0.2575 \| 0.2125 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.1070 \| 0.3899 | 0.0550 \| 0.0400 | 0.6658 \| 0.9385 |
| 2.00 | 0.1885 \| 0.1556 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.1068 \| 0.3357 | 0.0479 \| 0.0426 | 0.4685 \| 0.7394 |
| 3.00 | 0.1238 \| 0.1021 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.1015 \| 0.3111 | 0.0464 \| 0.0434 | 0.3553 \| 0.6017 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 51.111 | 51.931 | +1.6% | 51.931 | +1.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 51.111 | 51.833 | +1.4% | 51.833 | +1.4% |
| Simulation 1 | max velocity (m/s) | 29.334 | 29.562 | +0.8% | 29.562 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.334 | 29.528 | +0.7% | 29.528 | +0.7% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.8% | 0.087 | +0.8% |
| Simulation 1 | time to apogee (s) | 3.480 | 3.502 | +0.6% | 3.502 | +0.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.313 | +0.3% | 15.313 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.991 | 3.253 | +8.8% | 3.253 | +8.8% |
| Simulation 1 | ground-hit velocity (m/s) | 4.127 | 4.139 | +0.3% | 4.139 | +0.3% |
| Simulation 1 | flight time (s) | 15.999 | 15.781 | -1.4% | 15.781 | -1.4% |
| Simulation 2 | apogee (m) | 136.516 | 143.273 | +4.9% | 143.273 | +4.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 136.516 | 142.722 | +4.5% | 142.722 | +4.5% |
| Simulation 2 | max velocity (m/s) | 53.307 | 54.164 | +1.6% | 54.164 | +1.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.307 | 54.007 | +1.3% | 54.007 | +1.3% |
| Simulation 2 | max Mach | 0.157 | 0.159 | +1.6% | 0.159 | +1.6% |
| Simulation 2 | time to apogee (s) | 5.317 | 5.514 | +3.7% | 5.514 | +3.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.581 | +0.1% | 17.581 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.808 | 3.067 | +9.2% | 3.067 | +9.2% |
| Simulation 2 | ground-hit velocity (m/s) | 4.100 | 4.134 | +0.8% | 4.134 | +0.8% |
| Simulation 2 | flight time (s) | 38.325 | 40.345 | +5.3% | 40.345 | +5.3% |
| Simulation 3 - too short delay | apogee (m) | 280.501 | 301.267 | +7.4% | 301.267 | +7.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 280.501 | 299.349 | +6.7% | 299.349 | +6.7% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.334 | 99.137 | +4.0% | 99.137 | +4.0% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.334 | 98.353 | +3.2% | 98.353 | +3.2% |
| Simulation 3 - too short delay | max Mach | 0.280 | 0.292 | +4.0% | 0.292 | +4.0% |
| Simulation 3 - too short delay | time to apogee (s) | 5.441 | 5.610 | +3.1% | 5.610 | +3.1% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.531 | +0.8% | 17.531 | +0.8% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.498 | 2.760 | +10.5% | 2.760 | +10.5% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.122 | 4.114 | -0.2% | 4.114 | -0.2% |
| Simulation 3 - too short delay | flight time (s) | 73.099 | 78.613 | +7.5% | 78.613 | +7.5% |
| Simulation 4 | apogee (m) | 319.372 | 346.217 | +8.4% | 346.217 | +8.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 319.372 | 343.747 | +7.6% | 343.747 | +7.6% |
| Simulation 4 | max velocity (m/s) | 95.334 | 99.137 | +4.0% | 99.137 | +4.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.334 | 98.353 | +3.2% | 98.353 | +3.2% |
| Simulation 4 | max Mach | 0.280 | 0.292 | +4.0% | 0.292 | +4.0% |
| Simulation 4 | time to apogee (s) | 7.346 | 7.521 | +2.4% | 7.521 | +2.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.531 | +0.8% | 17.531 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.498 | 2.760 | +10.5% | 2.760 | +10.5% |
| Simulation 4 | ground-hit velocity (m/s) | 4.231 | 4.114 | -2.8% | 4.114 | -2.8% |
| Simulation 4 | flight time (s) | 84.253 | 91.282 | +8.3% | 91.282 | +8.3% |
| Simulation 5 | apogee (m) | 322.470 | 351.728 | +9.1% | 351.728 | +9.1% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 322.470 | 349.005 | +8.2% | 349.005 | +8.2% |
| Simulation 5 | max velocity (m/s) | 95.334 | 99.137 | +4.0% | 99.137 | +4.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.334 | 98.353 | +3.2% | 98.353 | +3.2% |
| Simulation 5 | max Mach | 0.280 | 0.292 | +4.0% | 0.292 | +4.0% |
| Simulation 5 | time to apogee (s) | 7.859 | 8.218 | +4.6% | 8.218 | +4.6% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.531 | +0.8% | 17.531 | +0.8% |
| Simulation 5 | stability off rail (cal) | 2.498 | 2.760 | +10.5% | 2.760 | +10.5% |
| Simulation 5 | ground-hit velocity (m/s) | 4.005 | 4.114 | +2.7% | 4.114 | +2.7% |
| Simulation 5 | flight time (s) | 84.841 | 92.782 | +9.4% | 92.782 | +9.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 50.564 | 51.315 | +1.5% | 51.574 | +2.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 50.564 | 51.217 | +1.3% | 51.474 | +1.8% |
| Simulation 1 | max velocity (m/s) | 29.236 | 29.483 | +0.8% | 29.466 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.236 | 29.449 | +0.7% | 29.431 | +0.7% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +1.1% | 0.087 | +0.8% |
| Simulation 1 | time to apogee (s) | 3.461 | 3.480 | +0.6% | 3.502 | +1.2% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.313 | +0.3% | 15.313 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.284 | 3.253 | +42.4% | 2.742 | +20.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.071 | 4.597 | +12.9% | 4.597 | +12.9% |
| Simulation 1 | flight time (s) | 15.894 | 16.005 | +0.7% | 16.002 | +0.7% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.298 | 0.000 | -100.0% | 7.441 | +2.0% |
| Simulation 1 | landing distance from the pad (m) | 19.372 | 14.125 | -27.1% | 18.661 | -3.7% |
| Simulation 2 | apogee (m) | 135.297 | 141.353 | +4.5% | 142.200 | +5.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 135.297 | 140.811 | +4.1% | 141.654 | +4.7% |
| Simulation 2 | max velocity (m/s) | 53.202 | 54.076 | +1.6% | 54.056 | +1.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.202 | 53.918 | +1.3% | 53.899 | +1.3% |
| Simulation 2 | max Mach | 0.157 | 0.160 | +1.8% | 0.159 | +1.6% |
| Simulation 2 | time to apogee (s) | 5.263 | 5.431 | +3.2% | 5.468 | +3.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.580 | +0.1% | 17.580 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.188 | 3.067 | +40.2% | 2.613 | +19.4% |
| Simulation 2 | ground-hit velocity (m/s) | 4.171 | 4.593 | +10.1% | 4.593 | +10.1% |
| Simulation 2 | flight time (s) | 38.024 | 39.842 | +4.8% | 40.072 | +5.4% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.265 | 0.000 | -100.0% | 6.490 | +3.6% |
| Simulation 2 | landing distance from the pad (m) | 52.243 | 45.427 | -13.0% | 54.443 | +4.2% |
| Simulation 3 - too short delay | apogee (m) | 278.781 | 297.785 | +6.8% | 299.554 | +7.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 278.781 | 295.875 | +6.1% | 297.640 | +6.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.204 | 99.037 | +4.0% | 99.022 | +4.0% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.204 | 98.250 | +3.2% | 98.237 | +3.2% |
| Simulation 3 - too short delay | max Mach | 0.281 | 0.292 | +4.1% | 0.292 | +4.0% |
| Simulation 3 - too short delay | time to apogee (s) | 5.415 | 5.591 | +3.3% | 5.601 | +3.4% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.868 | 2.760 | +47.8% | 2.305 | +23.4% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.186 | 4.574 | +9.3% | 4.574 | +9.3% |
| Simulation 3 - too short delay | flight time (s) | 72.681 | 77.766 | +7.0% | 78.197 | +7.6% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 111.101 | 102.556 | -7.7% | 119.439 | +7.5% |
| Simulation 4 | apogee (m) | 316.857 | 341.099 | +7.7% | 343.730 | +8.5% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 316.857 | 338.639 | +6.9% | 341.264 | +7.7% |
| Simulation 4 | max velocity (m/s) | 95.324 | 99.037 | +3.9% | 99.022 | +3.9% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.324 | 98.250 | +3.1% | 98.237 | +3.1% |
| Simulation 4 | max Mach | 0.281 | 0.292 | +4.0% | 0.292 | +3.9% |
| Simulation 4 | time to apogee (s) | 7.289 | 7.450 | +2.2% | 7.483 | +2.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 4 | stability off rail (cal) | 1.868 | 2.760 | +47.8% | 2.305 | +23.4% |
| Simulation 4 | ground-hit velocity (m/s) | 4.151 | 4.574 | +10.2% | 4.574 | +10.2% |
| Simulation 4 | flight time (s) | 83.621 | 90.009 | +7.6% | 90.663 | +8.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 4 | landing distance from the pad (m) | 121.093 | 108.810 | -10.1% | 131.705 | +8.8% |
| Simulation 5 | apogee (m) | 319.893 | 346.121 | +8.2% | 349.141 | +9.1% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 319.893 | 343.428 | +7.4% | 346.430 | +8.3% |
| Simulation 5 | max velocity (m/s) | 95.257 | 99.037 | +4.0% | 99.022 | +4.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.257 | 98.250 | +3.1% | 98.237 | +3.1% |
| Simulation 5 | max Mach | 0.281 | 0.292 | +4.1% | 0.292 | +4.0% |
| Simulation 5 | time to apogee (s) | 7.843 | 8.142 | +3.8% | 8.210 | +4.7% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 5 | stability off rail (cal) | 1.868 | 2.760 | +47.8% | 2.305 | +23.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.148 | 4.574 | +10.3% | 4.574 | +10.3% |
| Simulation 5 | flight time (s) | 84.351 | 91.474 | +8.4% | 92.305 | +9.4% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 5 | landing distance from the pad (m) | 113.470 | 96.554 | -14.9% | 124.858 | +10.0% |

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
| 0.10 | 3.5158 | 3.5681 | +0.334 | 18.519 | 24.625 | +33.0% | 0.6255 | 0.5637 | -9.9% | 0.502/0.002/0.121 | 0.515/0.000/0.048 |
| 0.30 | 3.5186 | 3.5698 | +0.327 | 18.626 | 24.749 | +32.9% | 0.6377 | 0.5471 | -14.2% | 0.498/0.008/0.132 | 0.495/0.000/0.052 |
| 0.50 | 3.5243 | 3.5704 | +0.294 | 18.848 | 25.032 | +32.8% | 0.6638 | 0.5526 | -16.7% | 0.490/0.022/0.152 | 0.495/0.000/0.057 |
| 0.80 | 3.5487 | 3.5628 | +0.090 | 19.441 | 25.929 | +33.4% | 0.7549 | 0.5808 | -23.1% | 0.470/0.082/0.203 | 0.500/0.000/0.081 |
| 0.90 | 3.5609 | 3.5657 | +0.031 | 19.727 | 26.291 | +33.3% | 0.8378 | 0.6115 | -27.0% | 0.462/0.151/0.225 | 0.504/0.002/0.105 |
| 1.00 | 3.5736 | 3.5711 | -0.016 | 20.090 | 26.797 | +33.4% | 0.8119 | 0.7329 | -9.7% | 0.437/0.125/0.250 | 0.503/0.020/0.210 |
| 1.20 | 3.5822 | 3.6848 | +0.655 | 21.003 | 32.173 | +53.2% | 0.7838 | 0.8351 | +6.6% | 0.399/0.177/0.208 | 0.571/0.039/0.225 |
| 1.50 | 3.5196 | 3.6616 | +0.906 | 19.314 | 31.787 | +64.6% | 0.6783 | 0.7587 | +11.9% | 0.357/0.154/0.167 | 0.535/0.036/0.188 |
| 2.00 | 3.3577 | 3.4987 | +0.900 | 13.176 | 25.346 | +92.4% | 0.5849 | 0.6549 | +12.0% | 0.292/0.168/0.125 | 0.475/0.035/0.145 |
| 3.00 | 3.1025 | 3.2951 | +1.229 | 8.844 | 18.174 | +105.5% | 0.4558 | 0.5173 | +13.5% | 0.192/0.181/0.083 | 0.394/0.033/0.090 |

## Static aerodynamics, α = 2° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.4511 | 3.5231 | +0.460 | 19.993 | 25.878 | +29.4% | 0.6327 | 0.5702 | -9.9% | 0.502/0.002/0.121 | 0.521/0.000/0.049 |
| 0.30 | 3.4540 | 3.5231 | +0.441 | 20.099 | 26.054 | +29.6% | 0.6450 | 0.5534 | -14.2% | 0.498/0.008/0.132 | 0.501/0.000/0.052 |
| 0.50 | 3.4601 | 3.5239 | +0.408 | 20.321 | 26.345 | +29.6% | 0.6714 | 0.5590 | -16.7% | 0.490/0.022/0.152 | 0.501/0.000/0.058 |
| 0.80 | 3.4845 | 3.5180 | +0.214 | 20.914 | 27.249 | +30.3% | 0.7636 | 0.5874 | -23.1% | 0.470/0.082/0.203 | 0.506/0.000/0.082 |
| 0.90 | 3.4967 | 3.5214 | +0.157 | 21.200 | 27.612 | +30.2% | 0.8474 | 0.6185 | -27.0% | 0.462/0.151/0.225 | 0.510/0.002/0.106 |
| 1.00 | 3.5098 | 3.5272 | +0.112 | 21.570 | 28.118 | +30.4% | 0.8212 | 0.7413 | -9.7% | 0.437/0.125/0.250 | 0.509/0.020/0.212 |
| 1.20 | 3.5224 | 3.6392 | +0.745 | 22.615 | 33.637 | +48.7% | 0.7928 | 0.8447 | +6.6% | 0.399/0.177/0.208 | 0.578/0.040/0.228 |
| 1.50 | 3.4660 | 3.6149 | +0.950 | 21.233 | 33.359 | +57.1% | 0.6861 | 0.7674 | +11.9% | 0.357/0.154/0.167 | 0.541/0.036/0.190 |
| 2.00 | 3.2959 | 3.4547 | +1.014 | 14.910 | 26.743 | +79.4% | 0.5916 | 0.6624 | +12.0% | 0.292/0.168/0.125 | 0.480/0.036/0.147 |
| 3.00 | 3.0546 | 3.2657 | +1.347 | 10.544 | 19.080 | +80.9% | 0.4611 | 0.5233 | +13.5% | 0.192/0.181/0.083 | 0.399/0.033/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3999 \| 0.3235 | 0.0009 \| 0.0000 | 0.1317 \| 0.0518 | 0.0259 \| 0.1455 | 0.0015 \| 0.0263 | 0.5599 \| 0.5471 |
| 0.90 | 0.3708 \| 0.3000 | 0.0009 \| 0.0024 | 0.2253 \| 0.1051 | 0.0595 \| 0.1669 | 0.0028 \| 0.0370 | 0.6593 \| 0.6115 |
| 1.00 | 0.3511 \| 0.2840 | 0.0009 \| 0.0196 | 0.2500 \| 0.2100 | 0.0517 \| 0.1790 | 0.0031 \| 0.0403 | 0.6568 \| 0.7329 |
| 1.20 | 0.3205 \| 0.2592 | 0.0377 \| 0.0391 | 0.2083 \| 0.2250 | 0.0534 \| 0.2647 | 0.0037 \| 0.0471 | 0.6236 \| 0.8351 |
| 2.00 | 0.2346 \| 0.1898 | 0.0003 \| 0.0352 | 0.1250 \| 0.1450 | 0.0547 \| 0.2490 | 0.0063 \| 0.0359 | 0.4209 \| 0.6549 |
| 3.00 | 0.1540 \| 0.1306 | 0.0002 \| 0.0330 | 0.0833 \| 0.0900 | 0.0521 \| 0.2301 | 0.0099 \| 0.0337 | 0.2995 \| 0.5173 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9087.899 | 9590.273 | +5.5% | 9590.273 | +5.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9087.899 | 9758.010 | +7.4% | 9758.010 | +7.4% |
| Simulation 1 | max velocity (m/s) | 442.014 | 443.019 | +0.2% | 443.019 | +0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 442.014 | 452.426 | +2.4% | 452.426 | +2.4% |
| Simulation 1 | max Mach | 1.370 | 1.375 | +0.4% | 1.375 | +0.4% |
| Simulation 1 | time to apogee (s) | 43.818 | 45.278 | +3.3% | 45.278 | +3.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.479 | +0.2% | 36.479 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.514 | 2.839 | +12.9% | 2.839 | +12.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.045 | 7.034 | -0.2% | 7.034 | -0.2% |
| Simulation 1 | flight time (s) | 371.180 | 393.913 | +6.1% | 393.913 | +6.1% |
| Simulation 2 | apogee (m) | 10718.493 | 11137.512 | +3.9% | 11137.512 | +3.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10718.493 | 11400.277 | +6.4% | 11400.277 | +6.4% |
| Simulation 2 | max velocity (m/s) | 409.962 | 410.773 | +0.2% | 410.773 | +0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.962 | 420.756 | +2.6% | 420.756 | +2.6% |
| Simulation 2 | max Mach | 1.282 | 1.283 | +0.1% | 1.283 | +0.1% |
| Simulation 2 | time to apogee (s) | 48.482 | 49.655 | +2.4% | 49.655 | +2.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 2.874 | 3.204 | +11.5% | 3.204 | +11.5% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.301 | -0.2% | 7.301 | -0.2% |
| Simulation 2 | flight time (s) | 402.540 | 421.342 | +4.7% | 421.342 | +4.7% |
| Simulation 4 | apogee (m) | 8045.253 | 8594.277 | +6.8% | 8594.277 | +6.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8045.253 | 8690.947 | +8.0% | 8690.947 | +8.0% |
| Simulation 4 | max velocity (m/s) | 430.057 | 435.440 | +1.3% | 435.440 | +1.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 430.057 | 442.575 | +2.9% | 442.575 | +2.9% |
| Simulation 4 | max Mach | 1.323 | 1.341 | +1.4% | 1.341 | +1.4% |
| Simulation 4 | time to apogee (s) | 39.964 | 41.672 | +4.3% | 41.672 | +4.3% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 2.638 | 2.959 | +12.2% | 2.959 | +12.2% |
| Simulation 4 | ground-hit velocity (m/s) | 7.086 | 7.075 | -0.2% | 7.075 | -0.2% |
| Simulation 4 | flight time (s) | 338.203 | 362.601 | +7.2% | 362.601 | +7.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9078.986 | 9523.621 | +4.9% | 9580.171 | +5.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9078.986 | 9689.698 | +6.7% | 9747.654 | +7.4% |
| Simulation 1 | max velocity (m/s) | 441.944 | 442.926 | +0.2% | 442.960 | +0.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 441.944 | 452.355 | +2.4% | 452.371 | +2.4% |
| Simulation 1 | max Mach | 1.370 | 1.375 | +0.4% | 1.375 | +0.4% |
| Simulation 1 | time to apogee (s) | 43.818 | 45.092 | +2.9% | 45.275 | +3.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.479 | +0.2% | 36.479 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.935 | 2.839 | +46.7% | 2.386 | +23.3% |
| Simulation 1 | ground-hit velocity (m/s) | 7.044 | 7.312 | +3.8% | 7.312 | +3.8% |
| Simulation 1 | flight time (s) | 371.748 | 392.338 | +5.5% | 393.692 | +5.9% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 3.049 | 0.000 | -100.0% | 3.138 | +2.9% |
| Simulation 1 | landing distance from the pad (m) | 275.412 | 580.136 | +110.6% | 238.719 | -13.3% |
| Simulation 2 | apogee (m) | 10702.146 | 10547.249 | -1.4% | 11118.904 | +3.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10702.146 | 10788.478 | +0.8% | 11380.976 | +6.3% |
| Simulation 2 | max velocity (m/s) | 409.874 | 410.804 | +0.2% | 410.703 | +0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.874 | 420.951 | +2.7% | 420.690 | +2.6% |
| Simulation 2 | max Mach | 1.282 | 1.283 | +0.1% | 1.283 | +0.1% |
| Simulation 2 | time to apogee (s) | 48.482 | 48.147 | -0.7% | 49.642 | +2.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.697 | +0.4% | 14.697 | +0.4% |
| Simulation 2 | stability off rail (cal) | 1.668 | 3.204 | +92.1% | 2.204 | +32.2% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.570 | +3.5% | 7.570 | +3.5% |
| Simulation 2 | flight time (s) | 401.579 | 407.458 | +1.5% | 421.030 | +4.8% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.443 | 0.000 | -100.0% | 7.749 | +4.1% |
| Simulation 2 | landing distance from the pad (m) | 116.806 | 3304.485 | +2729.0% | 43.657 | -62.6% |
| Simulation 4 | apogee (m) | 8036.633 | 8460.382 | +5.3% | 8584.192 | +6.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8036.633 | 8555.140 | +6.5% | 8680.718 | +8.0% |
| Simulation 4 | max velocity (m/s) | 429.987 | 435.357 | +1.2% | 435.379 | +1.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 429.987 | 442.540 | +2.9% | 442.518 | +2.9% |
| Simulation 4 | max Mach | 1.323 | 1.342 | +1.4% | 1.341 | +1.4% |
| Simulation 4 | time to apogee (s) | 39.914 | 41.289 | +3.4% | 41.670 | +4.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 1.784 | 2.959 | +65.9% | 2.279 | +27.7% |
| Simulation 4 | ground-hit velocity (m/s) | 7.085 | 7.352 | +3.8% | 7.352 | +3.8% |
| Simulation 4 | flight time (s) | 338.674 | 359.108 | +6.0% | 362.424 | +7.0% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 4.863 | 0.000 | -100.0% | 4.932 | +1.4% |
| Simulation 4 | landing distance from the pad (m) | 236.714 | 1103.878 | +366.3% | 199.591 | -15.7% |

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
| 0.10 | 1.7056 | 1.7404 | +0.457 | 16.769 | 22.317 | +33.1% | 0.6682 | 0.5626 | -15.8% | 0.544/0.002/0.121 | 0.517/0.000/0.045 |
| 0.30 | 1.7074 | 1.7417 | +0.449 | 16.928 | 22.524 | +33.1% | 0.6842 | 0.5520 | -19.3% | 0.540/0.012/0.132 | 0.504/0.000/0.048 |
| 0.50 | 1.7113 | 1.7427 | +0.411 | 17.267 | 22.990 | +33.1% | 0.7206 | 0.5668 | -21.4% | 0.531/0.037/0.152 | 0.514/0.000/0.053 |
| 0.80 | 1.7252 | 1.7393 | +0.185 | 18.236 | 24.457 | +34.1% | 0.8625 | 0.6362 | -26.2% | 0.510/0.149/0.203 | 0.561/0.000/0.076 |
| 0.90 | 1.7320 | 1.7413 | +0.122 | 18.740 | 25.142 | +34.2% | 1.0058 | 0.7095 | -29.5% | 0.501/0.280/0.225 | 0.604/0.007/0.099 |
| 1.00 | 1.7387 | 1.7440 | +0.069 | 19.262 | 26.511 | +37.6% | 0.9542 | 1.0262 | +7.5% | 0.474/0.230/0.250 | 0.767/0.050/0.210 |
| 1.20 | 1.7372 | 1.7974 | +0.790 | 18.587 | 31.688 | +70.5% | 0.9348 | 1.0516 | +12.5% | 0.433/0.294/0.208 | 0.756/0.071/0.225 |
| 1.50 | 1.6663 | 1.7230 | +0.744 | 13.029 | 25.054 | +92.3% | 0.8371 | 0.9488 | +13.3% | 0.388/0.282/0.167 | 0.696/0.066/0.188 |
| 2.00 | 1.5491 | 1.6323 | +1.092 | 9.119 | 18.507 | +102.9% | 0.7472 | 0.8387 | +12.3% | 0.317/0.305/0.125 | 0.633/0.061/0.145 |
| 3.00 | 1.3782 | 1.4806 | +1.343 | 6.360 | 13.105 | +106.1% | 0.6144 | 0.6829 | +11.1% | 0.208/0.323/0.083 | 0.538/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.6691 | 1.7153 | +0.607 | 18.252 | 23.538 | +29.0% | 0.6759 | 0.5691 | -15.8% | 0.544/0.002/0.121 | 0.523/0.000/0.046 |
| 0.30 | 1.6711 | 1.7152 | +0.578 | 18.411 | 23.825 | +29.4% | 0.6921 | 0.5583 | -19.3% | 0.540/0.012/0.132 | 0.510/0.000/0.049 |
| 0.50 | 1.6754 | 1.7164 | +0.539 | 18.750 | 24.300 | +29.6% | 0.7289 | 0.5733 | -21.4% | 0.531/0.037/0.152 | 0.519/0.000/0.054 |
| 0.80 | 1.6899 | 1.7146 | +0.324 | 19.718 | 25.772 | +30.7% | 0.8724 | 0.6435 | -26.2% | 0.510/0.149/0.203 | 0.567/0.000/0.076 |
| 0.90 | 1.6971 | 1.7171 | +0.263 | 20.223 | 26.459 | +30.8% | 1.0174 | 0.7177 | -29.5% | 0.501/0.280/0.225 | 0.610/0.007/0.100 |
| 1.00 | 1.7043 | 1.7209 | +0.218 | 20.749 | 27.830 | +34.1% | 0.9651 | 1.0380 | +7.5% | 0.474/0.230/0.250 | 0.775/0.050/0.212 |
| 1.20 | 1.7027 | 1.7734 | +0.928 | 20.158 | 33.156 | +64.5% | 0.9455 | 1.0637 | +12.5% | 0.433/0.294/0.208 | 0.764/0.072/0.228 |
| 1.50 | 1.6305 | 1.6949 | +0.845 | 14.796 | 26.702 | +80.5% | 0.8467 | 0.9597 | +13.3% | 0.388/0.282/0.167 | 0.704/0.066/0.190 |
| 2.00 | 1.5148 | 1.6023 | +1.148 | 10.768 | 20.138 | +87.0% | 0.7558 | 0.8484 | +12.3% | 0.317/0.305/0.125 | 0.640/0.061/0.147 |
| 3.00 | 1.3659 | 1.4572 | +1.198 | 7.987 | 14.690 | +83.9% | 0.6215 | 0.6907 | +11.1% | 0.208/0.323/0.083 | 0.544/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4657 \| 0.3768 | 0.0012 \| 0.0000 | 0.1317 \| 0.0482 | 0.0214 \| 0.1271 | 0.0000 \| 0.0000 | 0.6200 \| 0.5520 |
| 0.90 | 0.4319 \| 0.3494 | 0.0012 \| 0.0068 | 0.2253 \| 0.0992 | 0.0869 \| 0.2542 | 0.0000 \| 0.0000 | 0.7452 \| 0.7095 |
| 1.00 | 0.4089 \| 0.3308 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.0735 \| 0.4359 | 0.0000 \| 0.0000 | 0.7336 \| 1.0262 |
| 1.20 | 0.3732 \| 0.3019 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.0788 \| 0.4536 | 0.0000 \| 0.0000 | 0.6983 \| 1.0516 |
| 2.00 | 0.2732 \| 0.2210 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.0872 \| 0.4121 | 0.0000 \| 0.0000 | 0.4857 \| 0.8387 |
| 3.00 | 0.1794 \| 0.1451 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.0879 \| 0.3927 | 0.0000 \| 0.0000 | 0.3508 \| 0.6829 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2219.892 | 2411.254 | +8.6% | 2411.254 | +8.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2219.892 | 2401.180 | +8.2% | 2401.180 | +8.2% |
| Simulation 1 | max velocity (m/s) | 197.187 | 202.996 | +2.9% | 202.996 | +2.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.187 | 202.272 | +2.6% | 202.272 | +2.6% |
| Simulation 1 | max Mach | 0.585 | 0.603 | +3.0% | 0.603 | +3.0% |
| Simulation 1 | time to apogee (s) | 24.250 | 25.393 | +4.7% | 25.393 | +4.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 4.904 | 5.310 | +8.3% | 5.310 | +8.3% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.471 | -0.9% | 7.471 | -0.9% |
| Simulation 1 | flight time (s) | 176.785 | 190.603 | +7.8% | 190.603 | +7.8% |
| Simulation 2 | apogee (m) | 1572.458 | 1668.612 | +6.1% | 1668.612 | +6.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1572.458 | 1664.309 | +5.8% | 1664.309 | +5.8% |
| Simulation 2 | max velocity (m/s) | 143.991 | 148.132 | +2.9% | 148.132 | +2.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.991 | 147.824 | +2.7% | 147.824 | +2.7% |
| Simulation 2 | max Mach | 0.427 | 0.439 | +2.9% | 0.439 | +2.9% |
| Simulation 2 | time to apogee (s) | 20.081 | 20.791 | +3.5% | 20.791 | +3.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 4.842 | 5.248 | +8.4% | 5.248 | +8.4% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 2 | flight time (s) | 137.680 | 145.351 | +5.6% | 145.351 | +5.6% |
| Simulation 3 | apogee (m) | 645.574 | 659.349 | +2.1% | 659.349 | +2.1% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 645.574 | 658.758 | +2.0% | 658.758 | +2.0% |
| Simulation 3 | max velocity (m/s) | 89.526 | 90.196 | +0.7% | 90.196 | +0.7% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.526 | 90.136 | +0.7% | 90.136 | +0.7% |
| Simulation 3 | max Mach | 0.264 | 0.266 | +0.8% | 0.266 | +0.8% |
| Simulation 3 | time to apogee (s) | 14.731 | 14.911 | +1.2% | 14.911 | +1.2% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 5.739 | 6.137 | +6.9% | 6.137 | +6.9% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 3 | flight time (s) | 76.471 | 78.414 | +2.5% | 78.414 | +2.5% |
| Simulation 4 | apogee (m) | 1104.149 | 1139.663 | +3.2% | 1139.663 | +3.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1104.149 | 1137.226 | +3.0% | 1137.226 | +3.0% |
| Simulation 4 | max velocity (m/s) | 137.331 | 137.760 | +0.3% | 137.760 | +0.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.331 | 137.550 | +0.2% | 137.550 | +0.2% |
| Simulation 4 | max Mach | 0.405 | 0.406 | +0.3% | 0.406 | +0.3% |
| Simulation 4 | time to apogee (s) | 18.770 | 19.180 | +2.2% | 19.180 | +2.2% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 5.830 | 6.226 | +6.8% | 6.226 | +6.8% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.526 | -0.8% | 7.526 | -0.8% |
| Simulation 4 | flight time (s) | 106.814 | 110.178 | +3.1% | 110.178 | +3.1% |
| Simulation 5 | apogee (m) | 1222.485 | 1288.370 | +5.4% | 1288.370 | +5.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1222.485 | 1286.714 | +5.3% | 1286.714 | +5.3% |
| Simulation 5 | max velocity (m/s) | 133.724 | 136.450 | +2.0% | 136.450 | +2.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.724 | 136.306 | +1.9% | 136.306 | +1.9% |
| Simulation 5 | max Mach | 0.395 | 0.403 | +2.1% | 0.403 | +2.1% |
| Simulation 5 | time to apogee (s) | 17.085 | 17.620 | +3.1% | 17.620 | +3.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.380 | +0.1% | 32.380 | +0.1% |
| Simulation 5 | stability off rail (cal) | 5.118 | 5.532 | +8.1% | 5.532 | +8.1% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 5 | flight time (s) | 113.645 | 119.518 | +5.2% | 119.518 | +5.2% |
| Simulation 6 | apogee (m) | 1635.273 | 1746.371 | +6.8% | 1746.371 | +6.8% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1635.273 | 1743.434 | +6.6% | 1743.434 | +6.6% |
| Simulation 6 | max velocity (m/s) | 160.793 | 164.757 | +2.5% | 164.757 | +2.5% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.793 | 164.519 | +2.3% | 164.519 | +2.3% |
| Simulation 6 | max Mach | 0.476 | 0.488 | +2.5% | 0.488 | +2.5% |
| Simulation 6 | time to apogee (s) | 18.935 | 19.722 | +4.2% | 19.722 | +4.2% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.637 | -0.0% | 32.637 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.883 | 5.301 | +8.6% | 5.301 | +8.6% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 6 | flight time (s) | 140.371 | 148.859 | +6.0% | 148.859 | +6.0% |
| Simulation 7 | apogee (m) | 1413.527 | 1494.705 | +5.7% | 1494.705 | +5.7% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1413.527 | 1491.573 | +5.5% | 1491.573 | +5.5% |
| Simulation 7 | max velocity (m/s) | 138.612 | 142.117 | +2.5% | 142.117 | +2.5% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.612 | 141.879 | +2.4% | 141.879 | +2.4% |
| Simulation 7 | max Mach | 0.410 | 0.421 | +2.5% | 0.421 | +2.5% |
| Simulation 7 | time to apogee (s) | 18.873 | 19.487 | +3.3% | 19.487 | +3.3% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.073 | -0.1% | 20.073 | -0.1% |
| Simulation 7 | stability off rail (cal) | 5.066 | 5.462 | +7.8% | 5.462 | +7.8% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 7 | flight time (s) | 127.189 | 133.734 | +5.1% | 133.734 | +5.1% |
| Simulation 8 | apogee (m) | 1639.328 | 1772.503 | +8.1% | 1772.503 | +8.1% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1639.328 | 1768.734 | +7.9% | 1768.734 | +7.9% |
| Simulation 8 | max velocity (m/s) | 181.315 | 185.046 | +2.1% | 185.046 | +2.1% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.315 | 184.733 | +1.9% | 184.733 | +1.9% |
| Simulation 8 | max Mach | 0.536 | 0.547 | +2.1% | 0.547 | +2.1% |
| Simulation 8 | time to apogee (s) | 18.265 | 19.195 | +5.1% | 19.195 | +5.1% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.637 | -0.0% | 32.637 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.883 | 5.301 | +8.6% | 5.301 | +8.6% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 8 | flight time (s) | 139.688 | 149.852 | +7.3% | 149.852 | +7.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2206.661 | 2294.022 | +4.0% | 2395.673 | +8.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2206.661 | 2284.252 | +3.5% | 2385.635 | +8.1% |
| Simulation 1 | max velocity (m/s) | 197.166 | 204.031 | +3.5% | 203.021 | +3.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.166 | 203.295 | +3.1% | 202.295 | +2.6% |
| Simulation 1 | max Mach | 0.586 | 0.607 | +3.7% | 0.603 | +3.0% |
| Simulation 1 | time to apogee (s) | 24.200 | 24.754 | +2.3% | 25.330 | +4.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 3.628 | 5.310 | +46.4% | 4.325 | +19.2% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.734 | +2.6% | 7.734 | +2.6% |
| Simulation 1 | flight time (s) | 176.327 | 183.925 | +4.3% | 189.952 | +7.7% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.620 | 0.000 | -100.0% | 6.745 | +1.9% |
| Simulation 1 | landing distance from the pad (m) | 19.065 | 646.088 | +3288.9% | 17.372 | -8.9% |
| Simulation 2 | apogee (m) | 1566.062 | 1613.162 | +3.0% | 1661.488 | +6.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1566.062 | 1608.935 | +2.7% | 1657.192 | +5.8% |
| Simulation 2 | max velocity (m/s) | 143.956 | 148.833 | +3.4% | 148.129 | +2.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.956 | 148.522 | +3.2% | 147.820 | +2.7% |
| Simulation 2 | max Mach | 0.427 | 0.443 | +3.6% | 0.440 | +2.9% |
| Simulation 2 | time to apogee (s) | 20.081 | 20.426 | +1.7% | 20.766 | +3.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 3.574 | 5.248 | +46.8% | 4.278 | +19.7% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 2 | flight time (s) | 137.487 | 142.169 | +3.4% | 145.115 | +5.5% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.578 | 0.000 | -100.0% | 6.613 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 67.324 | 334.397 | +396.7% | 49.812 | -26.0% |
| Simulation 3 | apogee (m) | 635.637 | 575.898 | -9.4% | 647.773 | +1.9% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 635.637 | 575.314 | -9.5% | 647.177 | +1.8% |
| Simulation 3 | max velocity (m/s) | 89.514 | 91.938 | +2.7% | 90.220 | +0.8% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.514 | 91.876 | +2.6% | 90.160 | +0.7% |
| Simulation 3 | max Mach | 0.265 | 0.274 | +3.4% | 0.267 | +0.8% |
| Simulation 3 | time to apogee (s) | 14.681 | 13.976 | -4.8% | 14.805 | +0.8% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 4.259 | 6.137 | +44.1% | 5.000 | +17.4% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 3 | flight time (s) | 75.834 | 72.843 | -3.9% | 77.884 | +2.7% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 8.008 | 0.000 | -100.0% | 8.030 | +0.3% |
| Simulation 3 | landing distance from the pad (m) | 28.761 | 327.781 | +1039.7% | 47.299 | +64.5% |
| Simulation 4 | apogee (m) | 1083.240 | 949.272 | -12.4% | 1112.418 | +2.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1083.240 | 947.068 | -12.6% | 1110.004 | +2.5% |
| Simulation 4 | max velocity (m/s) | 137.316 | 139.707 | +1.7% | 137.815 | +0.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.316 | 139.486 | +1.6% | 137.603 | +0.2% |
| Simulation 4 | max Mach | 0.406 | 0.415 | +2.2% | 0.408 | +0.4% |
| Simulation 4 | time to apogee (s) | 18.670 | 17.680 | -5.3% | 18.990 | +1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 4.518 | 6.226 | +37.8% | 5.213 | +15.4% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.787 | +2.6% | 7.787 | +2.6% |
| Simulation 4 | flight time (s) | 105.209 | 97.973 | -6.9% | 108.744 | +3.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.853 | 0.000 | -100.0% | 6.972 | +1.7% |
| Simulation 4 | landing distance from the pad (m) | 104.128 | 669.049 | +542.5% | 157.978 | +51.7% |
| Simulation 5 | apogee (m) | 1221.423 | 1280.639 | +4.8% | 1287.390 | +5.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1221.423 | 1278.991 | +4.7% | 1285.734 | +5.3% |
| Simulation 5 | max velocity (m/s) | 133.585 | 136.458 | +2.2% | 136.421 | +2.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.585 | 136.313 | +2.0% | 136.276 | +2.0% |
| Simulation 5 | max Mach | 0.395 | 0.404 | +2.3% | 0.403 | +2.1% |
| Simulation 5 | time to apogee (s) | 17.076 | 17.562 | +2.8% | 17.619 | +3.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.380 | +0.1% | 32.380 | +0.1% |
| Simulation 5 | stability off rail (cal) | 4.387 | 5.532 | +26.1% | 4.972 | +13.3% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 5 | flight time (s) | 113.644 | 119.243 | +4.9% | 119.522 | +5.2% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 3.472 | 0.000 | -100.0% | 3.535 | +1.8% |
| Simulation 5 | landing distance from the pad (m) | 154.305 | 12.508 | -91.9% | 149.520 | -3.1% |
| Simulation 6 | apogee (m) | 1622.010 | 1653.257 | +1.9% | 1732.475 | +6.8% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1622.010 | 1650.448 | +1.8% | 1729.546 | +6.6% |
| Simulation 6 | max velocity (m/s) | 160.181 | 164.823 | +2.9% | 164.438 | +2.7% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.181 | 164.579 | +2.7% | 164.198 | +2.5% |
| Simulation 6 | max Mach | 0.476 | 0.494 | +3.7% | 0.489 | +2.7% |
| Simulation 6 | time to apogee (s) | 18.902 | 19.142 | +1.3% | 19.655 | +4.0% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.022 | 5.301 | +75.4% | 3.709 | +22.7% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 9.960 | +34.1% | 9.960 | +34.1% |
| Simulation 6 | flight time (s) | 139.685 | 143.315 | +2.6% | 148.260 | +6.1% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 11.494 | 0.000 | -100.0% | 11.611 | +1.0% |
| Simulation 6 | landing distance from the pad (m) | 636.596 | 142.035 | -77.7% | 644.227 | +1.2% |
| Simulation 7 | apogee (m) | 1409.425 | 1463.310 | +3.8% | 1490.262 | +5.7% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1409.425 | 1460.215 | +3.6% | 1487.132 | +5.5% |
| Simulation 7 | max velocity (m/s) | 138.564 | 142.444 | +2.8% | 142.092 | +2.5% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.564 | 142.204 | +2.6% | 141.854 | +2.4% |
| Simulation 7 | max Mach | 0.410 | 0.423 | +3.0% | 0.421 | +2.6% |
| Simulation 7 | time to apogee (s) | 18.873 | 19.268 | +2.1% | 19.476 | +3.2% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.073 | -0.1% | 20.073 | -0.1% |
| Simulation 7 | stability off rail (cal) | 3.973 | 5.462 | +37.5% | 4.608 | +16.0% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 7 | flight time (s) | 127.069 | 132.039 | +3.9% | 133.641 | +5.2% |
| Simulation 7 | peak AoA in the 2 s after rail exit (deg) | 5.486 | 0.000 | -100.0% | 5.690 | +3.7% |
| Simulation 7 | landing distance from the pad (m) | 92.893 | 191.441 | +106.1% | 81.861 | -11.9% |
| Simulation 8 | apogee (m) | 1637.692 | 1764.796 | +7.8% | 1771.407 | +8.2% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1637.692 | 1761.041 | +7.5% | 1767.638 | +7.9% |
| Simulation 8 | max velocity (m/s) | 181.074 | 185.024 | +2.2% | 185.019 | +2.2% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.074 | 184.711 | +2.0% | 184.705 | +2.0% |
| Simulation 8 | max Mach | 0.535 | 0.547 | +2.3% | 0.547 | +2.2% |
| Simulation 8 | time to apogee (s) | 18.273 | 19.148 | +4.8% | 19.195 | +5.0% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.637 | -0.0% | 32.637 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.153 | 5.301 | +27.6% | 4.745 | +14.3% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 8 | flight time (s) | 139.571 | 149.582 | +7.2% | 149.858 | +7.4% |
| Simulation 8 | peak AoA in the 2 s after rail exit (deg) | 3.470 | 0.000 | -100.0% | 3.507 | +1.1% |
| Simulation 8 | landing distance from the pad (m) | 194.849 | 47.168 | -75.8% | 196.980 | +1.1% |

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
| 0.10 | 0.4966 | 0.4959 | -0.030 | 39.847 | 40.047 | +0.5% | 1.7931 | 1.5226 | -15.1% | 0.636/1.036/0.121 | 1.476/0.000/0.047 |
| 0.30 | 0.4966 | 0.4959 | -0.030 | 39.847 | 40.047 | +0.5% | 1.7811 | 1.4857 | -16.6% | 0.631/1.018/0.132 | 1.436/0.000/0.049 |
| 0.50 | 0.4966 | 0.4957 | -0.040 | 39.847 | 40.074 | +0.6% | 1.8140 | 1.5002 | -17.3% | 0.621/1.041/0.152 | 1.446/0.000/0.054 |
| 0.80 | 0.4785 | 0.4937 | +0.612 | 39.847 | 40.297 | +1.1% | 1.9104 | 1.5708 | -17.8% | 0.596/1.111/0.203 | 1.494/0.000/0.077 |
| 0.90 | 0.4785 | 0.4934 | +0.597 | 39.847 | 40.339 | +1.2% | 1.9546 | 1.6216 | -17.0% | 0.585/1.144/0.225 | 1.517/0.003/0.101 |
| 1.00 | 0.4785 | 0.4930 | +0.582 | 39.847 | 40.382 | +1.3% | 1.9860 | 1.7654 | -11.1% | 0.554/1.182/0.250 | 1.530/0.026/0.210 |
| 1.20 | 0.4785 | 0.4941 | +0.626 | 39.847 | 40.257 | +1.0% | 2.2060 | 1.7983 | -18.5% | 0.506/1.492/0.208 | 1.525/0.048/0.225 |
| 1.50 | 0.4785 | 0.4917 | +0.532 | 39.847 | 40.534 | +1.7% | 1.8244 | 1.7513 | -4.0% | 0.453/1.205/0.167 | 1.520/0.044/0.188 |
| 2.00 | 0.3878 | 0.4880 | +4.040 | 39.847 | 41.010 | +2.9% | 1.5839 | 1.6725 | +5.6% | 0.370/1.089/0.125 | 1.484/0.043/0.145 |
| 3.00 | 0.4992 | 0.4872 | -0.483 | 39.847 | 41.344 | +3.8% | 1.3317 | 1.5303 | +14.9% | 0.243/1.005/0.083 | 1.401/0.039/0.090 |

## Static aerodynamics, α = 2° (configuration [D12-7], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.4918 | 0.4920 | +0.011 | 40.906 | 40.887 | -0.0% | 1.8137 | 1.5401 | -15.1% | 0.636/1.036/0.121 | 1.493/0.000/0.048 |
| 0.30 | 0.4918 | 0.4920 | +0.011 | 40.906 | 40.887 | -0.0% | 1.8016 | 1.5027 | -16.6% | 0.631/1.018/0.132 | 1.453/0.000/0.050 |
| 0.50 | 0.4918 | 0.4918 | +0.002 | 40.906 | 40.915 | +0.0% | 1.8348 | 1.5175 | -17.3% | 0.621/1.041/0.152 | 1.463/0.000/0.055 |
| 0.80 | 0.4741 | 0.4897 | +0.628 | 40.906 | 41.187 | +0.7% | 1.9323 | 1.5888 | -17.8% | 0.596/1.111/0.203 | 1.511/0.000/0.078 |
| 0.90 | 0.4741 | 0.4893 | +0.613 | 40.906 | 41.234 | +0.8% | 1.9770 | 1.6403 | -17.0% | 0.585/1.144/0.225 | 1.535/0.003/0.102 |
| 1.00 | 0.4741 | 0.4890 | +0.598 | 40.906 | 41.279 | +0.9% | 2.0088 | 1.7857 | -11.1% | 0.554/1.182/0.250 | 1.547/0.026/0.212 |
| 1.20 | 0.4741 | 0.4895 | +0.619 | 40.906 | 41.276 | +0.9% | 2.2314 | 1.8189 | -18.5% | 0.506/1.492/0.208 | 1.543/0.049/0.228 |
| 1.50 | 0.4741 | 0.4867 | +0.507 | 40.906 | 41.673 | +1.9% | 1.8454 | 1.7714 | -4.0% | 0.453/1.205/0.167 | 1.537/0.045/0.190 |
| 2.00 | 0.3858 | 0.4831 | +3.927 | 40.906 | 42.151 | +3.0% | 1.6021 | 1.6917 | +5.6% | 0.370/1.089/0.125 | 1.501/0.044/0.147 |
| 3.00 | 0.4942 | 0.4824 | -0.478 | 40.906 | 42.490 | +3.9% | 1.3470 | 1.5479 | +14.9% | 0.243/1.005/0.083 | 1.417/0.040/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4441 \| 0.3603 | 0.0010 \| 0.0000 | 0.1317 \| 0.0492 | 0.1970 \| 1.0516 | 0.0220 \| 0.0245 | 0.7959 \| 1.4857 |
| 0.90 | 0.4119 \| 0.3341 | 0.0010 \| 0.0033 | 0.2253 \| 0.1009 | 0.2156 \| 1.1572 | 0.0226 \| 0.0261 | 0.8764 \| 1.6216 |
| 1.00 | 0.3899 \| 0.3163 | 0.0010 \| 0.0256 | 0.2500 \| 0.2100 | 0.2204 \| 1.1869 | 0.0228 \| 0.0266 | 0.8842 \| 1.7654 |
| 1.20 | 0.3559 \| 0.2887 | 0.0378 \| 0.0480 | 0.2083 \| 0.2250 | 0.2620 \| 1.2094 | 0.0319 \| 0.0271 | 0.8959 \| 1.7983 |
| 2.00 | 0.2606 \| 0.2114 | 0.0003 \| 0.0434 | 0.1250 \| 0.1450 | 0.1970 \| 1.2446 | 0.0163 \| 0.0281 | 0.5991 \| 1.6725 |
| 3.00 | 0.1711 \| 0.1388 | 0.0002 \| 0.0394 | 0.0833 \| 0.0900 | 0.1774 \| 1.2337 | 0.0126 \| 0.0284 | 0.4446 \| 1.5303 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.884 | 316.776 | +12.0% | 316.776 | +12.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.884 | 315.295 | +11.5% | 315.295 | +11.5% |
| Simulation 1 | max velocity (m/s) | 119.439 | 129.544 | +8.5% | 129.544 | +8.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.439 | 128.672 | +7.7% | 128.672 | +7.7% |
| Simulation 1 | max Mach | 0.351 | 0.381 | +8.5% | 0.381 | +8.5% |
| Simulation 1 | time to apogee (s) | 5.918 | 6.298 | +6.4% | 6.298 | +6.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.586 | +0.3% | 18.586 | +0.3% |
| Simulation 1 | stability off rail (cal) | 1.883 | 1.835 | -2.6% | 1.835 | -2.6% |
| Simulation 1 | ground-hit velocity (m/s) | 3.919 | 3.883 | -0.9% | 3.883 | -0.9% |
| Simulation 1 | flight time (s) | 75.518 | 82.263 | +8.9% | 82.263 | +8.9% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.231 | 313.739 | +11.2% | 316.246 | +12.1% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.231 | 312.268 | +10.6% | 314.767 | +11.5% |
| Simulation 1 | max velocity (m/s) | 119.293 | 129.358 | +8.4% | 129.458 | +8.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.293 | 128.486 | +7.7% | 128.586 | +7.8% |
| Simulation 1 | max Mach | 0.351 | 0.381 | +8.6% | 0.381 | +8.5% |
| Simulation 1 | time to apogee (s) | 5.940 | 6.260 | +5.4% | 6.300 | +6.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.584 | +0.2% | 18.584 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.386 | 1.835 | +32.4% | 1.378 | -0.5% |
| Simulation 1 | ground-hit velocity (m/s) | 3.730 | 4.368 | +17.1% | 4.368 | +17.1% |
| Simulation 1 | flight time (s) | 75.512 | 81.327 | +7.7% | 85.127 | +12.7% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.057 | 0.000 | -100.0% | 6.142 | +1.4% |
| Simulation 1 | landing distance from the pad (m) | 129.529 | 104.474 | -19.3% | 157.136 | +21.3% |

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
| 0.10 | 1.5404 | 1.5527 | +0.121 | 28.592 | 35.207 | +23.1% | 0.8769 | 0.8555 | -2.4% | 0.416/0.339/0.121 | 0.800/0.000/0.055 |
| 0.30 | 1.5423 | 1.5543 | +0.118 | 29.064 | 35.793 | +23.2% | 0.8946 | 0.8535 | -4.6% | 0.413/0.350/0.132 | 0.795/0.000/0.059 |
| 0.50 | 1.5463 | 1.5567 | +0.103 | 30.105 | 37.113 | +23.3% | 0.9292 | 0.8674 | -6.6% | 0.406/0.370/0.152 | 0.803/0.000/0.065 |
| 0.80 | 1.5640 | 1.5648 | +0.008 | 33.435 | 41.467 | +24.0% | 1.0142 | 0.9148 | -9.8% | 0.390/0.421/0.203 | 0.825/0.000/0.090 |
| 0.90 | 1.5735 | 1.5713 | -0.022 | 35.450 | 44.010 | +24.1% | 1.0520 | 0.9631 | -8.4% | 0.383/0.444/0.225 | 0.835/0.013/0.116 |
| 1.00 | 1.5830 | 1.5916 | +0.085 | 37.659 | 56.089 | +48.9% | 1.0822 | 1.1719 | +8.3% | 0.363/0.470/0.250 | 0.872/0.089/0.210 |
| 1.20 | 1.5824 | 1.5916 | +0.091 | 34.995 | 48.918 | +39.8% | 1.0695 | 1.2605 | +17.9% | 0.331/0.530/0.208 | 0.931/0.104/0.225 |
| 1.50 | 1.4791 | 1.5316 | +0.518 | 16.507 | 32.919 | +99.4% | 0.9824 | 1.1857 | +20.7% | 0.297/0.519/0.167 | 0.901/0.097/0.188 |
| 2.00 | 1.3977 | 1.4616 | +0.628 | 11.364 | 23.082 | +103.1% | 0.9115 | 1.0726 | +17.7% | 0.242/0.544/0.125 | 0.838/0.090/0.145 |
| 3.00 | 1.2733 | 1.3538 | +0.792 | 7.735 | 15.806 | +104.4% | 0.8024 | 0.9164 | +14.2% | 0.159/0.560/0.083 | 0.744/0.082/0.090 |

## Static aerodynamics, α = 2° (configuration [H148R-0; H148R-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.5258 | 1.5431 | +0.171 | 29.527 | 35.935 | +21.7% | 0.8869 | 0.8653 | -2.4% | 0.416/0.339/0.121 | 0.809/0.000/0.056 |
| 0.30 | 1.5278 | 1.5441 | +0.160 | 29.999 | 36.572 | +21.9% | 0.9049 | 0.8633 | -4.6% | 0.413/0.350/0.132 | 0.804/0.000/0.059 |
| 0.50 | 1.5322 | 1.5468 | +0.144 | 31.040 | 37.895 | +22.1% | 0.9398 | 0.8774 | -6.6% | 0.406/0.370/0.152 | 0.812/0.000/0.065 |
| 0.80 | 1.5507 | 1.5557 | +0.049 | 34.369 | 42.255 | +22.9% | 1.0259 | 0.9253 | -9.8% | 0.390/0.421/0.203 | 0.834/0.000/0.091 |
| 0.90 | 1.5607 | 1.5626 | +0.018 | 36.385 | 44.799 | +23.1% | 1.0640 | 0.9742 | -8.4% | 0.383/0.444/0.225 | 0.844/0.013/0.117 |
| 1.00 | 1.5708 | 1.5845 | +0.135 | 38.599 | 56.879 | +47.4% | 1.0946 | 1.1854 | +8.3% | 0.363/0.470/0.250 | 0.882/0.090/0.212 |
| 1.20 | 1.5695 | 1.5823 | +0.126 | 36.047 | 49.823 | +38.2% | 1.0818 | 1.2750 | +17.9% | 0.331/0.530/0.208 | 0.942/0.105/0.228 |
| 1.50 | 1.4619 | 1.5182 | +0.554 | 17.817 | 33.981 | +90.7% | 0.9937 | 1.1993 | +20.7% | 0.297/0.519/0.167 | 0.912/0.098/0.190 |
| 2.00 | 1.3785 | 1.4455 | +0.660 | 12.518 | 24.119 | +92.7% | 0.9220 | 1.0849 | +17.7% | 0.242/0.544/0.125 | 0.847/0.091/0.147 |
| 3.00 | 1.2611 | 1.3396 | +0.772 | 8.860 | 16.717 | +88.7% | 0.8116 | 0.9269 | +14.2% | 0.159/0.560/0.083 | 0.753/0.083/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3049 \| 0.2478 | 0.0015 \| 0.0000 | 0.1317 \| 0.0586 | 0.1512 \| 0.5162 | 0.0014 \| 0.0308 | 0.5908 \| 0.8535 |
| 0.90 | 0.2828 \| 0.2298 | 0.0015 \| 0.0127 | 0.2253 \| 0.1158 | 0.1789 \| 0.5604 | 0.0028 \| 0.0445 | 0.6913 \| 0.9631 |
| 1.00 | 0.2677 \| 0.2175 | 0.0015 \| 0.0894 | 0.2500 \| 0.2100 | 0.1856 \| 0.6064 | 0.0031 \| 0.0485 | 0.7079 \| 1.1719 |
| 1.20 | 0.2443 \| 0.1985 | 0.0382 \| 0.1041 | 0.2083 \| 0.2250 | 0.1903 \| 0.6771 | 0.0039 \| 0.0558 | 0.6850 \| 1.2605 |
| 2.00 | 0.1789 \| 0.1454 | 0.0004 \| 0.0900 | 0.1250 \| 0.1450 | 0.1974 \| 0.6507 | 0.0075 \| 0.0416 | 0.5092 \| 1.0726 |
| 3.00 | 0.1174 \| 0.0954 | 0.0003 \| 0.0821 | 0.0833 \| 0.0900 | 0.1945 \| 0.6098 | 0.0089 \| 0.0390 | 0.4044 \| 0.9164 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 678.539 | 727.458 | +7.2% | 727.458 | +7.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 678.539 | 718.166 | +5.8% | 718.166 | +5.8% |
| Simulation 1 | max velocity (m/s) | 159.008 | 165.133 | +3.9% | 165.133 | +3.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 159.008 | 162.743 | +2.3% | 162.743 | +2.3% |
| Simulation 1 | max Mach | 0.468 | 0.487 | +3.9% | 0.487 | +3.9% |
| Simulation 1 | time to apogee (s) | 10.981 | 11.464 | +4.4% | 11.464 | +4.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.786 | -0.5% | 19.786 | -0.5% |
| Simulation 1 | stability off rail (cal) | 2.185 | 2.287 | +4.7% | 2.287 | +4.7% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 5.919 | -0.3% | 5.919 | -0.3% |
| Simulation 1 | flight time (s) | 63.414 | 68.354 | +7.8% | 68.365 | +7.8% |
| Simulation 2 | apogee (m) | 1383.020 | 1529.160 | +10.6% | 1529.160 | +10.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1383.020 | 1478.978 | +6.9% | 1478.978 | +6.9% |
| Simulation 2 | max velocity (m/s) | 175.765 | 185.515 | +5.5% | 185.515 | +5.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.765 | 182.211 | +3.7% | 182.211 | +3.7% |
| Simulation 2 | max Mach | 0.518 | 0.547 | +5.6% | 0.547 | +5.6% |
| Simulation 2 | time to apogee (s) | 16.292 | 16.868 | +3.5% | 16.868 | +3.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 2.128 | 2.239 | +5.2% | 2.239 | +5.2% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.042 | -0.3% | 6.042 | -0.3% |
| Simulation 2 | flight time (s) | 102.144 | 113.620 | +11.2% | 113.620 | +11.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 675.194 | 716.956 | +6.2% | 724.448 | +7.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 675.194 | 707.764 | +4.8% | 715.186 | +5.9% |
| Simulation 1 | max velocity (m/s) | 158.859 | 165.027 | +3.9% | 165.033 | +3.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 158.859 | 162.630 | +2.4% | 162.641 | +2.4% |
| Simulation 1 | max Mach | 0.468 | 0.487 | +4.0% | 0.487 | +3.9% |
| Simulation 1 | time to apogee (s) | 11.015 | 11.367 | +3.2% | 11.483 | +4.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.785 | -0.5% | 19.785 | -0.5% |
| Simulation 1 | stability off rail (cal) | 1.845 | 2.287 | +24.0% | 2.014 | +9.2% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 6.248 | +5.2% | 6.248 | +5.2% |
| Simulation 1 | flight time (s) | 63.103 | 67.875 | +7.6% | 68.327 | +8.3% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 5.513 | 0.000 | -100.0% | 5.767 | +4.6% |
| Simulation 1 | landing distance from the pad (m) | 35.235 | 32.916 | -6.6% | 42.465 | +20.5% |
| Simulation 2 | apogee (m) | 1375.926 | 1484.020 | +7.9% | 1522.608 | +10.7% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1375.926 | 1434.699 | +4.3% | 1472.561 | +7.0% |
| Simulation 2 | max velocity (m/s) | 175.590 | 185.414 | +5.6% | 185.424 | +5.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.590 | 182.101 | +3.7% | 182.119 | +3.7% |
| Simulation 2 | max Mach | 0.518 | 0.548 | +5.7% | 0.547 | +5.6% |
| Simulation 2 | time to apogee (s) | 16.241 | 16.569 | +2.0% | 16.888 | +4.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 1.700 | 2.239 | +31.7% | 1.894 | +11.4% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.364 | +5.0% | 6.364 | +5.0% |
| Simulation 2 | flight time (s) | 102.428 | 111.314 | +8.7% | 113.439 | +10.8% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.199 | 0.000 | -100.0% | 7.436 | +3.3% |
| Simulation 2 | landing distance from the pad (m) | 33.681 | 217.417 | +545.5% | 49.528 | +47.1% |

## Summary

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ (M≤2) | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +1.376 | +92.0% | +15.6% | +6.5% | +0.8% |
| pods_powered | +40.248 | +111.1% | +15.2% | +234.8% | +46.7% |
| pods_winglets | +1.262 | +117.8% | -23.2% | +5.9% | +3.4% |
| simple_conical_nose | +0.736 | +84.9% | -33.6% | +9.0% | +4.3% |
| simple_model_rocket | +0.881 | +84.9% | -32.2% | +9.1% | +4.0% |
| spaceport_final | +1.490 | +108.3% | -27.0% | +6.8% | +1.3% |
| spaceport_subscale_rev4 | +1.511 | +107.3% | -29.5% | +8.6% | +2.9% |
| tube_fin_rocket | +4.040 | +4.4% | -41.0% | +12.0% | +8.5% |
| two_stage | +0.983 | +104.9% | +22.1% | +10.6% | +5.5% |
