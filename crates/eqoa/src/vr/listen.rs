//! The ears of `voice` on Windows: its own speech recogniser (SAPI, in this
//! process), given the list of phrases and nothing else to hear. It works on
//! this PC alone: no sound and no word leaves it, and none is kept. The
//! microphone (Windows' default one) is opened as the button goes down and
//! closed with the command, or `TAIL` after it is let go, or after `MOST`.
//!
//! A thread of its own, as the recogniser blocks while it opens the
//! microphone; it ends, and the microphone with it, as `Mic` is dropped.

use super::voice::{COMMANDS, Ears, Heard};
use std::ptr::null_mut;
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};
use windows::Win32::Media::Speech::*;
use windows::Win32::System::Com::{CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize};
use windows::core::{HSTRING, IUnknown, Interface, PCWSTR, w};

/// How long after the button is let go the last word may still come.
const TAIL: Duration = Duration::from_millis(700);
/// The longest hold: a key whose let-go never came keeps no microphone open.
const MOST: Duration = Duration::from_secs(8);
/// How sure the recogniser must be (0 to 1): what other talk was taken for a
/// command with was mostly under it, what was said right over it (`tests`).
const SURE: f32 = 0.7;

enum Ask {
    Start(u32),
    Stop,
}

pub struct Mic {
    ask: Sender<Ask>,
    heard: Receiver<Heard>,
}

/// Where the sound comes from.
#[derive(Clone)]
enum Source {
    Microphone,
    /// a WAV file, for a test
    #[cfg(test)]
    File(std::path::PathBuf),
}

impl Mic {
    pub fn open() -> Mic {
        Mic::from(Source::Microphone)
    }

    fn from(source: Source) -> Mic {
        let (ask, asked) = channel();
        let (say, heard) = channel();
        let failed = say.clone();
        let made = std::thread::Builder::new().name("voice".into()).spawn(move || {
            if let Err(why) = run(&source, &asked, &say) {
                let _ = say.send(Heard::Failed(why));
            }
        });
        if let Err(e) = made {
            let _ = failed.send(Heard::Failed(e.to_string()));
        }
        Mic { ask, heard }
    }
}

impl Ears for Mic {
    fn start(&mut self, ask: u32) {
        let _ = self.ask.send(Ask::Start(ask));
    }

    fn stop(&mut self) {
        let _ = self.ask.send(Ask::Stop);
    }

    fn heard(&mut self) -> Option<Heard> {
        self.heard.try_recv().ok()
    }
}

/// COM for this thread, let go after all that was made with it.
struct Com;

impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

fn run(source: &Source, asked: &Receiver<Ask>, say: &Sender<Heard>) -> Result<(), String> {
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| e.message())? };
    let _com = Com;
    let r = Recogniser::new()?;
    let mut next = None;
    loop {
        let ask = match next.take() {
            Some(a) => a,
            None => match asked.recv() {
                Ok(Ask::Start(a)) => a,
                Ok(Ask::Stop) => continue,
                Err(_) => return Ok(()),
            },
        };
        let heard = r.listen(source, ask, asked, say, &mut next);
        // closed whatever came of it
        r.close();
        if !heard.map_err(|e| format!("the microphone could not be used ({}).", e.message().trim()))? {
            return Ok(());
        }
    }
}

struct Recogniser {
    recogniser: ISpRecognizer,
    context: ISpRecoContext,
    /// (the phrases, as long as it lives)
    _grammar: ISpRecoGrammar,
}

/// The first of Windows' `category` with `attributes`.
unsafe fn token(category: PCWSTR, attributes: PCWSTR) -> windows::core::Result<Option<ISpObjectToken>> {
    unsafe {
        let c: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
        c.SetId(category, false)?;
        let all = c.EnumTokens(attributes, PCWSTR::null())?;
        let mut t = None;
        // (S_FALSE with none)
        let _ = all.Next(1, &mut t, None);
        Ok(t)
    }
}

