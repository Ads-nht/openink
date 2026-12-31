//! Runs on an Android tablet, started by the app over ADB as the `shell` user (no root, nothing is
//! installed). It borrows the pen, and the touch screen under the resting hand, so that the tablet
//! itself doesn't react, and sends what the pen does to the computer.
//!
//! Out (stdout): one line of text about the pen, then 16-byte packets, little endian:
//! x i32, y i32, pressure u16, distance u8, tilt x i8, tilt y i8, buttons u8, milliseconds u16.
//! Buttons: 1 near, 2 touching, 4 side button, 8 eraser end.
//! In (stdin): the computer says anything at least every few seconds. Silence means that it is gone;
//! then this ends, and the tablet has its pen and touch screen back. Ending is what gives them back,
//! so no way of dying can leave the tablet locked.

use std::ffi::{c_int, c_ulong, c_void};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::fd::AsRawFd;

const SILENCE_MS: c_int = 5000;

unsafe extern "C" {
    // musl takes the request as an int.
    fn ioctl(fd: c_int, request: c_int, ...) -> c_int;
    fn poll(fds: *mut PollFd, count: c_ulong, timeout: c_int) -> c_int;
}

#[repr(C)]
struct PollFd {
    fd: c_int,
    events: i16,
    revents: i16,
}

const POLLIN: i16 = 1;
const EV_KEY: u16 = 1;
const EV_ABS: u16 = 3;
const ABS_X: u16 = 0x00;
const ABS_Y: u16 = 0x01;
const ABS_PRESSURE: u16 = 0x18;
const ABS_DISTANCE: u16 = 0x19;
const ABS_TILT_X: u16 = 0x1a;
const ABS_TILT_Y: u16 = 0x1b;
const ABS_MT_POSITION_X: u16 = 0x35;
const BTN_TOOL_PEN: u16 = 0x140;
const BTN_TOOL_RUBBER: u16 = 0x141;
const BTN_TOUCH: u16 = 0x14a;
const BTN_STYLUS: u16 = 0x14b;

/// _IOR('E', number, size)
const fn read_request(number: u32, size: usize) -> c_int {
    (2 << 30 | (size as u32) << 16 | (b'E' as u32) << 8 | number) as c_int
}
const GRAB: c_int = (1 << 30 | 4 << 16 | (b'E' as u32) << 8 | 0x90) as c_int;

fn name(f: &File) -> String {
    let mut buffer = [0u8; 128];
    let n = unsafe { ioctl(f.as_raw_fd(), read_request(0x06, buffer.len()), buffer.as_mut_ptr() as *mut c_void) };
    String::from_utf8_lossy(&buffer[..n.max(0) as usize]).trim_end_matches('\0').replace(char::is_whitespace, "_")
}

/// The codes of one kind (keys or axes) that a device can send.
fn has(f: &File, kind: u16, code: u16) -> bool {
    let mut bits = [0u8; 96];
    let n = unsafe { ioctl(f.as_raw_fd(), read_request(0x20 + kind as u32, bits.len()), bits.as_mut_ptr() as *mut c_void) };
    n > code as c_int / 8 && bits[code as usize / 8] >> (code % 8) & 1 == 1
}

/// Value, smallest and largest of an axis.
fn axis(f: &File, code: u16) -> [i32; 3] {
    let mut info = [0i32; 6];
    unsafe { ioctl(f.as_raw_fd(), read_request(0x40 + code as u32, 24), info.as_mut_ptr() as *mut c_void) };
    [info[0], info[1], info[2]]
}

