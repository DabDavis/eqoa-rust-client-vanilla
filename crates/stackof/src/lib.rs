//! Another thread's calls, read from outside while it stands still: what a
//! freeze's report needs (the client's `freeze`) and `std::backtrace` cannot
//! give, which walks the thread that asks. The first freeze a player's client
//! wrote down (Live 7583) said which part of a frame it stood in and no more:
//! thousands of lines, and every graphics call among them.
//!
//! [`look`] stops the thread for as long as its stack takes to copy (well
//! under a millisecond), lets it go on, and reads the copy, so that nothing
//! here can fault or wait on a lock the thread holds:
//!
//! - on Windows the calls are followed from the innermost outwards by each
//!   module's own tables (`unwound`: the x64 unwind codes every function
//!   there has, the system's and the graphics drivers' too), read the way
//!   another program's memory is;
//! - where they lead no further, and on Linux from the start, the rest of the
//!   stack is scanned (`calls_in`): every word that points into a loaded
//!   module just behind a call instruction is a call it may come back to. One
//!   that has ended can still be among them, left in a part of the stack
//!   nothing has written over since: such a call is not [`Call::sure`].
//!
//! What comes out is a module's file name and an offset into it, no folder
//! and nothing off the stack itself: no name, no text, nothing of the
//! player's. The client's own offsets are named from the symbols its release
//! build keeps (tools/callnames.py); a Windows module's nearest exported name
//! is given beside its offset, since the system's modules differ from machine
//! to machine.
//!
//! Windows and Linux on x86-64; elsewhere [`look`] has nothing to say.

use std::time::Duration;

mod end;
pub use end::{End, Teller, What, on_end, refused};

/// How much of the stack is read, from its innermost end: all of it as a
/// rule (the client's main thread has 8 MB, its frames hold their state by
/// value), and [`LESS`] where there is no memory for that.
const MOST: usize = 8 << 20;
#[cfg_attr(not(windows), allow(dead_code))]
const LESS: usize = 256 << 10;
/// The most calls followed.
#[cfg_attr(not(windows), allow(dead_code))]
const DEEP: usize = 1000;

/// The program's own module in a [`Call`], whatever its file is called: a
/// player names that as they like, and it is theirs to know.
pub const SELF: &str = "self";

/// A call on a thread's stack: where it comes back to.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Call {
    /// The module's file name, with no folder; the program's own is [`SELF`].
    pub module: String,
    /// How far into the module as it is loaded.
    pub offset: u64,
    /// The module's nearest exported name before it, and how far past it.
    pub near: Option<(String, u64)>,
    /// How far up the stack it lies, in bytes; none where the thread is now.
    pub up: Option<u64>,
    /// It is under way; else it was found on the stack, and may have ended.
    pub sure: bool,
}

impl Call {
    /// Where it is: the module, how far into it, and the name near it.
    pub fn place(&self) -> String {
        let at = format!("{}+{:#x}", self.module, self.offset);
        match &self.near {
            Some((name, past)) => format!("{at} ({name}+{past:#x})"),
            None => at,
        }
    }
}

/// Its place, how far up the stack it lies, and a question mark where it is
/// not sure to be under way.
impl std::fmt::Display for Call {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self.up {
            Some(up) => write!(f, "{} @{up:#x}{}", self.place(), if self.sure { "" } else { " ?" }),
            None => write!(f, "{} now", self.place()),
        }
    }
}

/// What a look at a thread finds.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    /// Where it is now and the calls it may come back to, innermost first;
    /// empty where the system does not say (a Linux thread that is running).
    pub calls: Vec<Call>,
    /// The time it has spent on the processor since it began: two looks that
    /// differ by about the time between them are a thread that runs, two that
    /// do not differ one that waits.
    pub cpu: Option<Duration>,
    /// What the system says of it (Linux: its state, and where in the kernel
    /// it waits).
    pub state: Option<String>,
}

/// A thread, by the system's number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thread(pub u32);

impl Thread {
    /// The name its program or driver gave it, where the system keeps one
    /// (Rust's own threads have the name they were made with).
    pub fn name(self) -> Option<String> {
        os::name(self).filter(|n| !n.is_empty())
    }
}

/// The calling thread; none where a thread cannot be looked at.
pub fn this() -> Option<Thread> {
    os::this()
}

/// A look at `t`, a thread of this program other than the one that asks.
/// None where it cannot be looked at, or is gone.
pub fn look(t: Thread) -> Option<Seen> {
    if this() == Some(t) {
        return None;
    }
    os::look(t)
}

/// The calls under way on the thread that asks, innermost first, for the
/// report of a panic where a backtrace has no names (a Windows build away
/// from its symbols says `<unknown>` for every one of the client's own).
/// Empty where there is nothing it adds.
pub fn here() -> Vec<Call> {
    os::here()
}

/// A loaded module, by its place in memory.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
#[derive(Clone, Debug)]
struct Module {
    base: u64,
    end: u64,
    name: String,
}

impl Module {
    /// One at `base`, up to `end`; the one this function lies in is the
    /// program's own.
    #[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
    fn at(base: u64, end: u64, file: String) -> Module {
        let me = Module::at as *const () as u64;
        Module { base, end, name: if (base..end).contains(&me) { SELF.to_string() } else { file } }
    }
}

/// Fills a buffer from an address of this program; false where it cannot be
/// read whole.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
type Read<'a> = &'a mut dyn FnMut(u64, &mut [u8]) -> bool;

/// Whether an x86-64 instruction that ends with `before`, the eight bytes
/// ahead of an address, is a call: `call rel32`, with `to` telling whether
/// the place it goes to is one, or a call through a register or memory
/// (`FF /2`) whose length fits.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn is_call(before: &[u8; 8], to: impl Fn(i32) -> bool) -> bool {
    if before[3] == 0xE8 && to(i32::from_le_bytes([before[4], before[5], before[6], before[7]])) {
        return true;
    }
    (2..=7).any(|long| {
        let op = &before[8 - long..];
        if op[0] != 0xFF || (op[1] >> 3) & 7 != 2 {
            return false;
        }
        let (mode, low) = (op[1] >> 6, op[1] & 7);
        // the opcode and its ModRM, a SIB where the low bits say so, and the
        // displacement
        let sib = mode != 3 && low == 4;
        let disp = match mode {
            0 if low == 5 => 4,
            0 if sib && long > 2 && op[2] & 7 == 5 => 4,
            1 => 1,
            2 => 4,
            _ => 0,
        };
        long == 2 + sib as usize + disp
    })
}

