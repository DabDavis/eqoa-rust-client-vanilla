//! A Mac's PlayStation controllers, read and shaken over IOKit's HID calls
//! (`input::Gamepads`), as SDL's HIDAPI drivers do it there: each controller
//! opened by itself and shared with every other program, its input reports
//! read as they come (`slots`, by the same `take` as Windows').
//!
//! gilrs read them here until 2026-12-29, and could not read every one
//! (petition 8127, a DualShock 4 on Bluetooth, "IOKit 0xe00002c5"): it opens
//! the system's list of joysticks as one, so a single one another program
//! holds alone (that error) leaves it with none at all, and it reads a
//! report by its descriptor's buttons and sticks, which name those of report
//! 0x01 alone: a Bluetooth controller sends its full reports instead (0x11, 0x31)
//! once any program has asked it for more, the system's own controller
//! service among them. It stays the reader of every other make, and of one
//! that will not open here (`Hid::refused`).
//!
//! Nothing is written to a controller but its motors (`rumble_report`), from the
//! first time they are to run, on a thread of their own.

use super::slots::{Listed, Slots};
use super::{DUALSENSE_RUMBLE_V2, Found, Model, Motors, SONY, dualsense_firmware, rumble_report};
use objc2_core_foundation::{CFDictionary, CFIndex, CFNumber, CFRetained, CFRunLoop, CFRunLoopMode, CFRunLoopRunResult, CFString, kCFRunLoopDefaultMode};
use objc2_io_kit::{
    IOHIDDevice, IOHIDManager, IOHIDReportType, IOReturn, IORegistryEntryGetRegistryEntryID, kIOHIDLocationIDKey, kIOHIDOptionsTypeNone, kIOHIDProductIDKey, kIOHIDSerialNumberKey, kIOHIDTransportKey,
    kIOHIDVendorIDKey, kIOReturnNoDevice, kIOReturnSuccess,
};
use std::ffi::{CStr, c_void};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// How often the controllers present are looked through, and how long one
/// that would not open is left before it is tried again.
const LOOK: Duration = Duration::from_secs(1);
const AGAIN: Duration = Duration::from_secs(2);

/// Room for a report (the longest these controllers send is 547 bytes).
const ROOM: usize = 1024;

fn number(dev: &IOHIDDevice, key: &CStr) -> Option<i32> {
    dev.property(&CFString::from_str(key.to_str().ok()?))?.downcast::<CFNumber>().ok()?.as_i32()
}

fn text(dev: &IOHIDDevice, key: &CStr) -> Option<String> {
    Some(dev.property(&CFString::from_str(key.to_str().ok()?))?.downcast::<CFString>().ok()?.to_string())
}

/// A manager that lists Sony's devices and opens none: opening it would open
/// them all, and a keyboard asked for with them asks the player to let the
/// program read what they type.
fn manager() -> CFRetained<IOHIDManager> {
    let manager = IOHIDManager::new(None, kIOHIDOptionsTypeNone);
    let key = CFString::from_str(kIOHIDVendorIDKey.to_str().unwrap_or("VendorID"));
    let sony = CFNumber::new_i32(SONY as i32);
    let matching = CFDictionary::from_slices(&[&*key], &[&*sony]);
    // SAFETY: a dictionary of a string and a number, as the call takes
    unsafe { manager.set_device_matching(Some(matching.as_opaque())) };
    manager
}

