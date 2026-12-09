#!/usr/bin/env python3
"""Rewrites the tables of docs/openrocket-comparison.md (results by Mach band, static, calm and wind flights) and docs/openrocket-comparison-tables.md
from the output of tools/compare-openrocket/run.sh:

    python3 tools/flight-comparison/update_openrocket_doc.py <workdir>/comparison.md

(`WRITE_DOCS=1 tools/compare-openrocket/run.sh <workdir>` calls it). The prose of the page quotes numbers from these tables and is not rewritten: read it after a run.
"""
import re,sys,pathlib
R=str(pathlib.Path(__file__).resolve().parents[2])+'/'
new=open(sys.argv[1] if len(sys.argv)>1 else sys.exit(__doc__)).read()
blocks={}
for b in re.split(r'(?m)^# ',new)[1:]:
    name=b.split('\n')[0].strip(); blocks[name]=b
def cells(l): return [c.strip() for c in l.strip().strip('|').split('|')]
def sections(b):
    d={}
    for s in re.split(r'(?m)^## ',b)[1:]:
        d[s.split('\n')[0]]=s
    return d
def flights(b,which):
    s=[v for k,v in sections(b).items() if k.startswith(which)][0]
    out={}
    for l in s.splitlines():
        if l.startswith('| Simulation'):
            c=cells(l); m=re.match(r'Simulation (\d+)',c[0]); out[(int(m.group(1)),c[1])]=c[2:]
    return out
def static(b):
    s=[v for k,v in sections(b).items() if k.startswith('Static aerodynamics, α = 0')][0]
    out={}
    for l in s.splitlines():
        if re.match(r'\| [\d.]+ \|',l): c=cells(l); out[float(c[0])]=c
    return out
def num(x): return float(x.replace('%','').replace('+',''))
def pct(x): return x.replace('%',' %')
def fmt(v,d): return f"{v:.{d}f}"
def cell3(c,d,which='rb'):
    # c = [OR, pm, dpm, rb, drb]
    return c
def wind_cell(c,d):
    return f"{fmt(num(c[0]),d)} \\| {fmt(num(c[1]),d)} ({pct(c[2])}) \\| {fmt(num(c[3]),d)} ({pct(c[4])})"
def calm_cell(c,d):
    return f"{fmt(num(c[0]),d)} \\| {fmt(num(c[3]),d)} ({pct(c[4])})"
RK={'simple':'simple_model_rocket','conical':'simple_conical_nose','dual':'dual_parachute','two':'two_stage','sf':'spaceport_final','sub':'spaceport_subscale_rev4','winglets':'pods_winglets','powered':'pods_powered','tube':'tube_fin_rocket'}
def rowrocket(label):
    l=label.lower()
    if l.startswith('simple, conical') : return 'simple_conical_nose'
    if l.startswith('simple'): return 'simple_model_rocket'
    if l.startswith('dual'): return 'dual_parachute'
    if l.startswith('two'): return 'two_stage'
    if 'spaceport final' in l: return 'spaceport_final'
    if 'subscale' in l: return 'spaceport_subscale_rev4'
doc=open(R+'docs/openrocket-comparison.md').read()
lines=doc.split('\n')
CALM={k:flights(v,'Flights (no wind') for k,v in blocks.items()}
WIND={k:flights(v,'Flights with the wind') for k,v in blocks.items()}
ST={k:static(v) for k,v in blocks.items()}
out=[]
mode=None
summ={}
s=sections(new.split('\n# ')[-1] if False else '')
# summary table
sm=new.split('## Summary by Mach band')[1]
for l in sm.splitlines():
    if l.startswith('| ') and '---' not in l and not l.startswith('| rocket |'):
        c=cells(l); summ[c[0]]=c[1:]
