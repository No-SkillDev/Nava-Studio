from pathlib import Path
import shutil,sys,os,pefile,hashlib
app=Path(sys.argv[1]).resolve()
os.chdir(Path(__file__).parent)
assert (app/'src/engine.rs').is_file() and (app/'Cargo.toml').read_text().find('0.7.0')>=0
w=Path('win')
dest=app/'runtime'
b=w/'bin/64bit'
fork=Path('out/obs.dll')
def exports(p):
 return {i.name for i in pefile.PE(str(p)).DIRECTORY_ENTRY_EXPORT.symbols if i.name}
assert exports(fork)==exports(b/'obs.dll')|{b'nava_engine_id',b'nava_timer_waits',b'nava_probe_open',b'nava_probe_read',b'nava_probe_close',b'nava_switch_game',b'nava_set_still',b'nava_reused_frames',b'nava_set_preview'}
if dest.exists():raise RuntimeError('Stage into a new directory without a runtime')
bin=dest/'bin/64bit'
bin.mkdir(parents=True)
for mod in 'image-source win-capture win-wasapi win-dshow obs-text obs-filters obs-x264 obs-outputs obs-ffmpeg obs-nvenc rtmp-services'.split():
 shutil.copytree(w/'core'/mod,dest/'core'/mod,ignore=shutil.ignore_patterns('*.pdb','*.bat','LUTs'))
for f in 'obs libobs-d3d11 libobs-winrt avcodec-62 avdevice-62 avfilter-11 avformat-62 avutil-60 swresample-6 swscale-9 libx264-164 srt librist libcurl w32-pthreads zlib'.split():
 shutil.copy2(fork if f=='obs' else b/(f+'.dll'),bin)
for tool in 'obs-ffmpeg-mux.exe obs-nvenc-test.exe obs-amf-test.exe'.split():shutil.copy2(b/tool,app)
shutil.copytree(w/'data/libobs',dest/'data/libobs')
shutil.copy(w/'data/obs-studio/license/gplv2.txt',dest/'COPYING')
for p in dest.rglob('*.dll'):
 pe=pefile.PE(str(p),fast_load=True)
 pe.parse_data_directories(directories=[1])
 for i in pe.DIRECTORY_ENTRY_IMPORT:
  dll=i.dll.decode()
  if (b/dll).exists():assert (bin/dll).exists(),(p,dll)
print('Upstream ABI and packaged runtime dependencies checked')
