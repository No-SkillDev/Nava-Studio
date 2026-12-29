from pathlib import Path
import os,subprocess as sp,sys,re,concurrent.futures as cf,pefile,hashlib
os.chdir(Path(__file__).parent)
def checked(file,h):
 if hashlib.sha256(Path(file).read_bytes()).hexdigest()!=h:raise RuntimeError('Bad archive '+file)
checked('obs-studio-33.0.3.zip','85a9d6d3dcdb6c972a445e8f0b3c03e1db9d914e9666c3a94bf0a15df4cadce7')
checked('win.zip','18a68c325adbda6f6082d5281021a8d1e35a6432842800618e8690b71925c107')
checked('deps.zip','7508972a867a0ef68c26cd8bdba61fd999edd0a92fa9eb9585774de9bf51bfbe')
checked('jansson.zip','eaf704f7563cfa47bf78616e2a4dd0ff46000937f5178cfceba2d17a88efea4e')
root=Path('src/obs-studio-33.0.3')
lib=root/'libobs'
deps=root/'deps'
cap=deps/'libcaption'
win=Path('win/bin/64bit')
zig=os.environ.get('ZIG','../zigpkg/ziglang/zig.exe')
out=Path('out')
out.mkdir(exist_ok=True)
modules='image-source win-capture win-wasapi win-dshow obs-text obs-filters obs-x264 obs-outputs obs-ffmpeg obs-nvenc rtmp-services'.split()
def emit(file,text):
 p=out/file
 if not p.exists() or p.read_text(encoding='utf-8')!=text:p.write_text(text,encoding="utf-8")
 return p
def exports(file):
 pe=pefile.PE(str(file))
 return sorted(v.name.decode() for v in pe.DIRECTORY_ENTRY_EXPORT.symbols if v.name)
emit('obsconfig.h','''#pragma once
#define OBS_DATA_PATH "data"
#define OBS_PLUGIN_PATH "core"
#define OBS_INSTALL_PREFIX "."
#define OBS_PLUGIN_DESTINATION "core"
#define OBS_RELEASE_CANDIDATE 0
#define OBS_BETA 0
''')
v=emit('obsversion.c',(lib/'obsversion.c.in').read_text(encoding="utf-8").replace('@OBS_VERSION@','33.0.3-nava3.1').replace('@OBS_VERSION_CANONICAL@','33.0.3').replace('@OBS_COMMIT@','33.0.3'))
m=emit('obs-core-modules.c',(lib/'obs-core-modules.c.in').read_text(encoding="utf-8").replace('@OBS_CORE_MODULE_LIST@',',\n'.join('"'+x+'"' for x in modules)).replace('@OBS_CORE_MODULE_COUNT@',str(len(modules))))
def patch(file,before,after):
 p=lib/file
 s=p.read_text(encoding="utf-8")
 marker="/* Modified by the Nava Engine project on 2026-12-28. See engine/build.py. */\n"
 if after in s and (before not in s or before in after): return
 if s.count(before)!=1: raise RuntimeError("Unexpected upstream source: "+file)
 if marker not in s: s=marker+s
 p.write_text(s.replace(before,after),encoding="utf-8",newline="\n")
