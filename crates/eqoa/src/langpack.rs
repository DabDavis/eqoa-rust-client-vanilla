//! The languages' files: a language is a download, made only when a player
//! picks it (Extended > System > Language), so English carries none of them
//! and asks for nothing, ever.
//!
//! They are the assets of a release, `languages` (`RELEASE`), of a repository
//! of their own, jibrish-language-packs, which has their text and what makes
//! them: the client's own updates never carry them. `languages.txt` there has a line a language: its
//! code, file, size, SHA-256, format and own name (`entry`). A pick that has
//! stood `REST` (the row is stepped through on the way to another) has its
//! file fetched on a thread, as the updater fetches a program (`update`:
//! HTTPS, held to the size and the SHA-256 the list names), beside its place
//! and then renamed into it: `lang/<code>.eqlang` in the settings' folder.
//! The next start plays in it (`language::start`), and looks then, with a
//! language on, whether the release has another file of it: that one is the
//! start's after. With Auto Download off (beside Language) a start asks for
//! nothing: a pick alone does, and one of a language whose file is here asks
//! whether the release has another. No failure stops anything: the game is in English, or in
//! the file it has, and the log says why.
//!
//! A page fetches them from beside itself (`lang/languages.txt`, `lang/` the
//! release's files) and keeps the one picked last in its storage.
//!
//! Testing: `EQOA_LANG_URL=<base>` in the release's place (`python -m
//! http.server` over that repository's `dist`), offscreen too, where nothing is
//! asked without it; `EQOA_NO_UPDATE` leaves a file that is there as it is.

use lang::file::{self, FORMAT};
use sha2::{Digest, Sha256};
use std::sync::{Arc, LazyLock, Mutex};

/// Where the files are: the release's assets, or beside a page.
#[cfg(not(target_arch = "wasm32"))]
const RELEASE: &str = "https://github.com/jibritolol/jibrish-language-packs/releases/download/languages/";
#[cfg(target_arch = "wasm32")]
const RELEASE: &str = "lang/";

const LIST: &str = "languages.txt";

/// How long a pick stands before its file is fetched (ms).
const REST: u32 = 1500;

/// No language's file is larger.
const MOST: u64 = 32 << 20;

/// Where the language picked stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum State {
    /// nothing to fetch: English, or its file is here
    #[default]
    Here,
    /// its file coming: the bytes so far, of (0 until the list is read)
    Coming { done: u64, total: u64 },
    /// fetched: the next start's
    Fetched,
    /// the release has none of it yet
    None,
    /// the release's is of a format after this client's
    Newer,
    Failed,
}

/// The language picked last, and which pick it was: a fetch for an earlier
/// one stops.
#[derive(Debug, Default)]
struct Picked {
    code: String,
    turn: u32,
    state: State,
}

/// Where files are fetched from and kept.
#[derive(Clone)]
struct Packs {
    base: String,
    rest: u32,
    #[cfg(not(target_arch = "wasm32"))]
    dir: std::path::PathBuf,
    picked: Arc<Mutex<Picked>>,
}

static PICKED: LazyLock<Arc<Mutex<Picked>>> = LazyLock::new(Default::default);

/// The player's own; none for a run that is to ask for nothing.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn packs() -> Option<Packs> {
    let dir = crate::settings::config_dir().or_else(crate::settings::user_dir)?.join("lang");
    let test = std::env::var("EQOA_LANG_URL").ok().filter(|v| !v.is_empty());
    Some(Packs { base: test.unwrap_or_else(|| RELEASE.to_string()), rest: REST, dir, picked: PICKED.clone() })
}

#[cfg(target_arch = "wasm32")]
fn packs() -> Option<Packs> {
    Some(Packs { base: RELEASE.to_string(), rest: REST, picked: PICKED.clone() })
}

/// The unit tests ask for nothing but what one of them serves itself.
#[cfg(all(test, not(target_arch = "wasm32")))]
fn packs() -> Option<Packs> {
    let _ = (RELEASE, REST, &*PICKED);
    tests::PACKS.with(|p| p.borrow().clone())
}

/// The language called `code` was picked: its file is fetched if it is not
/// here. (Offscreen the release is asked for nothing.)
pub fn pick(code: &str) {
    if let Some(p) = packs() {
        p.pick(code, asks(&p.base), crate::settings::language_auto());
    }
}

/// Where the language called `code` stands.
pub fn state(code: &str) -> State {
    packs().and_then(|p| p.picked.lock().ok().filter(|s| s.code == code).map(|s| s.state)).unwrap_or_default()
}

