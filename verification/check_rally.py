"""Offline regression check for recorded Nava Rally clips only."""
from pathlib import Path
import sys,subprocess as sp
ff=Path(sys.argv[1]).resolve(strict=True)
if not __debug__ or len(sys.argv)<4: raise SystemExit("Pass FFmpeg, local recording and loopback FLV without -O")
def video(f):
    cmd=[ff,'-protocol_whitelist','file','-v','error','-xerror','-ss','4','-i',f,'-t','18','-vf','fps=10,scale=160:90','-pix_fmt','gray','-f','rawvideo','-']
    out=sp.check_output(cmd)
    n=160*90
    frames=[out[i:i+n] for i in range(0,len(out),n)]
    assert len(frames)==180,(f,len(frames))
    assert min(sum(v>4 for v in x) for x in frames)>n*.90, f
    motion=[sum(abs(a-b)>12 for a,b in zip(u,v))>=3 for u,v in zip(frames,frames[1:])]
    assert all(any(motion[i:i+5]) for i in range(len(motion)-4)), f
    return sum(motion)

for name in sys.argv[2:]:
    path=Path(name).resolve(strict=True)
    print(path.name, video(path), "moving intervals out of 179")
