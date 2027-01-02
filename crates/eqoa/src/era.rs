//! The 2002 disc's art (the client's own: F9, and the Extended page's Art):
//! the game drawn as EverQuest Online Adventures was before Frontiers, out of
//! the player's own disc of it, EverQuest Online Adventures (USA), SLUS-20470
//! (November 2002), beside the Frontiers disc the game runs off and plays by.
//!
//! The two discs name their art alike (a DictID is the hash of the art's
//! name), so a 2002 file stands in for its Frontiers namesake in the library
//! (`esf::Library::stand_in`) and the library answers lookups as the 2002 disc
//! would while its view is 2002's: every race's body, face, hair, armour,
//! helm and robe, and every creature the 2002 disc has, is its 2002 art; what
//! only Frontiers has (its new creatures, worlds and icons) is Frontiers'.
//! Tunaria itself comes off the 2002 disc (the walk's world swapped in place,
//! `viewer`), its ground the same and its lighting, props and textures 2002's,
//! with no radial flora or effect volumes (Frontiers added both). Measured,
//! file by file: the maintainer's notes.
//!
//! Only the art changes: the game is Frontiers' (its code, words, menus and
//! rules), the server's patch is read as it is, and the 2002 disc is read for
//! its containers and loading pictures alone.
//!
//! The disc: natively `$EQOA_2002_ISO`, else the one the player picked
//! (`settings::disc_2002`, asked for by F9 with none); in a page the file the
//! player hands its second input (`set_page_disc`). The European discs (2003)
//! already carry nearly all of Frontiers' art and the 2002 betas lay their
//! files out apart, so only the USA disc is taken.

use esf::{Container, Era, Library};
use std::cell::RefCell;
use std::rc::Rc;

/// The program the USA disc of 2002 starts (SYSTEM.CNF's BOOT2).
pub const USA_2002: &str = "SLUS_204.70";

/// A file only the USA disc has of the two discs that start `USA_2002` (the
/// 2002-09-18 beta starts it too, its files in DATA alone).
const USA_2002_MARK: &str = "DATA2/CHARCUST.CSF";

/// The worlds the 2002 disc has: Tunaria alone (Frontiers added the others).
const WORLDS_2002: &[&str] = &["TUNARIA.ESF"];

/// The art in effect: the 2002 disc's when the player last chose it
/// (`settings::art`) and a 2002 disc is at hand, else Frontiers'. A choice
/// kept from a visit before with no disc picked yet (a page's) draws
/// Frontiers', and F9 asks for the disc rather than turning to an art that
/// was not drawn.
pub fn current() -> Era {
    // the disc is looked for (a file read and a file's look) only for the
    // 2002 art: Frontiers' is drawn either way, and this is asked every frame
    let art = crate::settings::art();
    in_effect(art, art == Era::Y2002 && at_hand())
}

/// The disc the items' art is off (Item Art, `settings::ClientOptions::item_art`):
/// None as everything else's (Match World; Frontiers' while all is Frontiers';
/// the 2002 disc's with none at hand).
pub fn items() -> Option<Era> {
    match crate::settings::client().item_art {
        Some(Era::Y2002) if at_hand() => Some(Era::Y2002),
        Some(Era::Frontiers) if current() == Era::Y2002 => Some(Era::Frontiers),
        _ => None,
    }
}

/// Whether the 2002 disc's files are drawn from: its art, or its items alone.
pub fn reads_2002() -> bool {
    current() == Era::Y2002 || items() == Some(Era::Y2002)
}

/// The files whose every record is an item's: the icons, and the items in
/// hand (the same on both discs measured, so no copy stands in and there is
/// nothing to turn).
const ITEM_FILES: [&str; 2] = ["ITEMICON.ESF", "ITEM.ESF"];