patch('util/c99defs.h','#define EXPORT __attribute__((visibility("default")))','#define EXPORT __declspec(dllexport)')
patch('audio-monitoring/win32/wasapi-enum-devices.c','const PROPERTYKEY id =','__declspec(selectany) const PROPERTYKEY id =')
patch('graphics/graphics-ffmpeg.c','#pragma comment(lib, "windowscodecs.lib")','/* windowscodecs linked by Nava build */')
patch('obs-video.c','static uint64_t tick_sources(uint64_t cur_time, uint64_t last_time)\n{',"""// Nava Engine modification. Graphics-thread-owned high resolution timer.
extern uint32_t frame_count(uint64_t, uint64_t, uint64_t);
extern HANDLE nava_timer_open(void);
extern void nava_timer_close(HANDLE);
extern bool nava_timer_wait(HANDLE, uint64_t, uint64_t);
static THREAD_LOCAL HANDLE nava_timer;
static uint64_t tick_sources(uint64_t cur_time, uint64_t last_time) /* Nava */
{""")
patch('obs-video.c','if (os_sleepto_ns(t)) {\n\t\t*p_time = t;\n\t\tcount = 1;\n\t} else {\n\t\tconst uint64_t udiff = os_gettime_ns() - cur_time;\n\t\tint64_t diff;\n\t\tmemcpy(&diff, &udiff, sizeof(diff));\n\t\tconst uint64_t clamped_diff = (diff > (int64_t)interval_ns) ? (uint64_t)diff : interval_ns;\n\t\tcount = (int)(clamped_diff / interval_ns);\n\t\t*p_time = cur_time + interval_ns * count;\n\t}','(void)nava_timer_wait(nava_timer, t, os_gettime_ns());\n    os_sleepto_ns(t);\n    count = (int)frame_count(cur_time, os_gettime_ns(), interval_ns);\n    *p_time = cur_time + interval_ns * (uint64_t)count;')
patch('obs-video.c','\tis_graphics_thread = true;\n','\tis_graphics_thread = true; /* Nava */\n\tnava_timer = getenv("NAVA_LEGACY_WAIT") ? NULL : nava_timer_open();\n')
patch('obs-video.c','\tuninit_winrt_state(&winrt);','\tnava_timer_close(nava_timer);\n\tnava_timer = NULL;\n\tuninit_winrt_state(&winrt); /* Nava */')
patch('obs-video.c','static inline void render_displays(void)',"""extern bool nava_preview_due(uint64_t);
extern uint8_t nava_render_plan(bool eligible, bool valid);

static inline void render_displays(void)""")
patch('obs-video.c','\trender_displays();','\tif (nava_preview_due(context->interval))\n\t\trender_displays();')
patch('obs-video.c','\trender_main_texture(video);\n\n\tif (raw_active || gpu_active) {',"""	/* Only a single, fully static built-in canvas may reuse its NV12 output.
	 * In this path keep the converted texture by taking the upstream copy
	 * branch instead of swapping it into the encoder's rotating pool. */
	const uint8_t plan = nava_render_plan(
		gpu_active && !raw_active && video->gpu_conversion &&
			video->ovi.output_format == VIDEO_FORMAT_NV12 &&
			obs->video.mixes.num == 1 && video->convert_textures_encode[0] &&
			video->convert_textures_encode[1],
		video->texture_rendered && video->texture_converted);
	if (plan == 2) {
		output_gpu_encoders(video, true);
		goto complete;
	}

	render_main_texture(video);

	if (raw_active || gpu_active) {""")
patch('obs-video.c','\t\t\toutput_gpu_encoders(video, raw_active);','\t\t\toutput_gpu_encoders(video, raw_active || plan == 1);')
patch('obs-video.c','\tgs_set_render_target(NULL, NULL);\n\tgs_enable_blending(true);\n\n\tgs_end_scene();','complete:\n\tgs_set_render_target(NULL, NULL);\n\tgs_enable_blending(true);\n\n\tgs_end_scene();')

patch('obs-scene.c',"""struct obs_source *source = obs_source_create_private(id, name, NULL);
	return source->context.data;""","""/* Nava Engine: associate private scenes with the main canvas at creation. */
	struct obs_source *source = obs_source_create_set_last_ver(obs->data.main_canvas, id, name, NULL,
								  NULL, NULL, LIBOBS_API_VER, true);
	return source ? source->context.data : NULL;""")
def sources(p):
 return re.findall(r'^\s*([a-z0-9._/-]+\.c)\s*$',p.read_text(encoding='utf-8'),re.M)
