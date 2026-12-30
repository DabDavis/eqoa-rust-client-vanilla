//! Line macros (jibrish, 2026-12-25: "this should be like FFXI. You can make a
//! macro, its a few lines, it will do the lines then end", "5 lines maximum",
//! "use the controller / Z macro menu"): a quick-chat choice (`quickchat`,
//! L2's and the keyboard's Z) whose text is up to five lines, done one after
//! another, once:
//!
//! ```text
//! /assist
//! /cast a1
//! /wait 2
//! /cast b3
//! ```
//!
//! The lines are the choice's own text with a line end between them, so the
//! server keeps a macro as it keeps any choice (127 characters in all), it
//! goes on a spell bar as any choice does (`macrogems`) and follows Same
//! Shortcuts on Every Character. This module is the rules and the clock
//! (`Runner`); `macroplay` does the lines, `quickchat` has the window.
//!
//! What keeps it from playing the game for someone (the same day: "we need
//! some kind of protection against people overly automating", "if they use a
//! turbo button is kinda busted"):
//! - a macro presses two things at most (`CASTS`: spells, items, weapon sets
//!   and the quick commands to a pet alike), a `/wait` between them ("limit it to two casts per macro", "you
//!   need a wait time of 1 at a minimum between true actions"); targeting,
//!   assisting and following need none;
//! - a press runs the lines once; nothing repeats, and a macro runs no other;
//! - one runs at a time, and a press while it runs is dropped, not queued;
//! - after it ends the presses must stop for `QUIET` (`QUIET_TARGET` for one
//!   that both targets and casts) before a macro starts again. Every press
//!   dropped starts that wait over, so a turbo button held down gets one run;
//! - a line that targets waits for the server's answer, and none ends the
//!   macro: the next `/cast` never goes at the target before;
//! - it says one thing at most, whatever the channel ("we dont want them to
//!   have a 'spam all chat channels' button");
//! - a button macro (`macros`, the Macros page's) starts none, repeating or
//!   not (`macros::Run::pressing`), and these press no button, so neither
//!   sets the other off and nothing in the client loops one;
//! - a run a script plays (`input::by_hand`) has neither macros nor `/cast`;
//! - chat only talks: the server takes a line with a `/` or `#` first, or a
//!   tell to `TELL_COMMANDS`, as a command, so a macro may not say one;
//! - only `ALLOWED` commands: nothing that turns auto-cast, auto targeting
//!   or a GM's tools on.
//!
//! These are this client's rules. The server sees ordinary casts and chat.

/// The most lines a macro has.
pub const LINES: usize = 5;
/// The most characters in all, the line ends counted (`Record`'s text).
pub const MOST: usize = 127;
/// The most the lines have of it: the ends between them and the icon's own
/// line (`/icon 13`) left out.
pub const ROOM: usize = MOST - (LINES - 1) - 9;
/// The words the server takes a tell to as a command (a console's way to
/// type one: "/t merc attack", "/t target Bob"), not as someone's name.
const TELL_COMMANDS: [&str; 46] = [
    "raid", "raidaoe", "raidinvite", "raidleave", "raidkick", "raidleader", "raidhelper", "raidassist", "raidloot", "raidgroup", "raidswap",
    "rsay", "grouploot", "groupnbg", "readycheck", "ready", "notready", "invite", "target", "tar", "help", "need", "greed", "pass", "assign",
    "abandon", "merc", "pet", "familiar", "dungeon", "addinstance", "removeinstance", "home", "bank", "stuck", "pvp", "ctf", "siege", "duel",
    "record", "relive", "marks", "surname", "grpsummon", "mastery", "cancel",
];

/// The most `/cast` lines (and pet commands) a macro has.
pub const CASTS: usize = 2;
/// The longest `/wait`, seconds.
pub const WAIT_MOST: f32 = 30.0;
/// Between two lines with no `/wait`, ms.
const GAP: i64 = 250;
/// How long a targeting line's answer (0x007B) is waited for, ms.
const ANSWER: i64 = 1500;
/// How long no macro may be pressed before one starts again, ms.
pub const QUIET: i64 = 1000;
/// The same after a macro that targets and casts.
pub const QUIET_TARGET: i64 = 3000;