/// The library's items drawn off the disc `want` names (`items`) from now on:
/// the armour's and robes' textures, the helms with every record they are
/// built of, and the icons (`Library::set_items`). They are gathered again
/// when the library has other files of them (a 2002 copy come in, a server's
/// file). Whether anything changed: what is drawn of them is to be made again.
/// The body under a garment stays the art's own.
pub fn dress(lib: &mut Library, want: Option<Era>) -> bool {
    let Some(era) = want else {
        let had = lib.items().is_some();
        if had {
            lib.set_items(None, Default::default(), Vec::new());
            crate::slotless::forget();
        }
        return had;
    };
    const ERAS: [Era; 2] = [Era::Frontiers, Era::Y2002];
    let files: Vec<usize> = (0..lib.files.len()).filter(|&f| lib.stands_for(f).is_none() && ITEM_FILES.iter().any(|n| n.eq_ignore_ascii_case(&lib.files[f].0))).collect();
    let mut of: Vec<Option<esf::Ref>> = Vec::new();
    for id in vi::cust::garments().chain(vi::cust::helms()) {
        of.extend(ERAS.map(|e| lib.lookup_in(e, id as i32)));
    }
    for &f in &files {
        of.extend([Some(f), lib.stand_in_of(f)].map(|f| f.map(|file| esf::Ref { file, node: lib.file(file).nodes.len() })));
    }
    if lib.items() == Some(era) && lib.items_from() == of {
        return false;
    }
    let mut ids: std::collections::HashSet<i32> = vi::cust::garments().map(|t| t as i32).collect();
    // the last gathering's ids aside, each helm is built whole in each view
    lib.set_items(None, Default::default(), Vec::new());
    for id in vi::cust::helms().map(|h| h as i32) {
        for e in ERAS {
            let (model, asked) = lib.record(|| lib.with_view(e, || lib.lookup(id).and_then(|r| lib.build_model(r))));
            ids.extend(asked.iter().filter_map(|a| match *a {
                esf::Asked::Lookup(_, id, Some(_)) => Some(id),
                _ => None,
            }));
            ids.extend(model.iter().flat_map(|m| &m.batches).flat_map(|b| &b.layers).map(|l| l.texture));
        }
    }
    for f in files {
        if let Some(s) = lib.stand_in_of(f) {
            ids.extend(lib.file(f).dict.keys().chain(lib.file(s).dict.keys()));
        }
    }
    lib.set_items(Some(era), ids, of);
    crate::slotless::forget();
    true
}

/// The art in effect for the choice `art`, a disc at hand or not.
fn in_effect(art: Era, have: bool) -> Era {
    match art {
        Era::Y2002 if have => Era::Y2002,
        _ => Era::Frontiers,
    }
}

/// Chooses the art and keeps the choice (`settings::set_art`).
pub fn set(era: Era) {
    if let Err(e) = crate::settings::set_art(era) {
        crate::say(&format!("art: the choice was not kept: {e}"));
    }
}

/// The other art from `era`'s: what F9 turns to.
pub fn other(era: Era) -> Era {
    match era {
        Era::Frontiers => Era::Y2002,
        Era::Y2002 => Era::Frontiers,
    }
}

/// A line for the player: which art is drawn now, and what F9 does.
pub fn line(era: Era) -> &'static str {
    match era {
        Era::Y2002 => "Art: the 2002 disc's (F9: Frontiers')",
        Era::Frontiers => "Art: Frontiers' (F9: the 2002 disc's)",
    }
}

/// Whether a disc that starts `boot`, and has `marked` (the USA disc's
/// DATA2/CHARCUST.CSF), is one the 2002 art can come off; else why not, for
/// the player.
pub fn judge(boot: Option<&str>, marked: bool) -> Result<(), String> {
    const WANT: &str = "the 2002 art is on EverQuest Online Adventures (USA), SLUS-20470";
    match boot {
        Some(USA_2002) if marked => Ok(()),
        Some(USA_2002) => Err(format!("This is a 2002 beta of EverQuest Online Adventures, its files laid out apart: {WANT}.")),
        Some(crate::discs::FRONTIERS) => Err(format!("This is the Frontiers disc the game runs off: {WANT}.")),
        Some("SLUS_280.21") => Err(format!("This is a 2002 beta of EverQuest Online Adventures, its files laid out apart: {WANT}.")),
        Some("SCES_516.48" | "SCES_517.25" | "SCED_517.28") => Err(format!("This European disc of 2003 already has nearly all of Frontiers' art: {WANT}.")),
        Some("SLUS_290.63") => Err(format!("This is the Frontiers beta: {WANT}.")),
        Some(b) => Err(format!("This disc starts {}, which is not EverQuest Online Adventures: {WANT}.", b.replace('_', "-").replace('.', ""))),
        None => Err(format!("This image has no SYSTEM.CNF, so it is not a PlayStation 2 disc: {WANT}.")),
    }
}

