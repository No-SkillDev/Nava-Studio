//! Small, checked-at-load binding to Nava Engine 3.1 / libobs 33 x64 (GPL-2.0-or-later).
use std::{
    ffi::{c_char, c_void, CStr, CString},
    sync::OnceLock,
};
use windows_sys::Win32::System::LibraryLoader::*;
pub type P = *mut c_void;
pub type S = *const c_char;
pub const NIL: P = std::ptr::null_mut();
pub fn c(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap()
}
pub unsafe fn string(p: S) -> String {
    if p.is_null() {
        String::new()
    } else {
        CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}
#[repr(C)]
pub struct Video {
    pub module: S,
    pub fps: u32,
    pub den: u32,
    pub width: u32,
    pub height: u32,
    pub out_w: u32,
    pub out_h: u32,
    pub format: u32,
    pub adapter: u32,
    pub gpu: bool,
    pub space: u32,
    pub range: u32,
    pub scale: u32,
}
#[repr(C)]
pub struct Display {
    pub hwnd: P,
    pub w: u32,
    pub h: u32,
    pub buffers: u32,
    pub format: u32,
    pub zs: u32,
    pub adapter: u32,
}
type Signal = unsafe extern "C" fn(P, P);
type Draw = unsafe extern "C" fn(P, u32, u32);
type Meter = unsafe extern "C" fn(P, *const f32, *const f32, *const f32);
macro_rules! api{
 ($($f:ident($($arg:ident:$t:ty),*) $(-> $ret:ty)?; )*)=>{
 struct Api{$($f:unsafe extern "C" fn($($t),*) $(->$ret)?,)*}
 static OBS:OnceLock<Api>=OnceLock::new();
 pub unsafe fn load(path:&[u16])->Result<(),String>{
 if OBS.get().is_some(){return Ok(());}
 let lib=LoadLibraryExW(path.as_ptr(),NIL,LOAD_LIBRARY_SEARCH_DEFAULT_DIRS|LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR);
 if lib.is_null(){return Err(format!("obs.dll • {} • Check the extracted runtime and Microsoft Visual C++ x64 Redistributable",std::io::Error::last_os_error()))}
 let api=Api{$($f:std::mem::transmute::<unsafe extern "system" fn()->isize,unsafe extern "C" fn($($t),*) $(->$ret)?>(GetProcAddress(lib,concat!(stringify!($f),"\0").as_ptr()).ok_or(stringify!($f))?),)*};
 OBS.set(api).map_err(|_|"Already loaded".to_string())
 }
 $(#[inline]pub unsafe fn $f($($arg:$t),*) $(->$ret)?{(OBS.get().unwrap().$f)($($arg),*)})*
 }}
api! {
obs_get_version()->u32;
nava_engine_id()->S;
nava_timer_waits()->u32;
nava_set_still(enabled:bool);
nava_reused_frames()->u32;
nava_set_preview(enabled:bool);
nava_probe_open(source:P,canvas:bool)->P;
nava_probe_read(probe:P)->u32;
nava_probe_close(probe:P);
nava_switch_game(scene:P,game:P,window:P,cx:u32,cy:u32)->bool;
obs_source_inc_showing(source:P);
obs_source_dec_showing(source:P);
obs_startup(locale:S,config:S,profiler:P)->bool;
obs_reset_video(info:*mut Video)->i32;
obs_reset_audio(info:*const u32)->bool;
obs_open_module(m:*mut P,path:S,data:S)->i32;
obs_init_module(m:P)->bool;
obs_post_load_modules();
obs_shutdown();
obs_data_create_from_json(s:S)->P;
obs_data_release(data:P);
obs_get_video()->P;
video_output_get_skipped_frames(video:P)->u32;
obs_get_audio()->P;
obs_get_active_fps()->f64;

obs_get_lagged_frames()->u32;
obs_get_latest_input_type_id(id:S)->S;
obs_get_source_properties(id:S)->P;
obs_properties_get(p:P,name:S)->P;
obs_property_list_item_count(p:P)->usize;
obs_property_list_item_name(p:P,i:usize)->S;
obs_property_list_item_string(p:P,i:usize)->S;
obs_properties_destroy(p:P);
obs_enum_encoder_types(i:usize,id:*mut S)->bool;
obs_source_create_private(id:S,name:S,data:P)->P;
obs_source_get_width(s:P)->u32;
obs_source_get_height(s:P)->u32;
obs_source_release(s:P);
obs_source_filter_add(s:P,f:P);
obs_source_filter_count(s:P)->usize;
obs_source_get_filter_by_name(s:P,n:S)->P;
obs_source_filter_remove(s:P,f:P);
obs_source_get_id(s:P)->S;
obs_get_source_output_flags(id:S)->u32;
obs_source_set_volume(s:P,v:f32);
obs_source_set_muted(s:P,m:bool);
obs_source_muted(s:P)->bool;
obs_source_set_audio_mixers(s:P,m:u32);
obs_source_get_audio_mixers(s:P)->u32;
obs_volmeter_create(kind:i32)->P;
obs_volmeter_attach_source(m:P,s:P)->bool;
obs_volmeter_add_callback(m:P,cb:Meter,param:P);
obs_volmeter_destroy(m:P);
obs_set_output_source(channel:u32,s:P);
obs_scene_create_private(name:S)->P;
obs_scene_get_source(scene:P)->P;
obs_scene_release(scene:P);
obs_scene_add(scene:P,source:P)->P;
obs_sceneitem_set_bounds_type(item:P,kind:i32);
obs_sceneitem_set_bounds(item:P,bounds:*const f32);
obs_sceneitem_set_pos(item:P,pos:*const f32);
obs_sceneitem_set_scale(item:P,scale:*const f32);
obs_display_create(data:*const Display,color:u32)->P;
obs_display_destroy(d:P);
obs_display_resize(d:P,w:u32,h:u32);
obs_display_add_draw_callback(d:P,cb:Draw,param:P);
obs_render_main_texture();
gs_ortho(left:f32,right:f32,top:f32,bottom:f32,znear:f32,zfar:f32);
gs_set_viewport(x:i32,y:i32,w:i32,h:i32);
obs_output_create(id:S,name:S,data:P,hotkeys:P)->P;
obs_video_encoder_create(id:S,name:S,data:P,hotkeys:P)->P;
obs_audio_encoder_create(id:S,name:S,data:P,mixer:usize,hotkeys:P)->P;
obs_encoder_set_video(e:P,v:P);
obs_encoder_set_audio(e:P,a:P);
obs_encoder_release(e:P);
obs_output_set_video_encoder(o:P,e:P);
obs_output_get_video_encoder(o:P)->P;
obs_output_get_audio_encoder(o:P,idx:usize)->P;
obs_output_set_audio_encoder(o:P,e:P,idx:usize);
obs_service_create(id:S,name:S,data:P,keys:P)->P;
obs_service_release(s:P);
obs_output_set_service(o:P,s:P);
obs_output_start(o:P)->bool;
obs_output_active(o:P)->bool;
obs_output_set_reconnect_settings(o:P,retries:i32,seconds:i32);
obs_output_reconnecting(o:P)->bool;
obs_output_get_total_bytes(o:P)->u64;
obs_output_stop(o:P);
obs_output_force_stop(o:P);
obs_output_pause(o:P,pause:bool)->bool;
obs_output_get_total_frames(o:P)->i32;
obs_output_get_frames_dropped(o:P)->i32;
obs_output_get_last_error(o:P)->S;
obs_output_release(o:P);
obs_output_get_signal_handler(o:P)->P;
signal_handler_connect(h:P,name:S,f:Signal,ctx:P);
signal_handler_disconnect(h:P,name:S,f:Signal,ctx:P);
calldata_get_data(d:P,name:S,v:P,size:usize)->bool;
}