/// The PlayStation controllers present: each with its number in the system's
/// registry (another each time it comes), what it is (its key: its link, with
/// its own address on Bluetooth, with its port on USB), and the device.
fn present(manager: &IOHIDManager) -> Vec<(u64, Listed, CFRetained<IOHIDDevice>)> {
    let Some(set) = manager.devices() else { return Vec::new() };
    let mut values: Vec<*const c_void> = vec![std::ptr::null(); set.count().max(0) as usize];
    // SAFETY: room for every value of the set
    unsafe { set.values(values.as_mut_ptr()) };
    let mut out = Vec::new();
    for v in values {
        // SAFETY: the manager's set holds IOHIDDevices, alive while it is;
        // each kept is retained
        let Some(dev) = NonNull::new(v as *mut IOHIDDevice).map(|p| unsafe { CFRetained::retain(p) }) else { continue };
        let (Some(vendor), Some(product)) = (number(&dev, kIOHIDVendorIDKey), number(&dev, kIOHIDProductIDKey)) else { continue };
        let ids = (vendor as u16, product as u16);
        let Some(model) = Model::of(ids.0, ids.1).filter(|m| m.rumbles()) else { continue };
        let mut entry = 0u64;
        // SAFETY: the device's service, and a number to fill
        if unsafe { IORegistryEntryGetRegistryEntryID(dev.service(), &mut entry) } != kIOReturnSuccess {
            continue;
        }
        let bluetooth = text(&dev, kIOHIDTransportKey).is_some_and(|t| t.starts_with("Bluetooth"));
        let own = if bluetooth { text(&dev, kIOHIDSerialNumberKey).filter(|s| !s.is_empty()) } else { None };
        let at = own.or_else(|| number(&dev, kIOHIDLocationIDKey).map(|l| format!("{:08x}", l as u32))).unwrap_or_else(|| format!("entry {entry:x}"));
        out.push((entry, Listed { key: format!("{}:{at}", if bluetooth { "bt" } else { "usb" }), ids, model, bluetooth }, dev));
    }
    out
}

/// A device of this program's own for the one listed, opened to share.
fn open(dev: &IOHIDDevice) -> Result<CFRetained<IOHIDDevice>, IOReturn> {
    let own = IOHIDDevice::new(None, dev.service()).ok_or(kIOReturnNoDevice as IOReturn)?;
    match own.open(kIOHIDOptionsTypeNone) {
        r if r == kIOReturnSuccess => Ok(own),
        r => Err(r),
    }
}

/// Whose reports a callback brings.
struct Whose {
    key: String,
    slots: Arc<Mutex<Slots>>,
}

/// A report, as IOKit hands it to the reader's thread while its run loop
/// runs: the report's ID first, as hidapi's readers get it.
unsafe extern "C-unwind" fn report(whose: *mut c_void, result: IOReturn, _: *mut c_void, _: IOHIDReportType, _: u32, data: NonNull<u8>, len: CFIndex) {
    if whose.is_null() || result != kIOReturnSuccess || len <= 0 {
        return;
    }
    // SAFETY: the `Whose` registered with the callback, which is kept for good
    let whose = unsafe { &*(whose as *const Whose) };
    // SAFETY: the report's bytes, in the room registered with the callback
    let data = unsafe { std::slice::from_raw_parts(data.as_ptr(), (len as usize).min(ROOM)) };
    let line = whose.slots.lock().ok().and_then(|mut s| s.report(&whose.key, data, Instant::now()));
    if let Some(line) = line {
        crate::say(&format!("gamepad: {line}"));
    }
}

/// A controller open for reading.
struct Reading {
    entry: u64,
    key: String,
    dev: CFRetained<IOHIDDevice>,
    room: NonNull<u8>,
}

/// The reader: the controllers present looked through once a second, and the
/// reports of each brought by the run loop in between.
struct Reader {
    manager: CFRetained<IOHIDManager>,
    run: CFRetained<CFRunLoop>,
    mode: &'static CFRunLoopMode,
    slots: Arc<Mutex<Slots>>,
    reading: Vec<Reading>,
    /// the ones that would not open, and when each was last tried
    shut: Vec<(u64, String, Instant)>,
}

impl Reader {
    fn new(slots: Arc<Mutex<Slots>>) -> Option<Reader> {
        let run = CFRunLoop::current()?;
        // SAFETY: a constant of CoreFoundation's
        let mode = unsafe { kCFRunLoopDefaultMode }?;
        let manager = manager();
        // SAFETY: this thread's run loop: the manager's list is kept up by it
        unsafe { manager.schedule_with_run_loop(&run, mode) };
        Some(Reader { manager, run, mode, slots, reading: Vec::new(), shut: Vec::new() })
    }