/// The calls in `stack`, the bytes of a thread's stack from its innermost
/// end, `from` that many bytes up it: each word that points into one of
/// `modules` behind a call.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn calls_in(stack: &[u8], from: usize, modules: &[Module], read: Read) -> Vec<Call> {
    let mut out = Vec::new();
    for (k, w) in stack.chunks_exact(8).enumerate().skip(from.div_ceil(8)) {
        let at = u64::from_le_bytes(w.try_into().unwrap());
        let Some(m) = modules.iter().find(|m| at >= m.base + 8 && at < m.end) else { continue };
        let mut before = [0u8; 8];
        if !read(at - 8, &mut before) {
            continue;
        }
        let inside = |rel: i32| {
            let to = at.wrapping_add_signed(rel as i64);
            to >= m.base && to < m.end
        };
        if is_call(&before, inside) {
            out.push(Call { module: m.name.clone(), offset: at - m.base, near: None, up: Some(k as u64 * 8), sure: false });
        }
    }
    out
}

/// Where the thread is now, or a call under way comes back to.
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
fn place(at: u64, up: Option<u64>, modules: &[Module]) -> Option<Call> {
    let m = modules.iter().find(|m| at >= m.base && at < m.end)?;
    Some(Call { module: m.name.clone(), offset: at - m.base, near: None, up, sure: true })
}

/// A directory of a PE module's optional header, by its number: where it is
/// in the module and how long.
#[cfg_attr(not(windows), allow(dead_code))]
fn directory(base: u64, end: u64, number: u32, read: Read) -> Option<(u32, u32)> {
    let long = (end - base).min(u32::MAX as u64) as u32;
    let mut u32_at = |off: u32| {
        let mut b = [0u8; 4];
        (off < long.saturating_sub(4) && read(base + off as u64, &mut b)).then(|| u32::from_le_bytes(b))
    };
    let pe = u32_at(0x3C)?;
    let at = u32_at(pe.checked_add(24 + 112 + 8 * number)?)?;
    let size = u32_at(pe.checked_add(24 + 116 + 8 * number)?)?;
    (at != 0 && at.checked_add(size)? <= long).then_some((at, size))
}

/// A PE module's functions as its exception table has them: where each
/// begins, where it ends and where its unwind codes are.
#[cfg_attr(not(windows), allow(dead_code))]
fn functions(base: u64, end: u64, read: Read) -> Vec<[u32; 3]> {
    let Some((at, size)) = directory(base, end, 3, read).filter(|d| d.1 < 64 << 20) else { return Vec::new() };
    let mut table = vec![0u8; size as usize / 12 * 12];
    if !read(base + at as u64, &mut table) {
        return Vec::new();
    }
    let word = |b: &[u8]| u32::from_le_bytes(b.try_into().unwrap());
    table.chunks_exact(12).map(|f| [word(&f[..4]), word(&f[4..8]), word(&f[8..])]).collect()
}

/// An x64 thread's place, and the registers a function gives back to the one
/// that called it, by their number in an instruction ([`SP`] the stack's).
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Clone, Debug, PartialEq)]
struct Registers {
    pc: u64,
    all: [u64; 16],
}

#[cfg_attr(not(windows), allow(dead_code))]
const SP: usize = 4;

/// `r` taken from inside a function of the module at `base` to where it was
/// called, by what the function's unwind codes say its beginning did; none
/// where they do not say, or the stack (`word`: the word at an address) does
/// not reach. `innermost`: the thread is there now, not under a call.
#[cfg_attr(not(windows), allow(dead_code))]
fn step_out(r: &Registers, innermost: bool, base: u64, table: &[[u32; 3]], word: &dyn Fn(u64) -> Option<u64>, read: Read) -> Option<Registers> {
    let mut to = r.clone();
    // a call's return address may lie past its function's end: its last byte
    // does not
    let at = u32::try_from(r.pc - base).ok()? - !innermost as u32;
    let k = table.partition_point(|f| f[0] <= at);
    let Some(&function) = table.get(k.wrapping_sub(1)).filter(|f| at < f[1]) else {
        // a function that keeps nothing on the stack has no codes: it calls
        // nothing either
        if !innermost {
            return None;
        }
        to.pc = word(to.all[SP])?;
        to.all[SP] += 8;
        return Some(to);
    };
    let mut codes_at = function[2];
    let mut past = at - function[0];
    // the codes of the function, then of the ones it is a part of
    for _ in 0..32 {
        let mut head = [0u8; 4];
        if !read(base + codes_at as u64, &mut head) {
            return None;
        }
        let [flags, begins, count, frame] = head;
        let mut codes = [0u8; 2 * 256];
        let codes = &mut codes[..2 * count as usize];
        if !read(base + codes_at as u64 + 4, codes) {
            return None;
        }
        // what lies at a known place lies at it from where the stack's
        // pointer was past the beginning, or from the frame's own register
        let done = |off: u8| past >= begins as u32 || off as u32 <= past;
        let fixed = (frame & 15 != 0 && (past >= begins as u32 || (0..count as usize).any(|k| codes[2 * k + 1] & 15 == 3 && done(codes[2 * k]))))
            .then(|| to.all[(frame & 15) as usize].wrapping_sub(16 * (frame >> 4) as u64));
        let from = fixed.unwrap_or(to.all[SP]);
        let mut k = 0;
        while k < count as usize {
            let (off, op, of) = (codes[2 * k], codes[2 * k + 1] & 15, codes[2 * k + 1] >> 4);
            let short = |j: usize| codes.get(2 * j..2 * j + 2).map(|b| u16::from_le_bytes([b[0], b[1]]) as u64);
            let long = |j: usize| Some(short(j)? | short(j + 1)? << 16);
            let on = done(off);
            let sp = to.all[SP];
            k += match op {
                // a register pushed
                0 => {
                    if on {
                        to.all[of as usize] = word(sp)?;
                        to.all[SP] = sp + 8;
                    }
                    1
                }
                // room taken: a lot, a little
                1 => {
                    let (size, slots) = if of == 0 { (8 * short(k + 1)?, 2) } else { (long(k + 1)?, 3) };
                    to.all[SP] = sp + if on { size } else { 0 };
                    slots
                }
                2 => {
                    to.all[SP] = sp + if on { 8 * of as u64 + 8 } else { 0 };
                    1
                }
                // the frame's register set
                3 => {
                    if on {
                        to.all[SP] = fixed?;
                    }
                    1
                }
                // a register kept in the frame
                4 | 5 => {
                    let (size, slots) = if op == 4 { (8 * short(k + 1)?, 2) } else { (long(k + 1)?, 3) };
                    if on {
                        to.all[of as usize] = word(from.wrapping_add(size))?;
                    }
                    slots
                }
                // where the function ends, and the wide registers kept
                6 | 8 => 2,
                7 | 9 => 3,
                // a fault's own frame, which says where it was
                10 => {
                    let sp = sp + 8 * (of & 1) as u64;
                    (to.pc, to.all[SP]) = (word(sp)?, word(sp + 24)?);
                    return Some(to);
                }
                _ => return None,
            };
        }
        // a part of a longer function: what that one's beginning did, too
        if flags >> 3 & 4 == 0 {
            to.pc = word(to.all[SP])?;
            to.all[SP] += 8;
            return Some(to);
        }
        let mut whole = [0u8; 12];
        if !read(base + codes_at as u64 + 4 + 2 * (count as u64 + (count & 1) as u64), &mut whole) {
            return None;
        }
        codes_at = u32::from_le_bytes(whole[8..].try_into().unwrap());
        past = u32::MAX;
    }
    None
}

