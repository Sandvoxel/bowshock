#!/usr/bin/env bash
# Step 3 of tools/compare-rasaero/run.sh: drives RASAero II (running under CrossOver, bottle `RASAero`) to write the Aero Plots CSV of every
# `.CDX1` in <workdir>/cdx1/ that <workdir>/manifest.tsv lists, to <workdir>/csv/<label>.csv.
#
#   tools/compare-rasaero/drive.sh <workdir> [--force] [label ...]
#
# THIS MOVES THE REAL MOUSE AND TYPES: nothing else should be using the computer while it runs (about 25 s per rocket). It announces itself aloud and waits
# 8 s first. Coordinates are in screen points (the screen is 1728 x 1080 points) and assume RASAero II's windows at the top left of the main display, where it
# opens them. Windows are found and closed through the accessibility API (System Events), the buttons by `cliclick`. Needs `cliclick` (brew install cliclick).
#
#   File > Open: File at (30,76), Open at (63,121), file name field (382,509), Open button (565,536).
#   Aero Plots button (396,105); for a staged rocket the "Sustainer+Booster" radio button (553,103).
#   In the Aero Plots window: File (30,76), Export (66,98), To CSV File (253,100), file name field (382,509), Save (562,536); the window is closed by its close button.
#
# Screenshots of each rocket as RASAero II drew it and of its Aero Plots go to <workdir>/shots/ (look at them: they are the check that the file opened as intended).
set -uo pipefail
WORK="${1:?usage: drive.sh <workdir> [--force] [label ...]}"
shift
FORCE=0
ONLY=()
for a in "$@"; do
  if [ "$a" = "--force" ]; then FORCE=1; else ONLY+=("$a"); fi
done
PROC="RASAero II.exe"
mkdir -p "$WORK/csv" "$WORK/shots"

winpath() { echo "Z:${1//\//\\}"; }
front() { osascript -e "tell application \"System Events\" to set frontmost of process \"$PROC\" to true" >/dev/null; sleep 0.6; }
windows() { osascript -e "tell application \"System Events\" to tell process \"$PROC\" to get name of every window" 2>/dev/null || true; }
has_window() { windows | grep -q "$1"; }
wait_window() { # name, seconds
  local n=0
  while ! has_window "$1"; do
    sleep 0.5; n=$((n + 1))
    [ "$n" -gt $(($2 * 2)) ] && return 1
  done
  return 0
}
close_window() {
  osascript -e "tell application \"System Events\" to tell process \"$PROC\" to click button 1 of window \"$1\"" >/dev/null 2>&1 || true
  sleep 1
}
# Refuse to click or type anywhere else: bring RASAero II to the front, and stop if it will not come (another app, another Space).
assert_front() {
  local f
  f="$(osascript -e 'tell application "System Events" to get name of first application process whose frontmost is true' 2>/dev/null)"
  if [ "$f" != "$PROC" ]; then
    front
    f="$(osascript -e 'tell application "System Events" to get name of first application process whose frontmost is true' 2>/dev/null)"
    [ "$f" = "$PROC" ] || { echo "RASAero II is not in front (it is '$f'); stopping before sending any input" >&2; exit 3; }
  fi
}
click() { assert_front; cliclick -w 120 c:"$1,$2"; sleep "${3:-0.5}"; }
typ() { assert_front; cliclick -w 30 t:"$1"; sleep 0.3; }
window_count() { windows | tr ',' '\n' | grep -c . || true; }
select_all() { cliclick kd:ctrl t:a ku:ctrl; sleep 0.2; }
shot() { screencapture -x -R0,0,900,700 "$WORK/shots/$1.png"; }

# The OK button of RASAero II's error dialog: the smallest window, its button centred 21 points above its bottom edge.
dismiss_dialog() {
  local g
  g="$(osascript -e "tell application \"System Events\" to tell process \"$PROC\" to get {position, size} of every window" 2>/dev/null | tr -d ' ')"
  python3 - "$g" <<'PY' | while read -r x y; do click "$x" "$y" 1; done
import sys
v = [float(t) for t in sys.argv[1].split(",") if t]
n = len(v) // 4
wins = [(v[2 * n + 2 * i] * v[2 * n + 2 * i + 1], v[2 * i], v[2 * i + 1], v[2 * n + 2 * i], v[2 * n + 2 * i + 1]) for i in range(n)]
if wins:
    _, x, y, w, h = min(wins)
    print(int(x + w / 2), int(y + h - 21))
PY
}

open_rocket() {
  click 30 76 0.8
  click 63 121 1.5
  click 382 509 0.4
  select_all
  typ "$(winpath "$1")"
  click 565 536 3
}

export_csv() { # out path
  click 30 76 0.8
  cliclick m:66,98; sleep 1
  cliclick m:150,100; sleep 0.4
  cliclick m:253,100; sleep 0.5
  click 253 100 1.5
  click 382 509 0.4
  select_all
  typ "$(winpath "$1")"
  click 562 536 0.5
  local n=0
  until [ -s "$1" ]; do
    sleep 0.5; n=$((n + 1))
    [ "$n" -gt 40 ] && return 1
  done
  sleep 1
  return 0
}

run_one() { # label stages
  local label="$1" stages="$2" out="$WORK/csv/$1.csv"
  rm -f "$out"
  while has_window "Aero Plots"; do close_window "Aero Plots"; done
  front
  open_rocket "$WORK/cdx1/$label.CDX1"
  shot "$label-rocket"
  if [ "$(window_count)" -gt 1 ]; then
    # RASAero II shows a dialog when it cannot read the file: the shot above has it
    echo "$label: RASAero II did not accept the file (see $WORK/shots/$label-rocket.png)" >&2
    dismiss_dialog
    return 1
  fi
  click 396 105 1
  if ! wait_window "Aero Plots" 40; then echo "$label: Aero Plots never opened" >&2; return 1; fi
  sleep 3
  if [ "$stages" -ge 2 ]; then
    click 553 103 4
  fi
  shot "$label-aero"
  if ! export_csv "$out"; then
    shot "$label-failed"
    cliclick kp:esc
    close_window "Aero Plots"
    echo "$label: the CSV was not written" >&2
    return 1
  fi
  close_window "Aero Plots"
  echo "$label: $(($(wc -l < "$out") - 1)) rows"
}

command -v cliclick >/dev/null || { echo "cliclick is needed (brew install cliclick)" >&2; exit 1; }
pgrep -f "$PROC" >/dev/null || { echo "RASAero II is not running: start it with" >&2
  echo '  cd "$HOME/Library/Application Support/CrossOver/Bottles/RASAero/drive_c/Program Files (x86)/RASAero II" && nohup /Applications/CrossOver.app/Contents/SharedSupport/CrossOver/bin/wine --bottle RASAero "C:\Program Files (x86)\RASAero II\RASAero II.exe" &' >&2; exit 1; }

say "Heads up. The RASAero comparison is about to take over the mouse for a few minutes." 2>/dev/null || true
sleep 8
status=0
while IFS=$'\t' read -r label stages; do
  [ -z "$label" ] && continue
  if [ "${#ONLY[@]}" -gt 0 ] && ! printf '%s\n' "${ONLY[@]}" | grep -qx "$label"; then continue; fi
  if [ "$FORCE" = 0 ] && [ -s "$WORK/csv/$label.csv" ]; then echo "$label: already there"; continue; fi
  run_one "$label" "$stages" || {
    # one retry from a clean state
    run_one "$label" "$stages" || status=1
  }
done < "$WORK/manifest.tsv"
exit $status