/// The commands a macro may hold besides `/cast` and `/wait`.
const ALLOWED: [&str; 27] = [
    "/target", "/tar", "/assist", "/raidassist", "/follow", // who
    "/say", "/g", "/gu", "/s", "/l", "/t", "/tell", "/r", "/reply", "/rsay", // chat
    "/invite", "/raid", "/raidaoe", "/raidinvite", "/readycheck", "/ready", "/notready", // the group
    "/roll", "/random", "/time", "/inspect",
    "/cancel", // Cancel Cast: it ends a cast and begins none
];

/// What one line does.
#[derive(Clone, Debug, PartialEq)]
pub enum Line {
    Cast(Gem),
    /// ms
    Wait(i64),
    /// a line for the chat (a command's or said), which targets or not
    Chat { text: String, targets: bool },
    /// `|n`, a quick command (`quickchat::command`)
    Quick(u32, i32),
}

/// What `/cast` names.
#[derive(Clone, Debug, PartialEq)]
pub enum Gem {
    /// `a1`: the bar (from 0) as it is on the screen and the gem on it
    Bar(usize, usize),
    /// `u1`: a quick slot of the Utility Bars' items (from 0): 0 to 3 the
    /// first bar's, 4 to 7 the second's
    Item(usize),
    /// `w1`: a weapon set (from 0; 4 bare hands)
    Weapon(usize),
    /// `7`: spell gem 7 (kept from 0)
    Slot(usize),
    /// a memorized spell's name
    Name(String),
}

/// `/cast`'s words: `a1` to `d10`, `u1` to `u8`, `w1` to `w5`, a gem's
/// number, or a spell's name.
pub fn gem(arg: &str) -> Option<Gem> {
    let arg = arg.trim().trim_matches('"').trim();
    if arg.is_empty() {
        return None;
    }
    if let Ok(n) = arg.parse::<usize>() {
        return (1..=40).contains(&n).then(|| Gem::Slot(n - 1));
    }
    let first = arg.as_bytes()[0].to_ascii_lowercase();
    if matches!(first, b'a'..=b'd' | b'u' | b'w')
        && let Ok(n) = arg[1..].parse::<usize>()
    {
        let (most, gem): (usize, fn(u8, usize) -> Gem) = match first {
            b'u' => (2 * crate::itemquickbar::SLOTS, |_, n| Gem::Item(n)),
            b'w' => (crate::gear::ENTRIES, |_, n| Gem::Weapon(n)),
            _ => (10, |c, n| Gem::Bar((c - b'a') as usize, n)),
        };
        return (1..=most).contains(&n).then(|| gem(first, n - 1));
    }
    Some(Gem::Name(arg.to_string()))
}

/// The spell slot `gem` is where bars are `wide` gems and `slots` are shown;
/// none for one that is not on the screen (or is a name).
pub fn slot(gem: &Gem, wide: usize, slots: usize) -> Option<usize> {
    let s = match gem {
        Gem::Bar(bar, n) if *n < wide => bar * wide + n,
        Gem::Slot(n) => *n,
        _ => return None,
    };
    (s < slots).then_some(s)
}

/// Why a chat line that is a command is refused.
const HIDDEN: &str = "chat can't hold a command";