/// The start in the language called `code`: its entries, if its file is
/// here and whole; and it is fetched if not, or if the release's is another
/// (neither with Auto Download off).
pub fn open(code: &str) -> Option<lang::Pack> {
    let p = packs()?;
    let auto = crate::settings::language_auto();
    let asks = asks(&p.base) && auto;
    let pack = p.open(code, asks, asks && std::env::var_os("EQOA_NO_UPDATE").is_none());
    if pack.is_none() && !auto {
        // nothing is coming: the row says to pick it again
        p.turn(code, State::Failed);
    }
    pack
}

fn asks(base: &str) -> bool {
    base != RELEASE || std::env::var_os("EQOA_OFFSCREEN").is_none()
}

/// A language's line in the list.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    file: String,
    size: u64,
    sha256: String,
}

/// The line of `code` in the list: `<code> <file> <size> <sha256> <format>
/// <name>`, of this client's format. A line that does not read, or names a
/// file that is not beside the list, is passed over.
fn entry(list: &str, code: &str) -> Result<Entry, State> {
    let mut none = State::None;
    for l in list.lines().filter(|l| !l.starts_with('#')) {
        let f: Vec<&str> = l.split_whitespace().collect();
        let [c, file, size, sha, format, ..] = f[..] else { continue };
        let plain = !file.starts_with('.') && file.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b));
        let (Ok(size), Ok(format)) = (size.parse(), format.parse::<u16>()) else { continue };
        if c != code || !plain || size > MOST || sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
            continue;
        }
        if format == FORMAT {
            return Ok(Entry { file: file.to_string(), size, sha256: sha.to_ascii_lowercase() });
        }
        if format > FORMAT {
            none = State::Newer;
        }
    }
    Err(none)
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// `b` is the file the list names.
fn held(b: &[u8], e: &Entry) -> Result<(), String> {
    if b.len() as u64 != e.size {
        return Err(format!("{}: {} bytes, where {LIST} says {}", e.file, b.len(), e.size));
    }
    if hex(&Sha256::digest(b)) != e.sha256 {
        return Err(format!("{}: its SHA-256 is not the one {LIST} names", e.file));
    }
    Ok(())
}

impl Packs {
    /// A new pick, `code`, standing at `state`: its turn.
    fn turn(&self, code: &str, state: State) -> u32 {
        let mut p = self.picked.lock().unwrap_or_else(|e| e.into_inner());
        *p = Picked { code: code.to_string(), turn: p.turn.wrapping_add(1), state };
        p.turn
    }

    /// Whether the pick of `turn` still stands; it is at `state` if so.
    fn set(&self, turn: u32, state: State) -> bool {
        let mut p = self.picked.lock().unwrap_or_else(|e| e.into_inner());
        if p.turn == turn {
            p.state = state;
        }
        p.turn == turn
    }

    /// `auto`: the start looks for another file itself (`open`); off, a pick
    /// is the only look there is, so it is made with a file here too.
    fn pick(&self, code: &str, ask: bool, auto: bool) {
        let ask = ask && code != "en";
        // (its first bytes alone: the start reads it whole)
        let here = if auto {
            self.head(code).is_some_and(|b| file::format(&b) == Some(FORMAT))
        } else {
            ask && self.kept(code).is_some_and(|b| file::read(&b).is_ok_and(|(c, _)| c == code))
        };
        let turn = self.turn(code, if here || !ask { State::Here } else { State::Coming { done: 0, total: 0 } });
        if ask && !(here && auto) {
            self.fetch(code, turn, self.rest, here);
        }
    }

    fn open(&self, code: &str, ask: bool, look: bool) -> Option<lang::Pack> {
        let pack = match self.kept(code).map(|b| file::read(&b)) {
            Some(Ok((c, p))) if c == code => Some(p),
            Some(Ok((c, _))) => {
                crate::say(&format!("language: the file kept for {code} is {c}'s: English this time"));
                None
            }
            Some(Err(e)) => {
                crate::say(&format!("language: the file kept for {code} is {e}: English this time"));
                None
            }
            None => {
                crate::say(&format!("language: {code} is not here yet: English this time"));
                None
            }
        };
        let here = pack.is_some();
        let turn = self.turn(code, if here || !ask { State::Here } else { State::Coming { done: 0, total: 0 } });
        if if here { look } else { ask } {
            self.fetch(code, turn, 0, here);
        }
        pack
    }