/// An opened image judged as the 2002 disc (`judge`).
pub fn judge_image<S: iso::Source>(d: &mut iso::Iso<S>) -> Result<(), String> {
    let boot = d.read("SYSTEM.CNF").ok().and_then(|c| crate::discs::boot_program(&c));
    judge(boot.as_deref(), d.find(USA_2002_MARK).is_some())
}

thread_local! {
    /// A page's 2002 disc is in hand (`set_page_disc`).
    static PAGE_DISC: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The last look for the disc: when, after how many picks, and whether it
    /// was there (`at_hand`).
    #[cfg(not(target_arch = "wasm32"))]
    static LOOKED: std::cell::Cell<Option<(web_time::Instant, u32, bool)>> = const { std::cell::Cell::new(None) };
    /// How a page asks the player for its 2002 disc (`set_asker`).
    static ASKER: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    /// How a page reads the 2002 disc's files (`set_reader`).
    static READER: RefCell<Option<Reader>> = const { RefCell::new(None) };
}

/// The 2002 disc image natively: `$EQOA_2002_ISO`, else the one the player
/// picked.
#[cfg(not(target_arch = "wasm32"))]
pub fn disc() -> Option<String> {
    // one that is not there any more (moved, its drive gone) is none: the
    // game plays on in Frontiers' art, and F9 asks again
    std::env::var("EQOA_2002_ISO").ok().filter(|s| !s.is_empty()).or_else(crate::settings::disc_2002).filter(|p| std::path::Path::new(p).is_file())
}

/// Whether a 2002 disc is at hand: natively one named or picked (judged when
/// it is read), in a page one the page was handed.
pub fn available() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let found = disc().is_some();
        LOOKED.set(Some((web_time::Instant::now(), crate::settings::disc_2002_picks(), found)));
        if found {
            return true;
        }
    }
    PAGE_DISC.with(|c| c.get())
}

/// How long a look for the disc stands (`at_hand`).
#[cfg(not(target_arch = "wasm32"))]
const LOOK_STANDS: std::time::Duration = std::time::Duration::from_secs(1);

/// `available` for what asks every frame (`current`, `items`): natively its
/// look, a file read and a file's look, is made once a second, and at once
/// after a disc is picked. A disc whose drive is gone is missed that much
/// later; every other ask looks afresh.
fn at_hand() -> bool {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some((_, _, found)) = LOOKED.get().filter(|&(at, picks, _)| picks == crate::settings::disc_2002_picks() && at.elapsed() < LOOK_STANDS) {
        return found || PAGE_DISC.with(|c| c.get());
    }
    available()
}

/// A page has (or no longer has) its 2002 disc.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn set_page_disc(present: bool) {
    PAGE_DISC.with(|c| c.set(present));
}

/// How a page asks the player for its 2002 disc (its second input).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn set_asker(f: Box<dyn Fn()>) {
    ASKER.with(|c| *c.borrow_mut() = Some(f));
}

