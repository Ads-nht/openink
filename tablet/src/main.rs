//! Runs on an Android tablet, started by the app over ADB as the `shell` user (no root, nothing is
//! installed). It borrows the pen, and the touch screen under the resting hand, so that the tablet
//! itself doesn't react, and sends what the pen does to the computer.
//!
//! In (stdin): 32 bytes of key first, then anything at least every few seconds. Silence means that the
//! computer is gone; then this ends, and the tablet has its pen and touch screen back. Ending is what
//! gives them back, so no way of dying can leave the tablet locked.
//!
//! Out (stdout): one line about the pen, with the UDP port this listens on.
//!
//! What the pen does goes out over UDP, not through ADB: ADB waits for an answer after every piece, and
//! a tablet whose Wi-Fi dozes gets that answer 50 to 130 ms late. The computer sends the first
//! datagram (so its firewall lets ours in), and ours go to where the last good one came from.
//! A datagram is an 8-byte number, then the message with that number sealed with ChaCha20-Poly1305: up
//! to `REPEAT` packets, newest last. Each packet is sent several times, so a lost one costs nothing.
//! With the word `through-adb` packets go to stdout instead: right for a cable, where ADB is quick.
//!
//! A packet is 20 bytes, little endian: count u32, x i32, y i32, pressure u16, distance u8, tilt x i8,
//! tilt y i8, buttons u8, milliseconds u16. Buttons: 1 near, 2 touching, 4 side button, 8 eraser end.

use chacha20poly1305::aead::{AeadInPlace, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Nonce, Tag};
use std::collections::VecDeque;
use std::ffi::{c_int, c_ulong, c_void};
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::{SocketAddr, UdpSocket};
use std::os::fd::AsRawFd;

const SILENCE_MS: c_int = 5000;
const PACKET: usize = 20;
const REPEAT: usize = 6;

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

/// Seals messages to the computer and opens those from it. The two directions use different nonces.
struct Line {
    cipher: ChaCha20Poly1305,
    socket: UdpSocket,
    computer: Option<SocketAddr>,
    sent: u64,
    seen: u64,
    recent: VecDeque<[u8; PACKET]>,
    count: u32,
    through_adb: bool,
}

fn nonce(from_tablet: bool, number: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[0] = from_tablet as u8;
    n[4..].copy_from_slice(&number.to_le_bytes());
    n.into()
}

impl Line {
    fn listen(&mut self) {
        let mut b = [0u8; 64];
        while let Ok((n, from)) = self.socket.recv_from(&mut b) {
            if n != 24 {
                continue;
            }
            let number = u64::from_le_bytes(b[..8].try_into().unwrap());
            let tag = Tag::clone_from_slice(&b[8..24]);
            if number > self.seen && self.cipher.decrypt_in_place_detached(&nonce(false, number), b"", &mut [], &tag).is_ok() {
                self.seen = number;
                self.computer = Some(from);
                // An answer now and then, so the computer knows that this way is open.
                if number < 10 || number % 32 == 0 {
                    self.repeat();
                }
            }
        }
    }

    fn send(&mut self, state: [u8; PACKET - 4]) {
        self.count = self.count.wrapping_add(1);
        let mut packet = [0u8; PACKET];
        packet[..4].copy_from_slice(&self.count.to_le_bytes());
        packet[4..].copy_from_slice(&state);
        if self.recent.len() == REPEAT {
            self.recent.pop_front();
        }
        self.recent.push_back(packet);
        if self.through_adb {
            let mut out = std::io::stdout().lock();
            if out.write_all(&packet).and_then(|_| out.flush()).is_err() {
                std::process::exit(0);
            }
            return;
        }
        self.repeat();
    }

    /// Sends the latest packets, new or not.
    fn repeat(&mut self) {
        let Some(to) = self.computer else { return };
        self.sent += 1;
        let mut b = Vec::with_capacity(8 + REPEAT * PACKET + 16);
        b.extend(self.sent.to_le_bytes());
        self.recent.iter().for_each(|p| b.extend(p));
        if let Ok(tag) = self.cipher.encrypt_in_place_detached(&nonce(true, self.sent), b"", &mut b[8..]) {
            b.extend(tag);
            let _ = self.socket.send_to(&b, to);
        }
    }
}

