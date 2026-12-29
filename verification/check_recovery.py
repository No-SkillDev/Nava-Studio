"""Validate a controlled stuck-frame run of the supplied OpenGL test only.
Pass the FFmpeg path followed by the artificial-fault MKV and loopback FLV.
Never use a private recording. The Rally-specific thresholds assume a full
1920x1080 client. The fixture is not enabled in the distribution.
"""
from pathlib import Path
import subprocess as sp,statistics,sys,itertools
if len(sys.argv)!=4 or not __debug__:raise SystemExit("Pass FFmpeg, MKV, FLV without -O")
ff=Path(sys.argv[1]).resolve(strict=True)
for f in sys.argv[2:]:
    path=Path(f).resolve(strict=True)
    data=sp.check_output([ff,'-protocol_whitelist','file','-v','error','-i',path,'-vf','fps=10,scale=160:90','-pix_fmt','gray','-f','rawvideo','-'])
    n=160*90
    frames=[data[i:i+n] for i in range(0,len(data),n)]
    changes=[sum(abs(a-b)>12 for a,b in zip(u,v)) for u,v in zip(frames,frames[1:])]
    spans=[(k,len(list(g)))for k,g in itertools.groupby(changes,lambda x:x>=3)]
    print(path.suffix,len(frames),round(statistics.mean(frames[len(frames)//2]),2),spans[:12],sum(x>=3 for x in changes[-40:]))
    assert any(not k and 25<length<56 for k,length in spans)
    assert min(statistics.mean(x) for x in frames[10:-5])>10
    assert sum(x>=3 for x in changes[-40:])>=38
