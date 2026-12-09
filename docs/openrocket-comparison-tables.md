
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
| 0.10 | 1.2037 | 1.2247 | +0.371 | 14.631 | 18.338 | +25.3% | 0.8018 | 0.8382 | +4.5% | 0.514/0.167/0.121 | 0.794/0.000/0.044 |
| 0.30 | 1.2047 | 1.2254 | +0.366 | 14.711 | 18.438 | +25.3% | 0.8148 | 0.8416 | +3.3% | 0.509/0.174/0.132 | 0.796/0.000/0.046 |
| 0.50 | 1.2066 | 1.2255 | +0.333 | 14.879 | 18.673 | +25.5% | 0.8388 | 0.8462 | +0.9% | 0.501/0.185/0.152 | 0.795/0.000/0.051 |
| 0.80 | 1.2161 | 1.2218 | +0.102 | 15.327 | 19.449 | +26.9% | 0.8969 | 0.8686 | -3.2% | 0.481/0.212/0.203 | 0.796/0.000/0.072 |
| 0.90 | 1.2208 | 1.2232 | +0.041 | 15.543 | 19.756 | +27.1% | 0.9224 | 0.8949 | -3.0% | 0.472/0.225/0.225 | 0.797/0.003/0.095 |
| 1.00 | 1.2260 | 1.2139 | -0.214 | 15.802 | 19.873 | +25.8% | 0.9359 | 1.0376 | +10.9% | 0.447/0.239/0.250 | 0.806/0.022/0.210 |
| 1.20 | 1.2347 | 1.2642 | +0.521 | 16.230 | 24.412 | +50.4% | 0.9030 | 1.0884 | +20.5% | 0.408/0.286/0.208 | 0.819/0.044/0.225 |
| 1.50 | 1.2198 | 1.2637 | +0.775 | 14.443 | 23.449 | +62.4% | 0.7947 | 0.9918 | +24.8% | 0.366/0.262/0.167 | 0.764/0.040/0.188 |
| 2.00 | 1.1457 | 1.1991 | +0.944 | 10.032 | 18.002 | +79.5% | 0.7008 | 0.8558 | +22.1% | 0.299/0.277/0.125 | 0.671/0.040/0.145 |
| 3.00 | 1.0340 | 1.1032 | +1.221 | 6.918 | 13.108 | +89.5% | 0.5684 | 0.6721 | +18.2% | 0.196/0.289/0.083 | 0.545/0.037/0.090 |

## Static aerodynamics, α = 2° (configuration [H669-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.1721 | 1.2028 | +0.542 | 15.823 | 19.299 | +22.0% | 0.8110 | 0.8478 | +4.5% | 0.514/0.167/0.121 | 0.803/0.000/0.044 |
| 0.30 | 1.1731 | 1.2026 | +0.521 | 15.904 | 19.442 | +22.2% | 0.8241 | 0.8513 | +3.3% | 0.509/0.174/0.132 | 0.805/0.000/0.046 |
| 0.50 | 1.1752 | 1.2024 | +0.480 | 16.072 | 19.701 | +22.6% | 0.8484 | 0.8559 | +0.9% | 0.501/0.185/0.152 | 0.805/0.000/0.051 |
| 0.80 | 1.1849 | 1.1998 | +0.263 | 16.520 | 20.480 | +24.0% | 0.9072 | 0.8785 | -3.2% | 0.481/0.212/0.203 | 0.805/0.000/0.073 |
| 0.90 | 1.1897 | 1.2014 | +0.205 | 16.736 | 20.789 | +24.2% | 0.9330 | 0.9052 | -3.0% | 0.472/0.225/0.225 | 0.806/0.003/0.096 |
| 1.00 | 1.1951 | 1.1926 | -0.043 | 17.000 | 20.906 | +23.0% | 0.9466 | 1.0495 | +10.9% | 0.447/0.239/0.250 | 0.815/0.022/0.212 |
| 1.20 | 1.2049 | 1.2424 | +0.662 | 17.524 | 25.575 | +45.9% | 0.9134 | 1.1009 | +20.5% | 0.408/0.286/0.208 | 0.829/0.045/0.228 |
| 1.50 | 1.1907 | 1.2388 | +0.848 | 15.957 | 24.774 | +55.3% | 0.8039 | 1.0032 | +24.8% | 0.366/0.262/0.167 | 0.773/0.041/0.190 |
| 2.00 | 1.1120 | 1.1713 | +1.047 | 11.412 | 19.318 | +69.3% | 0.7089 | 0.8656 | +22.1% | 0.299/0.277/0.125 | 0.679/0.040/0.147 |
| 3.00 | 1.0053 | 1.0748 | +1.227 | 8.275 | 14.428 | +74.4% | 0.5750 | 0.6798 | +18.2% | 0.196/0.289/0.083 | 0.551/0.038/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4141 \| 0.4180 | 0.0010 \| 0.0000 | 0.1317 \| 0.0459 | 0.0878 \| 0.3275 | 0.0023 \| 0.0502 | 0.6369 \| 0.8416 |
| 0.90 | 0.3840 \| 0.3876 | 0.0010 \| 0.0028 | 0.2253 \| 0.0952 | 0.1011 \| 0.3366 | 0.0044 \| 0.0726 | 0.7158 \| 0.8949 |
| 1.00 | 0.3636 \| 0.3670 | 0.0010 \| 0.0221 | 0.2500 \| 0.2100 | 0.1038 \| 0.3593 | 0.0049 \| 0.0793 | 0.7233 \| 1.0376 |
| 1.20 | 0.3318 \| 0.3350 | 0.0378 \| 0.0440 | 0.2083 \| 0.2250 | 0.1043 \| 0.3928 | 0.0061 \| 0.0916 | 0.6883 \| 1.0884 |
| 2.00 | 0.2429 \| 0.2452 | 0.0003 \| 0.0396 | 0.1250 \| 0.1450 | 0.1032 \| 0.3583 | 0.0115 \| 0.0676 | 0.4829 \| 0.8558 |
| 3.00 | 0.1595 \| 0.1610 | 0.0002 \| 0.0371 | 0.0833 \| 0.0900 | 0.0982 \| 0.3205 | 0.0154 \| 0.0634 | 0.3566 \| 0.6721 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 593.509 | 586.125 | -1.2% | 586.125 | -1.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 593.509 | 585.842 | -1.3% | 585.842 | -1.3% |
| Simulation 1 | max velocity (m/s) | 135.494 | 135.424 | -0.1% | 135.424 | -0.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.494 | 135.373 | -0.1% | 135.373 | -0.1% |
| Simulation 1 | max Mach | 0.398 | 0.398 | -0.0% | 0.398 | -0.0% |
| Simulation 1 | time to apogee (s) | 10.329 | 10.234 | -0.9% | 10.234 | -0.9% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.299 | +0.7% | 53.299 | +0.7% |
| Simulation 1 | stability off rail (cal) | 4.465 | 4.798 | +7.5% | 4.798 | +7.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.171 | 4.185 | +0.3% | 4.185 | +0.3% |
| Simulation 1 | flight time (s) | 61.761 | 64.776 | +4.9% | 64.776 | +4.9% |
| Simulation 2 | apogee (m) | 698.305 | 691.190 | -1.0% | 691.190 | -1.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 698.305 | 689.672 | -1.2% | 689.672 | -1.2% |
| Simulation 2 | max velocity (m/s) | 140.840 | 141.009 | +0.1% | 141.009 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.840 | 140.807 | -0.0% | 140.807 | -0.0% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.1% | 0.415 | +0.1% |
| Simulation 2 | time to apogee (s) | 11.440 | 11.359 | -0.7% | 11.359 | -0.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 4.309 | 4.655 | +8.0% | 4.655 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.198 | 4.177 | -0.5% | 4.177 | -0.5% |
| Simulation 2 | flight time (s) | 68.955 | 70.397 | +2.1% | 70.397 | +2.1% |
| Simulation 3 | apogee (m) | 2225.020 | 2183.971 | -1.8% | 2183.970 | -1.8% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2225.020 | 2179.592 | -2.0% | 2179.591 | -2.0% |
| Simulation 3 | max velocity (m/s) | 388.658 | 383.809 | -1.2% | 383.809 | -1.2% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.658 | 382.828 | -1.5% | 382.828 | -1.5% |
| Simulation 3 | max Mach | 1.147 | 1.133 | -1.2% | 1.133 | -1.2% |
| Simulation 3 | time to apogee (s) | 17.377 | 17.202 | -1.0% | 17.202 | -1.0% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 3.276 | 3.622 | +10.6% | 3.622 | +10.6% |
| Simulation 3 | ground-hit velocity (m/s) | 4.458 | 4.430 | -0.6% | 4.430 | -0.6% |
| Simulation 3 | flight time (s) | 129.686 | 130.145 | +0.4% | 130.199 | +0.4% |
| Simulation 4 | apogee (m) | 898.191 | 888.799 | -1.0% | 888.799 | -1.0% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 898.191 | 888.274 | -1.1% | 888.274 | -1.1% |
| Simulation 4 | max velocity (m/s) | 190.929 | 190.911 | -0.0% | 190.911 | -0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.929 | 190.807 | -0.1% | 190.807 | -0.1% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.0% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.219 | 12.106 | -0.9% | 12.106 | -0.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 4.207 | 4.537 | +7.8% | 4.537 | +7.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.139 | 4.228 | +2.1% | 4.228 | +2.1% |
| Simulation 4 | flight time (s) | 76.647 | 78.659 | +2.6% | 78.641 | +2.6% |
| Simulation 5 | apogee (m) | 1159.623 | 1152.593 | -0.6% | 1152.593 | -0.6% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1159.623 | 1151.735 | -0.7% | 1151.735 | -0.7% |
| Simulation 5 | max velocity (m/s) | 242.545 | 242.959 | +0.2% | 242.959 | +0.2% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.545 | 242.778 | +0.1% | 242.778 | +0.1% |
| Simulation 5 | max Mach | 0.713 | 0.714 | +0.2% | 0.714 | +0.2% |
| Simulation 5 | time to apogee (s) | 13.462 | 13.379 | -0.6% | 13.379 | -0.6% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.940 | 4.267 | +8.3% | 4.267 | +8.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.291 | 4.286 | -0.1% | 4.286 | -0.1% |
| Simulation 5 | flight time (s) | 87.043 | 89.692 | +3.0% | 89.751 | +3.1% |
| Simulation 6 | apogee (m) | 227.408 | 226.143 | -0.6% | 226.143 | -0.6% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 227.408 | 225.644 | -0.8% | 225.644 | -0.8% |
| Simulation 6 | max velocity (m/s) | 58.536 | 58.481 | -0.1% | 58.481 | -0.1% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.536 | 58.418 | -0.2% | 58.418 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.172 | -0.1% | 0.172 | -0.1% |
| Simulation 6 | time to apogee (s) | 7.310 | 7.305 | -0.1% | 7.305 | -0.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.914 | +0.0% | 18.914 | +0.0% |
| Simulation 6 | stability off rail (cal) | 4.865 | 5.211 | +7.1% | 5.211 | +7.1% |
| Simulation 6 | ground-hit velocity (m/s) | 4.080 | 4.091 | +0.3% | 4.091 | +0.3% |
| Simulation 6 | flight time (s) | 45.225 | 47.358 | +4.7% | 47.358 | +4.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 592.769 | 585.529 | -1.2% | 585.919 | -1.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 592.769 | 585.247 | -1.3% | 585.636 | -1.2% |
| Simulation 1 | max velocity (m/s) | 135.383 | 135.400 | +0.0% | 135.407 | +0.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.383 | 135.349 | -0.0% | 135.356 | -0.0% |
| Simulation 1 | max Mach | 0.398 | 0.398 | +0.1% | 0.398 | +0.0% |
| Simulation 1 | time to apogee (s) | 10.322 | 10.227 | -0.9% | 10.234 | -0.8% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.299 | +0.7% | 53.299 | +0.7% |
| Simulation 1 | stability off rail (cal) | 3.923 | 4.798 | +22.3% | 4.384 | +11.7% |
| Simulation 1 | ground-hit velocity (m/s) | 4.193 | 4.639 | +10.6% | 4.639 | +10.6% |
| Simulation 1 | flight time (s) | 63.852 | 64.786 | +1.5% | 64.754 | +1.4% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 2.104 | 0.000 | -100.0% | 2.149 | +2.2% |
| Simulation 1 | landing distance from the pad (m) | 96.645 | 78.636 | -18.6% | 99.162 | +2.6% |
| Simulation 2 | apogee (m) | 697.096 | 688.063 | -1.3% | 690.202 | -1.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 697.096 | 686.550 | -1.5% | 688.685 | -1.2% |
| Simulation 2 | max velocity (m/s) | 140.822 | 140.951 | +0.1% | 140.959 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.822 | 140.749 | -0.1% | 140.756 | -0.0% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.2% | 0.415 | +0.1% |
| Simulation 2 | time to apogee (s) | 11.436 | 11.328 | -0.9% | 11.360 | -0.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 3.362 | 4.655 | +38.4% | 3.933 | +17.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.166 | 4.631 | +11.2% | 4.631 | +11.2% |
| Simulation 2 | flight time (s) | 68.536 | 70.379 | +2.7% | 70.485 | +2.8% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 3.899 | 0.000 | -100.0% | 3.917 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 70.860 | 29.830 | -57.9% | 76.986 | +8.6% |
| Simulation 3 | apogee (m) | 2224.057 | 2181.347 | -1.9% | 2183.091 | -1.8% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.057 | 2176.982 | -2.1% | 2178.717 | -2.0% |
| Simulation 3 | max velocity (m/s) | 388.642 | 383.758 | -1.3% | 383.775 | -1.3% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.642 | 382.778 | -1.5% | 382.794 | -1.5% |
| Simulation 3 | max Mach | 1.147 | 1.133 | -1.2% | 1.133 | -1.2% |
| Simulation 3 | time to apogee (s) | 17.389 | 17.188 | -1.2% | 17.201 | -1.1% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 2.734 | 3.622 | +32.5% | 3.213 | +17.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.464 | 4.860 | +8.9% | 4.860 | +8.9% |
| Simulation 3 | flight time (s) | 129.400 | 130.118 | +0.6% | 130.159 | +0.6% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 2.095 | 0.000 | -100.0% | 2.121 | +1.2% |
| Simulation 3 | landing distance from the pad (m) | 175.297 | 119.823 | -31.6% | 178.081 | +1.6% |
| Simulation 4 | apogee (m) | 897.620 | 888.119 | -1.1% | 888.551 | -1.0% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 897.620 | 887.595 | -1.1% | 888.026 | -1.1% |
| Simulation 4 | max velocity (m/s) | 190.849 | 190.888 | +0.0% | 190.892 | +0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.849 | 190.784 | -0.0% | 190.788 | -0.0% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.1% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.215 | 12.100 | -0.9% | 12.106 | -0.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 3.745 | 4.537 | +21.1% | 4.184 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 4.249 | 4.677 | +10.1% | 4.677 | +10.1% |
| Simulation 4 | flight time (s) | 76.487 | 78.699 | +2.9% | 78.726 | +2.9% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 1.772 | 0.000 | -100.0% | 1.814 | +2.3% |
| Simulation 4 | landing distance from the pad (m) | 116.126 | 98.612 | -15.1% | 121.621 | +4.7% |
| Simulation 5 | apogee (m) | 1158.712 | 1151.853 | -0.6% | 1152.348 | -0.5% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1158.712 | 1150.996 | -0.7% | 1151.489 | -0.6% |
| Simulation 5 | max velocity (m/s) | 242.771 | 242.937 | +0.1% | 242.942 | +0.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.771 | 242.756 | -0.0% | 242.761 | -0.0% |
| Simulation 5 | max Mach | 0.714 | 0.714 | +0.1% | 0.714 | +0.1% |
| Simulation 5 | time to apogee (s) | 13.478 | 13.373 | -0.8% | 13.378 | -0.7% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.521 | 4.267 | +21.2% | 3.946 | +12.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.343 | 4.730 | +8.9% | 4.730 | +8.9% |
| Simulation 5 | flight time (s) | 86.934 | 89.705 | +3.2% | 89.728 | +3.2% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 1.602 | 0.000 | -100.0% | 1.645 | +2.7% |
| Simulation 5 | landing distance from the pad (m) | 135.368 | 114.543 | -15.4% | 141.502 | +4.5% |
| Simulation 6 | apogee (m) | 226.361 | 223.376 | -1.3% | 225.294 | -0.5% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 226.361 | 222.882 | -1.5% | 224.795 | -0.7% |
| Simulation 6 | max velocity (m/s) | 58.447 | 58.421 | -0.0% | 58.408 | -0.1% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.447 | 58.358 | -0.2% | 58.345 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.173 | +0.2% | 0.172 | -0.0% |
| Simulation 6 | time to apogee (s) | 7.326 | 7.258 | -0.9% | 7.304 | -0.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.914 | +0.0% | 18.914 | +0.0% |
| Simulation 6 | stability off rail (cal) | 3.482 | 5.211 | +49.7% | 4.154 | +19.3% |
| Simulation 6 | ground-hit velocity (m/s) | 3.955 | 4.554 | +15.1% | 4.554 | +15.1% |
| Simulation 6 | flight time (s) | 44.905 | 47.262 | +5.3% | 47.409 | +5.6% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 5.947 | 0.000 | -100.0% | 6.036 | +1.5% |
| Simulation 6 | landing distance from the pad (m) | 44.022 | 18.882 | -57.1% | 50.891 | +15.6% |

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
| 0.10 | 0.6664 | 0.6708 | +0.130 | 26.015 | 33.868 | +30.2% | 1.2567 | 1.3998 | +11.4% | 0.656/0.521/0.080 | 1.289/0.082/0.029 |
| 0.30 | 0.6669 | 0.6712 | +0.126 | 26.296 | 34.123 | +29.8% | 1.2810 | 1.4096 | +10.0% | 0.651/0.544/0.086 | 1.290/0.089/0.030 |
| 0.50 | 0.6680 | 0.6717 | +0.109 | 26.898 | 34.698 | +29.0% | 1.3294 | 1.4284 | +7.4% | 0.640/0.589/0.100 | 1.292/0.104/0.033 |
| 0.80 | 0.5339 | 0.6727 | +4.077 | 28.652 | 36.509 | +27.4% | 1.4491 | 1.4820 | +2.3% | 0.614/0.701/0.133 | 1.298/0.138/0.046 |
| 0.90 | 0.4644 | 0.6740 | +6.157 | 29.590 | 37.342 | +26.2% | 1.5020 | 1.5185 | +1.1% | 0.603/0.751/0.148 | 1.300/0.158/0.060 |
| 1.00 | 0.3816 | 0.6777 | +8.701 | 30.753 | 40.191 | +30.7% | 1.5421 | 1.7084 | +10.8% | 0.571/0.807/0.164 | 1.364/0.209/0.136 |
| 1.20 | -0.0491 | 0.6984 | +21.961 | 32.730 | 46.381 | +41.7% | 1.4954 | 1.7928 | +19.9% | 0.521/0.837/0.137 | 1.445/0.202/0.146 |
| 1.50 | -0.6342 | 0.6956 | +39.069 | 28.840 | 39.825 | +38.1% | 1.3481 | 1.6412 | +21.7% | 0.467/0.771/0.109 | 1.351/0.169/0.121 |
| 2.00 | 0.6909 | 0.6788 | -0.357 | 19.075 | 32.085 | +68.2% | 1.2152 | 1.4298 | +17.7% | 0.382/0.751/0.082 | 1.198/0.138/0.094 |
| 3.00 | 0.6013 | 0.6511 | +1.464 | 12.182 | 24.026 | +97.2% | 1.0296 | 1.1556 | +12.2% | 0.251/0.724/0.055 | 0.991/0.107/0.058 |

