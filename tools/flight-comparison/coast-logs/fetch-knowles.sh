#!/usr/bin/env bash
# Downloads the five Vern Knowles Angelfire GPS tracks that knowles_coast.py reads (Google Earth KML, 5 fixes per second).
#
#   tools/flight-comparison/coast-logs/fetch-knowles.sh <dir>
#
# The tracks are Vern Knowles' ("Vern Knowles (c) 2002-2007 All Rights Reserved", http://vernk.com/): they are not copied into the repository, only
# read from the flyer's site; the fixtures carry the numbers derived from them (facts), not the files.
set -euo pipefail
DIR="${1:?usage: fetch-knowles.sh <dir>}"
mkdir -p "$DIR"
B=http://vernk.com/Documents
get() { curl -fsSL -A "Mozilla/5.0" "$2" -o "$DIR/$1" && echo "$1"; }   # the site answers 403 to curl's own user agent
get k5.kml  "$B/Angelfire/FITS2006/Angelfire_FITS2006_Trajectory.kml"                              # 28 May 2006, M1419W, Mansfield WA
get k6.kml  "$B/Angelfire/BrothersJune2006/Angelfire_L952_18June2006_Trajectory.kml"               # 18 Jun 2006, L952W, Brothers OR
get k10.kml "$B/FlightData/Angelfire/16June2007/AngelfireGoogleEarthTrajData_16June2007.kml"       # 16 Jun 2007, M1419W, Brothers OR
get k11.kml "$B/FlightData/Angelfire/LDRS26/AngelfireTrajectory_LDRS2007_GoogleEarthData.kml"      # 13 Jul 2007, M1419W, LDRS 26
get k14.kml "$B/FlightData/Angelfire/31May2008/AnglefireGoogleEarthTrajData_31May2008.kml"         # 31 May 2008, M2500GG, Swan Falls ID