/// A line read; `Err` says what is wrong with it.
pub fn read(line: &str) -> Result<Line, String> {
    let line = line.trim();
    if line.starts_with('|') {
        let wide: Vec<u16> = line.encode_utf16().collect();
        return crate::quickchat::command(&wide).map(|(m, a)| Line::Quick(m, a)).ok_or_else(|| format!("{line} is no quick command"));
    }
    if line.starts_with('#') {
        return Err(HIDDEN.to_string());
    }
    if !line.starts_with('/') {
        return Ok(Line::Chat { text: line.to_string(), targets: false });
    }
    let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
    let (word, rest) = (word.to_ascii_lowercase(), rest.trim());
    // a second command typed after the first (chat may say what it likes)
    if rest.split_whitespace().any(|w| w.starts_with('/')) && matches!(word.as_str(), "/cast" | "/wait" | "/target" | "/tar" | "/assist" | "/raidassist" | "/follow") {
        return Err("one command per line".to_string());
    }
    // what is said, or told: never a command inside the chat
    let said = match word.as_str() {
        "/say" | "/g" | "/gu" | "/s" | "/l" | "/r" | "/reply" | "/rsay" => rest,
        "/t" | "/tell" => {
            let (name, body) = rest.split_once(' ').unwrap_or((rest, ""));
            if TELL_COMMANDS.contains(&name.to_ascii_lowercase().as_str()) {
                return Err(HIDDEN.to_string());
            }
            body
        }
        _ => "",
    };
    if rest.starts_with(['/', '#']) || said.trim_start().starts_with(['/', '#']) {
        return Err(HIDDEN.to_string());
    }
    match word.as_str() {
        "/cast" => gem(rest).map(Line::Cast).ok_or_else(|| "/cast needs a slot, such as a1, u1 or w1".to_string()),
        "/wait" => match rest.parse::<f32>() {
            Ok(s) if (1.0..=WAIT_MOST).contains(&s) => Ok(Line::Wait((s * 1000.0) as i64)),
            _ => Err(format!("/wait takes 1 to {WAIT_MOST} seconds")),
        },
        "/target" | "/tar" if rest.is_empty() => Err(format!("{word} needs a name")),
        w if ALLOWED.contains(&w) => {
            // "/raidassist Bob" names the main assist, and targets nothing
            let targets = matches!(w, "/target" | "/tar" | "/assist") || w == "/raidassist" && rest.is_empty();
            Ok(Line::Chat { text: line.to_string(), targets })
        }
        w => Err(format!("{w} can't be used in a macro")),
    }
}

/// The commands other players hear of: chat's, a roll's, and the calls to a
/// group or everyone near.
const HEARD: [&str; 15] = ["/say", "/g", "/gu", "/s", "/l", "/t", "/tell", "/r", "/reply", "/rsay", "/roll", "/random", "/raid", "/raidaoe", "/readycheck"];

impl Line {
    /// The line sends other players a message.
    fn says(&self) -> bool {
        let Line::Chat { text, .. } = self else { return false };
        let word = text.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
        !word.starts_with('/') || HEARD.contains(&word.as_str())
    }

    /// The line presses something: a gem, an item, a weapon set or a pet
    /// command (`quickchat::COMMANDS`' 0x05....).
    fn acts(&self) -> bool {
        matches!(self, Line::Cast(_)) || matches!(self, Line::Quick(m, _) if m >> 24 == 0x05)
    }

    /// The line waits for a 0x007B (Assist Target's and Assist Leader's,
    /// `|22` and `|21`, are too).
    fn targets(&self) -> bool {
        matches!(self, Line::Chat { targets: true, .. } | Line::Quick(0x0B0E_0006 | 0x0B09_0000, _))
    }
}

/// Whether a choice's text is a macro: more than one line, or a line only a
/// macro has. Any other choice is what it always was.
pub fn is_macro(text: &[u16]) -> bool {
    let s = String::from_utf16_lossy(text);
    let word = s.split_whitespace().next().unwrap_or("").to_ascii_lowercase();
    s.contains('\n') || word == "/cast" || word == "/wait"
}

/// The icon a text's first line names (`macroicon`), and what is after it.
fn icon_and_body(text: &[u16]) -> (usize, &[u16]) {
    let end = text.iter().position(|&c| c == b'\n' as u16);
    let Some(end) = end else { return (0, text) };
    let first = String::from_utf16_lossy(&text[..end]);
    match first.strip_prefix("/icon ").and_then(|n| n.trim().parse().ok()) {
        Some(n) => (if n < crate::macroicon::COUNT { n } else { 0 }, &text[end + 1..]),
        None => (0, text),
    }
}