    /// What a fetch came to: said, and shown in the row's note. With a
    /// file `here` that plays, only another one of it is news.
    fn done(&self, code: &str, turn: u32, here: bool, r: Result<bool, (State, String)>) {
        let state = match r {
            Ok(true) => {
                crate::say(&format!("language: {code} is downloaded: used after a restart"));
                State::Fetched
            }
            Ok(false) => State::Here,
            Err((s, why)) => {
                if !why.is_empty() {
                    crate::say(&format!("language: {code}: {why}"));
                }
                if here { State::Here } else { s }
            }
        };
        self.set(turn, state);
    }
}

/// Why the list has no file of a language for this client.
fn why(s: State) -> (State, String) {
    let why = if s == State::Newer { "its file is for a newer version of the game" } else { "there is no file of it yet" };
    (s, why.to_string())
}

fn failed(why: String) -> (State, String) {
    (State::Failed, why)
}

// ---- natively ----------------------------------------------------------------

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use super::*;
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    impl Packs {
        pub(super) fn path(&self, code: &str) -> PathBuf {
            self.dir.join(format!("{code}.eqlang"))
        }

        pub(super) fn kept(&self, code: &str) -> Option<Vec<u8>> {
            std::fs::read(self.path(code)).ok()
        }

        /// The first bytes of what `kept` would read.
        pub(super) fn head(&self, code: &str) -> Option<Vec<u8>> {
            let mut b = Vec::new();
            std::fs::File::open(self.path(code)).ok()?.take(16).read_to_end(&mut b).ok()?;
            Some(b)
        }

        /// The file of `code` fetched on a thread, `rest` ms from now if the
        /// pick stands yet.
        pub(super) fn fetch(&self, code: &str, turn: u32, rest: u32, here: bool) {
            let (p, c) = (self.clone(), code.to_string());
            let spawned = std::thread::Builder::new().name("language".into()).spawn(move || {
                std::thread::sleep(Duration::from_millis(rest as u64));
                if p.stands(turn) {
                    let r = p.get(&c, turn, here);
                    p.done(&c, turn, here, r);
                }
            });
            if let Err(e) = spawned {
                self.done(code, turn, here, Err(failed(format!("no thread to fetch it on ({e})"))));
            }
        }

        pub(super) fn stands(&self, turn: u32) -> bool {
            self.picked.lock().is_ok_and(|p| p.turn == turn)
        }

        /// The release asked for the file of `code`: true when it was fetched
        /// and is in its place, false when that one is there already or the
        /// pick stands no more.
        fn get(&self, code: &str, turn: u32, here: bool) -> Result<bool, (State, String)> {
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .timeout_connect(Some(Duration::from_secs(10)))
                .timeout_global(Some(Duration::from_secs(300)))
                .user_agent(format!("eqoa-vanilla/{}", crate::update::COMMIT.unwrap_or("local")))
                .build()
                .into();
            let url = format!("{}{LIST}", self.base);
            let list = agent.get(&url).call().and_then(|mut r| r.body_mut().with_config().limit(64 * 1024).read_to_string());
            let e = entry(&list.map_err(|e| failed(format!("{url}: {e}")))?, code).map_err(why)?;
            let to = self.path(code);
            if self.kept(code).is_some_and(|b| held(&b, &e).is_ok()) {
                return Ok(false);
            }
            let url = format!("{}{}", self.base, e.file);
            crate::say(&format!("language: downloading {code} ({} bytes)", e.size));
            // (a look for another one of a file that plays is not shown)
            let show = |done| if here { self.stands(turn) } else { self.set(turn, State::Coming { done, total: e.size }) };
            let Some(b) = body(&agent, &url, e.size, &show).map_err(failed)? else { return Ok(false) };
            held(&b, &e).map_err(failed)?;
            match file::read(&b) {
                Ok((c, _)) if c == code => {}
                Ok((c, _)) => return Err(failed(format!("{url} is {c}'s"))),
                Err(e) => return Err(failed(format!("{url} is {e}"))),
            }
            keep(&to, &b, turn).map_err(|e| failed(format!("{}: {e}", to.display())))?;
            Ok(true)
        }
    }

    /// The body at `url`, `size` bytes at most and one; None once `go` says
    /// to stop.
    fn body(agent: &ureq::Agent, url: &str, size: u64, go: &dyn Fn(u64) -> bool) -> Result<Option<Vec<u8>>, String> {
        let mut resp = agent.get(url).call().map_err(|e| format!("{url}: {e}"))?;
        let mut from = resp.body_mut().with_config().limit(size + 1).reader();
        let mut out = Vec::with_capacity(size as usize);
        let mut buf = vec![0u8; 32 * 1024];
        while go(out.len() as u64) {
            match from.read(&mut buf).map_err(|e| format!("{url}: {e}"))? {
                0 => return Ok(Some(out)),
                n => out.extend_from_slice(&buf[..n]),
            }
        }
        Ok(None)
    }

    /// `b` in its place at `to`, whole or not at all: written beside it under
    /// a name no other window of the game uses, then renamed.
    fn keep(to: &Path, b: &[u8], turn: u32) -> std::io::Result<()> {
        let new = to.with_extension(format!("{}-{turn}.new", std::process::id()));
        let go = || {
            std::fs::create_dir_all(to.parent().unwrap_or(to))?;
            let mut f = std::fs::File::create(&new)?;
            f.write_all(b)?;
            f.sync_all()?;
            drop(f);
            std::fs::rename(&new, to)
        };
        let r = go();
        if r.is_err() {
            let _ = std::fs::remove_file(&new);
        }
        r
    }
}