files=[v,m,Path('probe.c')]+[lib/f for f in sources(lib/'CMakeLists.txt')+sources(lib/'cmake/os-windows.cmake')+['obs-hevc.c','obs-core-modules-loader-win.c','util/windows/obfuscate.c']]+[cap/f for f in sources(cap/'CMakeLists.txt')]
files=list(dict.fromkeys(files))
assert len(files)>92 and all(f.exists() for f in files)
jan=Path('src/jansson-2.14.1/src')
files=[x for x in files if x.name!='srt.c']+sorted(jan.glob('*.c'))
emit('jansson_private_config.h',''.join('#define HAVE_'+x+' 1\n' for x in 'FCNTL_H UNISTD_H SYS_STAT_H SYS_TYPES_H STDINT_H INT32_T UINT32_T UINT16_T UINT8_T SSIZE_T CLOSE OPEN READ GETPID LOCALE_H SETLOCALE'.split())+'#define USE_WINDOWS_CRYPTOAPI 1\n#define DTOA_ENABLED 1\n#define USE_DTOA 1\n#define INITIAL_HASHTABLE_ORDER 3\n')
includes=[out,lib,cap,cap/'caption',deps/'w32-pthreads',Path('deps/include')]
opts=[zig,'cc','-target','x86_64-windows-gnu','-std=gnu17','-O2','-fno-sanitize=all','-fms-extensions','-DNDEBUG','-DUNICODE','-D_UNICODE','-DENABLE_HEVC','-DIS_LIBOBS','-D_WIN32_WINNT=0x0A00','-Wno-deprecated-declarations','-Wno-incompatible-pointer-types-discards-qualifiers','-Wno-ignored-attributes','-Wno-macro-redefined']+['-I'+str(p) for p in includes]
def compile_c(f):
 obj=out/(str(f).replace('\\','_').replace('/','_')+'.obj')
 log=obj.with_suffix('.log')
 if 'incremental' not in sys.argv or not obj.exists() or f.stat().st_mtime>obj.stat().st_mtime:
  with log.open('wb') as l:
   extra=['-include','stdint.h'] if f.parent==jan else []
   if f.name=='obs-win-crash-handler.c':extra=['-DOBS_VERSION="33.0.3"']
   if f.name=='buffered-file-serializer.c':extra=['-Dmin(a,b)=((a)<(b)?(a):(b))','-Dmax(a,b)=((a)>(b)?(a):(b))']
   r=sp.run(opts+extra+['-c' ,str(f),'-o',str(obj)],stderr=l,stdout=l)
  if r.returncode:
   print('failed',f,flush=True)
   return None
 return obj
if __name__=='__main__':
 with cf.ThreadPoolExecutor(5) as pool:
  objects=list(pool.map(compile_c,files))
 if None in objects:sys.exit(1)
 print('compiled',len(files))


 emit('nava.def','LIBRARY obs.dll\nEXPORTS\nnava_engine_id\nnava_timer_waits\nnava_probe_open\nnava_probe_read\nnava_probe_close\nnava_switch_game\nnava_set_still\nnava_reused_frames\nnava_set_preview\n')
 pthread=emit('pthread.def','LIBRARY w32-pthreads.dll\nEXPORTS\n'+'\n'.join(exports(win/'w32-pthreads.dll'))+'\n')
 sp.run(['rust-lld','-flavor','link','/lib','/machine:x64','/def:'+str(pthread),'/out:out/pthread.lib'],check=True)
 libs=['avcodec','avformat','avutil','swscale','swresample','zlib']
 system='windowscodecs avrt dwmapi dxgi winmm rpcrt4 ole32 oleaut32 uuid psapi shell32 gdi32 user32 ws2_32 advapi32'.split()
 sp.run(['rustc','--crate-type=lib','--edition=2021','-Cpanic=abort','-Copt-level=3','--emit=obj','pacing.rs','-o','out/pacing.obj'],check=True)
 objects.extend(['out/pacing.obj','out/nava.def'])
 cmd=[zig,'cc','-target','x86_64-windows-gnu','-O2','-fno-sanitize=all','-shared','-o','out/obs.dll']+[str(x) for x in objects]+['deps/lib/'+n+'.lib' for n in libs]+['out/pthread.lib']+['-l'+n for n in system]
 if sp.run(cmd).returncode:sys.exit(1)
 if len(exports(out/'obs.dll'))!=1790:raise RuntimeError('Missing ABI entries')
 if b'QA probe' in (out/'obs.dll').read_bytes() or b'QA held frame' in (out/'obs.dll').read_bytes():raise RuntimeError('Test instrumentation in release')
 print('Exports',len(exports(out/'obs.dll')))
