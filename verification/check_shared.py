"""Verify aligned video payloads in two short, local Nava Rally test files.
Use FFmpeg's packet time base. MKV/FLV timestamps may start at different times.
"""
import argparse
from difflib import SequenceMatcher
from fractions import Fraction
from pathlib import Path
import subprocess

def packets(ffmpeg, path):
    text = subprocess.check_output([
        Path(ffmpeg).resolve(strict=True), '-protocol_whitelist', 'file', '-v', 'error',
        '-xerror', '-i', Path(path).resolve(strict=True), '-map', '0:v:0',
        '-c', 'copy', '-f', 'framehash', '-hash', 'sha256', '-'
    ], text=True)
    tb = Fraction(next(line.split(':', 1)[1].strip()
                       for line in text.splitlines() if line.startswith('#tb 0:')))
    result = []
    for line in text.splitlines():
        if line.startswith('#') or not line.strip():
            continue
        row = line.split(',')
        result.append((float(int(row[2]) * tb * 1000), row[5].strip()))
    return result

def compare(rec, live, fps, seconds):
    a, b, count = SequenceMatcher(
        None, [x[1] for x in rec], [x[1] for x in live], autojunk=False
    ).find_longest_match()
    if count < fps * seconds:
        raise ValueError(f'Only {count} consecutive equal packets')
    def irregular(rows):
        pts = sorted(x[0] for x in rows)
        return sum(abs(y-x-1000/fps) > 1.1 for x, y in zip(pts, pts[1:]))
    return count, irregular(rec[a:a+count]), irregular(live[b:b+count])

if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('ffmpeg')
    parser.add_argument('recording')
    parser.add_argument('live')
    parser.add_argument('fps', type=int, choices=[30,60])
    args = parser.parse_args()
    a, b = [packets(args.ffmpeg, p) for p in (args.recording, args.live)]
    count, record_gaps, live_gaps = compare(a,b,args.fps,18)
    print(f'{count} matching consecutive packets, {record_gaps} MKV and {live_gaps} FLV irregular PTS intervals')
