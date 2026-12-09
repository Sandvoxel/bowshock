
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
| 0.10 | 1.2037 | 1.2247 | +0.371 | 14.631 | 18.338 | +25.3% | 0.8018 | 0.8559 | +6.8% | 0.514/0.167/0.121 | 0.794/0.000/0.062 |
| 0.30 | 1.2047 | 1.2254 | +0.366 | 14.711 | 18.438 | +25.3% | 0.8148 | 0.8576 | +5.3% | 0.509/0.174/0.132 | 0.796/0.000/0.062 |
| 0.50 | 1.2066 | 1.2255 | +0.333 | 14.879 | 18.673 | +25.5% | 0.8388 | 0.8579 | +2.3% | 0.501/0.185/0.152 | 0.795/0.000/0.062 |
| 0.80 | 1.2161 | 1.2218 | +0.102 | 15.327 | 19.449 | +26.9% | 0.8969 | 0.8600 | -4.1% | 0.481/0.212/0.203 | 0.796/0.000/0.064 |
| 0.90 | 1.2208 | 1.2232 | +0.041 | 15.543 | 19.756 | +27.1% | 0.9224 | 0.8639 | -6.3% | 0.472/0.225/0.225 | 0.797/0.003/0.064 |
| 1.00 | 1.2260 | 1.2139 | -0.214 | 15.802 | 19.873 | +25.8% | 0.9359 | 1.0376 | +10.9% | 0.447/0.239/0.250 | 0.806/0.022/0.210 |
| 1.20 | 1.2347 | 1.2642 | +0.521 | 16.230 | 24.412 | +50.4% | 0.9030 | 1.0884 | +20.5% | 0.408/0.286/0.208 | 0.819/0.044/0.225 |
| 1.50 | 1.2198 | 1.2637 | +0.775 | 14.443 | 23.449 | +62.4% | 0.7947 | 0.9918 | +24.8% | 0.366/0.262/0.167 | 0.764/0.040/0.188 |
| 2.00 | 1.1457 | 1.1991 | +0.944 | 10.032 | 18.002 | +79.5% | 0.7008 | 0.8558 | +22.1% | 0.299/0.277/0.125 | 0.671/0.040/0.145 |
| 3.00 | 1.0340 | 1.1032 | +1.221 | 6.918 | 13.108 | +89.5% | 0.5684 | 0.6721 | +18.2% | 0.196/0.289/0.083 | 0.545/0.037/0.090 |

## Static aerodynamics, α = 2° (configuration [H669-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.1721 | 1.2028 | +0.542 | 15.823 | 19.299 | +22.0% | 0.8110 | 0.8657 | +6.8% | 0.514/0.167/0.121 | 0.803/0.000/0.062 |
| 0.30 | 1.1731 | 1.2026 | +0.521 | 15.904 | 19.442 | +22.2% | 0.8241 | 0.8675 | +5.3% | 0.509/0.174/0.132 | 0.805/0.000/0.063 |
| 0.50 | 1.1752 | 1.2024 | +0.480 | 16.072 | 19.701 | +22.6% | 0.8484 | 0.8677 | +2.3% | 0.501/0.185/0.152 | 0.805/0.000/0.063 |
| 0.80 | 1.1849 | 1.1998 | +0.263 | 16.520 | 20.480 | +24.0% | 0.9072 | 0.8699 | -4.1% | 0.481/0.212/0.203 | 0.805/0.000/0.064 |
| 0.90 | 1.1897 | 1.2014 | +0.205 | 16.736 | 20.789 | +24.2% | 0.9330 | 0.8738 | -6.3% | 0.472/0.225/0.225 | 0.806/0.003/0.065 |
| 1.00 | 1.1951 | 1.1926 | -0.043 | 17.000 | 20.906 | +23.0% | 0.9466 | 1.0495 | +10.9% | 0.447/0.239/0.250 | 0.815/0.022/0.212 |
| 1.20 | 1.2049 | 1.2424 | +0.662 | 17.524 | 25.575 | +45.9% | 0.9134 | 1.1009 | +20.5% | 0.408/0.286/0.208 | 0.829/0.045/0.228 |
| 1.50 | 1.1907 | 1.2388 | +0.848 | 15.957 | 24.774 | +55.3% | 0.8039 | 1.0032 | +24.8% | 0.366/0.262/0.167 | 0.773/0.041/0.190 |
| 2.00 | 1.1120 | 1.1713 | +1.047 | 11.412 | 19.318 | +69.3% | 0.7089 | 0.8656 | +22.1% | 0.299/0.277/0.125 | 0.679/0.040/0.147 |
| 3.00 | 1.0053 | 1.0748 | +1.227 | 8.275 | 14.428 | +74.4% | 0.5750 | 0.6798 | +18.2% | 0.196/0.289/0.083 | 0.551/0.038/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4141 \| 0.4180 | 0.0010 \| 0.0000 | 0.1317 \| 0.0619 | 0.0878 \| 0.3275 | 0.0023 \| 0.0502 | 0.6369 \| 0.8576 |
| 0.90 | 0.3840 \| 0.3876 | 0.0010 \| 0.0028 | 0.2253 \| 0.0642 | 0.1011 \| 0.3366 | 0.0044 \| 0.0726 | 0.7158 \| 0.8639 |
| 1.00 | 0.3636 \| 0.3670 | 0.0010 \| 0.0221 | 0.2500 \| 0.2100 | 0.1038 \| 0.3593 | 0.0049 \| 0.0793 | 0.7233 \| 1.0376 |
| 1.20 | 0.3318 \| 0.3350 | 0.0378 \| 0.0440 | 0.2083 \| 0.2250 | 0.1043 \| 0.3928 | 0.0061 \| 0.0916 | 0.6883 \| 1.0884 |
| 2.00 | 0.2429 \| 0.2452 | 0.0003 \| 0.0396 | 0.1250 \| 0.1450 | 0.1032 \| 0.3583 | 0.0115 \| 0.0676 | 0.4829 \| 0.8558 |
| 3.00 | 0.1595 \| 0.1610 | 0.0002 \| 0.0371 | 0.0833 \| 0.0900 | 0.0982 \| 0.3205 | 0.0154 \| 0.0634 | 0.3566 \| 0.6721 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 593.509 | 582.356 | -1.9% | 582.356 | -1.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 593.509 | 581.982 | -1.9% | 581.982 | -1.9% |
| Simulation 1 | max velocity (m/s) | 135.494 | 135.421 | -0.1% | 135.421 | -0.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.494 | 135.353 | -0.1% | 135.353 | -0.1% |
| Simulation 1 | max Mach | 0.398 | 0.398 | -0.0% | 0.398 | -0.0% |
| Simulation 1 | time to apogee (s) | 10.329 | 10.190 | -1.3% | 10.190 | -1.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.298 | +0.7% | 53.298 | +0.7% |
| Simulation 1 | stability off rail (cal) | 4.465 | 4.798 | +7.5% | 4.798 | +7.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.171 | 4.185 | +0.3% | 4.185 | +0.3% |
| Simulation 1 | flight time (s) | 61.761 | 64.558 | +4.5% | 64.558 | +4.5% |
| Simulation 2 | apogee (m) | 698.305 | 687.411 | -1.6% | 687.411 | -1.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 698.305 | 685.422 | -1.8% | 685.422 | -1.8% |
| Simulation 2 | max velocity (m/s) | 140.840 | 141.017 | +0.1% | 141.017 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.840 | 140.749 | -0.1% | 140.749 | -0.1% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.2% | 0.415 | +0.2% |
| Simulation 2 | time to apogee (s) | 11.440 | 11.315 | -1.1% | 11.315 | -1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 4.309 | 4.655 | +8.0% | 4.655 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.198 | 4.177 | -0.5% | 4.177 | -0.5% |
| Simulation 2 | flight time (s) | 68.955 | 70.270 | +1.9% | 70.270 | +1.9% |
| Simulation 3 | apogee (m) | 2224.966 | 2186.408 | -1.7% | 2186.408 | -1.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.966 | 2182.706 | -1.9% | 2182.706 | -1.9% |
| Simulation 3 | max velocity (m/s) | 388.624 | 384.445 | -1.1% | 384.445 | -1.1% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.624 | 383.609 | -1.3% | 383.609 | -1.3% |
| Simulation 3 | max Mach | 1.147 | 1.134 | -1.1% | 1.134 | -1.1% |
| Simulation 3 | time to apogee (s) | 17.385 | 17.169 | -1.2% | 17.169 | -1.2% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 3.276 | 3.622 | +10.6% | 3.622 | +10.6% |
| Simulation 3 | ground-hit velocity (m/s) | 4.476 | 4.430 | -1.0% | 4.430 | -1.0% |
| Simulation 3 | flight time (s) | 129.633 | 130.232 | +0.5% | 130.239 | +0.5% |
| Simulation 4 | apogee (m) | 898.191 | 882.194 | -1.8% | 882.194 | -1.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 898.191 | 881.539 | -1.9% | 881.539 | -1.9% |
| Simulation 4 | max velocity (m/s) | 190.929 | 190.904 | -0.0% | 190.904 | -0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.929 | 190.773 | -0.1% | 190.773 | -0.1% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.0% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.219 | 12.045 | -1.4% | 12.045 | -1.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 4.207 | 4.537 | +7.8% | 4.537 | +7.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.139 | 4.228 | +2.1% | 4.228 | +2.1% |
| Simulation 4 | flight time (s) | 76.647 | 78.355 | +2.2% | 78.335 | +2.2% |
| Simulation 5 | apogee (m) | 1159.623 | 1144.733 | -1.3% | 1144.733 | -1.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1159.623 | 1143.763 | -1.4% | 1143.763 | -1.4% |
| Simulation 5 | max velocity (m/s) | 242.545 | 242.957 | +0.2% | 242.957 | +0.2% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.545 | 242.751 | +0.1% | 242.751 | +0.1% |
| Simulation 5 | max Mach | 0.713 | 0.714 | +0.2% | 0.714 | +0.2% |
| Simulation 5 | time to apogee (s) | 13.462 | 13.312 | -1.1% | 13.312 | -1.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.940 | 4.267 | +8.3% | 4.267 | +8.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.291 | 4.286 | -0.1% | 4.286 | -0.1% |
| Simulation 5 | flight time (s) | 87.043 | 89.294 | +2.6% | 89.310 | +2.6% |
| Simulation 6 | apogee (m) | 227.408 | 226.286 | -0.5% | 226.286 | -0.5% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 227.408 | 225.584 | -0.8% | 225.584 | -0.8% |
| Simulation 6 | max velocity (m/s) | 58.536 | 58.503 | -0.1% | 58.503 | -0.1% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.536 | 58.415 | -0.2% | 58.415 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.172 | -0.0% | 0.172 | -0.0% |
| Simulation 6 | time to apogee (s) | 7.310 | 7.305 | -0.1% | 7.305 | -0.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.915 | +0.0% | 18.915 | +0.0% |
| Simulation 6 | stability off rail (cal) | 4.865 | 5.211 | +7.1% | 5.211 | +7.1% |
| Simulation 6 | ground-hit velocity (m/s) | 4.080 | 4.091 | +0.3% | 4.091 | +0.3% |
| Simulation 6 | flight time (s) | 45.225 | 47.306 | +4.6% | 47.306 | +4.6% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 592.768 | 581.764 | -1.9% | 582.152 | -1.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 592.768 | 581.391 | -1.9% | 581.777 | -1.9% |
| Simulation 1 | max velocity (m/s) | 135.383 | 135.397 | +0.0% | 135.404 | +0.0% |
| Simulation 1 | max velocity (m/s), BS without the credit | 135.383 | 135.329 | -0.0% | 135.336 | -0.0% |
| Simulation 1 | max Mach | 0.398 | 0.398 | +0.1% | 0.398 | +0.0% |
| Simulation 1 | time to apogee (s) | 10.321 | 10.184 | -1.3% | 10.190 | -1.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 52.942 | 53.298 | +0.7% | 53.298 | +0.7% |
| Simulation 1 | stability off rail (cal) | 3.923 | 4.798 | +22.3% | 4.384 | +11.7% |
| Simulation 1 | ground-hit velocity (m/s) | 4.193 | 4.639 | +10.6% | 4.639 | +10.6% |
| Simulation 1 | flight time (s) | 63.853 | 64.637 | +1.2% | 64.602 | +1.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 2.104 | 0.000 | -100.0% | 2.149 | +2.2% |
| Simulation 1 | landing distance from the pad (m) | 96.641 | 78.721 | -18.5% | 99.083 | +2.5% |
| Simulation 2 | apogee (m) | 697.095 | 684.304 | -1.8% | 686.429 | -1.5% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 697.095 | 682.321 | -2.1% | 684.440 | -1.8% |
| Simulation 2 | max velocity (m/s) | 140.826 | 140.959 | +0.1% | 140.967 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.826 | 140.691 | -0.1% | 140.698 | -0.1% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.2% | 0.415 | +0.1% |
| Simulation 2 | time to apogee (s) | 11.436 | 11.284 | -1.3% | 11.316 | -1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 3.362 | 4.655 | +38.4% | 3.933 | +17.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.167 | 4.631 | +11.1% | 4.631 | +11.1% |
| Simulation 2 | flight time (s) | 68.538 | 70.165 | +2.4% | 70.245 | +2.5% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 3.899 | 0.000 | -100.0% | 3.917 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 70.861 | 30.174 | -57.4% | 76.955 | +8.6% |
| Simulation 3 | apogee (m) | 2224.087 | 2183.785 | -1.8% | 2185.529 | -1.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.087 | 2180.097 | -2.0% | 2181.831 | -1.9% |
| Simulation 3 | max velocity (m/s) | 388.637 | 384.393 | -1.1% | 384.410 | -1.1% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.637 | 383.559 | -1.3% | 383.575 | -1.3% |
| Simulation 3 | max Mach | 1.147 | 1.135 | -1.1% | 1.134 | -1.1% |
| Simulation 3 | time to apogee (s) | 17.390 | 17.155 | -1.3% | 17.168 | -1.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 2.734 | 3.622 | +32.5% | 3.213 | +17.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.464 | 4.860 | +8.9% | 4.860 | +8.9% |
| Simulation 3 | flight time (s) | 129.399 | 130.183 | +0.6% | 130.263 | +0.7% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 2.095 | 0.000 | -100.0% | 2.121 | +1.2% |
| Simulation 3 | landing distance from the pad (m) | 175.333 | 120.232 | -31.4% | 178.446 | +1.8% |
| Simulation 4 | apogee (m) | 897.616 | 881.521 | -1.8% | 881.947 | -1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 897.616 | 880.866 | -1.9% | 881.292 | -1.8% |
| Simulation 4 | max velocity (m/s) | 190.848 | 190.881 | +0.0% | 190.884 | +0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.848 | 190.750 | -0.1% | 190.754 | -0.0% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.1% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.222 | 12.038 | -1.5% | 12.044 | -1.5% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 3.745 | 4.537 | +21.1% | 4.184 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 4.297 | 4.677 | +8.8% | 4.677 | +8.8% |
| Simulation 4 | flight time (s) | 76.455 | 78.329 | +2.5% | 78.373 | +2.5% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 1.772 | 0.000 | -100.0% | 1.814 | +2.3% |
| Simulation 4 | landing distance from the pad (m) | 116.064 | 98.400 | -15.2% | 121.227 | +4.4% |
| Simulation 5 | apogee (m) | 1158.711 | 1144.001 | -1.3% | 1144.490 | -1.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1158.711 | 1143.031 | -1.4% | 1143.520 | -1.3% |
| Simulation 5 | max velocity (m/s) | 242.770 | 242.935 | +0.1% | 242.940 | +0.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.770 | 242.729 | -0.0% | 242.734 | -0.0% |
| Simulation 5 | max Mach | 0.714 | 0.714 | +0.1% | 0.714 | +0.1% |
| Simulation 5 | time to apogee (s) | 13.479 | 13.306 | -1.3% | 13.311 | -1.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.521 | 4.267 | +21.2% | 3.946 | +12.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.331 | 4.730 | +9.2% | 4.730 | +9.2% |
| Simulation 5 | flight time (s) | 86.931 | 89.336 | +2.8% | 89.327 | +2.8% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 1.602 | 0.000 | -100.0% | 1.645 | +2.7% |
| Simulation 5 | landing distance from the pad (m) | 135.351 | 114.363 | -15.5% | 141.022 | +4.2% |
| Simulation 6 | apogee (m) | 226.361 | 223.509 | -1.3% | 225.432 | -0.4% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 226.361 | 222.814 | -1.6% | 224.731 | -0.7% |
| Simulation 6 | max velocity (m/s) | 58.447 | 58.443 | -0.0% | 58.430 | -0.0% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.447 | 58.354 | -0.2% | 58.342 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.173 | +0.2% | 0.172 | -0.0% |
| Simulation 6 | time to apogee (s) | 7.326 | 7.258 | -0.9% | 7.304 | -0.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.914 | +0.0% | 18.914 | +0.0% |
| Simulation 6 | stability off rail (cal) | 3.482 | 5.211 | +49.7% | 4.154 | +19.3% |
| Simulation 6 | ground-hit velocity (m/s) | 3.955 | 4.554 | +15.1% | 4.554 | +15.1% |
| Simulation 6 | flight time (s) | 44.905 | 47.293 | +5.3% | 47.355 | +5.5% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 5.947 | 0.000 | -100.0% | 6.036 | +1.5% |
| Simulation 6 | landing distance from the pad (m) | 44.021 | 18.965 | -56.9% | 50.776 | +15.3% |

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
| 0.10 | 0.6664 | 0.6708 | +0.130 | 26.015 | 33.868 | +30.2% | 1.2567 | 1.4121 | +12.4% | 0.656/0.521/0.080 | 1.289/0.082/0.041 |
| 0.30 | 0.6669 | 0.6712 | +0.126 | 26.296 | 34.123 | +29.8% | 1.2810 | 1.4208 | +10.9% | 0.651/0.544/0.086 | 1.290/0.089/0.041 |
| 0.50 | 0.6680 | 0.6717 | +0.109 | 26.898 | 34.698 | +29.0% | 1.3294 | 1.4368 | +8.1% | 0.640/0.589/0.100 | 1.292/0.104/0.042 |
| 0.80 | 0.5339 | 0.6727 | +4.077 | 28.652 | 36.509 | +27.4% | 1.4491 | 1.4780 | +2.0% | 0.614/0.701/0.133 | 1.298/0.138/0.042 |
| 0.90 | 0.4644 | 0.6740 | +6.157 | 29.590 | 37.342 | +26.2% | 1.5020 | 1.5013 | -0.0% | 0.603/0.751/0.148 | 1.300/0.158/0.043 |
| 1.00 | 0.3816 | 0.6777 | +8.701 | 30.753 | 40.191 | +30.7% | 1.5421 | 1.7084 | +10.8% | 0.571/0.807/0.164 | 1.364/0.209/0.136 |
| 1.20 | -0.0491 | 0.6984 | +21.961 | 32.730 | 46.381 | +41.7% | 1.4954 | 1.7928 | +19.9% | 0.521/0.837/0.137 | 1.445/0.202/0.146 |
| 1.50 | -0.6342 | 0.6956 | +39.069 | 28.840 | 39.825 | +38.1% | 1.3481 | 1.6412 | +21.7% | 0.467/0.771/0.109 | 1.351/0.169/0.121 |
| 2.00 | 0.6909 | 0.6788 | -0.357 | 19.075 | 32.085 | +68.2% | 1.2152 | 1.4298 | +17.7% | 0.382/0.751/0.082 | 1.198/0.138/0.094 |
| 3.00 | 0.6013 | 0.6511 | +1.464 | 12.182 | 24.026 | +97.2% | 1.0296 | 1.1556 | +12.2% | 0.251/0.724/0.055 | 0.991/0.107/0.058 |

