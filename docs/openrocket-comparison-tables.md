
# dual_parachute

OpenRocket 23.09 — 1 stage(s); import warnings: 7.

- import: Elliptical 12-Gore 42" Parachute: Cd 1.50 on a 1067 mm diameter is above 1.3; makers quote a coefficient this high on the projected area of the inflated canopy, not on its nominal diameter, so the drag area Cd × π D²/4 imported here may be about twice the canopy's. Check which area the figure belongs to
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
| 0.10 | 0.4174 \| 0.4214 | 0.0010 \| 0.0000 | 0.1213 \| 0.0616 | 0.2591 \| 0.3266 | 0.0029 \| 0.0462 | 0.8018 \| 0.8559 |
| 0.20 | 0.4162 \| 0.4201 | 0.0010 \| 0.0000 | 0.1252 \| 0.0617 | 0.2607 \| 0.3270 | 0.0039 \| 0.0484 | 0.8070 \| 0.8572 |
| 0.30 | 0.4141 \| 0.4180 | 0.0010 \| 0.0000 | 0.1317 \| 0.0619 | 0.2633 \| 0.3275 | 0.0046 \| 0.0502 | 0.8148 \| 0.8576 |
| 0.40 | 0.4112 \| 0.4151 | 0.0010 \| 0.0000 | 0.1408 \| 0.0621 | 0.2671 \| 0.3283 | 0.0053 \| 0.0523 | 0.8253 \| 0.8577 |
| 0.50 | 0.4074 \| 0.4113 | 0.0010 \| 0.0000 | 0.1525 \| 0.0624 | 0.2719 \| 0.3294 | 0.0060 \| 0.0548 | 0.8388 \| 0.8579 |
| 0.60 | 0.4028 \| 0.4066 | 0.0010 \| 0.0000 | 0.1668 \| 0.0627 | 0.2779 \| 0.3307 | 0.0066 \| 0.0590 | 0.8551 \| 0.8590 |
| 0.70 | 0.3974 \| 0.4011 | 0.0010 \| 0.0000 | 0.1837 \| 0.0632 | 0.2851 \| 0.3323 | 0.0073 \| 0.0631 | 0.8744 \| 0.8597 |
| 0.80 | 0.3911 \| 0.3948 | 0.0010 \| 0.0000 | 0.2032 \| 0.0637 | 0.2935 \| 0.3343 | 0.0080 \| 0.0672 | 0.8969 \| 0.8600 |
| 0.90 | 0.3840 \| 0.3876 | 0.0010 \| 0.0028 | 0.2253 \| 0.0642 | 0.3033 \| 0.3366 | 0.0089 \| 0.0726 | 0.9224 \| 0.8639 |
| 1.00 | 0.3636 \| 0.3670 | 0.0010 \| 0.0221 | 0.2500 \| 0.2100 | 0.3115 \| 0.3593 | 0.0098 \| 0.0793 | 0.9359 \| 1.0376 |
| 1.10 | 0.3431 \| 0.3464 | 0.0750 \| 0.0449 | 0.2273 \| 0.2200 | 0.3115 \| 0.3893 | 0.0109 \| 0.0860 | 0.9678 \| 1.0865 |
| 1.20 | 0.3318 \| 0.3350 | 0.0378 \| 0.0440 | 0.2083 \| 0.2250 | 0.3129 \| 0.3928 | 0.0121 \| 0.0916 | 0.9030 \| 1.0884 |
| 1.50 | 0.2974 \| 0.3002 | 0.0004 \| 0.0405 | 0.1667 \| 0.1875 | 0.3144 \| 0.3814 | 0.0159 \| 0.0822 | 0.7947 \| 0.9918 |
| 2.00 | 0.2429 \| 0.2452 | 0.0003 \| 0.0396 | 0.1250 \| 0.1450 | 0.3097 \| 0.3583 | 0.0229 \| 0.0676 | 0.7008 \| 0.8558 |
| 3.00 | 0.1595 \| 0.1610 | 0.0002 \| 0.0371 | 0.0833 \| 0.0900 | 0.2947 \| 0.3205 | 0.0307 \| 0.0634 | 0.5684 \| 0.6721 |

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
| Simulation 1 | flight time (s) | 61.761 | 76.291 | +23.5% | 76.291 | +23.5% |
| Simulation 2 | apogee (m) | 698.305 | 687.411 | -1.6% | 687.411 | -1.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 698.305 | 685.422 | -1.8% | 685.422 | -1.8% |
| Simulation 2 | max velocity (m/s) | 140.840 | 141.017 | +0.1% | 141.017 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.840 | 140.749 | -0.1% | 140.749 | -0.1% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.2% | 0.415 | +0.2% |
| Simulation 2 | time to apogee (s) | 11.440 | 11.315 | -1.1% | 11.315 | -1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 4.309 | 4.655 | +8.0% | 4.655 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.198 | 4.177 | -0.5% | 4.177 | -0.5% |
| Simulation 2 | flight time (s) | 68.955 | 84.950 | +23.2% | 84.950 | +23.2% |
| Simulation 3 | apogee (m) | 2224.933 | 2186.408 | -1.7% | 2186.408 | -1.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.933 | 2182.706 | -1.9% | 2182.706 | -1.9% |
| Simulation 3 | max velocity (m/s) | 388.654 | 384.445 | -1.1% | 384.445 | -1.1% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.654 | 383.609 | -1.3% | 383.609 | -1.3% |
| Simulation 3 | max Mach | 1.147 | 1.134 | -1.1% | 1.134 | -1.1% |
| Simulation 3 | time to apogee (s) | 17.391 | 17.169 | -1.3% | 17.169 | -1.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 3.276 | 3.622 | +10.6% | 3.622 | +10.6% |
| Simulation 3 | ground-hit velocity (m/s) | 4.524 | 4.430 | -2.1% | 4.430 | -2.1% |
| Simulation 3 | flight time (s) | 129.592 | 182.438 | +40.8% | 182.442 | +40.8% |
| Simulation 4 | apogee (m) | 898.191 | 882.194 | -1.8% | 882.194 | -1.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 898.191 | 881.539 | -1.9% | 881.539 | -1.9% |
| Simulation 4 | max velocity (m/s) | 190.929 | 190.904 | -0.0% | 190.904 | -0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.929 | 190.773 | -0.1% | 190.773 | -0.1% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.0% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.219 | 12.045 | -1.4% | 12.045 | -1.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 4.207 | 4.537 | +7.8% | 4.537 | +7.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.139 | 4.228 | +2.1% | 4.228 | +2.1% |
| Simulation 4 | flight time (s) | 76.647 | 98.265 | +28.2% | 98.253 | +28.2% |
| Simulation 5 | apogee (m) | 1159.623 | 1144.733 | -1.3% | 1144.733 | -1.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1159.623 | 1143.763 | -1.4% | 1143.763 | -1.4% |
| Simulation 5 | max velocity (m/s) | 242.545 | 242.957 | +0.2% | 242.957 | +0.2% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.545 | 242.751 | +0.1% | 242.751 | +0.1% |
| Simulation 5 | max Mach | 0.713 | 0.714 | +0.2% | 0.714 | +0.2% |
| Simulation 5 | time to apogee (s) | 13.462 | 13.312 | -1.1% | 13.312 | -1.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.940 | 4.267 | +8.3% | 4.267 | +8.3% |
| Simulation 5 | ground-hit velocity (m/s) | 4.291 | 4.286 | -0.1% | 4.286 | -0.1% |
| Simulation 5 | flight time (s) | 87.043 | 116.050 | +33.3% | 116.059 | +33.3% |
| Simulation 6 | apogee (m) | 227.408 | 226.286 | -0.5% | 226.286 | -0.5% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 227.408 | 225.584 | -0.8% | 225.584 | -0.8% |
| Simulation 6 | max velocity (m/s) | 58.536 | 58.503 | -0.1% | 58.503 | -0.1% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.536 | 58.415 | -0.2% | 58.415 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.172 | -0.0% | 0.172 | -0.0% |
| Simulation 6 | time to apogee (s) | 7.310 | 7.305 | -0.1% | 7.305 | -0.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.915 | +0.0% | 18.915 | +0.0% |
| Simulation 6 | stability off rail (cal) | 4.865 | 5.211 | +7.1% | 5.211 | +7.1% |
| Simulation 6 | ground-hit velocity (m/s) | 4.080 | 4.091 | +0.3% | 4.091 | +0.3% |
| Simulation 6 | flight time (s) | 45.225 | 49.007 | +8.4% | 49.007 | +8.4% |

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
| Simulation 1 | flight time (s) | 63.853 | 76.370 | +19.6% | 76.350 | +19.6% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 2.104 | 0.000 | -100.0% | 2.149 | +2.2% |
| Simulation 1 | landing distance from the pad (m) | 96.643 | 106.970 | +10.7% | 125.143 | +29.5% |
| Simulation 2 | apogee (m) | 697.095 | 684.304 | -1.8% | 686.429 | -1.5% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 697.095 | 682.321 | -2.1% | 684.440 | -1.8% |
| Simulation 2 | max velocity (m/s) | 140.825 | 140.959 | +0.1% | 140.967 | +0.1% |
| Simulation 2 | max velocity (m/s), BS without the credit | 140.825 | 140.691 | -0.1% | 140.698 | -0.1% |
| Simulation 2 | max Mach | 0.414 | 0.415 | +0.2% | 0.415 | +0.1% |
| Simulation 2 | time to apogee (s) | 11.436 | 11.284 | -1.3% | 11.316 | -1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 29.138 | 29.212 | +0.3% | 29.212 | +0.3% |
| Simulation 2 | stability off rail (cal) | 3.362 | 4.655 | +38.4% | 3.933 | +17.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.166 | 4.631 | +11.2% | 4.631 | +11.2% |
| Simulation 2 | flight time (s) | 68.537 | 84.860 | +23.8% | 84.990 | +24.0% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 3.899 | 0.000 | -100.0% | 3.917 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 70.860 | 69.603 | -1.8% | 111.683 | +57.6% |
| Simulation 3 | apogee (m) | 2224.108 | 2183.785 | -1.8% | 2185.529 | -1.7% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 2224.108 | 2180.097 | -2.0% | 2181.831 | -1.9% |
| Simulation 3 | max velocity (m/s) | 388.627 | 384.393 | -1.1% | 384.410 | -1.1% |
| Simulation 3 | max velocity (m/s), BS without the credit | 388.627 | 383.559 | -1.3% | 383.575 | -1.3% |
| Simulation 3 | max Mach | 1.147 | 1.135 | -1.1% | 1.134 | -1.1% |
| Simulation 3 | time to apogee (s) | 17.376 | 17.155 | -1.3% | 17.168 | -1.2% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 53.757 | 54.008 | +0.5% | 54.008 | +0.5% |
| Simulation 3 | stability off rail (cal) | 2.734 | 3.622 | +32.5% | 3.213 | +17.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.475 | 4.860 | +8.6% | 4.860 | +8.6% |
| Simulation 3 | flight time (s) | 129.475 | 182.388 | +40.9% | 182.443 | +40.9% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 2.095 | 0.000 | -100.0% | 2.121 | +1.2% |
| Simulation 3 | landing distance from the pad (m) | 175.492 | 232.517 | +32.5% | 287.009 | +63.5% |
| Simulation 4 | apogee (m) | 897.617 | 881.521 | -1.8% | 881.947 | -1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 897.617 | 880.866 | -1.9% | 881.292 | -1.8% |
| Simulation 4 | max velocity (m/s) | 190.848 | 190.881 | +0.0% | 190.884 | +0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 190.848 | 190.750 | -0.1% | 190.754 | -0.0% |
| Simulation 4 | max Mach | 0.561 | 0.561 | +0.1% | 0.561 | +0.0% |
| Simulation 4 | time to apogee (s) | 12.221 | 12.038 | -1.5% | 12.044 | -1.4% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 62.646 | 63.153 | +0.8% | 63.153 | +0.8% |
| Simulation 4 | stability off rail (cal) | 3.745 | 4.537 | +21.1% | 4.184 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 4.286 | 4.677 | +9.1% | 4.677 | +9.1% |
| Simulation 4 | flight time (s) | 76.460 | 98.314 | +28.6% | 98.289 | +28.6% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 1.772 | 0.000 | -100.0% | 1.814 | +2.3% |
| Simulation 4 | landing distance from the pad (m) | 116.072 | 143.024 | +23.2% | 163.614 | +41.0% |
| Simulation 5 | apogee (m) | 1158.713 | 1144.001 | -1.3% | 1144.490 | -1.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1158.713 | 1143.031 | -1.4% | 1143.520 | -1.3% |
| Simulation 5 | max velocity (m/s) | 242.774 | 242.935 | +0.1% | 242.940 | +0.1% |
| Simulation 5 | max velocity (m/s), BS without the credit | 242.774 | 242.729 | -0.0% | 242.734 | -0.0% |
| Simulation 5 | max Mach | 0.714 | 0.714 | +0.1% | 0.714 | +0.1% |
| Simulation 5 | time to apogee (s) | 13.452 | 13.306 | -1.1% | 13.311 | -1.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 69.387 | 69.662 | +0.4% | 69.662 | +0.4% |
| Simulation 5 | stability off rail (cal) | 3.521 | 4.267 | +21.2% | 3.946 | +12.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.343 | 4.730 | +8.9% | 4.730 | +8.9% |
| Simulation 5 | flight time (s) | 86.846 | 116.118 | +33.7% | 116.097 | +33.7% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 1.602 | 0.000 | -100.0% | 1.645 | +2.7% |
| Simulation 5 | landing distance from the pad (m) | 135.188 | 172.556 | +27.6% | 196.990 | +45.7% |
| Simulation 6 | apogee (m) | 226.361 | 223.509 | -1.3% | 225.432 | -0.4% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 226.361 | 222.814 | -1.6% | 224.731 | -0.7% |
| Simulation 6 | max velocity (m/s) | 58.447 | 58.443 | -0.0% | 58.430 | -0.0% |
| Simulation 6 | max velocity (m/s), BS without the credit | 58.447 | 58.354 | -0.2% | 58.342 | -0.2% |
| Simulation 6 | max Mach | 0.172 | 0.173 | +0.2% | 0.172 | -0.0% |
| Simulation 6 | time to apogee (s) | 7.326 | 7.258 | -0.9% | 7.304 | -0.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 18.911 | 18.914 | +0.0% | 18.914 | +0.0% |
| Simulation 6 | stability off rail (cal) | 3.482 | 5.211 | +49.7% | 4.154 | +19.3% |
| Simulation 6 | ground-hit velocity (m/s) | 3.955 | 4.554 | +15.2% | 4.554 | +15.2% |
| Simulation 6 | flight time (s) | 44.905 | 48.950 | +9.0% | 49.093 | +9.3% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 5.947 | 0.000 | -100.0% | 6.036 | +1.5% |
| Simulation 6 | landing distance from the pad (m) | 44.022 | 30.069 | -31.7% | 58.261 | +32.3% |

# pods_powered