/// The player asked for the 2002 art with no 2002 disc at hand: natively the
/// desktop's file dialog (the pick judged and kept, `discs::pick_2002`), in a
/// page the page's own ask. Whether a disc is at hand after.
pub fn ask() -> bool {
    if ASKER.with(|c| c.borrow().as_ref().map(|f| f()).is_some()) {
        return available();
    }
    // the game waits on the dialog: no freeze (`freeze`)
    #[cfg(not(target_arch = "wasm32"))]
    let _waits = crate::freeze::resting();
    #[cfg(not(target_arch = "wasm32"))]
    match crate::discs::pick_2002() {
        Ok(path) => {
            if let Err(e) = crate::settings::set_disc_2002(&path) {
                crate::say(&format!("art: the 2002 disc's place was not kept: {e}"));
            }
            crate::say(&format!("art: the 2002 disc is {path}"));
        }
        Err(e) => crate::say(&format!("art: {e}")),
    }
    available()
}

/// Whether the 2002 disc has the world `name` (its file's last part).
pub fn has_world(name: &str) -> bool {
    let n = crate::pregame::res::name_of(name);
    WORLDS_2002.iter().any(|w| w.eq_ignore_ascii_case(n))
}

/// The disc the world `name` is read off now: the 2002 disc's while its art
/// is drawn and it has that world (Tunaria), else Frontiers'.
pub fn world_era(name: &str) -> Era {
    if current() == Era::Y2002 && available() && has_world(name) { Era::Y2002 } else { Era::Frontiers }
}

/// The image a file off the disc of `era` is read from natively: the 2002
/// disc's, or the one the game runs off.
#[cfg(not(target_arch = "wasm32"))]
pub fn image_of(era: Era) -> Option<String> {
    match era {
        Era::Y2002 => disc(),
        Era::Frontiers => Some(crate::disc_path(None)),
    }
}

/// Files off the 2002 disc, each by the name it was asked for (any path: it
/// is found by its last part, wherever that disc keeps it, and one the disc
/// lacks is left out) and its bytes; or why the disc could not be read.
pub type Files = Result<Vec<(String, Vec<u8>)>, String>;

/// A page's read of them: filled on a later frame.
pub type Slot = Rc<RefCell<Option<Files>>>;

/// A page's reader: starts reading the files `names` names (as `Files`) and
/// fills the slot it returns.
pub type Reader = Box<dyn Fn(Vec<String>) -> Slot>;

/// Makes `r` the way the 2002 disc's files are read (a page's).
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn set_reader(r: Reader) {
    READER.with(|c| *c.borrow_mut() = Some(r));
}

/// Files off the 2002 disc being read (`read`).
pub enum Reading {
    Slot(Slot),
    #[cfg(not(target_arch = "wasm32"))]
    Thread(std::sync::mpsc::Receiver<Files>),
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    Done(Option<Files>),
}

impl Reading {
    /// The files, once, when they have been read.
    pub fn poll(&mut self) -> Option<Files> {
        match self {
            Reading::Slot(s) => s.borrow_mut().take(),
            #[cfg(not(target_arch = "wasm32"))]
            Reading::Thread(rx) => match rx.try_recv() {
                Ok(a) => Some(a),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("the reading thread stopped".into())),
            },
            Reading::Done(a) => a.take(),
        }
    }
}

/// Starts reading the files `names` names off the 2002 disc (as `Files`):
/// natively on a thread, in a page through its reader.
pub fn read(names: Vec<String>) -> Reading {
    if let Some(s) = READER.with(|c| c.borrow().as_ref().map(|f| f(names.clone()))) {
        return Reading::Slot(s);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_files_now(&names));
        });
        Reading::Thread(rx)
    }
    #[cfg(target_arch = "wasm32")]
    Reading::Done(Some(Err("no reader for the 2002 disc".into())))
}

/// The files `names` names read off the 2002 disc now (natively), the disc
/// judged first.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_files_now(names: &[String]) -> Files {
    let path = disc().ok_or("no 2002 disc image (F9 asks for it)")?;
    let mut d = iso::Iso::open(&path).map_err(|e| format!("{path}: {e}"))?;
    judge_image(&mut d)?;
    let mut out = Vec::new();
    for name in names {
        let bare = crate::pregame::res::name_of(name);
        if d.find(bare).is_none() {
            continue;
        }
        out.push((name.clone(), d.read(bare).map_err(|e| format!("{bare}: {e}"))?));
    }
    Ok(out)
}