// ---- in a page ---------------------------------------------------------------

/// `b` as text for a page's storage, which keeps UTF-16 and little of it:
/// fifteen bits a letter, none of them half a pair; its length first.
#[cfg(any(test, target_arch = "wasm32"))]
fn letters(b: &[u8]) -> String {
    let letter = |v: u32| char::from_u32(0x100 + (v & 0x7fff)).unwrap();
    let mut out = String::with_capacity(b.len() * 8 / 5 + 8);
    out.extend([letter(b.len() as u32), letter(b.len() as u32 >> 15)]);
    let (mut bits, mut n) = (0u32, 0);
    for &x in b {
        bits = bits << 8 | x as u32;
        n += 8;
        if n >= 15 {
            n -= 15;
            out.push(letter(bits >> n));
        }
    }
    if n > 0 {
        out.push(letter(bits << (15 - n)));
    }
    out
}

/// `letters` read back; None when they are not whole.
#[cfg(any(test, target_arch = "wasm32"))]
fn bytes(s: &str) -> Option<Vec<u8>> {
    let mut v = s.chars().map(|c| (c as u32).checked_sub(0x100).filter(|&v| v < 0x8000));
    let size = (v.next()?? | v.next()?? << 15) as usize;
    let mut out = Vec::with_capacity(size.min(s.len()));
    let (mut bits, mut n) = (0u32, 0);
    for x in v {
        bits = bits << 15 | x?;
        n += 15;
        while n >= 8 && out.len() < size {
            n -= 8;
            out.push((bits >> n) as u8);
        }
    }
    (out.len() == size).then_some(out)
}

#[cfg(target_arch = "wasm32")]
mod page {
    use super::*;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_futures::JsFuture;

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    fn name(code: &str) -> String {
        format!("eqoa.lang.{code}")
    }

    /// The page's copy revalidated: a file keeps its name when it changes.
    async fn get(url: &str) -> Result<Vec<u8>, String> {
        let w = web_sys::window().ok_or("no window")?;
        let init = web_sys::RequestInit::new();
        init.set_cache(web_sys::RequestCache::NoCache);
        let r = JsFuture::from(w.fetch_with_str_and_init(url, &init)).await.map_err(|e| format!("{url}: {e:?}"))?;
        let r: web_sys::Response = r.dyn_into().map_err(|_| format!("{url}: not a response"))?;
        if !r.ok() {
            return Err(format!("{url}: {}", r.status()));
        }
        let b = r.array_buffer().map_err(|e| format!("{url}: {e:?}"))?;
        let b = JsFuture::from(b).await.map_err(|e| format!("{url}: {e:?}"))?;
        Ok(js_sys::Uint8Array::new(&b).to_vec())
    }

    impl Packs {
        pub(super) fn kept(&self, code: &str) -> Option<Vec<u8>> {
            bytes(&storage()?.get_item(&name(code)).ok()??)
        }

        pub(super) fn head(&self, code: &str) -> Option<Vec<u8>> {
            self.kept(code)
        }

        pub(super) fn fetch(&self, code: &str, turn: u32, rest: u32, here: bool) {
            let (p, code) = (self.clone(), code.to_string());
            wasm_bindgen_futures::spawn_local(async move {
                crate::web::sleep(rest as i32).await;
                if p.stands(turn) {
                    let r = p.get(&code, turn).await;
                    p.done(&code, turn, here, r);
                }
            });
        }

        fn stands(&self, turn: u32) -> bool {
            self.picked.lock().is_ok_and(|p| p.turn == turn)
        }