/// A macro's icon, 0 for none picked.
pub fn icon(text: &[u16]) -> usize {
    icon_and_body(text).0
}

/// A choice's text without its icon's line.
pub fn body(text: &[u16]) -> &[u16] {
    icon_and_body(text).1
}

/// A choice's text as the window's five lines.
pub fn split(text: &[u16]) -> [Vec<u16>; LINES] {
    let mut it = body(text).split(|&c| c == b'\n' as u16);
    std::array::from_fn(|_| it.next().unwrap_or(&[]).to_vec())
}

/// The window's lines and icon as a choice's text, the empty lines left out;
/// nothing with no line.
pub fn text(lines: &[Vec<u16>; LINES], icon: usize) -> Vec<u16> {
    let mut out = join(lines);
    if icon != 0 && !out.is_empty() {
        out.splice(0..0, format!("/icon {icon}\n").encode_utf16());
    }
    out
}

fn join(lines: &[Vec<u16>; LINES]) -> Vec<u16> {
    let blank = |l: &&Vec<u16>| l.iter().any(|&c| c != b' ' as u16);
    lines.iter().filter(blank).cloned().collect::<Vec<_>>().join(&(b'\n' as u16))
}

/// The most characters line `n` may have beside the others.
pub fn room(lines: &[Vec<u16>; LINES], n: usize) -> usize {
    let others: usize = lines.iter().enumerate().filter(|(k, _)| *k != n).map(|(_, l)| l.len()).sum();
    ROOM.saturating_sub(others)
}

/// The lines read, or what is wrong with the first bad one. `/assist Bob` is
/// Bob targeted, then assisted.
pub fn read_all(text: &[u16]) -> Result<Vec<Line>, String> {
    let s = String::from_utf16_lossy(body(text));
    if s.lines().count() > LINES {
        return Err(format!("a macro has {LINES} lines at most"));
    }
    let mut out = Vec::new();
    // the casts so far, and whether a wait has come since the last
    let (mut casts, mut waited) = (0, true);
    let mut said = false;
    for (k, l) in s.lines().map(str::trim).enumerate().filter(|(_, l)| !l.is_empty()) {
        let bad = |e: String| format!("Line {}: {}", k + 1, lang::text(&e));
        let line = read(l).map_err(bad)?;
        if line.says() && std::mem::replace(&mut said, true) {
            return Err(bad("1 chat message at most in a macro".to_string()));
        }
        match line {
            Line::Wait(_) => waited = true,
            ref l if l.acts() => {
                casts += 1;
                if casts > CASTS {
                    return Err(bad(format!("{CASTS} casts at most in a macro")));
                }
                if !std::mem::replace(&mut waited, false) {
                    return Err(bad("needs /wait 1 before it".to_string()));
                }
            }
            _ => {}
        }
        match l.split_once(' ') {
            Some((word, name)) if word.eq_ignore_ascii_case("/assist") => {
                out.push(Line::Chat { text: format!("/target {}", name.trim()), targets: true });
                out.push(Line::Chat { text: word.to_string(), targets: true });
            }
            _ => out.push(line),
        }
    }
    Ok(out)
}

/// A press's answer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Press {
    Started,
    /// dropped; `true` the first time since a macro last started (said once)
    Dropped(bool),
}

/// What `Runner::step` asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Do(Line),
    /// ended early: no target came
    NoTarget,
}

/// The macro running, and the wait after one. Times are the session's ms.
#[derive(Debug, Default)]
pub struct Runner {
    left: std::collections::VecDeque<Line>,
    running: bool,
    /// when the next line is done
    at: i64,
    /// a targeting line's answer is waited for until `at`
    asked: bool,
    /// how long the presses must stop, and since when they have
    quiet: i64,
    since: Option<i64>,
    told: bool,
}

impl Runner {
    pub fn running(&self) -> bool {
        self.running
    }

    /// A press that may start nothing (a button macro's), counted
    /// as one dropped. Whether to say so.
    pub fn refuse(&mut self, now: i64) -> bool {
        self.since = Some(now);
        !std::mem::replace(&mut self.told, true)
    }

