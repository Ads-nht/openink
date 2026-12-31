//! An Android tablet as a pen tablet, over ADB (Wi-Fi or cable). A small helper runs on the tablet
//! (`tablet/`, nothing is installed there) and sends what its pen does; here that becomes the same
//! packets as those of a pen tablet, see `pen.rs`.

use crate::pen::{self, Phase, Sample};
use std::io::{BufRead, BufReader, Read, Write};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{GetClientRect, GetForegroundWindow};

/// Built from `tablet/`, see its README.
const HELPER: &[u8] = include_bytes!("../assets/openink-pen-arm64");
const ON_TABLET: &str = "/data/local/tmp/openink-pen";
const NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Debug, PartialEq)]
pub enum Status {
    Off,
    /// What is being done right now.
    Working(String),
    /// The tablet's pen writes here. `takes_pen`: the tablet itself no longer reacts to it.
    On { name: String, takes_pen: bool, takes_touch: bool },
    Failed(String),
    /// Paired; now it has to be connected.
    Paired,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Device {
    /// What ADB calls it: its address, or a serial number with a cable.
    pub serial: String,
    pub model: String,
    /// False: the tablet still has to allow this computer.
    pub ready: bool,
}

#[derive(Default)]
struct Shared {
    status: Mutex<Option<Status>>,
    devices: Mutex<Vec<Device>>,
    stop: AtomicBool,
    /// Quarter turns of the tablet, as Android counts them.
    turn: AtomicU8,
    /// When the pen was last heard, and how hard it pressed.
    heard: Mutex<Option<(Instant, f32)>>,
}

pub struct AndroidPen {
    shared: Arc<Shared>,
    window: isize,
    ctx: eframe::egui::Context,
    session: Option<std::thread::JoinHandle<()>>,
}

/// adb.exe beside the app, or the one in PATH.
fn adb_path() -> Option<PathBuf> {
    let beside = std::env::current_exe().ok().and_then(|e| Some(e.parent()?.join("adb.exe")));
    let in_path = std::env::var_os("PATH").into_iter().flat_map(|p| std::env::split_paths(&p).map(|d| d.join("adb.exe")).collect::<Vec<_>>());
    beside.into_iter().chain(in_path).find(|p| p.is_file())
}

fn adb(args: &[&str]) -> Result<Command, String> {
    let path = adb_path().ok_or("ADB wasn't found on this computer. Put adb.exe (Android platform-tools) beside Openink.exe.")?;
    let mut c = Command::new(path);
    c.args(args).creation_flags(NO_WINDOW).stdin(Stdio::null());
    Ok(c)
}

/// Runs ADB and returns what it said. Never waits longer than `limit`.
fn run(args: &[&str], limit: Duration) -> Result<String, String> {
    // The server that ADB leaves behind would keep a pipe open; it gets started without one.
    let mut child = adb(args)?.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    let (mut out, mut err) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = out.read_to_string(&mut text);
        let _ = err.read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            let text = reader.join().unwrap_or_default().trim().to_owned();
            return if status.success() { Ok(text) } else { Err(text) };
        }
        if start.elapsed() > limit {
            let _ = child.kill();
            return Err("The tablet didn't answer. Are both on the same Wi-Fi?".into());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
}

fn start_server() {
    if let Ok(mut c) = adb(&["start-server"]) {
        let _ = c.stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
}

/// "192.168.1.5:37123", nothing else: it goes on a command line and to another computer.
pub fn is_address(text: &str) -> bool {
    let Some((host, port)) = text.rsplit_once(':') else { return false };
    let host_ok = host.parse::<std::net::Ipv4Addr>().is_ok();
    host_ok && port.parse::<u16>().is_ok_and(|p| p > 0)
}

fn parse_devices(text: &str) -> Vec<Device> {
    text.lines()
        .skip_while(|l| !l.starts_with("List of devices"))
        .skip(1)
        .filter_map(|l| {
            let mut words = l.split_whitespace();
            let (serial, state) = (words.next()?, words.next()?);
            let model = words.find_map(|w| w.strip_prefix("model:")).unwrap_or(serial).replace('_', "-");
            Some(Device { serial: serial.into(), model, ready: state == "device" })
        })
        .collect()
}

/// What the helper says first: its pen and how far its axes go.
#[derive(Clone, Debug, PartialEq)]
struct Pen {
    x: [f32; 2],
    y: [f32; 2],
    hardest: f32,
    takes_pen: bool,
    takes_touch: bool,
}

fn parse_hello(line: &str) -> Option<Pen> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let ["pen", _, x0, x1, y0, y1, hardest, pen, touch] = words[..] else { return None };
    let n = |t: &str| t.parse::<f32>().ok().filter(|v| v.is_finite());
    let p = Pen { x: [n(x0)?, n(x1)?], y: [n(y0)?, n(y1)?], hardest: n(hardest)?, takes_pen: pen == "1", takes_touch: touch == "1" };
    (p.x[1] > p.x[0] && p.y[1] > p.y[0] && p.hardest > 0.0).then_some(p)
}

/// Where a point of the pen's sensor is in the window. The tablet covers the window's whole width or
/// height, whichever is longer in proportion, so a circle stays a circle; what sticks out is cut off.
fn place(pen: &Pen, x: f32, y: f32, turn: u8, size: [f32; 2]) -> [f32; 2] {
    let nx = (x - pen.x[0]) / (pen.x[1] - pen.x[0]);
    let ny = (y - pen.y[0]) / (pen.y[1] - pen.y[0]);
    let (wide, high) = (pen.x[1] - pen.x[0], pen.y[1] - pen.y[0]);
    let (u, v, aspect) = match turn % 4 {
        0 => (nx, ny, wide / high),
        1 => (ny, 1.0 - nx, high / wide),
        2 => (1.0 - nx, 1.0 - ny, wide / high),
        _ => (1.0 - ny, nx, high / wide),
    };
    let [w, h] = size;
    let across = w.max(h * aspect);
    let at = [w / 2.0 + (u - 0.5) * across, h / 2.0 + (v - 0.5) * across / aspect];
    [at[0].clamp(0.0, w - 1.0), at[1].clamp(0.0, h - 1.0)]
}

/// Turns the helper's packets into those of a pen tablet.
struct Reader {
    pen: Pen,
    near: bool,
    touching: bool,
    last_ms: u16,
    time_ms: u32,
    last: Option<Sample>,
}

impl Reader {
    fn new(pen: Pen) -> Reader {
        Reader { pen, near: false, touching: false, last_ms: 0, time_ms: 0, last: None }
    }

