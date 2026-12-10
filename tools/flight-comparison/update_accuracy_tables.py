#!/usr/bin/env python3
"""Rewrites the generated tables of docs/accuracy.md, the blocks between `<!-- table:ID -->` and `<!-- /table -->`:

    python3 tools/flight-comparison/update_accuracy_tables.py            # rewrite
    python3 tools/flight-comparison/update_accuracy_tables.py --check    # exit 1 if a table is out of date

Sources: docs/validation.md (the scorecard page: `cargo run --release -p bowshock-sim --example scorecard`) for the tables of sections 2 and 3, and
tools/flight-comparison/openrocket-on-rasaero.csv (`openrocket-on-rasaero.sh`) for the table of section 4. The prose of docs/accuracy.md quotes numbers
from these tables and from docs/flight-comparison.md and is not rewritten: read it after a regeneration.
"""
import csv,re,statistics as st,sys,pathlib
from decimal import Decimal,ROUND_HALF_UP
R=pathlib.Path(__file__).resolve().parents[2]
V=(R/'docs/validation.md').read_text()
neg=lambda s:s.replace('-','−')
def cells(l): return [c.strip().replace('*','') for c in re.split(r'(?<!\\)\|',l.strip().strip('|'))]

def bands():
    sec=V.split('### holdout')[1].split('## Results by configuration')[0]
    hold,train=sec.split('### training')
    def rows(t):
        d={}
        for l in t.splitlines():
            if l.startswith('| ') and 'quantity' not in l and '---' not in l:
                c=cells(l); d[(c[0],c[1].split(' ')[0] if not c[1].startswith('all') else 'all')]=c
        return d
    H,T=rows(hold),rows(train)
    out=['| quantity | band (Mach) | holdout n | holdout mean % | holdout bias | training n | training mean % | training bias |','|---|---|---|---|---|---|---|---|']
    bm=[('subsonic','< 0.8'),('transonic','0.8-1.2'),('supersonic','1.2-2.5'),('high','2.5-5')]
    for key,label,sub in [('CNa','CNα (/rad)',None),('Xcp_cal','Xcp (cal from nose)',None),('CD0','CD0 (total drag, with base)',None),('CA_nobase','CA (axial force without base)',None)]:
        first=True
        for b,bl in bm+[('all','**all**')]:
            k=(next((q for (q,bb) in list(H)+list(T) if q.startswith(key) and bb==b),None),b)
            h=H.get(k); t=T.get(k)
            if not h and not t: continue
            g=lambda x,i:x[i] if x else '-'
            al=b=='all'
            mean=g(h,6); n=g(h,2)
            if al:
                extra=f" ({Decimal(g(h,3)).quantize(Decimal('0.01'),ROUND_HALF_UP)} cal mean)" if key=='Xcp_cal' else ''
                n=f'**{n}**'; mean=f'**{mean}**{extra}'
            out.append(f"| {label+' ' if first else ''}| {bl} | {n} | {mean} | {neg(g(h,5))} | {g(t,2)} | {g(t,6)} | {neg(g(t,5))} |"); first=False
    nh=[l for l in hold.splitlines() if 'CD_nose' in l and '| all |' in l][0]; nt=[l for l in train.splitlines() if 'CD_nose' in l and '| all |' in l][0]
    h,t=cells(nh),cells(nt)
    out.append(f"| nose pressure drag | all bands | {h[2]} | {h[6]} | {neg(h[5])} | {t[2]} | {t[6]} | {neg(t[5])} |")
    return out

def flights():
    sec=V.split('## Flight validation')[1].split('Apogee error by split')[0]
    rows=[]
    for l in sec.splitlines():
        if l.startswith('| ') and '---' not in l and 'rocket |' not in l:
            c=cells(l); rows.append((c[0],c[1],float(c[7].replace('%','').replace('+','')),c[14]))
    return rows
def block(name,header):
    i=V.index(name); t=V[i:].split('\n\n')[1]
    return [cells(l) for l in t.splitlines() if l.startswith('| ') and '---' not in l and not l.startswith('| split')]
def apogee_bands():
    out=['| split | peak-Mach band | n | mean \\|error\\| | bias | worst |','|---|---|---|---|---|---|']
    prev=None
    for c in block('Apogee error by split and peak-Mach band',None):
        sp,band=c[0],c[1]
        if band.startswith('all, at the design'): continue
        lab={'subsonic':'subsonic','transonic':'transonic','supersonic':'supersonic','high':'high (> 2.5)' if sp=='holdout' else 'high','all':'**all**'}[band]
        n,mean,bias,worst=c[2],c[3],c[4],c[5]
        if band=='all': n,mean,bias=f'**{n}**',f'**{mean}**',f'**{bias}**'
        out.append(f"| {sp+' ' if sp!=prev else ''}| {lab} | {n} | {mean} | {neg(bias)} | {worst} |"); prev=sp
    return out