fn main() {
    let keep_touch = std::env::args().any(|a| a == "keep-touch");
    let mut devices: Vec<File> = fs::read_dir("/dev/input").into_iter().flatten().flatten().filter_map(|e| File::open(e.path()).ok()).collect();
    let Some(at) = devices.iter().position(|f| has(f, EV_ABS, ABS_PRESSURE) && has(f, EV_KEY, BTN_TOOL_PEN)) else {
        println!("error no-pen");
        return;
    };
    let mut pen = devices.remove(at);
    let grabbed = unsafe { ioctl(pen.as_raw_fd(), GRAB, 1 as c_int) } == 0;
    let screens: Vec<File> = devices.into_iter().filter(|f| has(f, EV_ABS, ABS_MT_POSITION_X)).collect();
    let touch = !keep_touch && screens.iter().filter(|f| unsafe { ioctl(f.as_raw_fd(), GRAB, 1 as c_int) } == 0).count() > 0;
    let ([mut x, x0, x1], [mut y, y0, y1]) = (axis(&pen, ABS_X), axis(&pen, ABS_Y));
    let [mut pressure, _, hardest] = axis(&pen, ABS_PRESSURE);
    let (mut distance, mut tilt_x, mut tilt_y, mut buttons) = (0i32, 0i32, 0i32, 0u8);
    let mut out = std::io::stdout().lock();
    if writeln!(out, "pen {} {x0} {x1} {y0} {y1} {hardest} {} {}", name(&pen), grabbed as u8, touch as u8).and_then(|_| out.flush()).is_err() {
        return;
    }

    let mut heard = std::time::Instant::now();
    let mut input = std::io::stdin().lock();
    let mut bytes = [0u8; 24 * 64];
    loop {
        let left = SILENCE_MS - heard.elapsed().as_millis() as c_int;
        if left <= 0 {
            return;
        }
        let mut wait = [PollFd { fd: 0, events: POLLIN, revents: 0 }, PollFd { fd: pen.as_raw_fd(), events: POLLIN, revents: 0 }];
        if unsafe { poll(wait.as_mut_ptr(), 2, left) } <= 0 {
            continue;
        }
        if wait[0].revents != 0 {
            match input.read(&mut [0u8; 64]) {
                Ok(0) | Err(_) => return,
                Ok(_) => heard = std::time::Instant::now(),
            }
        }
        if wait[1].revents == 0 {
            continue;
        }
        let Ok(n) = pen.read(&mut bytes) else { return };
        let mut packets = Vec::with_capacity(256);
        // struct input_event: seconds i64, microseconds i64, type u16, code u16, value i32
        for e in bytes[..n].chunks_exact(24) {
            let long = |at: usize| i64::from_le_bytes(e[at..at + 8].try_into().unwrap());
            let short = |at: usize| u16::from_le_bytes([e[at], e[at + 1]]);
            let value = i32::from_le_bytes(e[20..].try_into().unwrap());
            match (short(16), short(18)) {
                (EV_ABS, ABS_X) => x = value,
                (EV_ABS, ABS_Y) => y = value,
                (EV_ABS, ABS_PRESSURE) => pressure = value,
                (EV_ABS, ABS_DISTANCE) => distance = value,
                (EV_ABS, ABS_TILT_X) => tilt_x = value,
                (EV_ABS, ABS_TILT_Y) => tilt_y = value,
                (EV_KEY, key) => {
                    let bit = match key {
                        BTN_TOOL_PEN => 1,
                        BTN_TOUCH => 2,
                        BTN_STYLUS => 4,
                        BTN_TOOL_RUBBER => 8,
                        _ => continue,
                    };
                    buttons = if value != 0 { buttons | bit } else { buttons & !bit };
                }
                // End of one report.
                (0, 0) => {
                    let ms = (long(0) * 1000 + long(8) / 1000) as u16;
                    packets.extend(x.to_le_bytes());
                    packets.extend(y.to_le_bytes());
                    packets.extend((pressure.clamp(0, 65535) as u16).to_le_bytes());
                    packets.extend([distance.clamp(0, 255) as u8, tilt_x as i8 as u8, tilt_y as i8 as u8, buttons]);
                    packets.extend(ms.to_le_bytes());
                }
                _ => {}
            }
        }
        if out.write_all(&packets).and_then(|_| out.flush()).is_err() {
            return;
        }
    }
}