OpenRocket 23.09 — 2 stage(s); import warnings: 20.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Parachute kit, plastic, 12 in., PN 2263: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
- import: material "Polyethylene film, HDPE, 1.0 mil, bare" (0.0235 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Carpet Thread" (0.00033 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Nylon" (212.73036595434928 kg/m³) is not in the model's table: using Balsa (170) and scaling the part masses to match
- import: material "Fiber, bulk" (657 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Parachute, plastic, preassembled, 10 in., PN 2262: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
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
| 0.10 | 0.4830 \| 0.4840 | 0.0920 \| 0.0824 | 0.0796 \| 0.0411 | 0.6013 \| 0.7837 | 0.0006 \| 0.0209 | 1.2567 \| 1.4121 |
| 0.20 | 0.4816 \| 0.4826 | 0.0947 \| 0.0850 | 0.0822 \| 0.0411 | 0.6065 \| 0.7851 | 0.0008 \| 0.0218 | 1.2659 \| 1.4156 |
| 0.30 | 0.4792 \| 0.4801 | 0.0993 \| 0.0894 | 0.0865 \| 0.0412 | 0.6151 \| 0.7873 | 0.0010 \| 0.0226 | 1.2810 \| 1.4208 |
| 0.40 | 0.4758 \| 0.4768 | 0.1056 \| 0.0956 | 0.0925 \| 0.0414 | 0.6272 \| 0.7906 | 0.0012 \| 0.0235 | 1.3021 \| 1.4278 |
| 0.50 | 0.4714 \| 0.4724 | 0.1137 \| 0.1036 | 0.1001 \| 0.0416 | 0.6428 \| 0.7948 | 0.0013 \| 0.0245 | 1.3294 \| 1.4368 |
| 0.60 | 0.4661 \| 0.4671 | 0.1237 \| 0.1133 | 0.1095 \| 0.0418 | 0.6622 \| 0.8001 | 0.0014 \| 0.0262 | 1.3629 \| 1.4484 |
| 0.70 | 0.4598 \| 0.4608 | 0.1354 \| 0.1248 | 0.1206 \| 0.0421 | 0.6853 \| 0.8066 | 0.0016 \| 0.0279 | 1.4028 \| 1.4621 |
| 0.80 | 0.4526 \| 0.4535 | 0.1490 \| 0.1380 | 0.1334 \| 0.0424 | 0.7123 \| 0.8143 | 0.0017 \| 0.0297 | 1.4491 \| 1.4780 |
| 0.90 | 0.4444 \| 0.4453 | 0.1645 \| 0.1582 | 0.1479 \| 0.0428 | 0.7434 \| 0.8234 | 0.0019 \| 0.0316 | 1.5020 \| 1.5013 |
| 1.00 | 0.4207 \| 0.4216 | 0.1817 \| 0.2086 | 0.1642 \| 0.1358 | 0.7735 \| 0.9080 | 0.0021 \| 0.0344 | 1.5421 \| 1.7084 |
| 1.10 | 0.3971 \| 0.3979 | 0.2649 \| 0.2170 | 0.1492 \| 0.1423 | 0.7696 \| 1.0150 | 0.0023 \| 0.0373 | 1.5831 \| 1.8095 |
| 1.20 | 0.3840 \| 0.3848 | 0.2032 \| 0.2022 | 0.1368 \| 0.1455 | 0.7689 \| 1.0201 | 0.0025 \| 0.0402 | 1.4954 \| 1.7928 |
| 1.50 | 0.3441 \| 0.3448 | 0.1266 \| 0.1692 | 0.1094 \| 0.1213 | 0.7648 \| 0.9674 | 0.0031 \| 0.0384 | 1.3481 \| 1.6412 |
| 2.00 | 0.2811 \| 0.2817 | 0.0991 \| 0.1384 | 0.0821 \| 0.0938 | 0.7487 \| 0.8851 | 0.0042 \| 0.0309 | 1.2152 \| 1.4298 |
| 3.00 | 0.1846 \| 0.1849 | 0.0715 \| 0.1068 | 0.0547 \| 0.0582 | 0.7121 \| 0.7767 | 0.0069 \| 0.0290 | 1.0296 \| 1.1556 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Powered Pods with Recovery Devices | apogee (m) | 286.350 | 342.442 | +19.6% | 342.442 | +19.6% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 286.350 | 338.297 | +18.1% | 338.297 | +18.1% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.384 | 91.638 | -0.8% | 91.638 | -0.8% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.384 | 90.197 | -2.4% | 90.197 | -2.4% |
| Powered Pods with Recovery Devices | max Mach | 0.272 | 0.270 | -0.8% | 0.270 | -0.8% |
| Powered Pods with Recovery Devices | time to apogee (s) | 5.450 | 8.085 | +48.4% | 8.085 | +48.4% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 2.868 | 2.967 | +3.4% | 2.967 | +3.4% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.490 | 3.986 | -11.2% | 3.986 | -11.2% |
| Powered Pods with Recovery Devices | flight time (s) | 56.804 | 90.509 | +59.3% | 90.509 | +59.3% |
| Unpowered Pods | apogee (m) | 116.829 | 281.455 | +140.9% | 281.455 | +140.9% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 116.829 | 278.393 | +138.3% | 278.393 | +138.3% |
| Unpowered Pods | max velocity (m/s) | 77.201 | 83.302 | +7.9% | 83.302 | +7.9% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 77.201 | 82.221 | +6.5% | 82.221 | +6.5% |
| Unpowered Pods | max Mach | 0.227 | 0.245 | +8.0% | 0.245 | +8.0% |
| Unpowered Pods | time to apogee (s) | 2.810 | 7.740 | +175.4% | 7.740 | +175.4% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.198 | -1.6% | 15.198 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 3.805 | 3.889 | +2.2% | 3.889 | +2.2% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.549 | 3.986 | -12.4% | 3.986 | -12.4% |
| Unpowered Pods | flight time (s) | 22.979 | 74.352 | +223.6% | 74.352 | +223.6% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 130.994 | 212.540 | +62.3% | 212.540 | +62.3% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 130.994 | 210.612 | +60.8% | 210.612 | +60.8% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.423 | 72.035 | +42.9% | 72.035 | +42.9% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.423 | 71.344 | +41.5% | 71.344 | +41.5% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +42.9% | 0.212 | +42.9% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.417 | 6.571 | +21.3% | 6.571 | +21.3% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.627 | +21.0% | 21.627 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.883 | 2.440 | -50.0% | 2.440 | -50.0% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 3.986 | -24.5% | 3.986 | -24.5% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.744 | 59.439 | +99.8% | 59.439 | +99.8% |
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
| Powered Pods with Recovery Devices | apogee (m) | 249.967 | 263.940 | +5.6% | 338.329 | +35.3% |
| Powered Pods with Recovery Devices | apogee (m), BS without the exhaust base-drag credit | 249.967 | 260.549 | +4.2% | 334.224 | +33.7% |
| Powered Pods with Recovery Devices | max velocity (m/s) | 92.341 | 92.391 | +0.1% | 91.467 | -0.9% |
| Powered Pods with Recovery Devices | max velocity (m/s), BS without the credit | 92.341 | 90.903 | -1.6% | 90.024 | -2.5% |
| Powered Pods with Recovery Devices | max Mach | 0.273 | 0.275 | +1.1% | 0.270 | -0.9% |
| Powered Pods with Recovery Devices | time to apogee (s) | 4.336 | 7.129 | +64.4% | 8.089 | +86.6% |
| Powered Pods with Recovery Devices | rail-exit velocity (m/s, OR at 2 ms step) | 5.056 | 5.023 | -0.7% | 5.023 | -0.7% |
| Powered Pods with Recovery Devices | stability off rail (cal) | 1.190 | 2.967 | +149.4% | 1.490 | +25.2% |
| Powered Pods with Recovery Devices | ground-hit velocity (m/s) | 4.467 | 4.459 | -0.2% | 4.459 | -0.2% |
| Powered Pods with Recovery Devices | flight time (s) | 55.051 | 66.425 | +20.7% | 90.312 | +64.1% |
| Powered Pods with Recovery Devices | peak AoA in the 2 s after rail exit (deg) | 20.576 | 0.000 | -100.0% | 21.713 | +5.5% |
| Powered Pods with Recovery Devices | landing distance from the pad (m) | 82.153 | 166.700 | +102.9% | 107.618 | +31.0% |
| Unpowered Pods | apogee (m) | 282.260 | 272.872 | -3.3% | 277.967 | -1.5% |
| Unpowered Pods | apogee (m), BS without the exhaust base-drag credit | 282.260 | 269.874 | -4.4% | 274.932 | -2.6% |
| Unpowered Pods | max velocity (m/s) | 84.359 | 83.156 | -1.4% | 83.135 | -1.5% |
| Unpowered Pods | max velocity (m/s), BS without the credit | 84.359 | 82.068 | -2.7% | 82.051 | -2.7% |
| Unpowered Pods | max Mach | 0.249 | 0.246 | -1.2% | 0.245 | -1.4% |
| Unpowered Pods | time to apogee (s) | 7.281 | 7.611 | +4.5% | 7.745 | +6.4% |
| Unpowered Pods | rail-exit velocity (m/s, OR at 2 ms step) | 15.441 | 15.195 | -1.6% | 15.195 | -1.6% |
| Unpowered Pods | stability off rail (cal) | 2.999 | 3.889 | +29.6% | 3.327 | +10.9% |
| Unpowered Pods | ground-hit velocity (m/s) | 4.596 | 4.459 | -3.0% | 4.459 | -3.0% |
| Unpowered Pods | flight time (s) | 65.623 | 71.666 | +9.2% | 74.496 | +13.5% |
| Unpowered Pods | peak AoA in the 2 s after rail exit (deg) | 7.382 | 0.000 | -100.0% | 7.498 | +1.6% |
| Unpowered Pods | landing distance from the pad (m) | 75.190 | 41.887 | -44.3% | 84.171 | +11.9% |
| Sustainer Only [Turn Off Booster] | apogee (m) | 129.615 | 210.383 | +62.3% | 211.520 | +63.2% |
| Sustainer Only [Turn Off Booster] | apogee (m), BS without the exhaust base-drag credit | 129.615 | 208.465 | +60.8% | 209.595 | +61.7% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s) | 50.095 | 71.921 | +43.6% | 71.920 | +43.6% |
| Sustainer Only [Turn Off Booster] | max velocity (m/s), BS without the credit | 50.095 | 71.228 | +42.2% | 71.228 | +42.2% |
| Sustainer Only [Turn Off Booster] | max Mach | 0.148 | 0.212 | +43.4% | 0.212 | +43.3% |
| Sustainer Only [Turn Off Booster] | time to apogee (s) | 5.431 | 6.531 | +20.3% | 6.576 | +21.1% |
| Sustainer Only [Turn Off Booster] | rail-exit velocity (m/s, OR at 2 ms step) | 17.874 | 21.625 | +21.0% | 21.625 | +21.0% |
| Sustainer Only [Turn Off Booster] | stability off rail (cal) | 4.164 | 2.440 | -41.4% | 1.880 | -54.9% |
| Sustainer Only [Turn Off Booster] | ground-hit velocity (m/s) | 5.278 | 4.459 | -15.5% | 4.459 | -15.5% |
| Sustainer Only [Turn Off Booster] | flight time (s) | 29.797 | 59.171 | +98.6% | 59.395 | +99.3% |
| Sustainer Only [Turn Off Booster] | peak AoA in the 2 s after rail exit (deg) | 6.346 | 0.000 | -100.0% | 5.284 | -16.7% |
| Sustainer Only [Turn Off Booster] | landing distance from the pad (m) | 29.897 | 75.698 | +153.2% | 89.107 | +198.0% |
| BoosterOnly [Turn off Sustainer] | apogee (m) | 115.274 | 115.825 | +0.5% | 115.905 | +0.5% |
| BoosterOnly [Turn off Sustainer] | apogee (m), BS without the exhaust base-drag credit | 115.274 | 115.732 | +0.4% | 115.811 | +0.5% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s) | 52.581 | 50.968 | -3.1% | 50.946 | -3.1% |
| BoosterOnly [Turn off Sustainer] | max velocity (m/s), BS without the credit | 52.581 | 50.941 | -3.1% | 50.920 | -3.2% |
| BoosterOnly [Turn off Sustainer] | max Mach | 0.155 | 0.150 | -3.0% | 0.150 | -3.1% |
| BoosterOnly [Turn off Sustainer] | time to apogee (s) | 4.671 | 4.757 | +1.8% | 4.768 | +2.1% |
| BoosterOnly [Turn off Sustainer] | rail-exit velocity (m/s, OR at 2 ms step) | 31.062 | 30.463 | -1.9% | 30.463 | -1.9% |
| BoosterOnly [Turn off Sustainer] | stability off rail (cal) | 3.780 | 4.225 | +11.8% | 3.928 | +3.9% |
| BoosterOnly [Turn off Sustainer] | ground-hit velocity (m/s) | 4.570 | 35.865 | +684.7% | 35.645 | +679.9% |
| BoosterOnly [Turn off Sustainer] | flight time (s) | 30.104 | 10.147 | -66.3% | 10.607 | -64.8% |
| BoosterOnly [Turn off Sustainer] | peak AoA in the 2 s after rail exit (deg) | 3.664 | 0.000 | -100.0% | 3.756 | +2.5% |
| BoosterOnly [Turn off Sustainer] | landing distance from the pad (m) | 47.554 | 4.275 | -91.0% | 9.771 | -79.5% |

# pods_winglets