/// The calls of a thread at `r`, innermost first, followed through `stack`,
/// its bytes from the pointer on; and how far up it they lead, none where
/// that is the thread's beginning.
#[cfg_attr(not(windows), allow(dead_code))]
fn unwound(mut r: Registers, stack: &[u8], modules: &[Module], read: Read) -> (Vec<Call>, Option<usize>) {
    let bottom = r.all[SP];
    let word = |at: u64| {
        let k = usize::try_from(at.checked_sub(bottom)?).ok()?;
        Some(u64::from_le_bytes(stack.get(k..k.checked_add(8)?)?.try_into().unwrap()))
    };
    let mut tables: std::collections::HashMap<u64, Vec<[u32; 3]>> = Default::default();
    let mut calls: Vec<Call> = place(r.pc, None, modules).into_iter().collect();
    // called to where there is no code: nothing but the call itself lies on
    // the stack yet
    let nowhere = calls.is_empty();
    if nowhere {
        let Some(c) = word(bottom).and_then(|back| Some((back, place(back, Some(0), modules)?))) else { return (calls, Some(0)) };
        calls.push(c.1);
        (r.pc, r.all[SP]) = (c.0, bottom + 8);
    }
    for _ in 0..DEEP {
        let Some(m) = modules.iter().find(|m| r.pc >= m.base && r.pc < m.end) else { break };
        let table = tables.entry(m.base).or_insert_with(|| functions(m.base, m.end, read));
        let innermost = calls.len() == 1 && !nowhere;
        let Some(to) = step_out(&r, innermost, m.base, table, &word, read).filter(|to| to.all[SP] > r.all[SP]) else { break };
        // the first function of a thread was called from nowhere
        if to.pc == 0 {
            return (calls, None);
        }
        let Some(c) = place(to.pc, Some(to.all[SP] - 8 - bottom), modules) else { break };
        calls.push(c);
        r = to;
    }
    let up = r.all[SP].saturating_sub(bottom) as usize;
    (calls, Some(up))
}