        async fn get(&self, code: &str, turn: u32) -> Result<bool, (State, String)> {
            let list = get(&format!("{}{LIST}", self.base)).await.map_err(failed)?;
            let e = entry(&String::from_utf8_lossy(&list), code).map_err(why)?;
            if self.kept(code).is_some_and(|b| held(&b, &e).is_ok()) {
                return Ok(false);
            }
            crate::say(&format!("language: downloading {code} ({} bytes)", e.size));
            let b = get(&format!("{}{}", self.base, e.file)).await.map_err(failed)?;
            held(&b, &e).map_err(failed)?;
            if !self.stands(turn) {
                return Ok(false);
            }
            // one language at a time: the storage has room for few
            let s = storage().ok_or_else(|| failed("the page has no storage".to_string()))?;
            for l in lang::LANGUAGES.iter().filter(|l| l.code != code) {
                let _ = s.remove_item(&name(l.code));
            }
            s.set_item(&name(code), &letters(&b)).map_err(|e| failed(format!("the page's storage has no room for it ({e:?})")))?;
            Ok(true)
        }
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::io::{Read, Write};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    thread_local! {
        /// Where this test's thread fetches from and keeps.
        pub(super) static PACKS: RefCell<Option<Packs>> = const { RefCell::new(None) };
    }

    type Asked = Arc<Mutex<Vec<String>>>;
    type Files = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

    /// A server of files on this machine, and what it was asked for.
    fn serve(files: &Files) -> (String, Asked) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://{}/", l.local_addr().unwrap());
        let asked = Asked::default();
        let (noted, files) = (asked.clone(), files.clone());
        std::thread::spawn(move || {
            for mut s in l.incoming().flatten() {
                let mut req = Vec::new();
                let mut b = [0u8; 1];
                while !req.ends_with(b"\r\n\r\n") && s.read(&mut b).is_ok_and(|n| n == 1) {
                    req.push(b[0]);
                }
                let path = String::from_utf8_lossy(&req).split_whitespace().nth(1).unwrap_or("/").trim_start_matches('/').to_string();
                noted.lock().unwrap().push(path.clone());
                let found = files.lock().unwrap().iter().find(|f| f.0 == path).map(|f| f.1.clone());
                let (status, body) = found.map_or(("404 Not Found", Vec::new()), |b| ("200 OK", b));
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
                let _ = s.write_all(&body);
            }
        });
        (base, asked)
    }

    fn line(code: &str, b: &[u8], format: u16) -> String {
        format!("{code} {code}.eqlang {} {} {format} Its name\n", b.len(), hex(&Sha256::digest(b)))
    }

    /// A release with `es` and what else, a folder of its own, and this
    /// thread's `packs`.
    struct Lab {
        files: Files,
        asked: Asked,
        packs: Packs,
    }

    impl Lab {
        fn new(name: &str) -> Lab {
            let dir = std::env::temp_dir().join(format!("eqoa-langpack-test-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            let files = Files::default();
            let (base, asked) = serve(&files);
            let packs = Packs { base, rest: 30, dir: dir.join("lang"), picked: Default::default() };
            PACKS.with(|p| *p.borrow_mut() = Some(packs.clone()));
            Lab { files, asked, packs }
        }

        fn release(&self, files: &[(&str, &[u8])]) {
            *self.files.lock().unwrap() = files.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect();
        }

        /// The state of `code` once nothing is coming.
        fn settled(&self, code: &str) -> State {
            let t = Instant::now();
            while matches!(state(code), State::Coming { .. }) {
                assert!(t.elapsed() < Duration::from_secs(20), "still coming");
                std::thread::sleep(Duration::from_millis(5));
            }
            state(code)
        }

        /// The state of `code` once it is `end`, or after a time without.
        fn comes_to(&self, code: &str, end: State) -> State {
            let t = Instant::now();
            while state(code) != end && t.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(5));
            }
            state(code)
        }

        fn asked(&self) -> Vec<String> {
            std::mem::take(&mut *self.asked.lock().unwrap())
        }

        fn kept(&self) -> Vec<String> {
            let mut n: Vec<String> = std::fs::read_dir(&self.packs.dir).into_iter().flatten().map(|f| f.unwrap().file_name().into_string().unwrap()).collect();
            n.sort();
            n
        }
    }

    impl Drop for Lab {
        fn drop(&mut self) {
            PACKS.with(|p| *p.borrow_mut() = None);
            let _ = std::fs::remove_dir_all::<PathBuf>(self.packs.dir.parent().unwrap().into());
        }
    }