    pub fn press(&mut self, lines: Vec<Line>, now: i64) -> Press {
        if self.running || self.since.is_some_and(|t| now - t < self.quiet) {
            return Press::Dropped(self.refuse(now));
        }
        let casts = lines.iter().any(Line::acts);
        let targets = lines.iter().any(Line::targets);
        *self = Runner { left: lines.into(), running: true, at: now, quiet: if casts && targets { QUIET_TARGET } else { QUIET }, ..Default::default() };
        Press::Started
    }

    /// Ended now, the wait after it begun.
    pub fn stop(&mut self, now: i64) -> bool {
        let was = std::mem::take(&mut self.running);
        self.left.clear();
        self.asked = false;
        if was {
            self.since = Some(now);
        }
        was
    }

    /// 0x007B: a target given, or none.
    pub fn answered(&mut self, found: bool, now: i64) {
        if self.asked {
            self.at = if found { now + GAP } else { now };
            self.asked = !found;
        }
    }

    /// Each frame: the line that is due, if one is.
    pub fn step(&mut self, now: i64) -> Option<Step> {
        if !self.running || now < self.at {
            return None;
        }
        if self.asked {
            self.stop(now);
            return Some(Step::NoTarget);
        }
        let Some(line) = self.left.pop_front() else {
            self.stop(now);
            return None;
        };
        // the last line's answer is no line's to wait for
        self.asked = line.targets() && !self.left.is_empty();
        self.at = now + match &line {
            Line::Wait(ms) => *ms,
            _ if self.asked => ANSWER,
            _ if self.left.is_empty() || matches!(self.left[0], Line::Wait(_)) => 0,
            _ => GAP,
        };
        Some(Step::Do(line))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    fn lines(s: &str) -> Vec<Line> {
        read_all(&w(s)).unwrap()
    }

    /// What a run does and when, ms, a frame each 10 ms.
    fn run(r: &mut Runner, from: i64, to: i64) -> Vec<(i64, Step)> {
        (from..to).step_by(10).filter_map(|t| r.step(t).map(|s| (t, s))).collect()
    }

    /// Five lines, each wait held, then the end.
    #[test]
    fn five_lines_run_once_and_end() {
        let mut r = Runner::default();
        assert_eq!(r.press(lines("hi\n/cast 1\n/wait 2\n/cast 2\n/wait 3"), 0), Press::Started);
        let done = run(&mut r, 0, 20_000);
        let casts: Vec<_> = done.iter().filter_map(|(t, s)| if let Step::Do(Line::Cast(Gem::Slot(n))) = s { Some((*t, *n)) } else { None }).collect();
        // a line a frame: each wait starts the frame after its cast
        assert_eq!(casts, [(250, 0), (2260, 1)]);
        assert_eq!(done.len(), 5);
        assert!(!r.running());
    }

    /// Two casts at most, items and weapons counted, a wait somewhere between
    /// them; targeting, assisting and following need none; one command a line.
    #[test]
    fn two_casts_with_a_wait_between() {
        let err = |s: &str| read_all(&w(s)).unwrap_err();
        for ok in ["/target rat\n/assist\n/follow\n/cast a1", "/cast a1\n/wait 1\n/cast a2", "/cast w1\n/wait 1\n/assist\n/cast u2", "/wait 1\n/cast a1"] {
            assert!(read_all(&w(ok)).is_ok(), "{ok}");
        }
        assert_eq!(err("/cast a1\n/cast a2"), "Line 2: needs /wait 1 before it");
        assert_eq!(err("/wait 1\n/cast w1\n/assist\n/cast a2"), "Line 4: needs /wait 1 before it");
        assert_eq!(err("/cast 1\n/wait 2\n/cast 2\n/wait 3\n/cast 1"), "Line 5: 2 casts at most in a macro");
        assert_eq!(err("/cast u1\n/wait 2\n\n/cast w2\n/cast a1"), "Line 5: 2 casts at most in a macro", "an empty line counted");
        assert_eq!(err("/cast a1 /cast a2"), "Line 1: one command per line");
        assert_eq!(err("/target rat /cast a1"), "Line 1: one command per line");
        assert!(read("/g use /cast a1").is_ok(), "said");
    }

    /// One message a macro, every channel counted together; targeting,
    /// following and a pet's orders are none.
    #[test]
    fn one_message_a_macro() {
        let chat = ["hi", "/say hi", "/g hi", "/gu hi", "/s hi", "/t Bob hi", "/tell Bob hi", "/r hi", "/reply hi", "/rsay hi", "/roll", "/RANDOM", "/raid", "/raidaoe", "/readycheck"];
        for a in chat {
            assert!(read_all(&w(&format!("/assist\n/follow\n{a}\n/cast a1\n|24"))).is_err(), "a pet's order needs a wait");
            assert!(read_all(&w(&format!("/assist\n/follow\n{a}\n/cast a1"))).is_ok(), "{a}");
            for b in chat {
                assert_eq!(read_all(&w(&format!("{a}\n/wait 5\n{b}"))), Err("Line 3: 1 chat message at most in a macro".into()), "{a}, {b}");
            }
        }
    }

    /// Chat may not carry a command to the server, and a pet's quick
    /// commands are presses as a cast is.
    #[test]
    fn no_command_hides_in_chat() {
        for bad in ["#target rat", "/say #merc attack", "/say /merc attack", "/g  /target rat", "/r #x", "/rsay /raidassist", "/t merc attack", "/T Target rat", "/tell raidassist", "/t Bob #x", "/say  #target rat"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        for ok in ["/t Bob merc attack now", "/g we are #1", "/say I target and/or assist", "hello #1"] {
            assert!(read(ok).is_ok(), "{ok}");
        }
        let pets: Vec<usize> = (0..34).filter(|n| read(&format!("|{n}")).unwrap().acts()).collect();
        assert_eq!(pets, [24, 25, 26, 27, 28, 29, 30]);
        assert!(read_all(&w("|30\n/cast a1")).is_err() && read_all(&w("|30\n/wait 1\n|30\n/wait 1\n/cast a1")).is_err());
        assert!(read_all(&w("|30\n/wait 1\n/cast a1")).is_ok());
    }

    /// The audit (jibrish: "the macro's dont loop, only 2 button presses per
    /// macro, one command per line"): 200,000 macros of up to eight lines out
    /// of good, bad and tricky ones. Each that is taken ends by itself, does
    /// each of its lines once, presses two things at most, a second or more
    /// apart, and starts nothing after its end.
    #[test]
    fn any_macro_taken_keeps_the_rules() {
        const WORDS: [&str; 30] = [
            "/cast a1", "/cast u1", "/cast w1", "/cast Fire Bolt", "/cast 7", "/CAST b2", " /cast a1", "/cast a1 /cast a2", "/cast a1;/cast a2", "/cast a1|/cast a2",
            "|30", "|24", "|0", "|31", "/wait 1", "/wait 1.5", "/wait 0.5", "/wait 2", "/wait", "/assist", "/assist Bob", "/target rat", "/follow", "/macro",
            "/icon 3", "/g go", "/t merc attack", "#merc attack", "hi", "",
        ];
        let mut seed = 0x2545_F491_4F6C_DD1Du64;
        let mut roll = |n: usize| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed % n as u64) as usize
        };
        let (mut taken, mut twice) = (0, 0);
        for _ in 0..200_000 {
            let text = w(&(0..1 + roll(8)).map(|_| WORDS[roll(WORDS.len())]).collect::<Vec<_>>().join("\n"));
            let Ok(read) = read_all(&text) else { continue };
            taken += 1;
            // "/assist Bob" is a target and an assist
            assert!(body(&text).split(|&c| c == b'\n' as u16).count() <= LINES + 1 && read.len() <= 2 * LINES);
            let count = read.len();
            assert!(read.iter().filter(|l| l.says()).count() <= 1);
            let mut r = Runner::default();
            assert_eq!(r.press(read, 0), Press::Started);
            let (mut done, mut presses, mut t) = (0, Vec::new(), 0);
            while r.running() {
                if let Some(Step::Do(l)) = r.step(t) {
                    done += 1;
                    if l.acts() {
                        presses.push(t);
                    }
                    r.answered(true, t);
                }
                t += 33;
                assert!(t < 60_000, "it ends");
            }
            assert_eq!(done, count);
            assert!(presses.len() <= CASTS && presses.windows(2).all(|p| p[1] - p[0] >= 1000), "{:?} {presses:?}", String::from_utf16_lossy(&text));
            twice += (presses.len() == 2) as i32;
            assert!((t..t + 5_000).step_by(33).all(|t| r.step(t).is_none()), "nothing after the end");
        }
        assert!(taken > 5_000 && twice > 100, "{taken} {twice}: the good ones are tried");
    }

