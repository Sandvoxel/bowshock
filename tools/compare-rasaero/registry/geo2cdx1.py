#!/usr/bin/env python3
"""Registry geometry -> RASAero II CDX1, for the head-to-head of RASAero II and Bowshock against the registry's wind-tunnel and free-flight data.

    python3 tools/compare-rasaero/registry/geo2cdx1.py <outdir>      # writes <outdir>/cdx1/*.CDX1 and <outdir>/manifest.tsv

One file per non-sealed configuration and vehicle that has CD0, CNa or Xcp_cal rows, in two flow settings: RASAero II's default (`Turbulence False`, natural
transition) as `<label>.CDX1` and all turbulent (Bowshock's assumption) as `<label>~turb.CDX1`. The surface is `Smooth (Zero Roughness)` (polished tunnel
models). The geometry follows `crates/bowshock-sim/tests/scorecard/registry.rs` (lengths, `fineness` / `half_angle_deg`, a transition's fore diameter from the part
ahead, fins by `station` or `le_to_base`). The model is scaled by `scale` (manifest) so that RASAero II's sea-level Reynolds number on its length matches the
median of the CD0 rows' Reynolds numbers (RASAero II's Aero Plots are at sea level; drag depends on the Reynolds number, CNa and CP do not): the row's
Reynolds number per metre over the sea-level one at that Mach number. What a RASAero II file cannot hold is listed in the manifest and the configuration skipped
for the quantities it affects.

The schema is that of `crates/bowshock-model/src/cdx1.rs` (Bowshock's own writer); nothing here comes from RASAero II's files.
"""
import csv, math, os, statistics, sys, tomllib

ROOT = os.path.join(os.path.dirname(__file__), '..', '..', '..', 'crates', 'bowshock-sim', 'tests', 'data', 'validation')
QUANTITIES = {'CD0', 'CNa', 'Xcp_cal'}
UNITS = {'m': 1.0, 'cm': 0.01, 'mm': 0.001, 'in': 0.0254}
SHAPES = {'conical': 'Conical', 'tangent_ogive': 'Tangent Ogive', 'von_karman': 'Von Karman Ogive', 'elliptical': 'Elliptical', 'parabolic': 'Parabolic'}
RE_SL_PER_M_PER_MACH = 1.225 * 340.294 / 1.7894e-5  # sea-level standard air, Reynolds number per metre per unit Mach number


def num(x):
    return f'{x:.6g}'


def body_parts(t, u):
    """The body as (kind, station, length, fore_d, aft_d, shape, tip) in metres."""
    parts = []
    for b in t.get('body', []):
        station = parts[-1][1] + parts[-1][2] if parts else 0.0
        fore = parts[-1][4] if parts else 0.0
        aft = b['diameter'] * u
        if 'fore_diameter' in b:
            fore = b['fore_diameter'] * u
        elif b['kind'] == 'nose':
            fore = 0.0
        if 'length' in b:
            length = b['length'] * u
        elif 'fineness' in b:
            length = b['fineness'] * aft
        else:
            length = (aft - fore) / 2 / math.tan(math.radians(b['half_angle_deg']))
        parts.append((b['kind'], station, length, fore, aft, b.get('shape'), b.get('tip_radius', 0.0) * u))
    return parts


def section(f):
    s = f['section']
    mean = (f['root_chord'] + f['tip_chord']) / 2
    if s == 'square':
        return 'Square', 0.0, 0.0
    if s == 'rounded':
        return 'Rounded', 0.0, 0.0
    if s == 'airfoil':
        return 'Subsonic NACA', 0.0, 0.0
    if s == 'biconvex':
        return 'Biconvex', 0.0, 0.0
    if s == 'double_wedge':
        return 'Double Wedge', 0.5 * mean, 0.0
    if s == 'hexagonal':
        frac = f.get('hexagonal_fraction', 0.25)
        return 'Hexagonal', frac * mean, frac * mean
    if s == 'le_wedge':  # sharp leading edge, blunt trailing edge: RASAero II has no such section (its Hexagonal with FX3 = 0 returns Cd 2-4 supersonic on the
        # Basic Finner, a singular case): written as Double Wedge, what a RASAero II user would pick; the blunt trailing edge's base drag is lost
        return 'Double Wedge', 0.5 * mean, 0.0
    raise ValueError(f'fin section {s}')