/// An event's place in a mask of interest (SAPI's `SPFEI`).
const fn event(e: SPEVENTENUM) -> u64 {
    1 << e.0 | 1 << SPEI_RESERVED1.0 | 1 << SPEI_RESERVED2.0
}

impl Recogniser {
    fn new() -> Result<Recogniser, String> {
        let make = || unsafe {
            // English's: the phrases are
            let Some(english) = token(SPCAT_RECOGNIZERS, w!("Language=409"))?.or(token(SPCAT_RECOGNIZERS, w!("Language=809"))?) else { return Ok(None) };
            let recogniser: ISpRecognizer = CoCreateInstance(&SpInprocRecognizer, None, CLSCTX_ALL)?;
            recogniser.SetRecognizer(&english)?;
            let context = recogniser.CreateRecoContext()?;
            context.SetNotifyWin32Event()?;
            let of = event(SPEI_RECOGNITION) | event(SPEI_FALSE_RECOGNITION) | event(SPEI_START_SR_STREAM) | event(SPEI_END_SR_STREAM);
            context.SetInterest(of, of)?;
            let grammar = context.CreateGrammar(1)?;
            for (i, c) in COMMANDS.iter().enumerate() {
                let mut from = Default::default();
                grammar.GetRule(PCWSTR::null(), i as u32 + 1, (SPRAF_TopLevel.0 | SPRAF_Active.0) as u32, true, &mut from)?;
                for s in c.say {
                    grammar.AddWordTransition(from, Default::default(), &HSTRING::from(*s), w!(" "), SPWT_LEXICAL, 1.0, null_mut())?;
                }
            }
            grammar.Commit(0)?;
            grammar.SetRuleState(PCWSTR::null(), null_mut(), SPRS_ACTIVE)?;
            Ok(Some(Recogniser { recogniser, context, _grammar: grammar }))
        };
        make()
            .map_err(|e: windows::core::Error| format!("Windows' speech recognizer did not start ({}).", e.message().trim()))?
            .ok_or_else(|| "this PC has no English speech recognizer. Windows' Settings add one: Time & language, Speech.".to_string())
    }

    fn close(&self) {
        unsafe {
            let _ = self.recogniser.SetRecoState(SPRST_INACTIVE_WITH_PURGE);
            let _ = self.recogniser.SetInput(None::<&IUnknown>, true);
        }
    }

