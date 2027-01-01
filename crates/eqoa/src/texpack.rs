//! Texture packs and texture dumps, PCSX2's: one pack works in PCSX2 and here
//! (the user, 2026-11-08: "Vanilla loads PCSX2 replacement packs as they are
//! (same folder layout and file names, PNG and DDS, HD sizes) and can dump
//! its textures under PCSX2's names, so one pack works in both. An Extended
//! page row turns packs on and off.").
//!
//! Where (`place`): `<serial>/replacements` and `<serial>/dumps`, as PCSX2
//! keeps them in its own (`EmuFolders::Textures`), in a `textures` folder
//! beside the program, where a player finds it (the user, 2026-11-09: "lets
//! put the dumps/replacements in a folder next to the binary, so players
//! can find it easy"; `program_folder`): the program's own folder, a Mac
//! app's the folder holding the `.app` (not the bundle's inside), an
//! AppImage's the folder of `$APPIMAGE` (not its read-only mount). Where the
//! game cannot write there (Program Files, /usr/bin, a read-only disk) it is
//! `textures` in the config directory (`settings::config_dir`:
//! `$EQOA_CONFIG`, else `eqoa-rs` in the platform's), as it was before
//! 2026-11-09, and the Extended page says so; on Android, which has no
//! program folder of a player's, always. The config directory's from before
//! is moved beside the program the first time it is wanted (one rename: on
//! the same disk only), else read after the new one (`resolve`). The updater
//! never touches it (it renames the program's own file and its `.old`s). The
//! serial is the Frontiers disc's, `SLUS-20744`, and a texture off the 2002
//! disc (the 2002 art, `era`) the 2002 disc's, `SLUS-20470`. A pack's folder
//! is read at any depth, its names in any case, as PCSX2 reads it
//! (`ReloadReplacementMap`); a run that keeps no settings (the test
//! commands) has no folder, so nothing changes a test's picture.
//! Extended > Textures > Texture Folder shows the Frontiers disc's folder in
//! the system's file manager (`open_folder`).
//!
//! A file is named as PCSX2 names the texture (`esf::pcsx2`): every name it
//! can give it is looked for, the whole mip chain's first, then the base's
//! alone, then each farther chain's (`GsTexture::names`), and the first
//! found stands in for the texture. PNG (8 bits, RGB or RGBA; a picture
//! without alpha takes 0x80, the GS's 1.0, as PCSX2 gives it) and DDS (BC1,
//! BC2, BC3 and BC7, the uncompressed forms PCSX2 reads, its own mip levels)
//! of any size: a larger one is drawn with its own levels, made as each half
//! the one before where the file has none, and sampled that many levels
//! farther on (`render::level_shift`), so it adds detail near and keeps the
//! game's texel density in the distance. Its bytes are the GS's, as the
//! game's own are (an alpha of 0x80 is the GS's 1.0).
//!
//! Read off the frame (the owner, 2026-11-09: "lets make texture packs load
//! async"): a pack's folder is read on a thread of its own, every file's
//! name and header (`Index::scan`), and the pack set at the first frame
//! after (`sync`); each stand-in is read and decoded on the pack's own
//! thread (`Reader`) the first time it is wanted, its texture made at once
//! at its size with the surface's own levels drawn into it, and its levels
//! written over them at a frame's start once read (`render::standin`), so
//! no frame waits for a file. The 2D layer draws the surface's own and puts
//! the stand-in in its place once read (`image`, `UiAssets::poll`). A shot
//! reads each as it is asked for (`sync_now`), as all did before.
//!
//! Dumps: each texture made while Dump Textures is on is written to `dumps`
//! under every name PCSX2 gives it (each picture its first level, as PCSX2's
//! dump of that name is: what PCSX2 writes as it meets the texture near and
//! far, with Mipmapping on or off), byte for byte the picture PCSX2 dumps; a
//! file there already is left as it is. A thread writes them.
//!
//! Off (the default) nothing is set and every texture is the game's own,
//! byte for byte. A change to either row makes every texture again
//! (`generation`): the world's zones, the sky, the creatures, the effects
//! and the 2D layer (`App::retexture`).

use crate::texcache::{self, Prio};
use esf::pcsx2::Name;
use render::ui::Picture;
use render::wgpu;
use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock, Weak};

/// The 2002 disc's serial (EverQuest Online Adventures, SLUS-20470), whose
/// folder a texture off that disc is looked for and dumped in.
pub const SERIAL_2002: &str = "SLUS-20470";

/// The serial whose folder holds a texture off the disc of `era`.
pub fn serial(era: esf::Era) -> &'static str {
    match era {
        esf::Era::Frontiers => esf::pcsx2::SERIAL,
        esf::Era::Y2002 => SERIAL_2002,
    }
}

// ---- where the folders are ------------------------------------------------------

/// What this run's `textures` folder is beside (`Place::beside`).
#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub enum Beside {
    /// The program, by its name as a player finds it (`eqoa.exe`, a Mac's
    /// `Eqoa.app`, an `.AppImage`).
    Program(String),
    /// The settings, in the config directory (`config`, its folder's name:
    /// `eqoa-rs`), the program's folder (`program`'s) being one the game
    /// cannot write to.
    Settings { program: String, config: String },
    /// The settings, on a platform with no program folder of a player's
    /// (Android).
    Only,
}

/// A name as the Extended page's notes say it, which have room for about 30
/// characters beside Back: as it is up to 12 (`eqoa.exe`, `Eqoa.app`), else
/// `long` (the release's bare download's, an AppImage's).
fn shown<'a>(name: &'a str, long: &'a str) -> &'a str {
    if name.chars().count() <= 12 { name } else { long }
}

impl Beside {
    /// The folder as the note on Texture Packs says it, after "12 in": the
    /// program's `textures` ("eqoa.exe's textures"), or the settings'
    /// ("eqoa-rs's textures"); on Android, as before 2026-11-09.
    pub fn packs(&self) -> String {
        match self {
            Beside::Program(n) => format!("{}'s textures", shown(n, "the game")),
            Beside::Settings { config, .. } if config.chars().count() <= 12 => format!("{config}'s textures"),
            Beside::Settings { .. } => "the settings' textures".to_string(),
            Beside::Only => format!("textures/{}", esf::pcsx2::SERIAL),
        }
    }

    /// What the note on Texture Folder says: where it is ("Beside
    /// eqoa.exe"), or why it is the settings' instead ("eqoa.exe's folder is
    /// read-only").
    pub fn folder(&self) -> String {
        match self {
            Beside::Program(n) => format!("Beside {}", shown(n, "the game")),
            Beside::Settings { program, .. } if program.chars().count() <= 12 => format!("{program}'s folder is read-only"),
            Beside::Settings { .. } => "The game's folder is read-only".to_string(),
            Beside::Only => "In the settings".to_string(),
        }
    }
}

/// This run's textures folders (`place`, `resolve`).
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub struct Place {
    /// The `textures` folder: each disc's packs read here first and its
    /// dumps written here.
    pub dir: PathBuf,
    /// Another read after it: the config directory's from before, where it
    /// could not be moved beside the program (another disk), or, the
    /// program's folder being one the game cannot write to, one there.
    pub also: Option<PathBuf>,
    pub beside: Beside,
    /// The config directory's from before, moved to `dir` as this was found.
    pub moved: Option<PathBuf>,
    /// What went otherwise (for the log): why that one was not moved, or
    /// why the program's folder cannot be written to.
    pub why: Option<String>,
}

/// The folder a player finds the program at `exe` in, and its name there:
/// the program's own folder; on a Mac (`mac`) an app's
/// (`<name>.app/Contents/MacOS/<exe>`) the folder holding the app, not the
/// bundle's inside; an AppImage's (`appimage`: `$APPIMAGE`, and `$APPDIR`,
/// the read-only mount it runs from) the folder of the image, when the
/// program runs from inside that mount (one started by an AppImage, and so
/// given its variables, is not one).
#[cfg(not(target_arch = "wasm32"))]
pub fn program_folder(exe: &Path, appimage: Option<(&Path, &Path)>, mac: bool) -> Option<(PathBuf, String)> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    if let Some((image, mount)) = appimage
        && image.is_absolute()
        && mount.is_absolute()
        && exe.starts_with(mount)
        && let (Some(dir), Some(n)) = (image.parent(), name(image))
    {
        return Some((dir.to_path_buf(), n));
    }
    if mac {
        let up = |p: &Path, want: &str| p.parent().filter(|d| d.file_name().is_some_and(|n| n == want)).map(Path::to_path_buf);
        if let Some(app) = up(exe, "MacOS").and_then(|m| up(&m, "Contents")).and_then(|c| c.parent().map(Path::to_path_buf))
            && app.extension().is_some_and(|e| e.eq_ignore_ascii_case("app"))
            && let (Some(dir), Some(n)) = (app.parent(), name(&app))
        {
            return Some((dir.to_path_buf(), n));
        }
    }
    Some((exe.parent()?.to_path_buf(), name(exe)?))
}

/// The running program's folder and name (`program_folder`): its path
/// with links resolved (on Linux the system's already is; a Mac's may be a
/// link's), and an AppImage's variables.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
fn program() -> Option<(PathBuf, String)> {
    let exe = std::env::current_exe().ok()?;
    // (not on Windows: its resolved paths are `\\?\` ones, which Explorer
    // does not take)
    #[cfg(unix)]
    let exe = std::fs::canonicalize(&exe).unwrap_or(exe);
    let appimage = std::env::var_os("APPIMAGE").zip(std::env::var_os("APPDIR")).map(|(i, m)| {
        let m = PathBuf::from(m);
        (PathBuf::from(i), std::fs::canonicalize(&m).unwrap_or(m))
    });
    program_folder(&exe, appimage.as_ref().map(|(i, m)| (i.as_path(), m.as_path())), cfg!(target_os = "macos"))
}

/// Whether the game can write in `dir`, made when it is not there: a file
/// written in it and taken away, the one test every refusal answers
/// (permissions, a read-only disk or mount, Windows' protected folders); a
/// folder made for the test and then refused a file is taken away again.
#[cfg(not(target_arch = "wasm32"))]
fn writable(dir: &Path) -> std::io::Result<()> {
    let made = !dir.is_dir();
    std::fs::create_dir_all(dir)?;
    let probe = dir.join(".eqoa-write-test");
    let r = std::fs::write(&probe, b"");
    if r.is_ok() {
        // (a file a scanner holds a moment longer is still a written one)
        let _ = std::fs::remove_file(&probe);
    } else if made {
        let _ = std::fs::remove_dir(dir);
    }
    r
}

/// The folders for a program found in `program` (its folder and the name
/// shown for it, `program_folder`; none on Android) and settings kept in
/// `config`. The first time, `config`'s `textures` is moved beside the
/// program, where none is there yet: one rename, so only on the same disk
/// (another's is refused), and only a folder itself (a link to one is left,
/// as a relative one would point elsewhere moved); one not moved is read
/// after the new one, which takes the dumps. Where the program's folder
/// cannot be written to (`writable`), `config`'s is the folder, as before,
/// and one beside the program is read after it.
#[cfg(not(target_arch = "wasm32"))]
pub fn resolve(program: Option<(&Path, &str)>, config: &Path) -> Place {
    let old = config.join("textures");
    let Some((folder, name)) = program else {
        return Place { dir: old, also: None, beside: Beside::Only, moved: None, why: None };
    };
    let new = folder.join("textures");
    if new == old {
        return Place { dir: new, also: None, beside: Beside::Program(name.to_string()), moved: None, why: None };
    }
    let (mut moved, mut why) = (None, None);
    let a_folder = std::fs::symlink_metadata(&old).is_ok_and(|m| m.is_dir());
    if a_folder && std::fs::symlink_metadata(&new).is_err() {
        match std::fs::rename(&old, &new) {
            Ok(()) => moved = Some(old.clone()),
            Err(e) => why = Some(format!("{} was not moved there ({e})", old.display())),
        }
    }
    match writable(&new) {
        Ok(()) => Place { also: old.is_dir().then(|| old.clone()), dir: new, beside: Beside::Program(name.to_string()), moved, why },
        Err(e) => {
            let config = config.file_name().map_or_else(|| "the settings".to_string(), |n| n.to_string_lossy().into_owned());
            let why = Some(format!("{} cannot be written to ({e})", folder.display()));
            Place { also: new.is_dir().then(|| new.clone()), dir: old, beside: Beside::Settings { program: name.to_string(), config }, moved: None, why }
        }
    }
}

/// This run's folders (`resolve`): natively, while it keeps its settings
/// (none in a page, nor in a run that keeps none, the test commands'),
/// found the first time they are wanted (Texture Packs or Dump Textures
/// on, or the Texture Folder row chosen) and kept for the run.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
pub fn place() -> Option<Place> {
    static FOUND: Mutex<Option<(PathBuf, Place)>> = Mutex::new(None);
    let config = crate::settings::config_dir()?;
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((c, p)) = found.as_ref()
        && *c == config
    {
        return Some(p.clone());
    }
    let program = if cfg!(target_os = "android") { None } else { program() };
    let p = resolve(program.as_ref().map(|(d, n)| (d.as_path(), n.as_str())), &config);
    if let Some(from) = &p.moved {
        crate::say(&format!("textures: {} moved to {}, beside the program", from.display(), p.dir.display()));
    }
    match (&p.beside, &p.why) {
        (Beside::Settings { .. }, Some(why)) => crate::say(&format!("textures: {why}: the textures folder is {} instead", p.dir.display())),
        (_, Some(why)) => crate::say(&format!("textures: {why}: it is read after {}", p.dir.display())),
        _ => {}
    }
    *found = Some((config, p.clone()));
    Some(p)
}

#[cfg(all(not(test), target_arch = "wasm32"))]
pub fn place() -> Option<Place> {
    None
}

/// A test's folders (`testing::set_place`): none unless it gives some.
#[cfg(test)]
pub fn place() -> Option<Place> {
    testing::PLACE.with(|p| p.borrow().clone())
}

/// `textures/<serial>`, where the serial's packs and dumps are (`place`);
/// none in a page or a run that keeps no settings.
pub fn root(era: esf::Era) -> Option<PathBuf> {
    place().map(|p| p.dir.join(serial(era)))
}

/// Extended > Textures > Texture Folder: the folder the Frontiers disc's
/// packs go in and its dumps are written to (`textures/SLUS-20744`, its
/// `replacements` made in it as PCSX2 makes it) shown in the system's file
/// manager (Explorer, the Finder, the desktop's through xdg-open). False
/// with no folder (a run that keeps no settings) or nothing to show it.
pub fn open_folder() -> bool {
    let Some(dir) = root(esf::Era::Frontiers) else { return false };
    if child(&dir, "replacements").is_none() {
        let _ = std::fs::create_dir_all(dir.join("replacements"));
    }
    show(&dir)
}

/// `dir` in the system's file manager.
#[cfg(all(not(test), not(target_arch = "wasm32"), not(target_os = "android")))]
fn show(dir: &Path) -> bool {
    use std::process::{Command, Stdio};
    let program: PathBuf = if cfg!(windows) {
        std::env::var_os("SystemRoot").map_or_else(|| "explorer.exe".into(), |r| PathBuf::from(r).join("explorer.exe"))
    } else if cfg!(target_os = "macos") {
        "open".into()
    } else {
        "xdg-open".into()
    };
    // none of this program's streams: its stderr is the log's pipe
    // (`logfile`), which a file manager it starts would outlive
    match Command::new(&program).arg(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn() {
        Ok(mut c) => {
            crate::say(&format!("textures: {} shown", dir.display()));
            // waited for, so that it does not linger as a zombie
            let _ = std::thread::Builder::new().name("texture folder".into()).spawn(move || {
                let _ = c.wait();
            });
            true
        }
        Err(e) => {
            crate::say(&format!("textures: {} did not show {} ({e})", program.display(), dir.display()));
            false
        }
    }
}

/// Nothing shows a folder in a page or an Android app.
#[cfg(all(not(test), any(target_arch = "wasm32", target_os = "android")))]
fn show(_dir: &Path) -> bool {
    false
}

/// A test's: the folder noted (`testing::shown`), shown if it is there.
#[cfg(test)]
fn show(dir: &Path) -> bool {
    testing::SHOWN.with(|s| s.borrow_mut().push(dir.to_path_buf()));
    dir.is_dir()
}

#[cfg(test)]
pub mod testing {
    use super::Place;
    use std::cell::RefCell;
    use std::path::PathBuf;

    thread_local! {
        pub static PLACE: RefCell<Option<Place>> = const { RefCell::new(None) };
        pub static SHOWN: RefCell<Vec<PathBuf>> = const { RefCell::new(Vec::new()) };
    }

    /// This thread's folders (`place`), and none shown yet.
    pub fn set_place(p: Option<Place>) {
        PLACE.with(|x| *x.borrow_mut() = p);
        SHOWN.with(|s| s.borrow_mut().clear());
    }

    /// The folders `open_folder` showed on this thread.
    pub fn shown() -> Vec<PathBuf> {
        SHOWN.with(|s| s.borrow().clone())
    }
}

/// `dir`'s child named `name` in any case (PCSX2 warns of a folder named in
/// the wrong case, which a case-sensitive disk does not find): the exact one
/// first.
fn child(dir: &Path, name: &str) -> Option<PathBuf> {
    let exact = dir.join(name);
    if exact.is_dir() {
        return Some(exact);
    }
    std::fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).find(|p| p.is_dir() && p.file_name().is_some_and(|n| n.to_string_lossy().eq_ignore_ascii_case(name)))
}

/// A pack's files by the name each gives (`Name::parse`), the size each
/// one's header gives (the base's), and the CLUT hashes among them, which a
/// texture's are looked up by first.
#[derive(Default)]
pub struct Index {
    pub files: HashMap<Name, PathBuf>,
    sizes: HashMap<Name, (u32, u32)>,
    cluts: HashSet<u64>,
}

