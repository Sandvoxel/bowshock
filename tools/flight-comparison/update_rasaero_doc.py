#!/usr/bin/env python3
"""Rewrites the tables of docs/rasaero-comparison.md (results, static, three-way, variants) and docs/rasaero-comparison-tables.md from the output of
tools/compare-rasaero/run.sh:

    python3 tools/flight-comparison/update_rasaero_doc.py <workdir>/comparison.md

(`WRITE_DOCS=1 tools/compare-rasaero/run.sh <workdir>` calls it). The prose of the page quotes numbers from these tables and is not rewritten: read it after a run.
"""
import re,sys,pathlib
R=str(pathlib.Path(__file__).resolve().parents[2])+'/'
new=open(sys.argv[1] if len(sys.argv)>1 else sys.exit(__doc__)).read()
LAB={'A simple model rocket':'simple_model_rocket','simple rocket, conical nose':'simple_conical_nose','Dual parachute deployment':'dual_parachute','Two-stage rocket':'two_stage','**Spaceport final** (user)':'spaceport_final','**Spaceport subscale Rev 4** (user)':'spaceport_subscale_rev4'}
blocks={b.split('\n')[0].strip():b for b in re.split(r'(?m)^# ',new)[1:] if not b.startswith('#')}
def cells(l): return [c.strip() for c in re.split(r'(?<!\\)\|',l.strip().strip('|'))]
summ={}
for l in new.split('## Summary')[1].split('## Three-way')[0].splitlines():
    if l.startswith('| ') and not l.startswith('| rocket') and '---' not in l:
        c=cells(l); summ[c[0]]=c
stat={}
for k,b in blocks.items():
    s=b.split('Static aerodynamics')[1]
    s=s.split('\n\n',1)[1]
    for l in s.splitlines():
        if re.match(r'\| [\d.]+ \|',l): c=cells(l); stat[(k,c[0])]=c
        elif l.strip()=='' : break
three={}
for l in new.split('## Three-way')[1].splitlines():
    if re.match(r'\| \w',l) and not l.startswith('| rocket') and '---' not in l:
        c=cells(l)
        if re.match(r'[\d.]+$',c[1]): three[(c[0],c[1])]=l
doc=open(R+'docs/rasaero-comparison.md').read().split('\n')
out=[];ch=0
rev={v:k for k,v in LAB.items()}
for l in doc:
    nl=l
    c=cells(l) if l.startswith('| ') else []
    if c and c[0] in LAB and len(c)==8 and not re.match(r'[\d.]+$',c[1]):
        k=LAB[c[0]]; s=summ[k]
        m=re.search(r'Mach ≤ 0.8: ([^;]+); ≥ 1.2: ([^)]+)\)',s[4]); alloff=s[4].split(' (')[0]
        nl=f"| {c[0]} | {alloff} | {m.group(1)} | {m.group(2)} | {s[5]} | {s[3]} | {s[2]} | {s[1]} |"
    elif c and c[0] in LAB and len(c)==15 and re.match(r'[\d.]+$',c[1]):
        k=LAB[c[0]]; r=stat[(k,c[1])]
        nl='| '+c[0]+' | '+' | '.join(r[:14])+' |'
    elif c and c[0] in LAB and len(c)==8:
        k=LAB[c[0]]; key=(k,c[1])
        if key in three:
            tc=cells(three[key]); nl='| '+c[0]+' | '+' | '.join(tc[1:])+' |'
    if nl!=l: ch+=1
    out.append(nl)
open(R+'docs/rasaero-comparison.md','w').write('\n'.join(out)); print(ch)

# the "where the drag difference lives" variant tables of the simple and dual-parachute rockets (indented in the page)
p=R+'docs/rasaero-comparison.md'; L=open(p).read().split('\n')
def var(k):
    b=blocks[k].split('Where the drag difference lives')[1]; d={}
    for l in b.splitlines():
        if l.startswith('| ') and not l.startswith('| variant') and '---' not in l: d[cells(l)[0]]=l
    return d
V={'simple':var('simple_model_rocket'),'dual':var('dual_parachute')}; ctx=None
for i,l in enumerate(L):
    if l.startswith('   *Simple rocket*'): ctx='simple'
    if l.startswith('   *Dual parachute*'): ctx='dual'
    m=re.match(r'   \| (the rocket|halflug|nolugs|thinfins|bare|bare, smooth surface, laminar to turbulent) \|',l)
    if m and ctx: L[i]='   '+V[ctx][m.group(1)]
open(p,'w').write('\n'.join(L))
# the full tables page: its header is kept
tp=R+'docs/rasaero-comparison-tables.md'; old=open(tp).read()
open(tp,'w').write(old[:old.index('# dual_parachute')]+new[new.index('# dual_parachute'):])
