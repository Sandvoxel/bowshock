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

# ---- figures quoted in the prose, from the same tables ----
pc=lambda s: s.replace(' /',' % /')+' %'
sg=lambda s: s.replace('-','−')
rng=lambda v,sep=' to ': sg(f"{min(v):+.1f}{sep}{max(v):+.1f}")
mean=lambda v: sg(f"{st.mean(v):+.1f}")
me=spl([l for l in err.splitlines() if l.startswith('| **mean')][0])[1:]; bi=spl([l for l in err.splitlines() if l.startswith('| **bias')][0])[1:]
or_st=f"{me[0]} % / {bi[0]} %"; lfl=f"{me[2]} % / {bi[2]} %"
three+=f'| **mean \\|e\\| / bias** | | {me[0]} / {bi[0]} | {me[2]} / {bi[2]} | {apo_stats["bs"]} | {apo_stats["r30"]} | {apo_stats["r10"]} |\n'
V=rows(vs,r'\| (hyp|itz|und|wert)'); dv=[fl(V[k][1]) for k in V]; dvpk=[fl(V[k][6]) for k in V]
TL=rows(tele,r'\| (hyp|itz|und|wert)'); tl=lambda j:[fl(TL[k][j]) for k in TL]
d30=[fl(O2[k][4]) for k in O2]; dpk=[fl(O2[k][12]) for k in O2]
over=lambda a,b:[100*(float(O2[k][a].split()[0])/float(O2[k][b].split()[0])-1) for k in O2]
design=over(6,7); design_list=', '.join(f"{k} {v:+.1f}" for k,v in zip(O2,design))
# ---- the gap by term: gap.md, gap-data.md (run.sh) and coast-logs/coast_from_state.md ----
gap=open(W+'gap.md').read(); gdata=open(W+'gap-data.md').read(); cfs=open(D+'coast_from_state.md').read().strip()
gsum=gap.split('# Summary')[1].split('\n',1)[1].strip()
GS=spl([l for l in gsum.splitlines() if l.startswith('| **mean')][0])
gids=re.findall(r'(?m)^# (\S+)$',gap.split('# Summary')[0])
gblk=lambda i: gap.split('# '+i+'\n')[1].split('\n# ')[0]
TERMS={}
for i in gids:
    for l in gblk(i).split('## Static power-off Cd by term')[1].split('\n## ')[0].splitlines():
        c=spl(l)
        if len(c)==9 and re.match(r'\d',c[0]):
            v=[float(x) for x in c[2:]]; TERMS[(i,c[0],c[1])]=(v[0]+v[1],v[2],v[3]+v[4],v[5],v[6])
gmean='| Mach | program | body (friction and pressure) | base | fins | lugs | total |\n|---|---|---|---|---|---|---|\n'
for m in ('0.3','0.5','0.7','0.9'):
    for p,name in (('OpenRocket','OpenRocket'),('Bowshock (file)',"Bowshock, the file's finishes"),('RASAero II','RASAero II, 30.5 µm'),('Bowshock (30.5 um)','Bowshock, 30.5 µm'),('Bowshock (20 um)','Bowshock, 20 µm (headline)')):
        gmean+=f'| {m} | {name} | '+' | '.join(f"{st.mean(TERMS[(i,m,p)][k] for i in gids):.3f}" for k in range(5))+' |\n'
gcoast='| flight | Mach | measured Cd_eff | / OpenRocket | / Bowshock, file finishes | / RASAero II 30.5 µm | / Bowshock 30.5 µm | / Bowshock 20 µm |\n|---|---|---|---|---|---|---|---|\n'
for i,name in (('hyperion-ii','Hyperion-II'),('wert-prometheus-2022','Prometheus'),('itzamna-lonestar-2026','Itzamna')):
    for l in gblk(i).split('## Coast Cd against the flight log')[1].splitlines():
        if re.match(r'\| \d',l):
            c=spl(l); gcoast+=f'| {name} | {c[0]} | {c[1]} | '+' | '.join(c[7:])+' |\n'
gd=lambda title: demote(demote(sec(gdata,title))).strip()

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
(`indicated_above_pad`, `crates/bowshock-sim/tests/scorecard/flights.rs`) before comparing with the measurement. An earlier OpenRocket comparison compared OpenRocket's *geometric* apogee with the measurement. The tables here convert **both** models the same way; the column `OR stored raw` of the error table keeps the unconverted number: OpenRocket {me[7]} % mean error / {bi[7]} % bias unconverted,
{or_st} converted. The two conventions differ by up to {max(abs(fl(E[k][1])-fl(E[k][8])) for k in E):.1f} points on one flight (Prometheus: {E['wert-prometheus-2022'][8]} % raw, {E['wert-prometheus-2022'][1]} % converted). The atmosphere used for the conversion takes the flight's site temperature, which for Hyperion, Prometheus and Itzamna is a sun-heated bay sensor; the conversion is then 4-5 % too large against GPS and inertial height, so **the scored errors of those three flights are understated by about 4 points, for all three programs** (against GPS Hyperion was +22.3 % where +17.2 % was scored; `docs/research/flight-bias-cause.md` §4.4). The correction that lowers an error was made (Prometheus's sourced mass); the one that raises errors was not.