impl Index {
    /// Every PNG and DDS under `dir`, at any depth, whose name PCSX2 reads
    /// and whose header reads (`header_size`: a stand-in's texture is made
    /// at its size before it is read); of two with one name the first in
    /// path order.
    pub fn scan(dir: &Path) -> Index {
        let mut paths = Vec::new();
        // a folder's depth kept, so a link back up does not go round for ever
        let mut dirs = vec![(dir.to_path_buf(), 0)];
        while let Some((d, depth)) = dirs.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let p = e.path();
                if p.is_dir() {
                    if depth < 16 {
                        dirs.push((p, depth + 1));
                    }
                } else if loader(&p).is_some() {
                    paths.push(p);
                }
            }
        }
        paths.sort();
        let mut ix = Index::default();
        for p in paths {
            let Some(n) = p.file_name().and_then(|f| Name::parse(&f.to_string_lossy())) else { continue };
            if ix.files.contains_key(&n) {
                continue;
            }
            let Some(size) = header_size(&p) else {
                crate::say(&format!("textures: {}: not a picture PCSX2 reads", p.display()));
                continue;
            };
            ix.cluts.insert(n.clut_hash);
            ix.sizes.insert(n, size);
            ix.files.insert(n, p);
        }
        ix
    }

    /// Every PNG and DDS under each of `dirs` (`scan`), the first folder's
    /// over a later one's of the same name.
    pub fn scan_all(dirs: impl IntoIterator<Item = PathBuf>) -> Index {
        let mut ix = Index::default();
        for d in dirs {
            let one = Index::scan(&d);
            for (n, p) in one.files {
                if let std::collections::hash_map::Entry::Vacant(e) = ix.files.entry(n) {
                    e.insert(p);
                    ix.cluts.insert(n.clut_hash);
                    ix.sizes.insert(n, one.sizes[&n]);
                }
            }
        }
        ix
    }

    /// The file standing in for a surface, the name it was found by and its
    /// base's size: of `names` (`GsTexture::names`, in its order) the first
    /// a file has.
    fn find(&self, names: &[(Name, usize)]) -> Option<(PathBuf, Name, (u32, u32))> {
        names.iter().find_map(|&(n, _)| Some((self.files.get(&n)?.clone(), n, *self.sizes.get(&n)?)))
    }
}

/// What a file is read as: by its extension, `png` or `dds` in any case.
pub(crate) fn loader(p: &Path) -> Option<&'static str> {
    let e = p.extension()?.to_string_lossy().to_ascii_lowercase();
    match e.as_str() {
        "png" => Some("png"),
        "dds" => Some("dds"),
        _ => None,
    }
}

/// The size a picture's header gives (a PNG's IHDR, a DDS's header), its
/// first 24 bytes read: what a stand-in's texture is made at before the
/// file is read (`render::standin`).
pub fn header_size(p: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut b = [0u8; 24];
    std::fs::File::open(p).ok()?.read_exact(&mut b).ok()?;
    let be = |at: usize| u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
    let size = match loader(p)? {
        "png" => (b[..8] == *b"\x89PNG\r\n\x1a\n" && b[12..16] == *b"IHDR").then(|| (be(16), be(20)))?,
        _ => (u32_at(&b, 0) == Some(0x2053_4444)).then(|| (u32_at(&b, 16).unwrap_or(0), u32_at(&b, 12).unwrap_or(0)))?,
    };
    (size.0 > 0 && size.1 > 0 && size.0 < 32768 && size.1 < 32768).then_some(size)
}

/// What a surface is known by in `Pack::looked`: its DictID, its disc, where
/// its palette is in its container's bytes and how long they are (one
/// DictID is one record in a view, but a file's own surfaces are also read
/// straight off it: `UiAssets`).
type Key = (i32, bool, usize, usize);

fn key(d: &[u8], s: &esf::Surface, era: esf::Era) -> Key {
    (s.dict_id, era == esf::Era::Y2002, s.pal_off, d.len())
}

/// A surface's stand-in file and its base's size (`Index::find`), or none.
type StandIn = Option<(Arc<Path>, (u32, u32))>;

/// How the pack's files are made ready (`texcache`): the rows' Precache
/// Textures and Pack Compression (0 Auto, 1 Off, 2 On), and what the card
/// takes (`render::packed::compressed_textures`, `render::PackLimits`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opts {
    pub precache: bool,
    pub compress: u8,
    pub bc: bool,
    pub max_side: u32,
}

impl Default for Opts {
    fn default() -> Self {
        Opts { precache: false, compress: 0, bc: false, max_side: render::pack_limits().max_side }
    }
}

/// A surface waiting for its file: the texture key its placeholder was made
/// under, and how many levels it keeps (`level_count`).
struct Waiter {
    texkey: u64,
    want: usize,
    model: bool,
    /// The first levels it is wanted without (`render::detail`).
    skip: u32,
    /// What its levels are put through first (a dye's, a tint's).
    recipe: Option<render::detail::Recipe>,
}

/// Where a picture of the 2D layer's finds its file once read (`Wanted`).
type Slot = OnceLock<Arc<texcache::Prepared>>;

/// The files being made ready and those made (`texcache::Ram`).
#[derive(Default)]
struct Loads {
    /// Queued, with the most any asker wants each.
    queued: HashMap<Arc<Path>, Prio>,
    /// Being made ready by a worker now.
    loading: HashSet<Arc<Path>>,
    waiting: HashMap<Arc<Path>, Vec<Waiter>>,
    /// The 2D layer's pictures waiting for theirs, each until its `Wanted`
    /// goes.
    pictures: HashMap<Arc<Path>, Vec<Weak<Slot>>>,
    /// Those that would not read (the surface's own drawn).
    failed: HashSet<Arc<Path>>,
    ram: texcache::Ram<Arc<Path>>,
    /// The precache stopped for want of memory.
    full: bool,
}

type ModelResult = (u64, Option<Arc<render::packed::Packed>>);

#[derive(Default)]
struct ModelResults {
    ready: VecDeque<ModelResult>,
    bytes: u64,
    closed: bool,
}

/// What the pack's workers and the frame share.
struct Shared {
    loads: Mutex<Loads>,
    /// Stand-ins made ready, by the texture key each placeholder was made
    /// under (`render::Pack::take_ready`).
    ready: Mutex<render::standin::Ready>,
    models: Mutex<ModelResults>,
    model_room: Condvar,
    queue: texcache::Queue<Arc<Path>>,
    want: texcache::Want,
    disk: Option<texcache::Disk>,
    ram_budget: u64,
    /// How the files came, this pack: off the disk cache, a DDS's own
    /// blocks, decoded now; and the milliseconds the workers spent.
    cached: AtomicUsize,
    blocks: AtomicUsize,
    decoded: AtomicUsize,
    busy_ms: AtomicU64,
    /// A test's hold on the workers: nothing is made ready while it is taken.
    #[cfg(test)]
    hold: Mutex<()>,
}

impl Shared {
    /// `path` made ready (`texcache::prepare`), timed and counted.
    fn prepare(&self, path: &Path) -> Result<Arc<texcache::Prepared>, String> {
        let t = web_time::Instant::now();
        let p = texcache::prepare(path, self.want, self.disk.as_ref());
        self.busy_ms.fetch_add(t.elapsed().as_millis() as u64, Ordering::Relaxed);
        let p = p?;
        match p.how {
            texcache::How::Cached => &self.cached,
            texcache::How::Blocks => &self.blocks,
            texcache::How::Decoded => &self.decoded,
        }
        .fetch_add(1, Ordering::Relaxed);
        // `EQOA_TEXTURES_LOG`: each stand-in said as it is made ready
        if std::env::var_os("EQOA_TEXTURES_LOG").is_some() {
            let (w, h, n) = p.packed.size();
            crate::say(&format!("textures: {} ready, {w}x{h}x{n} {:?} ({:?})", path.display(), p.packed.format, p.how));
        }
        Ok(Arc::new(p))
    }

    /// A worker's job: `path` made ready unless it is already (or another
    /// worker has it), kept in memory at the most any asker wants it, and
    /// handed to every placeholder waiting for it.
    fn run(&self, path: Arc<Path>) {
        {
            let mut l = self.loads.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(p) = l.ram.get(&path, Prio::Drawn) {
                // ready already: handed to placeholders made meanwhile
                // (deferred, `ask_full`)
                let waiters = l.waiting.remove(&path).unwrap_or_default();
                hand(&p, l.pictures.remove(&path));
                drop(l);
                self.serve(&p, &waiters);
                return;
            }
            if l.loading.contains(&path) {
                return;
            }
            if !l.queued.contains_key(&path) {
                // one in memory when it was asked for has no entry
                // (`ask_drawn`): let go of before its turn, it is read again
                // for whoever waits
                if !l.waiting.contains_key(&path) && !l.pictures.contains_key(&path) {
                    return;
                }
                l.queued.insert(path.clone(), Prio::Drawn);
            }
            l.loading.insert(path.clone());
        }
        #[cfg(test)]
        let _held = self.hold.lock().unwrap_or_else(|e| e.into_inner());
        let made = self.prepare(&path);
        let mut l = self.loads.lock().unwrap_or_else(|e| e.into_inner());
        l.loading.remove(&path);
        let prio = l.queued.remove(&path).unwrap_or(Prio::Background);
        let waiters = l.waiting.remove(&path).unwrap_or_default();
        let pictures = l.pictures.remove(&path);
        let p = match made {
            Ok(p) => p,
            Err(e) => {
                crate::say(&format!("textures: {}: {e}", path.display()));
                l.failed.insert(path);
                drop(l);
                for w in waiters.iter().filter(|w| w.model) {
                    self.send_model(w.texkey, None);
                }
                return;
            }
        };
        hand(&p, pictures);
        let prio = if waiters.is_empty() { prio } else { Prio::Drawn };
        if !l.ram.insert(path, p.clone(), prio, self.ram_budget) && prio == Prio::Background && !l.full {
            // memory full of what is wanted more: the rest of the precache
            // waits to be asked for
            l.full = true;
            let n = self.queue.drop_all(Prio::Background);
            l.queued.retain(|_, p| *p != Prio::Background);
            crate::say(&format!("textures: precache stopped at {} MB of memory, {n} files left to read as they are wanted", l.ram.used() >> 20));
        }
        drop(l);
        self.serve(&p, &waiters);
    }

    /// Each placeholder waiting for `p` handed its levels (`take_ready`).
    fn serve(&self, p: &texcache::Prepared, waiters: &[Waiter]) {
        if waiters.is_empty() {
            return;
        }
        let mut raw_levels = HashMap::new();
        let mut ready = Vec::new();
        for w in waiters.iter().filter(|w| !w.model) {
            if let Some(levels) = raw_levels.entry(w.want).or_insert_with(|| {
                Some(Arc::new(texcache::images(&p.slice(w.want, self.want.max_side)?)))
            }) {
                ready.push((w.texkey, levels.clone()));
            }
        }
        self.ready.lock().unwrap_or_else(|e| e.into_inner()).extend(ready);
        for w in waiters.iter().filter(|w| w.model) {
            let p = p.slice(w.want, self.want.max_side).map(|p| match &w.recipe {
                Some(recipe) => {
                    let t = web_time::Instant::now();
                    let made = texcache::packed_rgba(recipe(texcache::images(&p)));
                    self.busy_ms.fetch_add(t.elapsed().as_millis() as u64, Ordering::Relaxed);
                    made
                }
                None => p,
            });
            self.send_model(w.texkey, p.map(|p| if w.skip > 0 { p.without(w.skip) } else { p }));
        }
    }

    /// Reserve space before copying mapped bytes. Workers wait away from
    /// the render thread and can be woken immediately when a pack is closed.
    fn send_model(&self, key: u64, data: Option<render::packed::Packed>) {
        let bytes = data.as_ref().map_or(0, |p| p.bytes());
        let limit = 32 << 20;
        let mut pending = self.models.lock().unwrap_or_else(|e| e.into_inner());
        while !pending.closed && bytes != 0 && pending.bytes != 0 && pending.bytes + bytes > limit {
            pending = self.model_room.wait(pending).unwrap_or_else(|e| e.into_inner());
        }
        if pending.closed {
            return;
        }
        pending.bytes += bytes;
        drop(pending);
        let data = data.map(|mut p| { p.make_resident(); Arc::new(p) });
        let mut pending = self.models.lock().unwrap_or_else(|e| e.into_inner());
        if !pending.closed {
            pending.ready.push_back((key, data));
        }
    }

    fn ask_drawn(&self, loads: &mut Loads, path: &Arc<Path>, waiter: Waiter) {
        let waiters = loads.waiting.entry(path.clone()).or_default();
        if waiters.iter().any(|w| w.texkey == waiter.texkey && w.model == waiter.model) {
            return;
        }
        waiters.push(waiter);
        // its use stamped: wanted now, it stays before the precache's
        if loads.ram.get(path, Prio::Drawn).is_some() {
            self.queue.push(path.clone(), Prio::Drawn);
        } else {
            self.queue(loads, path, Prio::Drawn);
        }
    }

    /// `path` queued at `prio` unless it is in memory, would not read, or is
    /// queued at that or more already. Whether it was.
    fn queue(&self, l: &mut Loads, path: &Arc<Path>, prio: Prio) -> bool {
        if l.ram.contains(path) || l.failed.contains(path) || l.queued.get(path).is_some_and(|&q| q >= prio) {
            return false;
        }
        l.queued.insert(path.clone(), prio);
        self.queue.push(path.clone(), prio);
        true
    }
}

/// `p` handed to each of `pictures` still waiting for it: its own, however
/// soon the memory lets go of it.
fn hand(p: &Arc<texcache::Prepared>, pictures: Option<Vec<Weak<Slot>>>) {
    for slot in pictures.iter().flatten().filter_map(Weak::upgrade) {
        let _ = slot.set(p.clone());
    }
}

/// The options' Texture Packs and Dump Textures, as set (`sync`): the packs'
/// files by name for each disc, each surface's file once looked up, the
/// files made ready (`texcache`) and the workers making them, and the
/// dumper.
pub struct Pack {
    generation: u64,
    packs: Option<[Index; 2]>,
    /// Each surface's stand-in file, looked up once.
    looked: Mutex<HashMap<Key, StandIn>>,
    shared: Arc<Shared>,
    /// No workers: each file made ready on the thread that asks, as it is
    /// asked for (a shot's one frame, `sync_now`).
    blocking: bool,
    /// How many files the precache was given.
    precache: usize,
    /// The packs' textures' bytes at their size (RGBA, every level), what
    /// Pack Compression's Auto weighs against the card's budget.
    total: u64,
    dumper: Option<Dumper>,
}

impl Drop for Pack {
    fn drop(&mut self) {
        // what it had not made ready is not made
        self.shared.queue.close();
        self.shared.models.lock().unwrap_or_else(|e| e.into_inner()).closed = true;
        self.shared.model_room.notify_all();
    }
}

/// Each `Pack` made, from 1 (its key bits: `render::LibraryTextures::key`).
static MADE: AtomicU64 = AtomicU64::new(0);

/// What a pack's memory and files are, for the Textures page (`Pack::stats`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    /// Files in memory, their bytes, the budget, the bytes of them mapped
    /// (the page cache's, every client's), and how many are compressed.
    pub ram_files: usize,
    pub ram_used: u64,
    pub ram_budget: u64,
    pub ram_shared: u64,
    pub compressed: usize,
    /// The precache: files given to it, and still queued; stopped full.
    pub precache: usize,
    pub queued: usize,
    pub full: bool,
    /// How the files came: off the disk cache, a DDS's own blocks, decoded.
    pub cached: usize,
    pub blocks: usize,
    pub decoded: usize,
    pub busy_ms: u64,
}

impl Pack {
    /// The packs' folders read (`load`, every file's header with them) and
    /// the dumps' made ready (`dump`) in this run's (`place`); `None` when it
    /// has none. Its files made ready by workers of their own unless
    /// `blocking`.
    pub fn new(load: bool, dump: bool, blocking: bool, opts: Opts) -> Option<Pack> {
        if !(load || dump) {
            return None;
        }
        Some(Pack::at(&place()?, load, dump, blocking, opts))
    }

    /// The packs read and the dumps made ready in `place`'s folders: each
    /// disc's `replacements` in `dir`, then in `also` (the first's file
    /// standing for a name both have), its `dumps` in `dir` alone.
    fn at(place: &Place, load: bool, dump: bool, blocking: bool, opts: Opts) -> Pack {
        let eras = [esf::Era::Frontiers, esf::Era::Y2002];
        let packs = load.then(|| {
            eras.map(|era| {
                let root = place.dir.join(serial(era));
                // made for the player to find, as PCSX2 makes it on a dump
                if era == esf::Era::Frontiers && child(&root, "replacements").is_none() {
                    let _ = std::fs::create_dir_all(root.join("replacements"));
                }
                let roots = std::iter::once(root).chain(place.also.iter().map(|a| a.join(serial(era))));
                Index::scan_all(roots.filter_map(|r| child(&r, "replacements")))
            })
        });
        let dumper = dump
            .then(|| {
                Dumper::new(eras.map(|era| {
                    let r = place.dir.join(serial(era));
                    Some(child(&r, "dumps").unwrap_or_else(|| r.join("dumps")))
                }))
            })
            .flatten();
        Pack::with(packs, dumper, blocking, opts, texcache::dir().and_then(texcache::Disk::open))
    }

    /// A pack of these indexes and dumper (no disk cache, the defaults' form).
    #[cfg(test)]
    fn of(packs: Option<[Index; 2]>, dumper: Option<Dumper>, blocking: bool) -> Pack {
        Pack::with(packs, dumper, blocking, Opts::default(), None)
    }

    /// A pack of these indexes and dumper, its files made ready as `opts`
    /// says and kept in `disk`: compressed with Pack Compression On, or Auto
    /// where the packs' textures at their size are more than the card's
    /// budget (`render::PackLimits`), on a card that draws BCn; the precache
    /// given every file, the Frontiers disc's first.
    fn with(packs: Option<[Index; 2]>, dumper: Option<Dumper>, blocking: bool, opts: Opts, disk: Option<texcache::Disk>) -> Pack {
        let total: u64 = packs.iter().flatten().flat_map(|ix| ix.sizes.values()).map(|&s| {
            let (b, n) = fitted(s, 32 - s.0.max(s.1).leading_zeros() as usize, opts.max_side);
            render::standin::texture_bytes((b.0, b.1, n as u32))
        }).sum();
        let compress = opts.bc && (opts.compress == 2 || (opts.compress == 0 && auto_compresses(total, render::pack_limits().budget)));
        let want = texcache::Want { max_side: opts.max_side, compress, bc: opts.bc };
        let shared = Arc::new(Shared {
            loads: Default::default(),
            ready: Default::default(),
            models: Default::default(),
            model_room: Default::default(),
            queue: Default::default(),
            want,
            disk,
            ram_budget: texcache::ram_budget(render::pack_sharers()),
            cached: Default::default(),
            blocks: Default::default(),
            decoded: Default::default(),
            busy_ms: Default::default(),
            #[cfg(test)]
            hold: Default::default(),
        });
        let mut blocking = blocking || packs.is_none();
        if !blocking {
            for i in 0..texcache::workers() {
                let s = shared.clone();
                let ok = std::thread::Builder::new().name(format!("texture packs {i}")).spawn(move || {
                    texcache::lower_priority();
                    while let Some((path, _)) = s.queue.pop() {
                        s.run(path);
                    }
                });
                if ok.is_err() && i == 0 {
                    blocking = true;
                }
            }
        }
        let mut precache = 0;
        if opts.precache && !blocking && let Some(p) = &packs {
            let mut l = shared.loads.lock().unwrap_or_else(|e| e.into_inner());
            for ix in p {
                let mut files: Vec<&PathBuf> = ix.files.values().collect();
                files.sort();
                for f in files {
                    let path: Arc<Path> = Arc::from(f.as_path());
                    precache += shared.queue(&mut l, &path, Prio::Background) as usize;
                }
            }
        }
        if load_log() {
            crate::say(&format!("textures: pack {} MB at its size, {}", total >> 20, if compress { "compressed to BC7 (Pack Compression)" } else { "uncompressed" }));
        }
        Pack { generation: (MADE.fetch_add(1, Ordering::Relaxed) + 1) & 0xFF_FFFF, packs, looked: Mutex::new(HashMap::new()), shared, blocking, precache, total, dumper }
    }

