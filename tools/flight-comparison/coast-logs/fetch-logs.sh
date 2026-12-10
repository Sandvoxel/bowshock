#!/usr/bin/env bash
# Downloads the raw flight logs the coast-drag scripts read into one directory (the names the scripts and the tables use).
#
#   tools/flight-comparison/coast-logs/fetch-logs.sh <log-dir>
#
# Then run the scripts from this directory with LFL_LOGS=<log-dir> and LFL_REF=<workdir>/ref (README.md). The logs belong to their teams and are not copied into
# the repository; each URL is pinned to the commit the tables were made from.
set -euo pipefail
DIR="${1:?usage: fetch-logs.sh <log-dir>}"
mkdir -p "$DIR"
UND=https://raw.githubusercontent.com/UND-ARC
WER=https://raw.githubusercontent.com/werocketry/Hyperion-II/efda132/flight-data
RP=https://raw.githubusercontent.com/RocketPy-Team/RocketPy/d703905/data/rockets/prometheus
ITZ=https://raw.githubusercontent.com/Lmx154/RL-RocketPy-Notebook/80c9cd6/data/Lonestar_2026_Itzamina
get() { curl -fsSL "$2" -o "$DIR/$1" && echo "$1"; }
get m0305_P.csv "$UND/RocketModels-2023/922c084/NASA/Flight%20Data/Full%20Scale/2023_3_5_FRR/Primary.csv"
get m0305_S.csv "$UND/RocketModels-2023/922c084/NASA/Flight%20Data/Full%20Scale/2023_3_5_FRR/Secondary.csv"
get m0402_P.csv "$UND/RocketModels-2023/922c084/NASA/Flight%20Data/Full%20Scale%202;%204-2-2023/Primary.csv"
get m0402_S.csv "$UND/RocketModels-2023/922c084/NASA/Flight%20Data/Full%20Scale%202;%204-2-2023/Secondary.csv"
get f24_P.csv "$UND/Nasa-SLI-2024/97bee76/Data/Full%20Scale%20Launch%201/Primary_Data.csv"
get f24_S.csv "$UND/Nasa-SLI-2024/97bee76/Data/Full%20Scale%20Launch%201/Secondary%20Data.csv"
get s24.csv "$UND/Nasa-SLI-2024/97bee76/Data/Scale/Scale_Stratologger.csv"
get hyp_br.csv "$WER/2025-08-21_primary_blueraven_lr.csv"
get hyp_tm.csv "$WER/2025-08-21_redundant_telemega.csv"
get 2022-06-24-serial-5115-flight-0001-TeleMetrum.csv "$RP/2022-06-24-serial-5115-flight-0001-TeleMetrum.csv"
get 2022-06-24-serial-6583-flight-0003-TeleMega.csv "$RP/2022-06-24-serial-6583-flight-0003-TeleMega.csv"
get itz_gps.csv "$ITZ/UTRGV%20GPS%20_03-29-2026_08_47_14.csv"
get itz_baro.csv "$ITZ/FLGT0023_TRIMMED.CSV"
# The GPS logs of the five Adventurer flights and Wildhorn's telemetry that descent.py reads (small): always.
ADVG=https://pages.hmc.edu/spjut/AdvRoc/FlightData/Adventurer
for f in 2022-06-10_Adventurer_J530_17-33-38.xlsx 2022-06-10_Adventurere_J570_14-31-04.xlsx 2022-06-11_Adventurer_J530_16-13-26.xlsx 20210417_Adventurer_J510W_1_GPS.csv 20210417_Adventurer_J530_1_GPS.csv; do get "$f" "$ADVG/$f"; done
get wildhorn_telemetry.csv "https://raw.githubusercontent.com/M0WW0M/European-FlightData/main/EPFL/Wildhorn%20-%202022/SRAD_Telemetry_Logging_Data/Wildhorn_Telemetry_CLEAN.csv"
# The four June 2022 flights of the HMC Madcow Adventurer (Teensy logger files, about 240 MB in all; hmc_adventurer.py): only with HMC=1.
if [ "${HMC:-0}" = 1 ]; then
  ADV=https://pages.hmc.edu/spjut/AdvRoc/FlightData/Adventurer
  for f in 20220610_ADV_J530_Trimmed.TXT 22020609_Adv_J825R_F1_Trimmed.TXT 20220610_ADV_J570_Trimmed.TXT 20220611_Adv_J530_Trimmed.TXT; do get "$f" "$ADV/$f"; done
fi
