//! What ends the program where no panic is: a fault, as a rule an access
//! violation in the graphics driver's code, or memory the system refused. The
//! window is gone at once and nothing is left to look at (Live petition 8318:
//! two of a player's four windows, a quarter of an hour apart, and no crash
//! report of either).
//!
//! The thread it happens to may have no stack left, may hold the heap's lock,
//! and has no memory where that was refused. So nothing is asked of it: what
//! happened is handed to a thread made ready for it ([`on_end`]), which looks
//! where the other one was and says so, while that one waits (`most`, no
//! longer: a window that hangs is worse than one that closes without a word).
//! Then all goes on as it would have.
//!
//! It is told as it happens, before anything can say whether some part of the
//! program expected it and goes on: a fault under one of the window's own
//! callbacks may never reach the system's last question
//! (`SetUnhandledExceptionFilter`), and Rust ends the program over refused
//! memory with no question at all. One the program does go on from is taken
//! back: its thread is seen out of the place it happened at ([`After`]), which
//! a thread the system is ending never is, however long that takes (its own
//! report of the program can take many seconds). After [`EXPECTED`] of a kind
//! that kind is told no more as it happens.
//!
//! Windows on x86-64; elsewhere [`on_end`] does nothing.

use crate::{Call, Thread};
use std::time::Duration;

/// How often the thread it happened to is looked at after it was told.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
const LOOKS: Duration = Duration::from_millis(500);
/// So many the program went on from, and that kind is told no more as it
/// happens.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
const EXPECTED: u32 = 3;
/// Held for the telling where memory was refused.
#[cfg_attr(not(all(windows, target_arch = "x86_64")), allow(dead_code))]
const RESERVE: usize = 8 << 20;

/// What ends the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What {
    /// The system's code for a fault (0xc0000005, an access violation), and
    /// what an access violation was doing, at which address.
    Fault { code: u32, access: Option<(&'static str, u64)> },
    /// So many bytes asked for, and refused.
    Refused(usize),
}

/// What ends the program, and where.
#[derive(Clone, Debug, PartialEq)]
pub struct End {
    pub what: What,
    /// The thread it happened to.
    pub thread: Thread,
    /// Where that one was and the calls it was in, innermost first.
    pub calls: Vec<Call>,
}

/// What the faults are called; the rest are their code alone.
fn named(code: u32) -> Option<&'static str> {
    Some(match code {
        0xC000_0005 => "access violation",
        0xC000_0006 => "a file's page could not be read",
        0xC000_001D => "illegal instruction",
        0xC000_0094 => "division by zero",
        0xC000_0096 => "privileged instruction",
        0xC000_00FD => "stack overflow",
        0xC000_0374 => "heap corruption",
        0xC000_041D => "a fault in a window's callback",
        0x8000_0003 => "breakpoint",
        _ => return None,
    })
}

/// "fault 0xc0000005 (access violation), reading 0x8, in
/// nvoglv64.dll+0x1234"; "229376 bytes of memory refused".
impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        let (code, access) = match self.what {
            What::Refused(bytes) => return write!(f, "{bytes} bytes of memory refused"),
            What::Fault { code, access } => (code, access),
        };
        write!(f, "fault {code:#010x}")?;
        if let Some(n) = named(code) {
            write!(f, " ({n})")?;
        }
        if let Some((did, at)) = access {
            write!(f, ", {did} {at:#x}")?;
        }
        match self.calls.first() {
            Some(c) if c.up.is_none() => write!(f, ", in {}", c.place()),
            // (a call through a pointer that leads nowhere)
            Some(c) => write!(f, ", outside every module, called from {}", c.place()),
            None => Ok(()),
        }
    }
}

/// Who is told.
#[derive(Clone, Copy)]
pub struct Teller {
    /// The program ends, unless some part of it expected this.
    pub told: fn(&End),
    /// It goes on: what was told last was expected.
    pub goes_on: fn(),
}

/// From now on `to` is told of what ends the program, on a thread of its own
/// that is ready from now; the thread it happened to waits for it, `most` at
/// the longest. Once a run.
pub fn on_end(to: Teller, most: Duration) {
    os::on_end(to, most)
}