/// A PE module's exported names by their place in it, lowest first; `end` is
/// how long the module is.
#[cfg_attr(not(windows), allow(dead_code))]
fn exports(base: u64, end: u64, read: Read) -> Vec<(u32, String)> {
    let Some((dir, size)) = directory(base, end, 0, read).filter(|d| (40..16 << 20).contains(&d.1)) else { return Vec::new() };
    // the directory, its tables and its names lie in one block
    let mut block = vec![0u8; size as usize];
    if !read(base + dir as u64, &mut block) {
        return Vec::new();
    }
    let inside = |rva: u32| rva.checked_sub(dir).map(|o| o as usize).filter(|&o| o < block.len());
    let word = |o: usize| block.get(o..o + 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
    let table = |o: usize| word(o).and_then(inside);
    let (Some(count), Some(places), Some(names), Some(orders)) = (word(24), table(28), table(32), table(36)) else { return Vec::new() };
    let mut out: Vec<(u32, String)> = (0..count.min(65536) as usize)
        .filter_map(|i| {
            let name = inside(word(names + 4 * i)?)?;
            let text = &block[name..];
            let text = &text[..text.iter().position(|&b| b == 0)?.min(80)];
            let order = block.get(orders + 2 * i..orders + 2 * i + 2)?;
            let rva = word(places + 4 * u16::from_le_bytes([order[0], order[1]]) as usize)?;
            // one that points back into the block is another module's
            (rva != 0 && inside(rva).is_none()).then(|| (rva, String::from_utf8_lossy(text).into_owned()))
        })
        .collect();
    out.sort();
    out
}

/// The name in `names` nearest before `offset`, and how far past it `offset`
/// is; none more than 64 KB off, which is some other function.
#[cfg_attr(not(windows), allow(dead_code))]
fn nearest(names: &[(u32, String)], offset: u64) -> Option<(String, u64)> {
    let k = names.partition_point(|&(rva, _)| rva as u64 <= offset);
    let (rva, name) = names.get(k.checked_sub(1)?)?;
    let past = offset - *rva as u64;
    (past < 64 << 10).then(|| (name.clone(), past))
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod os {
    use super::*;
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME, HANDLE, HMODULE, LocalFree};
    use windows_sys::Win32::System::Diagnostics::Debug::{CONTEXT, CONTEXT_CONTROL_AMD64, CONTEXT_INTEGER_AMD64, GetThreadContext, ReadProcessMemory, RtlCaptureStackBackTrace};
    use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
    use windows_sys::Win32::System::ProcessStatus::{K32EnumProcessModules, K32GetModuleBaseNameW, K32GetModuleInformation, MODULEINFO};
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId, GetThreadDescription, GetThreadTimes, OpenThread, ResumeThread, SuspendThread, THREAD_GET_CONTEXT, THREAD_QUERY_LIMITED_INFORMATION, THREAD_SUSPEND_RESUME};

    pub fn this() -> Option<Thread> {
        Some(Thread(unsafe { GetCurrentThreadId() }))
    }

    pub fn name(t: Thread) -> Option<String> {
        let mut at = std::ptr::null_mut();
        // SAFETY: a handle of its own, and the system's copy of the name,
        // ended by a zero and let go here
        unsafe {
            let h = OpenThread(THREAD_QUERY_LIMITED_INFORMATION, 0, t.0);
            if h.is_null() {
                return None;
            }
            let ok = GetThreadDescription(h, &mut at) >= 0 && !at.is_null();
            CloseHandle(h);
            if !ok {
                return None;
            }
            let long = (0..256).take_while(|&k| *at.add(k) != 0).count();
            let name = String::from_utf16_lossy(std::slice::from_raw_parts(at, long));
            LocalFree(at.cast());
            Some(name)
        }
    }

    /// Reads this program's own memory the way another's is read: what is not
    /// there is refused, never a fault.
    fn read(at: u64, out: &mut [u8]) -> bool {
        let mut got = 0;
        let ok = unsafe { ReadProcessMemory(GetCurrentProcess(), at as *const _, out.as_mut_ptr().cast(), out.len(), &mut got) };
        ok != 0 && got == out.len()
    }

    /// The registers' record: `GetThreadContext` refuses one that does not
    /// lie on 16 bytes, which windows-sys's type does not ask for.
    #[repr(C, align(16))]
    struct Record(CONTEXT);

    pub fn look(t: Thread) -> Option<Seen> {
        let h = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_LIMITED_INFORMATION, 0, t.0) };
        if h.is_null() {
            return None;
        }
        let seen = look_at(h);
        unsafe { CloseHandle(h) };
        seen
    }

    fn look_at(h: HANDLE) -> Option<Seen> {
        // everything made before the thread stops: from there until it goes
        // on nothing here may ask for memory or a lock, which it may hold
        let mut stack: Vec<u8> = Vec::new();
        if stack.try_reserve_exact(MOST).is_err() {
            stack.try_reserve_exact(LESS).ok()?;
        }
        let (to, room) = (stack.as_mut_ptr(), stack.capacity());
        let mut regs = Record(CONTEXT { ContextFlags: CONTEXT_CONTROL_AMD64 | CONTEXT_INTEGER_AMD64, ..Default::default() });
        let mut region = MEMORY_BASIC_INFORMATION::default();
        let mut got = 0usize;
        let ok = unsafe {
            if SuspendThread(h) == u32::MAX {
                return None;
            }
            let ok = GetThreadContext(h, &mut regs.0);
            let sp = regs.0.Rsp;
            // the stack's pages above the pointer, up to where it begins
            if ok != 0 && VirtualQuery(sp as *const _, &mut region, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
                let end = region.BaseAddress as u64 + region.RegionSize as u64;
                let long = (end.saturating_sub(sp) as usize).min(room);
                ReadProcessMemory(GetCurrentProcess(), sp as *const _, to.cast(), long, &mut got);
            }
            ResumeThread(h);
            ok
        };
        let cpu = cpu(h);
        if ok == 0 {
            return Some(Seen { cpu, ..Default::default() });
        }
        // what was read of it is there
        unsafe { stack.set_len(got.min(room)) };
        Some(Seen { calls: followed(&regs.0, &stack), cpu, state: None })
    }

    /// The calls of a thread at `c`, its stack's bytes from the pointer on in
    /// `stack`.
    fn followed(c: &CONTEXT, stack: &[u8]) -> Vec<Call> {
        let modules = modules();
        let all = [c.Rax, c.Rcx, c.Rdx, c.Rbx, c.Rsp, c.Rbp, c.Rsi, c.Rdi, c.R8, c.R9, c.R10, c.R11, c.R12, c.R13, c.R14, c.R15];
        let (mut calls, rest) = unwound(Registers { pc: c.Rip, all }, stack, &modules, &mut read);
        if let Some(up) = rest {
            calls.extend(calls_in(stack, up, &modules, &mut read));
        }
        named(&mut calls, &modules);
        calls
    }

    /// The calls a thread was in as its registers were `c`'s: one that stands
    /// where it cannot touch what lay on its stack then (`end`).
    pub fn calls_at(c: &CONTEXT) -> Vec<Call> {
        let mut stack: Vec<u8> = Vec::new();
        if stack.try_reserve_exact(MOST).is_err() && stack.try_reserve_exact(LESS).is_err() {
            return followed(c, &[]);
        }
        let mut region = MEMORY_BASIC_INFORMATION::default();
        let mut got = 0usize;
        unsafe {
            if VirtualQuery(c.Rsp as *const _, &mut region, size_of::<MEMORY_BASIC_INFORMATION>()) != 0 {
                let end = region.BaseAddress as u64 + region.RegionSize as u64;
                let long = (end.saturating_sub(c.Rsp) as usize).min(stack.capacity());
                ReadProcessMemory(GetCurrentProcess(), c.Rsp as *const _, stack.as_mut_ptr().cast(), long, &mut got);
            }
            // what was read of it is there
            stack.set_len(got.min(stack.capacity()));
        }
        followed(c, &stack)
    }

    /// The processor's time the thread has had.
    fn cpu(h: HANDLE) -> Option<Duration> {
        let mut t = [FILETIME::default(); 4];
        let [made, ended, kernel, user] = &mut t;
        if unsafe { GetThreadTimes(h, made, ended, kernel, user) } == 0 {
            return None;
        }
        // in hundreds of nanoseconds
        let of = |t: &FILETIME| (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64;
        Some(Duration::from_nanos((of(&t[2]) + of(&t[3])) * 100))
    }

    /// The program's modules, read out of its own list of them without the
    /// loader's lock.
    fn modules() -> Vec<Module> {
        let me = unsafe { GetCurrentProcess() };
        let mut all: Vec<HMODULE> = vec![std::ptr::null_mut(); 1024];
        let mut need = 0u32;
        let size = (all.len() * size_of::<HMODULE>()) as u32;
        if unsafe { K32EnumProcessModules(me, all.as_mut_ptr(), size, &mut need) } == 0 {
            return Vec::new();
        }
        all.truncate(need as usize / size_of::<HMODULE>());
        all.into_iter()
            .filter_map(|m| {
                let mut info = MODULEINFO::default();
                let mut name = [0u16; 128];
                let n = unsafe {
                    if K32GetModuleInformation(me, m, &mut info, size_of::<MODULEINFO>() as u32) == 0 {
                        return None;
                    }
                    K32GetModuleBaseNameW(me, m, name.as_mut_ptr(), name.len() as u32) as usize
                };
                let base = info.lpBaseOfDll as u64;
                let name = String::from_utf16_lossy(&name[..n.min(name.len())]);
                Some(Module::at(base, base + info.SizeOfImage as u64, if name.is_empty() { "?".into() } else { name }))
            })
            .collect()
    }

    /// Each call's nearest exported name, but the program's own, which has
    /// none.
    fn named(calls: &mut [Call], modules: &[Module]) {
        let mut names: std::collections::HashMap<String, Vec<(u32, String)>> = Default::default();
        for c in calls {
            let names = names.entry(c.module.clone()).or_insert_with(|| modules.iter().find(|m| m.name == c.module).map(|m| exports(m.base, m.end, &mut read)).unwrap_or_default());
            c.near = nearest(names, c.offset);
        }
    }

    pub fn here() -> Vec<Call> {
        let mut at = [std::ptr::null_mut(); 128];
        let n = unsafe { RtlCaptureStackBackTrace(1, at.len() as u32, at.as_mut_ptr(), std::ptr::null_mut()) } as usize;
        let modules = modules();
        let mut calls: Vec<Call> = at[..n.min(at.len())].iter().filter_map(|&a| place(a as u64, None, &modules)).collect();
        named(&mut calls, &modules);
        calls
    }
}

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod os {
    use super::*;
    use std::os::unix::fs::FileExt;

    pub fn this() -> Option<Thread> {
        Some(Thread(unsafe { libc::gettid() } as u32))
    }

    pub fn name(t: Thread) -> Option<String> {
        Some(std::fs::read_to_string(format!("/proc/self/task/{}/comm", t.0)).ok()?.trim_end().to_string())
    }

    pub fn look(t: Thread) -> Option<Seen> {
        let of = |what: &str| std::fs::read_to_string(format!("/proc/self/task/{}/{what}", t.0)).ok();
        // "running", or the system call it is in, its arguments, and last the
        // stack's pointer and where it is
        let call = of("syscall")?;
        let cpu = of("schedstat").and_then(|s| s.split(' ').next()?.parse().ok()).map(Duration::from_nanos);
        let state = of("stat").and_then(|s| Some(s.rsplit_once(") ")?.1.chars().next()?.to_string()));
        let waits = of("wchan").filter(|w| !w.is_empty() && w != "0");
        let state = state.map(|s| waits.map_or(s.clone(), |w| format!("{s}, {w}")));
        let mut words = call.trim().rsplit(' ').map(|w| w.strip_prefix("0x").and_then(|w| u64::from_str_radix(w, 16).ok()));
        let (Some(Some(pc)), Some(Some(sp))) = (words.next(), words.next()) else { return Some(Seen { calls: Vec::new(), cpu, state }) };
        let maps = std::fs::read_to_string("/proc/self/maps").ok()?;
        let mem = std::fs::File::open("/proc/self/mem").ok()?;
        let mut read = |at: u64, out: &mut [u8]| mem.read_exact_at(out, at).is_ok();
        let end = spans(&maps).find(|s| (s.0..s.1).contains(&sp)).map_or(sp, |s| s.1);
        let mut stack = vec![0u8; ((end - sp) as usize).min(MOST)];
        if !read(sp, &mut stack) {
            stack.clear();
        }
        let modules = modules(&maps);
        let mut calls: Vec<Call> = place(pc, None, &modules).into_iter().collect();
        calls.extend(calls_in(&stack, 0, &modules, &mut read));
        Some(Seen { calls, cpu, state })
    }

    /// The lines of `/proc/self/maps`: from, to, and the file.
    fn spans(maps: &str) -> impl Iterator<Item = (u64, u64, &str)> {
        maps.lines().filter_map(|l| {
            let (from, rest) = l.split_once('-')?;
            let (to, rest) = rest.split_once(' ')?;
            let file = rest.splitn(5, ' ').nth(4).map_or("", str::trim);
            Some((u64::from_str_radix(from, 16).ok()?, u64::from_str_radix(to, 16).ok()?, file))
        })
    }

    /// The files mapped in, each from its first line to its last.
    fn modules(maps: &str) -> Vec<Module> {
        let mut out: Vec<(u64, u64, &str)> = Vec::new();
        for (from, to, file) in spans(maps).filter(|s| s.2.starts_with('/')) {
            match out.last_mut() {
                Some((_, end, f)) if *f == file => *end = to,
                _ => out.push((from, to, file)),
            }
        }
        out.into_iter().map(|(from, to, file)| Module::at(from, to, file.rsplit('/').next().unwrap_or(file).to_string())).collect()
    }

    // a build here keeps its functions' names: a backtrace says them
    pub fn here() -> Vec<Call> {
        Vec::new()
    }
}

