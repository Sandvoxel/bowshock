#!/usr/bin/env python3
"""Writes docs/flight-comparison.md from the files of tools/flight-comparison/run.sh.

    python3 tools/flight-comparison/make_flight_comparison.py <workdir>

<workdir> holds table.md, implied.md, decompose.md, rasaero.md and rasaero-ork.md (run.sh writes all five; WRITE_DOCS=1 calls this script).
Also read: tools/flight-comparison/openrocket-on-rasaero.csv and coast-logs/coast_*.csv. Every table of the page is copied from those files; the prose
around the tables is written here, with the numbers it quotes typed in: after a regeneration that moves them, read the sentences next to each table.
"""
import re,csv,statistics as st,sys,pathlib,subprocess
R=str(pathlib.Path(__file__).resolve().parents[2])+'/'
W=(sys.argv[1] if len(sys.argv)>1 else sys.exit(__doc__)).rstrip('/')+'/'
tab=open(W+'table.md').read(); imp=open(W+'implied.md').read(); dec=open(W+'decompose.md').read(); ras=open(W+'rasaero.md').read()
D=R+'tools/flight-comparison/coast-logs/'
def bs_or(fid):
    blk=dec.split('# '+fid+'\n')[1].split('\n# ')[0]
    sec=blk.split('## Cd used in the flight')[1].split('##')[0]
    out={}
    for l in sec.splitlines():
        m=re.match(r'\| ([\d.]+)–([\d.]+) \| ([\d.–]+) \| ([\d.–]+) \| [^|]+\| ([\d.–]+) \| ([\d.–]+) \|',l)
        if m:
            lo=float(m.group(1)); 
            try: out[lo]=(float(m.group(5)),float(m.group(6)))
            except: pass
    return out
rows=[]
for fid,name in [('hyperion-ii','Hyperion-II'),('wert-prometheus-2022','Prometheus'),('itzamna-lonestar-2026','Itzamna')]:
    b=bs_or(fid)
    meas={}
    for r in csv.DictReader(open(D+f'coast_{fid}.csv')):
        if r['cd_eff_mean']: meas[round(float(r['mach_lo']),2)]=(float(r['cd_eff_mean']),int(r['n']))
    for lo in (0.2,0.4,0.6,0.8):
        ms=[meas[k] for k in (lo,round(lo+0.05,2)) if k in meas]
        bb=[b[k] for k in (lo,round(lo+0.05,2)) if k in b]
        if not ms or not bb: continue
        m=sum(a*n for a,n in ms)/sum(n for a,n in ms)
        o=sum(x[0] for x in bb)/len(bb); s=sum(x[1] for x in bb)/len(bb)
        rows.append(f'| {name} | {lo:.1f}-{lo+0.1:.1f} | {m:.3f} | {o:.3f} | {s:.3f} | {m/o:.2f} | {m/s:.2f} |')
coast='\n'.join(rows)

def sec(text,title,level='## '):
    s=text.split(level+title)[1]; s=re.split(r'\n## |\n# ',s)[0]
    return level+title+s.rstrip()+'\n'
def demote(s): return re.sub(r'(?m)^(#+) ',lambda m:'#'+m.group(1)+' ',s)
inputs=sec(tab,'Inputs'); apo=sec(tab,'Apogee above the pad, geometric (ft)')
err=sec(tab,'Error against the measured apogee (%), as the altimeter reads it')
vs=sec(tab,'Bowshock against OpenRocket, same inputs (geometric apogee, %)')
walk=sec(tab,'Walk from the scorecard fixture to the like-for-like run (geometric apogee, ft)')
day=sec(tab,"The flight's own day: OpenRocket and Bowshock in the fixture's site conditions")
tele=dec.split("# Where Bowshock's apogee differs from OpenRocket's")[1].strip()
ids=re.findall(r'(?m)^# (\S+)$',dec.split("# Where Bowshock's apogee")[0])
carried=''
for i in ids:
    blk=dec.split('# '+i+'\n')[1].split('\n# ')[0]
    t=sec(blk,'Apogee carried by each drag term (geometric, m)').split('\n',1)[1]
    t=re.sub(r'^\s*Bowshock like-for-like flown.*?\n\n','',t,flags=re.S)
    carried+=f'**{i}**\n'+t.strip()+'\n\n'
hyp=dec.split('# hyperion-ii\n')[1].split('\n# ')[0]
static=sec(hyp,"Static Cd against Mach (alpha 0, ISA sea level, OpenRocket's finishes)").split('\n',1)[1]
ras1=sec(ras,'RASAero II fixtures: measured, RASAero II, Bowshock')
ras2=sec(ras,'Flights beyond ±5 % of RASAero II: the apogee each Bowshock drag term carries')
ras3=sec(ras,"The same flights: where Bowshock's drag energy goes, and the boost")
impl=imp.split('\n',1)[1]