    fn es() -> Vec<u8> {
        file::write("es", "u\tBank\tBanco\n")
    }

    /// The Language row stepped to a language with no file here: its file is
    /// fetched from the server, held to its hash, kept, and the next start
    /// reads it; the note says each. English first: nothing is asked for, and
    /// nothing is kept.
    #[test]
    fn a_language_picked_is_downloaded_and_english_asks_for_nothing() {
        let lab = Lab::new("pick");
        let es = es();
        lab.release(&[(LIST, line("es", &es, FORMAT).as_bytes()), ("es.eqlang", &es)]);
        pick("en");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!((lab.asked(), lab.kept(), state("en")), (vec![], vec![], State::Here));
        assert!(!lab.packs.dir.exists());

        pick("es");
        assert!(matches!(state("es"), State::Coming { .. }));
        assert_eq!(crate::language::note("es"), "Downloading");
        assert_eq!(lab.settled("es"), State::Fetched);
        assert_eq!(crate::language::note("es"), "Ready: used after a restart");
        assert_eq!((lab.asked(), lab.kept()), (vec![LIST.to_string(), "es.eqlang".into()], vec!["es.eqlang".to_string()]));
        assert!(!lang::on(), "nothing changes until the next start");
        assert_eq!(state("fr"), State::Here, "another's is its own");

        // picked again: it is here, and nothing is asked for
        pick("en");
        pick("es");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!((lab.asked(), state("es")), (vec![], State::Here));
        assert_eq!(open("es").unwrap().exact("Bank"), Some("Banco"));
    }

    /// Stepped through on the way to another, a language is not fetched.
    #[test]
    fn a_language_stepped_over_is_not_downloaded() {
        let lab = Lab::new("step");
        let (es, fr) = (es(), file::write("fr", "u\tBank\tBanque\n"));
        lab.release(&[(LIST, (line("es", &es, FORMAT) + &line("fr", &fr, FORMAT)).as_bytes()), ("es.eqlang", &es), ("fr.eqlang", &fr)]);
        pick("es");
        pick("pt-BR");
        pick("fr");
        assert_eq!(lab.settled("fr"), State::Fetched);
        assert_eq!((lab.asked(), lab.kept()), (vec![LIST.to_string(), "fr.eqlang".into()], vec!["fr.eqlang".to_string()]));
        // and back to English before it is asked for
        pick("es");
        pick("en");
        std::thread::sleep(Duration::from_millis(150));
        assert_eq!((lab.asked(), lab.kept().len()), (vec![], 1));
    }

    /// What is not the file the list names is not kept, and says so: another
    /// hash, cut off, longer, not there, no list, another language's, not a
    /// language's at all. The control: the right one after them all.
    #[test]
    fn what_is_not_the_lists_file_is_not_kept() {
        let lab = Lab::new("bad");
        let es = es();
        let list = line("es", &es, FORMAT);
        let mut spoiled = es.clone();
        *spoiled.last_mut().unwrap() ^= 1;
        let fr = file::write("fr", "u\tBank\tBanque\n");
        let page = b"<!DOCTYPE html>".to_vec();
        let named = |b: &[u8]| line("es", b, FORMAT);
        let tries: [(&str, Vec<(&str, Vec<u8>)>); 7] = [
            ("another hash", vec![(LIST, list.clone().into()), ("es.eqlang", spoiled)]),
            ("cut off", vec![(LIST, list.clone().into()), ("es.eqlang", es[..es.len() / 2].to_vec())]),
            ("longer", vec![(LIST, list.clone().into()), ("es.eqlang", [&es[..], &[0; 99]].concat())]),
            ("not there", vec![(LIST, list.clone().into())]),
            ("no list", vec![("es.eqlang", es.clone())]),
            ("another's", vec![(LIST, named(&fr).into()), ("es.eqlang", fr)]),
            ("no language's", vec![(LIST, named(&page).into()), ("es.eqlang", page)]),
        ];
        for (what, files) in &tries {
            lab.release(&files.iter().map(|(n, b)| (*n, &b[..])).collect::<Vec<_>>());
            pick("es");
            assert_eq!(lab.settled("es"), State::Failed, "{what}");
            assert_eq!(lab.kept(), Vec::<String>::new(), "{what}");
        }
        assert_eq!(crate::language::note("es"), "Download failed: pick it again");
        lab.release(&[(LIST, line("es", &es, FORMAT + 1).as_bytes()), ("es.eqlang", &es)]);
        lab.asked();
        pick("es");
        assert_eq!((lab.settled("es"), lab.asked()), (State::Newer, vec![LIST.to_string()]));
        pick("tr");
        assert_eq!((lab.settled("tr"), lab.asked()), (State::None, vec![LIST.to_string()]));
        lab.release(&[(LIST, (line("es", &es, FORMAT + 1) + &list).as_bytes()), ("es.eqlang", &es)]);
        pick("es");
        assert_eq!((lab.settled("es"), lab.kept().len()), (State::Fetched, 1), "the control: this format's line of two");
    }