#[cfg(not(any(all(windows, target_arch = "x86_64"), all(target_os = "linux", target_arch = "x86_64"))))]
mod os {
    use super::*;

    pub fn this() -> Option<Thread> {
        None
    }

    pub fn name(_: Thread) -> Option<String> {
        None
    }

    pub fn look(_: Thread) -> Option<Seen> {
        None
    }

    pub fn here() -> Vec<Call> {
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A call is told by its bytes, each form at its own length; the controls
    /// are the same bytes with another operation (a jump, `FF /4`; a push,
    /// `FF /6`), a length that does not fit and a `call rel32` that leads out
    /// of the module.
    #[test]
    fn a_call_is_told_by_the_bytes_before() {
        let is = |tail: &[u8]| {
            let mut b = [0x90u8; 8];
            b[8 - tail.len()..].copy_from_slice(tail);
            is_call(&b, |rel| rel == 0x1234)
        };
        for (what, call) in [
            ("rel32", &[0xE8, 0x34, 0x12, 0, 0][..]),
            ("rax", &[0xFF, 0xD0]),
            ("r8", &[0x41, 0xFF, 0xD0]),
            ("[rax]", &[0xFF, 0x10]),
            ("[rsp]", &[0xFF, 0x14, 0x24]),
            ("[rax+8]", &[0xFF, 0x50, 0x08]),
            ("[rsp+8]", &[0xFF, 0x54, 0x24, 0x08]),
            ("[rip+x], an import", &[0xFF, 0x15, 1, 2, 3, 4]),
            ("[rax+x]", &[0xFF, 0x90, 1, 2, 3, 4]),
            ("[rsp+x]", &[0xFF, 0x94, 0x24, 1, 2, 3, 4]),
            ("[x+rax*8]", &[0xFF, 0x14, 0xC5, 1, 2, 3, 4]),
        ] {
            assert!(is(call), "call {what}");
        }
        for (what, other) in [
            ("a rel32 that leads out", &[0xE8, 0x35, 0x12, 0, 0][..]),
            ("jmp rax", &[0xFF, 0xE0]),
            ("push [rip+x]", &[0xFF, 0x35, 1, 2, 3, 4]),
            ("[rax+8] and a byte more", &[0xFF, 0x50, 0x08, 0x90]),
            ("[rip+x] cut short", &[0xFF, 0x15, 1, 2, 3]),
            ("nothing", &[]),
        ] {
            assert!(!is(other), "{what}");
        }
    }

    /// The words that point behind a call are the calls, with how far up they
    /// lie; the controls beside them are not: a word in no module, one behind
    /// no call, one whose bytes cannot be read.
    #[test]
    fn the_calls_on_a_stack() {
        let modules = [Module { base: 0x1000, end: 0x3000, name: "a.dll".into() }, Module { base: 0x9000, end: 0xA000, name: "b.dll".into() }];
        let mut code = |at: u64, out: &mut [u8]| {
            out.fill(0x90);
            match at + 8 {
                0x1100 | 0x9010 => out[6..].copy_from_slice(&[0xFF, 0xD0]),
                0x2000 => return false,
                _ => {}
            }
            true
        };
        let stack: Vec<u8> = [0x5000u64, 0x1100, 0x1200, 0x2000, 0x9010, 0].iter().flat_map(|w| w.to_le_bytes()).collect();
        let mut said = |from| calls_in(&stack, from, &modules, &mut code).iter().map(|c| c.to_string()).collect::<Vec<_>>();
        assert_eq!(said(0), ["a.dll+0x100 @0x8 ?", "b.dll+0x10 @0x20 ?"]);
        assert_eq!(said(9), ["b.dll+0x10 @0x20 ?"], "from a place on");
        assert_eq!(place(0x9004, None, &modules).unwrap().to_string(), "b.dll+0x4 now");
        assert_eq!(place(0x9004, Some(8), &modules).unwrap().to_string(), "b.dll+0x4 @0x8");
        assert_eq!(place(0x8000, None, &modules), None);
    }

    /// A module as Windows has it in memory: its header, a table of functions
    /// and their unwind codes.
    struct Fake {
        base: u64,
        bytes: Vec<u8>,
        /// where the next codes go, and the functions so far
        codes: usize,
        functions: Vec<[u32; 3]>,
    }

    impl Fake {
        const TABLE: usize = 0x400;

        fn new(base: u64) -> Fake {
            let mut bytes = vec![0u8; 0x8000];
            bytes[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
            Fake { base, bytes, codes: 0x1000, functions: Vec::new() }
        }

        /// A function at `from..to` whose beginning is `begins` long, with
        /// its codes (an offset, an operation and its number, and the words
        /// after it) and the part of a longer one it is.
        fn function(&mut self, from: u32, to: u32, begins: u8, frame: u8, codes: &[(u8, u8, u8, &[u16])], of: Option<usize>) -> usize {
            let at = self.codes;
            let mut c: Vec<u8> = Vec::new();
            for &(off, op, number, words) in codes {
                c.extend([off, op | number << 4]);
                c.extend(words.iter().flat_map(|w| w.to_le_bytes()));
            }
            let count = c.len() / 2;
            c.resize(count.next_multiple_of(2) * 2, 0);
            if let Some(k) = of {
                c.extend(self.functions[k].iter().flat_map(|w| w.to_le_bytes()));
            }
            self.bytes[at..at + 4].copy_from_slice(&[1 | if of.is_some() { 4 << 3 } else { 0 }, begins, count as u8, frame]);
            self.bytes[at + 4..at + 4 + c.len()].copy_from_slice(&c);
            self.codes = (at + 4 + c.len()).next_multiple_of(4);
            self.functions.push([from, to, at as u32]);
            let table: Vec<u8> = self.functions.iter().flatten().flat_map(|w| w.to_le_bytes()).collect();
            self.bytes[Fake::TABLE..Fake::TABLE + table.len()].copy_from_slice(&table);
            let dir = 0x80 + 24 + 112 + 8 * 3;
            self.bytes[dir..dir + 4].copy_from_slice(&(Fake::TABLE as u32).to_le_bytes());
            self.bytes[dir + 4..dir + 8].copy_from_slice(&(table.len() as u32).to_le_bytes());
            self.functions.len() - 1
        }

        fn read(&self) -> impl FnMut(u64, &mut [u8]) -> bool + '_ {
            |at, out| {
                let Some(from) = at.checked_sub(self.base).map(|o| o as usize) else { return false };
                let Some(b) = self.bytes.get(from..from + out.len()) else { return false };
                out.copy_from_slice(b);
                true
            }
        }
    }

    /// The calls followed by the codes, each kind of them: the innermost
    /// function keeps nothing on the stack, the next pushed registers and
    /// took a little room, one took a lot (both ways it is written), one
    /// keeps its frame in a register that the ones it called had to give
    /// back, one is a later part of a longer one. What lies about in their
    /// room, a call that ended among it, is not in the way. The control: with
    /// one function's codes gone it stops there, and says how far it came.
    #[test]
    fn the_calls_followed_by_the_codes() {
        const BASE: u64 = 0x7FF0_0000_0000;
        const STACK: u64 = 0x50_0000;
        let mut m = Fake::new(BASE);
        // pushes rbx and rbp, takes 0x20
        let _ = m.function(0x100, 0x180, 6, 0, &[(6, 2, 3, &[]), (2, 0, 5, &[]), (1, 0, 3, &[])], None);
        // takes 0x1000 (in eights), keeps rsi in it at 0x40
        let _ = m.function(0x200, 0x300, 15, 0, &[(15, 4, 6, &[8]), (7, 1, 0, &[0x200])], None);
        // the frame in rbp, 0x20 into it: pushes rbp, takes 0x30, sets it;
        // then moves the stack's pointer as it likes
        let _ = m.function(0x300, 0x400, 10, 5 | 2 << 4, &[(10, 3, 0, &[]), (5, 2, 5, &[]), (1, 0, 5, &[])], None);
        // takes 0x90000 (in bytes); its end told by a code of the second version
        let long = m.function(0x500, 0x600, 9, 0, &[(4, 6, 1, &[0]), (9, 1, 1, &[0, 9]), (2, 0, 7, &[])], None);
        // a part of that one, which pushed r12 more
        let _ = m.function(0x700, 0x780, 2, 0, &[(2, 0, 12, &[])], Some(long));
        // the thread's first
        let _ = m.function(0x800, 0x880, 4, 0, &[(4, 2, 4, &[])], None);

        // the stack, from the outermost inwards
        let mut stack = vec![0xAAu8; 0xA0000];
        let mut sp = STACK + stack.len() as u64 - 0x40;
        let mut want = Vec::new();
        let mut put = |at: u64, v: u64| stack[(at - STACK) as usize..][..8].copy_from_slice(&v.to_le_bytes());
        put(sp, 0); // called from nowhere
        sp -= 0x28;
        let call = |sp: &mut u64, back: u64, want: &mut Vec<(u64, u64)>, put: &mut dyn FnMut(u64, u64)| {
            *sp -= 8;
            put(*sp, BASE + back);
            want.push((back, *sp));
        };
        call(&mut sp, 0x840, &mut want, &mut put);
        sp -= 8 + 0x90000 + 8; // rdi, the room, r12
        call(&mut sp, 0x740, &mut want, &mut put);
        sp -= 8; // rbp
        put(sp, 0x1111);
        sp -= 0x30;
        let frame = sp + 0x20;
        sp -= 0x500; // moved as it likes
        // its own last byte is the call: the address after it is past it
        call(&mut sp, 0x400, &mut want, &mut put);
        sp -= 0x1000;
        put(sp + 0x40, 0x2222); // its caller's rsi
        put(sp + 0x100, BASE + 0x740); // a call that ended
        call(&mut sp, 0x2F0, &mut want, &mut put);
        sp -= 8;
        put(sp, 0x3333); // rbx
        sp -= 8;
        put(sp, frame); // rbp, the frame of the one two calls out
        sp -= 0x20;
        call(&mut sp, 0x150, &mut want, &mut put);
        want.reverse();

        let modules = [Module { base: BASE, end: BASE + m.bytes.len() as u64, name: "a.dll".into() }];
        let mut all = [0u64; 16];
        all[SP] = sp;
        let r = Registers { pc: BASE + 0x900, all };
        let from = (sp - STACK) as usize;
        let (calls, rest) = unwound(r.clone(), &stack[from..], &modules, &mut m.read());
        let said: Vec<(u64, u64)> = calls[1..].iter().map(|c| (c.offset, c.up.unwrap() + sp)).collect();
        assert_eq!((calls[0].offset, calls[0].up), (0x900, None));
        assert_eq!(said, want);
        assert_eq!(rest, None, "to the thread's beginning");
        assert!(calls.iter().all(|c| c.sure));

        // stopped in a beginning, before the room is taken: only what was
        // pushed is there
        let mut early = [0u64; 16];
        early[SP] = STACK;
        let mut small = vec![0u8; 0x100];
        small[..8].copy_from_slice(&0x3333u64.to_le_bytes());
        small[8..16].copy_from_slice(&(BASE + 0x840).to_le_bytes());
        let (calls, _) = unwound(Registers { pc: BASE + 0x101, all: early }, &small, &modules, &mut m.read());
        assert_eq!(calls.iter().map(|c| (c.offset, c.up)).collect::<Vec<_>>(), [(0x101, None), (0x840, Some(8))]);

        // the control: the function in the middle has no codes
        m.functions[1] = [0x1F0, 0x1F1, 0];
        m.function(0x900, 0x901, 0, 0, &[], None);
        let (calls, rest) = unwound(Registers { pc: BASE + 0xA00, ..r }, &stack[from..], &modules, &mut m.read());
        assert_eq!(calls.len(), 3, "{calls:?}");
        assert_eq!(rest, Some((want[1].1 + 8 - sp) as usize));
    }

    /// An offset's name is the nearest export before it, and none one too far
    /// off or before the first.
    #[test]
    fn the_nearest_name() {
        let names = [(0x100, "one".to_string()), (0x200, "two".to_string())];
        assert_eq!(nearest(&names, 0x1F0), Some(("one".into(), 0xF0)));
        assert_eq!(nearest(&names, 0x200), Some(("two".into(), 0)));
        assert_eq!(nearest(&names, 0xFF), None);
        assert_eq!(nearest(&names, 0x200 + (64 << 10)), None);
    }

    #[cfg(any(all(windows, target_arch = "x86_64"), all(target_os = "linux", target_arch = "x86_64")))]
    mod live {
        use super::super::*;
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
        use std::sync::mpsc;

        /// The calls the thread itself says it is in, before it waits.
        static SAID: std::sync::Mutex<Vec<Call>> = std::sync::Mutex::new(Vec::new());

        #[inline(never)]
        fn say_them() {
            *SAID.lock().unwrap() = here();
        }

        #[inline(never)]
        fn innermost(rx: &mpsc::Receiver<()>) -> u32 {
            say_them();
            rx.recv().map_or(1, |()| 2)
        }

        #[inline(never)]
        fn middle(rx: &mpsc::Receiver<()>) -> u32 {
            std::hint::black_box(innermost(rx)) + 1
        }

        #[inline(never)]
        fn outermost(rx: &mpsc::Receiver<()>) -> u32 {
            std::hint::black_box(middle(rx)) + 1
        }

        /// Where a function of this program is, as a call would say it.
        fn offset_of(f: usize) -> u64 {
            f as u64 - this_module_base()
        }

        #[cfg(windows)]
        fn this_module_base() -> u64 {
            use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};
            let mut r = MEMORY_BASIC_INFORMATION::default();
            unsafe { VirtualQuery(innermost as *const () as *const _, &mut r, size_of::<MEMORY_BASIC_INFORMATION>()) };
            r.AllocationBase as u64
        }

        #[cfg(target_os = "linux")]
        fn this_module_base() -> u64 {
            let exe = std::env::current_exe().unwrap();
            let maps = std::fs::read_to_string("/proc/self/maps").unwrap();
            let line = maps.lines().find(|l| l.ends_with(exe.to_str().unwrap())).unwrap();
            u64::from_str_radix(line.split('-').next().unwrap(), 16).unwrap()
        }

        /// A thread that waits three calls deep is seen in all three, the
        /// innermost first, somewhere in the system, and with no time spent
        /// between two looks; it goes on afterwards as if nothing had been.
        #[test]
        fn a_thread_that_waits_is_seen_where_it_waits() {
            static WHO: AtomicU32 = AtomicU32::new(0);
            let (tx, rx) = mpsc::channel();
            let t = std::thread::spawn(move || {
                WHO.store(this().unwrap().0, Ordering::SeqCst);
                outermost(&rx)
            });
            while WHO.load(Ordering::SeqCst) == 0 {
                std::thread::yield_now();
            }
            std::thread::sleep(Duration::from_millis(100));
            let who = Thread(WHO.load(Ordering::SeqCst));
            let seen = look(who).expect("a look");
            let said: Vec<String> = seen.calls.iter().map(|c| c.to_string()).collect();
            println!("{} calls, cpu {:?}, state {:?}:\n{}", said.len(), seen.cpu, seen.state, said.join("\n"));
            let three = [innermost as *const () as usize, middle as *const () as usize, outermost as *const () as usize].map(offset_of);
            let lies_in = |c: &Call, from: u64| {
                // its bytes: up to the next of these, which may lie close
                let to = three.iter().copied().chain([offset_of(say_them as *const () as usize)]).filter(|&n| n > from).min().unwrap_or(u64::MAX).min(from + 0x200);
                c.module == SELF && (from..to).contains(&c.offset)
            };
            let ups = three.map(|from| {
                let c = seen.calls.iter().find(|c| c.up.is_some() && lies_in(c, from));
                c.unwrap_or_else(|| panic!("no call back into {from:#x}")).up.unwrap()
            });
            assert!(ups[0] < ups[1] && ups[1] < ups[2], "innermost first: {ups:x?}");
            assert!(seen.calls[0].up.is_none(), "where it is now comes first");
            // the program's file is not named, only the system's are
            let file = std::env::current_exe().unwrap();
            let file = file.file_name().unwrap().to_str().unwrap();
            assert!(seen.calls.iter().all(|c| c.module != file), "{file}");
            assert!(seen.calls.iter().any(|c| c.module != SELF));
            // on Windows they are followed to the thread's beginning, and are
            // the calls the system itself says, from the middle one on
            if cfg!(windows) {
                assert!(seen.calls.iter().all(|c| c.sure), "each one under way");
                let from_the_middle = |calls: &[Call]| calls.iter().skip_while(|c| !lies_in(c, three[1])).map(|c| (c.module.clone(), c.offset)).collect::<Vec<_>>();
                let own = SAID.lock().unwrap().clone();
                println!("it says itself:\n{}", own.iter().map(|c| c.place()).collect::<Vec<_>>().join("\n"));
                assert!(from_the_middle(&own).len() > 3);
                assert_eq!(from_the_middle(&seen.calls), from_the_middle(&own));
            }
            // it waits: no processor's time between two looks
            std::thread::sleep(Duration::from_millis(300));
            let again = look(who).expect("a second look");
            let spent = again.cpu.unwrap() - seen.cpu.unwrap();
            assert!(spent < Duration::from_millis(100), "it waited, and spent {spent:?}");
            // and it goes on
            tx.send(()).unwrap();
            assert_eq!(t.join().unwrap(), 4);
            assert_eq!(look(this().unwrap()), None, "never the thread that asks");
        }

        /// A thread that runs in circles has spent the time between two looks;
        /// a hundred looks at it leave it running.
        #[test]
        fn a_thread_that_runs_is_told_from_one_that_waits() {
            static WHO: AtomicU32 = AtomicU32::new(0);
            static STOP: AtomicBool = AtomicBool::new(false);
            #[inline(never)]
            fn circles() -> u64 {
                let mut n = 0u64;
                while !STOP.load(Ordering::Relaxed) {
                    n = std::hint::black_box(n + 1);
                }
                n
            }
            let t = std::thread::spawn(|| {
                WHO.store(this().unwrap().0, Ordering::SeqCst);
                circles()
            });
            while WHO.load(Ordering::SeqCst) == 0 {
                std::thread::yield_now();
            }
            let who = Thread(WHO.load(Ordering::SeqCst));
            let first = look(who).unwrap().cpu.unwrap();
            let began = std::time::Instant::now();
            for _ in 0..100 {
                look(who).expect("a look");
            }
            println!("a look took {:?}", began.elapsed() / 100);
            std::thread::sleep(Duration::from_millis(500));
            let spent = look(who).unwrap().cpu.unwrap() - first;
            STOP.store(true, Ordering::SeqCst);
            assert!(t.join().unwrap() > 0);
            assert!(spent > Duration::from_millis(150), "it ran, and spent {spent:?}");
        }

        /// The system's own functions are named on Windows, by their modules'
        /// export tables.
        #[cfg(windows)]
        #[test]
        fn the_system_says_its_names() {
            use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
            let m = unsafe { GetModuleHandleA(c"kernel32.dll".as_ptr().cast()) } as u64;
            let mut read = |at: u64, out: &mut [u8]| {
                unsafe { std::ptr::copy_nonoverlapping(at as *const u8, out.as_mut_ptr(), out.len()) };
                true
            };
            let size = {
                let mut b = [0u8; 4];
                read(m + 0x3C, &mut b);
                let pe = u32::from_le_bytes(b) as u64;
                read(m + pe + 24 + 56, &mut b);
                u32::from_le_bytes(b) as u64
            };
            let names = exports(m, m + size, &mut read);
            assert!(names.len() > 500, "{} names", names.len());
            let at = unsafe { GetProcAddress(m as _, c"GetTickCount64".as_ptr().cast()) }.unwrap() as usize as u64;
            if (m..m + size).contains(&at) {
                assert_eq!(nearest(&names, at - m), Some(("GetTickCount64".into(), 0)));
            }
            assert!(!here().is_empty(), "the calls of the thread that asks");
        }
    }
}