## Static aerodynamics, α = 2° (configuration [C6-7; 217A3-4,B6-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.6577 | 0.6653 | +0.223 | 27.228 | 34.825 | +27.9% | 1.2711 | 1.4283 | +12.4% | 0.656/0.521/0.080 | 1.303/0.083/0.042 |
| 0.30 | 0.6583 | 0.6657 | +0.218 | 27.509 | 35.079 | +27.5% | 1.2957 | 1.4371 | +10.9% | 0.651/0.544/0.086 | 1.305/0.090/0.042 |
| 0.50 | 0.6595 | 0.6660 | +0.191 | 28.111 | 35.698 | +27.0% | 1.3447 | 1.4533 | +8.1% | 0.640/0.589/0.100 | 1.307/0.105/0.042 |
| 0.80 | 0.5314 | 0.6672 | +3.989 | 29.865 | 37.532 | +25.7% | 1.4657 | 1.4949 | +2.0% | 0.614/0.701/0.133 | 1.312/0.140/0.043 |
| 0.90 | 0.4647 | 0.6685 | +5.988 | 30.804 | 38.366 | +24.6% | 1.5193 | 1.5186 | -0.0% | 0.603/0.751/0.148 | 1.315/0.160/0.043 |
| 1.00 | 0.3847 | 0.6726 | +8.458 | 31.977 | 41.216 | +28.9% | 1.5598 | 1.7280 | +10.8% | 0.571/0.807/0.164 | 1.380/0.211/0.137 |
| 1.20 | -0.0359 | 0.6928 | +21.409 | 34.165 | 47.542 | +39.2% | 1.5126 | 1.8134 | +19.9% | 0.521/0.837/0.137 | 1.462/0.205/0.147 |
| 1.50 | -0.5909 | 0.6885 | +37.589 | 30.764 | 41.175 | +33.8% | 1.3635 | 1.6600 | +21.7% | 0.467/0.771/0.109 | 1.366/0.171/0.123 |
| 2.00 | 0.6796 | 0.6707 | -0.262 | 20.703 | 33.414 | +61.4% | 1.2291 | 1.4462 | +17.7% | 0.382/0.751/0.082 | 1.211/0.140/0.095 |
| 3.00 | 0.5928 | 0.6418 | +1.441 | 13.757 | 25.375 | +84.4% | 1.0415 | 1.1689 | +12.2% | 0.251/0.724/0.055 | 1.002/0.108/0.059 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4772 \| 0.4801 | 0.0950 \| 0.0894 | 0.0858 \| 0.0412 | 0.3163 \| 0.7873 | 0.0010 \| 0.0226 | 0.9753 \| 1.4208 |
| 0.90 | 0.4425 \| 0.4453 | 0.1594 \| 0.1582 | 0.1468 \| 0.0428 | 0.3795 \| 0.8234 | 0.0019 \| 0.0316 | 1.1301 \| 1.5013 |
| 1.00 | 0.4190 \| 0.4216 | 0.1764 \| 0.2086 | 0.1629 \| 0.1358 | 0.3936 \| 0.9080 | 0.0021 \| 0.0344 | 1.1539 \| 1.7084 |
| 1.20 | 0.3824 \| 0.3848 | 0.1974 \| 0.2022 | 0.1358 \| 0.1455 | 0.3855 \| 1.0201 | 0.0025 \| 0.0402 | 1.1036 \| 1.7928 |
| 2.00 | 0.2799 \| 0.2817 | 0.0922 \| 0.1384 | 0.0815 \| 0.0938 | 0.3626 \| 0.8851 | 0.0042 \| 0.0309 | 0.8204 \| 1.4298 |
| 3.00 | 0.1838 \| 0.1849 | 0.0641 \| 0.1068 | 0.0543 \| 0.0582 | 0.3365 \| 0.7767 | 0.0069 \| 0.0290 | 0.6456 \| 1.1556 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 225.654 | 342.442 | +51.8% | 342.442 | +51.8% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 225.654 | 338.297 | +49.9% | 338.297 | +49.9% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 90.055 | 91.638 | +1.8% | 91.638 | +1.8% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 90.055 | 90.197 | +0.2% | 90.197 | +0.2% |
| Powered Pods with Recovery Devices | max Mach | 0.265 | 0.270 | +1.8% | 0.270 | +1.8% |
| Powered Pods with Recovery Devices | time to apogee (s) | 4.542 | 8.085 | +78.0% | 8.085 | +78.0% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 2.868 | 2.967 | +3.4% | 2.967 | +3.4% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.580 | 4.573 | -0.2% | 4.573 | -0.2% |
| Powered Pods with Recovery Devices | flight time (s) | 43.125 | 80.111 | +85.8% | 80.111 | +85.8% |
| Unpowered Pods | apogee (m) | 94.680 | 281.455 | +197.3% | 281.455 | +197.3% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 94.680 | 278.393 | +194.0% | 278.393 | +194.0% |
| Unpowered Pods | max velocity (m/s) | 71.217 | 83.302 | +17.0% | 83.302 | +17.0% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 71.217 | 82.221 | +15.5% | 82.221 | +15.5% |
| Unpowered Pods | max Mach | 0.209 | 0.245 | +17.1% | 0.245 | +17.1% |
| Unpowered Pods | time to apogee (s) | 2.509 | 7.740 | +208.5% | 7.740 | +208.5% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.198 | -1.6% | 15.198 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 3.805 | 3.889 | +2.2% | 3.889 | +2.2% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.486 | 4.573 | +1.9% | 4.573 | +1.9% |
| Unpowered Pods | flight time (s) | 17.528 | 65.999 | +276.5% | 65.999 | +276.5% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 130.994 | 212.540 | +62.3% | 212.540 | +62.3% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 130.994 | 210.612 | +60.8% | 210.612 | +60.8% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.423 | 72.035 | +42.9% | 72.035 | +42.9% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.423 | 71.344 | +41.5% | 71.344 | +41.5% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +42.9% | 0.212 | +42.9% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.417 | 6.571 | +21.3% | 6.571 | +21.3% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.627 | +21.0% | 21.627 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.883 | 2.440 | -50.0% | 2.440 | -50.0% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.573 | -13.4% | 4.573 | -13.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.744 | 52.745 | +77.3% | 52.745 | +77.3% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.636 | 116.213 | +0.5% | 116.213 | +0.5% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.636 | 116.120 | +0.4% | 116.120 | +0.4% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.688 | 51.022 | -3.2% | 51.022 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.688 | 50.996 | -3.2% | 50.996 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.1% | 0.150 | -3.1% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.697 | 4.767 | +1.5% | 4.767 | +1.5% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.466 | -1.9% | 30.466 | -1.9% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 4.226 | 4.225 | -0.0% | 4.225 | -0.0% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.479 | 35.903 | +701.5% | 35.903 | +701.5% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.161 | 10.165 | -66.3% | 10.165 | -66.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 255.283 | 263.940 | +3.4% | 338.329 | +32.5% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 255.283 | 260.549 | +2.1% | 334.224 | +30.9% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.346 | 92.391 | +0.0% | 91.467 | -1.0% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.346 | 90.903 | -1.6% | 90.024 | -2.5% |
| Powered Pods with Recovery Devices | max Mach | 0.273 | 0.275 | +1.1% | 0.270 | -0.9% |
| Powered Pods with Recovery Devices | time to apogee (s) | 4.450 | 7.129 | +60.2% | 8.089 | +81.8% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 1.190 | 2.967 | +149.4% | 1.490 | +25.2% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.489 | 4.991 | +11.2% | 4.991 | +11.2% |
| Powered Pods with Recovery Devices | flight time (s) | 56.351 | 59.106 | +4.9% | 79.952 | +41.9% |
| Powered Pods with Recovery Devices | peak AoA in the 2 s after rail exit (deg) | 20.576 | 0.000 | -100.0% | 21.713 | +5.5% |
| Powered Pods with Recovery Devices | landing distance from the pad (m) | 77.698 | 182.050 | +134.3% | 86.691 | +11.6% |
| Unpowered Pods | apogee (m) | 289.451 | 272.872 | -5.7% | 277.967 | -4.0% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 289.451 | 269.874 | -6.8% | 274.932 | -5.0% |
| Unpowered Pods | max velocity (m/s) | 84.350 | 83.156 | -1.4% | 83.135 | -1.4% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 84.350 | 82.068 | -2.7% | 82.051 | -2.7% |
| Unpowered Pods | max Mach | 0.249 | 0.246 | -1.2% | 0.245 | -1.4% |
| Unpowered Pods | time to apogee (s) | 7.925 | 7.611 | -4.0% | 7.745 | -2.3% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.195 | -1.6% | 15.195 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 2.999 | 3.889 | +29.6% | 3.327 | +10.9% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.534 | 4.991 | +10.1% | 4.991 | +10.1% |
| Unpowered Pods | flight time (s) | 69.881 | 63.660 | -8.9% | 66.138 | -5.4% |
| Unpowered Pods | peak AoA in the 2 s after rail exit (deg) | 7.382 | 0.000 | -100.0% | 7.498 | +1.6% |
| Unpowered Pods | landing distance from the pad (m) | 83.821 | 25.508 | -69.6% | 67.263 | -19.8% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 129.615 | 210.383 | +62.3% | 211.520 | +63.2% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 129.615 | 208.465 | +60.8% | 209.595 | +61.7% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.093 | 71.921 | +43.6% | 71.920 | +43.6% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.093 | 71.228 | +42.2% | 71.228 | +42.2% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +43.4% | 0.212 | +43.3% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.431 | 6.531 | +20.2% | 6.576 | +21.1% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.625 | +21.0% | 21.625 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.164 | 2.440 | -41.4% | 1.880 | -54.9% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.991 | -5.4% | 4.991 | -5.4% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.797 | 52.510 | +76.2% | 52.712 | +76.9% |
| Sustainer Only [Turn Off Booster] | peak AoA in the 2 s after rail exit (deg) | 6.346 | 0.000 | -100.0% | 5.284 | -16.7% |
| Sustainer Only [Turn Off Booster] | landing distance from the pad (m) | 29.896 | 62.012 | +107.4% | 75.539 | +152.7% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.270 | 115.825 | +0.5% | 115.905 | +0.6% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.270 | 115.732 | +0.4% | 115.811 | +0.5% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.581 | 50.968 | -3.1% | 50.946 | -3.1% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.581 | 50.941 | -3.1% | 50.920 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.0% | 0.150 | -3.1% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.658 | 4.757 | +2.1% | 4.768 | +2.4% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.463 | -1.9% | 30.463 | -1.9% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 3.780 | 4.225 | +11.8% | 3.928 | +3.9% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.528 | 35.865 | +692.1% | 35.645 | +687.3% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.107 | 10.147 | -66.3% | 10.607 | -64.8% |
| BoosterOnly [Turn off Sustainer] | peak AoA in the 2 s after rail exit (deg) | 3.664 | 0.000 | -100.0% | 3.756 | +2.5% |
| BoosterOnly [Turn off Sustainer] | landing distance from the pad (m) | 47.561 | 4.275 | -91.0% | 9.771 | -79.5% |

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
| 0.10 | 0.3421 | 0.3310 | -0.331 | 22.835 | 27.807 | +21.8% | 0.7965 | 0.8512 | +6.9% | 0.430/0.245/0.121 | 0.733/0.040/0.078 |
| 0.30 | 0.3424 | 0.3311 | -0.335 | 23.070 | 28.013 | +21.4% | 0.8183 | 0.8523 | +4.1% | 0.427/0.260/0.132 | 0.730/0.044/0.078 |
| 0.50 | 0.3430 | 0.3312 | -0.351 | 23.572 | 28.482 | +20.8% | 0.8652 | 0.8555 | -1.1% | 0.420/0.293/0.152 | 0.726/0.051/0.079 |
| 0.80 | 0.3478 | 0.3332 | -0.436 | 25.022 | 29.961 | +19.7% | 1.0045 | 0.8640 | -14.0% | 0.403/0.398/0.203 | 0.716/0.068/0.080 |
| 0.90 | 0.3504 | 0.3343 | -0.477 | 25.789 | 30.606 | +18.7% | 1.1024 | 0.8884 | -19.4% | 0.396/0.481/0.225 | 0.712/0.096/0.081 |
| 1.00 | 0.3529 | 0.3588 | +0.175 | 26.637 | 33.800 | +26.9% | 1.1109 | 1.1387 | +2.5% | 0.375/0.486/0.250 | 0.736/0.192/0.210 |
| 1.20 | 0.3558 | 0.3509 | -0.148 | 26.533 | 19.734 | -25.6% | 1.0861 | 1.1910 | +9.7% | 0.342/0.536/0.208 | 0.759/0.207/0.225 |
| 1.50 | 0.3502 | 0.3410 | -0.273 | 20.028 | 19.009 | -5.1% | 0.9510 | 1.0687 | +12.4% | 0.306/0.478/0.167 | 0.696/0.185/0.187 |
| 2.00 | 0.3360 | 0.3486 | +0.375 | 13.637 | 20.014 | +46.8% | 0.8443 | 0.9149 | +8.4% | 0.250/0.469/0.125 | 0.602/0.168/0.145 |
| 3.00 | 0.3123 | 0.3466 | +1.018 | 9.126 | 18.443 | +102.1% | 0.7028 | 0.7139 | +1.6% | 0.164/0.455/0.083 | 0.475/0.149/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3398 | 0.3298 | -0.298 | 23.487 | 28.275 | +20.4% | 0.8056 | 0.8610 | +6.9% | 0.430/0.245/0.121 | 0.741/0.041/0.079 |
| 0.30 | 0.3401 | 0.3299 | -0.303 | 23.722 | 28.481 | +20.1% | 0.8277 | 0.8620 | +4.1% | 0.427/0.260/0.132 | 0.739/0.044/0.079 |
| 0.50 | 0.3407 | 0.3299 | -0.321 | 24.224 | 28.970 | +19.6% | 0.8752 | 0.8653 | -1.1% | 0.420/0.293/0.152 | 0.734/0.051/0.080 |
| 0.80 | 0.3456 | 0.3319 | -0.406 | 25.674 | 30.462 | +18.6% | 1.0161 | 0.8739 | -14.0% | 0.403/0.398/0.203 | 0.724/0.069/0.081 |
| 0.90 | 0.3481 | 0.3331 | -0.447 | 26.441 | 31.107 | +17.6% | 1.1150 | 0.8986 | -19.4% | 0.396/0.481/0.225 | 0.720/0.097/0.082 |
| 1.00 | 0.3507 | 0.3574 | +0.198 | 27.296 | 34.301 | +25.7% | 1.1236 | 1.1517 | +2.5% | 0.375/0.486/0.250 | 0.745/0.194/0.212 |
| 1.20 | 0.3537 | 0.3482 | -0.164 | 27.330 | 20.334 | -25.6% | 1.0986 | 1.2047 | +9.7% | 0.342/0.536/0.208 | 0.768/0.209/0.228 |
| 1.50 | 0.3481 | 0.3381 | -0.297 | 21.145 | 19.729 | -6.7% | 0.9619 | 1.0810 | +12.4% | 0.306/0.478/0.167 | 0.704/0.188/0.190 |
| 2.00 | 0.3335 | 0.3456 | +0.359 | 14.561 | 20.730 | +42.4% | 0.8540 | 0.9254 | +8.4% | 0.250/0.469/0.125 | 0.608/0.170/0.147 |
| 3.00 | 0.3107 | 0.3434 | +0.972 | 10.015 | 19.175 | +91.5% | 0.7108 | 0.7221 | +1.6% | 0.164/0.455/0.083 | 0.480/0.151/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.2744 \| 0.2955 | 0.0236 \| 0.0439 | 0.1317 \| 0.0782 | 0.2433 \| 0.4225 | 0.0107 \| 0.0121 | 0.6836 \| 0.8523 |
| 0.90 | 0.2545 \| 0.2740 | 0.0392 \| 0.0956 | 0.2253 \| 0.0812 | 0.3496 \| 0.4246 | 0.0110 \| 0.0130 | 0.8796 \| 0.8884 |
| 1.00 | 0.2409 \| 0.2594 | 0.0433 \| 0.1922 | 0.2500 \| 0.2100 | 0.3483 \| 0.4638 | 0.0112 \| 0.0133 | 0.8937 \| 1.1387 |
| 1.20 | 0.2199 \| 0.2368 | 0.0792 \| 0.2066 | 0.2083 \| 0.2250 | 0.3469 \| 0.5091 | 0.0154 \| 0.0136 | 0.8697 \| 1.1910 |
| 2.00 | 0.1610 \| 0.1733 | 0.0213 \| 0.1684 | 0.1250 \| 0.1450 | 0.3376 \| 0.4141 | 0.0081 \| 0.0141 | 0.6530 \| 0.9149 |
| 3.00 | 0.1057 \| 0.1138 | 0.0142 \| 0.1491 | 0.0833 \| 0.0900 | 0.3197 \| 0.3467 | 0.0064 \| 0.0143 | 0.5293 \| 0.7139 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 32.217 | 32.314 | +0.3% | 32.314 | +0.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 32.217 | 32.255 | +0.1% | 32.255 | +0.1% |
| Simulation 1 | max velocity (m/s) | 24.886 | 25.116 | +0.9% | 25.116 | +0.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.886 | 25.085 | +0.8% | 25.085 | +0.8% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.0% | 0.074 | +1.0% |
| Simulation 1 | time to apogee (s) | 2.814 | 2.793 | -0.7% | 2.793 | -0.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.209 | +0.9% | 15.209 | +0.9% |
| Simulation 1 | stability off rail (cal) | 2.884 | 2.581 | -10.5% | 2.581 | -10.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.287 | 4.291 | +0.1% | 4.291 | +0.1% |
| Simulation 1 | flight time (s) | 10.252 | 10.037 | -2.1% | 10.037 | -2.1% |
| Simulation 2 | apogee (m) | 90.589 | 89.668 | -1.0% | 89.668 | -1.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 90.589 | 89.226 | -1.5% | 89.226 | -1.5% |
| Simulation 2 | max velocity (m/s) | 45.701 | 46.113 | +0.9% | 46.113 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.701 | 45.921 | +0.5% | 45.921 | +0.5% |
| Simulation 2 | max Mach | 0.134 | 0.136 | +0.9% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.329 | 4.285 | -1.0% | 4.285 | -1.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.097 | +0.5% | 17.097 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.570 | 2.263 | -11.9% | 2.263 | -11.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.361 | 4.371 | +0.2% | 4.371 | +0.2% |
| Simulation 2 | flight time (s) | 24.981 | 24.631 | -1.4% | 24.631 | -1.4% |
| Simulation 3 | apogee (m) | 199.750 | 197.252 | -1.3% | 197.252 | -1.3% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 199.750 | 195.279 | -2.2% | 195.279 | -2.2% |
| Simulation 3 | max velocity (m/s) | 72.072 | 72.649 | +0.8% | 72.649 | +0.8% |
| Simulation 3 | max velocity (m/s), BS without the credit | 72.072 | 71.800 | -0.4% | 71.800 | -0.4% |
| Simulation 3 | max Mach | 0.212 | 0.214 | +0.8% | 0.214 | +0.8% |
| Simulation 3 | time to apogee (s) | 6.212 | 6.120 | -1.5% | 6.120 | -1.5% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.543 | +0.7% | 17.543 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.286 | 1.977 | -13.5% | 1.977 | -13.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.352 | 4.361 | +0.2% | 4.361 | +0.2% |
| Simulation 3 | flight time (s) | 51.414 | 50.883 | -1.0% | 50.883 | -1.0% |
| Simulation 4 | apogee (m) | 207.522 | 202.698 | -2.3% | 202.698 | -2.3% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 207.522 | 201.436 | -2.9% | 201.436 | -2.9% |
| Simulation 4 | max velocity (m/s) | 102.743 | 103.459 | +0.7% | 103.459 | +0.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.743 | 102.839 | +0.1% | 102.839 | +0.1% |
| Simulation 4 | max Mach | 0.302 | 0.304 | +0.7% | 0.304 | +0.7% |
| Simulation 4 | time to apogee (s) | 5.723 | 5.622 | -1.8% | 5.622 | -1.8% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.058 | +0.8% | 17.058 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.276 | 1.961 | -13.8% | 1.961 | -13.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.408 | 4.392 | -0.4% | 4.392 | -0.4% |
| Simulation 4 | flight time (s) | 51.909 | 50.524 | -2.7% | 50.524 | -2.7% |
| Simulation 5 | apogee (m) | 245.745 | 240.210 | -2.3% | 240.210 | -2.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 245.745 | 238.593 | -2.9% | 238.594 | -2.9% |
| Simulation 5 | max velocity (m/s) | 126.994 | 128.074 | +0.9% | 128.074 | +0.9% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.994 | 127.187 | +0.2% | 127.187 | +0.2% |
| Simulation 5 | max Mach | 0.373 | 0.377 | +0.9% | 0.377 | +0.9% |
| Simulation 5 | time to apogee (s) | 5.976 | 5.833 | -2.4% | 5.833 | -2.4% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.632 | +0.9% | 19.632 | +0.9% |
| Simulation 5 | stability off rail (cal) | 2.177 | 1.865 | -14.4% | 1.865 | -14.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.399 | 4.389 | -0.2% | 4.389 | -0.2% |
| Simulation 5 | flight time (s) | 60.940 | 59.680 | -2.1% | 59.680 | -2.1% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 31.793 | 31.916 | +0.4% | 32.009 | +0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 31.793 | 31.858 | +0.2% | 31.949 | +0.5% |
| Simulation 1 | max velocity (m/s) | 24.704 | 25.028 | +1.3% | 24.963 | +1.1% |
| Simulation 1 | max velocity (m/s), BS without the credit | 24.704 | 24.996 | +1.2% | 24.931 | +0.9% |
| Simulation 1 | max Mach | 0.073 | 0.074 | +1.5% | 0.074 | +1.1% |
| Simulation 1 | time to apogee (s) | 2.804 | 2.774 | -1.1% | 2.797 | -0.3% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.080 | 15.205 | +0.8% | 15.205 | +0.8% |
| Simulation 1 | stability off rail (cal) | 2.627 | 2.581 | -1.7% | 2.443 | -7.0% |
| Simulation 1 | ground-hit velocity (m/s) | 4.293 | 4.838 | +12.7% | 4.838 | +12.7% |
| Simulation 1 | flight time (s) | 10.242 | 9.950 | -2.8% | 10.154 | -0.9% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 8.299 | 0.000 | -100.0% | 8.363 | +0.8% |
| Simulation 1 | landing distance from the pad (m) | 12.422 | 8.580 | -30.9% | 11.948 | -3.8% |
| Simulation 2 | apogee (m) | 89.595 | 88.286 | -1.5% | 88.892 | -0.8% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 89.595 | 87.848 | -1.9% | 88.451 | -1.3% |
| Simulation 2 | max velocity (m/s) | 45.562 | 45.983 | +0.9% | 45.951 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.562 | 45.789 | +0.5% | 45.758 | +0.4% |
| Simulation 2 | max Mach | 0.135 | 0.136 | +1.1% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.321 | 4.246 | -1.7% | 4.292 | -0.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.095 | +0.5% | 17.095 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.340 | 2.263 | -3.3% | 2.138 | -8.6% |
| Simulation 2 | ground-hit velocity (m/s) | 4.360 | 4.909 | +12.6% | 4.909 | +12.6% |
| Simulation 2 | flight time (s) | 24.870 | 24.348 | -2.1% | 24.617 | -1.0% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.362 | 0.000 | -100.0% | 7.449 | +1.2% |
| Simulation 2 | landing distance from the pad (m) | 35.134 | 27.335 | -22.2% | 34.805 | -0.9% |
| Simulation 3 | apogee (m) | 197.086 | 193.327 | -1.9% | 195.004 | -1.1% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 197.086 | 191.377 | -2.9% | 193.045 | -2.1% |
| Simulation 3 | max velocity (m/s) | 71.870 | 72.452 | +0.8% | 72.449 | +0.8% |
| Simulation 3 | max velocity (m/s), BS without the credit | 71.870 | 71.599 | -0.4% | 71.598 | -0.4% |
| Simulation 3 | max Mach | 0.212 | 0.214 | +0.9% | 0.214 | +0.8% |
| Simulation 3 | time to apogee (s) | 6.209 | 6.048 | -2.6% | 6.122 | -1.4% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.540 | +0.7% | 17.540 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.060 | 1.977 | -4.0% | 1.856 | -9.9% |
| Simulation 3 | ground-hit velocity (m/s) | 4.365 | 4.900 | +12.3% | 4.900 | +12.3% |
| Simulation 3 | flight time (s) | 50.907 | 49.951 | -1.9% | 50.487 | -0.8% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 7.265 | 0.000 | -100.0% | 7.262 | -0.0% |
| Simulation 3 | landing distance from the pad (m) | 70.138 | 57.150 | -18.5% | 71.451 | +1.9% |
| Simulation 4 | apogee (m) | 206.085 | 199.585 | -3.2% | 201.416 | -2.3% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 206.085 | 198.335 | -3.8% | 200.158 | -2.9% |
| Simulation 4 | max velocity (m/s) | 102.600 | 103.294 | +0.7% | 103.302 | +0.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.600 | 102.672 | +0.1% | 102.680 | +0.1% |
| Simulation 4 | max Mach | 0.302 | 0.305 | +0.8% | 0.304 | +0.7% |
| Simulation 4 | time to apogee (s) | 5.722 | 5.568 | -2.7% | 5.630 | -1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.056 | +0.8% | 17.056 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.054 | 1.961 | -4.5% | 1.836 | -10.6% |
| Simulation 4 | ground-hit velocity (m/s) | 4.513 | 4.928 | +9.2% | 4.928 | +9.2% |
| Simulation 4 | flight time (s) | 51.700 | 49.697 | -3.9% | 50.475 | -2.4% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 7.147 | 0.000 | -100.0% | 7.466 | +4.5% |
| Simulation 4 | landing distance from the pad (m) | 81.466 | 60.463 | -25.8% | 80.679 | -1.0% |
| Simulation 5 | apogee (m) | 244.466 | 237.574 | -2.8% | 239.098 | -2.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 244.466 | 235.969 | -3.5% | 237.487 | -2.9% |
| Simulation 5 | max velocity (m/s) | 126.936 | 127.921 | +0.8% | 127.934 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.936 | 127.032 | +0.1% | 127.045 | +0.1% |
| Simulation 5 | max Mach | 0.374 | 0.377 | +0.9% | 0.377 | +0.8% |
| Simulation 5 | time to apogee (s) | 5.974 | 5.792 | -3.0% | 5.840 | -2.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.631 | +0.9% | 19.631 | +0.9% |
| Simulation 5 | stability off rail (cal) | 1.975 | 1.865 | -5.6% | 1.755 | -11.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.455 | 4.925 | +10.6% | 4.925 | +10.6% |
| Simulation 5 | flight time (s) | 60.820 | 59.033 | -2.9% | 59.662 | -1.9% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.450 | 0.000 | -100.0% | 6.496 | +0.7% |
| Simulation 5 | landing distance from the pad (m) | 102.550 | 84.157 | -17.9% | 102.277 | -0.3% |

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
| 0.10 | 0.3228 | 0.3283 | +0.222 | 11.886 | 14.963 | +25.9% | 0.6137 | 0.6337 | +3.3% | 0.418/0.074/0.121 | 0.550/0.013/0.071 |
| 0.30 | 0.3231 | 0.3285 | +0.213 | 11.970 | 15.026 | +25.5% | 0.6302 | 0.6341 | +0.6% | 0.415/0.084/0.132 | 0.550/0.013/0.071 |
| 0.50 | 0.3239 | 0.3284 | +0.179 | 12.147 | 15.183 | +25.0% | 0.6681 | 0.6377 | -4.6% | 0.408/0.108/0.152 | 0.553/0.013/0.072 |
| 0.80 | 0.3276 | 0.3273 | -0.012 | 12.636 | 15.744 | +24.6% | 0.8091 | 0.6547 | -19.1% | 0.392/0.214/0.203 | 0.569/0.013/0.073 |
| 0.90 | 0.3295 | 0.3277 | -0.072 | 12.880 | 15.945 | +23.8% | 0.9535 | 0.6780 | -28.9% | 0.385/0.344/0.225 | 0.581/0.023/0.074 |
| 1.00 | 0.3316 | 0.3248 | -0.271 | 13.186 | 16.616 | +26.0% | 1.0068 | 0.8891 | -11.7% | 0.364/0.393/0.250 | 0.607/0.072/0.210 |
| 1.20 | 0.3357 | 0.3371 | +0.059 | 13.875 | 19.513 | +40.6% | 0.9823 | 1.0195 | +3.8% | 0.332/0.442/0.208 | 0.709/0.086/0.225 |
| 1.50 | 0.3335 | 0.3316 | -0.076 | 12.781 | 17.759 | +38.9% | 0.8490 | 0.8963 | +5.6% | 0.298/0.384/0.167 | 0.638/0.071/0.188 |
| 2.00 | 0.3136 | 0.3186 | +0.202 | 8.959 | 14.491 | +61.7% | 0.7412 | 0.7877 | +6.3% | 0.243/0.373/0.125 | 0.582/0.060/0.145 |
| 3.00 | 0.2839 | 0.2968 | +0.520 | 6.262 | 11.219 | +79.2% | 0.6067 | 0.6286 | +3.6% | 0.160/0.364/0.083 | 0.488/0.050/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3174 | 0.3249 | +0.299 | 12.570 | 15.473 | +23.1% | 0.6208 | 0.6410 | +3.3% | 0.418/0.074/0.121 | 0.556/0.013/0.072 |
| 0.30 | 0.3178 | 0.3250 | +0.290 | 12.654 | 15.536 | +22.8% | 0.6375 | 0.6414 | +0.6% | 0.415/0.084/0.132 | 0.557/0.013/0.072 |
| 0.50 | 0.3186 | 0.3250 | +0.256 | 12.831 | 15.693 | +22.3% | 0.6758 | 0.6450 | -4.6% | 0.408/0.108/0.152 | 0.560/0.013/0.073 |
| 0.80 | 0.3223 | 0.3239 | +0.064 | 13.320 | 16.284 | +22.3% | 0.8183 | 0.6622 | -19.1% | 0.392/0.214/0.203 | 0.575/0.013/0.074 |
| 0.90 | 0.3242 | 0.3243 | +0.004 | 13.564 | 16.488 | +21.6% | 0.9645 | 0.6857 | -28.9% | 0.385/0.344/0.225 | 0.588/0.023/0.075 |
| 1.00 | 0.3263 | 0.3216 | -0.187 | 13.875 | 17.161 | +23.7% | 1.0184 | 0.8993 | -11.7% | 0.364/0.393/0.250 | 0.614/0.073/0.212 |
| 1.20 | 0.3307 | 0.3335 | +0.113 | 14.646 | 20.153 | +37.6% | 0.9936 | 1.0312 | +3.8% | 0.332/0.442/0.208 | 0.717/0.087/0.228 |
| 1.50 | 0.3290 | 0.3274 | -0.067 | 13.743 | 18.516 | +34.7% | 0.8587 | 0.9066 | +5.6% | 0.298/0.384/0.167 | 0.645/0.072/0.190 |
| 2.00 | 0.3085 | 0.3141 | +0.224 | 9.805 | 15.239 | +55.4% | 0.7497 | 0.7967 | +6.3% | 0.243/0.373/0.125 | 0.589/0.061/0.147 |
| 3.00 | 0.2801 | 0.2924 | +0.493 | 7.087 | 11.974 | +69.0% | 0.6136 | 0.6358 | +3.6% | 0.160/0.364/0.083 | 0.494/0.051/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3065 \| 0.3151 | 0.0123 \| 0.0126 | 0.1317 \| 0.0713 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5363 \| 0.6341 |
| 0.90 | 0.2843 \| 0.2922 | 0.0433 \| 0.0227 | 0.2253 \| 0.0740 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.7167 \| 0.6780 |
| 1.00 | 0.2691 \| 0.2767 | 0.1240 \| 0.0720 | 0.2500 \| 0.2100 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.7960 \| 0.8891 |
| 1.20 | 0.2457 \| 0.2525 | 0.1524 \| 0.0859 | 0.2083 \| 0.2250 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.7683 \| 1.0195 |
| 2.00 | 0.1798 \| 0.1849 | 0.0681 \| 0.0604 | 0.1250 \| 0.1450 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.5276 \| 0.7877 |
| 3.00 | 0.1181 \| 0.1214 | 0.0542 \| 0.0502 | 0.0833 \| 0.0900 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.4036 \| 0.6286 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 55.273 | 55.441 | +0.3% | 55.441 | +0.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 55.273 | 55.304 | +0.1% | 55.304 | +0.1% |
| Simulation 1 | max velocity (m/s) | 30.819 | 31.071 | +0.8% | 31.071 | +0.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.819 | 31.019 | +0.6% | 31.019 | +0.6% |
| Simulation 1 | max Mach | 0.091 | 0.091 | +0.8% | 0.091 | +0.8% |
| Simulation 1 | time to apogee (s) | 3.569 | 3.590 | +0.6% | 3.590 | +0.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.747 | +0.4% | 15.747 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.769 | 2.996 | +8.2% | 2.996 | +8.2% |
| Simulation 1 | ground-hit velocity (m/s) | 4.056 | 4.045 | -0.3% | 4.045 | -0.3% |
| Simulation 1 | flight time (s) | 17.426 | 16.810 | -3.5% | 16.810 | -3.5% |
| Simulation 2 | apogee (m) | 143.814 | 144.410 | +0.4% | 144.410 | +0.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 143.814 | 143.698 | -0.1% | 143.698 | -0.1% |
| Simulation 2 | max velocity (m/s) | 55.671 | 56.240 | +1.0% | 56.240 | +1.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.671 | 56.013 | +0.6% | 56.013 | +0.6% |
| Simulation 2 | max Mach | 0.164 | 0.165 | +1.0% | 0.165 | +1.0% |
| Simulation 2 | time to apogee (s) | 5.331 | 5.473 | +2.7% | 5.473 | +2.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.124 | +0.7% | 18.124 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.588 | 2.816 | +8.8% | 2.816 | +8.8% |
| Simulation 2 | ground-hit velocity (m/s) | 4.134 | 4.040 | -2.3% | 4.040 | -2.3% |
| Simulation 2 | flight time (s) | 40.891 | 41.384 | +1.2% | 41.384 | +1.2% |
| Simulation 3 - too short delay | apogee (m) | 288.033 | 294.169 | +2.1% | 294.169 | +2.1% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 288.033 | 291.823 | +1.3% | 291.823 | +1.3% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.510 | 100.415 | +1.9% | 100.415 | +1.9% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.510 | 99.377 | +0.9% | 99.377 | +0.9% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.295 | +2.0% | 0.295 | +2.0% |
| Simulation 3 - too short delay | time to apogee (s) | 5.492 | 5.590 | +1.8% | 5.590 | +1.8% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.063 | 4.019 | -1.1% | 4.019 | -1.1% |
| Simulation 3 - too short delay | flight time (s) | 76.460 | 78.562 | +2.7% | 78.562 | +2.7% |
| Simulation 4 | apogee (m) | 327.388 | 330.957 | +1.1% | 330.957 | +1.1% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 327.388 | 328.033 | +0.2% | 328.033 | +0.2% |
| Simulation 4 | max velocity (m/s) | 98.510 | 100.415 | +1.9% | 100.415 | +1.9% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.510 | 99.377 | +0.9% | 99.377 | +0.9% |
| Simulation 4 | max Mach | 0.290 | 0.295 | +2.0% | 0.295 | +2.0% |
| Simulation 4 | time to apogee (s) | 7.336 | 7.484 | +2.0% | 7.484 | +2.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 4 | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.018 | 4.019 | +0.0% | 4.019 | +0.0% |
| Simulation 4 | flight time (s) | 87.990 | 89.473 | +1.7% | 89.473 | +1.7% |
| Simulation 5 | apogee (m) | 330.640 | 332.982 | +0.7% | 332.982 | +0.7% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 330.640 | 329.872 | -0.2% | 329.872 | -0.2% |
| Simulation 5 | max velocity (m/s) | 98.510 | 100.415 | +1.9% | 100.415 | +1.9% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.510 | 99.377 | +0.9% | 99.377 | +0.9% |
| Simulation 5 | max Mach | 0.290 | 0.295 | +2.0% | 0.295 | +2.0% |
| Simulation 5 | time to apogee (s) | 7.860 | 7.846 | -0.2% | 7.846 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.808 | +0.2% | 17.808 | +0.2% |
| Simulation 5 | stability off rail (cal) | 2.292 | 2.517 | +9.8% | 2.517 | +9.8% |
| Simulation 5 | ground-hit velocity (m/s) | 3.988 | 4.019 | +0.8% | 4.019 | +0.8% |
| Simulation 5 | flight time (s) | 88.657 | 89.313 | +0.7% | 89.313 | +0.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 54.723 | 54.797 | +0.1% | 55.072 | +0.6% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 54.723 | 54.661 | -0.1% | 54.933 | +0.4% |
| Simulation 1 | max velocity (m/s) | 30.794 | 30.991 | +0.6% | 30.976 | +0.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.794 | 30.939 | +0.5% | 30.924 | +0.4% |
| Simulation 1 | max Mach | 0.091 | 0.092 | +0.9% | 0.092 | +0.6% |
| Simulation 1 | time to apogee (s) | 3.594 | 3.567 | -0.7% | 3.589 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.746 | +0.4% | 15.746 | +0.4% |
| Simulation 1 | stability off rail (cal) | 2.140 | 2.996 | +40.0% | 2.542 | +18.7% |
| Simulation 1 | ground-hit velocity (m/s) | 4.002 | 4.512 | +12.8% | 4.512 | +12.8% |
| Simulation 1 | flight time (s) | 17.311 | 17.268 | -0.2% | 17.233 | -0.4% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.023 | 0.000 | -100.0% | 7.239 | +3.1% |
| Simulation 1 | landing distance from the pad (m) | 22.134 | 16.571 | -25.1% | 21.063 | -4.8% |
| Simulation 2 | apogee (m) | 142.581 | 142.608 | +0.0% | 143.405 | +0.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 142.581 | 141.907 | -0.5% | 142.699 | +0.1% |
| Simulation 2 | max velocity (m/s) | 55.678 | 56.148 | +0.8% | 56.131 | +0.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.678 | 55.920 | +0.4% | 55.903 | +0.4% |
| Simulation 2 | max Mach | 0.164 | 0.166 | +1.0% | 0.166 | +0.8% |
| Simulation 2 | time to apogee (s) | 5.306 | 5.405 | +1.9% | 5.437 | +2.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.123 | +0.7% | 18.123 | +0.7% |
| Simulation 2 | stability off rail (cal) | 2.020 | 2.816 | +39.4% | 2.414 | +19.5% |
| Simulation 2 | ground-hit velocity (m/s) | 4.043 | 4.508 | +11.5% | 4.508 | +11.5% |
| Simulation 2 | flight time (s) | 40.596 | 40.916 | +0.8% | 41.134 | +1.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.318 | 0.000 | -100.0% | 6.298 | -0.3% |
| Simulation 2 | landing distance from the pad (m) | 57.352 | 48.916 | -14.7% | 57.574 | +0.4% |
| Simulation 3 - too short delay | apogee (m) | 286.373 | 290.865 | +1.6% | 292.567 | +2.2% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 286.373 | 288.529 | +0.8% | 290.225 | +1.3% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.634 | 100.295 | +1.7% | 100.293 | +1.7% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.634 | 99.253 | +0.6% | 99.253 | +0.6% |
| Simulation 3 - too short delay | max Mach | 0.291 | 0.296 | +1.8% | 0.296 | +1.7% |
| Simulation 3 - too short delay | time to apogee (s) | 5.456 | 5.571 | +2.1% | 5.581 | +2.3% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.111 | 4.489 | +9.2% | 4.489 | +9.2% |
| Simulation 3 - too short delay | flight time (s) | 76.090 | 77.738 | +2.2% | 78.162 | +2.7% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 118.534 | 105.034 | -11.4% | 121.388 | +2.4% |
| Simulation 4 | apogee (m) | 324.985 | 325.979 | +0.3% | 328.564 | +1.1% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 324.985 | 323.065 | -0.6% | 325.643 | +0.2% |
| Simulation 4 | max velocity (m/s) | 98.628 | 100.295 | +1.7% | 100.293 | +1.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.628 | 99.253 | +0.6% | 99.253 | +0.6% |
| Simulation 4 | max Mach | 0.291 | 0.296 | +1.8% | 0.296 | +1.7% |
| Simulation 4 | time to apogee (s) | 7.313 | 7.381 | +0.9% | 7.427 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 4 | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 4 | ground-hit velocity (m/s) | 4.128 | 4.489 | +8.7% | 4.489 | +8.7% |
| Simulation 4 | flight time (s) | 87.382 | 88.176 | +0.9% | 88.847 | +1.7% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 4 | landing distance from the pad (m) | 129.713 | 109.455 | -15.6% | 131.307 | +1.2% |
| Simulation 5 | apogee (m) | 328.172 | 327.973 | -0.1% | 330.697 | +0.8% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 328.172 | 324.894 | -1.0% | 327.599 | -0.2% |
| Simulation 5 | max velocity (m/s) | 98.461 | 100.295 | +1.9% | 100.293 | +1.9% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.461 | 99.253 | +0.8% | 99.253 | +0.8% |
| Simulation 5 | max Mach | 0.290 | 0.296 | +2.0% | 0.296 | +1.9% |
| Simulation 5 | time to apogee (s) | 7.854 | 7.776 | -1.0% | 7.839 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.807 | +0.2% | 17.807 | +0.2% |
| Simulation 5 | stability off rail (cal) | 1.729 | 2.517 | +45.6% | 2.110 | +22.0% |
| Simulation 5 | ground-hit velocity (m/s) | 4.072 | 4.489 | +10.2% | 4.489 | +10.2% |
| Simulation 5 | flight time (s) | 88.234 | 87.994 | -0.3% | 88.856 | +0.7% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.408 | +1.2% |
| Simulation 5 | landing distance from the pad (m) | 122.642 | 96.193 | -21.6% | 123.454 | +0.7% |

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
| 0.10 | 0.3194 | 0.3256 | +0.250 | 11.886 | 14.963 | +25.9% | 0.6176 | 0.6347 | +2.8% | 0.433/0.063/0.121 | 0.565/0.000/0.069 |
| 0.30 | 0.3198 | 0.3258 | +0.240 | 11.970 | 15.026 | +25.5% | 0.6339 | 0.6351 | +0.2% | 0.430/0.073/0.132 | 0.565/0.000/0.070 |
| 0.50 | 0.3206 | 0.3257 | +0.206 | 12.147 | 15.183 | +25.0% | 0.6716 | 0.6383 | -5.0% | 0.423/0.096/0.152 | 0.568/0.000/0.070 |
| 0.80 | 0.3244 | 0.3247 | +0.014 | 12.636 | 15.744 | +24.6% | 0.8046 | 0.6547 | -18.6% | 0.406/0.196/0.203 | 0.583/0.000/0.072 |
| 0.90 | 0.3263 | 0.3251 | -0.048 | 12.880 | 15.945 | +23.8% | 0.9252 | 0.6743 | -27.1% | 0.398/0.302/0.225 | 0.595/0.007/0.072 |
| 1.00 | 0.3285 | 0.3224 | -0.245 | 13.186 | 16.616 | +26.0% | 0.8970 | 0.8800 | -1.9% | 0.377/0.270/0.250 | 0.620/0.050/0.210 |
| 1.20 | 0.3327 | 0.3351 | +0.093 | 13.875 | 19.513 | +40.6% | 0.8798 | 1.0168 | +15.6% | 0.344/0.327/0.208 | 0.721/0.071/0.225 |
| 1.50 | 0.3303 | 0.3293 | -0.040 | 12.781 | 17.759 | +38.9% | 0.7724 | 0.9016 | +16.7% | 0.308/0.297/0.167 | 0.649/0.066/0.188 |
| 2.00 | 0.3090 | 0.3158 | +0.271 | 8.959 | 14.491 | +61.7% | 0.6821 | 0.7968 | +16.8% | 0.252/0.305/0.125 | 0.591/0.061/0.145 |
| 3.00 | 0.2774 | 0.2932 | +0.634 | 6.262 | 11.219 | +79.2% | 0.5583 | 0.6393 | +14.5% | 0.165/0.310/0.083 | 0.494/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [A8-3], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.3135 | 0.3218 | +0.334 | 12.603 | 15.497 | +23.0% | 0.6247 | 0.6420 | +2.8% | 0.433/0.063/0.121 | 0.572/0.000/0.070 |
| 0.30 | 0.3139 | 0.3220 | +0.324 | 12.687 | 15.560 | +22.6% | 0.6412 | 0.6423 | +0.2% | 0.430/0.073/0.132 | 0.572/0.000/0.070 |
| 0.50 | 0.3147 | 0.3220 | +0.290 | 12.864 | 15.717 | +22.2% | 0.6793 | 0.6456 | -5.0% | 0.423/0.096/0.152 | 0.575/0.000/0.071 |
| 0.80 | 0.3186 | 0.3210 | +0.096 | 13.353 | 16.310 | +22.1% | 0.8138 | 0.6622 | -18.6% | 0.406/0.196/0.203 | 0.590/0.000/0.072 |
| 0.90 | 0.3205 | 0.3214 | +0.034 | 13.597 | 16.514 | +21.5% | 0.9358 | 0.6821 | -27.1% | 0.398/0.302/0.225 | 0.602/0.007/0.073 |
| 1.00 | 0.3227 | 0.3188 | -0.155 | 13.908 | 17.187 | +23.6% | 0.9073 | 0.8901 | -1.9% | 0.377/0.270/0.250 | 0.628/0.050/0.212 |
| 1.20 | 0.3273 | 0.3311 | +0.151 | 14.679 | 20.184 | +37.5% | 0.8899 | 1.0285 | +15.6% | 0.344/0.327/0.208 | 0.729/0.072/0.228 |
| 1.50 | 0.3254 | 0.3246 | -0.031 | 13.776 | 18.551 | +34.7% | 0.7812 | 0.9120 | +16.7% | 0.308/0.297/0.167 | 0.656/0.066/0.190 |
| 2.00 | 0.3035 | 0.3108 | +0.292 | 9.838 | 15.275 | +55.3% | 0.6899 | 0.8059 | +16.8% | 0.252/0.305/0.125 | 0.598/0.061/0.147 |
| 3.00 | 0.2734 | 0.2883 | +0.600 | 7.120 | 12.010 | +68.7% | 0.5648 | 0.6467 | +14.5% | 0.165/0.310/0.083 | 0.500/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3213 \| 0.3303 | 0.0012 \| 0.0000 | 0.1317 \| 0.0696 | 0.0470 \| 0.2026 | 0.0388 \| 0.0325 | 0.5400 \| 0.6351 |
| 0.90 | 0.2980 \| 0.3063 | 0.0012 \| 0.0068 | 0.2253 \| 0.0723 | 0.1184 \| 0.2517 | 0.0454 \| 0.0373 | 0.6883 \| 0.6743 |
| 1.00 | 0.2821 \| 0.2900 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.1054 \| 0.2917 | 0.0473 \| 0.0387 | 0.6861 \| 0.8800 |
| 1.20 | 0.2575 \| 0.2647 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.1070 \| 0.4161 | 0.0550 \| 0.0400 | 0.6658 \| 1.0168 |
| 2.00 | 0.1885 \| 0.1938 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.1068 \| 0.3548 | 0.0479 \| 0.0426 | 0.4685 \| 0.7968 |
| 3.00 | 0.1238 \| 0.1272 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.1015 \| 0.3236 | 0.0464 \| 0.0434 | 0.3553 \| 0.6393 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 51.111 | 51.303 | +0.4% | 51.303 | +0.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 51.111 | 51.189 | +0.2% | 51.189 | +0.2% |
| Simulation 1 | max velocity (m/s) | 29.334 | 29.509 | +0.6% | 29.509 | +0.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.334 | 29.465 | +0.4% | 29.465 | +0.4% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.6% | 0.087 | +0.6% |
| Simulation 1 | time to apogee (s) | 3.480 | 3.477 | -0.1% | 3.477 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.313 | +0.3% | 15.313 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.991 | 3.246 | +8.5% | 3.246 | +8.5% |
| Simulation 1 | ground-hit velocity (m/s) | 4.127 | 4.139 | +0.3% | 4.139 | +0.3% |
| Simulation 1 | flight time (s) | 15.999 | 15.656 | -2.1% | 15.656 | -2.1% |
| Simulation 2 | apogee (m) | 136.516 | 137.119 | +0.4% | 137.119 | +0.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 136.516 | 136.494 | -0.0% | 136.494 | -0.0% |
| Simulation 2 | max velocity (m/s) | 53.307 | 53.740 | +0.8% | 53.740 | +0.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.307 | 53.545 | +0.4% | 53.545 | +0.4% |
| Simulation 2 | max Mach | 0.157 | 0.158 | +0.8% | 0.158 | +0.8% |
| Simulation 2 | time to apogee (s) | 5.317 | 5.388 | +1.3% | 5.388 | +1.3% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.580 | +0.1% | 17.580 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.808 | 3.060 | +8.9% | 3.060 | +8.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.100 | 4.134 | +0.8% | 4.134 | +0.8% |
| Simulation 2 | flight time (s) | 38.325 | 38.731 | +1.1% | 38.731 | +1.1% |
| Simulation 3 - too short delay | apogee (m) | 280.501 | 286.764 | +2.2% | 286.764 | +2.2% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 280.501 | 284.640 | +1.5% | 284.640 | +1.5% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.334 | 97.004 | +1.8% | 97.004 | +1.8% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.334 | 96.088 | +0.8% | 96.088 | +0.8% |
| Simulation 3 - too short delay | max Mach | 0.280 | 0.285 | +1.8% | 0.285 | +1.8% |
| Simulation 3 - too short delay | time to apogee (s) | 5.441 | 5.603 | +3.0% | 5.603 | +3.0% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.8% | 17.530 | +0.8% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.122 | 4.114 | -0.2% | 4.114 | -0.2% |
| Simulation 3 - too short delay | flight time (s) | 73.099 | 75.129 | +2.8% | 75.129 | +2.8% |
| Simulation 4 | apogee (m) | 319.372 | 323.277 | +1.2% | 323.277 | +1.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 319.372 | 320.600 | +0.4% | 320.600 | +0.4% |
| Simulation 4 | max velocity (m/s) | 95.334 | 97.004 | +1.8% | 97.004 | +1.8% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.334 | 96.088 | +0.8% | 96.088 | +0.8% |
| Simulation 4 | max Mach | 0.280 | 0.285 | +1.8% | 0.285 | +1.8% |
| Simulation 4 | time to apogee (s) | 7.346 | 7.491 | +2.0% | 7.491 | +2.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.8% | 17.530 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 4 | ground-hit velocity (m/s) | 4.231 | 4.114 | -2.8% | 4.114 | -2.8% |
| Simulation 4 | flight time (s) | 84.253 | 85.764 | +1.8% | 85.764 | +1.8% |
| Simulation 5 | apogee (m) | 322.470 | 325.238 | +0.9% | 325.238 | +0.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 322.470 | 322.385 | -0.0% | 322.386 | -0.0% |
| Simulation 5 | max velocity (m/s) | 95.334 | 97.004 | +1.8% | 97.004 | +1.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.334 | 96.088 | +0.8% | 96.088 | +0.8% |
| Simulation 5 | max Mach | 0.280 | 0.285 | +1.8% | 0.285 | +1.8% |
| Simulation 5 | time to apogee (s) | 7.859 | 7.842 | -0.2% | 7.842 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.8% | 17.530 | +0.8% |
| Simulation 5 | stability off rail (cal) | 2.498 | 2.752 | +10.2% | 2.752 | +10.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.009 | 4.114 | +2.6% | 4.114 | +2.6% |
| Simulation 5 | flight time (s) | 84.842 | 85.590 | +0.9% | 85.590 | +0.9% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 50.564 | 50.682 | +0.2% | 50.940 | +0.7% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 50.564 | 50.569 | +0.0% | 50.825 | +0.5% |
| Simulation 1 | max velocity (m/s) | 29.236 | 29.428 | +0.7% | 29.411 | +0.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.236 | 29.385 | +0.5% | 29.367 | +0.4% |
| Simulation 1 | max Mach | 0.086 | 0.087 | +0.9% | 0.087 | +0.6% |
| Simulation 1 | time to apogee (s) | 3.461 | 3.455 | -0.2% | 3.475 | +0.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.313 | +0.3% | 15.313 | +0.3% |
| Simulation 1 | stability off rail (cal) | 2.284 | 3.246 | +42.1% | 2.736 | +19.8% |
| Simulation 1 | ground-hit velocity (m/s) | 4.071 | 4.597 | +12.9% | 4.597 | +12.9% |
| Simulation 1 | flight time (s) | 15.894 | 15.811 | -0.5% | 15.813 | -0.5% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.298 | 0.000 | -100.0% | 7.441 | +2.0% |
| Simulation 1 | landing distance from the pad (m) | 19.372 | 13.931 | -28.1% | 18.442 | -4.8% |
| Simulation 2 | apogee (m) | 135.297 | 135.321 | +0.0% | 136.132 | +0.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 135.297 | 134.703 | -0.4% | 135.510 | +0.2% |
| Simulation 2 | max velocity (m/s) | 53.203 | 53.648 | +0.8% | 53.629 | +0.8% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.203 | 53.452 | +0.5% | 53.434 | +0.4% |
| Simulation 2 | max Mach | 0.157 | 0.158 | +1.0% | 0.158 | +0.8% |
| Simulation 2 | time to apogee (s) | 5.263 | 5.335 | +1.4% | 5.365 | +1.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.579 | +0.1% | 17.579 | +0.1% |
| Simulation 2 | stability off rail (cal) | 2.188 | 3.060 | +39.8% | 2.608 | +19.2% |
| Simulation 2 | ground-hit velocity (m/s) | 4.171 | 4.593 | +10.1% | 4.593 | +10.1% |
| Simulation 2 | flight time (s) | 38.024 | 38.311 | +0.8% | 38.521 | +1.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.265 | 0.000 | -100.0% | 6.491 | +3.6% |
| Simulation 2 | landing distance from the pad (m) | 52.243 | 43.261 | -17.2% | 52.024 | -0.4% |
| Simulation 3 - too short delay | apogee (m) | 278.781 | 283.373 | +1.6% | 285.096 | +2.3% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 278.781 | 281.258 | +0.9% | 282.975 | +1.5% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.325 | 96.889 | +1.6% | 96.882 | +1.6% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.325 | 95.969 | +0.7% | 95.964 | +0.7% |
| Simulation 3 - too short delay | max Mach | 0.281 | 0.286 | +1.8% | 0.286 | +1.7% |
| Simulation 3 - too short delay | time to apogee (s) | 5.415 | 5.581 | +3.1% | 5.592 | +3.3% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.189 | 4.574 | +9.2% | 4.574 | +9.2% |
| Simulation 3 - too short delay | flight time (s) | 72.682 | 74.302 | +2.2% | 74.722 | +2.8% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 111.106 | 97.820 | -12.0% | 114.015 | +2.6% |
| Simulation 4 | apogee (m) | 316.859 | 318.133 | +0.4% | 320.768 | +1.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 316.859 | 315.466 | -0.4% | 318.095 | +0.4% |
| Simulation 4 | max velocity (m/s) | 95.315 | 96.889 | +1.7% | 96.882 | +1.6% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.315 | 95.969 | +0.7% | 95.964 | +0.7% |
| Simulation 4 | max Mach | 0.281 | 0.286 | +1.8% | 0.286 | +1.7% |
| Simulation 4 | time to apogee (s) | 7.289 | 7.381 | +1.3% | 7.430 | +1.9% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 4 | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 4 | ground-hit velocity (m/s) | 4.120 | 4.574 | +11.0% | 4.574 | +11.0% |
| Simulation 4 | flight time (s) | 83.627 | 84.451 | +1.0% | 85.121 | +1.8% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 4 | landing distance from the pad (m) | 121.102 | 101.143 | -16.5% | 122.904 | +1.5% |
| Simulation 5 | apogee (m) | 319.895 | 320.072 | +0.1% | 322.849 | +0.9% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 319.895 | 317.251 | -0.8% | 320.010 | +0.0% |
| Simulation 5 | max velocity (m/s) | 95.322 | 96.889 | +1.6% | 96.882 | +1.6% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.322 | 95.969 | +0.7% | 95.964 | +0.7% |
| Simulation 5 | max Mach | 0.281 | 0.286 | +1.8% | 0.286 | +1.7% |
| Simulation 5 | time to apogee (s) | 7.835 | 7.769 | -0.8% | 7.834 | -0.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.530 | +0.7% | 17.530 | +0.7% |
| Simulation 5 | stability off rail (cal) | 1.868 | 2.752 | +47.4% | 2.299 | +23.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.146 | 4.574 | +10.3% | 4.574 | +10.3% |
| Simulation 5 | flight time (s) | 84.351 | 84.256 | -0.1% | 85.111 | +0.9% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.509 | -0.3% |
| Simulation 5 | landing distance from the pad (m) | 113.469 | 87.403 | -23.0% | 114.668 | +1.1% |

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
| 0.10 | 3.5158 | 3.5661 | +0.321 | 18.519 | 24.700 | +33.4% | 0.6255 | 0.6728 | +7.6% | 0.502/0.002/0.121 | 0.610/0.000/0.063 |
| 0.30 | 3.5186 | 3.5679 | +0.315 | 18.626 | 24.824 | +33.3% | 0.6377 | 0.6729 | +5.5% | 0.498/0.008/0.132 | 0.610/0.000/0.063 |
| 0.50 | 3.5243 | 3.5685 | +0.282 | 18.848 | 25.107 | +33.2% | 0.6638 | 0.6717 | +1.2% | 0.490/0.022/0.152 | 0.608/0.000/0.064 |
| 0.80 | 3.5487 | 3.5610 | +0.078 | 19.441 | 26.004 | +33.8% | 0.7549 | 0.6731 | -10.8% | 0.470/0.082/0.203 | 0.608/0.000/0.065 |
| 0.90 | 3.5609 | 3.5639 | +0.019 | 19.727 | 26.366 | +33.7% | 0.8378 | 0.6780 | -19.1% | 0.462/0.151/0.225 | 0.610/0.002/0.065 |
| 1.00 | 3.5736 | 3.5682 | -0.035 | 20.090 | 26.793 | +33.4% | 0.8119 | 0.8335 | +2.7% | 0.437/0.125/0.250 | 0.604/0.020/0.210 |
| 1.20 | 3.5822 | 3.6830 | +0.643 | 21.003 | 32.248 | +53.5% | 0.7838 | 0.9270 | +18.3% | 0.399/0.177/0.208 | 0.663/0.039/0.225 |
| 1.50 | 3.5196 | 3.6598 | +0.895 | 19.314 | 31.862 | +65.0% | 0.6783 | 0.8410 | +24.0% | 0.357/0.154/0.167 | 0.618/0.036/0.188 |
| 2.00 | 3.3577 | 3.4970 | +0.889 | 13.176 | 25.421 | +92.9% | 0.5849 | 0.7221 | +23.5% | 0.292/0.168/0.125 | 0.542/0.035/0.145 |
| 3.00 | 3.1025 | 3.2935 | +1.219 | 8.844 | 18.249 | +106.4% | 0.4558 | 0.5554 | +21.9% | 0.192/0.181/0.083 | 0.432/0.033/0.090 |