## Static aerodynamics, α = 2° (configuration [C6-7; 217A3-4,B6-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.6577 | 0.6653 | +0.223 | 27.228 | 34.825 | +27.9% | 1.2711 | 1.4159 | +11.4% | 0.656/0.521/0.080 | 1.303/0.083/0.029 |
| 0.30 | 0.6583 | 0.6657 | +0.218 | 27.509 | 35.079 | +27.5% | 1.2957 | 1.4258 | +10.0% | 0.651/0.544/0.086 | 1.305/0.090/0.030 |
| 0.50 | 0.6595 | 0.6660 | +0.191 | 28.111 | 35.698 | +27.0% | 1.3447 | 1.4448 | +7.4% | 0.640/0.589/0.100 | 1.307/0.105/0.034 |
| 0.80 | 0.5314 | 0.6672 | +3.989 | 29.865 | 37.532 | +25.7% | 1.4657 | 1.4990 | +2.3% | 0.614/0.701/0.133 | 1.312/0.140/0.047 |
| 0.90 | 0.4647 | 0.6685 | +5.988 | 30.804 | 38.366 | +24.6% | 1.5193 | 1.5359 | +1.1% | 0.603/0.751/0.148 | 1.315/0.160/0.061 |
| 1.00 | 0.3847 | 0.6726 | +8.458 | 31.977 | 41.216 | +28.9% | 1.5598 | 1.7280 | +10.8% | 0.571/0.807/0.164 | 1.380/0.211/0.137 |
| 1.20 | -0.0359 | 0.6928 | +21.409 | 34.165 | 47.542 | +39.2% | 1.5126 | 1.8134 | +19.9% | 0.521/0.837/0.137 | 1.462/0.205/0.147 |
| 1.50 | -0.5909 | 0.6885 | +37.589 | 30.764 | 41.175 | +33.8% | 1.3635 | 1.6600 | +21.7% | 0.467/0.771/0.109 | 1.366/0.171/0.123 |
| 2.00 | 0.6796 | 0.6707 | -0.262 | 20.703 | 33.414 | +61.4% | 1.2291 | 1.4462 | +17.7% | 0.382/0.751/0.082 | 1.211/0.140/0.095 |
| 3.00 | 0.5928 | 0.6418 | +1.441 | 13.757 | 25.375 | +84.4% | 1.0415 | 1.1689 | +12.2% | 0.251/0.724/0.055 | 1.002/0.108/0.059 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4772 \| 0.4801 | 0.0950 \| 0.0894 | 0.0858 \| 0.0301 | 0.3163 \| 0.7873 | 0.0010 \| 0.0226 | 0.9753 \| 1.4096 |
| 0.90 | 0.4425 \| 0.4453 | 0.1594 \| 0.1582 | 0.1468 \| 0.0600 | 0.3795 \| 0.8234 | 0.0019 \| 0.0316 | 1.1301 \| 1.5185 |
| 1.00 | 0.4190 \| 0.4216 | 0.1764 \| 0.2086 | 0.1629 \| 0.1358 | 0.3936 \| 0.9080 | 0.0021 \| 0.0344 | 1.1539 \| 1.7084 |
| 1.20 | 0.3824 \| 0.3848 | 0.1974 \| 0.2022 | 0.1358 \| 0.1455 | 0.3855 \| 1.0201 | 0.0025 \| 0.0402 | 1.1036 \| 1.7928 |
| 2.00 | 0.2799 \| 0.2817 | 0.0922 \| 0.1384 | 0.0815 \| 0.0938 | 0.3626 \| 0.8851 | 0.0042 \| 0.0309 | 0.8204 \| 1.4298 |
| 3.00 | 0.1838 \| 0.1849 | 0.0641 \| 0.1068 | 0.0543 \| 0.0582 | 0.3365 \| 0.7767 | 0.0069 \| 0.0290 | 0.6456 \| 1.1556 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 124.875 | 345.215 | +176.4% | 345.215 | +176.4% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 124.875 | 342.114 | +174.0% | 342.114 | +174.0% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 81.816 | 91.332 | +11.6% | 91.332 | +11.6% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 81.816 | 90.274 | +10.3% | 90.274 | +10.3% |
| Powered Pods with Recovery Devices | max Mach | 0.241 | 0.269 | +11.7% | 0.269 | +11.7% |
| Powered Pods with Recovery Devices | time to apogee (s) | 2.478 | 8.147 | +228.8% | 8.147 | +228.8% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 2.868 | 2.967 | +3.4% | 2.967 | +3.4% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.431 | 4.573 | +3.2% | 4.573 | +3.2% |
| Powered Pods with Recovery Devices | flight time (s) | 24.188 | 80.946 | +234.7% | 80.946 | +234.7% |
| Unpowered Pods | apogee (m) | 98.978 | 284.076 | +187.0% | 284.076 | +187.0% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 98.978 | 281.800 | +184.7% | 281.800 | +184.7% |
| Unpowered Pods | max velocity (m/s) | 72.420 | 83.138 | +14.8% | 83.138 | +14.8% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 72.420 | 82.350 | +13.7% | 82.350 | +13.7% |
| Unpowered Pods | max Mach | 0.213 | 0.245 | +14.9% | 0.245 | +14.9% |
| Unpowered Pods | time to apogee (s) | 2.565 | 7.799 | +204.1% | 7.799 | +204.1% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.198 | -1.6% | 15.198 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 3.805 | 3.889 | +2.2% | 3.889 | +2.2% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.579 | 4.573 | -0.1% | 4.573 | -0.1% |
| Unpowered Pods | flight time (s) | 18.723 | 66.809 | +256.8% | 66.809 | +256.8% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 130.994 | 214.863 | +64.0% | 214.863 | +64.0% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 130.994 | 213.439 | +62.9% | 213.439 | +62.9% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.423 | 72.009 | +42.8% | 72.009 | +42.8% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.423 | 71.509 | +41.8% | 71.509 | +41.8% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +42.9% | 0.212 | +42.9% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.417 | 6.624 | +22.3% | 6.624 | +22.3% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.630 | +21.0% | 21.630 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.883 | 2.440 | -50.0% | 2.440 | -50.0% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.573 | -13.4% | 4.573 | -13.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.744 | 53.223 | +78.9% | 53.223 | +78.9% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.636 | 117.248 | +1.4% | 117.248 | +1.4% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.636 | 117.179 | +1.3% | 117.179 | +1.3% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.688 | 51.022 | -3.2% | 51.022 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.688 | 51.003 | -3.2% | 51.003 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.1% | 0.150 | -3.1% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.697 | 4.800 | +2.2% | 4.800 | +2.2% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.468 | -1.9% | 30.468 | -1.9% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 4.226 | 4.225 | -0.0% | 4.225 | -0.0% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.479 | 36.368 | +711.9% | 36.368 | +711.9% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.161 | 10.203 | -66.2% | 10.203 | -66.2% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 292.796 | 266.031 | -9.1% | 341.076 | +16.5% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 292.796 | 263.494 | -10.0% | 338.004 | +15.4% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.337 | 92.252 | -0.1% | 91.170 | -1.3% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.337 | 91.155 | -1.3% | 90.110 | -2.4% |
| Powered Pods with Recovery Devices | max Mach | 0.272 | 0.275 | +0.9% | 0.269 | -1.2% |
| Powered Pods with Recovery Devices | time to apogee (s) | 5.469 | 7.181 | +31.3% | 8.151 | +49.1% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 1.190 | 2.967 | +149.4% | 1.490 | +25.2% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.611 | 4.991 | +8.2% | 4.991 | +8.2% |
| Powered Pods with Recovery Devices | flight time (s) | 66.745 | 59.813 | -10.4% | 80.716 | +20.9% |
| Powered Pods with Recovery Devices | peak AoA in the 2 s after rail exit (deg) | 20.576 | 0.000 | -100.0% | 21.713 | +5.5% |
| Powered Pods with Recovery Devices | landing distance from the pad (m) | 99.712 | 184.214 | +84.7% | 87.429 | -12.3% |
| Unpowered Pods | apogee (m) | 289.451 | 275.396 | -4.9% | 280.559 | -3.1% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 289.451 | 273.169 | -5.6% | 278.304 | -3.9% |
| Unpowered Pods | max velocity (m/s) | 84.349 | 83.005 | -1.6% | 82.977 | -1.6% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 84.349 | 82.212 | -2.5% | 82.187 | -2.6% |
| Unpowered Pods | max Mach | 0.249 | 0.246 | -1.4% | 0.245 | -1.6% |
| Unpowered Pods | time to apogee (s) | 7.925 | 7.669 | -3.2% | 7.804 | -1.5% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.194 | -1.6% | 15.194 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 2.999 | 3.889 | +29.6% | 3.327 | +10.9% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.537 | 4.991 | +10.0% | 4.991 | +10.0% |
| Unpowered Pods | flight time (s) | 69.879 | 64.454 | -7.8% | 66.865 | -4.3% |
| Unpowered Pods | peak AoA in the 2 s after rail exit (deg) | 7.382 | 0.000 | -100.0% | 7.499 | +1.6% |
| Unpowered Pods | landing distance from the pad (m) | 83.821 | 25.924 | -69.1% | 67.987 | -18.9% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 129.615 | 212.680 | +64.1% | 213.835 | +65.0% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 129.615 | 211.264 | +63.0% | 212.414 | +63.9% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.094 | 71.899 | +43.5% | 71.896 | +43.5% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.094 | 71.397 | +42.5% | 71.395 | +42.5% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +43.4% | 0.212 | +43.2% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.431 | 6.584 | +21.2% | 6.630 | +22.1% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.628 | +21.0% | 21.628 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.164 | 2.440 | -41.4% | 1.880 | -54.9% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.991 | -5.4% | 4.991 | -5.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.797 | 53.091 | +78.2% | 53.279 | +78.8% |
| Sustainer Only [Turn Off Booster] | peak AoA in the 2 s after rail exit (deg) | 6.346 | 0.000 | -100.0% | 5.283 | -16.7% |
| Sustainer Only [Turn Off Booster] | landing distance from the pad (m) | 29.896 | 62.675 | +109.6% | 76.214 | +154.9% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.275 | 116.856 | +1.4% | 116.937 | +1.4% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.275 | 116.787 | +1.3% | 116.868 | +1.4% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.581 | 50.968 | -3.1% | 50.947 | -3.1% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.581 | 50.949 | -3.1% | 50.928 | -3.1% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.0% | 0.150 | -3.1% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.690 | 4.789 | +2.1% | 4.801 | +2.4% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.465 | -1.9% | 30.465 | -1.9% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 3.780 | 4.225 | +11.8% | 3.928 | +3.9% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.545 | 36.328 | +699.2% | 36.104 | +694.3% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.104 | 10.186 | -66.2% | 10.642 | -64.6% |
| BoosterOnly [Turn off Sustainer] | peak AoA in the 2 s after rail exit (deg) | 3.664 | 0.000 | -100.0% | 3.756 | +2.5% |
| BoosterOnly [Turn off Sustainer] | landing distance from the pad (m) | 47.559 | 4.595 | -90.3% | 9.513 | -80.0% |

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
| 0.10 | 0.3421 | 0.3310 | -0.331 | 22.835 | 27.807 | +21.8% | 0.7965 | 0.8281 | +4.0% | 0.430/0.245/0.121 | 0.733/0.040/0.055 |
| 0.30 | 0.3424 | 0.3311 | -0.335 | 23.070 | 28.013 | +21.4% | 0.8183 | 0.8312 | +1.6% | 0.427/0.260/0.132 | 0.730/0.044/0.057 |
| 0.50 | 0.3430 | 0.3312 | -0.351 | 23.572 | 28.482 | +20.8% | 0.8652 | 0.8396 | -3.0% | 0.420/0.293/0.152 | 0.726/0.051/0.063 |
| 0.80 | 0.3478 | 0.3332 | -0.436 | 25.022 | 29.961 | +19.7% | 1.0045 | 0.8718 | -13.2% | 0.403/0.398/0.203 | 0.716/0.068/0.088 |
| 0.90 | 0.3504 | 0.3343 | -0.477 | 25.789 | 30.606 | +18.7% | 1.1024 | 0.9208 | -16.5% | 0.396/0.481/0.225 | 0.712/0.096/0.114 |
| 1.00 | 0.3529 | 0.3588 | +0.175 | 26.637 | 33.800 | +26.9% | 1.1109 | 1.1387 | +2.5% | 0.375/0.486/0.250 | 0.736/0.192/0.210 |
| 1.20 | 0.3558 | 0.3509 | -0.148 | 26.533 | 19.734 | -25.6% | 1.0861 | 1.1910 | +9.7% | 0.342/0.536/0.208 | 0.759/0.207/0.225 |
| 1.50 | 0.3502 | 0.3410 | -0.273 | 20.028 | 19.009 | -5.1% | 0.9510 | 1.0687 | +12.4% | 0.306/0.478/0.167 | 0.696/0.185/0.187 |
| 2.00 | 0.3360 | 0.3486 | +0.375 | 13.637 | 20.014 | +46.8% | 0.8443 | 0.9149 | +8.4% | 0.250/0.469/0.125 | 0.602/0.168/0.145 |
| 3.00 | 0.3123 | 0.3466 | +1.018 | 9.126 | 18.443 | +102.1% | 0.7028 | 0.7139 | +1.6% | 0.164/0.455/0.083 | 0.475/0.149/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3398 | 0.3298 | -0.298 | 23.487 | 28.275 | +20.4% | 0.8056 | 0.8376 | +4.0% | 0.430/0.245/0.121 | 0.741/0.041/0.055 |
| 0.30 | 0.3401 | 0.3299 | -0.303 | 23.722 | 28.481 | +20.1% | 0.8277 | 0.8408 | +1.6% | 0.427/0.260/0.132 | 0.739/0.044/0.058 |
| 0.50 | 0.3407 | 0.3299 | -0.321 | 24.224 | 28.970 | +19.6% | 0.8752 | 0.8493 | -3.0% | 0.420/0.293/0.152 | 0.734/0.051/0.064 |
| 0.80 | 0.3456 | 0.3319 | -0.406 | 25.674 | 30.462 | +18.6% | 1.0161 | 0.8818 | -13.2% | 0.403/0.398/0.203 | 0.724/0.069/0.089 |
| 0.90 | 0.3481 | 0.3331 | -0.447 | 26.441 | 31.107 | +17.6% | 1.1150 | 0.9314 | -16.5% | 0.396/0.481/0.225 | 0.720/0.097/0.115 |
| 1.00 | 0.3507 | 0.3574 | +0.198 | 27.296 | 34.301 | +25.7% | 1.1236 | 1.1517 | +2.5% | 0.375/0.486/0.250 | 0.745/0.194/0.212 |
| 1.20 | 0.3537 | 0.3482 | -0.164 | 27.330 | 20.334 | -25.6% | 1.0986 | 1.2047 | +9.7% | 0.342/0.536/0.208 | 0.768/0.209/0.228 |
| 1.50 | 0.3481 | 0.3381 | -0.297 | 21.145 | 19.729 | -6.7% | 0.9619 | 1.0810 | +12.4% | 0.306/0.478/0.167 | 0.704/0.188/0.190 |
| 2.00 | 0.3335 | 0.3456 | +0.359 | 14.561 | 20.730 | +42.4% | 0.8540 | 0.9254 | +8.4% | 0.250/0.469/0.125 | 0.608/0.170/0.147 |
| 3.00 | 0.3107 | 0.3434 | +0.972 | 10.015 | 19.175 | +91.5% | 0.7108 | 0.7221 | +1.6% | 0.164/0.455/0.083 | 0.480/0.151/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.2744 \| 0.2955 | 0.0236 \| 0.0439 | 0.1317 \| 0.0572 | 0.2433 \| 0.4225 | 0.0107 \| 0.0121 | 0.6836 \| 0.8312 |
| 0.90 | 0.2545 \| 0.2740 | 0.0392 \| 0.0956 | 0.2253 \| 0.1136 | 0.3496 \| 0.4246 | 0.0110 \| 0.0130 | 0.8796 \| 0.9208 |
| 1.00 | 0.2409 \| 0.2594 | 0.0433 \| 0.1922 | 0.2500 \| 0.2100 | 0.3483 \| 0.4638 | 0.0112 \| 0.0133 | 0.8937 \| 1.1387 |
| 1.20 | 0.2199 \| 0.2368 | 0.0792 \| 0.2066 | 0.2083 \| 0.2250 | 0.3469 \| 0.5091 | 0.0154 \| 0.0136 | 0.8697 \| 1.1910 |
| 2.00 | 0.1610 \| 0.1733 | 0.0213 \| 0.1684 | 0.1250 \| 0.1450 | 0.3376 \| 0.4141 | 0.0081 \| 0.0141 | 0.6530 \| 0.9149 |
| 3.00 | 0.1057 \| 0.1138 | 0.0142 \| 0.1491 | 0.0833 \| 0.0900 | 0.3197 \| 0.3467 | 0.0064 \| 0.0143 | 0.5293 \| 0.7139 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 32.217 | 32.433 | +0.7% | 32.433 | +0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 32.217 | 32.392 | +0.5% | 32.392 | +0.5% |
| Simulation 1 | max velocity (m/s) | 24.886 | 25.117 | +0.9% | 25.117 | +0.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.886 | 25.095 | +0.8% | 25.095 | +0.8% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.0% | 0.074 | +1.0% |
| Simulation 1 | time to apogee (s) | 2.814 | 2.800 | -0.5% | 2.800 | -0.5% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.209 | +0.9% | 15.209 | +0.9% |
| Simulation 1 | stability off rail (cal) | 2.884 | 2.581 | -10.5% | 2.581 | -10.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.286 | 4.291 | +0.1% | 4.291 | +0.1% |
| Simulation 1 | flight time (s) | 10.252 | 10.078 | -1.7% | 10.078 | -1.7% |
| Simulation 2 | apogee (m) | 90.589 | 90.281 | -0.3% | 90.281 | -0.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 90.589 | 89.965 | -0.7% | 89.965 | -0.7% |
| Simulation 2 | max velocity (m/s) | 45.701 | 46.113 | +0.9% | 46.113 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.701 | 45.977 | +0.6% | 45.977 | +0.6% |
| Simulation 2 | max Mach | 0.134 | 0.136 | +0.9% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.329 | 4.305 | -0.6% | 4.305 | -0.6% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.098 | +0.5% | 17.098 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.570 | 2.263 | -11.9% | 2.263 | -11.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.362 | 4.371 | +0.2% | 4.371 | +0.2% |
| Simulation 2 | flight time (s) | 24.981 | 24.803 | -0.7% | 24.803 | -0.7% |
| Simulation 3 | apogee (m) | 199.750 | 198.412 | -0.7% | 198.412 | -0.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 199.750 | 196.984 | -1.4% | 196.984 | -1.4% |
| Simulation 3 | max velocity (m/s) | 72.072 | 72.491 | +0.6% | 72.491 | +0.6% |
| Simulation 3 | max velocity (m/s), BS without the credit | 72.072 | 71.884 | -0.3% | 71.884 | -0.3% |
| Simulation 3 | max Mach | 0.212 | 0.213 | +0.6% | 0.213 | +0.6% |
| Simulation 3 | time to apogee (s) | 6.212 | 6.151 | -1.0% | 6.151 | -1.0% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.543 | +0.7% | 17.543 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.286 | 1.977 | -13.5% | 1.977 | -13.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.374 | 4.361 | -0.3% | 4.361 | -0.3% |
| Simulation 3 | flight time (s) | 51.412 | 51.208 | -0.4% | 51.208 | -0.4% |
| Simulation 4 | apogee (m) | 207.522 | 205.272 | -1.1% | 205.272 | -1.1% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 207.522 | 204.343 | -1.5% | 204.343 | -1.5% |
| Simulation 4 | max velocity (m/s) | 102.743 | 103.559 | +0.8% | 103.559 | +0.8% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.743 | 103.110 | +0.4% | 103.110 | +0.4% |
| Simulation 4 | max Mach | 0.302 | 0.304 | +0.8% | 0.304 | +0.8% |
| Simulation 4 | time to apogee (s) | 5.721 | 5.670 | -0.9% | 5.670 | -0.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.058 | +0.8% | 17.058 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.276 | 1.961 | -13.8% | 1.961 | -13.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.410 | 4.392 | -0.4% | 4.392 | -0.4% |
| Simulation 4 | flight time (s) | 51.903 | 51.243 | -1.3% | 51.243 | -1.3% |
| Simulation 5 | apogee (m) | 245.837 | 243.478 | -1.0% | 243.478 | -1.0% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 245.837 | 242.263 | -1.5% | 242.263 | -1.5% |
| Simulation 5 | max velocity (m/s) | 127.016 | 128.233 | +1.0% | 128.233 | +1.0% |
| Simulation 5 | max velocity (m/s), BS without the credit | 127.016 | 127.576 | +0.4% | 127.576 | +0.4% |
| Simulation 5 | max Mach | 0.373 | 0.377 | +1.1% | 0.377 | +1.1% |
| Simulation 5 | time to apogee (s) | 5.974 | 5.887 | -1.5% | 5.887 | -1.5% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.633 | +0.9% | 19.633 | +0.9% |
| Simulation 5 | stability off rail (cal) | 2.177 | 1.865 | -14.4% | 1.865 | -14.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.371 | 4.389 | +0.4% | 4.389 | +0.4% |
| Simulation 5 | flight time (s) | 60.969 | 60.546 | -0.7% | 60.546 | -0.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 31.793 | 32.035 | +0.8% | 32.128 | +1.1% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 31.793 | 31.994 | +0.6% | 32.086 | +0.9% |
| Simulation 1 | max velocity (m/s) | 24.704 | 25.029 | +1.3% | 24.964 | +1.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.704 | 25.007 | +1.2% | 24.942 | +1.0% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.5% | 0.074 | +1.1% |
| Simulation 1 | time to apogee (s) | 2.804 | 2.781 | -0.8% | 2.804 | +0.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.206 | +0.8% | 15.206 | +0.8% |
| Simulation 1 | stability off rail (cal) | 2.627 | 2.581 | -1.7% | 2.443 | -7.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.295 | 4.838 | +12.6% | 4.838 | +12.6% |
| Simulation 1 | flight time (s) | 10.242 | 9.992 | -2.4% | 10.194 | -0.5% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 8.299 | 0.000 | -100.0% | 8.362 | +0.8% |
| Simulation 1 | landing distance from the pad (m) | 12.423 | 8.623 | -30.6% | 11.998 | -3.4% |
| Simulation 2 | apogee (m) | 89.594 | 88.890 | -0.8% | 89.501 | -0.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 89.594 | 88.576 | -1.1% | 89.185 | -0.5% |
| Simulation 2 | max velocity (m/s) | 45.563 | 45.984 | +0.9% | 45.952 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.563 | 45.847 | +0.6% | 45.815 | +0.6% |
| Simulation 2 | max Mach | 0.135 | 0.136 | +1.1% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.319 | 4.266 | -1.2% | 4.313 | -0.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.096 | +0.5% | 17.096 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.340 | 2.263 | -3.3% | 2.138 | -8.6% |
| Simulation 2 | ground-hit velocity (m/s) | 4.365 | 4.909 | +12.5% | 4.909 | +12.5% |
| Simulation 2 | flight time (s) | 24.869 | 24.525 | -1.4% | 24.787 | -0.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.362 | 0.000 | -100.0% | 7.449 | +1.2% |
| Simulation 2 | landing distance from the pad (m) | 35.132 | 27.543 | -21.6% | 35.046 | -0.2% |
| Simulation 3 | apogee (m) | 197.090 | 194.461 | -1.3% | 196.152 | -0.5% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 197.090 | 193.049 | -2.1% | 194.734 | -1.2% |
| Simulation 3 | max velocity (m/s) | 71.774 | 72.299 | +0.7% | 72.294 | +0.7% |
| Simulation 3 | max velocity (m/s), BS without the credit | 71.774 | 71.689 | -0.1% | 71.686 | -0.1% |
| Simulation 3 | max Mach | 0.212 | 0.214 | +0.9% | 0.213 | +0.7% |
| Simulation 3 | time to apogee (s) | 6.192 | 6.080 | -1.8% | 6.154 | -0.6% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.541 | +0.7% | 17.541 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.060 | 1.977 | -4.0% | 1.856 | -9.9% |
| Simulation 3 | ground-hit velocity (m/s) | 4.369 | 4.900 | +12.2% | 4.900 | +12.2% |
| Simulation 3 | flight time (s) | 50.908 | 50.280 | -1.2% | 50.814 | -0.2% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 7.265 | 0.000 | -100.0% | 7.262 | -0.0% |
| Simulation 3 | landing distance from the pad (m) | 70.142 | 57.504 | -18.0% | 71.825 | +2.4% |
| Simulation 4 | apogee (m) | 206.083 | 202.112 | -1.9% | 203.972 | -1.0% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 206.083 | 201.191 | -2.4% | 203.046 | -1.5% |
| Simulation 4 | max velocity (m/s) | 102.571 | 103.395 | +0.8% | 103.402 | +0.8% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.571 | 102.944 | +0.4% | 102.952 | +0.4% |
| Simulation 4 | max Mach | 0.302 | 0.305 | +0.9% | 0.305 | +0.8% |
| Simulation 4 | time to apogee (s) | 5.734 | 5.616 | -2.1% | 5.678 | -1.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.057 | +0.8% | 17.057 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.054 | 1.961 | -4.5% | 1.836 | -10.6% |
| Simulation 4 | ground-hit velocity (m/s) | 4.477 | 4.928 | +10.1% | 4.928 | +10.1% |
| Simulation 4 | flight time (s) | 51.698 | 50.418 | -2.5% | 51.174 | -1.0% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 7.147 | 0.000 | -100.0% | 7.466 | +4.5% |
| Simulation 4 | landing distance from the pad (m) | 81.462 | 61.519 | -24.5% | 81.891 | +0.5% |
| Simulation 5 | apogee (m) | 244.498 | 240.798 | -1.5% | 242.349 | -0.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 244.498 | 239.592 | -2.0% | 241.139 | -1.4% |
| Simulation 5 | max velocity (m/s) | 126.935 | 128.081 | +0.9% | 128.093 | +0.9% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.935 | 127.422 | +0.4% | 127.435 | +0.4% |
| Simulation 5 | max Mach | 0.374 | 0.377 | +1.0% | 0.377 | +0.9% |
| Simulation 5 | time to apogee (s) | 5.969 | 5.845 | -2.1% | 5.894 | -1.3% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.631 | +0.9% | 19.631 | +0.9% |
| Simulation 5 | stability off rail (cal) | 1.975 | 1.865 | -5.6% | 1.755 | -11.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.526 | 4.925 | +8.8% | 4.925 | +8.8% |
| Simulation 5 | flight time (s) | 60.832 | 59.896 | -1.5% | 60.512 | -0.5% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.450 | 0.000 | -100.0% | 6.496 | +0.7% |
| Simulation 5 | landing distance from the pad (m) | 102.573 | 85.511 | -16.6% | 103.632 | +1.0% |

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
| 0.10 | 0.3228 | 0.3283 | +0.222 | 11.886 | 14.963 | +25.9% | 0.6137 | 0.6129 | -0.1% | 0.418/0.074/0.121 | 0.550/0.013/0.050 |
| 0.30 | 0.3231 | 0.3285 | +0.213 | 11.970 | 15.026 | +25.5% | 0.6302 | 0.6153 | -2.4% | 0.415/0.084/0.132 | 0.550/0.013/0.052 |
| 0.50 | 0.3239 | 0.3284 | +0.179 | 12.147 | 15.183 | +25.0% | 0.6681 | 0.6237 | -6.7% | 0.408/0.108/0.152 | 0.553/0.013/0.058 |
| 0.80 | 0.3276 | 0.3273 | -0.012 | 12.636 | 15.744 | +24.6% | 0.8091 | 0.6630 | -18.0% | 0.392/0.214/0.203 | 0.569/0.013/0.082 |
| 0.90 | 0.3295 | 0.3277 | -0.072 | 12.880 | 15.945 | +23.8% | 0.9535 | 0.7101 | -25.5% | 0.385/0.344/0.225 | 0.581/0.023/0.106 |
| 1.00 | 0.3316 | 0.3248 | -0.271 | 13.186 | 16.616 | +26.0% | 1.0068 | 0.8891 | -11.7% | 0.364/0.393/0.250 | 0.607/0.072/0.210 |
| 1.20 | 0.3357 | 0.3371 | +0.059 | 13.875 | 19.513 | +40.6% | 0.9823 | 1.0195 | +3.8% | 0.332/0.442/0.208 | 0.709/0.086/0.225 |
| 1.50 | 0.3335 | 0.3316 | -0.076 | 12.781 | 17.759 | +38.9% | 0.8490 | 0.8963 | +5.6% | 0.298/0.384/0.167 | 0.638/0.071/0.188 |
| 2.00 | 0.3136 | 0.3186 | +0.202 | 8.959 | 14.491 | +61.7% | 0.7412 | 0.7877 | +6.3% | 0.243/0.373/0.125 | 0.582/0.060/0.145 |
| 3.00 | 0.2839 | 0.2968 | +0.520 | 6.262 | 11.219 | +79.2% | 0.6067 | 0.6286 | +3.6% | 0.160/0.364/0.083 | 0.488/0.050/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3174 | 0.3249 | +0.299 | 12.570 | 15.473 | +23.1% | 0.6208 | 0.6200 | -0.1% | 0.418/0.074/0.121 | 0.556/0.013/0.051 |
| 0.30 | 0.3178 | 0.3250 | +0.290 | 12.654 | 15.536 | +22.8% | 0.6375 | 0.6224 | -2.4% | 0.415/0.084/0.132 | 0.557/0.013/0.053 |
| 0.50 | 0.3186 | 0.3250 | +0.256 | 12.831 | 15.693 | +22.3% | 0.6758 | 0.6308 | -6.7% | 0.408/0.108/0.152 | 0.560/0.013/0.058 |
| 0.80 | 0.3223 | 0.3239 | +0.064 | 13.320 | 16.284 | +22.3% | 0.8183 | 0.6706 | -18.0% | 0.392/0.214/0.203 | 0.575/0.013/0.083 |
| 0.90 | 0.3242 | 0.3243 | +0.004 | 13.564 | 16.488 | +21.6% | 0.9645 | 0.7183 | -25.5% | 0.385/0.344/0.225 | 0.588/0.023/0.107 |
| 1.00 | 0.3263 | 0.3216 | -0.187 | 13.875 | 17.161 | +23.7% | 1.0184 | 0.8993 | -11.7% | 0.364/0.393/0.250 | 0.614/0.073/0.212 |
| 1.20 | 0.3307 | 0.3335 | +0.113 | 14.646 | 20.153 | +37.6% | 0.9936 | 1.0312 | +3.8% | 0.332/0.442/0.208 | 0.717/0.087/0.228 |
| 1.50 | 0.3290 | 0.3274 | -0.067 | 13.743 | 18.516 | +34.7% | 0.8587 | 0.9066 | +5.6% | 0.298/0.384/0.167 | 0.645/0.072/0.190 |
| 2.00 | 0.3085 | 0.3141 | +0.224 | 9.805 | 15.239 | +55.4% | 0.7497 | 0.7967 | +6.3% | 0.243/0.373/0.125 | 0.589/0.061/0.147 |
| 3.00 | 0.2801 | 0.2924 | +0.493 | 7.087 | 11.974 | +69.0% | 0.6136 | 0.6358 | +3.6% | 0.160/0.364/0.083 | 0.494/0.051/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3065 \| 0.3151 | 0.0123 \| 0.0126 | 0.1317 \| 0.0524 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5363 \| 0.6153 |
| 0.90 | 0.2843 \| 0.2922 | 0.0433 \| 0.0227 | 0.2253 \| 0.1062 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.7167 \| 0.7101 |
| 1.00 | 0.2691 \| 0.2767 | 0.1240 \| 0.0720 | 0.2500 \| 0.2100 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.7960 \| 0.8891 |
| 1.20 | 0.2457 \| 0.2525 | 0.1524 \| 0.0859 | 0.2083 \| 0.2250 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.7683 \| 1.0195 |
| 2.00 | 0.1798 \| 0.1849 | 0.0681 \| 0.0604 | 0.1250 \| 0.1450 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.5276 \| 0.7877 |
| 3.00 | 0.1181 \| 0.1214 | 0.0542 \| 0.0502 | 0.0833 \| 0.0900 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.4036 \| 0.6286 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 55.273 | 55.558 | +0.5% | 55.558 | +0.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 55.273 | 55.461 | +0.3% | 55.461 | +0.3% |
| Simulation 1 | max velocity (m/s) | 30.819 | 31.051 | +0.8% | 31.051 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.819 | 31.015 | +0.6% | 31.015 | +0.6% |
| Simulation 1 | max Mach | 0.091 | 0.091 | +0.8% | 0.091 | +0.8% |
| Simulation 1 | time to apogee (s) | 3.569 | 3.596 | +0.7% | 3.596 | +0.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.746 | +0.4% | 15.746 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.769 | 2.996 | +8.2% | 2.996 | +8.2% |
| Simulation 1 | ground-hit velocity (m/s) | 4.056 | 4.045 | -0.3% | 4.045 | -0.3% |
| Simulation 1 | flight time (s) | 17.426 | 16.853 | -3.3% | 16.853 | -3.3% |
| Simulation 2 | apogee (m) | 143.814 | 145.172 | +0.9% | 145.172 | +0.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 143.814 | 144.660 | +0.6% | 144.660 | +0.6% |
| Simulation 2 | max velocity (m/s) | 55.671 | 56.159 | +0.9% | 56.159 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.671 | 55.998 | +0.6% | 55.998 | +0.6% |
| Simulation 2 | max Mach | 0.164 | 0.165 | +0.9% | 0.165 | +0.9% |
| Simulation 2 | time to apogee (s) | 5.331 | 5.492 | +3.0% | 5.492 | +3.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.124 | +0.7% | 18.124 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.588 | 2.816 | +8.8% | 2.816 | +8.8% |
| Simulation 2 | ground-hit velocity (m/s) | 4.134 | 4.040 | -2.3% | 4.040 | -2.3% |
| Simulation 2 | flight time (s) | 40.891 | 41.590 | +1.7% | 41.590 | +1.7% |
| Simulation 3 - too short delay | apogee (m) | 288.033 | 294.947 | +2.4% | 294.947 | +2.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 288.033 | 293.232 | +1.8% | 293.232 | +1.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.510 | 99.997 | +1.5% | 99.997 | +1.5% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.510 | 99.244 | +0.7% | 99.244 | +0.7% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.294 | +1.5% | 0.294 | +1.5% |
| Simulation 3 - too short delay | time to apogee (s) | 5.492 | 5.591 | +1.8% | 5.591 | +1.8% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.063 | 4.019 | -1.1% | 4.019 | -1.1% |
| Simulation 3 - too short delay | flight time (s) | 76.460 | 78.753 | +3.0% | 78.753 | +3.0% |
| Simulation 4 | apogee (m) | 327.388 | 332.765 | +1.6% | 332.765 | +1.6% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 327.388 | 330.622 | +1.0% | 330.622 | +1.0% |
| Simulation 4 | max velocity (m/s) | 98.510 | 99.997 | +1.5% | 99.997 | +1.5% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.510 | 99.244 | +0.7% | 99.244 | +0.7% |
| Simulation 4 | max Mach | 0.290 | 0.294 | +1.5% | 0.294 | +1.5% |
| Simulation 4 | time to apogee (s) | 7.336 | 7.488 | +2.1% | 7.488 | +2.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 4 | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.018 | 4.019 | +0.0% | 4.019 | +0.0% |
| Simulation 4 | flight time (s) | 87.990 | 89.920 | +2.2% | 89.920 | +2.2% |
| Simulation 5 | apogee (m) | 330.640 | 335.166 | +1.4% | 335.166 | +1.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 330.640 | 332.872 | +0.7% | 332.872 | +0.7% |
| Simulation 5 | max velocity (m/s) | 98.510 | 99.997 | +1.5% | 99.997 | +1.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.510 | 99.244 | +0.7% | 99.244 | +0.7% |
| Simulation 5 | max Mach | 0.290 | 0.294 | +1.5% | 0.294 | +1.5% |
| Simulation 5 | time to apogee (s) | 7.860 | 7.894 | +0.4% | 7.894 | +0.4% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 5 | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 5 | ground-hit velocity (m/s) | 4.037 | 4.019 | -0.5% | 4.019 | -0.5% |
| Simulation 5 | flight time (s) | 88.653 | 89.976 | +1.5% | 89.976 | +1.5% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 54.723 | 54.914 | +0.4% | 55.189 | +0.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 54.723 | 54.818 | +0.2% | 55.091 | +0.7% |
| Simulation 1 | max velocity (m/s) | 30.794 | 30.972 | +0.6% | 30.957 | +0.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.794 | 30.935 | +0.5% | 30.920 | +0.4% |
| Simulation 1 | max Mach | 0.091 | 0.092 | +0.8% | 0.091 | +0.5% |
| Simulation 1 | time to apogee (s) | 3.594 | 3.574 | -0.6% | 3.595 | +0.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.746 | +0.4% | 15.746 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.140 | 2.996 | +40.0% | 2.542 | +18.7% |
| Simulation 1 | ground-hit velocity (m/s) | 4.002 | 4.512 | +12.8% | 4.512 | +12.8% |
| Simulation 1 | flight time (s) | 17.311 | 17.308 | -0.0% | 17.272 | -0.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.023 | 0.000 | -100.0% | 7.239 | +3.1% |
| Simulation 1 | landing distance from the pad (m) | 22.134 | 16.602 | -25.0% | 21.098 | -4.7% |
| Simulation 2 | apogee (m) | 142.582 | 143.350 | +0.5% | 144.153 | +1.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 142.582 | 142.847 | +0.2% | 143.646 | +0.7% |
| Simulation 2 | max velocity (m/s) | 55.679 | 56.068 | +0.7% | 56.051 | +0.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.679 | 55.906 | +0.4% | 55.889 | +0.4% |
| Simulation 2 | max Mach | 0.164 | 0.166 | +0.8% | 0.165 | +0.7% |
| Simulation 2 | time to apogee (s) | 5.306 | 5.418 | +2.1% | 5.452 | +2.8% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.123 | +0.7% | 18.123 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.020 | 2.816 | +39.4% | 2.414 | +19.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.043 | 4.508 | +11.5% | 4.508 | +11.5% |
| Simulation 2 | flight time (s) | 40.596 | 41.111 | +1.3% | 41.331 | +1.8% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.318 | 0.000 | -100.0% | 6.297 | -0.3% |
| Simulation 2 | landing distance from the pad (m) | 57.352 | 49.179 | -14.3% | 57.873 | +0.9% |
| Simulation 3 - too short delay | apogee (m) | 286.377 | 291.648 | +1.8% | 293.347 | +2.4% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 286.377 | 289.941 | +1.2% | 291.635 | +1.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.582 | 99.882 | +1.3% | 99.877 | +1.3% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.582 | 99.127 | +0.6% | 99.123 | +0.5% |
| Simulation 3 - too short delay | max Mach | 0.291 | 0.295 | +1.4% | 0.294 | +1.3% |
| Simulation 3 - too short delay | time to apogee (s) | 5.456 | 5.572 | +2.1% | 5.582 | +2.3% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.022 | 4.489 | +11.6% | 4.489 | +11.6% |
| Simulation 3 - too short delay | flight time (s) | 76.086 | 77.931 | +2.4% | 78.355 | +3.0% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 118.528 | 105.267 | -11.2% | 121.669 | +2.6% |
| Simulation 4 | apogee (m) | 324.988 | 327.789 | +0.9% | 330.373 | +1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 324.988 | 325.652 | +0.2% | 328.232 | +1.0% |
| Simulation 4 | max velocity (m/s) | 98.344 | 99.882 | +1.6% | 99.877 | +1.6% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.344 | 99.127 | +0.8% | 99.123 | +0.8% |
| Simulation 4 | max Mach | 0.290 | 0.295 | +1.7% | 0.294 | +1.6% |
| Simulation 4 | time to apogee (s) | 7.312 | 7.388 | +1.0% | 7.433 | +1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 4 | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 4 | ground-hit velocity (m/s) | 4.111 | 4.489 | +9.2% | 4.489 | +9.2% |
| Simulation 4 | flight time (s) | 87.382 | 88.626 | +1.4% | 89.296 | +2.2% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 4 | landing distance from the pad (m) | 129.714 | 110.043 | -15.2% | 132.003 | +1.8% |
| Simulation 5 | apogee (m) | 328.185 | 330.120 | +0.6% | 332.867 | +1.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 328.185 | 327.849 | -0.1% | 330.582 | +0.7% |
| Simulation 5 | max velocity (m/s) | 98.175 | 99.882 | +1.7% | 99.877 | +1.7% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.175 | 99.127 | +1.0% | 99.123 | +1.0% |
| Simulation 5 | max Mach | 0.289 | 0.295 | +1.9% | 0.294 | +1.8% |
| Simulation 5 | time to apogee (s) | 7.854 | 7.824 | -0.4% | 7.888 | +0.4% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 5 | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 5 | ground-hit velocity (m/s) | 4.069 | 4.489 | +10.3% | 4.489 | +10.3% |
| Simulation 5 | flight time (s) | 88.237 | 88.663 | +0.5% | 89.516 | +1.4% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 5 | landing distance from the pad (m) | 122.640 | 96.920 | -21.0% | 124.286 | +1.3% |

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
| 0.10 | 0.3194 | 0.3256 | +0.250 | 11.886 | 14.963 | +25.9% | 0.6176 | 0.6145 | -0.5% | 0.433/0.063/0.121 | 0.565/0.000/0.049 |
| 0.30 | 0.3198 | 0.3258 | +0.240 | 11.970 | 15.026 | +25.5% | 0.6339 | 0.6167 | -2.7% | 0.430/0.073/0.132 | 0.565/0.000/0.051 |
| 0.50 | 0.3206 | 0.3257 | +0.206 | 12.147 | 15.183 | +25.0% | 0.6716 | 0.6247 | -7.0% | 0.423/0.096/0.152 | 0.568/0.000/0.057 |
| 0.80 | 0.3244 | 0.3247 | +0.014 | 12.636 | 15.744 | +24.6% | 0.8046 | 0.6631 | -17.6% | 0.406/0.196/0.203 | 0.583/0.000/0.080 |
| 0.90 | 0.3263 | 0.3251 | -0.048 | 12.880 | 15.945 | +23.8% | 0.9252 | 0.7064 | -23.6% | 0.398/0.302/0.225 | 0.595/0.007/0.104 |
| 1.00 | 0.3285 | 0.3224 | -0.245 | 13.186 | 16.616 | +26.0% | 0.8970 | 0.8800 | -1.9% | 0.377/0.270/0.250 | 0.620/0.050/0.210 |
| 1.20 | 0.3327 | 0.3351 | +0.093 | 13.875 | 19.513 | +40.6% | 0.8798 | 1.0168 | +15.6% | 0.344/0.327/0.208 | 0.721/0.071/0.225 |
| 1.50 | 0.3303 | 0.3293 | -0.040 | 12.781 | 17.759 | +38.9% | 0.7724 | 0.9016 | +16.7% | 0.308/0.297/0.167 | 0.649/0.066/0.188 |
| 2.00 | 0.3090 | 0.3158 | +0.271 | 8.959 | 14.491 | +61.7% | 0.6821 | 0.7968 | +16.8% | 0.252/0.305/0.125 | 0.591/0.061/0.145 |
| 3.00 | 0.2774 | 0.2932 | +0.634 | 6.262 | 11.219 | +79.2% | 0.5583 | 0.6393 | +14.5% | 0.165/0.310/0.083 | 0.494/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3135 | 0.3218 | +0.334 | 12.603 | 15.497 | +23.0% | 0.6247 | 0.6216 | -0.5% | 0.433/0.063/0.121 | 0.572/0.000/0.050 |
| 0.30 | 0.3139 | 0.3220 | +0.324 | 12.687 | 15.560 | +22.6% | 0.6412 | 0.6238 | -2.7% | 0.430/0.073/0.132 | 0.572/0.000/0.052 |
| 0.50 | 0.3147 | 0.3220 | +0.290 | 12.864 | 15.717 | +22.2% | 0.6793 | 0.6319 | -7.0% | 0.423/0.096/0.152 | 0.575/0.000/0.057 |
| 0.80 | 0.3186 | 0.3210 | +0.096 | 13.353 | 16.310 | +22.1% | 0.8138 | 0.6707 | -17.6% | 0.406/0.196/0.203 | 0.590/0.000/0.081 |
| 0.90 | 0.3205 | 0.3214 | +0.034 | 13.597 | 16.514 | +21.5% | 0.9358 | 0.7145 | -23.6% | 0.398/0.302/0.225 | 0.602/0.007/0.106 |
| 1.00 | 0.3227 | 0.3188 | -0.155 | 13.908 | 17.187 | +23.6% | 0.9073 | 0.8901 | -1.9% | 0.377/0.270/0.250 | 0.628/0.050/0.212 |
| 1.20 | 0.3273 | 0.3311 | +0.151 | 14.679 | 20.184 | +37.5% | 0.8899 | 1.0285 | +15.6% | 0.344/0.327/0.208 | 0.729/0.072/0.228 |
| 1.50 | 0.3254 | 0.3246 | -0.031 | 13.776 | 18.551 | +34.7% | 0.7812 | 0.9120 | +16.7% | 0.308/0.297/0.167 | 0.656/0.066/0.190 |
| 2.00 | 0.3035 | 0.3108 | +0.292 | 9.838 | 15.275 | +55.3% | 0.6899 | 0.8059 | +16.8% | 0.252/0.305/0.125 | 0.598/0.061/0.147 |
| 3.00 | 0.2734 | 0.2883 | +0.600 | 7.120 | 12.010 | +68.7% | 0.5648 | 0.6467 | +14.5% | 0.165/0.310/0.083 | 0.500/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3213 \| 0.3303 | 0.0012 \| 0.0000 | 0.1317 \| 0.0513 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5400 \| 0.6167 |
| 0.90 | 0.2980 \| 0.3063 | 0.0012 \| 0.0068 | 0.2253 \| 0.1043 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.6883 \| 0.7064 |
| 1.00 | 0.2821 \| 0.2900 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.6861 \| 0.8800 |
| 1.20 | 0.2575 \| 0.2647 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.6658 \| 1.0168 |
| 2.00 | 0.1885 \| 0.1938 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.4685 \| 0.7968 |
| 3.00 | 0.1238 \| 0.1272 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.3553 \| 0.6393 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 51.111 | 51.386 | +0.5% | 51.386 | +0.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 51.111 | 51.306 | +0.4% | 51.306 | +0.4% |
| Simulation 1 | max velocity (m/s) | 29.334 | 29.490 | +0.5% | 29.490 | +0.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.334 | 29.459 | +0.4% | 29.459 | +0.4% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.6% | 0.087 | +0.6% |
| Simulation 1 | time to apogee (s) | 3.480 | 3.482 | +0.1% | 3.482 | +0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.313 | +0.3% | 15.313 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.991 | 3.246 | +8.5% | 3.246 | +8.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.127 | 4.139 | +0.3% | 4.139 | +0.3% |
| Simulation 1 | flight time (s) | 15.999 | 15.672 | -2.0% | 15.672 | -2.0% |
| Simulation 2 | apogee (m) | 136.516 | 137.740 | +0.9% | 137.740 | +0.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 136.516 | 137.291 | +0.6% | 137.291 | +0.6% |
| Simulation 2 | max velocity (m/s) | 53.307 | 53.661 | +0.7% | 53.661 | +0.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.307 | 53.523 | +0.4% | 53.523 | +0.4% |
| Simulation 2 | max Mach | 0.157 | 0.158 | +0.7% | 0.158 | +0.7% |
| Simulation 2 | time to apogee (s) | 5.317 | 5.407 | +1.7% | 5.407 | +1.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.580 | +0.1% | 17.580 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.808 | 3.060 | +8.9% | 3.060 | +8.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.098 | 4.134 | +0.9% | 4.134 | +0.9% |
| Simulation 2 | flight time (s) | 38.325 | 38.903 | +1.5% | 38.903 | +1.5% |
| Simulation 3 - too short delay | apogee (m) | 280.501 | 287.396 | +2.5% | 287.396 | +2.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 280.501 | 285.845 | +1.9% | 285.845 | +1.9% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.334 | 96.599 | +1.3% | 96.599 | +1.3% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.334 | 95.936 | +0.6% | 95.936 | +0.6% |
| Simulation 3 - too short delay | max Mach | 0.280 | 0.284 | +1.4% | 0.284 | +1.4% |
| Simulation 3 - too short delay | time to apogee (s) | 5.441 | 5.604 | +3.0% | 5.604 | +3.0% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.122 | 4.114 | -0.2% | 4.114 | -0.2% |
| Simulation 3 - too short delay | flight time (s) | 73.099 | 75.281 | +3.0% | 75.281 | +3.0% |
| Simulation 4 | apogee (m) | 319.372 | 324.845 | +1.7% | 324.845 | +1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 319.372 | 322.887 | +1.1% | 322.887 | +1.1% |
| Simulation 4 | max velocity (m/s) | 95.334 | 96.599 | +1.3% | 96.599 | +1.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.334 | 95.936 | +0.6% | 95.936 | +0.6% |
| Simulation 4 | max Mach | 0.280 | 0.284 | +1.4% | 0.284 | +1.4% |
| Simulation 4 | time to apogee (s) | 7.346 | 7.494 | +2.0% | 7.494 | +2.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 4 | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.231 | 4.114 | -2.8% | 4.114 | -2.8% |
| Simulation 4 | flight time (s) | 84.253 | 86.144 | +2.2% | 86.144 | +2.2% |
| Simulation 5 | apogee (m) | 322.470 | 327.143 | +1.4% | 327.143 | +1.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 322.470 | 325.043 | +0.8% | 325.043 | +0.8% |
| Simulation 5 | max velocity (m/s) | 95.334 | 96.599 | +1.3% | 96.599 | +1.3% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.334 | 95.936 | +0.6% | 95.936 | +0.6% |
| Simulation 5 | max Mach | 0.280 | 0.284 | +1.4% | 0.284 | +1.4% |
| Simulation 5 | time to apogee (s) | 7.859 | 7.886 | +0.3% | 7.886 | +0.3% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 5 | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.017 | 4.114 | +2.4% | 4.114 | +2.4% |
| Simulation 5 | flight time (s) | 84.842 | 86.162 | +1.6% | 86.162 | +1.6% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 50.564 | 50.766 | +0.4% | 51.025 | +0.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 50.564 | 50.686 | +0.2% | 50.943 | +0.7% |
| Simulation 1 | max velocity (m/s) | 29.236 | 29.410 | +0.6% | 29.392 | +0.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.236 | 29.379 | +0.5% | 29.361 | +0.4% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.8% | 0.087 | +0.5% |
| Simulation 1 | time to apogee (s) | 3.461 | 3.459 | -0.1% | 3.480 | +0.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.312 | +0.3% | 15.312 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.284 | 3.246 | +42.1% | 2.736 | +19.8% |
| Simulation 1 | ground-hit velocity (m/s) | 4.071 | 4.597 | +12.9% | 4.597 | +12.9% |
| Simulation 1 | flight time (s) | 15.894 | 15.840 | -0.3% | 15.840 | -0.3% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.298 | 0.000 | -100.0% | 7.441 | +2.0% |
| Simulation 1 | landing distance from the pad (m) | 19.372 | 13.948 | -28.0% | 18.461 | -4.7% |
| Simulation 2 | apogee (m) | 135.296 | 135.931 | +0.5% | 136.745 | +1.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 135.296 | 135.487 | +0.1% | 136.298 | +0.7% |
| Simulation 2 | max velocity (m/s) | 53.201 | 53.570 | +0.7% | 53.551 | +0.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.201 | 53.431 | +0.4% | 53.412 | +0.4% |
| Simulation 2 | max Mach | 0.157 | 0.158 | +0.9% | 0.158 | +0.7% |
| Simulation 2 | time to apogee (s) | 5.263 | 5.351 | +1.7% | 5.382 | +2.3% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.579 | +0.1% | 17.579 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.188 | 3.060 | +39.8% | 2.608 | +19.2% |
| Simulation 2 | ground-hit velocity (m/s) | 4.170 | 4.593 | +10.1% | 4.593 | +10.1% |
| Simulation 2 | flight time (s) | 38.024 | 38.471 | +1.2% | 38.684 | +1.7% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.265 | 0.000 | -100.0% | 6.491 | +3.6% |
| Simulation 2 | landing distance from the pad (m) | 52.242 | 43.461 | -16.8% | 52.257 | +0.0% |
| Simulation 3 - too short delay | apogee (m) | 278.782 | 284.011 | +1.9% | 285.731 | +2.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 278.782 | 282.468 | +1.3% | 284.183 | +1.9% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.250 | 96.488 | +1.3% | 96.479 | +1.3% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.250 | 95.823 | +0.6% | 95.815 | +0.6% |
| Simulation 3 - too short delay | max Mach | 0.281 | 0.285 | +1.4% | 0.284 | +1.3% |
| Simulation 3 - too short delay | time to apogee (s) | 5.415 | 5.582 | +3.1% | 5.593 | +3.3% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.191 | 4.574 | +9.1% | 4.574 | +9.1% |
| Simulation 3 - too short delay | flight time (s) | 72.683 | 74.456 | +2.4% | 74.876 | +3.0% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 111.108 | 97.994 | -11.8% | 114.229 | +2.8% |
| Simulation 4 | apogee (m) | 316.859 | 319.704 | +0.9% | 322.339 | +1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 316.859 | 317.752 | +0.3% | 320.382 | +1.1% |
| Simulation 4 | max velocity (m/s) | 95.324 | 96.488 | +1.2% | 96.479 | +1.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.324 | 95.823 | +0.5% | 95.815 | +0.5% |
| Simulation 4 | max Mach | 0.281 | 0.285 | +1.3% | 0.284 | +1.2% |
| Simulation 4 | time to apogee (s) | 7.289 | 7.389 | +1.4% | 7.435 | +2.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 4 | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 4 | ground-hit velocity (m/s) | 4.127 | 4.574 | +10.8% | 4.574 | +10.8% |
| Simulation 4 | flight time (s) | 83.628 | 84.833 | +1.4% | 85.502 | +2.2% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 4 | landing distance from the pad (m) | 121.106 | 101.619 | -16.1% | 123.479 | +2.0% |
| Simulation 5 | apogee (m) | 319.894 | 321.945 | +0.6% | 324.741 | +1.5% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 319.894 | 319.867 | -0.0% | 322.651 | +0.9% |
| Simulation 5 | max velocity (m/s) | 95.059 | 96.488 | +1.5% | 96.479 | +1.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.059 | 95.823 | +0.8% | 95.815 | +0.8% |
| Simulation 5 | max Mach | 0.280 | 0.285 | +1.6% | 0.284 | +1.5% |
| Simulation 5 | time to apogee (s) | 7.849 | 7.812 | -0.5% | 7.878 | +0.4% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 5 | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.155 | 4.574 | +10.1% | 4.574 | +10.1% |
| Simulation 5 | flight time (s) | 84.355 | 84.837 | +0.6% | 85.682 | +1.6% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 5 | landing distance from the pad (m) | 113.487 | 88.005 | -22.5% | 115.348 | +1.6% |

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
| 0.10 | 3.5158 | 3.5661 | +0.321 | 18.519 | 24.700 | +33.4% | 0.6255 | 0.6547 | +4.7% | 0.502/0.002/0.121 | 0.610/0.000/0.045 |
| 0.30 | 3.5186 | 3.5679 | +0.315 | 18.626 | 24.824 | +33.3% | 0.6377 | 0.6566 | +3.0% | 0.498/0.008/0.132 | 0.610/0.000/0.047 |
| 0.50 | 3.5243 | 3.5685 | +0.282 | 18.848 | 25.107 | +33.2% | 0.6638 | 0.6598 | -0.6% | 0.490/0.022/0.152 | 0.608/0.000/0.052 |
| 0.80 | 3.5487 | 3.5610 | +0.078 | 19.441 | 26.004 | +33.8% | 0.7549 | 0.6816 | -9.7% | 0.470/0.082/0.203 | 0.608/0.000/0.073 |
| 0.90 | 3.5609 | 3.5639 | +0.019 | 19.727 | 26.366 | +33.7% | 0.8378 | 0.7092 | -15.3% | 0.462/0.151/0.225 | 0.610/0.002/0.097 |
| 1.00 | 3.5736 | 3.5682 | -0.035 | 20.090 | 26.793 | +33.4% | 0.8119 | 0.8335 | +2.7% | 0.437/0.125/0.250 | 0.604/0.020/0.210 |
| 1.20 | 3.5822 | 3.6830 | +0.643 | 21.003 | 32.248 | +53.5% | 0.7838 | 0.9270 | +18.3% | 0.399/0.177/0.208 | 0.663/0.039/0.225 |
| 1.50 | 3.5196 | 3.6598 | +0.895 | 19.314 | 31.862 | +65.0% | 0.6783 | 0.8410 | +24.0% | 0.357/0.154/0.167 | 0.618/0.036/0.188 |
| 2.00 | 3.3577 | 3.4970 | +0.889 | 13.176 | 25.421 | +92.9% | 0.5849 | 0.7221 | +23.5% | 0.292/0.168/0.125 | 0.542/0.035/0.145 |
| 3.00 | 3.1025 | 3.2935 | +1.219 | 8.844 | 18.249 | +106.4% | 0.4558 | 0.5554 | +21.9% | 0.192/0.181/0.083 | 0.432/0.033/0.090 |