    #[test]
    fn gems() {
        assert_eq!(gem("u1"), Some(Gem::Item(0)));
        assert_eq!(gem("U8"), Some(Gem::Item(7)));
        assert_eq!(gem("w5"), Some(Gem::Weapon(4)));
        assert_eq!(gem("w"), Some(Gem::Name("w".into())));
        assert_eq!(gem("a1"), Some(Gem::Bar(0, 0)));
        assert_eq!(gem("D5"), Some(Gem::Bar(3, 4)));
        assert_eq!(gem("b10"), Some(Gem::Bar(1, 9)));
        assert_eq!(gem("12"), Some(Gem::Slot(11)));
        assert_eq!(gem("\"Minor Healing\""), Some(Gem::Name("Minor Healing".into())));
        for bad in ["", "a0", "a11", "0", "41", "u0", "u9", "w6"] {
            assert_eq!(gem(bad), None, "{bad}");
        }
        // a controller's bars of five, a computer's of ten
        assert_eq!(slot(&Gem::Bar(1, 0), 5, 20), Some(5));
        assert_eq!(slot(&Gem::Bar(1, 0), 10, 40), Some(10));
        assert_eq!(slot(&Gem::Bar(0, 5), 5, 20), None, "no sixth gem");
        assert_eq!(slot(&Gem::Bar(3, 0), 5, 10), None, "bar d not shown");
    }

