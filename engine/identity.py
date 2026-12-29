from pathlib import Path
import ctypes as c, os, sys
p=Path(sys.argv[1]).resolve()
os.chdir(p.parent)
with os.add_dll_directory(str(p.parent)):
 lib=c.CDLL(str(p))
 assert lib.obs_get_version()==(33<<24)+3
 lib.nava_engine_id.restype=c.c_char_p
 assert lib.nava_engine_id()==b'Nava Engine 3.1 / libobs 33.0.3'
 assert lib.nava_timer_waits()==0 and lib.nava_reused_frames()==0
 lib.nava_probe_open.restype=c.c_void_p
 assert not lib.nava_probe_open(None,False)
 assert lib.nava_probe_read(None)==0
 lib.nava_probe_close(None)
 assert not lib.nava_switch_game(None,None,None,0,0)
 print("Nava Engine ABI OK")
