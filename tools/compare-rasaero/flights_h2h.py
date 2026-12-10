#!/usr/bin/env python3
"""Flight head-to-head of Bowshock and RASAero II against measured apogees, on the RASAero II flight fixtures.

    python3 tools/compare-rasaero/flights_h2h.py [tools/flight-comparison/openrocket-on-rasaero.csv]

Each program at its normal setting for the rocket: Bowshock as the scorecard flies the fixture (the default 20 um finish, the certified motor impulse), RASAero
II's published prediction (the apogee its example file gives: its own surface setting, motor file and site). Both are compared with the measured barometric
apogee the same way: Bowshock's scorecard converts its geometric apogee to what a standard-atmosphere altimeter reads on the fixture's day
(`bowshock_as_read_ft / bowshock_ft`); RASAero II reports a geometric apogee, so the same factor is applied to it. The table is printed by Mach regime with the
mean |error| and bias of each program and the per-flight winner (ties within 1 point).
"""
import csv, statistics as st, sys

rows = list(csv.DictReader(open(sys.argv[1] if len(sys.argv) > 1 else 'tools/flight-comparison/openrocket-on-rasaero.csv')))
out = []
for r in rows:
    m, k = float(r['measured_ft']), float(r['bowshock_as_read_ft']) / float(r['bowshock_ft'])
    b = float(r['bowshock_as_read_ft']) / m - 1
    a = float(r['rasaero_ft']) * k / m - 1
    mach = float(r['peak_mach_bowshock'])
    regime = 'subsonic (< 1.0)' if mach < 1.0 else 'transonic (1.0-1.5)' if mach < 1.5 else 'supersonic (>= 1.5)'
    win = 'tie' if abs(abs(b) - abs(a)) <= 0.01 else ('Bowshock' if abs(b) < abs(a) else 'RASAero II')
    out.append((regime, mach, r['id'], b, a, win))
print('| regime | flight | peak Mach | Bowshock | RASAero II | nearer |')
print('|---|---|---|---|---|---|')
for regime, mach, i, b, a, win in sorted(out):
    print(f'| {regime} | {i} | {mach:.2f} | {100 * b:+.1f} % | {100 * a:+.1f} % | {win} |')
print('\n| regime | n | Bowshock mean \\|e\\| / bias | RASAero II mean \\|e\\| / bias | Bowshock / tie / RASAero II |')
print('|---|---|---|---|---|')
for regime in sorted({o[0] for o in out}) + ['all']:
    rs = [o for o in out if regime in ('all', o[0])]
    mb, ma = st.mean(abs(o[3]) for o in rs), st.mean(abs(o[4]) for o in rs)
    bb, ba = st.mean(o[3] for o in rs), st.mean(o[4] for o in rs)
    w = [sum(1 for o in rs if o[5] == x) for x in ('Bowshock', 'tie', 'RASAero II')]
    print(f'| {regime} | {len(rs)} | {100 * mb:.1f} % / {100 * bb:+.1f} % | {100 * ma:.1f} % / {100 * ba:+.1f} % | {w[0]} / {w[1]} / {w[2]} |')