ork=open(W+'rasaero-ork.md').read()
t1=ork.split('## The same flights')[0]; t2='## The same flights'+ork.split('## The same flights')[1]
spl=lambda l:[x.strip() for x in re.split(r'(?<!\\)\|',l.strip().strip('|'))]
O1={spl(l)[0]:spl(l) for l in t1.splitlines() if re.match(r'\| (hyp|itz|und|wert)',l)}
O2={spl(l)[0]:spl(l) for l in t2.splitlines() if re.match(r'\| (hyp|itz|und|wert)',l)}
fl=lambda x:float(x.replace('+',''))
import statistics as st_
def stt(vals): return f"{st_.mean(abs(v) for v in vals):.1f} / {st_.mean(vals):+.1f}"
errs={'bs':[fl(O1[k][6]) for k in O1],'or':[fl(O1[k][7]) for k in O1],'r30':[fl(O1[k][8]) for k in O1],'r10':[fl(O1[k][9]) for k in O1]}
apo_stats={k:stt(v) for k,v in errs.items()}
sc=['hyperion-ii','itzamna-lonestar-2026','wert-prometheus-2022']
pk={}
for k in sc:
    c=O2[k]; m=float(c[8]); pk[k]=[100*(float(c[i])/m-1) for i in (9,10,11)]
pk_stats=[stt([pk[k][i] for k in sc]) for i in range(3)]
pk_rows='\n'.join(f"| {k} | {O2[k][8]} | {O2[k][9]} ({pk[k][0]:+.1f} %) | {O2[k][10]} ({pk[k][1]:+.1f} %) | {O2[k][11]} ({pk[k][2]:+.1f} %) |" for k in sc)
# ---- three-way table for the 7 ork flights, from table.md ----
def rows(section,pat):
    return {l.split('|')[1].strip():[x.strip() for x in l.strip('|').split('|')] for l in section.splitlines() if re.match(pat,l)}
E=rows(err,r'\| (hyp|itz|und|wert)'); A=rows(apo,r'\| (hyp|itz|und|wert)')
three='| flight | measured ft (as the altimeter reads) | OpenRocket (stored) | Bowshock like-for-like | Bowshock, scorecard headline | RASAero II, 30.5 µm | RASAero II, 10.2 µm |\n|---|---|---|---|---|---|---|\n'
for k in E:
    three+=f'| {k} | {A[k][1]} | {E[k][1]} % | {E[k][3]} % | {E[k][7]} % | {O1[k][8]} % | {O1[k][9]} % |\n'
three+=f'| **mean \\|e\\| / bias** | | 7.5 / +1.2 | 9.0 / +7.3 | {apo_stats["bs"]} | {apo_stats["r30"]} | {apo_stats["r10"]} |\n'

# ---- OpenRocket on the RASAero fixtures ----
C=list(csv.DictReader(open(R+'tools/flight-comparison/openrocket-on-rasaero.csv')))
f=lambda r,k: float(r[k])
t4='| fixture | peak Mach BS \\| OR | measured ft | RASAero II ft | OpenRocket ft | Bowshock ft | RASAero II error | OpenRocket error | Bowshock error | OR − RASAero | BS − RASAero |\n|---|---|---|---|---|---|---|---|---|---|---|\n'
for r in C:
    tum=' (tumbled)' if r['openrocket_tumbled']=='true' else ''
    t4+=f"| {r['id']}{tum} | {r['peak_mach_bowshock']} \\| {r['peak_mach_openrocket']} | {r['measured_ft']} | {r['rasaero_ft']} | {r['openrocket_ft']} | {r['bowshock_ft']} | {r['rasaero_vs_measured_pct']} % | {r['openrocket_vs_measured_pct']} % | {r['bowshock_vs_measured_pct']} % | {r['openrocket_vs_rasaero_pct']} % | {r['bowshock_vs_rasaero_pct']} % |\n"
ex=[r for r in C if r['openrocket_tumbled']!='true']
def ms(rows,k):
    v=[f(r,k) for r in rows]; return f"{st.mean(abs(x) for x in v):.1f} / {st.mean(v):+.1f}"
