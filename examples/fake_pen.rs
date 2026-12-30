//! Checks the pen path without a tablet: Windows itself injects a pen that hovers, presses and
//! draws a wave in the Openink window. Real WM_POINTER messages, with pressure.
//!
//! Start Openink first with OPENINK_ON_TOP=1 and a notebook open, then `cargo run --example fake_pen`.
//! It stops if any other window is under the pen, so it can't draw in someone else's program.

use std::{thread::sleep, time::Duration};
use windows::Win32::Foundation::{HWND, POINT, RECT};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::Input::Pointer::*;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

fn main() -> windows::core::Result<()> {
    unsafe {
        let window = FindWindowW(None, w!("Openink"))?;
        let mut r = RECT::default();
        GetWindowRect(window, &mut r)?;
        let pen = CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_NONE)?;
        let barrel = std::env::args().any(|a| a == "erase");
        let hover_only = std::env::args().any(|a| a == "hover");
        let (w, h) = ((r.right - r.left) as f32, (r.bottom - r.top) as f32);
        let steps = 120;
        for i in 0..=steps + 20 {
            let k = (i as f32 / steps as f32).min(1.0);
            let wave = if barrel { 0.0 } else { (k * 25.0).sin() * 0.08 };
            let at = POINT { x: r.left + (w * (0.25 + 0.5 * k)) as i32, y: r.top + (h * (0.5 + wave)) as i32 };
            if GetAncestor(WindowFromPoint(at), GA_ROOT) != window {
                println!("Another window is in the way; stopped.");
                break;
            }
            // Ten packets hovering, then drawing, then lifted and hovering again.
            let phase = match i {
                _ if hover_only => POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE,
                0..10 => POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE,
                10 => POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
                i if i < steps => POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT,
                i if i == steps => POINTER_FLAG_UP | POINTER_FLAG_INRANGE,
                _ => POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE,
            };
            let pressure = if (10..steps).contains(&i) { (1024.0 * k) as u32 } else { 0 };
            let info = POINTER_TYPE_INFO {
                r#type: PT_PEN,
                Anonymous: POINTER_TYPE_INFO_0 {
                    penInfo: POINTER_PEN_INFO {
                        pointerInfo: POINTER_INFO {
                            pointerType: PT_PEN,
                            pointerId: 0,
                            pointerFlags: phase,
                            hwndTarget: HWND::default(),
                            ptPixelLocation: at,
                            ..Default::default()
                        },
                        penFlags: if barrel { PEN_FLAG_BARREL } else { 0 },
                        penMask: PEN_MASK_PRESSURE,
                        pressure,
                        ..Default::default()
                    },
                },
            };
            InjectSyntheticPointerInput(pen, &[info])?;
            sleep(Duration::from_millis(8));
        }
        DestroySyntheticPointerDevice(pen);
    }
    Ok(())
}