n_changed=0
for l in lines:
    nl=l
    m=re.match(r'\| (simple|simple, conical nose|dual parachute|two-stage|Dual parachute deployment|Two-stage rocket|A simple model rocket|simple rocket, conical nose|\*\*Spaceport final\*\* \(user\)|\*\*Spaceport subscale Rev 4\*\* \(user\)|Pods, airframes and winglets|Pods, powered|Tube fin rocket) \|',l)
    if l.startswith('| ') and re.match(r'\| (A simple|simple rocket, conical|Dual parachute deployment|Two-stage rocket|\*\*Spaceport final\*\* \(user\)|\*\*Spaceport subscale Rev 4\*\* \(user\)|Pods, |Tube fin rocket)',l):
        c=cells(l); label=c[0]
        key={'A simple model rocket':'simple_model_rocket','simple rocket, conical nose':'simple_conical_nose','Dual parachute deployment':'dual_parachute','Two-stage rocket':'two_stage','**Spaceport final** (user)':'spaceport_final','**Spaceport subscale Rev 4** (user)':'spaceport_subscale_rev4','Pods, airframes and winglets':'pods_winglets','Pods, powered':'pods_powered','Tube fin rocket':'tube_fin_rocket'}.get(label)
        if key is None: out.append(l); continue
        s=summ[key]
        if key=='pods_powered': nl=f"| {label} | {s[0]} | {pct(s[1])} | {pct(s[2])} | not comparable (pod motors) |  |"
        else: nl=f"| {label} | {s[0]} | {pct(s[1])} | {pct(s[2])} | {pct(s[3])} | {pct(s[4])} |"
    # static
    m=re.match(r'\| (simple|simple, conical nose|dual parachute|two-stage|Spaceport final|subscale Rev 4) \| ([\d.]+) \| [\d.]+ \| ',l)
    if m and l.count('|')==9:
        rk={'simple':'simple_model_rocket','simple, conical nose':'simple_conical_nose','dual parachute':'dual_parachute','two-stage':'two_stage','Spaceport final':'spaceport_final','subscale Rev 4':'spaceport_subscale_rev4'}[m.group(1)]
        mach=float(m.group(2)); c=ST[rk][mach]
        # c: Mach, CP OR, CP BS, dCP, CNa OR, CNa BS, d, Cd OR, Cd BS, d,...
        nl=f"| {m.group(1)} | {m.group(2)} | {c[1]} | {c[2]} | {fmt(num(c[4]),3)} | {fmt(num(c[5]),3)} | {c[7]} | {c[8]} ({pct(c[9])}) |"
    # calm flights
    m=re.match(r'\| (\*\*)?(simple|dual parachute|two-stage|Spaceport final|subscale Rev 4)(\*\*)?, sim (\d)([^|]*)\|',l)
    if m and ', 2 m/s' not in l and ', 6.7 m/s' not in l and len(re.findall(r'(?<!\\)\|',l))==7 and 'apogee' not in l and 'stability' not in l:
        rk=rowrocket(m.group(2)); sim=int(m.group(4)); f=CALM[rk]
        lab=cells(l)[0]
        nl=f"| {lab} | {calm_cell(f[(sim,'apogee (m)')],1)} | {calm_cell(f[(sim,'max velocity (m/s)')],1)} | {calm_cell(f[(sim,'rail-exit velocity (m/s, OR at 2 ms step)')],2)} | {calm_cell(f[(sim,'stability off rail (cal)')],2)} | {calm_cell(f[(sim,'flight time (s)')],1)} |"
    m=re.match(r'\| (\*\*)?(simple|dual parachute|two-stage|Spaceport final|subscale Rev 4)(\*\*)?, sim (\d)[^|]*, ([\d.]+) m/s \|',l)
    if m and len(re.findall(r'(?<!\\)\|',l))==5:
        rk=rowrocket(m.group(2)); sim=int(m.group(4)); f=WIND[rk]; lab=cells(l)[0]
        body=cells(l)[1]
        if '(cal)' not in '' and re.search(r'\(.*%\) \\\| ',body) and re.match(r'[\d.]+ \\\|',body):
            pass
        # discriminate tables by presence of "apogee" digits size: use second column content
        c2=cells(l)
        # table 1: columns apogee,max v,flight time ; table 2: stability, AoA, landing
        nl=None
        nl=('T',lab,sim,f)
    out.append(nl if nl is not None else l)
# second pass resolves wind tables by position: table 2 follows header containing 'stability off rail'
res=[];tbl=0
for i,x in enumerate(out):
    if isinstance(x,tuple):
        _,lab,sim,f=x
        # find nearest preceding header
        j=i
        while not str(out[j]).startswith('| rocket / simulation'): j-=1
        if 'apogee' in out[j]:
            res.append(f"| {lab} | {wind_cell(f[(sim,'apogee (m)')],1)} | {wind_cell(f[(sim,'max velocity (m/s)')],1)} | {wind_cell(f[(sim,'flight time (s)')],1)} |")
        else:
            res.append(f"| {lab} | {wind_cell(f[(sim,'stability off rail (cal)')],2)} | {wind_cell(f[(sim,'peak AoA in the 2 s after rail exit (deg)')],1)} | {wind_cell(f[(sim,'landing distance from the pad (m)')],0)} |")
    else: res.append(x)
open(R+'docs/openrocket-comparison.md','w').write('\n'.join(res))
import difflib
print(sum(1 for a,b in zip(lines,res) if a!=b),'rows changed')

tp=R+'docs/openrocket-comparison-tables.md'
old=open(tp).read(); i=old.index('\n# dual_parachute') if '\n# dual_parachute' in old else 0; j=new.index('\n# dual_parachute')
open(tp,'w').write(old[:i]+new[j:])