## Static aerodynamics, α = 2° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.4511 | 3.5213 | +0.448 | 19.993 | 25.953 | +29.8% | 0.6327 | 0.6623 | +4.7% | 0.502/0.002/0.121 | 0.617/0.000/0.045 |
| 0.30 | 3.4540 | 3.5214 | +0.430 | 20.099 | 26.129 | +30.0% | 0.6450 | 0.6641 | +3.0% | 0.498/0.008/0.132 | 0.617/0.000/0.047 |
| 0.50 | 3.4601 | 3.5222 | +0.397 | 20.321 | 26.420 | +30.0% | 0.6714 | 0.6673 | -0.6% | 0.490/0.022/0.152 | 0.615/0.000/0.052 |
| 0.80 | 3.4845 | 3.5163 | +0.203 | 20.914 | 27.324 | +30.7% | 0.7636 | 0.6895 | -9.7% | 0.470/0.082/0.203 | 0.615/0.000/0.074 |
| 0.90 | 3.4967 | 3.5197 | +0.147 | 21.200 | 27.687 | +30.6% | 0.8474 | 0.7174 | -15.3% | 0.462/0.151/0.225 | 0.617/0.002/0.098 |
| 1.00 | 3.5098 | 3.5244 | +0.094 | 21.570 | 28.113 | +30.3% | 0.8212 | 0.8431 | +2.7% | 0.437/0.125/0.250 | 0.611/0.020/0.212 |
| 1.20 | 3.5224 | 3.6376 | +0.735 | 22.615 | 33.712 | +49.1% | 0.7928 | 0.9376 | +18.3% | 0.399/0.177/0.208 | 0.671/0.040/0.228 |
| 1.50 | 3.4660 | 3.6134 | +0.940 | 21.233 | 33.434 | +57.5% | 0.6861 | 0.8506 | +24.0% | 0.357/0.154/0.167 | 0.625/0.036/0.190 |
| 2.00 | 3.2959 | 3.4532 | +1.004 | 14.910 | 26.818 | +79.9% | 0.5916 | 0.7304 | +23.5% | 0.292/0.168/0.125 | 0.548/0.036/0.147 |
| 3.00 | 3.0546 | 3.2644 | +1.338 | 10.544 | 19.155 | +81.7% | 0.4611 | 0.5618 | +21.9% | 0.192/0.181/0.083 | 0.437/0.033/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3999 \| 0.4030 | 0.0009 \| 0.0000 | 0.1317 \| 0.0467 | 0.0259 \| 0.1806 | 0.0015 \| 0.0263 | 0.5599 \| 0.6566 |
| 0.90 | 0.3708 \| 0.3737 | 0.0009 \| 0.0024 | 0.2253 \| 0.0966 | 0.0595 \| 0.1994 | 0.0028 \| 0.0370 | 0.6593 \| 0.7092 |
| 1.00 | 0.3511 \| 0.3538 | 0.0009 \| 0.0196 | 0.2500 \| 0.2100 | 0.0517 \| 0.2097 | 0.0031 \| 0.0403 | 0.6568 \| 0.8335 |
| 1.20 | 0.3205 \| 0.3229 | 0.0377 \| 0.0391 | 0.2083 \| 0.2250 | 0.0534 \| 0.2928 | 0.0037 \| 0.0471 | 0.6236 \| 0.9270 |
| 2.00 | 0.2346 \| 0.2364 | 0.0003 \| 0.0352 | 0.1250 \| 0.1450 | 0.0547 \| 0.2696 | 0.0063 \| 0.0359 | 0.4209 \| 0.7221 |
| 3.00 | 0.1540 \| 0.1552 | 0.0002 \| 0.0330 | 0.0833 \| 0.0900 | 0.0521 \| 0.2436 | 0.0099 \| 0.0337 | 0.2995 \| 0.5554 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9087.899 | 9027.029 | -0.7% | 9027.029 | -0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9087.899 | 9161.914 | +0.8% | 9161.914 | +0.8% |
| Simulation 1 | max velocity (m/s) | 442.014 | 428.428 | -3.1% | 428.428 | -3.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 442.014 | 436.327 | -1.3% | 436.327 | -1.3% |
| Simulation 1 | max Mach | 1.370 | 1.327 | -3.1% | 1.327 | -3.1% |
| Simulation 1 | time to apogee (s) | 43.818 | 43.776 | -0.1% | 43.776 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.477 | +0.2% | 36.477 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.514 | 2.826 | +12.4% | 2.826 | +12.4% |
| Simulation 1 | ground-hit velocity (m/s) | 7.045 | 7.034 | -0.2% | 7.034 | -0.2% |
| Simulation 1 | flight time (s) | 371.180 | 378.000 | +1.8% | 378.000 | +1.8% |
| Simulation 2 | apogee (m) | 10718.493 | 10566.872 | -1.4% | 10566.872 | -1.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10718.493 | 10756.718 | +0.4% | 10756.718 | +0.4% |
| Simulation 2 | max velocity (m/s) | 409.962 | 397.700 | -3.0% | 397.700 | -3.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.962 | 406.083 | -0.9% | 406.083 | -0.9% |
| Simulation 2 | max Mach | 1.282 | 1.239 | -3.3% | 1.239 | -3.3% |
| Simulation 2 | time to apogee (s) | 48.482 | 48.246 | -0.5% | 48.246 | -0.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 2.874 | 3.191 | +11.0% | 3.191 | +11.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.301 | -0.2% | 7.301 | -0.2% |
| Simulation 2 | flight time (s) | 402.540 | 407.162 | +1.1% | 407.162 | +1.1% |
| Simulation 4 | apogee (m) | 8045.253 | 8117.238 | +0.9% | 8117.238 | +0.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8045.253 | 8190.523 | +1.8% | 8190.523 | +1.8% |
| Simulation 4 | max velocity (m/s) | 430.057 | 422.623 | -1.7% | 422.623 | -1.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 430.057 | 428.529 | -0.4% | 428.529 | -0.4% |
| Simulation 4 | max Mach | 1.323 | 1.300 | -1.7% | 1.300 | -1.7% |
| Simulation 4 | time to apogee (s) | 39.964 | 40.288 | +0.8% | 40.288 | +0.8% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 2.638 | 2.947 | +11.7% | 2.947 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 7.086 | 7.075 | -0.2% | 7.075 | -0.2% |
| Simulation 4 | flight time (s) | 338.203 | 348.394 | +3.0% | 348.394 | +3.0% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9078.984 | 8964.159 | -1.3% | 9017.502 | -0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9078.984 | 9097.620 | +0.2% | 9152.169 | +0.8% |
| Simulation 1 | max velocity (m/s) | 441.944 | 428.331 | -3.1% | 428.369 | -3.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 441.944 | 436.247 | -1.3% | 436.270 | -1.3% |
| Simulation 1 | max Mach | 1.370 | 1.327 | -3.1% | 1.327 | -3.1% |
| Simulation 1 | time to apogee (s) | 43.818 | 43.593 | -0.5% | 43.770 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.477 | +0.2% | 36.477 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.935 | 2.826 | +46.1% | 2.375 | +22.8% |
| Simulation 1 | ground-hit velocity (m/s) | 7.044 | 7.312 | +3.8% | 7.312 | +3.8% |
| Simulation 1 | flight time (s) | 371.748 | 376.425 | +1.3% | 377.803 | +1.6% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 3.049 | 0.000 | -100.0% | 3.138 | +2.9% |
| Simulation 1 | landing distance from the pad (m) | 275.360 | 522.719 | +89.8% | 243.218 | -11.7% |
| Simulation 2 | apogee (m) | 10702.150 | 10005.824 | -6.5% | 10549.172 | -1.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10702.150 | 10179.631 | -4.9% | 10738.498 | +0.3% |
| Simulation 2 | max velocity (m/s) | 409.874 | 397.717 | -3.0% | 397.628 | -3.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.874 | 406.248 | -0.9% | 406.015 | -0.9% |
| Simulation 2 | max Mach | 1.282 | 1.239 | -3.4% | 1.239 | -3.3% |
| Simulation 2 | time to apogee (s) | 48.482 | 46.765 | -3.5% | 48.230 | -0.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.697 | +0.4% | 14.697 | +0.4% |
| Simulation 2 | stability off rail (cal) | 1.668 | 3.191 | +91.4% | 2.197 | +31.7% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.570 | +3.5% | 7.570 | +3.5% |
| Simulation 2 | flight time (s) | 401.579 | 393.466 | -2.0% | 406.825 | +1.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.443 | 0.000 | -100.0% | 7.749 | +4.1% |
| Simulation 2 | landing distance from the pad (m) | 116.904 | 3094.737 | +2547.3% | 62.055 | -46.9% |
| Simulation 4 | apogee (m) | 8036.639 | 7991.528 | -0.6% | 8107.764 | +0.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8036.639 | 8063.296 | +0.3% | 8180.936 | +1.8% |
| Simulation 4 | max velocity (m/s) | 429.987 | 422.526 | -1.7% | 422.560 | -1.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 429.987 | 428.475 | -0.4% | 428.470 | -0.4% |
| Simulation 4 | max Mach | 1.323 | 1.300 | -1.7% | 1.300 | -1.7% |
| Simulation 4 | time to apogee (s) | 39.914 | 39.916 | +0.0% | 40.283 | +0.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 1.784 | 2.947 | +65.1% | 2.269 | +27.2% |
| Simulation 4 | ground-hit velocity (m/s) | 7.085 | 7.352 | +3.8% | 7.352 | +3.8% |
| Simulation 4 | flight time (s) | 338.675 | 345.033 | +1.9% | 348.211 | +2.8% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 4.863 | 0.000 | -100.0% | 4.932 | +1.4% |
| Simulation 4 | landing distance from the pad (m) | 236.880 | 1012.673 | +327.5% | 206.016 | -13.0% |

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
| 0.10 | 1.7056 | 1.7391 | +0.441 | 16.769 | 22.391 | +33.5% | 0.6682 | 0.6644 | -0.6% | 0.544/0.002/0.121 | 0.623/0.000/0.042 |
| 0.30 | 1.7074 | 1.7404 | +0.433 | 16.928 | 22.598 | +33.5% | 0.6842 | 0.6689 | -2.2% | 0.540/0.012/0.132 | 0.625/0.000/0.043 |
| 0.50 | 1.7113 | 1.7414 | +0.395 | 17.267 | 23.064 | +33.6% | 0.7206 | 0.6813 | -5.5% | 0.531/0.037/0.152 | 0.633/0.000/0.048 |
| 0.80 | 1.7252 | 1.7381 | +0.170 | 18.236 | 24.532 | +34.5% | 0.8625 | 0.7441 | -13.7% | 0.510/0.149/0.203 | 0.676/0.000/0.069 |
| 0.90 | 1.7320 | 1.7401 | +0.107 | 18.740 | 25.217 | +34.6% | 1.0058 | 0.8141 | -19.1% | 0.501/0.280/0.225 | 0.716/0.007/0.091 |
| 1.00 | 1.7387 | 1.7429 | +0.055 | 19.262 | 26.585 | +38.0% | 0.9542 | 1.1330 | +18.7% | 0.474/0.230/0.250 | 0.873/0.050/0.210 |
| 1.20 | 1.7372 | 1.7963 | +0.777 | 18.587 | 31.762 | +70.9% | 0.9348 | 1.1491 | +22.9% | 0.433/0.294/0.208 | 0.853/0.071/0.225 |
| 1.50 | 1.6663 | 1.7219 | +0.730 | 13.029 | 25.128 | +92.9% | 0.8371 | 1.0362 | +23.8% | 0.388/0.282/0.167 | 0.783/0.066/0.188 |
| 2.00 | 1.5491 | 1.6312 | +1.078 | 9.119 | 18.581 | +103.8% | 0.7472 | 0.9101 | +21.8% | 0.317/0.305/0.125 | 0.705/0.061/0.145 |
| 3.00 | 1.3782 | 1.4799 | +1.334 | 6.360 | 13.180 | +107.2% | 0.6144 | 0.7298 | +18.8% | 0.208/0.323/0.083 | 0.585/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.6691 | 1.7142 | +0.592 | 18.252 | 23.612 | +29.4% | 0.6759 | 0.6720 | -0.6% | 0.544/0.002/0.121 | 0.630/0.000/0.042 |
| 0.30 | 1.6711 | 1.7141 | +0.564 | 18.411 | 23.899 | +29.8% | 0.6921 | 0.6766 | -2.2% | 0.540/0.012/0.132 | 0.633/0.000/0.044 |
| 0.50 | 1.6754 | 1.7153 | +0.525 | 18.750 | 24.374 | +30.0% | 0.7289 | 0.6891 | -5.5% | 0.531/0.037/0.152 | 0.641/0.000/0.049 |
| 0.80 | 1.6899 | 1.7136 | +0.311 | 19.718 | 25.846 | +31.1% | 0.8724 | 0.7527 | -13.7% | 0.510/0.149/0.203 | 0.683/0.000/0.069 |
| 0.90 | 1.6971 | 1.7161 | +0.250 | 20.223 | 26.533 | +31.2% | 1.0174 | 0.8234 | -19.1% | 0.501/0.280/0.225 | 0.725/0.007/0.092 |
| 1.00 | 1.7043 | 1.7199 | +0.205 | 20.749 | 27.904 | +34.5% | 0.9651 | 1.1460 | +18.7% | 0.474/0.230/0.250 | 0.884/0.050/0.212 |
| 1.20 | 1.7027 | 1.7725 | +0.916 | 20.158 | 33.230 | +64.8% | 0.9455 | 1.1623 | +22.9% | 0.433/0.294/0.208 | 0.863/0.072/0.228 |
| 1.50 | 1.6305 | 1.6940 | +0.833 | 14.796 | 26.776 | +81.0% | 0.8467 | 1.0481 | +23.8% | 0.388/0.282/0.167 | 0.792/0.066/0.190 |
| 2.00 | 1.5148 | 1.6014 | +1.136 | 10.768 | 20.213 | +87.7% | 0.7558 | 0.9206 | +21.8% | 0.317/0.305/0.125 | 0.713/0.061/0.147 |
| 3.00 | 1.3659 | 1.4567 | +1.192 | 7.987 | 14.764 | +84.9% | 0.6215 | 0.7381 | +18.8% | 0.208/0.323/0.083 | 0.591/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4657 \| 0.4693 | 0.0012 \| 0.0000 | 0.1317 \| 0.0434 | 0.0214 \| 0.1562 | 0.0000 \| 0.0000 | 0.6200 \| 0.6689 |
| 0.90 | 0.4319 \| 0.4352 | 0.0012 \| 0.0068 | 0.2253 \| 0.0909 | 0.0869 \| 0.2812 | 0.0000 \| 0.0000 | 0.7452 \| 0.8141 |
| 1.00 | 0.4089 \| 0.4121 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.0735 \| 0.4614 | 0.0000 \| 0.0000 | 0.7336 \| 1.1330 |
| 1.20 | 0.3732 \| 0.3761 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.0788 \| 0.4769 | 0.0000 \| 0.0000 | 0.6983 \| 1.1491 |
| 2.00 | 0.2732 \| 0.2753 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.0872 \| 0.4292 | 0.0000 \| 0.0000 | 0.4857 \| 0.9101 |
| 3.00 | 0.1794 \| 0.1808 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.0879 \| 0.4039 | 0.0000 \| 0.0000 | 0.3508 \| 0.7298 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2219.892 | 2298.840 | +3.6% | 2298.840 | +3.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2219.892 | 2290.851 | +3.2% | 2290.851 | +3.2% |
| Simulation 1 | max velocity (m/s) | 197.187 | 199.728 | +1.3% | 199.728 | +1.3% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.187 | 199.112 | +1.0% | 199.112 | +1.0% |
| Simulation 1 | max Mach | 0.585 | 0.593 | +1.3% | 0.593 | +1.3% |
| Simulation 1 | time to apogee (s) | 24.250 | 24.741 | +2.0% | 24.741 | +2.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 4.904 | 5.293 | +7.9% | 5.293 | +7.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.471 | -0.9% | 7.471 | -0.9% |
| Simulation 1 | flight time (s) | 176.785 | 183.633 | +3.9% | 183.633 | +3.9% |
| Simulation 2 | apogee (m) | 1572.458 | 1603.719 | +2.0% | 1603.719 | +2.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1572.458 | 1600.312 | +1.8% | 1600.312 | +1.8% |
| Simulation 2 | max velocity (m/s) | 143.991 | 145.364 | +1.0% | 145.364 | +1.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.991 | 145.108 | +0.8% | 145.108 | +0.8% |
| Simulation 2 | max Mach | 0.427 | 0.431 | +1.0% | 0.431 | +1.0% |
| Simulation 2 | time to apogee (s) | 20.081 | 20.341 | +1.3% | 20.341 | +1.3% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 4.842 | 5.231 | +8.0% | 5.231 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 2 | flight time (s) | 137.680 | 141.072 | +2.5% | 141.072 | +2.5% |
| Simulation 3 | apogee (m) | 645.574 | 647.997 | +0.4% | 647.997 | +0.4% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 645.574 | 647.492 | +0.3% | 647.492 | +0.3% |
| Simulation 3 | max velocity (m/s) | 89.526 | 89.653 | +0.1% | 89.653 | +0.1% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.526 | 89.600 | +0.1% | 89.600 | +0.1% |
| Simulation 3 | max Mach | 0.264 | 0.264 | +0.2% | 0.264 | +0.2% |
| Simulation 3 | time to apogee (s) | 14.731 | 14.782 | +0.3% | 14.782 | +0.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 5.739 | 6.121 | +6.6% | 6.121 | +6.6% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 3 | flight time (s) | 76.471 | 77.590 | +1.5% | 77.590 | +1.5% |
| Simulation 4 | apogee (m) | 1104.149 | 1108.075 | +0.4% | 1108.075 | +0.4% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1104.149 | 1106.020 | +0.2% | 1106.020 | +0.2% |
| Simulation 4 | max velocity (m/s) | 137.331 | 136.982 | -0.3% | 136.982 | -0.3% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.331 | 136.797 | -0.4% | 136.797 | -0.4% |
| Simulation 4 | max Mach | 0.405 | 0.404 | -0.2% | 0.404 | -0.2% |
| Simulation 4 | time to apogee (s) | 18.770 | 18.900 | +0.7% | 18.900 | +0.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 5.830 | 6.209 | +6.5% | 6.209 | +6.5% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.526 | -0.8% | 7.526 | -0.8% |
| Simulation 4 | flight time (s) | 106.814 | 108.022 | +1.1% | 108.022 | +1.1% |
| Simulation 5 | apogee (m) | 1222.485 | 1244.993 | +1.8% | 1244.993 | +1.8% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1222.485 | 1243.642 | +1.7% | 1243.642 | +1.7% |
| Simulation 5 | max velocity (m/s) | 133.724 | 134.696 | +0.7% | 134.696 | +0.7% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.724 | 134.571 | +0.6% | 134.571 | +0.6% |
| Simulation 5 | max Mach | 0.395 | 0.398 | +0.7% | 0.398 | +0.7% |
| Simulation 5 | time to apogee (s) | 17.085 | 17.273 | +1.1% | 17.273 | +1.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.378 | +0.1% | 32.378 | +0.1% |
| Simulation 5 | stability off rail (cal) | 5.118 | 5.515 | +7.8% | 5.515 | +7.8% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 5 | flight time (s) | 113.645 | 116.561 | +2.6% | 116.561 | +2.6% |
| Simulation 6 | apogee (m) | 1635.273 | 1671.750 | +2.2% | 1671.750 | +2.2% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1635.273 | 1669.405 | +2.1% | 1669.405 | +2.1% |
| Simulation 6 | max velocity (m/s) | 160.793 | 161.923 | +0.7% | 161.923 | +0.7% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.793 | 161.720 | +0.6% | 161.720 | +0.6% |
| Simulation 6 | max Mach | 0.476 | 0.479 | +0.7% | 0.479 | +0.7% |
| Simulation 6 | time to apogee (s) | 18.935 | 19.215 | +1.5% | 19.215 | +1.5% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 6 | flight time (s) | 140.371 | 143.956 | +2.6% | 143.956 | +2.6% |
| Simulation 7 | apogee (m) | 1413.527 | 1440.041 | +1.9% | 1440.041 | +1.9% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1413.527 | 1437.638 | +1.7% | 1437.638 | +1.7% |
| Simulation 7 | max velocity (m/s) | 138.612 | 139.799 | +0.9% | 139.799 | +0.9% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.612 | 139.606 | +0.7% | 139.606 | +0.7% |
| Simulation 7 | max Mach | 0.410 | 0.414 | +0.9% | 0.414 | +0.9% |
| Simulation 7 | time to apogee (s) | 18.873 | 19.085 | +1.1% | 19.085 | +1.1% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.072 | -0.1% | 20.072 | -0.1% |
| Simulation 7 | stability off rail (cal) | 5.066 | 5.445 | +7.5% | 5.445 | +7.5% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 7 | flight time (s) | 127.189 | 130.079 | +2.3% | 130.079 | +2.3% |
| Simulation 8 | apogee (m) | 1639.328 | 1691.989 | +3.2% | 1691.989 | +3.2% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1639.328 | 1688.962 | +3.0% | 1688.962 | +3.0% |
| Simulation 8 | max velocity (m/s) | 181.315 | 182.713 | +0.8% | 182.713 | +0.8% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.315 | 182.442 | +0.6% | 182.442 | +0.6% |
| Simulation 8 | max Mach | 0.536 | 0.540 | +0.8% | 0.540 | +0.8% |
| Simulation 8 | time to apogee (s) | 18.265 | 18.649 | +2.1% | 18.649 | +2.1% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 8 | flight time (s) | 139.688 | 144.582 | +3.5% | 144.582 | +3.5% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2206.660 | 2186.395 | -0.9% | 2283.846 | +3.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2206.660 | 2178.643 | -1.3% | 2275.884 | +3.1% |
| Simulation 1 | max velocity (m/s) | 197.166 | 200.733 | +1.8% | 199.747 | +1.3% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.166 | 200.106 | +1.5% | 199.129 | +1.0% |
| Simulation 1 | max Mach | 0.586 | 0.597 | +2.0% | 0.593 | +1.3% |
| Simulation 1 | time to apogee (s) | 24.200 | 24.107 | -0.4% | 24.679 | +2.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 3.628 | 5.293 | +45.9% | 4.313 | +18.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.734 | +2.6% | 7.734 | +2.6% |
| Simulation 1 | flight time (s) | 176.327 | 177.165 | +0.5% | 182.997 | +3.8% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.620 | 0.000 | -100.0% | 6.745 | +1.9% |
| Simulation 1 | landing distance from the pad (m) | 19.058 | 604.537 | +3072.1% | 10.167 | -46.7% |
| Simulation 2 | apogee (m) | 1566.062 | 1550.061 | -1.0% | 1596.797 | +2.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1566.062 | 1546.712 | -1.2% | 1593.394 | +1.7% |
| Simulation 2 | max velocity (m/s) | 143.956 | 146.042 | +1.4% | 145.357 | +1.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.956 | 145.783 | +1.3% | 145.100 | +0.8% |
| Simulation 2 | max Mach | 0.427 | 0.434 | +1.7% | 0.431 | +1.0% |
| Simulation 2 | time to apogee (s) | 20.081 | 19.976 | -0.5% | 20.316 | +1.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 3.574 | 5.231 | +46.4% | 4.267 | +19.4% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 2 | flight time (s) | 137.487 | 137.972 | +0.4% | 140.834 | +2.4% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.578 | 0.000 | -100.0% | 6.613 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 67.335 | 314.682 | +367.3% | 51.920 | -22.9% |
| Simulation 3 | apogee (m) | 635.636 | 564.978 | -11.1% | 636.393 | +0.1% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 635.636 | 564.477 | -11.2% | 635.884 | +0.0% |
| Simulation 3 | max velocity (m/s) | 89.514 | 91.389 | +2.1% | 89.673 | +0.2% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.514 | 91.335 | +2.0% | 89.620 | +0.1% |
| Simulation 3 | max Mach | 0.265 | 0.272 | +2.8% | 0.265 | +0.2% |
| Simulation 3 | time to apogee (s) | 14.681 | 13.837 | -5.8% | 14.674 | -0.1% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 4.259 | 6.121 | +43.7% | 4.990 | +17.2% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 3 | flight time (s) | 75.834 | 72.017 | -5.0% | 77.045 | +1.6% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 8.008 | 0.000 | -100.0% | 8.030 | +0.3% |
| Simulation 3 | landing distance from the pad (m) | 28.764 | 320.235 | +1013.3% | 45.821 | +59.3% |
| Simulation 4 | apogee (m) | 1083.240 | 920.877 | -15.0% | 1081.073 | -0.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1083.240 | 919.014 | -15.2% | 1079.036 | -0.4% |
| Simulation 4 | max velocity (m/s) | 137.316 | 138.924 | +1.2% | 137.033 | -0.2% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.316 | 138.729 | +1.0% | 136.846 | -0.3% |
| Simulation 4 | max Mach | 0.406 | 0.413 | +1.6% | 0.405 | -0.2% |
| Simulation 4 | time to apogee (s) | 18.670 | 17.397 | -6.8% | 18.706 | +0.2% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 4.518 | 6.209 | +37.4% | 5.202 | +15.1% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.787 | +2.6% | 7.787 | +2.6% |
| Simulation 4 | flight time (s) | 105.209 | 95.977 | -8.8% | 106.577 | +1.3% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.853 | 0.000 | -100.0% | 6.972 | +1.7% |
| Simulation 4 | landing distance from the pad (m) | 104.126 | 645.124 | +519.6% | 151.924 | +45.9% |
| Simulation 5 | apogee (m) | 1221.423 | 1237.457 | +1.3% | 1244.024 | +1.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1221.423 | 1236.112 | +1.2% | 1242.674 | +1.7% |
| Simulation 5 | max velocity (m/s) | 133.585 | 134.700 | +0.8% | 134.666 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.585 | 134.575 | +0.7% | 134.541 | +0.7% |
| Simulation 5 | max Mach | 0.395 | 0.399 | +1.0% | 0.398 | +0.8% |
| Simulation 5 | time to apogee (s) | 17.076 | 17.215 | +0.8% | 17.272 | +1.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.378 | +0.1% | 32.378 | +0.1% |
| Simulation 5 | stability off rail (cal) | 4.387 | 5.515 | +25.7% | 4.959 | +13.0% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 5 | flight time (s) | 113.644 | 116.278 | +2.3% | 116.575 | +2.6% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 3.472 | 0.000 | -100.0% | 3.535 | +1.8% |
| Simulation 5 | landing distance from the pad (m) | 154.299 | 15.362 | -90.0% | 147.016 | -4.7% |
| Simulation 6 | apogee (m) | 1622.008 | 1582.377 | -2.4% | 1658.301 | +2.2% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1622.008 | 1580.135 | -2.6% | 1655.963 | +2.1% |
| Simulation 6 | max velocity (m/s) | 160.181 | 161.935 | +1.1% | 161.588 | +0.9% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.181 | 161.726 | +1.0% | 161.384 | +0.8% |
| Simulation 6 | max Mach | 0.476 | 0.485 | +1.9% | 0.480 | +0.9% |
| Simulation 6 | time to apogee (s) | 18.902 | 18.641 | -1.4% | 19.149 | +1.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.022 | 5.285 | +74.9% | 3.701 | +22.5% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 9.960 | +34.1% | 9.960 | +34.1% |
| Simulation 6 | flight time (s) | 139.685 | 138.606 | -0.8% | 143.387 | +2.7% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 11.494 | 0.000 | -100.0% | 11.611 | +1.0% |
| Simulation 6 | landing distance from the pad (m) | 636.584 | 152.472 | -76.0% | 629.158 | -1.2% |
| Simulation 7 | apogee (m) | 1409.425 | 1409.559 | +0.0% | 1435.705 | +1.9% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1409.425 | 1407.185 | -0.2% | 1433.304 | +1.7% |
| Simulation 7 | max velocity (m/s) | 138.564 | 140.113 | +1.1% | 139.771 | +0.9% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.564 | 139.918 | +1.0% | 139.577 | +0.7% |
| Simulation 7 | max Mach | 0.410 | 0.416 | +1.3% | 0.414 | +0.9% |
| Simulation 7 | time to apogee (s) | 18.873 | 18.866 | -0.0% | 19.073 | +1.1% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.072 | -0.1% | 20.072 | -0.1% |
| Simulation 7 | stability off rail (cal) | 3.973 | 5.445 | +37.1% | 4.596 | +15.7% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 7 | flight time (s) | 127.069 | 128.424 | +1.1% | 129.982 | +2.3% |
| Simulation 7 | peak AoA in the 2 s after rail exit (deg) | 5.486 | 0.000 | -100.0% | 5.690 | +3.7% |
| Simulation 7 | landing distance from the pad (m) | 92.891 | 179.508 | +93.2% | 82.246 | -11.5% |
| Simulation 8 | apogee (m) | 1637.692 | 1684.634 | +2.9% | 1690.932 | +3.3% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1637.692 | 1681.618 | +2.7% | 1687.905 | +3.1% |
| Simulation 8 | max velocity (m/s) | 181.085 | 182.688 | +0.9% | 182.685 | +0.9% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.085 | 182.417 | +0.7% | 182.413 | +0.7% |
| Simulation 8 | max Mach | 0.535 | 0.540 | +1.0% | 0.540 | +0.9% |
| Simulation 8 | time to apogee (s) | 18.273 | 18.603 | +1.8% | 18.648 | +2.1% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.153 | 5.285 | +27.2% | 4.732 | +13.9% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 8 | flight time (s) | 139.571 | 144.302 | +3.4% | 144.560 | +3.6% |
| Simulation 8 | peak AoA in the 2 s after rail exit (deg) | 3.470 | 0.000 | -100.0% | 3.507 | +1.1% |
| Simulation 8 | landing distance from the pad (m) | 194.842 | 50.330 | -74.2% | 191.950 | -1.5% |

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
| 0.10 | 0.4966 | 0.4957 | -0.038 | 39.847 | 40.102 | +0.6% | 1.7931 | 1.7188 | -4.1% | 0.636/1.036/0.121 | 1.676/0.000/0.042 |
| 0.30 | 0.4966 | 0.4957 | -0.038 | 39.847 | 40.102 | +0.6% | 1.7811 | 1.6994 | -4.6% | 0.631/1.018/0.132 | 1.655/0.000/0.044 |
| 0.50 | 0.4966 | 0.4955 | -0.048 | 39.847 | 40.129 | +0.7% | 1.8140 | 1.7165 | -5.4% | 0.621/1.041/0.152 | 1.667/0.000/0.049 |
| 0.80 | 0.4785 | 0.4935 | +0.604 | 39.847 | 40.352 | +1.3% | 1.9104 | 1.7836 | -6.6% | 0.596/1.111/0.203 | 1.714/0.000/0.070 |
| 0.90 | 0.4785 | 0.4932 | +0.589 | 39.847 | 40.394 | +1.4% | 1.9546 | 1.8318 | -6.3% | 0.585/1.144/0.225 | 1.736/0.003/0.093 |
| 1.00 | 0.4785 | 0.4928 | +0.575 | 39.847 | 40.437 | +1.5% | 1.9860 | 1.9783 | -0.4% | 0.554/1.182/0.250 | 1.743/0.026/0.210 |
| 1.20 | 0.4785 | 0.4939 | +0.618 | 39.847 | 40.312 | +1.2% | 2.2060 | 2.0024 | -9.2% | 0.506/1.492/0.208 | 1.729/0.048/0.225 |
| 1.50 | 0.4785 | 0.4915 | +0.524 | 39.847 | 40.588 | +1.9% | 1.8244 | 1.9459 | +6.7% | 0.453/1.205/0.167 | 1.714/0.044/0.188 |
| 2.00 | 0.3878 | 0.4878 | +4.033 | 39.847 | 41.064 | +3.1% | 1.5839 | 1.8516 | +16.9% | 0.370/1.089/0.125 | 1.663/0.043/0.145 |
| 3.00 | 0.4992 | 0.4870 | -0.490 | 39.847 | 41.398 | +3.9% | 1.3317 | 1.6851 | +26.5% | 0.243/1.005/0.083 | 1.556/0.039/0.090 |

