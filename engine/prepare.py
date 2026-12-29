"""Verify upstream inputs before extraction. No network unless --fetch is given."""
from pathlib import Path
import hashlib, sys, os, re, zipfile, shutil, urllib.request
os.chdir(Path(__file__).parent)
pins = dict(re.findall(r"^checked\('([^']+)','([0-9a-f]{64})'\)", Path("build.py").read_text(encoding="utf-8-sig"), re.M))
urls = {
    'win.zip': ('win','https://github.com/obsproject/obs-studio/releases/download/33.0.3/OBS-Studio-33.0.3-Windows-x64.zip'),
    'deps.zip': ('deps','https://github.com/obsproject/obs-deps/releases/download/2026-10-23/windows-deps-2026-10-23-x64.zip'),
    'obs-studio-33.0.3.zip': ('src','https://codeload.github.com/obsproject/obs-studio/zip/refs/tags/33.0.3'),
    'jansson.zip': ('src','https://codeload.github.com/akheron/jansson/zip/refs/tags/v2.14.1')
}
if pins.keys()!=urls.keys(): raise ValueError("Check upstream pins")
if any(Path(d).exists() for d,_ in urls.values()): raise RuntimeError("Use a fresh engine directory")
for name,(directory,url) in urls.items():
    p=Path(name)
    if '--fetch' in sys.argv and not p.exists():
        tmp=p.with_suffix('.download')
        with urllib.request.urlopen(url,timeout=120) as resp, tmp.open('wb') as file:
            shutil.copyfileobj(resp,file)
        if hashlib.sha256(tmp.read_bytes()).hexdigest()!=pins[name]: raise ValueError(name)
        tmp.rename(p)
    if hashlib.sha256(p.read_bytes()).hexdigest()!=pins[name]: raise ValueError(name)
for name,(directory,url) in urls.items():
    with zipfile.ZipFile(name) as archive:
        archive.extractall(directory)
    print("verified and extracted",name)