OpenRocket 23.09 — 1 stage(s); import warnings: 9.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Parachute kit, plastic, 12 in., PN 2263: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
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
| 0.10 | 0.2944 \| 0.2979 | 0.0425 \| 0.0404 | 0.1213 \| 0.0779 | 0.3270 \| 0.4224 | 0.0113 \| 0.0126 | 0.7965 \| 0.8512 |
| 0.20 | 0.2935 \| 0.2970 | 0.0438 \| 0.0417 | 0.1252 \| 0.0780 | 0.3310 \| 0.4224 | 0.0108 \| 0.0122 | 0.8044 \| 0.8514 |
| 0.30 | 0.2920 \| 0.2955 | 0.0460 \| 0.0439 | 0.1317 \| 0.0782 | 0.3379 \| 0.4225 | 0.0107 \| 0.0121 | 0.8183 \| 0.8523 |
| 0.40 | 0.2900 \| 0.2934 | 0.0490 \| 0.0469 | 0.1408 \| 0.0785 | 0.3480 \| 0.4227 | 0.0106 \| 0.0121 | 0.8384 \| 0.8536 |
| 0.50 | 0.2873 \| 0.2907 | 0.0529 \| 0.0508 | 0.1525 \| 0.0789 | 0.3619 \| 0.4229 | 0.0107 \| 0.0122 | 0.8652 \| 0.8555 |
| 0.60 | 0.2841 \| 0.2874 | 0.0577 \| 0.0556 | 0.1668 \| 0.0793 | 0.3805 \| 0.4231 | 0.0107 \| 0.0124 | 0.8998 \| 0.8578 |
| 0.70 | 0.2802 \| 0.2835 | 0.0633 \| 0.0612 | 0.1837 \| 0.0798 | 0.4063 \| 0.4235 | 0.0108 \| 0.0125 | 0.9443 \| 0.8607 |
| 0.80 | 0.2758 \| 0.2791 | 0.0698 \| 0.0678 | 0.2032 \| 0.0805 | 0.4448 \| 0.4240 | 0.0109 \| 0.0128 | 1.0045 \| 0.8640 |
| 0.90 | 0.2708 \| 0.2740 | 0.0772 \| 0.0956 | 0.2253 \| 0.0812 | 0.5181 \| 0.4246 | 0.0110 \| 0.0130 | 1.1024 \| 0.8884 |
| 1.00 | 0.2564 \| 0.2594 | 0.0854 \| 0.1922 | 0.2500 \| 0.2100 | 0.5079 \| 0.4638 | 0.0112 \| 0.0133 | 1.1109 \| 1.1387 |
| 1.10 | 0.2420 \| 0.2448 | 0.1764 \| 0.2176 | 0.2273 \| 0.2200 | 0.5068 \| 0.5127 | 0.0209 \| 0.0135 | 1.1733 \| 1.2086 |
| 1.20 | 0.2340 \| 0.2368 | 0.1204 \| 0.2066 | 0.2083 \| 0.2250 | 0.5080 \| 0.5091 | 0.0154 \| 0.0136 | 1.0861 \| 1.1910 |
| 1.50 | 0.2097 \| 0.2122 | 0.0565 \| 0.1854 | 0.1667 \| 0.1875 | 0.5075 \| 0.4697 | 0.0106 \| 0.0139 | 0.9510 \| 1.0687 |
| 2.00 | 0.1713 \| 0.1733 | 0.0423 \| 0.1684 | 0.1250 \| 0.1450 | 0.4976 \| 0.4141 | 0.0081 \| 0.0141 | 0.8443 \| 0.9149 |
| 3.00 | 0.1125 \| 0.1138 | 0.0282 \| 0.1491 | 0.0833 \| 0.0900 | 0.4724 \| 0.3467 | 0.0064 \| 0.0143 | 0.7028 \| 0.7139 |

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
| Simulation 1 | ground-hit velocity (m/s) | 4.288 | 3.707 | -13.6% | 3.707 | -13.6% |
| Simulation 1 | flight time (s) | 10.252 | 11.053 | +7.8% | 11.053 | +7.8% |
| Simulation 2 | apogee (m) | 90.589 | 89.668 | -1.0% | 89.668 | -1.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 90.589 | 89.226 | -1.5% | 89.226 | -1.5% |
| Simulation 2 | max velocity (m/s) | 45.701 | 46.113 | +0.9% | 46.113 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.701 | 45.921 | +0.5% | 45.921 | +0.5% |
| Simulation 2 | max Mach | 0.134 | 0.136 | +0.9% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.329 | 4.285 | -1.0% | 4.285 | -1.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.097 | +0.5% | 17.097 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.570 | 2.263 | -11.9% | 2.263 | -11.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.367 | 3.776 | -13.5% | 3.776 | -13.5% |
| Simulation 2 | flight time (s) | 24.981 | 27.720 | +11.0% | 27.720 | +11.0% |
| Simulation 3 | apogee (m) | 199.750 | 197.252 | -1.3% | 197.252 | -1.3% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 199.750 | 195.279 | -2.2% | 195.279 | -2.2% |
| Simulation 3 | max velocity (m/s) | 72.072 | 72.649 | +0.8% | 72.649 | +0.8% |
| Simulation 3 | max velocity (m/s), BS without the credit | 72.072 | 71.800 | -0.4% | 71.800 | -0.4% |
| Simulation 3 | max Mach | 0.212 | 0.214 | +0.8% | 0.214 | +0.8% |
| Simulation 3 | time to apogee (s) | 6.212 | 6.120 | -1.5% | 6.120 | -1.5% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.543 | +0.7% | 17.543 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.286 | 1.977 | -13.5% | 1.977 | -13.5% |
| Simulation 3 | ground-hit velocity (m/s) | 4.375 | 3.767 | -13.9% | 3.767 | -13.9% |
| Simulation 3 | flight time (s) | 51.412 | 57.809 | +12.4% | 57.809 | +12.4% |
| Simulation 4 | apogee (m) | 207.522 | 202.698 | -2.3% | 202.698 | -2.3% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 207.522 | 201.436 | -2.9% | 201.436 | -2.9% |
| Simulation 4 | max velocity (m/s) | 102.743 | 103.459 | +0.7% | 103.459 | +0.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.743 | 102.839 | +0.1% | 102.839 | +0.1% |
| Simulation 4 | max Mach | 0.302 | 0.304 | +0.7% | 0.304 | +0.7% |
| Simulation 4 | time to apogee (s) | 5.721 | 5.622 | -1.7% | 5.622 | -1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.058 | +0.8% | 17.058 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.276 | 1.961 | -13.8% | 1.961 | -13.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.449 | 3.794 | -14.7% | 3.794 | -14.7% |
| Simulation 4 | flight time (s) | 51.902 | 57.431 | +10.7% | 57.431 | +10.7% |
| Simulation 5 | apogee (m) | 245.724 | 240.210 | -2.2% | 240.210 | -2.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 245.724 | 238.593 | -2.9% | 238.594 | -2.9% |
| Simulation 5 | max velocity (m/s) | 127.071 | 128.074 | +0.8% | 128.074 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 127.071 | 127.187 | +0.1% | 127.187 | +0.1% |
| Simulation 5 | max Mach | 0.373 | 0.377 | +0.8% | 0.377 | +0.8% |
| Simulation 5 | time to apogee (s) | 5.964 | 5.833 | -2.2% | 5.833 | -2.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.632 | +0.9% | 19.632 | +0.9% |
| Simulation 5 | stability off rail (cal) | 2.177 | 1.865 | -14.4% | 1.865 | -14.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.361 | 3.791 | -13.1% | 3.791 | -13.1% |
| Simulation 5 | flight time (s) | 60.948 | 68.018 | +11.6% | 68.018 | +11.6% |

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
| Simulation 1 | ground-hit velocity (m/s) | 4.294 | 4.328 | +0.8% | 4.328 | +0.8% |
| Simulation 1 | flight time (s) | 10.242 | 10.953 | +6.9% | 11.174 | +9.1% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 8.299 | 0.000 | -100.0% | 8.363 | +0.8% |
| Simulation 1 | landing distance from the pad (m) | 12.423 | 11.030 | -11.2% | 14.398 | +15.9% |
| Simulation 2 | apogee (m) | 89.595 | 88.286 | -1.5% | 88.892 | -0.8% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 89.595 | 87.848 | -1.9% | 88.451 | -1.3% |
| Simulation 2 | max velocity (m/s) | 45.562 | 45.983 | +0.9% | 45.951 | +0.9% |
| Simulation 2 | max velocity (m/s), BS without the credit | 45.562 | 45.789 | +0.5% | 45.758 | +0.4% |
| Simulation 2 | max Mach | 0.135 | 0.136 | +1.1% | 0.136 | +0.9% |
| Simulation 2 | time to apogee (s) | 4.321 | 4.246 | -1.7% | 4.292 | -0.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.008 | 17.095 | +0.5% | 17.095 | +0.5% |
| Simulation 2 | stability off rail (cal) | 2.340 | 2.263 | -3.3% | 2.138 | -8.6% |
| Simulation 2 | ground-hit velocity (m/s) | 4.362 | 4.388 | +0.6% | 4.388 | +0.6% |
| Simulation 2 | flight time (s) | 24.870 | 27.393 | +10.1% | 27.692 | +11.3% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.362 | 0.000 | -100.0% | 7.449 | +1.2% |
| Simulation 2 | landing distance from the pad (m) | 35.133 | 34.444 | -2.0% | 41.898 | +19.3% |
| Simulation 3 | apogee (m) | 197.088 | 193.327 | -1.9% | 195.004 | -1.1% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 197.088 | 191.377 | -2.9% | 193.045 | -2.1% |
| Simulation 3 | max velocity (m/s) | 71.858 | 72.452 | +0.8% | 72.449 | +0.8% |
| Simulation 3 | max velocity (m/s), BS without the credit | 71.858 | 71.599 | -0.4% | 71.598 | -0.4% |
| Simulation 3 | max Mach | 0.212 | 0.214 | +1.0% | 0.214 | +0.8% |
| Simulation 3 | time to apogee (s) | 6.206 | 6.048 | -2.5% | 6.122 | -1.4% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 17.423 | 17.540 | +0.7% | 17.540 | +0.7% |
| Simulation 3 | stability off rail (cal) | 2.060 | 1.977 | -4.0% | 1.856 | -9.9% |
| Simulation 3 | ground-hit velocity (m/s) | 4.389 | 4.380 | -0.2% | 4.380 | -0.2% |
| Simulation 3 | flight time (s) | 50.903 | 56.731 | +11.4% | 57.346 | +12.7% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 7.265 | 0.000 | -100.0% | 7.262 | -0.0% |
| Simulation 3 | landing distance from the pad (m) | 70.129 | 72.671 | +3.6% | 87.027 | +24.1% |
| Simulation 4 | apogee (m) | 206.092 | 199.585 | -3.2% | 201.416 | -2.3% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 206.092 | 198.335 | -3.8% | 200.158 | -2.9% |
| Simulation 4 | max velocity (m/s) | 102.602 | 103.294 | +0.7% | 103.302 | +0.7% |
| Simulation 4 | max velocity (m/s), BS without the credit | 102.602 | 102.672 | +0.1% | 102.680 | +0.1% |
| Simulation 4 | max Mach | 0.302 | 0.305 | +0.8% | 0.304 | +0.7% |
| Simulation 4 | time to apogee (s) | 5.728 | 5.568 | -2.8% | 5.630 | -1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.928 | 17.056 | +0.8% | 17.056 | +0.8% |
| Simulation 4 | stability off rail (cal) | 2.054 | 1.961 | -4.5% | 1.836 | -10.6% |
| Simulation 4 | ground-hit velocity (m/s) | 4.479 | 4.403 | -1.7% | 4.403 | -1.7% |
| Simulation 4 | flight time (s) | 51.703 | 56.473 | +9.2% | 57.366 | +11.0% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 7.147 | 0.000 | -100.0% | 7.466 | +4.5% |
| Simulation 4 | landing distance from the pad (m) | 81.475 | 75.883 | -6.9% | 96.207 | +18.1% |
| Simulation 5 | apogee (m) | 244.494 | 237.574 | -2.8% | 239.098 | -2.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 244.494 | 235.969 | -3.5% | 237.487 | -2.9% |
| Simulation 5 | max velocity (m/s) | 126.905 | 127.921 | +0.8% | 127.934 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 126.905 | 127.032 | +0.1% | 127.045 | +0.1% |
| Simulation 5 | max Mach | 0.374 | 0.377 | +0.9% | 0.377 | +0.8% |
| Simulation 5 | time to apogee (s) | 5.957 | 5.792 | -2.8% | 5.840 | -2.0% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 19.457 | 19.631 | +0.9% | 19.631 | +0.9% |
| Simulation 5 | stability off rail (cal) | 1.975 | 1.865 | -5.6% | 1.755 | -11.2% |
| Simulation 5 | ground-hit velocity (m/s) | 4.503 | 4.401 | -2.3% | 4.401 | -2.3% |
| Simulation 5 | flight time (s) | 60.829 | 67.269 | +10.6% | 67.986 | +11.8% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.450 | 0.000 | -100.0% | 6.496 | +0.7% |
| Simulation 5 | landing distance from the pad (m) | 102.571 | 102.832 | +0.3% | 121.006 | +18.0% |

# simple_conical_nose

OpenRocket 23.09 — 1 stage(s); import warnings: 1.

- import: Parachute: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [A8-3] | 0.062 | 0.061 | -1.2% | 0.2568 | 0.2557 | -0.042 | 0.058 | 0.058 | 0.2502 | 0.2490 |
| [B4-4] | 0.064 | 0.064 | -1.1% | 0.2614 | 0.2604 | -0.038 | 0.058 | 0.058 | 0.2499 | 0.2487 |
| [C6-3] | 0.069 | 0.068 | -1.1% | 0.2682 | 0.2674 | -0.033 | 0.058 | 0.057 | 0.2486 | 0.2474 |
| [C6-5] | 0.069 | 0.068 | -1.1% | 0.2682 | 0.2674 | -0.033 | 0.058 | 0.057 | 0.2486 | 0.2474 |
| [C6-7] | 0.069 | 0.068 | -1.1% | 0.2682 | 0.2674 | -0.033 | 0.058 | 0.057 | 0.2486 | 0.2474 |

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
| 0.10 | 0.3090 \| 0.3177 | 0.0123 \| 0.0126 | 0.1213 \| 0.0710 | 0.1322 \| 0.1995 | 0.0389 \| 0.0329 | 0.6137 \| 0.6337 |
| 0.20 | 0.3081 \| 0.3167 | 0.0123 \| 0.0126 | 0.1252 \| 0.0711 | 0.1354 \| 0.2006 | 0.0385 \| 0.0324 | 0.6195 \| 0.6335 |
| 0.30 | 0.3065 \| 0.3151 | 0.0123 \| 0.0126 | 0.1317 \| 0.0713 | 0.1409 \| 0.2026 | 0.0388 \| 0.0325 | 0.6302 \| 0.6341 |
| 0.40 | 0.3044 \| 0.3129 | 0.0123 \| 0.0126 | 0.1408 \| 0.0715 | 0.1493 \| 0.2056 | 0.0393 \| 0.0329 | 0.6461 \| 0.6355 |
| 0.50 | 0.3016 \| 0.3100 | 0.0123 \| 0.0126 | 0.1525 \| 0.0718 | 0.1616 \| 0.2097 | 0.0401 \| 0.0334 | 0.6681 \| 0.6377 |
| 0.60 | 0.2982 \| 0.3065 | 0.0125 \| 0.0126 | 0.1668 \| 0.0722 | 0.1795 \| 0.2156 | 0.0411 \| 0.0341 | 0.6981 \| 0.6411 |
| 0.70 | 0.2942 \| 0.3024 | 0.0138 \| 0.0126 | 0.1837 \| 0.0727 | 0.2067 \| 0.2237 | 0.0423 \| 0.0350 | 0.7407 \| 0.6465 |
| 0.80 | 0.2895 \| 0.2976 | 0.0197 \| 0.0126 | 0.2032 \| 0.0733 | 0.2529 \| 0.2351 | 0.0437 \| 0.0361 | 0.8091 \| 0.6547 |
| 0.90 | 0.2843 \| 0.2922 | 0.0433 \| 0.0227 | 0.2253 \| 0.0740 | 0.3552 \| 0.2517 | 0.0454 \| 0.0373 | 0.9535 \| 0.6780 |
| 1.00 | 0.2691 \| 0.2767 | 0.1240 \| 0.0720 | 0.2500 \| 0.2100 | 0.3163 \| 0.2917 | 0.0473 \| 0.0387 | 1.0068 \| 0.8891 |
| 1.10 | 0.2540 \| 0.2611 | 0.1922 \| 0.0979 | 0.2273 \| 0.2200 | 0.3180 \| 0.3555 | 0.0619 \| 0.0394 | 1.0534 \| 0.9739 |
| 1.20 | 0.2457 \| 0.2525 | 0.1524 \| 0.0859 | 0.2083 \| 0.2250 | 0.3210 \| 0.4161 | 0.0550 \| 0.0400 | 0.9823 \| 1.0195 |
| 1.50 | 0.2202 \| 0.2263 | 0.0878 \| 0.0712 | 0.1667 \| 0.1875 | 0.3245 \| 0.3699 | 0.0499 \| 0.0414 | 0.8490 \| 0.8963 |
| 2.00 | 0.1798 \| 0.1849 | 0.0681 \| 0.0604 | 0.1250 \| 0.1450 | 0.3203 \| 0.3548 | 0.0479 \| 0.0426 | 0.7412 \| 0.7877 |
| 3.00 | 0.1181 \| 0.1214 | 0.0542 \| 0.0502 | 0.0833 \| 0.0900 | 0.3046 \| 0.3236 | 0.0464 \| 0.0434 | 0.6067 \| 0.6286 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 55.273 | 56.307 | +1.9% | 56.307 | +1.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 55.273 | 56.166 | +1.6% | 56.166 | +1.6% |
| Simulation 1 | max velocity (m/s) | 30.819 | 31.397 | +1.9% | 31.397 | +1.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.819 | 31.344 | +1.7% | 31.344 | +1.7% |
| Simulation 1 | max Mach | 0.091 | 0.092 | +1.9% | 0.092 | +1.9% |
| Simulation 1 | time to apogee (s) | 3.569 | 3.613 | +1.2% | 3.613 | +1.2% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.785 | +0.7% | 15.785 | +0.7% |
| Simulation 1 | stability off rail (cal) | 2.769 | 3.025 | +9.2% | 3.025 | +9.2% |
| Simulation 1 | ground-hit velocity (m/s) | 4.056 | 3.689 | -9.0% | 3.689 | -9.0% |
| Simulation 1 | flight time (s) | 17.426 | 18.331 | +5.2% | 18.331 | +5.2% |
| Simulation 2 | apogee (m) | 143.814 | 145.861 | +1.4% | 145.861 | +1.4% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 143.814 | 145.136 | +0.9% | 145.136 | +0.9% |
| Simulation 2 | max velocity (m/s) | 55.671 | 56.758 | +2.0% | 56.758 | +2.0% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.671 | 56.525 | +1.5% | 56.525 | +1.5% |
| Simulation 2 | max Mach | 0.164 | 0.167 | +2.0% | 0.167 | +2.0% |
| Simulation 2 | time to apogee (s) | 5.331 | 5.485 | +2.9% | 5.485 | +2.9% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.148 | +0.9% | 18.148 | +0.9% |
| Simulation 2 | stability off rail (cal) | 2.588 | 2.842 | +9.8% | 2.842 | +9.8% |
| Simulation 2 | ground-hit velocity (m/s) | 4.134 | 3.684 | -10.9% | 3.684 | -10.9% |
| Simulation 2 | flight time (s) | 40.891 | 45.202 | +10.5% | 45.202 | +10.5% |
| Simulation 3 - too short delay | apogee (m) | 288.033 | 295.115 | +2.5% | 295.115 | +2.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 288.033 | 292.738 | +1.6% | 292.738 | +1.6% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.510 | 101.101 | +2.6% | 101.101 | +2.6% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.510 | 100.041 | +1.6% | 100.041 | +1.6% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.297 | +2.7% | 0.297 | +2.7% |
| Simulation 3 - too short delay | time to apogee (s) | 5.492 | 5.542 | +0.9% | 5.542 | +0.9% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.968 | +1.1% | 17.968 | +1.1% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.292 | 2.540 | +10.8% | 2.540 | +10.8% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.063 | 3.665 | -9.8% | 3.665 | -9.8% |
| Simulation 3 - too short delay | flight time (s) | 76.460 | 85.765 | +12.2% | 85.765 | +12.2% |
| Simulation 4 | apogee (m) | 327.388 | 332.271 | +1.5% | 332.271 | +1.5% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 327.388 | 329.316 | +0.6% | 329.316 | +0.6% |
| Simulation 4 | max velocity (m/s) | 98.510 | 101.101 | +2.6% | 101.101 | +2.6% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.510 | 100.041 | +1.6% | 100.041 | +1.6% |
| Simulation 4 | max Mach | 0.290 | 0.297 | +2.7% | 0.297 | +2.7% |
| Simulation 4 | time to apogee (s) | 7.336 | 7.457 | +1.7% | 7.457 | +1.7% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.968 | +1.1% | 17.968 | +1.1% |
| Simulation 4 | stability off rail (cal) | 2.292 | 2.540 | +10.8% | 2.540 | +10.8% |
| Simulation 4 | ground-hit velocity (m/s) | 4.018 | 3.665 | -8.8% | 3.665 | -8.8% |
| Simulation 4 | flight time (s) | 87.990 | 97.668 | +11.0% | 97.668 | +11.0% |
| Simulation 5 | apogee (m) | 330.640 | 334.420 | +1.1% | 334.420 | +1.1% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 330.640 | 331.272 | +0.2% | 331.272 | +0.2% |
| Simulation 5 | max velocity (m/s) | 98.510 | 101.101 | +2.6% | 101.101 | +2.6% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.510 | 100.041 | +1.6% | 100.041 | +1.6% |
| Simulation 5 | max Mach | 0.290 | 0.297 | +2.7% | 0.297 | +2.7% |
| Simulation 5 | time to apogee (s) | 7.860 | 7.844 | -0.2% | 7.844 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.968 | +1.1% | 17.968 | +1.1% |
| Simulation 5 | stability off rail (cal) | 2.292 | 2.540 | +10.8% | 2.540 | +10.8% |
| Simulation 5 | ground-hit velocity (m/s) | 4.035 | 3.665 | -9.2% | 3.665 | -9.2% |
| Simulation 5 | flight time (s) | 88.651 | 97.480 | +10.0% | 97.480 | +10.0% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 54.723 | 55.653 | +1.7% | 55.936 | +2.2% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 54.723 | 55.512 | +1.4% | 55.794 | +2.0% |
| Simulation 1 | max velocity (m/s) | 30.794 | 31.317 | +1.7% | 31.304 | +1.7% |
| Simulation 1 | max velocity (m/s), BS without the credit | 30.794 | 31.264 | +1.5% | 31.250 | +1.5% |
| Simulation 1 | max Mach | 0.091 | 0.093 | +1.9% | 0.092 | +1.6% |
| Simulation 1 | time to apogee (s) | 3.594 | 3.590 | -0.1% | 3.612 | +0.5% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.679 | 15.784 | +0.7% | 15.784 | +0.7% |
| Simulation 1 | stability off rail (cal) | 2.140 | 3.025 | +41.3% | 2.571 | +20.1% |
| Simulation 1 | ground-hit velocity (m/s) | 4.002 | 4.196 | +4.9% | 4.196 | +4.9% |
| Simulation 1 | flight time (s) | 17.311 | 18.798 | +8.6% | 18.754 | +8.3% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.023 | 0.000 | -100.0% | 7.221 | +2.8% |
| Simulation 1 | landing distance from the pad (m) | 22.134 | 19.709 | -11.0% | 24.180 | +9.2% |
| Simulation 2 | apogee (m) | 142.582 | 144.032 | +1.0% | 144.845 | +1.6% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 142.582 | 143.318 | +0.5% | 144.126 | +1.1% |
| Simulation 2 | max velocity (m/s) | 55.677 | 56.665 | +1.8% | 56.649 | +1.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 55.677 | 56.431 | +1.4% | 56.415 | +1.3% |
| Simulation 2 | max Mach | 0.164 | 0.167 | +1.9% | 0.167 | +1.8% |
| Simulation 2 | time to apogee (s) | 5.306 | 5.410 | +1.9% | 5.444 | +2.6% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.989 | 18.147 | +0.9% | 18.147 | +0.9% |
| Simulation 2 | stability off rail (cal) | 2.020 | 2.842 | +40.7% | 2.441 | +20.9% |
| Simulation 2 | ground-hit velocity (m/s) | 4.043 | 4.192 | +3.7% | 4.192 | +3.7% |
| Simulation 2 | flight time (s) | 40.596 | 44.674 | +10.0% | 44.917 | +10.6% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.318 | 0.000 | -100.0% | 6.289 | -0.5% |
| Simulation 2 | landing distance from the pad (m) | 57.353 | 56.665 | -1.2% | 65.399 | +14.0% |
| Simulation 3 - too short delay | apogee (m) | 286.374 | 291.888 | +1.9% | 293.537 | +2.5% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 286.374 | 289.522 | +1.1% | 291.164 | +1.7% |
| Simulation 3 - too short delay | max velocity (m/s) | 98.563 | 100.980 | +2.5% | 100.979 | +2.5% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 98.563 | 99.917 | +1.4% | 99.917 | +1.4% |
| Simulation 3 - too short delay | max Mach | 0.290 | 0.298 | +2.6% | 0.298 | +2.5% |
| Simulation 3 - too short delay | time to apogee (s) | 5.456 | 5.524 | +1.3% | 5.533 | +1.4% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.967 | +1.1% | 17.967 | +1.1% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.729 | 2.540 | +46.9% | 2.136 | +23.5% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.060 | 4.175 | +2.8% | 4.175 | +2.8% |
| Simulation 3 - too short delay | flight time (s) | 76.094 | 84.885 | +11.6% | 85.335 | +12.1% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.352 | +0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 118.542 | 119.972 | +1.2% | 136.060 | +14.8% |
| Simulation 4 | apogee (m) | 324.983 | 327.408 | +0.7% | 329.916 | +1.5% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 324.983 | 324.461 | -0.2% | 326.964 | +0.6% |
| Simulation 4 | max velocity (m/s) | 98.631 | 100.980 | +2.4% | 100.979 | +2.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 98.631 | 99.917 | +1.3% | 99.917 | +1.3% |
| Simulation 4 | max Mach | 0.291 | 0.298 | +2.5% | 0.298 | +2.4% |
| Simulation 4 | time to apogee (s) | 7.313 | 7.358 | +0.6% | 7.403 | +1.2% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.967 | +1.1% | 17.967 | +1.1% |
| Simulation 4 | stability off rail (cal) | 1.729 | 2.540 | +46.9% | 2.136 | +23.5% |
| Simulation 4 | ground-hit velocity (m/s) | 4.138 | 4.175 | +0.9% | 4.175 | +0.9% |
| Simulation 4 | flight time (s) | 87.381 | 96.286 | +10.2% | 96.996 | +11.0% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.352 | +0.3% |
| Simulation 4 | landing distance from the pad (m) | 129.717 | 126.611 | -2.4% | 148.123 | +14.2% |
| Simulation 5 | apogee (m) | 328.170 | 329.504 | +0.4% | 332.160 | +1.2% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 328.170 | 326.387 | -0.5% | 329.025 | +0.3% |
| Simulation 5 | max velocity (m/s) | 98.500 | 100.980 | +2.5% | 100.979 | +2.5% |
| Simulation 5 | max velocity (m/s), BS without the credit | 98.500 | 99.917 | +1.4% | 99.917 | +1.4% |
| Simulation 5 | max Mach | 0.290 | 0.298 | +2.6% | 0.298 | +2.5% |
| Simulation 5 | time to apogee (s) | 7.853 | 7.776 | -1.0% | 7.838 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.771 | 17.967 | +1.1% | 17.967 | +1.1% |
| Simulation 5 | stability off rail (cal) | 1.729 | 2.540 | +46.9% | 2.136 | +23.5% |
| Simulation 5 | ground-hit velocity (m/s) | 4.059 | 4.175 | +2.9% | 4.175 | +2.9% |
| Simulation 5 | flight time (s) | 88.233 | 96.061 | +8.9% | 96.985 | +9.9% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.331 | 0.000 | -100.0% | 6.352 | +0.3% |
| Simulation 5 | landing distance from the pad (m) | 122.635 | 113.296 | -7.6% | 140.172 | +14.3% |

