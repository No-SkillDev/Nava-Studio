"""Recalculate the benchmark tables from the supplied machine-readable data."""
import csv
from pathlib import Path
from statistics import mean
from math import isclose

root = Path(__file__).resolve().parent
def read(name):
    with (root / f'{name}.csv').open(encoding='utf-8-sig', newline='') as h:
        return list(csv.DictReader(h))
def check(value, context):
    if not value:
        raise ValueError(context)

def summarize():
    clocks, packets = read('clocks'), read('packets')
    tags = set()
    for suffix,fps in [('',60),('-30',30),('-pre30',30),('-pre60',60)]:
        print(f'{fps} fps')
        rows, samples = read('runs'+suffix),read('samples'+suffix)
        apps = ('Nava','OBS') if suffix in ('-30','') else ('Nava','RC1','OBS')
        check(len(rows)==3*len(apps) and len(samples)==45*len(apps),'Missing trials')
        metrics = ['CPU','Render','Encode','RAM','VideoMHz','BoardWatts']
        for run in rows:
            t=run['Trial']
            check(t not in tags,t)
            tags.add(t)
            raw=[s for s in samples if s['Trial']==t and s['App']==run['App']]
            check([int(s['Sample']) for s in raw]==list(range(1,16)),t)
            check(float(raw[-1]['Seconds'])>=14.9,t)
            clock=[s for s in clocks if s['Trial']==t]
            check(len(clock)>=15,t)
            for k in metrics:
                expected=mean(float(s[k]) for s in (clock if k in metrics[-2:] else raw))
                check(isclose(float(run[k]),expected,abs_tol=1e-6),(t,k))
            video,=[r for r in packets if r['Trial']==t]
            check(int(video['FPS'])==fps and int(video['EqualPackets'])>=18*fps,t)
            check(int(video['EqualPackets'])<=min(int(video['MKV']),int(video['FLV'])),t)
            if int(run['FrameWarnings']) or int(video['MKVIrregularPts']) or int(video['FLVIrregularPts']):
                print(t,'frame warning or irregular timestamp. See the report.')
        print('App', *metrics)
        for app in apps:
            group=[r for r in rows if r['App']==app]
            check(len(group)==3,app)
            print(app,*[f'{mean(float(r[k]) for r in group):.4f}' for k in metrics])
    check(len(tags)==len(packets)==30,'Missing packet check')
if __name__=='__main__':
    summarize()