## Static aerodynamics, α = 2° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.4511 | 3.5213 | +0.448 | 19.993 | 25.953 | +29.8% | 0.6327 | 0.6805 | +7.6% | 0.502/0.002/0.121 | 0.617/0.000/0.063 |
| 0.30 | 3.4540 | 3.5214 | +0.430 | 20.099 | 26.129 | +30.0% | 0.6450 | 0.6806 | +5.5% | 0.498/0.008/0.132 | 0.617/0.000/0.064 |
| 0.50 | 3.4601 | 3.5222 | +0.397 | 20.321 | 26.420 | +30.0% | 0.6714 | 0.6794 | +1.2% | 0.490/0.022/0.152 | 0.615/0.000/0.064 |
| 0.80 | 3.4845 | 3.5163 | +0.203 | 20.914 | 27.324 | +30.7% | 0.7636 | 0.6808 | -10.8% | 0.470/0.082/0.203 | 0.615/0.000/0.066 |
| 0.90 | 3.4967 | 3.5197 | +0.147 | 21.200 | 27.687 | +30.6% | 0.8474 | 0.6858 | -19.1% | 0.462/0.151/0.225 | 0.617/0.002/0.066 |
| 1.00 | 3.5098 | 3.5244 | +0.094 | 21.570 | 28.113 | +30.3% | 0.8212 | 0.8431 | +2.7% | 0.437/0.125/0.250 | 0.611/0.020/0.212 |
| 1.20 | 3.5224 | 3.6376 | +0.735 | 22.615 | 33.712 | +49.1% | 0.7928 | 0.9376 | +18.3% | 0.399/0.177/0.208 | 0.671/0.040/0.228 |
| 1.50 | 3.4660 | 3.6134 | +0.940 | 21.233 | 33.434 | +57.5% | 0.6861 | 0.8506 | +24.0% | 0.357/0.154/0.167 | 0.625/0.036/0.190 |
| 2.00 | 3.2959 | 3.4532 | +1.004 | 14.910 | 26.818 | +79.9% | 0.5916 | 0.7304 | +23.5% | 0.292/0.168/0.125 | 0.548/0.036/0.147 |
| 3.00 | 3.0546 | 3.2644 | +1.338 | 10.544 | 19.155 | +81.7% | 0.4611 | 0.5618 | +21.9% | 0.192/0.181/0.083 | 0.437/0.033/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3999 \| 0.4030 | 0.0009 \| 0.0000 | 0.1317 \| 0.0630 | 0.0259 \| 0.1806 | 0.0015 \| 0.0263 | 0.5599 \| 0.6729 |
| 0.90 | 0.3708 \| 0.3737 | 0.0009 \| 0.0024 | 0.2253 \| 0.0654 | 0.0595 \| 0.1994 | 0.0028 \| 0.0370 | 0.6593 \| 0.6780 |
| 1.00 | 0.3511 \| 0.3538 | 0.0009 \| 0.0196 | 0.2500 \| 0.2100 | 0.0517 \| 0.2097 | 0.0031 \| 0.0403 | 0.6568 \| 0.8335 |
| 1.20 | 0.3205 \| 0.3229 | 0.0377 \| 0.0391 | 0.2083 \| 0.2250 | 0.0534 \| 0.2928 | 0.0037 \| 0.0471 | 0.6236 \| 0.9270 |
| 2.00 | 0.2346 \| 0.2364 | 0.0003 \| 0.0352 | 0.1250 \| 0.1450 | 0.0547 \| 0.2696 | 0.0063 \| 0.0359 | 0.4209 \| 0.7221 |
| 3.00 | 0.1540 \| 0.1552 | 0.0002 \| 0.0330 | 0.0833 \| 0.0900 | 0.0521 \| 0.2436 | 0.0099 \| 0.0337 | 0.2995 \| 0.5554 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9087.899 | 9285.038 | +2.2% | 9285.038 | +2.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9087.899 | 9454.138 | +4.0% | 9454.138 | +4.0% |
| Simulation 1 | max velocity (m/s) | 442.014 | 439.894 | -0.5% | 439.894 | -0.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 442.014 | 449.202 | +1.6% | 449.202 | +1.6% |
| Simulation 1 | max Mach | 1.370 | 1.364 | -0.4% | 1.364 | -0.4% |
| Simulation 1 | time to apogee (s) | 43.818 | 44.297 | +1.1% | 44.297 | +1.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.478 | +0.2% | 36.478 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.514 | 2.826 | +12.4% | 2.826 | +12.4% |
| Simulation 1 | ground-hit velocity (m/s) | 7.045 | 7.034 | -0.2% | 7.034 | -0.2% |
| Simulation 1 | flight time (s) | 371.180 | 385.187 | +3.8% | 385.187 | +3.8% |
| Simulation 2 | apogee (m) | 10718.493 | 11283.589 | +5.3% | 11283.589 | +5.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10718.493 | 11565.139 | +7.9% | 11565.139 | +7.9% |
| Simulation 2 | max velocity (m/s) | 409.962 | 410.901 | +0.2% | 410.901 | +0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.962 | 421.224 | +2.7% | 421.224 | +2.7% |
| Simulation 2 | max Mach | 1.282 | 1.284 | +0.1% | 1.284 | +0.1% |
| Simulation 2 | time to apogee (s) | 48.482 | 49.999 | +3.1% | 49.999 | +3.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 2.874 | 3.191 | +11.0% | 3.191 | +11.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.301 | -0.2% | 7.301 | -0.2% |
| Simulation 2 | flight time (s) | 402.540 | 424.878 | +5.5% | 424.878 | +5.5% |
| Simulation 4 | apogee (m) | 8045.253 | 8281.730 | +2.9% | 8281.730 | +2.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8045.253 | 8376.133 | +4.1% | 8376.133 | +4.1% |
| Simulation 4 | max velocity (m/s) | 430.057 | 431.647 | +0.4% | 431.647 | +0.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 430.057 | 438.635 | +2.0% | 438.635 | +2.0% |
| Simulation 4 | max Mach | 1.323 | 1.329 | +0.5% | 1.329 | +0.5% |
| Simulation 4 | time to apogee (s) | 39.964 | 40.602 | +1.6% | 40.602 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 2.638 | 2.947 | +11.7% | 2.947 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 7.086 | 7.075 | -0.2% | 7.075 | -0.2% |
| Simulation 4 | flight time (s) | 338.203 | 353.181 | +4.4% | 353.181 | +4.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9078.986 | 9219.544 | +1.5% | 9275.095 | +2.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9078.986 | 9386.841 | +3.4% | 9443.918 | +4.0% |
| Simulation 1 | max velocity (m/s) | 441.944 | 439.763 | -0.5% | 439.829 | -0.5% |
| Simulation 1 | max velocity (m/s), BS without the credit | 441.944 | 449.087 | +1.6% | 449.139 | +1.6% |
| Simulation 1 | max Mach | 1.370 | 1.364 | -0.4% | 1.364 | -0.4% |
| Simulation 1 | time to apogee (s) | 43.818 | 44.109 | +0.7% | 44.290 | +1.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.478 | +0.2% | 36.478 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.935 | 2.826 | +46.1% | 2.375 | +22.8% |
| Simulation 1 | ground-hit velocity (m/s) | 7.044 | 7.312 | +3.8% | 7.312 | +3.8% |
| Simulation 1 | flight time (s) | 371.748 | 383.562 | +3.2% | 384.975 | +3.6% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 3.049 | 0.000 | -100.0% | 3.138 | +2.9% |
| Simulation 1 | landing distance from the pad (m) | 275.418 | 542.432 | +96.9% | 243.847 | -11.5% |
| Simulation 2 | apogee (m) | 10702.148 | 10652.026 | -0.5% | 11263.543 | +5.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10702.148 | 10906.490 | +1.9% | 11544.204 | +7.9% |
| Simulation 2 | max velocity (m/s) | 409.874 | 410.592 | +0.2% | 410.819 | +0.2% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.874 | 421.005 | +2.7% | 421.144 | +2.7% |
| Simulation 2 | max Mach | 1.282 | 1.282 | +0.0% | 1.284 | +0.1% |
| Simulation 2 | time to apogee (s) | 48.482 | 48.382 | -0.2% | 49.979 | +3.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 1.668 | 3.191 | +91.4% | 2.197 | +31.7% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.570 | +3.5% | 7.570 | +3.5% |
| Simulation 2 | flight time (s) | 401.579 | 410.091 | +2.1% | 424.546 | +5.7% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.443 | 0.000 | -100.0% | 7.749 | +4.1% |
| Simulation 2 | landing distance from the pad (m) | 116.861 | 3359.197 | +2774.5% | 35.917 | -69.3% |
| Simulation 4 | apogee (m) | 8036.636 | 8152.609 | +1.4% | 8271.986 | +2.9% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8036.636 | 8245.028 | +2.6% | 8366.239 | +4.1% |
| Simulation 4 | max velocity (m/s) | 429.987 | 431.495 | +0.4% | 431.581 | +0.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 429.987 | 438.523 | +2.0% | 438.572 | +2.0% |
| Simulation 4 | max Mach | 1.323 | 1.329 | +0.5% | 1.329 | +0.5% |
| Simulation 4 | time to apogee (s) | 39.914 | 40.224 | +0.8% | 40.596 | +1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 1.784 | 2.947 | +65.1% | 2.269 | +27.2% |
| Simulation 4 | ground-hit velocity (m/s) | 7.085 | 7.352 | +3.8% | 7.352 | +3.8% |
| Simulation 4 | flight time (s) | 338.674 | 349.730 | +3.3% | 352.966 | +4.2% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 4.863 | 0.000 | -100.0% | 4.932 | +1.4% |
| Simulation 4 | landing distance from the pad (m) | 236.794 | 1032.763 | +336.1% | 207.032 | -12.6% |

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
| 0.10 | 1.7056 | 1.7391 | +0.441 | 16.769 | 22.391 | +33.5% | 0.6682 | 0.6810 | +1.9% | 0.544/0.002/0.121 | 0.623/0.000/0.058 |
| 0.30 | 1.7074 | 1.7404 | +0.433 | 16.928 | 22.598 | +33.5% | 0.6842 | 0.6839 | -0.1% | 0.540/0.012/0.132 | 0.625/0.000/0.058 |
| 0.50 | 1.7113 | 1.7414 | +0.395 | 17.267 | 23.064 | +33.6% | 0.7206 | 0.6921 | -4.0% | 0.531/0.037/0.152 | 0.633/0.000/0.059 |
| 0.80 | 1.7252 | 1.7381 | +0.170 | 18.236 | 24.532 | +34.5% | 0.8625 | 0.7356 | -14.7% | 0.510/0.149/0.203 | 0.676/0.000/0.060 |
| 0.90 | 1.7320 | 1.7401 | +0.107 | 18.740 | 25.217 | +34.6% | 1.0058 | 0.7838 | -22.1% | 0.501/0.280/0.225 | 0.716/0.007/0.061 |
| 1.00 | 1.7387 | 1.7429 | +0.055 | 19.262 | 26.585 | +38.0% | 0.9542 | 1.1330 | +18.7% | 0.474/0.230/0.250 | 0.873/0.050/0.210 |
| 1.20 | 1.7372 | 1.7963 | +0.777 | 18.587 | 31.762 | +70.9% | 0.9348 | 1.1491 | +22.9% | 0.433/0.294/0.208 | 0.853/0.071/0.225 |
| 1.50 | 1.6663 | 1.7219 | +0.730 | 13.029 | 25.128 | +92.9% | 0.8371 | 1.0362 | +23.8% | 0.388/0.282/0.167 | 0.783/0.066/0.188 |
| 2.00 | 1.5491 | 1.6312 | +1.078 | 9.119 | 18.581 | +103.8% | 0.7472 | 0.9101 | +21.8% | 0.317/0.305/0.125 | 0.705/0.061/0.145 |
| 3.00 | 1.3782 | 1.4799 | +1.334 | 6.360 | 13.180 | +107.2% | 0.6144 | 0.7298 | +18.8% | 0.208/0.323/0.083 | 0.585/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.6691 | 1.7142 | +0.592 | 18.252 | 23.612 | +29.4% | 0.6759 | 0.6888 | +1.9% | 0.544/0.002/0.121 | 0.630/0.000/0.059 |
| 0.30 | 1.6711 | 1.7141 | +0.564 | 18.411 | 23.899 | +29.8% | 0.6921 | 0.6917 | -0.1% | 0.540/0.012/0.132 | 0.633/0.000/0.059 |
| 0.50 | 1.6754 | 1.7153 | +0.525 | 18.750 | 24.374 | +30.0% | 0.7289 | 0.7001 | -4.0% | 0.531/0.037/0.152 | 0.641/0.000/0.060 |
| 0.80 | 1.6899 | 1.7136 | +0.311 | 19.718 | 25.846 | +31.1% | 0.8724 | 0.7441 | -14.7% | 0.510/0.149/0.203 | 0.683/0.000/0.061 |
| 0.90 | 1.6971 | 1.7161 | +0.250 | 20.223 | 26.533 | +31.2% | 1.0174 | 0.7928 | -22.1% | 0.501/0.280/0.225 | 0.725/0.007/0.061 |
| 1.00 | 1.7043 | 1.7199 | +0.205 | 20.749 | 27.904 | +34.5% | 0.9651 | 1.1460 | +18.7% | 0.474/0.230/0.250 | 0.884/0.050/0.212 |
| 1.20 | 1.7027 | 1.7725 | +0.916 | 20.158 | 33.230 | +64.8% | 0.9455 | 1.1623 | +22.9% | 0.433/0.294/0.208 | 0.863/0.072/0.228 |
| 1.50 | 1.6305 | 1.6940 | +0.833 | 14.796 | 26.776 | +81.0% | 0.8467 | 1.0481 | +23.8% | 0.388/0.282/0.167 | 0.792/0.066/0.190 |
| 2.00 | 1.5148 | 1.6014 | +1.136 | 10.768 | 20.213 | +87.7% | 0.7558 | 0.9206 | +21.8% | 0.317/0.305/0.125 | 0.713/0.061/0.147 |
| 3.00 | 1.3659 | 1.4567 | +1.192 | 7.987 | 14.764 | +84.9% | 0.6215 | 0.7381 | +18.8% | 0.208/0.323/0.083 | 0.591/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4657 \| 0.4693 | 0.0012 \| 0.0000 | 0.1317 \| 0.0584 | 0.0214 \| 0.1562 | 0.0000 \| 0.0000 | 0.6200 \| 0.6839 |
| 0.90 | 0.4319 \| 0.4352 | 0.0012 \| 0.0068 | 0.2253 \| 0.0606 | 0.0869 \| 0.2812 | 0.0000 \| 0.0000 | 0.7452 \| 0.7838 |
| 1.00 | 0.4089 \| 0.4121 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.0735 \| 0.4614 | 0.0000 \| 0.0000 | 0.7336 \| 1.1330 |
| 1.20 | 0.3732 \| 0.3761 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.0788 \| 0.4769 | 0.0000 \| 0.0000 | 0.6983 \| 1.1491 |
| 2.00 | 0.2732 \| 0.2753 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.0872 \| 0.4292 | 0.0000 \| 0.0000 | 0.4857 \| 0.9101 |
| 3.00 | 0.1794 \| 0.1808 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.0879 \| 0.4039 | 0.0000 \| 0.0000 | 0.3508 \| 0.7298 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2219.892 | 2295.108 | +3.4% | 2295.108 | +3.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2219.892 | 2284.941 | +2.9% | 2284.941 | +2.9% |
| Simulation 1 | max velocity (m/s) | 197.187 | 200.614 | +1.7% | 200.614 | +1.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.187 | 199.827 | +1.3% | 199.827 | +1.3% |
| Simulation 1 | max Mach | 0.585 | 0.595 | +1.8% | 0.595 | +1.8% |
| Simulation 1 | time to apogee (s) | 24.250 | 24.685 | +1.8% | 24.685 | +1.8% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 4.904 | 5.293 | +7.9% | 5.293 | +7.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.471 | -0.9% | 7.471 | -0.9% |
| Simulation 1 | flight time (s) | 176.785 | 183.361 | +3.7% | 183.361 | +3.7% |
| Simulation 2 | apogee (m) | 1572.458 | 1598.997 | +1.7% | 1598.997 | +1.7% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1572.458 | 1594.494 | +1.4% | 1594.494 | +1.4% |
| Simulation 2 | max velocity (m/s) | 143.991 | 145.611 | +1.1% | 145.611 | +1.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.991 | 145.270 | +0.9% | 145.270 | +0.9% |
| Simulation 2 | max Mach | 0.427 | 0.432 | +1.1% | 0.432 | +1.1% |
| Simulation 2 | time to apogee (s) | 20.081 | 20.292 | +1.1% | 20.292 | +1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 4.842 | 5.231 | +8.0% | 5.231 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 2 | flight time (s) | 137.680 | 140.722 | +2.2% | 140.722 | +2.2% |
| Simulation 3 | apogee (m) | 645.574 | 647.174 | +0.2% | 647.174 | +0.2% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 645.574 | 646.475 | +0.1% | 646.475 | +0.1% |
| Simulation 3 | max velocity (m/s) | 89.526 | 89.776 | +0.3% | 89.776 | +0.3% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.526 | 89.703 | +0.2% | 89.703 | +0.2% |
| Simulation 3 | max Mach | 0.264 | 0.265 | +0.3% | 0.265 | +0.3% |
| Simulation 3 | time to apogee (s) | 14.731 | 14.769 | +0.3% | 14.769 | +0.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 5.739 | 6.121 | +6.6% | 6.121 | +6.6% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 3 | flight time (s) | 76.471 | 77.519 | +1.4% | 77.519 | +1.4% |
| Simulation 4 | apogee (m) | 1104.149 | 1105.206 | +0.1% | 1105.206 | +0.1% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1104.149 | 1102.464 | -0.2% | 1102.464 | -0.2% |
| Simulation 4 | max velocity (m/s) | 137.331 | 137.274 | -0.0% | 137.274 | -0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.331 | 137.023 | -0.2% | 137.023 | -0.2% |
| Simulation 4 | max Mach | 0.405 | 0.405 | -0.0% | 0.405 | -0.0% |
| Simulation 4 | time to apogee (s) | 18.770 | 18.861 | +0.5% | 18.861 | +0.5% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 5.830 | 6.209 | +6.5% | 6.209 | +6.5% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.526 | -0.8% | 7.526 | -0.8% |
| Simulation 4 | flight time (s) | 106.814 | 107.810 | +0.9% | 107.810 | +0.9% |
| Simulation 5 | apogee (m) | 1222.485 | 1238.579 | +1.3% | 1238.579 | +1.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1222.485 | 1236.786 | +1.2% | 1236.786 | +1.2% |
| Simulation 5 | max velocity (m/s) | 133.724 | 134.700 | +0.7% | 134.700 | +0.7% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.724 | 134.533 | +0.6% | 134.533 | +0.6% |
| Simulation 5 | max Mach | 0.395 | 0.398 | +0.7% | 0.398 | +0.7% |
| Simulation 5 | time to apogee (s) | 17.085 | 17.215 | +0.8% | 17.215 | +0.8% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.379 | +0.1% | 32.379 | +0.1% |
| Simulation 5 | stability off rail (cal) | 5.118 | 5.515 | +7.8% | 5.515 | +7.8% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 5 | flight time (s) | 113.645 | 116.135 | +2.2% | 116.135 | +2.2% |
| Simulation 6 | apogee (m) | 1635.273 | 1663.259 | +1.7% | 1663.259 | +1.7% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1635.273 | 1660.237 | +1.5% | 1660.237 | +1.5% |
| Simulation 6 | max velocity (m/s) | 160.793 | 162.032 | +0.8% | 162.032 | +0.8% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.793 | 161.767 | +0.6% | 161.767 | +0.6% |
| Simulation 6 | max Mach | 0.476 | 0.480 | +0.8% | 0.480 | +0.8% |
| Simulation 6 | time to apogee (s) | 18.935 | 19.141 | +1.1% | 19.141 | +1.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 6 | flight time (s) | 140.371 | 143.390 | +2.2% | 143.390 | +2.2% |
| Simulation 7 | apogee (m) | 1413.527 | 1434.659 | +1.5% | 1434.659 | +1.5% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1413.527 | 1431.462 | +1.3% | 1431.462 | +1.3% |
| Simulation 7 | max velocity (m/s) | 138.612 | 139.943 | +1.0% | 139.943 | +1.0% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.612 | 139.684 | +0.8% | 139.684 | +0.8% |
| Simulation 7 | max Mach | 0.410 | 0.414 | +1.0% | 0.414 | +1.0% |
| Simulation 7 | time to apogee (s) | 18.873 | 19.033 | +0.8% | 19.033 | +0.8% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.073 | -0.1% | 20.073 | -0.1% |
| Simulation 7 | stability off rail (cal) | 5.066 | 5.445 | +7.5% | 5.445 | +7.5% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 7 | flight time (s) | 127.189 | 129.713 | +2.0% | 129.713 | +2.0% |
| Simulation 8 | apogee (m) | 1639.328 | 1679.784 | +2.5% | 1679.784 | +2.5% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1639.328 | 1675.987 | +2.2% | 1675.987 | +2.2% |
| Simulation 8 | max velocity (m/s) | 181.315 | 182.705 | +0.8% | 182.705 | +0.8% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.315 | 182.361 | +0.6% | 182.361 | +0.6% |
| Simulation 8 | max Mach | 0.536 | 0.540 | +0.8% | 0.540 | +0.8% |
| Simulation 8 | time to apogee (s) | 18.265 | 18.551 | +1.6% | 18.551 | +1.6% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 8 | flight time (s) | 139.688 | 143.768 | +2.9% | 143.768 | +2.9% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2206.660 | 2182.665 | -1.1% | 2280.103 | +3.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2206.660 | 2172.804 | -1.5% | 2269.973 | +2.9% |
| Simulation 1 | max velocity (m/s) | 197.166 | 201.593 | +2.2% | 200.629 | +1.8% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.166 | 200.795 | +1.8% | 199.840 | +1.4% |
| Simulation 1 | max Mach | 0.586 | 0.600 | +2.4% | 0.596 | +1.8% |
| Simulation 1 | time to apogee (s) | 24.200 | 24.050 | -0.6% | 24.622 | +1.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 3.628 | 5.293 | +45.9% | 4.313 | +18.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.734 | +2.6% | 7.734 | +2.6% |
| Simulation 1 | flight time (s) | 176.327 | 176.898 | +0.3% | 182.724 | +3.6% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.620 | 0.000 | -100.0% | 6.745 | +1.9% |
| Simulation 1 | landing distance from the pad (m) | 19.059 | 600.766 | +3052.1% | 9.024 | -52.7% |
| Simulation 2 | apogee (m) | 1566.063 | 1545.336 | -1.3% | 1592.067 | +1.7% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1566.063 | 1540.913 | -1.6% | 1587.572 | +1.4% |
| Simulation 2 | max velocity (m/s) | 143.956 | 146.276 | +1.6% | 145.602 | +1.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.956 | 145.931 | +1.4% | 145.260 | +0.9% |
| Simulation 2 | max Mach | 0.427 | 0.435 | +1.8% | 0.432 | +1.2% |
| Simulation 2 | time to apogee (s) | 20.081 | 19.925 | -0.8% | 20.266 | +0.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 3.574 | 5.231 | +46.4% | 4.267 | +19.4% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 2 | flight time (s) | 137.487 | 137.625 | +0.1% | 140.513 | +2.2% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.578 | 0.000 | -100.0% | 6.613 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 67.341 | 312.210 | +363.6% | 52.486 | -22.1% |
| Simulation 3 | apogee (m) | 635.636 | 563.944 | -11.3% | 635.521 | -0.0% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 635.636 | 563.251 | -11.4% | 634.816 | -0.1% |
| Simulation 3 | max velocity (m/s) | 89.514 | 91.506 | +2.2% | 89.796 | +0.3% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.514 | 91.430 | +2.1% | 89.722 | +0.2% |
| Simulation 3 | max Mach | 0.265 | 0.273 | +2.9% | 0.266 | +0.4% |
| Simulation 3 | time to apogee (s) | 14.681 | 13.820 | -5.9% | 14.659 | -0.1% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 4.259 | 6.121 | +43.7% | 4.990 | +17.2% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 3 | flight time (s) | 75.834 | 71.937 | -5.1% | 76.989 | +1.5% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 8.008 | 0.000 | -100.0% | 8.029 | +0.3% |
| Simulation 3 | landing distance from the pad (m) | 28.765 | 319.721 | +1011.5% | 45.728 | +59.0% |
| Simulation 4 | apogee (m) | 1083.242 | 918.038 | -15.3% | 1078.164 | -0.5% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1083.242 | 915.548 | -15.5% | 1075.446 | -0.7% |
| Simulation 4 | max velocity (m/s) | 137.316 | 139.207 | +1.4% | 137.323 | +0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.316 | 138.945 | +1.2% | 137.070 | -0.2% |
| Simulation 4 | max Mach | 0.406 | 0.413 | +1.9% | 0.406 | +0.0% |
| Simulation 4 | time to apogee (s) | 18.670 | 17.356 | -7.0% | 18.666 | -0.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 4.518 | 6.209 | +37.4% | 5.202 | +15.1% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.787 | +2.6% | 7.787 | +2.6% |
| Simulation 4 | flight time (s) | 105.209 | 95.752 | -9.0% | 106.370 | +1.1% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.853 | 0.000 | -100.0% | 6.972 | +1.7% |
| Simulation 4 | landing distance from the pad (m) | 104.117 | 642.007 | +516.6% | 151.009 | +45.0% |
| Simulation 5 | apogee (m) | 1221.423 | 1231.053 | +0.8% | 1237.609 | +1.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1221.423 | 1229.268 | +0.6% | 1235.816 | +1.2% |
| Simulation 5 | max velocity (m/s) | 133.585 | 134.703 | +0.8% | 134.670 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.585 | 134.534 | +0.7% | 134.502 | +0.7% |
| Simulation 5 | max Mach | 0.395 | 0.399 | +1.0% | 0.398 | +0.8% |
| Simulation 5 | time to apogee (s) | 17.076 | 17.156 | +0.5% | 17.213 | +0.8% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.379 | +0.1% | 32.379 | +0.1% |
| Simulation 5 | stability off rail (cal) | 4.387 | 5.515 | +25.7% | 4.959 | +13.0% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 5 | flight time (s) | 113.644 | 115.848 | +1.9% | 116.123 | +2.2% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 3.472 | 0.000 | -100.0% | 3.535 | +1.8% |
| Simulation 5 | landing distance from the pad (m) | 154.297 | 15.946 | -89.7% | 146.669 | -4.9% |
| Simulation 6 | apogee (m) | 1622.008 | 1574.228 | -2.9% | 1649.845 | +1.7% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1622.008 | 1571.344 | -3.1% | 1646.833 | +1.5% |
| Simulation 6 | max velocity (m/s) | 160.181 | 162.025 | +1.2% | 161.694 | +0.9% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.181 | 161.754 | +1.0% | 161.428 | +0.8% |
| Simulation 6 | max Mach | 0.476 | 0.485 | +1.9% | 0.481 | +1.0% |
| Simulation 6 | time to apogee (s) | 18.902 | 18.567 | -1.8% | 19.075 | +0.9% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.022 | 5.285 | +74.9% | 3.701 | +22.5% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 9.960 | +34.1% | 9.960 | +34.1% |
| Simulation 6 | flight time (s) | 139.685 | 138.049 | -1.2% | 142.806 | +2.2% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 11.494 | 0.000 | -100.0% | 11.611 | +1.0% |
| Simulation 6 | landing distance from the pad (m) | 636.587 | 154.671 | -75.7% | 627.747 | -1.4% |
| Simulation 7 | apogee (m) | 1409.425 | 1404.190 | -0.4% | 1430.320 | +1.5% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1409.425 | 1401.033 | -0.6% | 1427.126 | +1.3% |
| Simulation 7 | max velocity (m/s) | 138.564 | 140.249 | +1.2% | 139.913 | +1.0% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.564 | 139.988 | +1.0% | 139.653 | +0.8% |
| Simulation 7 | max Mach | 0.410 | 0.416 | +1.4% | 0.415 | +1.0% |
| Simulation 7 | time to apogee (s) | 18.873 | 18.813 | -0.3% | 19.021 | +0.8% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.072 | -0.1% | 20.072 | -0.1% |
| Simulation 7 | stability off rail (cal) | 3.973 | 5.445 | +37.1% | 4.596 | +15.7% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 7 | flight time (s) | 127.069 | 128.054 | +0.8% | 129.612 | +2.0% |
| Simulation 7 | peak AoA in the 2 s after rail exit (deg) | 5.486 | 0.000 | -100.0% | 5.690 | +3.7% |
| Simulation 7 | landing distance from the pad (m) | 92.898 | 177.802 | +91.4% | 82.504 | -11.2% |
| Simulation 8 | apogee (m) | 1637.692 | 1672.485 | +2.1% | 1678.734 | +2.5% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1637.692 | 1668.703 | +1.9% | 1674.937 | +2.3% |
| Simulation 8 | max velocity (m/s) | 181.084 | 182.680 | +0.9% | 182.677 | +0.9% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.084 | 182.335 | +0.7% | 182.333 | +0.7% |
| Simulation 8 | max Mach | 0.535 | 0.540 | +1.0% | 0.540 | +0.9% |
| Simulation 8 | time to apogee (s) | 18.273 | 18.505 | +1.3% | 18.550 | +1.5% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.153 | 5.285 | +27.2% | 4.732 | +13.9% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 8 | flight time (s) | 139.571 | 143.485 | +2.8% | 143.747 | +3.0% |
| Simulation 8 | peak AoA in the 2 s after rail exit (deg) | 3.470 | 0.000 | -100.0% | 3.507 | +1.1% |
| Simulation 8 | landing distance from the pad (m) | 194.844 | 51.135 | -73.8% | 191.310 | -1.8% |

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
| 0.10 | 0.4966 | 0.4957 | -0.038 | 39.847 | 40.102 | +0.6% | 1.7931 | 1.7358 | -3.2% | 0.636/1.036/0.121 | 1.676/0.000/0.059 |
| 0.30 | 0.4966 | 0.4957 | -0.038 | 39.847 | 40.102 | +0.6% | 1.7811 | 1.7147 | -3.7% | 0.631/1.018/0.132 | 1.655/0.000/0.060 |
| 0.50 | 0.4966 | 0.4955 | -0.048 | 39.847 | 40.129 | +0.7% | 1.8140 | 1.7277 | -4.8% | 0.621/1.041/0.152 | 1.667/0.000/0.060 |
| 0.80 | 0.4785 | 0.4935 | +0.604 | 39.847 | 40.352 | +1.3% | 1.9104 | 1.7751 | -7.1% | 0.596/1.111/0.203 | 1.714/0.000/0.061 |
| 0.90 | 0.4785 | 0.4932 | +0.589 | 39.847 | 40.394 | +1.4% | 1.9546 | 1.8012 | -7.8% | 0.585/1.144/0.225 | 1.736/0.003/0.062 |
| 1.00 | 0.4785 | 0.4928 | +0.575 | 39.847 | 40.437 | +1.5% | 1.9860 | 1.9783 | -0.4% | 0.554/1.182/0.250 | 1.743/0.026/0.210 |
| 1.20 | 0.4785 | 0.4939 | +0.618 | 39.847 | 40.312 | +1.2% | 2.2060 | 2.0024 | -9.2% | 0.506/1.492/0.208 | 1.729/0.048/0.225 |
| 1.50 | 0.4785 | 0.4915 | +0.524 | 39.847 | 40.588 | +1.9% | 1.8244 | 1.9459 | +6.7% | 0.453/1.205/0.167 | 1.714/0.044/0.188 |
| 2.00 | 0.3878 | 0.4878 | +4.033 | 39.847 | 41.064 | +3.1% | 1.5839 | 1.8516 | +16.9% | 0.370/1.089/0.125 | 1.663/0.043/0.145 |
| 3.00 | 0.4992 | 0.4870 | -0.490 | 39.847 | 41.398 | +3.9% | 1.3317 | 1.6851 | +26.5% | 0.243/1.005/0.083 | 1.556/0.039/0.090 |