def apogee_mass():
    rows=flights()
    dw=[r for r in rows if r[3]=='dry weighed' and ('E190' in r[0] or 'Adventurer' in r[0])]
    sub=lambda k:st.mean(r[2] for r in dw if k in r[0])
    nE=sum('E190' in r[0] for r in dw); nA=sum('Adventurer' in r[0] for r in dw)
    out=['| split | mass | n | mean \\|error\\| | bias | worst |','|---|---|---|---|---|---|']
    names={'launch weight':'launch weight recorded for the flight','design file':'design file','dry weighed':f'**dry weighed** (the {len(dw)} Harvey Mudd course flights: {nE} E190 at {sub("E190"):+.1f} %, {nA} Adventurer at {sub("Adventurer"):+.1f} %)'}
    for c in block('Apogee error by where the flown mass comes from',None):
        sp,mass=c[0],c[1]
        if mass=='all': continue
        label=names[mass]
        if mass=='design file': label+=' (`.ork` flights)' if sp=='holdout' else ' (Wildhorn)'
        if mass=='dry weighed' and sp=='holdout': label='dry weighed (Goblin 10)'
        if mass=='launch weight' and sp=='training': label='launch weight recorded'
        out.append(f"| {sp} | {label} | {c[2]} | {c[3]} | {neg(c[4])} | {c[5]} |")
    return [l.replace('−','−') for l in out]
def coverage():
    t=V.split('**Apogee intervals against the measured flights**')[1].split('\n\n',1)[1].split('\n\n')[0]
    n_hold=re.search(r'\(n (\d+)\)',cells(next(l for l in t.splitlines() if l.startswith('| ') and '---' not in l and not l.startswith('| dispersion')))[5]).group(1)
    out=[f'| dispersion | inside 68 % | inside 90 % | holdout (68 / 90 %, n {n_hold}) |','|---|---|---|---|']
    names={'thrust + mass':'thrust 3 % + dry mass 2 %','+ scalar drag 5 %':'+ scalar drag 5 %','+ aero model form':'+ aero model form','+ aero model form, delivered impulse -2.7 %':'+ aero model form, thrust centred 2.7 % below the certified impulse (the app)'}
    for l in t.splitlines():
        if l.startswith('| ') and '---' not in l and not l.startswith('| dispersion'):
            c=cells(l); hold=c[5].split(' (')[0]
            lab=names[c[0]]; a,b=c[2],c[3]
            if c[0]=='+ aero model form': a,b=f'**{a}**',f'**{b}**'
            out.append(f"| {lab} | {a} | {b} | {hold} |")
    return out
def orr():
    C=list(csv.DictReader(open(R/'tools/flight-comparison/openrocket-on-rasaero.csv')))
    f=lambda r,k:float(r[k])
    ex=[r for r in C if r['openrocket_tumbled']!='true']
    ms=lambda rs,k:(lambda v:f"{st.mean(abs(x) for x in v):.1f} / {st.mean(v):+.1f}".replace('-','−'))([f(r,k) for r in rs])
    sup=[r for r in ex if f(r,'peak_mach_bowshock')>=1.2]
    sets=[('20 flights vs measured',ex),('13 flights, peak Mach < 1.2',[r for r in ex if f(r,'peak_mach_bowshock')<1.2]),('7 flights, peak Mach ≥ 1.2',sup),('6 of those, without Kinsel A-601',[r for r in sup if r['id']!='kinsel-a601'])]
    out=['| set | RASAero II | OpenRocket | Bowshock | OpenRocket vs RASAero II | Bowshock vs RASAero II |','|---|---|---|---|---|---|']
    for n,rs in sets:
        out.append(f"| {n} | {ms(rs,'rasaero_vs_measured_pct')} | {ms(rs,'openrocket_vs_measured_pct')} | {ms(rs,'bowshock_vs_measured_pct')} | {ms(rs,'openrocket_vs_rasaero_pct')} | {ms(rs,'bowshock_vs_rasaero_pct')} |")
    return out
TABLES={'bands':bands,'apogee-bands':apogee_bands,'apogee-mass':apogee_mass,'coverage':coverage,'orr':orr}
p=R/'docs/accuracy.md'; s=p.read_text(); new=s
for k,fn in TABLES.items():
    pat=re.compile(r'(<!-- table:'+k+r' -->\n)(.*?)(\n<!-- /table -->)',re.S)
    assert pat.search(new),f'marker table:{k} missing in docs/accuracy.md'
    new=pat.sub(lambda m:m.group(1)+'\n'.join(fn())+m.group(3),new)
if '--check' in sys.argv:
    if new!=s: print('docs/accuracy.md: a generated table is out of date; run tools/flight-comparison/update_accuracy_tables.py'); sys.exit(1)
    print('docs/accuracy.md tables are current')
else:
    p.write_text(new); print('updated' if new!=s else 'unchanged')