# simple_model_rocket

OpenRocket 23.09 — 1 stage(s); import warnings: 1.

- import: Parachute: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [A8-3] | 0.065 | 0.064 | -1.1% | 0.2480 | 0.2469 | -0.043 | 0.061 | 0.060 | 0.2412 | 0.2400 |
| [B4-4] | 0.067 | 0.066 | -1.1% | 0.2527 | 0.2517 | -0.040 | 0.061 | 0.060 | 0.2409 | 0.2397 |
| [C6-3] | 0.071 | 0.071 | -1.0% | 0.2598 | 0.2590 | -0.034 | 0.060 | 0.060 | 0.2396 | 0.2383 |
| [C6-5] | 0.071 | 0.071 | -1.0% | 0.2598 | 0.2590 | -0.034 | 0.060 | 0.060 | 0.2396 | 0.2383 |
| [C6-7] | 0.071 | 0.071 | -1.0% | 0.2598 | 0.2590 | -0.034 | 0.060 | 0.060 | 0.2396 | 0.2383 |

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
| 0.10 | 0.3239 \| 0.3330 | 0.0012 \| 0.0000 | 0.1213 \| 0.0693 | 0.1322 \| 0.1995 | 0.0389 \| 0.0329 | 0.6176 \| 0.6347 |
| 0.20 | 0.3230 \| 0.3320 | 0.0012 \| 0.0000 | 0.1252 \| 0.0694 | 0.1354 \| 0.2006 | 0.0385 \| 0.0324 | 0.6233 \| 0.6345 |
| 0.30 | 0.3213 \| 0.3303 | 0.0012 \| 0.0000 | 0.1317 \| 0.0696 | 0.1409 \| 0.2026 | 0.0388 \| 0.0325 | 0.6339 \| 0.6351 |
| 0.40 | 0.3191 \| 0.3280 | 0.0012 \| 0.0000 | 0.1408 \| 0.0698 | 0.1493 \| 0.2056 | 0.0393 \| 0.0329 | 0.6497 \| 0.6363 |
| 0.50 | 0.3161 \| 0.3250 | 0.0012 \| 0.0000 | 0.1525 \| 0.0702 | 0.1616 \| 0.2097 | 0.0401 \| 0.0334 | 0.6716 \| 0.6383 |
| 0.60 | 0.3126 \| 0.3213 | 0.0012 \| 0.0000 | 0.1668 \| 0.0706 | 0.1795 \| 0.2156 | 0.0411 \| 0.0341 | 0.7012 \| 0.6416 |
| 0.70 | 0.3084 \| 0.3170 | 0.0012 \| 0.0000 | 0.1837 \| 0.0710 | 0.2067 \| 0.2237 | 0.0423 \| 0.0350 | 0.7423 \| 0.6467 |
| 0.80 | 0.3035 \| 0.3120 | 0.0012 \| 0.0000 | 0.2032 \| 0.0716 | 0.2529 \| 0.2351 | 0.0437 \| 0.0361 | 0.8046 \| 0.6547 |
| 0.90 | 0.2980 \| 0.3063 | 0.0012 \| 0.0068 | 0.2253 \| 0.0723 | 0.3552 \| 0.2517 | 0.0454 \| 0.0373 | 0.9252 \| 0.6743 |
| 1.00 | 0.2821 \| 0.2900 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.3163 \| 0.2917 | 0.0473 \| 0.0387 | 0.8970 \| 0.8800 |
| 1.10 | 0.2663 \| 0.2737 | 0.0752 \| 0.0743 | 0.2273 \| 0.2200 | 0.3180 \| 0.3555 | 0.0619 \| 0.0394 | 0.9486 \| 0.9629 |
| 1.20 | 0.2575 \| 0.2647 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.3210 \| 0.4161 | 0.0550 \| 0.0400 | 0.8798 \| 1.0168 |
| 1.50 | 0.2308 \| 0.2372 | 0.0006 \| 0.0656 | 0.1667 \| 0.1875 | 0.3245 \| 0.3699 | 0.0499 \| 0.0414 | 0.7724 \| 0.9016 |
| 2.00 | 0.1885 \| 0.1938 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.3203 \| 0.3548 | 0.0479 \| 0.0426 | 0.6821 \| 0.7968 |
| 3.00 | 0.1238 \| 0.1272 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.3046 \| 0.3236 | 0.0464 \| 0.0434 | 0.5583 \| 0.6393 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 51.111 | 52.095 | +1.9% | 52.095 | +1.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 51.111 | 51.978 | +1.7% | 51.978 | +1.7% |
| Simulation 1 | max velocity (m/s) | 29.334 | 29.809 | +1.6% | 29.809 | +1.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.334 | 29.764 | +1.5% | 29.764 | +1.5% |
| Simulation 1 | max Mach | 0.086 | 0.088 | +1.6% | 0.088 | +1.6% |
| Simulation 1 | time to apogee (s) | 3.480 | 3.499 | +0.5% | 3.499 | +0.5% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.463 | +1.2% | 15.463 | +1.2% |
| Simulation 1 | stability off rail (cal) | 2.991 | 3.277 | +9.6% | 3.277 | +9.6% |
| Simulation 1 | ground-hit velocity (m/s) | 4.127 | 3.769 | -8.7% | 3.769 | -8.7% |
| Simulation 1 | flight time (s) | 15.999 | 16.977 | +6.1% | 16.977 | +6.1% |
| Simulation 2 | apogee (m) | 136.516 | 138.538 | +1.5% | 138.538 | +1.5% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 136.516 | 137.899 | +1.0% | 137.899 | +1.0% |
| Simulation 2 | max velocity (m/s) | 53.307 | 54.222 | +1.7% | 54.222 | +1.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.307 | 54.022 | +1.3% | 54.022 | +1.3% |
| Simulation 2 | max Mach | 0.157 | 0.159 | +1.7% | 0.159 | +1.7% |
| Simulation 2 | time to apogee (s) | 5.317 | 5.405 | +1.7% | 5.405 | +1.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.740 | +1.0% | 17.740 | +1.0% |
| Simulation 2 | stability off rail (cal) | 2.808 | 3.089 | +10.0% | 3.089 | +10.0% |
| Simulation 2 | ground-hit velocity (m/s) | 4.099 | 3.764 | -8.2% | 3.764 | -8.2% |
| Simulation 2 | flight time (s) | 38.325 | 42.346 | +10.5% | 42.346 | +10.5% |
| Simulation 3 - too short delay | apogee (m) | 280.501 | 287.695 | +2.6% | 287.695 | +2.6% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 280.501 | 285.543 | +1.8% | 285.543 | +1.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.334 | 97.663 | +2.4% | 97.663 | +2.4% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.334 | 96.728 | +1.5% | 96.728 | +1.5% |
| Simulation 3 - too short delay | max Mach | 0.280 | 0.287 | +2.5% | 0.287 | +2.5% |
| Simulation 3 - too short delay | time to apogee (s) | 5.441 | 5.553 | +2.1% | 5.553 | +2.1% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.521 | +0.7% | 17.521 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 2.498 | 2.776 | +11.1% | 2.776 | +11.1% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.122 | 3.746 | -9.1% | 3.746 | -9.1% |
| Simulation 3 - too short delay | flight time (s) | 73.099 | 82.102 | +12.3% | 82.102 | +12.3% |
| Simulation 4 | apogee (m) | 319.372 | 324.640 | +1.6% | 324.640 | +1.6% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 319.372 | 321.936 | +0.8% | 321.936 | +0.8% |
| Simulation 4 | max velocity (m/s) | 95.334 | 97.663 | +2.4% | 97.663 | +2.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 95.334 | 96.728 | +1.5% | 96.728 | +1.5% |
| Simulation 4 | max Mach | 0.280 | 0.287 | +2.5% | 0.287 | +2.5% |
| Simulation 4 | time to apogee (s) | 7.346 | 7.464 | +1.6% | 7.464 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.521 | +0.7% | 17.521 | +0.7% |
| Simulation 4 | stability off rail (cal) | 2.498 | 2.776 | +11.1% | 2.776 | +11.1% |
| Simulation 4 | ground-hit velocity (m/s) | 4.231 | 3.746 | -11.5% | 3.746 | -11.5% |
| Simulation 4 | flight time (s) | 84.253 | 93.733 | +11.3% | 93.733 | +11.3% |
| Simulation 5 | apogee (m) | 322.470 | 326.744 | +1.3% | 326.744 | +1.3% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 322.470 | 323.856 | +0.4% | 323.856 | +0.4% |
| Simulation 5 | max velocity (m/s) | 95.334 | 97.663 | +2.4% | 97.663 | +2.4% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.334 | 96.728 | +1.5% | 96.728 | +1.5% |
| Simulation 5 | max Mach | 0.280 | 0.287 | +2.5% | 0.287 | +2.5% |
| Simulation 5 | time to apogee (s) | 7.859 | 7.843 | -0.2% | 7.843 | -0.2% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.521 | +0.7% | 17.521 | +0.7% |
| Simulation 5 | stability off rail (cal) | 2.498 | 2.776 | +11.1% | 2.776 | +11.1% |
| Simulation 5 | ground-hit velocity (m/s) | 4.057 | 3.746 | -7.7% | 3.746 | -7.7% |
| Simulation 5 | flight time (s) | 84.844 | 93.541 | +10.3% | 93.541 | +10.3% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 50.564 | 51.477 | +1.8% | 51.733 | +2.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 50.564 | 51.360 | +1.6% | 51.614 | +2.1% |
| Simulation 1 | max velocity (m/s) | 29.236 | 29.730 | +1.7% | 29.713 | +1.6% |
| Simulation 1 | max velocity (m/s), BS without the credit | 29.236 | 29.684 | +1.5% | 29.667 | +1.5% |
| Simulation 1 | max Mach | 0.086 | 0.088 | +1.9% | 0.088 | +1.6% |
| Simulation 1 | time to apogee (s) | 3.461 | 3.477 | +0.5% | 3.498 | +1.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 15.272 | 15.462 | +1.2% | 15.462 | +1.2% |
| Simulation 1 | stability off rail (cal) | 2.284 | 3.277 | +43.5% | 2.772 | +21.3% |
| Simulation 1 | ground-hit velocity (m/s) | 4.071 | 4.267 | +4.8% | 4.267 | +4.8% |
| Simulation 1 | flight time (s) | 15.894 | 17.204 | +8.2% | 17.196 | +8.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 7.298 | 0.000 | -100.0% | 7.370 | +1.0% |
| Simulation 1 | landing distance from the pad (m) | 19.372 | 16.920 | -12.7% | 21.301 | +10.0% |
| Simulation 2 | apogee (m) | 135.297 | 136.749 | +1.1% | 137.547 | +1.7% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 135.297 | 136.119 | +0.6% | 136.913 | +1.2% |
| Simulation 2 | max velocity (m/s) | 53.202 | 54.130 | +1.7% | 54.112 | +1.7% |
| Simulation 2 | max velocity (m/s), BS without the credit | 53.202 | 53.929 | +1.4% | 53.911 | +1.3% |
| Simulation 2 | max Mach | 0.157 | 0.160 | +1.9% | 0.160 | +1.7% |
| Simulation 2 | time to apogee (s) | 5.263 | 5.348 | +1.6% | 5.379 | +2.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.563 | 17.739 | +1.0% | 17.739 | +1.0% |
| Simulation 2 | stability off rail (cal) | 2.188 | 3.089 | +41.1% | 2.640 | +20.6% |
| Simulation 2 | ground-hit velocity (m/s) | 4.171 | 4.263 | +2.2% | 4.263 | +2.2% |
| Simulation 2 | flight time (s) | 38.024 | 41.875 | +10.1% | 42.104 | +10.7% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.265 | 0.000 | -100.0% | 6.433 | +2.7% |
| Simulation 2 | landing distance from the pad (m) | 52.243 | 50.874 | -2.6% | 59.489 | +13.9% |
| Simulation 3 - too short delay | apogee (m) | 278.782 | 284.316 | +2.0% | 286.046 | +2.6% |
| Simulation 3 - too short delay | apogee (m), BS without the exhaust base-drag credit | 278.782 | 282.174 | +1.2% | 283.897 | +1.8% |
| Simulation 3 - too short delay | max velocity (m/s) | 95.314 | 97.546 | +2.3% | 97.541 | +2.3% |
| Simulation 3 - too short delay | max velocity (m/s), BS without the credit | 95.314 | 96.608 | +1.4% | 96.604 | +1.4% |
| Simulation 3 - too short delay | max Mach | 0.281 | 0.288 | +2.5% | 0.288 | +2.4% |
| Simulation 3 - too short delay | time to apogee (s) | 5.415 | 5.533 | +2.2% | 5.543 | +2.4% |
| Simulation 3 - too short delay | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.520 | +0.7% | 17.520 | +0.7% |
| Simulation 3 - too short delay | stability off rail (cal) | 1.868 | 2.776 | +48.6% | 2.323 | +24.4% |
| Simulation 3 - too short delay | ground-hit velocity (m/s) | 4.193 | 4.246 | +1.3% | 4.246 | +1.3% |
| Simulation 3 - too short delay | flight time (s) | 72.682 | 81.200 | +11.7% | 81.662 | +12.4% |
| Simulation 3 - too short delay | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.512 | -0.3% |
| Simulation 3 - too short delay | landing distance from the pad (m) | 111.106 | 111.789 | +0.6% | 128.147 | +15.3% |
| Simulation 4 | apogee (m) | 316.860 | 319.515 | +0.8% | 322.160 | +1.7% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 316.860 | 316.820 | -0.0% | 319.459 | +0.8% |
| Simulation 4 | max velocity (m/s) | 94.916 | 97.546 | +2.8% | 97.541 | +2.8% |
| Simulation 4 | max velocity (m/s), BS without the credit | 94.916 | 96.608 | +1.8% | 96.604 | +1.8% |
| Simulation 4 | max Mach | 0.280 | 0.288 | +2.9% | 0.288 | +2.8% |
| Simulation 4 | time to apogee (s) | 7.288 | 7.357 | +1.0% | 7.404 | +1.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.520 | +0.7% | 17.520 | +0.7% |
| Simulation 4 | stability off rail (cal) | 1.868 | 2.776 | +48.6% | 2.323 | +24.4% |
| Simulation 4 | ground-hit velocity (m/s) | 4.124 | 4.246 | +3.0% | 4.246 | +3.0% |
| Simulation 4 | flight time (s) | 83.627 | 92.305 | +10.4% | 93.039 | +11.3% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.512 | -0.3% |
| Simulation 4 | landing distance from the pad (m) | 121.100 | 117.168 | -3.2% | 139.160 | +14.9% |
| Simulation 5 | apogee (m) | 319.898 | 321.569 | +0.5% | 324.369 | +1.4% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 319.898 | 318.712 | -0.4% | 321.494 | +0.5% |
| Simulation 5 | max velocity (m/s) | 95.326 | 97.546 | +2.3% | 97.541 | +2.3% |
| Simulation 5 | max velocity (m/s), BS without the credit | 95.326 | 96.608 | +1.3% | 96.604 | +1.3% |
| Simulation 5 | max Mach | 0.281 | 0.288 | +2.5% | 0.288 | +2.3% |
| Simulation 5 | time to apogee (s) | 7.829 | 7.769 | -0.8% | 7.835 | +0.1% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 17.400 | 17.520 | +0.7% | 17.520 | +0.7% |
| Simulation 5 | stability off rail (cal) | 1.868 | 2.776 | +48.6% | 2.323 | +24.4% |
| Simulation 5 | ground-hit velocity (m/s) | 4.152 | 4.246 | +2.3% | 4.246 | +2.3% |
| Simulation 5 | flight time (s) | 84.351 | 92.072 | +9.2% | 93.016 | +10.3% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 6.531 | 0.000 | -100.0% | 6.512 | -0.3% |
| Simulation 5 | landing distance from the pad (m) | 113.472 | 103.237 | -9.0% | 130.802 | +15.3% |