/// The 2002 disc's containers, each the library's name it stands in for and
/// the container; or why the disc could not be read.
pub type Art = Result<Vec<(String, Container)>, String>;

/// Files opened as containers.
fn open_all(files: Vec<(String, Vec<u8>)>) -> Art {
    files.into_iter().map(|(n, b)| Container::open(b).map(|c| (n.clone(), c)).map_err(|e| format!("{}: {e}", crate::pregame::res::name_of(&n)))).collect()
}

/// The 2002 disc's containers being read (`load`).
pub enum Loading {
    /// a page's: opened as they come, on the game's thread
    Files(Reading),
    /// natively: read and opened on a thread
    #[cfg(not(target_arch = "wasm32"))]
    Thread(std::sync::mpsc::Receiver<Art>),
}

impl Loading {
    /// The containers, once, when they have been read.
    pub fn poll(&mut self) -> Option<Art> {
        match self {
            Loading::Files(r) => r.poll().map(|f| f.and_then(open_all)),
            #[cfg(not(target_arch = "wasm32"))]
            Loading::Thread(rx) => match rx.try_recv() {
                Ok(a) => Some(a),
                Err(std::sync::mpsc::TryRecvError::Empty) => None,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("the reading thread stopped".into())),
            },
        }
    }
}

/// Starts reading the 2002 disc's copies of the files `names` names (the
/// library's names, `names_of`), as containers: natively read and opened on
/// a thread, in a page read through its reader and opened as they come.
pub fn load(names: Vec<String>) -> Loading {
    if READER.with(|c| c.borrow().is_some()) {
        return Loading::Files(read(names));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(read_now(&names));
        });
        Loading::Thread(rx)
    }
    #[cfg(target_arch = "wasm32")]
    Loading::Files(Reading::Done(Some(Err("no reader for the 2002 disc".into()))))
}

/// The 2002 disc's copies of `names` read and opened now (natively: a world's
/// loader thread reads them with the world's files). A name the disc does not
/// have is left out.
#[cfg(not(target_arch = "wasm32"))]
pub fn read_now(names: &[String]) -> Art {
    read_files_now(names).and_then(open_all)
}

/// The files of `lib` the 2002 disc may have a copy of: every container but
/// a world (Tunaria comes over whole, `viewer`) and its zones, and none that
/// already has one.
pub fn names_of(lib: &Library) -> Vec<String> {
    (0..lib.files.len())
        .filter(|&f| lib.stands_for(f).is_none() && lib.stand_in_of(f).is_none() && lib.era_of(f) == Era::Frontiers)
        .filter(|&f| !lib.files[f].0.contains('#') && lib.file(f).zones().is_empty() && !has_world(&lib.files[f].0))
        .map(|f| lib.files[f].0.clone())
        .collect()
}

/// Art the 2002 view keeps Frontiers': the HUD atlas's sheet (UI.CSF's
/// "sheet1"), whose rects SUPPORT's table names. The 2002 sheet is the same
/// art palette-quantised again (88% of its texels within 8 levels), laid out
/// otherwise where Frontiers added art (the Alchemist's flask, the keyboard's
/// help, the DNAS mark): Frontiers' table over it would cut the wrong art.
pub fn kept() -> Vec<i32> {
    vec![vi::ui::icon_id("sheet1") as i32]
}

/// Each of the 2002 disc's containers in place, standing in for the file of
/// its name: one whose bytes are its namesake's is left out (ITEM.ESF, the
/// arena, the fonts' Arial: the same on both discs), and the art `kept`
/// names stays Frontiers'. How many stand in.
pub fn install(lib: &mut Library, art: Vec<(String, Container)>) -> usize {
    lib.keep_frontiers(&kept());
    let mut n = 0;
    for (name, c) in art {
        let Some(f) = (0..lib.files.len()).find(|&f| lib.stands_for(f).is_none() && lib.files[f].0 == name) else { continue };
        if lib.file(f).data == c.data {
            continue;
        }
        lib.stand_in(f, c);
        n += 1;
    }
    n
}