    /// The start: with the file here it plays at once, the release asked
    /// behind it, and another file there is the next start's; one missing,
    /// cut or spoiled is English and fetched again.
    #[test]
    fn a_start_in_a_language() {
        let lab = Lab::new("start");
        let (old, new) = (es(), file::write("es", "u\tBank\tBanco nuevo\n"));
        lab.release(&[(LIST, line("es", &old, FORMAT).as_bytes()), ("es.eqlang", &old)]);
        assert!(open("es").is_none(), "not here yet");
        assert_eq!(lab.settled("es"), State::Fetched);
        lab.asked();

        let wait = |n: usize| {
            let t = Instant::now();
            while lab.asked.lock().unwrap().len() < n && t.elapsed() < Duration::from_secs(20) {
                std::thread::sleep(Duration::from_millis(5));
            }
            std::thread::sleep(Duration::from_millis(100));
            lab.asked()
        };
        assert_eq!(open("es").unwrap().exact("Bank"), Some("Banco"));
        assert_eq!((wait(1), state("es")), (vec![LIST.to_string()], State::Here), "the same file: the list alone");

        lab.release(&[(LIST, line("es", &new, FORMAT).as_bytes()), ("es.eqlang", &new)]);
        assert_eq!(open("es").unwrap().exact("Bank"), Some("Banco"), "not held up for it");
        assert_eq!((wait(2).len(), lab.comes_to("es", State::Fetched)), (2, State::Fetched));
        assert_eq!(open("es").unwrap().exact("Bank"), Some("Banco nuevo"));
        wait(1);

        // the release gone: the file here plays on, unremarked
        lab.release(&[]);
        assert!(open("es").is_some());
        assert_eq!((wait(1).len(), state("es")), (1, State::Here));

        lab.release(&[(LIST, line("es", &new, FORMAT).as_bytes()), ("es.eqlang", &new)]);
        let mut newer = new.clone();
        newer[8] = 9;
        for bad in [&new[..new.len() / 2], &b""[..], b"not a language's", &newer, &file::write("fr", "")] {
            std::fs::write(lab.packs.path("es"), bad).unwrap();
            assert!(open("es").is_none());
            assert_eq!(lab.settled("es"), State::Fetched);
            assert!(open("es").is_some());
            wait(1);
        }
        assert_eq!(lab.kept(), ["es.eqlang"], "nothing left beside it");
        // asked to ask for nothing
        lab.asked();
        assert!(lab.packs.open("es", false, false).is_some() && lab.packs.open("fr", false, false).is_none());
        std::thread::sleep(Duration::from_millis(100));
        assert_eq!((lab.asked(), state("fr")), (vec![], State::Here));
    }