    /// Whether Pack Compression's Auto would choose otherwise now than
    /// when the pack was made (the card's budget changed: another window
    /// opened or closed, `render::set_pack_sharers`).
    fn auto_changed(&self, opts: Opts) -> bool {
        opts.bc && opts.compress == 0 && self.packs.is_some() && auto_compresses(self.total, render::pack_limits().budget) != self.shared.want.compress
    }

    /// How many replacements the packs hold (for the disc of `era`).
    pub fn count(&self, era: esf::Era) -> usize {
        self.packs.as_ref().map_or(0, |p| p[(era == esf::Era::Y2002) as usize].files.len())
    }

    /// How many files have been dumped.
    pub fn dumped(&self) -> usize {
        self.dumper.as_ref().map_or(0, |d| d.written.load(Ordering::Relaxed))
    }

    /// The memory and files as the Textures page says them.
    pub fn stats(&self) -> Stats {
        let l = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        Stats {
            ram_files: l.ram.len(),
            ram_used: l.ram.used(),
            ram_budget: self.shared.ram_budget,
            ram_shared: l.ram.shared(),
            compressed: l.ram.compressed(),
            precache: self.precache,
            queued: l.queued.len(),
            full: l.full,
            cached: self.shared.cached.load(Ordering::Relaxed),
            blocks: self.shared.blocks.load(Ordering::Relaxed),
            decoded: self.shared.decoded.load(Ordering::Relaxed),
            busy_ms: self.shared.busy_ms.load(Ordering::Relaxed),
        }
    }

    /// The stand-in file for a surface and its base's size, if a pack has
    /// one: looked up once (a texture's CLUT first, then its names), no file
    /// read.
    fn stand_in(&self, d: &[u8], s: &esf::Surface, era: esf::Era) -> StandIn {
        let packs = self.packs.as_ref()?;
        let k = key(d, s, era);
        if let Some(f) = self.looked.lock().unwrap_or_else(|e| e.into_inner()).get(&k) {
            return f.clone();
        }
        let ix = &packs[(era == esf::Era::Y2002) as usize];
        let f = s.gs_clut_hash(d).filter(|h| ix.cluts.contains(h)).and_then(|_| ix.find(&s.gs(d)?.names())).map(|(path, _, size)| (Arc::from(path.as_path()), size));
        self.looked.lock().unwrap_or_else(|e| e.into_inner()).insert(k, f.clone());
        f
    }

    /// The file standing in for a surface made ready, from memory (its use
    /// stamped), or made now while blocking; `None` while it is being made
    /// (`ask`) or when it would not read.
    fn prepared(&self, d: &[u8], s: &esf::Surface, era: esf::Era) -> Option<(Arc<texcache::Prepared>, usize)> {
        let (path, size) = self.stand_in(d, s, era)?;
        let want = level_count(size, s);
        let mut l = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(p) = l.ram.get(&path, Prio::Drawn) {
            return Some((p, want));
        }
        if !self.blocking || l.failed.contains(&path) {
            return None;
        }
        drop(l);
        match self.shared.prepare(&path) {
            Ok(p) => {
                self.shared.loads.lock().unwrap_or_else(|e| e.into_inner()).ram.insert(path, p.clone(), Prio::Drawn, self.shared.ram_budget);
                Some((p, want))
            }
            Err(e) => {
                crate::say(&format!("textures: {}: {e}", path.display()));
                self.shared.loads.lock().unwrap_or_else(|e| e.into_inner()).failed.insert(path);
                None
            }
        }
    }

    /// The levels to draw for a surface now (the pack's, or `None` for its
    /// own; its record's bytes are `d`), dumping it first while Dump Textures
    /// is on: a stand-in still being made ready is `None` (`request`).
    pub fn levels_for(&self, d: &[u8], s: &esf::Surface, era: esf::Era) -> Option<Vec<esf::Image>> {
        if let Some(dumper) = &self.dumper {
            dumper.dump(d, s, era);
        }
        let (p, want) = self.prepared(d, s, era)?;
        Some(texcache::images(&p.slice(want, self.shared.want.max_side)?))
    }

    /// A stand-in not yet made ready, queued for the workers before every
    /// zone's and the precache's, with `texkey` to hand it back under
    /// (`render::Pack::take_ready`): its size and level count, as its levels
    /// will be. `None` when there is none, it is ready already, or the pack
    /// makes them on the asking thread.
    fn ask_full(&self, texkey: u64, d: &[u8], s: &esf::Surface, era: esf::Era, upload_room: u64) -> Option<(u32, u32, u32)> {
        if self.blocking {
            return None;
        }
        let (path, size) = self.stand_in(d, s, era)?;
        let want = level_count(size, s);
        let ((w, h), n) = fitted(size, want, self.shared.want.max_side);
        let size = (w, h, n as u32);
        let mut l = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if l.failed.contains(&path) {
            return None;
        }
        if let Some(file) = l.ram.get(&path, Prio::Drawn) {
            // ready: made now, unless the frame has made enough (`defer`):
            // then a worker hands it back as one read would be
            let bytes = file.slice(want, self.shared.want.max_side).map_or(0, |p| p.bytes());
            if bytes <= upload_room {
                return None;
            }
        }
        self.shared.ask_drawn(&mut l, &path, Waiter { texkey, want, model: false, skip: 0, recipe: None });
        Some(size)
    }

    #[cfg(test)]
    fn ask(&self, texkey: u64, d: &[u8], s: &esf::Surface, era: esf::Era) -> Option<(u32, u32, u32)> {
        self.ask_full(texkey, d, s, era, u64::MAX)
    }

    /// A stand-in the 2D layer will draw once it is read, asked for as
    /// `ask_full`'s are: what to take it by (`ready_picture`), the file handed
    /// to it by the worker that reads it.
    fn ask_picture(&self, d: &[u8], s: &esf::Surface, era: esf::Era) -> Option<Wanted> {
        if self.blocking {
            return None;
        }
        let (path, size) = self.stand_in(d, s, era)?;
        let want = level_count(size, s);
        let mut l = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if l.failed.contains(&path) {
            return None;
        }
        let file = Arc::new(Slot::new());
        if let Some(f) = l.ram.get(&path, Prio::Drawn) {
            let _ = file.set(f);
        } else {
            l.pictures.entry(path.clone()).or_default().push(Arc::downgrade(&file));
            self.shared.queue(&mut l, &path, Prio::Drawn);
        }
        Some(Wanted { generation: self.generation, path, want, file })
    }

    /// The stand-ins of every surface in `c` (a zone just come in, off the
    /// disc of `era`) queued for the workers, before the precache's and
    /// after anything a frame asks for: so that they are ready, or nearly,
    /// when the zone is first drawn. How many were queued.
    pub fn prefetch(&self, c: &esf::Container, era: esf::Era) -> usize {
        self.prefetch_of(&c.data, &c.surfaces, era)
    }

    fn prefetch_of(&self, data: &[u8], surfaces: &[esf::Surface], era: esf::Era) -> usize {
        if self.blocking || self.packs.is_none() {
            return 0;
        }
        let paths: Vec<Arc<Path>> = surfaces.iter().filter_map(|s| self.stand_in(data, s, era)).map(|(p, _)| p).collect();
        let mut loads = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        paths.iter().filter(|p| self.shared.queue(&mut loads, p, Prio::Zone)).count()
    }
}

/// Whether `EQOA_TEXTURES_LOG` asks for each step said.
fn load_log() -> bool {
    std::env::var_os("EQOA_TEXTURES_LOG").is_some()
}