groups=[('20 flights (Proteus 6 excluded)',ex),('13 flights, peak Mach < 1.2',[r for r in ex if f(r,'peak_mach_bowshock')<1.2]),('7 flights, peak Mach ≥ 1.2 (Proteus 6 excluded)',[r for r in ex if f(r,'peak_mach_bowshock')>=1.2]),('6 of those without Kinsel A-601',[r for r in ex if f(r,'peak_mach_bowshock')>=1.2 and r['id']!='kinsel-a601'])]
st4='| set | n | RASAero II vs measured | OpenRocket vs measured | Bowshock vs measured | OpenRocket vs RASAero II | Bowshock vs RASAero II |\n|---|---|---|---|---|---|---|\n'
for n,rs in groups:
    st4+=f"| {n} | {len(rs)} | {ms(rs,'rasaero_vs_measured_pct')} | {ms(rs,'openrocket_vs_measured_pct')} | {ms(rs,'bowshock_vs_measured_pct')} | {ms(rs,'openrocket_vs_rasaero_pct')} | {ms(rs,'bowshock_vs_rasaero_pct')} |\n"
kin=[r for r in C if r['id']=='kinsel-a601'][0]['note']

_head=subprocess.run(['git','rev-parse','--short','HEAD'],capture_output=True,text=True).stdout.strip()
_dirty=subprocess.run(['git','status','--porcelain','--untracked-files=no','--','crates','data'],capture_output=True,text=True).stdout.strip()
STATE=f"commit `{_head}`"+(" plus uncommitted changes" if _dirty else "")

