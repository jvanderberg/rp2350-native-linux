#!/usr/bin/env python3
# tables.py [--write]: regenerate docs/rsc-coverage.md sections 2.1 and 2.2's
# tables from results.tsv and the results-HEAD.tsv history files (HIST, in
# order; add the previous head there before a run overwrites results.tsv).
# Run from the repository root. Without --write it prints the tables.
import sys, re
D='rsc/tests/coverage/'
HIST=['c281289','61fafed','ddfacfec','b52272e4','72919300','d4cd7ebe','630d2355','0e5b5990','e013d460','d43a3e19','ec4ef0c3','0808d081','49dc1592','e8a375d7','f22f947e','06a96406','5273d62f','09073f40','e2644aa0']
H379=HIST[HIST.index('630d2355'):]
def load(f):
    rows=[l.split('\t') for l in open(D+f).read().splitlines()[1:]]
    return {r[0]:(int(r[1]),r[2]) for r in rows}
cur=load('results.tsv'); hist={h:load('results-%s.tsv'%h) for h in HIST}
old=set(hist['d4cd7ebe'])
# the 379 set (630d2355's); later probes (threads/, 72b1ba66) count only in
# the all-probes columns
s379=set(hist['630d2355'])
assert len(old)==358 and len(s379)==379 and s379<=set(cur)
P='docs/rsc-coverage.md'; s=open(P).read()
areas=[m.group(1) for m in re.finditer(r'^\| ([a-z]+) \| \d+ \|', s.split('### 2.1')[1].split('### 2.2')[0], re.M)]
areas=[a for a in areas if a!='total']
areas+=sorted({k.split('/')[0] for k in cur}-set(areas))
def area(p): return p.split('/')[0]
def pct(w,n): return '%d (%d%%)'%(w,int(100*w/n+0.5))
CL=['wrong','reject-c','reject-l','design']
def works(res,keys): return sum(1 for k in keys if res[k][1]=='works')
# 2.1
hdr='| Area | Probes (358) | '+' | '.join('works '+h for h in HIST)+' | works (358) | Probes (all) | works | wrong | rejects (compiler) | rejects (std) | by design |'
lines=[hdr,'|'+'---|'*(len(HIST)+9)]
def arow(name,o,a,bold=False):
    cells=[name,len(o)]+[works(hist[h],o) for h in HIST]+[works(cur,o),len(a),works(cur,a)]+[sum(1 for k in a if cur[k][1]==c) for c in CL]
    f=(lambda x:'**%s**'%x) if bold else str
    return '| '+' | '.join(f(x) for x in cells)+' |'
for ar in areas:
    lines.append(arow(ar,[k for k in old if area(k)==ar],[k for k in cur if area(k)==ar]))
lines.append(arow('total',list(old),list(cur),True))
t21='\n'.join(lines)
# 2.2 old 358
def rrows(heads,keys,res_hist):
    out=[]
    for r in ['1','2','3','4','all']:
        ks=[k for k in keys if r=='all' or str(cur[k][0])==r]
        cells=[r,len(ks)]+[pct(works(res_hist[h],ks),len(ks)) for h in heads]+[pct(works(cur,ks),len(ks))]+[sum(1 for k in ks if cur[k][1]==c) for c in CL]
        f=(lambda x:'**%s**'%x) if r=='all' else str
        out.append('| '+' | '.join(f(x) for x in cells)+' |')
    return out
h1='| Rank | Probes | '+' | '.join('works '+h for h in HIST)+' | works | wrong | rejects (compiler) | rejects (std) | by design |'
t22a='\n'.join([h1,'|'+'---|'*(len(HIST)+7)]+rrows(HIST,list(old),hist))
h2='| Rank | Probes | '+' | '.join('works '+h for h in H379)+' | works | wrong | rejects (compiler) | rejects (std) | by design |'
t22b='\n'.join([h2,'|'+'---|'*(len(H379)+7)]+rrows(H379,list(s379),hist))
h3='| Rank | Probes (all) | works | wrong | rejects (compiler) | rejects (std) | by design |'
t22c='\n'.join([h3,'|'+'---|'*7]+rrows([],list(cur),hist))
def repl_table(s, start, new):
    i=s.index(start); j=s.index('\n\n',i)
    return s[:i]+new+s[j:]
s=repl_table(s,'| Area | Probes (358) |',t21)
s=repl_table(s,'| Rank | Probes | works c281289',t22a)
s=repl_table(s,'| Rank | Probes | works 630d2355',t22b)
s=repl_table(s,'| Rank | Probes (all) |',t22c)
if '--write' in sys.argv: open(P,'w').write(s)
else: print(t21); print(); print(t22a); print(); print(t22b); print(); print(t22c)