    fn packet(&mut self, b: &[u8; 16], turn: u8, size: [f32; 2]) -> Option<Sample> {
        let long = |i: usize| i32::from_le_bytes(b[i..i + 4].try_into().unwrap()) as f32;
        let short = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let (buttons, ms) = (b[13], short(14));
        self.time_ms = self.time_ms.wrapping_add(ms.wrapping_sub(self.last_ms) as u32);
        self.last_ms = ms;
        let near = buttons & 0b1001 != 0;
        let touching = near && buttons & 0b10 != 0;
        let phase = match (self.touching, touching) {
            (false, true) => Phase::Down,
            (true, true) => Phase::Move,
            (true, false) => Phase::Up,
            (false, false) if near => Phase::Hover,
            (false, false) if self.near => Phase::Leave,
            _ => return None,
        };
        (self.near, self.touching) = (near, touching);
        let [x, y] = place(&self.pen, long(0), long(4), turn, size);
        let sample = Sample {
            phase,
            x,
            y,
            pressure: (short(8) as f32 / self.pen.hardest).clamp(0.0, 1.0),
            tilt_x: b[11] as i8 as f32,
            tilt_y: b[12] as i8 as f32,
            barrel: buttons & 0b100 != 0,
            eraser: buttons & 0b1000 != 0,
            time_ms: self.time_ms,
        };
        self.last = Some(sample);
        Some(sample)
    }

    /// The window isn't in front, or the tablet is gone: end what was being drawn.
    fn let_go(&mut self) -> Option<Sample> {
        let was = std::mem::take(&mut self.near);
        self.touching = false;
        self.last.filter(|_| was).map(|s| Sample { phase: Phase::Leave, ..s })
    }
}

impl AndroidPen {
    pub fn new(window: isize, ctx: eframe::egui::Context) -> AndroidPen {
        AndroidPen { shared: Default::default(), window, ctx, session: None }
    }

    pub fn status(&self) -> Status {
        self.shared.status.lock().unwrap().clone().unwrap_or(Status::Off)
    }

    pub fn devices(&self) -> Vec<Device> {
        self.shared.devices.lock().unwrap().clone()
    }