## Static aerodynamics, α = 2° (configuration [D12-7], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 0.4918 | 0.4918 | +0.004 | 40.906 | 40.942 | +0.1% | 1.8137 | 1.7558 | -3.2% | 0.636/1.036/0.121 | 1.696/0.000/0.060 |
| 0.30 | 0.4918 | 0.4918 | +0.004 | 40.906 | 40.942 | +0.1% | 1.8016 | 1.7344 | -3.7% | 0.631/1.018/0.132 | 1.674/0.000/0.060 |
| 0.50 | 0.4918 | 0.4916 | -0.006 | 40.906 | 40.969 | +0.2% | 1.8348 | 1.7475 | -4.8% | 0.621/1.041/0.152 | 1.687/0.000/0.061 |
| 0.80 | 0.4741 | 0.4895 | +0.621 | 40.906 | 41.241 | +0.8% | 1.9323 | 1.7955 | -7.1% | 0.596/1.111/0.203 | 1.733/0.000/0.062 |
| 0.90 | 0.4741 | 0.4891 | +0.606 | 40.906 | 41.289 | +0.9% | 1.9770 | 1.8219 | -7.8% | 0.585/1.144/0.225 | 1.756/0.003/0.063 |
| 1.00 | 0.4741 | 0.4888 | +0.591 | 40.906 | 41.334 | +1.0% | 2.0088 | 2.0010 | -0.4% | 0.554/1.182/0.250 | 1.763/0.026/0.212 |
| 1.20 | 0.4741 | 0.4893 | +0.611 | 40.906 | 41.330 | +1.0% | 2.2314 | 2.0254 | -9.2% | 0.506/1.492/0.208 | 1.749/0.049/0.228 |
| 1.50 | 0.4741 | 0.4865 | +0.500 | 40.906 | 41.728 | +2.0% | 1.8454 | 1.9683 | +6.7% | 0.453/1.205/0.167 | 1.734/0.045/0.190 |
| 2.00 | 0.3858 | 0.4829 | +3.920 | 40.906 | 42.206 | +3.2% | 1.6021 | 1.8729 | +16.9% | 0.370/1.089/0.125 | 1.682/0.044/0.147 |
| 3.00 | 0.4942 | 0.4822 | -0.485 | 40.906 | 42.545 | +4.0% | 1.3470 | 1.7045 | +26.5% | 0.243/1.005/0.083 | 1.574/0.040/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.4441 \| 0.4488 | 0.0010 \| 0.0000 | 0.1317 \| 0.0597 | 0.1970 \| 1.1817 | 0.0220 \| 0.0245 | 0.7959 \| 1.7147 |
| 0.90 | 0.4119 \| 0.4162 | 0.0010 \| 0.0033 | 0.2253 \| 0.0620 | 0.2156 \| 1.2936 | 0.0226 \| 0.0261 | 0.8764 \| 1.8012 |
| 1.00 | 0.3899 \| 0.3941 | 0.0010 \| 0.0256 | 0.2500 \| 0.2100 | 0.2204 \| 1.3220 | 0.0228 \| 0.0266 | 0.8842 \| 1.9783 |
| 1.20 | 0.3559 \| 0.3597 | 0.0378 \| 0.0480 | 0.2083 \| 0.2250 | 0.2620 \| 1.3426 | 0.0319 \| 0.0271 | 0.8959 \| 2.0024 |
| 2.00 | 0.2606 \| 0.2633 | 0.0003 \| 0.0434 | 0.1250 \| 0.1450 | 0.1970 \| 1.3718 | 0.0163 \| 0.0281 | 0.5991 \| 1.8516 |
| 3.00 | 0.1711 \| 0.1729 | 0.0002 \| 0.0394 | 0.0833 \| 0.0900 | 0.1774 \| 1.3544 | 0.0126 \| 0.0284 | 0.4446 \| 1.6851 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.873 | 292.230 | +3.3% | 292.230 | +3.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.873 | 290.770 | +2.8% | 290.770 | +2.8% |
| Simulation 1 | max velocity (m/s) | 119.410 | 123.251 | +3.2% | 123.251 | +3.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.410 | 122.351 | +2.5% | 122.351 | +2.5% |
| Simulation 1 | max Mach | 0.351 | 0.363 | +3.3% | 0.363 | +3.3% |
| Simulation 1 | time to apogee (s) | 5.919 | 6.016 | +1.6% | 6.016 | +1.6% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.583 | +0.2% | 18.583 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.883 | 1.827 | -3.0% | 1.827 | -3.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.903 | 3.883 | -0.5% | 3.883 | -0.5% |
| Simulation 1 | flight time (s) | 75.505 | 74.505 | -1.3% | 74.505 | -1.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.284 | 289.434 | +2.5% | 291.740 | +3.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.284 | 287.983 | +2.0% | 290.282 | +2.8% |
| Simulation 1 | max velocity (m/s) | 119.299 | 123.053 | +3.1% | 123.163 | +3.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.299 | 122.153 | +2.4% | 122.264 | +2.5% |
| Simulation 1 | max Mach | 0.351 | 0.363 | +3.3% | 0.363 | +3.3% |
| Simulation 1 | time to apogee (s) | 5.900 | 5.980 | +1.4% | 6.017 | +2.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.581 | +0.2% | 18.581 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.386 | 1.827 | +31.8% | 1.371 | -1.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.860 | 4.368 | +13.2% | 4.368 | +13.2% |
| Simulation 1 | flight time (s) | 75.517 | 73.629 | -2.5% | 78.441 | +3.9% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.057 | 0.000 | -100.0% | 6.143 | +1.4% |
| Simulation 1 | landing distance from the pad (m) | 129.516 | 92.853 | -28.3% | 147.666 | +14.0% |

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
| 0.10 | 1.5404 | 1.5522 | +0.116 | 28.592 | 35.255 | +23.3% | 0.8769 | 0.9567 | +9.1% | 0.416/0.339/0.121 | 0.885/0.000/0.072 |
| 0.30 | 1.5423 | 1.5538 | +0.113 | 29.064 | 35.840 | +23.3% | 0.8946 | 0.9611 | +7.4% | 0.413/0.350/0.132 | 0.889/0.000/0.072 |
| 0.50 | 1.5463 | 1.5562 | +0.098 | 30.105 | 37.161 | +23.4% | 0.9292 | 0.9682 | +4.2% | 0.406/0.370/0.152 | 0.896/0.000/0.073 |
| 0.80 | 1.5640 | 1.5643 | +0.004 | 33.435 | 41.515 | +24.2% | 1.0142 | 0.9874 | -2.6% | 0.390/0.421/0.203 | 0.913/0.000/0.074 |
| 0.90 | 1.5735 | 1.5708 | -0.026 | 35.450 | 44.058 | +24.3% | 1.0520 | 1.0091 | -4.1% | 0.383/0.444/0.225 | 0.922/0.013/0.075 |
| 1.00 | 1.5830 | 1.5913 | +0.081 | 37.659 | 56.136 | +49.1% | 1.0822 | 1.2556 | +16.0% | 0.363/0.470/0.250 | 0.956/0.089/0.210 |
| 1.20 | 1.5824 | 1.5912 | +0.087 | 34.995 | 48.965 | +39.9% | 1.0695 | 1.3397 | +25.3% | 0.331/0.530/0.208 | 1.011/0.104/0.225 |
| 1.50 | 1.4791 | 1.5311 | +0.513 | 16.507 | 32.966 | +99.7% | 0.9824 | 1.2567 | +27.9% | 0.297/0.519/0.167 | 0.972/0.097/0.188 |
| 2.00 | 1.3977 | 1.4610 | +0.623 | 11.364 | 23.130 | +103.5% | 0.9115 | 1.1306 | +24.0% | 0.242/0.544/0.125 | 0.896/0.090/0.145 |
| 3.00 | 1.2733 | 1.3533 | +0.788 | 7.735 | 15.854 | +105.0% | 0.8024 | 0.9544 | +19.0% | 0.159/0.560/0.083 | 0.782/0.082/0.090 |