def write(t, u, scale, turbulent):
    """CDX1 text of one vehicle, lengths times `scale`, in inches; or raises ValueError with what RASAero II cannot hold."""
    parts = body_parts(t, u)
    if not parts or parts[0][0] != 'nose':
        raise ValueError('no nose first')
    fins = t.get('fins', [])
    if len(fins) > 1:
        raise ValueError(f'{len(fins)} fin sets (RASAero II: one per part, fins on the sustainer only)')
    if t.get('protuberances'):
        raise ValueError('protuberances')
    length = parts[-1][1] + parts[-1][2]
    fin_part = None
    fin = None
    if fins:
        f = fins[0]
        if (len(f['angles_deg']) if 'angles_deg' in f else f['count']) < 3:
            raise ValueError('two fins (RASAero II returns a body-alone CNa for a 2-fin set: 5.4 against 12.9 measured on allen2001 fin8)')
        if f.get('planform', 'trapezoidal') != 'trapezoidal':
            raise ValueError('elliptical fins')
        if f.get('cant_deg', 0.0):
            raise ValueError('canted fins')
        le = f['station'] * u if 'station' in f else length - f['le_to_base'] * u
        for i, p in enumerate(parts):
            if p[1] - 1e-9 <= le <= p[1] + p[2] + 1e-9 and p[0] != 'nose':
                fin_part = i
        if fin_part is None:
            raise ValueError('fins not on a tube, transition or boattail')
        sec, fx1, fx3 = section(f)
        fin = dict(count=len(f['angles_deg']) if 'angles_deg' in f else f['count'], chord=f['root_chord'] * u, tip=f['tip_chord'] * u, span=f['span'] * u,
                   sweep=f['sweep'] * u, thickness=f['thickness'] * u, le=le, section=sec, fx1=fx1 * u, fx3=fx3 * u)
    k = scale / 0.0254
    out = ['<RASAeroDocument>', '  <FileVersion>2</FileVersion>', '  <RocketDesign>']
    for i, (kind, st, ln, fore, aft, shape, tip) in enumerate(parts):
        last = i == len(parts) - 1
        fin_xml = []
        if fin and fin_part == i:
            base = st + ln
            fin_xml = ['      <Fin>', f"        <Count>{fin['count']}</Count>", f"        <Chord>{num(fin['chord'] * k)}</Chord>",
                       f"        <Span>{num(fin['span'] * k)}</Span>", f"        <SweepDistance>{num(fin['sweep'] * k)}</SweepDistance>",
                       f"        <TipChord>{num(fin['tip'] * k)}</TipChord>", f"        <Thickness>{num(fin['thickness'] * k)}</Thickness>",
                       '        <LERadius>0</LERadius>', f"        <Location>{num((base - fin['le']) * k)}</Location>",
                       f"        <AirfoilSection>{fin['section']}</AirfoilSection>", f"        <FX1>{num(fin['fx1'] * k)}</FX1>",
                       f"        <FX3>{num(fin['fx3'] * k)}</FX3>", '      </Fin>']
        if kind == 'nose':
            if shape not in SHAPES:
                raise ValueError(f'nose shape {shape}')
            out += ['    <NoseCone>', '      <PartType>NoseCone</PartType>', f'      <Length>{num(ln * k)}</Length>', f'      <Diameter>{num(aft * k)}</Diameter>',
                    f'      <Shape>{SHAPES[shape]}</Shape>', f'      <BluntRadius>{num(tip * k)}</BluntRadius>', '      <Location>0</Location>',
                    '      <Color>Black</Color>', '    </NoseCone>']
        elif kind == 'tube':
            out += ['    <BodyTube>', '      <PartType>BodyTube</PartType>', f'      <Length>{num(ln * k)}</Length>', f'      <Diameter>{num(aft * k)}</Diameter>',
                    '      <LaunchLugDiameter>0</LaunchLugDiameter>', '      <LaunchLugLength>0</LaunchLugLength>', '      <RailGuideDiameter>0</RailGuideDiameter>',
                    '      <RailGuideHeight>0</RailGuideHeight>', '      <LaunchShoeArea>0</LaunchShoeArea>', f'      <Location>{num(st * k)}</Location>',
                    '      <Color>Black</Color>', '      <BoattailLength>0</BoattailLength>', '      <BoattailRearDiameter>0</BoattailRearDiameter>',
                    '      <BoattailOffset>0</BoattailOffset>', '      <Overhang>0</Overhang>'] + fin_xml + ['    </BodyTube>']
        elif last and aft < fore:
            # as RASAero II saves it (and `cdx1.rs` writes it): the boattail repeated in the tube ahead's Boattail* fields
            for j in range(len(out) - 1, -1, -1):
                if out[j] == '      <BoattailLength>0</BoattailLength>':
                    out[j] = f'      <BoattailLength>{num(ln * k)}</BoattailLength>'
                    out[j + 1] = f'      <BoattailRearDiameter>{num(aft * k)}</BoattailRearDiameter>'
                    break
            out += ['    <BoatTail>', '      <PartType>BoatTail</PartType>', f'      <Length>{num(ln * k)}</Length>', f'      <Diameter>{num(fore * k)}</Diameter>',
                    f'      <RearDiameter>{num(aft * k)}</RearDiameter>', f'      <Location>{num(st * k)}</Location>', '      <Color>Black</Color>'] + fin_xml + ['    </BoatTail>']
        else:
            if fin_xml:
                raise ValueError('fins on a mid-body transition')
            # RASAero II's Transition holds its rear diameter in both Diameter and RearDiameter (the front is the part ahead's), as `cdx1.rs` writes it
            out += ['    <Transition>', '      <PartType>Transition</PartType>', f'      <Length>{num(ln * k)}</Length>', f'      <Diameter>{num(aft * k)}</Diameter>',
                    f'      <Location>{num(st * k)}</Location>', f'      <RearDiameter>{num(aft * k)}</RearDiameter>', '      <Color>Black</Color>', '    </Transition>']
    out += ['    <Surface>Smooth (Zero Roughness)</Surface>', '    <CP>0</CP>', '    <ModifiedBarrowman>False</ModifiedBarrowman>',
            f"    <Turbulence>{'True' if turbulent else 'False'}</Turbulence>", '    <SustainerNozzle>0</SustainerNozzle>', '    <Booster1Nozzle>0</Booster1Nozzle>',
            '    <Booster2Nozzle>0</Booster2Nozzle>', '    <UseBooster1>False</UseBooster1>', '    <UseBooster2>False</UseBooster2>',
            '    <Comments>Bowshock registry head-to-head</Comments>', '  </RocketDesign>']
    out += ['  <LaunchSite>', '    <Altitude>0</Altitude>', '    <Pressure>0</Pressure>', '    <RodAngle>0</RodAngle>', '    <RodLength>12</RodLength>',
            '    <Temperature>59</Temperature>', '    <WindSpeed>0</WindSpeed>', '  </LaunchSite>']
    out += ['  <Recovery>', '    <Altitude1>1000</Altitude1>', '    <Altitude2>1000</Altitude2>', '    <DeviceType1>None</DeviceType1>', '    <DeviceType2>None</DeviceType2>',
            '    <Event1>False</Event1>', '    <Event2>False</Event2>', '    <Size1>0</Size1>', '    <Size2>0</Size2>', '    <EventType1>None</EventType1>',
            '    <EventType2>None</EventType2>', '    <CD1>1.3</CD1>', '    <CD2>1.3</CD2>', '  </Recovery>', '  <MachAlt />', '  <SimulationList />', '</RASAeroDocument>']
    return '\r\n'.join(out) + '\r\n', length * scale