// ---- a page's 2002 disc (`web`): judged by its listing, and F9's ask ------------

/// `judge` over a disc's listing: its program, and whether `find` finds the
/// USA disc's mark. A page judges the file it is handed this way, as
/// `judge_image` judges an image natively.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn judge_listing(boot: Option<&str>, find: impl Fn(&str) -> bool) -> Result<(), String> {
    judge(boot, find(USA_2002_MARK))
}

/// The line a page shows for the 2002 disc it took.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub const TAKEN_LINE: &str = "EverQuest Online Adventures (USA), SLUS-20470: its 2002 art is on F9.";

thread_local! {
    /// F9 asked a page for its 2002 disc (`note_asked`): the swap it was
    /// pressed for goes on once one is in hand (`take_asked`).
    static ASKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// A page asked the player for the 2002 disc, for F9.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub fn note_asked() {
    ASKED.with(|c| c.set(true));
}

/// Whether F9 asked for the 2002 disc and one is in hand now: true once, for
/// the window to press F9 again (the press that asked goes on).
pub fn take_asked() -> bool {
    take_asked_if(available)
}

/// `take_asked`, with whether a disc is in hand: looked for (a file read)
/// only once F9 has asked, as this is asked every frame.
fn take_asked_if(have: impl FnOnce() -> bool) -> bool {
    ASKED.with(|c| {
        let go = c.get() && have();
        if go {
            c.set(false);
        }
        go
    })
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod look_tests {
    use super::*;

    /// The disc looked for once while the look stands, and again once another
    /// is picked, anything else asks, or the look is old. The control: the
    /// kept look does answer while a disc that went is not looked for.
    #[test]
    fn a_look_for_the_disc_stands_until_it_may_differ() {
        if std::env::var_os("EQOA_2002_ISO").is_some() {
            eprintln!("SKIP: EQOA_2002_ISO names a disc");
            return;
        }
        let f = std::env::temp_dir().join(format!("eqoa-era-look-{}.iso", std::process::id()));
        std::fs::write(&f, b"x").unwrap();
        crate::settings::set_disc_2002("/nowhere/a.iso").unwrap();
        assert!(!at_hand());
        crate::settings::set_disc_2002(f.to_str().unwrap()).unwrap();
        assert!(at_hand(), "picked: looked for at once");
        std::fs::remove_file(&f).unwrap();
        assert!(at_hand(), "the control: the look still stands");
        let (at, picks, found) = LOOKED.get().unwrap();
        LOOKED.set(at.checked_sub(LOOK_STANDS).map(|at| (at, picks, found)));
        assert!(!at_hand(), "an old look is made again");
        std::fs::write(&f, b"x").unwrap();
        assert!(!at_hand() && available() && at_hand(), "another's fresh look is kept too");
        std::fs::remove_file(&f).unwrap();
    }
}

#[cfg(test)]
mod page_tests {
    use super::*;

    /// A page's file is judged by its listing as an image is: the USA disc
    /// by its program and its DATA2; the same program without them is the
    /// beta, Frontiers is refused.
    #[test]
    fn a_listing_is_judged_as_an_image_is() {
        assert_eq!(judge_listing(Some(USA_2002), |p| p.eq_ignore_ascii_case("DATA2/CHARCUST.CSF")), Ok(()));
        // the control: nothing found under DATA2
        assert!(judge_listing(Some(USA_2002), |_| false).unwrap_err().contains("beta"));
        assert!(judge_listing(Some(crate::discs::FRONTIERS), |_| true).unwrap_err().contains("Frontiers disc"));
    }

    /// The 2002 art is in effect only with a disc at hand; Frontiers' is
    /// whatever is at hand.
    #[test]
    fn the_2002_art_needs_its_disc() {
        assert_eq!(in_effect(Era::Y2002, true), Era::Y2002);
        assert_eq!(in_effect(Era::Y2002, false), Era::Frontiers, "the control: chosen, no disc");
        assert_eq!(in_effect(Era::Frontiers, true), Era::Frontiers);
    }

    /// F9's ask goes on once, and only once a disc is in hand.
    #[test]
    fn an_ask_goes_on_once_the_disc_comes() {
        assert!(!take_asked_if(|| panic!("looked for with nothing asked")), "nothing asked: nothing goes on");
        note_asked();
        assert!(!take_asked_if(|| false), "asked, no disc yet: it waits");
        assert!(take_asked_if(|| true), "the disc came: it goes on");
        assert!(!take_asked_if(|| true), "once");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The USA disc is taken; every other EverQuest Online Adventures disc
    /// is refused with why, and so is anything else.
    #[test]
    fn only_the_usa_disc_of_2002() {
        assert_eq!(judge(Some("SLUS_204.70"), true), Ok(()));
        // the control: the same program without the USA disc's DATA2 is the beta
        assert!(judge(Some("SLUS_204.70"), false).unwrap_err().contains("beta"));
        assert!(judge(Some("SLUS_207.44"), true).unwrap_err().contains("Frontiers disc"));
        assert!(judge(Some("SCES_516.48"), true).unwrap_err().contains("European"));
        assert!(judge(Some("SLUS_290.63"), true).unwrap_err().contains("Frontiers beta"));
        assert!(judge(Some("SCUS_971.34"), true).unwrap_err().contains("SCUS-97134"));
        assert!(judge(None, true).unwrap_err().contains("no SYSTEM.CNF"));
        for b in [Some("SLUS_207.44"), Some("SCED_517.28"), None] {
            assert!(judge(b, true).unwrap_err().contains("SLUS-20470"), "{b:?}: says which disc");
        }
    }

    /// The world's files the 2002 disc may stand in for: containers, not the
    /// world and its zones, not one already stood in for.
    #[test]
    fn names_of_a_world_library() {
        let mut lib = Library::new();
        let empty = || {
            let mut d = b"FJBO".to_vec();
            d.resize(24, 0);
            d[16..24].copy_from_slice(&24i64.to_le_bytes());
            Container::parse(d).unwrap()
        };
        lib.add("TUNARIA.ESF", empty());
        lib.add("CHARCUST.CSF", empty());
        lib.add("DATA2/SKY.CSF", empty());
        lib.add("CHAR.ESF", empty());
        assert_eq!(names_of(&lib), ["CHARCUST.CSF", "DATA2/SKY.CSF", "CHAR.ESF"]);
        lib.stand_in(3, empty());
        assert_eq!(names_of(&lib), ["CHARCUST.CSF", "DATA2/SKY.CSF"], "CHAR.ESF has its stand-in");
        assert!(has_world("TUNARIA.ESF") && has_world("tunaria.esf") && !has_world("ODUS.ESF"));
    }

    /// Item Art (`dress`) on the disc's own files, each stood in for by a copy
    /// with other pixels in every surface (what a 2002 file is to its
    /// namesake; no 2002 disc needed): the items alone turn, whichever art
    /// the rest is in, and come back. Every armour and robe texture, every
    /// texture of every helm and every icon; never a face or a body's skin.
    /// Needs the Frontiers disc (`$EQOA_ISO`).
    #[test]
    fn the_items_turn_alone() {
        let Some(mut disc) = std::env::var("EQOA_ISO").ok().and_then(|p| iso::Iso::open(&p).ok()) else {
            eprintln!("SKIP: no disc (set EQOA_ISO)");
            return;
        };
        let mut lib = Library::new();
        let mut copies = Vec::new();
        for f in ["CHARCUST.CSF", "CHARFACE.CSF", "CHAR.ESF", "ITEMICON.ESF"] {
            let c = Container::open(disc.read(f).unwrap()).unwrap();
            let mut other = c.data.to_vec();
            for n in c.nodes.iter().enumerate().filter(|(_, n)| n.ty == esf::types::SURFACE).map(|(i, _)| i) {
                let body = c.body(n);
                let at = body.as_ptr() as usize - c.data.as_ptr() as usize + body.len();
                other[at - 8..at].iter_mut().for_each(|b| *b ^= 0x55);
            }
            lib.add(f, c);
            copies.push((f.to_string(), Container::open(other).unwrap()));
        }
        assert_eq!(install(&mut lib, copies), 4);
        let off = |lib: &Library, id: i32| lib.surface(id).map(|_| lib.era_of(lib.lookup(id).unwrap().file));
        let garments: Vec<i32> = vi::cust::garments().map(|g| g as i32).filter(|&g| lib.surface(g).is_some()).collect();
        assert_eq!(garments.len(), 48, "eight sets of five and four robes of two (set 9 is the server's)");
        let icons: Vec<i32> = lib.file(3).surfaces.iter().map(|s| s.dict_id).collect();
        assert!(icons.len() > 100, "{}", icons.len());
        let face = lib.file(1).surfaces.iter().map(|s| s.dict_id).find(|&f| vi::cust::is_face(f as u32)).expect("a face");
        let helms = |lib: &Library| -> Vec<Option<Era>> {
            vi::cust::helms()
                .flat_map(|h| lib.build_model(lib.lookup(h as i32).unwrap()).unwrap().batches.into_iter().flat_map(|b| b.layers).map(|l| off(lib, l.texture)).collect::<Vec<_>>())
                .collect()
        };
        for art in [Era::Frontiers, Era::Y2002] {
            lib.set_view(art);
            for want in [None, Some(Era::Frontiers), Some(Era::Y2002), None] {
                let was = lib.items_drawn();
                let changed = dress(&mut lib, want);
                assert_eq!(changed, lib.items_drawn() != was);
                assert!(!dress(&mut lib, want), "nothing done twice");
                let items = Some(want.unwrap_or(art));
                assert!(garments.iter().chain(&icons).all(|&g| off(&lib, g) == items), "{art:?} {want:?}");
                let h = helms(&lib);
                assert!(h.len() >= 8 && h.iter().all(|&e| e == items), "{art:?} {want:?}: {h:?}");
                // the control: a face, and every body, stay the art's
                assert_eq!(off(&lib, face), Some(art), "{want:?}");
                let turned = lib.file(2).surfaces.iter().filter(|s| off(&lib, s.dict_id) != Some(art)).count();
                assert!(turned < lib.file(2).surfaces.len() / 4, "{turned} of CHAR.ESF's {} surfaces turned", lib.file(2).surfaces.len());
                // the icons' layer takes each from the disc it answers with
                assert!(icons.iter().all(|&i| crate::ui::takes_surface(&lib, lib.stand_in_of(3).unwrap(), i) == (items == Some(Era::Y2002))));
            }
        }
    }

    /// A 2002 file the same as its namesake is not stood in; one that is
    /// other art is.
    #[test]
    fn install_skips_the_unchanged() {
        let record = |id: u32, fill: u8| {
            let mut d = b"FJBO".to_vec();
            d.resize(24, 0);
            d[16..24].copy_from_slice(&24i64.to_le_bytes());
            let mut body = id.to_le_bytes().to_vec();
            body.extend([fill; 16]);
            d.extend_from_slice(&0x1000u16.to_le_bytes());
            d.extend_from_slice(&0i16.to_le_bytes());
            d.extend_from_slice(&(body.len() as i32).to_le_bytes());
            d.extend_from_slice(&0u32.to_le_bytes());
            d.extend_from_slice(&body);
            Container::parse(d).unwrap()
        };
        let mut lib = Library::new();
        lib.add("ITEM.ESF", record(1, 1));
        lib.add("CHAR.ESF", record(2, 2));
        let n = install(&mut lib, vec![("ITEM.ESF".into(), record(1, 1)), ("CHAR.ESF".into(), record(2, 9)), ("NONE.ESF".into(), record(3, 3))]);
        assert_eq!(n, 1);
        assert_eq!((lib.stand_in_of(0), lib.stand_in_of(1)), (None, Some(2)));
    }
}