## 2. The seven `.ork` flights: measured, Bowshock, OpenRocket, RASAero II

{three}
Errors are against the measured apogee as the altimeter reads it (the error table below). "Bowshock like-for-like" flies OpenRocket's inputs: the `.ork`'s own finishes and OpenRocket's exported thrust curve. "Bowshock, scorecard headline" is the flight as the scorecard flies it
(one finish rule: the app's default 20 µm; the catalogue motor at its certified impulse; the flight's logged site; Prometheus at its sourced mass, entry 19). **Bowshock is the furthest of the three programs from the measured apogee on these seven flights**: headline {pc(apo_stats["bs"])}, like-for-like {lfl}, against OpenRocket {or_st} and RASAero II {pc(apo_stats["r30"])} (30.5 µm; {pc(apo_stats["r10"])} at 10.2 µm, §2.2). At the same inputs Bowshock flies {st.mean(dv):.1f} % above OpenRocket on average and {min(d30):.1f}-{max(d30):.1f} % above RASAero II. **§3.5 explains that gap term by term**: OpenRocket has about twice Bowshock's base drag; RASAero II has one and a half to two times its fin drag and about ten times its launch-lug drag (and less base drag); most of the difference is made in the coast. Where a term has been measured the measurement is nearer Bowshock's (free-flight base pressures, plate fins, the coast of the two rockets whose mass is known); thin-fin friction and rail guides are undecided. The other two programs are nearer the measured apogees because all three leave burnout too fast on the flights that have a log and those two then lose more of the excess in the coast [INFERENCE, §3.5]. Unreliable fixtures do not explain the order: the three programs fly the same fixtures at the same masses. **The scored errors of Hyperion, Prometheus and Itzamna are understated by about 4 points for every program** (§1, sun-heated bay temperature). OpenRocket's figure above is the stored simulation, which flies Prometheus at the `.ork`'s 18.47 kg; Bowshock and RASAero II fly the sourced 20.65 kg (§2.2).

{demote(inputs)}
The finishes column is read from the `.ork`s by the importer, which now reads OpenRocket 23.09's finish names correctly. The earlier regeneration of this page read Itzamna's and UND 2023-04-02's parts as "Custom (60 µm)"; they are now Custom (250 µm) on one Itzamna part and "Smooth paint" on three UND 2023-04-02 parts, which moved those two flights' like-for-like numbers before the base law of entry 20 (Itzamna +10.7 → +7.4 %, UND 2023-04-02 −0.5 → +4.9 % above OpenRocket; with entry 20 they are +7.5 and +3.2 %).