## Static aerodynamics, α = 2° (configuration [H148R-0; H148R-0], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.5258 | 1.5426 | +0.166 | 29.527 | 35.983 | +21.9% | 0.8869 | 0.9677 | +9.1% | 0.416/0.339/0.121 | 0.895/0.000/0.073 |
| 0.30 | 1.5278 | 1.5437 | +0.156 | 29.999 | 36.619 | +22.1% | 0.9049 | 0.9722 | +7.4% | 0.413/0.350/0.132 | 0.899/0.000/0.073 |
| 0.50 | 1.5322 | 1.5464 | +0.140 | 31.040 | 37.943 | +22.2% | 0.9398 | 0.9793 | +4.2% | 0.406/0.370/0.152 | 0.906/0.000/0.073 |
| 0.80 | 1.5507 | 1.5553 | +0.045 | 34.369 | 42.302 | +23.1% | 1.0259 | 0.9987 | -2.6% | 0.390/0.421/0.203 | 0.924/0.000/0.075 |
| 0.90 | 1.5607 | 1.5622 | +0.014 | 36.385 | 44.847 | +23.3% | 1.0640 | 1.0207 | -4.1% | 0.383/0.444/0.225 | 0.932/0.013/0.076 |
| 1.00 | 1.5708 | 1.5841 | +0.132 | 38.599 | 56.926 | +47.5% | 1.0946 | 1.2700 | +16.0% | 0.363/0.470/0.250 | 0.967/0.090/0.212 |
| 1.20 | 1.5695 | 1.5819 | +0.122 | 36.047 | 49.871 | +38.3% | 1.0818 | 1.3551 | +25.3% | 0.331/0.530/0.208 | 1.022/0.105/0.228 |
| 1.50 | 1.4619 | 1.5177 | +0.550 | 17.817 | 34.028 | +91.0% | 0.9937 | 1.2711 | +27.9% | 0.297/0.519/0.167 | 0.984/0.098/0.190 |
| 2.00 | 1.3785 | 1.4450 | +0.655 | 12.518 | 24.167 | +93.1% | 0.9220 | 1.1436 | +24.0% | 0.242/0.544/0.125 | 0.906/0.091/0.147 |
| 3.00 | 1.2611 | 1.3392 | +0.768 | 8.860 | 16.764 | +89.2% | 0.8116 | 0.9654 | +19.0% | 0.159/0.560/0.083 | 0.791/0.083/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.30 | 0.3049 \| 0.3086 | 0.0015 \| 0.0000 | 0.1317 \| 0.0720 | 0.1512 \| 0.5497 | 0.0014 \| 0.0308 | 0.5908 \| 0.9611 |
| 0.90 | 0.2828 \| 0.2862 | 0.0015 \| 0.0127 | 0.2253 \| 0.0748 | 0.1789 \| 0.5909 | 0.0028 \| 0.0445 | 0.6913 \| 1.0091 |
| 1.00 | 0.2677 \| 0.2710 | 0.0015 \| 0.0894 | 0.2500 \| 0.2100 | 0.1856 \| 0.6367 | 0.0031 \| 0.0485 | 0.7079 \| 1.2556 |
| 1.20 | 0.2443 \| 0.2473 | 0.0382 \| 0.1041 | 0.2083 \| 0.2250 | 0.1903 \| 0.7075 | 0.0039 \| 0.0558 | 0.6850 \| 1.3397 |
| 2.00 | 0.1789 \| 0.1811 | 0.0004 \| 0.0900 | 0.1250 \| 0.1450 | 0.1974 \| 0.6730 | 0.0075 \| 0.0416 | 0.5092 \| 1.1306 |
| 3.00 | 0.1174 \| 0.1189 | 0.0003 \| 0.0821 | 0.0833 \| 0.0900 | 0.1945 \| 0.6245 | 0.0089 \| 0.0390 | 0.4044 \| 0.9544 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 678.715 | 678.466 | -0.0% | 678.466 | -0.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 678.715 | 668.937 | -1.4% | 668.937 | -1.4% |
| Simulation 1 | max velocity (m/s) | 158.900 | 160.952 | +1.3% | 160.952 | +1.3% |
| Simulation 1 | max velocity (m/s), BS without the credit | 158.900 | 158.305 | -0.4% | 158.305 | -0.4% |
| Simulation 1 | max Mach | 0.468 | 0.474 | +1.3% | 0.474 | +1.3% |
| Simulation 1 | time to apogee (s) | 11.000 | 11.002 | +0.0% | 11.002 | +0.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.784 | -0.5% | 19.784 | -0.5% |
| Simulation 1 | stability off rail (cal) | 2.185 | 2.282 | +4.4% | 2.282 | +4.4% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 5.919 | -0.3% | 5.919 | -0.3% |
| Simulation 1 | flight time (s) | 63.459 | 65.302 | +2.9% | 65.282 | +2.9% |
| Simulation 2 | apogee (m) | 1382.836 | 1467.879 | +6.1% | 1467.879 | +6.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1382.836 | 1416.631 | +2.4% | 1416.631 | +2.4% |
| Simulation 2 | max velocity (m/s) | 175.750 | 179.953 | +2.4% | 179.953 | +2.4% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.750 | 176.459 | +0.4% | 176.459 | +0.4% |
| Simulation 2 | max Mach | 0.518 | 0.531 | +2.4% | 0.531 | +2.4% |
| Simulation 2 | time to apogee (s) | 16.315 | 16.592 | +1.7% | 16.592 | +1.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 2.128 | 2.234 | +5.0% | 2.234 | +5.0% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.042 | -0.3% | 6.042 | -0.3% |
| Simulation 2 | flight time (s) | 102.103 | 110.290 | +8.0% | 110.290 | +8.0% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 675.410 | 668.777 | -1.0% | 675.670 | +0.0% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 675.410 | 659.348 | -2.4% | 666.171 | -1.4% |
| Simulation 1 | max velocity (m/s) | 158.931 | 160.833 | +1.2% | 160.848 | +1.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 158.931 | 158.181 | -0.5% | 158.199 | -0.5% |
| Simulation 1 | max Mach | 0.469 | 0.475 | +1.3% | 0.474 | +1.2% |
| Simulation 1 | time to apogee (s) | 11.024 | 10.910 | -1.0% | 11.014 | -0.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.886 | 19.783 | -0.5% | 19.783 | -0.5% |
| Simulation 1 | stability off rail (cal) | 1.845 | 2.282 | +23.7% | 2.010 | +8.9% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 6.248 | +5.2% | 6.248 | +5.2% |
| Simulation 1 | flight time (s) | 62.959 | 64.870 | +3.0% | 65.267 | +3.7% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 5.513 | 0.000 | -100.0% | 5.768 | +4.6% |
| Simulation 1 | landing distance from the pad (m) | 34.909 | 26.393 | -24.4% | 43.349 | +24.2% |
| Simulation 2 | apogee (m) | 1375.965 | 1422.684 | +3.4% | 1461.287 | +6.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1375.965 | 1372.294 | -0.3% | 1410.177 | +2.5% |
| Simulation 2 | max velocity (m/s) | 175.496 | 179.832 | +2.5% | 179.858 | +2.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.496 | 176.329 | +0.5% | 176.363 | +0.5% |
| Simulation 2 | max Mach | 0.518 | 0.532 | +2.6% | 0.531 | +2.5% |
| Simulation 2 | time to apogee (s) | 16.216 | 16.282 | +0.4% | 16.606 | +2.4% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 1.700 | 2.234 | +31.4% | 1.890 | +11.2% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.364 | +5.0% | 6.364 | +5.0% |
| Simulation 2 | flight time (s) | 102.304 | 107.965 | +5.5% | 110.055 | +7.6% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.199 | 0.000 | -100.0% | 7.436 | +3.3% |
| Simulation 2 | landing distance from the pad (m) | 33.406 | 208.591 | +524.4% | 48.900 | +46.4% |