impl render::Pack for Pack {
    fn levels(&self, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<Vec<esf::Image>> {
        self.levels_for(&c.data, s, era)
    }

    /// A stand-in's texture, and while dumping every texture (so that each
    /// is made again, and dumped, when the row turns it on), is keyed apart:
    /// a stand-in's from when it is found, read or not.
    fn replaces(&self, _key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> bool {
        self.dumper.is_some() || self.stand_in(&c.data, s, era).is_some()
    }

    fn generation(&self) -> u64 {
        self.generation
    }

    fn request(&self, key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era, upload_room: u64) -> Option<(u32, u32, u32)> {
        self.ask_full(key, &c.data, s, era, upload_room)
    }

    fn take_ready(&self) -> render::standin::Ready {
        std::mem::take(&mut *self.shared.ready.lock().unwrap_or_else(|e| e.into_inner()))
    }

    fn request_model(&self, key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> bool {
        if self.blocking {
            return false;
        }
        let Some((path, size)) = self.stand_in(&c.data, s, era) else { return false };
        if let Some(dumper) = &self.dumper {
            dumper.dump(&c.data, s, era);
        }
        let mut loads = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if loads.failed.contains(&path) {
            return false;
        }
        self.shared.ask_drawn(&mut loads, &path, Waiter { texkey: key, want: level_count(size, s), model: true, skip: 0, recipe: None });
        true
    }

    fn part_size(&self, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<(u32, u32, u32)> {
        if self.blocking {
            return None;
        }
        let (_, size) = self.stand_in(&c.data, s, era)?;
        let ((w, h), n) = fitted(size, level_count(size, s), self.shared.want.max_side);
        Some((w, h, n as u32))
    }

    fn request_part(&self, key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era, skip: u32) -> bool {
        let Some((path, size)) = self.stand_in(&c.data, s, era).filter(|_| !self.blocking) else { return false };
        if let Some(dumper) = &self.dumper {
            dumper.dump(&c.data, s, era);
        }
        let mut loads = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if loads.failed.contains(&path) {
            return false;
        }
        self.shared.ask_drawn(&mut loads, &path, Waiter { texkey: key, want: level_count(size, s), model: true, skip, recipe: None });
        true
    }

    fn request_recoloured(&self, key: u64, c: &esf::Container, s: &esf::Surface, era: esf::Era, skip: u32, recipe: render::detail::Recipe) -> bool {
        let Some((path, size)) = self.stand_in(&c.data, s, era).filter(|_| !self.blocking) else { return false };
        let mut loads = self.shared.loads.lock().unwrap_or_else(|e| e.into_inner());
        if loads.failed.contains(&path) {
            return false;
        }
        self.shared.ask_drawn(&mut loads, &path, Waiter { texkey: key, want: level_count(size, s), model: true, skip, recipe: Some(recipe) });
        true
    }

    fn take_model(&self) -> Option<ModelResult> {
        let mut models = self.shared.models.lock().unwrap_or_else(|e| e.into_inner());
        let model = models.ready.pop_front()?;
        models.bytes -= model.1.as_ref().map_or(0, |p| p.bytes());
        self.shared.model_room.notify_all();
        Some(model)
    }

    /// A stand-in in memory compressed (BCn), as `levels` would give its
    /// levels: made a texture as it is (the dump made first, as `levels`
    /// makes it).
    fn packed(&self, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<Arc<render::packed::Packed>> {
        if let Some(dumper) = &self.dumper {
            dumper.dump(&c.data, s, era);
        }
        let (p, want) = self.prepared(&c.data, s, era)?;
        if !p.packed.format.compressed() {
            return None;
        }
        Some(Arc::new(p.slice(want, self.shared.want.max_side)?))
    }
}

/// A texture for the dumps' writer: its folder, and the game's own levels.
type Job = (PathBuf, esf::pcsx2::GsTexture);

/// The dumps' folders (by disc) and the thread that writes them.
struct Dumper {
    dirs: [Option<PathBuf>; 2],
    tx: Mutex<std::sync::mpsc::Sender<Job>>,
    /// The surfaces handed to the writer this run (`key`).
    seen: Mutex<HashSet<Key>>,
    written: Arc<AtomicUsize>,
    /// Textures handed to the writer and not yet done with.
    pending: Arc<AtomicUsize>,
}

impl Dumper {
    /// The writer started, the Frontiers disc's folder made (and beside it
    /// the replacements', as PCSX2 makes both); the 2002 disc's is made at
    /// its first dump.
    fn new(dirs: [Option<PathBuf>; 2]) -> Option<Dumper> {
        let d = dirs[0].as_ref()?;
        if !d.is_dir() {
            let _ = std::fs::create_dir_all(d);
            if let Some(up) = d.parent()
                && child(up, "replacements").is_none()
            {
                let _ = std::fs::create_dir_all(up.join("replacements"));
            }
        }
        let (tx, rx) = std::sync::mpsc::channel::<Job>();
        let written = Arc::new(AtomicUsize::new(0));
        let pending = Arc::new(AtomicUsize::new(0));
        let (count, left) = (written.clone(), pending.clone());
        std::thread::Builder::new()
            .name("texture dumps".into())
            .spawn(move || {
                texcache::lower_priority();
                // the names dumped, or found on the disk, this run
                let mut done: HashSet<PathBuf> = HashSet::new();
                for (dir, t) in rx {
                    for (name, level) in t.names() {
                        let path = dir.join(name.file_name(0));
                        if !done.insert(path.clone()) || path.exists() {
                            continue;
                        }
                        if !dir.is_dir() {
                            let _ = std::fs::create_dir_all(&dir);
                        }
                        let l = &t.levels[level];
                        match write_png(&path, l.width, l.height, &t.rgba(level)) {
                            Ok(()) => {
                                count.fetch_add(1, Ordering::Relaxed);
                            }
                            Err(e) => eprintln!("textures: {}: {e}", path.display()),
                        }
                    }
                    left.fetch_sub(1, Ordering::Relaxed);
                }
            })
            .ok()?;
        Some(Dumper { dirs, tx: Mutex::new(tx), seen: Mutex::new(HashSet::new()), written, pending })
    }

    /// The surface's texture to the writer, once a run: it writes every name
    /// PCSX2 gives it, each with its picture (its first level's), that is not
    /// there yet. Only its bytes are copied here: this runs on the frame, for
    /// every texture of a zone coming into view, and working out the names
    /// (each level swizzled and hashed) and looking for the files was done
    /// here too, for what had long been dumped as for what was new.
    fn dump(&self, d: &[u8], s: &esf::Surface, era: esf::Era) {
        let Some(dir) = &self.dirs[(era == esf::Era::Y2002) as usize] else { return };
        if !self.seen.lock().unwrap_or_else(|e| e.into_inner()).insert(key(d, s, era)) {
            return;
        }
        // only ever the game's own picture as the disc has it (the user,
        // 2026-11-09: "it should only dump the raw, not the upscaled or
        // replacements"): out of the surface's record (`s.gs`), never a
        // stand-in or anything drawn from one
        let Some(t) = s.gs(d) else { return };
        self.pending.fetch_add(1, Ordering::Relaxed);
        if self.tx.lock().unwrap_or_else(|e| e.into_inner()).send((dir.clone(), t)).is_err() {
            self.pending.fetch_sub(1, Ordering::Relaxed);
        }
    }
}

/// An RGBA8 PNG, as PCSX2's `SavePNGImage` writes a dump (its default
/// compression, level 1, is the fast one).
pub fn write_png(path: &Path, w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    // written beside it under this program's own name, then moved over it:
    // a dump cut off is never left as the file, and two windows dumping the
    // same texture do not write into one another's
    let tmp = path.with_extension(format!("png.{}.part", std::process::id()));
    let go = || -> Result<(), Box<dyn std::error::Error>> {
        let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(&tmp)?), w, h);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        enc.write_header()?.write_image_data(rgba)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    };
    go().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

// ---- what the options set ----------------------------------------------------

/// The pack set (`sync`), the rows it was made for, and a pack being made
/// on a thread of its own for the rows as they are now (its folder read).
struct State {
    applied: Rows,
    pack: Option<Arc<Pack>>,
    building: Option<(Rows, std::sync::mpsc::Receiver<Option<Pack>>)>,
}

/// What a pack is made for: Texture Packs, Dump Textures, and how its files
/// are made ready (`Opts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Rows {
    load: bool,
    dump: bool,
    opts: Opts,
}

const NO_ROWS: Rows = Rows { load: false, dump: false, opts: Opts { precache: false, compress: 0, bc: false, max_side: 0 } };

static STATE: Mutex<State> = Mutex::new(State { applied: NO_ROWS, pack: None, building: None });

/// The rows as they are now, and the card's form (a new pack when either
/// changes: a device of another kind takes other forms).
fn rows() -> Rows {
    let c = crate::settings::client();
    let opts = Opts { precache: c.pack_precache, compress: c.pack_compress, bc: render::packed::compressed_textures(), max_side: render::pack_limits().max_side };
    Rows { load: c.texture_packs, dump: c.dump_textures, opts: if c.texture_packs { opts } else { NO_ROWS.opts } }
}

/// Every client open shares the card (`render::set_pack_sharers`): the
/// windows `multibox` sees, looked at no more than twice a second.
fn share_the_card() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let seat = crate::multibox::seat();
        render::set_pack_sharers(1 + seat.others.len() as u64);
    }
}

/// Moves on each time what stands in for the game's textures changes: what
/// is drawn is made again then (`App::retexture`).
static GENERATION: AtomicU64 = AtomicU64::new(0);

pub fn generation() -> u64 {
    GENERATION.load(Ordering::Relaxed)
}

/// `generation` moved on with nothing changed in the textures: everything
/// drawn is made again as a texture pack's change makes it (a new graphics
/// device in place of a lost one, `gpulost`: nothing made on the old one is
/// drawn on it).
pub fn redraw_all() {
    // the 2D layers' pictures too: the lost device's HUD still holds its own
    // as the new one's is made, and a page's new device, on an instance of
    // its own, can carry the lost one's number, so `Picture::of` took them
    // for its own (Live 6178, 2026-12-17: "Cannot get non-existent resource
    // TextureViewId" half a second after the browser gave WebGL2 back)
    PICTURES.with(|p| p.borrow_mut().clear());
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// The pack set, if any.
pub fn pack() -> Option<Arc<Pack>> {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).pack.clone()
}

/// The options' Texture Packs and Dump Textures carried out, when they
/// changed: the packs read and the dumps made ready, set for the renderer
/// (`render::set_pack`), and `generation` moved on. Called each frame. A
/// pack's folder is read (every file's name and header: `Index::scan`) on a
/// thread of its own, the game's own textures drawn meanwhile, and the pack
/// set at the first frame after it is read, if the rows still want it;
/// Dump Textures alone, and both off, at once.
pub fn sync() {
    PACE.with(|p| p.set(Some(0.0)));
    let want = rows();
    if want.load {
        share_the_card();
    }
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((rows, rx)) = st.building.take() {
        match rx.try_recv() {
            Ok(pack) if rows == want => install(&mut st, pack),
            Ok(_) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {}
            Err(std::sync::mpsc::TryRecvError::Empty) => st.building = Some((rows, rx)),
        }
    }
    // Auto compression weighed again when the windows sharing the card change
    if st.applied == want && st.building.is_none() && st.pack.as_ref().is_some_and(|p| p.auto_changed(want.opts)) {
        crate::say("textures: the card's budget changed (windows opened or closed): the pack made again");
        st.applied = NO_ROWS;
    }
    if st.applied == want {
        return;
    }
    st.applied = want;
    st.building = None;
    // `EQOA_TEXTURES_SYNC`: read as before 2026-11-09, the folder and each
    // stand-in on the frame that wants it (to measure the two against
    // each other)
    if !want.load || std::env::var_os("EQOA_TEXTURES_SYNC").is_some() {
        let blocking = want.load;
        install(&mut st, Pack::new(want.load, want.dump, blocking, want.opts));
        return;
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let built = std::thread::Builder::new().name("texture pack folder".into()).spawn(move || {
        let _ = tx.send(Pack::new(want.load, want.dump, false, want.opts));
    });
    match built {
        Ok(_) => st.building = Some((want, rx)),
        Err(_) => install(&mut st, Pack::new(want.load, want.dump, false, want.opts)),
    }
}

/// `sync` at once, every stand-in read as it is asked for: what a shot's
/// one frame takes (`viewer::shot_with`), and how packs were read before
/// 2026-11-09.
pub fn sync_now() {
    let want = rows();
    let mut st = STATE.lock().unwrap_or_else(|e| e.into_inner());
    st.applied = want;
    st.building = None;
    install(&mut st, Pack::new(want.load, want.dump, true, want.opts));
}

/// Extended > Textures > Rebuild Pack Cache: the disk cache's files taken
/// away and the pack made again (its memory emptied), every file read from
/// the pack's folder anew. How many cache files went.
pub fn rebuild_cache() -> usize {
    let n = texcache::dir().and_then(texcache::Disk::open).map_or(0, |d| d.clear());
    crate::say(&format!("textures: the pack cache rebuilt ({n} files taken away)"));
    STATE.lock().unwrap_or_else(|e| e.into_inner()).applied = NO_ROWS;
    n
}

/// A zone just come in (`stream::install`): its surfaces' stand-ins queued
/// ahead of being drawn (`Pack::prefetch`).
///
/// Off the frame: a surface's stand-in is found by PCSX2's hash of its every
/// level, worked out once, and a zone comes with a few hundred of them. Its
/// bytes are copied for that; the zone is not drawn for a while yet, and one
/// whose turn comes first is found on the spot as ever. No more than
/// `LOOKING` zones at a time are looked through so; past them, here.
pub fn prefetch(c: &esf::Container, era: esf::Era) {
    const LOOKING: usize = 3;
    static NOW: AtomicUsize = AtomicUsize::new(0);
    let Some(p) = pack().filter(|p| !p.blocking && p.packs.is_some()) else { return };
    if NOW.fetch_add(1, Ordering::Relaxed) < LOOKING {
        let (pack, data, surfaces) = (p.clone(), c.data.clone(), c.surfaces.clone());
        let looking = std::thread::Builder::new().name("texture pack names".into()).spawn(move || {
            texcache::lower_priority();
            pack.prefetch_of(&data, &surfaces, era);
            NOW.fetch_sub(1, Ordering::Relaxed);
        });
        if looking.is_ok() {
            return;
        }
    }
    NOW.fetch_sub(1, Ordering::Relaxed);
    p.prefetch(c, era);
}

/// `pack` set for the renderer and said, and `generation` moved on.
fn install(st: &mut State, pack: Option<Pack>) {
    let pack = pack.map(Arc::new);
    if let (Some(p), Some(place)) = (&pack, place()) {
        let at = |dir: &Path, what: &str| dir.join(esf::pcsx2::SERIAL).join(what).display().to_string();
        if p.packs.is_some() {
            let also = place.also.as_ref().map(|a| format!(", then {}", at(a, "replacements"))).unwrap_or_default();
            crate::say(&format!("textures: {} replacements in {}{also}", p.count(esf::Era::Frontiers), at(&place.dir, "replacements")));
        }
        if p.dumper.is_some() {
            crate::say(&format!("textures: dumping to {}", at(&place.dir, "dumps")));
        }
    }
    render::set_pack(pack.clone().map(|p| p as Arc<dyn render::Pack>));
    st.pack = pack;
    GENERATION.fetch_add(1, Ordering::Relaxed);
}

/// Whether a pack's folder is being read (`sync`).
pub fn reading() -> bool {
    STATE.lock().unwrap_or_else(|e| e.into_inner()).building.is_some()
}

/// Waits (up to ten seconds) for the dumps handed to the writer to be
/// written, as the program ends: its thread does not outlive it.
pub fn flush() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let Some(d) = pack().and_then(|p| p.dumper.as_ref().map(|d| d.pending.clone())) else { return };
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while d.load(Ordering::Relaxed) > 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// A surface's picture for the 2D layers (`UiAssets`), on the card: the
/// pack's, else its own (`Surface::decode`); and while the pack's is still
/// being read, what to ask for it by (`ready_picture`). One on the card for
/// every layer that draws it: the HUD's and the map's each made their own of
/// every surface of UI.CSF, a pack's blocks decoded a texel at a time for
/// each, which froze the frame the world was entered on for 2 to 5 seconds
/// (jib's board 2198, 2026-12-17; twice, "play" and "hud" in a stall's line).
/// The pack's blocks go up as they are.
pub fn picture(device: &wgpu::Device, queue: &wgpu::Queue, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<(Arc<Picture>, Option<Wanted>)> {
    picture_of(pack().as_deref(), device, queue, c, s, era)
}

fn picture_of(p: Option<&Pack>, device: &wgpu::Device, queue: &wgpu::Queue, c: &esf::Container, s: &esf::Surface, era: esf::Era) -> Option<(Arc<Picture>, Option<Wanted>)> {
    let generation = p.map_or(0, |p| p.generation);
    let k = key(&c.data, s, era);
    if let Some(found) = p.and_then(|p| p.stand_in(&c.data, s, era)).and_then(|(path, size)| pictures(device, &On::Pack(generation, path, level_count(size, s)))) {
        return Some((found, None));
    }
    if let Some(p) = p {
        if let Some(d) = &p.dumper {
            d.dump(&c.data, s, era);
        }
        // one the frame has no room for is handed out below as one still to be
        // read would be, its file with it (`ask_picture`)
        if (p.blocking || pace_room())
            && let Some((f, want)) = p.prepared(&c.data, s, era)
            && let Some(made) = base_picture(device, queue, &f, want, p.shared.want.max_side)
        {
            if let Some((path, _)) = p.stand_in(&c.data, s, era) {
                share(On::Pack(generation, path, want), &made);
            }
            return Some((made, None));
        }
    }
    let wanted = p.and_then(|p| p.ask_picture(&c.data, s, era));
    let on = On::Own(c.data.as_ptr() as usize, k);
    if let Some(found) = pictures(device, &on) {
        return Some((found, wanted));
    }
    let img = s.decode(&c.data)?;
    let made = Picture::rgba(device, queue, img.width, img.height, &img.rgba);
    share(on, &made);
    Some((made, wanted))
}

/// The base level of a file made ready, on the card: its blocks as they are
/// where the card draws them, else decoded.
fn base_picture(device: &wgpu::Device, queue: &wgpu::Queue, f: &texcache::Prepared, want: usize, max_side: u32) -> Option<Arc<Picture>> {
    let started = web_time::Instant::now();
    let made = base_picture_now(device, queue, f, want, max_side);
    PACE.with(|p| p.set(p.get().map(|spent| spent + started.elapsed().as_secs_f64())));
    made
}

/// Seconds of a frame the 2D layers' pictures of a pack take, one at least.
const PACE_MOST: f64 = 0.002;

thread_local! {
    /// What this frame's have taken so far (`sync` begins it again); `None`
    /// where no frame begins one (a shot, a test): as many as are asked for.
    static PACE: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

/// Whether this frame has room for another of the 2D layers' pictures. The
/// HUD's and the map's are some 470, all wanted the moment the HUD is made,
/// and with a pack read by then each went on the card at once: one frame of
/// 0.6 to 2.2 s, as the world was entered (2026-12-29).
fn pace_room() -> bool {
    PACE.with(|p| p.get().is_none_or(|spent| spent < PACE_MOST))
}

fn base_picture_now(device: &wgpu::Device, queue: &wgpu::Queue, f: &texcache::Prepared, want: usize, max_side: u32) -> Option<Arc<Picture>> {
    let mut p = f.slice(want, max_side)?;
    p.levels.truncate(1);
    if p.format.compressed() && !render::packed::bc_supported(device) {
        let img = texcache::images(&p).into_iter().next()?;
        return Some(Picture::rgba(device, queue, img.width, img.height, &img.rgba));
    }
    Some(Picture::packed(device, queue, &p))
}

/// What a picture on the card is of: a pack's file (the pack's generation,
/// and the levels kept of it), or a surface's own.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum On {
    Pack(u64, Arc<Path>, usize),
    Own(usize, Key),
}

thread_local! {
    /// The pictures the 2D layers draw now, each gone with the last layer
    /// that draws it.
    static PICTURES: std::cell::RefCell<HashMap<On, std::sync::Weak<Picture>>> = std::cell::RefCell::new(HashMap::new());
}

fn pictures(device: &wgpu::Device, on: &On) -> Option<Arc<Picture>> {
    PICTURES.with(|p| p.borrow().get(on).and_then(|w| w.upgrade())).filter(|p| p.of(device))
}

fn share(on: On, made: &Arc<Picture>) {
    PICTURES.with(|p| {
        let mut p = p.borrow_mut();
        // the dead swept as the map doubles
        if p.len() == p.capacity() {
            p.retain(|_, w| w.strong_count() > 0);
        }
        p.insert(on, Arc::downgrade(made));
    });
}

/// A stand-in the 2D layer drew a surface's own for while it is read
/// (`picture`), looked for each frame (`ready_picture`): its file, how many
/// levels the surface keeps, and the file once read. Kept here and not
/// looked for in the memory of the pack's: with little of that, the 277
/// pictures of the items were read, let go for the next and read again
/// before the frame came to them, some 4,000 a second.
#[derive(Clone, Debug)]
pub struct Wanted {
    generation: u64,
    path: Arc<Path>,
    want: usize,
    file: Arc<Slot>,
}

/// The stand-in the 2D layer is waiting for, once read, on the card:
/// `Some(Some(picture))`; `Some(None)` when it will not come (it would not
/// read, or the pack it was asked of is gone: stop asking); `None` while it
/// is being read.
pub fn ready_picture(device: &wgpu::Device, queue: &wgpu::Queue, w: &Wanted) -> Option<Option<Arc<Picture>>> {
    let Some(p) = pack().filter(|p| p.generation == w.generation) else { return Some(None) };
    let on = On::Pack(w.generation, w.path.clone(), w.want);
    if let Some(found) = pictures(device, &on) {
        return Some(Some(found));
    }
    let Some(f) = w.file.get() else {
        let failed = p.shared.loads.lock().unwrap_or_else(|e| e.into_inner()).failed.contains(&w.path);
        return failed.then_some(None);
    };
    if !pace_room() {
        return None;
    }
    let made = base_picture(device, queue, f, w.want, p.shared.want.max_side);
    if let Some(made) = &made {
        share(on, made);
    }
    Some(made)
}

/// Extended's rows of Textures (`options`) with a note of their own: Dump
/// Textures and Texture Folder (Texture Packs' is every other row's).
pub const ROW_DUMPS: i32 = 51;
pub const ROW_FOLDER: i32 = 55;

/// What the Extended page's Textures says beside Back, its row `item`
/// chosen: on Dump Textures, while it is on, how many textures have been
/// dumped; on Texture Folder where the folder is, or why it is the
/// settings' (`Beside::folder`); on Texture Packs, while it is on, how many
/// replacements the packs hold and where (`Beside::packs`), or while the
/// pack is held to its memory what its textures take of it
/// (`memory_note`); on Texture Pack Memory, while packs are on, that always.
pub fn note(item: i32) -> Option<String> {
    let c = crate::settings::client();
    if item == crate::options::PACK_PRECACHE || item == crate::options::PACK_COMPRESS {
        return c.texture_packs.then(|| pack().map(|p| files_note(item, &p.stats()))).flatten();
    }
    if item == crate::options::PACK_REBUILD {
        return Some(disk_note());
    }
    if item == crate::options::PACK_MEMORY {
        // past 4 GB flagged (the owner's of 2026-12-09, "make sure to flag
        // it that its gpu intensive / memory intensive"): heavy on graphics
        // memory, for a card of 12 GB or more; what it is held to where this
        // card has less room (`render::pack_room`). Short: the note beside
        // Back holds about 28 letters before it is cut ("...")
        if c.pack_memory > 4096 {
            let (set, now) = (u64::from(c.pack_memory) << 20, render::pack_limits().budget);
            return Some(if now < set { format!("Heavy: {} MB on this card", now >> 20) } else { "Heavy: for 12 GB+ cards".to_string() });
        }
        return c.texture_packs.then(|| memory_note(&render::pack_memory()));
    }
    if item == ROW_DUMPS {
        return c.dump_textures.then(|| format!("{} dumped", pack().map_or(0, |p| p.dumped())));
    }
    if item == ROW_FOLDER {
        return Some(place().map_or_else(|| "No folder here".to_string(), |p| p.beside.folder()));
    }
    if !c.texture_packs {
        return None;
    }
    let Some(place) = place() else { return Some("No folder here".to_string()) };
    if reading() {
        return Some(format!("Reading {}", place.beside.packs()));
    }
    let m = render::pack_memory();
    if m.held() {
        return Some(memory_note(&m));
    }
    // (none read yet in the frame it was turned on: `sync` reads them next)
    Some(match pack().map_or(0, |p| p.count(esf::Era::Frontiers)) {
        0 => format!("None in {}", place.beside.packs()),
        n => format!("{n} in {}", place.beside.packs()),
    })
}

/// Whether Pack Compression's Auto compresses a pack of `total` bytes under
/// a budget of `budget`: where it is larger than the budget, counted at 4 GB
/// at most, so that Texture Pack Memory's 8 GB holds more of a pack's
/// compressed textures and never turns their compression off (a 6 GB pack
/// would go to the card four times as large).
pub fn auto_compresses(total: u64, budget: u64) -> bool {
    total > budget.min(4 << 30)
}

/// What Precache Textures and Pack Compression say of the pack's files: in
/// memory and of how much ("Precaching: 300 of 1024 MB" while the precache
/// is at work, "In memory: 812 of 1024 MB" after, "(full)" once it stopped
/// for room); how they came ("812 cached, 40 BC, 10 decoded": off the disk
/// cache, kept as a DDS's blocks, decoded now) and how many are compressed.
pub fn files_note(item: i32, s: &Stats) -> String {
    if item == crate::options::PACK_COMPRESS {
        return format!("{} BCn; {} cached, {} decoded", s.compressed, s.cached, s.decoded);
    }
    let what = if s.queued > 0 && s.precache > 0 && !s.full { "Precaching" } else { "In memory" };
    let full = if s.full { " (full)" } else { "" };
    format!("{what}: {} of {} MB{full}", s.ram_used >> 20, s.ram_budget >> 20)
}

/// Rebuild Pack Cache's note: what the disk cache holds ("Cache: 1840 MB on
/// disk"), looked at no more than every two seconds.
pub fn disk_note() -> String {
    static LOOKED: Mutex<Option<(web_time::Instant, u64)>> = Mutex::new(None);
    let mut l = LOOKED.lock().unwrap_or_else(|e| e.into_inner());
    let bytes = match *l {
        Some((t, b)) if t.elapsed().as_secs() < 2 => b,
        _ => {
            let b = texcache::dir().and_then(texcache::Disk::open).map_or(0, |d| d.size().0);
            *l = Some((web_time::Instant::now(), b));
            b
        }
    };
    format!("Cache: {} MB on disk", bytes >> 20)
}

/// What a pack's textures take of its memory (`render::packmem`), in MB:
/// "Pack textures: 812 of 1024 MB", "(held)" after it once one was let go or
/// made smaller for want of room. Before the game's renderer has said, the
/// budget as it stands.
pub fn memory_note(m: &render::packmem::PackMemory) -> String {
    let budget = if m.budget > 0 { m.budget } else { render::pack_limits().budget };
    let held = if m.held() { " (held)" } else { "" };
    format!("Pack textures: {} of {} MB{held}", m.used >> 20, budget >> 20)
}

// ---- reading a replacement -----------------------------------------------------

/// A replacement file's levels, the base first, as RGBA8.
#[cfg_attr(not(test), allow(dead_code))]
pub fn read(path: &Path) -> Result<Vec<esf::Image>, String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    match loader(path) {
        Some("png") => read_png(&bytes).map(|i| vec![i]),
        Some("dds") => read_dds(&bytes),
        _ => Err("not a PNG or DDS".into()),
    }
}

/// An image whose alpha flag is set as `esf::Image`'s is: some texel's alpha
/// is not 255.
pub(crate) fn image_of(width: u32, height: u32, rgba: Vec<u8>) -> esf::Image {
    let alpha = rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 255);
    esf::Image { width, height, rgba, alpha }
}

/// A PNG as RGBA8: RGBA as it is, RGB with alpha 0x80 (PCSX2's `PNGLoader`:
/// "make opaque" in the GS's terms); grey, a palette and 16 bits, which
/// PCSX2 reads as nothing, made 8-bit RGB(A) first.
pub fn read_png(bytes: &[u8]) -> Result<esf::Image, String> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0; r.output_buffer_size().ok_or("too large")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let (w, h) = (info.width, info.height);
    let n = (w * h) as usize;
    let px = &buf[..info.buffer_size()];
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => px.to_vec(),
        png::ColorType::Rgb => px.as_chunks::<3>().0.iter().flat_map(|p| [p[0], p[1], p[2], 0x80]).collect(),
        png::ColorType::GrayscaleAlpha => px.as_chunks::<2>().0.iter().flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => px.iter().flat_map(|&g| [g, g, g, 0x80]).collect(),
        png::ColorType::Indexed => return Err("a palette PNG left unexpanded".into()),
    };
    if w == 0 || h == 0 || rgba.len() != n * 4 {
        return Err("empty or short".into());
    }
    Ok(image_of(w, h, rgba))
}