## Static aerodynamics, α = 2° (configuration [D12-7], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.4918 | 0.4918 | +0.004 | 40.906 | 40.942 | +0.1% | 1.8137 | 1.7385 | -4.1% | 0.636/1.036/0.121 | 1.696/0.000/0.043 |
| 0.30 | 0.4918 | 0.4918 | +0.004 | 40.906 | 40.942 | +0.1% | 1.8016 | 1.7189 | -4.6% | 0.631/1.018/0.132 | 1.674/0.000/0.045 |
| 0.50 | 0.4918 | 0.4916 | -0.006 | 40.906 | 40.969 | +0.2% | 1.8348 | 1.7362 | -5.4% | 0.621/1.041/0.152 | 1.687/0.000/0.050 |
| 0.80 | 0.4741 | 0.4895 | +0.621 | 40.906 | 41.241 | +0.8% | 1.9323 | 1.8041 | -6.6% | 0.596/1.111/0.203 | 1.733/0.000/0.071 |
| 0.90 | 0.4741 | 0.4891 | +0.606 | 40.906 | 41.289 | +0.9% | 1.9770 | 1.8528 | -6.3% | 0.585/1.144/0.225 | 1.756/0.003/0.094 |
| 1.00 | 0.4741 | 0.4888 | +0.591 | 40.906 | 41.334 | +1.0% | 2.0088 | 2.0010 | -0.4% | 0.554/1.182/0.250 | 1.763/0.026/0.212 |
| 1.20 | 0.4741 | 0.4893 | +0.611 | 40.906 | 41.330 | +1.0% | 2.2314 | 2.0254 | -9.2% | 0.506/1.492/0.208 | 1.749/0.049/0.228 |
| 1.50 | 0.4741 | 0.4865 | +0.500 | 40.906 | 41.728 | +2.0% | 1.8454 | 1.9683 | +6.7% | 0.453/1.205/0.167 | 1.734/0.045/0.190 |
| 2.00 | 0.3858 | 0.4829 | +3.920 | 40.906 | 42.206 | +3.2% | 1.6021 | 1.8729 | +16.9% | 0.370/1.089/0.125 | 1.682/0.044/0.147 |
| 3.00 | 0.4942 | 0.4822 | -0.485 | 40.906 | 42.545 | +4.0% | 1.3470 | 1.7045 | +26.5% | 0.243/1.005/0.083 | 1.574/0.040/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4441 \| 0.4488 | 0.0010 \| 0.0000 | 0.1317 \| 0.0444 | 0.1970 \| 1.1817 | 0.0220 \| 0.0245 | 0.7959 \| 1.6994 |
| 0.90 | 0.4119 \| 0.4162 | 0.0010 \| 0.0033 | 0.2253 \| 0.0926 | 0.2156 \| 1.2936 | 0.0226 \| 0.0261 | 0.8764 \| 1.8318 |
| 1.00 | 0.3899 \| 0.3941 | 0.0010 \| 0.0256 | 0.2500 \| 0.2100 | 0.2204 \| 1.3220 | 0.0228 \| 0.0266 | 0.8842 \| 1.9783 |
| 1.20 | 0.3559 \| 0.3597 | 0.0378 \| 0.0480 | 0.2083 \| 0.2250 | 0.2620 \| 1.3426 | 0.0319 \| 0.0271 | 0.8959 \| 2.0024 |
| 2.00 | 0.2606 \| 0.2633 | 0.0003 \| 0.0434 | 0.1250 \| 0.1450 | 0.1970 \| 1.3718 | 0.0163 \| 0.0281 | 0.5991 \| 1.8516 |
| 3.00 | 0.1711 \| 0.1729 | 0.0002 \| 0.0394 | 0.0833 \| 0.0900 | 0.1774 \| 1.3544 | 0.0126 \| 0.0284 | 0.4446 \| 1.6851 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.908 | 292.043 | +3.2% | 292.043 | +3.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.908 | 290.946 | +2.8% | 290.946 | +2.8% |
| Simulation 1 | max velocity (m/s) | 119.371 | 122.490 | +2.6% | 122.490 | +2.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.371 | 121.816 | +2.0% | 121.816 | +2.0% |
| Simulation 1 | max Mach | 0.351 | 0.361 | +2.7% | 0.361 | +2.7% |
| Simulation 1 | time to apogee (s) | 5.927 | 6.027 | +1.7% | 6.027 | +1.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.582 | +0.2% | 18.582 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.883 | 1.827 | -3.0% | 1.827 | -3.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.947 | 3.883 | -1.6% | 3.883 | -1.6% |
| Simulation 1 | flight time (s) | 75.547 | 74.510 | -1.4% | 74.510 | -1.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.279 | 289.252 | +2.5% | 291.555 | +3.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.279 | 288.162 | +2.1% | 290.459 | +2.9% |
| Simulation 1 | max velocity (m/s) | 119.326 | 122.300 | +2.5% | 122.405 | +2.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.326 | 121.625 | +1.9% | 121.730 | +2.0% |
| Simulation 1 | max Mach | 0.351 | 0.361 | +2.6% | 0.361 | +2.6% |
| Simulation 1 | time to apogee (s) | 5.932 | 5.990 | +1.0% | 6.028 | +1.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.581 | +0.2% | 18.581 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.386 | 1.827 | +31.8% | 1.371 | -1.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.855 | 4.368 | +13.3% | 4.368 | +13.3% |
| Simulation 1 | flight time (s) | 75.523 | 73.636 | -2.5% | 78.412 | +3.8% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.057 | 0.000 | -100.0% | 6.144 | +1.4% |
| Simulation 1 | landing distance from the pad (m) | 129.657 | 92.796 | -28.4% | 147.515 | +13.8% |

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
| 0.10 | 1.5404 | 1.5522 | +0.116 | 28.592 | 35.255 | +23.3% | 0.8769 | 0.9357 | +6.7% | 0.416/0.339/0.121 | 0.885/0.000/0.051 |
| 0.30 | 1.5423 | 1.5538 | +0.113 | 29.064 | 35.840 | +23.3% | 0.8946 | 0.9421 | +5.3% | 0.413/0.350/0.132 | 0.889/0.000/0.053 |
| 0.50 | 1.5463 | 1.5562 | +0.098 | 30.105 | 37.161 | +23.4% | 0.9292 | 0.9539 | +2.7% | 0.406/0.370/0.152 | 0.896/0.000/0.058 |
| 0.80 | 1.5640 | 1.5643 | +0.004 | 33.435 | 41.515 | +24.2% | 1.0142 | 0.9956 | -1.8% | 0.390/0.421/0.203 | 0.913/0.000/0.082 |
| 0.90 | 1.5735 | 1.5708 | -0.026 | 35.450 | 44.058 | +24.3% | 1.0520 | 1.0413 | -1.0% | 0.383/0.444/0.225 | 0.922/0.013/0.107 |
| 1.00 | 1.5830 | 1.5913 | +0.081 | 37.659 | 56.136 | +49.1% | 1.0822 | 1.2556 | +16.0% | 0.363/0.470/0.250 | 0.956/0.089/0.210 |
| 1.20 | 1.5824 | 1.5912 | +0.087 | 34.995 | 48.965 | +39.9% | 1.0695 | 1.3397 | +25.3% | 0.331/0.530/0.208 | 1.011/0.104/0.225 |
| 1.50 | 1.4791 | 1.5311 | +0.513 | 16.507 | 32.966 | +99.7% | 0.9824 | 1.2567 | +27.9% | 0.297/0.519/0.167 | 0.972/0.097/0.188 |
| 2.00 | 1.3977 | 1.4610 | +0.623 | 11.364 | 23.130 | +103.5% | 0.9115 | 1.1306 | +24.0% | 0.242/0.544/0.125 | 0.896/0.090/0.145 |
| 3.00 | 1.2733 | 1.3533 | +0.788 | 7.735 | 15.854 | +105.0% | 0.8024 | 0.9544 | +19.0% | 0.159/0.560/0.083 | 0.782/0.082/0.090 |