## Summary

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ (M≤2) | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +1.361 | +93.1% | +26.0% | -1.9% | -1.1% |
| pods_powered | +40.248 | +120.5% | +23.6% | +197.3% | +42.9% |
| pods_winglets | +1.323 | +123.7% | -19.4% | -2.3% | +0.9% |
| simple_conical_nose | +0.731 | +85.7% | -28.9% | +2.1% | +1.9% |
| simple_model_rocket | +0.877 | +85.7% | -27.1% | +2.2% | +1.8% |
| spaceport_final | +1.484 | +109.4% | +29.4% | +5.3% | -0.5% |
| spaceport_subscale_rev4 | +1.510 | +108.8% | +26.2% | +3.4% | +1.7% |
| tube_fin_rocket | +4.033 | +4.5% | -34.0% | +3.3% | +3.2% |
| two_stage | +0.980 | +105.7% | +29.7% | +6.1% | +2.4% |

## Summary by Mach band

Worst over alpha 0 and 2 degrees and the whole sweep, by Mach band (≤ 0.9 / 1.0-1.4 / ≥ 1.5); apogee and peak speed: the range over all stored calm simulations (rigid body).

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +0.54 / +0.77 / +1.36 | +27.1% / +56.1% / +93.1% | +6.8% / +26.0% / +24.8% | -1.9% .. -0.5% | -1.1% .. +0.2% |
| pods_powered | +6.16 / +38.88 / +39.07 | +30.2% / +45.7% / +120.5% | +12.4% / +23.6% / +21.7% | +0.5% .. +197.3% | -3.2% .. +42.9% |
| pods_winglets | -0.48 / +0.79 / +1.32 | +21.8% / -29.3% / +123.7% | -19.4% / +14.5% / +12.4% | -2.3% .. +0.3% | +0.7% .. +0.9% |
| simple_conical_nose | +0.30 / -0.27 / +0.73 | +25.9% / +45.5% / +85.7% | -28.9% / -11.8% / +6.3% | +0.3% .. +2.1% | +0.8% .. +1.9% |
| simple_model_rocket | +0.33 / -0.25 / +0.88 | +25.9% / +45.5% / +85.7% | -27.1% / +17.3% / +16.8% | +0.4% .. +2.2% | +0.6% .. +1.8% |
| spaceport_final | +0.45 / +0.87 / +1.48 | +33.8% / +57.5% / +109.4% | -19.1% / +29.4% / +24.0% | +2.2% .. +5.3% | -0.5% .. +0.4% |
| spaceport_subscale_rev4 | +0.59 / +0.93 / +1.51 | +34.6% / +82.6% / +108.8% | -22.1% / +26.2% / +23.8% | +0.1% .. +3.4% | -0.0% .. +1.7% |
| tube_fin_rocket | +0.70 / +0.62 / +4.03 | +1.4% / +1.7% / +4.5% | -7.8% / -34.0% / +32.7% | +3.3% .. +3.3% | +3.2% .. +3.2% |
| two_stage | +0.17 / +0.27 / +0.98 | +24.3% / +71.1% / +105.7% | +9.1% / +29.7% / +27.9% | -0.0% .. +6.1% | +1.3% .. +2.4% |