fn main() {
    let asked = |word: &str| std::env::args().any(|a| a == word);
    // Without touching the pen: a circle in the air, 250 times a second, to measure the way.
    let pretend = asked("pretend");
    let mut devices: Vec<File> = fs::read_dir("/dev/input").into_iter().flatten().flatten().filter_map(|e| File::open(e.path()).ok()).collect();
    let Some(at) = devices.iter().position(|f| has(f, EV_ABS, ABS_PRESSURE) && has(f, EV_KEY, BTN_TOOL_PEN)) else {
        println!("error no-pen");
        return;
    };
    let mut pen = devices.remove(at);
    let mut key = [0u8; 32];
    let mut input = std::io::stdin().lock();
    let Ok(socket) = UdpSocket::bind("0.0.0.0:0") else { return };
    if input.read_exact(&mut key).is_err() || socket.set_nonblocking(true).is_err() {
        return;
    }
    let port = socket.local_addr().map_or(0, |a| a.port());
    let mut line = Line { cipher: ChaCha20Poly1305::new(&key.into()), socket, computer: None, sent: 0, seen: 0, recent: VecDeque::new(), count: 0, through_adb: asked("through-adb") };

    let grab = |f: &File| !pretend && unsafe { ioctl(f.as_raw_fd(), GRAB, 1 as c_int) } == 0;
    let grabbed = grab(&pen);
    let screens: Vec<File> = devices.into_iter().filter(|f| has(f, EV_ABS, ABS_MT_POSITION_X)).collect();
    let touch = !asked("keep-touch") && screens.iter().filter(|f| grab(f)).count() > 0;
    let ([mut x, x0, x1], [mut y, y0, y1]) = (axis(&pen, ABS_X), axis(&pen, ABS_Y));
    let [mut pressure, _, hardest] = axis(&pen, ABS_PRESSURE);
    let (mut distance, mut tilt_x, mut tilt_y, mut buttons) = (0i32, 0i32, 0i32, 0u8);
    println!("pen {} {x0} {x1} {y0} {y1} {hardest} {} {} {port}", name(&pen), grabbed as u8, touch as u8);

    let begun = std::time::Instant::now();
    let mut heard = begun;
    let mut bytes = [0u8; 24 * 64];
    let mut again = 0;
    loop {
        let left = SILENCE_MS - heard.elapsed().as_millis() as c_int;
        if left <= 0 {
            return;
        }
        let wait_for = |fd| PollFd { fd, events: POLLIN, revents: 0 };
        let mut wait = [wait_for(0), wait_for(line.socket.as_raw_fd()), wait_for(pen.as_raw_fd())];
        // The last word must arrive: a lost "lifted" would leave a line running. So after the pen went
        // quiet, what it said last is sent again a few times.
        let patience = if pretend { 4 } else if again > 0 && !line.through_adb { 12 } else { left };
        let ready = unsafe { poll(wait.as_mut_ptr(), 3, patience) };
        if ready == 0 && again > 0 && !pretend && !line.through_adb {
            again -= 1;
            line.repeat();
            continue;
        }
        if wait[1].revents != 0 {
            line.listen();
        }
        if wait[0].revents != 0 {
            match input.read(&mut [0u8; 64]) {
                Ok(0) | Err(_) => return,
                Ok(_) => heard = std::time::Instant::now(),
            }
        }
        let mut report = |x: i32, y: i32, pressure: i32, rest: [u8; 4], ms: u16| {
            let mut p = [0u8; PACKET - 4];
            p[..4].copy_from_slice(&x.to_le_bytes());
            p[4..8].copy_from_slice(&y.to_le_bytes());
            p[8..10].copy_from_slice(&(pressure.clamp(0, 65535) as u16).to_le_bytes());
            p[10..14].copy_from_slice(&rest);
            p[14..].copy_from_slice(&ms.to_le_bytes());
            line.send(p);
        };
        if pretend {
            let t = begun.elapsed().as_secs_f32();
            let at = |from: i32, to: i32, k: f32| (from + to) / 2 + ((to - from) as f32 * 0.3 * k) as i32;
            report(at(x0, x1, (t * 4.0).sin()), at(y0, y1, (t * 4.0).cos()), 0, [0, 0, 0, 1], begun.elapsed().as_millis() as u16);
            continue;
        }
        if ready <= 0 || wait[2].revents == 0 {
            continue;
        }
        again = 5;
        let Ok(n) = pen.read(&mut bytes) else { return };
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
                    let rest = [distance.clamp(0, 255) as u8, tilt_x as i8 as u8, tilt_y as i8 as u8, buttons];
                    report(x, y, pressure, rest, (long(0) * 1000 + long(8) / 1000) as u16);
                }
                _ => {}
            }
        }
    }
}