pub(crate) fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// How a DDS's texels are kept (`dds_layout`): BCn blocks by their number,
/// or one of the uncompressed orders PCSX2 reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DdsFmt {
    Bc(u8),
    Rgba,
    Bgra,
    Bgrx,
    Rgbx,
    Bgr,
}

/// A DDS's level: its size, where its bytes are in the file and how long a
/// row (of blocks) is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DdsLevel {
    pub width: u32,
    pub height: u32,
    pub at: usize,
    pub row: u32,
    pub rows: u32,
}

/// A DDS's format and the levels the file holds whole, as PCSX2's
/// `ParseDDSHeader` reads them: BC1 (DXT1), BC2 (DXT2, DXT3), BC3 (DXT4,
/// DXT5) and BC7 by their FourCC or a DX10 header's format; A8R8G8B8,
/// X8R8G8B8, A8B8G8R8, X8B8G8R8 and R8G8B8 uncompressed; the base and as
/// many of the levels the header names as the file holds whole.
pub fn dds_layout(b: &[u8]) -> Result<(DdsFmt, Vec<DdsLevel>), String> {
    let bad = |s: &str| Err(format!("DDS: {s}"));
    if u32_at(b, 0) != Some(0x2053_4444) {
        return bad("no DDS magic");
    }
    let hdr = |i: usize| u32_at(b, 4 + i * 4).unwrap_or(0);
    let (size, flags, height, width, pitch, mips) = (hdr(0), hdr(1), hdr(2), hdr(3), hdr(4), hdr(6));
    if size < 124 || b.len() < 128 {
        return bad("short header");
    }
    if width == 0 || width >= 32768 || height == 0 || height >= 32768 || flags & 0x0080_0000 != 0 {
        return bad("not a 2D picture PCSX2 reads");
    }
    // the pixel format: +76 in the header
    let pf = |i: usize| u32_at(b, 4 + 72 + i * 4).unwrap_or(0);
    let (pf_size, pf_flags, fourcc, bits, rm, gm, bm, am) = (pf(0), pf(1), pf(2), pf(3), pf(4), pf(5), pf(6), pf(7));
    let mut at = 128;
    let fmt = if pf_flags & 4 != 0 {
        let mut dx10 = 0;
        if fourcc == u32::from_le_bytes(*b"DX10") {
            let (format, dim, array) = (u32_at(b, 128).unwrap_or(0), u32_at(b, 132).unwrap_or(0), u32_at(b, 140).unwrap_or(0));
            if dim != 3 || array != 1 {
                return bad("not one 2D picture");
            }
            dx10 = format;
            at += 20;
        }
        match (&fourcc.to_le_bytes(), dx10) {
            (b"DXT1", _) | (_, 71) => DdsFmt::Bc(1),
            (b"DXT2", _) | (b"DXT3", _) | (_, 74) => DdsFmt::Bc(2),
            (b"DXT4", _) | (b"DXT5", _) | (_, 77) => DdsFmt::Bc(3),
            (_, 98) => DdsFmt::Bc(7),
            _ => return bad("a compression PCSX2 does not read"),
        }
    } else {
        // `DDSPixelFormatMatches`: size, flags, FourCC, bit count, masks
        let m = |f: u32, n: u32, r: u32, g: u32, bb: u32, a: u32| (pf_size, pf_flags, fourcc, bits, rm, gm, bm, am) == (32, f, 0, n, r, g, bb, a);
        if m(0x41, 32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000) {
            DdsFmt::Bgra
        } else if m(0x40, 32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0) {
            DdsFmt::Bgrx
        } else if m(0x40, 32, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0) {
            DdsFmt::Rgbx
        } else if m(0x40, 24, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0) {
            DdsFmt::Bgr
        } else if m(0x41, 32, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000) {
            DdsFmt::Rgba
        } else {
            return bad("a pixel format PCSX2 does not read");
        }
    };
    let (block, bytes_per_block) = match fmt {
        DdsFmt::Bc(1) => (4u32, 8u32),
        DdsFmt::Bc(_) => (4, 16),
        DdsFmt::Bgr => (1, 3),
        _ => (1, 4),
    };
    if block > 1 && (width % block != 0 || height % block != 0) {
        return bad("a compressed base not a whole number of blocks");
    }
    // the levels the header names (none: the base alone; 0 with the flag:
    // the whole chain), each read while the file holds it whole
    let count = if flags & 0x0002_0000 != 0 {
        if mips != 0 { mips } else { 32 - width.max(height).leading_zeros() }
    } else {
        1
    };
    let mut out = Vec::new();
    for level in 0..count.max(1) {
        let (w, h) = ((width >> level).max(1), (height >> level).max(1));
        let (bw, bh) = (w.div_ceil(block).max(1), h.div_ceil(block).max(1));
        // the base's pitch from the header when it gives both flags
        let row = if level == 0 && flags & 0x8 != 0 && flags & 0x0008_0000 != 0 {
            if pitch < bytes_per_block {
                return bad("its pitch");
            }
            pitch
        } else {
            bw * bytes_per_block
        };
        if b.len() < at + (row * bh) as usize {
            if level == 0 {
                return bad("short of its base");
            }
            break;
        }
        out.push(DdsLevel { width: w, height: h, at, row, rows: bh });
        at += (row * bh) as usize;
    }
    Ok((fmt, out))
}

/// A DDS's levels as RGBA8, as PCSX2's `DDSLoader` reads the file
/// (`dds_layout`): X8R8G8B8 and R8G8B8 with alpha 0xFF, X8B8G8R8 with 0x80.
pub fn read_dds(b: &[u8]) -> Result<Vec<esf::Image>, String> {
    let (fmt, levels) = dds_layout(b)?;
    let bytes_per_block = match fmt {
        DdsFmt::Bc(1) => 8u32,
        DdsFmt::Bc(_) => 16,
        DdsFmt::Bgr => 3,
        _ => 4,
    };
    let mut out = Vec::new();
    for l in levels {
        let (w, h, row) = (l.width, l.height, l.row);
        let data = &b[l.at..l.at + (row * l.rows) as usize];
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        match fmt {
            DdsFmt::Bc(k) => {
                let bw = w.div_ceil(4);
                let mut px = [0u8; 64];
                for by in 0..l.rows {
                    for bx in 0..bw {
                        let src = &data[(by * row + bx * bytes_per_block) as usize..][..bytes_per_block as usize];
                        match k {
                            1 => bcdec_rs::bc1(src, &mut px, 16),
                            2 => bcdec_rs::bc2(src, &mut px, 16),
                            3 => bcdec_rs::bc3(src, &mut px, 16),
                            _ => bcdec_rs::bc7(src, &mut px, 16),
                        }
                        for y in 0..4 {
                            for x in 0..4 {
                                let (tx, ty) = (bx * 4 + x, by * 4 + y);
                                if tx < w && ty < h {
                                    let d = ((ty * w + tx) * 4) as usize;
                                    rgba[d..d + 4].copy_from_slice(&px[((y * 4 + x) * 4) as usize..][..4]);
                                }
                            }
                        }
                    }
                }
            }
            _ => {
                for y in 0..h {
                    for x in 0..w {
                        let s = &data[(y * row + x * bytes_per_block) as usize..];
                        let d = ((y * w + x) * 4) as usize;
                        rgba[d..d + 4].copy_from_slice(&match fmt {
                            DdsFmt::Rgba => [s[0], s[1], s[2], s[3]],
                            DdsFmt::Bgra => [s[2], s[1], s[0], s[3]],
                            DdsFmt::Bgrx => [s[2], s[1], s[0], 0xFF],
                            DdsFmt::Rgbx => [s[0], s[1], s[2], 0x80],
                            _ => [s[2], s[1], s[0], 0xFF],
                        });
                    }
                }
            }
        }
        out.push(image_of(w, h, rgba));
    }
    Ok(out)
}

/// A replacement's levels for a surface: as many as the surface keeps
/// (`Surface::levels`) and the levels it is larger by (`render::level_shift`,
/// rounded; fewer for a smaller one), down to one texel a side at most; the
/// file's own while it has them, each after them half the one before (the
/// mean of each 2 x 2, as the levels on the disc are made).
#[cfg_attr(not(test), allow(dead_code))]
pub fn with_levels(mut levels: Vec<esf::Image>, s: &esf::Surface) -> Vec<esf::Image> {
    let base = (levels[0].width, levels[0].height);
    let want = level_count(base, s);
    // a level of the file's that is not half the one before ends its own
    let mut own = 1;
    while own < levels.len() && own < want && (levels[own].width, levels[own].height) == ((base.0 >> own).max(1), (base.1 >> own).max(1)) {
        own += 1;
    }
    levels.truncate(own);
    while levels.len() < want {
        let next = half(levels.last().unwrap());
        levels.push(next);
    }
    levels
}

/// How many levels `with_levels` gives a stand-in whose base is `base` for
/// the surface `s`: as many as the surface keeps and the levels it is
/// larger by, down to one texel a side at most (what its texture is made
/// with before it is read: `render::standin`).
pub fn level_count(base: (u32, u32), s: &esf::Surface) -> usize {
    let shift = render::level_shift(base, Some((s.width.max(1) as u32, s.height.max(1) as u32)));
    let chain = 32 - base.0.max(base.1).leading_zeros() as usize;
    ((s.levels() as f32 + shift).round().max(1.0) as usize).min(chain)
}

/// How many levels a stand-in of base `base` drops to be at most `max` a
/// side (`render::PackLimits`).
pub(crate) fn over(base: (u32, u32), max: u32) -> usize {
    let mut k = 0;
    while (base.0 >> k).max(1).max((base.1 >> k).max(1)) > max.max(1) {
        k += 1;
    }
    k
}

/// A stand-in's base size and level count once `fit` has made it at most
/// `max` a side: its levels past it dropped, one level at least.
pub fn fitted(base: (u32, u32), n: usize, max: u32) -> ((u32, u32), usize) {
    let k = over(base, max);
    (((base.0 >> k).max(1), (base.1 >> k).max(1)), n.saturating_sub(k).max(1))
}

/// `levels` (a stand-in's, each half the one before: `with_levels`) at most
/// `max` a side: the larger levels dropped, the last halved on where none is
/// small enough; as `fitted` says (Hoofbite's Iris Xe, 2026-11-17: a pack's
/// largest textures past what a small graphics chip can keep).
#[cfg_attr(not(test), allow(dead_code))]
pub fn fit(mut levels: Vec<esf::Image>, max: u32) -> Vec<esf::Image> {
    let Some(first) = levels.first() else { return levels };
    let k = over((first.width, first.height), max);
    if k == 0 {
        return levels;
    }
    levels.drain(..k.min(levels.len() - 1));
    while over((levels[0].width, levels[0].height), max) > 0 {
        let h = half(&levels[0]);
        levels = vec![h];
    }
    levels
}