    /// How hard the pen presses, if it was heard in the last second.
    pub fn pressing(&self) -> Option<f32> {
        self.shared.heard.lock().unwrap().filter(|(t, _)| t.elapsed() < Duration::from_secs(1)).map(|(_, p)| p)
    }

    pub fn turn(&self) -> u8 {
        self.shared.turn.load(Ordering::Relaxed)
    }

    /// The tablet lies another way round than Android said.
    pub fn turn_by_one(&self) {
        self.shared.turn.store((self.turn() + 1) % 4, Ordering::Relaxed);
    }

    fn is_busy(&self) -> bool {
        matches!(self.status(), Status::Working(_))
    }

    fn work(&self, saying: &str, job: impl FnOnce(&Shared) -> Status + Send + 'static) {
        if self.is_busy() {
            return;
        }
        let (shared, ctx) = (self.shared.clone(), self.ctx.clone());
        *shared.status.lock().unwrap() = Some(Status::Working(saying.into()));
        std::thread::spawn(move || {
            start_server();
            let after = job(&shared);
            *shared.status.lock().unwrap() = Some(after);
            ctx.request_repaint();
        });
    }

    /// Looks which tablets ADB already knows.
    pub fn look(&self) {
        let (shared, ctx) = (self.shared.clone(), self.ctx.clone());
        std::thread::spawn(move || {
            start_server();
            if let Ok(text) = run(&["devices", "-l"], Duration::from_secs(8)) {
                *shared.devices.lock().unwrap() = parse_devices(&text);
                ctx.request_repaint();
            }
        });
    }

    /// The first time: with the address and the six digits the tablet shows.
    pub fn pair(&self, address: String, code: String) {
        self.work("Pairing…", move |_| match run(&["pair", &address, &code], Duration::from_secs(20)) {
            Ok(text) if text.contains("Successfully paired") => Status::Paired,
            Ok(text) | Err(text) => Status::Failed(format!("Pairing didn't work. The code changes every time the tablet shows it. {text}")),
        });
    }

    /// Connects to an address and starts, or starts right away on a device ADB already has.
    pub fn start(&mut self, serial: String, by_address: bool, keep_touch: bool) {
        self.stop();
        let (shared, ctx, window) = (self.shared.clone(), self.ctx.clone(), self.window);
        shared.stop.store(false, Ordering::Relaxed);
        *shared.status.lock().unwrap() = Some(Status::Working("Connecting…".into()));
        self.session = Some(std::thread::spawn(move || {
            start_server();
            let mut tries = 0;
            loop {
                let began = Instant::now();
                let ended = session(&shared, &ctx, window, &serial, by_address, keep_touch);
                if shared.stop.load(Ordering::Relaxed) {
                    *shared.status.lock().unwrap() = Some(Status::Off);
                    break;
                }
                // It worked and broke off: Wi-Fi does that. Try again for a while.
                let worked = began.elapsed() > Duration::from_secs(10);
                tries = if worked { 1 } else { tries + 1 };
                let was_on = matches!(*shared.status.lock().unwrap(), Some(Status::On { .. })) || tries > 1;
                if !was_on || tries > 5 {
                    *shared.status.lock().unwrap() = Some(Status::Failed(ended));
                    break;
                }
                *shared.status.lock().unwrap() = Some(Status::Working("The tablet is out of reach. Trying again…".into()));
                ctx.request_repaint();
                std::thread::sleep(Duration::from_secs(2));
            }
            ctx.request_repaint();
        }));
    }

    /// Gives the tablet its pen back.
    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.session.take() {
            let _ = t.join();
        }
        if !self.is_busy() {
            *self.shared.status.lock().unwrap() = Some(Status::Off);
        }
    }
}

