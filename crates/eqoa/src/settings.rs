//! What the client keeps between runs. The game keeps `VIGameOptions` in
//! `game.opt` on the memory card (SUPPORT's `vigameoptions.cpp`): loaded
//! before the login (`VIWndInitFromMC`, which sets the two sound classes'
//! volumes from it), written by the Options window's Save Changes
//! (`VIWndOptions::SaveOptions`) and at the server select
//! (`VIWndServerSelect::Connect`, for the home shard, which the client does
//! not keep: it has no server select). The client does the same with the
//! options it shows, and keeps its own beside them in `client.opt`: the
//! Options window's Extended page (Level of Detail, Brightness, Frame Rate,
//! Camera Distance, first and third person turn speeds, and each window's Controller Focus by its place among the
//! client's windows open, `multibox`), which the game does not have; and in `keys.opt` the
//! Controls page's keys and buttons (`binds`), per device as the card keeps
//! every option, not per character. `server.opt` holds the title's Network
//! Setup's server, and natively `disc.opt` the disc image the player picked
//! (`discs`).
//!
//! Each window of several keeps its own options by its place (`multibox`; F3
//! 20261023, the user's choice): window 1 in `game.opt` and `client.opt` as the
//! client always kept them, window n in `game-<n>.opt` and `client-<n>.opt`
//! (`own_file`), so one window may play with sound and another without. A
//! window that has kept none of its own yet starts from window 1's: its
//! options and home shard, not its saved account (two windows cannot play one
//! account at once). `client.opt` also holds what the windows share: every
//! window's Controller Focus and Capture Controller, which a later window's
//! save writes into it, window 1's own lines left as they are. The keys and
//! buttons are the computer's (one keyboard), and a save writes them only when
//! this window's Controls page changed them, so it never puts back what an
//! older window still holds over another window's.
//!
//! Where: natively `$EQOA_CONFIG`, else `eqoa-rs` in the platform's config
//! directory (`$XDG_CONFIG_HOME` or `~/.config`, `~/Library/Application
//! Support` on a Mac, `%APPDATA%` on Windows), for the game (`eqoa`, `eqoa
//! boot`, `eqoa play`: `keep_in_user_dir`); the other commands (`shot`, `playshot`) keep and read
//! nothing unless `$EQOA_CONFIG` names a directory, so a player's settings
//! never change a test's picture. In a page, the origin's localStorage
//! (`eqoa.game.opt`, `eqoa.client.opt` and `eqoa.keys.opt`, as hex; a later
//! window's `eqoa.game-<n>.opt` and `eqoa.client-<n>.opt`), where every access may
//! fail (a private window, storage turned off): the page then runs on the
//! defaults and keeps nothing.
//!
//! `game.opt` is the game's 1,024 bytes, little-endian as the EE stores them,
//! with the home shard (+0x98) always zero: the client never stores it. The
//! login (+0x10 the username, +0x50 the password, +0x90 Save Account) is
//! STATION's: kept when its Save Account is ticked, as the card kept it, the
//! password in plain text (`save_login`); empty otherwise.
//!
//! The frame cap the Extended page's Frame Rate sets is kept here too
//! (`frame_due`, `frame_wait`): a page's animation frames and the native
//! window's redraws both go through it.
//!
//! Settings Transfer (`transfer`, `acctsettings`; jibrish, 2026-12-07) takes
//! these settings to another device or account: a set of them, kept on a
//! server that offers it or copied as a code, never the login, the home shard
//! or the device's own graphics, and put in place where each is kept here.

use crate::options::GameOptions;
use crate::playstyle::Style;
use std::cell::Cell;
use vi::fpu::{Ee, F};

/// `sizeof(VIGameOptions)`, all of which `Load` wants.
pub const CARD_SIZE: usize = 1024;
/// `VIGameOptions::m_magic` (+0x3FC), which `Load` checks.
const MAGIC: u32 = 0x0123_4567;
/// Window 1's game.opt, and the one a later window starts from.
const GAME_FILE: &str = "game.opt";
/// Window 1's client.opt, which also holds what the windows share.
const CLIENT_FILE: &str = "client.opt";
const KEYS_FILE: &str = "keys.opt";

/// This window's place among the client's windows open (`multibox`), from 0.
fn place() -> usize {
    crate::multibox::place()
}

/// The file a window keeps its own `base` options in: window 1's
/// `<base>.opt`, as the client always kept them; window n's `<base>-<n>.opt`.
fn own_file(base: &str, place: usize) -> String {
    if place == 0 { format!("{base}.opt") } else { format!("{base}-{}.opt", place + 1) }
}

/// game.opt as this window keeps it, the whole record, when the game would
/// load it (`from_card`): its own file; a later window that has kept none yet
/// reads window 1's, its saved account left out (`0x10..0x91`: two windows
/// cannot play one account at once).
fn game_card() -> Option<Vec<u8>> {
    let me = place();
    let loads = |b: Vec<u8>| GameOptions::from_card(&b).is_some().then_some(b);
    match store::read(&own_file("game", me)) {
        Some(b) => loads(b),
        None if me > 0 => {
            let mut b = store::read(GAME_FILE).and_then(loads)?;
            b[0x10..0x91].fill(0);
            Some(b)
        }
        None => None,
    }
}

/// Writes this window's game.opt.
fn write_game(card: &[u8]) -> Result<(), String> {
    store::write(&own_file("game", place()), card)
}

impl GameOptions {
    /// `VIGameOptions` as `Save` writes it: `m_flags` 0, the settings, the
    /// magic at +0x3FC; the login, `m_x90`, `m_region` (the disc's, set by
    /// `Load`), the home shard and the padding zero.
    pub fn to_card(self) -> [u8; CARD_SIZE] {
        let mut b = [0u8; CARD_SIZE];
        b[0x04] = self.battle;
        b[0x05] = self.stereo;
        b[0x06] = self.follow;
        b[0x07] = self.inverted;
        b[0x08..0x0C].copy_from_slice(&self.fx_volume.0.to_le_bytes());
        b[0x0C..0x10].copy_from_slice(&self.music_volume.0.to_le_bytes());
        b[0x91] = self.compact;
        b[0x92] = self.no_damage;
        b[0x93] = self.no_faction;
        b[0x94] = self.no_loot;
        b[0x95] = self.auto_attack;
        b[0x97] = self.vibration;
        b[0x3FC..].copy_from_slice(&MAGIC.to_le_bytes());
        b
    }

    /// `VIGameOptions::Load`'s test of what the card held: shorter than the
    /// record, `m_flags` set or the magic wrong is `None` (the defaults).
    /// The login is never read. A volume outside 0..1 (the game's own are
    /// never) reads as 1: the client's guard against a damaged file, which
    /// the game does not need.
    pub fn from_card(b: &[u8]) -> Option<GameOptions> {
        if b.len() < CARD_SIZE {
            return None;
        }
        let word = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
        if word(0) != 0 || word(0x3FC) != MAGIC {
            return None;
        }
        let volume = |o: usize| {
            let v = f32::from_bits(word(o));
            F::<Ee>::new(if (0.0..=1.0).contains(&v) { v } else { 1.0 })
        };
        Some(GameOptions {
            battle: b[0x04],
            stereo: b[0x05],
            follow: b[0x06],
            inverted: b[0x07],
            fx_volume: volume(0x08),
            music_volume: volume(0x0C),
            compact: b[0x91],
            no_damage: b[0x92],
            no_faction: b[0x93],
            no_loot: b[0x94],
            auto_attack: b[0x95],
            vibration: b[0x97],
        })
    }
}

/// The options as `VIWndInitFromMC` loads them before the world: the
/// card's, else `SetDefaults`' with the client's own Soft Keyboard default
/// (Compact: a keyboard is at hand), which `EQOA_SOFT_KEYBOARD` turns off
/// whatever was kept (a test's).
pub fn game_options() -> GameOptions {
    let mut o = settings_read("game").or_else(game_card).and_then(|b| GameOptions::from_card(&b)).unwrap_or(GameOptions { compact: 1, ..Default::default() });
    if std::env::var_os("EQOA_SOFT_KEYBOARD").is_some() {
        o.compact = 0;
    }
    o
}

/// Save Changes (`SaveOptions`: `VIGetGameOptions()->Save()`), with the
/// client's own settings beside the game's: this window's (`own_file`), and
/// the keys and buttons when its Controls page changed them. Whether all were
/// kept; a failure is said and play goes on (the game's `m_saveFailed`).
pub fn save(o: &GameOptions) -> bool {
    let game = keep_game(o);
    let client = save_client();
    let keys = save_binds();
    for (what, r) in [("the options", &game), ("the client's options", &client), ("the keys and buttons", &keys)] {
        if let Err(e) = r {
            crate::say(&format!("{what} were not kept: {e}"));
        }
    }
    game.is_ok() && client.is_ok() && keys.is_ok()
}

/// Save Changes' half for game.opt (`save`; and a set loaded,
/// `transfer::load`): this window's, the login and the home shard the server
/// list keeps there staying (`set_home_shard`), and the account's.
fn keep_game(o: &GameOptions) -> Result<(), String> {
    let mut card = with_login(o.to_card());
    if let Some(b) = game_card() {
        card[HOME_SHARD..HOME_SHARD + HOME_SHARD_LEN].copy_from_slice(&b[HOME_SHARD..HOME_SHARD + HOME_SHARD_LEN]);
    }
    write_game(&card).and(settings_write("game", &o.to_card()))
}

/// The Fx and Music Volume kept the moment the Options window changes them
/// (the client's own; the game keeps them only with Save Changes): into this
/// window's game.opt and the account's, every other setting there as it was
/// kept (an unsaved change to another row stays unsaved), the defaults'
/// where nothing was kept. Whether both were kept; a failure is said.
pub fn keep_volumes(fx: F<Ee>, music: F<Ee>) -> bool {
    let set = |b: &mut [u8]| {
        b[0x08..0x0C].copy_from_slice(&fx.0.to_le_bytes());
        b[0x0C..0x10].copy_from_slice(&music.0.to_le_bytes());
    };
    let defaults = || GameOptions { compact: 1, ..Default::default() }.to_card();
    let mut card = game_card().unwrap_or_else(|| with_login(defaults()).to_vec());
    set(&mut card);
    let game = write_game(&card);
    let mut acct = settings_read("game").and_then(|b| GameOptions::from_card(&b)).or_else(|| GameOptions::from_card(&card)).map_or_else(defaults, |o| o.to_card());
    set(&mut acct);
    let account = settings_write("game", &acct);
    for r in [&game, &account] {
        if let Err(e) = r {
            crate::say(&format!("the volumes were not kept: {e}"));
        }
    }
    game.is_ok() && account.is_ok()
}

/// The login STATION's Save Account kept (`VIGameOptions::m_username`,
/// `m_password`, `m_x90`), from the card's whole record (`Load`): empty and
/// off when there is none.
pub fn saved_login() -> (String, String, bool) {
    let Some(b) = game_card() else {
        return (String::new(), String::new(), false);
    };
    let text = |r: std::ops::Range<usize>| b[r].iter().take_while(|&&c| c != 0).map(|&c| c as char).collect();
    (text(0x10..0x50), text(0x50..0x90), b[0x90] != 0)
}

/// `card` with the login kept on the card put back (`to_card` writes none).
fn with_login(mut card: [u8; CARD_SIZE]) -> [u8; CARD_SIZE] {
    if let Some(b) = game_card() {
        card[0x10..0x91].copy_from_slice(&b[0x10..0x91]);
    }
    card
}

/// STATION's `SaveAccount` and the `Save()` three frames on: the login
/// (`SetUsername`, `SetPassword`, 63 characters and the terminator each) and
/// the flag into the options, the rest of the record as it was (the
/// defaults' when there was none). Whether it was kept.
pub fn save_login(user: &str, password: &str, on: bool) -> bool {
    let mut card = game_card().and_then(|b| <[u8; CARD_SIZE]>::try_from(&b[..CARD_SIZE]).ok()).unwrap_or_else(|| game_options().to_card());
    for (at, s) in [(0x10, user), (0x50, password)] {
        card[at..at + 0x40].fill(0);
        for (k, c) in s.chars().take(0x3F).enumerate() {
            card[at + k] = if (c as u32) < 256 { c as u8 } else { b'?' };
        }
    }
    card[0x90] = on as u8;
    match write_game(&card) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the saved account was not kept: {e}"));
            false
        }
    }
}

// ---- the map's waypoints (`map::Map::click`) ------------------------------------------

/// The map's waypoints as this window keeps them (`waypoints.opt`, window n's
/// `waypoints-<n>.opt`): a line a world, `<world> <x> <z>`, its `gWorldInfo`
/// index and the point on its ground. The client's own (the game has no
/// map), kept the moment one is set or cleared and never sent anywhere; a
/// line that does not read is left out.
pub fn waypoints() -> Vec<(i32, [f32; 2])> {
    let Some(b) = store::read(&own_file("waypoints", place())) else { return Vec::new() };
    String::from_utf8_lossy(&b)
        .lines()
        .filter_map(|l| {
            let mut it = l.split_whitespace();
            let world = it.next()?.parse().ok()?;
            let (x, z): (f32, f32) = (it.next()?.parse().ok()?, it.next()?.parse().ok()?);
            (it.next().is_none() && x.is_finite() && z.is_finite()).then_some((world, [x, z]))
        })
        .collect()
}

/// Keeps this window's waypoints (`waypoints`): whether they were kept.
pub fn save_waypoints(w: &[(i32, [f32; 2])]) -> bool {
    let text: String = w.iter().map(|(world, p)| format!("{world} {} {}\n", p[0], p[1])).collect();
    match store::write(&own_file("waypoints", place()), text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the map's waypoint was not kept: {e}"));
            false
        }
    }
}

// ---- the HUD's pieces where the player put them (`hudlayout`) ---------------------------

/// The HUD's layout as this window keeps it (`hud.opt`, window n's
/// `hud-<n>.opt`): `hudlayout::Shapes::to_text`'s lines, empty when nothing
/// was moved. The client's own, kept the moment a drag ends or Reset HUD is
/// chosen, never sent anywhere.
pub fn hud_layout() -> String {
    let file = if pc_mode() { "hud-pc" } else { "hud" };
    // the account's, else this window's own, as before the PC layout came (a
    // layout kept before the account had one of its own is not lost)
    kept_layout(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keeps this window's HUD layout (`hud_layout`): whether it was kept.
pub fn save_hud_layout(text: &str) -> bool {
    let file = if pc_mode() { "hud-pc" } else { "hud" };
    match store::write(&own_file(file, place()), text.as_bytes()).and_then(|_| settings_write(file, text.as_bytes())) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the HUD's layout was not kept: {e}"));
            false
        }
    }
}

/// The named HUD layouts (`hudlayout::save_profile`, Heirloom petition 2947:
/// "save the UI I have customized and have more than 1 ... ultrawide full
/// screen vs half screen (dualbox)"): one file an interface, shared by every
/// window and account (a profile is a screen's, not a character's).
pub fn hud_profiles() -> String {
    let file = if pc_mode() { "hud-profiles-pc.opt" } else { "hud-profiles.opt" };
    store::read(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keeps the named HUD layouts (`hud_profiles`): whether they were kept.
pub fn save_hud_profiles(text: &str) -> bool {
    let file = if pc_mode() { "hud-profiles-pc.opt" } else { "hud-profiles.opt" };
    match store::write(file, text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the HUD profiles were not kept: {e}"));
            false
        }
    }
}

/// The interface's HUD Scale % now (the PC's or the Controller's).
pub fn hud_scale_percent() -> u8 {
    let c = client();
    if c.pc_mode { c.hud_scale } else { c.controller_hud_scale }
}

/// The interface's HUD Scale % set (a HUD profile's, `hudlayout`), kept; out
/// of its range, nothing.
pub fn set_hud_scale_percent(v: u8) {
    if !(HUD_SCALE_MIN..=HUD_SCALE_MAX).contains(&v) {
        return;
    }
    // the kept options (`write_client` writes what Save Changes would)
    let c = kept_client();
    let next = if c.pc_mode { ClientOptions { hud_scale: v, ..c } } else { ClientOptions { controller_hud_scale: v, ..c } };
    if next != c {
        CLIENT.with(|k| k.set(Some((cache_key(), next))));
        if let Err(e) = write_client(next) {
            crate::say(&format!("the HUD Scale was not kept: {e}"));
        }
    }
}

fn window_file(pc: bool) -> &'static str {
    if pc { "windows-pc" } else { "windows-controller" }
}

pub(crate) fn window_layout(pc: bool) -> String {
    read_interface_file(window_file(pc)).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

pub(crate) fn save_window_layout(pc: bool, text: &str) {
    let file = window_file(pc);
    let bytes = text.as_bytes();
    if let Err(e) = store::write(&own_file(file, place()), bytes).and_then(|_| settings_write(file, bytes)) {
        crate::say(&format!("Could not save window positions: {e}"));
    }
}

// ---- the quest guide's record (`questguide`) --------------------------------------------

/// The quest guide's file: what it keeps of each character (the quests it
/// finished, its home city, the kills seen), one line a character
/// (`questguide::Kept`). One file for every window, as a character is the same
/// in any of them: read again before each write, so another window's lines
/// stay.
const QUEST_GUIDE_FILE: &str = "questguide.opt";

/// The quest guide's file as text (empty when there is none).
pub fn quest_guide() -> String {
    store::read(QUEST_GUIDE_FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keeps the quest guide's file: whether it was kept.
pub fn save_quest_guide(text: &str) -> bool {
    match store::write(QUEST_GUIDE_FILE, text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the quest guide's record was not kept: {e}"));
            false
        }
    }
}

// ---- the dyers' colour picker's recent colours (`dyepicker`) -----------------------

/// The picker's recent colours' file: hex words, newest first.
const DYE_RECENT_FILE: &str = "dyecolours.opt";

/// The recent colours as text (empty when there are none).
pub fn dye_recent() -> String {
    store::read(DYE_RECENT_FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keeps the recent colours: whether they were kept.
pub fn save_dye_recent(text: &str) -> bool {
    match store::write(DYE_RECENT_FILE, text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the picker's recent colours were not kept: {e}"));
            false
        }
    }
}

// ---- the tracked quests (`questtrack`) ----------------------------------------------

/// A file of the config directory's (`questtrack`'s), none when not kept.
pub fn store_read(name: &str) -> Option<Vec<u8>> {
    store::read(name)
}

/// Keeps a file of the config directory's (`questtrack`'s).
pub fn store_write(name: &str, b: &[u8]) -> Result<(), String> {
    store::write(name, b)
}

// ---- the auto slots (`autocast`) --------------------------------------------------

/// The auto slots' file as text (empty when there is none): a line a
/// character, one file for every window, read again before each write (as
/// the quest guide's).
pub fn auto_cast_file() -> String {
    store::read(crate::autocast::FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// A file of One-Handed Mode's in play (`onehandplay`).
pub fn one_hand_file(name: &str) -> String {
    store::read(name).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

pub fn save_one_hand_file(name: &str, text: &str) {
    if let Err(e) = store::write(name, text.as_bytes()) {
        crate::say(&format!("{name} was not kept: {e}"));
    }
}

/// Keeps the auto slots' file: whether it was kept.
pub fn save_auto_cast_file(text: &str) -> bool {
    match store::write(crate::autocast::FILE, text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the auto slots were not kept: {e}"));
            false
        }
    }
}

// ---- the account's options (petition 1621) --------------------------------------------

/// The options are the ACCOUNT's (a GM's petition 1621, "account
/// bound, not just character bound"): once a login names one
/// (`set_account`: the server and the login name, the pregame's STATION),
/// the Options window's settings (game.opt's), the Extended rows (client.opt's
/// own rows) and the HUD's layout are read from and kept in the account's
/// files, `acct_<server>+<login>.game.opt`, `.client.opt` and `.hud.opt`, so
/// every character of the account, in any window, plays with the same.
/// The window's own files are written as well (the title before a login,
/// and a build before this one, read them). What stays as it was: the keys,
/// buttons and macros (`keys.opt`, the computer's: every account's), the
/// saved login and home shard (game.opt's, the window's), each window's
/// Controller Focus and the settings every window shares (client.opt), the
/// window's place and size, the map's waypoints (the window's), and what
/// is a character's own: its quick bars (the server's), its auto slots and
/// its quest guide record (a line a character). The order the player put the
/// characters in at character select is the account's too (`charorder`,
/// `acct_<server>+<login>.charorder.opt`, a line a shard).
///
/// Since 2026-12-21 a character that has been in the world keeps its own of
/// all of these (`set_character`, `acct_<server>+<login>+<id>-<name>.*.opt`);
/// the account's are what it starts from, and stay the shared shortcuts'
/// and the characters' order.
///
/// A window remembers the account it last logged into (`account.opt`,
/// window n's `account-<n>.opt`), so the title shows and keeps that
/// account's options too. The account's first login on a client of this
/// build makes its files from the window's set most recently kept (`migrate`).
fn account_key() -> Option<String> {
    account_now().or_else(|| store::read(&own_file("account", place())).map(|b| String::from_utf8_lossy(&b).trim().to_string()).filter(|k| !k.is_empty()))
}

/// The account's key, a store name's part: the server and the login,
/// lower case, anything but letters, digits, `.`, `-` and `_` as `_`.
pub fn account_name(server: &str, user: &str) -> String {
    let clean = |t: &str| t.trim().to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') { c } else { '_' }).collect::<String>();
    format!("{}+{}", clean(server), clean(user))
}

/// The account's file `what` (`game`, `client`, `hud`).
fn account_file(key: &str, what: &str) -> String {
    format!("acct_{key}.{what}.opt")
}

pub fn item_quickbar_file(character: i64, name: &str) -> String {
    let what = format!("item-quickbar.{}", account_name(&character.to_string(), name));
    account_key().map_or_else(|| format!("{what}.opt"), |key| account_file(&key, &what))
}

/// The account's own order of its characters at character select
/// (`charorder`: a line a shard), as text; empty when none is kept or no
/// account is known.
pub fn char_order_text() -> String {
    account_read("charorder").map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
}

/// Keeps the account's character order (`charorder`): whether it was kept
/// (nothing is with no account known).
pub fn save_char_order_text(text: &str) -> bool {
    if account_key().is_none() {
        return false;
    }
    match account_write("charorder", text.as_bytes()) {
        Ok(()) => true,
        Err(e) => {
            crate::say(&format!("the character order was not kept: {e}"));
            false
        }
    }
}

/// The account's file `what`, when an account is known and it was kept.
fn account_read(what: &str) -> Option<Vec<u8>> {
    store::read(&account_file(&account_key()?, what))
}

/// Keeps the account's file `what` (nothing with no account known).
fn account_write(what: &str, b: &[u8]) -> Result<(), String> {
    match account_key() {
        Some(k) => store::write(&account_file(&k, what), b),
        None => Ok(()),
    }
}

/// What each character keeps of its own (`set_character`): the Options
/// window's settings, the Extended rows with the interface played, both
/// interfaces' HUD layouts, windows and profiles.
const CHARACTER_FILES: [&str; 8] = ["game", "client", "hud", "hud-pc", "windows-pc", "windows-controller", "interface-pc", "interface-controller"];

/// The character whose settings these are, of the account known: the one in
/// the world, else the one this window played last (`character.opt`, window
/// n's `character-<n>.opt`), so the title and character select look as that
/// one left them. `<account>+<server id>-<name>`: `+` is in no account's or
/// character's part (`account_name`), so one account's is never another's.
fn character_key() -> Option<String> {
    let account = format!("{}+", account_key()?);
    character_now().or_else(|| store::read(&own_file("character", place())).map(|b| String::from_utf8_lossy(&b).trim().to_string())).filter(|k| k.starts_with(&account))
}

/// Whose files the settings are: the character's, else the account's (one
/// that has played no character in this window), else none (the window's).
fn settings_key() -> Option<String> {
    character_key().or_else(account_key)
}

fn settings_read(what: &str) -> Option<Vec<u8>> {
    store::read(&account_file(&settings_key()?, what))
}

fn settings_write(what: &str, b: &[u8]) -> Result<(), String> {
    settings_key().map_or(Ok(()), |k| store::write(&account_file(&k, what), b))
}

/// A HUD layout as kept: a character's own or none; before a character is
/// known the account's, else this window's own (which any character played in
/// the window has written).
fn kept_layout(what: &str) -> Option<Vec<u8>> {
    settings_read(what).or_else(|| if character_key().is_some() { None } else { store::read(&own_file(what, place())) })
}

/// A character in the world: from now the settings are its own (the server
/// owner, 2026-12-21, "give each character its own settings file": two
/// windows on one account wrote one file, and the one still in the PC
/// interface put it back over the Controller the other had chosen). One with
/// none yet starts from what this window has now: the last character's
/// played here, else the account's.
pub fn set_character(id: i64, name: &str) {
    let Some(account) = account_key().filter(|_| !name.trim().is_empty()) else { return };
    let key = format!("{account}+{}-{}", id, account_name("", name).trim_start_matches('+'));
    if character_now().as_deref() == Some(key.as_str()) {
        return;
    }
    let had = ["game", "client"].iter().any(|w| store::read(&account_file(&key, w)).is_some());
    // how it is to be played, chosen as it was made (`playstyle`)
    let style = take_play_style(name).filter(|&s| s != Style::Same);
    let start: Vec<(&str, Vec<u8>)> = if had {
        Vec::new()
    } else {
        CHARACTER_FILES.into_iter().filter_map(|w| {
            let b = match w {
                "client" if style.is_some() => {
                    let c = read_client();
                    let weak = recommended() == crate::presets::Preset::Low || crate::presets::Preset::of(&c) == Some(crate::presets::Preset::Low);
                    style.map(|s| s.apply(c, crate::playstyle::phone(), weak).rows_text().into_bytes())
                }
                "hud" if style.is_some() => style.and_then(|s| s.hud(crate::playstyle::phone())).map(|h| h.as_bytes().to_vec()),
                // a setup's HUD stands where it was made to, not where the last character dragged its own
                _ if style.is_some() && w != "game" => None,
                "game" => settings_read(w).or_else(game_card).and_then(|b| GameOptions::from_card(&b)).map(|o| o.to_card().to_vec()),
                "client" => Some(read_client().rows_text().into_bytes()),
                "hud" | "hud-pc" => kept_layout(w),
                _ => read_interface_file(w),
            };
            b.map(|b| (w, b))
        }).collect()
    };
    for (w, b) in &start {
        if let Err(e) = store::write(&account_file(&key, w), b) {
            crate::say(&format!("the character's own options were not kept: {e}"));
        }
    }
    let _ = store::write(&own_file("character", place()), format!("{key}\n").as_bytes());
    set_character_now(Some(key));
    bump_generation();
    #[cfg(target_arch = "wasm32")]
    crate::web::keyboard_profile(pc_mode());
}

const PLAY_STYLE_FILE: &str = "play-style";

fn play_styles() -> Vec<(String, Style)> {
    let text = account_read(PLAY_STYLE_FILE).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
    text.lines().filter_map(|l| l.split_once('=')).filter_map(|(n, s)| Some((n.to_string(), Style::from_key(s)?))).collect()
}

fn write_play_styles(all: &[(String, Style)]) -> Result<(), String> {
    account_write(PLAY_STYLE_FILE, all.iter().map(|(n, s)| format!("{n}={}\n", s.key())).collect::<String>().as_bytes())
}

/// Keeps how the character just made is to be played, by its name until it is
/// first in the world (`set_character`; the game may be closed before then).
pub fn keep_play_style(name: &str, style: Style) {
    let name = account_name("", name);
    let mut all = play_styles();
    all.retain(|(n, _)| *n != name);
    all.push((name, style));
    if let Err(e) = write_play_styles(&all) {
        crate::say(&format!("how the new character is played was not kept: {e}"));
    }
}

/// The choice kept for `name`, taken: it is put on once.
fn take_play_style(name: &str) -> Option<Style> {
    let name = account_name("", name);
    let mut all = play_styles();
    let at = all.iter().position(|(n, _)| *n == name)?;
    let (_, style) = all.remove(at);
    if let Err(e) = write_play_styles(&all) {
        crate::say(&format!("how the new character is played was not cleared: {e}"));
    }
    Some(style)
}

/// Whether a character of this account was played here before, whose settings a
/// new one may have.
pub fn has_last_character() -> bool {
    character_key().is_some()
}

/// A login (`server`, the login name): from now the options are this
/// account's, the account's files made first if it has none (`migrate`);
/// the options read again (`client`'s cache, the game's options at the
/// world's entry, the HUD's layout).
pub fn set_account(server: &str, user: &str) {
    if user.trim().is_empty() {
        return;
    }
    let key = account_name(server, user);
    if account_now().as_deref() == Some(key.as_str()) {
        return;
    }
    let had = ["game", "client", "hud"].iter().any(|w| store::read(&account_file(&key, w)).is_some());
    set_account_now(Some(key.clone()));
    set_character_now(None);
    let _ = store::write(&own_file("account", place()), format!("{key}\n").as_bytes());
    if !had {
        migrate(&key);
    }
    bump_generation();
    #[cfg(target_arch = "wasm32")]
    crate::web::keyboard_profile(pc_mode());
}

/// The account's files made from the window's set kept most recently (the
/// newest of each window's game, client and HUD files; in a page, whose
/// storage keeps no times, this window's own): the settings, never the
/// login or the home shard.
fn migrate(key: &str) {
    let files = |p: usize| ["game", "client", "hud"].map(|w| own_file(w, p));
    let newest = (0..crate::multibox::PLACES).filter_map(|p| files(p).iter().filter_map(|f| store::modified(f)).max().map(|t| (t, p))).max().map(|(_, p)| p);
    let from = newest.unwrap_or_else(place);
    if let Some(o) = store::read(&own_file("game", from)).and_then(|b| GameOptions::from_card(&b)) {
        let _ = store::write(&account_file(key, "game"), &o.to_card());
    }
    if let Some(b) = store::read(&own_file("client", from)) {
        let _ = store::write(&account_file(key, "client"), ClientOptions::from_text(&String::from_utf8_lossy(&b)).rows_text().as_bytes());
    }
    for name in ["hud", "hud-pc", "windows-pc", "windows-controller", "interface-controller", "interface-pc"] {
        if let Some(b) = store::read(&own_file(name, from)) {
            let _ = store::write(&account_file(key, name), &b);
        }
    }
    crate::say(&format!("options: kept for the account from now on (from window {}'s)", from + 1));
}

/// The notice the Save Changes box carries (petition 1621: "warn them this
/// will now save for all characters on the account") until the player has
/// said Yes to it once (`account_notice_seen`), when an account is known.
pub const ACCOUNT_NOTICE: &str = "Options now save for this character only.";
const NOTICE_FILE: &str = "character-notice.opt";

pub fn account_notice_due() -> bool {
    character_key().is_some() && !noticed() && store::read(NOTICE_FILE).is_none()
}

/// The notice seen: kept, and not shown again this run even if keeping failed.
pub fn account_notice_seen() {
    set_noticed();
    let _ = store::write(NOTICE_FILE, b"seen\n");
}

/// The group finder's welcome (`finderwelcome`) has not been shown on this install.
const FINDER_WELCOME_FILE: &str = "group-finder-welcome.opt";

pub fn finder_welcome_due() -> bool {
    store::read(FINDER_WELCOME_FILE).is_none()
}

/// It is up: never again, on any character. False when that could not be kept.
pub fn finder_welcome_seen() -> bool {
    store::write(FINDER_WELCOME_FILE, b"seen\n").is_ok()
}

/// The new player's tutorial (`tutorial`): the characters that have one, a line each.
const TUTORIAL_FILE: &str = "tutorial.opt";

pub fn tutorial_kept() -> String {
    store::read(TUTORIAL_FILE).and_then(|b| String::from_utf8(b).ok()).unwrap_or_default()
}

pub fn keep_tutorial(s: &str) -> bool {
    store::write(TUTORIAL_FILE, s.as_bytes()).is_ok()
}

// ---- Graphics Preset by the device (`presets`) ---------------------------------------

/// A new install: window 1 with no options kept, neither its own (client.opt,
/// game.opt: a login through the server list keeps the home shard there) nor
/// an account's (a login in this run, before the adapter is made, as `eqoa
/// play` logs in, names an account that has kept none yet).
fn new_install() -> bool {
    place() == 0 && [CLIENT_FILE, GAME_FILE].iter().all(|f| store::read(f).is_none()) && ["client", "game"].iter().all(|w| settings_read(w).is_none())
}

/// The preset a new install takes: `EQOA_PRESET`'s when set (a key, `auto`
/// for the device's, `off` for none); else the device's, but in a run a
/// script drives or drawn offscreen (a test's, whose options are its own).
fn first_preset(device: crate::presets::Preset) -> Option<crate::presets::Preset> {
    #[cfg(not(target_arch = "wasm32"))]
    match std::env::var("EQOA_PRESET").ok().as_deref().map(str::trim) {
        Some("off") => return None,
        Some("auto") => return Some(device),
        Some(k) if !k.is_empty() => return crate::presets::Preset::from_key(k).or(Some(device)),
        _ if !crate::input::from_device() || std::env::var_os("EQOA_OFFSCREEN").is_some() => return None,
        _ => {}
    }
    Some(device)
}

/// The preset recommended for the device the game draws on (the Preset
/// page's note); Medium until it is known (`note_device`).
pub fn recommended() -> crate::presets::Preset {
    RECOMMENDED.with(|r| r.get()).unwrap_or(crate::presets::Preset::Medium)
}

/// The device the game draws on, once its graphics adapter is made: its
/// preset (`presets::recommend`) is the one recommended from now, and on a
/// new install (`new_install`) the one kept at once, as Save Changes keeps
/// it; an install that kept options is left as it is. The preset kept, if
/// one was.
pub fn note_device(d: &crate::presets::Device) -> Option<crate::presets::Preset> {
    let device = crate::presets::recommend(d);
    RECOMMENDED.with(|r| r.set(Some(device)));
    if !new_install() {
        return None;
    }
    let p = first_preset(device)?;
    let c = p.apply(ClientOptions::default());
    if let Err(e) = write_client(c) {
        crate::say(&format!("options: the {} preset for a new install was not kept: {e}", p.name()));
        return None;
    }
    CLIENT.with(|x| x.set(Some((cache_key(), c))));
    crate::say(&format!("options: a new install on {:?} ({:?}{}{}{}): {}", d.name, d.chip, if d.page { ", a page" } else { "" }, if d.mobile { ", mobile" } else { "" }, if d.gl { ", GL" } else { "" }, p.name()));
    Some(p)
}

/// `client`'s cache key: the window's place and the account's generation
/// (a login reads the options again, on every thread that cached them).
fn cache_key() -> usize {
    place() + crate::multibox::PLACES * generation()
}

#[cfg(not(test))]
mod account_state {
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
    static ACCOUNT: Mutex<Option<String>> = Mutex::new(None);
    static CHARACTER: Mutex<Option<String>> = Mutex::new(None);
    pub fn character_now() -> Option<String> {
        CHARACTER.lock().map(|a| a.clone()).unwrap_or(None)
    }
    pub fn set_character_now(k: Option<String>) {
        if let Ok(mut a) = CHARACTER.lock() {
            *a = k;
        }
    }
    static GENERATION: AtomicUsize = AtomicUsize::new(0);
    static NOTICED: AtomicBool = AtomicBool::new(false);
    pub fn account_now() -> Option<String> {
        ACCOUNT.lock().map(|a| a.clone()).unwrap_or(None)
    }
    pub fn set_account_now(k: Option<String>) {
        if let Ok(mut a) = ACCOUNT.lock() {
            *a = k;
        }
    }
    pub fn generation() -> usize {
        GENERATION.load(Ordering::Relaxed)
    }
    pub fn bump_generation() {
        GENERATION.fetch_add(1, Ordering::Relaxed);
    }
    pub fn noticed() -> bool {
        NOTICED.load(Ordering::Relaxed)
    }
    pub fn set_noticed() {
        NOTICED.store(true, Ordering::Relaxed);
    }
}

/// The tests': each thread's own, as their store is.
#[cfg(test)]
mod account_state {
    use std::cell::{Cell, RefCell};
    thread_local! {
        pub static ACCOUNT: RefCell<Option<String>> = const { RefCell::new(None) };
        pub static CHARACTER: RefCell<Option<String>> = const { RefCell::new(None) };
        pub static GENERATION: Cell<usize> = const { Cell::new(0) };
        pub static NOTICED: Cell<bool> = const { Cell::new(false) };
    }
    pub fn character_now() -> Option<String> {
        CHARACTER.with(|a| a.borrow().clone())
    }
    pub fn set_character_now(k: Option<String>) {
        CHARACTER.with(|a| *a.borrow_mut() = k);
    }
    pub fn account_now() -> Option<String> {
        ACCOUNT.with(|a| a.borrow().clone())
    }
    pub fn set_account_now(k: Option<String>) {
        ACCOUNT.with(|a| *a.borrow_mut() = k);
    }
    pub fn generation() -> usize {
        GENERATION.with(|g| g.get())
    }
    pub fn bump_generation() {
        GENERATION.with(|g| g.set(g.get() + 1));
    }
    pub fn noticed() -> bool {
        NOTICED.with(|n| n.get())
    }
    pub fn set_noticed() {
        NOTICED.with(|n| n.set(true));
    }
}
use account_state::{account_now, bump_generation, character_now, generation, noticed, set_account_now, set_character_now, set_noticed};

// ---- Settings Transfer's set (`acctsettings`) --------------------------------------

/// Settings Transfer's set (`acctsettings`; jibrish, 2026-12-07: "would it be
/// possible to give players the option to import UI settings between clients
/// / characters?", then "Build both"): what a set holds of this device's
/// settings (`entries`), and a set put in place (`load`), each entry where
/// Save Changes, a drag, `/hud save` or the Controls page keep it.
///
/// A set holds, each only where something is kept: `game`, the Options
/// window's settings as the game holds them now (`GameOptions::to_card`,
/// never the saved login or the home shard: it writes neither); `client`, the
/// Extended rows as kept (`kept_client`, not what the server turns off,
/// `qol`), less every window's own lines (`rows_text`: Controller Focus,
/// Capture Controller, Sound in Background, Update Notices, Slow When Not
/// Focused), less the graphics (`GRAPHICS_KEYS`) and the Output Device
/// (`DEVICE_KEYS`); `hud` and `hud-pc`, both
/// interfaces' HUD layouts (the one played, as it is now); `windows-pc`, `windows-controller`,
/// `interface-pc` and `interface-controller`, the account's files of those
/// names; `hud-profiles` and `hud-profiles-pc`, the named HUD layouts; and
/// `keys`, the keys, buttons and macros now (`binds`). Never a login, the home
/// shard, a window's place or size, `account.opt`, the waypoints, the quest
/// guide, the quick bars or auto slots, a server list or a disc's file.
///
/// Loaded, each entry is read with its own reader first (one that does not
/// read is left out, the rest kept); the graphics stay this device's, and so
/// do its Output Device (`DEVICE_KEYS`) and the lines every window keeps for
/// itself; the named HUD layouts are
/// merged by name (the set's win, the others stay). Then everything is read
/// again (`bump_generation`: the Extended rows, the HUD's layout, the interface's
/// windows), and the keys are the set's at once (`set_binds`); the game's
/// options are play's to read again (`Play::options`, `acctplay`).
pub mod transfer {
    use super::{ClientOptions, GameOptions, own_file, place, store};

    /// The Extended rows of Graphics' categories (`options::CATEGORIES`:
    /// Video, World, Lighting, Characters, Textures, Weather, Texture Cache,
    /// Foliage) by the keys `ClientOptions::to_text` writes them under: the
    /// device's own, never in a set, and kept as they are when one is loaded
    /// (a phone never gets a gaming PC's shadows, nor a card that cannot
    /// trace rays another's Ray Tracing). Display is the window's, not
    /// client.opt's; Texture Folder and Rebuild Pack Cache keep nothing.
    pub const GRAPHICS_KEYS: [&str; 56] = [
        "lod", "brightness", "max_brightness", "saturation", "frame_rate", "show_fps", "vsync", "texture_filtering", "edge_smoothing", "fov",
        "fog", "world_distance", "mipmaps", "flora", "environment", "ground_fog", "art", "item_art", "improved_water", "character_reflections", "improved_sky", "weather",
        "terrain_blending", "procedural_grass", "wet_surfaces", "advanced_weather", "underwater_life",
        "foliage_density", "foliage_reacts", "foliage_distance",
        "dynamic_lighting", "personal_light", "sun_shadows", "light_shadows", "shadow_distance", "ambient_occlusion", "hdr_lighting", "material_detail", "glow", "spell_effects", "particles",
        "ray_tracing", "traced_light", "dark_places", "traced_reflections",
        "entity_slots", "entity_view", "shadows", "feet_on_slopes", "footprints", "were_form_armor",
        "texture_packs", "pack_memory", "pack_precache", "pack_compress", "dump_textures",
    ];

    /// The other rows that name this device's own hardware, kept as they are
    /// as the graphics are: Output Device (Other > Sound), a sound device by
    /// its name, which another computer does not have, and the VR Headset
    /// page's.
    pub const DEVICE_KEYS: [&str; 9] = ["output", "vr_headset", "snap_turn", "vr_turn", "vr_hand", "vr_ring", "vr_lock", "vr_voice", "vr_fill"];

    /// A line of `ClientOptions::to_text` that is a graphics row's, or a
    /// `DEVICE_KEYS` row's.
    fn graphics_line(line: &str) -> bool {
        line.split_once('=').is_some_and(|(k, _)| GRAPHICS_KEYS.contains(&k) || DEVICE_KEYS.contains(&k))
    }

    /// `ClientOptions::to_text`'s text with no graphics row's line (nor a
    /// `DEVICE_KEYS` row's).
    pub fn without_graphics(text: &str) -> String {
        text.lines().filter(|l| !graphics_line(l)).map(|l| format!("{l}\n")).collect()
    }

    impl ClientOptions {
        /// These settings with `device`'s graphics: every field a
        /// `GRAPHICS_KEYS` line is written from, `device`'s.
        pub(crate) fn with_graphics(self, d: ClientOptions) -> ClientOptions {
            ClientOptions {
                lod: d.lod, brightness: d.brightness, max_brightness: d.max_brightness, saturation: d.saturation, frame_rate: d.frame_rate, show_fps: d.show_fps, vsync: d.vsync,
                texture_filtering: d.texture_filtering, edge_smoothing: d.edge_smoothing, fov: d.fov,
                fog: d.fog, world_distance: d.world_distance, mipmaps: d.mipmaps, flora: d.flora, environment: d.environment, ps2_fog: d.ps2_fog, art: d.art, item_art: d.item_art, improved_water: d.improved_water, character_reflections: d.character_reflections, improved_sky: d.improved_sky, weather: d.weather,
                terrain_blending: d.terrain_blending, procedural_grass: d.procedural_grass, wet_surfaces: d.wet_surfaces, advanced_weather: d.advanced_weather, underwater_life: d.underwater_life,
                foliage_density: d.foliage_density, foliage_reacts: d.foliage_reacts, foliage_distance: d.foliage_distance,
                dynamic_lighting: d.dynamic_lighting, personal_light: d.personal_light, sun_shadows: d.sun_shadows, light_shadows: d.light_shadows, shadow_distance: d.shadow_distance,
                ambient_occlusion: d.ambient_occlusion, hdr_lighting: d.hdr_lighting, material_detail: d.material_detail, glow: d.glow, spell_effects: d.spell_effects, ps2_particles: d.ps2_particles,
                ray_tracing: d.ray_tracing, traced_light: d.traced_light, dark_places: d.dark_places, traced_reflections: d.traced_reflections,
                entity_slots: d.entity_slots, entity_view: d.entity_view, shadows: d.shadows, feet_on_slopes: d.feet_on_slopes, footprints: d.footprints, were_form_armor: d.were_form_armor,
                texture_packs: d.texture_packs, pack_memory: d.pack_memory, pack_precache: d.pack_precache, pack_compress: d.pack_compress, dump_textures: d.dump_textures,
                ..self
            }
        }

        /// These settings with the lines every window keeps for itself
        /// (`rows_text` leaves them out) and the `DEVICE_KEYS` rows `device`'s.
        fn with_window_lines(self, d: ClientOptions) -> ClientOptions {
            ClientOptions { controller: d.controller, slow_unfocused: d.slow_unfocused, capture: d.capture, background_sound: d.background_sound, update_notices: d.update_notices, language: d.language, language_auto: d.language_auto, output: d.output, vr_headset: d.vr_headset, snap_turn: d.snap_turn, vr_turn_game: d.vr_turn_game, vr_hand: d.vr_hand, vr_ring: d.vr_ring, vr_lock: d.vr_lock, vr_voice: d.vr_voice, vr_fill: d.vr_fill, ..self }
        }
    }

    /// The named HUD layouts' file of entry `hud-profiles` or
    /// `hud-profiles-pc` (`super::hud_profiles`).
    fn profiles_file(entry: &str) -> &'static str {
        if entry == "hud-profiles-pc" { "hud-profiles-pc.opt" } else { "hud-profiles.opt" }
    }

    /// What a set holds (jibrish, 2026-12-08: "Copy settings code should
    /// just be default no UI ... and no keybinds", "a second code to copy UI
    /// specifically, and only UI (No keybinds)", "a third for 'Copy keybinds'
    /// alone"). Save to Account's holds all of it.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Kind {
        /// Save to Account's: the options, the UI and the keys
        Account,
        /// Copy Settings Code's: the Options window's and the Extended rows,
        /// no HUD layout, window, interface or key
        Options,
        /// Copy UI Code's: the HUD layouts, the PC's windows, both
        /// interfaces' settings (`ClientOptions::with_interface`) and the
        /// named HUD layouts, nothing else
        Ui,
        /// Copy Keybinds Code's: the keys, buttons and macros alone
        Keys,
    }

    /// This device's set's entries now, of `kind`, `o` the Options window's
    /// settings as the game holds them.
    pub fn entries(o: &GameOptions, kind: Kind) -> Vec<(&'static str, Vec<u8>)> {
        let mut out = Vec::new();
        if matches!(kind, Kind::Account | Kind::Options) {
            out.push(("game", o.to_card().to_vec()));
            out.push(("client", without_graphics(&super::kept_client().rows_text()).into_bytes()));
        }
        if kind == Kind::Keys {
            // even the defaults' (no text): the code then puts the defaults back
            out.push(("keys", super::own_binds().to_text().into_bytes()));
        }
        if matches!(kind, Kind::Options | Kind::Keys) {
            return out;
        }
        if kind == Kind::Ui {
            // the interface played now, as client.opt keeps it (its
            // interface-* file is the one it had when last left)
            out.push(("interface", ClientOptions::default().with_interface(super::kept_client()).to_text().into_bytes()));
        }
        let pc = super::pc_mode();
        for (name, played) in [("hud", !pc), ("hud-pc", pc)] {
            let kept = super::kept_layout(name);
            // the interface played: its layout as it is, once one is kept or moved
            let b = if played {
                let now = crate::hudlayout::layout_text();
                (kept.is_some() || !now.is_empty()).then(|| now.into_bytes())
            } else {
                kept
            };
            if let Some(b) = b {
                out.push((name, b));
            }
        }
        for name in ["windows-pc", "windows-controller", "interface-pc", "interface-controller"] {
            if let Some(b) = super::read_interface_file(name) {
                out.push((name, b));
            }
        }
        for name in ["hud-profiles", "hud-profiles-pc"] {
            if let Some(b) = store::read(profiles_file(name)).filter(|b| !b.is_empty()) {
                out.push((name, b));
            }
        }
        if kind == Kind::Account {
            let keys = super::own_binds().to_text();
            if !keys.is_empty() || store::read(super::KEYS_FILE).is_some() {
                out.push(("keys", keys.into_bytes()));
            }
        }
        out
    }

    /// This device's set of `kind` now, packed (`acctsettings::pack`).
    pub fn build(o: &GameOptions, kind: Kind) -> Vec<u8> {
        crate::acctsettings::pack(&entries(o, kind))
    }

    /// What a set loaded put in place, and which of its entries did not read.
    #[derive(Debug, Default, PartialEq)]
    pub struct Loaded {
        pub kept: Vec<String>,
        pub unread: Vec<String>,
    }

    /// An entry read, to be kept.
    enum Keep {
        Game(GameOptions),
        Client(ClientOptions),
        /// a file of the window's and of the account's, its text
        Both(&'static str, String),
        /// a file of every window's and account's
        Shared(&'static str, String),
        Keys(crate::binds::Binds),
    }

    /// Set `set` put in place of this device's settings: each entry read
    /// first, then kept where its own path keeps it; the graphics and the
    /// window's own lines this device's. Nothing changes when the set does
    /// not read (what to say), nor when not one of its entries does. A
    /// code's (`code`) Extended rows keep this device's interface settings
    /// too: only a UI code's `interface` entry changes them.
    pub fn load(set: &[u8], code: bool) -> Result<Loaded, &'static str> {
        let entries = crate::acctsettings::unpack(set)?;
        let device = super::kept_client();
        let mut loaded = Loaded::default();
        let mut keeps = Vec::new();
        for (name, b) in &entries {
            let text = std::str::from_utf8(b).ok();
            let keep = match (name.as_str(), text) {
                ("game", _) => GameOptions::from_card(b).map(Keep::Game),
                ("client", Some(t)) => {
                    let c = ClientOptions::from_text(&without_graphics(t)).with_graphics(device).with_window_lines(device);
                    Some(Keep::Client(if code { c.with_interface(device) } else { c }))
                }
                ("interface", Some(t)) => Some(Keep::Client(device.with_interface(ClientOptions::from_text(t)))),
                ("hud", Some(t)) => Some(Keep::Both("hud", crate::hudlayout::clean_text(t))),
                ("hud-pc", Some(t)) => Some(Keep::Both("hud-pc", crate::hudlayout::clean_text(t))),
                ("windows-pc", Some(t)) => Some(Keep::Both("windows-pc", crate::pcwindows::kept_text(t))),
                ("windows-controller", Some(t)) => Some(Keep::Both("windows-controller", crate::pcwindows::kept_text(t))),
                ("interface-pc", Some(t)) => Some(Keep::Both("interface-pc", ClientOptions::default().with_interface(ClientOptions::from_text(t)).to_text())),
                ("interface-controller", Some(t)) => Some(Keep::Both("interface-controller", ClientOptions::default().with_interface(ClientOptions::from_text(t)).to_text())),
                (n @ ("hud-profiles" | "hud-profiles-pc"), Some(t)) => {
                    let file = profiles_file(n);
                    let here = store::read(file).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
                    Some(Keep::Shared(file, crate::hudlayout::merge_profiles(&here, t)))
                }
                ("keys", Some(t)) => Some(Keep::Keys(crate::binds::Binds::from_text(t))),
                // a later client's entry: left as this client cannot read it
                (n, _) if !ENTRIES.contains(&n) => continue,
                _ => None,
            };
            match keep {
                Some(k) => {
                    keeps.push(k);
                    loaded.kept.push(name.clone());
                }
                None => loaded.unread.push(name.clone()),
            }
        }
        if keeps.is_empty() {
            return Err(crate::acctsettings::UNREADABLE);
        }
        let was_pc = super::pc_mode();
        for k in keeps {
            let r = match k {
                Keep::Game(o) => super::keep_game(&o),
                Keep::Client(c) => super::write_client(c),
                Keep::Both(name, text) => store::write(&own_file(name, place()), text.as_bytes()).and_then(|_| super::settings_write(name, text.as_bytes())),
                Keep::Shared(file, text) => store::write(file, text.as_bytes()),
                Keep::Keys(b) => store::write(super::KEYS_FILE, b.to_text().as_bytes()).map(|_| {
                    super::BINDS_KEPT.with(|k| *k.borrow_mut() = Some(b.clone()));
                    super::set_own_binds(b);
                }),
            };
            if let Err(e) = r {
                crate::say(&format!("settings loaded: not all were kept: {e}"));
            }
        }
        // everything read again: the Extended rows, the HUD, the PC's windows
        super::bump_generation();
        #[cfg(target_arch = "wasm32")]
        if super::pc_mode() != was_pc {
            crate::web::keyboard_profile(super::pc_mode());
        }
        let _ = was_pc;
        Ok(loaded)
    }

    /// The entries a set holds, in a set's order.
    pub const ENTRIES: [&str; 12] = ["game", "client", "interface", "hud", "hud-pc", "windows-pc", "windows-controller", "interface-pc", "interface-controller", "hud-profiles", "hud-profiles-pc", "keys"];
}

// ---- game.opt's home shard (`VIGameOptions::m_homeShard`) ---------------------------

/// `m_homeShard[64]` at +0x98: the server list's last pick, UTF-16.
const HOME_SHARD: usize = 0x98;
const HOME_SHARD_LEN: usize = 128;

/// `HomeShardName()`: the shard the server list picked last, as game.opt
/// keeps it (none when game.opt is not there or not the game's).
pub fn home_shard() -> Option<String> {
    let b = game_card()?;
    let w: Vec<u16> = b[HOME_SHARD..HOME_SHARD + HOME_SHARD_LEN].as_chunks::<2>().0.iter().map(|c| u16::from_le_bytes(*c)).take_while(|&c| c != 0).collect();
    (!w.is_empty()).then(|| String::from_utf16_lossy(&w))
}

/// `SetHomeShardName(name)` and `Save()` (`VIWndServerSelect::Connect`):
/// the name into game.opt (63 characters at most), the rest of it as kept,
/// or the options as they stand when there is none.
pub fn set_home_shard(name: &str) -> Result<(), String> {
    let mut b = game_card().unwrap_or_else(|| game_options().to_card().to_vec());
    let w: Vec<u16> = name.encode_utf16().take(HOME_SHARD_LEN / 2 - 1).collect();
    b[HOME_SHARD..HOME_SHARD + HOME_SHARD_LEN].fill(0);
    for (k, c) in w.iter().enumerate() {
        b[HOME_SHARD + 2 * k..HOME_SHARD + 2 * k + 2].copy_from_slice(&c.to_le_bytes());
    }
    write_game(&b)
}

// ---- the client's own: the server, as the title's Network Setup keeps it ---------

const SERVER_FILE: &str = "server.opt";

/// The server a client that never kept one connects to (the user, 2026-11-08:
/// "lets make eqoaclassic.com the default network config for the vanilla
/// client. apk users reporting they cannot login"): natively alone, as a page
/// is told its own (`web`'s `server` option) and another site's page must not
/// be sent here.
/// Foliage Distance's steps, in percent of the game's 40 units: Retail,
/// 1.5x, 2x, 3x (`vi::flora::System::distance`).
pub const FOLIAGE_DISTANCES: [u16; 4] = [vi::flora::DISTANCE_RETAIL, 150, 200, vi::flora::DISTANCE_MOST];

/// The farthest Foliage Distance this build draws: 3x on a computer; 2x in
/// a page and on a phone (3x there is about 9 times the game's plants to
/// sort and draw a frame, `world_flora`'s `flora_distance_cost`). A file
/// kept at 3x elsewhere is drawn at 2x here and kept as it was.
pub fn foliage_distance_most() -> u16 {
    if cfg!(any(target_arch = "wasm32", target_os = "android")) { 200 } else { vi::flora::DISTANCE_MOST }
}

/// The Foliage Distance drawn: the option's, held to this build's most.
pub fn foliage_distance_drawn(c: &ClientOptions) -> u16 {
    c.foliage_distance.clamp(vi::flora::DISTANCE_RETAIL, foliage_distance_most())
}

/// World Distance's Retail: the game's own radii, a zone drawn once its
/// bounds come within 900 of the player and let go past 950
/// (`vi::world::STREAM_INNER`, `STREAM_OUTER`).
pub const WORLD_DISTANCE_RETAIL: u16 = 100;

/// World Distance's steps, in percent of the game's radii: Retail, 1.5x, 2x,
/// 3x (`stream::Streamer::update`).
pub const WORLD_DISTANCES: [u16; 4] = [WORLD_DISTANCE_RETAIL, 150, 200, 300];

/// The farthest World Distance this build draws: 3x on a computer; 2x in a
/// page and on a phone, as Foliage Distance (a radius twice as far holds
/// about four times the zones, each its ground, its trees and its buildings
/// on the GPU, and a page reads each over the network). A file kept at 3x
/// elsewhere is drawn at 2x here and kept as it was.
pub fn world_distance_most() -> u16 {
    if cfg!(any(target_arch = "wasm32", target_os = "android")) { 200 } else { 300 }
}

/// The World Distance drawn: the option's, held to this build's most.
pub fn world_distance_drawn(c: &ClientOptions) -> u16 {
    c.world_distance.clamp(WORLD_DISTANCE_RETAIL, world_distance_most())
}

/// World Distance now, as a scale of the game's radii (1: the game's).
pub fn world_distance() -> f32 {
    world_distance_drawn(&client()) as f32 / WORLD_DISTANCE_RETAIL as f32
}

pub const DEFAULT_SERVER: &str = "eqoaclassic.com";

/// The server the title's Network Setup keeps (`server.opt`: the address
/// alone, a host name or IPv4 address), if one was set; a blank one kept is
/// none. With no `server.opt` at all (a new install, a phone's) it is
/// [`DEFAULT_SERVER`], natively.
pub fn server() -> Option<String> {
    match store::read(SERVER_FILE) {
        Some(b) => Some(String::from_utf8_lossy(&b).trim().to_string()).filter(|s| !s.is_empty()),
        None => default_server(),
    }
}

/// [`DEFAULT_SERVER`] natively; none in a page.
fn default_server() -> Option<String> {
    (!cfg!(target_arch = "wasm32")).then(|| DEFAULT_SERVER.to_string())
}

/// Keeps `s` as the server (blank: none).
pub fn set_server(s: &str) -> Result<(), String> {
    store::write(SERVER_FILE, s.trim().as_bytes())
}

// ---- the client's own: the disc image, as the player picked it (natively) --------

const DISC_FILE: &str = "disc.opt";

/// The disc image the player picked last (`disc.opt`: its path alone, on a
/// line of its own), if one was (`discs`).
pub fn disc() -> Option<String> {
    store::read(DISC_FILE).map(|b| String::from_utf8_lossy(&b).trim_end_matches(['\r', '\n']).to_string()).filter(|s| !s.is_empty())
}

/// Keeps `path` as the disc image.
pub fn set_disc(path: &str) -> Result<(), String> {
    store::write(DISC_FILE, format!("{path}\n").as_bytes())
}

// ---- the client's own: the game's save icon off the player's disc (natively) -----

const ICON_FILE: &str = "saveicon.png";
const ICON_KEY_FILE: &str = "saveicon.key";

/// The game's save icon as `icon` drew it off a disc (`saveicon.png`), if the
/// disc it came from (`saveicon.key`) is `disc`.
#[cfg(not(target_arch = "wasm32"))]
pub fn kept_icon(disc: &str) -> Option<Vec<u8>> {
    let key = store::read(ICON_KEY_FILE)?;
    if String::from_utf8_lossy(&key).trim_end_matches(['\r', '\n']) != disc {
        return None;
    }
    store::read(ICON_FILE)
}

/// Keeps the save icon drawn off `disc` (a PNG).
#[cfg(not(target_arch = "wasm32"))]
pub fn keep_icon(disc: &str, png: &[u8]) -> Result<(), String> {
    store::write(ICON_FILE, png)?;
    store::write(ICON_KEY_FILE, format!("{disc}\n").as_bytes())
}

// ---- the client's own: the 2002 disc (natively), for F9's art (`era`) ------------

const DISC_2002_FILE: &str = "disc2002.opt";

/// The 2002 disc image the player picked for its art (`disc2002.opt`: its
/// path alone, on a line of its own), if one was (`era`).
pub fn disc_2002() -> Option<String> {
    store::read(DISC_2002_FILE).map(|b| String::from_utf8_lossy(&b).trim_end_matches(['\r', '\n']).to_string()).filter(|s| !s.is_empty())
}

thread_local!(static DISC_2002_PICKS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });

/// How many times this window kept a 2002 disc image (`set_disc_2002`): a look
/// for it made before the last is out of date.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn disc_2002_picks() -> u32 {
    DISC_2002_PICKS.get()
}

/// Keeps `path` as the 2002 disc image.
pub fn set_disc_2002(path: &str) -> Result<(), String> {
    DISC_2002_PICKS.set(DISC_2002_PICKS.get().wrapping_add(1));
    store::write(DISC_2002_FILE, format!("{path}\n").as_bytes())
}

// ---- the client's own: the Controls page ----------------------------------------

thread_local! {
    /// The keys and buttons now (`binds`): read from the store the first
    /// time they are asked for.
    static BINDS: std::cell::RefCell<Option<crate::binds::Binds>> = const { std::cell::RefCell::new(None) };
    /// The keys and buttons as keys.opt had them when this window last read
    /// or wrote it (`save_binds`).
    static BINDS_KEPT: std::cell::RefCell<Option<crate::binds::Binds>> = const { std::cell::RefCell::new(None) };
    /// The one-handed layouts' keys and buttons (`onehand`), each read the
    /// first time it is on, and as its own file had them: the player's own
    /// above are never touched by them.
    static ONE_HAND: std::cell::RefCell<Vec<OneHandBinds>> = const { std::cell::RefCell::new(Vec::new()) };
}

struct OneHandBinds {
    layout: crate::onehand::Layout,
    now: crate::binds::Binds,
    kept: crate::binds::Binds,
}

/// `f` over layout `l`'s set: its file's, or the layout as it comes.
fn with_one_hand<R>(l: crate::onehand::Layout, f: impl FnOnce(&mut OneHandBinds) -> R) -> R {
    ONE_HAND.with(|c| {
        let mut c = c.borrow_mut();
        let at = c.iter().position(|o| o.layout == l).unwrap_or_else(|| {
            let b = store::read(&l.file()).map_or_else(|| crate::onehand::preset(l), |b| crate::binds::Binds::from_text(&String::from_utf8_lossy(&b)));
            c.push(OneHandBinds { layout: l, kept: b.clone(), now: b });
            c.len() - 1
        });
        f(&mut c[at])
    })
}

/// Cancel's half for the keys not worked now: every layout's as its file has
/// it, and the player's own as they were kept.
pub fn drop_one_hand_changes() {
    if let Some(kept) = BINDS_KEPT.with(|k| k.borrow().clone()) {
        BINDS.with(|b| *b.borrow_mut() = Some(kept));
    }
    ONE_HAND.with(|c| c.borrow_mut().iter_mut().for_each(|o| o.now = o.kept.clone()));
}

/// `f` over the keys and buttons now: a one-handed layout's while one is on
/// (`onehand`), else the player's own (`with_own_binds`).
pub fn with_binds<R>(f: impl FnOnce(&crate::binds::Binds) -> R) -> R {
    match client().onehand.layout {
        l if l.on() => with_one_hand(l, |o| f(&o.now)),
        _ => with_own_binds(f),
    }
}

/// `f` over the keys and buttons the player's hand works now: as `with_binds`,
/// but with the options up those they were opened with (`onehand::hand`).
pub fn with_hand_binds<R>(f: impl FnOnce(&crate::binds::Binds) -> R) -> R {
    match crate::onehand::hand() {
        l if l.on() => with_one_hand(l, |o| f(&o.now)),
        _ => with_own_binds(f),
    }
}

/// `f` over the player's own keys and buttons: what was kept (`keys.opt`), as
/// the Controls page changed them since.
fn with_own_binds<R>(f: impl FnOnce(&crate::binds::Binds) -> R) -> R {
    BINDS.with(|c| {
        let mut c = c.borrow_mut();
        let b = c.get_or_insert_with(|| {
            let b = store::read(KEYS_FILE).map_or_else(Default::default, |b| crate::binds::Binds::from_text(&String::from_utf8_lossy(&b)));
            if !b.is_default() {
                crate::say(&format!("keys and buttons: {}", b.describe()));
            }
            BINDS_KEPT.with(|k| *k.borrow_mut() = Some(b.clone()));
            #[cfg(target_arch = "wasm32")]
            crate::web::mouse_sides(crate::binds::sides_bound(&b));
            b
        });
        f(b)
    })
}

/// Save Changes' half for keys.opt: written only when this window's keys and
/// buttons are not what it last read or wrote there, so a window saving its
/// sound never puts back the keys it read at its start over the ones another
/// window saved since.
fn save_binds() -> Result<(), String> {
    ONE_HAND.with(|c| {
        for o in c.borrow_mut().iter_mut().filter(|o| o.now != o.kept) {
            store::write(&o.layout.file(), o.now.to_text().as_bytes())?;
            o.kept = o.now.clone();
        }
        Ok::<(), String>(())
    })?;
    let now = own_binds();
    if BINDS_KEPT.with(|k| k.borrow().as_ref() == Some(&now)) {
        return Ok(());
    }
    store::write(KEYS_FILE, now.to_text().as_bytes())?;
    BINDS_KEPT.with(|k| *k.borrow_mut() = Some(now));
    Ok(())
}

/// The keys and buttons now, a copy.
pub fn binds() -> crate::binds::Binds {
    with_binds(Clone::clone)
}

/// The player's own, a one-handed layout on or not: what is saved to the
/// account and shared.
pub fn own_binds() -> crate::binds::Binds {
    with_own_binds(Clone::clone)
}

/// Changes them (the Controls page, as it moves them): the one-handed
/// layout's while one is on. Kept only by Save Changes (`save`).
pub fn set_binds(b: crate::binds::Binds) {
    match client().onehand.layout {
        l if l.on() => {
            #[cfg(target_arch = "wasm32")]
            crate::web::mouse_sides(crate::binds::sides_bound(&b));
            with_one_hand(l, |o| o.now = b);
        }
        _ => set_own_binds(b),
    }
}

fn set_own_binds(b: crate::binds::Binds) {
    #[cfg(target_arch = "wasm32")]
    crate::web::mouse_sides(crate::binds::sides_bound(&b));
    BINDS.with(|c| *c.borrow_mut() = Some(b));
}

// ---- the client's own: the Extended page ---------------------------------------

/// The Extended page's Brightness: steps 0 to 10, 5 leaving the picture as
/// it is drawn.
pub const BRIGHTNESS_STEPS: u8 = 10;
pub const BRIGHTNESS_AS_DRAWN: u8 = 5;

/// Nameplate Size's least (Interface Size, petition 2908: "Would you
/// consider allowing Nameplate scaling down to 30%?"), in percent of the
/// game's plates; 100 stays the default, 200 the most.
pub const NAMEPLATE_MIN: u8 = 30;

/// HUD Scale's range in either interface, in percent (Interface Size; the
/// Controller's since petition 2912).
pub const HUD_SCALE_MIN: u8 = 50;
pub const HUD_SCALE_MAX: u8 = 150;

/// The Extended page's Camera Distance: the follow orbit's zoom-out ceiling
/// (`camstyle`), from the game's 8 to 50 in steps of 3 (15 places on the
/// slider, the client's 11 among them, and its default).
pub const CAMERA_MIN: u8 = 8;
pub const CAMERA_MAX: u8 = 50;
pub const CAMERA_STEP: u8 = 3;

/// The Extended page's two turn speeds, in percent of the game's own
/// (`camstyle::turn_speed`). The slider steps by 25 percentage points.
pub const TURN_MIN: u16 = 25;
pub const TURN_MAX: u16 = 300;
pub const TURN_STEP: u16 = 25;
pub const TURN_GAME: u16 = 100;

/// The Extended page's Frame Rate: a cap on the frames drawn, or none (the
/// display's rate).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FrameRate {
    Thirty,
    Sixty,
    Display,
}

impl FrameRate {
    /// The row's order, which left and right step through (and round).
    pub const ALL: [FrameRate; 3] = [FrameRate::Thirty, FrameRate::Sixty, FrameRate::Display];

    #[cfg(any(target_arch = "wasm32", test))]
    pub fn browser_default(mobile: bool, webgl: bool, uncapped: bool) -> Self {
        if (mobile || webgl) && !uncapped { Self::Thirty } else { Self::Display }
    }

    /// The time between two frames it keeps, in ms (0: every frame the
    /// display shows). 30 is the game's own frame (`frames::FRAME_MS`), so
    /// that under it every frame drawn is one of the game's: at the 33 ms a
    /// page on WebGL2 kept from 2026-10-20 the frames drawn crept ahead of the
    /// game's and every few seconds one was not, the HUD then holding a frame
    /// (F3 20261026-030902: a list's pointer pulsing unevenly).
    pub fn gap_ms(self) -> f64 {
        match self {
            FrameRate::Thirty => crate::frames::FRAME_MS,
            FrameRate::Sixty => 1000.0 / 60.0,
            FrameRate::Display => 0.0,
        }
    }

    fn key(self) -> &'static str {
        match self {
            FrameRate::Thirty => "30",
            FrameRate::Sixty => "60",
            FrameRate::Display => "display",
        }
    }
}

/// The Extended page's Controller Focus: which controllers a window of the
/// client reads (`input::Gamepads`), kept for each window by the place it
/// takes among the client's windows open on the computer (`multibox`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    /// Alone, every controller, as the client always read them; with other
    /// windows of the client open (multiboxing), one each: the first
    /// window's the first controller, the second's the next, and so on,
    /// each read whichever window is in front.
    #[default]
    Auto,
    /// Every controller, while this window is the one in front: one
    /// controller for several windows, following the front one.
    Window,
    /// That controller alone (1 to 4, a group's size), in front or not;
    /// several windows on the same one are all driven by it.
    Pad(u8),
    /// None: the keyboard, the mouse and the touch screen only.
    Off,
}

impl Focus {
    /// The row's order, which left and right step through (and round).
    pub const ALL: [Focus; 7] = [Focus::Auto, Focus::Window, Focus::Pad(1), Focus::Pad(2), Focus::Pad(3), Focus::Pad(4), Focus::Off];

    /// As `client.opt` spells it.
    pub fn key(self) -> String {
        match self {
            Focus::Auto => "auto".into(),
            Focus::Window => "window".into(),
            Focus::Pad(n) => format!("pad{n}"),
            Focus::Off => "off".into(),
        }
    }

    pub fn from_key(s: &str) -> Option<Focus> {
        Focus::ALL.into_iter().find(|f| f.key() == s)
    }
}

/// The Profanity Filter's tier (Options > Interface; a GM's
/// petition 1625): the server's filter of what the player hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Profanity {
    /// Nothing masked.
    Off,
    /// Only racial slurs masked, no swears ("retarded" not either).
    Medium,
    /// Every profane word and slur masked: the game's at every login, and
    /// what On was before the tiers.
    #[default]
    High,
}

impl Profanity {
    /// The row's order, which left and right step through (and round).
    pub const ALL: [Profanity; 3] = [Profanity::Off, Profanity::Medium, Profanity::High];

    /// As `client.opt` spells it; "on" (before the tiers) reads as High.
    pub fn key(self) -> &'static str {
        match self {
            Profanity::Off => "off",
            Profanity::Medium => "medium",
            Profanity::High => "high",
        }
    }

    pub fn from_key(s: &str) -> Option<Profanity> {
        if s == "on" {
            return Some(Profanity::High);
        }
        Profanity::ALL.into_iter().find(|p| p.key() == s)
    }

    /// The row's value, the client's words.
    pub fn label(self) -> &'static str {
        match self {
            Profanity::Off => "Off",
            Profanity::Medium => "Medium",
            Profanity::High => "High",
        }
    }

    /// As go-eqoa-server's 0x7E60 takes it (`net::session::PROFANITY_*`).
    pub fn wire(self) -> u8 {
        match self {
            Profanity::Off => net::session::PROFANITY_OFF,
            Profanity::Medium => net::session::PROFANITY_MEDIUM,
            Profanity::High => net::session::PROFANITY_HIGH,
        }
    }

    /// The next tier along the row, `d` < 0 back, rounding at the ends.
    pub fn step(self, d: i32) -> Profanity {
        let n = Profanity::ALL.len();
        let at = Profanity::ALL.iter().position(|&p| p == self).unwrap_or(n - 1);
        Profanity::ALL[(at + if d < 0 { n - 1 } else { 1 }) % n]
    }
}

/// The most bytes of an output device's name Output Device keeps.
pub const DEVICE_NAME_MAX: usize = 200;

/// An output device as the system names it (Output Device, `audio`), held in
/// place so the settings stay `Copy`: at most `DEVICE_NAME_MAX` bytes, a
/// longer name cut at a character, and every name compared by its cut
/// (`same`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct DeviceName {
    len: u8,
    bytes: [u8; DEVICE_NAME_MAX],
}

impl DeviceName {
    pub fn new(name: &str) -> DeviceName {
        let mut end = name.len().min(DEVICE_NAME_MAX);
        while !name.is_char_boundary(end) {
            end -= 1;
        }
        let mut bytes = [0; DEVICE_NAME_MAX];
        bytes[..end].copy_from_slice(&name.as_bytes()[..end]);
        DeviceName { len: end as u8, bytes }
    }

    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.bytes[..self.len as usize]).unwrap_or("")
    }

    /// Whether the system's `name` is this device (by the cut both keep).
    pub fn same(&self, name: &str) -> bool {
        *self == DeviceName::new(name)
    }
}

impl std::fmt::Debug for DeviceName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.as_str())
    }
}

/// The client's own settings: the Options window's Extended page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientOptions {
    pub vision: crate::accessibility::Vision,
    /// One-Handed Mode (Extended > Accessibility > One-Handed, `onehand`)
    pub onehand: crate::onehand::Settings,
    /// The selected interface, independent of the last device that sent input.
    pub pc_mode: bool,
    /// Visible ten-slot shortcut rows in the PC layout, independent of spell memorization capacity.
    pub pc_action_rows: u8,
    /// The pointer for this window's PC layout, independent of HUD scaling.
    pub pc_cursor: crate::pc_cursor::Choice,
    /// Routed chat tabs 1–4 displayed in independent PC windows.
    pub chat_detached: [bool; crate::chat::TABS],
    /// Detached panes inherit the main chat size until individually resized.
    pub chat_pane_sizes: [Option<[u8; 2]>; crate::chat::TABS],
    /// Level of Detail: the game's levels (`VILODSprite::Raster`) while set;
    /// off, every LOD body draws its near level out to its off distance
    pub lod: bool,
    /// Brightness, 0 to `BRIGHTNESS_STEPS` (`curve`)
    pub brightness: u8,
    /// Fog, 0 (off) to `fog::STEPS`, the game's at `fog::GAME` (`fog`)
    pub fog: u8,
    /// Frame Rate as chosen; `None` until it is, the platform's
    /// (30 on mobile and WebGL2 by default, otherwise the display's rate)
    pub frame_rate: Option<FrameRate>,
    /// Show FPS: a page's frames a second on its status line (`web`), a
    /// window's in the screen's corner (`fpsmeter`).
    pub show_fps: bool,
    /// Camera Distance: the follow orbit's ceiling, and the Follow camera's
    /// (the game options' 3rd Person Camera: Follow, petition 2909),
    /// `CAMERA_MIN` to `CAMERA_MAX`
    pub camera_distance: u8,
    /// 3rd Person Turn Speed for both orbits and Follow, in percent.
    pub third_person_turn: u16,
    /// 1st Person Turn Speed at eye height, in percent.
    pub first_person_turn: u16,
    /// Screen Shake: the camera shaken as the game shakes it (the spell
    /// effects' shake events, `camstyle::screen_shake`), or never
    pub screen_shake: bool,
    /// A/D Keys (petition 2909: "for A/D to be able to set to turn
    /// left/right instead of strafing"): the keyboard's A and D as J and L,
    /// the right stick's sideways push (`viewer::controls`): first person and
    /// the Follow camera turn the body, the orbits swing round; while the
    /// mouse steers they still sidestep. Off (Strafe) by default, the
    /// client's A and D as they were. The keyboard's only: a controller's
    /// left stick is the game's.
    pub ad_turn: bool,
    /// VR Headset (Extended > System, Windows'): the game drawn in a VR
    /// headset from its next start (`vr::headset::open`; `EQOA_VR` 1 or 0
    /// goes before it). Off by default.
    pub vr_headset: bool,
    /// Snap Turn: how far a push of the camera's stick or a turning key turns
    /// at once in the headset, `SNAP_TURNS`' degrees (`vr::snap`); 0 Smooth,
    /// as on the screen.
    pub snap_turn: u8,
    /// Turn Direction, on here As in the Game: in the headset the camera's
    /// stick swings the orbits the way it does on a screen, a push to the right
    /// the view to the left. Off, Right Is Right in every camera
    /// (`mouse::right_is_right`).
    pub vr_turn_game: bool,
    /// Motion Controllers: the hand that points in the headset, or none
    /// (`vr::hands`).
    pub vr_hand: crate::vr::hands::Main,
    /// Spell Ring: the pointing hand's grip held is a ring of a bar's five
    /// slots (`vr::ring`); off, the quick menu's keys. On by default: only
    /// motion controllers in the headset have it.
    pub vr_ring: bool,
    /// View Lock: the headset's picture held to the head, whose moves then
    /// turn nothing (`vr::lock`). Off by default.
    pub vr_lock: bool,
    /// Voice Commands: the voice button held, a phrase of a fixed list does
    /// what its key does in the headset (`vr::voice`). Off by default, and no
    /// microphone opened.
    pub vr_voice: bool,
    /// Fill Window: the desktop window filled with the left eye's picture, its
    /// edges past the window's, rather than all of it between black bars
    /// (`vr::headset::Headset::show_world`). On by default; what the headset
    /// shows is the same either way.
    pub vr_fill: bool,
    /// First Person Body (Heirloom ticket 4021: "see your arms and
    /// weapons in first person"): in first person the player's own body
    /// drawn, its head left out, with what its hands hold
    /// (`play::fp_body_geometry`); a body that cannot be drawn so is first
    /// person as the game has it. Off by default.
    pub first_person_body: bool,
    /// Controller Focus, each window's by its place (`focus`)
    pub controller: [Focus; crate::multibox::PLACES],
    /// Slow in Background (Slow When Not Focused, a GM's petition 1634), each
    /// window's by its place as Controller Focus is: on, the default since
    /// 2026-12-08 (the owner: "cap windows not used at 30"; three boxes at a
    /// 144 Hz handheld's refresh each pegged its graphics), natively a window
    /// not in front draws at most the game's 30 a second (`frame_gap`), as
    /// does one the system reports covered or minimised (`viewer`'s
    /// `HIDDEN_GAP`): the game's own frame, so a box following steps every
    /// console frame as before (`viewer::follow_catch_up`); off, at its
    /// Frame Rate as in front
    pub slow_unfocused: [bool; crate::multibox::PLACES],
    /// Capture Controller, one setting for every window: a Pad that several
    /// windows open share is read only by the one in front (`input::captured`)
    pub capture: bool,
    /// Sound in Background, one setting for every window: on, a window
    /// behind others keeps its sound; off, a window not in front is heard
    /// not at all (`audio::set_heard`), its game's sound running on
    pub background_sound: bool,
    /// Ability Bars: the HUD's ability bars and the spell book's slots, the
    /// game's two (`ABILITY_BARS_GAME`) or up to `hudmenu::MAX_BARS`, five
    /// slots each (`hudmenu`)
    pub ability_bars: u8,
    /// NPC/PC Display: how many NPCs and players (the player's own among
    /// them) the client keeps in view, the game's 24 (`ENTITY_SLOTS_GAME`)
    /// up to `ENTITY_SLOTS_MAX`, on a server that offers more (`net::entity`)
    pub entity_slots: u8,
    /// NPC/PC Distance: how far NPCs and players are drawn, the game's
    /// 100 (`ENTITY_VIEW_GAME`: a player race's body to 100, any other to
    /// its own off distance) up to `ENTITY_VIEW_MAX`, each at least as far as
    /// the game draws it (`lod::view_dist`); a server that offers more looks
    /// for them that far
    pub entity_view: u16,
    /// Name Distance: how far from where the game's camera could be
    /// (`lod::eye`) a character's name plate is drawn, the game's 22
    /// (`NAME_DISTANCE_GAME`: `VINameSprite::Raster`) up to
    /// `NAME_DISTANCE_MAX` (`play::labels`)
    pub name_distance: u8,
    /// Overlapping Names (F3 20261025-025611: a crowd within Name Distance
    /// showed five names of twenty-four): false, Hide, the game's
    /// `VINameSprite::RasterDeferred` (a plate whose rect meets a nearer
    /// one's is dropped); true, Show, every plate kept, the nearest drawn
    /// over the rest (`play::labels`)
    pub overlapping_names: bool,
    /// The Raid List (`raidlist`): a raid group's every name and health on the
    /// HUD where the server sends them, in place of the group's bars, which
    /// hold three. On by default (the user, 2026-11-07).
    pub raid_list: bool,
    /// Pet Effects (`hud`'s pet bar; the user, 2026-11-09: "put the buff icons
    /// under the pet name plate"): the effects on the player's pet in a row
    /// under its bar, where the server sends them (`Session::agree_pet_effects`);
    /// off, none, as the game shows them nowhere. On by default.
    pub pet_effects: bool,
    /// Group Effects (Extended > UI > Group & Raid; jibrish, 2026-11-22: "add
    /// very small / tiny icon versions for the buffs group members have"): the
    /// effects on each group member as tiny icons beside its bar's gauges
    /// (`hud::member_effects_pieces`), where the server sends them
    /// (`Session::agree_group_effects`, go-eqoa-server's 0x7EC0/0x7EC1); off,
    /// none, as the game shows another's effects nowhere. From a server that
    /// sends version 2 (petition 2962) each icon's name shows under the mouse
    /// and, with Buff Timers on, its time left on it. On by default; a
    /// server that turns Pet Effects off turns this off with it.
    pub group_effects: bool,
    /// Debuff Icons (Extended > UI > Name Plates; Heirloom petition 2997:
    /// "Debuffs cast on evil NPCs (combat) give an icon under their ID plate
    /// with remaining time on the debuff (so you know when to refresh)"): the
    /// harmful effects the player, its pet and its mercs have on a creature as
    /// small icons, each with its time left while Buff Timers is on, where the
    /// server sends them (`Session::agree_npc_debuffs`, go-eqoa-server's
    /// 0x7EC2/0x7EC3). Where (Heirloom petition 3020, Cucumber: "It should be
    /// moved to their target/con area to align with the group buffs"): the
    /// target's in the target box beside its con, as the group's bars carry
    /// their tiny icons (`hud::target_effects_pieces`), by default; or under
    /// every creature's name plate (`play::debuff_quads`), the first way; or
    /// none, as the game shows them nowhere. A server that turns Pet Effects
    /// off turns this off with it.
    pub npc_debuffs: DebuffIcons,
    /// Buff Window (`buffwnd`; a GM's petition 1761): on a server that
    /// offers it (`Session::agree_buffs`), the player's effects in two rows and
    /// its pet's in a third, each with its name and time left and a beneficial
    /// one taken off by a click or the pad; off, or on any other server, the
    /// game's strip (`influence`). On by default.
    pub buff_window: bool,
    /// Buff Timers (petition 2924: "On the icons themselves, a number showing
    /// how long it has remaining"): each of the player's buffs in the Buff
    /// Window carries its time left on its icon ("45s", "12m", "2h";
    /// `buffwnd::short_time`), and so does each group member's tiny icon
    /// where the server sends its time (Group Effects, petition 2962); off,
    /// the icons alone, as before. On by default: the Buff Window is the
    /// client's own. A server that turns the Buff Window off turns this off
    /// with it.
    pub buff_timers: bool,
    /// Blood Count (Extended > HUD > Status Windows; Heirloom petition 4730,
    /// Gainz: "Can we get an icon for vamps to see how many stacks of feed
    /// they have?"; the owner's yes of 2026-12-15, beside the buffs): a
    /// character with Feed has its Units of Blood counted on the Buff
    /// Window's first icon. On by default.
    pub blood_count: bool,
    /// Stat Window (petition 2925: "a stat box ... health, power, resists,
    /// AC ... HoT and PoT"): the client's own panel of what the stat channel
    /// tells (`statwnd`), shown or hidden by F4, `/stats` and Extended > UI >
    /// HUD Extras, kept. Off by default. A server that turns Character >
    /// Summary's stat caps off (`qol::STAT_CAPS`) turns it off with them.
    pub stat_window: bool,
    /// Stat Maximums (Live petition 6972: "the ability to toggle on/off the
    /// viewing of the stat maxes in the character stat screen"; the owner's
    /// yes of 2026-12-25): Character > Summary's stats with their caps after
    /// them ("346/435"), or the value alone with the game's column widths
    /// (`trainer`). On by default. A server that turns the caps off
    /// (`qol::STAT_CAPS`) keeps them off.
    pub stat_maxes: bool,
    /// Item Slot Icons (petitions 2926, 2928: "can we have the icon change to
    /// whatever item is mounted"): Item (true), each item quick slot holding
    /// an item shows that item's own icon (`hudmenu::Entry::art`), on the
    /// Utility Bars and in the carousel's stack; Slot, the game's gem and
    /// potion icons for the slot whatever is on it. Item by default. A server
    /// that turns the spell bars' additions off (`qol::SPELL_BARS`: the game's
    /// carousel) turns this to Slot.
    pub item_icons: bool,
    /// Bar Counts (Heirloom petition 4928, Norotunes; the owner's yes,
    /// 2026-12-19): the pack's count in an item quick slot's corner (a
    /// potion's, a ration's: every stack of the record), and a bow's or a
    /// crossbow's ammunition on its weapon set (`barcounts`). On by default.
    pub bar_counts: bool,
    /// Spell Cooldowns (Heirloom petition 2946: "a raw number on each spell
    /// icon on our bar representing how long until we can recast, or ...
    /// darkened with a clock swipe"): an ability's icon on the bars darkened
    /// by its recast time left (the server's lockout, 0x00CD), a clock's hand
    /// sweeping it clear, and the seconds left in its middle
    /// (`hudmenu::Cooldowns`); off, the game's lock badge alone. On by default,
    /// as Buff Timers. A server that turns the spell bars' additions off
    /// (`qol::SPELL_BARS`) turns this off with them.
    pub spell_cooldowns: bool,
    /// Quest Markers over the heads (Extended > UI > Name Plates;
    /// a GM's petition 1813): on a server that sends them
    /// (`Session::agree_head_marks`), a yellow "!" over an NPC with a quest
    /// the player may take now and a "?" over one where a quest can be moved
    /// on now, above its name; off, or on any other server, none. On by
    /// default. (The map's quest marks are `quest_markers`, the Quest
    /// Helper's.)
    pub head_marks: bool,
    /// Target Level (Extended > UI > Name Plates; Live petition 5130, the owner
    /// 2026-11-15: "yes lets allow"): on a server that offers it
    /// (`Session::con_level_offer`, go-eqoa-server's 0x7E70), the target's
    /// level after "Target" over its name in the target box; off, or on any
    /// other server, the box the game's. On by default.
    pub target_level: bool,
    /// Target of Target (Extended > UI > HUD Extras), off by default.
    pub target_of_target_bar: bool,
    /// Power Bars (Extended > UI > HUD; the server owner's of 2026-11-12, "lets
    /// add power bars to group/raid display"): a thin blue bar of each member's
    /// power under its health in the group's bars (a server's others' power,
    /// `Session::agree_power_bars`: go-eqoa-server's 0x7E01/0x7E02, players and
    /// mercs, and the pet's under its bar) and in the raid list's rows (0x7E1A's
    /// power, which the roster has always carried). Off, or on a server that
    /// sends none, the game's bars. On by default.
    pub power_bars: bool,
    /// Health Numbers (Extended > UI > Group & Raid; Live petition 5393,
    /// Spoony: "add the option to overlay health as a number, or percentage,
    /// over party bars. Including pets."): each group member's, the pet's and
    /// the target's health as a percentage over its gauge, and in the raid
    /// list's rows at the right of the name (`hud::health_percent`). A share
    /// of 255 is all the client knows of another's health, so a percentage, no
    /// invented points; a member whose health is not known shows none. Off by
    /// default; a server that turns Power Bars off turns this off with it.
    pub health_numbers: bool,
    /// Raid Mercenaries (Extended > Mercenaries > Visibility; the owner, 2026-11-13:
    /// "lets hide mercs from raid group display"): false, Hidden (the
    /// default), the raid list draws its players' rows alone; true, Shown, the
    /// raid's mercs' rows too, each with its coin (`raidlist::row_role`), as
    /// go-eqoa-server's roster sends them (0x7E1A's kind byte). Hidden, L1's
    /// group cycle passes the other groups' mercs by too (2026-12-08), but
    /// keeps the player's own group's merc; either way a merc is targeted by
    /// a click in the world or on its row.
    pub raid_mercs: bool,
    /// Loading Tips (`tips`; a GM's petition 1778): a tip
    /// line on every loading screen. On by default.
    pub loading_tips: bool,
    /// Point Popups (Extended > HUD > Status Windows; Heirloom petition 4583,
    /// Cucumber: "The ability to toggle pop ups for Class mastery
    /// points/Training Points"): the window the game opens for each training
    /// point (0x0036) and mastery point earned. Off, the same words in the
    /// chat, with the sound. On by default, the game's.
    pub point_popups: bool,
    /// Number Colors (`numcolor`; the server owner's of 2026-11-09: "we can add
    /// the number colors to extended menu"): each row's colour for the floating
    /// numbers of the player's own figures and its pet's, by what made them, on a
    /// server that says so (go-eqoa-server's tags), in `numcolor::ROWS`' order:
    /// 0 Default (the game's own colour), else `numcolor::PALETTE[n - 1]`. Every
    /// row Default by default but the merc's two (Merc Colors, petition 1613:
    /// `numcolor::DEFAULTS`), so only a merc's numbers change until one is
    /// chosen.
    pub number_colors: [crate::numcolor::Choice; crate::numcolor::ROWS],
    /// The floating numbers' sizes (`numsize`; Heirloom petition 3807, jibrish,
    /// 2026-12-01: damage and healing, "both outbound and inbound"), in percent
    /// of the game's, in `numsize::ROWS`' order. 100 by default.
    pub number_sizes: [u8; crate::numsize::ROWS],
    /// Combat Text (`damage::Layout`; jibrish, 2026-12-11): the game's numbers
    /// over creatures, or Split Rows beside the player. Classic by default.
    pub combat_text: crate::damage::Layout,
    /// DPS Meter (`dpsmeter`; the server owner's of 2026-11-10: "lets add dps
    /// meters, will work solo, group, raid"): the HUD's damage meter of the
    /// player's group, where the server keeps one (go-eqoa-server's offer,
    /// `Session::agree_dps_meter`); off, none, and the server asked for none, as
    /// the game has none. Off by default: a panel over the world's right side.
    pub dps_meter: bool,
    /// DPS Meter Shows: the fight (under way, or the last) or Overall, every
    /// fight since the login; a click on the panel's title or `/dps` turns it.
    pub dps_view: crate::dpsmeter::View,
    /// DPS Meter Columns (Heirloom petition 3030): the DPS alone (the
    /// default), with the HPS, or with the HPS and the power given a second, on
    /// a server that counts them (layout 2).
    pub dps_columns: crate::dpsmeter::Columns,
    /// DPS Meter Sort: what the lines are ranked and the bars drawn by, one
    /// of the columns shown (damage by default).
    pub dps_sort: crate::dpsmeter::Metric,
    pub dps_hide_mercenary: bool,
    /// Mercs as Own Rows (Heirloom petition 3136): each merc a row of its own
    /// on the DPS meter (a server of layout 5), not a share of its owner's.
    /// Off by default.
    pub dps_merc_rows: bool,
    /// DPS Meter Lines (Heirloom petition 3397): the most rows the panel
    /// shows, 0 (All, the default) as many as fit (`dpsmeter::LINES`).
    pub dps_lines: usize,
    /// Faction Tracker (`factiontrack`, Heirloom petition 3216): one faction's
    /// standing on the HUD, the one picked in the faction window or by `/track
    /// faction` (kept by name a character, `factiontrack::FILE`), where the
    /// server offers it. Off by default; picking a faction turns it on.
    pub faction_track: bool,
    /// Faction Tracker Shows: its standing as a number, a bar, or both (the
    /// default).
    pub faction_track_style: crate::factiontrack::Style,
    /// Item Links (`itemlink`; a GM's petition 1463: "This should be
    /// off by default for ps2 players and a toggle option. If toggled off for
    /// players, they should just see a plain text item name if linked"): links
    /// made from the inventory, drawn and opened in the chat box, on a server
    /// that offers them (`Session::agree_item_links`); off, none, and the server
    /// sends the plain names a PS2 is sent. On by default.
    pub item_links: bool,
    /// Auto-Cast (`autocast`; the server owner's of 2026-11-11: "lets add
    /// auto-cast to abilities to fire off cooldown/timer/buff gone/pet's die
    /// similar to the mercs"): the quick bars' slots marked auto used by the
    /// client itself; off, none is, whatever is marked. On by default: no slot
    /// is auto until the player marks one.
    pub auto_cast: bool,
    /// Auto Target (`autocast`, the same day's "also auto targeting"): with no
    /// target or a dead one, the nearest creature fighting the player (else
    /// its pet or group) targeted. Off by default.
    pub auto_target: bool,
    /// Auto-Cast Group Heals (Heirloom petition 3915, Mightyeagle: a cleric's
    /// auto Celestial Healing never fired for the group; the server owner's
    /// call of 2026-12-03): an auto heal cast at a target goes to the lowest of
    /// the player, its group and its mercs below half health, for a cleric, a
    /// druid or a shaman (`autocast::heals_group`; every other class keeps its
    /// heals its own). On by default.
    pub auto_heal_group: bool,
    /// Auto Target Swap (Heirloom petition 3921, Abe: "Auto-target doesn't
    /// swap to hostile attacking me if I was currently targetting merc"; the
    /// server owner's call of 2026-12-03): with Auto Target on, a friendly
    /// target (a merc, a group member, a friendly NPC) is left for the nearest
    /// creature hitting the player. Off by default: a healer keeps its friend.
    pub auto_target_swap: bool,
    /// Auto-Cast Take Turns (Heirloom petition 4909, Perdition: Goad on slot
    /// 14 never fired behind four quicker taunts; petition 4910, Spelle: "I
    /// like that my later autocasts dont go off if I have an earlier one pop
    /// recast"): with it on, the ready auto attacks take turns, the one sent
    /// longest ago first (`autocast::AutoCast::choose`). Off by default: the
    /// bars' order, the first ready slot first.
    pub auto_take_turns: bool,
    /// The Music Player (the owner, 2026-12-19, `jukebox`): the track last
    /// chosen, its place in the disc's list (kept only past the first);
    /// Shuffle (kept only when on); Repeat, `jukebox::REPEAT_ALL` (the
    /// default), `REPEAT_ONE` or `REPEAT_OFF` (kept only when not All).
    pub music_track: u8,
    pub music_shuffle: bool,
    pub music_repeat: u8,
    /// Mouseover Casting (Heirloom petition 2960): in the PC interface, a heal,
    /// buff or friend's utility spell (petition 3350) cast at a target goes to the friend under the mouse (the
    /// player's pet, group or their mercs) without targeting it: Mouseover
    /// First, or Target First (only when the target is no friend). Off by
    /// default (`Play::mouseover_target`). A server that turns auto-cast off
    /// (`qol::AUTO_CAST`) turns this off with it.
    pub mouseover_cast: MouseoverCast,
    /// Inventory Style (Heirloom petition 3118, Mythilles: "The inventory
    /// system is just awful. A huge list and you cannot compare gear. A bag
    /// system more like EQ or a typical MMO would be preferred"): the game's
    /// tabbed list (Retail List, the default) or the pack as a grid of its
    /// icons (Bags, `bags`), with the same actions.
    pub inventory_bags: bool,
    /// Bag Sort: the order the Bags grid lays the pack out in (`bags::Sort`).
    pub bag_sort: crate::bags::Sort,
    /// Bank Sort (petition 3843): the order the bank's Bags grid lays the
    /// bank out in (`bank::Sort`), turned by its own Sort button.
    pub bank_sort: crate::bank::Sort,
    /// Compare Gear (petition 3118): an equippable item beside what it would
    /// replace (`compare`): in the Bags grid only (the default), with the
    /// Retail List too, or never.
    pub compare_gear: CompareGear,
    /// Weapon Swap Back (a GM, 2026-11-16, work board 1581): a weapon set
    /// used from the HUD asks the server to put back what it took off when
    /// pressed again (0x0022's swap-back byte, `gear::use_message`). Off by
    /// default.
    pub weapon_swap_back: bool,
    /// Were Form Armor (petition 7319): a were form drawn wearing the armour,
    /// robe and cape its character wears; off, as the game is remembered to
    /// draw it (Live petition 5988, `racebody::drawn_bare`).
    pub were_form_armor: bool,
    /// Auto Weapon Swap (jibrish, 2026-12-07: "automatically equip a weapon of
    /// the type required by the ability, if its on one of their ... equipment
    /// hot bars"): an ability used asks the server to take up the first weapon
    /// set that holds the weapon it needs when the hands do not (0x0032's Auto
    /// Weapon Swap byte, `Play::use_skill_tail`; go-eqoa-server's `gearauto.go`).
    /// Off by default.
    pub auto_weapon_swap: bool,
    /// Auto Loot (Heirloom petition 3008, Cucumber: "when you open the loot
    /// window and auto loot is selected it auto loots everything. Probably
    /// have it not auto loot NO TRADE stuff"): a corpse opened takes each of
    /// its items but the NO TRADE ones (and a Lore one already held) with the
    /// window's own take, one `LootOne` an item (`loot::auto_takes`). Off by
    /// default. A server that turns auto-cast off (`qol::AUTO_CAST`: the
    /// game's own UI, an [OG] account) turns this off with it.
    pub auto_loot: bool,
    /// Attack With Abilities (Heirloom petition 3015, Cucumber: "an option
    /// that if you use an attack skill as tank/melee, it auto starts your
    /// regular attack/auto attack"): an attack ability (`autocast::Kind::
    /// Attack` at a target: a taunt, a kick, a bash, a strike, a nuke) the
    /// server takes (its lockout, 0x00CD) on a hostile target starts the
    /// auto-attack as the attack button does (`Play::attack_with_ability`).
    /// Off by default. A server that turns auto-cast off (`qol::AUTO_CAST`)
    /// turns this off with it.
    pub attack_abilities: bool,
    /// Chat Always Shown (a player's ticket 1914: "allows your chat box to stay
    /// fully visible without auto collapse"): the chat box open at its five
    /// rows with the last lines in it, never sliding away (`chat::WndChat::
    /// always`). Off by default, the game's box.
    pub chat_always: bool,
    /// Own Name Plate (Heirloom petition 3081: "see my own nameplate as an
    /// on/off option"): the player's name over its own character, drawn as
    /// the others' plates are (`Play::plates`). Off by default: the game
    /// draws none.
    pub own_plate: bool,
    /// Mercenary Names (Mercenaries > Visibility): whose mercs' plates are drawn
    /// (`Play::plates`): every one's (the default), the player's own only, or
    /// none.
    pub merc_names: MercNames,
    /// Extended > Mercenaries > Visibility (jibrish, 2026-12-09: "toggle
    /// visibility of other peoples, group, raid mercenary's"): whether the
    /// mercs of each kind are drawn in the world (`Play::merc_hidden`):
    /// others' (hired by no one in the player's group or raid), the group's
    /// and the raid's other groups'; the player's own merc is always drawn.
    /// Others' is go-eqoa-server's /hide mercs (`Play::agree_hide_mercs`),
    /// Hidden by default as the server has it (the owner, 2026-11-13: "lets
    /// make /hidemerc on by default"); the group's and the raid's Shown.
    pub merc_others: bool,
    pub merc_group: bool,
    pub merc_raid: bool,
    /// Coach Talk on Arrival (Heirloom petition 3091): set down by a coach,
    /// the player talks to the coachman there at once, his menu open
    /// (`Play::coach_talk_frame`). Off by default; the server's
    /// `qol::AUTO_CAST` (the client's automation) turns it off.
    pub coach_talk: bool,
    /// Strafe Speed (Live petition 5633: "a way to increase strafe speed? It
    /// is super slow"): Retail, the game's sidestep at the walk's pace unless
    /// running forward too; Match Forward (true), a sidestep at the pace
    /// forward would go (`walker::move_stick_matched`). Off by default; the
    /// server's `qol::AUTO_CAST` turns it off with the automation.
    pub strafe_match: bool,
    /// Stick Dead Zone (petition 7358, a stick that drifts): the percent of a
    /// controller stick's travel ignored, one of `input::DEAD_ZONES`; 0 the
    /// client's own (`input::STICK_DEAD_ZONE`).
    pub stick_dead_zone: u8,
    /// Minimap Colors (Heirloom petition 3092, `minimapcolor`): each role's
    /// square colour, `numcolor::PALETTE`'s place from 1, 0 the name's
    /// colour; `minimapcolor::DEFAULTS` until chosen.
    pub minimap_colors: [crate::numcolor::Choice; crate::minimapcolor::ROLES],
    /// Spell Merchants Shown: All (false) or My Class (true), the others'
    /// squares the Merchants' colour.
    pub minimap_spells_mine: bool,
    /// Interface sizes and chat background opacity, in percent of the original
    /// sizes and of full opacity. Chat height is a count of visible rows.
    pub hud_scale: u8,
    pub nameplate_scale: u8,
    /// The Controller interface's HUD Scale (petition 2912: "adjust the size
    /// of the user interface, such as scaling it down by 50% or so ... but
    /// not necessarily have to hide the UI"), in percent, `HUD_SCALE_MIN` to
    /// `HUD_SCALE_MAX`: what `display_ui` gives as `hud_scale` there, each
    /// piece scaled about its own corner (`hudlayout::scale`). Its own key,
    /// not `hud_scale`, which an older settings file may hold from before
    /// the two interfaces and which stays the PC's. 100 by default: the
    /// game's HUD, every quad where it was.
    pub controller_hud_scale: u8,
    /// The Controller interface's Nameplate Size (petition 2908, the owner's
    /// of 2026-11-24: in both interfaces), in percent, `NAMEPLATE_MIN` to
    /// 200: what `display_ui` gives as `nameplate_scale` there. Its own key,
    /// as `controller_hud_scale`: an older file's `nameplate_scale` stays the
    /// PC's. 100 by default, the game's plates.
    pub controller_nameplate_scale: u8,
    pub chat_width: u8,
    pub chat_rows: u8,
    /// Chat Text Size (the client's own): the chat windows' text height in
    /// frame pixels, `CHAT_TEXT_MIN` to `CHAT_TEXT_MAX` a step of one,
    /// `CHAT_TEXT_GAME` (the game's font as it is) by default. One size for
    /// every chat window, Main and the detached tabs, in both interfaces.
    pub chat_text_size: u8,
    /// Hotkey Label Size % (Heirloom petition 2945: "The hotkey label for the
    /// spells/spellbar are quite large compared to the icons. Could the
    /// size/scale be an option"): the most of the font the PC bars' key names
    /// are drawn at, 40 to 100, 100 (as large as fits) by default.
    pub hotkey_label_scale: u8,
    pub chat_opacity: u8,
    /// PC chat idle fade delay in seconds; zero leaves chat visible.
    pub chat_fade_seconds: u8,
    /// Let newly received chat wake its PC pane; otherwise only interaction does.
    pub chat_wake_on_message: bool,
    /// Wake on New Chat's Any Tab (Heirloom petition 2953: "chat 'wakes up'
    /// when any tab gets a new entry ... Make it wake only when the active
    /// tab gets a new entry"): off, a line for a tab not shown marks the tab
    /// and wakes nothing; on, it wakes Main as it did before.
    pub chat_wake_any_tab: bool,
    /// Inline Keyboard Chat: on a computer Enter types into the chat box
    /// itself, the HUD kept (on by default since Heirloom petition 2943: "if
    /// I press Enter most of my UI disappears. I am in the PC mode"); off,
    /// the game's Text Entry window, which hides the HUD as a console did.
    /// The Controller interface keeps the game's window either way.
    pub inline_chat: bool,
    /// R2 Channel Switch (the server owner, 2026-11-18: "for switching chat
    /// channels hold r2 then dpad left/right can switch channels if players
    /// have that on"): with R2 held (the chat box's history, mode 33) left
    /// and right step the channel plain text goes to (Say, Group, Shout,
    /// Guild) instead of walking the item links (`Play::chat_channel_step`).
    /// Off by default, the game's R2.
    pub r2_channels: bool,
    /// Hold to Scroll (Heirloom petition 4830, the owner's yes of 2026-12-17,
    /// off by default): a direction held on a controller keeps walking the
    /// ability bar (`Play::bar_hold_tick`); the game moves once a press.
    pub hold_scroll: bool,
    /// Stacked Spell Bars (a player's ticket 1913): on a computer, the ability
    /// bars shown (two, or Ability Bars' three or four) drawn as rows of five
    /// above the chat box at 95%, as Spell Bar Layout stands them, with no
    /// name bar, each slot a key of its own on the Controls page
    /// (`hudmenu::Stacked`, `binds`' bar rows). Off by default, the game's
    /// carousel; a controller or a touch screen keeps the carousel.
    pub stacked_bars: bool,
    pub second_item_bar: bool,
    /// Spell Bar Opacity (a player's ticket 1953: "the horizontal spell bars need
    /// opacity as a setting for the non spell icon portion of the bar"): the
    /// stacked bars' cell frames drawn at this percent (0 to 100 in tens), the
    /// icons always whole (`hudmenu::HudMenus::draw_stacked`). 100 by default,
    /// the frames as before.
    pub spell_bar_opacity: u8,
    /// Slot Highlight (petition 7366, "Yellow is kinda hard to see
    /// sometimes"): the colour of the outline round the chosen slot of the
    /// Stacked Spell Bars and the Utility Bars, `numcolor::PALETTE`'s place
    /// from 1, 0 the gold it always was (`hudmenu::SLOT_GOLD`).
    pub slot_highlight: crate::numcolor::Choice,
    /// Spell Bar Layout (the server owner, 2026-11-18: "When players turn on
    /// 4 they need to be able to stack 4 spell bars, or 2 columns of 2, side
    /// by side"): with Ability Bars at 3 or 4, the stacked bars in one column
    /// (Stacked, the default) or columns of two side by side
    /// (`hudmenu::Layout`, `hudmenu::HudMenus::draw_stacked`).
    pub spell_bar_layout: crate::hudmenu::Layout,
    /// Utility Bar Layout (the server owner, 2026-11-18: "They can go in the
    /// upper left, side by side vertical, or down below and the player
    /// decides"): where the item quick slots and the weapon sets stand while
    /// the spell bars are stacked, Upper Left (the default) or Below
    /// (`hudmenu::UtilityLayout`, `hudmenu::HudMenus::draw_utility`).
    pub utility_layout: crate::hudmenu::UtilityLayout,
    /// Chat Tabs (a player's ticket 1951): which of the chat box's tabs each
    /// kind of line goes to (`chat::Kind`, by its index): 0 the box's own,
    /// Main; 1 to 4 a tab of its own, which exists while a kind goes to it and
    /// whose lines Main no longer shows. Every kind Main's by default but LFG,
    /// tab 4's (`chat::ROUTES`), which alone may be closed (`chat::LFG_CLOSED`).
    pub chat_tabs: [u8; crate::chat::KINDS],
    /// The tabs' names (`/tabname`), eight characters at most, NUL past the
    /// end; none, the tab is called after the first kind that goes to it.
    pub chat_tab_names: [[char; crate::chat::TAB_NAME_MOST]; crate::chat::TABS],
    /// Pets Pass Through (Thorinoak's ticket 1977, "can we make pets auto
    /// ignored, the clipping on them is terrible"): a pet's or a merc's
    /// (a player's side's: the plate colour 3) capsule collides with no one, as
    /// an ignored player's (`Play::place_actors`). On by default; off, the
    /// game's: every creature is solid.
    pub pets_pass: bool,
    /// Walk Through Players outside heroic raid instances. Inside one the
    /// server's raid state takes precedence without changing this preference.
    pub players_pass: bool,
    /// Same Shortcuts on Every Character (Piedpiper's ticket 1987): the
    /// quick-chat menus (L2's, `quickchat`) kept for the account, every
    /// character of it given them at its world entry, an edit on any kept
    /// for all (`Play::sync_shortcuts`); turned on, the character in the
    /// world gives the account its menus once. Off by default, the game's:
    /// each character its own, as the server keeps them.
    pub shared_shortcuts: bool,
    /// Auto Save Options (a player's ticket 2002: "A toggle that autosaves
    /// changes to your options instead of having to go back to the 'Save
    /// Changes'"): every step back in the Options window keeps what was
    /// changed as Save Changes keeps it, and Triangle on its menu saves
    /// instead of putting the settings back (`options::WndOptions::keep`).
    /// Off by default, the game's: only Save Changes keeps them.
    pub auto_save: bool,
    /// Profanity Filter (a GM's petition 1490: "Under options then
    /// interface add an option to turn the profanity filter on or off"): the
    /// server's filter of what this player hears, told to a server that asks
    /// for it (`Session::agree_profanity_filter`, go-eqoa-server's 0x7E60);
    /// High by default, as the game has it at every login. Options >
    /// Interface. Three tiers since a GM's petition 1625: Off,
    /// Medium (only racial slurs) and High (every word, the old On).
    pub profanity_filter: Profanity,
    /// Mercenary Numbers (jibrish, 2026-11-28: a toggle "to display mercenary
    /// damage and healing numbers on your screen or not"): the floating
    /// numbers mercenaries make; off, they are not drawn and nothing else
    /// changes (the DPS meter, the fight). Options > Game, under Damage
    /// Numbers, on a server with mercenaries. On by default.
    pub merc_numbers: bool,
    /// Map (the user, 2026-11-09: "also add the map and quest helper we had
    /// in a former update"; on by default): the client's own map (M, the
    /// compass's click, `map`), the minimap, the waypoints on the compass and
    /// the group's waypoint said in its chat; off, none of them, as the game
    /// has none (M does nothing, the compass is the game's, a group line is a
    /// chat line, nothing is built or kept, the community's marks are not
    /// asked for). Its own parts under it: Minimap (N turns it too), Map
    /// Markers (the map's X or ○) and the town names (the map's T or Select).
    pub map: bool,
    /// Minimap (on by default): the map's pictures round the player under
    /// the quick menus' name plate (`map::mini`); off, none.
    pub minimap: bool,
    /// Map and Minimap on a server with the game's own UI (`qol::MAP`: the
    /// Vanilla Test server; the owner, 2026-11-18: "minimap and map can work
    /// but make it toggled off by default in extended"): off until the
    /// player turns them on there, kept apart from `map` and `minimap`, which
    /// every other server reads.
    pub map_here: bool,
    pub minimap_here: bool,
    /// Item Links on such a server (`qol::ITEM_LINKS`; the owner, 2026-11-18:
    /// "for item links they can be on in vanilla test but they are toggled
    /// off by default"): off until turned on there, apart from `item_links`.
    pub item_links_here: bool,
    /// Minimap Scroll Frame (the owner, 2026-11-13: "make the minimap have
    /// the borders like the spell bar the scroll, with the rollers on top and
    /// bottom"; on by default): the minimap framed as the quick menu's
    /// scroll, its parchment round the pictures and a roller across its top
    /// and its bottom (`map::mini::draw_scroll`); off, the window's frame it
    /// had before.
    pub minimap_scroll: bool,
    /// Group Finder Button (the owner, 2026-12-28: "add a toggle to hide it";
    /// on by default): the group finder's icon in the minimap's corner
    /// (`groupfinder::draw_icon`). Off, Community > Group Finder still opens it.
    pub finder_button: bool,
    /// EQOA Button (jibrish, 2027-01-01; on by default): the PC interface's button for
    /// everything and the slots beside it (`eqoamenu`), and what the slots hold. Off,
    /// neither is there; the panel's own key still opens it.
    pub eqoa_button: bool,
    pub eqoa_slots: crate::eqoamenu::Slots,
    /// Map Pointer (petition 1848; the owner: "add as a toggle"): what the
    /// player's dart on the minimap and the map turns with, Facing (the way
    /// the character faces, as it always was; the default) or Camera (the
    /// way the camera looks, as the compass turns): `map::Pointer`.
    pub map_pointer: crate::map::Pointer,
    /// Map Markers: on, the map (M) marks EQOA-Data's XP camps and every
    /// coach (`map::markers`), each with a card of what it is under the
    /// pointer (the user, F3 pass 18: "mark popular xp camps on map with an XP
    /// icon", "also add all coaches to the map"); off, the map shows neither.
    /// The map's own key (X, ○) turns it too.
    pub map_markers: bool,
    /// Town names on the map (the user, F3 pass 18: "add town names to the
    /// map too", `map::markers`): the map's own key (T, Select) turns them,
    /// kept as Map Markers is; on by default.
    pub map_towns: bool,
    /// The map's own switches (Jibrish, 2027-01-01, "perhaps better filters"),
    /// turned on the map itself: the quests to take (a quest already taken is
    /// never hidden by them), the camps, the coaches and ports, the players'
    /// tips, and the list beside the map; on by default.
    pub map_new_quests: bool,
    pub map_camps: bool,
    pub map_travel: bool,
    pub map_tips: bool,
    pub map_list: bool,
    /// The map's camps of every level, in place of those near the player's;
    /// off by default.
    pub map_all_levels: bool,
    /// Town Map First (Live petition 5650: "pressing M in a city should open
    /// that city's map"): M inside a town (`map::places::town_at`) opens the
    /// map close in on the town, the world's view a press of M (✕ on a pad)
    /// away; on by default. Off, M opens the world's view as it did.
    pub town_map: bool,
    /// Quest Helper (the user, 2026-11-09; on by default): the quest marks on
    /// the map and the minimap (a "!" at each giver of a quest the player may
    /// take, a "?" where a step is to be done) and the quest tracker on the
    /// HUD, from a server that sends them (`net::session::OP_QUEST_MARKERS`,
    /// `OP_QUEST_PROGRESS`: go-eqoa-server), else the client's own guide's
    /// (`questguide`: the reference server sends no such thing); off, none, the server
    /// asked for none and the guide not run, as the game has none.
    pub quest_helper: bool,
    /// Quest Markers (under the Quest Helper, on by default): the map's and
    /// the minimap's quest marks; the map's own key (J, R3) turns it.
    pub quest_markers: bool,
    /// The map's quest filter (its Quests list, `map::quests::Filter`; every
    /// quest by default), told to a server that takes one; kept as
    /// `quest_filter=<key>` when not every quest.
    pub quest_filter: crate::map::quests::Filter,
    /// Quest Tracker (under the Quest Helper, on by default): the HUD's list
    /// of the quests under way under the minimap, each step's objectives
    /// counted ("Bat Eye 0/3"); off, none.
    pub quest_tracker: bool,
    /// Art: Frontiers' (the disc the game runs off), or the 2002 disc's
    /// (`era`, F9)
    pub art: esf::Era,
    /// Item Art: the disc armour, robes, helms and item icons are off
    /// (`era::dress`), None (the default) as Art has everything; kept as
    /// `item_art=frontiers` or `item_art=2002`
    pub item_art: Option<esf::Era>,
    /// VSync, natively (F3 20261024-065802: tearing): on, a frame is shown
    /// only at the display's refresh (`wgpu::PresentMode::Fifo`), so none
    /// tears; off, at once (`Immediate` where the surface has it, else
    /// `Mailbox`), and with Frame Rate the display's the loop keeps to the
    /// display's refresh itself (`frame_wait`). A page's frames are the
    /// browser's to pace: there it is always on.
    pub vsync: bool,
    /// Shouts heard: the game's Restore Shouts (true) and Ignore Shouts
    /// (false), the quick chat's (DoAction 0x0B030003, `SendFlag`), kept by
    /// the client as soon as they are chosen (`set_shouts`; the game keeps
    /// none, and the server forgets at the next login): ignored, the server
    /// is told again at each login (`Play::tell_shouts`) and any shout it
    /// still sends is dropped (`chat::is_shout`). Each window its own.
    pub shouts: bool,
    /// The guild's chat heard: the game's Restore Guild (true) and Ignore
    /// Guild (false), the quick chat's and the start menu's (0x0B05100C, Live
    /// petition 7671), kept as `shouts` is and told at each login
    /// (`Play::tell_guild_chat`); what the guild says all the same is dropped.
    pub guild_chat: bool,
    /// Update Notices, one setting for every window: on, the game tells the
    /// player in a notice at the top of the screen once a newer build is in
    /// place, Restart now or Later (`update::Offer`); off, it never does, and
    /// the newer build starts the next time the game does (`update`'s check
    /// before the title, as ever). A page's Reload notice the same
    /// (`web/main.js`).
    pub update_notices: bool,
    /// Language, one for every window: its code (`lang::LANGUAGES`), "en" the
    /// game's own words. Taken as the client starts (`language::start`).
    pub language: &'static str,
    /// Auto Download, one for every window: a start in a language looks for
    /// its file, or a newer one (`langpack::open`). Off, only a pick does.
    pub language_auto: bool,
    /// Mipmaps: on, the textures' mip levels sampled as the GS samples them
    /// (`render::gs_lod_k`: the level by depth, blended), which is how the
    /// game is drawn; off, every texel off the base level, sharper and
    /// shimmering in the distance (`render::set_mipmaps`).
    pub mipmaps: bool,
    /// Flora: the share of the radial flora the game grows round the camera
    /// out of each zone's tables (`vi::flora`, `flora`) that is drawn, 0 to
    /// 100 in tens (`SHARE_STEP`): 100, the game's, every plant as it is
    /// drawn; below, each plant kept or not by where it stands
    /// (`flora::kept`), the same ones at every frame; 0, none (the owner's
    /// of 2026-11-15: a slider "like we have a slider for fog"; On or Off
    /// before).
    pub flora: u8,
    /// Shadows: on, the characters' blob shadows as the game draws them
    /// (`vi::shadow`, `shadows`: within 50 of the eye, on the ground and the
    /// props under each); off, none.
    pub shadows: bool,
    /// Feet on Slopes: on (the owner's of 2026-11-26, "on by default, because it
    /// is a bug"), a biped's legs fitted to the ground under each foot as drawn
    /// (`feet`); off, the game's: the body on the one floor point under it, the
    /// uphill foot in the hill.
    pub feet_on_slopes: bool,
    /// Footprints (the owner's of 2026-12-16, off by default): prints in sand
    /// and snow where the characters near walk (`footprints`).
    pub footprints: bool,
    /// HD Map (Heirloom 4576: the map grainy on a 3440x1440 screen): each
    /// zone's map picture drawn and kept at twice the detail (`map::cells`
    /// TILE_HD), off by default; from the next world's map.
    pub map_hd: bool,
    /// Environment: how much of the effect volumes placed in the world
    /// (ground fog, dust, falling leaves, light shafts, the flocks of birds:
    /// `fx`) is drawn, 0 to 100 in tens: 100, the game's, as it draws them;
    /// below, their fans that much as opaque and that share of a flock's
    /// birds (`fx::Fx::frame`); 0, none (On or Off before 2026-11-15).
    pub environment: u8,
    /// Weather (2026-11-15, with Flora's and Environment's sliders): the share
    /// of the rain's and the snow's drops drawn, and the splashes that much
    /// as bright, 0 to 100 in tens (`weather::Weather::render`); 100, the
    /// game's. The weather itself (its sky, its sound, its lightning) is the
    /// server's as ever.
    pub weather: u8,
    /// Foliage Density (Heirloom petition 3197, 2026-11-26): 1, Retail, the
    /// radial flora as the game grows it; 2 or 3, the game's plants and as
    /// many again a pass more, grown by the same rule off seeds of their own
    /// (`vi::flora::System::density`), and that many more drawn.
    pub foliage_density: u8,
    /// Foliage Reacts (petition 3197): off, the game's still plants; on, the
    /// plants round a player or a creature lean away from it and ease back
    /// once it has passed (`flora::React`).
    pub foliage_reacts: bool,
    /// Improved Water (the owner's, 2026-12-07; Graphics > World): off, the
    /// game's water; on, its surfaces rippled, glinting, reflecting the sky
    /// and what stands by them, and fading at the shore (`render::water`,
    /// `water_surfaces`). Off by default.
    pub improved_water: bool,
    /// Character Reflections (the owner's, 2026-12-08; Graphics > World, with
    /// Improved Water): off, Improved Water as it was; on, its water shaded
    /// as real-time water usually is (one reflection, of the sky, the scene
    /// and the characters near the water, weighed by the angle alone and laid
    /// over the light through the water; the ripples distort it), the
    /// characters near the water at the player drawn mirrored under its plane
    /// for it (`render::Renderer::set_character_reflections`). Off by default;
    /// natively only (a page draws Improved Water as before).
    pub character_reflections: bool,
    /// Improved Sky (the owner's, 2026-12-08; Graphics > World): off, the
    /// game's sky; on, the game's sky shaded: deeper overhead and paler by
    /// the horizon, warmer low on the sun's side at sunrise and sunset, the
    /// distance fog in the sky's colour by the horizon, a nearer layer of the
    /// dome's own clouds, and by night more stars, a halo round the moon and
    /// a faint band of far stars (`render::skyglow`, `sky::improved`). Its
    /// textures, colours, sun, moon and stars stay the game's. Off by default.
    pub improved_sky: bool,
    /// Foliage Distance (Heirloom petition 3356, 2026-11-27): 100, Retail,
    /// the game's 40 units round the camera; 150, 200 or 300 (one of
    /// `FOLIAGE_DISTANCES`), the plants drawn that many times as far, the
    /// field growing in over its outer quarter (`vi::flora::System::distance`),
    /// held to `foliage_distance_most` on a page and a phone.
    pub foliage_distance: u16,
    /// World Distance (jibrish, 2026-12-08: "the world itself kinda loads in
    /// at a visible distance on my settings, i'd like to increase it - the
    /// floor, the trees etc"; Graphics > World): 100, Retail, the game's
    /// radii, a zone (its ground and everything placed on it, the trees, the
    /// rocks, the buildings) drawn once its bounds come within 900 of the
    /// player; 150, 200 or 300 (one of `WORLD_DISTANCES`), that many times as
    /// far (`stream::Streamer::update`), held to `world_distance_most` on a
    /// page and a phone. Seen past the fog with Fog turned down (`fog`).
    pub world_distance: u16,
    /// Master Volume (Heirloom petition 3261: "the game's sound is loud even
    /// at the lowest setting"): the whole output, in percent of the game's,
    /// one of `MASTER_VOLUMES` (`audio::set_master`); 100, the game's.
    pub master_volume: u8,
    /// Ground Fog: PS2, the effect volumes' fog blended as the GS blends it
    /// into the PS2's 16-bit frame, dithered and cut to five bits a channel
    /// (`render::fog16`: a low, dim band, as the game shows it); Exact, blended
    /// at eight bits a channel (a brighter cloud). PS2 by default, the
    /// game's look (the user, 2026-10-30, named no default: flip it here).
    pub ps2_fog: bool,
    /// Particles: PS2, the particles of blend mode 3 (the Red Swarming
    /// Death's swarm, the flies and stench round the rotting, smoke) blended
    /// as the GS blends them into the PS2's 16-bit frame, dithered and cut to
    /// five bits a channel (`render::Renderer::set_ps2_particles`: many faint
    /// puffs stop short of their colour, each its own, as the game shows
    /// them); Exact, blended at eight bits a channel (they pile up into a
    /// darker mass). PS2 by default, the game's look, as Ground Fog's. Both
    /// average the dither's four entries, as a television showed them: no
    /// pattern of columns on the screen (`render::fog16`, 2026-12-08).
    pub ps2_particles: bool,
    /// Spell Effects (Extended > Graphics > Lighting, jibrish 2026-12-06:
    /// "make this adjustable ... default PC is 64 but they can turn it down to
    /// 24 and maybe increase it to 96"): how many spell visuals play at once,
    /// `SPELL_FX_GAME` (the PS2's own 24 playbacks and 2,000 particles, every
    /// one as the game plays it) to `SPELL_FX_MAX` in `SPELL_FX_STEP`s, the
    /// particles in step (`spells::particles_for`); above the PS2's the
    /// player's own come first (`spells::Spells::set_limit`), and a server
    /// that offers it is told (`Session::agree_spell_effects`) and may send
    /// more. `SPELL_FX_DEFAULT` by default.
    pub spell_effects: u8,
    /// Ambient Occlusion (the user's of 2026-11-08, "lets add ambient
    /// occlusion"): off, the picture as the game draws it; on, the opaque
    /// scene's creases, corners and contacts darkened per pixel
    /// (`render::ao`). Off by default.
    pub ambient_occlusion: bool,
    /// Texture Filtering (Extended > Graphics > Video; the owner's of
    /// 2026-12-07, "build all ... as optional toggles"): how many samples a
    /// texel of a surface seen at a slant takes along it, one of
    /// `render::ANISOTROPY_STEPS`; 1, Off (the GS's one), by default
    /// (`render::set_anisotropy`).
    pub texture_filtering: u8,
    /// Edge Smoothing (Video, the same day's): the scene's jagged edges
    /// smoothed in one pass a frame (`render::finish`). Off by default.
    pub edge_smoothing: bool,
    /// Glow (Lighting, the same day's): the scene's brightest pixels give
    /// off a soft light (`render::finish`): Off by default, Halo (round
    /// bright things, `glow=on`) or Full (over them too, as Glow was first
    /// made, `glow=full`).
    pub glow: render::finish::GlowLook,
    /// HDR Lighting (Lighting, the same day's): with Dynamic Lighting, its
    /// lights brighten a surface past its colour and the brightest pixels
    /// roll off softly (`render::set_hdr`). Off by default.
    pub hdr_lighting: bool,
    /// Optional relief and highlights from locally sampled textures.
    pub material_detail: bool,
    /// Each landscape effect can be changed after applying a graphics preset.
    pub terrain_blending: bool,
    pub procedural_grass: bool,
    pub wet_surfaces: bool,
    /// Advanced Weather (Extended > Graphics > Effects, 2026-12-26;
    /// `tempest`): 0 off, the game's fog and drops; 1 on, the storm on the
    /// ground and through the air; 2 Ultra, more of each.
    pub advanced_weather: u8,
    /// Underwater Life (Graphics > Effects, 2027-01-01; `sealife`): 0 off, the
    /// game's empty water; 1 light, fewer of them and not so far; 2 full.
    pub underwater_life: u8,
    /// Sun Shadows (Extended > Lighting, 2026-11-08): on, and with Dynamic
    /// Lighting on, the sun's light stopped by what stands between a surface
    /// and the sun, walls, roofs, trees, characters and hills casting
    /// shadows that move with the time of day (`render::sunshadow`); off, the
    /// sun lights through everything, as the PS2's. Off by default.
    pub sun_shadows: bool,
    /// Light Shadows (Extended > Lighting, 2026-11-09, the user's "sun
    /// shadows lets make all light sources act similar"): on, and with
    /// Dynamic Lighting on, the fires', the personal light's and the spells'
    /// light stopped by what stands between a surface and the light, as Sun
    /// Shadows stop the sun's (`render::lightshadow`); off, those lights
    /// light through everything. Off by default.
    pub light_shadows: bool,
    /// Ray Tracing (Extended > Lighting, 2026-12-07, the user's "build
    /// raytracing for EQOA and optimize it to reduce draw on GPU"): on, and
    /// with Sun Shadows and Dynamic Lighting on, on a graphics card that
    /// traces rays, the sun's shadows traced instead of drawn into a map
    /// (`render::rt`: no cascade drawn a frame); off, or on a card that
    /// cannot, the map as before. Off by default.
    pub ray_tracing: bool,
    /// Traced Light (Extended > Lighting, 2026-12-07, the user's "Make it
    /// happen" after the path-tracing look test): with Ray Tracing on, the
    /// light that fills a scene traced too (`render::rt::Gi`, `render::rtgi`):
    /// 1 Sky Light (the PS2's light kept, its painted part darkened where the
    /// sky is hidden), 2 Bounce Light (the PS2's light replaced by the sun,
    /// the sky and their bounce traced); 0 off, the default.
    pub traced_light: u8,
    /// Dark Places (Extended > Lighting, 2026-12-07, the user's "Can we add
    /// a toggle for both in game? Let the players choose", shown the look
    /// test's two ways): how Traced Light's Bounce Light draws the places the
    /// sky does not light (`render::rt::Dark`): 0 Painted Fill, the default
    /// (the PS2's painted light kept as a fill there, the lamps traced over
    /// it); 1 Torches Only (the lamps alone, stronger, the eye adjusting
    /// indoors). Sky Light keeps the painted light everywhere.
    pub dark_places: u8,
    /// Traced Reflections (Extended > Lighting, 2026-12-07): with Ray
    /// Tracing and Improved Water on, the water's reflection a ray through
    /// the world (`render::rt::reflect`, `waterrt.wgsl`) in place of its
    /// short one across the screen: what stands off the screen or behind
    /// something shows in it too. Off by default.
    pub traced_reflections: bool,
    /// Shadow Distance (Extended > Lighting, 2026-11-09, the user's "the light
    /// shadows need a slider to raise to a greater distance"): how far out
    /// Sun Shadows and Light Shadows reach, from the game's
    /// `SHADOW_DISTANCE_GAME` (Sun Shadows' 250 before the camera, 8 lights
    /// shadowed, 4 in a page and on Android) to `SHADOW_DISTANCE_MAX` (1000,
    /// every light Dynamic Lighting draws) in `SHADOW_DISTANCE_STEP`s
    /// (`render::Renderer::set_shadow_distance`).
    pub shadow_distance: u16,
    /// Field of View (Extended > Graphics > Video, Heirloom petition 3336,
    /// the owner's of 2026-11-27): the world's view up the picture's height in
    /// a 4:3 window, in degrees, `FOV_MIN` to `FOV_MAX` in `FOV_STEP`s; the
    /// game's `FOV_GAME` (`VICamera::Init`'s 55, `walker::FOV`) by default.
    /// Wider windows keep it up the height and see more at the sides (Hor+),
    /// narrower ones keep its width (`walker::projection_at`).
    pub fov: u8,
    /// Max Brightness (Extended > Graphics > Display, Heirloom ticket 4338,
    /// a player: "max nits brightness"): the world's white at this percent of
    /// the display's, `MAX_BRIGHTNESS_MIN` to `MAX_BRIGHTNESS_MAX`, every
    /// level scaled with it after Brightness's curve (`levels`). The client
    /// draws a standard (SDR) picture, so it cannot name nits: on an HDR
    /// display the display's SDR white (Windows' "SDR content brightness")
    /// is the 100, and this dims from there.
    pub max_brightness: u8,
    /// Saturation (Extended > Graphics > Display, Heirloom ticket 4338): the
    /// world's colours moved from their grey by this percent,
    /// `SATURATION_MIN` to `SATURATION_MAX` a point at a time
    /// (`render::curve::Curve::set_saturation`); 100 none.
    pub saturation: u8,
    /// Dynamic Lighting (the user's of 2026-11-08, phase 1): off, the
    /// PS2's, the strip programs' light per vertex with the personal light
    /// the one point light; on, the light per fragment and the scene's fires,
    /// placed lights, spells and glowing weapons lighting what is round them
    /// (`lights`, `render::lit`). Off by default.
    pub dynamic_lighting: bool,
    /// Personal Light (Extended > Graphics > Lighting & Shadows, 2026-12-08,
    /// players' tickets: "toggle the player's natural lantern light on and
    /// off", "blinding when in a snow biome"): on, the game's light round
    /// the player's own character (`vi::tod::PersonalLight`, the view's
    /// `point`) as ever; off, none, under every lighting (the PS2's, Dynamic
    /// Lighting, Traced Light), the other lights as they are
    /// (`Play::point_light`). On by default.
    pub personal_light: bool,
    /// Loading Screens: Longer, a long trip (Return Home, a coach, a port of
    /// 200 or more with zones a PS2 would read, another world) keeps the
    /// loading screen up at least a second, as a PS2's disc read would
    /// (`loading::FAR_HOLD_MS`, `loading::needs_read`); Instant,
    /// it comes down as soon as the place is in (the user, 2026-10-25: "so
    /// if players want the instant or the longer loading screens").
    pub loading_longer: bool,
    /// Text: how the game's font is drawn scaled to the window, wherever it
    /// is drawn (`render::ui::TextFilter`): Sharp, crisp, or Smooth, the
    /// PS2's own filtering (F3 20261024-200725: "smooth out the text as per
    /// live").
    pub text: render::ui::TextFilter,
    /// HUD: how the 2D layer's textures other than the fonts are drawn scaled
    /// to the window (`render::ui::HudFilter`): Nearest, as the GS samples
    /// them, by default (the user, 2026-10-28: "make nearest the default ...
    /// since there is a cost": the pregame's screens are this art from edge to
    /// edge, F3 20261027-213115); or Sharp, every texel as wide as every other,
    /// as Text's Sharp draws a font (the user, 2026-10-27: "add the sharp
    /// textures fix like sharp font").
    pub hud: render::ui::HudFilter,
    /// Output Device, natively (F3 20261024-201433: the game played into
    /// the system's default output, a television, while the player listened
    /// elsewhere): none, the system's default, followed when it changes; or
    /// a device by its name, the default while it is not connected
    /// (`audio::retarget`). Each window its own.
    pub output: Option<DeviceName>,
    /// Touch Stick Size and Touch Button Size: the touch screen's pad's
    /// sticks and buttons (`touch::layout`), each percent of the pad as it
    /// was, `TOUCH_SIZE_MIN` to `TOUCH_SIZE_MAX` in `TOUCH_SIZE_STEP`s, drawn
    /// larger than it was only as far as the window has room (a player,
    /// 2026-11-02: "Is there a way to make the on screen controller size
    /// adjustable?"; a GM's petition 1386, 2026-11-09: "Mobile clients and
    /// mobile browser need the ability to adjust the on screen controler
    /// size"). They took over Touch Pad Size, the whole pad's 50 to 100,
    /// which an older client.opt's `touch_size` gives both.
    pub touch_stick: u8,
    pub touch_buttons: u8,
    /// Touch Opacity: the pad's alphas, percent of its own (`touch`'s
    /// `TouchPad::draw`), `TOUCH_OPACITY_MIN` to `TOUCH_OPACITY_MAX` in
    /// `TOUCH_OPACITY_STEP`s.
    pub touch_opacity: u8,
    /// Touch Edge: how far in from the window's left and right edges the
    /// pad keeps, percent of the window's shorter side, 0 to
    /// `TOUCH_EDGE_MAX` (`touch::layout`).
    pub touch_edge: u8,
    /// Move Touch Pad's moves (`touch::Opts::moves`): the pad's left side,
    /// right side and middle, each across and down, thousandths of the
    /// window's shorter side, `TOUCH_MOVE_MOST` at most either way (the
    /// server owner's of 2026-11-14: "the apk client cant resize or move touch
    /// pad display"). Older group moves remain the base layout.
    pub touch_moves: [[i16; 2]; 3],
    /// Individual button and stick placements, written by the editor's Save.
    pub touch_positions: crate::touch::Positions,
    /// The upright (taller than wide) window's own sizes, edge and places,
    /// once they differ from the rows above, which are then the sideways
    /// window's alone; none, both windows are laid out by those (as every
    /// client.opt before 2026-12-30 has it: a place saved upright and drawn
    /// sideways put the d-pad's arrows on one another and on the stick).
    pub touch_tall: Option<TouchShape>,
    /// Button Layout: Bottom (Select and Start low between the sticks,
    /// `touch::Opts::low_start`; a GM's petition 2084), or Classic.
    pub touch_low_start: bool,
    /// Texture Packs, natively (the user, 2026-11-08: PCSX2's replacement
    /// packs read as they are, "an Extended page row turns packs on and
    /// off"): on, a texture a pack in `textures/SLUS-20744/replacements`
    /// names (the `textures` beside the program, `texpack::place`) is drawn
    /// as the pack has it (`texpack`); off, every texture the game's own.
    /// Off by default, as PCSX2's Load Textures is.
    pub texture_packs: bool,
    /// Dump Textures, natively: on, each texture made is written to
    /// `textures/SLUS-20744/dumps` under the names PCSX2 gives it
    /// (`texpack`), for a pack to be made from. Off by default.
    pub dump_textures: bool,
    /// Texture Pack Memory, in MB (the owner's report of 2026-11-18, "some
    /// textures are not being loaded from texture packs"): how much graphics
    /// memory a pack's textures may take before the least recently drawn
    /// are let go and, past what is drawn, made smaller
    /// (`render::packmem`); 0, Auto, the device's (`render::PackLimits`:
    /// 256 MB on an integrated chip, a third of a card's memory from 1 to 4
    /// GB). One of `PACK_MEMORIES`: 8 GB (a player's ask of 2026-12-09, Auto
    /// kept "for the uncs with old cards"; the owner: "make sure to flag it
    /// that its gpu intensive / memory intensive") shown as
    /// Heavy; a size set by hand held within the card's room where its
    /// memory is known (`render::pack_room`).
    pub pack_memory: u16,
    /// Precache Textures (the owner's of 2026-11-18, "lets look at PCSX2 how
    /// they do texture packs like precaching and we can make a better
    /// version"): on, every file of a pack is made ready in memory as it is
    /// read, within its budget (`texcache`), the zones' and what is drawn
    /// first. Off by default, as PCSX2's.
    pub pack_precache: bool,
    /// Pack Compression: 0 Auto (a pack larger than the card's budget, 4 GB
    /// at most, kept as BC7: `texpack::auto_compresses`), 1 Off, 2 On; only
    /// ever on a card that draws BCn (`texcache`).
    pub pack_compress: u8,
}

/// Texture Pack Memory's steps in MB, Auto (0) first.
pub const PACK_MEMORIES: [u16; 6] = [0, 512, 1024, 2048, 4096, 8192];

/// Touch Stick Size's and Touch Button Size's range (percent of the pad as
/// it was, `TOUCH_SIZE_WAS`: `touch::layout`) and their step.
pub const TOUCH_SIZE_MIN: u8 = (crate::touch::SMALLEST * 100.0) as u8;
pub const TOUCH_SIZE_WAS: u8 = 100;
pub const TOUCH_SIZE_MAX: u8 = (crate::touch::LARGEST * 100.0) as u8;
pub const TOUCH_SIZE_STEP: u8 = 5;
/// Touch Opacity's range (percent of the pad's own alphas, `TOUCH_OPACITY_WAS`)
/// and its step.
pub const TOUCH_OPACITY_MIN: u8 = (crate::touch::FAINTEST * 100.0 + 0.5) as u8;
pub const TOUCH_OPACITY_WAS: u8 = 100;
pub const TOUCH_OPACITY_MAX: u8 = (crate::touch::BRIGHTEST * 100.0) as u8;
pub const TOUCH_OPACITY_STEP: u8 = 10;
/// Touch Edge's most (percent of the window's shorter side) and its step.
pub const TOUCH_EDGE_MAX: u8 = (crate::touch::EDGE_MOST * 100.0 + 0.5) as u8;
pub const TOUCH_EDGE_STEP: u8 = 1;
/// Move Touch Pad's farthest move, in thousandths (`touch::MOVE_MOST`).
pub const TOUCH_MOVE_MOST: i16 = (crate::touch::MOVE_MOST * 1000.0) as i16;

/// Spell Effects' ends, step and default (`ClientOptions::spell_effects`):
/// the PS2's 24 (`vi::spell::PLAYBACKS`) to 96 in eights, 64 by default.
pub const SPELL_FX_GAME: u8 = vi::spell::PLAYBACKS as u8;
pub const SPELL_FX_MAX: u8 = 96;
pub const SPELL_FX_STEP: u8 = 8;
pub const SPELL_FX_DEFAULT: u8 = 64;

/// Spell Effects now: how many spell visuals play at once
/// (`spells::Spells::set_limit`, `Play::agree_spell_effects`).
pub fn spell_effects() -> usize {
    client().spell_effects as usize
}

/// Shadow Distance's ends and step (`ClientOptions::shadow_distance`).
pub const SHADOW_DISTANCE_GAME: u16 = 250;
pub const SHADOW_DISTANCE_MAX: u16 = 1000;
pub const SHADOW_DISTANCE_STEP: u16 = 125;

/// Field of View's ends, step and the game's (`ClientOptions::fov`).
pub const FOV_GAME: u8 = 55;
pub const FOV_MIN: u8 = 45;
pub const FOV_MAX: u8 = 95;
pub const FOV_STEP: u8 = 5;

/// Max Brightness' ends and step (`ClientOptions::max_brightness`), in
/// percent of the display's own white: 100, the picture as drawn, by default.
pub const MAX_BRIGHTNESS_MIN: u8 = 50;
pub const MAX_BRIGHTNESS_MAX: u8 = 100;
pub const MAX_BRIGHTNESS_STEP: u8 = 1;

/// Saturation's ends and step (`ClientOptions::saturation`), in percent: 0
/// grey, 100 the colours as drawn (the default), 200 twice as far from grey,
/// a point at a time (the request's "reasonably minute options").
pub const SATURATION_MIN: u8 = 0;
pub const SATURATION_MAX: u8 = 200;
pub const SATURATION_DEFAULT: u8 = 100;
pub const SATURATION_STEP: u8 = 1;

/// Field of View now, in degrees up a 4:3 picture's height (`walker::Walker::view`).
pub fn fov() -> u8 {
    client().fov
}

/// Shadow Distance as the renderer takes it: times the game's.
pub fn shadow_scale() -> f32 {
    client().shadow_distance as f32 / SHADOW_DISTANCE_GAME as f32
}

/// How the touch screen's pad is drawn now in a `size` window
/// (`touch::layout`, `TouchPad::draw`): the Extended page's Touch Screen rows,
/// the upright window's or the sideways one's (`touch::tall`).
pub fn touch_options(size: (u32, u32)) -> crate::touch::Opts {
    client().touch_opts(crate::touch::tall(size))
}

/// The touch pad's sizes, edge and places in one of the window's two shapes,
/// upright or sideways (`ClientOptions::touch_shape`): the rows of the same
/// names, in their units. The opacity and Button Layout are both shapes'.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TouchShape {
    pub stick: u8,
    pub buttons: u8,
    pub edge: u8,
    pub moves: [[i16; 2]; 3],
    pub positions: crate::touch::Positions,
}

impl ClientOptions {
    /// The touch pad as the upright window (`tall`) or the sideways one has it.
    pub fn touch_shape(&self, tall: bool) -> TouchShape {
        let wide = TouchShape { stick: self.touch_stick, buttons: self.touch_buttons, edge: self.touch_edge, moves: self.touch_moves, positions: self.touch_positions };
        self.touch_tall.filter(|_| tall).unwrap_or(wide)
    }

    /// One shape's changed, the other's left as it is drawn.
    pub fn set_touch_shape(&mut self, tall: bool, to: TouchShape) {
        let other = self.touch_shape(!tall);
        let (wide, upright) = if tall { (other, to) } else { (to, other) };
        (self.touch_stick, self.touch_buttons, self.touch_edge, self.touch_moves, self.touch_positions) = (wide.stick, wide.buttons, wide.edge, wide.moves, wide.positions);
        self.touch_tall = (upright != wide).then_some(upright);
    }

    /// Its touch rows as the pad takes them (`touch::Opts`) in that shape.
    pub fn touch_opts(&self, tall: bool) -> crate::touch::Opts {
        let share = |v: u8| v as f32 / 100.0;
        let t = self.touch_shape(tall);
        let moves = t.moves.map(|m| m.map(|v| v as f32 / 1000.0));
        crate::touch::Opts { stick: share(t.stick), buttons: share(t.buttons), opacity: share(self.touch_opacity), edge: share(t.edge), moves, positions: t.positions, low_start: self.touch_low_start }
    }

    /// That shape's touch rows as `o` has them (Move Touch Pad's edit): the
    /// sizes to their rows' steps and range, the moves to thousandths; the
    /// opacity and the Button Layout as they were (an edit changes neither),
    /// and the edge as `o`'s.
    pub fn with_touch_opts(mut self, tall: bool, o: &crate::touch::Opts) -> ClientOptions {
        let size = |v: f32| ((v * 100.0 / TOUCH_SIZE_STEP as f32).round() * TOUCH_SIZE_STEP as f32).clamp(TOUCH_SIZE_MIN as f32, TOUCH_SIZE_MAX as f32) as u8;
        let edge = (o.edge * 100.0).round().clamp(0.0, TOUCH_EDGE_MAX as f32) as u8;
        let moves = o.moves.map(|m| m.map(|v| if v.is_nan() { 0 } else { (v * 1000.0).round().clamp(-TOUCH_MOVE_MOST as f32, TOUCH_MOVE_MOST as f32) as i16 }));
        self.set_touch_shape(tall, TouchShape { stick: size(o.stick), buttons: size(o.buttons), edge, moves, positions: o.positions });
        self
    }

    /// The shapes the editor changed (`touch::Edit`).
    fn with_touch_edit(self, e: &crate::touch::Edit) -> ClientOptions {
        [false, true].into_iter().zip(e).fold(self, |c, (tall, o)| o.as_ref().map_or(c, |o| c.with_touch_opts(tall, o)))
    }
}

/// Commit only the touch editor's changes to the existing settings. Keep
/// the previous in-memory layout until storage accepts the new one.
pub fn keep_touch_options(e: &crate::touch::Edit) -> bool {
    match write_client(read_client().with_touch_edit(e)) {
        Ok(()) => {
            set_client(kept_client().with_touch_edit(e));
            true
        }
        Err(e) => {
            crate::say(&format!("the touch pad's place was not kept: {e}"));
            false
        }
    }
}

/// The game's ability bars (with the expansion's second).
pub const ABILITY_BARS_GAME: u8 = 2;
/// The game's entity slots (CLIENT's `m_entities[24]`), the most a state
/// channel can carry, and NPC/PC Display's step.
pub const ENTITY_SLOTS_GAME: u8 = net::entity::RETAIL_SLOTS as u8;
pub const ENTITY_SLOTS_MAX: u8 = net::entity::MAX_SLOTS as u8;
pub const ENTITY_SLOTS_STEP: u8 = 8;
/// NPC/PC Display's default: 48, twice the game's (the owner, 2026-11-16:
/// "lets make pc/npc display 48 default and distance 200"); a server that
/// offers no more slots reads the game's 24 of them whatever this says.
pub const ENTITY_SLOTS_DEFAULT: u8 = 48;
/// The game's character draw distance (a player race's LOD body's last
/// level), the farthest NPC/PC Distance goes (the client reads the
/// world's zones to 1050 round the player), and its step.
pub const ENTITY_VIEW_GAME: u16 = 100;
pub const ENTITY_VIEW_MAX: u16 = 1000;
pub const ENTITY_VIEW_STEP: u16 = 50;
/// NPC/PC Distance's default: 200, twice the game's (the owner, 2026-11-16).
pub const ENTITY_VIEW_DEFAULT: u16 = 200;
/// The game's name plate distance (`VINameSprite::Raster`: a plate within 22
/// of the camera), the farthest Name Distance goes (twice the game's
/// character draw distance: past it a name is a few pixels at any zoom), and
/// its step past the game's (30, 40 .. 200).
pub const NAME_DISTANCE_GAME: u8 = 22;
pub const NAME_DISTANCE_MAX: u8 = 200;
pub const NAME_DISTANCE_STEP: u8 = 10;

/// Name Distance moved a step from `v`: right (`d` > 0) on to the next ten
/// past it (the game's 22 to 30), left to the ten before it, or the game's
/// 22 from 30 (a number between them, one client.opt held, to the one past
/// it); None at either end.
pub fn step_name_distance(v: u8, d: i32) -> Option<u8> {
    let (lo, hi, by) = (NAME_DISTANCE_GAME as i32, NAME_DISTANCE_MAX as i32, NAME_DISTANCE_STEP as i32);
    let v = v as i32;
    if (d < 0 && v <= lo) || (d > 0 && v >= hi) || d == 0 {
        return None;
    }
    let to = if d > 0 { (v / by + 1) * by } else { (v - 1).div_euclid(by) * by };
    Some(to.clamp(lo, hi) as u8)
}

impl Default for ClientOptions {
    fn default() -> Self {
        ClientOptions {
            vision: Default::default(),
            onehand: Default::default(),
            pc_mode: false,
            pc_action_rows: 4,
            pc_cursor: Default::default(),
            chat_detached: [false; crate::chat::TABS],
            chat_pane_sizes: [None; crate::chat::TABS],
            lod: true,
            brightness: BRIGHTNESS_AS_DRAWN,
            fog: crate::fog::GAME,
            frame_rate: None,
            show_fps: false,
            camera_distance: crate::camstyle::FOLLOW_MAX_DISTANCE as u8,
            third_person_turn: TURN_GAME,
            first_person_turn: TURN_GAME,
            screen_shake: true,
            ad_turn: false,
            first_person_body: false,
            controller: [Focus::Auto; crate::multibox::PLACES],
            slow_unfocused: [true; crate::multibox::PLACES],
            capture: false,
            background_sound: true,
            ability_bars: ABILITY_BARS_GAME,
            entity_slots: ENTITY_SLOTS_DEFAULT,
            entity_view: ENTITY_VIEW_DEFAULT,
            name_distance: NAME_DISTANCE_GAME,
            overlapping_names: false,
            raid_list: true,
            pet_effects: true,
            group_effects: true,
            npc_debuffs: DebuffIcons::Target,
            buff_window: true,
            buff_timers: true,
            blood_count: true,
            stat_window: false,
            stat_maxes: true,
            item_icons: true,
            bar_counts: true,
            spell_cooldowns: true,
            head_marks: true,
            target_level: true,
            target_of_target_bar: false,
            power_bars: true,
            health_numbers: false,
            raid_mercs: false,
            loading_tips: true,
            point_popups: true,
            number_colors: crate::numcolor::DEFAULTS,
            number_sizes: [crate::numsize::GAME; crate::numsize::ROWS],
            combat_text: crate::damage::Layout::Classic,
            dps_meter: false,
            dps_view: crate::dpsmeter::View::Fight,
            dps_columns: crate::dpsmeter::Columns::Dps,
            dps_sort: crate::dpsmeter::Metric::Damage,
            dps_hide_mercenary: false,
            dps_merc_rows: false,
            dps_lines: 0,
            faction_track: false,
            faction_track_style: crate::factiontrack::Style::Both,
            item_links: true,
            auto_cast: true,
            auto_target: false,
            auto_heal_group: true,
            auto_target_swap: false,
            auto_take_turns: false,
            music_track: 0,
            music_shuffle: false,
            music_repeat: crate::jukebox::REPEAT_ALL,
            mouseover_cast: MouseoverCast::Off,
            inventory_bags: false,
            bag_sort: crate::bags::Sort::Pack,
            bank_sort: crate::bank::Sort::Bank,
            compare_gear: CompareGear::Bags,
            weapon_swap_back: false,
            were_form_armor: false,
            auto_weapon_swap: false,
            auto_loot: false,
            attack_abilities: false,
            chat_always: false,
            own_plate: false,
            merc_names: MercNames::Show,
            merc_others: false,
            merc_group: true,
            merc_raid: true,
            coach_talk: false,
            strafe_match: false,
            stick_dead_zone: 0,
            minimap_colors: crate::minimapcolor::DEFAULTS,
            minimap_spells_mine: false,
            hud_scale: 100,
            nameplate_scale: 100,
            controller_hud_scale: 100,
            controller_nameplate_scale: 100,
            chat_width: 100,
            chat_rows: 5,
            chat_text_size: CHAT_TEXT_GAME,
            hotkey_label_scale: 100,
            chat_opacity: 75,
            chat_fade_seconds: 0,
            chat_wake_on_message: false,
            chat_wake_any_tab: false,
            inline_chat: true,
            r2_channels: false,
            hold_scroll: false,
            stacked_bars: false,
            second_item_bar: false,
            spell_bar_opacity: 100,
            slot_highlight: 0,
            spell_bar_layout: crate::hudmenu::Layout::Stacked,
            utility_layout: crate::hudmenu::UtilityLayout::UpperLeft,
            chat_tabs: crate::chat::ROUTES,
            chat_tab_names: [['\0'; crate::chat::TAB_NAME_MOST]; crate::chat::TABS],
            pets_pass: true,
            players_pass: false,
            shared_shortcuts: false,
            auto_save: false,
            profanity_filter: Profanity::High,
            merc_numbers: true,
            map: true,
            minimap: true,
            map_here: false,
            minimap_here: false,
            item_links_here: false,
            minimap_scroll: true,
            finder_button: true,
            eqoa_button: true,
            eqoa_slots: Default::default(),
            map_pointer: crate::map::Pointer::Facing,
            map_markers: true,
            map_towns: true,
            map_new_quests: true,
            map_camps: true,
            map_travel: true,
            map_tips: true,
            map_list: true,
            map_all_levels: false,
            town_map: true,
            quest_helper: true,
            quest_markers: true,
            quest_filter: crate::map::quests::Filter::All,
            quest_tracker: true,
            art: esf::Era::Frontiers,
            item_art: None,
            vsync: true,
            shouts: true,
            guild_chat: true,
            update_notices: true,
            language: "en",
            language_auto: true,
            text: render::ui::TextFilter::Sharp,
            mipmaps: true,
            flora: SHARE_FULL,
            shadows: true,
            feet_on_slopes: true,
            footprints: false,
            map_hd: false,
            environment: SHARE_FULL,
            weather: SHARE_FULL,
            foliage_density: 1,
            foliage_reacts: false,
            improved_water: false,
            character_reflections: false,
            improved_sky: false,
            foliage_distance: vi::flora::DISTANCE_RETAIL,
            world_distance: WORLD_DISTANCE_RETAIL,
            master_volume: 100,
            ps2_fog: true,
            ps2_particles: true,
            spell_effects: SPELL_FX_DEFAULT,
            ambient_occlusion: false,
            texture_filtering: 1,
            edge_smoothing: false,
            glow: render::finish::GlowLook::Off,
            hdr_lighting: false,
            material_detail: false,
            terrain_blending: false,
            procedural_grass: false,
            wet_surfaces: false,
            advanced_weather: 0,
            underwater_life: 0,
            sun_shadows: false,
            light_shadows: false,
            ray_tracing: false,
            traced_light: 0,
            dark_places: 0,
            traced_reflections: false,
            vr_headset: false,
            snap_turn: SNAP_TURN_DEFAULT,
            vr_turn_game: false,
            vr_hand: Default::default(),
            vr_ring: true,
            vr_lock: false,
            vr_voice: false,
            vr_fill: true,
            shadow_distance: SHADOW_DISTANCE_GAME,
            fov: FOV_GAME,
            max_brightness: MAX_BRIGHTNESS_MAX,
            saturation: SATURATION_DEFAULT,
            dynamic_lighting: false,
            personal_light: true,
            loading_longer: true,
            hud: render::ui::HudFilter::Nearest,
            output: None,
            touch_stick: TOUCH_SIZE_WAS,
            touch_buttons: TOUCH_SIZE_WAS,
            touch_opacity: TOUCH_OPACITY_WAS,
            touch_edge: 0,
            touch_moves: [[0; 2]; 3],
            touch_positions: [None; 18],
            touch_tall: None,
            touch_low_start: false,
            texture_packs: false,
            dump_textures: false,
            pack_memory: 0,
            pack_precache: true,
            pack_compress: 0,
        }
    }
}

impl ClientOptions {
    /// `client.opt`: a line a setting, `name=value`; 3rd Person Turn Speed and
    /// Fog only when they are not the game's, Screen Shake only when off, a
    /// window's Controller Focus as `controller.<window>` (from 1) only when
    /// it is not Auto, a window's Slow in Background as
    /// `slow_unfocused.<window>=off` only when off (the builds before
    /// 2026-12-08, off by default, wrote `=on` only when on: read as ever),
    /// Capture Controller only when on, Sound in Background
    /// only when off, Ability Bars, NPC/PC Display, NPC/PC Distance and
    /// Name Distance only when not the game's, Overlapping Names only when
    /// Show, each Number Colors row only when not Default
    /// (`number_color.<row>=<colour>`), the DPS Meter only when on and what it
    /// shows only when Overall, the Map, Minimap, Map Markers, the map's town names, the Quest
    /// Helper, Quest Markers and Quest Tracker only when off, Art only when it
    /// is the 2002 disc's, VSync, Shouts and Update
    /// Notices only when off, Text only when Smooth, HUD only when Nearest, Output Device only when a device is
    /// chosen (by its name), Touch Stick Size, Touch Button Size, Touch
    /// Opacity and Touch Edge only when not the pad as it was (no Touch Pad
    /// Size, which they took over), and Texture Packs and Dump Textures only
    /// when on (Ambient Occlusion and Dynamic Lighting the same).
    pub fn to_text(self) -> String {
        let mut s = format!("lod={}\nbrightness={}\ncamera_distance={}\n", if self.lod { "on" } else { "off" }, self.brightness, self.camera_distance);
        self.vision.save(&mut s);
        self.onehand.save(&mut s);
        if self.pc_mode { s.push_str("ui_mode=pc\n"); }
        self.pc_cursor.write(&mut s);
        if self.pc_action_rows != 4 { s.push_str(&format!("pc_action_rows={}\n", self.pc_action_rows)); }
        let detached = self.chat_detached.iter().enumerate().fold(0u8, |mask, (i, &on)| mask | (u8::from(on) << i));
        if detached != 0 { s.push_str(&format!("chat_detached={detached}\n")); }
        for (i, size) in self.chat_pane_sizes.iter().enumerate() {
            if let Some([width, rows]) = size {
                s.push_str(&format!("chat_pane_{}={width},{rows}\n", i + 1));
            }
        }
        if let Some(r) = self.frame_rate {
            s.push_str(&format!("frame_rate={}\n", r.key()));
        }
        if self.show_fps {
            s.push_str("show_fps=on\n");
        }
        // Keep the old shared key for third person. A different first-person
        // speed needs its own line even when it's the default 100%.
        if self.third_person_turn != TURN_GAME {
            s.push_str(&format!("camera_turn={}\n", self.third_person_turn));
        }
        if self.first_person_turn != self.third_person_turn {
            s.push_str(&format!("first_person_turn={}\n", self.first_person_turn));
        }
        if self.fog != crate::fog::GAME {
            s.push_str(&format!("fog={}\n", self.fog));
        }
        if !self.screen_shake {
            s.push_str("screen_shake=off\n");
        }
        // A/D Keys only when Turn
        if self.ad_turn {
            s.push_str("ad_keys=turn\n");
        }
        if self.first_person_body {
            s.push_str("first_person_body=on\n");
        }
        for (k, f) in self.controller.iter().enumerate().filter(|(_, f)| **f != Focus::Auto) {
            s.push_str(&format!("controller.{}={}\n", k + 1, f.key()));
        }
        for (k, _) in self.slow_unfocused.iter().enumerate().filter(|(_, on)| !**on) {
            s.push_str(&format!("slow_unfocused.{}=off\n", k + 1));
        }
        if self.capture {
            s.push_str("capture_controller=on\n");
        }
        if !self.background_sound {
            s.push_str("background_sound=off\n");
        }
        if self.ability_bars != ABILITY_BARS_GAME {
            s.push_str(&format!("ability_bars={}\n", self.ability_bars));
        }
        if self.entity_slots != ENTITY_SLOTS_DEFAULT {
            s.push_str(&format!("entity_slots={}\n", self.entity_slots));
        }
        if self.entity_view != ENTITY_VIEW_DEFAULT {
            s.push_str(&format!("entity_view={}\n", self.entity_view));
        }
        if self.name_distance != NAME_DISTANCE_GAME {
            s.push_str(&format!("name_distance={}\n", self.name_distance));
        }
        if self.overlapping_names {
            s.push_str("overlapping_names=show\n");
        }
        if !self.raid_list {
            s.push_str("raid_list=off\n");
        }
        if !self.pet_effects {
            s.push_str("pet_effects=off\n");
        }
        if !self.group_effects {
            s.push_str("group_effects=off\n");
        }
        // Target Window, the default, unwritten (as "on" was before it)
        match self.npc_debuffs {
            DebuffIcons::Target => {}
            DebuffIcons::Plate => s.push_str("npc_debuffs=plate\n"),
            DebuffIcons::Off => s.push_str("npc_debuffs=off\n"),
        }
        if !self.buff_window {
            s.push_str("buff_window=off\n");
        }
        if !self.buff_timers {
            s.push_str("buff_timers=off\n");
        }
        if !self.blood_count {
            s.push_str("blood_count=off\n");
        }
        if !self.stat_maxes {
            s.push_str("stat_maxes=off\n");
        }
        if self.stat_window {
            s.push_str("stat_window=on\n");
        }
        if !self.spell_cooldowns {
            s.push_str("spell_cooldowns=off\n");
        }
        if !self.item_icons {
            s.push_str("item_icons=slot\n");
        }
        // Bar Counts only when off
        if !self.bar_counts {
            s.push_str("bar_counts=off\n");
        }
        if !self.head_marks {
            s.push_str("head_marks=off\n");
        }
        if !self.target_level {
            s.push_str("target_level=off\n");
        }
        if self.target_of_target_bar {
            s.push_str("target_of_target_bar=on\n");
        }
        if !self.power_bars {
            s.push_str("power_bars=off\n");
        }
        // Health Numbers only when on
        if self.health_numbers {
            s.push_str("health_numbers=on\n");
        }
        // Raid Mercenaries only when Shown
        if self.raid_mercs {
            s.push_str("raid_mercs=shown\n");
        }
        if !self.point_popups {
            s.push_str("point_popups=off\n");
        }
        if !self.loading_tips {
            s.push_str("loading_tips=off\n");
        }
        // Number Colors only where a row is not as it came (Default, or a
        // merc row's colour: `numcolor::DEFAULTS`), a row chosen Default as
        // `default`
        for ((key, &c), d) in crate::numcolor::KEYS.iter().zip(&self.number_colors).zip(crate::numcolor::DEFAULTS) {
            if c != d {
                s.push_str(&format!("number_color.{key}={}\n", crate::numcolor::paint(c).map_or("default", |p| p.key)));
            }
        }
        // the numbers' sizes only where one is not the game's
        for (key, &n) in crate::numsize::KEYS.iter().zip(&self.number_sizes) {
            if n != crate::numsize::GAME {
                s.push_str(&format!("number_size.{key}={n}\n"));
            }
        }
        // Combat Text only when not the game's
        if self.combat_text != crate::damage::Layout::Classic {
            s.push_str(&format!("combat_text={}\n", self.combat_text.key()));
        }
        // the DPS Meter only when on, what it shows only when Overall
        if self.dps_meter {
            s.push_str("dps_meter=on\n");
        }
        if self.dps_view != crate::dpsmeter::View::Fight {
            s.push_str(&format!("dps_meter_shows={}\n", self.dps_view.key()));
        }
        // its columns and sort only when not the DPS alone, by damage
        if self.dps_columns != crate::dpsmeter::Columns::Dps {
            s.push_str(&format!("dps_meter_columns={}\n", self.dps_columns.key()));
        }
        if self.dps_sort != crate::dpsmeter::Metric::Damage {
            s.push_str(&format!("dps_meter_sort={}\n", self.dps_sort.key()));
        }
        if self.dps_lines != 0 {
            s.push_str(&format!("dps_meter_lines={}\n", self.dps_lines));
        }
        if self.dps_merc_rows {
            s.push_str("dps_merc_rows=on\n");
        }
        if self.dps_hide_mercenary {
            s.push_str("dps_hide_mercenary=on\n");
        }
        // the Faction Tracker only when on, its style only when not Both
        if self.faction_track {
            s.push_str("faction_track=on\n");
        }
        if self.faction_track_style != crate::factiontrack::Style::Both {
            s.push_str(&format!("faction_track_shows={}\n", self.faction_track_style.key()));
        }
        // Item Links only when off
        // Auto-Cast only when off, Auto Target only when on
        if !self.auto_cast {
            s.push_str("auto_cast=off\n");
        }
        match self.mouseover_cast {
            MouseoverCast::Off => {}
            MouseoverCast::MouseoverFirst => s.push_str("mouseover_cast=mouseover\n"),
            MouseoverCast::TargetFirst => s.push_str("mouseover_cast=target\n"),
        }
        // Inventory Style, Bag Sort and Compare Gear only when not the default
        if self.inventory_bags {
            s.push_str("inventory_style=bags\n");
        }
        if self.bag_sort != crate::bags::Sort::Pack {
            s.push_str(&format!("bag_sort={}\n", self.bag_sort.key()));
        }
        if self.bank_sort != crate::bank::Sort::Bank {
            s.push_str(&format!("bank_sort={}\n", self.bank_sort.key()));
        }
        match self.compare_gear {
            CompareGear::Bags => {}
            CompareGear::Always => s.push_str("compare_gear=always\n"),
            CompareGear::Off => s.push_str("compare_gear=off\n"),
        }
        if self.auto_target {
            s.push_str("auto_target=on\n");
        }
        // Auto-Cast Group Heals only when off
        if !self.auto_heal_group {
            s.push_str("auto_heal_group=off\n");
        }
        // Auto Target Swap only when on
        if self.auto_target_swap {
            s.push_str("auto_target_swap=on\n");
        }
        // Auto-Cast Take Turns only when on
        if self.auto_take_turns {
            s.push_str("auto_take_turns=on\n");
        }
        // the Music Player's, each only when not its default
        if self.music_track != 0 {
            s.push_str(&format!("music_track={}\n", self.music_track));
        }
        if self.music_shuffle {
            s.push_str("music_shuffle=on\n");
        }
        if self.music_repeat != crate::jukebox::REPEAT_ALL {
            s.push_str(&format!("music_repeat={}\n", crate::jukebox::repeat_name(self.music_repeat).to_ascii_lowercase()));
        }
        // Weapon Swap Back only when on
        if self.weapon_swap_back {
            s.push_str("weapon_swap_back=on\n");
        }
        if self.were_form_armor {
            s.push_str("were_form_armor=on\n");
        }
        // Auto Weapon Swap only when on
        if self.auto_weapon_swap {
            s.push_str("auto_weapon_swap=on\n");
        }
        // Auto Loot only when on
        if self.auto_loot {
            s.push_str("auto_loot=on\n");
        }
        // Attack With Abilities only when on
        if self.attack_abilities {
            s.push_str("attack_abilities=on\n");
        }
        // R2 Channel Switch only when on
        if self.r2_channels {
            s.push_str("r2_channels=on\n");
        }
        // Hold to Scroll only when on
        if self.hold_scroll {
            s.push_str("hold_scroll=on\n");
        }
        // Chat Always Shown and Stacked Spell Bars only when on
        if self.chat_always {
            s.push_str("chat_always=on\n");
        }
        // Own Name Plate, Coach Talk on Arrival, Strafe Speed's Match Forward
        // and Spell Merchants Shown's My Class only when on; a Minimap Colors
        // row only when not as it came
        if self.own_plate {
            s.push_str("own_name_plate=on\n");
        }
        // Mercenary Names only when not Show
        match self.merc_names {
            MercNames::Show => {}
            MercNames::Others => s.push_str("merc_names=others\n"),
            MercNames::All => s.push_str("merc_names=hide\n"),
        }
        // the mercs drawn (Mercenaries > Visibility) only when not their
        // default: others' when Shown, the group's and the raid's when Hidden
        if self.merc_others {
            s.push_str("merc_others=shown\n");
        }
        for (shown, key) in [(self.merc_group, "merc_group"), (self.merc_raid, "merc_raid")] {
            if !shown {
                s.push_str(key);
                s.push_str("=hidden\n");
            }
        }
        if self.coach_talk {
            s.push_str("coach_talk=on\n");
        }
        if self.strafe_match {
            s.push_str("strafe_speed=forward\n");
        }
        if self.stick_dead_zone != 0 {
            s.push_str(&format!("stick_dead_zone={}\n", self.stick_dead_zone));
        }
        if self.minimap_spells_mine {
            s.push_str("minimap_spells=mine\n");
        }
        for ((key, &c), d) in crate::minimapcolor::KEYS.iter().zip(&self.minimap_colors).zip(crate::minimapcolor::DEFAULTS) {
            if c != d {
                s.push_str(&format!("minimap_color.{key}={}\n", crate::numcolor::paint(c).map_or("default", |p| p.key)));
            }
        }
        if self.chat_fade_seconds != 0 {
            s.push_str(&format!("chat_fade_seconds={}\n", self.chat_fade_seconds));
        }
        if self.chat_wake_on_message { s.push_str("chat_wake_on_message=on\n"); }
        if self.chat_wake_any_tab { s.push_str("chat_wake_any_tab=on\n"); }
        for (key, value, default) in [
            ("hud_scale", self.hud_scale, 100), ("nameplate_scale", self.nameplate_scale, 100), ("controller_hud_scale", self.controller_hud_scale, 100), ("controller_nameplate_scale", self.controller_nameplate_scale, 100),
            ("chat_width", self.chat_width, 100), ("chat_rows", self.chat_rows, 5), ("chat_opacity", self.chat_opacity, 75),
            ("hotkey_label_scale", self.hotkey_label_scale, 100), ("chat_text_size", self.chat_text_size, CHAT_TEXT_GAME),
        ] {
            if value != default {
                s.push_str(&format!("{key}={value}\n"));
            }
        }
        // on by default since Heirloom petition 2943 (a computer's Enter
        // hid the HUD behind the game's Text Entry window): only Off is kept
        if !self.inline_chat {
            s.push_str("inline_chat=off\n");
        }
        if self.stacked_bars {
            s.push_str("stacked_bars=on\n");
        }
        if self.second_item_bar {
            s.push_str("second_item_bar=on\n");
        }
        if self.spell_bar_opacity != 100 {
            s.push_str(&format!("spell_bar_opacity={}\n", self.spell_bar_opacity));
        }
        if let Some(p) = crate::numcolor::paint(self.slot_highlight) {
            s.push_str(&format!("slot_highlight={}\n", p.key));
        }
        // Spell Bar Layout only when not Stacked
        if self.spell_bar_layout != crate::hudmenu::Layout::Stacked {
            s.push_str(&format!("spell_bar_layout={}\n", self.spell_bar_layout.opt()));
        }
        // Utility Bar Layout only when not Upper Left
        if self.utility_layout != crate::hudmenu::UtilityLayout::UpperLeft {
            s.push_str(&format!("utility_bars={}\n", self.utility_layout.opt()));
        }
        for (k, &t) in self.chat_tabs.iter().enumerate() {
            if t != crate::chat::ROUTES[k] {
                let to = if t == crate::chat::LFG_CLOSED { "closed".to_string() } else { t.to_string() };
                s.push_str(&format!("chat_tab.{}={to}\n", crate::chat::Kind::ALL[k].key()));
            }
        }
        for (n, name) in self.chat_tab_names.iter().enumerate() {
            let name: String = name.iter().take_while(|&&c| c != '\0').collect();
            if !name.is_empty() {
                s.push_str(&format!("chat_tab_name.{}={name}\n", n + 1));
            }
        }
        if !self.pets_pass {
            s.push_str("pets_pass=off\n");
        }
        if self.players_pass {
            s.push_str("players_pass=on\n");
        }
        if self.shared_shortcuts {
            s.push_str("shared_shortcuts=on\n");
        }
        // Auto Save Options only when on
        if self.auto_save {
            s.push_str("auto_save_options=on\n");
        }
        if !self.item_links {
            s.push_str("item_links=off\n");
        }
        // the Profanity Filter only when not High
        if self.profanity_filter != Profanity::High {
            s.push_str(&format!("profanity_filter={}\n", self.profanity_filter.key()));
        }
        // Mercenary Numbers only when off
        if !self.merc_numbers {
            s.push_str("merc_numbers=off\n");
        }
        // the EQOA button's slots only when changed
        if self.eqoa_slots != Default::default() {
            s.push_str(&format!("eqoa_slots={}\n", self.eqoa_slots.to_text()));
        }
        // the map's and the quests' only when off
        for (on, key) in [
            (self.map, "map"),
            (self.minimap, "minimap"),
            (self.minimap_scroll, "minimap_scroll"),
            (self.finder_button, "finder_button"),
            (self.eqoa_button, "eqoa_button"),
            (self.map_markers, "map_markers"),
            (self.map_towns, "map_towns"),
            (self.map_new_quests, "map_new_quests"),
            (self.map_camps, "map_camps"),
            (self.map_travel, "map_travel"),
            (self.map_tips, "map_tips"),
            (self.map_list, "map_list"),
            (self.town_map, "town_map"),
            (self.quest_helper, "quest_helper"),
            (self.quest_markers, "quest_markers"),
            (self.quest_tracker, "quest_tracker"),
        ] {
            if !on {
                s.push_str(&format!("{key}=off\n"));
            }
        }
        // the game's own UI's Map and Minimap only when on (`qol::MAP`)
        for (on, key) in [(self.map_here, "map_here"), (self.minimap_here, "minimap_here"), (self.item_links_here, "item_links_here"), (self.map_all_levels, "map_all_levels")] {
            if on {
                s.push_str(&format!("{key}=on\n"));
            }
        }
        // the map's quest filter only when not every quest
        if self.quest_filter != crate::map::quests::Filter::All {
            s.push_str(&format!("quest_filter={}
", self.quest_filter.key()));
        }
        // Map Pointer only when Camera
        if self.map_pointer != crate::map::Pointer::Facing {
            s.push_str(&format!("map_pointer={}\n", self.map_pointer.key()));
        }
        if self.art == esf::Era::Y2002 {
            s.push_str("art=2002\n");
        }
        if let Some(e) = self.item_art {
            s.push_str(if e == esf::Era::Y2002 { "item_art=2002\n" } else { "item_art=frontiers\n" });
        }
        if !self.vsync {
            s.push_str("vsync=off\n");
        }
        if !self.guild_chat {
            s.push_str("guild_chat=off\n");
        }
        if !self.shouts {
            s.push_str("shouts=off\n");
        }
        if !self.update_notices {
            s.push_str("update_notices=off\n");
        }
        // Language only when not English
        if self.language != "en" {
            s.push_str(&format!("language={}\n", self.language));
        }
        if !self.language_auto {
            s.push_str("language_auto=off\n");
        }
        if self.text == render::ui::TextFilter::Smooth {
            s.push_str("text=smooth\n");
        }
        // Mipmaps only when off
        if !self.mipmaps {
            s.push_str("mipmaps=off\n");
        }
        // Flora, Environment and Weather only when not all of it: 0 as `off`,
        // as the builds of an On/Off row wrote it (they read a number as on)
        if let Some(v) = share_text(self.flora) {
            s.push_str(&format!("flora={v}\n"));
        }
        // Shadows only when off
        if !self.shadows {
            s.push_str("shadows=off\n");
        }
        // Feet on Slopes only when off
        if !self.feet_on_slopes {
            s.push_str("feet_on_slopes=off\n");
        }
        // Footprints only when on
        if self.footprints {
            s.push_str("footprints=on\n");
        }
        if let Some(v) = share_text(self.environment) {
            s.push_str(&format!("environment={v}\n"));
        }
        // Foliage Density and Foliage Reacts only when not the game's
        if self.foliage_density > 1 {
            s.push_str(&format!("foliage_density={}\n", self.foliage_density.min(vi::flora::DENSITY_MOST)));
        }
        if self.foliage_reacts {
            s.push_str("foliage_reacts=on\n");
        }
        // Improved Water only when on
        if self.improved_water {
            s.push_str("improved_water=on\n");
        }
        // Character Reflections only when on
        if self.character_reflections {
            s.push_str("character_reflections=on\n");
        }
        // Improved Sky only when on
        if self.map_hd {
            s.push_str("map_hd=on\n");
        }
        if self.improved_sky {
            s.push_str("improved_sky=on\n");
        }
        if self.foliage_distance != vi::flora::DISTANCE_RETAIL && FOLIAGE_DISTANCES.contains(&self.foliage_distance) {
            s.push_str(&format!("foliage_distance={}\n", self.foliage_distance));
        }
        // World Distance only when farther than the game's
        if self.world_distance != WORLD_DISTANCE_RETAIL && WORLD_DISTANCES.contains(&self.world_distance) {
            s.push_str(&format!("world_distance={}\n", self.world_distance));
        }
        // Master Volume only when turned down
        if self.master_volume < 100 {
            s.push_str(&format!("master_volume={}\n", self.master_volume));
        }
        if let Some(v) = share_text(self.weather) {
            s.push_str(&format!("weather={v}\n"));
        }
        // Ground Fog only when Exact
        if !self.ps2_fog {
            s.push_str("ground_fog=exact\n");
        }
        // Particles only when Exact
        if !self.ps2_particles {
            s.push_str("particles=exact\n");
        }
        // Spell Effects only when not the default
        if self.spell_effects != SPELL_FX_DEFAULT {
            s.push_str(&format!("spell_effects={}\n", self.spell_effects));
        }
        // Ambient Occlusion only when on
        if self.ambient_occlusion {
            s.push_str("ambient_occlusion=on\n");
        }
        // Texture Filtering, Edge Smoothing, Glow and HDR Lighting only when on
        if self.texture_filtering > 1 {
            s.push_str(&format!("texture_filtering={}\n", self.texture_filtering));
        }
        if self.edge_smoothing {
            s.push_str("edge_smoothing=on\n");
        }
        match self.glow {
            render::finish::GlowLook::Off => {}
            render::finish::GlowLook::Halo => s.push_str("glow=on\n"),
            render::finish::GlowLook::Full => s.push_str("glow=full\n"),
        }
        if self.terrain_blending {
            s.push_str("terrain_blending=on\n");
        }
        if self.procedural_grass {
            s.push_str("procedural_grass=on\n");
        }
        if self.wet_surfaces {
            s.push_str("wet_surfaces=on\n");
        }
        match self.underwater_life {
            1 => s.push_str("underwater_life=light\n"),
            2 => s.push_str("underwater_life=full\n"),
            _ => {}
        }
        match self.advanced_weather {
            1 => s.push_str("advanced_weather=on\n"),
            2 => s.push_str("advanced_weather=ultra\n"),
            _ => {}
        }
        if self.material_detail {
            s.push_str("material_detail=on\n");
        }
        if self.hdr_lighting {
            s.push_str("hdr_lighting=on\n");
        }
        // Sun Shadows only when on
        if self.sun_shadows {
            s.push_str("sun_shadows=on\n");
        }
        // Light Shadows only when on
        if self.light_shadows {
            s.push_str("light_shadows=on\n");
        }
        // Ray Tracing only when on
        if self.ray_tracing {
            s.push_str("ray_tracing=on\n");
        }
        // Traced Light only when on
        match self.traced_light {
            1 => s.push_str("traced_light=sky\n"),
            2 => s.push_str("traced_light=bounce\n"),
            _ => {}
        }
        // Dark Places only when not the default's (Painted Fill)
        if self.dark_places == 1 {
            s.push_str("dark_places=torches\n");
        }
        // VR Headset only when on, Snap Turn only when not the default
        if self.vr_headset {
            s.push_str("vr_headset=on\n");
        }
        match self.snap_turn {
            SNAP_TURN_DEFAULT => {}
            0 => s.push_str("snap_turn=smooth\n"),
            d => s.push_str(&format!("snap_turn={d}\n")),
        }
        // Turn Direction only when As in the Game
        if self.vr_turn_game {
            s.push_str("vr_turn=game\n");
        }
        match self.vr_hand {
            crate::vr::hands::Main::Right => {}
            crate::vr::hands::Main::Left => s.push_str("vr_hand=left\n"),
            crate::vr::hands::Main::Off => s.push_str("vr_hand=off\n"),
        }
        if !self.vr_ring {
            s.push_str("vr_ring=off\n");
        }
        if self.vr_lock {
            s.push_str("vr_lock=on\n");
        }
        if self.vr_voice {
            s.push_str("vr_voice=on\n");
        }
        if !self.vr_fill {
            s.push_str("vr_fill=off\n");
        }
        // Traced Reflections only when on
        if self.traced_reflections {
            s.push_str("traced_reflections=on\n");
        }
        // Shadow Distance only when not the game's
        if self.shadow_distance != SHADOW_DISTANCE_GAME {
            s.push_str(&format!("shadow_distance={}\n", self.shadow_distance));
        }
        // Field of View only when not the game's
        if self.fov != FOV_GAME {
            s.push_str(&format!("fov={}\n", self.fov));
        }
        // Max Brightness and Saturation only when they change the picture
        if self.max_brightness != MAX_BRIGHTNESS_MAX {
            s.push_str(&format!("max_brightness={}\n", self.max_brightness));
        }
        if self.saturation != SATURATION_DEFAULT {
            s.push_str(&format!("saturation={}\n", self.saturation));
        }
        // Dynamic Lighting only when on
        if self.dynamic_lighting {
            s.push_str("dynamic_lighting=on\n");
        }
        // Personal Light only when off
        if !self.personal_light {
            s.push_str("personal_light=off\n");
        }
        // Loading Screens only when Instant
        if !self.loading_longer {
            s.push_str("loading=instant\n");
        }
        // HUD only when Sharp
        if self.hud == render::ui::HudFilter::Sharp {
            s.push_str("hud=sharp\n");
        }
        if let Some(d) = self.output {
            s.push_str(&format!("output={}\n", d.as_str()));
        }
        // the touch rows only when not the pad as it was
        for (v, was, key) in [
            (self.touch_stick, TOUCH_SIZE_WAS, "touch_stick"),
            (self.touch_buttons, TOUCH_SIZE_WAS, "touch_buttons"),
            (self.touch_opacity, TOUCH_OPACITY_WAS, "touch_opacity"),
            (self.touch_edge, 0, "touch_edge"),
        ] {
            if v != was {
                s.push_str(&format!("{key}={v}\n"));
            }
        }
        // Move Touch Pad's moves only when one is moved, Button Layout only
        // when Bottom
        if self.touch_moves != [[0; 2]; 3] {
            let m: Vec<String> = self.touch_moves.iter().flatten().map(|v| v.to_string()).collect();
            s.push_str(&format!("touch_moves={}\n", m.join(",")));
        }
        for control in crate::touch::Control::all() {
            if let Some([x, y]) = self.touch_positions[control.index()] {
                s.push_str(&format!("touch_pos.{}={x},{y}\n", control.name()));
            }
        }
        // the upright window's own, only when it has one: the sizes, the edge
        // and the moves in one line, then its places
        if let Some(t) = self.touch_tall {
            let m: Vec<String> = [t.stick, t.buttons, t.edge].iter().map(|v| v.to_string()).chain(t.moves.iter().flatten().map(|v| v.to_string())).collect();
            s.push_str(&format!("touch_tall={}\n", m.join(",")));
            for control in crate::touch::Control::all() {
                if let Some([x, y]) = t.positions[control.index()] {
                    s.push_str(&format!("touch_tall_pos.{}={x},{y}\n", control.name()));
                }
            }
        }
        if self.touch_low_start {
            s.push_str("touch_layout=bottom\n");
        }
        // Texture Packs and Dump Textures only when on
        if self.texture_packs {
            s.push_str("texture_packs=on\n");
        }
        if self.dump_textures {
            s.push_str("dump_textures=on\n");
        }
        // Texture Pack Memory only off Auto
        if self.pack_memory != 0 {
            s.push_str(&format!("pack_memory={}\n", self.pack_memory));
        }
        // Precache Textures only on, Pack Compression only off Auto
        if !self.pack_precache {
            s.push_str("pack_precache=off\n");
        }
        if self.pack_compress != 0 {
            s.push_str(if self.pack_compress == 1 { "pack_compress=off\n" } else { "pack_compress=on\n" });
        }
        s
    }

    /// The settings `to_text` wrote; a line not understood, or a value out
    /// of range, leaves that setting at its default. An older file's Touch
    /// Pad Size (`touch_size`, the whole pad's 50 to 100) is both touch sizes
    /// where the file gives neither of its own.
    pub fn from_text(s: &str) -> ClientOptions {
        let mut c = ClientOptions::default();
        let (mut old_size, mut stick, mut buttons) = (None, None, None);
        // the upright window's own touch rows, set once every line is read
        let (mut tall, mut tall_positions): (Option<TouchShape>, crate::touch::Positions) = (None, [None; 18]);
        let mut first_person_turn = None;
        let ranged = |v: &str, lo: u8, hi: u8| v.parse::<u8>().ok().filter(|t| (lo..=hi).contains(t));
        for line in s.lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            match (k.trim(), v.trim()) {
                (key, value) if key.starts_with("vision.") => c.vision.load(&key[7..], value),
                (key, value) if key.starts_with("onehand.") => c.onehand.load(&key[8..], value),
                ("ui_mode", "pc") => c.pc_mode = true,
                ("mouse_cursor", v) => c.pc_cursor.load_style(v),
                ("cursor_size", v) => c.pc_cursor.load_size(v),
                ("ui_mode", "controller") => c.pc_mode = false,
                ("pc_action_rows", v) => {
                    if let Some(rows) = ranged(v, 1, 4) { c.pc_action_rows = rows; }
                }
                (k, v) if k.starts_with("chat_pane_") => {
                    if let Some(index) = k["chat_pane_".len()..].parse::<usize>().ok().and_then(|t| t.checked_sub(1))
                        && let Some(pane) = c.chat_pane_sizes.get_mut(index)
                        && let Some((width, rows)) = v.split_once(',')
                        && let (Some(w), Some(r)) = (ranged(width, 50, 125), ranged(rows, 3, 12)) {
                        *pane = Some([w, r]);
                    }
                }
                ("chat_detached", v) => {
                    if let Some(mask) = ranged(v, 0, (1 << crate::chat::TABS) - 1) {
                        c.chat_detached = std::array::from_fn(|i| mask & (1 << i) != 0);
                    }
                }
                ("lod", "on") => c.lod = true,
                ("lod", "off") => c.lod = false,
                ("brightness", v) => {
                    if let Some(b) = v.parse::<u8>().ok().filter(|&b| b <= BRIGHTNESS_STEPS) {
                        c.brightness = b;
                    }
                }
                ("frame_rate", v) => c.frame_rate = FrameRate::ALL.into_iter().find(|r| r.key() == v).or(c.frame_rate),
                ("show_fps", "on") => c.show_fps = true,
                ("show_fps", "off") => c.show_fps = false,
                ("camera_distance", v) => {
                    if let Some(d) = v.parse::<u8>().ok().filter(|d| (CAMERA_MIN..=CAMERA_MAX).contains(d)) {
                        c.camera_distance = d;
                    }
                }
                (key @ ("camera_turn" | "first_person_turn"), v) => {
                    if let Some(t) = v.parse::<u16>().ok().filter(|t| (TURN_MIN..=TURN_MAX).contains(t)) {
                        if key == "camera_turn" {
                            c.third_person_turn = t;
                        } else {
                            first_person_turn = Some(t);
                        }
                    }
                }
                ("fog", v) => {
                    if let Some(f) = v.parse::<u8>().ok().filter(|&f| f <= crate::fog::STEPS) {
                        c.fog = f;
                    }
                }
                ("screen_shake", "on") => c.screen_shake = true,
                ("screen_shake", "off") => c.screen_shake = false,
                ("ad_keys", "turn") => c.ad_turn = true,
                ("ad_keys", "strafe") => c.ad_turn = false,
                ("vr_headset", "on") => c.vr_headset = true,
                ("vr_headset", "off") => c.vr_headset = false,
                ("vr_turn", "game") => c.vr_turn_game = true,
                ("vr_turn", "right") => c.vr_turn_game = false,
                ("vr_hand", "left") => c.vr_hand = crate::vr::hands::Main::Left,
                ("vr_hand", "off") => c.vr_hand = crate::vr::hands::Main::Off,
                ("vr_ring", "off") => c.vr_ring = false,
                ("vr_lock", "on") => c.vr_lock = true,
                ("vr_voice", "on") => c.vr_voice = true,
                ("vr_fill", "on") => c.vr_fill = true,
                ("vr_fill", "off") => c.vr_fill = false,
                ("snap_turn", "smooth") => c.snap_turn = 0,
                ("snap_turn", v) => {
                    if let Some(d) = v.parse::<u8>().ok().filter(|d| *d != 0 && SNAP_TURNS.contains(d)) {
                        c.snap_turn = d;
                    }
                }
                ("first_person_body", "on") => c.first_person_body = true,
                ("combat_text", v) if crate::damage::Layout::from_key(v).is_some() => c.combat_text = crate::damage::Layout::from_key(v).unwrap_or_default(),
                ("first_person_body", "off") => c.first_person_body = false,
                ("capture_controller", "on") => c.capture = true,
                ("capture_controller", "off") => c.capture = false,
                ("art", "2002") => c.art = esf::Era::Y2002,
                ("art", "frontiers") => c.art = esf::Era::Frontiers,
                ("item_art", "2002") => c.item_art = Some(esf::Era::Y2002),
                ("item_art", "frontiers") => c.item_art = Some(esf::Era::Frontiers),
                ("item_art", "match") => c.item_art = None,
                ("background_sound", "on") => c.background_sound = true,
                ("background_sound", "off") => c.background_sound = false,
                ("vsync", "on") => c.vsync = true,
                ("vsync", "off") => c.vsync = false,
                ("guild_chat", "on") => c.guild_chat = true,
                ("guild_chat", "off") => c.guild_chat = false,
                ("shouts", "on") => c.shouts = true,
                ("shouts", "off") => c.shouts = false,
                ("update_notices", "on") => c.update_notices = true,
                ("update_notices", "off") => c.update_notices = false,
                ("language", v) => c.language = lang::language(v).map_or("en", |l| l.code),
                ("language_auto", "on") => c.language_auto = true,
                ("language_auto", "off") => c.language_auto = false,
                ("raid_list", "on") => c.raid_list = true,
                ("raid_list", "off") => c.raid_list = false,
                ("pet_effects", "on") => c.pet_effects = true,
                ("pet_effects", "off") => c.pet_effects = false,
                ("group_effects", "on") => c.group_effects = true,
                ("group_effects", "off") => c.group_effects = false,
                // "on" was the plates' (petition 2997), never written as the
                // default: on now reads as the new default, the target box
                ("npc_debuffs", "on" | "target") => c.npc_debuffs = DebuffIcons::Target,
                ("npc_debuffs", "plate") => c.npc_debuffs = DebuffIcons::Plate,
                ("npc_debuffs", "off") => c.npc_debuffs = DebuffIcons::Off,
                ("buff_window", "on") => c.buff_window = true,
                ("buff_window", "off") => c.buff_window = false,
                ("buff_timers", "on") => c.buff_timers = true,
                ("buff_timers", "off") => c.buff_timers = false,
                ("blood_count", "on") => c.blood_count = true,
                ("blood_count", "off") => c.blood_count = false,
                ("stat_window", "on") => c.stat_window = true,
                ("stat_window", "off") => c.stat_window = false,
                ("stat_maxes", "on") => c.stat_maxes = true,
                ("stat_maxes", "off") => c.stat_maxes = false,
                ("spell_cooldowns", "on") => c.spell_cooldowns = true,
                ("spell_cooldowns", "off") => c.spell_cooldowns = false,
                ("item_icons", "item") => c.item_icons = true,
                ("item_icons", "slot") => c.item_icons = false,
                ("bar_counts", "on") => c.bar_counts = true,
                ("bar_counts", "off") => c.bar_counts = false,
                ("head_marks", "on") => c.head_marks = true,
                ("head_marks", "off") => c.head_marks = false,
                ("target_level", "on") => c.target_level = true,
                ("target_level", "off") => c.target_level = false,
                ("target_of_target_bar", "on") => c.target_of_target_bar = true,
                ("target_of_target_bar", "off") => c.target_of_target_bar = false,
                ("power_bars", "on") => c.power_bars = true,
                ("power_bars", "off") => c.power_bars = false,
                ("health_numbers", "on") => c.health_numbers = true,
                ("health_numbers", "off") => c.health_numbers = false,
                ("raid_mercs", "shown") => c.raid_mercs = true,
                ("raid_mercs", "hidden") => c.raid_mercs = false,
                ("point_popups", "on") => c.point_popups = true,
                ("point_popups", "off") => c.point_popups = false,
                ("loading_tips", "on") => c.loading_tips = true,
                ("loading_tips", "off") => c.loading_tips = false,
                ("dps_meter", "on") => c.dps_meter = true,
                ("dps_meter", "off") => c.dps_meter = false,
                ("dps_meter_shows", "fight") => c.dps_view = crate::dpsmeter::View::Fight,
                ("dps_meter_shows", "overall") => c.dps_view = crate::dpsmeter::View::Overall,
                ("dps_meter_columns", "dps") => c.dps_columns = crate::dpsmeter::Columns::Dps,
                ("dps_meter_columns", "hps") => c.dps_columns = crate::dpsmeter::Columns::Hps,
                ("dps_meter_columns", "all") => c.dps_columns = crate::dpsmeter::Columns::All,
                ("dps_meter_columns", "taken") => c.dps_columns = crate::dpsmeter::Columns::Taken,
                ("dps_meter_sort", "taken") => c.dps_sort = crate::dpsmeter::Metric::Taken,
                ("dps_meter_lines", n) if n.parse::<usize>().is_ok_and(|n| crate::dpsmeter::LINES.contains(&n)) => c.dps_lines = n.parse().unwrap_or(0),
                ("dps_meter_sort", "dps") => c.dps_sort = crate::dpsmeter::Metric::Damage,
                ("dps_meter_sort", "hps") => c.dps_sort = crate::dpsmeter::Metric::Healing,
                ("dps_meter_sort", "power") => c.dps_sort = crate::dpsmeter::Metric::Power,
                ("dps_hide_mercenary", "on") => c.dps_hide_mercenary = true,
                ("dps_hide_mercenary", "off") => c.dps_hide_mercenary = false,
                ("dps_merc_rows", "on") => c.dps_merc_rows = true,
                ("dps_merc_rows", "off") => c.dps_merc_rows = false,
                ("faction_track", "on") => c.faction_track = true,
                ("faction_track", "off") => c.faction_track = false,
                ("faction_track_shows", v) => {
                    if let Some(st) = crate::factiontrack::Style::from_key(v) {
                        c.faction_track_style = st;
                    }
                }
                ("item_links", "on") => c.item_links = true,
                ("item_links", "off") => c.item_links = false,
                ("auto_cast", "on") => c.auto_cast = true,
                ("auto_cast", "off") => c.auto_cast = false,
                ("mouseover_cast", "off") => c.mouseover_cast = MouseoverCast::Off,
                ("mouseover_cast", "mouseover") => c.mouseover_cast = MouseoverCast::MouseoverFirst,
                ("mouseover_cast", "target") => c.mouseover_cast = MouseoverCast::TargetFirst,
                ("inventory_style", "bags") => c.inventory_bags = true,
                ("inventory_style", "list") => c.inventory_bags = false,
                ("bag_sort", v) if crate::bags::Sort::from_key(v).is_some() => c.bag_sort = crate::bags::Sort::from_key(v).unwrap_or_default(),
                ("bank_sort", v) if crate::bank::Sort::from_key(v).is_some() => c.bank_sort = crate::bank::Sort::from_key(v).unwrap_or_default(),
                ("compare_gear", "bags") => c.compare_gear = CompareGear::Bags,
                ("compare_gear", "always") => c.compare_gear = CompareGear::Always,
                ("compare_gear", "off") => c.compare_gear = CompareGear::Off,
                ("auto_target", "on") => c.auto_target = true,
                ("auto_target", "off") => c.auto_target = false,
                ("auto_heal_group", "on") => c.auto_heal_group = true,
                ("auto_heal_group", "off") => c.auto_heal_group = false,
                ("auto_target_swap", "on") => c.auto_target_swap = true,
                ("auto_target_swap", "off") => c.auto_target_swap = false,
                ("auto_take_turns", "on") => c.auto_take_turns = true,
                ("auto_take_turns", "off") => c.auto_take_turns = false,
                ("music_track", v) if v.parse::<u8>().is_ok() => c.music_track = v.parse::<u8>().unwrap_or(0),
                ("music_shuffle", "on") => c.music_shuffle = true,
                ("music_shuffle", "off") => c.music_shuffle = false,
                ("music_repeat", "all") => c.music_repeat = crate::jukebox::REPEAT_ALL,
                ("music_repeat", "one") => c.music_repeat = crate::jukebox::REPEAT_ONE,
                ("music_repeat", "off") => c.music_repeat = crate::jukebox::REPEAT_OFF,
                ("weapon_swap_back", "on") => c.weapon_swap_back = true,
                ("weapon_swap_back", "off") => c.weapon_swap_back = false,
                ("were_form_armor", "on") => c.were_form_armor = true,
                ("were_form_armor", "off") => c.were_form_armor = false,
                ("auto_weapon_swap", "on") => c.auto_weapon_swap = true,
                ("auto_weapon_swap", "off") => c.auto_weapon_swap = false,
                ("auto_loot", "on") => c.auto_loot = true,
                ("auto_loot", "off") => c.auto_loot = false,
                ("attack_abilities", "on") => c.attack_abilities = true,
                ("attack_abilities", "off") => c.attack_abilities = false,
                ("chat_always", "on") => c.chat_always = true,
                ("own_name_plate", v) => c.own_plate = v == "on",
                ("merc_names", "show") => c.merc_names = MercNames::Show,
                ("merc_names", "others") => c.merc_names = MercNames::Others,
                ("merc_names", "hide") => c.merc_names = MercNames::All,
                ("merc_others", v @ ("shown" | "hidden")) => c.merc_others = v == "shown",
                ("merc_group", v @ ("shown" | "hidden")) => c.merc_group = v == "shown",
                ("merc_raid", v @ ("shown" | "hidden")) => c.merc_raid = v == "shown",
                ("coach_talk", v) => c.coach_talk = v == "on",
                ("strafe_speed", v) => c.strafe_match = v == "forward",
                ("stick_dead_zone", v) => c.stick_dead_zone = v.parse().ok().filter(|p| crate::input::DEAD_ZONES.contains(p)).unwrap_or(0),
                ("minimap_spells", v) => c.minimap_spells_mine = v == "mine",
                (k, v) if k.starts_with("minimap_color.") => {
                    let row = crate::minimapcolor::KEYS.iter().position(|&r| r == &k["minimap_color.".len()..]);
                    if let (Some(row), Some(choice)) = (row, crate::numcolor::from_key(v)) {
                        c.minimap_colors[row] = choice;
                    }
                }
                ("chat_fade_seconds", v) => {
                    if let Ok(n) = v.parse::<u8>() && n <= 120 { c.chat_fade_seconds = n; }
                }
                ("chat_wake_on_message", "on") => c.chat_wake_on_message = true,
                ("chat_wake_on_message", "off") => c.chat_wake_on_message = false,
                ("chat_wake_any_tab", "on") => c.chat_wake_any_tab = true,
                ("chat_wake_any_tab", "off") => c.chat_wake_any_tab = false,
                ("inline_chat", "on") => c.inline_chat = true,
                ("inline_chat", "off") => c.inline_chat = false,
                (key @ ("hud_scale" | "nameplate_scale" | "controller_hud_scale" | "controller_nameplate_scale" | "chat_width" | "chat_rows" | "chat_opacity" | "hotkey_label_scale" | "chat_text_size"), v) => {
                    let (field, range) = match key {
                        "hud_scale" => (&mut c.hud_scale, HUD_SCALE_MIN..=HUD_SCALE_MAX),
                        "controller_hud_scale" => (&mut c.controller_hud_scale, HUD_SCALE_MIN..=HUD_SCALE_MAX),
                        "controller_nameplate_scale" => (&mut c.controller_nameplate_scale, NAMEPLATE_MIN..=200),
                        "nameplate_scale" => (&mut c.nameplate_scale, NAMEPLATE_MIN..=200),
                        "chat_width" => (&mut c.chat_width, 50..=125),
                        "chat_rows" => (&mut c.chat_rows, 3..=12),
                        "hotkey_label_scale" => (&mut c.hotkey_label_scale, HOTKEY_LABEL_MIN..=100),
                        "chat_text_size" => (&mut c.chat_text_size, CHAT_TEXT_MIN..=CHAT_TEXT_MAX),
                        _ => (&mut c.chat_opacity, 0..=100),
                    };
                    if let Some(n) = v.parse::<u8>().ok().filter(|n| range.contains(n)) {
                        *field = n;
                    }
                }
                ("r2_channels", "on") => c.r2_channels = true,
                ("r2_channels", "off") => c.r2_channels = false,
                ("hold_scroll", "on") => c.hold_scroll = true,
                ("hold_scroll", "off") => c.hold_scroll = false,
                ("chat_always", "off") => c.chat_always = false,
                ("stacked_bars", "on") => c.stacked_bars = true,
                ("stacked_bars", "off") => c.stacked_bars = false,
                ("second_item_bar", "on") => c.second_item_bar = true,
                ("second_item_bar", "off") => c.second_item_bar = false,
                ("slot_highlight", v) => c.slot_highlight = crate::numcolor::from_key(v).unwrap_or(0),
                ("spell_bar_opacity", v) => {
                    if let Some(o) = v.parse::<u8>().ok().filter(|o| *o <= 100 && o % 10 == 0) {
                        c.spell_bar_opacity = o;
                    }
                }
                ("spell_bar_layout", v) => {
                    if let Some(l) = crate::hudmenu::Layout::from_opt(v) {
                        c.spell_bar_layout = l;
                    }
                }
                ("utility_bars", v) => {
                    if let Some(l) = crate::hudmenu::UtilityLayout::from_opt(v) {
                        c.utility_layout = l;
                    }
                }
                ("pets_pass", "on") => c.pets_pass = true,
                ("pets_pass", "off") => c.pets_pass = false,
                ("players_pass", "on") => c.players_pass = true,
                ("players_pass", "off") => c.players_pass = false,
                ("shared_shortcuts", "on") => c.shared_shortcuts = true,
                ("shared_shortcuts", "off") => c.shared_shortcuts = false,
                ("auto_save_options", "on") => c.auto_save = true,
                ("auto_save_options", "off") => c.auto_save = false,
                (k, v) if k.starts_with("chat_tab.") => {
                    let kind = crate::chat::Kind::ALL.iter().position(|x| Some(x.key()) == k.strip_prefix("chat_tab."));
                    if let (Some(kind), Some(t)) = (kind, v.parse::<u8>().ok().filter(|&t| t <= crate::chat::TABS as u8)) {
                        c.chat_tabs[kind] = t;
                    } else if k == "chat_tab.lfg" && v == "closed" {
                        c.chat_tabs[crate::chat::Kind::Lfg.index()] = crate::chat::LFG_CLOSED;
                    }
                }
                (k, v) if k.starts_with("chat_tab_name.") => {
                    if let Some(n) = k.strip_prefix("chat_tab_name.").and_then(|n| n.parse::<usize>().ok()).filter(|n| (1..=crate::chat::TABS).contains(n)) {
                        c.chat_tab_names[n - 1] = crate::chat::tab_name(v);
                    }
                }
                ("profanity_filter", v) => {
                    if let Some(p) = Profanity::from_key(v) {
                        c.profanity_filter = p;
                    }
                }
                ("merc_numbers", "on") => c.merc_numbers = true,
                ("merc_numbers", "off") => c.merc_numbers = false,
                ("map", "on") => c.map = true,
                ("map", "off") => c.map = false,
                ("minimap", "on") => c.minimap = true,
                ("minimap", "off") => c.minimap = false,
                ("map_here", "on") => c.map_here = true,
                ("map_here", "off") => c.map_here = false,
                ("minimap_here", "on") => c.minimap_here = true,
                ("minimap_here", "off") => c.minimap_here = false,
                ("item_links_here", "on") => c.item_links_here = true,
                ("item_links_here", "off") => c.item_links_here = false,
                ("minimap_scroll", "on") => c.minimap_scroll = true,
                ("minimap_scroll", "off") => c.minimap_scroll = false,
                ("eqoa_button", "on") => c.eqoa_button = true,
                ("eqoa_button", "off") => c.eqoa_button = false,
                ("eqoa_slots", v) => c.eqoa_slots = crate::eqoamenu::Slots::from_text(v),
                ("finder_button", "on") => c.finder_button = true,
                ("finder_button", "off") => c.finder_button = false,
                ("map_pointer", v) => {
                    if let Some(p) = crate::map::Pointer::from_key(v) {
                        c.map_pointer = p;
                    }
                }
                ("map_markers", "on") => c.map_markers = true,
                ("map_markers", "off") => c.map_markers = false,
                ("map_towns", "on") => c.map_towns = true,
                ("town_map", "on") => c.town_map = true,
                ("town_map", "off") => c.town_map = false,
                ("map_towns", "off") => c.map_towns = false,
                ("map_new_quests", "on") => c.map_new_quests = true,
                ("map_new_quests", "off") => c.map_new_quests = false,
                ("map_camps", "on") => c.map_camps = true,
                ("map_camps", "off") => c.map_camps = false,
                ("map_travel", "on") => c.map_travel = true,
                ("map_travel", "off") => c.map_travel = false,
                ("map_tips", "on") => c.map_tips = true,
                ("map_tips", "off") => c.map_tips = false,
                ("map_list", "on") => c.map_list = true,
                ("map_list", "off") => c.map_list = false,
                ("map_all_levels", "on") => c.map_all_levels = true,
                ("map_all_levels", "off") => c.map_all_levels = false,
                ("quest_helper", "on") => c.quest_helper = true,
                ("quest_helper", "off") => c.quest_helper = false,
                ("quest_markers", "on") => c.quest_markers = true,
                ("quest_markers", "off") => c.quest_markers = false,
                ("quest_filter", v) => c.quest_filter = crate::map::quests::Filter::from_key(v),
                ("quest_tracker", "on") => c.quest_tracker = true,
                ("quest_tracker", "off") => c.quest_tracker = false,
                ("overlapping_names", "show") => c.overlapping_names = true,
                ("overlapping_names", "hide") => c.overlapping_names = false,
                ("text", "sharp") => c.text = render::ui::TextFilter::Sharp,
                ("text", "smooth") => c.text = render::ui::TextFilter::Smooth,
                ("mipmaps", "on") => c.mipmaps = true,
                ("mipmaps", "off") => c.mipmaps = false,
                ("flora", v) => {
                    if let Some(v) = share_of(v) {
                        c.flora = v;
                    }
                }
                ("foliage_density", v) => {
                    if let Ok(v @ 1..=vi::flora::DENSITY_MOST) = v.parse::<u8>() {
                        c.foliage_density = v;
                    }
                }
                ("foliage_reacts", "on") => c.foliage_reacts = true,
                ("foliage_distance", v) => {
                    if let Some(v) = v.parse::<u16>().ok().filter(|v| FOLIAGE_DISTANCES.contains(v)) {
                        c.foliage_distance = v;
                    }
                }
                ("world_distance", v) => {
                    if let Some(v) = v.parse::<u16>().ok().filter(|v| WORLD_DISTANCES.contains(v)) {
                        c.world_distance = v;
                    }
                }
                ("master_volume", v) => {
                    if let Ok(v @ 0..=100) = v.parse::<u8>() {
                        c.master_volume = v;
                    }
                }
                ("foliage_reacts", "off") => c.foliage_reacts = false,
                ("improved_water", "on") => c.improved_water = true,
                ("improved_water", "off") => c.improved_water = false,
                ("character_reflections", "on") => c.character_reflections = true,
                ("character_reflections", "off") => c.character_reflections = false,
                ("map_hd", "on") => c.map_hd = true,
                ("map_hd", "off") => c.map_hd = false,
                ("improved_sky", "on") => c.improved_sky = true,
                ("improved_sky", "off") => c.improved_sky = false,
                ("shadows", "on") => c.shadows = true,
                ("shadows", "off") => c.shadows = false,
                ("feet_on_slopes", "on") => c.feet_on_slopes = true,
                ("feet_on_slopes", "off") => c.feet_on_slopes = false,
                ("footprints", "on") => c.footprints = true,
                ("footprints", "off") => c.footprints = false,
                ("environment", v) => {
                    if let Some(v) = share_of(v) {
                        c.environment = v;
                    }
                }
                ("weather", v) => {
                    if let Some(v) = share_of(v) {
                        c.weather = v;
                    }
                }
                ("ground_fog", "ps2") => c.ps2_fog = true,
                ("ground_fog", "exact") => c.ps2_fog = false,
                ("particles", "ps2") => c.ps2_particles = true,
                ("particles", "exact") => c.ps2_particles = false,
                ("spell_effects", v) => {
                    if let Some(n) = v.parse::<u8>().ok().filter(|n| (SPELL_FX_GAME..=SPELL_FX_MAX).contains(n)) {
                        c.spell_effects = n;
                    }
                }
                ("ambient_occlusion", "on") => c.ambient_occlusion = true,
                ("ambient_occlusion", "off") => c.ambient_occlusion = false,
                ("texture_filtering", v) => {
                    if let Some(n) = v.parse::<u8>().ok().filter(|n| render::ANISOTROPY_STEPS.contains(n)) {
                        c.texture_filtering = n;
                    }
                }
                ("edge_smoothing", "on") => c.edge_smoothing = true,
                ("edge_smoothing", "off") => c.edge_smoothing = false,
                ("glow", "on") => c.glow = render::finish::GlowLook::Halo,
                ("glow", "full") => c.glow = render::finish::GlowLook::Full,
                ("glow", "off") => c.glow = render::finish::GlowLook::Off,
                ("terrain_blending", "on") => c.terrain_blending = true,
                ("terrain_blending", "off") => c.terrain_blending = false,
                ("procedural_grass", "on") => c.procedural_grass = true,
                ("procedural_grass", "off") => c.procedural_grass = false,
                ("wet_surfaces", "on") => c.wet_surfaces = true,
                ("wet_surfaces", "off") => c.wet_surfaces = false,
                ("underwater_life", "light") => c.underwater_life = 1,
                ("underwater_life", "full") => c.underwater_life = 2,
                ("underwater_life", "off") => c.underwater_life = 0,
                ("advanced_weather", "on") => c.advanced_weather = 1,
                ("advanced_weather", "ultra") => c.advanced_weather = 2,
                ("advanced_weather", "off") => c.advanced_weather = 0,
                ("material_detail", "on") => c.material_detail = true,
                ("material_detail", "off") => c.material_detail = false,
                ("hdr_lighting", "on") => c.hdr_lighting = true,
                ("hdr_lighting", "off") => c.hdr_lighting = false,
                ("sun_shadows", "on") => c.sun_shadows = true,
                ("sun_shadows", "off") => c.sun_shadows = false,
                ("light_shadows", "on") => c.light_shadows = true,
                ("light_shadows", "off") => c.light_shadows = false,
                ("ray_tracing", "on") => c.ray_tracing = true,
                ("ray_tracing", "off") => c.ray_tracing = false,
                ("traced_light", "sky") => c.traced_light = 1,
                ("traced_light", "bounce") => c.traced_light = 2,
                ("traced_light", "off") => c.traced_light = 0,
                ("dark_places", "fill") => c.dark_places = 0,
                ("dark_places", "torches") => c.dark_places = 1,
                ("traced_reflections", "on") => c.traced_reflections = true,
                ("traced_reflections", "off") => c.traced_reflections = false,
                ("shadow_distance", v) => {
                    if let Some(d) = v.parse::<u16>().ok().filter(|d| (SHADOW_DISTANCE_GAME..=SHADOW_DISTANCE_MAX).contains(d)) {
                        c.shadow_distance = d;
                    }
                }
                ("fov", v) => {
                    if let Some(f) = v.parse::<u8>().ok().filter(|f| (FOV_MIN..=FOV_MAX).contains(f)) {
                        c.fov = f;
                    }
                }
                ("max_brightness", v) => {
                    if let Some(b) = v.parse::<u8>().ok().filter(|b| (MAX_BRIGHTNESS_MIN..=MAX_BRIGHTNESS_MAX).contains(b)) {
                        c.max_brightness = b;
                    }
                }
                ("saturation", v) => {
                    if let Some(s) = v.parse::<u8>().ok().filter(|s| (SATURATION_MIN..=SATURATION_MAX).contains(s)) {
                        c.saturation = s;
                    }
                }
                ("dynamic_lighting", "on") => c.dynamic_lighting = true,
                ("dynamic_lighting", "off") => c.dynamic_lighting = false,
                ("personal_light", "on") => c.personal_light = true,
                ("personal_light", "off") => c.personal_light = false,
                ("loading", "longer") => c.loading_longer = true,
                ("loading", "instant") => c.loading_longer = false,
                // Render Scale (x2, x4) was taken out on 2026-12-08, too
                // heavy: a kept line is read and the frame drawn at x1
                ("render_scale", _) => {}
                ("texture_packs", "on") => c.texture_packs = true,
                ("texture_packs", "off") => c.texture_packs = false,
                ("dump_textures", "on") => c.dump_textures = true,
                ("dump_textures", "off") => c.dump_textures = false,
                ("pack_precache", "on") => c.pack_precache = true,
                ("pack_precache", "off") => c.pack_precache = false,
                ("pack_compress", "auto") => c.pack_compress = 0,
                ("pack_compress", "off") => c.pack_compress = 1,
                ("pack_compress", "on") => c.pack_compress = 2,
                ("pack_memory", "auto") => c.pack_memory = 0,
                ("pack_memory", v) => {
                    if let Some(mb) = v.parse::<u16>().ok().filter(|mb| PACK_MEMORIES.contains(mb)) {
                        c.pack_memory = mb;
                    }
                }
                ("hud", "nearest") => c.hud = render::ui::HudFilter::Nearest,
                ("hud", "sharp") => c.hud = render::ui::HudFilter::Sharp,
                ("output", v) if !v.is_empty() => c.output = Some(DeviceName::new(v)),
                ("ability_bars", v) => {
                    if let Some(n) = v.parse::<u8>().ok().filter(|&n| (ABILITY_BARS_GAME as i32..=crate::hudmenu::MAX_BARS).contains(&(n as i32))) {
                        c.ability_bars = n;
                    }
                }
                ("entity_slots", v) => {
                    if let Some(n) = v.parse::<u8>().ok().filter(|n| (ENTITY_SLOTS_GAME..=ENTITY_SLOTS_MAX).contains(n)) {
                        c.entity_slots = n;
                    }
                }
                ("entity_view", v) => {
                    if let Some(d) = v.parse::<u16>().ok().filter(|d| (ENTITY_VIEW_GAME..=ENTITY_VIEW_MAX).contains(d)) {
                        c.entity_view = d;
                    }
                }
                ("name_distance", v) => {
                    if let Some(d) = v.parse::<u8>().ok().filter(|d| (NAME_DISTANCE_GAME..=NAME_DISTANCE_MAX).contains(d)) {
                        c.name_distance = d;
                    }
                }
                ("touch_size", v) => old_size = ranged(v, TOUCH_SIZE_MIN, TOUCH_SIZE_WAS).or(old_size),
                ("touch_stick", v) => stick = ranged(v, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX).or(stick),
                ("touch_buttons", v) => buttons = ranged(v, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX).or(buttons),
                ("touch_opacity", v) => {
                    if let Some(t) = ranged(v, TOUCH_OPACITY_MIN, TOUCH_OPACITY_MAX) {
                        c.touch_opacity = t;
                    }
                }
                ("touch_edge", v) => {
                    if let Some(t) = ranged(v, 0, TOUCH_EDGE_MAX) {
                        c.touch_edge = t;
                    }
                }
                ("touch_moves", v) => {
                    let m: Vec<i16> = v.split(',').filter_map(|n| n.trim().parse::<i16>().ok().filter(|n| (-TOUCH_MOVE_MOST..=TOUCH_MOVE_MOST).contains(n))).collect();
                    if m.len() == 6 && v.split(',').count() == 6 {
                        c.touch_moves = [[m[0], m[1]], [m[2], m[3]], [m[4], m[5]]];
                    }
                }
                ("touch_tall", v) => {
                    let n: Vec<i16> = v.split(',').map_while(|n| n.trim().parse().ok()).collect();
                    let within = |v: i16, lo: u8, hi: u8| (lo as i16..=hi as i16).contains(&v);
                    if let [stick, buttons, edge, m @ ..] = &n[..]
                        && m.len() == 6
                        && v.split(',').count() == 9
                        && within(*stick, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX)
                        && within(*buttons, TOUCH_SIZE_MIN, TOUCH_SIZE_MAX)
                        && within(*edge, 0, TOUCH_EDGE_MAX)
                        && m.iter().all(|n| (-TOUCH_MOVE_MOST..=TOUCH_MOVE_MOST).contains(n))
                    {
                        tall = Some(TouchShape { stick: *stick as u8, buttons: *buttons as u8, edge: *edge as u8, moves: [[m[0], m[1]], [m[2], m[3]], [m[4], m[5]]], positions: [None; 18] });
                    }
                }
                (k, v) if k.starts_with("touch_pos.") || k.starts_with("touch_tall_pos.") => {
                    let axis = |s: &str| s.trim().parse::<u16>().ok().filter(|n| *n <= crate::touch::POSITION_MAX);
                    let (row, name) = k.split_once('.').unwrap_or_default();
                    if let Some(control) = crate::touch::Control::all().find(|c| c.name() == name)
                        && let Some((x, y)) = v.split_once(',')
                        && let (Some(x), Some(y)) = (axis(x), axis(y))
                    {
                        let at = if row == "touch_pos" { &mut c.touch_positions } else { &mut tall_positions };
                        at[control.index()] = Some([x, y]);
                    }
                }
                ("touch_layout", "bottom") => c.touch_low_start = true,
                ("touch_layout", "classic") => c.touch_low_start = false,
                (k, v) if k.starts_with("number_color.") => {
                    let row = crate::numcolor::KEYS.iter().position(|&r| r == &k["number_color.".len()..]);
                    if let (Some(row), Some(choice)) = (row, crate::numcolor::from_key(v)) {
                        c.number_colors[row] = choice;
                    }
                }
                (k, v) if k.starts_with("number_size.") => {
                    let row = crate::numsize::KEYS.iter().position(|&r| r == &k["number_size.".len()..]);
                    if let (Some(row), Some(n)) = (row, crate::numsize::from_key(v)) {
                        c.number_sizes[row] = n;
                    }
                }
                (k, v) if k.starts_with("controller.") => {
                    let window = k["controller.".len()..].parse::<usize>().ok().filter(|w| (1..=crate::multibox::PLACES).contains(w));
                    if let (Some(w), Some(f)) = (window, Focus::from_key(v)) {
                        c.controller[w - 1] = f;
                    }
                }
                (k, v) if k.starts_with("slow_unfocused.") => {
                    let window = k["slow_unfocused.".len()..].parse::<usize>().ok().filter(|w| (1..=crate::multibox::PLACES).contains(w));
                    if let (Some(w), "on" | "off") = (window, v) {
                        c.slow_unfocused[w - 1] = v == "on";
                    }
                }
                _ => {}
            }
        }
        // A shared speed from an older client seeds both sliders on load.
        c.first_person_turn = first_person_turn.unwrap_or(c.third_person_turn);
        c.touch_stick = stick.or(old_size).unwrap_or(c.touch_stick);
        c.touch_buttons = buttons.or(old_size).unwrap_or(c.touch_buttons);
        if let Some(t) = tall {
            c.set_touch_shape(true, TouchShape { positions: tall_positions, ..t });
        }
        // Older profiles omitted dimensions for a detached pane. Snapshot
        // the inherited dimensions before a later resize of Main.
        for (detached, size) in c.chat_detached.iter().zip(&mut c.chat_pane_sizes) {
            if *detached { size.get_or_insert([c.chat_width, c.chat_rows]); }
        }
        c
    }
}

impl ClientOptions {
    /// A later window's own file (`client-<n>.opt`): the Extended page's rows,
    /// the lines the windows share (Controller Focus, Capture Controller,
    /// Sound in Background, Update Notices, Language, Auto Download) left to
    /// client.opt.
    fn rows_text(self) -> String {
        ClientOptions { controller: [Focus::Auto; crate::multibox::PLACES], slow_unfocused: [true; crate::multibox::PLACES], capture: false, background_sound: true, update_notices: true, language: "en", language_auto: true, ..self }.to_text()
    }
}

/// client.opt as it stands: window 1's rows, and what the windows share.
fn read_shared() -> ClientOptions {
    store::read(CLIENT_FILE).map_or_else(ClientOptions::default, |b| ClientOptions::from_text(&String::from_utf8_lossy(&b)))
}

/// The client's settings as this window keeps them: client.opt, with a later
/// window's rows out of its own file when it has kept one (else window 1's,
/// which it starts from).
fn read_client() -> ClientOptions {
    let shared = read_shared();
    let me = place();
    match settings_read("client").or_else(|| store::read(&own_file("client", me)).filter(|_| me > 0)) {
        Some(b) => ClientOptions { controller: shared.controller, slow_unfocused: shared.slow_unfocused, capture: shared.capture, background_sound: shared.background_sound, update_notices: shared.update_notices, language: shared.language, language_auto: shared.language_auto, ..ClientOptions::from_text(&String::from_utf8_lossy(&b)) },
        None => shared,
    }
}

/// Save Changes' half for the client's settings: window 1 writes client.opt
/// whole (its rows, every window's Controller Focus, Capture Controller); a
/// later window its rows to its own file, and its Controller Focus and
/// Capture Controller into client.opt, window 1's rows and the other windows'
/// own as the file has them now (another window may have saved its own since
/// this one read them).
fn save_client() -> Result<(), String> {
    write_client(kept_client())
}

/// Replace only the choices that travel with an interface. Audio, graphics,
/// game options and the server's feature mask keep their usual lifetimes.
impl ClientOptions {
    /// PC display choices may be present in an older settings file. Keep
    /// those choices available when the player first selects the PC interface.
    pub(crate) fn display_ui(self) -> Self {
        if self.pc_mode { return self; }
        Self { hud_scale: self.controller_hud_scale, nameplate_scale: self.controller_nameplate_scale, chat_width: 100, chat_rows: 5,
            chat_opacity: 75, chat_fade_seconds: 0, chat_wake_on_message: false, chat_wake_any_tab: false, inline_chat: false, chat_detached: [false; crate::chat::TABS], ..self }
    }

    pub(crate) fn with_interface(self, ui: Self) -> Self {
        Self {
            pc_mode: ui.pc_mode, pc_action_rows: ui.pc_action_rows, pc_cursor: ui.pc_cursor,
            eqoa_button: ui.eqoa_button, eqoa_slots: ui.eqoa_slots,
            ability_bars: ui.ability_bars, stacked_bars: ui.stacked_bars,
            second_item_bar: ui.second_item_bar,
            spell_bar_opacity: ui.spell_bar_opacity, spell_bar_layout: ui.spell_bar_layout, utility_layout: ui.utility_layout,
            hud_scale: ui.hud_scale, nameplate_scale: ui.nameplate_scale,
            chat_always: ui.chat_always, chat_width: ui.chat_width, chat_rows: ui.chat_rows, chat_opacity: ui.chat_opacity, chat_fade_seconds: ui.chat_fade_seconds, chat_wake_on_message: ui.chat_wake_on_message, chat_wake_any_tab: ui.chat_wake_any_tab,
            inline_chat: ui.inline_chat, chat_tabs: ui.chat_tabs, chat_tab_names: ui.chat_tab_names, chat_detached: ui.chat_detached,
            chat_pane_sizes: ui.chat_pane_sizes,
            health_numbers: ui.health_numbers, ..self
        }
    }

    pub(crate) fn first_pc(self) -> Self {
        let mut routes = self.chat_tabs;
        // LFG's tab is there from the start, and is no choice of tabs
        let lfg = crate::chat::Kind::Lfg.index();
        if (0..crate::chat::KINDS).all(|k| k == lfg || routes[k] == 0) {
            use crate::chat::Kind;
            for (kind, tab) in [(Kind::Tells, 1), (Kind::Combat, 2), (Kind::System, 3)] {
                routes[kind.index()] = tab;
            }
        }
        Self {
            pc_mode: true, ability_bars: 4, stacked_bars: true, health_numbers: true,
            utility_layout: crate::hudmenu::UtilityLayout::Below,
            hud_scale: if self.hud_scale == 100 { 85 } else { self.hud_scale },
            chat_width: if self.chat_width == 100 { 65 } else { self.chat_width },
            chat_rows: if self.chat_rows == 5 { 7 } else { self.chat_rows },
            chat_opacity: if self.chat_opacity == 75 { 65 } else { self.chat_opacity },
            chat_always: true, inline_chat: true, chat_tabs: routes, ..self
        }
    }
}

pub fn pc_mode() -> bool { kept_client().pc_mode }

pub fn pc_action_rows() -> u8 { client().pc_action_rows.clamp(1, 4) }

fn read_interface_file(name: &str) -> Option<Vec<u8>> {
    match settings_key() {
        Some(key) => store::read(&account_file(&key, name)),
        None => store::read(&own_file(name, place())),
    }
}

/// A switch is kept immediately. Keep the outgoing interface before publishing
/// the new selection, and preserve unrelated unsaved edits in the open window.
pub fn set_ui_mode(pc: bool) -> Result<(), String> {
    let current = kept_client();
    if pc == current.pc_mode { return Ok(()); }
    let file = |pc| if pc { "interface-pc" } else { "interface-controller" };
    let outgoing = ClientOptions::default().with_interface(current).to_text();
    store::write(&own_file(file(current.pc_mode), place()), outgoing.as_bytes())?;
    settings_write(file(current.pc_mode), outgoing.as_bytes())?;
    let incoming = read_interface_file(file(pc));
    let profile = match incoming {
        Some(b) => ClientOptions::from_text(&String::from_utf8_lossy(&b)),
        None if pc => current.first_pc(),
        None => ClientOptions::default(),
    };
    let mut profile = ClientOptions { pc_mode: pc, ..profile };
    // LFG closed or open is the player's, not one interface's
    let lfg = crate::chat::Kind::Lfg.index();
    let closed = |c: &ClientOptions| c.chat_tabs[lfg] == crate::chat::LFG_CLOSED;
    if closed(&profile) != closed(&current) {
        profile.chat_tabs[lfg] = if closed(&current) { crate::chat::LFG_CLOSED } else { crate::chat::LFG_TAB };
    }
    write_client(read_client().with_interface(profile))?;
    CLIENT.with(|c| c.set(Some((cache_key(), current.with_interface(profile)))));
    #[cfg(target_arch = "wasm32")]
    crate::web::keyboard_profile(pc);
    Ok(())
}

pub fn set_chat_detached(tab: usize, detached: bool) -> Result<(), String> {
    let Some(i) = tab.checked_sub(1).filter(|&i| i < crate::chat::TABS) else { return Err("Unknown chat tab".into()) };
    if !pc_mode() { return Err("Detach chat in PC mode".into()); }
    let mut live = kept_client();
    let mut saved = read_client();
    if detached {
        let size = *live.chat_pane_sizes[i].get_or_insert([live.chat_width, live.chat_rows]);
        saved.chat_pane_sizes[i] = Some(size);
    }
    saved.chat_detached[i] = detached;
    write_client(saved)?;
    live.chat_detached[i] = detached;
    CLIENT.with(|c| c.set(Some((cache_key(), live))));
    Ok(())
}

/// Whether the LFG channel is open (`chat::LFG_CLOSED`).
pub fn lfg_open() -> bool {
    client().chat_tabs[crate::chat::Kind::Lfg.index()] != crate::chat::LFG_CLOSED
}

/// The LFG channel closed, or opened in its own tab, and kept at once (as a
/// detached pane is). One already open stays in the tab it is in.
pub fn set_lfg_open(open: bool) -> Result<(), String> {
    use crate::chat::{Kind, LFG_CLOSED, LFG_TAB};
    if open == lfg_open() { return Ok(()); }
    let to = if open { LFG_TAB } else { LFG_CLOSED };
    let (mut live, mut saved) = (kept_client(), read_client());
    live.chat_tabs[Kind::Lfg.index()] = to;
    saved.chat_tabs[Kind::Lfg.index()] = to;
    CLIENT.with(|c| c.set(Some((cache_key(), live))));
    write_client(saved)
}

pub(crate) fn hud_cache_key() -> (usize, bool) { (cache_key(), pc_mode()) }

pub fn chat_pane_size(tab: usize) -> (u8, u8) {
    let c = client().display_ui();
    let size = tab.checked_sub(1).and_then(|i| c.chat_pane_sizes.get(i).copied()).flatten();
    let [w, r] = size.unwrap_or([c.chat_width, c.chat_rows]);
    (w, r)
}

/// Resizing a chat window saves just the dimensions of that window.
pub fn keep_chat_pane_size(tab: usize, width: u8, rows: u8) {
    if tab > crate::chat::TABS { return; }
    let resize = |mut c: ClientOptions| {
        if tab == 0 { (c.chat_width, c.chat_rows) = (width, rows); }
        else { c.chat_pane_sizes[tab - 1] = Some([width, rows]); }
        c
    };
    set_client(resize(kept_client()));
    if let Err(e) = write_client(resize(read_client())) {
        crate::say(&format!("The chat size could not be saved: {e}"));
    }
}

fn write_client(mine: ClientOptions) -> Result<(), String> {
    let me = place();
    let mut shared = read_shared();
    shared.controller[me] = mine.controller[me];
    shared.slow_unfocused[me] = mine.slow_unfocused[me];
    shared.capture = mine.capture;
    shared.background_sound = mine.background_sound;
    shared.update_notices = mine.update_notices;
    shared.language = mine.language;
    shared.language_auto = mine.language_auto;
    if me == 0 {
        store::write(CLIENT_FILE, ClientOptions { controller: shared.controller, slow_unfocused: shared.slow_unfocused, ..mine }.to_text().as_bytes())?;
    } else {
        store::write(&own_file("client", me), mine.rows_text().as_bytes())?;
        store::write(CLIENT_FILE, shared.to_text().as_bytes())?;
    }
    FILE_SHARED.with(|f| f.set(Some((shared.capture, shared.background_sound, shared.update_notices, shared.language, shared.language_auto))));
    settings_write("client", mine.rows_text().as_bytes())
}

thread_local! {
    /// The client's settings now (`client`) and the place they are this
    /// window's for: read from the store the first time they are asked for,
    /// and again if the place changed (a page learns its place a moment after
    /// it starts).
    static CLIENT: Cell<Option<(usize, ClientOptions)>> = const { Cell::new(None) };
    /// The frame rate when none was chosen (`set_platform_rate`).
    static PLATFORM_RATE: Cell<FrameRate> = const { Cell::new(FrameRate::Display) };
    /// The device's preset (`note_device`), none before its adapter is made.
    static RECOMMENDED: Cell<Option<crate::presets::Preset>> = const { Cell::new(None) };
    /// When the next capped frame is due (`now_ms`'s clock).
    static FRAME_DUE: Cell<f64> = const { Cell::new(0.0) };
    /// The display's refresh, in ms (`set_display_refresh`).
    static DISPLAY_GAP: Cell<f64> = const { Cell::new(1000.0 / 60.0) };
    /// Whether this window is not the one in front (`set_in_back`, natively).
    static IN_BACK: Cell<bool> = const { Cell::new(false) };
    /// What the windows share as `client.opt` last had it (`look_shared`):
    /// Capture Controller, Sound in Background, Update Notices, Language and
    /// Auto Download.
    static FILE_SHARED: Cell<Option<(bool, bool, bool, &'static str, bool)>> = const { Cell::new(None) };
}

/// The client's settings now: what this window kept (`read_client`), as the
/// page changed them since, less what the server turns off (`qol`).
pub fn client() -> ClientOptions {
    qol::masked(kept_client())
}

/// The client's settings as this window keeps them, whatever the server
/// turns off (`qol`): what Save Changes writes.
fn kept_client() -> ClientOptions {
    let me = cache_key();
    CLIENT.with(|c| match c.get() {
        Some((p, v)) if p == me => v,
        _ => {
            let v = read_client();
            c.set(Some((me, v)));
            FILE_SHARED.with(|f| f.set(Some((v.capture, v.background_sound, v.update_notices, v.language, v.language_auto))));
            v
        }
    })
}

/// Changes them (the Extended page, as its rows move); kept only by Save
/// Changes (`save`).
pub fn set_client(v: ClientOptions) {
    let v = qol::unmasked(v, kept_client());
    let me = cache_key();
    CLIENT.with(|c| c.set(Some((me, v))));
}

/// The game's own UI on a server that asks for it (go-eqoa-server's
/// `world.vanilla_ui`, `net::session::OP_VANILLA_UI`; the owner, 2026-11-18,
/// for the Vanilla Test shard: "disable all quality of life settings like
/// map, minimap, level display, dps meter, custom colors, the character stats
/// showing 350/500", "also no quest helper"). The server names, a bit each,
/// which of this client's own additions are off for the session (`set_off`,
/// from `Play::frame`); `client()` then reads each one's rows as off (the
/// numbers' colours Default), while what the player chose is kept as it was
/// (`set_client` keeps a row that is off as it stood; Save Changes writes the
/// player's own), so another server, or the next connection before the server
/// says, has them back. Extended's rows that are off say so ("Off on this
/// server") and do not change. A server that never sends the message turns
/// nothing off.
pub mod qol {
    use super::automation;
    use super::ClientOptions;
    use std::cell::Cell;

    /// The map (M) and the minimap (N) OFF BY DEFAULT, not locked: read
    /// from `map_here` and `minimap_here`, which Extended's rows and N turn
    /// and Save Changes keeps (the owner, 2026-11-18: "minimap and map can
    /// work but make it toggled off by default in extended"). Waypoints, Map
    /// Markers, the community's marks and the pointer go with the map; its
    /// quest marks are the Quest Helper's (`QUEST_HELPER`, locked off).
    pub const MAP: u32 = 1 << 0;
    /// The Quest Helper: the guide, the tracker, the map's and the minimap's
    /// quest marks and the marks over quest NPCs' heads.
    pub const QUEST_HELPER: u32 = 1 << 1;
    /// Extra target information (Target Level and Target of Target).
    pub const TARGET_LEVEL: u32 = 1 << 2;
    /// The DPS meter.
    pub const DPS_METER: u32 = 1 << 3;
    /// Number Colors and Merc Colors: every number the game's colour.
    pub const NUMBER_COLORS: u32 = 1 << 4;
    /// Character > Summary's stat caps ("346/435"): the value alone and the
    /// game's column widths (`trainer`); and the Stat Window (`statwnd`).
    pub const STAT_CAPS: u32 = 1 << 5;
    /// Others' power under their health (Power Bars), and the health numbers
    /// over the bars (Health Numbers).
    pub const POWER_BARS: u32 = 1 << 6;
    /// The buff window: the game's effects strip (and its Buff Timers).
    pub const BUFF_WINDOW: u32 = 1 << 7;
    /// The pet's effects under its bar (Pet Effects).
    pub const PET_EFFECTS: u32 = 1 << 8;
    /// Auto-cast on the quick bars and Auto Target (and Mouseover Casting,
    /// Auto Loot and Attack With Abilities, the client's other automation;
    /// Coach Talk on Arrival, and Strafe Speed's Match Forward, a change to
    /// the walk the game's own UI keeps out: Live petition 5633).
    pub const AUTO_CAST: u32 = 1 << 9;
    /// Item links in chat (Item Links) OFF BY DEFAULT, not locked: read from
    /// `item_links_here`, the player's to turn there (plain names until then).
    pub const ITEM_LINKS: u32 = 1 << 10;
    /// Ability Bars 3 and 4 and Stacked Spell Bars: the game's two bars, its
    /// carousel (and its slots' own icons: Item Slot Icons at Slot).
    pub const SPELL_BARS: u32 = 1 << 11;
    /// An [OG] account's (go-eqoa-server's `world.og_accounts`; the owner,
    /// 2026-11-18: "[OG] tag shows players you opt-out of the QoL changes to
    /// EQOA and only use the most basic upgrades like FPS, widescreen, no
    /// touchscreen, no mouse"): `MAP` and `ITEM_LINKS` LOCKED off, not off by
    /// default: their rows read Off on this server and do not turn, M and N
    /// open nothing.
    pub const LOCKED: u32 = 1 << 12;
    /// No mouse in the world (an [OG] account's): its buttons, its motion and
    /// its wheel do nothing there (`viewer`); the keyboard and the
    /// controllers play.
    pub const NO_MOUSE: u32 = 1 << 13;
    /// No touch in the world (an [OG] account's): the touch pad is not drawn
    /// and a finger does nothing there (`viewer`).
    pub const NO_TOUCH: u32 = 1 << 14;
    /// Follow takes group members only, as CLIENT's `ToggleFollow` does
    /// (word 1195 else): go-eqoa-server's `world.follow_any_player` false,
    /// `QoLFollowGroupOnly`, sent to every session there (Live petition 5400,
    /// Innoruuk: "Auto follow currently allowing to auto follow people not in
    /// group"; the owner 2026-11-21: group only on Live). A server that never
    /// sends it keeps any player followable (the owner, 2026-11-11).
    pub const FOLLOW_GROUP_ONLY: u32 = 1 << 15;

    thread_local! {
        static OFF: Cell<u32> = const { Cell::new(0) };
    }

    /// What the server turns off now (the session's, `Play::frame`); 0 with
    /// none said, and out of the world.
    pub fn set_off(bits: u32) {
        OFF.with(|o| o.set(bits));
    }

    /// Whether the server turns `bit` off.
    pub fn off(bit: u32) -> bool {
        OFF.with(|o| o.get()) & bit != 0
    }

    /// The bit an Extended row (its item) belongs to, none for a row the
    /// server never turns off.
    pub fn of_item(item: i32) -> Option<u32> {
        Some(match item {
            44 | 45 | 85 => QUEST_HELPER,
            crate::options::TARGET_OF_TARGET => TARGET_LEVEL,
            70..=72 | crate::options::DPS_COLUMNS | crate::options::DPS_SORT | crate::options::DPS_HIDE_MERCS | crate::options::DPS_MERC_ROWS | crate::options::DPS_LINES => DPS_METER,
            64..=69 | 80 | 81 | crate::numcolor::TAKEN_ITEM | crate::options::COMBAT_TEXT => NUMBER_COLORS,
            86 | crate::options::HEALTH_NUMBERS => POWER_BARS,
            83 | crate::options::BUFF_TIMERS | crate::options::BLOOD_COUNT => BUFF_WINDOW,
            crate::options::STAT_WINDOW | crate::options::STAT_MAXES => STAT_CAPS,
            58 | crate::options::GROUP_EFFECTS | crate::options::NPC_DEBUFFS => PET_EFFECTS,
            78 | 79 | crate::options::AUTO_HEAL_GROUP | crate::options::AUTO_TARGET_SWAP | crate::options::AUTO_TAKE_TURNS | crate::options::MOUSEOVER_CAST | crate::options::AUTO_LOOT | crate::options::ATTACK_ABILITIES | crate::options::COACH_TALK | crate::options::STRAFE_SPEED => AUTO_CAST,
            22 | 90 | crate::options::SPELL_BAR_LAYOUT | crate::options::UTILITY_LAYOUT | crate::options::SPELL_BAR_SIZE | crate::options::ITEM_ICONS | crate::options::BAR_COUNTS | crate::options::ITEM_QUICKBARS | crate::options::SPELL_COOLDOWNS => SPELL_BARS,
            _ => return None,
        })
    }

    /// Whether Extended's row `item` is the map's, the minimap's or Item Links', off
    /// by default on this server (`MAP`) but the player's to turn.
    pub fn item_default_off(item: i32) -> bool {
        !off(LOCKED) && ((off(MAP) && matches!(item, 41 | 42)) || (off(ITEM_LINKS) && item == 73))
    }

    /// Whether Extended's row `item` is off on this server (the map's, the
    /// minimap's and Item Links' too where they are `LOCKED`).
    pub fn item_off(item: i32, target_level: i32) -> bool {
        if item == target_level {
            return off(TARGET_LEVEL);
        }
        if off(LOCKED) && ((off(MAP) && matches!(item, 41 | 42)) || (off(ITEM_LINKS) && item == 73)) {
            return true;
        }
        // the Bags grid and Compare Gear: the game's list on an [OG] account
        if off(LOCKED) && matches!(item, crate::options::INVENTORY_STYLE | crate::options::BAG_SORT | crate::options::COMPARE_GEAR) {
            return true;
        }
        of_item(item).is_some_and(off) || automation::item_off(item)
    }

    /// `c` as the server leaves it: each addition it turns off read as off.
    pub fn masked(mut c: ClientOptions) -> ClientOptions {
        if off(MAP) {
            (c.map, c.minimap) = if off(LOCKED) { (false, false) } else { (c.map_here, c.minimap_here) };
        }
        if off(QUEST_HELPER) {
            (c.quest_helper, c.quest_markers, c.quest_tracker, c.head_marks) = (false, false, false, false);
        }
        if off(TARGET_LEVEL) {
            c.target_level = false;
            c.target_of_target_bar = false;
        }
        if off(STAT_CAPS) {
            (c.stat_window, c.stat_maxes) = (false, false);
        }
        if off(DPS_METER) {
            c.dps_meter = false;
            c.dps_hide_mercenary = false;
            c.dps_merc_rows = false;
        }
        if off(NUMBER_COLORS) {
            c.number_colors = [0; crate::numcolor::ROWS];
            c.combat_text = crate::damage::Layout::Classic;
        }
        if off(POWER_BARS) {
            (c.power_bars, c.health_numbers) = (false, false);
        }
        if off(BUFF_WINDOW) {
            (c.buff_window, c.buff_timers, c.blood_count) = (false, false, false);
        }
        if off(PET_EFFECTS) {
            (c.pet_effects, c.group_effects, c.npc_debuffs) = (false, false, super::DebuffIcons::Off);
        }
        if off(AUTO_CAST) {
            (c.auto_cast, c.auto_target, c.mouseover_cast, c.auto_loot, c.attack_abilities) = (false, false, super::MouseoverCast::Off, false, false);
            c.auto_heal_group = false;
            c.auto_target_swap = false;
            c.auto_take_turns = false;
            (c.coach_talk, c.strafe_match) = (false, false);
        }
        if off(ITEM_LINKS) {
            c.item_links = c.item_links_here && !off(LOCKED);
        }
        if off(SPELL_BARS) {
            (c.ability_bars, c.stacked_bars, c.spell_bar_layout, c.utility_layout) = (super::ABILITY_BARS_GAME, false, crate::hudmenu::Layout::Stacked, crate::hudmenu::UtilityLayout::UpperLeft);
            (c.item_icons, c.spell_cooldowns, c.second_item_bar) = (false, false, false);
            c.bar_counts = false;
        }
        automation::mask(&mut c);
        c
    }

    /// `v`, a change made to `masked` settings, with each row the server
    /// turns off put back as `kept` has it: the player's own choice stays.
    pub fn unmasked(mut v: ClientOptions, kept: ClientOptions) -> ClientOptions {
        if off(MAP) {
            // the rows turned here are this server's kind's own; locked, none
            // turns and each stays as kept
            (v.map_here, v.minimap_here) = if off(LOCKED) { (kept.map_here, kept.minimap_here) } else { (v.map, v.minimap) };
            (v.map, v.minimap) = (kept.map, kept.minimap);
        }
        if off(QUEST_HELPER) {
            (v.quest_helper, v.quest_markers, v.quest_tracker, v.head_marks) = (kept.quest_helper, kept.quest_markers, kept.quest_tracker, kept.head_marks);
        }
        if off(TARGET_LEVEL) {
            v.target_level = kept.target_level;
            v.target_of_target_bar = kept.target_of_target_bar;
        }
        if off(STAT_CAPS) {
            (v.stat_window, v.stat_maxes) = (kept.stat_window, kept.stat_maxes);
        }
        if off(DPS_METER) {
            v.dps_meter = kept.dps_meter;
            v.dps_hide_mercenary = kept.dps_hide_mercenary;
            v.dps_merc_rows = kept.dps_merc_rows;
        }
        if off(NUMBER_COLORS) {
            v.number_colors = kept.number_colors;
        }
        if off(POWER_BARS) {
            (v.power_bars, v.health_numbers) = (kept.power_bars, kept.health_numbers);
        }
        if off(BUFF_WINDOW) {
            (v.buff_window, v.buff_timers, v.blood_count) = (kept.buff_window, kept.buff_timers, kept.blood_count);
        }
        if off(PET_EFFECTS) {
            (v.pet_effects, v.group_effects, v.npc_debuffs) = (kept.pet_effects, kept.group_effects, kept.npc_debuffs);
        }
        if off(AUTO_CAST) {
            (v.auto_cast, v.auto_target, v.mouseover_cast, v.auto_loot, v.attack_abilities) = (kept.auto_cast, kept.auto_target, kept.mouseover_cast, kept.auto_loot, kept.attack_abilities);
            v.auto_heal_group = kept.auto_heal_group;
            v.auto_target_swap = kept.auto_target_swap;
            v.auto_take_turns = kept.auto_take_turns;
            (v.coach_talk, v.strafe_match) = (kept.coach_talk, kept.strafe_match);
        }
        if off(ITEM_LINKS) {
            v.item_links_here = if off(LOCKED) { kept.item_links_here } else { v.item_links };
            v.item_links = kept.item_links;
        }
        if off(SPELL_BARS) {
            (v.ability_bars, v.stacked_bars, v.spell_bar_layout, v.utility_layout) = (kept.ability_bars, kept.stacked_bars, kept.spell_bar_layout, kept.utility_layout);
            (v.item_icons, v.spell_cooldowns, v.second_item_bar) = (kept.item_icons, kept.spell_cooldowns, kept.second_item_bar);
            v.bar_counts = kept.bar_counts;
        }
        automation::unmask(&mut v, &kept);
        v
    }
}

/// What the server lets this client do by itself (`net::session::
/// OP_AUTOMATION`, go-eqoa-server's `world.automation_limits`; jibrish,
/// 2026-12-22, for Vanilla: "Auto cast and the macro system is too crazy"):
/// auto-cast only buffs on the player alone or its pet, and an Alchemist's
/// recipes (`autocast::Limits`, by the server's word on each spell), and no
/// macro toggle or repeat. Auto Target and Auto Loot stay. A GM may let a player keep
/// any of them (one with a disability): its bit is then not set. The player's own settings
/// stay as they stood, as `qol`'s do; a server that says nothing limits nothing.
pub mod automation {
    use super::ClientOptions;
    use std::cell::Cell;

    pub const ATTACKS: u32 = 1 << 0;
    pub const HEALS: u32 = 1 << 1;
    pub const GROUP_SPELLS: u32 = 1 << 2;
    pub const PET_SUMMONS: u32 = 1 << 3;
    pub const MACRO_TOGGLE: u32 = 1 << 4;
    pub const MACRO_REPEAT: u32 = 1 << 5;

    thread_local! {
        static OFF: Cell<u32> = const { Cell::new(0) };
    }

    /// What is off now (the session's, `Play::server_ui`); 0 with no limits.
    pub fn set_off(bits: u32) {
        OFF.with(|o| o.set(bits));
    }

    pub fn off(bit: u32) -> bool {
        OFF.with(|o| o.get()) & bit != 0
    }

    /// Whether Extended's row `item` is off by the limits.
    pub(super) fn item_off(item: i32) -> bool {
        match item {
            crate::options::AUTO_HEAL_GROUP => off(HEALS),
            crate::options::AUTO_TAKE_TURNS => off(ATTACKS),
            _ => false,
        }
    }

    pub(super) fn mask(c: &mut ClientOptions) {
        if off(HEALS) {
            c.auto_heal_group = false;
        }
        if off(ATTACKS) {
            c.auto_take_turns = false;
        }
    }

    /// Each setting `mask` read as off back as the player has it.
    pub(super) fn unmask(v: &mut ClientOptions, kept: &ClientOptions) {
        if off(HEALS) {
            v.auto_heal_group = kept.auto_heal_group;
        }
        if off(ATTACKS) {
            v.auto_take_turns = kept.auto_take_turns;
        }
    }
}

/// The frame rate used until the player chooses one in Video options.
#[cfg(any(target_os = "android", target_arch = "wasm32", test))]
pub fn set_platform_rate(r: FrameRate) {
    PLATFORM_RATE.with(|p| p.set(r));
}

/// The follow orbit's zoom-out ceiling now (Camera Distance).
pub fn camera_distance() -> f32 {
    client().camera_distance as f32
}

/// Fog now, 0 (off) to `fog::STEPS`, the game's at `fog::GAME`.
pub fn fog() -> u8 {
    client().fog
}

/// Flora's, Environment's and Weather's whole: the game's, all of it drawn.
pub const SHARE_FULL: u8 = 100;
/// Their sliders' step.
pub const SHARE_STEP: u8 = 10;

/// Whether the thing of `key` is drawn at `share` (Flora's, Environment's,
/// Weather's): every one at `SHARE_FULL`, so the game's picture is not
/// touched, none at 0; between, a fixed `share` in a hundred of the keys,
/// each the same at every frame, and a key kept at a share kept at every
/// share above it (a slider moved up only adds).
pub fn share_keeps(key: u64, share: u8) -> bool {
    if share >= SHARE_FULL {
        return true;
    }
    // splitmix64's finaliser: neighbouring keys spread over the hundred
    let mut z = key.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    z % (SHARE_FULL as u64) < (share as u64)
}

/// A share's line in client.opt: none at `SHARE_FULL`, `off` at 0 (what the
/// On/Off rows' builds wrote and read), else its number.
fn share_text(v: u8) -> Option<String> {
    match v {
        SHARE_FULL => None,
        0 => Some("off".into()),
        v => Some(v.to_string()),
    }
}

/// A share read off client.opt: `on` all of it, `off` none, or a number of
/// the sliders' steps; anything else None (the default kept).
fn share_of(v: &str) -> Option<u8> {
    match v {
        "on" => Some(SHARE_FULL),
        "off" => Some(0),
        v => v.parse::<u8>().ok().filter(|v| *v <= SHARE_FULL && v % SHARE_STEP == 0),
    }
}

/// Whether the camera shakes as the game shakes it (Screen Shake).
pub fn screen_shake() -> bool {
    client().screen_shake
}

/// A/D Keys now: true when A and D turn (`ClientOptions::ad_turn`).
pub fn ad_turn() -> bool {
    let c = client();
    // a one-handed layout's camera has no hand of its own (`onehand`)
    c.ad_turn || c.onehand.layout.keyboard()
}

/// Snap Turn's choices in the row's order, in degrees; 0 Smooth.
pub const SNAP_TURNS: [u8; 3] = [0, 30, 45];
pub const SNAP_TURN_DEFAULT: u8 = 30;

/// VSync now: the player's natively, always on in a page (the browser
/// paces its frames).
pub fn vsync() -> bool {
    cfg!(target_arch = "wasm32") || client().vsync
}

/// The display's refresh as the window's monitor reports it (mHz; 60 Hz when
/// it reports none), the gap the loop keeps with VSync off and Frame Rate the
/// display's.
pub fn set_display_refresh(millihertz: Option<u32>) {
    DISPLAY_GAP.with(|g| g.set(millihertz.filter(|&m| m >= 1000).map_or(1000.0 / 60.0, |m| 1_000_000.0 / m as f64)));
}

/// Capture Controller now: one setting for every window of the client.
pub fn capture() -> bool {
    client().capture
}

/// Sound in Background now: one setting for every window of the client.
/// Master Volume's steps, in percent: finer near silence, where a step is
/// heard most.
pub const MASTER_VOLUMES: [u8; 16] = [0, 1, 2, 5, 10, 15, 20, 25, 30, 40, 50, 60, 70, 80, 90, 100];

/// Master Volume a step down (`d` < 0) or up from `v`, stopping at the ends
/// (a value kept off the steps goes to the next one its way).
pub fn master_volume_step(v: u8, d: i32) -> u8 {
    if d < 0 {
        MASTER_VOLUMES.iter().rev().copied().find(|&s| s < v).unwrap_or(v)
    } else {
        MASTER_VOLUMES.iter().copied().find(|&s| s > v).unwrap_or(v)
    }
}

/// Master Volume now, as a gain (1 the game's).
pub fn master_gain() -> f32 {
    client().master_volume.min(100) as f32 / 100.0
}

pub fn background_sound() -> bool {
    client().background_sound
}

/// Ability Bars now: how many the HUD and the spell book show, with the
/// expansion's second bar (`Play::ability_bars`).
pub fn ability_bars() -> u8 {
    client().ability_bars
}

/// NPC/PC Display now: how many entity slots to keep where the server offers
/// more than the game's (`Play::agree_entity_view`).
pub fn entity_slots() -> usize {
    client().entity_slots as usize
}

/// NPC/PC Distance now: how far NPCs and players are drawn (`lod`), and
/// looked for where the server offers more (`Play::agree_entity_view`).
pub fn entity_view() -> u16 {
    client().entity_view
}

/// Name Distance now: how far from where the game's camera could be a name
/// plate is drawn (`play::PlateView`).
pub fn name_distance() -> f32 {
    client().name_distance as f32
}

/// Overlapping Names now: Show (true), every name plate kept, or Hide, the
/// game's rule (`play::PlateView`).
pub fn overlapping_names() -> bool {
    client().overlapping_names
}

/// The Raid List (`raidlist`).
pub fn raid_list() -> bool {
    client().raid_list
}

/// Pet Effects: the pet's effects under its bar (`hud`).
pub fn pet_effects() -> bool {
    client().pet_effects
}

/// Group Effects: the group members' effects as tiny icons beside their bars
/// (`hud`).
pub fn group_effects() -> bool {
    client().group_effects
}

/// Debuff Icons: the player's effects on creatures shown anywhere (the server
/// asked for them: `Session::agree_npc_debuffs`).
pub fn npc_debuffs() -> bool {
    client().npc_debuffs != DebuffIcons::Off
}

/// Debuff Icons' place now (`DebuffIcons`).
pub fn debuff_icons() -> DebuffIcons {
    client().npc_debuffs
}

/// Where Debuff Icons shows the player's effects on creatures (petitions 2997,
/// 3020).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DebuffIcons {
    /// the target's, in the target box beside its con (`hud`)
    #[default]
    Target,
    /// every creature's, under its name plate (`play::debuff_quads`)
    Plate,
    Off,
}

impl DebuffIcons {
    pub fn name(self) -> &'static str {
        match self {
            DebuffIcons::Target => "Target Window",
            DebuffIcons::Plate => "Name Plate",
            DebuffIcons::Off => "Off",
        }
    }

    /// The next (`d` > 0) or the one before.
    pub fn step(self, d: i32) -> Self {
        let all = [DebuffIcons::Target, DebuffIcons::Plate, DebuffIcons::Off];
        let i = all.iter().position(|&m| m == self).unwrap_or(0) as i32;
        all[(i + d.signum()).rem_euclid(3) as usize]
    }
}

/// Buff Window: the client's own effects window (`buffwnd`).
pub fn buff_window() -> bool {
    client().buff_window
}

/// Buff Timers: the Buff Window's icons carry their time left (`buffwnd`).
pub fn buff_timers() -> bool {
    client().buff_timers
}

/// Stat Maximums on (`ClientOptions::stat_maxes`).
pub fn stat_maxes() -> bool {
    client().stat_maxes
}

/// Blood Count on (`ClientOptions::blood_count`).
pub fn blood_count() -> bool {
    client().blood_count
}

/// Stat Window: the client's panel of the stat channel (`statwnd`).
pub fn stat_window() -> bool {
    client().stat_window
}

/// Compare Gear (petition 3118, `compare`): where the comparison is drawn.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CompareGear {
    /// in the Bags grid only
    #[default]
    Bags,
    /// in the Bags grid and the Retail List, and beside an item inspected
    /// outside the pack: a chat link's, a merchant's, an auction's
    /// (`compare::Inspection`, Heirloom ticket 4032)
    Always,
    Off,
}

impl CompareGear {
    pub fn name(self) -> &'static str {
        match self {
            CompareGear::Bags => "Bags Only",
            CompareGear::Always => "Always",
            CompareGear::Off => "Off",
        }
    }

    /// The next (`d` > 0) or the one before.
    pub fn step(self, d: i32) -> Self {
        let all = [CompareGear::Bags, CompareGear::Always, CompareGear::Off];
        let i = all.iter().position(|&m| m == self).unwrap_or(0) as i32;
        all[(i + d.signum()).rem_euclid(3) as usize]
    }
}

/// Inventory Style at Bags: the pack as a grid (`bags`). An [OG] account's
/// (`qol::LOCKED`, the owner's "opt-out of the QoL changes") is the game's
/// list whatever is kept.
pub fn inventory_bags() -> bool {
    client().inventory_bags && !qol::off(qol::LOCKED)
}

/// Bag Sort now.
pub fn bag_sort() -> crate::bags::Sort {
    client().bag_sort
}

/// Bag Sort turned and kept (the Bags grid's own Sort button), as Save
/// Changes keeps it.
pub fn set_bag_sort(sort: crate::bags::Sort) -> Result<(), String> {
    set_client(ClientOptions { bag_sort: sort, ..client() });
    save_client()
}

/// Bank Sort now (petition 3843).
pub fn bank_sort() -> crate::bank::Sort {
    client().bank_sort
}

/// Bank Sort turned and kept (the bank's Sort button, or its ○), as Bag
/// Sort is.
pub fn set_bank_sort(sort: crate::bank::Sort) -> Result<(), String> {
    set_client(ClientOptions { bank_sort: sort, ..client() });
    save_client()
}

/// Whether the comparison is drawn in the view shown (`bags` the grid's):
/// never on an [OG] account's.
pub fn compare_gear(bags: bool) -> bool {
    !qol::off(qol::LOCKED)
        && match client().compare_gear {
            CompareGear::Bags => bags,
            CompareGear::Always => true,
            CompareGear::Off => false,
        }
}

/// Mouseover Casting's order (petition 2960, `Play::mouseover_target`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseoverCast {
    #[default]
    Off,
    /// the friend under the mouse before the target
    MouseoverFirst,
    /// the target when it is a friend, else the friend under the mouse
    TargetFirst,
}

impl MouseoverCast {
    pub fn name(self) -> &'static str {
        match self {
            MouseoverCast::Off => "Off",
            MouseoverCast::MouseoverFirst => "Mouseover First",
            MouseoverCast::TargetFirst => "Target First",
        }
    }

    /// The next (`d` > 0) or the one before.
    pub fn step(self, d: i32) -> Self {
        let all = [MouseoverCast::Off, MouseoverCast::MouseoverFirst, MouseoverCast::TargetFirst];
        let i = all.iter().position(|&m| m == self).unwrap_or(0) as i32;
        all[(i + d.signum()).rem_euclid(3) as usize]
    }
}

/// Mouseover Casting now.
pub fn mouseover_cast() -> MouseoverCast {
    client().mouseover_cast
}

/// Spell Cooldowns: the bars' icons show their recast time (`hudmenu`).
pub fn spell_cooldowns() -> bool {
    client().spell_cooldowns
}

/// The smallest Hotkey Label Size % (petition 2945).
pub const HOTKEY_LABEL_MIN: u8 = 40;

/// Hotkey Label Size %: the most of the font the PC bars' key names are drawn
/// at (`hudmenu::shortcut_label` fits them to their slot's top half).
/// Chat Text Size's least, the game's and most (`ClientOptions::chat_text_size`):
/// the game's is ArialUI's own height, every chat row 4 less (17).
pub const CHAT_TEXT_MIN: u8 = 14;
pub const CHAT_TEXT_GAME: u8 = 21;
pub const CHAT_TEXT_MAX: u8 = 32;

/// The chat windows' text height (Chat Text Size), in frame pixels.
pub fn chat_text_size() -> u8 {
    client().chat_text_size.clamp(CHAT_TEXT_MIN, CHAT_TEXT_MAX)
}

/// Chat Text Size over the game's: what the chat's text is scaled by
/// (`ui::TextScale`), 1 at the game's.
pub fn chat_text_scale() -> f32 {
    f32::from(chat_text_size()) / f32::from(CHAT_TEXT_GAME)
}

pub fn hotkey_label_scale() -> f32 {
    f32::from(client().hotkey_label_scale.clamp(HOTKEY_LABEL_MIN, 100)) / 100.0
}

/// Item Slot Icons at Item: an item quick slot shows its item's own icon
/// (`hudmenu`).
pub fn item_icons() -> bool {
    client().item_icons
}

/// Bar Counts (Heirloom petition 4928), off where the server turns the
/// spell bars' extras off (`qol::SPELL_BARS`).
pub fn bar_counts() -> bool {
    client().bar_counts
}

/// The Stat Window shown or hidden (F4, `/stats`), kept as Save Changes keeps
/// it.
pub fn set_stat_window(on: bool) -> Result<(), String> {
    set_client(ClientOptions { stat_window: on, ..client() });
    save_client()
}

/// The EQOA button's choices made on the HUD itself (`eqoamenu`: it shown or hidden, its
/// slots, the DPS meter's switch), kept as Save Changes keeps them.
pub fn keep_eqoa(c: ClientOptions) -> Result<(), String> {
    set_client(ClientOptions { eqoa_button: c.eqoa_button, eqoa_slots: c.eqoa_slots, dps_meter: c.dps_meter, ..client() });
    save_client()
}

/// Quest Markers over the heads: the "!" and "?" over quest NPCs' names
/// (`Play::plates`).
pub fn head_marks() -> bool {
    client().head_marks
}

/// Target Level: the target's level in the target box where the server
/// offers it (`hud::draw_target`).
pub fn target_level() -> bool {
    client().target_level
}

pub fn target_of_target_bar() -> bool {
    client().target_of_target_bar
}

/// Power Bars: others' power under their health in the group's bars, the
/// pet's bar and the raid list (`hud`, `raidlist`).
pub fn power_bars() -> bool {
    client().power_bars
}

/// Health Numbers: the health as a percentage over the group's, the pet's
/// and the target's bars and in the raid list's rows (`hud`, `raidlist`).
pub fn health_numbers() -> bool {
    let c = client();
    c.health_numbers || (!qol::off(qol::POWER_BARS) && c.vision.cue(crate::accessibility::Cue::Meters))
}

/// Raid Mercenaries: the raid list draws the raid's mercs' rows (Shown) or
/// its players' alone (Hidden, the default).
pub fn raid_mercs() -> bool {
    client().raid_mercs
}

/// Loading Tips: a tip on every loading screen (`tips`).
pub fn point_popups() -> bool {
    client().point_popups
}

/// Loading Tips: a line on every loading screen.
pub fn loading_tips() -> bool {
    client().loading_tips
}

/// Own Name Plate now (petition 3081).
pub fn own_plate() -> bool {
    client().own_plate
}

/// Mercenary Names now: whose mercs' name plates are drawn.
pub fn merc_names() -> MercNames {
    client().merc_names
}

/// Mercenaries > Visibility now: whether others', the group's and the
/// raid's mercs are drawn (others' Hidden by default, the others Shown).
pub fn mercs_shown() -> (bool, bool, bool) {
    let c = client();
    (c.merc_others, c.merc_group, c.merc_raid)
}

/// Others' Mercs set by a typed /hide mercs or /show mercs
/// (`Play::note_typed_hide_mercs`), kept at once as the HUD Scale is.
pub fn keep_merc_others(shown: bool) {
    let c = kept_client();
    if c.merc_others == shown {
        return;
    }
    let next = ClientOptions { merc_others: shown, ..c };
    CLIENT.with(|k| k.set(Some((cache_key(), next))));
    if let Err(e) = write_client(next) {
        crate::say(&format!("Others' Mercs was not kept: {e}"));
    }
}

/// Mercenary Names (Mercenaries > Visibility): which mercenaries' name plates (and the
/// hirer's tag under them) are drawn. Only mercs the server names as mercs
/// (0x7E5B); a merc's pet, an NPC or a player keeps its plate.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MercNames {
    /// every merc's, as before
    #[default]
    Show,
    /// the player's own merc's only (the server names its hirer)
    Others,
    /// none
    All,
}

impl MercNames {
    pub fn name(self) -> &'static str {
        match self {
            MercNames::Show => "Show",
            MercNames::Others => "Hide Others",
            MercNames::All => "Hide All",
        }
    }

    /// The next (`d` > 0) or the one before.
    pub fn step(self, d: i32) -> Self {
        let all = [MercNames::Show, MercNames::Others, MercNames::All];
        let i = all.iter().position(|&m| m == self).unwrap_or(0) as i32;
        all[(i + d.signum()).rem_euclid(3) as usize]
    }
}

/// Coach Talk on Arrival now (petition 3091): off where the server turns the
/// automation off (`qol::AUTO_CAST`).
pub fn coach_talk() -> bool {
    client().coach_talk
}

/// Strafe Speed's Match Forward now (petition 5633): off where the server
/// turns the automation off (`qol::AUTO_CAST`).
pub fn strafe_match() -> bool {
    client().strafe_match
}

/// Minimap Colors now (petition 3092): each role's choice, and Spell
/// Merchants Shown's My Class.
pub fn minimap_colors() -> ([crate::numcolor::Choice; crate::minimapcolor::ROLES], bool) {
    let c = client();
    (c.minimap_colors, c.minimap_spells_mine)
}

/// Number Colors now: each row's choice (`numcolor`).
pub fn number_colors() -> [crate::numcolor::Choice; crate::numcolor::ROWS] {
    client().number_colors
}

/// Combat Text now: the game's numbers or Split Rows (`damage`); the game's
/// where the server turns Number Colors off (an [OG] account).
pub fn combat_text() -> crate::damage::Layout {
    client().combat_text
}

/// The floating numbers' sizes now, in percent (`numsize`).
pub fn number_sizes() -> [u8; crate::numsize::ROWS] {
    client().number_sizes
}

/// The DPS Meter (`dpsmeter`).
pub fn dps_meter() -> bool {
    client().dps_meter
}

/// The Faction Tracker (`factiontrack`): on, and how it shows the standing.
pub fn faction_track() -> (bool, crate::factiontrack::Style) {
    let c = client();
    (c.faction_track, c.faction_track_style)
}

/// Item Links (`itemlink`).
pub fn item_links() -> bool {
    client().item_links
}

/// Auto-Cast (`autocast`).
pub fn auto_cast() -> bool {
    client().auto_cast
}

/// Auto Target (`autocast`).
pub fn auto_target() -> bool {
    client().auto_target
}

/// Auto-Cast Group Heals (Heirloom petition 3915), off where the server
/// turns auto-cast off (`qol::AUTO_CAST`).
pub fn auto_heal_group() -> bool {
    client().auto_heal_group
}

/// Auto Target Swap (Heirloom petition 3921), off where the server turns
/// auto-cast off (`qol::AUTO_CAST`).
pub fn auto_target_swap() -> bool {
    client().auto_target_swap
}

/// Auto-Cast Take Turns (Heirloom petitions 4909, 4910), off where the
/// server turns auto-cast off (`qol::AUTO_CAST`).
pub fn auto_take_turns() -> bool {
    client().auto_take_turns
}

/// Weapon Swap Back (work board 1581).
pub fn weapon_swap_back() -> bool {
    client().weapon_swap_back
}

/// Auto Weapon Swap (jibrish, 2026-12-07).
pub fn auto_weapon_swap() -> bool {
    client().auto_weapon_swap
}

/// Auto Loot (Heirloom petition 3008), off where the server turns
/// auto-cast off (`qol::AUTO_CAST`).
pub fn auto_loot() -> bool {
    client().auto_loot
}

/// Attack With Abilities (Heirloom petition 3015), off where the server
/// turns auto-cast off (`qol::AUTO_CAST`).
pub fn attack_abilities() -> bool {
    client().attack_abilities
}

/// R2 Channel Switch (Extended > UI > Chat; the server owner, 2026-11-18).
pub fn r2_channels() -> bool {
    client().r2_channels
}

/// Hold to Scroll (`ClientOptions::hold_scroll`).
pub fn hold_scroll() -> bool {
    client().hold_scroll
}

/// Chat Always Shown (Extended > UI > Chat; ticket 1914).
pub fn chat_always() -> bool {
    client().chat_always
}

/// Auto Save Options (Extended > Other > General; ticket 2002).
pub fn auto_save() -> bool {
    client().auto_save
}

/// The account's quick-chat menus as `quickchat::shared_text` keeps them (Same
/// Shortcuts on Every Character, ticket 1987): None with no account known or
/// none kept.
pub fn account_shortcuts() -> Option<Vec<u8>> {
    account_read("shortcuts")
}

/// Keeps the account's quick-chat menus (nothing with no account known).
pub fn set_account_shortcuts(b: &[u8]) -> Result<(), String> {
    account_write("shortcuts", b)
}

/// Whether an account is known, whose files `account_shortcuts` reads.
pub fn account_known() -> bool {
    account_key().is_some()
}

/// Stacked Spell Bars (Extended > UI > HUD; ticket 1913).
pub fn stacked_bars() -> bool {
    client().stacked_bars
}

/// Spell Bar Layout (Extended > UI > HUD Layout; 2026-11-18).
pub fn spell_bar_layout() -> crate::hudmenu::Layout {
    client().spell_bar_layout
}

/// Utility Bar Layout (Extended > UI > HUD Layout; 2026-11-18).
pub fn utility_layout() -> crate::hudmenu::UtilityLayout {
    client().utility_layout
}

/// Profanity Filter (Options > Interface).
pub fn profanity_filter() -> Profanity {
    client().profanity_filter
}

/// Mercenary Numbers (Extended > Mercenaries > Numbers & DPS Meter): mercenaries' floating numbers drawn.
pub fn merc_numbers() -> bool {
    client().merc_numbers
}

/// Map Pointer: what the player's dart on the minimap and the map turns
/// with (`map::Pointer`).
pub fn map_pointer() -> crate::map::Pointer {
    client().map_pointer
}

/// What the DPS Meter shows (`dpsmeter::View`).
pub fn dps_view() -> crate::dpsmeter::View {
    client().dps_view
}

/// DPS Meter Columns.
pub fn dps_columns() -> crate::dpsmeter::Columns {
    client().dps_columns
}

/// DPS Meter Sort, as the columns shown let it be.
pub fn dps_sort() -> crate::dpsmeter::Metric {
    let c = client();
    c.dps_sort.fit(c.dps_columns)
}

pub fn toggle_dps_hide_mercenary() {
    let mut c = client();
    c.dps_hide_mercenary = !c.dps_hide_mercenary;
    set_client(c);
}

pub fn toggle_dps_merc_rows() {
    let mut c = client();
    c.dps_merc_rows = !c.dps_merc_rows;
    set_client(c);
}

/// What the windows share as another window saved it (Capture Controller,
/// Sound in Background, Update Notices, Language, Auto Download):
/// `client.opt`'s, each taken when it changed since
/// this window last looked (`multibox::seat`'s look, twice a second), so a
/// change saved in one window reaches the others while they run; this
/// window's own change, not saved yet, stands until then. The other settings
/// are each window's as it read them at its start.
pub fn look_shared() {
    let Some(b) = store::read(CLIENT_FILE) else { return };
    let file = ClientOptions::from_text(&String::from_utf8_lossy(&b));
    let kept = (file.capture, file.background_sound, file.update_notices, file.language, file.language_auto);
    let _ = client();
    let Some(last) = FILE_SHARED.with(|f| f.replace(Some(kept))) else { return };
    let mut c = client();
    if last.0 != kept.0 {
        c.capture = kept.0;
        crate::say(&format!("controllers: Capture Controller {} (saved in another window)", if kept.0 { "on" } else { "off" }));
    }
    if last.1 != kept.1 {
        c.background_sound = kept.1;
        crate::say(&format!("sound: Sound in Background {} (saved in another window)", if kept.1 { "on" } else { "off" }));
    }
    if last.2 != kept.2 {
        c.update_notices = kept.2;
        crate::say(&format!("update: Update Notices {} (saved in another window)", if kept.2 { "on" } else { "off" }));
    }
    if last.3 != kept.3 {
        c.language = kept.3;
        crate::say(&format!("language: {} at the next start (saved in another window)", kept.3));
    }
    if last.4 != kept.4 {
        c.language_auto = kept.4;
        crate::say(&format!("language: Auto Download {} (saved in another window)", if kept.4 { "on" } else { "off" }));
    }
    if last != kept {
        set_client(c);
    }
}

/// Art now: Frontiers' or the 2002 disc's (`era`).
pub fn art() -> esf::Era {
    client().art
}

/// Changes it and keeps it at once (F9 is a key, not a page's row that Save
/// Changes keeps): this window's client options written as they stand.
pub fn set_art(art: esf::Era) -> Result<(), String> {
    let mut c = client();
    c.art = art;
    set_client(c);
    save_client()
}

/// Chat tab `n`'s name (1 to 4; `/tabname`), kept at once as F9's Art is (a
/// typed command, no page's row that Save Changes keeps).
pub fn set_chat_tab_name(n: usize, name: &str) -> Result<(), String> {
    let mut c = client();
    if let Some(slot) = n.checked_sub(1).and_then(|i| c.chat_tab_names.get_mut(i)) {
        *slot = crate::chat::tab_name(name);
    }
    set_client(c);
    save_client()
}

/// Whether shouts are heard: Restore Shouts, or Ignore Shouts kept
/// (`ClientOptions::shouts`).
pub fn shouts() -> bool {
    client().shouts
}

/// Ignore Shouts (false) or Restore Shouts (true), kept at once, as F9's
/// Art is (the quick chat's choice is no page's row that Save Changes
/// keeps): this window's client options written as they stand.
pub fn set_shouts(heard: bool) -> Result<(), String> {
    let mut c = client();
    c.shouts = heard;
    set_client(c);
    save_client()
}

/// Whether the guild's chat is heard: Restore Guild, or Ignore Guild kept
/// (`ClientOptions::guild_chat`).
pub fn guild_chat() -> bool {
    client().guild_chat
}

/// Ignore Guild (false) or Restore Guild (true), kept at once, as
/// `set_shouts` is.
pub fn set_guild_chat(heard: bool) -> Result<(), String> {
    let mut c = client();
    c.guild_chat = heard;
    set_client(c);
    save_client()
}

/// Whether the map is on (Extended's Map): the map, the minimap, the
/// waypoints and the group's waypoint; off, none of them.
pub fn map() -> bool {
    client().map
}

/// Whether the minimap is up where it could be: the Map on, and its own
/// Minimap.
pub fn minimap() -> bool {
    let c = client();
    c.map && c.minimap
}

/// Whether the minimap is framed as the quick menu's scroll (Minimap Scroll
/// Frame), else the window's frame.
pub fn minimap_scroll() -> bool {
    client().minimap_scroll
}

/// Whether the map marks the XP camps and the coaches (Map Markers).
pub fn map_markers() -> bool {
    client().map_markers
}

/// Map Markers turned (the map's own key), and kept at once, as the waypoints
/// are.
pub fn set_map_markers(on: bool) -> Result<(), String> {
    let mut c = client();
    c.map_markers = on;
    set_client(c);
    save_client()
}

/// Whether the map names the towns.
pub fn map_towns() -> bool {
    client().map_towns
}

/// Feet on Slopes now (`ClientOptions::feet_on_slopes`, `feet`).
pub fn feet_on_slopes() -> bool {
    client().feet_on_slopes
}

/// HD Map now (`ClientOptions::map_hd`).
pub fn map_hd() -> bool {
    client().map_hd
}

/// Town Map First now (`ClientOptions::town_map`).
pub fn town_map() -> bool {
    client().town_map
}

/// One of the map's own switches turned (`map::panel`), and kept at once.
pub fn set_map_part(turn: impl FnOnce(&mut ClientOptions)) -> Result<(), String> {
    let mut c = client();
    turn(&mut c);
    set_client(c);
    save_client()
}

/// The map's town names turned (its own key), and kept at once.
pub fn set_map_towns(on: bool) -> Result<(), String> {
    let mut c = client();
    c.map_towns = on;
    set_client(c);
    save_client()
}

/// Whether the Quest Helper is on (Extended's): the quest marks, the tracker
/// and the guide; off, none of them, and no server asked for them.
pub fn quest_helper() -> bool {
    client().quest_helper
}

/// Whether the map and the minimap show quest marks: the Quest Helper on,
/// and its own Quest Markers (the map's J).
pub fn quest_markers() -> bool {
    let c = client();
    c.quest_helper && c.quest_markers
}

/// Quest Markers turned (the map's own key), and kept at once, as Map
/// Markers is.
pub fn set_quest_markers(on: bool) -> Result<(), String> {
    let mut c = client();
    c.quest_markers = on;
    set_client(c);
    save_client()
}

/// The map's quest filter (its Quests list).
pub fn quest_filter() -> crate::map::quests::Filter {
    client().quest_filter
}

/// The map's quest filter taken from its Quests list, the marks shown with
/// it, kept at once.
pub fn set_quest_filter(f: crate::map::quests::Filter) -> Result<(), String> {
    let mut c = client();
    c.quest_filter = f;
    c.quest_markers = true;
    set_client(c);
    save_client()
}

/// Whether the HUD shows the quest tracker where it could: the Quest Helper
/// on, and its own Quest Tracker.
pub fn quest_tracker() -> bool {
    let c = client();
    c.quest_helper && c.quest_tracker
}

/// Minimap turned (its key, N: `binds`' "minimap"), and kept at once, as
/// the map's own keys keep theirs.
pub fn set_minimap(on: bool) -> Result<(), String> {
    let mut c = client();
    c.minimap = on;
    set_client(c);
    save_client()
}

/// Quest Helper turned (its key, U: `binds`' "quest_helper", the owner's of
/// 2026-11-21: "can players hide the quest helper with a button"), and kept at
/// once, as the minimap's key keeps its own.
pub fn set_quest_helper(on: bool) -> Result<(), String> {
    let mut c = client();
    c.quest_helper = on;
    set_client(c);
    save_client()
}

/// U: the Quest Helper shown or hidden, kept (Extended's Quest Helper).
pub fn toggle_quest_helper() {
    let on = !client().quest_helper;
    if let Err(e) = set_quest_helper(on) {
        crate::say(&format!("quest helper {}, not kept: {e}", if on { "shown" } else { "hidden" }));
    }
    crate::say(&format!("quest helper {}", if on { "shown" } else { "hidden" }));
}

/// View Lock (`vr::lock`) on or off, from its key or its button, kept.
pub fn set_vr_lock(on: bool) {
    let mut c = client();
    c.vr_lock = on;
    set_client(c);
    let kept = save_client().map_or_else(|e| format!(", not kept: {e}"), |()| String::new());
    crate::say(&format!("VR: View Lock {}{kept}", if on { "on" } else { "off" }));
}

/// Whether the game asks to restart into a newer build (Update Notices).
pub fn update_notices() -> bool {
    client().update_notices
}

/// The language's code kept, the next start's (Language).
pub fn language() -> &'static str {
    client().language
}

/// Whether a start in a language downloads its file, or a newer one (Auto
/// Download).
pub fn language_auto() -> bool {
    client().language_auto
}

/// Whether a long trip keeps the loading screen up a while (Loading
/// Screens: Longer), or it comes down at once (Instant).
pub fn loading_longer() -> bool {
    client().loading_longer
}

/// This window's Slow in Background (petition 1634): its place's, on unless
/// turned off.
pub fn slow_unfocused() -> bool {
    client().slow_unfocused[place()]
}

/// Natively, the window's loop says each turn whether this window is not
/// the one in front (`input::Gamepads::in_front`: the focus, and no other
/// window of the client come to the front since), for `frame_gap`. A page
/// never says so: its pace in the back is the browser's.
pub fn set_in_back(back: bool) {
    IN_BACK.with(|b| b.set(back));
}

/// The most frames a second a window not in front draws with Slow in
/// Background on: the game's own (`frames::FRAME_MS`).
pub const BACK_GAP_MS: f64 = crate::frames::FRAME_MS;

/// Changes it (the Extended page); kept only by Save Changes, beside the
/// other windows' own.
pub fn set_slow_unfocused(on: bool) {
    let mut c = client();
    c.slow_unfocused[place()] = on;
    set_client(c);
}

/// The gap a covered or minimised window's frames keep with Slow When Not
/// Focused off: its Frame Rate's, else the display's refresh, so a window
/// with nothing to draw on never spins.
pub fn awake_gap() -> std::time::Duration {
    let g = frame_gap();
    std::time::Duration::from_secs_f64(if g > 0.0 { g } else { DISPLAY_GAP.with(|d| d.get()) } / 1000.0)
}

/// This window's Controller Focus: its place's (`multibox::place`).
pub fn focus() -> Focus {
    client().controller[place()]
}

/// Changes it (the Extended page, as its row moves); kept only by Save
/// Changes (`save`), beside the other windows' own.
pub fn set_focus(f: Focus) {
    let mut c = client();
    c.controller[place()] = f;
    set_client(c);
}

/// The world's levels through Brightness's curve (`curve`) and then Max
/// Brightness (`ClientOptions::max_brightness`, percent of white): `None`
/// where both leave the picture as drawn (no pass at all).
pub fn levels(step: u8, max_brightness: u8) -> Option<[u8; 256]> {
    let peak = max_brightness.clamp(MAX_BRIGHTNESS_MIN, MAX_BRIGHTNESS_MAX);
    if peak == MAX_BRIGHTNESS_MAX {
        return curve(step);
    }
    let base = curve(step).unwrap_or(std::array::from_fn(|k| k as u8));
    Some(base.map(|v| (v as u32 * peak as u32 + 50) as u32 / 100).map(|v| v as u8))
}

/// The Frame Rate in effect: the player's, else the platform's.
pub fn frame_rate() -> FrameRate {
    client().frame_rate.unwrap_or_else(|| PLATFORM_RATE.with(|p| p.get()))
}

/// The Brightness step's curve over a colour's 256 levels,
/// `(level / 255) ^ 2^((5 - step) / 5)`: `None` at 5 (the picture as drawn,
/// no pass at all), a square root at 10 (the darks lifted most, white kept
/// white) and a square at 0.
pub fn curve(step: u8) -> Option<[u8; 256]> {
    let step = step.min(BRIGHTNESS_STEPS);
    if step == BRIGHTNESS_AS_DRAWN {
        return None;
    }
    let e = 2f64.powf((BRIGHTNESS_AS_DRAWN as f64 - step as f64) / 5.0);
    let mut t = [0u8; 256];
    for (i, v) in t.iter_mut().enumerate() {
        *v = ((i as f64 / 255.0).powf(e) * 255.0).round() as u8;
    }
    Some(t)
}

// ---- the frame cap ---------------------------------------------------------------

/// Milliseconds on one clock since the first asked (`performance.now()`'s
/// in a page, through `web_time`).
fn now_ms() -> f64 {
    thread_local! {
        static START: web_time::Instant = web_time::Instant::now();
    }
    START.with(|s| s.elapsed().as_secs_f64() * 1000.0)
}

/// How early a frame may come and still count as on time: a frame's start
/// jitters, and the due times are lined up on the first frame drawn, which
/// may itself have come late (the 4 ms the 30 cap has always allowed).
const EARLY: f64 = 4.0;

/// The cap's rule: for a frame at `now` with the next due at `due` and the
/// gap `gap`, `None` if it is not drawn, else the due time after it. A frame
/// up to `EARLY` before its time is on time; due times step by the gap from
/// the last, so a 60 Hz display draws every other frame at 30 and a 144 Hz
/// one about every fifth, and on average a gap apart however the display's
/// frames fall; after a stall the next is a gap from now.
fn take(due: f64, now: f64, gap: f64) -> Option<f64> {
    if now + EARLY < due {
        return None;
    }
    Some(if now - due > gap { now + gap } else { due + gap })
}

/// The gap the frames keep, in ms (0: none): the Frame Rate's; with the
/// display's and VSync off, the display's refresh, so that a loop no present
/// paces never spins through thousands of frames a second; a window not in
/// front with Slow in Background on, at least the game's own (`BACK_GAP_MS`).
fn frame_gap() -> f64 {
    let g = match frame_rate().gap_ms() {
        0.0 if !vsync() => DISPLAY_GAP.with(|g| g.get()),
        g => g,
    };
    if IN_BACK.with(|b| b.get()) && slow_unfocused() { g.max(BACK_GAP_MS) } else { g }
}

/// Whether this frame is drawn under the Frame Rate: always without a cap;
/// with one, a frame before the next is due is skipped whole (a page skips
/// the animation frame, the game's clocks then seeing longer frames rather
/// than fewer ticks).
pub fn frame_due() -> bool {
    let gap = frame_gap();
    if gap == 0.0 {
        return true;
    }
    let now = now_ms();
    FRAME_DUE.with(|d| match take(d.get(), now, gap) {
        Some(next) => {
            d.set(next);
            true
        }
        None => false,
    })
}

/// Natively: how long the window's loop may sleep before the next capped
/// frame is due (`None`: it is due, or there is no cap), so a capped window
/// waits instead of asking for frames it would skip.
pub fn frame_wait() -> Option<std::time::Duration> {
    let gap = frame_gap();
    if gap == 0.0 {
        return None;
    }
    let wait = FRAME_DUE.with(|d| d.get()) - EARLY - now_ms();
    (wait > 0.0).then(|| std::time::Duration::from_secs_f64(wait / 1000.0))
}

// ---- where they are kept ---------------------------------------------------------

/// Natively, the directory the settings are kept in, if there is one
/// (`multibox` keeps the windows' places there too).
#[cfg(not(target_arch = "wasm32"))]
pub fn config_dir() -> Option<std::path::PathBuf> {
    store::dir()
}

/// Natively, the player's own config directory (`eqoa-rs` in the
/// platform's), whether this run keeps its settings there or not.
#[cfg(not(target_arch = "wasm32"))]
pub fn user_dir() -> Option<std::path::PathBuf> {
    store::user_dir()
}

/// `eqoa play` keeps its settings in the player's config directory; without
/// this (the test commands) only `$EQOA_CONFIG` is used. A page has only its
/// storage.
pub fn keep_in_user_dir() {
    #[cfg(not(target_arch = "wasm32"))]
    store::USER_DIR.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// The unit tests' store: in memory, a thread's own.
#[cfg(test)]
mod store {
    use std::cell::RefCell;
    use std::collections::HashMap;

    thread_local! {
        pub static FILES: RefCell<HashMap<String, Vec<u8>>> = RefCell::new(HashMap::new());
        /// a store that refuses (a private window)
        pub static REFUSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
        /// each write's turn, for `modified`
        pub static CLOCK: std::cell::Cell<u128> = const { std::cell::Cell::new(0) };
        pub static STAMPS: RefCell<HashMap<String, u128>> = RefCell::new(HashMap::new());
    }
    pub static USER_DIR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

    /// The tests keep nothing on disk.
    pub fn dir() -> Option<std::path::PathBuf> {
        None
    }

    pub fn user_dir() -> Option<std::path::PathBuf> {
        None
    }

    pub fn read(name: &str) -> Option<Vec<u8>> {
        if REFUSE.with(|r| r.get()) {
            return None;
        }
        FILES.with(|f| f.borrow().get(name).cloned())
    }

    pub fn write(name: &str, b: &[u8]) -> Result<(), String> {
        if REFUSE.with(|r| r.get()) {
            return Err("refused".into());
        }
        FILES.with(|f| f.borrow_mut().insert(name.to_string(), b.to_vec()));
        let t = CLOCK.with(|c| {
            c.set(c.get() + 1);
            c.get()
        });
        STAMPS.with(|s| s.borrow_mut().insert(name.to_string(), t));
        Ok(())
    }

    /// When `name` was last written (the writes' order).
    pub fn modified(name: &str) -> Option<u128> {
        STAMPS.with(|s| s.borrow().get(name).copied())
    }

    pub fn available() -> bool {
        !REFUSE.with(|r| r.get())
    }
}

/// Natively: files in the config directory.
#[cfg(all(not(test), not(target_arch = "wasm32")))]
mod store {
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub static USER_DIR: AtomicBool = AtomicBool::new(false);

    /// `$EQOA_CONFIG`, else (`keep_in_user_dir`) `eqoa-rs` in the
    /// platform's config directory.
    pub fn dir() -> Option<PathBuf> {
        if let Some(d) = std::env::var_os("EQOA_CONFIG") {
            return Some(PathBuf::from(d));
        }
        if !USER_DIR.load(Ordering::Relaxed) {
            return None;
        }
        user_dir()
    }

    /// `eqoa-rs` in the platform's config directory.
    pub fn user_dir() -> Option<PathBuf> {
        let home = || std::env::var_os("HOME").map(PathBuf::from);
        let base = if cfg!(windows) {
            std::env::var_os("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            home().map(|h| h.join("Library/Application Support"))
        } else {
            std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from).or_else(|| home().map(|h| h.join(".config")))
        };
        base.map(|b| b.join("eqoa-rs"))
    }

    pub fn read(name: &str) -> Option<Vec<u8>> {
        std::fs::read(dir()?.join(name)).ok()
    }

    /// Written whole beside the file, then moved over it: a run cut off
    /// mid-write leaves the old one.
    pub fn write(name: &str, b: &[u8]) -> Result<(), String> {
        let Some(d) = dir() else { return Ok(()) };
        let go = || -> std::io::Result<()> {
            std::fs::create_dir_all(&d)?;
            let tmp = d.join(format!("{name}.new"));
            std::fs::write(&tmp, b)?;
            std::fs::rename(&tmp, d.join(name))
        };
        go().map_err(|e| format!("{}: {e}", d.join(name).display()))
    }

    /// When `name` was last written (ns since 1970).
    pub fn modified(name: &str) -> Option<u128> {
        let t = std::fs::metadata(dir()?.join(name)).ok()?.modified().ok()?;
        Some(t.duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos())
    }
}

/// In a page: the origin's localStorage, every access allowed to fail.
#[cfg(all(not(test), target_arch = "wasm32"))]
mod store {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok().flatten()
    }

    pub fn available() -> bool {
        storage().is_some()
    }

    pub fn read(name: &str) -> Option<Vec<u8>> {
        let s = storage()?.get_item(&format!("eqoa.{name}")).ok().flatten()?;
        let b = s.as_bytes();
        (b.len() % 2 == 0).then_some(())?;
        b.chunks(2).map(|p| u8::from_str_radix(std::str::from_utf8(p).ok()?, 16).ok()).collect()
    }

    pub fn write(name: &str, b: &[u8]) -> Result<(), String> {
        let s = storage().ok_or("the page has no storage")?;
        let hex: String = b.iter().map(|v| format!("{v:02x}")).collect();
        s.set_item(&format!("eqoa.{name}"), &hex).map_err(|e| format!("{e:?}"))
    }

    /// localStorage keeps no times: `migrate` takes this window's set.
    pub fn modified(_name: &str) -> Option<u128> {
        None
    }
}

#[cfg(test)]
pub mod testing {
    /// Empties this thread's store and settings, a store that refuses or not.
    pub fn reset(refuse: bool) {
        super::store::FILES.with(|f| f.borrow_mut().clear());
        super::store::REFUSE.with(|r| r.set(refuse));
        super::CLIENT.with(|c| c.set(None));
        super::account_state::ACCOUNT.with(|a| *a.borrow_mut() = None);
        super::account_state::CHARACTER.with(|a| *a.borrow_mut() = None);
        super::account_state::GENERATION.with(|g| g.set(0));
        super::account_state::NOTICED.with(|n| n.set(false));
        super::store::CLOCK.with(|c| c.set(0));
        super::store::STAMPS.with(|f| f.borrow_mut().clear());
        super::BINDS.with(|c| *c.borrow_mut() = None);
        super::BINDS_KEPT.with(|c| *c.borrow_mut() = None);
        super::ONE_HAND.with(|c| c.borrow_mut().clear());
        crate::multibox::testing::set_place(None);
        super::PLATFORM_RATE.with(|p| p.set(super::FrameRate::Display));
        super::RECOMMENDED.with(|r| r.set(None));
        super::FRAME_DUE.with(|d| d.set(0.0));
        super::DISPLAY_GAP.with(|g| g.set(1000.0 / 60.0));
        super::IN_BACK.with(|b| b.set(false));
        super::FILE_SHARED.with(|f| f.set(None));
        super::qol::set_off(0);
    }

    /// Writes `name` in the store as another window's save would.
    pub fn put(name: &str, b: &[u8]) {
        super::store::FILES.with(|f| f.borrow_mut().insert(name.to_string(), b.to_vec()));
        let t = super::store::CLOCK.with(|c| {
            c.set(c.get() + 1);
            c.get()
        });
        super::store::STAMPS.with(|s| s.borrow_mut().insert(name.to_string(), t));
    }

    /// Drops `name` from the store, so a test sees whether it is written again.
    pub fn forget(name: &str) {
        super::store::FILES.with(|f| f.borrow_mut().remove(name));
    }

    /// What the store holds under `name`.
    pub fn kept(name: &str) -> Option<Vec<u8>> {
        super::store::FILES.with(|f| f.borrow().get(name).cloned())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn pc_chat_fade_delay_is_bounded_and_profile_specific() {
        use super::ClientOptions;
        let default = ClientOptions::default();
        assert_eq!(default.chat_fade_seconds, 0);
        assert!(!default.chat_wake_on_message);
        assert!(!default.to_text().contains("chat_fade_seconds="));
        assert!(!default.to_text().contains("chat_wake_on_message="));
        for seconds in [0, 1, 5, 10, 37, 120] {
            let c = ClientOptions { pc_mode: true, chat_fade_seconds: seconds, ..default };
            assert_eq!(ClientOptions::from_text(&c.to_text()).chat_fade_seconds, seconds);
            let controller = ClientOptions { pc_mode: false, chat_fade_seconds: seconds, ..default };
            assert_eq!(controller.display_ui().chat_fade_seconds, 0);
            assert_eq!(default.with_interface(c).chat_fade_seconds, seconds);
        }
        for bad in ["121", "255", "-1", "invalid"] {
            assert_eq!(ClientOptions::from_text(&format!("chat_fade_seconds={bad}\n")).chat_fade_seconds, 0);
        }
        assert_eq!(ClientOptions::from_text("chat_always=on\n").chat_fade_seconds, 0, "legacy settings do not enable a new fade");
        let wake = ClientOptions { pc_mode: true, chat_wake_on_message: true, ..default };
        assert!(ClientOptions::from_text(&wake.to_text()).chat_wake_on_message);
        assert!(default.with_interface(wake).chat_wake_on_message);
        assert!(!ClientOptions { pc_mode: false, ..wake }.display_ui().chat_wake_on_message);
        assert!(!ClientOptions::from_text("chat_wake_on_message=invalid\n").chat_wake_on_message);
        // Any Tab (petition 2953): off by default, kept, with the PC profile
        assert!(!default.chat_wake_any_tab && !default.to_text().contains("chat_wake_any_tab"));
        let any = ClientOptions { chat_wake_any_tab: true, ..wake };
        assert!(ClientOptions::from_text(&any.to_text()).chat_wake_any_tab);
        assert!(default.with_interface(any).chat_wake_any_tab);
    }
    use super::*;

    fn changed() -> GameOptions {
        GameOptions {
            battle: 3,
            stereo: 0,
            follow: 1,
            inverted: 1,
            fx_volume: F::new(0.3),
            music_volume: F::new(0.7),
            compact: 0,
            no_damage: 1,
            no_faction: 1,
            no_loot: 1,
            auto_attack: 1,
            vibration: 0,
        }
    }

    /// The record is the game's: each setting at its offset in vi.h's
    /// `VIGameOptions`, `m_flags` 0, the magic last, and nothing in the
    /// login or the home shard; it reads back the same.
    #[test]
    fn the_card_record_is_the_games() {
        let o = changed();
        let b = o.to_card();
        assert_eq!(b.len(), 1024);
        assert_eq!(&b[0x3FC..], &[0x67, 0x45, 0x23, 0x01], "the magic, little-endian");
        assert_eq!(&b[0..4], &[0; 4], "m_flags");
        assert_eq!(&b[4..8], &[3, 0, 1, 1], "battle music, output, camera, pitch axis");
        assert_eq!(f32::from_le_bytes(b[8..12].try_into().unwrap()), 0.3, "m_musicVolume: the Fx Volume");
        assert_eq!(f32::from_le_bytes(b[12..16].try_into().unwrap()), 0.7, "m_effectVolume: the Music Volume");
        assert!(b[0x10..0x90].iter().all(|&c| c == 0), "the username and password are never kept");
        assert_eq!(&b[0x91..0x98], &[0, 1, 1, 1, 1, 0, 0], "keyboard, damage, faction, loot, auto attack, region, vibration");
        assert!(b[0x98..0x3FC].iter().all(|&c| c == 0), "the home shard and the padding");
        assert_eq!(GameOptions::from_card(&b), Some(o));
        // the control: a setting a byte off does not read back
        let mut moved = b;
        moved[0x95] = 0;
        moved[0x96] = 1;
        assert_ne!(GameOptions::from_card(&moved), Some(o));
    }

    /// `Load`: a record cut short, with `m_flags` set or without the magic
    /// is the defaults; one the PS2 wrote, login and region included, reads
    /// (the login is not taken).
    #[test]
    fn load_takes_only_a_whole_record() {
        let b = changed().to_card();
        assert_eq!(GameOptions::from_card(&b[..1023]), None);
        let mut flags = b;
        flags[0] = 1;
        assert_eq!(GameOptions::from_card(&flags), None);
        let mut magic = b;
        magic[0x3FC] = 0x66;
        assert_eq!(GameOptions::from_card(&magic), None);
        let mut ps2 = b;
        ps2[0x10..0x13].copy_from_slice(b"dab");
        ps2[0x50..0x53].copy_from_slice(b"pwd");
        ps2[0x96] = 1;
        assert_eq!(GameOptions::from_card(&ps2), Some(changed()));
        // a volume no game writes
        let mut loud = b;
        loud[8..12].copy_from_slice(&f32::NAN.to_le_bytes());
        assert_eq!(GameOptions::from_card(&loud).unwrap().fx_volume, F::ONE);
    }

    /// The volumes kept on their own (`keep_volumes`): with nothing kept, the
    /// defaults with them; over a kept record, every other setting and the
    /// saved login as they were; with an account known, the account's record
    /// too (what `game_options` reads), its other settings its own; 0 read
    /// back as 0, never as unset.
    #[test]
    fn volumes_kept_on_their_own() {
        testing::reset(false);
        assert!(keep_volumes(F::ZERO, F::new(0.3)));
        let o = game_options();
        assert_eq!((o.fx_volume, o.music_volume, o.compact), (F::ZERO, F::new(0.3), 1));
        assert_eq!(GameOptions { fx_volume: F::ONE, music_volume: F::ONE, ..o }, GameOptions { compact: 1, ..Default::default() });
        // a kept record and a saved login
        testing::reset(false);
        let mut card = GameOptions { battle: 4, no_damage: 1, ..Default::default() }.to_card();
        card[0x10..0x13].copy_from_slice(b"dab");
        card[0x90] = 1;
        testing::put(GAME_FILE, &card);
        assert!(keep_volumes(F::new(0.3), F::ZERO));
        let o = game_options();
        assert_eq!((o.battle, o.no_damage, o.fx_volume, o.music_volume), (4, 1, F::new(0.3), F::ZERO));
        assert_eq!(saved_login(), ("dab".to_string(), String::new(), true), "the saved login stays");
        // an account with its own record
        set_account("eqoaclassic.com", "dab");
        let acct = account_file("eqoaclassic.com+dab", "game");
        testing::put(&acct, &GameOptions { battle: 7, ..Default::default() }.to_card());
        assert_eq!(game_options().fx_volume, F::ONE, "the control: the account's own");
        assert!(keep_volumes(F::ZERO, F::ZERO));
        let o = game_options();
        assert_eq!((o.battle, o.fx_volume, o.music_volume), (7, F::ZERO, F::ZERO));
        assert!(testing::kept(&acct).unwrap()[0x10..0x91].iter().all(|&b| b == 0), "never the login");
        let w = GameOptions::from_card(&testing::kept(GAME_FILE).unwrap()).unwrap();
        assert_eq!((w.battle, w.fx_volume), (4, F::ZERO), "the window's too");
        set_account_now(None);
        testing::reset(true);
        assert!(!keep_volumes(F::ZERO, F::ZERO), "a store that refuses: said");
        testing::reset(false);
    }

    /// Saved, then loaded as the next run loads them: every setting as it
    /// was; with nothing kept, the defaults (the keyboard Compact); with the
    /// store refusing, the defaults and a save that says it failed.
    #[test]
    fn options_kept_between_runs() {
        testing::reset(false);
        let none = game_options();
        assert_eq!(none, GameOptions { compact: 1, ..Default::default() });
        let o = changed();
        let mine = ClientOptions { lod: false, brightness: 8, frame_rate: Some(FrameRate::Sixty), camera_distance: 50, third_person_turn: 175, first_person_turn: 25, ..Default::default() };
        set_client(mine);
        assert!(save(&o));
        CLIENT.with(|c| c.set(None));
        assert_eq!(game_options(), o);
        assert_eq!(client(), mine);
        let card = testing::kept(GAME_FILE).unwrap();
        assert!(card[0x10..0x90].iter().all(|&c| c == 0));
        testing::reset(true);
        assert!(!save(&o));
        assert_eq!(game_options(), none);
        assert_eq!(client(), ClientOptions::default());
        testing::reset(false);
    }

    #[test]
    fn hud_chat_settings_round_trip_and_reject_out_of_range_values() {
        let defaults = ClientOptions::default();
        let options = ClientOptions { hud_scale: 65, nameplate_scale: 170, chat_width: 85, chat_rows: 9, chat_opacity: 0, inline_chat: true, ..defaults };
        assert_eq!(ClientOptions::from_text(&options.to_text()), options);
        assert_eq!(ClientOptions::from_text("hud_scale=0\nnameplate_scale=255\nchat_width=0\nchat_rows=255\nchat_opacity=101\ninline_chat=bad"), defaults);
        assert_eq!(ClientOptions::from_text(""), defaults);
        for key in ["hud_scale=", "nameplate_scale=", "chat_width=", "chat_rows=", "chat_opacity=", "inline_chat="] {
            assert!(!defaults.to_text().contains(key));
        }
        // Inline Keyboard Chat on by default (petition 2943): Off is what is kept
        assert!(defaults.inline_chat);
        let off = ClientOptions { inline_chat: false, ..defaults };
        assert!(off.to_text().contains("inline_chat=off\n"));
        assert_eq!(ClientOptions::from_text(&off.to_text()), off);
    }

    /// The Controller interface's HUD Scale (petition 2912): its own key,
    /// 50 to 150, written only when moved, what `display_ui` gives there;
    /// the PC's `hud_scale` stays the PC's, and it is not an interface's
    /// profile, so a switch there and back keeps it.
    #[test]
    fn controller_hud_scale_is_its_own() {
        let d = ClientOptions::default();
        assert_eq!(d.controller_hud_scale, 100);
        assert!(!d.to_text().contains("controller_hud_scale"));
        let c = ClientOptions { controller_hud_scale: 50, ..d };
        assert!(c.to_text().contains("controller_hud_scale=50\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        for bad in ["controller_hud_scale=45", "controller_hud_scale=155", "controller_hud_scale=x"] {
            assert_eq!(ClientOptions::from_text(bad).controller_hud_scale, 100, "{bad}");
        }
        let both = ClientOptions { hud_scale: 85, controller_hud_scale: 60, ..d };
        assert_eq!(both.display_ui().hud_scale, 60, "Controller: its own");
        assert_eq!(ClientOptions { pc_mode: true, ..both }.display_ui().hud_scale, 85, "PC: the PC's");
        assert_eq!(ClientOptions { hud_scale: 85, ..d }.display_ui().hud_scale, 100, "an older file's hud_scale is not the Controller's");
        testing::reset(false);
        set_client(ClientOptions { controller_hud_scale: 70, ..client() });
        write_client(client()).unwrap();
        set_ui_mode(true).unwrap();
        assert_eq!(client().display_ui().hud_scale, 85, "the PC's first default");
        set_ui_mode(false).unwrap();
        assert_eq!((client().display_ui().hud_scale, read_client().controller_hud_scale), (70, 70), "kept over the switch");
        testing::reset(false);
    }

    /// The Controller interface's Nameplate Size (petition 2908, the owner's
    /// of 2026-11-24): its own key, 30 to 200, written only when moved, what
    /// `display_ui` gives there; an older file's `nameplate_scale` stays the
    /// PC's, and a switch there and back keeps it.
    #[test]
    fn controller_nameplate_scale_is_its_own() {
        let d = ClientOptions::default();
        assert_eq!(d.controller_nameplate_scale, 100);
        assert!(!d.to_text().contains("controller_nameplate_scale"));
        let c = ClientOptions { controller_nameplate_scale: 30, ..d };
        assert!(c.to_text().contains("controller_nameplate_scale=30\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        for bad in ["controller_nameplate_scale=29", "controller_nameplate_scale=201", "controller_nameplate_scale=x"] {
            assert_eq!(ClientOptions::from_text(bad).controller_nameplate_scale, 100, "{bad}");
        }
        let both = ClientOptions { nameplate_scale: 150, controller_nameplate_scale: 40, ..d };
        assert_eq!(both.display_ui().nameplate_scale, 40, "Controller: its own");
        assert_eq!(ClientOptions { pc_mode: true, ..both }.display_ui().nameplate_scale, 150, "PC: the PC's");
        assert_eq!(ClientOptions { nameplate_scale: 150, ..d }.display_ui().nameplate_scale, 100, "an older file's nameplate_scale is not the Controller's");
        testing::reset(false);
        set_client(ClientOptions { controller_nameplate_scale: 45, ..client() });
        write_client(client()).unwrap();
        set_ui_mode(true).unwrap();
        assert_eq!(client().display_ui().nameplate_scale, 100, "the PC's own");
        set_ui_mode(false).unwrap();
        assert_eq!((client().display_ui().nameplate_scale, read_client().controller_nameplate_scale), (45, 45), "kept over the switch");
        testing::reset(false);
    }

    /// Nameplate Size goes down to 30% (petition 2908), not below; the
    /// default stays 100 and is not written.
    #[test]
    fn nameplate_size_goes_down_to_thirty() {
        let d = ClientOptions::default();
        assert_eq!(d.nameplate_scale, 100);
        assert_eq!(ClientOptions::from_text("nameplate_scale=30").nameplate_scale, 30);
        assert_eq!(ClientOptions::from_text("nameplate_scale=45").nameplate_scale, 45);
        assert_eq!(ClientOptions::from_text("nameplate_scale=29").nameplate_scale, 100, "below the least: the default");
        let c = ClientOptions { nameplate_scale: 30, ..d };
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
    }

    /// The keys and buttons: kept by Save Changes in keys.opt and read back
    /// as the next run reads them; nothing kept, the default layout; with the
    /// store refusing, the defaults and a save that says it failed.
    #[test]
    fn keys_kept_between_runs() {
        testing::reset(false);
        assert!(binds().is_default());
        let mut b = crate::binds::Binds::default();
        b.bind_key(crate::binds::row_named("use").unwrap(), "q");
        set_binds(b.clone());
        assert!(save(&GameOptions::default()));
        BINDS.with(|c| *c.borrow_mut() = None);
        assert_eq!(binds(), b, "read back");
        assert_eq!(testing::kept(KEYS_FILE).as_deref(), Some(&b"key.talk=e\nkey.use=q\n"[..]));
        testing::reset(true);
        assert!(binds().is_default());
        assert!(!save(&GameOptions::default()));
        testing::reset(false);
    }

    #[test]
    fn client_text_round_trips_and_forgives() {
        for c in [
            ClientOptions::default(),
            ClientOptions { lod: false, brightness: 0, frame_rate: Some(FrameRate::Thirty), camera_distance: 8, ..Default::default() },
            ClientOptions { lod: true, brightness: 10, frame_rate: Some(FrameRate::Display), camera_distance: 50, ..Default::default() },
            ClientOptions { show_fps: true, ..Default::default() },
            ClientOptions { third_person_turn: TURN_MIN, ..Default::default() },
            ClientOptions { third_person_turn: TURN_MAX, ..Default::default() },
            ClientOptions { first_person_turn: TURN_MIN, ..Default::default() },
            ClientOptions { first_person_turn: TURN_MAX, ..Default::default() },
            ClientOptions { controller: std::array::from_fn(|k| Focus::ALL[k % Focus::ALL.len()]), ..Default::default() },
            ClientOptions { screen_shake: false, capture: true, ..Default::default() },
            ClientOptions { fog: 0, ..Default::default() },
            ClientOptions { fog: crate::fog::STEPS, ..Default::default() },
            ClientOptions { background_sound: false, ..Default::default() },
            ClientOptions { ability_bars: 3, ..Default::default() },
            ClientOptions { ability_bars: 4, ..Default::default() },
            ClientOptions { entity_slots: 128, ..Default::default() },
            ClientOptions { entity_slots: ENTITY_SLOTS_MAX, ..Default::default() },
            ClientOptions { entity_view: 450, ..Default::default() },
            ClientOptions { entity_view: ENTITY_VIEW_MAX, ..Default::default() },
            ClientOptions { art: esf::Era::Y2002, ..Default::default() },
            ClientOptions { item_art: Some(esf::Era::Y2002), ..Default::default() },
            ClientOptions { item_art: Some(esf::Era::Frontiers), ..Default::default() },
            ClientOptions { text: render::ui::TextFilter::Smooth, ..Default::default() },
            ClientOptions { output: Some(DeviceName::new("Speakers (Realtek(R) Audio)")), ..Default::default() },
            ClientOptions { output: Some(DeviceName::new("Kopfhörer (2- Arctis 7 Game) = Ü")), ..Default::default() },
        ] {
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        }
        assert_eq!(ClientOptions { text: render::ui::TextFilter::Smooth, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntext=smooth\n", "Text only when Smooth");
        // Output Device: only when one is chosen, by its name; an empty name
        // is the system default; a name past the most kept is cut at a
        // character, and the system's own name still matches it
        let tv = DeviceName::new("LG TV SSCR2 (NVIDIA High Definition Audio)");
        assert_eq!(ClientOptions { output: Some(tv), ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\noutput=LG TV SSCR2 (NVIDIA High Definition Audio)\n", "Output Device only when chosen");
        assert_eq!(ClientOptions::from_text("output=").output, None, "the system default");
        assert!(tv.same("LG TV SSCR2 (NVIDIA High Definition Audio)") && !tv.same("LG TV SSCR2"), "the whole name");
        let long = "é".repeat(150);
        let cut = DeviceName::new(&long);
        assert_eq!(cut.as_str().len(), DEVICE_NAME_MAX, "cut at a character: 100 two-byte é");
        assert!(cut.same(&long) && ClientOptions::from_text(&format!("output={long}")).output == Some(cut), "matched by its cut");
        let odd = DeviceName::new(&format!("a{}", "é".repeat(150)));
        assert_eq!(odd.as_str().len(), DEVICE_NAME_MAX - 1, "the character across the end left out");
        assert_eq!(ClientOptions::from_text("text=sharp").text, render::ui::TextFilter::Sharp);
        for bad in ["text=blurry", "text=", "text=1"] {
            assert_eq!(ClientOptions::from_text(bad).text, render::ui::TextFilter::Sharp, "{bad}: Sharp, the default");
        }
        assert_eq!(ClientOptions { entity_slots: 128, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nentity_slots=128\n", "NPC/PC Display only when not the game's");
        assert_eq!(ClientOptions::from_text("entity_slots=100").entity_slots, 100, "any number in range");
        for bad in ["entity_slots=23", "entity_slots=205", "entity_slots=999", "entity_slots=lots"] {
            assert_eq!(ClientOptions::from_text(bad).entity_slots, ENTITY_SLOTS_DEFAULT, "{bad}: the default 48");
        }
        assert_eq!(ClientOptions { entity_view: 600, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nentity_view=600\n", "NPC/PC Distance only when not the game's");
        for bad in ["entity_view=99", "entity_view=1001", "entity_view=far"] {
            assert_eq!(ClientOptions::from_text(bad).entity_view, ENTITY_VIEW_DEFAULT, "{bad}: the default 200");
        }
        assert_eq!(ClientOptions { name_distance: 60, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nname_distance=60\n", "Name Distance only when not the game's");
        assert_eq!(ClientOptions::from_text("name_distance=60").name_distance, 60, "read back");
        assert_eq!(ClientOptions::from_text("name_distance=25").name_distance, 25, "a number between the tens, kept");
        for bad in ["name_distance=21", "name_distance=201", "name_distance=far"] {
            assert_eq!(ClientOptions::from_text(bad).name_distance, NAME_DISTANCE_GAME, "{bad}: the game's 22");
        }
        assert_eq!(ClientOptions { art: esf::Era::Y2002, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nart=2002\n", "Art only when it is the 2002 disc's");
        assert_eq!(ClientOptions::from_text("art=frontiers").art, esf::Era::Frontiers);
        for bad in ["art=1999", "art=2003", "art="] {
            assert_eq!(ClientOptions::from_text(bad).art, esf::Era::Frontiers, "{bad}: Frontiers', the default");
        }
        assert_eq!(ClientOptions { ability_bars: 4, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nability_bars=4\n", "Ability Bars only when not the game's");
        for bad in ["ability_bars=1", "ability_bars=5", "ability_bars=three"] {
            assert_eq!(ClientOptions::from_text(bad).ability_bars, ABILITY_BARS_GAME, "{bad}: the game's two");
        }
        assert_eq!(ClientOptions { background_sound: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nbackground_sound=off\n", "Sound in Background only when off");
        for bad in ["background_sound=no", "background_sound=0"] {
            assert!(ClientOptions::from_text(bad).background_sound, "{bad}: on, the default");
        }
        assert_eq!(ClientOptions { fog: 0, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nfog=0\n", "Fog only when not the game's");
        assert_eq!(ClientOptions { vsync: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nvsync=off\n", "VSync only when off");
        assert!(!ClientOptions::from_text("vsync=off").vsync && ClientOptions::from_text("vsync=on").vsync);
        for bad in ["vsync=no", "vsync=0", "vsync=adaptive"] {
            assert!(ClientOptions::from_text(bad).vsync, "{bad}: on, the default");
        }
        assert_eq!(ClientOptions { shouts: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nshouts=off\n", "Shouts only when ignored");
        assert!(!ClientOptions::from_text("shouts=off").shouts && ClientOptions::from_text("shouts=on").shouts);
        assert_eq!(ClientOptions { guild_chat: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nguild_chat=off\n", "the guild's only when ignored");
        assert!(!ClientOptions::from_text("guild_chat=off").guild_chat && ClientOptions::from_text("guild_chat=on").guild_chat && ClientOptions::from_text("guild_chat=no").guild_chat);
        assert_eq!(ClientOptions { update_notices: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nupdate_notices=off\n", "Update Notices only when off");
        assert!(!ClientOptions::from_text("update_notices=off").update_notices && ClientOptions::from_text("update_notices=on").update_notices);
        for bad in ["shouts=no\nupdate_notices=0", "shouts=ignored\nupdate_notices=never"] {
            let c = ClientOptions::from_text(bad);
            assert!(c.shouts && c.update_notices, "{bad}: on, the defaults");
        }
        assert_eq!(ClientOptions { overlapping_names: true, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\noverlapping_names=show\n", "Overlapping Names only when Show");
        assert!(ClientOptions::from_text("overlapping_names=show").overlapping_names && !ClientOptions::from_text("overlapping_names=hide").overlapping_names);
        for bad in ["overlapping_names=on", "overlapping_names=1", "overlapping_names=all"] {
            assert!(!ClientOptions::from_text(bad).overlapping_names, "{bad}: Hide, the default");
        }
        assert_eq!(ClientOptions { loading_longer: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nloading=instant\n", "Loading Screens only when Instant");
        assert!(!ClientOptions::from_text("loading=instant").loading_longer && ClientOptions::from_text("loading=longer").loading_longer);
        for bad in ["loading=off", "loading=0", "loading=fast"] {
            assert!(ClientOptions::from_text(bad).loading_longer, "{bad}: Longer, the default");
        }
        assert_eq!(ClientOptions::default().to_text(), "lod=on\nbrightness=5\ncamera_distance=11\n", "no Frame Rate until one is chosen, no game's turn, no window's Auto");
        assert_eq!(ClientOptions { third_person_turn: 250, first_person_turn: 250, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ncamera_turn=250\n");
        assert_eq!(
            ClientOptions { screen_shake: false, capture: true, ..Default::default() }.to_text(),
            "lod=on\nbrightness=5\ncamera_distance=11\nscreen_shake=off\ncapture_controller=on\n",
            "Screen Shake only off, Capture Controller only on"
        );
        testing::reset(false);
        let odd = ClientOptions::from_text("brightness=11\nlod=maybe\nframe_rate=120\ncamera_distance=51\nwhat=ever\nnoise\ncontroller.0=pad1\ncontroller.17=pad1\ncontroller.2=pad5\ncontroller.x=off");
        assert_eq!(odd, ClientOptions::default());
        assert_eq!(ClientOptions::from_text("camera_distance=7").camera_distance, 11);
        let turns = |text: &str| {
            let c = ClientOptions::from_text(text);
            (c.third_person_turn, c.first_person_turn)
        };
        for bad in ["24", "301", "fast", "-100"] {
            assert_eq!(turns(&format!("camera_turn={bad}")), (TURN_GAME, TURN_GAME));
            assert_eq!(turns(&format!("camera_turn=75\nfirst_person_turn={bad}")), (75, 75));
        }
        assert_eq!(turns("camera_turn=25"), (25, 25));
        assert_eq!(turns("camera_turn=300"), (300, 300));
        assert_eq!(turns("first_person_turn=25\ncamera_turn=150"), (150, 25));
        let two = ClientOptions::from_text("controller.2=pad3\ncontroller.16=window");
        assert_eq!((two.controller[1], two.controller[15], two.controller[0]), (Focus::Pad(3), Focus::Window, Focus::Auto));
        for bad in ["fog=11", "fog=-1", "fog=thick"] {
            assert_eq!(ClientOptions::from_text(bad).fog, crate::fog::GAME, "{bad}: the game's");
        }
        for bad in ["screen_shake=no", "capture_controller=1", "capture_controller=yes"] {
            let c = ClientOptions::from_text(bad);
            assert!(c.screen_shake && !c.capture, "{bad}: the defaults");
        }
    }

    /// Mipmaps, on by default, kept only when off; anything but on or off
    /// leaves it on.
    #[test]
    fn mipmaps_kept_only_when_off() {
        assert!(ClientOptions::default().mipmaps, "on, the game's");
        assert_eq!(ClientOptions { mipmaps: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nmipmaps=off\n", "Mipmaps only when off");
        assert!(!ClientOptions::from_text("mipmaps=off").mipmaps && ClientOptions::from_text("mipmaps=on").mipmaps);
        for bad in ["mipmaps=0", "mipmaps=no", "mipmaps="] {
            assert!(ClientOptions::from_text(bad).mipmaps, "{bad}: on, the default");
        }
    }

    /// Texture Packs and Dump Textures, off by default (every texture the
    /// game's own, as PCSX2's Load Textures and Dump Textures start), kept
    /// only when on; anything but on or off leaves each off.
    #[test]
    fn texture_packs_and_dumps_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.texture_packs && !d.dump_textures, "off, the game's own textures");
        assert_eq!(d.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\n", "nothing kept while off");
        let both = ClientOptions { texture_packs: true, dump_textures: true, ..Default::default() };
        assert_eq!(both.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntexture_packs=on\ndump_textures=on\n");
        assert_eq!(ClientOptions::from_text(&both.to_text()), both);
        assert!(!ClientOptions::from_text("texture_packs=off\ndump_textures=off").texture_packs);
        for bad in ["texture_packs=1", "texture_packs=yes", "dump_textures=", "dump_textures=true"] {
            let c = ClientOptions::from_text(bad);
            assert!(!c.texture_packs && !c.dump_textures, "{bad}: off, the default");
        }
    }

    /// Texture Pack Memory: Auto (0) by default and then not kept; each step
    /// kept and read back; anything else Auto.
    #[test]
    fn pack_memory_kept_only_off_auto() {
        let d = ClientOptions::default();
        assert_eq!(d.pack_memory, 0, "Auto");
        assert!(!d.to_text().contains("pack_memory"));
        for mb in PACK_MEMORIES.into_iter().skip(1) {
            let c = ClientOptions { pack_memory: mb, ..Default::default() };
            assert!(c.to_text().ends_with(&format!("pack_memory={mb}\n")));
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        }
        for bad in ["pack_memory=300", "pack_memory=-1", "pack_memory=1GB", "pack_memory=", "pack_memory=auto"] {
            assert_eq!(ClientOptions::from_text(bad).pack_memory, 0, "{bad}: Auto");
        }
    }

    /// Precache Textures kept only off (on by default, the owner 2026-11-18), Pack Compression only off Auto; the
    /// defaults not written, anything else read as the default.
    #[test]
    fn pack_precache_and_compression_kept() {
        let d = ClientOptions::default();
        assert!(d.pack_precache && d.pack_compress == 0);
        assert!(!d.to_text().contains("pack_"));
        for (c, text) in [
            (ClientOptions { pack_precache: false, ..Default::default() }, "pack_precache=off\n"),
            (ClientOptions { pack_compress: 1, ..Default::default() }, "pack_compress=off\n"),
            (ClientOptions { pack_compress: 2, ..Default::default() }, "pack_compress=on\n"),
        ] {
            assert!(c.to_text().ends_with(text), "{text}");
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        }
        for bad in ["pack_precache=1", "pack_compress=bc3", "pack_compress=", "pack_precache=yes"] {
            let c = ClientOptions::from_text(bad);
            assert!(c.pack_precache && c.pack_compress == 0, "{bad}: the default");
        }
    }

    /// Shadows, on by default (the game's), kept only when off; anything
    /// but on or off leaves it on.
    #[test]
    fn shadows_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.shadows, "on, the game's");
        assert_eq!(ClientOptions { shadows: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nshadows=off\n");
        assert!(!d.to_text().contains("shadows"), "the default not written");
        let c = ClientOptions::from_text("shadows=off");
        assert!(!c.shadows && c.flora == 100 && c.environment == 100, "Shadows alone");
        assert!(ClientOptions::from_text("shadows=on") == d);
        for bad in ["shadows=0", "shadows=", "shadow=off"] {
            assert!(ClientOptions::from_text(bad).shadows, "{bad}: on, the default");
        }
        // the control: Flora off is not Shadows off
        assert!(ClientOptions::from_text("flora=off").shadows);
    }

    /// Ambient Occlusion, off by default (the picture as the game draws
    /// it), kept only when on; anything but on or off leaves it off. The
    /// control: Dynamic Lighting on is not it.
    #[test]
    fn ambient_occlusion_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.ambient_occlusion, "off, the game's picture");
        assert!(!d.to_text().contains("ambient_occlusion"), "the default not written");
        let on = ClientOptions { ambient_occlusion: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nambient_occlusion=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        assert!(ClientOptions::from_text("ambient_occlusion=off") == d);
        for bad in ["ambient_occlusion=1", "ambient_occlusion=", "ambient_occlusion=On", "ao=on", "dynamic_lighting=on"] {
            assert!(!ClientOptions::from_text(bad).ambient_occlusion, "{bad}: off, the default");
        }
    }

    /// Sun Shadows, off by default, kept only when on, and apart from
    /// Dynamic Lighting (either may be on without the other); anything but
    /// on or off leaves them off.
    #[test]
    fn sun_shadows_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.sun_shadows, "off by default");
        assert!(!d.to_text().contains("sun_shadows"), "the default not written");
        let on = ClientOptions { sun_shadows: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nsun_shadows=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        let both = ClientOptions { sun_shadows: true, dynamic_lighting: true, ..Default::default() };
        assert_eq!(ClientOptions::from_text(&both.to_text()), both);
        assert!(!ClientOptions::from_text("sun_shadows=on").dynamic_lighting, "Dynamic Lighting not turned on with them");
        assert!(ClientOptions::from_text("sun_shadows=off") == d);
        for bad in ["sun_shadows=1", "sun_shadows=", "sun_shadows=On", "shadows=on"] {
            assert!(!ClientOptions::from_text(bad).sun_shadows, "{bad}: off, the default");
        }
    }

    /// Light Shadows, off by default, kept only when on, and apart from
    /// Dynamic Lighting and Sun Shadows (each may be on without the others);
    /// anything but on or off leaves them off.
    #[test]
    fn light_shadows_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.light_shadows, "off by default");
        assert!(!d.to_text().contains("light_shadows"), "the default not written");
        let on = ClientOptions { light_shadows: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nlight_shadows=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        let all = ClientOptions { light_shadows: true, sun_shadows: true, dynamic_lighting: true, ..Default::default() };
        assert_eq!(ClientOptions::from_text(&all.to_text()), all);
        let them = ClientOptions::from_text("light_shadows=on");
        assert!(!them.dynamic_lighting && !them.sun_shadows, "Dynamic Lighting and Sun Shadows not turned on with them");
        assert!(ClientOptions::from_text("light_shadows=off") == d);
        for bad in ["light_shadows=1", "light_shadows=", "light_shadows=On", "shadows=on", "sun_shadows=on"] {
            assert!(!ClientOptions::from_text(bad).light_shadows, "{bad}: off, the default");
        }
    }

    /// Underwater Life: kept only when on.
    #[test]
    fn underwater_life_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(d.underwater_life == 0 && !d.to_text().contains("underwater_life"), "off by default, not written");
        for (n, word) in [(1, "light"), (2, "full")] {
            let on = ClientOptions { underwater_life: n, ..Default::default() };
            assert!(on.to_text().contains(&format!("underwater_life={word}\n")));
            assert_eq!(ClientOptions::from_text(&on.to_text()).underwater_life, n);
        }
        for bad in ["underwater_life=2", "underwater_life=Full", "underwater_life="] {
            assert_eq!(ClientOptions::from_text(bad).underwater_life, 0, "{bad}: off");
        }
    }

    /// Advanced Weather: the same.
    #[test]
    fn advanced_weather_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(d.advanced_weather == 0 && !d.to_text().contains("advanced_weather"), "off by default, not written");
        for (n, word) in [(1, "on"), (2, "ultra")] {
            let on = ClientOptions { advanced_weather: n, ..Default::default() };
            assert!(on.to_text().contains(&format!("advanced_weather={word}\n")));
            assert_eq!(ClientOptions::from_text(&on.to_text()).advanced_weather, n);
        }
        for bad in ["advanced_weather=2", "advanced_weather=Ultra", "advanced_weather="] {
            assert_eq!(ClientOptions::from_text(bad).advanced_weather, 0, "{bad}: off");
        }
    }

    /// Traced Light: off by default and not written then, its two ways kept,
    /// anything else off.
    #[test]
    fn traced_light_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(d.traced_light == 0 && !d.to_text().contains("traced_light"), "off by default, not written");
        for (n, word) in [(1, "sky"), (2, "bounce")] {
            let on = ClientOptions { traced_light: n, ..Default::default() };
            assert!(on.to_text().contains(&format!("traced_light={word}\n")));
            assert_eq!(ClientOptions::from_text(&on.to_text()).traced_light, n);
        }
        for bad in ["traced_light=on", "traced_light=2", "traced_light=Sky", "traced_light="] {
            assert_eq!(ClientOptions::from_text(bad).traced_light, 0, "{bad}: off");
        }
    }

    /// Dark Places: Painted Fill by default and not written then, Torches
    /// Only kept; anything else Painted Fill.
    #[test]
    fn dark_places_kept_only_when_torches() {
        let d = ClientOptions::default();
        assert!(d.dark_places == 0 && !d.to_text().contains("dark_places"), "Painted Fill by default, not written");
        let t = ClientOptions { dark_places: 1, ..Default::default() };
        assert!(t.to_text().contains("dark_places=torches\n"));
        assert_eq!(ClientOptions::from_text(&t.to_text()).dark_places, 1);
        assert_eq!(ClientOptions::from_text("dark_places=fill").dark_places, 0);
        for bad in ["dark_places=on", "dark_places=1", "dark_places=Torches", "dark_places="] {
            assert_eq!(ClientOptions::from_text(bad).dark_places, 0, "{bad}: Painted Fill");
        }
    }

    /// Traced Reflections: off by default and not written then, kept when
    /// on, nothing else turned on with it; anything but on or off leaves it
    /// off.
    #[test]
    fn traced_reflections_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.traced_reflections && !d.to_text().contains("traced_reflections"), "off by default, not written");
        let on = ClientOptions { traced_reflections: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntraced_reflections=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        let it = ClientOptions::from_text("traced_reflections=on");
        assert!(!it.ray_tracing && !it.improved_water && !it.sun_shadows, "nothing it needs turned on with it");
        for bad in ["traced_reflections=yes", "traced_reflections=1", "traced_reflections=On", "traced_reflections="] {
            assert!(!ClientOptions::from_text(bad).traced_reflections, "{bad}: off");
        }
    }

    /// Ray Tracing: off by default and not written then, kept when on, and
    /// nothing else turned on with it; anything but on or off leaves it off.
    #[test]
    fn ray_tracing_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.ray_tracing && !d.to_text().contains("ray_tracing"), "off by default, not written");
        let on = ClientOptions { ray_tracing: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nray_tracing=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        let it = ClientOptions::from_text("ray_tracing=on");
        assert!(!it.sun_shadows && !it.dynamic_lighting, "Sun Shadows and Dynamic Lighting not turned on with it");
        for bad in ["ray_tracing=1", "ray_tracing=", "ray_tracing=On", "raytracing=on"] {
            assert!(!ClientOptions::from_text(bad).ray_tracing, "{bad}: off, the default");
        }
    }

    /// Field of View: the game's 55 by default and not written then, kept
    /// from 45 to 95 and read back as kept; anything else leaves the game's.
    #[test]
    fn field_of_view_kept_when_changed() {
        let d = ClientOptions::default();
        assert_eq!(d.fov, 55, "the game's");
        assert_eq!(FOV_GAME as f32, crate::walker::FOV, "the walker's camera's");
        assert!(!d.to_text().contains("fov"), "the default not written");
        for f in [FOV_MIN, 60, 75, FOV_MAX] {
            let c = ClientOptions { fov: f, ..Default::default() };
            let t = c.to_text();
            assert!(t.contains(&format!("fov={f}\n")), "{t}");
            assert_eq!(ClientOptions::from_text(&t), c, "{f}: round trip");
        }
        for bad in ["fov=44", "fov=96", "fov=", "fov=wide", "fov=-55", "fov=300"] {
            assert_eq!(ClientOptions::from_text(bad).fov, FOV_GAME, "{bad}: the game's");
        }
        assert_eq!(ClientOptions::from_text("fov=95").fov, 95);
    }

    /// Shadow Distance, the game's 250 by default and not written then, kept
    /// between it and 1000; anything else leaves the game's.
    #[test]
    fn shadow_distance_kept_when_raised() {
        let d = ClientOptions::default();
        assert_eq!(d.shadow_distance, 250, "the game's");
        assert!(!d.to_text().contains("shadow_distance"), "the default not written");
        let far = ClientOptions { shadow_distance: 750, ..Default::default() };
        assert_eq!(far.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nshadow_distance=750\n");
        assert_eq!(ClientOptions::from_text(&far.to_text()), far);
        for bad in ["shadow_distance=1001", "shadow_distance=249", "shadow_distance=", "shadow_distance=far", "shadow_distance=-500"] {
            assert_eq!(ClientOptions::from_text(bad).shadow_distance, 250, "{bad}: the game's");
        }
        assert_eq!(ClientOptions::from_text("shadow_distance=1000").shadow_distance, 1000);
    }

    #[test]
    fn landscape_switches_persist_separately() {
        let off = ClientOptions::default();
        assert!(!off.terrain_blending && !off.wet_surfaces && !off.procedural_grass);
        for key in ["terrain_blending", "procedural_grass", "wet_surfaces"] {
            let c = ClientOptions::from_text(&format!("{key}=on"));
            assert_eq!([c.terrain_blending, c.procedural_grass, c.wet_surfaces].into_iter().filter(|x| *x).count(), 1);
            assert!(!c.material_detail && !c.dynamic_lighting);
            assert!(ClientOptions::from_text(&c.to_text()) == c);
            assert!(ClientOptions::from_text(&format!("{key}=on\n{key}=off")) == off);
        }
    }

    #[test]
    fn image_finish_kept_only_when_on() {
        let original = ClientOptions::default();
        assert!(!original.material_detail && !original.to_text().contains("material_detail"));
        let on = ClientOptions::from_text("material_detail=on");
        assert!(on.material_detail && !on.dynamic_lighting);
        assert!(ClientOptions::from_text(&on.to_text()) == on);
        assert!(!ClientOptions::from_text("material_detail=on\nmaterial_detail=off").material_detail);
        assert!(!ClientOptions::from_text("material_detail=unknown").material_detail);
        let d = ClientOptions::default();
        assert_eq!((d.texture_filtering, d.edge_smoothing, d.glow, d.hdr_lighting), (1, false, render::finish::GlowLook::Off, false), "all off, the game's picture");
        for key in ["texture_filtering", "edge_smoothing", "glow", "hdr_lighting"] {
            assert!(!d.to_text().contains(key), "{key}: the default not written");
        }
        let on = ClientOptions { texture_filtering: 16, edge_smoothing: true, glow: render::finish::GlowLook::Halo, hdr_lighting: true, ..Default::default() };
        let text = on.to_text();
        for line in ["texture_filtering=16\n", "edge_smoothing=on\n", "glow=on\n", "hdr_lighting=on\n"] {
            assert!(text.contains(line), "{line:?} written");
        }
        assert!(ClientOptions::from_text(&text) == on, "and read back");
        for n in [2u8, 4, 8, 16] {
            assert_eq!(ClientOptions::from_text(&format!("texture_filtering={n}")).texture_filtering, n);
        }
        // Glow's other look, Full, its own value; `on` (what Glow wrote when
        // it had one look) Halo
        let full = ClientOptions { glow: render::finish::GlowLook::Full, ..Default::default() };
        assert!(full.to_text().contains("glow=full\n"), "Full written");
        assert_eq!(ClientOptions::from_text("glow=full").glow, render::finish::GlowLook::Full, "and read back");
        assert_eq!(ClientOptions::from_text("glow=on").glow, render::finish::GlowLook::Halo, "on: Halo");
        for bad in ["texture_filtering=3", "texture_filtering=0", "texture_filtering=32", "texture_filtering=", "edge_smoothing=1", "glow=On", "glow=halo", "hdr_lighting=yes"] {
            assert!(ClientOptions::from_text(bad) == d, "{bad}: the default");
        }
    }

    /// Spell Effects, 64 by default and not written then, kept from the
    /// PS2's 24 to 96; anything else leaves the default.
    #[test]
    fn spell_effects_kept_when_moved() {
        let d = ClientOptions::default();
        assert_eq!(d.spell_effects, 64, "the default");
        assert!(!d.to_text().contains("spell_effects"), "the default not written");
        let ps2 = ClientOptions { spell_effects: 24, ..Default::default() };
        assert_eq!(ps2.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nspell_effects=24\n", "the PS2's written");
        assert_eq!(ClientOptions::from_text(&ps2.to_text()), ps2);
        for n in [24, 40, 96] {
            assert_eq!(ClientOptions::from_text(&format!("spell_effects={n}")).spell_effects, n);
        }
        for bad in ["spell_effects=23", "spell_effects=97", "spell_effects=", "spell_effects=lots", "spell_effects=-64", "spell_effects=300"] {
            assert_eq!(ClientOptions::from_text(bad).spell_effects, SPELL_FX_DEFAULT, "{bad}: the default");
        }
    }

    /// Dynamic Lighting, off by default (the PS2's light), kept only when
    /// on; anything but on or off leaves it off.
    #[test]
    fn dynamic_lighting_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.dynamic_lighting, "off, the PS2's");
        assert!(!d.to_text().contains("dynamic_lighting"), "the default not written");
        let on = ClientOptions { dynamic_lighting: true, ..Default::default() };
        assert_eq!(on.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ndynamic_lighting=on\n");
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        assert!(ClientOptions::from_text("dynamic_lighting=off") == d);
        for bad in ["dynamic_lighting=1", "dynamic_lighting=", "dynamic_lighting=On", "lighting=on"] {
            assert!(!ClientOptions::from_text(bad).dynamic_lighting, "{bad}: off, the default");
        }
    }

    /// Personal Light, on by default (the game's light round the player),
    /// kept only when off; anything but on or off leaves it on. The control:
    /// Dynamic Lighting's line is not its.
    #[test]
    fn personal_light_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.personal_light, "on, the game's");
        assert!(!d.to_text().contains("personal_light"), "the default not written");
        let off = ClientOptions { personal_light: false, ..Default::default() };
        assert_eq!(off.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\npersonal_light=off\n");
        assert_eq!(ClientOptions::from_text(&off.to_text()), off);
        assert!(ClientOptions::from_text("personal_light=on") == d);
        let both = ClientOptions { personal_light: false, dynamic_lighting: true, ..Default::default() };
        assert_eq!(ClientOptions::from_text(&both.to_text()), both);
        for bad in ["personal_light=0", "personal_light=", "personal_light=Off", "light=off", "dynamic_lighting=off"] {
            assert!(ClientOptions::from_text(bad).personal_light, "{bad}: on, the default");
        }
    }

    /// Particles, PS2 by default (the game's look), kept only when Exact;
    /// anything but ps2 or exact leaves it PS2. The control: Ground Fog's
    /// Exact is not the particles'.
    #[test]
    fn particles_kept_only_when_exact() {
        let d = ClientOptions::default();
        assert!(d.ps2_particles, "PS2, the game's");
        assert_eq!(ClientOptions { ps2_particles: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nparticles=exact\n");
        assert!(!d.to_text().contains("particles"), "the default not written");
        let c = ClientOptions::from_text("particles=exact");
        assert!(!c.ps2_particles && c.ps2_fog && c.environment == 100, "Particles alone");
        assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        assert!(ClientOptions::from_text("particles=ps2") == d);
        for bad in ["particles=off", "particles=", "particle=exact", "particles=PS2"] {
            assert!(ClientOptions::from_text(bad).ps2_particles, "{bad}: PS2, the default");
        }
        assert!(ClientOptions::from_text("ground_fog=exact").ps2_particles, "Ground Fog's Exact is not the particles'");
    }

    /// Ground Fog, PS2 by default (the game's look), kept only when Exact;
    /// anything but ps2 or exact leaves it PS2. The control: Environment off
    /// is not Ground Fog's Exact.
    #[test]
    fn ground_fog_kept_only_when_exact() {
        let d = ClientOptions::default();
        assert!(d.ps2_fog, "PS2, the game's");
        assert_eq!(ClientOptions { ps2_fog: false, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nground_fog=exact\n");
        assert!(!d.to_text().contains("ground_fog"), "the default not written");
        let c = ClientOptions::from_text("ground_fog=exact");
        assert!(!c.ps2_fog && c.environment == 100 && c.flora == 100, "Ground Fog alone");
        assert!(ClientOptions::from_text("ground_fog=ps2") == d);
        for bad in ["ground_fog=off", "ground_fog=", "groundfog=exact", "ground_fog=PS2"] {
            assert!(ClientOptions::from_text(bad).ps2_fog, "{bad}: PS2, the default");
        }
        assert!(ClientOptions::from_text("environment=off").ps2_fog);
    }

    /// The touch rows: the pad as it was unless chosen (both sizes 100, its
    /// own opacity, no edge), each written only when not, read back in its
    /// range; anything else leaves that row as it was. An older file's Touch
    /// Pad Size is both sizes, unless the file has a size of its own (in
    /// either order); a save then writes the two, not it. The controls: out
    /// of its 50 to 100 the old line is nothing, and the default pad's
    /// options are `touch::Opts`' default.
    #[test]
    fn touch_rows_kept_only_when_not_the_pad_as_it_was() {
        let d = ClientOptions::default();
        assert_eq!((d.touch_stick, d.touch_buttons, d.touch_opacity, d.touch_edge), (100, 100, 100, 0));
        assert_eq!(d.touch_opts(false), crate::touch::Opts::default(), "the pad as it was");
        assert_eq!((TOUCH_SIZE_MIN, TOUCH_SIZE_MAX, TOUCH_OPACITY_MIN, TOUCH_OPACITY_MAX, TOUCH_EDGE_MAX), (50, 200, 10, 200, 10));
        assert!(!d.to_text().contains("touch"), "the defaults not written");
        let c = ClientOptions { touch_stick: 150, touch_buttons: 55, touch_opacity: 40, touch_edge: 6, ..Default::default() };
        assert_eq!(c.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntouch_stick=150\ntouch_buttons=55\ntouch_opacity=40\ntouch_edge=6\n");
        assert!(ClientOptions::from_text(&c.to_text()) == c);
        assert_eq!(c.touch_opts(false), crate::touch::Opts { stick: 1.5, buttons: 0.55, opacity: 0.4, edge: 0.06, ..Default::default() });
        for (line, want) in [("touch_stick=200", (200, 100, 100, 0)), ("touch_buttons=50", (100, 50, 100, 0)), ("touch_opacity=10", (100, 100, 10, 0)), ("touch_edge=10", (100, 100, 100, 10))] {
            let c = ClientOptions::from_text(line);
            assert_eq!((c.touch_stick, c.touch_buttons, c.touch_opacity, c.touch_edge), want, "{line}");
        }
        for bad in ["touch_stick=49", "touch_stick=201", "touch_buttons=", "touch_buttons=x", "touch_opacity=9", "touch_opacity=201", "touch_edge=11", "touch_edge=-1", "touchstick=150"] {
            let c = ClientOptions::from_text(bad);
            assert_eq!((c.touch_stick, c.touch_buttons, c.touch_opacity, c.touch_edge), (100, 100, 100, 0), "{bad}: as it was");
        }
        // an older client.opt's Touch Pad Size: both sizes
        let old = ClientOptions::from_text("lod=on\ntouch_size=70\n");
        assert_eq!((old.touch_stick, old.touch_buttons), (70, 70));
        assert_eq!(old.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntouch_stick=70\ntouch_buttons=70\n", "saved as the two");
        assert_eq!(old.touch_opts(false), crate::touch::Opts::sized(0.7), "drawn as Touch Pad Size 70 was");
        assert_eq!(ClientOptions::from_text("touch_size=50").touch_buttons, 50);
        for (text, want) in [("touch_size=70\ntouch_stick=120", (120, 70)), ("touch_stick=120\ntouch_size=70", (120, 70)), ("touch_buttons=80\ntouch_size=60", (60, 80))] {
            let c = ClientOptions::from_text(text);
            assert_eq!((c.touch_stick, c.touch_buttons), want, "{text:?}: a size of its own wins");
        }
        for bad in ["touch_size=49", "touch_size=101", "touch_size=150", "touch_size=", "touch_size=x"] {
            let c = ClientOptions::from_text(bad);
            assert_eq!((c.touch_stick, c.touch_buttons), (100, 100), "{bad}: the control, as it was");
        }
    }

    /// Move Touch Pad's moves and Button Layout (petition 2084): written only
    /// when moved or Bottom, read back as written; an edit's options come back
    /// in the rows' steps (a pinch's size to fives, a move to thousandths) with
    /// the opacity and the layout left. The controls: a line of five numbers,
    /// one past the farthest move, or a layout not named is nothing.
    #[test]
    fn the_touch_pads_moves_and_layout_are_kept() {
        let d = ClientOptions::default();
        assert_eq!((d.touch_moves, d.touch_low_start), ([[0; 2]; 3], false));
        let c = ClientOptions { touch_moves: [[120, -340], [0, 0], [-5, 2999]], touch_low_start: true, ..Default::default() };
        assert_eq!(c.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\ntouch_moves=120,-340,0,0,-5,2999\ntouch_layout=bottom\n");
        assert!(ClientOptions::from_text(&c.to_text()) == c);
        let o = c.touch_opts(false);
        assert_eq!((o.moves, o.low_start), ([[0.12, -0.34], [0.0, 0.0], [-0.005, 2.999]], true));
        let mut e = o;
        (e.stick, e.buttons, e.moves[1], e.opacity, e.low_start) = (1.234, 0.5, [0.0004, -9.0], 0.3, false);
        let k = ClientOptions { touch_opacity: 70, ..c }.with_touch_opts(false, &e);
        assert_eq!((k.touch_stick, k.touch_buttons, k.touch_moves[1], k.touch_opacity, k.touch_low_start), (125, 50, [0, -3000], 70, true));
        for bad in ["touch_moves=1,2,3,4,5", "touch_moves=1,2,3,4,5,3001", "touch_moves=1,2,3,4,5,-32768", "touch_moves=1,2,3,4,5,x", "touch_layout=low"] {
            let c = ClientOptions::from_text(bad);
            assert_eq!((c.touch_moves, c.touch_low_start), ([[0; 2]; 3], false), "{bad}");
        }
        assert!(ClientOptions::from_text("touch_layout=bottom\ntouch_layout=classic").touch_opts(false) == crate::touch::Opts::default());
    }

    #[test]
    fn upright_and_sideways_keep_touch_layouts_of_their_own() {
        use crate::touch::{Control, Opts, reset_opts};
        let up = Control::Button(crate::input::bit::UP).index();
        // an older file's one layout is both windows', until one is changed
        let old = ClientOptions::from_text("touch_stick=120\ntouch_opacity=70\ntouch_pos.up=400,6600\n");
        assert_eq!((old.touch_tall, old.touch_opts(true)), (None, old.touch_opts(false)));
        for tall in [false, true] {
            let mut edit = Opts { stick: 0.8, buttons: 1.5, edge: 0.04, ..old.touch_opts(tall) };
            edit.positions[up] = Some([900, 3000]);
            edit.moves[0] = [0.1, -0.2];
            let c = old.with_touch_opts(tall, &edit);
            assert_eq!((c.touch_opts(tall), c.touch_opts(!tall)), (edit, old.touch_opts(!tall)), "tall {tall}: the other is left");
            let text = c.to_text();
            assert_eq!(text.matches("touch_tall=").count(), 1, "{text}");
            assert!(ClientOptions::from_text(&text) == c, "tall {tall}: {text}");
            // in any order of lines
            let turned: Vec<&str> = text.lines().rev().collect();
            assert!(ClientOptions::from_text(&turned.join("\n")) == c);
            // one reset leaves the other, both reset leave nothing written
            let r = c.with_touch_opts(tall, &reset_opts(edit));
            assert_eq!((r.touch_opts(tall), r.touch_opts(!tall)), (Opts { opacity: 0.7, ..Opts::default() }, old.touch_opts(!tall)));
            assert!(ClientOptions::from_text(&r.to_text()) == r, "a default beside a moved one is kept");
            let r = r.with_touch_opts(!tall, &reset_opts(edit));
            assert!(!r.to_text().contains("touch_pos") && !r.to_text().contains("touch_tall"));
            assert_eq!(r.touch_tall, None);
        }
        for bad in ["touch_tall=100,100,0,0,0,0,0,0", "touch_tall=49,100,0,0,0,0,0,0,0", "touch_tall=100,201,0,0,0,0,0,0,0", "touch_tall=100,100,11,0,0,0,0,0,0", "touch_tall=100,100,0,0,0,0,0,0,3001", "touch_tall=100,100,0,0,0,x,0,0,0", "touch_tall_pos.up=1,2"] {
            assert!(ClientOptions::from_text(bad) == ClientOptions::from_text(""), "{bad}");
        }
    }

    #[test]
    fn individual_touch_positions_round_trip_on_top_of_an_older_layout() {
        use crate::touch::Control;
        let old = ClientOptions::from_text("touch_moves=100,50,-5,0,33,10\ntouch_layout=bottom\ntouch_opacity=70\n");
        let mut edit = old.touch_opts(false);
        for control in Control::all() {
            edit.positions[control.index()] = Some([control.index() as u16 * 100, 10_000]);
        }
        let saved = old.with_touch_opts(false, &edit);
        let text = saved.to_text();
        assert!(text.contains("touch_pos.left_stick=1600,10000\n"));
        assert!(text.contains("touch_pos.cross=1400,10000\n"));
        assert!(ClientOptions::from_text(&text) == saved);
        assert_eq!(saved.touch_opts(false), edit);
        let bad = "touch_pos.right_stick=10001,500\ntouch_pos.left_stick=-1,50\ntouch_pos.select=1,2,3\ntouch_pos.unknown=0,0\n";
        assert_eq!(ClientOptions::from_text(bad).touch_positions, [None; 18]);
        let reset = saved.with_touch_opts(false, &crate::touch::reset_opts(edit));
        assert!(!reset.to_text().contains("touch_pos."));
        assert_eq!((reset.touch_moves, reset.touch_opacity, reset.touch_low_start), ([[0; 2]; 3], 70, true));
    }

    #[test]
    fn touch_editor_save_updates_only_its_rows_after_the_store_accepts_them() {
        let mut edit = crate::touch::Opts::default();
        edit.positions[crate::touch::Control::Stick(0).index()] = Some([3200, 8800]);
        testing::reset(false);
        set_client(ClientOptions { brightness: 7, ..client() });
        assert!(keep_touch_options(&[Some(edit), None]));
        assert_eq!(client().brightness, 7);
        assert_eq!(read_client().brightness, ClientOptions::default().brightness);
        assert_eq!(read_client().touch_opts(false), edit);
        testing::reset(true);
        assert!(!keep_touch_options(&[Some(edit), None]));
        assert_eq!(touch_options((844, 390)), crate::touch::Opts::default());
    }

    /// A share keeps every key at all of it and none at 0; between, about
    /// that many in a hundred, and every key kept at a share kept above it.
    /// The control: a share of 50 keeps neither all nor none.
    #[test]
    fn a_share_keeps_its_part_and_more_as_it_grows() {
        let keys = 0..20_000u64;
        assert!(keys.clone().all(|k| share_keeps(k, SHARE_FULL)), "all at 100");
        assert!(keys.clone().all(|k| !share_keeps(k, 0)), "none at 0");
        for share in (SHARE_STEP..SHARE_FULL).step_by(SHARE_STEP as usize) {
            let n = keys.clone().filter(|&k| share_keeps(k, share)).count();
            let want = 20_000 * share as usize / 100;
            assert!(n.abs_diff(want) < 400, "{share}: {n} of 20000, not about {want}");
            assert!(keys.clone().filter(|&k| share_keeps(k, share)).all(|k| share_keeps(k, share + SHARE_STEP)), "{share}: kept above it too");
        }
        let half = keys.clone().filter(|&k| share_keeps(k, 50)).count();
        assert!(half > 0 && half < 20_000, "the control");
    }

    /// Flora, Environment and Weather, all of each by default, each kept
    /// only when less: none as `off` (what the On/Off rows' builds wrote, and
    /// read, so a file of theirs reads the same), else its number; `on` reads
    /// as all; anything but a step of ten leaves the default; none moves
    /// another.
    #[test]
    fn flora_environment_and_weather_kept_only_when_less() {
        let d = ClientOptions::default();
        assert_eq!((d.flora, d.environment, d.weather), (100, 100, 100), "all of each, the game's");
        assert_eq!(d.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\n", "nothing kept at the game's");
        assert_eq!(ClientOptions { flora: 0, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nflora=off\n");
        assert_eq!(ClientOptions { environment: 0, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nenvironment=off\n");
        assert_eq!(ClientOptions { flora: 40, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nflora=40\n");
        assert_eq!(ClientOptions { weather: 30, ..Default::default() }.to_text(), "lod=on\nbrightness=5\ncamera_distance=11\nweather=30\n");
        let c = ClientOptions::from_text("flora=off");
        assert_eq!((c.flora, c.environment, c.weather), (0, 100, 100), "Flora alone");
        let c = ClientOptions::from_text("environment=off");
        assert_eq!((c.flora, c.environment, c.weather), (100, 0, 100), "Environment alone");
        let c = ClientOptions::from_text("environment=70\nweather=0");
        assert_eq!((c.flora, c.environment, c.weather), (100, 70, 0), "numbers");
        assert!(ClientOptions::from_text("flora=on\nenvironment=on\nweather=on") == d);
        for v in [0, 10, 50, 90] {
            let c = ClientOptions { flora: v, environment: v, weather: v, ..Default::default() };
            assert!(ClientOptions::from_text(&c.to_text()) == c, "{v} read back");
        }
        for bad in ["flora=45", "environment=no", "flora=", "weather=110", "weather=-10"] {
            let c = ClientOptions::from_text(bad);
            assert_eq!((c.flora, c.environment, c.weather), (100, 100, 100), "{bad}: the default");
        }
    }

    /// The Faction Tracker: off and Both by default and then not written; kept
    /// otherwise and read back; a style not known is the default.
    #[test]
    fn faction_tracker_kept_only_off_the_default() {
        use crate::factiontrack::Style;
        let d = ClientOptions::default();
        assert_eq!((d.faction_track, d.faction_track_style), (false, Style::Both));
        assert!(!d.to_text().contains("faction_track"), "nothing kept by default");
        let c = ClientOptions { faction_track: true, faction_track_style: Style::Bar, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("faction_track=on\n") && t.contains("faction_track_shows=bar\n"), "{t}");
        assert!(ClientOptions::from_text(&t) == c, "read back");
        let c = ClientOptions::from_text("faction_track_shows=number");
        assert_eq!((c.faction_track, c.faction_track_style), (false, Style::Number));
        assert_eq!(ClientOptions::from_text("faction_track_shows=x").faction_track_style, Style::Both, "unknown: the default");
    }

    /// Master Volume (petition 3261): 100, the game's, by default and then not
    /// written (a client.opt of before reads as the game's); turned down it is
    /// kept and read back; a value past 100 or not a number is the game's.
    #[test]
    fn master_volume_kept_only_turned_down() {
        let d = ClientOptions::default();
        assert_eq!(d.master_volume, 100);
        assert!(!d.to_text().contains("master_volume"), "nothing kept by default");
        let c = ClientOptions { master_volume: 15, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("master_volume=15\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t).master_volume, 15);
        assert_eq!(ClientOptions::from_text("master_volume=0").master_volume, 0, "silence kept");
        for bad in ["master_volume=101", "master_volume=x", "master_volume=-5"] {
            assert_eq!(ClientOptions::from_text(bad).master_volume, 100, "{bad}: the game's");
        }
        assert_eq!(ClientOptions::from_text("foliage_reacts=on").master_volume, 100, "an older file: the game's");
    }

    /// Foliage Density (Retail, 2x, 3x) and Foliage Reacts (off): the game's
    /// by default and then not written; kept otherwise and read back; a
    /// density outside 1 to 3 is the default.
    #[test]
    fn foliage_kept_only_off_the_games() {
        let d = ClientOptions::default();
        assert_eq!((d.foliage_density, d.foliage_reacts), (1, false), "the game's");
        assert!(!d.to_text().contains("foliage"), "nothing kept at the game's");
        let c = ClientOptions { foliage_density: 3, foliage_reacts: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("foliage_density=3\n") && t.contains("foliage_reacts=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t) == c, "read back");
        let c = ClientOptions::from_text("foliage_density=2");
        assert_eq!((c.foliage_density, c.foliage_reacts, c.flora), (2, false, 100), "Density alone");
        for bad in ["foliage_density=0", "foliage_density=4", "foliage_density=x", "foliage_reacts=yes"] {
            let c = ClientOptions::from_text(bad);
            assert_eq!((c.foliage_density, c.foliage_reacts), (1, false), "{bad}: the default");
        }
    }

    /// Improved Water: off by default and then not written; on kept and read
    /// back; anything else off.
    #[test]
    fn character_reflections_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.character_reflections && !d.to_text().contains("character_reflections"), "off by default, not written");
        let on = ClientOptions { character_reflections: true, ..Default::default() };
        assert!(on.to_text().contains("character_reflections=on\n"), "{}", on.to_text());
        assert!(ClientOptions::from_text(&on.to_text()).character_reflections, "read back");
        assert!(!ClientOptions::from_text("character_reflections=on").improved_water, "Improved Water not turned on with it");
        assert!(!ClientOptions::from_text("character_reflections=on\ncharacter_reflections=off").character_reflections, "the last line wins");
        for bad in ["character_reflections=1", "character_reflections=yes", "character_reflections=On", "character_reflections="] {
            assert!(!ClientOptions::from_text(bad).character_reflections, "{bad}: off");
        }
    }

    #[test]
    fn improved_water_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.improved_water, "off, the game's water");
        assert!(!d.to_text().contains("water"), "nothing kept while off");
        let c = ClientOptions { improved_water: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("improved_water=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t) == c, "read back");
        assert!(!ClientOptions::from_text("improved_water=on\nimproved_water=off").improved_water, "the last line wins");
        for bad in ["improved_water=1", "improved_water=yes", "improved_water=", "water=on"] {
            assert!(!ClientOptions::from_text(bad).improved_water, "{bad}: off");
        }
    }

    /// World Distance (Retail): the game's by default and then not written;
    /// each step kept and read back with Fog off beside it; anything not a
    /// step is Retail; drawn at most 2x in a page or on a phone, 3x on a
    /// computer, as a scale of the game's radii.
    #[test]
    fn world_distance_round_trips() {
        let d = ClientOptions::default();
        assert_eq!(d.world_distance, 100, "Retail");
        assert!(!d.to_text().contains("world_distance"), "nothing kept at the game's");
        for v in WORLD_DISTANCES {
            let c = ClientOptions { world_distance: v, fog: 0, ..Default::default() };
            let t = c.to_text();
            assert_eq!(t.contains(&format!("world_distance={v}\n")), v != 100, "{t}");
            assert!(ClientOptions::from_text(&t) == c, "{v}: read back");
        }
        for bad in ["world_distance=0", "world_distance=120", "world_distance=400", "world_distance=x", "world_distance=-150"] {
            assert_eq!(ClientOptions::from_text(bad).world_distance, 100, "{bad}: Retail");
        }
        let far = ClientOptions { world_distance: 300, ..Default::default() };
        assert_eq!(world_distance_drawn(&far), if cfg!(any(target_arch = "wasm32", target_os = "android")) { 200 } else { 300 });
        assert_eq!(world_distance_drawn(&ClientOptions { world_distance: 50, ..Default::default() }), 100, "never nearer than the game's");
        assert_eq!(world_distance_drawn(&ClientOptions::default()), 100);
    }

    /// Foliage Distance (Retail): the game's by default and then not
    /// written; each step kept and read back, beside the other Foliage rows;
    /// anything not a step is Retail; drawn at most 2x in a page or on a
    /// phone, 3x on a computer.
    #[test]
    fn foliage_distance_round_trips() {
        let d = ClientOptions::default();
        assert_eq!(d.foliage_distance, 100, "Retail");
        assert!(!d.to_text().contains("foliage_distance"), "nothing kept at the game's");
        for v in FOLIAGE_DISTANCES {
            let c = ClientOptions { foliage_distance: v, foliage_density: 2, ..Default::default() };
            let t = c.to_text();
            assert_eq!(t.contains(&format!("foliage_distance={v}\n")), v != 100, "{t}");
            assert!(ClientOptions::from_text(&t) == c, "{v}: read back");
        }
        for bad in ["foliage_distance=0", "foliage_distance=120", "foliage_distance=400", "foliage_distance=x", "foliage_distance=-150"] {
            assert_eq!(ClientOptions::from_text(bad).foliage_distance, 100, "{bad}: Retail");
        }
        let far = ClientOptions { foliage_distance: 300, ..Default::default() };
        assert_eq!(foliage_distance_drawn(&far), if cfg!(any(target_arch = "wasm32", target_os = "android")) { 200 } else { 300 });
        assert_eq!(foliage_distance_drawn(&ClientOptions::default()), 100);
    }

    /// Render Scale, taken out on 2026-12-08: a kept `render_scale=` line of
    /// any value is read and changes nothing; HUD, Nearest by default (since 2026-10-28; Sharp the day
    /// before), kept only when Sharp, and a file from the builds that wrote
    /// `hud=nearest` (Sharp their default) reads the same; neither moves the
    /// other, and anything else leaves each at its default.
    #[test]
    fn render_scale_and_hud_kept_only_off_their_defaults() {
        use render::ui::HudFilter;
        let d = ClientOptions::default();
        assert_eq!((d.hud, d.text), (HudFilter::Nearest, render::ui::TextFilter::Sharp), "the HUD Nearest, the game's");
        let head = "lod=on\nbrightness=5\ncamera_distance=11\n";
        assert_eq!(d.to_text(), head, "none written at their defaults");
        assert_eq!(ClientOptions { hud: HudFilter::Sharp, ..d }.to_text(), format!("{head}hud=sharp\n"));
        for k in [1, 2, 4] {
            assert_eq!(ClientOptions::from_text(&format!("render_scale={k}")), d, "a kept Render Scale x{k}: nothing");
        }
        let c = ClientOptions::from_text("render_scale=4\nhud=sharp\n");
        assert_eq!(c, ClientOptions { hud: HudFilter::Sharp, ..d }, "the HUD kept, the old scale dropped");
        assert_eq!(c.to_text(), format!("{head}hud=sharp\n"), "and never written again");
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        assert_eq!(ClientOptions::from_text("hud=nearest\nrender_scale=1"), d, "the earlier builds' hud=nearest: the default");
        for bad in ["render_scale=3", "render_scale=8", "render_scale=0", "render_scale=x2", "hud=smooth", "hud="] {
            assert_eq!(ClientOptions::from_text(bad), d, "{bad}: the defaults");
        }
    }

    #[test]
    fn pc_profile_keeps_two_layouts_and_leaves_global_changes_pending() {
        testing::reset(false);
        let base = ClientOptions::default();
        let legacy = ClientOptions { chat_rows: 9, nameplate_scale: 130, ..base };
        testing::put(CLIENT_FILE, legacy.to_text().as_bytes());
        assert!(!pc_mode());
        assert_eq!(client().display_ui().nameplate_scale, 100);
        set_client(ClientOptions { camera_distance: 14, ..client() });
        set_ui_mode(true).unwrap();
        assert!(client().inline_chat && client().chat_always);
        assert_eq!((client().ability_bars, client().chat_rows, client().nameplate_scale), (4, 9, 130));
        assert_eq!(read_client().camera_distance, base.camera_distance);
        set_chat_detached(2, true).unwrap();
        keep_chat_pane_size(0, 85, 8);
        keep_chat_pane_size(2, 55, 4);
        set_ui_mode(false).unwrap();
        assert_eq!((client().chat_rows, client().chat_width), (9, 100));
        assert_eq!(client().camera_distance, 14);
        set_ui_mode(true).unwrap();
        CLIENT.with(|c| c.set(None));
        assert_eq!((client().chat_rows, client().chat_width, client().chat_detached), (8, 85, [false, true, false, false]));
        assert_eq!((chat_pane_size(0), chat_pane_size(1), chat_pane_size(2)), ((85, 8), (85, 8), (55, 4)));
        assert!(pc_mode());
        testing::reset(true);
        assert!(set_ui_mode(true).is_err());
        assert!(!pc_mode(), "the selector still represents the kept mode on a write failure");
    }

    /// A run of the client again in this window: nothing in memory.
    fn restart() {
        set_account_now(None);
        set_character_now(None);
        CLIENT.with(|c| c.set(None));
        bump_generation();
    }

    /// Two windows on one account (Zarkis, 2026-12-21: the Controller chosen,
    /// the PC interface back at the next start): each character keeps its own
    /// interface, options and HUD, whatever the other saves, and each window's
    /// title comes up as the character it last played.
    #[test]
    fn each_character_keeps_its_own_settings() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        // the account as an earlier build kept it: the PC interface, a volume
        set_place(Some(0));
        set_account("live", "zark");
        set_ui_mode(true).unwrap();
        set_client(ClientOptions { camera_distance: 14, ..kept_client() });
        assert!(save(&changed()));
        assert!(save_hud_layout("chat r 5 b 5\n"));
        restart();
        // both windows in, each its own character, both as the account was
        for (window, id, name) in [(0, 2359, "Zarkis"), (1, 2361, "Zarkisx")] {
            set_place(Some(window));
            restart();
            set_account("live", "zark");
            set_character(id, name);
            assert!(pc_mode(), "{name} starts as the account was");
            assert_eq!((client().camera_distance, game_options(), hud_layout().as_str()), (14, changed(), "chat r 5 b 5\n"), "{name}");
        }
        // window 1: the Controller, its own HUD and camera
        set_place(Some(0));
        restart();
        set_account("live", "zark");
        set_character(2359, "Zarkis");
        set_ui_mode(false).unwrap();
        assert!(save_hud_layout("chat r 9 b 9\n"));
        // window 2, still in the PC interface, saves its options
        set_place(Some(1));
        restart();
        set_account("live", "zark");
        set_character(2361, "Zarkisx");
        assert!(pc_mode(), "the other character's interface is its own");
        set_client(ClientOptions { camera_distance: 30, ..kept_client() });
        assert!(save(&GameOptions::default()));
        // the clients started again: the title before any login, then the world
        set_place(Some(0));
        restart();
        assert!(!pc_mode(), "window 1's title: as Zarkis left it");
        set_account("live", "zark");
        assert!(!pc_mode(), "and character select");
        set_character(2359, "Zarkis");
        assert_eq!((pc_mode(), client().camera_distance, game_options(), hud_layout().as_str()), (false, 14, changed(), "chat r 9 b 9\n"));
        set_place(Some(1));
        restart();
        assert!(pc_mode(), "window 2's title: as Zarkisx left it");
        // either character in the other's window: its own still
        set_account("live", "zark");
        set_character(2359, "Zarkis");
        assert_eq!((pc_mode(), client().camera_distance), (false, 14));
        set_character(2361, "Zarkisx");
        assert_eq!((pc_mode(), client().camera_distance, game_options()), (true, 30, GameOptions::default()));
        testing::reset(false);
    }

    /// The setup chosen as a character was made is put on at its first entry,
    /// over what the last character left, and never again; its HUD is not the
    /// last one's. The control: the same with nothing chosen.
    #[test]
    fn a_new_characters_setup_is_put_on_once() {
        testing::reset(false);
        set_account("live", "zark");
        set_character(1, "Old");
        set_ui_mode(true).unwrap();
        set_client(ClientOptions { brightness: 3, pc_action_rows: 1, ..kept_client() });
        assert!(save(&changed()) && save_hud_layout("chat r 5 b 5\n"));
        assert!(has_last_character());
        keep_play_style("Padder", Style::Pc);
        keep_play_style("Padder", Style::Controller);
        restart();
        set_account("live", "zark");
        set_character(2, "Padder");
        assert_eq!((pc_mode(), ability_bars(), client().brightness, game_options()), (false, 3, 3, changed()), "kept over a restart, the later choice");
        assert!(stacked_bars());
        assert_eq!(hud_layout(), Style::Controller.hud(false).unwrap(), "its own, not the last one's");
        // the player's own change stays at the next entry
        set_client(ClientOptions { ability_bars: 2, ..kept_client() });
        assert!(save(&changed()));
        set_character(1, "Old");
        set_character(2, "Padder");
        assert_eq!(ability_bars(), 2);
        // the one played before is as it was
        set_character(1, "Old");
        assert!(pc_mode() && client().pc_action_rows == 1 && hud_layout() == "chat r 5 b 5\n");
        keep_play_style("Plain", Style::Original);
        set_character(3, "Plain");
        assert!(!pc_mode() && ability_bars() == ABILITY_BARS_GAME && !stacked_bars());
        set_character(1, "Old");
        keep_play_style("Twin", Style::Same);
        for (id, name) in [(4, "Twin"), (5, "Unasked")] {
            set_character(1, "Old");
            set_character(id, name);
            assert!(pc_mode() && client().pc_action_rows == 1 && hud_layout() == "chat r 5 b 5\n", "{name}");
        }
        testing::reset(false);
    }

    /// A character with none of its own starts from the one last played in
    /// the window, and a layout it has none of is not another's; another
    /// account's character never lends it any (its login's name the longer).
    /// With no account known nothing changes: the window's files, as before.
    #[test]
    fn a_new_character_starts_from_the_windows_last() {
        testing::reset(false);
        set_character(1, "Nobody");
        assert!(character_key().is_none(), "no account: the window's own");
        set_account("live", "zark");
        set_character(1, "First");
        assert_eq!(hud_layout(), "");
        set_character(2, "Second");
        assert!(save_hud_layout("chat r 5 b 5\n"));
        set_client(ClientOptions { camera_distance: 30, ..kept_client() });
        assert!(save(&changed()));
        set_character(3, "Third");
        assert_eq!((client().camera_distance, game_options(), hud_layout().as_str()), (30, changed(), "chat r 5 b 5\n"));
        set_character(1, "First");
        assert_eq!((client().camera_distance, hud_layout().as_str()), (ClientOptions::default().camera_distance, ""), "not the window's last");
        // the shared shortcuts stay every character's
        set_account_shortcuts(b"one").unwrap();
        set_character(2, "Second");
        assert_eq!(account_shortcuts().as_deref(), Some(&b"one"[..]));
        set_account("live", "zark.2");
        assert!(character_key().is_none(), "another account's character is not this one's");
        testing::reset(false);
    }

    #[test]
    fn pc_cursor_survives_save_reload_and_profile_switches() {
        testing::reset(false);
        assert!(!client().to_text().contains("cursor"));
        let bad = ClientOptions::from_text("ui_mode=pc\nmouse_cursor=unknown\ncursor_size=4000\n");
        assert_eq!(bad.pc_cursor, Default::default());
        set_account("a", "player");
        set_ui_mode(true).unwrap();
        let mut next = client();
        next.pc_cursor.select(crate::pc_cursor::ARROW);
        next.pc_cursor.step_size(-1);
        set_client(next);
        assert!(save(&GameOptions::default()));
        CLIENT.with(|c| c.set(None));
        assert_eq!((client().pc_cursor.name(), client().pc_cursor.pixels()), ("Menu Arrow", 16));
        for key in ["qeynos-crest", "faydark-leaf", "neriak-fang", "menu-arrow"] {
            let saved = ClientOptions::from_text(&format!("mouse_cursor={key}\n"));
            assert!(!saved.pc_cursor.is_system());
            assert_eq!(ClientOptions::from_text(&saved.to_text()).pc_cursor, saved.pc_cursor);
        }
        for size in [16, 20, 24, 28, 32, 40, 48, 64] {
            let saved = ClientOptions::from_text(&format!("mouse_cursor=faydark-leaf\ncursor_size={size}\n"));
            assert_eq!(ClientOptions::from_text(&saved.to_text()).pc_cursor.pixels(), size);
        }
        set_ui_mode(false).unwrap();
        assert_eq!(client().pc_cursor, Default::default());
        set_ui_mode(true).unwrap();
        assert_eq!(client().pc_cursor, next.pc_cursor);
        testing::reset(false);
    }

    #[test]
    fn pc_spell_and_item_bar_counts_are_saved_in_the_pc_profile() {
        testing::reset(false);
        assert_eq!(pc_action_rows(), 4);
        assert!(!client().second_item_bar);
        set_account("a", "player");
        set_ui_mode(true).unwrap();
        set_client(ClientOptions { pc_action_rows: 2, second_item_bar: true, ..client() });
        set_ui_mode(false).unwrap();
        assert!(!client().second_item_bar);
        set_ui_mode(true).unwrap();
        assert_eq!(pc_action_rows(), 2);
        assert!(client().second_item_bar);
        assert_eq!(client().ability_bars, 4, "the legacy five-slot menu setting stays independent");
        for invalid in ["0", "5", "-1", ""] {
            assert_eq!(ClientOptions::from_text(&format!("pc_action_rows={invalid}")).pc_action_rows, 4);
        }
        testing::reset(false);
    }

    /// The options kept by the build with Textures' Crisp (gone the same day:
    /// the user, "world textures cant render proper without smooth. so only
    /// use for UI, Text") still load: the line is left out and written back
    /// no more. The control: the lines beside it are read.
    #[test]
    fn options_with_textures_crisp_still_load() {
        let c = ClientOptions::from_text("textures=crisp\nhud=sharp\nframe_rate=30\n");
        assert_eq!((c.frame_rate, c.hud), (Some(FrameRate::Thirty), render::ui::HudFilter::Sharp), "the lines beside it read");
        let text = c.to_text();
        assert!(!text.contains("textures"), "{text}");
        assert!(text.contains("hud=sharp\n"), "{text}");
    }

    /// The options kept by a build with voice chat (voice chat was only a
    /// test, and is gone) still load: its lines are left out and written
    /// back no more. The control: the lines beside them are read.
    #[test]
    fn options_with_the_voice_lines_still_load() {
        let c = ClientOptions::from_text("voice=ptt\nvoice_demo=on\nvoice_volume=15\nflora=off\nloading=instant\n");
        assert!(c.flora == 0 && !c.loading_longer, "the lines beside them read");
        let text = c.to_text();
        assert!(!text.contains("voice"), "{text}");
        assert!(text.contains("flora=off\n") && text.contains("loading=instant\n"), "{text}");
    }

    /// The game's own UI (`qol`, go-eqoa-server's `world.vanilla_ui`): with
    /// every bit off, each addition reads as off and the numbers Default; a
    /// change made meanwhile to another row is kept, the player's own choice of
    /// a row that is off kept as it was (in the settings and in client.opt);
    /// with none off (another server, or none said), all of it is back. The
    /// control: nothing off, `client()` is the settings as kept.
    #[test]
    fn the_server_turns_additions_off_and_the_choices_stay() {
        testing::reset(false);
        let chosen = ClientOptions { dps_meter: true, auto_target: true, auto_loot: true, attack_abilities: true, stat_window: true, health_numbers: true, number_colors: [3; crate::numcolor::ROWS], ability_bars: 4, stacked_bars: true, spell_bar_layout: crate::hudmenu::Layout::Columns, utility_layout: crate::hudmenu::UtilityLayout::Below, ..Default::default() };
        set_client(chosen);
        assert_eq!(client(), chosen, "nothing off: as kept");
        let all = qol::MAP | qol::QUEST_HELPER | qol::TARGET_LEVEL | qol::DPS_METER | qol::NUMBER_COLORS | qol::STAT_CAPS | qol::POWER_BARS | qol::BUFF_WINDOW | qol::PET_EFFECTS | qol::AUTO_CAST | qol::ITEM_LINKS | qol::SPELL_BARS;
        assert_eq!(all, 0xFFF, "go-eqoa-server's QoLAllOff");
        qol::set_off(all);
        let c = client();
        assert!(!(c.map || c.minimap || map() || minimap()), "the map, off by default");
        assert!(c.map_markers, "its markers the player's, with it");
        assert!(!(c.quest_helper || c.quest_markers || c.quest_tracker || c.head_marks || quest_helper() || quest_markers() || quest_tracker()), "the quest helper");
        assert!(!(c.target_level || c.dps_meter || c.power_bars || c.health_numbers || health_numbers() || c.buff_window || c.buff_timers || buff_timers() || c.stat_window || stat_window() || c.item_icons || item_icons() || c.spell_cooldowns || spell_cooldowns() || c.pet_effects || c.group_effects || c.npc_debuffs != DebuffIcons::Off || npc_debuffs() || c.auto_cast || c.auto_target || c.auto_heal_group || c.auto_target_swap || c.mouseover_cast != MouseoverCast::Off || c.auto_loot || auto_loot() || c.attack_abilities || attack_abilities()), "the rest");
        assert_eq!(c.number_colors, [0; crate::numcolor::ROWS], "every number the game's colour");
        assert!(!c.item_links && (c.ability_bars, c.stacked_bars, c.spell_bar_layout, c.utility_layout) == (ABILITY_BARS_GAME, false, crate::hudmenu::Layout::Stacked, crate::hudmenu::UtilityLayout::UpperLeft), "item links off by default, the game's two bars");
        let d = ClientOptions::default();
        assert!((c.raid_list, c.overlapping_names, c.loading_tips, c.flora) == (d.raid_list, d.overlapping_names, d.loading_tips, d.flora), "what is not an addition stays");
        // a change to another row while they are off (Extended's, or a key's)
        set_client(ClientOptions { flora: 30, dps_meter: false, ..client() });
        assert_eq!(client().flora, 30, "the change made");
        assert!(!client().dps_meter, "a row that is off stays off");
        // the map turned on here: on here, and kept apart
        set_client(ClientOptions { map: true, ..client() });
        set_minimap(true).unwrap();
        set_client(ClientOptions { item_links: true, ..client() });
        assert!(map() && minimap() && item_links(), "turned on on this server");
        save_client().unwrap();
        let kept = ClientOptions::from_text(&String::from_utf8(store::read(CLIENT_FILE).unwrap()).unwrap());
        let here = ClientOptions { flora: 30, map_here: true, minimap_here: true, item_links_here: true, ..chosen };
        assert_eq!(kept, here, "client.opt keeps the player's own choices, the map's here apart");
        set_client(ClientOptions { minimap: false, ..client() });
        assert!(map() && !minimap() && kept_client().minimap, "the minimap off here alone");
        set_minimap(true).unwrap();
        qol::set_off(0);
        assert_eq!(client(), here, "none off: all back as chosen");
        assert!(map() && minimap(), "the map everywhere else as it was");
        set_client(ClientOptions { map: false, ..client() });
        assert!(kept_client().map_here, "turned off elsewhere: still on here");
        set_client(ClientOptions { map: true, ..client() });
        qol::set_off(qol::DPS_METER);
        assert!(!client().dps_meter && client().auto_target && client().map, "one bit, one addition");
        qol::set_off(qol::MAP);
        assert!(map() && minimap(), "the map's on here: remembered");
        qol::set_off(qol::ITEM_LINKS);
        assert!(item_links(), "and the links");
        qol::set_off(0);
    }

    /// An [OG] account's (`qol::LOCKED`, go-eqoa-server's `QoLOGOff`, 0x7FFF):
    /// the map, the minimap and item links are off whatever the player chose,
    /// here or elsewhere, and turning them changes nothing, kept or here; every
    /// other addition off as `vanilla_ui`'s. The control: the same choices
    /// without LOCKED (`vanilla_ui`'s 0xFFF), the map turned on here is on.
    #[test]
    fn an_og_account_has_the_map_and_links_locked_off() {
        testing::reset(false);
        let chosen = ClientOptions { map_here: true, minimap_here: true, item_links_here: true, dps_meter: true, ..Default::default() };
        set_client(chosen);
        qol::set_off(0xFFF);
        assert!(map() && minimap() && item_links(), "the control: turned on here, on");
        let og = 0xFFF | qol::LOCKED | qol::NO_MOUSE | qol::NO_TOUCH;
        assert_eq!(og, 0x7FFF, "go-eqoa-server's QoLOGOff");
        qol::set_off(og);
        let c = client();
        assert!(!(c.map || c.minimap || c.item_links || map() || minimap() || item_links()), "locked off");
        assert!(!(c.dps_meter || c.quest_tracker || c.target_level), "and every addition");
        for item in [41, 42, 73] {
            assert!(qol::item_off(item, 999) && !qol::item_default_off(item), "row {item} off, not off by default");
        }
        set_client(ClientOptions { map: true, minimap: true, item_links: true, ..client() });
        set_minimap(true).unwrap();
        assert!(!(map() || minimap() || item_links()), "turning them changes nothing");
        let kept = kept_client();
        assert!(kept.map_here && kept.minimap_here && kept.item_links_here && kept.map && kept.item_links, "the player's own kept: {kept:?}");
        qol::set_off(0xFFF);
        assert!(map() && minimap() && item_links(), "a vanilla_ui server: the choices made here");
        qol::set_off(0);
        assert_eq!(client().dps_meter, true, "another server: as chosen");
    }

    /// The options kept by a build with the Stats Box, others' mana bars
    /// and the old Target of Target (all gone; Target of Target back on
    /// 2026-11-26, the owner's call, as an opt-in under its own line,
    /// `target_of_target_bar`, so an old `target_of_target=on` does not turn
    /// it on) still load: their lines are left out
    /// and written back no more; the map's and the quests' beside them (gone
    /// on 2026-10-27, back on 2026-11-09) are read again. The control: the
    /// lines beside them are read.
    #[test]
    fn options_with_the_lines_of_rows_gone_still_load() {
        let old = "target_of_target=on\nmana_bars=off\nminimap=off\nstats_box=on\nquest_markers=off\nquest_tracker=off\nmap_markers=off\nmap_towns=off\nflora=off\nloading=instant\n";
        let c = ClientOptions::from_text(old);
        let want = ClientOptions { minimap: false, quest_markers: false, quest_tracker: false, map_markers: false, map_towns: false, flora: 0, loading_longer: false, ..Default::default() };
        assert_eq!(c, want, "the lines beside them read");
        let text = c.to_text();
        for gone in ["target_of_target", "mana_bars", "stats_box"] {
            assert!(!text.contains(gone), "{gone}: {text}");
        }
        for kept in ["minimap=off\n", "quest_markers=off\n", "quest_tracker=off\n", "map_markers=off\n", "map_towns=off\n", "flora=off\n", "loading=instant\n"] {
            assert!(text.contains(kept), "{kept}: {text}");
        }
        assert!(c.map && c.quest_helper, "the Map and the Quest Helper on, their defaults");
    }

    /// The Map, the Quest Helper and the parts under them: on by default,
    /// each kept only when off and read back off; anything but on or off
    /// leaves it on. A part off leaves its master on and the other parts
    /// (the controls: one line moves one setting); a master off turns off
    /// what reads through it (`minimap`, `quest_markers`, `quest_tracker`)
    /// while the parts' own settings stay as they were.
    #[test]
    fn the_map_and_the_quest_helper_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.map && d.minimap && d.minimap_scroll && d.finder_button && d.map_markers && d.map_towns && d.quest_helper && d.quest_markers && d.quest_tracker, "on by default");
        for key in ["map", "minimap", "minimap_scroll", "finder_button", "map_markers", "map_towns", "map_new_quests", "map_camps", "map_travel", "map_tips", "map_list", "quest_helper", "quest_markers", "quest_tracker"] {
            let off = ClientOptions::from_text(&format!("{key}=off"));
            assert_ne!(off, d, "{key}=off read");
            assert_eq!(off.to_text(), format!("lod=on\nbrightness=5\ncamera_distance=11\n{key}=off\n"), "{key}: only when off");
            assert_eq!(ClientOptions::from_text(&off.to_text()), off, "{key}: read back off");
            assert_eq!(ClientOptions::from_text(&format!("{key}=on")), d, "{key}=on");
            for bad in ["0", "no", ""] {
                assert_eq!(ClientOptions::from_text(&format!("{key}={bad}")), d, "{key}={bad}: on, the default");
            }
        }
        testing::reset(false);
        assert!(minimap() && quest_markers() && quest_tracker() && map() && quest_helper());
        set_client(ClientOptions { map: false, quest_helper: false, ..Default::default() });
        assert!(!minimap() && !quest_markers() && !quest_tracker() && !map() && !quest_helper(), "the masters off: their parts off");
        assert!(client().minimap && client().quest_markers && client().quest_tracker, "the parts' own settings kept");
        set_client(ClientOptions { minimap: false, ..Default::default() });
        assert!(!minimap() && map() && quest_markers(), "the control: a part off alone");
        testing::reset(false);
    }

    /// Capture Controller is one setting for every window: another window's
    /// save reaches this one at its next look (`look_shared`), while its own
    /// change not saved yet stands until the file changes; the control: the
    /// other settings stay this window's as it read them.
    #[test]
    fn capture_controller_reaches_every_window() {
        testing::reset(false);
        assert!(!capture());
        look_shared();
        assert!(!capture(), "nothing kept: still off");
        // another window saves it on, and a brightness of its own
        testing::put(CLIENT_FILE, b"lod=on\nbrightness=9\ncamera_distance=11\ncapture_controller=on\n");
        look_shared();
        assert!(capture(), "taken at the next look");
        assert_eq!(client().brightness, 5, "the control: this window's own brightness stays");
        // this window turns it off, not saved: the file has not changed since
        let mut c = client();
        c.capture = false;
        set_client(c);
        look_shared();
        assert!(!capture(), "its own change stands");
        // saved here, then the other window's off: each reaches the other
        assert!(save(&GameOptions::default()));
        assert!(!String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap().contains("capture_controller"));
        testing::put(CLIENT_FILE, b"lod=on\nbrightness=9\ncamera_distance=11\ncapture_controller=on\n");
        look_shared();
        assert!(capture());
        testing::reset(false);
    }

    /// Sound in Background is one setting for every window, as Capture
    /// Controller is: another window's save of it reaches this one at its
    /// next look, and a later window's own file never carries it; the
    /// control: this window's own brightness stays as it read it.
    #[test]
    fn sound_in_background_reaches_every_window() {
        testing::reset(false);
        assert!(background_sound(), "on until turned off");
        look_shared();
        testing::put(CLIENT_FILE, b"lod=on\nbrightness=9\ncamera_distance=11\nbackground_sound=off\n");
        look_shared();
        assert!(!background_sound(), "taken at the next look");
        assert_eq!(client().brightness, 5, "the control: this window's own brightness stays");
        assert!(!ClientOptions { background_sound: false, ..Default::default() }.rows_text().contains("background_sound"), "a window's own file: the shared line left to client.opt");
        testing::reset(false);
    }

    /// Update Notices is one setting for every window, as Sound in Background
    /// is: another window's save reaches this one at its next look, Save
    /// Changes in a later window puts it in client.opt (never in its own
    /// file), and window 1 reads it back. The control: this window's own
    /// brightness stays as it read it.
    #[test]
    fn stat_maximums_are_kept_only_when_off() {
        assert!(ClientOptions::default().stat_maxes && !ClientOptions::default().to_text().contains("stat_maxes"), "shown by default");
        let t = ClientOptions { stat_maxes: false, ..Default::default() }.to_text();
        assert!(t.contains("stat_maxes=off\n") && !ClientOptions::from_text(&t).stat_maxes, "{t}");
    }

    #[test]
    fn blood_count_is_kept_only_when_off() {
        assert!(ClientOptions::default().blood_count && !ClientOptions::default().to_text().contains("blood_count"), "on by default");
        let t = ClientOptions { blood_count: false, ..Default::default() }.to_text();
        assert!(t.contains("blood_count=off\n") && !ClientOptions::from_text(&t).blood_count, "{t}");
    }

    #[test]
    fn point_popups_are_kept_only_when_off() {
        assert!(ClientOptions::default().point_popups && !ClientOptions::default().to_text().contains("point_popups"), "the game's, by default");
        let t = ClientOptions { point_popups: false, ..Default::default() }.to_text();
        assert!(t.contains("point_popups=off\n") && !ClientOptions::from_text(&t).point_popups, "{t}");
    }

    #[test]
    fn buff_window_and_loading_tips_are_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.buff_window && d.loading_tips, "on by default");
        assert!(!d.to_text().contains("buff_window") && !d.to_text().contains("loading_tips"));
        let off = ClientOptions { buff_window: false, loading_tips: false, ..Default::default() }.to_text();
        assert!(off.contains("buff_window=off\n") && off.contains("loading_tips=off\n"));
        let back = ClientOptions::from_text(&off);
        assert!(!back.buff_window && !back.loading_tips);
        assert!(ClientOptions::from_text("buff_window=maybe").buff_window, "the default");
    }

    /// Item Slot Icons (petitions 2926, 2928): Item by default and not
    /// written; Slot written and read back; an unknown value the default.
    #[test]
    fn item_slot_icons_are_kept_only_at_slot() {
        let d = ClientOptions::default();
        assert!(d.item_icons, "Item by default");
        assert!(!d.to_text().contains("item_icons"));
        let c = ClientOptions { item_icons: false, ..d };
        assert!(c.to_text().contains("item_icons=slot\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        assert!(ClientOptions::from_text("item_icons=item").item_icons);
        assert!(ClientOptions::from_text("item_icons=banner").item_icons, "the default");
        // Bar Counts (Heirloom petition 4928): on by default, kept only when off
        assert!(d.bar_counts && !d.to_text().contains("bar_counts"));
        let c = ClientOptions { bar_counts: false, ..d.clone() };
        assert!(c.to_text().contains("bar_counts=off\n"));
        assert!(!ClientOptions::from_text("bar_counts=off").bar_counts);
        assert!(ClientOptions::from_text("bar_counts=on").bar_counts);
    }

    /// Inventory Style, Bag Sort and Compare Gear (petition 3118): the
    /// game's list, Pack Order and Bags Only by default and not written;
    /// each other value written and read back; an unknown value the default.
    /// Compare Gear's place by the view; an [OG] account's (`qol::LOCKED`)
    /// the game's list with no comparison, whatever is kept.
    #[test]
    fn the_inventory_rows_round_trip() {
        let d = ClientOptions::default();
        assert!(!d.inventory_bags && d.bag_sort == crate::bags::Sort::Pack && d.compare_gear == CompareGear::Bags);
        let text = d.to_text();
        assert!(!text.contains("inventory_style") && !text.contains("bag_sort") && !text.contains("compare_gear"));
        for sort in crate::bags::Sort::ALL {
            for compare in [CompareGear::Bags, CompareGear::Always, CompareGear::Off] {
                let c = ClientOptions { inventory_bags: true, bag_sort: sort, compare_gear: compare, ..d };
                let back = ClientOptions::from_text(&c.to_text());
                assert_eq!((back.inventory_bags, back.bag_sort, back.compare_gear), (true, sort, compare));
            }
        }
        let odd = ClientOptions::from_text("inventory_style=heap\nbag_sort=size\ncompare_gear=maybe\nbank_sort=size\n");
        assert!(!odd.inventory_bags && odd.bag_sort == crate::bags::Sort::Pack && odd.compare_gear == CompareGear::Bags);
        // Bank Sort (petition 3843): Bank Order by default and not written,
        // each other written and read back, an unknown word the default
        assert!(d.bank_sort == crate::bank::Sort::Bank && !text.contains("bank_sort") && odd.bank_sort == crate::bank::Sort::Bank);
        for sort in crate::bank::Sort::ALL {
            assert_eq!(ClientOptions::from_text(&ClientOptions { bank_sort: sort, ..d }.to_text()).bank_sort, sort);
        }
        assert_eq!(CompareGear::Off.step(1), CompareGear::Bags);
        assert_eq!(CompareGear::Bags.step(-1), CompareGear::Off);
        testing::reset(false);
        set_client(ClientOptions { inventory_bags: true, ..ClientOptions::default() });
        assert!(inventory_bags());
        assert!(compare_gear(true) && !compare_gear(false), "Bags Only");
        qol::set_off(qol::LOCKED);
        assert!(!inventory_bags() && !compare_gear(true), "an [OG] account's");
        assert!(qol::item_off(crate::options::INVENTORY_STYLE, -1) && qol::item_off(crate::options::COMPARE_GEAR, -1));
        testing::reset(false);
    }

    /// Stat Window (petition 2925): off by default and not written; on
    /// written and read back; an unknown value the default.
    #[test]
    fn the_stat_window_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.stat_window, "off by default");
        assert!(!d.to_text().contains("stat_window"));
        let c = ClientOptions { stat_window: true, ..d };
        assert!(c.to_text().contains("stat_window=on\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        assert!(!ClientOptions::from_text("stat_window=off").stat_window);
        assert!(!ClientOptions::from_text("stat_window=maybe").stat_window, "the default");
    }

    /// Spell Cooldowns (petition 2946): on by default and not written, off
    /// written and read back. Hotkey Label Size % (petition 2945): 100 by
    /// default and not written, another kept, out of 40..=100 the default.
    /// Chat Text Size: the game's 21 by default and not written, another in
    /// 14..=32 kept, one outside the default; the same in both interfaces.
    #[test]
    fn chat_text_size_is_kept() {
        let d = ClientOptions::default();
        assert_eq!(d.chat_text_size, CHAT_TEXT_GAME);
        assert!(!d.to_text().contains("chat_text_size"));
        for n in [CHAT_TEXT_MIN, 22, CHAT_TEXT_MAX] {
            let c = ClientOptions { chat_text_size: n, ..d };
            assert!(c.to_text().contains(&format!("chat_text_size={n}\n")));
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
            assert_eq!(ClientOptions { pc_mode: false, ..c }.display_ui().chat_text_size, n, "the Controller's too");
            assert_eq!(ClientOptions { pc_mode: true, ..c }.display_ui().chat_text_size, n);
        }
        for bad in ["13", "33", "0", "big"] {
            assert_eq!(ClientOptions::from_text(&format!("chat_text_size={bad}\n")).chat_text_size, CHAT_TEXT_GAME, "{bad}");
        }
    }

    #[test]
    fn spell_cooldowns_and_hotkey_label_size_are_kept() {
        let d = ClientOptions::default();
        assert!(d.spell_cooldowns && !d.to_text().contains("spell_cooldowns"));
        let c = ClientOptions { spell_cooldowns: false, hotkey_label_scale: 60, ..d };
        assert!(c.to_text().contains("spell_cooldowns=off\n") && c.to_text().contains("hotkey_label_scale=60\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        assert_eq!(d.hotkey_label_scale, 100);
        assert!(!d.to_text().contains("hotkey_label_scale"));
        assert_eq!(ClientOptions::from_text("hotkey_label_scale=30").hotkey_label_scale, 100, "under the least: the default");
        assert_eq!(ClientOptions::from_text("hotkey_label_scale=120").hotkey_label_scale, 100);
    }

    /// Buff Timers (petition 2924): on by default and not written; off
    /// written and read back; an unknown value the default.
    #[test]
    fn buff_timers_are_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.buff_timers, "on by default");
        assert!(!d.to_text().contains("buff_timers"));
        let c = ClientOptions { buff_timers: false, ..d };
        assert!(c.to_text().contains("buff_timers=off\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        assert!(ClientOptions::from_text("buff_timers=on").buff_timers);
        assert!(ClientOptions::from_text("buff_timers=sometimes").buff_timers, "the default");
    }

    #[test]
    fn health_numbers_are_kept_only_when_on() {
        assert!(!ClientOptions::default().health_numbers, "off by default");
        assert!(!ClientOptions::default().to_text().contains("health_numbers"), "the default writes nothing");
        let t = ClientOptions { health_numbers: true, ..Default::default() }.to_text();
        assert!(t.contains("health_numbers=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t).health_numbers, "read back");
        assert!(!ClientOptions::from_text("health_numbers=off").health_numbers);
        assert!(!ClientOptions::from_text("health_numbers=maybe").health_numbers, "the default");
        assert!(!ClientOptions::from_text("power_bars=on").health_numbers, "the control: Power Bars' key is not this");
    }

    /// Mercenaries > Visibility's three: others' Hidden by default (the
    /// server's /hide mercs is on by default), the group's and the raid's
    /// Shown, and then nothing written; each written when not its default,
    /// read back; anything else the default.
    #[test]
    fn merc_visibility_is_kept_only_when_not_its_default() {
        let d = ClientOptions::default();
        assert_eq!((d.merc_others, d.merc_group, d.merc_raid), (false, true, true), "others' hidden by default, as the server has them");
        assert!(!d.to_text().contains("merc_others") && !d.to_text().contains("merc_group") && !d.to_text().contains("merc_raid"), "the default writes nothing");
        let t = ClientOptions { merc_others: true, merc_group: false, ..Default::default() }.to_text();
        assert!(t.contains("merc_others=shown\n") && t.contains("merc_group=hidden\n") && !t.contains("merc_raid"), "{t}");
        let back = ClientOptions::from_text(&t);
        assert_eq!((back.merc_others, back.merc_group, back.merc_raid), (true, false, true), "read back");
        assert!(!ClientOptions::from_text("merc_others=shown\nmerc_raid=hidden").merc_raid);
        assert!(!ClientOptions::from_text("merc_others=shown\nmerc_others=hidden").merc_others, "the last line wins");
        assert!(ClientOptions::from_text("merc_raid=maybe").merc_raid && !ClientOptions::from_text("merc_others=maybe").merc_others, "anything else: the default");
    }

    #[test]
    fn raid_mercs_are_kept_only_when_shown() {
        assert!(!ClientOptions::default().raid_mercs, "Hidden by default");
        assert!(!ClientOptions::default().to_text().contains("raid_mercs"), "the default writes nothing");
        let t = ClientOptions { raid_mercs: true, ..Default::default() }.to_text();
        assert!(t.contains("raid_mercs=shown\n"), "{t}");
        assert!(ClientOptions::from_text(&t).raid_mercs, "read back");
        assert!(!ClientOptions::from_text("raid_mercs=hidden").raid_mercs);
        assert!(!ClientOptions::from_text("raid_mercs=maybe").raid_mercs, "anything else: the default");
    }

    #[test]
    fn power_bars_are_kept_only_when_off() {
        assert!(ClientOptions::default().power_bars, "on by default");
        assert!(!ClientOptions::default().to_text().contains("power_bars"));
        assert!(ClientOptions { power_bars: false, ..Default::default() }.to_text().contains("power_bars=off\n"));
        assert!(!ClientOptions::from_text("power_bars=off").power_bars);
        assert!(ClientOptions::from_text("power_bars=on").power_bars);
        assert!(ClientOptions::from_text("power_bars=maybe").power_bars, "the default");
        assert!(ClientOptions::from_text("mana_bars=off").power_bars, "the control: the old Mana Bars' key is not this");
    }

    #[test]
    fn target_of_target_bar_requires_an_explicit_opt_in() {
        let default = ClientOptions::default();
        assert!(!default.target_of_target_bar);
        assert!(!default.to_text().contains("target_of_target_bar"));
        let enabled = ClientOptions { target_of_target_bar: true, ..default };
        let saved = enabled.to_text();
        assert!(saved.contains("target_of_target_bar=on\n"));
        assert_eq!(ClientOptions::from_text(&saved), enabled);
        assert!(!ClientOptions::from_text("target_of_target=on").target_of_target_bar);

        testing::reset(false);
        set_client(enabled);
        qol::set_off(qol::TARGET_LEVEL);
        assert!(!target_of_target_bar());
        set_client(ClientOptions { flora: 30, ..client() });
        qol::set_off(0);
        assert!(target_of_target_bar());
    }

    #[test]
    fn target_level_is_kept_only_when_off() {
        assert!(ClientOptions::default().target_level, "on by default");
        assert!(!ClientOptions::default().to_text().contains("target_level"));
        assert!(ClientOptions { target_level: false, ..Default::default() }.to_text().contains("target_level=off\n"));
        assert!(!ClientOptions::from_text("target_level=off").target_level);
        assert!(ClientOptions::from_text("target_level=maybe").target_level, "the default");
    }

    #[test]
    fn head_marks_are_kept_only_when_off() {
        assert!(ClientOptions::default().head_marks, "on by default");
        assert!(!ClientOptions::default().to_text().contains("head_marks"));
        assert!(ClientOptions { head_marks: false, ..Default::default() }.to_text().contains("head_marks=off\n"));
        let back = ClientOptions::from_text("head_marks=off\nquest_markers=on");
        assert!(!back.head_marks && back.quest_markers, "the map's Quest Markers its own");
        assert!(ClientOptions::from_text("head_marks=on").head_marks);
        assert!(ClientOptions::from_text("head_marks=maybe").head_marks, "the default");
        assert!(ClientOptions::from_text("quest_markers=off").head_marks, "the control: the map's row is not this");
    }

    #[test]
    /// Debuff Icons' place (petition 3020): the target box by default and
    /// unwritten; Name Plate and Off written and read back. The migration: a
    /// client.opt from before (on unwritten, or "on") reads as the target box,
    /// "off" stays off. The control: another row's key is not this.
    fn npc_debuffs_are_kept_only_when_not_the_target_window() {
        assert_eq!(ClientOptions::default().npc_debuffs, DebuffIcons::Target, "the target box by default");
        assert!(!ClientOptions::default().to_text().contains("npc_debuffs"));
        for (d, line) in [(DebuffIcons::Plate, "npc_debuffs=plate\n"), (DebuffIcons::Off, "npc_debuffs=off\n")] {
            let t = ClientOptions { npc_debuffs: d, ..Default::default() }.to_text();
            assert!(t.contains(line), "{t}");
            assert_eq!(ClientOptions::from_text(&t).npc_debuffs, d, "read back");
        }
        // what an older client wrote (petition 2997's on/off): on, unwritten or said, is now the target box
        assert_eq!(ClientOptions::from_text("").npc_debuffs, DebuffIcons::Target, "on before, unwritten");
        assert_eq!(ClientOptions::from_text("npc_debuffs=on").npc_debuffs, DebuffIcons::Target, "on before");
        assert_eq!(ClientOptions::from_text("npc_debuffs=off").npc_debuffs, DebuffIcons::Off, "off stays off");
        assert_eq!(ClientOptions::from_text("npc_debuffs=maybe").npc_debuffs, DebuffIcons::Target, "the default");
        assert_eq!(ClientOptions::from_text("group_effects=off").npc_debuffs, DebuffIcons::Target, "the control: Group Effects' key is not this");
        assert_eq!((DebuffIcons::Target.step(1), DebuffIcons::Plate.step(1), DebuffIcons::Off.step(1)), (DebuffIcons::Plate, DebuffIcons::Off, DebuffIcons::Target));
        assert_eq!(DebuffIcons::Target.step(-1), DebuffIcons::Off, "and back round");
    }

    #[test]
    fn group_effects_are_kept_only_when_off() {
        assert!(ClientOptions::default().group_effects, "on by default");
        assert!(!ClientOptions::default().to_text().contains("group_effects"));
        let t = ClientOptions { group_effects: false, ..Default::default() }.to_text();
        assert!(t.contains("group_effects=off\n"), "{t}");
        assert!(!ClientOptions::from_text(&t).group_effects, "read back");
        assert!(ClientOptions::from_text("group_effects=on").group_effects);
        assert!(ClientOptions::from_text("group_effects=maybe").group_effects, "the default");
        assert!(ClientOptions::from_text("pet_effects=off").group_effects, "the control: Pet Effects' key is not this");
    }

    #[test]
    fn pet_effects_are_kept_only_when_off() {
        assert!(ClientOptions::default().pet_effects, "on by default");
        assert!(!ClientOptions::default().to_text().contains("pet_effects"));
        assert!(ClientOptions { pet_effects: false, ..Default::default() }.to_text().contains("pet_effects=off\n"));
        assert!(!ClientOptions::from_text("pet_effects=off").pet_effects);
        assert!(ClientOptions::from_text("pet_effects=on").pet_effects);
        assert!(ClientOptions::from_text("pet_effects=maybe").pet_effects, "the default");
    }

    /// Mercenary Numbers: on by default and written only when off.
    #[test]
    fn mercenary_numbers_are_kept_only_when_off() {
        assert!(ClientOptions::default().merc_numbers, "on by default");
        assert!(!ClientOptions::default().to_text().contains("merc_numbers"));
        let text = ClientOptions { merc_numbers: false, ..Default::default() }.to_text();
        assert!(text.contains("merc_numbers=off\n"), "{text}");
        assert!(!ClientOptions::from_text(&text).merc_numbers, "read back");
        assert!(ClientOptions::from_text("merc_numbers=on").merc_numbers);
        assert!(ClientOptions::from_text("merc_numbers=maybe").merc_numbers, "the default");
    }

    /// Profanity Filter: on by default (the game's at every login) and
    /// written only when off.
    #[test]
    fn the_profanity_filter_is_kept_only_when_off() {
        assert_eq!(ClientOptions::default().profanity_filter, Profanity::High, "High by default");
        assert!(!ClientOptions::default().to_text().contains("profanity"));
        assert!(ClientOptions { profanity_filter: Profanity::Off, ..Default::default() }.to_text().contains("profanity_filter=off\n"));
        assert!(ClientOptions { profanity_filter: Profanity::Medium, ..Default::default() }.to_text().contains("profanity_filter=medium\n"));
        assert_eq!(ClientOptions::from_text("profanity_filter=off").profanity_filter, Profanity::Off);
        assert_eq!(ClientOptions::from_text("profanity_filter=medium").profanity_filter, Profanity::Medium);
        assert_eq!(ClientOptions::from_text("profanity_filter=high").profanity_filter, Profanity::High);
        assert_eq!(ClientOptions::from_text("profanity_filter=on").profanity_filter, Profanity::High, "the old On");
        assert_eq!(ClientOptions::from_text("profanity_filter=maybe").profanity_filter, Profanity::High, "the default");
        // the row's steps, round at both ends
        assert_eq!(Profanity::Off.step(1), Profanity::Medium);
        assert_eq!(Profanity::High.step(1), Profanity::Off);
        assert_eq!(Profanity::Off.step(-1), Profanity::High);
    }

    /// Auto Save Options (ticket 2002): off by default and written only when
    /// on.
    #[test]
    fn auto_save_options_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.auto_save, "off by default");
        assert!(!d.to_text().contains("auto_save"));
        let t = ClientOptions { auto_save: true, ..Default::default() }.to_text();
        assert!(t.contains("auto_save_options=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t).auto_save, "round trip");
        assert!(!ClientOptions::from_text("auto_save_options=off").auto_save);
        assert!(!ClientOptions::from_text("auto_save_options=maybe").auto_save, "the default");
    }

    /// Feet on Slopes (the owner's of 2026-11-26): on by default, a client.opt
    /// without the key reads on, and it is written only when off.
    #[test]
    fn hd_map_is_off_unless_turned_on() {
        let d = ClientOptions::default();
        assert!(!d.map_hd, "off by default");
        assert!(!d.to_text().contains("map_hd"));
        assert!(!ClientOptions::from_text("lod=on\n").map_hd, "an old client.opt");
        let t = ClientOptions { map_hd: true, ..Default::default() }.to_text();
        assert!(t.contains("map_hd=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t).map_hd, "round trip");
        assert!(!ClientOptions::from_text("map_hd=maybe").map_hd, "the default");
    }

    /// Slot Highlight (petition 7366): the gold and not written until a colour
    /// is picked, then kept by its name; one not understood reads as the gold.
    #[test]
    fn slot_highlight_is_kept_by_its_colours_name() {
        let d = ClientOptions::default();
        assert_eq!(d.slot_highlight, 0, "the gold");
        assert!(!d.to_text().contains("slot_highlight"));
        let cyan = crate::numcolor::from_key("cyan").unwrap();
        let t = ClientOptions { slot_highlight: cyan, ..Default::default() }.to_text();
        assert!(t.contains("slot_highlight=cyan\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t).slot_highlight, cyan, "round trip");
        assert_eq!(ClientOptions::from_text("slot_highlight=plaid").slot_highlight, 0);
    }

    /// Hold to Scroll (petition 4830): off by default, written only when on.
    #[test]
    fn hold_scroll_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.hold_scroll, "off by default");
        assert!(!d.to_text().contains("hold_scroll"));
        let t = ClientOptions { hold_scroll: true, ..Default::default() }.to_text();
        assert!(t.contains("hold_scroll=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t).hold_scroll, "round trip");
        assert!(!ClientOptions::from_text("hold_scroll=off").hold_scroll);
        assert!(!ClientOptions::from_text("lod=on\n").hold_scroll, "an old client.opt");
    }

    /// Footprints (the owner's of 2026-12-16): off by default, a client.opt
    /// without the key reads off, and it is written only when on.
    #[test]
    fn footprints_are_off_unless_turned_on() {
        let d = ClientOptions::default();
        assert!(!d.footprints, "off by default");
        assert!(!d.to_text().contains("footprints"));
        assert!(!ClientOptions::from_text("lod=on\n").footprints, "an old client.opt");
        let t = ClientOptions { footprints: true, ..Default::default() }.to_text();
        assert!(t.contains("footprints=on\n"), "{t}");
        assert!(ClientOptions::from_text(&t).footprints, "round trip");
        assert!(!ClientOptions::from_text("footprints=off").footprints);
        assert!(!ClientOptions::from_text("footprints=maybe").footprints, "the default");
    }

    #[test]
    fn feet_on_slopes_is_on_unless_turned_off() {
        let d = ClientOptions::default();
        assert!(d.feet_on_slopes, "on by default");
        assert!(!d.to_text().contains("feet_on_slopes"));
        assert!(ClientOptions::from_text("lod=on\nbrightness=5\n").feet_on_slopes, "an old client.opt");
        let t = ClientOptions { feet_on_slopes: false, ..Default::default() }.to_text();
        assert!(t.contains("feet_on_slopes=off\n"), "{t}");
        assert!(!ClientOptions::from_text(&t).feet_on_slopes, "round trip");
        assert!(ClientOptions::from_text("feet_on_slopes=on").feet_on_slopes);
        assert!(ClientOptions::from_text("feet_on_slopes=maybe").feet_on_slopes, "the default");
    }

    #[test]
    fn walk_through_players_is_opt_in_and_independent_of_pets() {
        let old = ClientOptions::from_text("pets_pass=off\n");
        assert!(!old.players_pass && !old.pets_pass);
        assert!(!old.to_text().contains("players_pass"));
        let on = ClientOptions { players_pass: true, ..old };
        assert_eq!(ClientOptions::from_text(&on.to_text()), on);
        assert_eq!(ClientOptions::from_text(&(on.to_text() + "players_pass=off\n")), old);
    }

    /// The rows of tickets 1951, 1953, 1977 and 1987: kept only when changed,
    /// read back as kept, a value out of range left at its default.
    #[test]
    fn the_tickets_rows_of_2026_11_13_are_kept_only_when_changed() {
        let d = ClientOptions::default();
        assert!(d.pets_pass && !d.shared_shortcuts && d.spell_bar_opacity == 100 && d.chat_tabs == crate::chat::ROUTES, "the defaults");
        let t = d.to_text();
        for k in ["pets_pass", "shared_shortcuts", "spell_bar_opacity", "chat_tab"] {
            assert!(!t.contains(k), "{k} not kept at its default: {t}");
        }
        let mut c = ClientOptions { pets_pass: false, shared_shortcuts: true, spell_bar_opacity: 40, ..d };
        c.chat_tabs[crate::chat::Kind::Loot.index()] = 3;
        c.chat_tabs[crate::chat::Kind::Tells.index()] = 1;
        c.chat_tabs[crate::chat::Kind::Raid.index()] = 2;
        c.chat_tab_names[2] = crate::chat::tab_name("Loot");
        let t = c.to_text();
        assert!(t.contains("chat_tab.loot=3\n") && t.contains("chat_tab_name.3=Loot\n") && t.contains("spell_bar_opacity=40\n"), "{t}");
        assert!(t.contains("chat_tab.raid=2\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        let old = ClientOptions::from_text("chat_tab.system=2\n");
        assert_eq!(old.chat_tabs[crate::chat::Kind::System.index()], 2);
        assert_eq!(old.chat_tabs[crate::chat::Kind::Raid.index()], 0, "Raid defaults to Main");
        // out of range: left at the default
        let bad = ClientOptions::from_text("spell_bar_opacity=45\nchat_tab.loot=5\nchat_tab.loot=closed\nchat_tab.nonsense=1\nchat_tab_name.5=x");
        assert_eq!(bad, d);
    }

    /// VR Headset off, Snap Turn at 30 and Fill Window on by default and not written; each
    /// other choice written and read back, a value that is none left at the
    /// default, and both the device's own: in no set, and kept as one is
    /// loaded. The control: A/D Keys is in the set.
    #[test]
    fn vr_rows_are_kept_and_the_devices_own() {
        let d = ClientOptions::default();
        assert_eq!((d.vr_headset, d.snap_turn, d.vr_fill), (false, 30, true));
        assert!(!d.to_text().contains("vr_") && !d.to_text().contains("snap"));
        for (vr_headset, snap_turn, text) in [(true, 30, "vr_headset=on\n"), (false, 0, "snap_turn=smooth\n"), (true, 45, "vr_headset=on\nsnap_turn=45\n")] {
            let c = ClientOptions { vr_headset, snap_turn, ad_turn: true, ..d };
            assert!(c.to_text().contains(text), "{}", c.to_text());
            assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
            let set = transfer::without_graphics(&ClientOptions { vr_hand: crate::vr::hands::Main::Left, vr_fill: false, ..c }.to_text());
            assert!(!set.contains("vr_") && !set.contains("snap") && set.contains("ad_keys"), "{set}");
        }
        for (vr_hand, text) in [(crate::vr::hands::Main::Left, "vr_hand=left\n"), (crate::vr::hands::Main::Off, "vr_hand=off\n")] {
            let c = ClientOptions { vr_hand, ..d };
            assert!(c.to_text().contains(text));
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        }
        assert!(!d.vr_lock && !d.vr_voice, "both off until asked for");
        for (c, text) in [(ClientOptions { vr_lock: true, ..d }, "vr_lock=on\n"), (ClientOptions { vr_voice: true, ..d }, "vr_voice=on\n")] {
            assert!(c.to_text().contains(text));
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
            assert!(!transfer::without_graphics(&c.to_text()).contains("vr_"));
        }
        let c = ClientOptions { vr_ring: false, ..d };
        assert!(d.vr_ring && c.to_text().contains("vr_ring=off\n") && !transfer::without_graphics(&c.to_text()).contains("vr_"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        let c = ClientOptions { vr_turn_game: true, ..d };
        assert!(!d.vr_turn_game && c.to_text().contains("vr_turn=game\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        assert!(!transfer::without_graphics(&c.to_text()).contains("vr_"));
        let c = ClientOptions { vr_fill: false, ..d };
        assert!(c.to_text().contains("vr_fill=off\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        for bad in ["vr_turn=", "vr_turn=left", "vr_fill=", "vr_fill=0", "vr_lock=yes", "vr_ring=no", "vr_voice=1", "vr_hand=", "vr_hand=both", "vr_headset=yes", "vr_headset=1", "snap_turn=0", "snap_turn=60", "snap_turn=300", "snap_turn="] {
            assert_eq!(ClientOptions::from_text(bad), d, "{bad}");
        }
    }

    /// LFG's tab: the fourth by default and not written, Main and closed kept
    /// and read back, only LFG closes; closed and opened at once.
    #[test]
    fn lfg_closed_is_kept() {
        use crate::chat::{Kind, LFG_CLOSED, LFG_TAB};
        let k = Kind::Lfg.index();
        assert_eq!(ClientOptions::from_text("").chat_tabs[k], LFG_TAB, "an older file has LFG open");
        for (to, line) in [(LFG_CLOSED, "chat_tab.lfg=closed\n"), (0, "chat_tab.lfg=0\n"), (2, "chat_tab.lfg=2\n")] {
            let mut c = ClientOptions::default();
            c.chat_tabs[k] = to;
            assert!(c.to_text().contains(line), "{line}");
            assert_eq!(ClientOptions::from_text(&c.to_text()), c);
        }
        testing::reset(false);
        set_lfg_open(false).unwrap();
        assert!(!lfg_open() && client().chat_tabs[k] == LFG_CLOSED);
        // kept through a switch of interface, each way, and opened in both
        for pc in [true, false, true] {
            set_ui_mode(pc).unwrap();
            assert!(!lfg_open(), "closed still, pc {pc}");
        }
        set_lfg_open(true).unwrap();
        set_ui_mode(false).unwrap();
        assert!(lfg_open(), "open in the other too");
        assert!(lfg_open() && client().chat_tabs[k] == LFG_TAB);
        testing::reset(false);
    }

    /// Weapon Swap Back (work board 1581): off by default, written only when
    /// A/D Keys (petition 2909): Strafe by default and not written; Turn
    /// written and read back; an unknown value the default.
    #[test]
    fn ad_keys_kept_only_when_turn() {
        let d = ClientOptions::default();
        assert!(!d.ad_turn, "Strafe by default");
        assert!(!d.to_text().contains("ad_keys"));
        let c = ClientOptions { ad_turn: true, ..d };
        assert!(c.to_text().contains("ad_keys=turn\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()), c, "round trip");
        assert!(!ClientOptions::from_text("ad_keys=strafe").ad_turn);
        assert!(!ClientOptions::from_text("ad_keys=sideways").ad_turn, "the default");
    }

    /// on, read back, an unknown value left at the default.
    #[test]
    fn weapon_swap_back_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.weapon_swap_back, "off by default");
        assert!(!d.to_text().contains("weapon_swap_back"));
        let c = ClientOptions { weapon_swap_back: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("weapon_swap_back=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("weapon_swap_back=off").weapon_swap_back);
        assert!(!ClientOptions::from_text("weapon_swap_back=maybe").weapon_swap_back, "the default");
    }

    /// Were Form Armor (petition 7319): off by default, written only when on,
    /// read back.
    #[test]
    fn were_form_armor_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.were_form_armor, "off by default");
        assert!(!d.to_text().contains("were_form_armor"));
        let c = ClientOptions { were_form_armor: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("were_form_armor=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("were_form_armor=off").were_form_armor);
    }

    /// Auto Weapon Swap: off by default, written only when on, read back, an
    /// unknown value left at the default.
    #[test]
    fn auto_weapon_swap_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.auto_weapon_swap, "off by default");
        assert!(!d.to_text().contains("auto_weapon_swap"));
        let c = ClientOptions { auto_weapon_swap: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("auto_weapon_swap=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("auto_weapon_swap=off").auto_weapon_swap);
        assert!(!ClientOptions::from_text("auto_weapon_swap=maybe").auto_weapon_swap, "the default");
    }

    /// Auto-Cast Group Heals (petition 3915): on by default, written only
    /// when off, read back, an unknown value left at the default.
    #[test]
    fn the_automation_limits_leave_the_rest_and_the_players_own() {
        use super::automation;
        let own = ClientOptions { auto_cast: true, auto_target: true, auto_target_swap: true, auto_loot: true, auto_heal_group: true, auto_take_turns: true, coach_talk: true, dps_meter: true, buff_window: true, ..Default::default() };
        automation::set_off(0x3F);
        let c = qol::masked(own);
        assert!(!(c.auto_heal_group || c.auto_take_turns));
        assert!(c.auto_cast && c.auto_target && c.auto_target_swap && c.auto_loot && c.coach_talk && c.dps_meter && c.buff_window, "the rest stays");
        assert!(qol::item_off(crate::options::AUTO_HEAL_GROUP, 999) && !qol::item_off(79, 999) && !qol::item_off(crate::options::AUTO_LOOT, 999) && !qol::item_off(78, 999) && !qol::item_off(crate::options::COACH_TALK, 999));
        let back = qol::unmasked(ClientOptions { coach_talk: false, ..c }, own);
        assert!(back.auto_target && back.auto_target_swap && back.auto_loot && back.auto_heal_group && back.auto_take_turns && !back.coach_talk, "the player's own kept");
        automation::set_off(0x3F & !automation::HEALS);
        assert!(qol::masked(own).auto_heal_group && !qol::masked(own).auto_take_turns, "exempt from one");
        automation::set_off(0);
        assert_eq!(qol::masked(own), own, "no limits");
    }

    #[test]
    fn auto_heal_group_is_kept_only_when_off() {
        let d = ClientOptions::default();
        assert!(d.auto_heal_group, "on by default");
        assert!(!d.to_text().contains("auto_heal_group"));
        let c = ClientOptions { auto_heal_group: false, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("auto_heal_group=off\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(ClientOptions::from_text("auto_heal_group=maybe").auto_heal_group, "the default");
    }

    /// Auto Target Swap (petition 3921): off by default, written only when
    /// on, read back, an unknown value left at the default.
    #[test]
    fn auto_target_swap_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.auto_target_swap, "off by default");
        assert!(!d.to_text().contains("auto_target_swap"));
        let c = ClientOptions { auto_target_swap: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("auto_target_swap=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("auto_target_swap=maybe").auto_target_swap, "the default");
    }

    /// Attack With Abilities (petition 3015): off by default, written only
    /// when on, read back, an unknown value left at the default.
    #[test]
    fn attack_abilities_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.attack_abilities, "off by default");
        assert!(!d.to_text().contains("attack_abilities"));
        let c = ClientOptions { attack_abilities: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("attack_abilities=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("attack_abilities=maybe").attack_abilities, "the default");
    }

    /// Auto Loot (petition 3008): off by default, written only when on, read
    /// back, an unknown value left at the default.
    #[test]
    fn auto_loot_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.auto_loot, "off by default");
        assert!(!d.to_text().contains("auto_loot"));
        let c = ClientOptions { auto_loot: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("auto_loot=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("auto_loot=off").auto_loot);
        assert!(!ClientOptions::from_text("auto_loot=maybe").auto_loot, "the default");
    }

    /// R2 Channel Switch: off by default, written only when on, read back, an
    /// unknown value left at the default.
    #[test]
    fn r2_channels_is_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.r2_channels, "off by default");
        assert!(!d.to_text().contains("r2_channels"));
        let c = ClientOptions { r2_channels: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("r2_channels=on\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert!(!ClientOptions::from_text("r2_channels=off").r2_channels);
        assert!(!ClientOptions::from_text("r2_channels=maybe").r2_channels, "the default");
    }

    /// Item Links: on by default and written only when off.
    #[test]
    fn chat_always_and_stacked_bars_are_kept_only_when_on() {
        let d = ClientOptions::default();
        assert!(!d.chat_always && !d.stacked_bars, "off by default");
        assert!(!d.to_text().contains("chat_always") && !d.to_text().contains("stacked_bars"));
        let t = ClientOptions { chat_always: true, stacked_bars: true, ..Default::default() }.to_text();
        assert!(t.contains("chat_always=on\n") && t.contains("stacked_bars=on\n"), "{t}");
        let back = ClientOptions::from_text(&t);
        assert!(back.chat_always && back.stacked_bars, "round trip");
        assert!(!ClientOptions::from_text("chat_always=off").chat_always);
        assert!(!ClientOptions::from_text("stacked_bars=maybe").stacked_bars, "the default");
    }

    /// Spell Bar Layout (2026-11-18): Stacked by default and then not
    /// written; 2 Columns kept and read back; a word it does not know leaves
    /// the default; its row off where the server keeps the game's two bars.
    #[test]
    fn spell_bar_layout_is_kept_only_when_columns() {
        use crate::hudmenu::Layout;
        let d = ClientOptions::default();
        assert_eq!(d.spell_bar_layout, Layout::Stacked, "stacked by default");
        assert!(!d.to_text().contains("spell_bar_layout"));
        let t = ClientOptions { spell_bar_layout: Layout::Columns, ..Default::default() }.to_text();
        assert!(t.contains("spell_bar_layout=columns\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t).spell_bar_layout, Layout::Columns, "round trip");
        assert_eq!(ClientOptions::from_text("spell_bar_layout=stacked").spell_bar_layout, Layout::Stacked);
        assert_eq!(ClientOptions::from_text("spell_bar_layout=sideways").spell_bar_layout, Layout::Stacked, "the default");
        assert_eq!(qol::of_item(crate::options::SPELL_BAR_LAYOUT), Some(qol::SPELL_BARS), "off where the game's two bars are");
    }

    /// Utility Bar Layout (2026-11-18): Upper Left by default and then not
    /// written; Below kept and read back; a word it does not know leaves the
    /// default; its row off with the stacked bars where the server keeps the
    /// game's bars.
    #[test]
    fn utility_layout_is_kept_only_when_below() {
        use crate::hudmenu::UtilityLayout;
        let d = ClientOptions::default();
        assert_eq!(d.utility_layout, UtilityLayout::UpperLeft, "upper left by default");
        assert!(!d.to_text().contains("utility_bars"));
        let t = ClientOptions { utility_layout: UtilityLayout::Below, ..Default::default() }.to_text();
        assert!(t.contains("utility_bars=below\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t).utility_layout, UtilityLayout::Below, "round trip");
        assert_eq!(ClientOptions::from_text("utility_bars=upper_left").utility_layout, UtilityLayout::UpperLeft);
        assert_eq!(ClientOptions::from_text("utility_bars=middle").utility_layout, UtilityLayout::UpperLeft, "the default");
        assert_eq!(qol::of_item(crate::options::UTILITY_LAYOUT), Some(qol::SPELL_BARS));
    }

    #[test]
    fn item_links_are_kept_only_when_off() {
        assert!(ClientOptions::default().item_links, "on by default");
        assert!(!ClientOptions::default().to_text().contains("item_links"));
        assert!(ClientOptions { item_links: false, ..Default::default() }.to_text().contains("item_links=off\n"));
        assert!(!ClientOptions::from_text("item_links=off").item_links);
        assert!(ClientOptions::from_text("item_links=on").item_links);
        assert!(ClientOptions::from_text("item_links=maybe").item_links, "the default");
    }

    /// Own Name Plate, Coach Talk on Arrival, Strafe Speed and Minimap Colors
    /// (petitions 3081, 3091, 5633, 3092): off, Retail and the roles' colours
    /// by default, nothing written as they came; each kept by its key and read
    /// back; a key or colour not understood leaves it as it came.
    #[test]
    fn the_petition_rows_are_kept_only_when_chosen() {
        let d = ClientOptions::default();
        assert!(!d.own_plate && !d.coach_talk && !d.strafe_match && !d.minimap_spells_mine);
        assert_eq!(d.minimap_colors, crate::minimapcolor::DEFAULTS);
        let t = d.to_text();
        assert!(!["own_name_plate", "coach_talk", "strafe_speed", "minimap_"].iter().any(|k| t.contains(k)), "{t}");
        let mut c = d.clone();
        (c.own_plate, c.coach_talk, c.strafe_match, c.minimap_spells_mine) = (true, true, true, true);
        c.minimap_colors[1] = crate::numcolor::from_key("red").unwrap();
        c.minimap_colors[6] = 0;
        let t = c.to_text();
        for line in ["own_name_plate=on\n", "coach_talk=on\n", "strafe_speed=forward\n", "minimap_spells=mine\n", "minimap_color.smiths=red\n", "minimap_color.quest_givers=default\n"] {
            assert!(t.contains(line), "{line:?} in {t}");
        }
        assert_eq!(t.matches("minimap_color.").count(), 2, "{t}");
        let back = ClientOptions::from_text(&t);
        assert!(back.own_plate && back.coach_talk && back.strafe_match && back.minimap_spells_mine);
        assert_eq!(back.minimap_colors, c.minimap_colors);
        let odd = ClientOptions::from_text("minimap_color.smiths=mauve\nminimap_color.elbows=red\nstrafe_speed=warp\nstick_dead_zone=33");
        assert_eq!(odd.minimap_colors, crate::minimapcolor::DEFAULTS);
        assert!(!odd.strafe_match && odd.stick_dead_zone == 0);
        let mut c = d.clone();
        assert!(!d.to_text().contains("stick_dead_zone"));
        c.stick_dead_zone = 45;
        assert!(c.to_text().contains("stick_dead_zone=45\n"));
        assert_eq!(ClientOptions::from_text(&c.to_text()).stick_dead_zone, 45);
    }

    /// Mercenary Names: Show by default and not written; Hide Others and
    /// Hide All kept by their keys and read back; a value not understood
    /// leaves Show.
    #[test]
    fn mercenary_names_are_kept_only_when_hidden() {
        assert_eq!(ClientOptions::default().merc_names, MercNames::Show);
        assert!(!ClientOptions::default().to_text().contains("merc_names"));
        for (m, line) in [(MercNames::Others, "merc_names=others\n"), (MercNames::All, "merc_names=hide\n")] {
            let t = ClientOptions { merc_names: m, ..Default::default() }.to_text();
            assert!(t.contains(line), "{t}");
            assert_eq!(ClientOptions::from_text(&t).merc_names, m, "read back");
        }
        assert_eq!(ClientOptions::from_text("merc_names=show").merc_names, MercNames::Show);
        assert_eq!(ClientOptions::from_text("merc_names=maybe").merc_names, MercNames::Show, "the default");
        assert_eq!(ClientOptions::from_text("merc_numbers=off").merc_names, MercNames::Show, "the control: Mercenary Numbers' key is not this");
        assert_eq!(MercNames::Show.step(-1), MercNames::All, "round: three values");
        assert_eq!(MercNames::All.step(1), MercNames::Show);
    }

    /// Number Colors: every row Default by default and written not at all; a
    /// chosen row is one line by its row's and its colour's keys, and reads
    /// back to itself, the others Default; a row or colour not understood is
    /// Default (the control: an unknown key changes nothing).
    #[test]
    fn number_colors_are_kept_only_when_chosen() {
        let d = ClientOptions::default();
        assert_eq!(d.number_colors, [0, 0, 0, 0, 0, 0, 8, 6, 0], "Default by default, the merc's Light Blue and Purple");
        assert!(!d.to_text().contains("number_color"), "nothing written as they came");
        let mut c = ClientOptions::default();
        c.number_colors[1] = crate::numcolor::from_key("red").unwrap();
        c.number_colors[5] = crate::numcolor::from_key("light_blue").unwrap();
        let text = c.to_text();
        assert!(text.contains("number_color.procs=red\n") && text.contains("number_color.pet_heals=light_blue\n"), "{text}");
        assert_eq!(text.matches("number_color.").count(), 2, "{text}");
        assert_eq!(ClientOptions::from_text(&text).number_colors, c.number_colors, "read back");
        assert_eq!(ClientOptions::from_text(&text), c, "and nothing else changed");
        let odd = ClientOptions::from_text("number_color.procs=mauve\nnumber_color.elbows=red\nnumber_color.heals=default");
        assert_eq!(odd.number_colors, crate::numcolor::DEFAULTS, "not understood: as they came");
        assert_eq!(ClientOptions::from_text("number_color.pet_damage=orange").number_colors, [0, 0, 0, 3, 0, 0, 8, 6, 0]);
        // Damage Taken (petition 3081): kept by its key
        assert_eq!(ClientOptions::from_text("number_color.taken=pink").number_colors[crate::numcolor::TAKEN], crate::numcolor::from_key("pink").unwrap());
        // a merc row chosen Default is kept as `default`, another colour as its key
        let mut m = ClientOptions::default();
        m.number_colors[6] = 0;
        m.number_colors[7] = crate::numcolor::from_key("green").unwrap();
        let text = m.to_text();
        assert!(text.contains("number_color.merc_damage=default\n") && text.contains("number_color.merc_heals=green\n"), "{text}");
        assert_eq!(ClientOptions::from_text(&text).number_colors, m.number_colors, "read back");
    }

    /// The numbers' sizes: 100 by default and written not at all; one changed
    /// is one line by its row's key and reads back to itself, nothing else
    /// changed; a row or size not understood is 100 (the control).
    #[test]
    fn number_sizes_are_kept_only_when_changed() {
        let d = ClientOptions::default();
        assert_eq!(d.number_sizes, [100; 4]);
        assert!(!d.to_text().contains("number_size"));
        let c = ClientOptions { number_sizes: [50, 100, 150, 200], ..d };
        let text = c.to_text();
        assert!(text.contains("number_size.dealt=50\nnumber_size.healing_done=150\nnumber_size.healing_taken=200\n"), "{text}");
        assert_eq!(text.matches("number_size.").count(), 3, "{text}");
        assert_eq!(ClientOptions::from_text(&text), c, "read back, and nothing else changed");
        let odd = ClientOptions::from_text("number_size.dealt=49\nnumber_size.taken=300\nnumber_size.elbows=150\nnumber_size.healing_done=105\nnumber_size.healing_taken=big");
        assert_eq!(odd, d);
    }

    /// Map Pointer: Facing by default and then written nothing; Camera
    /// kept and read back; anything else the default.
    #[test]
    fn the_map_pointer_is_kept_only_when_camera() {
        use crate::map::Pointer;
        let d = ClientOptions::default();
        assert_eq!(d.map_pointer, Pointer::Facing, "Facing by default");
        assert!(!d.to_text().contains("map_pointer"), "the default writes nothing");
        let c = ClientOptions { map_pointer: Pointer::Camera, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("map_pointer=camera\n"), "{t}");
        assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        assert_eq!(ClientOptions::from_text("map_pointer=facing"), d);
        assert_eq!(ClientOptions::from_text("map_pointer=sideways"), d, "anything else: the default");
    }

    /// The map's quest filter: every quest by default and then written
    /// nothing; each other filter kept by its key and read back; an unknown
    /// key every quest. Taking one shows the marks.
    #[test]
    fn the_quest_filter_is_kept_when_not_every_quest() {
        use crate::map::quests::Filter;
        let d = ClientOptions::default();
        assert_eq!(d.quest_filter, Filter::All);
        assert!(!d.to_text().contains("quest_filter"), "the default writes nothing");
        for f in [Filter::Spells, Filter::Armor, Filter::Places, Filter::Epic, Filter::Hunt, Filter::Weres] {
            let c = ClientOptions { quest_filter: f, ..Default::default() };
            let t = c.to_text();
            assert!(t.contains(&format!("quest_filter={}
", f.key())), "{t}");
            assert_eq!(ClientOptions::from_text(&t), c, "round trip");
        }
        assert_eq!(ClientOptions::from_text("quest_filter=sideways"), d, "anything else: every quest");
        testing::reset(false);
        set_quest_markers(false).unwrap();
        set_quest_filter(Filter::Epic).unwrap();
        assert!(quest_markers() && quest_filter() == Filter::Epic, "taken: shown with it");
        testing::reset(false);
    }

    #[test]
    fn the_dps_meter_preferences_round_trip() {
        use crate::dpsmeter::View;
        let d = ClientOptions::default();
        assert!(!d.dps_meter && !d.dps_hide_mercenary && d.dps_view == View::Fight);
        assert!(!d.to_text().contains("dps_meter"), "the defaults write nothing");
        let c = ClientOptions { dps_meter: true, dps_view: View::Overall, dps_hide_mercenary: true, dps_merc_rows: true, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("dps_meter=on\n") && t.contains("dps_meter_shows=overall\n"), "{t}");
        let back = ClientOptions::from_text(&t);
        assert!(back.dps_meter && back.dps_view == View::Overall && back.dps_hide_mercenary && back.dps_merc_rows, "round trip");
        assert!(!ClientOptions::from_text("dps_hide_mercenary=off").dps_hide_mercenary);
        assert!(!ClientOptions::from_text("dps_meter=off").dps_meter);
        assert_eq!(ClientOptions::from_text("dps_meter_shows=fight").dps_view, View::Fight);
        let odd = ClientOptions::from_text("dps_meter=maybe\ndps_meter_shows=sideways");
        assert!(!odd.dps_meter && odd.dps_view == View::Fight, "anything else: the defaults");
    }

    /// DPS Meter Columns and Sort (Heirloom petition 3030): the DPS alone by
    /// damage by default, writing nothing; each other kept and read back; an
    /// odd word the default; a sort the columns do not show read as damage.
    #[test]
    fn the_dps_meters_columns_and_sort_are_kept() {
        use crate::dpsmeter::{Columns, Metric};
        let d = ClientOptions::default();
        assert_eq!((d.dps_columns, d.dps_sort), (Columns::Dps, Metric::Damage), "the DPS alone by default");
        assert!(!d.to_text().contains("dps_meter_columns") && !d.to_text().contains("dps_meter_sort"));
        for (cols, sort) in [(Columns::Hps, Metric::Healing), (Columns::All, Metric::Power), (Columns::All, Metric::Damage), (Columns::Taken, Metric::Taken)] {
            let c = ClientOptions { dps_columns: cols, dps_sort: sort, ..Default::default() };
            let back = ClientOptions::from_text(&c.to_text());
            assert_eq!((back.dps_columns, back.dps_sort), (cols, sort), "{}", c.to_text());
            assert_eq!(back, c, "nothing else changed");
        }
        let odd = ClientOptions::from_text("dps_meter_columns=everything\ndps_meter_sort=luck");
        assert_eq!((odd.dps_columns, odd.dps_sort), (Columns::Dps, Metric::Damage), "anything else: the defaults");
        assert_eq!(Metric::Power.fit(Columns::Hps), Metric::Damage, "not shown: damage");
        assert_eq!(Metric::Healing.fit(Columns::Hps), Metric::Healing);
    }

    /// DPS Meter Lines (Heirloom petition 3397): All (0) by default, writing
    /// nothing; each of 5 to 25 kept and read back; any other number All.
    #[test]
    fn the_dps_meters_lines_are_kept() {
        let d = ClientOptions::default();
        assert_eq!(d.dps_lines, 0);
        assert!(!d.to_text().contains("dps_meter_lines"));
        for n in crate::dpsmeter::LINES {
            let c = ClientOptions { dps_lines: n, ..Default::default() };
            let back = ClientOptions::from_text(&c.to_text());
            assert_eq!(back.dps_lines, n, "{}", c.to_text());
            assert_eq!(back, c, "nothing else changed");
        }
        for odd in ["dps_meter_lines=7", "dps_meter_lines=all", "dps_meter_lines=-5"] {
            assert_eq!(ClientOptions::from_text(odd).dps_lines, 0, "{odd}: All");
        }
    }

    #[test]
    fn the_raid_list_is_kept_only_when_off() {
        assert!(ClientOptions::default().raid_list, "on by default");
        assert!(!ClientOptions::default().to_text().contains("raid_list"));
        assert!(ClientOptions { raid_list: false, ..Default::default() }.to_text().contains("raid_list=off\n"));
        assert!(!ClientOptions::from_text("raid_list=off").raid_list);
        assert!(ClientOptions::from_text("raid_list=on").raid_list);
        assert!(ClientOptions::from_text("raid_list=maybe").raid_list, "the default");
    }

    #[test]
    fn update_notices_reach_every_window() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        assert!(update_notices(), "on until turned off");
        look_shared();
        testing::put(CLIENT_FILE, b"lod=on\nbrightness=9\ncamera_distance=11\nupdate_notices=off\n");
        look_shared();
        assert!(!update_notices(), "taken at the next look");
        assert_eq!(client().brightness, 5, "the control: this window's own brightness stays");
        assert!(!ClientOptions { update_notices: false, ..Default::default() }.rows_text().contains("update_notices"), "a window's own file: the shared line left to client.opt");
        // a later window turns it on again and saves: client.opt has it
        testing::reset(false);
        testing::put(CLIENT_FILE, b"lod=on\nbrightness=5\ncamera_distance=11\nupdate_notices=off\n");
        set_place(Some(1));
        assert!(!update_notices(), "window 2 reads the shared line");
        set_client(ClientOptions { update_notices: true, brightness: 3, ..client() });
        assert!(save(&GameOptions::default()));
        assert!(!String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap().contains("update_notices"), "on again in client.opt");
        assert!(!String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap().contains("update_notices"), "never in a window's own file");
        set_place(Some(0));
        CLIENT.with(|c| c.set(None));
        assert!(update_notices(), "window 1 reads it back on");
        testing::reset(false);
    }

    /// Language is every window's and this device's: in client.opt only when
    /// not English, never in a later window's own file, in the settings a
    /// server or a code carries (`transfer`) only as that device's own; a code
    /// this client does not know is English.
    #[test]
    fn the_language_is_the_devices_and_every_windows() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        assert_eq!(language(), "en");
        assert!(!ClientOptions::default().to_text().contains("language"), "English writes nothing: the file as it was");
        let de = ClientOptions { language: "de", ..Default::default() };
        assert_eq!(ClientOptions::from_text(&de.to_text()), de);
        assert_eq!(ClientOptions::from_text("language=pt-br").language, "pt-BR");
        assert_eq!(ClientOptions::from_text("language=tlh").language, "en");
        let off = ClientOptions { language_auto: false, ..de };
        assert_eq!(ClientOptions::from_text(&off.to_text()), off);
        assert!(!de.to_text().contains("language_auto") && !off.rows_text().contains("language"), "on writes nothing");
        look_shared();
        testing::put(CLIENT_FILE, de.to_text().as_bytes());
        assert_eq!(language(), "en", "the control: before the next look");
        look_shared();
        assert_eq!((language(), language_auto()), ("de", true), "chosen in another window");
        testing::put(CLIENT_FILE, off.to_text().as_bytes());
        look_shared();
        assert_eq!((language(), language_auto()), ("de", false), "and Auto Download");
        assert!(!de.rows_text().contains("language"));
        set_place(Some(1));
        assert_eq!((language(), language_auto()), ("de", false), "window 2 reads the shared lines");
        set_client(ClientOptions { language: "fr", ..client() });
        assert!(save(&GameOptions::default()));
        assert!(String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap().contains("language=fr\nlanguage_auto=off\n"));
        assert!(!String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap().contains("language"));
        set_place(Some(0));
        testing::reset(false);
    }

    /// Ignore Guild is kept as Ignore Shouts is (below), beside it.
    #[test]
    fn ignore_guild_is_kept_at_once_for_its_window() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        set_place(Some(0));
        assert!(guild_chat(), "heard until ignored");
        set_guild_chat(false).unwrap();
        CLIENT.with(|c| c.set(None));
        assert!(!guild_chat() && shouts(), "read back at the next start, the shouts still heard");
        set_shouts(false).unwrap();
        assert_eq!(String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap(), "lod=on\nbrightness=5\ncamera_distance=11\nguild_chat=off\nshouts=off\n");
        // window 2 hears it: its own file
        set_place(Some(1));
        set_guild_chat(true).unwrap();
        assert!(!String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap().contains("guild_chat"));
        set_place(Some(0));
        CLIENT.with(|c| c.set(None));
        assert!(!guild_chat(), "the control: window 1's stays as it chose");
        set_guild_chat(true).unwrap();
        assert!(guild_chat() && !shouts());
        testing::reset(false);
    }

    /// Ignore Shouts is kept as soon as it is chosen (no Save Changes: the
    /// quick chat's choice is no page's row), each window its own: window 2's
    /// goes to client-2.opt and leaves window 1's file byte for byte, and
    /// Restore Shouts takes the line out again. The control: window 1 still
    /// hears them.
    #[test]
    fn ignore_shouts_is_kept_at_once_for_its_window() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        set_place(Some(0));
        assert!(shouts(), "heard until ignored");
        set_shouts(false).unwrap();
        assert_eq!(String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap(), "lod=on\nbrightness=5\ncamera_distance=11\nshouts=off\n", "kept at once");
        CLIENT.with(|c| c.set(None));
        assert!(!shouts(), "read back at the next start");
        set_shouts(true).unwrap();
        assert_eq!(String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap(), "lod=on\nbrightness=5\ncamera_distance=11\n", "Restore Shouts takes the line out");
        // window 2 ignores them: its own file, window 1's untouched
        let one = testing::kept(CLIENT_FILE).unwrap();
        set_place(Some(1));
        set_shouts(false).unwrap();
        assert_eq!(String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap(), "lod=on\nbrightness=5\ncamera_distance=11\nshouts=off\n");
        assert_eq!(testing::kept(CLIENT_FILE).unwrap(), one, "window 1's file byte for byte");
        set_place(Some(0));
        CLIENT.with(|c| c.set(None));
        assert!(shouts(), "the control: window 1 still hears them");
        testing::reset(false);
    }

    /// Controller Focus is each window's: Save Changes writes this window's
    /// (here the first: no place taken) and keeps another window's as the
    /// file has it, though this one read the file before that window saved
    /// (its own copy says Auto there: written as it is, it would be lost).
    /// Slow in Background (petition 1634) is each window's, as Controller
    /// Focus is: on by default (since 2026-12-08) and no line,
    /// `slow_unfocused.<window>=off` in client.opt beside the other windows'
    /// own (one saved meanwhile kept), never in a window's own file or the
    /// account's (the control: a window's rows are). A line that is not on
    /// or off reads as the default; the earlier builds' `=on` lines read on.
    #[test]
    fn each_window_keeps_its_own_slow_in_background() {
        testing::reset(false);
        assert!(slow_unfocused(), "on by default");
        assert!(!ClientOptions::default().to_text().contains("slow_unfocused"), "no line while on");
        set_slow_unfocused(false);
        store::write(CLIENT_FILE, b"lod=on\nbrightness=5\ncamera_distance=11\nslow_unfocused.3=off\n").unwrap();
        assert!(save(&GameOptions::default()));
        let kept = String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap();
        assert_eq!(kept, "lod=on\nbrightness=5\ncamera_distance=11\nslow_unfocused.1=off\nslow_unfocused.3=off\n");
        let both = ClientOptions::from_text(&kept);
        assert_eq!((both.slow_unfocused[0], both.slow_unfocused[1], both.slow_unfocused[2]), (false, true, false));
        assert!(!both.rows_text().contains("slow_unfocused"), "a window's own file and the account's: never");
        assert!(both.rows_text().contains("brightness=5"), "the control: its rows are");
        assert!(ClientOptions::from_text("slow_unfocused.1=yes\nslow_unfocused.0=off\nslow_unfocused.99=off").slow_unfocused.iter().all(|&on| on), "odd lines: on");
        let old = ClientOptions::from_text("slow_unfocused.2=on\n");
        assert!(old.slow_unfocused.iter().all(|&on| on), "an earlier build's line: on");
        assert!(!old.to_text().contains("slow_unfocused"), "and written as none");
        set_slow_unfocused(true);
        assert!(save(&GameOptions::default()));
        let kept = String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap();
        assert_eq!(kept, "lod=on\nbrightness=5\ncamera_distance=11\nslow_unfocused.3=off\n", "this window's line gone, the other's kept");
        testing::reset(false);
    }

    /// A window not in front draws at most the game's 30 a second with Slow
    /// in Background on, whatever its Frame Rate and VSync, and as it chose
    /// with it off; in front, as it chose (the control); the cap lifts at
    /// once when it comes to the front.
    #[test]
    fn a_window_in_the_back_draws_at_the_games_30() {
        testing::reset(false);
        set_client(ClientOptions { frame_rate: Some(FrameRate::Display), ..client() });
        assert_eq!(frame_gap(), 0.0, "the control: in front, VSync on, the present paces it");
        set_in_back(true);
        assert_eq!(frame_gap(), BACK_GAP_MS, "in the back: the game's 30");
        assert!(frame_due(), "the first frame in the back is due");
        assert!(!frame_due(), "the next not before a game frame later");
        assert!(frame_wait().is_some(), "the loop sleeps meanwhile");
        set_in_back(false);
        assert!(frame_due(), "in front again: every frame, at once");
        assert!(frame_wait().is_none());
        set_in_back(true);
        set_client(ClientOptions { vsync: false, ..client() });
        set_display_refresh(Some(144_000));
        assert_eq!(frame_gap(), BACK_GAP_MS, "VSync off at 144 Hz: 30 still");
        set_client(ClientOptions { frame_rate: Some(FrameRate::Sixty), vsync: true, ..client() });
        assert_eq!(frame_gap(), BACK_GAP_MS, "Frame Rate 60: 30");
        set_client(ClientOptions { frame_rate: Some(FrameRate::Thirty), ..client() });
        assert_eq!(frame_gap(), crate::frames::FRAME_MS, "Frame Rate 30: its own");
        set_slow_unfocused(false);
        set_client(ClientOptions { frame_rate: Some(FrameRate::Sixty), ..client() });
        assert_eq!(frame_gap(), 1000.0 / 60.0, "Slow in Background off: its Frame Rate");
        set_client(ClientOptions { frame_rate: Some(FrameRate::Display), ..client() });
        assert_eq!(frame_gap(), 0.0, "and the display's");
        set_display_refresh(None);
        testing::reset(false);
        assert_eq!(frame_gap(), 0.0, "a reset window is in front");
    }

    #[test]
    fn each_window_keeps_its_own_controller_focus() {
        testing::reset(false);
        assert_eq!(focus(), Focus::Auto);
        set_focus(Focus::Pad(2));
        assert_eq!(client().controller[..2], [Focus::Pad(2), Focus::Auto]);
        // another window saves its own meanwhile
        store::write(CLIENT_FILE, b"lod=on\nbrightness=5\ncamera_distance=11\ncontroller.2=window\n").unwrap();
        assert!(save(&GameOptions::default()));
        let kept = String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap();
        assert_eq!(kept, "lod=on\nbrightness=5\ncamera_distance=11\ncontroller.1=pad2\ncontroller.2=window\n");
        // and this window's own goes back to Auto: the line goes
        set_focus(Focus::Auto);
        assert!(save(&GameOptions::default()));
        let kept = String::from_utf8(testing::kept(CLIENT_FILE).unwrap()).unwrap();
        assert_eq!(kept, "lod=on\nbrightness=5\ncamera_distance=11\ncontroller.2=window\n");
        testing::reset(false);
    }

    /// Each window keeps its own options (F3 20261023-082517: sound in one
    /// window, none in the other): window 1 in game.opt and client.opt as
    /// ever, window 2 in game-2.opt and client-2.opt; a window 2 that has kept
    /// none yet starts from window 1's. The control: window 2's save leaves
    /// window 1's files byte for byte, and window 1 reads its own back.
    #[test]
    fn each_window_keeps_its_own_options() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        // window 1 saves its sound and a brightness
        set_place(Some(0));
        let one = changed();
        set_client(ClientOptions { brightness: 8, ..Default::default() });
        assert!(save(&one));
        let (game1, client1) = (testing::kept("game.opt").unwrap(), testing::kept("client.opt").unwrap());
        // window 2 has kept nothing: it starts from window 1's
        set_place(Some(1));
        assert_eq!(game_options(), one, "window 1's options to start from");
        assert_eq!(client().brightness, 8, "and its Extended rows");
        // window 2 turns its sound off and its brightness down, and saves
        let mut two = one;
        two.fx_volume = F::new(0.0);
        two.music_volume = F::new(0.0);
        set_client(ClientOptions { brightness: 2, ..client() });
        assert!(save(&two));
        assert_eq!(GameOptions::from_card(&testing::kept("game-2.opt").unwrap()), Some(two), "its own file");
        assert_eq!(String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap(), "lod=on\nbrightness=2\ncamera_distance=11\n");
        assert_eq!(testing::kept("game.opt").unwrap(), game1, "the control: window 1's game.opt untouched");
        assert_eq!(testing::kept("client.opt").unwrap(), client1, "and its client.opt");
        // each reads its own back, as each would at its next start
        set_place(Some(0));
        CLIENT.with(|c| c.set(None));
        assert_eq!((game_options(), client().brightness), (one, 8), "window 1: sound, its brightness");
        set_place(Some(1));
        CLIENT.with(|c| c.set(None));
        assert_eq!((game_options(), client().brightness), (two, 2), "window 2: no sound, its brightness");
        testing::reset(false);
    }

    /// A later window starting from window 1's options does not take its
    /// saved account (two windows cannot play one account at once), but does
    /// its home shard; its own Save Account and home shard go to its own file.
    /// The control: window 1 keeps its account and shard.
    #[test]
    fn a_later_window_saves_its_own_account() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        set_place(Some(0));
        assert!(save_login("alice", "secret1", true));
        set_home_shard("Marr's Fist").unwrap();
        set_place(Some(1));
        assert_eq!(saved_login(), (String::new(), String::new(), false), "not window 1's account");
        assert_eq!(home_shard().as_deref(), Some("Marr's Fist"), "window 1's shard to start from");
        assert!(save_login("bob", "secret2", true));
        set_home_shard("Hodstock").unwrap();
        assert_eq!(saved_login(), ("bob".to_string(), "secret2".to_string(), true));
        assert_eq!(home_shard().as_deref(), Some("Hodstock"));
        assert!(testing::kept("game-2.opt").is_some());
        set_place(Some(0));
        assert_eq!(saved_login(), ("alice".to_string(), "secret1".to_string(), true), "the control: window 1's own");
        assert_eq!(home_shard().as_deref(), Some("Marr's Fist"));
        testing::reset(false);
    }

    /// What the windows share stays in client.opt: a later window's save puts
    /// its Controller Focus and Capture Controller there, window 1's rows and
    /// the other windows' focus as the file has them, and its own file holds
    /// only its rows; window 1 sees the capture, and its save keeps window 2's
    /// focus. The control: window 1's rows in client.opt are unchanged.
    #[test]
    fn what_the_windows_share_stays_in_client_opt() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        set_place(Some(0));
        set_client(ClientOptions { brightness: 8, ..Default::default() });
        assert!(save(&GameOptions::default()));
        // window 3 saved its focus meanwhile
        let three = "lod=on\nbrightness=8\ncamera_distance=11\ncontroller.3=pad1\n";
        testing::put("client.opt", three.as_bytes());
        set_place(Some(1));
        set_focus(Focus::Pad(2));
        let mut c = client();
        c.capture = true;
        c.camera_distance = 50;
        set_client(c);
        assert!(save(&GameOptions::default()));
        assert_eq!(String::from_utf8(testing::kept("client.opt").unwrap()).unwrap(), "lod=on\nbrightness=8\ncamera_distance=11\ncontroller.2=pad2\ncontroller.3=pad1\ncapture_controller=on\n", "window 1's rows as they were, the shared lines");
        assert_eq!(String::from_utf8(testing::kept("client-2.opt").unwrap()).unwrap(), "lod=on\nbrightness=8\ncamera_distance=50\n", "its rows alone");
        // window 1: the capture reaches it, its own rows stay, and its save
        // keeps window 2's and window 3's focus
        set_place(Some(0));
        look_shared();
        assert!(capture());
        assert_eq!((client().camera_distance, focus()), (11, Focus::Auto));
        assert!(save(&GameOptions::default()));
        let kept = String::from_utf8(testing::kept("client.opt").unwrap()).unwrap();
        assert!(kept.contains("controller.2=pad2\ncontroller.3=pad1\ncapture_controller=on\n"), "{kept}");
        // window 2 again: its focus and capture out of client.opt, its rows its own
        set_place(Some(1));
        CLIENT.with(|c| c.set(None));
        assert_eq!((focus(), capture(), client().camera_distance), (Focus::Pad(2), true, 50));
        testing::reset(false);
    }

    /// A page learns its place a moment after it starts: settings read before
    /// it are window 1's, and read again once the place is known.
    #[test]
    fn a_place_learned_late_reads_its_own() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        testing::put("client.opt", b"lod=on\nbrightness=8\ncamera_distance=11\n");
        testing::put("client-2.opt", b"lod=off\nbrightness=3\ncamera_distance=11\n");
        set_place(Some(0));
        assert_eq!(client().brightness, 8, "before the place: window 1's");
        set_place(Some(1));
        assert_eq!((client().brightness, client().lod), (3, false), "its own once it is window 2");
        testing::reset(false);
    }

    /// keys.opt is the computer's: a save writes it only when this window's
    /// Controls page changed the keys, so a window saving its sound does not
    /// put back the keys it read at its start over another window's newer
    /// ones. The control: a change of this window's own is written.
    #[test]
    fn a_save_keeps_another_windows_keys() {
        testing::reset(false);
        assert!(binds().is_default(), "read at the start: nothing moved");
        // another window moves Use onto Q and saves
        let mut theirs = crate::binds::Binds::default();
        theirs.bind_key(crate::binds::row_named("use").unwrap(), "q");
        testing::put(KEYS_FILE, theirs.to_text().as_bytes());
        // this window saves its sound, its keys untouched
        assert!(save(&GameOptions::default()));
        assert_eq!(testing::kept(KEYS_FILE).as_deref(), Some(theirs.to_text().as_bytes()), "the other window's keys stay");
        // this window moves a key of its own: then its keys are written
        let mut mine = crate::binds::Binds::default();
        mine.bind_key(crate::binds::row_named("use").unwrap(), "x");
        set_binds(mine.clone());
        assert!(save(&GameOptions::default()));
        assert_eq!(testing::kept(KEYS_FILE).as_deref(), Some(mine.to_text().as_bytes()), "the control: its own change is kept");
        testing::reset(false);
    }

    /// The curve: none at 5; brighter above, darker below, black and white
    /// kept; 10 is the square root.
    #[test]
    fn brightness_curves() {
        assert_eq!(curve(BRIGHTNESS_AS_DRAWN), None);
        for s in (0..=10).filter(|&s| s != 5) {
            let t = curve(s).unwrap();
            assert_eq!((t[0], t[255]), (0, 255), "step {s}");
            assert!(t.windows(2).all(|w| w[0] <= w[1]), "step {s} rises");
            assert!(if s > 5 { t[64] > 64 } else { t[64] < 64 }, "step {s}");
        }
        assert_eq!(curve(10).unwrap()[64], 128, "sqrt(64/255) * 255 = 127.75");
        assert_eq!(curve(0).unwrap()[128], 64, "(128/255)^2 * 255 = 64.25");
        assert!(curve(6).unwrap()[64] < curve(7).unwrap()[64]);
    }

    /// Max Brightness scales the levels after Brightness's curve: none at
    /// 100 with Brightness as drawn; at 80 white is 204 and black stays
    /// black, with Brightness's curve under it. Both written only when not
    /// the default, read back, and a value outside their ends ignored;
    /// Saturation a point at a time from 0 to 200.
    #[test]
    fn max_brightness_and_saturation() {
        assert_eq!(levels(BRIGHTNESS_AS_DRAWN, 100), None);
        assert_eq!(levels(8, 100), curve(8));
        let t = levels(BRIGHTNESS_AS_DRAWN, 80).unwrap();
        assert_eq!((t[0], t[128], t[255]), (0, 102, 204));
        assert_eq!(levels(10, 50).unwrap()[64], 64, "half of the square root's 128");
        let d = ClientOptions::default();
        assert_eq!((d.max_brightness, d.saturation), (100, 100));
        assert!(!d.to_text().contains("max_brightness"), "the defaults not written");
        assert!(!d.to_text().contains("saturation"));
        let c = ClientOptions { max_brightness: 73, saturation: 137, ..Default::default() };
        let t = c.to_text();
        assert!(t.contains("max_brightness=73\n") && t.contains("saturation=137\n"), "{t}");
        let back = ClientOptions::from_text(&t);
        assert_eq!((back.max_brightness, back.saturation), (73, 137));
        for bad in ["max_brightness=49", "max_brightness=101", "max_brightness=", "saturation=201", "saturation=-1", "saturation=lots"] {
            let b = ClientOptions::from_text(bad);
            assert_eq!((b.max_brightness, b.saturation), (100, 100), "{bad}");
        }
        assert_eq!(ClientOptions::from_text("saturation=0").saturation, 0, "grey");
    }

    /// Under the 30 cap every frame drawn is one of the game's (`frames.rs`), so
    /// what the game counts in frames (the HUD's windows, a list's pulsing
    /// pointer) steps once a frame drawn, at even times (F3 20261026-030902: the
    /// who list's pointer pulsed unevenly at Frame Rate 30). Natively the loop
    /// wakes when the cap's frame is due (`frame_wait`, a millisecond or so late
    /// at most) whatever the display, and in a page on each animation frame of a
    /// 60 to 165 Hz display; the cap's gap was 33.0 ms against the game's
    /// 33.33, so the frames drawn crept 0.33 ms a frame ahead of the game's and
    /// about every hundredth (every 3.3 s) came over `frames::EARLY_MS` early:
    /// no step, a frame of the HUD shown twice (66 ms), at a different point of
    /// each pulse. The control: that gap again, which skips.
    #[test]
    fn under_the_30_cap_every_frame_drawn_is_the_games() {
        // (frames drawn, those of the game's, the longest gap between the game's)
        let run = |gap: f64, wake: &dyn Fn(f64, f64) -> f64| {
            let (mut due, mut frames, mut t, mut drawn, mut games, mut last, mut longest) =
                (0.0, crate::frames::Frames::default(), 1000.0, 0, 0, f64::NAN, 0.0f64);
            let mut seed = 0x9E37_79B9u32;
            while t < 61_000.0 {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                let jitter = (seed % 1000) as f64 / 1000.0;
                if let Some(next) = take(due, t, gap) {
                    due = next;
                    drawn += 1;
                    if frames.due(t) {
                        games += 1;
                        if !last.is_nan() {
                            longest = longest.max(t - last);
                        }
                        last = t;
                    }
                }
                t = wake(t, due).max(t + 0.5) + jitter;
            }
            (drawn, games, longest)
        };
        // natively: asleep until the cap's frame is due (less `EARLY`)
        let native = |_: f64, due: f64| due - EARLY;
        let thirty = FrameRate::Thirty.gap_ms();
        let (drawn, games, longest) = run(thirty, &native);
        assert!((1795..=1805).contains(&drawn), "natively: {drawn} frames drawn in a minute");
        assert_eq!(games, drawn, "natively: every frame drawn is the game's");
        assert!(longest < crate::frames::FRAME_MS + 1.5, "natively: the game's frames at most {longest} ms apart");
        // a page: an animation frame of the display each time
        for hz in [60.0, 75.0, 120.0, 144.0, 165.0] {
            let page = move |t: f64, _: f64| ((t / (1000.0 / hz)).floor() + 1.0) * (1000.0 / hz);
            let (drawn, games, longest) = run(thirty, &page);
            assert!(drawn > 1700, "{hz} Hz: {drawn} frames drawn in a minute");
            assert_eq!(games, drawn, "{hz} Hz: every frame drawn is the game's");
            assert!(longest < crate::frames::FRAME_MS + 1000.0 / hz + 1.5, "{hz} Hz: the game's frames at most {longest} ms apart");
        }
        // the control: the cap's old 33.0 ms
        let (drawn, games, longest) = run(33.0, &native);
        assert!(drawn - games >= 10, "33.0 ms: {} frames drawn of the game's skipped", drawn - games);
        assert!(longest > 2.0 * crate::frames::FRAME_MS - 1.0, "33.0 ms: a frame of the HUD shown twice ({longest} ms)");
    }

    /// The 30 cap as a page on WebGL2 has kept it: on a 60 Hz display every
    /// other frame, on 165 Hz 30 a second and never two within 29 ms; 60 on
    /// 60 Hz every frame, the first frame drawn 3 ms late or not (the due
    /// times line up on it); on 75 to 165 Hz 60 a second, never two within
    /// 11 ms. The control: the display's every frame, uncapped.
    #[test]
    fn the_cap_holds_at_every_display_rate() {
        let run = |hz: f64, gap: f64, late: f64, early: f64| {
            let (mut due, mut drawn, mut last, mut min_gap) = (0.0, 0, f64::MIN, f64::MAX);
            for k in 0..(hz as usize * 10) {
                // the first frame late, then each a little late every third
                let now = 1000.0 + k as f64 * 1000.0 / hz + if k == 0 { late } else if k % 3 == 1 { 0.5 } else { 0.0 };
                let next = if now + early < due { None } else { Some(if now - due > gap { now + gap } else { due + gap }) };
                if early == EARLY {
                    assert_eq!(next, take(due, now, gap), "the rule written out");
                }
                if let Some(next) = next {
                    due = next;
                    drawn += 1;
                    min_gap = min_gap.min(now - last);
                    last = now;
                }
            }
            (drawn as f64 / 10.0, min_gap)
        };
        let thirty = FrameRate::Thirty.gap_ms();
        let sixty = FrameRate::Sixty.gap_ms();
        assert_eq!(thirty, crate::frames::FRAME_MS, "30: the game's own frame");
        let (fps, _) = run(60.0, thirty, 0.0, EARLY);
        assert!((29.5..=31.0).contains(&fps), "30 on 60 Hz: {fps}");
        let (fps, min) = run(165.0, thirty, 0.0, EARLY);
        assert!((29.5..=31.0).contains(&fps) && min > 29.0, "30 on 165 Hz: {fps}, {min}");
        for late in [0.0, 3.0] {
            assert_eq!(run(60.0, sixty, late, EARLY).0, 60.0, "60 on 60 Hz, first frame {late} ms late: every frame");
        }
        for hz in [75.0, 120.0, 144.0, 165.0] {
            let (fps, min) = run(hz, sixty, 0.0, EARLY);
            assert!((59.0..=61.0).contains(&fps) && min > 11.0, "60 on {hz} Hz: {fps}, {min}");
        }
        assert_eq!(run(165.0, 0.0, 0.0, f64::INFINITY).0, 165.0, "the control");
    }

    /// A new install keeps its device's Graphics Preset at once; an install
    /// that kept options or logged in before (game.opt) is left as it is, its
    /// device's preset only recommended.
    #[test]
    fn a_new_install_takes_its_devices_preset() {
        use crate::presets::{Chip, Device, Preset};
        let builtin = Device { name: "AMD Radeon(TM) Graphics", chip: Chip::Builtin, page: false, mobile: false, gl: false };
        let strong = Device { name: "NVIDIA GeForce RTX 5070", chip: Chip::Card, ..builtin };
        testing::reset(false);
        assert_eq!(recommended(), Preset::Medium, "before the adapter is known");
        assert_eq!(note_device(&builtin), Some(Preset::Low));
        assert_eq!((recommended(), client().entity_slots, client().flora, client().dynamic_lighting), (Preset::Low, 24, 0, false));
        assert_eq!(Preset::of(&client()), Some(Preset::Low));
        assert!(!client().terrain_blending && !client().wet_surfaces && !client().material_detail && !client().procedural_grass);
        assert!(String::from_utf8(store::read(CLIENT_FILE).unwrap()).unwrap().contains("spell_effects=24"), "kept, as Save Changes keeps it");
        assert_eq!(note_device(&builtin), None, "the next start: client.opt is there");
        testing::reset(false);
        assert_eq!(note_device(&strong), Some(Preset::High));
        assert!(client().hdr_lighting && client().entity_slots == 96 && !client().ray_tracing, "High, never Ultra");
        assert!(client().terrain_blending && client().wet_surfaces && client().material_detail && !client().procedural_grass);
        testing::reset(false);
        let phone = Device { name: "Adreno (TM) 740", chip: Chip::Builtin, page: false, mobile: true, gl: false };
        assert_eq!(note_device(&phone), Some(Preset::Low));
        testing::reset(false);
        let page = Device { name: "", chip: Chip::Unknown, page: true, mobile: false, gl: false };
        assert_eq!(note_device(&page), Some(Preset::Medium));
        assert!(client().dynamic_lighting && client().sun_shadows && client().improved_sky);
        assert!(client().terrain_blending && client().wet_surfaces && !client().material_detail && !client().procedural_grass);
        // the control: a player who logged in before and never saved the
        // Extended rows keeps the defaults they played with
        testing::reset(false);
        testing::put(GAME_FILE, &[0u8; CARD_SIZE]);
        assert_eq!(note_device(&builtin), None);
        assert_eq!((recommended(), client()), (Preset::Low, ClientOptions::default()));
        testing::reset(false);
        testing::put(CLIENT_FILE, b"lod=on\n");
        assert_eq!(note_device(&builtin), None, "nor one who kept options");
        testing::reset(false);
        testing::put(&account_file("127.0.0.1+someone", "client"), b"lod=on\n");
        set_account_now(Some("127.0.0.1+someone".into()));
        assert_eq!(note_device(&builtin), None, "nor an account that kept options");
        testing::reset(false);
        set_account_now(Some("127.0.0.1+new".into()));
        assert_eq!(note_device(&builtin), Some(Preset::Low), "a login before the adapter, of an account that kept none: new");
        assert!(store::read(&account_file("127.0.0.1+new", "client")).is_some(), "kept for the account too");
        testing::reset(true);
        assert_eq!(note_device(&builtin), None, "a store that refuses keeps nothing");
        assert_eq!(client(), ClientOptions::default());
        testing::reset(false);
    }

    #[test]
    fn mobile_and_webgl_frame_rate_defaults() {
        for (mobile, webgl, expected) in [
            (true, false, FrameRate::Thirty),
            (true, true, FrameRate::Thirty),
            (false, false, FrameRate::Display),
            (false, true, FrameRate::Thirty),
        ] {
            assert_eq!(FrameRate::browser_default(mobile, webgl, false), expected);
            assert_eq!(FrameRate::browser_default(mobile, webgl, true), FrameRate::Display);
        }
    }

    /// The rate in effect: the platform's until the player chooses one.
    #[test]
    fn the_players_rate_over_the_platforms() {
        testing::reset(false);
        assert_eq!(frame_rate(), FrameRate::Display);
        set_platform_rate(FrameRate::Thirty);
        assert_eq!(frame_rate(), FrameRate::Thirty);
        set_client(ClientOptions::from_text("frame_rate=60"));
        assert_eq!(frame_rate(), FrameRate::Sixty);
        assert!(frame_due(), "the first frame is due");
        assert!(!frame_due(), "the next comes a gap later");
        assert!(frame_wait().is_some());
        set_client(ClientOptions::from_text("frame_rate=display"));
        assert!(frame_due() && frame_due() && frame_wait().is_none(), "no cap: every frame");
        testing::reset(false);
    }

    /// VSync off with Frame Rate the display's: the loop keeps to the
    /// display's refresh (144 Hz here, 60 when the monitor reports none),
    /// as no present paces it. The control: VSync on, no cap (the present
    /// waits for the display); and a chosen 30 keeps its own gap either way.
    #[test]
    fn vsync_off_keeps_to_the_displays_refresh() {
        testing::reset(false);
        set_client(ClientOptions { frame_rate: Some(FrameRate::Display), ..client() });
        assert_eq!(frame_gap(), 0.0, "the control: VSync on, the present paces it");
        set_client(ClientOptions { vsync: false, ..client() });
        set_display_refresh(Some(144_000));
        assert!((frame_gap() - 1000.0 / 144.0).abs() < 1e-9, "144 Hz: {}", frame_gap());
        assert!(frame_due(), "the first frame is due");
        assert!(!frame_due(), "the next a refresh later");
        assert!(frame_wait().is_some(), "the loop sleeps meanwhile");
        set_display_refresh(None);
        assert!((frame_gap() - 1000.0 / 60.0).abs() < 1e-9, "no refresh reported: 60");
        set_client(ClientOptions { frame_rate: Some(FrameRate::Thirty), ..client() });
        assert_eq!(frame_gap(), crate::frames::FRAME_MS, "a chosen cap is its own");
        set_client(ClientOptions { frame_rate: Some(FrameRate::Thirty), vsync: true, ..client() });
        assert_eq!(frame_gap(), crate::frames::FRAME_MS);
        set_display_refresh(None);
        testing::reset(false);
    }

    /// The server list's home shard: kept at game.opt's +0x98 as UTF-16,
    /// the options beside it untouched, and an options save keeps it.
    #[test]
    fn the_home_shard_lives_in_game_opt() {
        testing::reset(false);
        assert_eq!(home_shard(), None);
        set_home_shard("Marr's Fist").unwrap();
        assert_eq!(home_shard().as_deref(), Some("Marr's Fist"));
        let b = testing::kept(GAME_FILE).unwrap();
        assert_eq!(&b[0x98..0x9C], &[b'M', 0, b'a', 0]);
        assert!(GameOptions::from_card(&b).is_some(), "still the game's record");
        // Save Changes keeps it
        assert!(save(&GameOptions { battle: 3, ..game_options() }));
        assert_eq!(home_shard().as_deref(), Some("Marr's Fist"));
        assert_eq!(game_options().battle, 3);
        // STATION's Save Account beside it: each keeps the other
        assert!(save_login("player002", "pw", true));
        assert_eq!(home_shard().as_deref(), Some("Marr's Fist"));
        set_home_shard("Hodstock").unwrap();
        assert_eq!(saved_login(), ("player002".to_string(), "pw".to_string(), true));
        set_home_shard("Marr's Fist").unwrap();
        // a longer name is cut to 63 characters, the terminator kept
        set_home_shard(&"x".repeat(80)).unwrap();
        assert_eq!(home_shard().map(|s| s.len()), Some(63));
        // the control: a damaged game.opt has no home shard
        let mut bad = testing::kept(GAME_FILE).unwrap();
        bad[0x3FC] ^= 1;
        store::write(GAME_FILE, &bad).unwrap();
        assert_eq!(home_shard(), None);
        testing::reset(false);
    }

    /// STATION's Save Account: the login at +0x10 and +0x50 (63 characters
    /// and the terminator) and the flag at +0x90, the rest of the record as it
    /// was; read back as `Load` reads it; kept through the Options window's
    /// Save Changes; an untick writes them empty. The controls: nothing kept
    /// is empty and off, and a store that refuses keeps nothing.
    #[test]
    fn save_account_keeps_the_login_where_the_card_did() {
        testing::reset(false);
        assert_eq!(saved_login(), (String::new(), String::new(), false));
        let o = changed();
        assert!(save(&o));
        let long = "p".repeat(70);
        assert!(save_login("player0001", &long, true));
        let card = testing::kept(GAME_FILE).unwrap();
        assert_eq!(&card[0x10..0x1A], b"player0001");
        assert!(card[0x1A..0x50].iter().all(|&c| c == 0));
        assert_eq!(&card[0x50..0x8F], "p".repeat(63).as_bytes(), "63 and the terminator");
        assert_eq!(card[0x8F], 0);
        assert_eq!(card[0x90], 1, "m_x90");
        assert_eq!(GameOptions::from_card(&card), Some(o), "the settings as they were");
        assert_eq!(saved_login(), ("player0001".to_string(), "p".repeat(63), true));
        // Save Changes keeps the login
        let mut quiet = o;
        quiet.battle = 0;
        assert!(save(&quiet));
        assert_eq!(saved_login(), ("player0001".to_string(), "p".repeat(63), true));
        assert_eq!(game_options(), quiet);
        // unticked: empty
        assert!(save_login("", "", false));
        let card = testing::kept(GAME_FILE).unwrap();
        assert!(card[0x10..0x91].iter().all(|&c| c == 0));
        assert_eq!(saved_login(), (String::new(), String::new(), false));
        testing::reset(true);
        assert!(!save_login("player0001", "pw", true), "the control: a refusing store");
        testing::reset(false);
        assert_eq!(saved_login(), (String::new(), String::new(), false));
    }

    /// Network Setup's server: eqoaclassic.com until one is kept, kept
    /// trimmed, a blank one is none (not the default again), and a store that
    /// refuses keeps nothing.
    #[test]
    fn the_server_is_kept_trimmed_and_blank_is_none() {
        testing::reset(false);
        assert_eq!(server().as_deref(), Some(DEFAULT_SERVER), "none kept yet: the default");
        set_server("  eqoa.example.com \n").unwrap();
        assert_eq!(server().as_deref(), Some("eqoa.example.com"));
        set_server("").unwrap();
        assert_eq!(server(), None, "blank is none");
        testing::reset(true);
        assert!(set_server("192.0.2.1").is_err(), "the control: a refusing store");
        assert_eq!(server().as_deref(), Some(DEFAULT_SERVER), "nothing kept: the default");
        testing::reset(false);
    }

    /// The picked disc image: its path kept whole (spaces and all), read
    /// back the same after an editor's line end, none when empty, and
    /// nothing kept by a store that refuses.
    #[test]
    fn the_disc_image_is_kept_whole() {
        testing::reset(false);
        assert_eq!(disc(), None);
        set_disc(r"C:\Games\EQOA Frontiers (USA).iso").unwrap();
        assert_eq!(testing::kept(DISC_FILE).unwrap(), b"C:\\Games\\EQOA Frontiers (USA).iso\n");
        assert_eq!(disc().as_deref(), Some(r"C:\Games\EQOA Frontiers (USA).iso"));
        store::write(DISC_FILE, b" /home/player/my disc.iso \r\n").unwrap();
        assert_eq!(disc().as_deref(), Some(" /home/player/my disc.iso "), "only the line end goes");
        store::write(DISC_FILE, b"\n").unwrap();
        assert_eq!(disc(), None, "empty is none");
        testing::reset(true);
        assert!(set_disc("/x.iso").is_err(), "the control: a refusing store");
        assert_eq!(disc(), None);
        testing::reset(false);
    }

    /// Name Distance's steps: from the game's 22 on to 30, then by tens to
    /// 200, and back to 22 from 30; a number between the tens (one
    /// client.opt held) to the ten past it either way; none past either end.
    /// The control: tens counted from the game's 22 (32, 42 ..) miss 30.
    #[test]
    fn name_distance_steps() {
        let walk = |mut v: u8, d: i32| {
            let mut seen = vec![v];
            while let Some(n) = step_name_distance(v, d) {
                v = n;
                seen.push(v);
            }
            seen
        };
        let up = walk(NAME_DISTANCE_GAME, 1);
        assert_eq!(up.len(), 19, "22, then 30 to 200: {up:?}");
        assert_eq!((up[1], up[2], up[18]), (30, 40, 200));
        assert_eq!(walk(NAME_DISTANCE_MAX, -1), up.iter().rev().copied().collect::<Vec<_>>(), "and back down");
        assert_eq!((step_name_distance(25, 1), step_name_distance(25, -1)), (Some(30), Some(22)));
        assert_eq!((step_name_distance(195, 1), step_name_distance(195, -1)), (Some(200), Some(190)));
        assert_eq!((step_name_distance(22, -1), step_name_distance(200, 1)), (None, None), "its ends");
        let from_22 = |v: u8| v + NAME_DISTANCE_STEP;
        assert_ne!(from_22(NAME_DISTANCE_GAME), up[1], "the control must fail");
    }

    /// Petition 1621: a login makes the options the account's. Its first
    /// login takes the window's set kept most recently (here window 2's,
    /// written after window 1's), never the saved login; a save keeps them
    /// for the account, so another window (a character of the same account)
    /// plays with them, and another account keeps its own. What the windows
    /// share stays client.opt's. The control: before any login, window 1's.
    #[test]
    fn options_are_the_accounts() {
        use crate::multibox::testing::set_place;
        testing::reset(false);
        let mut one = GameOptions { battle: 1, ..changed() };
        let mut card = one.to_card();
        card[0x10..0x13].copy_from_slice(b"dab");
        testing::put(GAME_FILE, &card);
        testing::put(CLIENT_FILE, b"brightness=3\ncapture_controller=on\n");
        let two = GameOptions { battle: 2, ..changed() };
        testing::put("game-2.opt", &two.to_card());
        testing::put("client-2.opt", b"brightness=7\n");
        set_place(Some(0));
        assert_eq!((game_options().battle, client().brightness), (1, 3), "the control: no login, window 1's");
        assert!(!account_notice_due(), "no account, no notice");
        set_account("eqoaclassic.com", "Dab");
        assert_eq!(game_options().battle, 2, "window 2's, the newest set");
        assert_eq!(client().brightness, 7);
        assert!(client().capture, "what the windows share: client.opt's");
        let acct = account_file("eqoaclassic.com+dab", "game");
        assert!(testing::kept(&acct).unwrap()[0x10..0x91].iter().all(|&b| b == 0), "never the login");
        assert_eq!(saved_login().0, "dab", "the window's saved login stays");
        // a change saved: the account's
        one.battle = 5;
        let mut c = client();
        c.brightness = 9;
        set_client(c);
        assert!(save(&one));
        // another window, the same account (a second character)
        set_place(Some(3));
        set_account_now(None);
        set_account("eqoaclassic.com", "DAB");
        assert_eq!((game_options().battle, client().brightness), (5, 9), "the account's, in any window");
        // another account: its own, from the newest set (the save just made)
        set_account("eqoaclassic.com", "other");
        assert_eq!(client().brightness, 9);
        let mut c = client();
        c.brightness = 1;
        set_client(c);
        assert!(save(&GameOptions { battle: 6, ..one }));
        set_account("eqoaclassic.com", "dab");
        assert_eq!((game_options().battle, client().brightness), (5, 9), "the first account's untouched");
        // a new run of window 4: the title reads the account it last logged into
        set_account_now(None);
        bump_generation();
        assert_eq!((game_options().battle, client().brightness), (5, 9));
        testing::reset(false);
    }

    /// The notice: due once an account is known, until a Yes; the Yes is kept.
    #[test]
    fn the_account_notice_until_seen() {
        testing::reset(false);
        crate::multibox::testing::set_place(Some(0));
        assert!(!account_notice_due());
        set_account("s", "u");
        assert!(!account_notice_due(), "no character yet");
        set_character(7, "Someone");
        assert!(account_notice_due());
        account_notice_seen();
        assert!(!account_notice_due());
        account_state::NOTICED.with(|n| n.set(false));
        assert!(!account_notice_due(), "kept for later runs");
        testing::reset(false);
    }

    /// An account's name is a safe store name, case folded.
    #[test]
    fn account_names() {
        assert_eq!(account_name("EQOAclassic.com:9735", " Dab "), "eqoaclassic.com_9735+dab");
        assert_eq!(account_name("a/b", "..\\x"), "a_b+.._x");
    }

    /// Settings Transfer's graphics (`transfer::GRAPHICS_KEYS`) are the
    /// fields `with_graphics` takes: every graphics field changed writes a
    /// line of each key and no other line, so the device's graphics put over
    /// a set's settings are the device's lines. The control: a settings line
    /// (Chat Always Shown) is not one.
    #[test]
    fn the_graphics_keys_are_the_graphics_fields() {
        use transfer::{GRAPHICS_KEYS, without_graphics};
        let d = ClientOptions::default();
        let g = ClientOptions {
            lod: !d.lod, brightness: 2, max_brightness: 80, saturation: 120, frame_rate: Some(FrameRate::Thirty), show_fps: true, vsync: !d.vsync,
            texture_filtering: 4, edge_smoothing: true, fov: FOV_GAME + 10,
            fog: crate::fog::GAME + 2, world_distance: 200, mipmaps: false, flora: 50, environment: 50, ps2_fog: false, art: esf::Era::Y2002, item_art: Some(esf::Era::Frontiers), improved_water: true, character_reflections: true, improved_sky: true, weather: 50,
            foliage_density: 2, foliage_reacts: true, foliage_distance: 200,
            dynamic_lighting: true, personal_light: false, sun_shadows: true, light_shadows: true, shadow_distance: SHADOW_DISTANCE_MAX, ambient_occlusion: true, hdr_lighting: true, material_detail: true, glow: render::finish::GlowLook::Full,
            terrain_blending: true, procedural_grass: true, wet_surfaces: true, advanced_weather: 2, underwater_life: 2,
            spell_effects: SPELL_FX_DEFAULT - 8, ps2_particles: false,
            ray_tracing: true, traced_light: 2, dark_places: 1, traced_reflections: true,
            entity_slots: ENTITY_SLOTS_DEFAULT + 8, entity_view: ENTITY_VIEW_DEFAULT + 50, shadows: false, feet_on_slopes: !d.feet_on_slopes, footprints: true, were_form_armor: true,
            texture_packs: true, pack_memory: 512, pack_precache: !d.pack_precache, pack_compress: 2, dump_textures: true,
            ..d
        };
        let keys: Vec<String> = g.to_text().lines().filter_map(|l| l.split_once('=').map(|(k, _)| k.to_string())).collect();
        for k in GRAPHICS_KEYS {
            assert!(keys.iter().any(|w| w == k), "{k} written");
        }
        assert_eq!(without_graphics(&g.to_text()), without_graphics(&d.to_text()), "the graphics alone differ");
        assert_eq!(d.with_graphics(g), g, "every one of them taken");
        assert_eq!(g.with_graphics(d), d);
        let chat = ClientOptions { chat_always: true, ..d };
        assert!(without_graphics(&chat.to_text()).contains("chat_always=on"), "the control");
        assert_eq!(d.with_graphics(chat), d, "not a graphics field");
    }

    /// A set (`transfer`): this device's settings, never its login, home
    /// shard, graphics or a window's own lines; loaded on another device the
    /// settings are the set's, each kept where its own path keeps it, while
    /// that device's login, home shard, graphics and window lines stay; the
    /// named HUD layouts merged by name (the set's win, the others stay); a
    /// later client's entry left, one that does not read skipped. The
    /// control: a set that does not read changes nothing.
    #[test]
    fn a_set_carries_the_settings_and_not_the_devices_own() {
        use crate::multibox::testing::set_place;
        use transfer::{GRAPHICS_KEYS, Kind, build, entries, load};
        testing::reset(false);
        set_place(Some(0));
        // device A: a login and a home shard on the card, an account's files
        let a = GameOptions { battle: 4, ..changed() };
        let mut card = a.to_card();
        card[0x10..0x13].copy_from_slice(b"dab");
        card[0x50..0x54].copy_from_slice(b"pass");
        testing::put(GAME_FILE, &card);
        set_home_shard("Hodstock").unwrap();
        set_account("eqoaclassic.com", "dab");
        let mut c = client();
        (c.brightness, c.dynamic_lighting, c.shadow_distance) = (9, true, SHADOW_DISTANCE_MAX);
        (c.chat_always, c.auto_loot, c.profanity_filter) = (true, true, Profanity::Off);
        c.capture = true;
        c.output = Some(DeviceName::new("A's speakers"));
        set_client(c);
        let mut keys = crate::binds::Binds::default();
        keys.bind_key(crate::binds::row_named("autorun").unwrap(), "wheelup");
        set_binds(keys.clone());
        assert!(save(&a));
        let acct = |what: &str| account_file("eqoaclassic.com+dab", what);
        testing::put(&acct("hud"), b"chat l 1 t 1\n");
        testing::put(&acct("hud-pc"), b"chat r 2 b 3\n");
        testing::put(&acct("windows-pc"), b"3 0.5 0.25 300 200 100 1 3\nnot a frame\n");
        testing::put(&acct("windows-controller"), b"5 0.2 0.75 320 240 125 0 1\nnot a frame\n");
        testing::put(&acct("interface-pc"), b"ui_mode=pc\nhud_scale=90\n");
        testing::put("hud-profiles.opt", b"profile Raid\nchat l 5 t 5\nhudscale 90\nprofile Solo\nchat r 1 b 1\nprofile bad!name\nchat l 9 t 9\n");
        testing::put("waypoints.opt", b"3 10 20\n");
        bump_generation();
        crate::hudlayout::testing_reset();
        let e = entries(&a, Kind::Account);
        let names: Vec<&str> = e.iter().map(|(n, _)| *n).collect();
        assert_eq!(names, ["game", "client", "hud", "hud-pc", "windows-pc", "windows-controller", "interface-pc", "hud-profiles", "keys"], "each kept, in order; nothing else");
        assert!(e[0].1[0x10..0x91].iter().all(|&b| b == 0) && e[0].1[HOME_SHARD..HOME_SHARD + HOME_SHARD_LEN].iter().all(|&b| b == 0), "never the login or the home shard");
        let client_text = String::from_utf8(e[1].1.clone()).unwrap();
        assert!(client_text.lines().all(|l| !GRAPHICS_KEYS.iter().any(|k| l.starts_with(&format!("{k}=")))), "no graphics: {client_text}");
        assert!(client_text.contains("chat_always=on") && client_text.contains("auto_loot=on") && !client_text.contains("capture_controller"), "{client_text}");
        assert!(!client_text.contains("output="), "never the Output Device: {client_text}");
        assert_eq!(e[2].1, b"chat l 1 t 1\n", "the HUD as it is");
        let set = build(&a, Kind::Account);
        // device B: its own login, shard, graphics, window lines and layouts
        testing::reset(false);
        set_place(Some(0));
        let b_game = GameOptions { battle: 1, ..GameOptions::default() };
        let mut card = b_game.to_card();
        card[0x10..0x13].copy_from_slice(b"jib");
        testing::put(GAME_FILE, &card);
        set_home_shard("Castle").unwrap();
        set_account("eqoaclassic.com", "jib");
        let mut c = client();
        (c.brightness, c.fov) = (2, FOV_GAME + 20);
        c.controller[0] = Focus::Off;
        c.output = Some(DeviceName::new("B's TV"));
        (c.vr_ring, c.vr_turn_game) = (false, true);
        set_client(c);
        assert!(save(&b_game));
        testing::put("hud-profiles.opt", b"profile raid\nchat l 2 t 2\nprofile Mine\nchat l 3 t 3\n");
        bump_generation();
        let before: Vec<Option<Vec<u8>>> = ["game.opt", "client.opt", "hud.opt", "keys.opt", "hud-profiles.opt"].iter().map(|f| testing::kept(f)).collect();
        assert_eq!(load(b"not a set", false), Err(crate::acctsettings::UNREADABLE), "the control");
        let after: Vec<Option<Vec<u8>>> = ["game.opt", "client.opt", "hud.opt", "keys.opt", "hud-profiles.opt"].iter().map(|f| testing::kept(f)).collect();
        assert_eq!(before, after, "nothing changed");
        let l = load(&set, false).unwrap();
        assert_eq!((l.kept.len(), l.unread.len()), (9, 0), "{l:?}");
        // the set's settings
        assert_eq!(GameOptions { compact: 0, ..game_options() }, GameOptions { compact: 0, ..a }, "the game's options");
        let c = client();
        assert!(c.chat_always && c.auto_loot && c.profanity_filter == Profanity::Off, "the set's rows");
        assert_eq!(binds(), keys, "the set's keys");
        assert_eq!(testing::kept(KEYS_FILE), Some(keys.to_text().into_bytes()), "and kept");
        let jib = |what: &str| account_file("eqoaclassic.com+jib", what);
        for (what, text) in [("hud", "chat l 1 t 1\n"), ("hud-pc", "chat r 2 b 3\n"), ("windows-pc", "3 0.5 0.25 300 200 100 1 3\n"),
            ("windows-controller", "5 0.2 0.75 320 240 125 0 1\n")] {
            assert_eq!(testing::kept(&jib(what)).as_deref(), Some(text.as_bytes()), "the account's {what}");
            assert_eq!(testing::kept(&format!("{what}.opt")).as_deref(), Some(text.as_bytes()), "the window's {what}");
        }
        assert_eq!(crate::hudlayout::layout_text(), "chat l 1 t 1\n", "the HUD read again");
        assert!(String::from_utf8(testing::kept(&jib("interface-pc")).unwrap()).unwrap().contains("hud_scale=90"));
        assert_eq!(String::from_utf8(testing::kept("hud-profiles.opt").unwrap()).unwrap(), "profile Raid\nchat l 5 t 5\nhudscale 90\nprofile Mine\nchat l 3 t 3\nprofile Solo\nchat r 1 b 1\n", "merged by name");
        // the device's own
        assert_eq!((c.brightness, c.fov, c.dynamic_lighting, c.shadow_distance), (2, FOV_GAME + 20, false, SHADOW_DISTANCE_GAME), "this device's graphics");
        assert_eq!((c.capture, c.controller[0]), (false, Focus::Off), "this window's lines");
        assert_eq!(c.output, Some(DeviceName::new("B's TV")), "this computer's Output Device");
        assert_eq!((c.vr_ring, c.vr_turn_game), (false, true), "its headset's rows");
        assert_eq!(saved_login().0, "jib", "the login");
        assert_eq!(home_shard().as_deref(), Some("Castle"), "the home shard");
        assert_eq!(testing::kept("waypoints.opt"), None, "never the waypoints");
        // a later client's entry left, one that does not read skipped
        let odd = crate::acctsettings::pack(&[("later", b"x".to_vec()), ("game", vec![1; 10]), ("client", b"chat_always=off\n".to_vec())]);
        let l = load(&odd, false).unwrap();
        assert_eq!((l.kept, l.unread), (vec!["client".to_string()], vec!["game".to_string()]));
        assert!(!client().chat_always && game_options().battle == 4, "the client's taken, the game's as it was");
        assert_eq!(load(&crate::acctsettings::pack(&[("game", vec![1; 10])]), false), Err(crate::acctsettings::UNREADABLE), "nothing read: nothing kept");
        testing::reset(false);
    }

    /// The three codes (jibrish, 2026-12-08): Copy Settings Code's holds the
    /// options and no UI or key, and pasted leaves the UI as it was here,
    /// the interface's own settings (HUD scale, PC or controller) too; Copy
    /// UI Code's holds the UI alone and pasted changes the UI and nothing
    /// else; Copy Keybinds Code's holds the keys alone (the defaults' too)
    /// and pasted changes the keys alone. The control: Save to Account's set
    /// still holds all three.
    #[test]
    fn the_codes_hold_their_part_alone() {
        use crate::multibox::testing::set_place;
        use transfer::{Kind, build, entries, load};
        let names = |kind: Kind, o: &GameOptions| -> Vec<&'static str> { entries(o, kind).iter().map(|(n, _)| *n).collect() };
        testing::reset(false);
        set_place(Some(0));
        set_account("eqoaclassic.com", "dab");
        // device A: options, a UI and keys of its own
        let a = GameOptions { battle: 4, ..changed() };
        let mut c = client();
        (c.auto_loot, c.hud_scale, c.chat_width) = (true, 80, 60);
        set_client(c);
        assert!(save(&a));
        let mut keys = crate::binds::Binds::default();
        keys.bind_key(crate::binds::row_named("autorun").unwrap(), "wheelup");
        set_binds(keys.clone());
        let acct = |what: &str| account_file("eqoaclassic.com+dab", what);
        testing::put(&acct("hud"), b"chat l 1 t 1
");
        testing::put(&acct("windows-pc"), b"3 0.5 0.25 300 200 100 1 3
");
        bump_generation();
        crate::hudlayout::testing_reset();
        assert_eq!(names(Kind::Options, &a), ["game", "client"], "the options: no UI, no keys");
        assert_eq!(names(Kind::Ui, &a), ["interface", "hud", "windows-pc"], "the UI alone");
        assert_eq!(names(Kind::Keys, &a), ["keys"], "the keys alone");
        assert_eq!(names(Kind::Account, &a), ["game", "client", "hud", "windows-pc", "keys"], "the control: the account's holds all of it");
        let (options, ui, key_code) = (build(&a, Kind::Options), build(&a, Kind::Ui), build(&a, Kind::Keys));
        // device B: its own of each
        let b_device = || {
            testing::reset(false);
            set_place(Some(0));
            set_account("eqoaclassic.com", "jib");
            let b = GameOptions { battle: 1, ..GameOptions::default() };
            let mut c = client();
            (c.auto_loot, c.hud_scale, c.chat_width) = (false, 120, 90);
            set_client(c);
            assert!(save(&b));
            testing::put(&account_file("eqoaclassic.com+jib", "hud"), b"chat r 7 b 7
");
            bump_generation();
            crate::hudlayout::testing_reset();
        };
        let jib = |what: &str| testing::kept(&account_file("eqoaclassic.com+jib", what));
        // the options code
        b_device();
        let l = load(&options, true).unwrap();
        assert_eq!(l.kept, ["game", "client"]);
        let c = client();
        assert_eq!((game_options().battle, c.auto_loot), (4, true), "the options taken");
        assert_eq!((c.hud_scale, c.chat_width), (120, 90), "the interface's settings stay this device's");
        assert_eq!(jib("hud").as_deref(), Some(&b"chat r 7 b 7
"[..]), "the HUD stays");
        assert_eq!((jib("windows-pc"), binds()), (None, crate::binds::Binds::default()), "no windows, no keys");
        // the UI code
        b_device();
        let l = load(&ui, true).unwrap();
        assert_eq!(l.kept, ["interface", "hud", "windows-pc"]);
        let c = client();
        assert_eq!((c.hud_scale, c.chat_width), (80, 60), "the interface's settings taken");
        assert_eq!(jib("hud").as_deref(), Some(&b"chat l 1 t 1
"[..]), "the HUD taken");
        assert_eq!(jib("windows-pc").as_deref(), Some(&b"3 0.5 0.25 300 200 100 1 3
"[..]), "the windows taken");
        assert_eq!((game_options().battle, c.auto_loot, binds()), (1, false, crate::binds::Binds::default()), "the options and keys stay");
        // the keybinds code
        b_device();
        let l = load(&key_code, true).unwrap();
        assert_eq!(l.kept, ["keys"]);
        assert_eq!(binds(), keys, "the keys taken");
        let c = client();
        assert_eq!((game_options().battle, c.auto_loot, c.hud_scale), (1, false, 120), "nothing else");
        assert_eq!(jib("hud").as_deref(), Some(&b"chat r 7 b 7
"[..]));
        // the defaults' keys copied put the defaults back
        set_binds(crate::binds::Binds::default());
        let defaults = build(&GameOptions::default(), Kind::Keys);
        set_binds(keys.clone());
        load(&defaults, true).unwrap();
        assert_eq!(binds(), crate::binds::Binds::default(), "the defaults back");
        testing::reset(false);
    }

    /// First Person Body (ticket 4021): Off by default and not written
    /// so; On kept and read back.
    #[test]
    fn combat_text_is_classic_by_default_and_split_rows_are_kept() {
        assert_eq!(ClientOptions::default().combat_text, crate::damage::Layout::Classic);
        assert!(!ClientOptions::default().to_text().contains("combat_text"), "nothing kept at the default");
        let opts = ClientOptions { combat_text: crate::damage::Layout::Split, ..Default::default() };
        assert!(opts.to_text().contains("combat_text=split\n"));
        assert_eq!(ClientOptions::from_text(&opts.to_text()).combat_text, crate::damage::Layout::Split);
        assert_eq!(ClientOptions::from_text("combat_text=sideways\n").combat_text, crate::damage::Layout::Classic, "an odd value");
    }

    #[test]
    fn first_person_body_is_off_by_default_and_can_be_saved() {
        assert!(!ClientOptions::default().first_person_body);
        assert!(!ClientOptions::default().to_text().contains("first_person_body"), "nothing kept at the default");
        let opts = ClientOptions { first_person_body: true, ..Default::default() };
        assert!(opts.to_text().contains("first_person_body=on\n"));
        assert!(ClientOptions::from_text(&opts.to_text()).first_person_body);
        assert!(!ClientOptions::from_text("first_person_body=off\n").first_person_body);
    }
}