    /// The commands asked for go; what automates, a GM's and the macro
    /// commands do not, and the line is named.
    #[test]
    fn only_the_allowed_commands() {
        for ok in ["/assist", "/assist Bob", "/target a rat", "/tar Bob", "/follow", "/g Pulling!", "/T Bob hi", "Hello %4", "|0", "/cancel"] {
            assert!(read(ok).is_ok(), "{ok}");
        }
        for bad in ["/autocast on", "/ac on", "/at on", "/autotarget", "/macrogem", "/macro stop", "/goto 1", "/create x", "/hud", "/target", "/wait", "/wait 0", "/wait 31", "/wait nan", "/cast", "|99", "/t cancel"] {
            assert!(read(bad).is_err(), "{bad}");
        }
        assert_eq!(read_all(&w("hi\n/autocast on")), Err("Line 2: /autocast can't be used in a macro".into()));
        assert!(read_all(&w("a\nb\nc\nd\ne\nf")).is_err());
    }

    /// `/assist Bob` targets Bob, then assists: each answer waited for.
    #[test]
    fn assisting_by_name() {
        let chat = |s: &str| Line::Chat { text: s.into(), targets: true };
        assert_eq!(lines("/assist Bob\n/cast 1"), [chat("/target Bob"), chat("/assist"), Line::Cast(Gem::Slot(0))]);
        assert_eq!(lines("/assist"), [chat("/assist")]);
    }