## Static aerodynamics, α = 2° (configuration [H148R-0; H148R-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.5258 | 1.5426 | +0.166 | 29.527 | 35.983 | +21.9% | 0.8869 | 0.9465 | +6.7% | 0.416/0.339/0.121 | 0.895/0.000/0.051 |
| 0.30 | 1.5278 | 1.5437 | +0.156 | 29.999 | 36.619 | +22.1% | 0.9049 | 0.9529 | +5.3% | 0.413/0.350/0.132 | 0.899/0.000/0.054 |
| 0.50 | 1.5322 | 1.5464 | +0.140 | 31.040 | 37.943 | +22.2% | 0.9398 | 0.9649 | +2.7% | 0.406/0.370/0.152 | 0.906/0.000/0.059 |
| 0.80 | 1.5507 | 1.5553 | +0.045 | 34.369 | 42.302 | +23.1% | 1.0259 | 1.0071 | -1.8% | 0.390/0.421/0.203 | 0.924/0.000/0.083 |
| 0.90 | 1.5607 | 1.5622 | +0.014 | 36.385 | 44.847 | +23.3% | 1.0640 | 1.0533 | -1.0% | 0.383/0.444/0.225 | 0.932/0.013/0.108 |
| 1.00 | 1.5708 | 1.5841 | +0.132 | 38.599 | 56.926 | +47.5% | 1.0946 | 1.2700 | +16.0% | 0.363/0.470/0.250 | 0.967/0.090/0.212 |
| 1.20 | 1.5695 | 1.5819 | +0.122 | 36.047 | 49.871 | +38.3% | 1.0818 | 1.3551 | +25.3% | 0.331/0.530/0.208 | 1.022/0.105/0.228 |
| 1.50 | 1.4619 | 1.5177 | +0.550 | 17.817 | 34.028 | +91.0% | 0.9937 | 1.2711 | +27.9% | 0.297/0.519/0.167 | 0.984/0.098/0.190 |
| 2.00 | 1.3785 | 1.4450 | +0.655 | 12.518 | 24.167 | +93.1% | 0.9220 | 1.1436 | +24.0% | 0.242/0.544/0.125 | 0.906/0.091/0.147 |
| 3.00 | 1.2611 | 1.3392 | +0.768 | 8.860 | 16.764 | +89.2% | 0.8116 | 0.9654 | +19.0% | 0.159/0.560/0.083 | 0.791/0.083/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3049 \| 0.3086 | 0.0015 \| 0.0000 | 0.1317 \| 0.0530 | 0.1512 \| 0.5497 | 0.0014 \| 0.0308 | 0.5908 \| 0.9421 |
| 0.90 | 0.2828 \| 0.2862 | 0.0015 \| 0.0127 | 0.2253 \| 0.1070 | 0.1789 \| 0.5909 | 0.0028 \| 0.0445 | 0.6913 \| 1.0413 |
| 1.00 | 0.2677 \| 0.2710 | 0.0015 \| 0.0894 | 0.2500 \| 0.2100 | 0.1856 \| 0.6367 | 0.0031 \| 0.0485 | 0.7079 \| 1.2556 |
| 1.20 | 0.2443 \| 0.2473 | 0.0382 \| 0.1041 | 0.2083 \| 0.2250 | 0.1903 \| 0.7075 | 0.0039 \| 0.0558 | 0.6850 \| 1.3397 |
| 2.00 | 0.1789 \| 0.1811 | 0.0004 \| 0.0900 | 0.1250 \| 0.1450 | 0.1974 \| 0.6730 | 0.0075 \| 0.0416 | 0.5092 \| 1.1306 |
| 3.00 | 0.1174 \| 0.1189 | 0.0003 \| 0.0821 | 0.0833 \| 0.0900 | 0.1945 \| 0.6245 | 0.0089 \| 0.0390 | 0.4044 \| 0.9544 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 664.997 | 688.472 | +3.5% | 688.472 | +3.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 664.997 | 681.060 | +2.4% | 681.060 | +2.4% |
| Simulation 1 | max velocity (m/s) | 156.531 | 161.232 | +3.0% | 161.232 | +3.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 156.531 | 159.200 | +1.7% | 159.200 | +1.7% |
| Simulation 1 | max Mach | 0.461 | 0.475 | +3.0% | 0.475 | +3.0% |
| Simulation 1 | time to apogee (s) | 11.004 | 11.117 | +1.0% | 11.117 | +1.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.644 | 19.784 | +0.7% | 19.784 | +0.7% |
| Simulation 1 | stability off rail (cal) | 2.067 | 2.282 | +10.4% | 2.282 | +10.4% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 5.919 | -0.3% | 5.919 | -0.3% |
| Simulation 1 | flight time (s) | 62.274 | 65.949 | +5.9% | 65.939 | +5.9% |
| Simulation 2 | apogee (m) | 1383.109 | 1441.172 | +4.2% | 1441.172 | +4.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1383.109 | 1402.805 | +1.4% | 1402.805 | +1.4% |
| Simulation 2 | max velocity (m/s) | 175.726 | 180.192 | +2.5% | 180.192 | +2.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.726 | 177.447 | +1.0% | 177.447 | +1.0% |
| Simulation 2 | max Mach | 0.518 | 0.532 | +2.6% | 0.532 | +2.6% |
| Simulation 2 | time to apogee (s) | 16.301 | 16.442 | +0.9% | 16.442 | +0.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 2.128 | 2.234 | +5.0% | 2.234 | +5.0% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.042 | -0.3% | 6.042 | -0.3% |
| Simulation 2 | flight time (s) | 102.155 | 108.790 | +6.5% | 108.790 | +6.5% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 663.363 | 678.592 | +2.3% | 685.629 | +3.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 663.363 | 671.257 | +1.2% | 678.240 | +2.2% |
| Simulation 1 | max velocity (m/s) | 156.932 | 161.116 | +2.7% | 161.128 | +2.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 156.932 | 159.080 | +1.4% | 159.096 | +1.4% |
| Simulation 1 | max Mach | 0.463 | 0.476 | +2.8% | 0.475 | +2.7% |
| Simulation 1 | time to apogee (s) | 11.058 | 11.023 | -0.3% | 11.131 | +0.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.644 | 19.783 | +0.7% | 19.783 | +0.7% |
| Simulation 1 | stability off rail (cal) | 1.722 | 2.282 | +32.5% | 2.010 | +16.7% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 6.248 | +5.2% | 6.248 | +5.2% |
| Simulation 1 | flight time (s) | 62.046 | 65.477 | +5.5% | 65.885 | +6.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 5.589 | 0.000 | -100.0% | 5.768 | +3.2% |
| Simulation 1 | landing distance from the pad (m) | 32.749 | 28.185 | -13.9% | 42.926 | +31.1% |
| Simulation 2 | apogee (m) | 1375.971 | 1397.989 | +1.6% | 1434.907 | +4.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1375.971 | 1360.221 | -1.1% | 1396.635 | +1.5% |
| Simulation 2 | max velocity (m/s) | 175.585 | 180.078 | +2.6% | 180.098 | +2.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.585 | 177.325 | +1.0% | 177.352 | +1.0% |
| Simulation 2 | max Mach | 0.518 | 0.532 | +2.7% | 0.532 | +2.6% |
| Simulation 2 | time to apogee (s) | 16.269 | 16.142 | -0.8% | 16.458 | +1.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 1.700 | 2.234 | +31.4% | 1.890 | +11.2% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.364 | +5.0% | 6.364 | +5.0% |
| Simulation 2 | flight time (s) | 102.380 | 106.571 | +4.1% | 108.568 | +6.0% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.199 | 0.000 | -100.0% | 7.436 | +3.3% |
| Simulation 2 | landing distance from the pad (m) | 33.538 | 203.932 | +508.1% | 49.061 | +46.3% |

## Summary

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ (M≤2) | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +1.361 | +93.1% | +26.0% | -1.8% | -1.2% |
| pods_powered | +40.248 | +120.5% | +23.6% | +187.0% | +42.8% |
| pods_winglets | +1.323 | +123.7% | -16.5% | -1.1% | +1.0% |
| simple_conical_nose | +0.731 | +85.7% | -25.5% | +2.4% | +1.5% |
| simple_model_rocket | +0.877 | +85.7% | -23.6% | +2.5% | +1.3% |
| spaceport_final | +1.484 | +109.4% | +29.4% | -1.4% | -3.1% |
| spaceport_subscale_rev4 | +1.510 | +108.8% | +26.2% | +3.6% | +1.3% |
| tube_fin_rocket | +4.033 | +4.5% | -34.0% | +3.2% | +2.6% |
| two_stage | +0.980 | +105.7% | +29.7% | +4.2% | +3.0% |