# spaceport_final

OpenRocket 23.09 — 2 stage(s); import warnings: 8.

- import: material "Fiberglass, G10, bulk" (1800 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Drogue Parachute: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
- import: material "Kevlar 12-strand (10 mm, 3/8 in)" (0.05952655 kg/m) is not in the model's table: using Tubular nylon (11 mm, 7/16 in) (0.013) and scaling the part masses to match
- import: Light HP Parachute [Cd 2.2 (7.3 oz) 24.30 in^3]: Cd 2.20 on a 1829 mm diameter is above 1.3; makers quote a coefficient this high on the projected area of the inflated canopy, not on its nominal diameter, so the drag area Cd × π D²/4 imported here may be about twice the canopy's. Check which area the figure belongs to
- import: material "Ripstop nylon, ultra lightweight, 2 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Spectra #200 [Round 1.5 mm, 1/16 in]" (0.000656168 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Kevlar 12-strand (11 mm, 7/16 in)" (0.07440819 kg/m) is not in the model's table: using Tubular nylon (11 mm, 7/16 in) (0.013) and scaling the part masses to match
- import: Main Parachute: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows

## Mass and CG at liftoff

| configuration | OR mass (kg) | BS mass | Δ | OR CG (m) | BS CG | Δ (cal) | OR burnout mass | BS | OR burnout CG | BS |
|---|---|---|---|---|---|---|---|---|---|---|
| [M1939-P; O5500-P] | 53.408 | 53.408 | +0.0% | 3.1438 | 3.1436 | -0.002 | 37.973 | 37.973 | 2.9353 | 2.9349 |
| [N1000-P; O5500-P] | 57.196 | 57.196 | +0.0% | 3.0748 | 3.0746 | -0.002 | 39.492 | 39.492 | 2.9043 | 2.9039 |
| [M1800-4; O5500-P] | 52.479 | 52.479 | +0.0% | 3.1161 | 3.1170 | 0.006 | 37.101 | 37.101 | 2.8928 | 2.8930 |

## Static aerodynamics, α = 0° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.5158 | 3.5661 | +0.321 | 18.519 | 24.700 | +33.4% | 0.6255 | 0.6725 | +7.5% | 0.502/0.002/0.121 | 0.610/0.000/0.063 |
| 0.30 | 3.5186 | 3.5679 | +0.315 | 18.626 | 24.824 | +33.3% | 0.6377 | 0.6702 | +5.1% | 0.498/0.008/0.132 | 0.607/0.000/0.063 |
| 0.50 | 3.5243 | 3.5685 | +0.282 | 18.848 | 25.107 | +33.2% | 0.6638 | 0.6639 | +0.0% | 0.490/0.022/0.152 | 0.600/0.000/0.064 |
| 0.80 | 3.5487 | 3.5610 | +0.078 | 19.441 | 26.004 | +33.8% | 0.7549 | 0.6492 | -14.0% | 0.470/0.082/0.203 | 0.584/0.000/0.065 |
| 0.90 | 3.5609 | 3.5639 | +0.019 | 19.727 | 26.366 | +33.7% | 0.8378 | 0.6451 | -23.0% | 0.462/0.151/0.225 | 0.577/0.002/0.065 |
| 1.00 | 3.5736 | 3.5682 | -0.035 | 20.090 | 26.793 | +33.4% | 0.8119 | 0.7879 | -3.0% | 0.437/0.125/0.250 | 0.558/0.020/0.210 |
| 1.20 | 3.5822 | 3.6830 | +0.643 | 21.003 | 32.248 | +53.5% | 0.7838 | 0.8334 | +6.3% | 0.399/0.177/0.208 | 0.569/0.039/0.225 |
| 1.50 | 3.5196 | 3.6598 | +0.895 | 19.314 | 31.862 | +65.0% | 0.6783 | 0.7216 | +6.4% | 0.357/0.154/0.167 | 0.498/0.036/0.188 |
| 2.00 | 3.3577 | 3.4970 | +0.889 | 13.176 | 25.421 | +92.9% | 0.5849 | 0.5833 | -0.3% | 0.292/0.168/0.125 | 0.403/0.035/0.145 |
| 3.00 | 3.1025 | 3.2935 | +1.219 | 8.844 | 18.249 | +106.4% | 0.4558 | 0.3999 | -12.3% | 0.192/0.181/0.083 | 0.277/0.033/0.090 |

## Static aerodynamics, α = 2° (configuration [M1939-P; O5500-P], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 3.4511 | 3.5213 | +0.448 | 19.993 | 25.953 | +29.8% | 0.6327 | 0.6802 | +7.5% | 0.502/0.002/0.121 | 0.617/0.000/0.063 |
| 0.30 | 3.4540 | 3.5214 | +0.430 | 20.099 | 26.129 | +30.0% | 0.6450 | 0.6779 | +5.1% | 0.498/0.008/0.132 | 0.614/0.000/0.064 |
| 0.50 | 3.4601 | 3.5222 | +0.397 | 20.321 | 26.420 | +30.0% | 0.6714 | 0.6715 | +0.0% | 0.490/0.022/0.152 | 0.607/0.000/0.064 |
| 0.80 | 3.4845 | 3.5163 | +0.203 | 20.914 | 27.324 | +30.7% | 0.7636 | 0.6567 | -14.0% | 0.470/0.082/0.203 | 0.591/0.000/0.066 |
| 0.90 | 3.4967 | 3.5197 | +0.147 | 21.200 | 27.687 | +30.6% | 0.8474 | 0.6525 | -23.0% | 0.462/0.151/0.225 | 0.584/0.002/0.066 |
| 1.00 | 3.5098 | 3.5244 | +0.094 | 21.570 | 28.113 | +30.3% | 0.8212 | 0.7970 | -3.0% | 0.437/0.125/0.250 | 0.565/0.020/0.212 |
| 1.20 | 3.5224 | 3.6376 | +0.735 | 22.615 | 33.712 | +49.1% | 0.7928 | 0.8430 | +6.3% | 0.399/0.177/0.208 | 0.576/0.040/0.228 |
| 1.50 | 3.4660 | 3.6134 | +0.940 | 21.233 | 33.434 | +57.5% | 0.6861 | 0.7299 | +6.4% | 0.357/0.154/0.167 | 0.504/0.036/0.190 |
| 2.00 | 3.2959 | 3.4532 | +1.004 | 14.910 | 26.818 | +79.9% | 0.5916 | 0.5900 | -0.3% | 0.292/0.168/0.125 | 0.408/0.036/0.147 |
| 3.00 | 3.0546 | 3.2644 | +1.338 | 10.544 | 19.155 | +81.7% | 0.4611 | 0.4045 | -12.3% | 0.192/0.181/0.083 | 0.280/0.033/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.10 | 0.4031 \| 0.4062 | 0.0009 \| 0.0000 | 0.1213 \| 0.0628 | 0.0992 \| 0.1793 | 0.0009 \| 0.0243 | 0.6255 \| 0.6725 |
| 0.20 | 0.4019 \| 0.4050 | 0.0009 \| 0.0000 | 0.1252 \| 0.0629 | 0.1008 \| 0.1788 | 0.0012 \| 0.0254 | 0.6301 \| 0.6720 |
| 0.30 | 0.3999 \| 0.4030 | 0.0009 \| 0.0000 | 0.1317 \| 0.0630 | 0.1037 \| 0.1779 | 0.0015 \| 0.0263 | 0.6377 \| 0.6702 |
| 0.40 | 0.3971 \| 0.4001 | 0.0009 \| 0.0000 | 0.1408 \| 0.0632 | 0.1082 \| 0.1768 | 0.0017 \| 0.0273 | 0.6487 \| 0.6675 |
| 0.50 | 0.3934 \| 0.3965 | 0.0009 \| 0.0000 | 0.1525 \| 0.0635 | 0.1150 \| 0.1753 | 0.0019 \| 0.0285 | 0.6638 \| 0.6639 |
| 0.60 | 0.3890 \| 0.3920 | 0.0009 \| 0.0000 | 0.1668 \| 0.0639 | 0.1253 \| 0.1735 | 0.0021 \| 0.0305 | 0.6841 \| 0.6599 |
| 0.70 | 0.3837 \| 0.3867 | 0.0009 \| 0.0000 | 0.1837 \| 0.0643 | 0.1416 \| 0.1714 | 0.0023 \| 0.0326 | 0.7123 \| 0.6551 |
| 0.80 | 0.3777 \| 0.3806 | 0.0009 \| 0.0000 | 0.2032 \| 0.0648 | 0.1706 \| 0.1691 | 0.0025 \| 0.0347 | 0.7549 \| 0.6492 |
| 0.90 | 0.3708 \| 0.3737 | 0.0009 \| 0.0024 | 0.2253 \| 0.0654 | 0.2380 \| 0.1664 | 0.0028 \| 0.0370 | 0.8378 \| 0.6451 |
| 1.00 | 0.3511 \| 0.3538 | 0.0009 \| 0.0196 | 0.2500 \| 0.2100 | 0.2068 \| 0.1642 | 0.0031 \| 0.0403 | 0.8119 \| 0.7879 |
| 1.10 | 0.3313 \| 0.3339 | 0.0749 \| 0.0398 | 0.2273 \| 0.2200 | 0.2097 \| 0.2055 | 0.0034 \| 0.0437 | 0.8466 \| 0.8430 |
| 1.20 | 0.3205 \| 0.3229 | 0.0377 \| 0.0391 | 0.2083 \| 0.2250 | 0.2136 \| 0.1993 | 0.0037 \| 0.0471 | 0.7838 \| 0.8334 |
| 1.50 | 0.2872 \| 0.2894 | 0.0004 \| 0.0359 | 0.1667 \| 0.1875 | 0.2193 \| 0.1644 | 0.0047 \| 0.0444 | 0.6783 \| 0.7216 |
| 2.00 | 0.2346 \| 0.2364 | 0.0003 \| 0.0352 | 0.1250 \| 0.1450 | 0.2187 \| 0.1309 | 0.0063 \| 0.0359 | 0.5849 \| 0.5833 |
| 3.00 | 0.1540 \| 0.1552 | 0.0002 \| 0.0330 | 0.0833 \| 0.0900 | 0.2084 \| 0.0880 | 0.0099 \| 0.0337 | 0.4558 \| 0.3999 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9087.899 | 9587.045 | +5.5% | 9587.045 | +5.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9087.899 | 9780.461 | +7.6% | 9780.461 | +7.6% |
| Simulation 1 | max velocity (m/s) | 442.014 | 450.196 | +1.9% | 450.196 | +1.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 442.014 | 460.564 | +4.2% | 460.564 | +4.2% |
| Simulation 1 | max Mach | 1.370 | 1.398 | +2.1% | 1.398 | +2.1% |
| Simulation 1 | time to apogee (s) | 43.818 | 45.012 | +2.7% | 45.012 | +2.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.478 | +0.2% | 36.478 | +0.2% |
| Simulation 1 | stability off rail (cal) | 2.514 | 2.826 | +12.4% | 2.826 | +12.4% |
| Simulation 1 | ground-hit velocity (m/s) | 7.045 | 7.034 | -0.2% | 7.034 | -0.2% |
| Simulation 1 | flight time (s) | 371.180 | 486.943 | +31.2% | 486.943 | +31.2% |
| Simulation 2 | apogee (m) | 10718.493 | 11609.501 | +8.3% | 11609.501 | +8.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10718.493 | 12033.837 | +12.3% | 12033.837 | +12.3% |
| Simulation 2 | max velocity (m/s) | 409.962 | 420.737 | +2.6% | 420.737 | +2.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.962 | 433.517 | +5.7% | 433.517 | +5.7% |
| Simulation 2 | max Mach | 1.282 | 1.318 | +2.8% | 1.318 | +2.8% |
| Simulation 2 | time to apogee (s) | 48.482 | 50.662 | +4.5% | 50.662 | +4.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 2.874 | 3.191 | +11.0% | 3.191 | +11.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.301 | -0.2% | 7.301 | -0.2% |
| Simulation 2 | flight time (s) | 402.540 | 536.603 | +33.3% | 536.603 | +33.3% |
| Simulation 4 | apogee (m) | 8045.253 | 8513.974 | +5.8% | 8513.974 | +5.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8045.253 | 8624.285 | +7.2% | 8624.285 | +7.2% |
| Simulation 4 | max velocity (m/s) | 430.057 | 440.296 | +2.4% | 440.296 | +2.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 430.057 | 447.927 | +4.2% | 447.927 | +4.2% |
| Simulation 4 | max Mach | 1.323 | 1.356 | +2.5% | 1.356 | +2.5% |
| Simulation 4 | time to apogee (s) | 39.964 | 41.169 | +3.0% | 41.169 | +3.0% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 2.638 | 2.947 | +11.7% | 2.947 | +11.7% |
| Simulation 4 | ground-hit velocity (m/s) | 7.086 | 7.075 | -0.2% | 7.075 | -0.2% |
| Simulation 4 | flight time (s) | 338.203 | 444.368 | +31.4% | 444.368 | +31.4% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 9078.980 | 9519.226 | +4.8% | 9576.744 | +5.5% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 9078.980 | 9710.633 | +7.0% | 9769.852 | +7.6% |
| Simulation 1 | max velocity (m/s) | 441.944 | 450.074 | +1.8% | 450.133 | +1.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 441.944 | 460.463 | +4.2% | 460.504 | +4.2% |
| Simulation 1 | max Mach | 1.370 | 1.398 | +2.1% | 1.398 | +2.1% |
| Simulation 1 | time to apogee (s) | 43.818 | 44.820 | +2.3% | 45.004 | +2.7% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 36.417 | 36.478 | +0.2% | 36.478 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.935 | 2.826 | +46.1% | 2.375 | +22.8% |
| Simulation 1 | ground-hit velocity (m/s) | 7.044 | 7.312 | +3.8% | 7.312 | +3.8% |
| Simulation 1 | flight time (s) | 371.748 | 484.851 | +30.4% | 486.692 | +30.9% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 3.049 | 0.000 | -100.0% | 3.138 | +2.9% |
| Simulation 1 | landing distance from the pad (m) | 275.268 | 349.724 | +27.0% | 442.330 | +60.7% |
| Simulation 2 | apogee (m) | 10702.142 | 10956.644 | +2.4% | 11588.772 | +8.3% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 10702.142 | 11341.979 | +6.0% | 12011.833 | +12.2% |
| Simulation 2 | max velocity (m/s) | 409.874 | 420.434 | +2.6% | 420.655 | +2.6% |
| Simulation 2 | max velocity (m/s), BS without the credit | 409.874 | 433.355 | +5.7% | 433.439 | +5.7% |
| Simulation 2 | max Mach | 1.282 | 1.316 | +2.6% | 1.318 | +2.8% |
| Simulation 2 | time to apogee (s) | 48.482 | 49.014 | +1.1% | 50.640 | +4.5% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 14.642 | 14.698 | +0.4% | 14.698 | +0.4% |
| Simulation 2 | stability off rail (cal) | 1.668 | 3.191 | +91.4% | 2.197 | +31.7% |
| Simulation 2 | ground-hit velocity (m/s) | 7.313 | 7.570 | +3.5% | 7.570 | +3.5% |
| Simulation 2 | flight time (s) | 401.579 | 517.241 | +28.8% | 536.119 | +33.5% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.443 | 0.000 | -100.0% | 7.749 | +4.1% |
| Simulation 2 | landing distance from the pad (m) | 116.732 | 3166.302 | +2612.4% | 257.005 | +120.2% |
| Simulation 4 | apogee (m) | 8036.635 | 8381.008 | +4.3% | 8503.940 | +5.8% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 8036.635 | 8489.070 | +5.6% | 8614.081 | +7.2% |
| Simulation 4 | max velocity (m/s) | 429.987 | 440.168 | +2.4% | 440.232 | +2.4% |
| Simulation 4 | max velocity (m/s), BS without the credit | 429.987 | 447.844 | +4.2% | 447.867 | +4.2% |
| Simulation 4 | max Mach | 1.323 | 1.356 | +2.5% | 1.356 | +2.5% |
| Simulation 4 | time to apogee (s) | 39.914 | 40.785 | +2.2% | 41.163 | +3.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 23.166 | 23.179 | +0.1% | 23.179 | +0.1% |
| Simulation 4 | stability off rail (cal) | 1.784 | 2.947 | +65.1% | 2.269 | +27.2% |
| Simulation 4 | ground-hit velocity (m/s) | 7.085 | 7.352 | +3.8% | 7.352 | +3.8% |
| Simulation 4 | flight time (s) | 338.674 | 439.791 | +29.9% | 444.124 | +31.1% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 4.863 | 0.000 | -100.0% | 4.932 | +1.4% |
| Simulation 4 | landing distance from the pad (m) | 236.785 | 858.631 | +262.6% | 387.092 | +63.5% |

# spaceport_subscale_rev4

OpenRocket 23.09 — 2 stage(s); import warnings: 4.

- import: material "Ripstop nylon, lightweight, 3 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: material "Spectra #200 [Round 1.5 mm, 1/16 in]" (0.000656168 kg/m) is not in the model's table: using Braided nylon (2 mm, 1/16 in) (0.001) and scaling the part masses to match
- import: material "Ripstop nylon, ultra lightweight, 2 mil" (0.035653924 kg/m²) is not in the model's table: using Mylar (0.021) and scaling the part masses to match
- import: Light HP Parachute [Cd 2.2 (1.5 oz) 4.57 in^3]: Cd 2.20 on a 914 mm diameter is above 1.3; makers quote a coefficient this high on the projected area of the inflated canopy, not on its nominal diameter, so the drag area Cd × π D²/4 imported here may be about twice the canopy's. Check which area the figure belongs to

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
| 0.10 | 1.7056 | 1.7391 | +0.441 | 16.769 | 22.391 | +33.5% | 0.6682 | 0.6801 | +1.8% | 0.544/0.002/0.121 | 0.622/0.000/0.058 |
| 0.30 | 1.7074 | 1.7404 | +0.433 | 16.928 | 22.598 | +33.5% | 0.6842 | 0.6760 | -1.2% | 0.540/0.012/0.132 | 0.618/0.000/0.058 |
| 0.50 | 1.7113 | 1.7414 | +0.395 | 17.267 | 23.064 | +33.6% | 0.7206 | 0.6681 | -7.3% | 0.531/0.037/0.152 | 0.609/0.000/0.059 |
| 0.80 | 1.7252 | 1.7381 | +0.170 | 18.236 | 24.532 | +34.5% | 0.8625 | 0.6506 | -24.6% | 0.510/0.149/0.203 | 0.591/0.000/0.060 |
| 0.90 | 1.7320 | 1.7401 | +0.107 | 18.740 | 25.217 | +34.6% | 1.0058 | 0.6525 | -35.1% | 0.501/0.280/0.225 | 0.585/0.007/0.061 |
| 1.00 | 1.7387 | 1.7429 | +0.055 | 19.262 | 26.585 | +38.0% | 0.9542 | 0.9094 | -4.7% | 0.474/0.230/0.250 | 0.650/0.050/0.210 |
| 1.20 | 1.7372 | 1.7963 | +0.777 | 18.587 | 31.762 | +70.9% | 0.9348 | 0.9317 | -0.3% | 0.433/0.294/0.208 | 0.636/0.071/0.225 |
| 1.50 | 1.6663 | 1.7219 | +0.730 | 13.029 | 25.128 | +92.9% | 0.8371 | 0.7908 | -5.5% | 0.388/0.282/0.167 | 0.538/0.066/0.188 |
| 2.00 | 1.5491 | 1.6312 | +1.078 | 9.119 | 18.581 | +103.8% | 0.7472 | 0.6390 | -14.5% | 0.317/0.305/0.125 | 0.433/0.061/0.145 |
| 3.00 | 1.3782 | 1.4799 | +1.334 | 6.360 | 13.180 | +107.2% | 0.6144 | 0.4382 | -28.7% | 0.208/0.323/0.083 | 0.293/0.055/0.090 |

## Static aerodynamics, α = 2° (configuration [J425-14; K535-14], ISA sea level)

| Mach | CP OR (m) | CP BS | ΔCP (cal) | CNα OR | CNα BS | Δ | Cd OR | Cd BS | Δ | OR f/p/b | BS f+fins+lugs / p / b |
|---|---|---|---|---|---|---|---|---|---|---|---|
| 0.10 | 1.6691 | 1.7142 | +0.592 | 18.252 | 23.612 | +29.4% | 0.6759 | 0.6880 | +1.8% | 0.544/0.002/0.121 | 0.629/0.000/0.059 |
| 0.30 | 1.6711 | 1.7141 | +0.564 | 18.411 | 23.899 | +29.8% | 0.6921 | 0.6838 | -1.2% | 0.540/0.012/0.132 | 0.625/0.000/0.059 |
| 0.50 | 1.6754 | 1.7153 | +0.525 | 18.750 | 24.374 | +30.0% | 0.7289 | 0.6757 | -7.3% | 0.531/0.037/0.152 | 0.616/0.000/0.060 |
| 0.80 | 1.6899 | 1.7136 | +0.311 | 19.718 | 25.846 | +31.1% | 0.8724 | 0.6581 | -24.6% | 0.510/0.149/0.203 | 0.597/0.000/0.061 |
| 0.90 | 1.6971 | 1.7161 | +0.250 | 20.223 | 26.533 | +31.2% | 1.0174 | 0.6599 | -35.1% | 0.501/0.280/0.225 | 0.592/0.007/0.061 |
| 1.00 | 1.7043 | 1.7199 | +0.205 | 20.749 | 27.904 | +34.5% | 0.9651 | 0.9199 | -4.7% | 0.474/0.230/0.250 | 0.657/0.050/0.212 |
| 1.20 | 1.7027 | 1.7725 | +0.916 | 20.158 | 33.230 | +64.8% | 0.9455 | 0.9424 | -0.3% | 0.433/0.294/0.208 | 0.643/0.072/0.228 |
| 1.50 | 1.6305 | 1.6940 | +0.833 | 14.796 | 26.776 | +81.0% | 0.8467 | 0.7999 | -5.5% | 0.388/0.282/0.167 | 0.544/0.066/0.190 |
| 2.00 | 1.5148 | 1.6014 | +1.136 | 10.768 | 20.213 | +87.7% | 0.7558 | 0.6464 | -14.5% | 0.317/0.305/0.125 | 0.438/0.061/0.147 |
| 3.00 | 1.3659 | 1.4567 | +1.192 | 7.987 | 14.764 | +84.9% | 0.6215 | 0.4432 | -28.7% | 0.208/0.323/0.083 | 0.296/0.056/0.091 |

## Drag by category, α = 0° (OR | BS)

| Mach | body friction | body pressure | base | fins | lugs/buttons | total |
|---|---|---|---|---|---|---|
| 0.10 | 0.4694 \| 0.4731 | 0.0012 \| 0.0000 | 0.1213 \| 0.0582 | 0.0762 \| 0.1489 | 0.0000 \| 0.0000 | 0.6682 \| 0.6801 |
| 0.20 | 0.4680 \| 0.4717 | 0.0012 \| 0.0000 | 0.1252 \| 0.0582 | 0.0796 \| 0.1487 | 0.0000 \| 0.0000 | 0.6741 \| 0.6786 |
| 0.30 | 0.4657 \| 0.4693 | 0.0012 \| 0.0000 | 0.1317 \| 0.0584 | 0.0856 \| 0.1483 | 0.0000 \| 0.0000 | 0.6842 \| 0.6760 |
| 0.40 | 0.4624 \| 0.4660 | 0.0012 \| 0.0000 | 0.1408 \| 0.0586 | 0.0949 \| 0.1479 | 0.0000 \| 0.0000 | 0.6993 \| 0.6725 |
| 0.50 | 0.4582 \| 0.4618 | 0.0012 \| 0.0000 | 0.1525 \| 0.0589 | 0.1087 \| 0.1474 | 0.0000 \| 0.0000 | 0.7206 \| 0.6681 |
| 0.60 | 0.4530 \| 0.4565 | 0.0012 \| 0.0000 | 0.1668 \| 0.0592 | 0.1294 \| 0.1471 | 0.0000 \| 0.0000 | 0.7504 \| 0.6628 |
| 0.70 | 0.4469 \| 0.4504 | 0.0012 \| 0.0000 | 0.1837 \| 0.0596 | 0.1617 \| 0.1469 | 0.0000 \| 0.0000 | 0.7935 \| 0.6569 |
| 0.80 | 0.4398 \| 0.4433 | 0.0012 \| 0.0000 | 0.2032 \| 0.0601 | 0.2182 \| 0.1473 | 0.0000 \| 0.0000 | 0.8625 \| 0.6506 |
| 0.90 | 0.4319 \| 0.4352 | 0.0012 \| 0.0068 | 0.2253 \| 0.0606 | 0.3475 \| 0.1498 | 0.0000 \| 0.0000 | 1.0058 \| 0.6525 |
| 1.00 | 0.4089 \| 0.4121 | 0.0012 \| 0.0495 | 0.2500 \| 0.2100 | 0.2941 \| 0.2378 | 0.0000 \| 0.0000 | 0.9542 \| 0.9094 |
| 1.10 | 0.3859 \| 0.3889 | 0.0752 \| 0.0743 | 0.2273 \| 0.2200 | 0.3050 \| 0.2844 | 0.0000 \| 0.0000 | 0.9933 \| 0.9676 |
| 1.20 | 0.3732 \| 0.3761 | 0.0379 \| 0.0711 | 0.2083 \| 0.2250 | 0.3153 \| 0.2595 | 0.0000 \| 0.0000 | 0.9348 \| 0.9317 |
| 1.50 | 0.3345 \| 0.3371 | 0.0006 \| 0.0656 | 0.1667 \| 0.1875 | 0.3354 \| 0.2006 | 0.0000 \| 0.0000 | 0.8371 \| 0.7908 |
| 2.00 | 0.2732 \| 0.2753 | 0.0004 \| 0.0606 | 0.1250 \| 0.1450 | 0.3486 \| 0.1581 | 0.0000 \| 0.0000 | 0.7472 \| 0.6390 |
| 3.00 | 0.1794 \| 0.1808 | 0.0002 \| 0.0551 | 0.0833 \| 0.0900 | 0.3515 \| 0.1123 | 0.0000 \| 0.0000 | 0.6144 \| 0.4382 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2219.892 | 2307.370 | +3.9% | 2307.370 | +3.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2219.892 | 2296.984 | +3.5% | 2296.984 | +3.5% |
| Simulation 1 | max velocity (m/s) | 197.187 | 200.920 | +1.9% | 200.920 | +1.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.187 | 200.128 | +1.5% | 200.128 | +1.5% |
| Simulation 1 | max Mach | 0.585 | 0.596 | +1.9% | 0.596 | +1.9% |
| Simulation 1 | time to apogee (s) | 24.250 | 24.753 | +2.1% | 24.753 | +2.1% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 4.904 | 5.293 | +7.9% | 5.293 | +7.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.471 | -0.9% | 7.471 | -0.9% |
| Simulation 1 | flight time (s) | 176.785 | 199.115 | +12.6% | 199.115 | +12.6% |
| Simulation 2 | apogee (m) | 1572.458 | 1603.359 | +2.0% | 1603.359 | +2.0% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1572.458 | 1598.812 | +1.7% | 1598.812 | +1.7% |
| Simulation 2 | max velocity (m/s) | 143.991 | 145.807 | +1.3% | 145.807 | +1.3% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.991 | 145.464 | +1.0% | 145.464 | +1.0% |
| Simulation 2 | max Mach | 0.427 | 0.432 | +1.3% | 0.432 | +1.3% |
| Simulation 2 | time to apogee (s) | 20.081 | 20.319 | +1.2% | 20.319 | +1.2% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 4.842 | 5.231 | +8.0% | 5.231 | +8.0% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 2 | flight time (s) | 137.680 | 151.020 | +9.7% | 151.020 | +9.7% |
| Simulation 3 | apogee (m) | 645.574 | 647.401 | +0.3% | 647.401 | +0.3% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 645.574 | 646.701 | +0.2% | 646.701 | +0.2% |
| Simulation 3 | max velocity (m/s) | 89.526 | 89.785 | +0.3% | 89.785 | +0.3% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.526 | 89.712 | +0.2% | 89.712 | +0.2% |
| Simulation 3 | max Mach | 0.264 | 0.265 | +0.3% | 0.265 | +0.3% |
| Simulation 3 | time to apogee (s) | 14.731 | 14.771 | +0.3% | 14.771 | +0.3% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 5.739 | 6.121 | +6.6% | 6.121 | +6.6% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 3 | flight time (s) | 76.471 | 80.167 | +4.8% | 80.167 | +4.8% |
| Simulation 4 | apogee (m) | 1104.149 | 1106.817 | +0.2% | 1106.817 | +0.2% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1104.149 | 1104.061 | -0.0% | 1104.061 | -0.0% |
| Simulation 4 | max velocity (m/s) | 137.331 | 137.308 | -0.0% | 137.308 | -0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.331 | 137.057 | -0.2% | 137.057 | -0.2% |
| Simulation 4 | max Mach | 0.405 | 0.405 | -0.0% | 0.405 | -0.0% |
| Simulation 4 | time to apogee (s) | 18.770 | 18.875 | +0.6% | 18.875 | +0.6% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 5.830 | 6.209 | +6.5% | 6.209 | +6.5% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.526 | -0.8% | 7.526 | -0.8% |
| Simulation 4 | flight time (s) | 106.814 | 114.005 | +6.7% | 114.005 | +6.7% |
| Simulation 5 | apogee (m) | 1222.485 | 1240.837 | +1.5% | 1240.837 | +1.5% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1222.485 | 1239.031 | +1.4% | 1239.031 | +1.4% |
| Simulation 5 | max velocity (m/s) | 133.724 | 134.790 | +0.8% | 134.790 | +0.8% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.724 | 134.622 | +0.7% | 134.622 | +0.7% |
| Simulation 5 | max Mach | 0.395 | 0.398 | +0.8% | 0.398 | +0.8% |
| Simulation 5 | time to apogee (s) | 17.085 | 17.232 | +0.9% | 17.232 | +0.9% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.379 | +0.1% | 32.379 | +0.1% |
| Simulation 5 | stability off rail (cal) | 5.118 | 5.515 | +7.8% | 5.515 | +7.8% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 5 | flight time (s) | 113.645 | 123.531 | +8.7% | 123.531 | +8.7% |
| Simulation 6 | apogee (m) | 1635.273 | 1670.015 | +2.1% | 1670.015 | +2.1% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1635.273 | 1666.951 | +1.9% | 1666.951 | +1.9% |
| Simulation 6 | max velocity (m/s) | 160.793 | 162.324 | +1.0% | 162.324 | +1.0% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.793 | 162.058 | +0.8% | 162.058 | +0.8% |
| Simulation 6 | max Mach | 0.476 | 0.481 | +1.0% | 0.481 | +1.0% |
| Simulation 6 | time to apogee (s) | 18.935 | 19.182 | +1.3% | 19.182 | +1.3% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 6 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 6 | flight time (s) | 140.371 | 154.324 | +9.9% | 154.324 | +9.9% |
| Simulation 7 | apogee (m) | 1413.527 | 1437.923 | +1.7% | 1437.923 | +1.7% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1413.527 | 1434.700 | +1.5% | 1434.700 | +1.5% |
| Simulation 7 | max velocity (m/s) | 138.612 | 140.085 | +1.1% | 140.085 | +1.1% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.612 | 139.825 | +0.9% | 139.825 | +0.9% |
| Simulation 7 | max Mach | 0.410 | 0.415 | +1.1% | 0.415 | +1.1% |
| Simulation 7 | time to apogee (s) | 18.873 | 19.055 | +1.0% | 19.055 | +1.0% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.073 | -0.1% | 20.073 | -0.1% |
| Simulation 7 | stability off rail (cal) | 5.066 | 5.445 | +7.5% | 5.445 | +7.5% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 7 | flight time (s) | 127.189 | 138.665 | +9.0% | 138.665 | +9.0% |
| Simulation 8 | apogee (m) | 1639.328 | 1688.138 | +3.0% | 1688.138 | +3.0% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1639.328 | 1684.274 | +2.7% | 1684.274 | +2.7% |
| Simulation 8 | max velocity (m/s) | 181.315 | 182.972 | +0.9% | 182.972 | +0.9% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.315 | 182.626 | +0.7% | 182.626 | +0.7% |
| Simulation 8 | max Mach | 0.536 | 0.541 | +0.9% | 0.541 | +0.9% |
| Simulation 8 | time to apogee (s) | 18.265 | 18.602 | +1.8% | 18.602 | +1.8% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.883 | 5.285 | +8.2% | 5.285 | +8.2% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.364 | -0.9% | 7.364 | -0.9% |
| Simulation 8 | flight time (s) | 139.688 | 154.953 | +10.9% | 154.953 | +10.9% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 2206.662 | 2194.623 | -0.5% | 2292.330 | +3.9% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 2206.662 | 2184.547 | -1.0% | 2281.980 | +3.4% |
| Simulation 1 | max velocity (m/s) | 197.166 | 201.907 | +2.4% | 200.936 | +1.9% |
| Simulation 1 | max velocity (m/s), BS without the credit | 197.166 | 201.104 | +2.0% | 200.142 | +1.5% |
| Simulation 1 | max Mach | 0.586 | 0.601 | +2.6% | 0.597 | +1.9% |
| Simulation 1 | time to apogee (s) | 24.200 | 24.119 | -0.3% | 24.690 | +2.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 16.943 | 16.910 | -0.2% | 16.910 | -0.2% |
| Simulation 1 | stability off rail (cal) | 3.628 | 5.293 | +45.9% | 4.313 | +18.9% |
| Simulation 1 | ground-hit velocity (m/s) | 7.535 | 7.734 | +2.6% | 7.734 | +2.6% |
| Simulation 1 | flight time (s) | 176.327 | 191.825 | +8.8% | 198.392 | +12.5% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.620 | 0.000 | -100.0% | 6.745 | +1.9% |
| Simulation 1 | landing distance from the pad (m) | 19.071 | 566.877 | +2872.4% | 24.598 | +29.0% |
| Simulation 2 | apogee (m) | 1566.062 | 1549.658 | -1.0% | 1596.427 | +1.9% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1566.062 | 1545.190 | -1.3% | 1591.886 | +1.6% |
| Simulation 2 | max velocity (m/s) | 143.956 | 146.474 | +1.7% | 145.798 | +1.3% |
| Simulation 2 | max velocity (m/s), BS without the credit | 143.956 | 146.128 | +1.5% | 145.454 | +1.0% |
| Simulation 2 | max Mach | 0.427 | 0.435 | +2.0% | 0.433 | +1.3% |
| Simulation 2 | time to apogee (s) | 20.081 | 19.953 | -0.6% | 20.294 | +1.1% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 17.312 | 17.252 | -0.3% | 17.252 | -0.3% |
| Simulation 2 | stability off rail (cal) | 3.574 | 5.231 | +46.4% | 4.267 | +19.4% |
| Simulation 2 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 2 | flight time (s) | 137.487 | 147.528 | +7.3% | 150.763 | +9.7% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 6.578 | 0.000 | -100.0% | 6.613 | +0.5% |
| Simulation 2 | landing distance from the pad (m) | 67.322 | 286.706 | +325.9% | 75.500 | +12.1% |
| Simulation 3 | apogee (m) | 635.636 | 564.172 | -11.2% | 635.750 | +0.0% |
| Simulation 3 | apogee (m), BS without the exhaust base-drag credit | 635.636 | 563.478 | -11.4% | 635.044 | -0.1% |
| Simulation 3 | max velocity (m/s) | 89.514 | 91.516 | +2.2% | 89.805 | +0.3% |
| Simulation 3 | max velocity (m/s), BS without the credit | 89.514 | 91.440 | +2.2% | 89.731 | +0.2% |
| Simulation 3 | max Mach | 0.265 | 0.273 | +3.0% | 0.266 | +0.4% |
| Simulation 3 | time to apogee (s) | 14.681 | 13.823 | -5.8% | 14.662 | -0.1% |
| Simulation 3 | rail-exit velocity (m/s, OR at 2 ms step) | 14.205 | 14.178 | -0.2% | 14.178 | -0.2% |
| Simulation 3 | stability off rail (cal) | 4.259 | 6.121 | +43.7% | 4.990 | +17.2% |
| Simulation 3 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 3 | flight time (s) | 75.834 | 73.936 | -2.5% | 79.561 | +4.9% |
| Simulation 3 | peak AoA in the 2 s after rail exit (deg) | 8.008 | 0.000 | -100.0% | 8.029 | +0.3% |
| Simulation 3 | landing distance from the pad (m) | 28.766 | 307.210 | +968.0% | 36.385 | +26.5% |
| Simulation 4 | apogee (m) | 1083.240 | 919.473 | -15.1% | 1079.757 | -0.3% |
| Simulation 4 | apogee (m), BS without the exhaust base-drag credit | 1083.240 | 916.970 | -15.3% | 1077.024 | -0.6% |
| Simulation 4 | max velocity (m/s) | 137.316 | 139.244 | +1.4% | 137.357 | +0.0% |
| Simulation 4 | max velocity (m/s), BS without the credit | 137.316 | 138.981 | +1.2% | 137.104 | -0.2% |
| Simulation 4 | max Mach | 0.406 | 0.414 | +1.9% | 0.406 | +0.1% |
| Simulation 4 | time to apogee (s) | 18.670 | 17.370 | -7.0% | 18.680 | +0.1% |
| Simulation 4 | rail-exit velocity (m/s, OR at 2 ms step) | 16.450 | 16.354 | -0.6% | 16.354 | -0.6% |
| Simulation 4 | stability off rail (cal) | 4.518 | 6.209 | +37.4% | 5.202 | +15.1% |
| Simulation 4 | ground-hit velocity (m/s) | 7.589 | 7.787 | +2.6% | 7.787 | +2.6% |
| Simulation 4 | flight time (s) | 105.210 | 100.511 | -4.5% | 112.374 | +6.8% |
| Simulation 4 | peak AoA in the 2 s after rail exit (deg) | 6.853 | 0.000 | -100.0% | 6.972 | +1.7% |
| Simulation 4 | landing distance from the pad (m) | 104.134 | 623.593 | +498.8% | 133.640 | +28.3% |
| Simulation 5 | apogee (m) | 1221.423 | 1233.308 | +1.0% | 1239.868 | +1.5% |
| Simulation 5 | apogee (m), BS without the exhaust base-drag credit | 1221.423 | 1231.512 | +0.8% | 1238.062 | +1.4% |
| Simulation 5 | max velocity (m/s) | 133.585 | 134.793 | +0.9% | 134.760 | +0.9% |
| Simulation 5 | max velocity (m/s), BS without the credit | 133.585 | 134.624 | +0.8% | 134.591 | +0.8% |
| Simulation 5 | max Mach | 0.395 | 0.399 | +1.0% | 0.398 | +0.9% |
| Simulation 5 | time to apogee (s) | 17.076 | 17.173 | +0.6% | 17.230 | +0.9% |
| Simulation 5 | rail-exit velocity (m/s, OR at 2 ms step) | 32.339 | 32.379 | +0.1% | 32.379 | +0.1% |
| Simulation 5 | stability off rail (cal) | 4.387 | 5.515 | +25.7% | 4.959 | +13.0% |
| Simulation 5 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 5 | flight time (s) | 113.644 | 123.203 | +8.4% | 123.526 | +8.7% |
| Simulation 5 | peak AoA in the 2 s after rail exit (deg) | 3.472 | 0.000 | -100.0% | 3.535 | +1.8% |
| Simulation 5 | landing distance from the pad (m) | 154.299 | 33.587 | -78.2% | 162.538 | +5.3% |
| Simulation 6 | apogee (m) | 1622.009 | 1580.869 | -2.5% | 1656.600 | +2.1% |
| Simulation 6 | apogee (m), BS without the exhaust base-drag credit | 1622.009 | 1577.943 | -2.7% | 1653.545 | +1.9% |
| Simulation 6 | max velocity (m/s) | 160.181 | 162.327 | +1.3% | 161.988 | +1.1% |
| Simulation 6 | max velocity (m/s), BS without the credit | 160.181 | 162.055 | +1.2% | 161.721 | +1.0% |
| Simulation 6 | max Mach | 0.476 | 0.486 | +2.1% | 0.482 | +1.2% |
| Simulation 6 | time to apogee (s) | 18.902 | 18.608 | -1.6% | 19.116 | +1.1% |
| Simulation 6 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.635 | -0.0% | 32.635 | -0.0% |
| Simulation 6 | stability off rail (cal) | 3.022 | 5.285 | +74.9% | 3.701 | +22.5% |
| Simulation 6 | ground-hit velocity (m/s) | 7.429 | 9.960 | +34.1% | 9.960 | +34.1% |
| Simulation 6 | flight time (s) | 139.685 | 148.329 | +6.2% | 153.669 | +10.0% |
| Simulation 6 | peak AoA in the 2 s after rail exit (deg) | 11.494 | 0.000 | -100.0% | 11.611 | +1.0% |
| Simulation 6 | landing distance from the pad (m) | 636.589 | 229.032 | -64.0% | 703.616 | +10.5% |
| Simulation 7 | apogee (m) | 1409.425 | 1407.438 | -0.1% | 1433.583 | +1.7% |
| Simulation 7 | apogee (m), BS without the exhaust base-drag credit | 1409.425 | 1404.254 | -0.4% | 1430.363 | +1.5% |
| Simulation 7 | max velocity (m/s) | 138.564 | 140.393 | +1.3% | 140.056 | +1.1% |
| Simulation 7 | max velocity (m/s), BS without the credit | 138.564 | 140.131 | +1.1% | 139.795 | +0.9% |
| Simulation 7 | max Mach | 0.410 | 0.417 | +1.5% | 0.415 | +1.1% |
| Simulation 7 | time to apogee (s) | 18.873 | 18.835 | -0.2% | 19.043 | +0.9% |
| Simulation 7 | rail-exit velocity (m/s, OR at 2 ms step) | 20.099 | 20.072 | -0.1% | 20.072 | -0.1% |
| Simulation 7 | stability off rail (cal) | 3.973 | 5.445 | +37.1% | 4.596 | +15.7% |
| Simulation 7 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 7 | flight time (s) | 127.069 | 136.799 | +7.7% | 138.562 | +9.0% |
| Simulation 7 | peak AoA in the 2 s after rail exit (deg) | 5.486 | 0.000 | -100.0% | 5.690 | +3.7% |
| Simulation 7 | landing distance from the pad (m) | 92.888 | 155.222 | +67.1% | 102.523 | +10.4% |
| Simulation 8 | apogee (m) | 1637.692 | 1680.821 | +2.6% | 1687.086 | +3.0% |
| Simulation 8 | apogee (m), BS without the exhaust base-drag credit | 1637.692 | 1676.971 | +2.4% | 1683.223 | +2.8% |
| Simulation 8 | max velocity (m/s) | 181.085 | 182.947 | +1.0% | 182.944 | +1.0% |
| Simulation 8 | max velocity (m/s), BS without the credit | 181.085 | 182.601 | +0.8% | 182.598 | +0.8% |
| Simulation 8 | max Mach | 0.535 | 0.541 | +1.1% | 0.541 | +1.0% |
| Simulation 8 | time to apogee (s) | 18.273 | 18.555 | +1.5% | 18.601 | +1.8% |
| Simulation 8 | rail-exit velocity (m/s, OR at 2 ms step) | 32.638 | 32.636 | -0.0% | 32.636 | -0.0% |
| Simulation 8 | stability off rail (cal) | 4.153 | 5.285 | +27.2% | 4.732 | +13.9% |
| Simulation 8 | ground-hit velocity (m/s) | 7.429 | 7.631 | +2.7% | 7.631 | +2.7% |
| Simulation 8 | flight time (s) | 139.571 | 154.635 | +10.8% | 154.915 | +11.0% |
| Simulation 8 | peak AoA in the 2 s after rail exit (deg) | 3.470 | 0.000 | -100.0% | 3.507 | +1.1% |
| Simulation 8 | landing distance from the pad (m) | 194.843 | 75.351 | -61.3% | 214.310 | +10.0% |

# tube_fin_rocket

OpenRocket 23.09 — 1 stage(s); import warnings: 6.

- import: material "Paper, spiral kraft glassine, Estes avg, bulk" (894.4 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: Parachute kit, plastic, 12 in., PN 85564: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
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
| 0.10 | 0.4477 \| 0.4525 | 0.0010 \| 0.0000 | 0.1213 \| 0.0595 | 1.1997 \| 1.1983 | 0.0233 \| 0.0256 | 1.7931 \| 1.7358 |
| 0.20 | 0.4464 \| 0.4511 | 0.0010 \| 0.0000 | 0.1252 \| 0.0596 | 1.1824 \| 1.1816 | 0.0223 \| 0.0247 | 1.7773 \| 1.7170 |
| 0.30 | 0.4441 \| 0.4488 | 0.0010 \| 0.0000 | 0.1317 \| 0.0597 | 1.1822 \| 1.1817 | 0.0220 \| 0.0245 | 1.7811 \| 1.7147 |
| 0.40 | 0.4410 \| 0.4457 | 0.0010 \| 0.0000 | 0.1408 \| 0.0599 | 1.1893 \| 1.1889 | 0.0219 \| 0.0245 | 1.7941 \| 1.7190 |
| 0.50 | 0.4370 \| 0.4416 | 0.0010 \| 0.0000 | 0.1525 \| 0.0602 | 1.2016 \| 1.2012 | 0.0220 \| 0.0247 | 1.8140 \| 1.7277 |
| 0.60 | 0.4320 \| 0.4366 | 0.0010 \| 0.0000 | 0.1668 \| 0.0605 | 1.2183 \| 1.2179 | 0.0220 \| 0.0249 | 1.8401 \| 1.7400 |
| 0.70 | 0.4262 \| 0.4307 | 0.0010 \| 0.0000 | 0.1837 \| 0.0609 | 1.2392 \| 1.2389 | 0.0222 \| 0.0252 | 1.8723 \| 1.7558 |
| 0.80 | 0.4195 \| 0.4239 | 0.0010 \| 0.0000 | 0.2032 \| 0.0614 | 1.2643 \| 1.2641 | 0.0223 \| 0.0256 | 1.9104 \| 1.7751 |
| 0.90 | 0.4119 \| 0.4162 | 0.0010 \| 0.0033 | 0.2253 \| 0.0620 | 1.2938 \| 1.2936 | 0.0226 \| 0.0261 | 1.9546 \| 1.8012 |
| 1.00 | 0.3899 \| 0.3941 | 0.0010 \| 0.0256 | 0.2500 \| 0.2100 | 1.3222 \| 1.3220 | 0.0228 \| 0.0266 | 1.9860 \| 1.9783 |
| 1.10 | 0.3680 \| 0.3719 | 0.0750 \| 0.0492 | 0.2273 \| 0.2200 | 1.8666 \| 1.3317 | 0.0434 \| 0.0269 | 2.5804 \| 1.9997 |
| 1.20 | 0.3559 \| 0.3597 | 0.0378 \| 0.0480 | 0.2083 \| 0.2250 | 1.5721 \| 1.3426 | 0.0319 \| 0.0271 | 2.2060 \| 2.0024 |
| 1.50 | 0.3190 \| 0.3224 | 0.0005 \| 0.0441 | 0.1667 \| 0.1875 | 1.3168 \| 1.3643 | 0.0215 \| 0.0277 | 1.8244 \| 1.9459 |
| 2.00 | 0.2606 \| 0.2633 | 0.0003 \| 0.0434 | 0.1250 \| 0.1450 | 1.1818 \| 1.3718 | 0.0163 \| 0.0281 | 1.5839 \| 1.8516 |
| 3.00 | 0.1711 \| 0.1729 | 0.0002 \| 0.0394 | 0.0833 \| 0.0900 | 1.0646 \| 1.3544 | 0.0126 \| 0.0284 | 1.3317 \| 1.6851 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.874 | 292.230 | +3.3% | 292.230 | +3.3% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.874 | 290.770 | +2.8% | 290.770 | +2.8% |
| Simulation 1 | max velocity (m/s) | 119.382 | 123.251 | +3.2% | 123.251 | +3.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.382 | 122.351 | +2.5% | 122.351 | +2.5% |
| Simulation 1 | max Mach | 0.351 | 0.363 | +3.3% | 0.363 | +3.3% |
| Simulation 1 | time to apogee (s) | 5.935 | 6.016 | +1.4% | 6.016 | +1.4% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.583 | +0.2% | 18.583 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.883 | 1.827 | -3.0% | 1.827 | -3.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.871 | 3.671 | -5.2% | 3.671 | -5.2% |
| Simulation 1 | flight time (s) | 75.505 | 78.333 | +3.7% | 78.333 | +3.7% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 282.266 | 289.434 | +2.5% | 291.740 | +3.4% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 282.266 | 287.983 | +2.0% | 290.282 | +2.8% |
| Simulation 1 | max velocity (m/s) | 119.322 | 123.053 | +3.1% | 123.163 | +3.2% |
| Simulation 1 | max velocity (m/s), BS without the credit | 119.322 | 122.153 | +2.4% | 122.264 | +2.5% |
| Simulation 1 | max Mach | 0.351 | 0.363 | +3.3% | 0.363 | +3.2% |
| Simulation 1 | time to apogee (s) | 5.948 | 5.980 | +0.5% | 6.017 | +1.2% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 18.539 | 18.581 | +0.2% | 18.581 | +0.2% |
| Simulation 1 | stability off rail (cal) | 1.386 | 1.827 | +31.8% | 1.371 | -1.0% |
| Simulation 1 | ground-hit velocity (m/s) | 3.889 | 4.181 | +7.5% | 4.181 | +7.5% |
| Simulation 1 | flight time (s) | 75.504 | 77.407 | +2.5% | 82.456 | +9.2% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 6.057 | 0.000 | -100.0% | 6.143 | +1.4% |
| Simulation 1 | landing distance from the pad (m) | 129.759 | 100.453 | -22.6% | 155.541 | +19.9% |

# two_stage

OpenRocket 23.09 — 2 stage(s); import warnings: 13.

- import: material "Paper, kraft glassine, LOC tube avg" (855.2 kg/m³) is not in the model's table: using Fiberglass (1850) and scaling the part masses to match
- import: material "Paper, kraft, LOC coupler avg" (789.6 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Birch" (680.8 kg/m³) is not in the model's table: using Birch plywood (630) and scaling the part masses to match
- import: Sustainer Main: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
- import: material "Nylon fabric, ripstop, 1.9 oz actual" (0.0589 kg/m²) is not in the model's table: using Ripstop nylon (0.067) and scaling the part masses to match
- import: material "Paper, kraft, LOC coupler stiffener avg" (603.3 kg/m³) is not in the model's table: using Cardboard (680) and scaling the part masses to match
- import: material "Delrin" (1420 kg/m³) is not in the model's table: using Blue tube (1300) and scaling the part masses to match
- import: Sustainer Drogue: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
- import: material "Nylon Paracord, 110 lb, 1/16 in. dia." (0.0016 kg/m) is not in the model's table: using Nylon elastic cord (2 mm, 1/16 in) (0.0018) and scaling the part masses to match
- import: material "[material:Aircraft plywood (LOC)]" (724.9956534840001 kg/m³) is not in the model's table: using Aircraft plywood (630) and scaling the part masses to match
- import: material "Plywood, Baltic birch, bulk" (680 kg/m³) is not in the model's table: using Birch plywood (630) and scaling the part masses to match
- import: Booster Chute: the drag coefficient is OpenRocket's "auto"; imported as 0.80, a default and not a figure for this canopy. Flown canopies differ from their stated Cd by about 20 % in drag area (Firth 2025, Knacke 1991), which the Simulate descent range shows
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
| 0.10 | 0.3074 \| 0.3111 | 0.0015 \| 0.0000 | 0.1213 \| 0.0717 | 0.4448 \| 0.5455 | 0.0018 \| 0.0284 | 0.8769 \| 0.9567 |
| 0.20 | 0.3064 \| 0.3102 | 0.0015 \| 0.0000 | 0.1252 \| 0.0718 | 0.4481 \| 0.5470 | 0.0024 \| 0.0297 | 0.8837 \| 0.9588 |
| 0.30 | 0.3049 \| 0.3086 | 0.0015 \| 0.0000 | 0.1317 \| 0.0720 | 0.4536 \| 0.5497 | 0.0029 \| 0.0308 | 0.8946 \| 0.9611 |
| 0.40 | 0.3028 \| 0.3065 | 0.0015 \| 0.0000 | 0.1408 \| 0.0723 | 0.4614 \| 0.5534 | 0.0033 \| 0.0321 | 0.9098 \| 0.9642 |
| 0.50 | 0.3000 \| 0.3037 | 0.0015 \| 0.0000 | 0.1525 \| 0.0726 | 0.4715 \| 0.5582 | 0.0037 \| 0.0337 | 0.9292 \| 0.9682 |
| 0.60 | 0.2966 \| 0.3002 | 0.0015 \| 0.0000 | 0.1668 \| 0.0730 | 0.4839 \| 0.5643 | 0.0041 \| 0.0362 | 0.9530 \| 0.9737 |
| 0.70 | 0.2926 \| 0.2962 | 0.0015 \| 0.0000 | 0.1837 \| 0.0735 | 0.4989 \| 0.5717 | 0.0046 \| 0.0387 | 0.9813 \| 0.9801 |
| 0.80 | 0.2880 \| 0.2915 | 0.0015 \| 0.0000 | 0.2032 \| 0.0741 | 0.5165 \| 0.5806 | 0.0050 \| 0.0412 | 1.0142 \| 0.9874 |
| 0.90 | 0.2828 \| 0.2862 | 0.0015 \| 0.0127 | 0.2253 \| 0.0748 | 0.5368 \| 0.5909 | 0.0056 \| 0.0445 | 1.0520 \| 1.0091 |
| 1.00 | 0.2677 \| 0.2710 | 0.0015 \| 0.0894 | 0.2500 \| 0.2100 | 0.5567 \| 0.6367 | 0.0062 \| 0.0485 | 1.0822 \| 1.2556 |
| 1.10 | 0.2527 \| 0.2557 | 0.0754 \| 0.1088 | 0.2273 \| 0.2200 | 0.5636 \| 0.6967 | 0.0070 \| 0.0526 | 1.1259 \| 1.3339 |
| 1.20 | 0.2443 \| 0.2473 | 0.0382 \| 0.1041 | 0.2083 \| 0.2250 | 0.5709 \| 0.7075 | 0.0077 \| 0.0558 | 1.0695 \| 1.3397 |
| 1.50 | 0.2190 \| 0.2217 | 0.0007 \| 0.0967 | 0.1667 \| 0.1875 | 0.5859 \| 0.7001 | 0.0102 \| 0.0507 | 0.9824 \| 1.2567 |
| 2.00 | 0.1789 \| 0.1811 | 0.0004 \| 0.0900 | 0.1250 \| 0.1450 | 0.5923 \| 0.6730 | 0.0149 \| 0.0416 | 0.9115 \| 1.1306 |
| 3.00 | 0.1174 \| 0.1189 | 0.0003 \| 0.0821 | 0.0833 \| 0.0900 | 0.5836 \| 0.6245 | 0.0178 \| 0.0390 | 0.8024 \| 0.9544 |

## Flights (no wind, ISA)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 666.709 | 678.466 | +1.8% | 678.466 | +1.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 666.709 | 668.937 | +0.3% | 668.937 | +0.3% |
| Simulation 1 | max velocity (m/s) | 157.142 | 160.952 | +2.4% | 160.952 | +2.4% |
| Simulation 1 | max velocity (m/s), BS without the credit | 157.142 | 158.305 | +0.7% | 158.305 | +0.7% |
| Simulation 1 | max Mach | 0.463 | 0.474 | +2.5% | 0.474 | +2.5% |
| Simulation 1 | time to apogee (s) | 11.086 | 11.002 | -0.8% | 11.002 | -0.8% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.644 | 19.784 | +0.7% | 19.784 | +0.7% |
| Simulation 1 | stability off rail (cal) | 2.067 | 2.282 | +10.4% | 2.282 | +10.4% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 5.919 | -0.3% | 5.919 | -0.3% |
| Simulation 1 | flight time (s) | 62.502 | 87.916 | +40.7% | 87.927 | +40.7% |
| Simulation 2 | apogee (m) | 1383.146 | 1467.879 | +6.1% | 1467.879 | +6.1% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1383.146 | 1416.631 | +2.4% | 1416.631 | +2.4% |
| Simulation 2 | max velocity (m/s) | 175.794 | 179.953 | +2.4% | 179.953 | +2.4% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.794 | 176.459 | +0.4% | 176.459 | +0.4% |
| Simulation 2 | max Mach | 0.518 | 0.531 | +2.4% | 0.531 | +2.4% |
| Simulation 2 | time to apogee (s) | 16.315 | 16.592 | +1.7% | 16.592 | +1.7% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 2.128 | 2.234 | +5.0% | 2.234 | +5.0% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.042 | -0.3% | 6.042 | -0.3% |
| Simulation 2 | flight time (s) | 102.154 | 165.262 | +61.8% | 165.262 | +61.8% |

## Flights with the wind stored in the file (mean wind, no gusts in either program)

| simulation | metric | OpenRocket | Bowshock point mass | Δ | Bowshock rigid body | Δ |
|---|---|---|---|---|---|---|
| Simulation 1 | apogee (m) | 663.534 | 668.777 | +0.8% | 675.670 | +1.8% |
| Simulation 1 | apogee (m), BS without the exhaust base-drag credit | 663.534 | 659.348 | -0.6% | 666.171 | +0.4% |
| Simulation 1 | max velocity (m/s) | 157.003 | 160.833 | +2.4% | 160.848 | +2.4% |
| Simulation 1 | max velocity (m/s), BS without the credit | 157.003 | 158.181 | +0.8% | 158.199 | +0.8% |
| Simulation 1 | max Mach | 0.463 | 0.475 | +2.5% | 0.474 | +2.5% |
| Simulation 1 | time to apogee (s) | 11.018 | 10.910 | -1.0% | 11.014 | -0.0% |
| Simulation 1 | rail-exit velocity (m/s, OR at 2 ms step) | 19.644 | 19.783 | +0.7% | 19.783 | +0.7% |
| Simulation 1 | stability off rail (cal) | 1.722 | 2.282 | +32.5% | 2.010 | +16.7% |
| Simulation 1 | ground-hit velocity (m/s) | 5.940 | 6.248 | +5.2% | 6.248 | +5.2% |
| Simulation 1 | flight time (s) | 62.083 | 87.195 | +40.5% | 87.866 | +41.5% |
| Simulation 1 | peak AoA in the 2 s after rail exit (deg) | 5.589 | 0.000 | -100.0% | 5.768 | +3.2% |
| Simulation 1 | landing distance from the pad (m) | 32.679 | 30.020 | -8.1% | 93.986 | +187.6% |
| Simulation 2 | apogee (m) | 1375.810 | 1422.684 | +3.4% | 1461.287 | +6.2% |
| Simulation 2 | apogee (m), BS without the exhaust base-drag credit | 1375.810 | 1372.294 | -0.3% | 1410.177 | +2.5% |
| Simulation 2 | max velocity (m/s) | 175.507 | 179.832 | +2.5% | 179.858 | +2.5% |
| Simulation 2 | max velocity (m/s), BS without the credit | 175.507 | 176.329 | +0.5% | 176.363 | +0.5% |
| Simulation 2 | max Mach | 0.518 | 0.532 | +2.6% | 0.531 | +2.5% |
| Simulation 2 | time to apogee (s) | 16.280 | 16.282 | +0.0% | 16.606 | +2.0% |
| Simulation 2 | rail-exit velocity (m/s, OR at 2 ms step) | 15.262 | 15.311 | +0.3% | 15.311 | +0.3% |
| Simulation 2 | stability off rail (cal) | 1.700 | 2.234 | +31.4% | 1.890 | +11.2% |
| Simulation 2 | ground-hit velocity (m/s) | 6.062 | 6.364 | +5.0% | 6.364 | +5.0% |
| Simulation 2 | flight time (s) | 102.334 | 161.212 | +57.5% | 164.902 | +61.1% |
| Simulation 2 | peak AoA in the 2 s after rail exit (deg) | 7.199 | 0.000 | -100.0% | 7.436 | +3.3% |
| Simulation 2 | landing distance from the pad (m) | 34.836 | 80.090 | +129.9% | 166.507 | +378.0% |

## Summary

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ (M≤2) | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +1.361 | +93.1% | +26.0% | -1.9% | -1.1% |
| pods_powered | +40.248 | +120.5% | +23.6% | +140.9% | +42.9% |
| pods_winglets | +1.323 | +123.7% | -19.4% | -2.3% | +0.9% |
| simple_conical_nose | +0.731 | +85.7% | -28.9% | +2.5% | +2.6% |
| simple_model_rocket | +0.877 | +85.7% | -27.1% | +2.6% | +2.4% |
| spaceport_final | +1.484 | +109.4% | -23.0% | +8.3% | +2.6% |
| spaceport_subscale_rev4 | +1.510 | +108.8% | -38.8% | +3.9% | +1.9% |
| tube_fin_rocket | +4.033 | +4.5% | -34.0% | +3.3% | +3.2% |
| two_stage | +0.980 | +105.7% | +29.7% | +6.1% | +2.4% |

## Summary by Mach band

Worst over alpha 0 and 2 degrees and the whole sweep, by Mach band (≤ 0.9 / 1.0-1.4 / ≥ 1.5); apogee and peak speed: the range over all stored calm simulations (rigid body).

| rocket | worst CP Δ (cal) | worst CNα Δ | worst Cd Δ | apogee Δ | max v Δ |
|---|---|---|---|---|---|
| dual_parachute | +0.54 / +0.77 / +1.36 | +27.1% / +56.1% / +93.1% | +6.8% / +26.0% / +24.8% | -1.9% .. -0.5% | -1.1% .. +0.2% |
| pods_powered | +6.16 / +38.88 / +39.07 | +30.2% / +45.7% / +120.5% | +12.4% / +23.6% / +21.7% | +0.5% .. +140.9% | -3.2% .. +42.9% |
| pods_winglets | -0.48 / +0.79 / +1.32 | +21.8% / -29.3% / +123.7% | -19.4% / +14.5% / +12.4% | -2.3% .. +0.3% | +0.7% .. +0.9% |
| simple_conical_nose | +0.30 / -0.27 / +0.73 | +25.9% / +45.5% / +85.7% | -28.9% / -11.8% / +6.3% | +1.1% .. +2.5% | +1.9% .. +2.6% |
| simple_model_rocket | +0.33 / -0.25 / +0.88 | +25.9% / +45.5% / +85.7% | -27.1% / +17.3% / +16.8% | +1.3% .. +2.6% | +1.6% .. +2.4% |
| spaceport_final | +0.45 / +0.87 / +1.48 | +33.8% / +57.5% / +109.4% | -23.0% / +10.4% / -21.3% | +5.5% .. +8.3% | +1.9% .. +2.6% |
| spaceport_subscale_rev4 | +0.59 / +0.93 / +1.51 | +34.6% / +82.6% / +108.8% | -35.1% / -4.7% / -38.8% | +0.2% .. +3.9% | -0.0% .. +1.9% |
| tube_fin_rocket | +0.70 / +0.62 / +4.03 | +1.4% / +1.7% / +4.5% | -7.8% / -34.0% / +32.7% | +3.3% .. +3.3% | +3.2% .. +3.2% |
| two_stage | +0.17 / +0.27 / +0.98 | +24.3% / +71.1% / +105.7% | +9.1% / +29.7% / +27.9% | +1.8% .. +6.1% | +2.4% .. +2.4% |
