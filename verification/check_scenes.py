"""Offline framing and cache invalidation check for synthetic Nava diagnostics."""
import argparse
import itertools
from pathlib import Path
import subprocess

SIZE = 96 * 54 * 3

def decode(ff, file, still=False):
    selectors = ['-frames:v', '1'] if still else ['-t','70']
    filters = ('' if still else 'fps=2,') + 'scale=96:54:flags=area'
    data = subprocess.check_output([
        ff, '-protocol_whitelist','file','-v','error','-xerror','-i',
        Path(file).resolve(strict=True), *selectors, '-an','-vf',filters,
        '-pix_fmt','rgb24','-f','rawvideo','-'
    ])
    if not data or len(data)%SIZE:
        raise ValueError('Missing or incomplete frames')
    return [data[i:i+SIZE] for i in range(0,len(data),SIZE)]

def verify(ff, clip, references, transitions):
    frames=decode(ff, clip)
    if len(frames)<7:
        raise ValueError('Clip too short')
    # Ignore the bottom strip occupied by the localized break caption.
    n=SIZE*3//4
    labels=[]
    for frame in frames:
        errors=[sum(abs(a-b) for a,b in zip(frame[:n],ref[:n]))/n for ref in references]
        if min(errors)>10:
            raise ValueError(f'Unexpected composition at sample {len(labels)}, RGB errors {errors}')
        labels.append(errors.index(min(errors)))
    runs=[(key,len(list(group))) for key,group in itertools.groupby(labels)]
    changes=len(runs)-1
    print(Path(clip).suffix,len(frames),'samples,',changes,'scene changes')
    if runs[0][0]!=0 or changes!=transitions:
        raise ValueError(f'Expected the initial artwork and {transitions} switches, got {runs}')
    if any(n<2 for _,n in runs[1:-1]):
        raise ValueError('Unexpected one-sample switch')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ffmpeg',type=Path)
    parser.add_argument('files',nargs='+')
    parser.add_argument('--reference',type=Path)
    parser.add_argument('--switches',type=int,default=0)
    args=parser.parse_args()
    base=Path(__file__).resolve().parents[1]/'assets'
    images=[args.reference] if args.reference else [base/'Coast.bmp',base/'Aurora.bmp']
    ff=args.ffmpeg.resolve(strict=True)
    refs=[decode(ff,f,True)[0] for f in images]
    for path in args.files:
        verify(ff,path,refs,args.switches)