    /// One hold: the microphone open until a command, or its end; `next` the
    /// one that came meanwhile. False once nobody listens.
    fn listen(&self, source: &Source, ask: u32, asked: &Receiver<Ask>, say: &Sender<Heard>, next: &mut Option<u32>) -> windows::core::Result<bool> {
        // what the last one left
        while self.event().is_some() {}
        unsafe {
            match source {
                Source::Microphone => {
                    let c: ISpObjectTokenCategory = CoCreateInstance(&SpObjectTokenCategory, None, CLSCTX_ALL)?;
                    c.SetId(SPCAT_AUDIOIN, false)?;
                    let id = c.GetDefaultTokenId()?;
                    let t: ISpObjectToken = CoCreateInstance(&SpObjectToken, None, CLSCTX_ALL)?;
                    let set = t.SetId(PCWSTR::null(), PCWSTR(id.0), false);
                    CoTaskMemFree(Some(id.0 as *const _));
                    set?;
                    self.recogniser.SetInput(&t, true)?;
                }
                #[cfg(test)]
                Source::File(path) => {
                    let s: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL)?;
                    s.BindToFile(&HSTRING::from(path.as_path()), SPFM_OPEN_READONLY, None, None, 0)?;
                    self.recogniser.SetInput(&s, true)?;
                }
            }
            self.recogniser.SetRecoState(SPRST_ACTIVE)?;
        }
        let mut until = Instant::now() + MOST;
        let mut unclear = false;
        loop {
            match asked.try_recv() {
                Ok(Ask::Stop) => until = until.min(Instant::now() + TAIL),
                Ok(Ask::Start(a)) => {
                    *next = Some(a);
                    return Ok(true);
                }
                Err(TryRecvError::Disconnected) => return Ok(false),
                Err(TryRecvError::Empty) => {}
            }
            // (an error is its time run out)
            let _ = unsafe { self.context.WaitForNotifyEvent(15) };
            while let Some(e) = self.event() {
                match e {
                    Event::Open => drop(say.send(Heard::Ready(ask))),
                    Event::Command(i, sure) => {
                        eprintln!("voice: {:?}, {sure:.2} sure", COMMANDS.get(i).map(|c| c.say[0]));
                        if sure >= SURE {
                            let _ = say.send(Heard::Command(ask, i));
                            return Ok(true);
                        }
                        unclear = true;
                    }
                    Event::Unclear => unclear = true,
                    Event::Over => until = Instant::now(),
                    Event::Other => {}
                }
            }
            if Instant::now() >= until {
                if unclear {
                    let _ = say.send(Heard::Unclear(ask));
                }
                return Ok(true);
            }
        }
    }

    /// The next event waiting.
    fn event(&self) -> Option<Event> {
        let mut e = SPEVENT::default();
        let mut n = 0;
        unsafe { self.context.GetEvents(1, &mut e, &mut n) }.ok().filter(|_| n == 1)?;
        let (id, kind) = (SPEVENTENUM(e._bitfield & 0xFFFF), SPEVENTLPARAMTYPE(e._bitfield >> 16 & 0xFFFF));
        // (an event's object is the taker's to let go)
        let object = (kind == SPET_LPARAM_IS_OBJECT || kind == SPET_LPARAM_IS_TOKEN).then(|| e.lParam.0 as *mut std::ffi::c_void).filter(|p| !p.is_null()).map(|p| unsafe { IUnknown::from_raw(p) });
        Some(match id {
            SPEI_START_SR_STREAM => Event::Open,
            SPEI_END_SR_STREAM => Event::Over,
            SPEI_FALSE_RECOGNITION => Event::Unclear,
            SPEI_RECOGNITION => object.and_then(|o| command(&o.cast().ok()?)).map_or(Event::Unclear, |(i, sure)| Event::Command(i, sure)),
            _ => Event::Other,
        })
    }
}

enum Event {
    Open,
    Over,
    Command(usize, f32),
    Unclear,
    Other,
}