/// Everything from connecting to losing the tablet. Returns why it ended.
fn session(shared: &Arc<Shared>, ctx: &eframe::egui::Context, window: isize, serial: &str, by_address: bool, keep_touch: bool) -> String {
    let seconds = Duration::from_secs;
    let prepared = (|| {
        if by_address {
            // ADB says "failed to connect" and still reports success.
            let said = run(&["connect", serial], seconds(12))?;
            if !said.contains("connected to") {
                return Err(format!("{said}. The first time, pair the tablet below."));
            }
        }
        let shell = |command: &str| run(&["-s", serial, "shell", command], seconds(10));
        let kind = shell("getprop ro.product.cpu.abi")?;
        if !kind.contains("arm64") {
            return Err(format!("This tablet has a processor Openink doesn't support yet ({kind})."));
        }
        let name = shell("getprop ro.product.model")?;
        let file = std::env::temp_dir().join(format!("openink-pen-{}", std::process::id()));
        std::fs::write(&file, HELPER).map_err(|e| e.to_string())?;
        let pushed = run(&["-s", serial, "push", &file.to_string_lossy(), ON_TABLET], seconds(20));
        let _ = std::fs::remove_file(&file);
        pushed?;
        shell(&format!("chmod 755 {ON_TABLET}"))?;
        let turned = shell("dumpsys window displays | grep -m1 -oE 'mCurrentRotation=ROTATION_[0-9]+'").unwrap_or_default();
        let turn = match turned.rsplit('_').next() {
            Some("90") => 1,
            Some("180") => 2,
            Some("270") => 3,
            _ => 0,
        };
        shared.turn.store(turn, Ordering::Relaxed);
        let mut args = vec!["-s", serial, "shell", "-T", ON_TABLET];
        if keep_touch {
            args.push("keep-touch");
        }
        let child = adb(&args)?.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        Ok((name, child))
    })();
    let (name, mut child) = match prepared {
        Ok(p) => p,
        Err(e) => return e,
    };
    let ended = listen(shared, ctx, window, &name, serial, &mut child);
    let _ = child.kill();
    let _ = child.wait();
    ended
}