    fn slots(&self) -> Option<std::sync::MutexGuard<'_, Slots>> {
        self.slots.lock().ok()
    }

    /// A controller opened, and its reports asked for.
    fn read(&self, entry: u64, l: &Listed, dev: &IOHIDDevice) -> Result<Reading, IOReturn> {
        let dev = open(dev)?;
        // kept for good, a kilobyte each time a controller comes: IOKit's to
        // write to and to hand back, whenever it lets go of them
        let room = NonNull::from(Box::leak(Box::new([0u8; ROOM]))).cast::<u8>();
        let whose: &'static Whose = Box::leak(Box::new(Whose { key: l.key.clone(), slots: self.slots.clone() }));
        // SAFETY: room and `Whose` outlive every call; this thread's run loop
        unsafe {
            dev.register_input_report_callback(room, ROOM as CFIndex, Some(report), std::ptr::from_ref(whose).cast_mut().cast());
            dev.schedule_with_run_loop(&self.run, self.mode);
        }
        Ok(Reading { entry, key: l.key.clone(), dev, room })
    }

    fn close(&self, r: &Reading) {
        // SAFETY: as it was registered, by the same thread; no callback after
        unsafe {
            r.dev.register_input_report_callback(r.room, ROOM as CFIndex, None, std::ptr::null_mut());
            r.dev.unschedule_from_run_loop(&self.run, self.mode);
        }
        r.dev.close(kIOHIDOptionsTypeNone);
    }

    fn look(&mut self) {
        let here = present(&self.manager);
        let gone = |entry: u64| !here.iter().any(|h| h.0 == entry);
        for k in (0..self.reading.len()).rev().filter(|&k| gone(self.reading[k].entry)).collect::<Vec<_>>() {
            let r = self.reading.remove(k);
            self.close(&r);
            if let Some(mut s) = self.slots() {
                s.gone(&r.key);
            }
        }
        for k in (0..self.shut.len()).rev().filter(|&k| gone(self.shut[k].0)).collect::<Vec<_>>() {
            let (_, key, _) = self.shut.remove(k);
            if let Some(mut s) = self.slots() {
                s.gone(&key);
            }
        }
        for (entry, l, dev) in &here {
            if self.reading.iter().any(|r| r.entry == *entry) || self.shut.iter().any(|(e, _, t)| e == entry && t.elapsed() < AGAIN) {
                continue;
            }
            self.shut.retain(|(e, ..)| e != entry);
            match self.read(*entry, l, dev) {
                Ok(r) => {
                    self.reading.push(r);
                    if let Some(mut s) = self.slots() {
                        s.opened(l.clone());
                    }
                }
                Err(e) => {
                    self.shut.push((*entry, l.key.clone(), Instant::now()));
                    if self.slots().is_some_and(|mut s| s.refused(l.clone())) {
                        crate::say(&format!("gamepad: a {} could not be opened over HID (IOKit {e:#x}: another program may hold it alone); the system's joystick list reads it, if it can", l.who()));
                    }
                }
            }
        }
    }

    fn run(&mut self, stop: &AtomicBool) {
        let mut looked: Option<Instant> = None;
        while !stop.load(Ordering::Relaxed) {
            if looked.is_none_or(|t| t.elapsed() >= LOOK) {
                self.look();
                looked = Some(Instant::now());
            }
            if CFRunLoop::run_in_mode(Some(self.mode), 0.1, false) == CFRunLoopRunResult::Finished {
                // nothing to wait on: not round and round
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        for r in &self.reading {
            self.close(r);
        }
    }
}

/// The PlayStation controllers present, read over HID.
pub struct Hid {
    slots: Arc<Mutex<Slots>>,
    stop: Arc<AtomicBool>,
    /// the keys `read` last gave, in its order (`rumble`'s places)
    order: Vec<String>,
    motors: Option<Shaker>,
}

impl Hid {
    pub fn start() -> Hid {
        let slots = Arc::new(Mutex::new(Slots::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let (s, e) = (slots.clone(), stop.clone());
        let run = move || match Reader::new(s) {
            Some(mut r) => r.run(&e),
            None => crate::say("gamepad: no HID controllers: no run loop"),
        };
        if let Err(e) = std::thread::Builder::new().name("hid pads".into()).spawn(run) {
            crate::say(&format!("gamepad: no HID controllers: {e}"));
        }
        Hid { slots, stop, order: Vec::new(), motors: None }
    }

    /// The controllers open for reading, in their keys' order (the same in
    /// every window), each with its last state (`Slots::read`).
    pub fn read(&mut self) -> Vec<Found> {
        let got = self.slots.lock().map(|mut s| s.read(Instant::now())).unwrap_or_default();
        self.order.clear();
        got.into_iter()
            .map(|(key, f)| {
                self.order.push(key);
                f
            })
            .collect()
    }

    /// The motors of the controller at place `k` in the last `read`'s list
    /// run as `m`, for at most `ms` (`Gamepads::rumble`).
    pub fn rumble(&mut self, k: usize, m: Motors, ms: u32) {
        let Some(key) = self.order.get(k) else { return };
        if self.motors.is_none() && m != Motors::OFF {
            self.motors = Shaker::start();
        }
        if let Some(s) = &self.motors {
            let _ = s.tx.send(Ask::Run(key.clone(), m, ms));
        }
    }

    /// Every motor this program set going stopped (the controllers a window
    /// reads changed).
    pub fn stop_motors(&mut self) {
        if let Some(s) = &self.motors {
            let _ = s.tx.send(Ask::Stop);
        }
    }

    /// Whether a controller with these USB ids would not open: gilrs's
    /// reading of it stays gilrs's.
    pub fn refused(&self, ids: (u16, u16)) -> bool {
        self.slots.lock().is_ok_and(|s| s.is_refused(ids))
    }
}

impl Drop for Hid {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// How long past its time a motor runs before the thread stops it itself
/// (the game stops it on time while its frames come).
const GRACE_MS: u64 = 100;

enum Ask {
    /// a controller's motors as they are to run, for at most this many ms
    Run(String, Motors, u32),
    Stop,
}

/// The thread that sets the controllers' motors, by `IOHIDDeviceSetReport`
/// with `rumble_report`'s bytes: a write can take milliseconds, on Bluetooth
/// more, and neither the game's frames nor its presses wait on it.
struct Shaker {
    tx: mpsc::Sender<Ask>,
    done: mpsc::Receiver<()>,
}

impl Shaker {
    fn start() -> Option<Shaker> {
        let (tx, rx) = mpsc::channel();
        let (ended, done) = mpsc::channel();
        std::thread::Builder::new()
            .name("hid motors".into())
            .spawn(move || {
                shake(&rx);
                let _ = ended.send(());
            })
            .map_err(|e| crate::say(&format!("gamepad: no thread for the motors: {e}")))
            .ok()?;
        Some(Shaker { tx, done })
    }
}

impl Drop for Shaker {
    /// Every motor stopped as the program ends (a quarter of a second at
    /// most).
    fn drop(&mut self) {
        let (gone, _) = mpsc::channel();
        drop(std::mem::replace(&mut self.tx, gone));
        let _ = self.done.recv_timeout(Duration::from_millis(250));
    }
}

/// A controller opened to be written to.
struct Motored {
    entry: u64,
    listed: Listed,
    dev: CFRetained<IOHIDDevice>,
    v2: bool,
    /// the next Bluetooth report's number
    seq: u8,
    /// what it was last told, and until when
    on: Motors,
    until: Option<Instant>,
    /// what its first write did was said
    said: bool,
}

/// A DualSense's firmware version (its feature report 0x20).
fn firmware(dev: &IOHIDDevice) -> Option<u16> {
    let mut buf = [0u8; 64];
    buf[0] = 0x20;
    let mut len = buf.len() as CFIndex;
    // SAFETY: a buffer and its length, both alive for the call
    let r = unsafe { dev.report(IOHIDReportType::Feature, 0x20, NonNull::new(buf.as_mut_ptr())?, NonNull::from(&mut len)) };
    if r == kIOReturnSuccess { dualsense_firmware(&buf[..(len.max(0) as usize).min(64)]) } else { None }
}

impl Motored {
    fn write(&mut self, m: Motors) {
        if m == self.on {
            return;
        }
        let mut r = rumble_report(self.listed.model, self.listed.bluetooth, m, self.seq, self.v2);
        self.seq = self.seq.wrapping_add(1);
        self.on = m;
        let Some(ptr) = NonNull::new(r.as_mut_ptr()) else { return };
        // SAFETY: the report's bytes, alive for the call (it is synchronous)
        let res = unsafe { self.dev.set_report(IOHIDReportType::Output, r[0] as CFIndex, ptr, r.len() as CFIndex) };
        if !self.said {
            self.said = true;
            let who = self.listed.who();
            crate::say(&if res == kIOReturnSuccess { format!("gamepad: the {who} rumbles over HID (report {:#04x}, {} bytes)", r[0], r.len()) } else { format!("gamepad: the {who} took no report of its motors (IOKit {res:#x})") });
        }
    }
}

/// The ones gone let go, the ones come opened (one that will not open is
/// tried again at the next look).
fn look_for_motors(open_now: &mut Vec<Motored>) {
    // a list of its own each time: this thread runs no run loop to keep one up
    let here = present(&manager());
    open_now.retain(|p| here.iter().any(|h| h.0 == p.entry));
    for (entry, listed, dev) in here {
        if open_now.iter().any(|p| p.entry == entry) {
            continue;
        }
        let Ok(dev) = open(&dev) else { continue };
        let v2 = listed.model != Model::DualSense || firmware(&dev).is_none_or(|v| v >= DUALSENSE_RUMBLE_V2);
        open_now.push(Motored { entry, listed, dev, v2, seq: 0, on: Motors::OFF, until: None, said: false });
    }
}

/// The motors' thread: each ask written to its controller, the motors
/// stopped when their time is up and at the end. The controllers are looked
/// through at an ask to run, at most once a second.
fn shake(rx: &mpsc::Receiver<Ask>) {
    let mut pads: Vec<Motored> = Vec::new();
    let mut looked: Option<Instant> = None;
    loop {
        let ask = match pads.iter().filter_map(|p| p.until).min() {
            Some(t) => match rx.recv_timeout(t.saturating_duration_since(Instant::now())) {
                Ok(a) => Some(a),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            },
            None => match rx.recv() {
                Ok(a) => Some(a),
                Err(_) => break,
            },
        };
        let now = Instant::now();
        for p in pads.iter_mut().filter(|p| p.until.is_some_and(|t| t <= now)) {
            p.write(Motors::OFF);
            p.until = None;
        }
        match ask {
            Some(Ask::Run(key, m, ms)) => {
                if m != Motors::OFF && looked.is_none_or(|t| now.duration_since(t) >= LOOK) {
                    look_for_motors(&mut pads);
                    looked = Some(now);
                }
                for p in pads.iter_mut().filter(|p| p.listed.key == key) {
                    p.write(m);
                    p.until = (m != Motors::OFF).then(|| now + Duration::from_millis(ms as u64 + GRACE_MS));
                }
            }
            Some(Ask::Stop) => {
                for p in &mut pads {
                    p.write(Motors::OFF);
                    p.until = None;
                }
            }
            None => {}
        }
    }
    for p in &mut pads {
        p.write(Motors::OFF);
    }
}