    /// Auto Download off: a start asks for nothing, with a file here or none,
    /// and says to pick the language again when there is none; a pick fetches
    /// one, a newer one, and one in place of a file cut short. The control,
    /// first and last: on, the start asks.
    #[test]
    fn auto_download_off_leaves_it_to_a_pick() {
        use crate::settings::{self, ClientOptions};
        settings::testing::reset(false);
        let auto = |on| settings::set_client(ClientOptions { language_auto: on, ..settings::client() });
        let lab = Lab::new("auto");
        let (old, new) = (es(), file::write("es", "u\tBank\tCaja\n"));
        let release = |b: &[u8]| lab.release(&[(LIST, line("es", b, FORMAT).as_bytes()), ("es.eqlang", b)]);
        let quiet = || {
            std::thread::sleep(Duration::from_millis(150));
            lab.asked()
        };
        let on_disk = || std::fs::read(lab.packs.dir.join("es.eqlang")).unwrap();
        // a look that is not shown: over once it came to `end`, `n` asked for
        let looked = |n: usize, end: State| {
            let t = Instant::now();
            while lab.asked.lock().unwrap().len() < n || state("es") != end {
                assert!(t.elapsed() < Duration::from_secs(20), "no look");
                std::thread::sleep(Duration::from_millis(5));
            }
            lab.asked()
        };
        release(&old);

        auto(false);
        assert!(open("es").is_none());
        assert_eq!((quiet(), lab.kept()), (vec![], vec![]));
        assert_eq!(crate::language::note("es"), "Download failed: pick it again");
        pick("es");
        assert_eq!((lab.settled("es"), lab.asked()), (State::Fetched, vec![LIST.to_string(), "es.eqlang".to_string()]));

        release(&new);
        assert!(open("es").is_some());
        assert_eq!((quiet(), on_disk() == old, state("es")), (vec![], true, State::Here), "the file it has, and no look");
        pick("en");
        assert_eq!(quiet(), Vec::<String>::new());
        pick("es");
        assert_eq!(state("es"), State::Here, "one that plays is here: the look is not shown");
        assert_eq!((looked(2, State::Fetched), on_disk() == new), (vec![LIST.to_string(), "es.eqlang".to_string()], true));
        pick("es");
        assert_eq!((looked(1, State::Here), quiet()), (vec![LIST.to_string()], vec![]), "the newest is here");

        std::fs::write(lab.packs.dir.join("es.eqlang"), &new[..new.len() / 2]).unwrap();
        assert!(open("es").is_none());
        assert_eq!(quiet(), Vec::<String>::new());
        pick("es");
        assert_eq!((lab.settled("es"), on_disk() == new), (State::Fetched, true));

        release(&old);
        auto(true);
        lab.asked();
        assert!(open("es").is_some());
        assert_eq!((looked(2, State::Fetched), on_disk() == old), (vec![LIST.to_string(), "es.eqlang".to_string()], true), "on: the start looks");
        settings::testing::reset(false);
    }

    #[test]
    fn the_list_read() {
        let sha = "ab".repeat(32);
        let e = |l: &str| entry(l, "es");
        assert_eq!(e(&format!("# code\nfr fr.eqlang 9 {sha} 1 Français\nes es.eqlang 7 {} 1 Español (España)\n", sha.to_uppercase())).unwrap(), Entry { file: "es.eqlang".into(), size: 7, sha256: sha.clone() });
        for bad in ["../es.eqlang", "a/b", ".es", "http://x/y", "a\\b"] {
            assert_eq!(e(&format!("es {bad} 7 {sha} 1 Español")), Err(State::None), "{bad}");
        }
        assert_eq!(e(&format!("es es.eqlang 99999999999 {sha} 1 x")), Err(State::None));
        assert_eq!(e("es es.eqlang 7 abcd 1 x\nes\n\n"), Err(State::None));
        assert_eq!(e(&format!("es es.eqlang 7 {sha} 2 x")), Err(State::Newer));
        assert_eq!(e(&format!("es es.eqlang 7 {sha} 0 x")), Err(State::None));
    }

    #[test]
    fn a_pages_letters_there_and_back() {
        for n in [0usize, 1, 2, 14, 15, 16, 100, 40_000] {
            let b: Vec<u8> = (0..n).map(|i| (i * 7919 >> 3) as u8).collect();
            let s = letters(&b);
            assert_eq!(bytes(&s).as_deref(), Some(&b[..]), "{n}");
            assert!(s.chars().count() <= n * 8 / 15 + 3 && s.chars().all(|c| c.len_utf16() == 1));
            if n > 0 {
                assert_eq!(bytes(&s[..s.len() - s.chars().next_back().unwrap().len_utf8()]), None, "cut");
            }
        }
        assert_eq!((bytes(""), bytes("ab")), (None, None));
    }

    /// The release's own files through the client's own fetch, from a server
    /// one runs over them (`$EQOA_LANG_TEST_URL`, `python -m http.server` in the
    /// lab's dist/lang).
    #[test]
    fn the_files_there_are_downloaded() {
        let Ok(base) = std::env::var("EQOA_LANG_TEST_URL") else {
            eprintln!("SKIP: no EQOA_LANG_TEST_URL");
            return;
        };
        let lab = Lab::new("real");
        PACKS.with(|p| p.borrow_mut().as_mut().unwrap().base = base);
        let mut had = 0;
        for l in &lang::LANGUAGES[1..] {
            pick(l.code);
            let s = lab.settled(l.code);
            eprintln!("{}: {s:?}", l.code);
            if s == State::Fetched {
                let t = Instant::now();
                let p = open(l.code).unwrap();
                eprintln!("{}: opened in {:.1} ms", l.code, t.elapsed().as_secs_f64() * 1000.0);
                assert!(p.exact("Language").is_some() && p.characters().len() > 50);
                had += 1;
            } else {
                assert_eq!(s, State::None);
            }
        }
        assert!(had > 0);
    }
}