doc=f'''# Like-for-like flight comparison: measured, Bowshock, OpenRocket, RASAero II

State: {STATE}; the numbers below are from that tree. Every table is the output of the script named under it, copied unchanged;
the sentences around the tables cite the table they read. `docs/accuracy.md` is the plain-language summary. Regeneration is in §7.

**What is compared.**

* **Seven `.ork` flights** (`crates/bowshock/assets/validation/flights/ork/`): the measured apogee (a barometric altimeter in every case), OpenRocket 23.09's stored simulation, and Bowshock flying *the same inputs* (the imported `.ork`, its exported thrust curve, rod, site, mean wind, no gusts).
  RASAero II 1.0.2.0 flew them in a Windows VM (`tools/compare-rasaero/vm/`; `tools/flight-comparison/rasaero-on-ork.csv`, §2.2).
* **Twenty-one RASAero II flights** (the `*.json` fixtures of `crates/bowshock/assets/validation/flights/` that carry a RASAero II apogee): the measured apogee, RASAero II's own stored prediction, **OpenRocket flying the same rockets through the `.ork` exporter**, and Bowshock (§3-§4).
* All of these are trend checks. None of the seven `.ork` fixtures records the flown mass, and the RASAero II apogees are its author's published comparisons, not blind predictions.

## 1. Altimeter datum

Every one of the seven measured apogees is a barometric altimeter's pressure altitude, not a geometric height. The scorecard converts a model's geometric apogee to what the altimeter reads in the atmosphere that model flew
(`indicated_above_pad`, `crates/bowshock-sim/tests/scorecard/flights.rs`) before comparing with the measurement. An earlier OpenRocket comparison compared OpenRocket's *geometric* apogee with the measurement. The tables here convert **both** models the same way; the column `OR stored raw` of the error table keeps the unconverted number: OpenRocket 6.2 % mean error / +2.3 % bias unconverted,
7.5 % / +1.2 % converted. The two conventions differ by up to 8.5 points on one flight (Prometheus: −2.5 % raw, −11.0 % converted). The atmosphere used for the conversion takes the flight's site temperature, which for Hyperion, Prometheus and Itzamna is a sun-heated bay sensor; the conversion is then 4-5 % too large against GPS and inertial height, so **the scored errors of those three flights are understated by about 4 points, for all three programs** (against GPS Hyperion was +22.3 % where +17.2 % was scored; `docs/research/flight-bias-cause.md` §4.4). The correction that lowers an error was made (Prometheus's sourced mass); the one that raises errors was not.

## 2. The seven `.ork` flights: measured, Bowshock, OpenRocket, RASAero II

{three}
Errors are against the measured apogee as the altimeter reads it (the error table below). "Bowshock like-for-like" flies OpenRocket's inputs: the `.ork`'s own finishes and OpenRocket's exported thrust curve. "Bowshock, scorecard headline" is the flight as the scorecard flies it
(one finish rule: the app's default 20 µm; the catalogue motor at its certified impulse; the flight's logged site; Prometheus at its sourced mass, entry 19). **Bowshock is the furthest of the three programs from the measured apogee on these seven flights**: headline 12.8 % / +12.7 %, like-for-like 9.0 % / +7.3 %, against OpenRocket 7.5 % / +1.2 % and RASAero II 8.9 % / +5.2 % (30.5 µm; 10.2 % / +8.6 % at 10.2 µm, §2.2). At the same inputs Bowshock flies about 6 % above OpenRocket and 3.4-8.0 % above RASAero II, and the gap is made in the coast (§3). Unreliable fixtures do not explain this: the three programs fly the same fixtures at the same masses. **The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for every program** (§1, sun-heated bay temperature). OpenRocket's figure above is the stored simulation, which flies Prometheus at the `.ork`'s 18.47 kg; Bowshock and RASAero II fly the sourced 20.65 kg (§2.2).

{demote(inputs)}
The finishes column is read from the `.ork`s by the importer, which now reads OpenRocket 23.09's finish names correctly. The earlier regeneration of this page read Itzamna's and UND 2023-04-02's parts as "Custom (60 µm)"; they are now Custom (250 µm) on one Itzamna part and "Smooth paint" on three UND 2023-04-02 parts, which moved those two flights' like-for-like numbers before the base law of entry 20 (Itzamna +10.7 → +7.4 %, UND 2023-04-02 −0.5 → +4.9 % above OpenRocket; with entry 20 they are +7.5 and +3.2 %).

{demote(apo)}
{demote(err)}
* OpenRocket's stored simulations: **7.5 % mean error, +1.2 % bias**. Bowshock on OpenRocket's inputs: **9.0 % / +7.3 %**. The headline Bowshock flight (20 µm everywhere): 12.8 % / +12.7 %; the difference to the like-for-like column is the finish (the `.ork`s' 60 µm against 20 µm), the catalogue motor against OpenRocket's exported curve, the logged site, and Prometheus's mass. The columns "BS finish table", "BS 60 µm" and "BS 20 µm" are the like-for-like flight at other finishes: **20 µm everywhere gives +13.7 % bias, 60 µm everywhere +8.3 %, the `.ork`'s own finishes +7.3 %**, so on these seven flights the rougher skin is nearer the measurements.
* The two finish rules pull the same way and should be read together: the RASAero II setting is not used in the headline because it is "a program setting, not an observation of the rocket", and OpenRocket's own 60 µm is a program default too; flying it lowers the seven-flight bias from +12.7 % to +7.3 %.

{demote(vs)}
Bowshock minus OpenRocket on identical inputs: **mean +6.1 %**, range +0.1 to +12.8 %, peak speed +0.2 to +5.0 %.

{demote(walk)}
Step 1→2 (OpenRocket's launch conditions) is −3.5 to +0.7 %; step 2→3 changes the thrust curve and the finish (header above).

{demote(day)}

### 2.1 What the measured apogee and peak speed imply

{demote(impl)}
`k Cd` is the factor on every Bowshock drag term, and `m` the factor on the dry mass, that would each alone reproduce the measured apogee. Either closes every apogee, so the seven flights cannot say which is wrong. The peak speed separates them only where the logged speed is a measurement of the peak (the four UND speeds are barometer derivatives taken while the barometer lags, so they are reference only, `docs/validation.md`):

* **Hyperion**: the mass hypothesis gives 286 m/s, the drag hypothesis 313, measured 273: *mass is nearer* (the vehicle also has air brakes whose state was not logged, fixture `confidence_reason`).
* **Itzamna**: 300 against 329, measured 334: *drag is nearer*, but that flight tilted 38° at burnout against the model's 13° (entry 19), which neither factor represents.
* **Prometheus**: 362 and 366 against 318: neither; the sourced launch mass (13.93 kg dry, RocketPy's simulation of the flight) takes the scorecard run to +6.1 % in peak speed (entry 19).

### 2.2 RASAero II on the seven `.ork` flights

RASAero II 1.0.2.0 (driven in a Windows VM, `tools/compare-rasaero/vm/`) flew each `.ork` flight as the scorecard flies it: the fixture's site, rail and wind, the launch weight and CG as Bowshock flies them, its own curve of the same motor. RASAero II has eight sand roughnesses, none of them 20 µm: its two nearest finishes, **Rough Camouflage Paint (30.5 µm)** and **Camouflage Paint (10.2 µm)**, bracket Bowshock's 20 µm *roughness* (not its apogee, see below). Numbers are `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, unchanged:

{demote(t1.split(chr(10),1)[1].strip())}

{demote(t2.strip())}

Apogee, mean |error| / bias over the seven flights (percent, as the altimeter reads): **OpenRocket {apo_stats["or"]}**, RASAero II at 30.5 µm {apo_stats["r30"]}, at 10.2 µm {apo_stats["r10"]}, Bowshock at 20 µm {apo_stats["bs"]} (the OpenRocket figure is its flight of the fixture's day, which differs a little from its stored simulation's 7.5 % / +1.2 %).

* **Apogee: OpenRocket is nearer the measured apogee on average and on Hyperion, Itzamna and UND 2024 full-scale**; Bowshock is nearest on UND 2023-03-05 (+1.3 %) and Prometheus (−0.2 %); RASAero II (30.5 µm) on UND 2023-04-02 (+4.1 %); UND 2024 subscale is a tie (OpenRocket +6.0 %, RASAero II +6.1 %).
* **Peak speed**, where the logged speed is a measurement (Hyperion, Itzamna, Prometheus; the four UND speeds are barometer derivatives and are reference only), error against measured:

| flight | measured ft/s | Bowshock | OpenRocket | RASAero II (30.5 µm) |
|---|---|---|---|---|
{pk_rows}
| **mean \\|e\\| / bias** | | {pk_stats[0]} | {pk_stats[1]} | {pk_stats[2]} |

  **RASAero II is nearest on peak speed on average** (7.1 %), OpenRocket and Bowshock about equal (8.4 % and 8.7 %); per flight OpenRocket is nearest on Hyperion, Bowshock on Itzamna (−1.6 %), RASAero II on Prometheus.
* **Same finish, same flight:** at RASAero II's 30.5 µm Bowshock's apogee is 3.4-8.0 % above RASAero II's on every flight (`BS − RASAero II`), and its peak speed within −3.9 … +2.0 %. RASAero II's smoother finish raises its apogee by 0.4-5.8 % (30.5 → 10.2 µm). The two finishes bracket Bowshock's *roughness*, not its apogee: Bowshock's 20 µm apogee is above RASAero II's at **both** finishes on all seven flights, +4.0 to +10.2 % above the 30.5 µm run and +2.1 to +5.5 % above the 10.2 µm run, which is smoother than Bowshock's.
* **The cause is not found.** Mass is the same in all three programs (the design file's; for Prometheus the sourced 20.65 kg in Bowshock and RASAero II, OpenRocket's stored run 18.47 kg), so a wrong flown mass moves them together and **cannot explain why Bowshock flies 3.4-8.0 % above RASAero II and about 6 % above OpenRocket at the same inputs**. That gap is made after burnout (peak speeds agree with RASAero II within −3.9 … +2.0 %), in the coast, where Bowshock's drag is lower than either program's [INFERENCE from the two columns]. All three read +13 … +18 % above Hyperion's measured peak speed (1061, 1014 and 1036 ft/s against 897), which a shared heavy flown mass would explain, but no flown mass is recorded: whether the rockets flew 13-20 % heavier (then OpenRocket under-predicts these flights by about 6 % [INFERENCE: its error less Bowshock's like-for-like error]) or the file masses are right and the programs lack drag is not decided by any measurement here. Candidates for Bowshock's part, each an open issue with its size in `docs/accuracy.md` §7: unmodelled excrescences (2-4 % of Cd), Itzamna's real finish, the fin leading-edge compressibility slope (Prometheus), Hyperion's friction-like +10 %. A base raised to OpenRocket's level is contradicted by free-flight base pressures and by the weighed Adventurer coast (`docs/research/base-drag.md`).
* **Design variants** (the `.ork`'s own finishes and mass, in the second table): RASAero II's nearest finish is Rough Camouflage Paint on six flights and Cast Iron (Very Rough, 254 µm) on Itzamna, whose parts are mostly 500 µm and 150 µm. Bowshock's design apogee is +0.4 … +6.5 % above RASAero II's design apogee on all seven flights (Hyperion +4.3, Itzamna +2.0, UND 2023-03-05 +1.9, UND 2023-04-02 +6.5, UND 2024 full-scale +0.4, UND 2024 subscale +2.1, Prometheus +1.7 %, computed from the `BS design` and `RASAero II design` columns); these are program-to-program, not measured.

## 3. Where the Bowshock and OpenRocket apogees differ: the drag-term walk

`flight_comparison decompose` flies Bowshock on a drag table in which one term is OpenRocket's static one and the rest are Bowshock's own, then on OpenRocket's whole static Cd, then with the jet model's base-drag credit switched off (`SimInput::jet_base_drag = false`; the thrust, including its rise with altitude, is unchanged). In that order (percent of OpenRocket's apogee; the sign is Bowshock's excess carried by the term):

{tele}

* **Base drag carries most of the difference: +5.5 % on average (+1.0 to +8.6 %).** OpenRocket (Niskanen eq. 3.94 after Fleeman) takes `0.12 + 0.13 M²` on the base area: 0.132 at Mach 0.3 and 0.225 at 0.9 on Hyperion; Bowshock's law (entry 20: `0.040/√C_fB`, level to Mach 0.9) gives 0.076 and 0.079 (static table below). The measurements do not favour OpenRocket's level (`docs/research/base-drag.md`: free-flight base pressures, the weighed Adventurer coast), so this is the term that explains the difference, not the one to change.
* **Friction, pressure, fins and lugs together: −1.5 % on average (−2.9 to −0.3 %).** They cancel inside: at Mach 0.3 Bowshock's friction + fins + lugs is above OpenRocket's friction on all seven flights (Hyperion 0.360 against 0.319), the fin term alone four to six times OpenRocket's fin sets (Hyperion 0.083 against 0.018). The pressure term is larger in OpenRocket at Mach 0.9 (Hyperion 0.145 against 0.0025): that is the drag rise from Mach 0.8 to 1.0, as large a part of the −30 % total difference at Mach 0.9 as the base term (0.143 against 0.146 of Cd, static table).
* **The exhaust-area credit: +1.4 % on average (+0.3 to +2.0 %)**: the base drag the jet model removes while a motor burns; OpenRocket has none.
* **"Not drag" is small except on Prometheus**: +0.6, −0.0, +0.2, +0.3, +0.4, +0.0 and +3.8 %. It is not the mass: both programs fly the same one. It holds everything that is not drag, including **Bowshock's rise of thrust with altitude, which OpenRocket does not have** (entry 13), and the atmosphere (Prometheus, 306.5 K at 1401 m, cools faster in OpenRocket's atmosphere than the standard lapse Bowshock uses; [INFERENCE: not isolated by a run]). The altitude thrust is therefore worth less than a few percent on these flights, but it is **not** separated from the rest by this table.

### 3.1 Apogee carried by each drag term, per flight

{carried.strip()}

### 3.2 Static Cd against Mach, Hyperion-II

{demote(static)}
The other six flights are in `<workdir>/decompose.md`. The base columns cross at Mach 1.0-1.2: Bowshock's base term is 37-65 % below OpenRocket's from Mach 0.1 to 0.9 on Hyperion and 8-16 % above it from Mach 1.2 to 2 (the Aeroprediction mean curve against Fleeman's `0.25/M`).

### 3.3 What the flight logs say about the coast Cd

The coast-phase Cd the flight logs imply, `D/m = −dV/dt − g sin γ` after burnout, `Cd_eff = 2 m (D/m) / (ρ V² A_ref)` with OpenRocket's burnout mass and reference area (the flown mass is unknown: **±5 % systematic**), by Mach bin
(`tools/flight-comparison/coast-logs/coast_<id>.csv` and `.md`, with the method, the raw-log URLs and the noise; the OpenRocket and Bowshock columns are the coast means of `decompose.md`, bins of 0.05 averaged in pairs; bins below Mach 0.2 are not resolved and are not shown; the UND flights are noise-limited and not shown):

| flight | Mach | measured Cd_eff | OpenRocket | Bowshock | measured / OR | measured / BS |
|---|---|---|---|---|---|---|
{coast}

* **Which Bowshock this is.** The Bowshock column is the like-for-like flight at the `.ork`'s own finishes (60 µm on most parts), at OpenRocket's burnout mass, not the 20 µm headline of §2. Against the **headline model at the fixture's mass** the measured coast `CdA/m` is 1.10 on Hyperion, 1.28 on Itzamna and 0.83 on Prometheus (0.95 at its sourced mass), and 1.05, 1.28 and 1.02 after the base law of entry 20 (`docs/research/flight-bias-cause.md` §4, `docs/research/base-drag.md` §4.2). Itzamna's 1.28 is the 20 µm default on a rocket whose file says 150-500 µm: 0.75-0.93 at the file's finishes.
* **Level:** at OpenRocket's burnout mass the measured coast Cd is below both programs on these three flights (Bowshock's: 9-11 % below on Hyperion, 9-26 % on Prometheus, 6-26 % on Itzamna, from the table). Cd scales with the flown mass, which no flight records. This page argues for 13-21 % more mass than the files on several of these rockets (§2.1; Prometheus's sourced mass is 12 % above OpenRocket's 18.47 kg): with it the measured values rise by that factor, to about 1.0-1.1 of Bowshock's on Hyperion, and the table says nothing against Bowshock's drag. The bin-to-bin scatter of the measured Cd is 5-10 % (`coast_hyperion-ii.md`), so single bins are not firm.
* **Mach dependence:** from Mach 0.2-0.3 to 0.6-0.7 OpenRocket's coast Cd rises +15 % (Hyperion), +18 % (Prometheus) and +7 % (Itzamna); Bowshock's +2 %, +3 % and −1 %; the measured one +4 %, −14 % and +17 %. Hyperion is nearer Bowshock; Prometheus fits neither program; Itzamna's rise (GPS ground speed in a 6.7 m/s wind) is beyond OpenRocket's.
* So the logs do **not** show that Bowshock's coast drag is too low, and they do not show it is right: against the headline model the measured drag is 1-2 % high on the weighed airframe, 5-10 % high on Hyperion, high on Itzamna at 20 µm and 5-17 % low on Prometheus, and Bowshock's coast drag is below RASAero II's and OpenRocket's on all seven flights (§2.2). They do not choose between the base-drag laws of the programs on level; the weighed airframe and the free-flight base pressures do (`docs/research/base-drag.md`).

### 3.4 Where the +7.3 % is made

The flights with a flight log were split into boost and coast (`docs/aero-changelog.md` entry 19; the per-flight table is in `docs/research/flight-bias-cause.md`). **That split is weak and not reproducible from the repository** (scratch scripts). Over the 21 flights with a log, at commit `5384615`: total +8.8 % = **+10.9 % made before burnout** and **−1.9 % in the coast**; the seven holdout flights +13.3 % = +17.8 % − 3.9 %. On the **six rows with unadjusted inertial data** (four 2022 Adventurer flights, Hyperion, Prometheus) it is **+8.8 / −1.4**; eight rows use an accelerometer closed with a fitted offset (±5 % in impulse per unit mass), four are UND barometer rows (the least reliable), and on 9 of the 18 rows with both numbers the coast part and the measured coast drag disagree in sign. The measured burnout speed is 8-26 % below Bowshock's on the rockets whose flown mass is unrecorded or doubtful (1-5 % on the one airframe that was weighed).
What this supports: the boost is short of impulse per unit mass on most logged flights (mass or delivered impulse; one flight has a sourced mass, Prometheus), the obsolete J570W file (not an `.ork` flight, fixed in entry 19) and trajectories the scorecard does not fly (Itzamna's 38° tilt at burnout). What it does **not** support is "the drag is right": a mass error is shared by all three programs and cannot explain why Bowshock flies above the other two at the same inputs (§2.2, §3).

## 4. The twenty-one RASAero II flights: measured, RASAero II, OpenRocket, Bowshock

OpenRocket flew each fixture as an `.ork` written by the Bowshock exporter (`tools/flight-comparison/openrocket-on-rasaero.sh`): the airframe, one fin set, two rail buttons, the document's whole dry mass as one component (so OpenRocket's launch mass and CG are the fixture's), the motor curve Bowshock flies (as a RASP file), and one stored simulation at the fixture's site with no gusts, flown by OpenRocket 23.09 at its own 50 ms step.
Not carried to OpenRocket (it has no such input): the nose tip radius, the nozzle exit diameter, and a hexagonal fin section (written as an airfoil); finishes are written as the nearest of OpenRocket's nine. All 21 loaded without warnings and mass, CG and the motor impulse match the fixtures (CSV columns `launch_mass_kg_*`, `cg_m_*`); OpenRocket tumbled on one flight.

{t4}
(errors against the measured apogee: Bowshock and OpenRocket as the altimeter reads it, RASAero II as published; "OR − RASAero" and "BS − RASAero" compare geometric apogees. Source: `tools/flight-comparison/openrocket-on-rasaero.csv`.)

* **Proteus 6**: OpenRocket tumbled mid-burn at about Mach 2.3 (large angle of attack); its 12 122 ft is not a flight of the rocket and is left out of every aggregate below.
* **Kinsel A-601**: {kin}

Mean |error| / bias, percent (computed from the CSV):

{st4}
Reading it, plainly:

* **Against the measurements RASAero II is nearest overall** (20 flights: 5.7 % / +2.3 %), Bowshock next (6.8 % / +2.3 %), OpenRocket last on mean error (8.5 % / +0.4 %).
* **Below Mach 1.2 (13 flights, all with a recorded launch weight) Bowshock and RASAero II are about level on mean error** (5.2 % and 5.4 %); OpenRocket is 7.6 % and 4.0 % *low* on average. RASAero II's published apogees are geometric; put on the altimeter's datum with Bowshock's own conversion factor per flight it is 5.7 % / −5.5 % [INFERENCE: the conversion is Bowshock's, not RASAero II's]. So where the launch weight is known OpenRocket and RASAero II both read 4-5.5 % low and Bowshock is unbiased (5.2 % / +0.2 % here; `docs/research/base-drag.md` §6.5 has 5.1 % / +0.2 % with the datum computed there). On those flights OpenRocket and RASAero II are close to each other (mean difference 5.2 %, OpenRocket +1.6 % above), and Bowshock is above both (mean +6.1 % above RASAero II).
* **Supersonic is where the programs part**: on six supersonic flights without Kinsel OpenRocket (4.8 % / +3.0 %) is nearer the measurements than RASAero II (6.7 % / +5.3 %) and Bowshock (10.2 % / +5.9 %); with Kinsel OpenRocket is 10.2 % because it reads +42.8 % on that flight (peak Mach 2.35 against Bowshock's 2.08). Qu8k: OpenRocket +4.6 %, RASAero II −4.3 %, Bowshock +30.0 %.
* Excluding Proteus 6, against RASAero II OpenRocket is **+3.5 % / 7.7 %** and Bowshock **+5.5 % / 9.6 %**.

{demote(ras1)}
(This is `flight_comparison rasaero`, Bowshock against RASAero II without OpenRocket; the CSV above has the OpenRocket column.)

{demote(ras2)}
{demote(ras3)}
Where a peak speed is stored for RASAero II (12 of the flights above), the factor on every Bowshock drag term that reproduces its apogee reproduces its peak speed to −2.5 … +1.8 % (`BS peak at k apogee` against `RASAero II peak`), but the whole-Cd factor that gives RASAero II's *peak speed* (`k peak`) differs from `k all` by −0.30 … +0.19 (Raven 1.05 against 1.35; the two FMJ flights 1.11 and 1.07 against 0.92): the peak speed is insensitive to the factor, so this is **not** evidence that RASAero II's drag is a uniform multiple of Bowshock's.

## 5. Caveats

* The seven `.ork` flights are bracket checks (`low` or `medium` confidence; none records the flown mass: Hyperion's payload ballast is "subject to change", Prometheus' `.ork` is "not as flown", the UND revisions are unrecorded).
* OpenRocket 23.09's results come from the harness (`tools/openrocket-harness`). The seven-flight OpenRocket side was not re-run for this regeneration (`SKIP_OPENROCKET=1`); the Bowshock side was re-flown. OpenRocket varies about 1 % run to run on staged rockets (`docs/openrocket-comparison.md`).
* RASAero II was not re-run for the 21-flight tables of §4: those numbers are its stored outputs (apogees and speeds of its example files and its comparison page). The seven `.ork` flights of §2.2 were flown in RASAero II 1.0.2.0 in a Windows VM.
* Three RASAero II fixtures were not flown: `ezi-65-j450st` (no motor J450) and `rabia` (no motor L1080) are missing from the local `rasp.eng`; `hmc-e190-h148r` is not a RASAero II fixture and its launch mass is unknown (17-22 % above the stated one by the accelerometer integral, `docs/aero-changelog.md` entry 19). `docs/validation.md` still lists the third with the RASP reason.
* Six of the 21 flights are "local": their motor curves exist only in RASAero II's own `rasp.eng` (not redistributable); they reproduce only with `BOWSHOCK_RASP_ENG`. (`docs/validation.md` and `run.sh` speak of "Mach 1.8-3.3" for them; Qu8k reaches Mach 3.6.)

## 6. What would complete this page

* The weighed launch mass of Hyperion and of the UND flights, which would decide mass against drag (§2.1).

## 7. How to regenerate this document

```sh
# Bowshock, OpenRocket (harness, headless), the RASAero II fixtures, the RASAero II runs of the seven .ork flights; WRITE_DOCS=1 also rewrites this page
WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the same, reusing the OpenRocket output in <workdir>/ref
SKIP_OPENROCKET=1 WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the 21 RASAero II fixtures flown in OpenRocket through the .ork exporter -> tools/flight-comparison/openrocket-on-rasaero.csv (needs the OpenRocket jar and java)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/openrocket-on-rasaero.sh
```

`run.sh` writes `table.md` (§2), `implied.md` (§2.1), `decompose.md` (§3), `rasaero.md` (§4) and `rasaero-ork.md` (§2.2; `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, the CSV being RASAero II's own, from the VM run), and `tools/flight-comparison/make_flight_comparison.py <workdir>` assembles this page from them. Every table is copied from those files, the CSV or `coast-logs/`; the mean and range lines under the tables, the three-way tables of §2 and §4 and the grouped statistics of §4 are computed by the script. The sentences around the tables quote numbers typed into the script: after a regeneration that moves them, read the prose beside each table (`git diff docs/flight-comparison.md` shows what moved).
'''
open(R+'docs/flight-comparison.md','w').write(doc)
print(len(doc))