/// An allocator was refused `bytes`: told as a fault is, before the program
/// learns of it. Asks for no memory.
pub fn refused(bytes: usize) {
    os::refused(bytes)
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod os {
    use super::*;
    use std::ptr::{null, null_mut};
    use std::sync::atomic::{AtomicPtr, AtomicU32, Ordering::SeqCst};
    use std::sync::{Once, OnceLock};
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
    use windows_sys::Win32::System::Diagnostics::Debug::{
        AddVectoredExceptionHandler, CONTEXT, CONTEXT_CONTROL_AMD64, EXCEPTION_POINTERS, EXCEPTION_RECORD, GetThreadContext, RtlCaptureContext, SetUnhandledExceptionFilter,
    };
    use windows_sys::Win32::System::Threading::{
        GetCurrentThreadId, OpenThread, ResumeThread, Sleep, SuspendThread, THREAD_GET_CONTEXT, THREAD_SUSPEND_RESUME, THREAD_SYNCHRONIZE, WaitForSingleObject,
    };

    /// Not handled here: the system goes on with a fault as if this were not
    /// there (EXCEPTION_CONTINUE_SEARCH).
    const SEARCH_ON: i32 = 0;

    /// What a thread asks to have told: it lies on that thread's stack, which
    /// waits until it is.
    struct Asked {
        fault: *const EXCEPTION_RECORD,
        at: *const CONTEXT,
        refused: usize,
    }

    /// The thread that tells, and its number.
    static TELLS: OnceLock<std::thread::Thread> = OnceLock::new();
    static TELLS_ID: AtomicU32 = AtomicU32::new(0);
    /// The longest a thread waits for it, in ms.
    static MOST: AtomicU32 = AtomicU32::new(0);
    /// Whose end is being told, or was and may yet be gone on from; 0, none.
    static WHOSE: AtomicU32 = AtomicU32::new(0);
    static ASKED: AtomicPtr<Asked> = AtomicPtr::new(null_mut());
    /// How many were told so far.
    static TOLD: AtomicU32 = AtomicU32::new(0);
    /// How many the program went on from: faults, memory.
    static WENT_ON: [AtomicU32; 2] = [AtomicU32::new(0), AtomicU32::new(0)];

    pub fn on_end(to: Teller, most: Duration) {
        static ONCE: Once = Once::new();
        ONCE.call_once(|| {
            MOST.store(most.as_millis().min(60_000) as u32, SeqCst);
            let Ok(t) = std::thread::Builder::new().name("last words".into()).spawn(move || tells(to)) else { return };
            let _ = TELLS.set(t.thread().clone());
            // SAFETY: two functions that are there for as long as the program
            unsafe {
                // after every other: one that puts a fault right comes first
                AddVectoredExceptionHandler(0, Some(as_it_happens));
                SetUnhandledExceptionFilter(Some(at_the_last));
            }
        });
    }

    fn tells(to: Teller) {
        TELLS_ID.store(unsafe { GetCurrentThreadId() }, SeqCst);
        // written to, so that it is the program's own from now
        let mut reserve = Some(vec![1u8; RESERVE]);
        loop {
            let a = ASKED.swap(null_mut(), SeqCst);
            if a.is_null() {
                std::thread::park();
                continue;
            }
            // SAFETY: it and what it points at lie on the stack of a thread
            // that waits (`tell`) until `TOLD` moves
            let (end, sp) = unsafe {
                let (a, at) = (&*a, &*(*a).at);
                if a.fault.is_null() {
                    reserve = None;
                }
                (End { what: what(a), thread: Thread(WHOSE.load(SeqCst)), calls: crate::os::calls_at(at) }, at.Rsp)
            };
            let h = unsafe { OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_SYNCHRONIZE, 0, end.thread.0) };
            (to.told)(&end);
            TOLD.fetch_add(1, SeqCst);
            let after = loop {
                std::thread::sleep(LOOKS);
                match after(h, sp) {
                    After::There => {}
                    a => break a,
                }
            };
            unsafe { CloseHandle(h) };
            let memory = matches!(end.what, What::Refused(_));
            // a thread the program lost to a fault is told whatever becomes
            // of the rest
            if after == After::Out || memory {
                (to.goes_on)();
                WENT_ON[memory as usize].fetch_add(1, SeqCst);
            }
            if reserve.is_none() {
                let mut again = Vec::new();
                if again.try_reserve_exact(RESERVE).is_ok() {
                    again.resize(RESERVE, 1);
                    reserve = Some(again);
                }
            }
            WHOSE.store(0, SeqCst);
        }
    }

    /// SAFETY: `a`'s pointers are none, or good.
    unsafe fn what(a: &Asked) -> What {
        let Some(r) = (unsafe { a.fault.as_ref() }) else { return What::Refused(a.refused) };
        let code = r.ExceptionCode as u32;
        let access = (code == 0xC000_0005 && r.NumberParameters >= 2).then(|| {
            let did = match r.ExceptionInformation[0] {
                0 => "reading",
                1 => "writing",
                _ => "running",
            };
            (did, r.ExceptionInformation[1] as u64)
        });
        What::Fault { code, access }
    }

    /// What became of a thread.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum After {
        /// Still under the place it happened at: the system is asking what is
        /// to be done, or ends the program.
        There,
        /// Out of it: something expected this.
        Out,
        /// Ended by itself.
        Gone,
    }

    /// `sp`: where its stack was as it happened. The system's own calls about
    /// it, and what they call, lie below.
    fn after(h: HANDLE, sp: u64) -> After {
        // the registers' record lies on 16 bytes (`crate::os::Record`)
        #[repr(C, align(16))]
        struct Record(CONTEXT);
        if h.is_null() || unsafe { WaitForSingleObject(h, 0) } == WAIT_OBJECT_0 {
            return After::Gone;
        }
        let mut c = Record(CONTEXT { ContextFlags: CONTEXT_CONTROL_AMD64, ..Default::default() });
        unsafe {
            if SuspendThread(h) == u32::MAX {
                return After::There;
            }
            let ok = GetThreadContext(h, &mut c.0);
            ResumeThread(h);
            if ok != 0 && c.0.Rsp > sp { After::Out } else { After::There }
        }
    }

    /// Hands `a` over and waits until it is told. Asks for no memory and no
    /// lock: the thread may have neither to give.
    fn tell(a: &Asked) {
        let me = unsafe { GetCurrentThreadId() };
        // the teller's own is nobody's to tell
        if me == TELLS_ID.load(SeqCst) {
            return;
        }
        let Some(teller) = TELLS.get() else { return };
        let told = TOLD.load(SeqCst);
        match WHOSE.compare_exchange(0, me, SeqCst, SeqCst) {
            Ok(_) => {
                ASKED.store((a as *const Asked).cast_mut(), SeqCst);
                teller.unpark();
            }
            // this one's own: told as it happened, and now asked about for the
            // last time, or the memory it asked for next refused as well
            Err(whose) if whose == me => return,
            // another's: the program ends with whichever gives up first, so
            // this one waits as well
            Err(_) => {}
        }
        let mut left = MOST.load(SeqCst);
        while TOLD.load(SeqCst) == told && left > 0 {
            let step = left.min(5);
            unsafe { Sleep(step) };
            left -= step;
        }
    }

    /// Every exception comes by here first, the ones that are no fault too (a
    /// panic's unwinding, a C++ library's): those are none of this.
    unsafe extern "system" fn as_it_happens(p: *mut EXCEPTION_POINTERS) -> i32 {
        if let Some(p) = unsafe { p.as_ref() }
            && named(unsafe { (*p.ExceptionRecord).ExceptionCode } as u32).is_some()
            && WENT_ON[0].load(SeqCst) < EXPECTED
        {
            tell(&Asked { fault: p.ExceptionRecord, at: p.ContextRecord, refused: 0 });
        }
        SEARCH_ON
    }

    /// What nothing in the program handled: it ends after this.
    unsafe extern "system" fn at_the_last(p: *const EXCEPTION_POINTERS) -> i32 {
        if let Some(p) = unsafe { p.as_ref() } {
            tell(&Asked { fault: p.ExceptionRecord, at: p.ContextRecord, refused: 0 });
        }
        SEARCH_ON
    }

    #[inline(never)]
    pub fn refused(bytes: usize) {
        if WENT_ON[1].load(SeqCst) >= EXPECTED || TELLS.get().is_none() {
            return;
        }
        #[repr(C, align(16))]
        struct Record(CONTEXT);
        let mut c = Record(CONTEXT::default());
        unsafe { RtlCaptureContext(&mut c.0) };
        tell(&Asked { fault: null(), at: &c.0, refused: bytes });
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
mod os {
    use super::*;

    pub fn on_end(_: Teller, _: Duration) {}
    pub fn refused(_: usize) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_end_in_words() {
        let at = |module: &str, offset, up| Call { module: module.into(), offset, near: None, up, sure: true };
        let mut e = End { what: What::Fault { code: 0xC000_0005, access: Some(("reading", 8)) }, thread: Thread(7), calls: vec![at("nvoglv64.dll", 0x1234, None)] };
        assert_eq!(e.to_string(), "fault 0xc0000005 (access violation), reading 0x8, in nvoglv64.dll+0x1234");
        e.calls[0].up = Some(0);
        e.what = What::Fault { code: 0xC000_0005, access: Some(("running", 0)) };
        assert_eq!(e.to_string(), "fault 0xc0000005 (access violation), running 0x0, outside every module, called from nvoglv64.dll+0x1234");
        e.what = What::Refused(229376);
        assert_eq!(e.to_string(), "229376 bytes of memory refused");
        e.calls.clear();
        e.what = What::Fault { code: 0xE000_0001, access: None };
        assert_eq!(e.to_string(), "fault 0xe0000001");
    }

    /// Real ones, each in a program of its own (this one, started again with
    /// `STACKOF_END` naming what happens to it), which writes what it is told
    /// and ends as it would have.
    #[cfg(all(windows, target_arch = "x86_64"))]
    mod real {
        use super::super::*;
        use std::process::Command;
        use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};
        use windows_sys::Win32::System::Diagnostics::Debug::{SEM_FAILCRITICALERRORS, SEM_NOGPFAULTERRORBOX, SetErrorMode};

        fn file() -> std::path::PathBuf {
            std::env::var_os("STACKOF_END_FILE").expect("the file's name").into()
        }

        /// The thread it happens to.
        static IT: AtomicU32 = AtomicU32::new(0);

        fn told(e: &End) {
            assert_eq!(e.thread.0, IT.load(SeqCst));
            assert_eq!(e.thread.name().as_deref(), Some("the one it happens to"));
            let calls: String = e.calls.iter().map(|c| format!("{c}\n")).collect();
            std::fs::write(file(), format!("{e}\n{calls}")).unwrap();
        }

        fn goes_on() {
            std::fs::write(file(), "taken back").unwrap();
        }

        /// Long enough for it to be seen out of the place.
        fn on() -> ! {
            std::thread::sleep(LOOKS * 4);
            std::process::exit(7)
        }

        #[inline(never)]
        fn reads_nothing(at: usize) -> u32 {
            unsafe { std::ptr::read_volatile(std::hint::black_box(at) as *const u32) }
        }

        #[inline(never)]
        #[allow(unconditional_recursion)]
        fn goes_deep(n: u64) -> u64 {
            let room = std::hint::black_box([n; 64]);
            goes_deep(n + 1) + room[(n % 64) as usize]
        }

        /// `f` well below the caller's own place on the stack.
        #[inline(never)]
        fn below(f: fn()) {
            let room = std::hint::black_box([0u8; 16 << 10]);
            f();
            std::hint::black_box(&room);
        }

        /// The one it happens to: started by `run` alone.
        #[test]
        fn the_program_that_ends() {
            let Ok(kind) = std::env::var("STACKOF_END") else { return };
            // no window about it on a machine with nobody at it
            unsafe { SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX) };
            on_end(Teller { told, goes_on }, Duration::from_secs(5));
            let end = move || {
                IT.store(crate::this().unwrap().0, SeqCst);
                match kind.as_str() {
                    "read" => println!("{}", reads_nothing(8)),
                    "call" => {
                        let f: extern "C" fn() = unsafe { std::mem::transmute(std::hint::black_box(16usize)) };
                        f();
                    }
                    "deep" => println!("{}", goes_deep(0)),
                    "window" => window::draws(),
                    "expected" => {
                        below(expected::reads_and_goes_on);
                        on();
                    }
                    "memory" => {
                        refused(12345);
                        std::process::abort();
                    }
                    "enough" => {
                        below(|| refused(12345));
                        on();
                    }
                    _ => unreachable!(),
                }
            };
            std::thread::Builder::new().name("the one it happens to".into()).stack_size(1 << 20).spawn(end).unwrap().join().unwrap();
        }

        /// How the program that `kind` happens to ended, and what it wrote.
        fn run(kind: &str) -> (Option<i32>, String) {
            let file = std::env::temp_dir().join(format!("stackof-end-{}-{kind}.txt", std::process::id()));
            let _ = std::fs::remove_file(&file);
            let out = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "end::tests::real::the_program_that_ends", "--nocapture", "--test-threads=1"])
                .env("STACKOF_END", kind)
                .env("STACKOF_END_FILE", &file)
                .output()
                .unwrap();
            let said = std::fs::read_to_string(&file).unwrap_or_default();
            let _ = std::fs::remove_file(&file);
            println!("{kind}: ended with {:x?}, told:\n{said}", out.status.code());
            (out.status.code(), said)
        }

        const ACCESS: i32 = 0xC000_0005u32 as i32;

        /// Its own functions are in the calls, from the one that faulted out.
        #[test]
        fn a_read_of_nothing_is_told_before_the_program_ends() {
            let (code, said) = run("read");
            assert_eq!(code, Some(ACCESS), "it ends as it would have");
            assert!(said.starts_with("fault 0xc0000005 (access violation), reading 0x8, in self+0x"), "{said}");
            assert!(said.lines().skip(2).filter(|l| l.starts_with("self+0x") && !l.ends_with('?')).count() >= 3, "{said}");
        }

        #[test]
        fn a_call_to_nowhere_says_who_called() {
            let (code, said) = run("call");
            assert_eq!(code, Some(ACCESS));
            assert!(said.contains(" 0x10, outside every module, called from self+0x"), "{said}");
            assert!(said.lines().skip(1).filter(|l| l.starts_with("self+0x") && !l.ends_with('?')).count() >= 3, "{said}");
        }

        /// The thread has next to no stack left to say it with.
        #[test]
        fn a_stack_that_is_full_is_told_too() {
            let (code, said) = run("deep");
            // (Wine ends the thread alone: the test's own word for that)
            assert!(matches!(code, Some(c) if c == 0xC000_00FDu32 as i32 || c == 101), "{code:x?}");
            assert!(said.starts_with("fault 0xc00000fd (stack overflow), in self+0x"), "{said}");
            assert!(said.lines().count() > 100, "{said}");
        }

        /// The game draws under its window's own callback.
        #[test]
        fn a_fault_under_a_windows_callback_is_told() {
            let (code, said) = run("window");
            assert_ne!(code, Some(0));
            assert!(said.starts_with("fault 0xc0000005 (access violation), reading 0x8, in self+0x"), "{said}");
        }

        #[test]
        fn a_fault_the_program_goes_on_from_is_taken_back() {
            assert_eq!(run("expected"), (Some(7), "taken back".into()));
        }

        #[test]
        fn refused_memory_is_told_before_the_program_ends() {
            let (code, said) = run("memory");
            assert_ne!(code, Some(0));
            assert!(said.starts_with("12345 bytes of memory refused\nself+0x"), "{said}");
        }

        #[test]
        fn memory_the_program_does_without_is_taken_back() {
            assert_eq!(run("enough"), (Some(7), "taken back".into()));
        }

        /// A window whose drawing faults, asked to draw as winit's is: by the
        /// message the system makes up for it.
        mod window {
            use super::*;
            use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            use windows_sys::Win32::UI::WindowsAndMessaging::*;

            unsafe extern "system" fn callback(w: HWND, m: u32, a: WPARAM, b: LPARAM) -> LRESULT {
                if m == WM_PAINT {
                    // (Wine passes over a fault in here, and asks again)
                    static ASKED: AtomicBool = AtomicBool::new(false);
                    if ASKED.swap(true, SeqCst) {
                        std::process::exit(9);
                    }
                    return reads_nothing(8) as LRESULT;
                }
                unsafe { DefWindowProcW(w, m, a, b) }
            }

            pub fn draws() {
                let name: Vec<u16> = "stackof-end\0".encode_utf16().collect();
                unsafe {
                    let me = GetModuleHandleW(std::ptr::null());
                    let class = WNDCLASSW { lpfnWndProc: Some(callback), hInstance: me, lpszClassName: name.as_ptr(), ..std::mem::zeroed() };
                    assert_ne!(RegisterClassW(&class), 0);
                    let w = CreateWindowExW(0, name.as_ptr(), name.as_ptr(), WS_OVERLAPPEDWINDOW | WS_VISIBLE, 0, 0, 200, 200, std::ptr::null_mut(), std::ptr::null_mut(), me, std::ptr::null());
                    assert!(!w.is_null(), "a window");
                    let mut m: MSG = std::mem::zeroed();
                    while GetMessageW(&mut m, std::ptr::null_mut(), 0, 0) > 0 {
                        DispatchMessageW(&m);
                    }
                }
            }
        }

        /// A fault that a part of the program expects: a handler that comes
        /// after this crate's puts it right.
        mod expected {
            use windows_sys::Win32::System::Diagnostics::Debug::{AddVectoredExceptionHandler, EXCEPTION_POINTERS};

            unsafe extern "system" fn puts_right(p: *mut EXCEPTION_POINTERS) -> i32 {
                unsafe {
                    if (*(*p).ExceptionRecord).ExceptionCode as u32 != 0xC000_0005 {
                        return 0;
                    }
                    // the place it reads, a real one from now on (the
                    // instruction below reads through rcx)
                    static THERE: u32 = 5;
                    (*(*p).ContextRecord).Rcx = &raw const THERE as u64;
                }
                -1
            }

            pub fn reads_and_goes_on() {
                let mut got: u32;
                unsafe {
                    AddVectoredExceptionHandler(0, Some(puts_right));
                    std::arch::asm!("mov {got:e}, dword ptr [rcx]", got = out(reg) got, inout("rcx") 8u64 => _);
                }
                assert_eq!(got, 5);
            }
        }
    }
}