/// A level half the size of `l` each way (one texel at least): each texel
/// the mean of the 2 x 2 (or 2 x 1) it covers, rounded.
pub(crate) fn half(l: &esf::Image) -> esf::Image {
    let (w, h) = ((l.width / 2).max(1), (l.height / 2).max(1));
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let xs = [(2 * x).min(l.width - 1), (2 * x + 1).min(l.width - 1)];
            let ys = [(2 * y).min(l.height - 1), (2 * y + 1).min(l.height - 1)];
            for c in 0..4 {
                let mut sum = 0u32;
                for &yy in &ys {
                    for &xx in &xs {
                        sum += l.rgba[((yy * l.width + xx) * 4 + c) as usize] as u32;
                    }
                }
                rgba[((y * w + x) * 4 + c) as usize] = ((sum + 2) / 4) as u8;
            }
        }
    }
    image_of(w, h, rgba)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pack Compression's Auto: a pack larger than its budget compressed,
    /// the budget counted at 4 GB at most, so 8 GB never turns it off for a
    /// pack of 5 or 6 GB; the control: under 4 GB as before.
    #[test]
    fn auto_compression_counts_4_gb_at_most() {
        let gb = 1u64 << 30;
        assert!(auto_compresses(5 * gb, 8 * gb), "8 GB: a 5 GB pack still compressed");
        assert!(auto_compresses(6 * gb, 6 * gb), "held to 6 GB on an 8 GB card: compressed");
        assert!(!auto_compresses(3 * gb, 8 * gb), "a 3 GB pack fits as it is");
        assert!(auto_compresses(3 * gb, 2 * gb), "the control: under 4 GB, larger than the budget");
        assert!(!auto_compresses(gb, 2 * gb), "and smaller");
    }

    /// Texture Pack Memory's note: what the pack's textures take of the
    /// budget in MB, "(held)" once one was let go or made smaller for room.
    #[test]
    fn memory_note_says_what_the_pack_takes() {
        use render::packmem::PackMemory;
        let mb = 1u64 << 20;
        let m = PackMemory { used: 812 * mb + 5, budget: 1024 * mb, textures: 150, reduced: 0, evicted: 0 };
        assert_eq!(memory_note(&m), "Pack textures: 812 of 1024 MB");
        assert_eq!(memory_note(&PackMemory { evicted: 3, ..m }), "Pack textures: 812 of 1024 MB (held)");
        assert_eq!(memory_note(&PackMemory { reduced: 1, ..m }), "Pack textures: 812 of 1024 MB (held)");
    }

    /// A stand-in past the pack's largest side (`render::PackLimits`) is
    /// drawn halved until it fits: its larger levels dropped, the size and
    /// level count `fitted` gives (what its texture is made at before it is
    /// read, `ask`) the levels `fit` leaves, so the read stand-in is written
    /// into it (`render::standin::fits`). One within it is as it was.
    #[test]
    fn a_stand_in_past_the_largest_side_is_halved_to_fit() {
        let chain = |w: u32, h: u32, n: usize| -> Vec<esf::Image> { (0..n).map(|k| image_of((w >> k).max(1), (h >> k).max(1), vec![7; ((w >> k).max(1) * (h >> k).max(1) * 4) as usize])).collect() };
        for (w, h, n, max) in [(4096, 4096, 7, 1024), (2048, 1024, 5, 1024), (4096, 2048, 2, 512), (1024, 1024, 1, 256), (512, 512, 6, 1024), (8, 8, 4, 1)] {
            let ((fw, fh), fnum) = fitted((w, h), n, max);
            let got = fit(chain(w, h, n), max);
            assert!(fw.max(fh) <= max && got[0].width.max(got[0].height) <= max, "{w}x{h} at most {max}");
            assert!(render::standin::fits(&got, (fw, fh, fnum as u32)), "{w}x{h}x{n} at {max}: {}x{}x{} vs {fw}x{fh}x{fnum}", got[0].width, got[0].height, got.len());
        }
        // within it: untouched
        assert_eq!(fitted((512, 512), 6, 1024), ((512, 512), 6));
        assert_eq!(fit(chain(512, 512, 6), 1024).len(), 6);
        // the bytes: a 4096 stand-in with its levels 85 MB, fitted to 1024 5.3 MB
        let ((fw, fh), fnum) = fitted((4096, 4096), 13, 1024);
        assert_eq!(render::standin::texture_bytes((4096, 4096, 13)) >> 20, 85);
        assert_eq!(render::standin::texture_bytes((fw, fh, fnum as u32)) * 10 >> 20, 53);
    }

    /// A surface record's body: `w` x `h` at 8 bits with `levels` levels,
    /// each a row length and its rows; palette entry i is (i, 255 - i, i / 2,
    /// 255), level k's texel (x, y) is x * 3 + y * 5 + k.
    fn record(w: usize, h: usize, levels: usize) -> Vec<u8> {
        let mut d = Vec::new();
        for v in [0x1234, w as i32, h as i32, 1, levels as i32] {
            d.extend_from_slice(&v.to_le_bytes());
        }
        d.extend_from_slice(&256i32.to_le_bytes());
        for i in 0..256u32 {
            d.extend_from_slice(&[i as u8, 255 - i as u8, (i / 2) as u8, 255]);
        }
        let (mut lw, mut lh) = (w, h);
        for k in 0..levels {
            d.extend_from_slice(&(lw as i32).to_le_bytes());
            for y in 0..lh {
                for x in 0..lw {
                    d.push((x * 3 + y * 5 + k) as u8);
                }
            }
            (lw, lh) = ((lw / 2).max(1), (lh / 2).max(1));
        }
        d
    }

    /// `record`'s surface in a container of its own (a 0x1000 record:
    /// type, version, size, children, then the body).
    fn surface(w: usize, h: usize, levels: usize) -> (esf::Container, esf::Surface) {
        let body = record(w, h, levels);
        let mut d = Vec::new();
        d.extend_from_slice(&0x1000u16.to_le_bytes());
        d.extend_from_slice(&0i16.to_le_bytes());
        d.extend_from_slice(&(body.len() as i32).to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&body);
        let c = esf::Container::parse_records(d);
        let s = c.surfaces[0].clone();
        (c, s)
    }

    fn png_bytes(w: u32, h: u32, color: png::ColorType, depth: png::BitDepth, px: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut e = png::Encoder::new(&mut out, w, h);
            e.set_color(color);
            e.set_depth(depth);
            e.write_header().unwrap().write_image_data(px).unwrap();
        }
        out
    }

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("eqoa-texpack-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A PNG as PCSX2's loader takes it: RGBA as it is, RGB with alpha 0x80
    /// (the GS's 1.0); grey and 16 bits made 8-bit RGB(A) first. The control:
    /// RGB's alpha is not 255.
    #[test]
    fn a_png_as_pcsx2_reads_it() {
        let rgba = read_png(&png_bytes(2, 1, png::ColorType::Rgba, png::BitDepth::Eight, &[1, 2, 3, 4, 5, 6, 7, 255])).unwrap();
        assert_eq!((rgba.width, rgba.height, rgba.rgba.as_slice(), rgba.alpha), (2, 1, &[1u8, 2, 3, 4, 5, 6, 7, 255][..], true));
        let rgb = read_png(&png_bytes(2, 1, png::ColorType::Rgb, png::BitDepth::Eight, &[1, 2, 3, 4, 5, 6])).unwrap();
        assert_eq!(rgb.rgba, vec![1, 2, 3, 0x80, 4, 5, 6, 0x80], "RGB: alpha 0x80, as PCSX2 makes it opaque");
        assert_ne!(rgb.rgba[3], 255, "the control: not 255");
        let grey = read_png(&png_bytes(1, 1, png::ColorType::Grayscale, png::BitDepth::Eight, &[9])).unwrap();
        assert_eq!(grey.rgba, vec![9, 9, 9, 0x80]);
        let ga = read_png(&png_bytes(1, 1, png::ColorType::GrayscaleAlpha, png::BitDepth::Eight, &[9, 7])).unwrap();
        assert_eq!(ga.rgba, vec![9, 9, 9, 7]);
        let deep = read_png(&png_bytes(1, 1, png::ColorType::Rgb, png::BitDepth::Sixteen, &[0x12, 0x34, 0x56, 0x78, 0x9A, 0xBC])).unwrap();
        assert_eq!(deep.rgba, vec![0x12, 0x56, 0x9A, 0x80], "16 bits: the high byte");
        assert!(read_png(b"not a png").is_err());
    }

    /// A DDS header (`DDS_HEADER`, 124 bytes after the magic) for `w` x `h`,
    /// `mips` levels named when not 0, and the pixel format given.
    fn dds(w: u32, h: u32, mips: u32, pf: [u32; 8], dx10: Option<u32>, body: &[u8]) -> Vec<u8> {
        let mut b = b"DDS ".to_vec();
        let flags = 0x1007 | if mips > 0 { 0x0002_0000 } else { 0 };
        for v in [124, flags, h, w, 0, 0, mips] {
            b.extend_from_slice(&u32::to_le_bytes(v));
        }
        b.extend_from_slice(&[0; 44]);
        for v in pf {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&[0; 20]);
        if let Some(f) = dx10 {
            for v in [f, 3, 0, 1, 0] {
                b.extend_from_slice(&u32::to_le_bytes(v));
            }
        }
        b.extend_from_slice(body);
        b
    }

    /// The DDS forms PCSX2 reads, as it reads them: A8R8G8B8 swapped to RGBA,
    /// X8R8G8B8 alpha 0xFF, X8B8G8R8 alpha 0x80, R8G8B8 alpha 0xFF, A8B8G8R8
    /// as it is; a BC1 block and its mip levels; a DX10 header's BC7. The
    /// controls: an unknown format, a volume, a compressed base not of whole
    /// blocks, and a base the file is short of, are refused.
    #[test]
    fn a_dds_as_pcsx2_reads_it() {
        let px = [1u8, 2, 3, 4, 5, 6, 7, 8];
        let argb = [32, 0x41, 0, 32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
        assert_eq!(read_dds(&dds(2, 1, 0, argb, None, &px)).unwrap()[0].rgba, vec![3, 2, 1, 4, 7, 6, 5, 8]);
        let xrgb = [32, 0x40, 0, 32, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0];
        assert_eq!(read_dds(&dds(2, 1, 0, xrgb, None, &px)).unwrap()[0].rgba, vec![3, 2, 1, 0xFF, 7, 6, 5, 0xFF]);
        let xbgr = [32, 0x40, 0, 32, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0];
        assert_eq!(read_dds(&dds(2, 1, 0, xbgr, None, &px)).unwrap()[0].rgba, vec![1, 2, 3, 0x80, 5, 6, 7, 0x80]);
        let bgr = [32, 0x40, 0, 24, 0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0];
        assert_eq!(read_dds(&dds(2, 1, 0, bgr, None, &px[..6])).unwrap()[0].rgba, vec![3, 2, 1, 0xFF, 6, 5, 4, 0xFF]);
        let abgr = [32, 0x41, 0, 32, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000];
        assert_eq!(read_dds(&dds(2, 1, 0, abgr, None, &px)).unwrap()[0].rgba, px.to_vec());
        // BC1: a block of one colour (both ends pure red, 0xF800), 8 x 4 and
        // its two levels after it (4 x 2 and 2 x 1, a block each)
        let red = [0x00u8, 0xF8, 0x00, 0xF8, 0, 0, 0, 0];
        let dxt1 = [32, 4, u32::from_le_bytes(*b"DXT1"), 0, 0, 0, 0, 0];
        let body: Vec<u8> = red.iter().copied().cycle().take(8 * 4).collect();
        let l = read_dds(&dds(8, 4, 3, dxt1, None, &body)).unwrap();
        assert_eq!(l.iter().map(|i| (i.width, i.height)).collect::<Vec<_>>(), vec![(8, 4), (4, 2), (2, 1)]);
        assert!(l.iter().all(|i| i.rgba.chunks(4).all(|p| p == [255, 0, 0, 255])), "pure red, opaque");
        // a level the file is short of ends the list
        assert_eq!(read_dds(&dds(8, 4, 3, dxt1, None, &body[..24])).unwrap().len(), 2);
        // the flag with a count of 0: the whole chain (8 x 4 to 1 x 1)
        let whole: Vec<u8> = red.iter().copied().cycle().take(8 * 5).collect();
        assert_eq!(read_dds(&dds(8, 4, 0, dxt1, None, &whole)).unwrap().len(), 1, "no flag: the base alone");
        let mut flagged = dds(8, 4, 0, dxt1, None, &whole);
        flagged[4 + 4 + 2] |= 0x02; // DDSD_MIPMAPCOUNT (0x20000), its count 0
        assert_eq!(read_dds(&flagged).unwrap().len(), 4, "8x4, 4x2, 2x1, 1x1");
        // BC7 through a DX10 header (format 98)
        let dx10 = [32, 4, u32::from_le_bytes(*b"DX10"), 0, 0, 0, 0, 0];
        let bc7 = read_dds(&dds(4, 4, 0, dx10, Some(98), &[0x40, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0])).unwrap();
        assert_eq!((bc7[0].width, bc7[0].height, bc7[0].rgba.len()), (4, 4, 64));
        // the controls
        let unknown = [32, 4, u32::from_le_bytes(*b"ATI2"), 0, 0, 0, 0, 0];
        assert!(read_dds(&dds(4, 4, 0, unknown, None, &[0; 16])).is_err());
        let mut volume = dds(2, 1, 0, abgr, None, &px);
        volume[4 + 4 + 2] |= 0x80; // DDSD_DEPTH
        assert!(read_dds(&volume).is_err());
        assert!(read_dds(&dds(6, 4, 0, dxt1, None, &[0; 16])).is_err(), "6 wide: not whole blocks");
        assert!(read_dds(&dds(8, 4, 0, dxt1, None, &red)).is_err(), "short of its base");
    }

    /// A pack's folder read as PCSX2 reads it: at any depth, `.png` and
    /// `.dds` in any case, names PCSX2 reads only (a dumped level's
    /// `-mip<n>` and other files passed over), of two with one name the
    /// first in path order.
    #[test]
    fn a_pack_folder_as_pcsx2_reads_it() {
        let d = temp("scan");
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        let png = png_bytes(3, 2, png::ColorType::Rgba, png::BitDepth::Eight, &[0; 24]);
        let abgr = [32, 0x41, 0, 32, 0x0000_00ff, 0x0000_ff00, 0x00ff_0000, 0xff00_0000];
        for f in ["1-2-00001993.png", "a/3-4-00001993.PNG", "a/b/1-2-00001993.png", "6-7-00001993-mip1.png", "readme.txt", "8-9-00001993.jpg"] {
            std::fs::write(d.join(f), &png).unwrap();
        }
        std::fs::write(d.join("a/b/5-00000001.dds"), dds(4, 8, 0, abgr, None, &[0; 128])).unwrap();
        // the control: named as PCSX2 names one, but no picture
        std::fs::write(d.join("a/9-9-00001993.png"), b"x").unwrap();
        let ix = Index::scan(&d);
        let mut names: Vec<String> = ix.files.keys().map(|n| n.file_name(0)).collect();
        names.sort();
        assert_eq!(names, vec!["1-2-00001993.png", "3-4-00001993.png", "5-00000001.png"]);
        let n = Name::parse("1-2-00001993.png").unwrap();
        assert_eq!(ix.files[&n], d.join("1-2-00001993.png"), "the first in path order");
        assert!(ix.cluts.contains(&2) && ix.cluts.contains(&4));
        assert_eq!((ix.sizes[&n], ix.sizes[&Name::parse("5-00000001.png").unwrap()]), ((3, 2), (4, 8)), "each header's size");
        assert_eq!(header_size(&d.join("a/9-9-00001993.png")), None);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A replacement's levels: a larger one gets the levels it is larger by
    /// (a 256 for a 64 with three: five, down to 16), the file's own first;
    /// one the surface's size its three; a smaller its fewer. The control:
    /// each level is half the one before, the mean of its 2 x 2.
    #[test]
    fn a_replacements_levels() {
        let (_, s) = surface(64, 64, 3);
        assert_eq!(s.levels(), 3);
        let flat = |w: u32, v: u8| image_of(w, w, vec![v; (w * w * 4) as usize]);
        let sizes = |l: &[esf::Image]| l.iter().map(|i| i.width).collect::<Vec<_>>();
        assert_eq!(sizes(&with_levels(vec![flat(256, 9)], &s)), vec![256, 128, 64, 32, 16]);
        assert_eq!(sizes(&with_levels(vec![flat(64, 9)], &s)), vec![64, 32, 16]);
        assert_eq!(sizes(&with_levels(vec![flat(32, 9)], &s)), vec![32, 16]);
        // a DDS's own levels kept (their values), the rest made after them
        let own = with_levels(vec![flat(256, 1), flat(128, 2), flat(64, 3)], &s);
        assert_eq!(sizes(&own), vec![256, 128, 64, 32, 16]);
        assert_eq!((own[1].rgba[0], own[2].rgba[0], own[3].rgba[0]), (2, 3, 3), "its own, then made from its last");
        // a level of the file's not half the one before is not taken as one
        assert_eq!(with_levels(vec![flat(256, 1), flat(100, 2)], &s)[1].rgba[0], 1);
        let l = image_of(2, 2, vec![0, 0, 0, 0, 2, 2, 2, 2, 4, 4, 4, 4, 255, 255, 255, 255]);
        assert_eq!(half(&l).rgba, vec![65, 65, 65, 65], "(0 + 2 + 4 + 255 + 2) / 4");
        let level_shift = render::level_shift;
        assert_eq!((level_shift((256, 256), Some((64, 64))), level_shift((64, 64), Some((64, 64))), level_shift((32, 32), Some((64, 64)))), (2.0, 0.0, -1.0));
        assert_eq!(level_shift((128, 64), Some((64, 64))), 1.0, "the larger ratio");
        assert_eq!(level_shift((128, 128), None), 0.0, "no size known: none");
    }

    /// A surface's stand-in is the first of its names a pack has, in
    /// `GsTexture::names`' order (the whole chain's before the base's alone);
    /// a pack none of whose files has the surface's CLUT reads nothing. The
    /// control: with neither name, none.
    #[test]
    fn a_stand_in_by_its_names_in_order() {
        let (c, s) = surface(32, 32, 2);
        let d = &c.data;
        let t = s.gs(d).unwrap();
        let names = t.names();
        assert_eq!(names.len(), 3, "the chain, the base, the chain from level 1");
        let dir = temp("find");
        let pic = |name: &Name, v: u8| {
            let p = dir.join(name.file_name(0));
            std::fs::write(&p, png_bytes(32, 32, png::ColorType::Rgba, png::BitDepth::Eight, &vec![v; 32 * 32 * 4])).unwrap();
            p
        };
        let pack = |files: Vec<(Name, PathBuf)>| {
            let mut ix = Index::default();
            for (n, p) in files {
                ix.cluts.insert(n.clut_hash);
                ix.sizes.insert(n, (32, 32));
                ix.files.insert(n, p);
            }
            // read on the asking thread, as before 2026-11-09
            Pack::of(Some([ix, Index::default()]), None, true)
        };
        let (chain, base) = (pic(&names[0].0, 10), pic(&names[1].0, 20));
        let both = pack(vec![(names[0].0, chain.clone()), (names[1].0, base.clone())]);
        let got = both.levels_for(d, &s, esf::Era::Frontiers).unwrap();
        assert_eq!((got[0].rgba[0], got.len()), (10, 2), "the chain's, its two levels");
        assert!(both.levels_for(d, &s, esf::Era::Y2002).is_none(), "the 2002 disc's folder has none");
        let only_base = pack(vec![(names[1].0, base)]);
        assert_eq!(only_base.levels_for(d, &s, esf::Era::Frontiers).unwrap()[0].rgba[0], 20);
        let other = Name { clut_hash: names[0].0.clut_hash ^ 1, ..names[0].0 };
        assert!(pack(vec![(other, chain)]).levels_for(d, &s, esf::Era::Frontiers).is_none(), "the control: another CLUT");
        assert!(pack(vec![]).levels_for(d, &s, esf::Era::Frontiers).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A dump writes every name of the texture, each its first level's
    /// picture as PCSX2 dumps it (its CLUT's colours), and leaves a file
    /// there already as it is.
    #[test]
    fn a_dump_writes_every_name() {
        let (c, s) = surface(32, 32, 2);
        let d = &c.data;
        let t = s.gs(d).unwrap();
        let dir = temp("dump");
        let kept = dir.join(t.names()[1].0.file_name(0));
        std::fs::write(&kept, b"mine").unwrap();
        let dumper = Dumper::new([Some(dir.clone()), None]).unwrap();
        dumper.dump(d, &s, esf::Era::Frontiers);
        assert_eq!(dumper.seen.lock().unwrap().len(), 1);
        dumper.dump(d, &s, esf::Era::Frontiers);
        dumper.dump(d, &s, esf::Era::Y2002);
        assert_eq!(dumper.seen.lock().unwrap().len(), 1, "handed over once; the 2002 disc's has no folder");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(10);
        while dumper.pending.load(Ordering::Relaxed) > 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(dumper.written.load(Ordering::Relaxed), 2, "two of three names, once each");
        assert_eq!(std::fs::read(&kept).unwrap(), b"mine", "a file there already left as it is");
        for (n, level) in t.names() {
            if n == t.names()[1].0 {
                continue;
            }
            let img = read_png(&std::fs::read(dir.join(n.file_name(0))).unwrap()).unwrap();
            assert_eq!((img.width, img.rgba), (t.levels[level].width, t.rgba(level)), "{}", n.file_name(0));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- where the folders are ----

    /// The folder a player finds the program in: its own; a Mac app's the
    /// folder holding the app; an AppImage's the image's folder while the
    /// program runs from inside its mount. The controls: the same app's
    /// path off a Mac, a `Contents/MacOS` in no `.app`, a program outside
    /// the AppImage's mount (one it started), and an image or a mount not
    /// named absolutely, are each the program's own folder.
    #[test]
    fn the_folder_a_player_finds_the_program_in() {
        let p = |s: &str| if cfg!(windows) && s.starts_with('/') { PathBuf::from(format!("C:{s}")) } else { PathBuf::from(s) };
        let got = |exe: &str, appimage: Option<(&str, &str)>, mac: bool| {
            let appimage = appimage.map(|(i, m)| (p(i), p(m)));
            program_folder(&p(exe), appimage.as_ref().map(|(i, m)| (i.as_path(), m.as_path())), mac)
        };
        let want = |d: &str, n: &str| Some((p(d), n.to_string()));
        assert_eq!(got("/home/x/eqoa-vanilla-linux-x86_64/eqoa", None, false), want("/home/x/eqoa-vanilla-linux-x86_64", "eqoa"), "the release's archive");
        assert_eq!(got("/home/x/Downloads/eqoa-vanilla-linux-x86_64", None, false), want("/home/x/Downloads", "eqoa-vanilla-linux-x86_64"), "its bare program");
        assert_eq!(got("/Users/x/eqoa-vanilla-macos/eqoa", None, true), want("/Users/x/eqoa-vanilla-macos", "eqoa"), "the release's Mac program, no app");
        let app = "/Users/x/Games/Eqoa.app/Contents/MacOS/eqoa";
        assert_eq!(got(app, None, true), want("/Users/x/Games", "Eqoa.app"), "a Mac app: the folder holding it");
        assert_eq!(got(app, None, false), want("/Users/x/Games/Eqoa.app/Contents/MacOS", "eqoa"), "the control: off a Mac");
        assert_eq!(got("/Users/x/Games/Eqoa/Contents/MacOS/eqoa", None, true), want("/Users/x/Games/Eqoa/Contents/MacOS", "eqoa"), "the control: no .app");
        let image = Some(("/home/x/Apps/Eqoa-x86_64.AppImage", "/tmp/.mount_EqoaAb"));
        assert_eq!(got("/tmp/.mount_EqoaAb/usr/bin/eqoa", image, false), want("/home/x/Apps", "Eqoa-x86_64.AppImage"), "an AppImage: the image's folder");
        assert_eq!(got("/home/x/eqoa/eqoa", image, false), want("/home/x/eqoa", "eqoa"), "the control: started by an AppImage, not in one");
        assert_eq!(got("/tmp/.mount_EqoaAb/usr/bin/eqoa", Some(("Eqoa.AppImage", "/tmp/.mount_EqoaAb")), false), want("/tmp/.mount_EqoaAb/usr/bin", "eqoa"), "an image named relatively");
        assert_eq!(got("/tmp/.mount_EqoaAb/usr/bin/eqoa", Some(("/home/x/Eqoa.AppImage", "")), false), want("/tmp/.mount_EqoaAb/usr/bin", "eqoa"), "an empty mount");
    }

    /// A test's program folder and config directory, under one of its own:
    /// `game` and `config`.
    fn folders(name: &str) -> (PathBuf, PathBuf, PathBuf) {
        let d = temp(name);
        let (game, config) = (d.join("game"), d.join("config"));
        std::fs::create_dir_all(&game).unwrap();
        std::fs::create_dir_all(&config).unwrap();
        (d, game, config)
    }

    /// A pack's file in the `textures` folder `t`, at `rel` under the
    /// Frontiers disc's replacements.
    fn put(t: &Path, rel: &str, b: &[u8]) -> PathBuf {
        let p = t.join(esf::pcsx2::SERIAL).join("replacements").join(rel);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, b).unwrap();
        p
    }

    /// A one-texel PNG of `v` in the `textures` folder `t` (`put`), for what
    /// reads its headers (`Index::scan`).
    fn put_png(t: &Path, rel: &str, v: u8) -> PathBuf {
        put(t, rel, &png_bytes(1, 1, png::ColorType::Rgba, png::BitDepth::Eight, &[v, v, v, 255]))
    }

    /// `dir`'s mode set (Unix), and whether this test can be refused at all
    /// (not as root, whom permissions do not stop).
    #[cfg(unix)]
    fn mode(dir: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[cfg(unix)]
    fn refused(dir: &Path) -> bool {
        let probe = dir.join("probe");
        let wrote = std::fs::write(&probe, b"").is_ok();
        let _ = std::fs::remove_file(&probe);
        if wrote {
            eprintln!("skipped: {} was written to with its write permission off (root?)", dir.display());
        }
        !wrote
    }

    /// Beside the program: a `textures` made there, none in the settings;
    /// the settings' from before moved there whole, a pack and dumps in it
    /// (one rename), and found as it is the next time. The control: one
    /// beside the program already (the player's, or another copy of the
    /// game's) moves nothing, and the old one is read after it.
    #[test]
    fn beside_the_program_and_the_old_folder_moved_there() {
        let (d, game, config) = folders("beside");
        let p = resolve(Some((&game, "eqoa.exe")), &config);
        assert_eq!(p, Place { dir: game.join("textures"), also: None, beside: Beside::Program("eqoa.exe".into()), moved: None, why: None });
        assert!(game.join("textures").is_dir(), "made for the player to find");
        assert!(!config.join("textures").exists(), "none in the settings");
        assert_eq!(std::fs::read_dir(game.join("textures")).unwrap().count(), 0, "the write test's file taken away");
        let _ = std::fs::remove_dir_all(&d);

        let (d, game, config) = folders("moved");
        let (old, new) = (config.join("textures"), game.join("textures"));
        let pack = put(&old, "a/1-2-00001993.png", b"pack");
        let dump = old.join(esf::pcsx2::SERIAL).join("dumps").join("3-4-00001993.png");
        std::fs::create_dir_all(dump.parent().unwrap()).unwrap();
        std::fs::write(&dump, b"dump").unwrap();
        let p = resolve(Some((&game, "eqoa")), &config);
        assert_eq!((&p.dir, &p.also, &p.moved, &p.why), (&new, &None, &Some(old.clone()), &None));
        let there = |f: &Path| new.join(f.strip_prefix(&old).unwrap());
        assert_eq!((std::fs::read(there(&pack)).unwrap(), std::fs::read(there(&dump)).unwrap()), (b"pack".to_vec(), b"dump".to_vec()));
        assert!(!old.exists(), "moved, not copied");
        assert_eq!(resolve(Some((&game, "eqoa")), &config), Place { moved: None, ..p }, "the next start: as it is now");
        let _ = std::fs::remove_dir_all(&d);

        let (d, game, config) = folders("both");
        let (old, new) = (config.join("textures"), game.join("textures"));
        let kept = put(&old, "1-2-00001993.png", b"old");
        put(&new, "5-6-00001993.png", b"new");
        let p = resolve(Some((&game, "eqoa")), &config);
        assert_eq!((&p.dir, &p.also, &p.moved), (&new, &Some(old.clone()), &None), "the control: one there already");
        assert_eq!(std::fs::read(&kept).unwrap(), b"old", "left where it is");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A program folder the game cannot write to (Program Files, /usr/bin,
    /// a read-only mount): the settings' folder, as before, said so, with a
    /// `textures` beside the program read after it; with none there, none
    /// made. The control: the same folder writable is the one beside it.
    #[cfg(unix)]
    #[test]
    fn a_program_folder_that_cannot_be_written_to() {
        let (d, game, config) = folders("readonly");
        let (old, new) = (config.join("textures"), game.join("textures"));
        let mine = put(&old, "3-4-00001993.png", b"mine");
        put(&new, "1-2-00001993.png", b"theirs");
        mode(&new, 0o555);
        mode(&game, 0o555);
        if refused(&new) {
            let p = resolve(Some((&game, "eqoa.exe")), &config);
            assert_eq!((&p.dir, &p.also, &p.moved), (&old, &Some(new.clone()), &None));
            assert_eq!(p.beside, Beside::Settings { program: "eqoa.exe".into(), config: "config".into() });
            assert!(p.why.as_deref().is_some_and(|w| w.contains("cannot be written to")), "{:?}", p.why);
            assert_eq!((p.beside.packs(), p.beside.folder()), ("config's textures".to_string(), "eqoa.exe's folder is read-only".to_string()));
            assert_eq!(std::fs::read(&mine).unwrap(), b"mine", "nothing moved");
            // a read-only folder with none beside the program
            let bare = d.join("bare");
            std::fs::create_dir_all(&bare).unwrap();
            mode(&bare, 0o555);
            let p = resolve(Some((&bare, "eqoa")), &config);
            assert_eq!((&p.dir, &p.also), (&old, &None));
            assert!(!bare.join("textures").exists(), "none made there");
            mode(&bare, 0o755);
        }
        mode(&game, 0o755);
        mode(&new, 0o755);
        let p = resolve(Some((&game, "eqoa.exe")), &config);
        assert_eq!((&p.dir, &p.beside), (&new, &Beside::Program("eqoa.exe".into())), "the control: writable");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The settings' folder that cannot be moved (on another disk, where a
    /// rename is refused): read after the new one, which takes the dumps.
    /// Refused here by its config directory's permissions, and, where the
    /// machine has a RAM disk on another device (/dev/shm), by another
    /// disk; a link to a folder is never moved (a relative one would point
    /// elsewhere). The control: the refusal lifted, it is moved.
    #[cfg(unix)]
    #[test]
    fn an_old_folder_not_moved_is_read_after_the_new() {
        use std::os::unix::fs::MetadataExt;
        let (d, game, config) = folders("kept");
        let (old, new) = (config.join("textures"), game.join("textures"));
        put_png(&old, "1-2-00001993.png", 1);
        mode(&config, 0o555);
        if refused(&config) {
            let p = resolve(Some((&game, "eqoa")), &config);
            assert_eq!((&p.dir, &p.also, &p.moved), (&new, &Some(old.clone()), &None));
            assert!(p.why.as_deref().is_some_and(|w| w.contains("was not moved")), "{:?}", p.why);
            let pack = Pack::at(&p, true, true, true, Opts::default());
            assert_eq!(pack.count(esf::Era::Frontiers), 1, "its pack read");
            assert_eq!(pack.dumper.as_ref().unwrap().dirs[0], Some(new.join(esf::pcsx2::SERIAL).join("dumps")), "dumps to the new one");
        }
        mode(&config, 0o755);
        let _ = std::fs::remove_dir_all(&new);
        let p = resolve(Some((&game, "eqoa")), &config);
        assert_eq!((&p.also, &p.moved), (&None, &Some(old.clone())), "the control: moved");
        let _ = std::fs::remove_dir_all(&d);

        // another disk
        let shm = Path::new("/dev/shm");
        let other = shm.join(format!("eqoa-texpack-disk-{}", std::process::id()));
        let devices = std::fs::metadata(shm).ok().zip(std::fs::metadata(std::env::temp_dir()).ok()).map(|(a, b)| (a.dev(), b.dev()));
        if devices.is_some_and(|(a, b)| a != b) && std::fs::create_dir_all(other.join("config")).is_ok() {
            let (d, game, _) = folders("disk");
            let config = other.join("config");
            put(&config.join("textures"), "1-2-00001993.png", b"old");
            let p = resolve(Some((&game, "eqoa")), &config);
            assert_eq!((&p.dir, &p.also, &p.moved), (&game.join("textures"), &Some(config.join("textures")), &None), "another disk");
            assert!(p.why.as_deref().is_some_and(|w| w.contains("was not moved")), "{:?}", p.why);
            let _ = std::fs::remove_dir_all(&other);
            let _ = std::fs::remove_dir_all(&d);
        } else {
            eprintln!("no second disk to hand: another disk's refusal not shown");
        }

        // a link
        let (d, game, config) = folders("link");
        let real = d.join("packs");
        put_png(&real, "1-2-00001993.png", 1);
        std::os::unix::fs::symlink(&real, config.join("textures")).unwrap();
        let p = resolve(Some((&game, "eqoa")), &config);
        assert_eq!((&p.also, &p.moved), (&Some(config.join("textures")), &None), "a link left");
        assert_eq!(Pack::at(&p, true, false, true, Opts::default()).count(esf::Era::Frontiers), 1, "and read");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Android (no program folder of a player's): the settings' folder, as
    /// before, nothing made until it is wanted; settings kept in the
    /// program's own folder (`$EQOA_CONFIG` there): the one folder.
    #[test]
    fn android_and_settings_in_the_programs_folder() {
        let (d, game, config) = folders("only");
        assert_eq!(resolve(None, &config), Place { dir: config.join("textures"), also: None, beside: Beside::Only, moved: None, why: None });
        assert!(!config.join("textures").exists());
        assert_eq!(Beside::Only.packs(), "textures/SLUS-20744", "as the page said before");
        put(&game.join("textures"), "1-2-00001993.png", b"here");
        let p = resolve(Some((&game, "eqoa")), &game);
        assert_eq!((&p.dir, &p.also, &p.moved), (&game.join("textures"), &None, &None));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The packs of `dir` read before `also`'s: a name both have is `dir`'s
    /// file, one `also` alone has its, each disc's; dumps go to `dir`
    /// alone. The control: without `also` its files are not read.
    #[test]
    fn packs_read_in_both_folders_and_dumps_written_in_the_first() {
        let (d, game, config) = folders("two");
        let (new, old) = (game.join("textures"), config.join("textures"));
        let mine = put_png(&new, "1-2-00001993.png", 1);
        put_png(&old, "1-2-00001993.png", 2);
        let theirs = put_png(&old, "x/3-4-00001993.png", 3);
        let y2002 = old.join(SERIAL_2002).join("replacements").join("7-8-00001993.png");
        std::fs::create_dir_all(y2002.parent().unwrap()).unwrap();
        std::fs::write(&y2002, png_bytes(1, 1, png::ColorType::Rgba, png::BitDepth::Eight, &[4, 4, 4, 255])).unwrap();
        let place = Place { dir: new.clone(), also: Some(old.clone()), beside: Beside::Program("eqoa".into()), moved: None, why: None };
        let pack = Pack::at(&place, true, true, true, Opts::default());
        let packs = pack.packs.as_ref().unwrap();
        let file = |era: usize, n: &str| packs[era].files.get(&Name::parse(n).unwrap()).cloned();
        assert_eq!(file(0, "1-2-00001993.png"), Some(mine), "the new folder's");
        assert_eq!(file(0, "3-4-00001993.png"), Some(theirs), "the old folder's own");
        assert_eq!(file(1, "7-8-00001993.png"), Some(y2002), "the 2002 disc's, there too");
        let dirs = &pack.dumper.as_ref().unwrap().dirs;
        assert_eq!(dirs, &[Some(new.join(esf::pcsx2::SERIAL).join("dumps")), Some(new.join(SERIAL_2002).join("dumps"))]);
        assert!(new.join(esf::pcsx2::SERIAL).join("dumps").is_dir() && !old.join(esf::pcsx2::SERIAL).join("dumps").exists());
        let alone = Pack::at(&Place { also: None, ..place }, true, false, true, Opts::default());
        assert_eq!((alone.count(esf::Era::Frontiers), alone.count(esf::Era::Y2002)), (1, 0), "the control: the new folder's alone");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// What Extended's Textures says beside Back, row by row, with a folder
    /// beside the program, one in the settings (the program's read-only),
    /// and none (a run that keeps no settings); Texture Folder shows the
    /// Frontiers disc's folder, made with its replacements as PCSX2 makes
    /// it. The control: with no folder it shows none.
    #[test]
    fn what_the_textures_page_says_and_shows() {
        // Texture Packs' row
        const PACKS: i32 = 50;
        crate::settings::testing::reset(false);
        let d = temp("note");
        let set = |texture_packs: bool, dump_textures: bool| crate::settings::set_client(crate::settings::ClientOptions { texture_packs, dump_textures, ..crate::settings::client() });
        testing::set_place(None);
        assert_eq!(note(ROW_FOLDER).as_deref(), Some("No folder here"));
        assert!(!open_folder() && testing::shown().is_empty(), "the control: none to show");
        set(true, false);
        assert_eq!(note(PACKS).as_deref(), Some("No folder here"));
        let beside = Place { dir: d.join("textures"), also: None, beside: Beside::Program("eqoa.exe".into()), moved: None, why: None };
        testing::set_place(Some(beside.clone()));
        assert_eq!(note(PACKS).as_deref(), Some("None in eqoa.exe's textures"));
        assert_eq!(note(ROW_FOLDER).as_deref(), Some("Beside eqoa.exe"));
        assert_eq!(note(ROW_DUMPS), None, "Dump Textures off");
        set(false, true);
        assert_eq!((note(PACKS), note(ROW_DUMPS).as_deref()), (None, Some("0 dumped")));
        assert!(open_folder());
        let serial = d.join("textures").join(esf::pcsx2::SERIAL);
        assert_eq!(testing::shown(), vec![serial.clone()]);
        assert!(serial.join("replacements").is_dir());
        let settings = Place { beside: Beside::Settings { program: "eqoa.exe".into(), config: "eqoa-rs".into() }, ..beside };
        testing::set_place(Some(settings));
        set(true, false);
        assert_eq!(note(PACKS).as_deref(), Some("None in eqoa-rs's textures"));
        assert_eq!(note(ROW_FOLDER).as_deref(), Some("eqoa.exe's folder is read-only"));
        // a long name (the release's bare download's, an AppImage's) as the
        // game, so that the note fits
        let long = "eqoa-vanilla-windows-x86_64.exe".to_string();
        assert_eq!((Beside::Program(long.clone()).packs(), Beside::Program(long.clone()).folder()), ("the game's textures".to_string(), "Beside the game".to_string()));
        let config = "a-config-folder-of-a-test".to_string();
        assert_eq!(Beside::Settings { program: long, config }.packs(), "the settings' textures");
        assert_eq!(Beside::Settings { program: "Eqoa-x86_64.AppImage".into(), config: "eqoa-rs".into() }.folder(), "The game's folder is read-only");
        testing::set_place(None);
        crate::settings::testing::reset(false);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A pack of one stand-in, `w` x `h` of the value `v`, for the surface
    /// `s` of `c` (its first name), read on its own thread unless
    /// `blocking`; the folder it is in.
    fn one_stand_in(name: &str, c: &esf::Container, s: &esf::Surface, (w, h): (u32, u32), v: u8, blocking: bool, dumps: Option<PathBuf>) -> (Pack, PathBuf) {
        let dir = temp(name);
        let n = s.gs(&c.data).unwrap().names()[0].0;
        let p = dir.join(n.file_name(0));
        std::fs::write(&p, png_bytes(w, h, png::ColorType::Rgba, png::BitDepth::Eight, &vec![v; (w * h * 4) as usize])).unwrap();
        let ix = Index::scan(&dir);
        assert_eq!(ix.files.len(), 1);
        let dumper = dumps.map(|d| Dumper::new([Some(d), None]).unwrap());
        (Pack::of(Some([ix, Index::default()]), dumper, blocking), dir)
    }

    /// A stand-in is read off the frame (the owner, 2026-11-09: "lets make
    /// texture packs load async"): asked for, its size and level count are
    /// known at once (its header's) and the frame goes on with the
    /// surface's own, frame after frame, while the reader is held; let go,
    /// it comes back under the key it was asked for, every level the size
    /// asked, and from then on is the surface's levels. The control: read on
    /// the asking thread (a shot's, as before), the first ask gives it.
    #[test]
    fn a_stand_in_is_read_off_the_frame() {
        let (c, s) = surface(64, 64, 3);
        let (pack, dir) = one_stand_in("async", &c, &s, (256, 256), 7, false, None);
        let held = pack.shared.hold.lock().unwrap();
        let want = (256, 256, level_count((256, 256), &s) as u32);
        assert_eq!(want.2, 5, "the surface's 3 and the 2 it is larger by");
        for frame in 0..30 {
            let t = std::time::Instant::now();
            assert_eq!(pack.ask(42, &c.data, &s, esf::Era::Frontiers), Some(want), "frame {frame}: its size, asked");
            assert!(pack.levels_for(&c.data, &s, esf::Era::Frontiers).is_none(), "frame {frame}: the surface's own meanwhile");
            assert!(render::Pack::take_ready(&pack).is_empty());
            assert!(t.elapsed() < std::time::Duration::from_millis(250), "frame {frame} waited {:?}", t.elapsed());
        }
        drop(held);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let mut frames = 0;
        let ready = loop {
            let r = render::Pack::take_ready(&pack);
            if !r.is_empty() || std::time::Instant::now() > until {
                break r;
            }
            frames += 1;
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(ready.len(), 1, "once, however often it was asked (after {frames} more frames)");
        assert_eq!(ready[0].0, 42);
        assert!(render::standin::fits(&ready[0].1, want));
        assert_eq!(ready[0].1[0].rgba[..4], [7, 7, 7, 7]);
        assert_eq!(pack.ask(42, &c.data, &s, esf::Era::Frontiers), None, "read: no more asking");
        assert_eq!(pack.levels_for(&c.data, &s, esf::Era::Frontiers).unwrap().len(), 5);
        let _ = std::fs::remove_dir_all(&dir);
        // the control
        let (sync, dir) = one_stand_in("sync", &c, &s, (256, 256), 7, true, None);
        assert_eq!(sync.ask(42, &c.data, &s, esf::Era::Frontiers), None, "nothing to ask: read as it is wanted");
        assert_eq!(sync.levels_for(&c.data, &s, esf::Era::Frontiers).map(|l| (l.len(), l[0].width)), Some((5, 256)), "the control: at the first ask");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// One picture on the card for every 2D layer (`picture`): the HUD's and
    /// the map's each made their own of every surface, the frame the world
    /// was entered on (jib's board 2198). Of a surface's own and of a pack's
    /// alike; a pack's is not its own, and one no layer draws any more is let
    /// go and made again.
    #[test]
    fn two_layers_draw_one_picture() {
        let Some((device, queue)) = gpu() else { return };
        let (c, s) = surface(64, 64, 3);
        let era = esf::Era::Frontiers;
        let get = |p: Option<&Pack>| picture_of(p, &device, &queue, &c, &s, era).unwrap().0;
        let (own, again) = (get(None), get(None));
        assert!(Arc::ptr_eq(&own, &again), "the surface's own");
        let (pack, dir) = one_stand_in("picture", &c, &s, (256, 256), 5, true, None);
        let (hud, map) = (get(Some(&pack)), get(Some(&pack)));
        assert!(Arc::ptr_eq(&hud, &map), "the pack's");
        assert!(!Arc::ptr_eq(&hud, &own), "the control: the pack's is not the game's");
        let gone = Arc::downgrade(&hud);
        drop((hud, map));
        assert!(gone.upgrade().is_none(), "nothing kept of a layer that went");
        let _ = get(Some(&pack));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A device in place of a lost one draws pictures of its own while the
    /// lost one's layer still holds its (`redraw_all`): on an instance of its
    /// own, as a page's is, it is the same device to wgpu's `==`, the numbers
    /// starting again, and binding the old one's picture stopped the client.
    #[test]
    fn a_new_device_takes_no_picture_of_the_lost_one() {
        let (Some((lost, lost_queue)), Some((new, queue))) = (gpu(), gpu()) else { return };
        let (c, s) = surface(64, 64, 3);
        let era = esf::Era::Frontiers;
        let held = picture_of(None, &lost, &lost_queue, &c, &s, era).unwrap().0;
        if held.of(&new) {
            let taken = picture_of(None, &new, &queue, &c, &s, era).unwrap().0;
            assert!(Arc::ptr_eq(&held, &taken), "the control: the two devices' numbers are one");
        }
        redraw_all();
        let own = picture_of(None, &new, &queue, &c, &s, era).unwrap().0;
        assert!(!Arc::ptr_eq(&held, &own), "the lost device's picture drawn on the new one");
        println!("numbers alike: {}", held.of(&new));
    }

    fn gpu() -> Option<(wgpu::Device, wgpu::Queue)> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).ok()
    }

    /// A zone's stand-ins made ready before it is drawn (`prefetch`): once
    /// the workers have them, a frame's ask finds it ready (no placeholder)
    /// and its levels are there at once; a second prefetch queues nothing.
    /// The control: without the prefetch, the first ask makes a placeholder.
    #[test]
    fn a_zone_prefetched_is_ready_when_drawn() {
        let (c, s) = surface(64, 64, 3);
        let (pack, dir) = one_stand_in("prefetch", &c, &s, (256, 256), 5, false, None);
        assert_eq!(pack.prefetch(&c, esf::Era::Frontiers), 1);
        assert_eq!(pack.prefetch(&c, esf::Era::Frontiers), 0, "queued already");
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while pack.stats().ram_files == 0 {
            assert!(std::time::Instant::now() < until, "never made ready");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(pack.ask(7, &c.data, &s, esf::Era::Frontiers), None, "ready: no placeholder");
        assert_eq!(pack.levels_for(&c.data, &s, esf::Era::Frontiers).map(|l| (l.len(), l[0].width, l[0].rgba[0])), Some((5, 256, 5)));
        assert!(render::Pack::take_ready(&pack).is_empty(), "nothing to write in");
        assert_eq!(pack.prefetch(&c, esf::Era::Frontiers), 0, "in memory");
        // ready, but the frame has made enough at once: a placeholder, its
        // levels handed back by a worker as a read one's are
        assert_eq!(render::Pack::request(&pack, 9, &c, &s, esf::Era::Frontiers, 1 << 16), Some((256, 256, 5)));
        let ready = loop {
            let r = render::Pack::take_ready(&pack);
            if !r.is_empty() {
                break r;
            }
            assert!(std::time::Instant::now() < until, "never handed back");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!((ready[0].0, ready[0].1.len()), (9, 5));
        // A cold in-memory cache still goes through a worker when the
        // prepared file is already on disk.
        let cache = temp("prefetch-cache");
        let opts = Opts::default();
        let disk = || texcache::Disk::open(cache.clone());
        let first = Pack::with(Some([Index::scan(&dir), Index::default()]), None, true, opts, disk());
        assert!(first.levels_for(&c.data, &s, esf::Era::Frontiers).is_some(), "made and written to the cache");
        drop(first);
        let again = Pack::with(Some([Index::scan(&dir), Index::default()]), None, false, opts, disk());
        let held = again.shared.hold.lock().unwrap();
        assert_eq!(again.prefetch(&c, esf::Era::Frontiers), 1);
        assert!(again.ask(11, &c.data, &s, esf::Era::Frontiers).is_some());
        assert!(render::Pack::request_model(&again, 12, &c, &s, esf::Era::Frontiers));
        assert_eq!((again.stats().ram_files, again.stats().cached), (0, 0), "no cache I/O on the calling thread");
        drop(held);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        let ready = loop {
            let r = render::Pack::take_ready(&again);
            if !r.is_empty() {
                break r;
            }
            assert!(std::time::Instant::now() < until, "cached texture never handed back");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!((ready[0].0, ready[0].1[0].rgba[0]), (11, 5));
        let (key, pixels) = loop {
            if let Some(model) = render::Pack::take_model(&again) {
                break model;
            }
            assert!(std::time::Instant::now() < until, "model upload data never handed back");
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        let pixels = pixels.unwrap();
        assert_eq!((key, pixels.size()), (12, (256, 256, 5)));
        assert!(pixels.levels.iter().all(|l| !l.data.shared()), "the worker reads mapped data into upload buffers");
        assert_eq!((again.stats().ram_files, again.stats().cached), (1, 1));
        drop(again);
        let _ = std::fs::remove_dir_all(&cache);
        let _ = std::fs::remove_dir_all(&dir);
        let (cold, dir) = one_stand_in("prefetch-cold", &c, &s, (256, 256), 5, false, None);
        assert!(cold.ask(7, &c.data, &s, esf::Era::Frontiers).is_some(), "the control: a placeholder");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The 2D layer's picture holds the file it asked for once a worker has
    /// read it: pushed out of the pack's memory before the layer's next frame,
    /// it is not read again (with little memory the items' pictures were, for
    /// as long as they waited). One in memory is had at once; one that goes
    /// before it is read keeps nothing.
    #[test]
    fn a_wanted_picture_keeps_its_file() {
        let (c, s) = surface(64, 64, 3);
        let era = esf::Era::Frontiers;
        let (pack, dir) = one_stand_in("wanted", &c, &s, (256, 256), 5, false, None);
        let held = pack.shared.hold.lock().unwrap();
        let w = pack.ask_picture(&c.data, &s, era).unwrap();
        let gone = pack.ask_picture(&c.data, &s, era).unwrap();
        assert!(w.file.get().is_none(), "not read yet");
        let slot = Arc::downgrade(&gone.file);
        drop(gone);
        drop(held);
        let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while w.file.get().is_none() {
            assert!(std::time::Instant::now() < until, "never read");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(slot.upgrade().is_none());
        let again = pack.ask_picture(&c.data, &s, era).unwrap();
        assert!(again.file.get().is_some(), "in memory: at once");
        let l = pack.shared.loads.lock().unwrap();
        assert!(l.pictures.is_empty() && l.ram.contains(&w.path));
        drop(l);
        pack.shared.loads.lock().unwrap().ram.remove(&w.path);
        if let Some((device, queue)) = gpu() {
            let p = base_picture(&device, &queue, w.file.get().unwrap(), w.want, pack.shared.want.max_side);
            assert!(p.is_some(), "drawn though the memory let go of it");
        }
        assert_eq!(pack.shared.decoded.load(Ordering::Relaxed), 1, "read once");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file in memory when a texture asks for it, and pushed out of it
    /// before a worker got there (a pack larger than its memory, at a
    /// login), is read again for whoever waits: a model's and a
    /// placeholder's (Live petition 8028, "almost everything has reverted to
    /// base game textures"). They were left waiting for good, and every later
    /// ask of the same texture found them waiting and asked for nothing. The
    /// control: a file still in memory is handed over with no second read.
    #[test]
    fn a_file_out_of_memory_before_its_turn_is_read_again() {
        let (c, s) = surface(64, 64, 3);
        for evicted in [false, true] {
            let (pack, dir) = one_stand_in(&format!("evicted-{evicted}"), &c, &s, (256, 256), 5, false, None);
            assert_eq!(pack.prefetch(&c, esf::Era::Frontiers), 1);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            while pack.stats().ram_files == 0 {
                assert!(std::time::Instant::now() < until, "never made ready");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let (path, size) = pack.stand_in(&c.data, &s, esf::Era::Frontiers).unwrap();
            let want = level_count(size, &s);
            {
                // both asked for, and the file gone, while the workers wait
                // for the lock
                let mut l = pack.shared.loads.lock().unwrap();
                for (texkey, model) in [(21, false), (22, true)] {
                    pack.shared.ask_drawn(&mut l, &path, Waiter { texkey, want, model, skip: 0, recipe: None });
                }
                if evicted {
                    assert!(l.ram.remove(&path));
                }
            }
            let (mut placeholder, mut model) = (None, None);
            while placeholder.is_none() || model.is_none() {
                assert!(std::time::Instant::now() < until, "evicted {evicted}: placeholder {}, model {}", placeholder.is_some(), model.is_some());
                placeholder = placeholder.or_else(|| render::Pack::take_ready(&pack).into_iter().next());
                model = model.or_else(|| render::Pack::take_model(&pack));
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!((placeholder.unwrap().0, model.map(|(k, p)| (k, p.is_some())).unwrap()), (21, (22, true)));
            assert_eq!(pack.shared.decoded.load(Ordering::Relaxed), 1 + evicted as usize, "how often it was read");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }

    /// On a card that draws BCn with Pack Compression on, a stand-in in
    /// memory is handed to the renderer compressed (`render::Pack::packed`),
    /// the run of levels `levels` gives, its texels near them; with it off
    /// (the control) none is, and `levels` gives the RGBA.
    #[test]
    fn compressed_stand_ins_handed_over_as_blocks() {
        let (c, s) = surface(64, 64, 3);
        let dir = temp("packed");
        let n = s.gs(&c.data).unwrap().names()[0].0;
        let px: Vec<u8> = (0..256 * 256).flat_map(|i| [(i % 256) as u8, (i / 256) as u8, 40, 0x80]).collect();
        std::fs::write(dir.join(n.file_name(0)), png_bytes(256, 256, png::ColorType::Rgba, png::BitDepth::Eight, &px)).unwrap();
        for compress in [2u8, 1] {
            let opts = Opts { precache: false, compress, bc: true, max_side: 2048 };
            let pack = Pack::with(Some([Index::scan(&dir), Index::default()]), None, true, opts, None);
            let rgba = pack.levels_for(&c.data, &s, esf::Era::Frontiers).unwrap();
            let packed = render::Pack::packed(&pack, &c, &s, esf::Era::Frontiers);
            if compress == 1 {
                assert!(packed.is_none(), "the control: RGBA, handed over as levels");
                continue;
            }
            let p = packed.expect("compressed");
            assert_eq!(p.format, render::packed::Format::Bc7);
            assert_eq!(p.size(), (256, 256, rgba.len() as u32), "the levels `levels` gives");
            assert_eq!(p.alpha_min, 0x80);
            let back = texcache::images(&p);
            let err = back[0].rgba.iter().zip(&rgba[0].rgba).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap();
            assert!(err <= 8, "near: {err}");
            assert_eq!(pack.stats().compressed, 1);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A stand-in asked for by parts (`render::detail`) comes back off the
    /// frame as its last levels, texel for texel; and a recolour of one (a
    /// dye over a trim over a tint, a pet's cloth, a mask) made by the
    /// workers is what `levels` makes of it on the asking thread, every level,
    /// whatever part of it is asked for. The control: the recolour is not its
    /// source.
    #[test]
    fn parts_and_recolours_made_off_the_frame() {
        use render::{TextureSource, recolor};
        let trimmed = render::trimart::TRIMS.iter().find(|t| matches!(t.1, render::trimart::Trim::Gold)).unwrap().0;
        let mut body = record(64, 64, 3);
        body[..4].copy_from_slice(&trimmed.to_le_bytes());
        let mut d = Vec::new();
        d.extend_from_slice(&0x1000u16.to_le_bytes());
        d.extend_from_slice(&0i16.to_le_bytes());
        d.extend_from_slice(&(body.len() as i32).to_le_bytes());
        d.extend_from_slice(&0u32.to_le_bytes());
        d.extend_from_slice(&body);
        let c = esf::Container::parse_records(d);
        let s = c.surfaces[0].clone();
        let dir = temp("parts");
        let n = s.gs(&c.data).unwrap().names()[0].0;
        let px: Vec<u8> = (0..256u32 * 256).flat_map(|i| [200u8.wrapping_add((i % 40) as u8), 150, (i / 1024) as u8, 0x80]).collect();
        std::fs::write(dir.join(n.file_name(0)), png_bytes(256, 256, png::ColorType::Rgba, png::BitDepth::Eight, &px)).unwrap();
        let pack = |blocking| Arc::new(Pack::with(Some([Index::scan(&dir), Index::default()]), None, blocking, Opts { max_side: 2048, ..Opts::default() }, None));
        let mut lib = esf::Library::new();
        lib.add("parts", c);
        let id = trimmed as i32;
        let of = |source: i32, r: u32| recolor::recolored(source, r, |_| false);
        let tint = of(id, recolor::MUL << 24 | 0x80_C0F0);
        let trim = of(tint, recolor::TRIM << 24 | 0x20_40FF);
        let ids = [tint, trim, of(trim, recolor::DYE << 24 | 0x40_C080), of(id, recolor::SKIN << 24 | 19 << 16 | 107 << 8 | 59), of(id, recolor::TRIM_MASK << 24), of(tint, recolor::CLOTH << 24 | 0x10_2030), of(tint, recolor::BARE << 24 | 0x10_2030)];
        // what a pack read on the asking thread makes
        render::set_pack(Some(pack(true)));
        let tex = render::library_textures(&lib);
        let want: Vec<Vec<esf::Image>> = std::iter::once(id).chain(ids).map(|i| tex.levels(i)).collect();
        assert_eq!((want[0].len(), want[0][0].width), (5, 256));
        assert!(want[1..].iter().filter(|w| w[0].rgba != want[0][0].rgba).count() >= 5, "the control: recoloured");
        assert!(tex.part_size(id).is_none(), "nothing by parts on the asking thread");
        // and what the workers do
        let live = pack(false);
        render::set_pack(Some(live.clone()));
        for (i, want) in std::iter::once(id).chain(ids).zip(&want) {
            assert_eq!(tex.part_size(i), Some((256, 256, 5)));
            for skip in 0..3u32 {
                assert!(tex.request_part(i, 77 + u64::from(skip), skip), "{i} without {skip}");
                let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
                let (key, got) = loop {
                    if let Some(m) = render::Pack::take_model(&*live) {
                        break m;
                    }
                    assert!(std::time::Instant::now() < until, "{i} without {skip}: never came");
                    std::thread::sleep(std::time::Duration::from_millis(2));
                };
                let got = got.expect("made");
                assert_eq!((key, got.levels.len()), (77 + u64::from(skip), 5 - skip as usize));
                assert!(got.valid());
                for (g, w) in texcache::images(&got).iter().zip(&want[skip as usize..]) {
                    assert!((g.width, g.height) == (w.width, w.height) && g.rgba == w.rgba, "{i} without {skip}, the level {} across", w.width);
                }
            }
        }
        render::set_pack(None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Whether a frame has room for another of the 2D layers' pictures: until
    /// what it made took its share; and none held back where no frame begins
    /// one (a shot).
    #[test]
    fn a_frame_makes_pictures_for_its_share() {
        PACE.with(|p| p.set(None));
        assert!(pace_room());
        PACE.with(|p| p.set(Some(0.0)));
        assert!(pace_room(), "one at least");
        PACE.with(|p| p.set(Some(PACE_MOST)));
        assert!(!pace_room(), "the next frame's");
        PACE.with(|p| p.set(None));
    }

    /// With a pack and Dump Textures together, a dump is the game's own
    /// texture, the surface's levels as the disc has them, at its own size,
    /// never the pack's (larger, of another colour), read on the asking
    /// thread or on the reader's (the user, 2026-11-09: "it should only dump
    /// the raw, not the upscaled or replacements"). The control: the pack's
    /// levels are the stand-in's.
    #[test]
    fn dumps_are_the_raw_texture_with_a_pack() {
        let (c, s) = surface(32, 32, 2);
        let t = s.gs(&c.data).unwrap();
        for blocking in [true, false] {
            let dumps = temp(&format!("rawdumps-{blocking}"));
            let (pack, dir) = one_stand_in(&format!("rawpack-{blocking}"), &c, &s, (128, 128), 9, blocking, Some(dumps.clone()));
            let _ = pack.ask(1, &c.data, &s, esf::Era::Frontiers);
            let until = std::time::Instant::now() + std::time::Duration::from_secs(20);
            let levels = loop {
                if let Some(l) = pack.levels_for(&c.data, &s, esf::Era::Frontiers) {
                    break l;
                }
                assert!(std::time::Instant::now() < until, "never read");
                std::thread::sleep(std::time::Duration::from_millis(5));
            };
            assert_eq!((levels[0].width, &levels[0].rgba[..4]), (128, &[9u8, 9, 9, 9][..]), "the control: the pack's");
            let d = pack.dumper.as_ref().unwrap();
            while d.pending.load(Ordering::Relaxed) > 0 && std::time::Instant::now() < until {
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            let names = t.names();
            assert_eq!(std::fs::read_dir(&dumps).unwrap().count(), names.len(), "every name, once");
            for (n, level) in names {
                let img = read_png(&std::fs::read(dumps.join(n.file_name(0))).unwrap()).unwrap();
                assert_eq!((img.width, img.height), (t.levels[level].width, t.levels[level].height), "{}: its own size", n.file_name(0));
                assert_eq!(img.rgba, t.rgba(level), "{}: its own texels", n.file_name(0));
                assert_ne!(img.rgba[..4], [9, 9, 9, 9]);
            }
            let _ = std::fs::remove_dir_all(&dir);
            let _ = std::fs::remove_dir_all(&dumps);
        }
    }
}
