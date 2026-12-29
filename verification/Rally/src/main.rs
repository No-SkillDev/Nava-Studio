#![windows_subsystem = "windows"]
use std::{mem::zeroed, ptr::null_mut, time::*};
use windows_sys::{
    core::w,
    Win32::{
        Graphics::{Gdi::*, OpenGL::*},
        System::LibraryLoader::*,
        UI::WindowsAndMessaging::*,
    },
};
fn main() {
    unsafe {
        let ins = GetModuleHandleW(null_mut());
        let cls = WNDCLASSW {
            style: CS_OWNDC,
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: ins,
            lpszClassName: w!("NavaRallyTest"),
            ..zeroed()
        };
        RegisterClassW(&cls);
        let bench = std::env::args().any(|a| a == "--bench");
        let motion = std::env::args().any(|a| a == "--motion");
        let win = CreateWindowExW(
            if bench { WS_EX_NOACTIVATE } else { 0 },
            cls.lpszClassName,
            w!("Nava Rally Test"),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            70,
            70,
            656,
            399,
            null_mut(),
            null_mut(),
            ins,
            null_mut(),
        );
        if bench {
            let mut r = zeroed();
            GetClientRect(win, &mut r);
            let mut client = windows_sys::Win32::Foundation::POINT {x: 0,y: 0};
            windows_sys::Win32::Graphics::Gdi::ClientToScreen(win, &mut client);
            let mut outer = zeroed();
            GetWindowRect(win, &mut outer);
            SetWindowPos(
                win,
                HWND_BOTTOM,
                outer.left - client.x,
                outer.top - client.y,
                656 + 1920 - r.right,
                399 + 1080 - r.bottom,
                SWP_NOACTIVATE,
            );
        }
        let dc = GetDC(win);
        let pf = PIXELFORMATDESCRIPTOR {
            nSize: std::mem::size_of::<PIXELFORMATDESCRIPTOR>() as u16,
            nVersion: 1,
            dwFlags: PFD_DRAW_TO_WINDOW | PFD_SUPPORT_OPENGL | PFD_DOUBLEBUFFER,
            iPixelType: PFD_TYPE_RGBA,
            cColorBits: 32,
            ..zeroed()
        };
        assert_ne!(SetPixelFormat(dc, ChoosePixelFormat(dc, &pf), &pf), 0);
        let ctx = wglCreateContext(dc);
        assert_ne!(wglMakeCurrent(dc, ctx), 0);
        let t = Instant::now();
        while t.elapsed().as_secs() < (if bench { 60 } else { 30 }) && IsWindow(win) != 0 {
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                DispatchMessageW(&msg);
            }
            let v = t.elapsed().as_secs_f32();
            let x = (((v * 1.1) % 3.52) - 1.76).abs() - 0.88;
            let y = (((v * 1.65) % 3.4) - 1.7).abs() - 0.85;
            glClearColor(0.035, 0.07, 0.16, 1.);
            glClear(GL_COLOR_BUFFER_BIT);
            if motion {
                for row in 0..28 {
                    for col in 0..49 {
                        let x =
                            (col as f32 * 0.044 + v * (0.14 + row as f32 * 0.014)) % 2.156 - 1.10;
                        let y = row as f32 / 14. - 1.;
                        let t = 0.5 + 0.5 * (col as f32 * 0.43 + row as f32 * 0.52 + v).sin();
                        glColor3f(0.1 + 0.25 * t, 0.2 + 0.55 * t, 0.6 + 0.35 * t);
                        glRectf(x, y, x + 0.042, y + 0.069);
                    }
                }
            } else {
                glColor3f(0.2, 0.31, 0.44);
                for j in 0..15 {
                    let h = j as f32 / 7.5 - 1.;
                    glRectf(-0.005, h, 0.005, h + 0.07)
                }
                glColor3f(0.15, 0.98, 0.85);
                glRectf(-0.95, y - 0.18, -0.91, y + 0.18);
                glColor3f(0.98, 0.29, 0.43);
                glRectf(0.91, y - 0.18, 0.95, y + 0.18);
                glColor3f(1.0, 0.86, 0.41);
                glRectf(x - 0.025, y - 0.045, x + 0.025, y + 0.045);
            }
            SwapBuffers(dc);
            std::thread::sleep(Duration::from_millis(12));
        }
    }
}