    /// A turbo button (20 presses a second) held for a minute runs a macro
    /// once; let go for the wait, it runs again. The control: presses the
    /// wait apart each run.
    #[test]
    fn a_turbo_button_gets_one_run() {
        for (text, quiet) in [("/cast 1", QUIET), ("/target rat\n/cast 1", QUIET_TARGET)] {
            let mut r = Runner::default();
            let (mut starts, mut told) = (0, 0);
            for t in (0..60_000).step_by(10) {
                if t % 50 == 0 {
                    match r.press(lines(text), t) {
                        Press::Started => starts += 1,
                        Press::Dropped(first) => told += first as i32,
                    }
                }
                if let Some(Step::Do(l)) = r.step(t) && l.targets() {
                    r.answered(true, t + 10);
                }
            }
            assert_eq!((starts, told), (1, 1), "{text}");
            let last = 59_950;
            assert_eq!(r.press(lines(text), last + quiet - 1), Press::Dropped(false));
            assert_eq!(r.press(lines(text), last + 2 * quiet), Press::Started);
        }
        let mut r = Runner::default();
        for k in 0..5 {
            let t = k * (QUIET + 100);
            assert_eq!(r.press(lines("/cast 1"), t), Press::Started);
            run(&mut r, t, t + 50);
        }
    }

    /// Another macro's button is held by the same wait.
    #[test]
    fn the_wait_is_every_macros() {
        let mut r = Runner::default();
        r.press(lines("/target rat\n/wait 1\n/cast 1"), 0);
        assert!(matches!(r.press(lines("/cast 2"), 10), Press::Dropped(true)));
        assert!(r.stop(20));
        assert!(matches!(r.press(lines("/cast 2"), 2000), Press::Dropped(_)));
        assert_eq!(r.press(lines("/cast 2"), 5000), Press::Started);
    }

    /// `/cast` after a targeting line goes once the target is there; no
    /// answer, or "no target", and it does not go.
    #[test]
    fn a_cast_waits_for_its_target() {
        let cast = Step::Do(Line::Cast(Gem::Slot(0)));
        let start = || {
            let mut r = Runner::default();
            r.press(lines("/assist\n/cast 1"), 0);
            assert!(matches!(r.step(0), Some(Step::Do(Line::Chat { targets: true, .. }))));
            r
        };
        let mut r = start();
        assert_eq!(run(&mut r, 10, 600), []);
        r.answered(true, 600);
        assert_eq!(run(&mut r, 600, 3000), [(850, cast)]);
        let mut r = start();
        r.answered(false, 300);
        assert_eq!(run(&mut r, 300, 3000), [(300, Step::NoTarget)]);
        let mut r = start();
        assert_eq!(run(&mut r, 10, 5000), [(1500, Step::NoTarget)]);
    }

    #[test]
    fn the_text_and_its_lines() {
        let text = w("/cast a1\n/wait 2");
        let mut l = split(&text);
        assert_eq!(l[1], w("/wait 2"));
        assert_eq!(join(&l), text);
        l[4] = w("hi");
        assert_eq!(join(&l), w("/cast a1\n/wait 2\nhi"), "the empty ones left out");
        assert!(is_macro(&text) && is_macro(&w("/cast a1")) && !is_macro(&w("Hello")) && !is_macro(&w("/target Bob")) && !is_macro(&w("|0")));
        // filled to its room a macro still fits the choice's text
        let mut l: [Vec<u16>; LINES] = std::array::from_fn(|_| w("/cast a1"));
        l[2] = vec![b'x' as u16; room(&l, 2)];
        assert_eq!(self::text(&l, 13).len(), MOST);
    }

    /// The icon goes with the text and is no line of it: five lines and an
    /// icon run as the five. One not there, or typed as a line, is none.
    #[test]
    fn the_icon_is_kept_in_the_text() {
        let l = split(&w("/cast a1\n/wait 1\n/cast a2\nhi\n/follow"));
        for n in 0..crate::macroicon::COUNT {
            let t = text(&l, n);
            assert_eq!((icon(&t), split(&t)), (n, l.clone()));
            assert_eq!(read_all(&t).unwrap().len(), 5);
            assert_eq!([crate::macroicon::picture(n).is_some(), crate::macroicon::square(n).is_some()], [(1..=10).contains(&n), n > 10], "{n}");
        }
        assert!(text(&Default::default(), 3).is_empty());
        assert_eq!(icon(&w("/icon 99\nhi")), 0);
        assert!(read("/icon 3").is_err());
    }
}