def main():
    out = sys.argv[1]
    os.makedirs(os.path.join(out, 'cdx1'), exist_ok=True)
    rows = ['label\tconfig\tvehicle\tsplit\tscale\tlength_m\treference_diameter_m\tnote']
    for name in sorted(os.listdir(ROOT)):
        g = os.path.join(ROOT, name, 'geometry.toml')
        if not os.path.exists(g):
            continue
        t = tomllib.load(open(g, 'rb'))
        if t['split'] == 'sealed':
            continue
        u = t['caliber_m'] if t.get('units') == 'cal' else UNITS[t.get('units', 'm')]
        data = [r for r in csv.reader(l for l in open(os.path.join(ROOT, name, 'data.csv')) if not l.startswith('#'))]
        header, data = data[0], data[1:]
        vehicles = {}
        for r in data:
            notes = r[6] if len(r) > 6 else ''
            tags = dict(x.strip().split('=', 1) for x in notes.split(';') if '=' in x)
            if r[0] in QUANTITIES:
                vehicles.setdefault(tags.get('vehicle', '').strip(), []).append(r)
        for v, vrows in vehicles.items():
            tv = t if v == '' else t['variant'][v]
            label = f"{name}.{v or 'main'}"
            ref = t.get('reference_diameter')
            res = [float(r[5]) / (RE_SL_PER_M_PER_MACH * float(r[1])) for r in vrows if r[0] == 'CD0' and r[5].strip() and float(r[1]) > 0]
            scale = statistics.median(res) if res else 1.0
            try:
                for turbulent in (False, True):
                    text, length = write(tv, u, scale, turbulent)
                    open(os.path.join(out, 'cdx1', label + ('~turb' if turbulent else '') + '.CDX1'), 'w', newline='').write(text)
                rows.append(f"{label}\t{name}\t{v}\t{t['split']}\t{scale:.5g}\t{length:.5g}\t{(ref * u if ref else '')}\t")
            except ValueError as e:
                rows.append(f"{label}\t{name}\t{v}\t{t['split']}\t\t\t\tskipped: {e}")
    open(os.path.join(out, 'manifest.tsv'), 'w').write('\n'.join(rows) + '\n')
    ok = sum(1 for r in rows[1:] if 'skipped' not in r)
    print(f'{ok} vehicles written ({2 * ok} files), {len(rows) - 1 - ok} skipped -> {out}')


if __name__ == '__main__':
    main()