{demote(apo)}
{demote(err)}
* OpenRocket's stored simulations: **{me[0]} % mean error, {bi[0]} % bias**. Bowshock on OpenRocket's inputs: **{lfl}**. The headline Bowshock flight (20 µm everywhere): {me[6]} % / {bi[6]} %; the difference to the like-for-like column is the finish (the `.ork`s' 60 µm against 20 µm), the catalogue motor against OpenRocket's exported curve, the logged site, and Prometheus's mass. The columns "BS finish table", "BS 60 µm" and "BS 20 µm" are the like-for-like flight at other finishes: **20 µm everywhere gives {bi[5]} % bias, 60 µm everywhere {bi[4]} %, the `.ork`'s own finishes {bi[2]} %**, so on these seven flights the rougher skin is nearer the measurements.
* The two finish rules pull the same way and should be read together: the RASAero II setting is not used in the headline because it is "a program setting, not an observation of the rocket", and OpenRocket's own 60 µm is a program default too; flying it lowers the seven-flight bias from {bi[6]} % to {bi[2]} %.

{demote(vs)}
Bowshock minus OpenRocket on identical inputs: **mean {mean(dv)} %**, range {rng(dv)} %, peak speed {rng(dvpk)} %.

{demote(walk)}
Step 1→2 (OpenRocket's launch conditions) is −3.5 to +0.7 %; step 2→3 changes the thrust curve and the finish (header above).

{demote(day)}

### 2.1 What the measured apogee and peak speed imply

{demote(impl)}
`k Cd` is the factor on every Bowshock drag term, and `m` the factor on the dry mass, that would each alone reproduce the measured apogee. Either closes every apogee, so the seven flights cannot say which is wrong. The peak speed separates them only where the logged speed is a measurement of the peak (the four UND speeds are barometer derivatives taken while the barometer lags, so they are reference only, `docs/validation.md`):

* **Hyperion**: the mass hypothesis gives 283 m/s, the drag hypothesis 314, measured 273: *mass is nearer* (the vehicle also has air brakes whose state was not logged, fixture `confidence_reason`).
* **Itzamna**: 300 against 329, measured 334: *drag is nearer*, but that flight tilted 38° at burnout against the model's 13° (entry 19), which neither factor represents.
* **Prometheus**: 343 and 368 against 318: neither; the sourced launch mass (13.93 kg dry, RocketPy's simulation of the flight) takes the scorecard run to +7.1 % in peak speed (entry 19; +6.2 % before entry 21).

### 2.2 RASAero II on the seven `.ork` flights

RASAero II 1.0.2.0 (driven in a Windows VM, `tools/compare-rasaero/vm/`) flew each `.ork` flight as the scorecard flies it: the fixture's site, rail and wind, the launch weight and CG as Bowshock flies them, its own curve of the same motor. RASAero II has eight sand roughnesses, none of them 20 µm: its two nearest finishes, **Rough Camouflage Paint (30.5 µm)** and **Camouflage Paint (10.2 µm)**, bracket Bowshock's 20 µm *roughness* (not its apogee, see below). Numbers are `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, unchanged:

{demote(t1.split(chr(10),1)[1].strip())}

{demote(t2.strip())}

Apogee, mean |error| / bias over the seven flights (percent, as the altimeter reads): **OpenRocket {apo_stats["or"]}**, RASAero II at 30.5 µm {apo_stats["r30"]}, at 10.2 µm {apo_stats["r10"]}, Bowshock at 20 µm {apo_stats["bs"]} (the OpenRocket figure is its flight of the fixture's day, which differs a little from its stored simulation's {or_st}).

* **Apogee: OpenRocket is nearer the measured apogee on average and on Hyperion, Itzamna and UND 2024 full-scale**; Bowshock is nearest on UND 2023-03-05 (+1.3 %) and, against OpenRocket and RASAero II at 30.5 µm, on Prometheus (+3.4 % against −10.8 % and −7.1 %; RASAero II at 10.2 µm reads −2.3 %); RASAero II (30.5 µm) on UND 2023-04-02 (+4.1 %); UND 2024 subscale is a tie (OpenRocket +6.0 %, RASAero II +6.1 %).
* **Peak speed**, where the logged speed is a measurement (Hyperion, Itzamna, Prometheus; the four UND speeds are barometer derivatives and are reference only), error against measured:

| flight | measured ft/s | Bowshock | OpenRocket | RASAero II (30.5 µm) |
|---|---|---|---|---|
{pk_rows}
| **mean \\|e\\| / bias** | | {pk_stats[0]} | {pk_stats[1]} | {pk_stats[2]} |

  **RASAero II is nearest on peak speed on average** ({pk_stats[2].split()[0]} %), then OpenRocket ({pk_stats[1].split()[0]} %) and Bowshock ({pk_stats[0].split()[0]} %); per flight OpenRocket is nearest on Hyperion, Bowshock on Itzamna (−1.6 %), RASAero II on Prometheus.
* **Same finish, same flight:** at RASAero II's 30.5 µm Bowshock's apogee is {min(d30):.1f}-{max(d30):.1f} % above RASAero II's on every flight (`BS − RASAero II`), and its peak speed within {rng(dpk,' … ')} %. RASAero II's smoother finish raises its apogee by {min(over(5,3)):.1f}-{max(over(5,3)):.1f} % (30.5 → 10.2 µm). The two finishes bracket Bowshock's *roughness*, not its apogee: Bowshock's 20 µm apogee is above RASAero II's at **both** finishes on all seven flights, {rng(over(1,3))} % above the 30.5 µm run and {rng(over(1,5))} % above the 10.2 µm run, which is smoother than Bowshock's.
* **Why Bowshock is above both programs is §3.5.** Mass is the same in all three programs (the design file's; for Prometheus the sourced 20.65 kg in Bowshock and RASAero II, OpenRocket's stored run 18.47 kg), so a wrong flown mass moves them together and cannot make the difference between them. Against RASAero II at the same finish the difference is its fin drag ({sg(GS[11])} % of apogee on average) and its launch lug ({sg(GS[10])} %, three flights), its base drag being below Bowshock's ({sg(GS[12])} %); it is made mostly after burnout (peak speeds agree with RASAero II within {rng(dpk,' … ')} %). All three read +13 … +19 % above Hyperion's measured peak speed ({O2["hyperion-ii"][9]}, {O2["hyperion-ii"][10]} and {O2["hyperion-ii"][11]} ft/s against {O2["hyperion-ii"][8]}): the excess at burnout is shared, and a program with more coast drag loses more of it again [INFERENCE]. No flown mass is recorded for six of the seven; on the two rockets whose mass is known (Prometheus, sourced; the weighed Adventurer, a training flight) the logged coast drag is at or above Bowshock's and below RASAero II's and OpenRocket's (§3.5).
* **Design variants** (the `.ork`'s own finishes and mass, in the second table): RASAero II's nearest finish is Rough Camouflage Paint on six flights and Cast Iron (Very Rough, 254 µm) on Itzamna, whose parts are mostly 500 µm and 150 µm. Bowshock's design apogee is {rng(design,' … ')} % above RASAero II's design apogee on all seven flights ({design_list} %, computed from the `BS design` and `RASAero II design` columns); these are program-to-program, not measured.

## 3. Where the Bowshock and OpenRocket apogees differ: the drag-term walk

`flight_comparison decompose` flies Bowshock on a drag table in which one term is OpenRocket's static one and the rest are Bowshock's own, then on OpenRocket's whole static Cd, then with the jet model's base-drag credit switched off (`SimInput::jet_base_drag = false`; the thrust, including its rise with altitude, is unchanged). In that order (percent of OpenRocket's apogee; the sign is Bowshock's excess carried by the term):

{tele}

* **Base drag carries most of the difference: {mean(tl(2))} % on average ({rng(tl(2))} %).** OpenRocket (Niskanen eq. 3.94 after Fleeman) takes `0.12 + 0.13 M²` on the base area: 0.132 at Mach 0.3 and 0.225 at 0.9 on Hyperion; Bowshock's law (entry 20: `0.040/√C_fB`, level to Mach 0.9) gives 0.076 and 0.079 (static table below). The measurements do not favour OpenRocket's level (`docs/research/base-drag.md`: free-flight base pressures, the weighed Adventurer coast; §3.5), so this is the term that explains the difference, not the one to change.
* **Friction, pressure, fins and lugs together: {mean(tl(3))} % on average ({rng(tl(3))} %).** They cancel inside (§3.5 splits them): OpenRocket's fin friction, at the rocket-length Reynolds number, is below Bowshock's on the chord; its fin leading-edge term, the cylinder rule on the fin's full thickness at the free-stream Mach number, is above Bowshock's, most on the two rockets with airfoil fins (Hyperion, Prometheus), whose leading edge Bowshock charges on the section's nose circle since entry 21. At Mach 0.3 Bowshock's friction + fins + lugs is above OpenRocket's friction on all seven flights (Hyperion 0.357 against 0.319) and its fin term is 1.4-1.6 times OpenRocket's fins (Hyperion 0.079 against 0.054; the last column of the static table is every fin of the sets, where an earlier version of this page read one fin's row as the set and said four to six times). At Mach 0.9 OpenRocket's fins are 0.186 against Bowshock's 0.078 on Hyperion: its pressure term there (0.145 against 0.0025) is that leading-edge term of the three fins (0.140), and it is as large a part of the −37 % total difference as the base term (0.143 against 0.146 of Cd, static table).
* **The exhaust-area credit: {mean(tl(4))} % on average ({rng(tl(4))} %)**: the base drag the jet model removes while a motor burns; OpenRocket has none.
* **"Not drag" is small except on Prometheus**: {', '.join(sg(f"{x:+.1f}") for x in tl(5))} %. It is not the mass: both programs fly the same one. It holds everything that is not drag, including **Bowshock's rise of thrust with altitude, which OpenRocket does not have** (entry 13), and the atmosphere (Prometheus, 306.5 K at 1401 m, cools faster in OpenRocket's atmosphere than the standard lapse Bowshock uses; [INFERENCE: not isolated by a run]). The altitude thrust is therefore worth less than a few percent on these flights, but it is **not** separated from the rest by this table.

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

* **Which Bowshock this is.** The Bowshock column is the like-for-like flight at the `.ork`'s own finishes (60 µm on most parts), at OpenRocket's burnout mass, not the 20 µm headline of §2. Against the **headline model at the fixture's mass** the measured coast `CdA/m` was 1.10 on Hyperion, 1.28 on Itzamna and 0.83 on Prometheus (0.95 at its sourced mass) before entry 20, and 1.05, 1.28 and 1.02 with its base law (`docs/research/flight-bias-cause.md` §4, `docs/research/base-drag.md` §4.2); by bin, with entry 21, it is 1.06-1.11 on Hyperion, 1.04-1.08 on Prometheus above Mach 0.4 and 1.20-1.24 on Itzamna (§3.5). Itzamna's is the 20 µm default on a rocket whose file says 150-500 µm: 0.75-0.93 at the file's finishes.
* **Level:** at OpenRocket's burnout mass the measured coast Cd is below both programs on these three flights (Bowshock's: 5-10 % below on Hyperion, 8-21 % on Prometheus, 6-26 % on Itzamna, from the table). Cd scales with the flown mass, which no flight records. This page argues for 13-21 % more mass than the files on several of these rockets (§2.1; Prometheus's sourced mass is 12 % above OpenRocket's 18.47 kg): with it the measured values rise by that factor, to about 1.0-1.15 of Bowshock's on Hyperion, and the table says nothing against Bowshock's drag. The bin-to-bin scatter of the measured Cd is 5-10 % (`coast_hyperion-ii.md`), so single bins are not firm.
* **Mach dependence:** from Mach 0.2-0.3 to 0.6-0.7 OpenRocket's coast Cd rises +15 % (Hyperion), +18 % (Prometheus) and +7 % (Itzamna); Bowshock's changes by −2 %, −2 % and −1 %; the measured one by +4 %, −14 % and +17 %. Hyperion's is level, as Bowshock's is; Prometheus's is level from Mach 0.4 to 0.9 (0.311-0.315, its lowest bin apart), as Bowshock's is (0.392 to 0.381) and OpenRocket's is not (0.434 to 0.581); Itzamna's rise (GPS ground speed in a 6.7 m/s wind) is beyond OpenRocket's.
* So the logs do **not** show that Bowshock's coast drag is too low: against the headline model the measured drag is 1-2 % high on the weighed airframe, 6-11 % high on Hyperion at the file's mass, 4-8 % high on Prometheus at its sourced mass above Mach 0.4, and high on Itzamna at 20 µm; where the mass is known it is further below RASAero II's and OpenRocket's than it is above Bowshock's (§3.5). They do not choose between the base-drag laws of the programs on level; the weighed airframe and the free-flight base pressures do (`docs/research/base-drag.md`).

### 3.4 Where the {bi[2]} % is made

The flights with a flight log were split into boost and coast (`docs/aero-changelog.md` entry 19; the per-flight table is in `docs/research/flight-bias-cause.md`). **That split is weak and not reproducible from the repository** (scratch scripts). Over the 21 flights with a log, at commit `5384615`: total +8.8 % = **+10.9 % made before burnout** and **−1.9 % in the coast**; the seven holdout flights +13.3 % = +17.8 % − 3.9 %. On the **six rows with unadjusted inertial data** (four 2022 Adventurer flights, Hyperion, Prometheus) it is **+8.8 / −1.4**; eight rows use an accelerometer closed with a fitted offset (±5 % in impulse per unit mass), four are UND barometer rows (the least reliable), and on 9 of the 18 rows with both numbers the coast part and the measured coast drag disagree in sign. The measured burnout speed is 8-26 % below Bowshock's on the rockets whose flown mass is unrecorded or doubtful (1-5 % on the one airframe that was weighed).
What this supports: the boost is short of impulse per unit mass on most logged flights (mass or delivered impulse; one flight has a sourced mass, Prometheus), the obsolete J570W file (not an `.ork` flight, fixed in entry 19) and trajectories the scorecard does not fly (Itzamna's 38° tilt at burnout). What it does **not** decide is the drag: a mass error is shared by all three programs and cannot make the difference between them. That difference is §3.5.

### 3.5 The gap to OpenRocket and to RASAero II, term by term

`flight_comparison gap` puts each drag term of the other program into Bowshock's table in turn and flies it (`<workdir>/gap.md` has all seven flights with their Cd by term at Mach 0.3 to 0.9). OpenRocket's terms are its calculator's per-component forces (a component's row is one instance, one fin of a fin set: the harness writes the count). RASAero II writes no drag by component, so its terms are differences of its Aero Plots tables of each rocket as flown, without the lug, with 0.1 mm fins, without fins, and with a nozzle exit as wide as the base, whose power-off less power-on Cd is its base drag (`tools/flight-comparison/rasaero-aero.csv`, exported in the VM; its rules were inferred from those outputs, its code was not read). OpenRocket is compared with Bowshock at the `.ork`'s finishes (the like-for-like flight), RASAero II with Bowshock at 30.5 µm on the scorecard's flight. The evidence for each term, its sources and its limits are in `docs/research/ork-gap.md`.

**Static Cd by term, mean of the seven rockets** (alpha 0, sea level; means of the per-flight tables of `gap.md`):

{gmean}
**The apogee each term carries** (`gap.md`, unchanged):

{gsum}

* **Against OpenRocket ({sg(GS[1])} % on average) the gap is its base drag ({sg(GS[2])} %).** Its fins cancel inside: its fin friction, taken at the rocket-length Reynolds number, is 35-43 % below Bowshock's on the chord ({sg(GS[5])} %), and its leading-edge term, the cylinder rule on the fin's full thickness at the free-stream Mach number, is above Bowshock's ({sg(GS[4])} %; +4.4 and +5.7 % on Hyperion and Prometheus, whose airfoil leading edge Bowshock charges on the section's nose circle since entry 21). "Not the static Cd" ({sg(GS[8])} %) is Bowshock's exhaust credit, its rise of thrust with altitude and the atmosphere.
* **Against RASAero II at the same finish ({sg(GS[9])} %) the gap is its fin drag ({sg(GS[11])} %) and its launch lug ({sg(GS[10])} %: Hyperion +2.7, Itzamna +6.0, Prometheus +2.8, the three files that model their rail guides as a lug), while its base drag is *below* Bowshock's ({sg(GS[12])} %).** Bowshock flown on RASAero II's whole static table lands within −2.2 to +1.7 % of RASAero II's own apogee, so the static table is the difference.
* **The two other programs agree with each other on apogee and on no single term**: their base terms differ by a factor of 2.4-2.8 and their fin terms by 1.2-2.4 (Mach 0.3-0.9, the mean table).
* **Most of it is made in the coast**: the drag work of the differences along Bowshock's flight is 57-80 % after burnout against OpenRocket and 66-81 % against RASAero II (the `drag work` column of `gap.md`).

**Each term against measured data.** `flight_comparison gap-data` (`<workdir>/gap-data.md`, unchanged) runs both programs on three training geometries with measured drag:

{gd('Hart, NACA RM L52E06')}

{gd('Arcas half-scale tunnel models')}

{gd('HMC Madcow Adventurer')}

| what the other program has more of | apogee it carries | which side the measurements favour |
|---|---|---|
| OpenRocket: base drag `0.12 + 0.13 M²` | {sg(GS[2])} % | **Bowshock**: free-flight base pressures of finned bodies (Hart, Peck: OpenRocket's law is 33-82 % above them at Mach 0.7-0.9, Bowshock within 10 %; `docs/research/base-drag.md` §3); the weighed Adventurer; Prometheus's coast at its sourced mass (measured over OpenRocket's 0.54-0.82; −8.8 % of apogee from the logged state, below); the level Mach shape of Hyperion and Prometheus; RASAero II's own base term is lower than Bowshock's |
| OpenRocket: the fins' leading edge as a cylinder of the fin's whole thickness | {sg(GS[4])} % | **Bowshock** for airfoil fins: two tunnel reports (Graham, ARC R&M 3465; Wilby, ARC CP 921) measure a rise 3-10 times smaller even on the nose circle below Mach 1, and a third (Heitmeyer, NACA RM A54A04, in the registry) a sixth to a twentieth of the full-thickness cylinder at Mach 1.3-1.9 (`docs/aero-changelog.md` entry 21). Not measured for a plate with rounded edges, where the two programs differ only in the Mach number they take |
| OpenRocket: *less* fin friction (one coefficient at the rocket's length) | {sg(GS[5])} % | **undecided**: Hart's fin increment is 14-28 % below Bowshock's, the Arcas increments are above it |
| RASAero II: square and rounded fins charged by the frontal area of their edges (five flights) | +2.6 to +5.5 % | **Bowshock** against its `Square` (65-130 % above Hart's free-flight fin increment, Bowshock 14-28 % above it); the weighed Adventurer (rounded fins) reads 5-16 % below RASAero II at 30.5 µm |
| RASAero II: airfoil and wedge fins at about twice flat-plate friction (Hyperion, Prometheus) | +7.3, +7.5 % | **undecided**: the Arcas tunnel increments are nearer RASAero II (+36 to −5 % below Mach 0.9; Bowshock −26 to −53 %), Prometheus's coast at its sourced mass is nearer Bowshock (measured over RASAero II's 0.80-0.92, over Bowshock's 1.04-1.15) |
| RASAero II: a launch lug at 5.7 times its frontal disc (three flights) | +2.7 to +6.0 % | **none measured**: a blunt cylinder in axial flow is 0.8-1.0 on its frontal area (Hoerner), a third of it; Bowshock charges 0.34. The real rail guides are probably between the two programs [INFERENCE] |
| RASAero II: *less* base drag (0.055-0.09 on the base area) | {sg(GS[12])} % | **Bowshock**: RASAero II is 26-51 % below the free-flight base pressures |

**The coast against the logs.** Measured coast deceleration by drag over each model's at the same speed and density (`gap.md`; bins of 0.1 of Mach; Prometheus: RASAero II and Bowshock at 30.5 and 20 µm fly the sourced mass, OpenRocket and "file finishes" the `.ork`'s):

{gcoast}
Each program's coast flown from the **logged** state half a second after burnout, so that the boost is out of it (`coast-logs/coast_from_state.md`, written by `coast_from_state.py`, unchanged):

{demote(cfs)}

* **Prometheus is the one `.ork` flight with a sourced mass, and its log sides with Bowshock**: the measured coast drag is 1.04-1.08 of the headline model's above Mach 0.4 (1.15 in the lowest bin), 0.80-0.92 of RASAero II's and 0.54-0.82 of OpenRocket's; from the logged state at that mass Bowshock's drag reaches the logged apogee within +0.1 %, RASAero II's ends −6.0 % low (−2.8 % at 10.2 µm) and OpenRocket's −8.8 %.
* **The weighed Adventurer** (training) agrees with Bowshock in level and Mach shape (0.98-1.03) and reads 5-16 % below RASAero II at the finish used for the seven flights (0.84-0.95; 0.94-1.07 at 10.2 µm).
* **Hyperion cannot rank the programs on level**: the coast measures `CdA/m`, its mass is unknown and it carries air brakes whose state was not logged. Bowshock's coast fits at the file's mass (+2.1 %), RASAero II's if the rocket flew 17 % heavy (−0.1 %). Whatever it weighed, from the file's mass to 21 % more, Bowshock's coast from the logged state ends +2.1 to +6.4 % high, of a scored error of +21.4 %. Its level Mach shape is against OpenRocket's rise (ratio 0.86 falling to 0.72).
* **Itzamna** decides nothing: its file says 150-500 µm and its log is a GPS speed at 23-75° of tilt. The UND logs are noise.
* **Why the other two programs are nearer these apogees: a cancellation** [INFERENCE from the two logs with unadjusted inertial data]. Half a second after burnout the headline model is 19.5 % (Hyperion) and 6.5 % (Prometheus) faster than the log, and the three programs leave burnout at nearly the same speed (Hyperion: measured {O2["hyperion-ii"][8]} ft/s; OpenRocket {O2["hyperion-ii"][10]}, RASAero II {O2["hyperion-ii"][11]}, Bowshock {O2["hyperion-ii"][9]}; Bowshock against RASAero II {rng(dpk,' … ')} % over the seven). The two programs with more coast drag then lose more of that shared excess and land nearer the measured apogee. On the evidence above their extra drag is not there, so the agreement is two errors that offset, and the open question on these flights is the boost (mass or delivered impulse, §3.4), not a drag term.
* **Undecided, with the measurement that would settle each**: the friction-like level of thin sharp or airfoil fins on a body (fins-on less fins-off axial force of a second small-fin configuration on a cylinder, chord Reynolds number 1e6-3e6, Mach 0.3-0.9); rail guides and lugs, 0.5-6 % of apogee between the programs (a rail button and a lug on a plate in a turbulent boundary layer, or two coasts of one weighed rocket with buttons and with fly-away guides); the leading edge of a plate with semicircular edges at Mach 0.5-1 (its section drag at `t/c` 2-5 %); the real section of the WERT fins (a drawing with the nose radius); Hyperion's and the UND rockets' level (the weighed launch mass, Hyperion's air-brake log).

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

* **Against the measurements RASAero II and Bowshock are level on mean error** (20 flights: 5.7 % / +2.3 % and 5.7 % / +0.8 %), OpenRocket last (9.3 % / −0.2 %).
* **Below Mach 1.2 (13 flights, all with a recorded launch weight) Bowshock and RASAero II are about level on mean error** (5.1 % and 5.4 %); OpenRocket is 7.6 % and 4.0 % *low* on average. RASAero II's published apogees are geometric; put on the altimeter's datum with Bowshock's own conversion factor per flight it is 5.7 % / −5.5 % [INFERENCE: the conversion is Bowshock's, not RASAero II's]. So where the launch weight is known OpenRocket and RASAero II both read 4-5.5 % low and Bowshock is unbiased (5.1 % / +0.5 % here; `docs/research/base-drag.md` §6.5 has 5.1 % / +0.2 % with the datum computed there). On those flights OpenRocket and RASAero II are close to each other (mean difference 5.2 %, OpenRocket +1.6 % above), and Bowshock is above both (mean +6.1 % above RASAero II).
* **Supersonic is where the programs part**: on six supersonic flights without Kinsel Bowshock (6.5 % / +0.3 %) is level with RASAero II (6.7 % / +5.3 %) and nearer than OpenRocket (8.0 % / −0.7 %); with Kinsel OpenRocket is 13.0 % because it reads +42.8 % on that flight (peak Mach 2.35 against Bowshock's 2.15), Bowshock 6.7 % / +1.4 % (Kinsel +8.2 %: +8.0 % since changelog 27's swept-fin wave-drag relief, +1.9 % before it) and RASAero II 6.3 % / +4.0 %. Qu8k: OpenRocket −24.0 %, RASAero II −4.3 %, Bowshock −7.2 %.
* Excluding Proteus 6, against RASAero II OpenRocket is **+2.0 % / 8.3 %** and Bowshock **+3.2 % / 7.6 %**.

{demote(ras1)}
(This is `flight_comparison rasaero`, Bowshock against RASAero II without OpenRocket; the CSV above has the OpenRocket column.)

{demote(ras2)}
{demote(ras3)}
Where a peak speed is stored for RASAero II (12 of the flights above), the factor on every Bowshock drag term that reproduces its apogee reproduces its peak speed to −2.5 … +1.8 % (`BS peak at k apogee` against `RASAero II peak`), but the whole-Cd factor that gives RASAero II's *peak speed* (`k peak`) differs from `k all` by −0.30 … +0.19 (Raven 1.05 against 1.35; the two FMJ flights 1.11 and 1.07 against 0.92): the peak speed is insensitive to the factor, so this is **not** evidence that RASAero II's drag is a uniform multiple of Bowshock's.

## 5. Caveats

* The seven `.ork` flights are bracket checks (`low` or `medium` confidence; none records the flown mass: Hyperion's payload ballast is "subject to change", Prometheus' `.ork` is "not as flown", the UND revisions are unrecorded).
* OpenRocket 23.09's results come from the harness (`tools/openrocket-harness`): the seven-flight side is `<workdir>/ref`, re-run unless `SKIP_OPENROCKET=1`. Its stored simulations fly gusts and move by up to 0.2 % from run to run on these files (about 1 % on staged rockets, `docs/openrocket-comparison.md`).
* RASAero II's drag by term (§3.5) is differences of its sea-level Aero Plots tables, and its rules are inferred from those outputs; the limits of the measured comparisons are in `docs/research/ork-gap.md` §7.
* RASAero II was not re-run for the 21-flight tables of §4: those numbers are its stored outputs (apogees and speeds of its example files and its comparison page). The seven `.ork` flights of §2.2 were flown in RASAero II 1.0.2.0 in a Windows VM.
* Three RASAero II fixtures were not flown: `ezi-65-j450st` (no motor J450) and `rabia` (no motor L1080) are missing from the local `rasp.eng`; `hmc-e190-h148r` is not a RASAero II fixture and its launch mass is unknown (17-22 % above the stated one by the accelerometer integral, `docs/aero-changelog.md` entry 19). `docs/validation.md` still lists the third with the RASP reason.
* Six of the 21 flights are "local": their motor curves exist only in RASAero II's own `rasp.eng` (not redistributable); they reproduce only with `BOWSHOCK_RASP_ENG`. (`docs/validation.md` and `run.sh` speak of "Mach 1.8-3.3" for them; Qu8k reaches Mach 3.6.)

## 6. What would complete this page

* The weighed launch mass of Hyperion and of the UND flights, and Hyperion's air-brake log, which would decide mass against drag (§2.1).
* The measurements of the last bullet of §3.5 (thin-fin friction, rail guides, the leading edge of a rounded plate, the WERT fin section).

## 7. How to regenerate this document

```sh
# Bowshock, OpenRocket (harness, headless), the RASAero II fixtures, the RASAero II runs of the seven .ork flights; WRITE_DOCS=1 also rewrites this page
WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the same, reusing the OpenRocket output in <workdir>/ref
SKIP_OPENROCKET=1 WRITE_DOCS=1 BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/run.sh <workdir>
# the 21 RASAero II fixtures flown in OpenRocket through the .ork exporter -> tools/flight-comparison/openrocket-on-rasaero.csv (needs the OpenRocket jar and java)
BOWSHOCK_RASP_ENG="$HOME/Documents/RASAero II/rasp.eng" tools/flight-comparison/openrocket-on-rasaero.sh
# the coasts from the logged state of §3.5 -> coast-logs/coast_from_state.md (the raw logs: coast-logs/fetch-logs.sh <dir>)
(cd tools/flight-comparison/coast-logs && LFL_LOGS=<dir> LFL_REF=<workdir>/ref GAP_DUMP=<workdir>/dump python3 coast_from_state.py > coast_from_state.md)
```

`run.sh` writes `table.md` (§2), `implied.md` (§2.1), `decompose.md` (§3), `rasaero.md` (§4), `rasaero-ork.md` (§2.2; `flight_comparison rasaero-ork tools/flight-comparison/rasaero-on-ork.csv <workdir>/ref`, the CSV being RASAero II's own, from the VM run), and `gap.md` and `gap-data.md` (§3.5; RASAero II's terms from `tools/flight-comparison/rasaero-aero.csv`, its Aero Plots tables exported in the VM: `tools/compare-rasaero/vm/README.md`), and `tools/flight-comparison/make_flight_comparison.py <workdir>` assembles this page from them. Every table is copied from those files, the CSV or `coast-logs/`; the mean and range lines under the tables, the three-way tables of §2 and §4, the grouped statistics of §4, the mean table of §3.5 and the means and ranges quoted beside the tables of §2 and §3 are computed by the script. The other sentences quote numbers typed into the script: after a regeneration that moves them, read the prose beside each table (`git diff docs/flight-comparison.md` shows what moved).
'''
open(R+'docs/flight-comparison.md','w').write(doc)
print(len(doc))
