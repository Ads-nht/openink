//! Pen input straight from Windows (WM_POINTER).
//!
//! egui only sees a pointer position. Handwriting needs every packet the tablet sent (not one per
//! frame), at sub-pixel precision, with pressure, tilt and the barrel button. So we listen on the
//! window ourselves and hand the packets to the canvas once per frame.

use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, ScreenToClient};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::KeyboardAndMouse::{GetKeyState, VK_CONTROL, VK_MENU, VK_V};
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Hover,
    Down,
    Move,
    Up,
    /// The pen left the tablet's range.
    Leave,
}

#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub phase: Phase,
    /// Client-area position in physical pixels, with sub-pixel precision.
    pub x: f32,
    pub y: f32,
    /// 0..=1. A pen that reports no pressure gives 0.5.
    pub pressure: f32,
    pub tilt_x: f32,
    pub tilt_y: f32,
    /// Side button held.
    pub barrel: bool,
    /// Turned round to its eraser end, or the eraser button held.
    pub eraser: bool,
    pub time_ms: u32,
}

static QUEUE: Mutex<Vec<Sample>> = Mutex::new(Vec::new());
static WAKE: Mutex<Option<eframe::egui::Context>> = Mutex::new(None);

static PASTE: Mutex<Option<Instant>> = Mutex::new(None);

/// Was Ctrl+V pressed just now? egui keeps quiet about it unless the clipboard of Windows holds text,
/// and copied ink isn't there.
pub fn take_paste() -> bool {
    PASTE.lock().unwrap().take().is_some_and(|t| t.elapsed() < Duration::from_millis(500))
}

/// Everything the pen sent since the last call, oldest first.
pub fn drain() -> Vec<Sample> {
    std::mem::take(&mut *QUEUE.lock().unwrap())
}

/// Adds a packet from somewhere else than Windows, in the same terms (see `android_pen.rs`).
pub fn push(sample: Sample) {
    QUEUE.lock().unwrap().push(sample);
    if let Some(ctx) = WAKE.lock().unwrap().as_ref() {
        ctx.request_repaint();
    }
}

/// Starts listening on the app's window. Call once, on the UI thread.
pub fn attach(hwnd: isize, ctx: eframe::egui::Context) {
    *WAKE.lock().unwrap() = Some(ctx);
    let hwnd = HWND(hwnd as *mut _);
    unsafe {
        let _ = SetWindowSubclass(hwnd, Some(proc), 1, 0);
        // Windows' own dots and ripples would cover our ring. This window only.
        let off: i32 = 0;
        for kind in [
            FEEDBACK_PEN_BARRELVISUALIZATION,
            FEEDBACK_PEN_TAP,
            FEEDBACK_PEN_DOUBLETAP,
            FEEDBACK_PEN_PRESSANDHOLD,
            FEEDBACK_PEN_RIGHTTAP,
        ] {
            let _ = SetWindowFeedbackSetting(hwnd, kind, 0, 4, Some(&off as *const i32 as *const _));
        }
    }
}

const WM_TABLET_QUERYSYSTEMGESTURESTATUS: u32 = 0x02CC;
/// No press-and-hold right click (it delays the first ink), no pen flicks.
const NO_GESTURES: isize = 0x0000_0001 | 0x0001_0000;

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_TABLET_QUERYSYSTEMGESTURESTATUS {
        return LRESULT(NO_GESTURES);
    }
    if msg == WM_WINDOWPOSCHANGING {
        let result = unsafe { DefSubclassProc(hwnd, msg, w, l) };
        unsafe { leave_a_pixel(&mut *(l.0 as *mut WINDOWPOS)) };
        return result;
    }
    if msg == WM_KEYDOWN && w.0 as u16 == VK_V.0 {
        let held = |key: u16| unsafe { GetKeyState(key as i32) } < 0;
        if held(VK_CONTROL.0) && !held(VK_MENU.0) {
            *PASTE.lock().unwrap() = Some(Instant::now());
        }
    }
    if matches!(msg, WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP | WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED) {
        unsafe { read(hwnd, msg, (w.0 & 0xffff) as u32) };
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

/// Graphics drivers show an OpenGL window that covers the screen exactly in a mode of their own, past the
/// desktop: screenshots then show an old picture. In full screen ours is one pixel taller than the screen.
unsafe fn leave_a_pixel(p: &mut WINDOWPOS) {
    if (p.flags & SWP_NOSIZE).0 != 0 || (p.flags & SWP_NOMOVE).0 != 0 {
        return;
    }
    let r = RECT { left: p.x, top: p.y, right: p.x + p.cx, bottom: p.y + p.cy };
    let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    if unsafe { GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut screen) }.as_bool() && screen.rcMonitor == r {
        p.cy += 1;
    }
}