/// A result's command and how sure the recogniser is of it.
fn command(r: &ISpRecoResult) -> Option<(usize, f32)> {
    unsafe {
        let p = r.GetPhrase().ok().filter(|p| !p.is_null())?;
        let rule = (*p).Base.Rule;
        CoTaskMemFree(Some(p as *const _));
        (rule.ulId as usize).checked_sub(1).filter(|i| *i < COMMANDS.len()).map(|i| (i, rule.SREngineConfidence))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vr::voice::phrases;
    use std::path::Path;

    /// `text` said by one of Windows' voices into a WAV file; None with no
    /// voice here.
    fn say_to(file: &Path, text: &str, voice: &str, rate: i32) -> Option<()> {
        unsafe {
            let v: ISpVoice = CoCreateInstance(&SpVoice, None, CLSCTX_ALL).ok()?;
            v.SetVoice(&token(SPCAT_VOICES, PCWSTR(HSTRING::from(voice).as_ptr())).ok()??).ok()?;
            v.SetRate(rate).ok()?;
            let s: ISpStream = CoCreateInstance(&SpStream, None, CLSCTX_ALL).ok()?;
            // 16,000 a second, 16 bits, one channel, as a microphone's
            let mut f = windows::Win32::Media::Audio::WAVEFORMATEX { wFormatTag: 1, nChannels: 1, nSamplesPerSec: 16_000, nAvgBytesPerSec: 32_000, nBlockAlign: 2, wBitsPerSample: 16, cbSize: 0 };
            let wave = windows::core::GUID::from_u128(0xc31adbae_527f_4ff5_a230_f62bb61ff70c);
            s.BindToFile(&HSTRING::from(file), SPFM_CREATE_ALWAYS, Some(&wave), Some(&mut f), 0).ok()?;
            v.SetOutput(&s, true).ok()?;
            v.Speak(&HSTRING::from(text), 0, None).ok()?;
            v.SetOutput(None::<&IUnknown>, true).ok()?;
            s.Close().ok()
        }
    }

    /// What a hold hears of `file`: after it, all that came.
    fn hear(file: &Path) -> Vec<Heard> {
        let mut m = Mic::from(Source::File(file.to_path_buf()));
        m.start(7);
        let mut out = Vec::new();
        let since = Instant::now();
        while since.elapsed() < Duration::from_secs(10) {
            match m.heard.recv_timeout(Duration::from_millis(1500)) {
                Ok(Heard::Ready(7)) => {}
                Ok(h) => {
                    out.push(h);
                    break;
                }
                Err(_) => break,
            }
        }
        out
    }

    /// The real recogniser on made-up voices (no microphone): every phrase is
    /// its command and no other's, and talk that is no command is almost never
    /// one. Skipped, loudly, where Windows has no English recogniser or voice.
    #[test]
    fn windows_hears_the_list() {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
        if let Err(why) = Recogniser::new() {
            println!("SKIPPED: {why}");
            return;
        }
        let dir = std::env::temp_dir().join(format!("eqoa-voice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let all: Vec<&str> = phrases().map(|p| p.1).collect();
        let other = ["what do you want for dinner", "I think we should go north", "the weather is nice", "wait a second", "he said it was a bad idea", "my dog is barking again", "can you hear me now", "thanks everyone good night"];
        let voices = [("Gender=Male", 0), ("Gender=Female", 2)];
        // each on its own: the recognisers in a few threads
        let jobs: Vec<(usize, &str)> = (0..voices.len()).flat_map(|v| all.iter().chain(&other).map(move |s| (v, *s))).collect();
        let at = std::sync::atomic::AtomicUsize::new(0);
        let found = std::sync::Mutex::new(Vec::new());
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap() };
                    loop {
                        let k = at.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(v, text)) = jobs.get(k) else { break };
                        let file = dir.join(format!("{k}.wav"));
                        let heard = say_to(&file, text, voices[v].0, voices[v].1).map(|()| hear(&file));
                        found.lock().unwrap().push((text, heard));
                    }
                });
            }
        });
        let _ = std::fs::remove_dir_all(&dir);
        let found = found.into_inner().unwrap();
        if found.iter().any(|f| f.1.is_none()) {
            println!("SKIPPED: a voice is missing here");
            return;
        }
        let (mut right, mut wrong, mut nothing, mut taken) = (0, Vec::new(), Vec::new(), Vec::new());
        for (text, heard) in &found {
            let got = heard.as_ref().unwrap().iter().find_map(|h| if let Heard::Command(7, i) = h { Some(*i) } else { None });
            match (phrases().find(|p| p.1 == *text).map(|p| p.0), got) {
                (Some(a), Some(b)) if a == b => right += 1,
                (Some(_), Some(b)) => wrong.push((*text, COMMANDS[b].say[0])),
                (Some(_), None) => nothing.push(*text),
                (None, Some(b)) => taken.push((*text, COMMANDS[b].say[0])),
                (None, None) => {}
            }
        }
        println!("right {right}, wrong {wrong:?}, not heard {nothing:?}, other talk taken {taken:?}");
        assert!(wrong.is_empty(), "{wrong:?}");
        assert!(nothing.len() * 10 <= right, "{nothing:?}");
        assert!(taken.len() <= 1, "{taken:?}");
    }
}
