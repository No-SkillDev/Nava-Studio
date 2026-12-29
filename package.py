"""Build the portable Windows release, sources, optional installer and checksums."""
from pathlib import Path
import zipfile, hashlib, subprocess, os, tomllib

root=Path(__file__).resolve().parent
name="Nava-0.7"
dist=root.parent
engine=root/"engine"
inputs=Path(os.environ.get("NAVA_INPUTS",engine))
upstream=Path(os.environ.get("NAVA_UPSTREAM",root/"upstream"))
def sha(p):
    return hashlib.sha256(p.read_bytes()).hexdigest()

def members(folder):
    return sorted(p for p in (root/folder).rglob("*") if p.is_file()
                  and "__pycache__" not in p.parts and "target" not in p.parts)
def files(names):
    return [root/n for n in names.split()]

if not __debug__: raise RuntimeError("Run with assertions enabled")
dll=root/"runtime/bin/64bit/obs.dll"
if any(x in dll.read_bytes() for x in (b"QA probe",b"QA held frame",b"QA switch requested")):
    raise RuntimeError("Remove test instrumentation")
subprocess.run([os.sys.executable,engine/"identity.py",dll],check=True)
runtime=files("Nava.exe obs-ffmpeg-mux.exe obs-nvenc-test.exe obs-amf-test.exe")+members("runtime")+members("fonts")+sorted((root/"assets").glob("*.bmp"))
manifest=root/"verification/runtime.sha256"
manifest.write_text("".join(f"{sha(p)}  {p.relative_to(root).as_posix()}\n" for p in sorted(runtime)),encoding="utf-8",newline="\n")
common=files("LICENSE README.md REPORT.md BUILD.md")+members("licenses")+members("verification")
sources=files("Cargo.toml Cargo.lock build.rs Setup.iss package.py")+members("src")+members("assets")+members("fonts")
sources+=[engine/f for f in "build.py stage.py prepare.py identity.py pacing.rs motion.rs dispatch.rs probe.c libobs.patch bench.ps1".split()]
extras=[]
crates=Path(os.environ.get("NAVA_CRATES",root/"crates"))
for pkg in tomllib.loads((root/"Cargo.lock").read_text())["package"]:
    if "checksum" not in pkg:continue
    lib=pkg["name"]
    if lib.startswith("windows_") and lib!="windows_x86_64_gnu":continue
    archive=f"{lib}-{pkg['version']}.crate"
    if sha(crates/archive)!=pkg["checksum"]:raise ValueError(archive)
    extras.append((crates/archive,"crates/"+archive))
for line in (root/"licenses/upstream.txt").read_text().splitlines():
    f,digest,url=line.split()
    if Path(f).name!=f or sha(upstream/f)!=digest:raise ValueError(f)
    extras.append((upstream/f,"upstream/"+f))
for f in ("obs-studio-33.0.3.zip","jansson.zip"):
    if f"checked('{f}','{sha(inputs/f)}')" not in (engine/"build.py").read_text():raise ValueError(f)
    extras.append((inputs/f,"engine/"+f))
products=[]
for src in (False,True):
    dest=dist/(name+("-Sources" if src else "")+".zip")
    with zipfile.ZipFile(dest,"w",zipfile.ZIP_DEFLATED,compresslevel=5) as z:
        for p in sorted(set(common+(sources if src else runtime))):
            if src and p==manifest:continue
            if p.suffix.lower() in (".log",".mkv",".flv",".pdb",".pyc") or p.name=="settings.json":raise ValueError(p)
            z.write(p,name+"/"+p.relative_to(root).as_posix())
        if src:
            for p,f in extras:z.write(p,name+"/"+f,compress_type=zipfile.ZIP_STORED)
    with zipfile.ZipFile(dest) as z:
        assert z.testzip() is None
        print(dest.name,len(z.namelist()),dest.stat().st_size)
    products.append(dest)
if os.environ.get("ISCC"):
    subprocess.run([os.environ["ISCC"],"/Q","Setup.iss"],cwd=root,check=True)
    products.append(dist/(name+"-Setup.exe"))
(dist/(name+"-SHA256.txt")).write_text("".join(sha(p)+"  "+p.name+"\n" for p in products),encoding="ascii")