unsafe fn read(hwnd: HWND, msg: u32, id: u32) {
    unsafe {
        let mut kind = POINTER_INPUT_TYPE::default();
        if GetPointerType(id, &mut kind).is_err() || kind != PT_PEN {
            return;
        }
        let mut count = 0u32;
        let _ = GetPointerPenInfoHistory(id, &mut count, None);
        let mut packets = vec![POINTER_PEN_INFO::default(); count.max(1) as usize];
        count = packets.len() as u32;
        if GetPointerPenInfoHistory(id, &mut count, Some(packets.as_mut_ptr())).is_err() {
            return;
        }
        packets.truncate(count as usize);

        // The tablet's own units are much finer than screen pixels.
        let (mut device, mut display) = (RECT::default(), RECT::default());
        let fine = packets
            .first()
            .is_some_and(|p| GetPointerDeviceRects(p.pointerInfo.sourceDevice, &mut device, &mut display).is_ok())
            && device.right > device.left
            && device.bottom > device.top;
        let mut origin = POINT::default();
        let _ = ScreenToClient(hwnd, &mut origin);

        let mut queue = QUEUE.lock().unwrap();
        let last = packets.len().saturating_sub(1);
        for (i, p) in packets.iter().rev().enumerate() {
            let info = &p.pointerInfo;
            let touching = (info.pointerFlags & POINTER_FLAG_INCONTACT).0 != 0;
            // Only the newest packet is the one the message is about.
            let phase = match msg {
                WM_POINTERDOWN if i == last => Phase::Down,
                WM_POINTERUP if i == last => Phase::Up,
                WM_POINTERLEAVE | WM_POINTERCAPTURECHANGED => Phase::Leave,
                _ if touching => Phase::Move,
                _ => Phase::Hover,
            };
            let (mut x, mut y) = (info.ptPixelLocationRaw.x as f32, info.ptPixelLocationRaw.y as f32);
            if fine {
                let at = info.ptHimetricLocationRaw;
                let fx = (at.x - device.left) as f64 / (device.right - device.left) as f64;
                let fy = (at.y - device.top) as f64 / (device.bottom - device.top) as f64;
                let hx = display.left as f64 + fx * (display.right - display.left) as f64;
                let hy = display.top as f64 + fy * (display.bottom - display.top) as f64;
                // Some drivers report nonsense here; then the pixel position is the truth.
                if (hx - x as f64).abs() < 3.0 && (hy - y as f64).abs() < 3.0 {
                    (x, y) = (hx as f32, hy as f32);
                }
            }
            queue.push(Sample {
                phase,
                x: x + origin.x as f32,
                y: y + origin.y as f32,
                pressure: if p.penMask & PEN_MASK_PRESSURE != 0 { p.pressure as f32 / 1024.0 } else { 0.5 },
                tilt_x: p.tiltX as f32,
                tilt_y: p.tiltY as f32,
                barrel: p.penFlags & PEN_FLAG_BARREL != 0,
                eraser: p.penFlags & (PEN_FLAG_INVERTED | PEN_FLAG_ERASER) != 0,
                time_ms: info.dwTime,
            });
        }
        drop(queue);
        if let Some(ctx) = WAKE.lock().unwrap().as_ref() {
            ctx.request_repaint();
        }
    }
}