fn listen(shared: &Arc<Shared>, ctx: &eframe::egui::Context, window: isize, name: &str, serial: &str, child: &mut Child) -> String {
    let (Some(mut input), Some(output)) = (child.stdin.take(), child.stdout.take()) else { return "ADB didn't start.".into() };
    let mut output = BufReader::with_capacity(4096, output);
    // The helper ends when it hears nothing. This also ends the reading below when we stop: closing
    // its input makes it leave.
    let (beating, alive) = (shared.clone(), Arc::new(AtomicBool::new(true)));
    let (heart, serial) = (alive.clone(), serial.to_owned());
    let beat = std::thread::spawn(move || {
        let mut woken = Instant::now();
        while heart.load(Ordering::Relaxed) && !beating.stop.load(Ordering::Relaxed) {
            if input.write_all(b".").and_then(|_| input.flush()).is_err() {
                break;
            }
            // With its pen and touch taken, Android sees nobody and would switch the screen off.
            if woken.elapsed() > Duration::from_secs(60) {
                woken = Instant::now();
                let _ = run(&["-s", &serial, "shell", "input keyevent KEYCODE_WAKEUP"], Duration::from_secs(5));
            }
            for _ in 0..10 {
                if beating.stop.load(Ordering::Relaxed) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    });
    let mut hello = String::new();
    let pen = output.read_line(&mut hello).ok().and_then(|_| parse_hello(&hello));
    let ended = if let Some(pen) = pen {
        *shared.status.lock().unwrap() = Some(Status::On { name: name.into(), takes_pen: pen.takes_pen, takes_touch: pen.takes_touch });
        ctx.request_repaint();
        let mut reader = Reader::new(pen);
        let mut packet = [0u8; 16];
        while output.read_exact(&mut packet).is_ok() {
            let hwnd = HWND(window as *mut _);
            let mut r = RECT::default();
            let in_front = unsafe { GetForegroundWindow() == hwnd && GetClientRect(hwnd, &mut r).is_ok() } && r.right > 0 && r.bottom > 0;
            let sample = if in_front {
                reader.packet(&packet, shared.turn.load(Ordering::Relaxed), [r.right as f32, r.bottom as f32])
            } else {
                reader.let_go()
            };
            if let Some(s) = sample {
                *shared.heard.lock().unwrap() = Some((Instant::now(), if s.phase == Phase::Hover { 0.0 } else { s.pressure }));
                pen::push(s);
            }
        }
        if let Some(s) = reader.let_go() {
            pen::push(s);
        }
        "The tablet went out of reach.".into()
    } else if hello.starts_with("error no-pen") {
        "This tablet has no pen of its own that Openink can read.".into()
    } else {
        "The tablet didn't let Openink read its pen.".into()
    };
    alive.store(false, Ordering::Relaxed);
    let _ = beat.join();
    ended
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s9() -> Pen {
        parse_hello("pen sec_e-pen 0 16622 0 26596 4095 1 0\n").unwrap()
    }

    fn packet(x: i32, y: i32, pressure: u16, buttons: u8, ms: u16) -> [u8; 16] {
        let mut b = [0u8; 16];
        b[..4].copy_from_slice(&x.to_le_bytes());
        b[4..8].copy_from_slice(&y.to_le_bytes());
        b[8..10].copy_from_slice(&pressure.to_le_bytes());
        b[11] = (-42i8) as u8;
        b[13] = buttons;
        b[14..].copy_from_slice(&ms.to_le_bytes());
        b
    }

    #[test]
    fn the_tablet_covers_the_window_without_stretching() {
        let pen = s9();
        let size = [1600.0, 1000.0];
        // Held sideways (one quarter turn) the long side runs along the window.
        let close = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 2.0 && (a[1] - b[1]).abs() < 2.0;
        assert!(close(place(&pen, 16622.0, 0.0, 1, size), [0.0, 0.0]));
        assert!(close(place(&pen, 0.0, 26596.0, 1, size), [1599.0, 999.0]));
        assert!(close(place(&pen, 16622.0, 0.0, 3, size), [1599.0, 999.0]));
        for turn in 0..4 {
            for size in [[1600.0, 1000.0], [1920.0, 700.0], [500.0, 1100.0]] {
                let (a, b, c) = (place(&pen, 8311.0, 13298.0, turn, size), place(&pen, 8811.0, 13298.0, turn, size), place(&pen, 8311.0, 13798.0, turn, size));
                assert!(close(a, [size[0] / 2.0, size[1] / 2.0]));
                let far = |p: [f32; 2], q: [f32; 2]| (p[0] - q[0]).hypot(p[1] - q[1]);
                assert!((far(a, b) - far(a, c)).abs() < 0.05, "{turn} {size:?}");
            }
        }
    }

    #[test]
    fn packets_become_strokes() {
        let mut r = Reader::new(s9());
        let mut go = |b: [u8; 16]| r.packet(&b, 1, [1600.0, 1000.0]);
        assert!(go(packet(0, 0, 0, 0, 65530)).is_none());
        let hover = go(packet(8000, 9000, 0, 1, 65534)).unwrap();
        assert_eq!((hover.phase, hover.tilt_x), (Phase::Hover, -42.0));
        let down = go(packet(8000, 9000, 2048, 3, 4)).unwrap();
        assert_eq!((down.phase, down.time_ms - hover.time_ms), (Phase::Down, 6));
        assert!((down.pressure - 0.5).abs() < 0.01 && !down.barrel);
        assert!(go(packet(8010, 9000, 4095, 7, 8)).is_some_and(|s| s.phase == Phase::Move && s.barrel && s.pressure == 1.0));
        assert_eq!(go(packet(8010, 9000, 0, 1, 12)).unwrap().phase, Phase::Up);
        assert_eq!(go(packet(8010, 9000, 0, 0, 16)).unwrap().phase, Phase::Leave);
        assert!(go(packet(8010, 9000, 0, 0, 20)).is_none());
        // Taken away in the middle of a stroke, it ends once.
        assert!(r.packet(&packet(1, 1, 900, 3, 24), 1, [100.0, 100.0]).is_some());
        assert_eq!(r.let_go().unwrap().phase, Phase::Leave);
        assert!(r.let_go().is_none());
    }

    #[test]
    fn only_addresses_reach_the_command_line() {
        assert!(is_address("192.168.137.119:37931"));
        for bad in ["", "192.168.1.5", "192.168.1.5:0", "192.168.1.5:99999", "-s x:5", "a b:1", "host:5555", "1.2.3.4:5 -a"] {
            assert!(!is_address(bad), "{bad}");
        }
    }

    #[test]
    fn devices_are_read_from_adb() {
        let text = "* daemon started successfully\nList of devices attached\n192.168.137.119:37931  device product:gts9 model:SM_X610 device:x transport_id:1\nR5CT unauthorized usb:1\n";
        let found = parse_devices(text);
        assert_eq!(found.len(), 2);
        assert_eq!((found[0].model.as_str(), found[0].ready), ("SM-X610", true));
        assert!(!found[1].ready);
        assert!(parse_hello("error no-pen").is_none() && parse_hello("pen x 0 0 0 5 1 1 1").is_none());
    }
}
