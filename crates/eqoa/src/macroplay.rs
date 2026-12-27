//! Macro gems in play (`macrogems`, the client's own): a quick-chat line held
//! from its editor, put on a bar's slot, run from it, picked up and let go.

use super::Play;
use crate::macrogems::{Command, Gem, Held, MSG, Put, Run};
use crate::macrolines::{self, Gem as Gemmed, Line, Press, Step};
use crate::sound::Cue;

/// A refusal's colour, the game's warnings' red.
const RED: [f32; 4] = [1.0, 0.25, 0.25, 1.0];

impl Play {
    /// Whose the gems are: the character played (read again when another).
    fn macro_who(&mut self) {
        self.macro_gems.character(self.player.server_id, &self.dump.player.name);
    }

    /// The editor's Put on Spell Bar (`quickchat::Out::Bar`): the line held
    /// for a slot, and how to put it there.
    pub(super) fn hold_macro(&mut self, name: Vec<u16>, line: Vec<u16>) {
        self.macro_who();
        let gem = Gem { name, line };
        let title = gem.title();
        eprintln!("play: macro gem {title:?} held for a slot");
        self.macro_gems.held = Some(Held { gem, from: None });
        self.macro_gems.keep_on = false;
        self.cues.push(Cue::Ui(9));
        let how = if self.keyboard {
            "click a spell bar slot or press its key (Escape lets it go)"
        } else {
            "select a spell bar slot and press Circle (Triangle lets it go)"
        };
        self.add_chat(format!("{title}: {}.", lang::text(how)), [1.0; 4]);
    }

    /// A macro edited in its menu (`quickchat::Out::Edited`): the gems of it
    /// on the bars follow. Whether there were any.
    pub(super) fn macro_edited(&mut self, [was, is]: [(Vec<u16>, Vec<u16>); 2]) -> bool {
        self.macro_who();
        let gem = |(name, line)| Gem { name, line };
        self.macro_gems.edited(&gem(was), &gem(is)) > 0
    }

    /// The banner over the bars while a gem is held (`hudmenu::draw_held`).
    pub(super) fn macro_held_text(&self) -> Option<Vec<u16>> {
        let held = self.macro_gems.held.as_ref()?;
        let how = if self.keyboard { "Escape" } else { "Triangle" };
        Some(crate::ui::wide(&format!("Put {} on a spell gem ({how} lets go)", held.gem.title())))
    }

    /// The gem on `slot` used: as a tap on its choice runs it (a command's
    /// `DoAction`, a text said with its `%` codes filled in).
    pub(super) fn run_macro_gem(&mut self, slot: i64) {
        self.macro_who();
        let Some(g) = self.macro_gems.get(slot).cloned() else { return };
        eprintln!("play: macro gem {:?} on slot {slot} used", g.title());
        match g.run() {
            Run::Command(msg, arg) => self.do_action(msg, arg),
            Run::Say(line) => self.say_choice(&line),
            Run::Nothing => {}
        }
    }

    /// A choice's text done: a macro's lines started (`macrolines`), any
    /// other said (`VIClientText::Expand`, then `ChatLine`).
    pub(super) fn say_choice(&mut self, line: &[u16]) {
        if macrolines::is_macro(line) {
            self.start_macro(line);
            return;
        }
        let text = vi::ui::expand(line, 256, false, &self.expand_context());
        self.chat_line(&String::from_utf16_lossy(&text));
    }

    /// A macro pressed: started, or dropped while one runs and until the
    /// presses have stopped a while (`macrolines::Runner`), said once. One
    /// with a line it may not have does nothing and says which.
    pub(super) fn start_macro(&mut self, text: &[u16]) {
        if !crate::input::by_hand() {
            crate::say("macros: none in a scripted run");
            return;
        }
        let lines = match macrolines::read_all(text) {
            Ok(l) => l,
            Err(e) => {
                self.cues.push(Cue::Ui(8));
                self.add_chat(format!("Macro not run. {e}."), RED);
                return;
            }
        };
        if self.button_macro {
            // a button macro's press (the Macros page's): one that repeats
            // would loop it
            if self.macro_run.refuse(self.session.now() as i64) {
                self.cues.push(Cue::Ui(8));
                self.add_chat("A button macro (Options, Macros) can't start this one: press it yourself.".to_string(), RED);
            }
            return;
        }
        match self.macro_run.press(lines, self.session.now() as i64) {
            Press::Started => eprintln!("play: macro started"),
            Press::Dropped(true) => {
                self.cues.push(Cue::Ui(8));
                self.add_chat("One macro at a time: let it finish, then wait a moment before the next.".to_string(), RED);
            }
            Press::Dropped(false) => {}
        }
    }

    /// Each frame: the macro's line that is due done. Death, a loading screen
    /// and a cutscene end it.
    pub(super) fn macro_tick(&mut self) {
        if !self.macro_run.running() {
            return;
        }
        let now = self.session.now() as i64;
        if self.is_dead() || self.loading.up() || self.cutscene.active() {
            self.macro_run.stop(now);
            return;
        }
        match self.macro_run.step(now) {
            Some(Step::Do(Line::Cast(gem))) => {
                if !self.cast_gem(&gem) {
                    self.macro_run.stop(now);
                }
            }
            Some(Step::Do(Line::Quick(msg, arg))) => self.do_action(msg, arg),
            Some(Step::Do(Line::Chat { text, .. })) => {
                let text = vi::ui::expand(&crate::ui::wide(&text), 256, false, &self.expand_context());
                self.chat_line(&String::from_utf16_lossy(&text));
            }
            Some(Step::NoTarget) => {
                self.cues.push(Cue::Ui(8));
                self.add_chat("Macro stopped: no target.".to_string(), RED);
            }
            Some(Step::Do(Line::Wait(_))) | None => {}
        }
    }

    /// `/cast`: the spell on a gem used, as its key uses it. The bars are
    /// lettered as they stand on the screen, a to d from the first: ten gems
    /// each on a computer's rows, five on the game's bars. Never a macro gem.
    /// The Utility Bars' item (`u1`) and weapon set (`w1`) as their keys do.
    /// False when there is no such gem, or no spell on it (said).
    pub(super) fn cast_gem(&mut self, gem: &Gemmed) -> bool {
        let (wide, slots) = match self.pc_slot_capacity() {
            Some(n) => (10, n as usize),
            None => (5, self.ability_bars() as usize * 5),
        };
        use crate::hudmenu::{ITEMS_BAR, SECOND_ITEMS_BAR, SETS_BAR};
        let four = crate::itemquickbar::SLOTS;
        let utility = match *gem {
            Gemmed::Item(n) if n < four => Some((ITEMS_BAR, n, true)),
            Gemmed::Item(n) => Some((SECOND_ITEMS_BAR, n - four, self.second_item_bar_shown())),
            Gemmed::Weapon(n) => Some((SETS_BAR, n, self.gear.on)),
            _ => None,
        };
        if let Some((bar, n, shown)) = utility {
            if let Some((msg, id)) = self.hud_menus.slot_entry(bar, n).filter(|_| shown) {
                self.press_bar_entry(msg, id);
                return true;
            }
        }
        let spell = match gem {
            Gemmed::Item(_) | Gemmed::Weapon(_) => None,
            Gemmed::Name(name) => self.abilities.values().find(|a| a.valid != 0 && (0..slots as i64).contains(&a.slot) && a.name.eq_ignore_ascii_case(name)),
            _ => macrolines::slot(gem, wide, slots).and_then(|s| self.gem_in_slot(s as i64)),
        };
        if let Some(id) = spell.map(|a| a.id) {
            self.press_bar_entry(0x0806_0000, id);
            return true;
        }
        let what = match gem {
            Gemmed::Bar(bar, n) => format!("no spell on gem {}{}", (b'a' + *bar as u8) as char, n + 1),
            Gemmed::Slot(n) => format!("no spell on gem {}", n + 1),
            Gemmed::Item(n) => format!("nothing on utility slot u{}", n + 1),
            Gemmed::Weapon(n) => format!("no weapon set w{}", n + 1),
            Gemmed::Name(name) => format!("{name} is not on your spell bars"),
        };
        self.cues.push(Cue::Ui(8));
        self.add_chat(format!("/cast: {what}."), RED);
        false
    }

    /// `/cast`, typed.
    pub(super) fn cast_command(&mut self, arg: &str) {
        if !crate::input::by_hand() {
            crate::say("/cast: not in a scripted run");
            return;
        }
        match macrolines::gem(arg) {
            Some(g) => {
                self.cast_gem(&g);
            }
            None => self.add_chat("/cast a1: the first gem on your first spell bar (a to d, 1 to 10). /cast u1: a utility slot (u1 to u8). /cast w1: a weapon set (w1 to w5, 5 bare hands). /cast <spell name> works too.".to_string(), [1.0; 4]),
        }
    }

    /// `/macro`: the quick chat opened to pick the macro's place, whose
    /// window opens there; `/macro stop` ends the one running.
    pub(super) fn macro_command(&mut self, arg: &str) {
        // typed (the chat line's mode, 2, which it leaves up: `edit_done`)
        if arg.trim().is_empty() && matches!(self.mode, 0 | 2) && !self.loading.up() && self.quick.open_pick() {
            self.mode = 30;
            self.add_chat("Pick a place for your macro: tap a direction. A ? is an empty one.".to_string(), [1.0; 4]);
            return;
        }
        let line = if arg.trim().eq_ignore_ascii_case("stop") {
            if self.macro_run.stop(self.session.now() as i64) { "Macro stopped." } else { "No macro is running." }
        } else {
            "/macro opens the macro editor; /macro stop ends a macro that is running. Or open the quick chat (Z or L2), hold a direction, and choose Edit Action, then Macro."
        };
        self.add_chat(line.to_string(), [1.0; 4]);
    }

    /// A slot's gem used from the bars, as `use_hud_entry` takes the entry.
    pub(super) fn macro_entry(&mut self, msg: u32, id: i64) -> bool {
        if msg != MSG {
            return false;
        }
        self.run_macro_gem(id);
        true
    }

    /// The slot a bar's key stands for (`binds::bar_slot`): an ability bar's
    /// (bar n's 5n to 5n + 4) or a computer's rows three and four (20-39);
    /// none for the items' and the sets'.
    pub(super) fn macro_key_slot(bar: usize, slot: usize) -> Option<i64> {
        let pc = crate::hudmenu::PC_ACTION_BAR;
        if (pc..pc + 2).contains(&bar) {
            return (slot < 10).then_some((20 + (bar - pc) * 10 + slot) as i64);
        }
        (bar < crate::hudmenu::MAX_BARS as usize && slot < 5).then_some((bar * 5 + slot) as i64)
    }

    /// Whether `slot` is on a bar shown: a computer's rows' slots within its
    /// count (`pc_slot_capacity`), else the ability bars' five each.
    fn macro_slot_shown(&self, slot: i64) -> bool {
        match self.pc_slot_capacity() {
            Some(n) => (0..i64::from(n)).contains(&slot),
            None => (0..i64::from(self.ability_bars()) * 5).contains(&slot),
        }
    }

    /// The held gem put on `slot`: not a slot with a spell on it (the
    /// server's), nor one no bar shows. True when it took the slot (or was
    /// refused there: the press is the gem's either way).
    pub(super) fn place_macro(&mut self, slot: i64) -> bool {
        self.macro_who();
        let Some(title) = self.macro_gems.held.as_ref().map(|h| h.gem.title()) else { return false };
        if !self.macro_slot_shown(slot) {
            return false;
        }
        if let Some(name) = self.gem_in_slot(slot).map(|a| a.name.clone()) {
            self.cues.push(Cue::Ui(8));
            self.add_chat(format!("Spell gem {} holds {name}: a macro gem goes on an empty slot.", slot + 1), RED);
            return true;
        }
        let line = match self.macro_gems.put(slot) {
            Some(Put::Off) => format!("{title} taken off spell gem {}.", slot + 1),
            Some(Put::Replaced(old)) => format!("{title} put on spell gem {} in place of {}.", slot + 1, old.title()),
            Some(Put::On) => format!("{title} put on spell gem {}.", slot + 1),
            None => return false,
        };
        eprintln!("play: {line}");
        self.cues.push(Cue::Ui(6));
        self.add_chat(line, [1.0; 4]);
        true
    }

    /// The held gem let go (△, Escape; a computer's right click off the bars
    /// takes one picked up off, `back` false): one picked up goes back to its
    /// slot. Whether one was held.
    pub(super) fn macro_let_go(&mut self, back: bool) -> bool {
        let Some(held) = self.macro_gems.let_go(back) else { return false };
        let title = held.gem.title();
        let line = match held.from {
            Some(slot) if back => format!("{title} put back on spell gem {}.", slot + 1),
            Some(slot) => format!("{title} taken off spell gem {}.", slot + 1),
            None => format!("{title} let go."),
        };
        eprintln!("play: {line}");
        self.cues.push(Cue::Ui(8));
        self.add_chat(line, [1.0; 4]);
        true
    }

    /// A computer's gem held two seconds (`spellgems`): picked up off its
    /// slot, by the pointer until a slot is clicked.
    pub(super) fn pick_up_macro(&mut self, slot: i64) {
        self.macro_who();
        if !self.macro_gems.pick_up(slot) {
            return;
        }
        let title = self.macro_gems.held.as_ref().map(|h| h.gem.title()).unwrap_or_default();
        eprintln!("play: macro gem {title:?} picked up off slot {slot}");
        self.cues.push(Cue::Ui(9));
        self.add_chat(format!("{title}: click a slot to put it there; right-click away from the bars to take it off, or Escape to put it back."), [1.0; 4]);
    }

    /// A spell confirmed onto `slot` (0x00B4): a gem on it comes off (the
    /// slot is the server's).
    pub(super) fn macro_slot_taken(&mut self, slot: i64) {
        self.macro_who();
        if let Some(g) = self.macro_gems.take(slot) {
            self.add_chat(format!("{} taken off spell gem {}.", g.title(), slot + 1), [1.0; 4]);
        }
    }

    /// `/macrogem`: the list, a gem taken off, all of them.
    pub(super) fn macrogem_command(&mut self, arg: &str) {
        self.macro_who();
        let lines: Vec<String> = match crate::macrogems::command(arg) {
            Command::Help => vec![crate::macrogems::HELP.to_string()],
            Command::List if self.macro_gems.on.is_empty() => vec![format!("No macro gems. {}", crate::macrogems::HELP)],
            Command::List => self
                .macro_gems
                .on
                .iter()
                .map(|(slot, g)| format!("Spell gem {}: {} ({})", slot + 1, g.title(), String::from_utf16_lossy(macrolines::body(&g.line)).replace('\n', "; ")))
                .collect(),
            Command::Clear => {
                let n = self.macro_gems.clear();
                vec![format!("{n} macro gem{} taken off.", if n == 1 { "" } else { "s" })]
            }
            Command::Off(slot) => match self.macro_gems.take(slot) {
                Some(g) => vec![format!("{} taken off spell gem {}.", g.title(), slot + 1)],
                None => vec![format!("Spell gem {} holds no macro gem.", slot + 1)],
            },
        };
        for l in lines {
            self.add_chat(l, [1.0; 4]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::dump::Ability;
    use net::session::{Datagrams, Player, Session};

    struct Offline;
    impl Datagrams for Offline {
        fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
        fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
            None
        }
    }

    fn w(s: &str) -> Vec<u16> {
        s.encode_utf16().collect()
    }

    /// In play on a computer's bars (four rows), a spell on slot 0.
    fn fixture(pc: bool) -> Play {
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: pc, pc_action_rows: 4, ..crate::settings::client() });
        let mut session = Session::connect_with(Box::new(Offline), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        session.expansion = 2;
        session.self_id = Some(0x100);
        let mut play = Play::new(session, Player::default(), Box::default());
        play.loading = Default::default();
        play.mode = 0;
        play.ability_token = 0x55;
        play.session.record = Some(Vec::new());
        play.abilities.insert(10, Ability { id: 10, display_index: 3, slot: 0, scope: 1, valid: 1, name: "Minor Healing".into(), ..Default::default() });
        play.abilities.insert(11, Ability { id: 11, display_index: 4, slot: -1, scope: 1, valid: 0, name: "Spirit Strike".into(), ..Default::default() });
        play
    }

    fn build(play: &mut Play) {
        let bars = play.hud_bars();
        play.hud_menus.build(&play.abilities, &play.dump.inventory, &play.gear, bars);
        play.hud_menus.sync_pc_slots(&play.abilities, None);
        play.hud_menus.place_macros(&play.macro_gems.on);
    }

    fn said(play: &Play) -> Vec<String> {
        play.chat.iter().map(|(text, _)| text.clone()).collect()
    }

    /// Held from the quick chat and put on a slot by its key: kept; the key
    /// then runs it (a command's `DoAction`: Follow's 0x0B0E0007 follows the
    /// target, here none); a spell's slot refuses it; a spell memorized onto
    /// a gem's slot takes the gem off.
    #[test]
    fn a_held_gem_goes_on_a_slot_by_its_key_and_runs_from_it() {
        let mut play = fixture(true);
        play.hold_macro(w("Sit"), w("/sit"));
        play.bar_slot_key(0, 0);
        assert!(play.macro_gems.held.is_some(), "a spell's slot refuses it");
        assert!(said(&play).iter().any(|l| l.contains("holds Minor Healing")), "{:?}", said(&play));
        play.bar_slot_key(0, 2);
        assert_eq!(play.macro_gems.held, None);
        assert_eq!(play.macro_gems.get(2), Some(&Gem { name: w("Sit"), line: w("/sit") }));
        build(&mut play);
        assert_eq!(play.hud_menus.defs[0].entries[2].msg, MSG);
        assert_eq!(play.hud_menus.slot_entry(0, 2), Some((MSG, 2)));
        // the key on it runs it: the text said (a chat line the server gets)
        std::mem::take(play.session.record.as_mut().unwrap());
        play.bar_slot_key(0, 2);
        let sent: Vec<Vec<u8>> = std::mem::take(play.session.record.as_mut().unwrap()).into_iter().map(|(_, d)| d).collect();
        assert!(!sent.is_empty(), "the line went out");
        // a spell confirmed onto it: the gem comes off
        play.ability_slot(4, 2);
        assert_eq!(play.macro_gems.get(2), None);
    }

    /// The controller's way: ○ on the bar's selection puts it there; △ lets
    /// a held one go. Rows three and four of a computer take one by key.
    #[test]
    fn the_selection_takes_a_held_gem_and_triangle_lets_it_go() {
        let mut play = fixture(false);
        build(&mut play);
        play.hold_macro(w("Follow"), w("|31"));
        play.hud_menus.sel = 1;
        play.hud_menus.menus[1].sel = 3;
        play.hud_key(crate::hudmenu::Key::Use);
        assert_eq!(play.macro_gems.get(8).map(|g| g.title()), Some("Follow".to_string()), "bar 2's fourth slot");
        play.hold_macro(w("Wave"), w("|0"));
        assert!(play.macro_let_go(true));
        assert_eq!(play.macro_gems.held, None);
        assert_eq!(play.macro_gems.on.len(), 1);

        let mut play = fixture(true);
        play.hold_macro(w("Bow"), w("|1"));
        play.bar_slot_key(crate::hudmenu::PC_ACTION_BAR + 1, 9);
        assert_eq!(play.macro_gems.get(39).map(|g| g.title()), Some("Bow".to_string()));
        build(&mut play);
        assert_eq!(play.hud_menus.pc_defs[1].entries[9].msg, MSG);
    }

    /// The bars' letters as the screen has them: `/cast b1` is slot 5 on the
    /// game's bars of five and slot 10 on a computer's rows of ten; a name
    /// takes the memorized spell. An empty gem casts nothing and says so.
    #[test]
    fn cast_takes_the_gem_named() {
        for (pc, b1) in [(false, 5), (true, 10)] {
            let mut play = fixture(pc);
            play.abilities.insert(12, Ability { id: 12, display_index: 5, slot: b1, scope: 1, valid: 1, name: "Smite".into(), ..Default::default() });
            for (line, slot) in [("/cast a1", Some(0)), ("/cast b1", Some(b1 as u8)), ("/cast smite", Some(b1 as u8)), ("/cast a2", None), ("/cast Spirit Strike", None)] {
                play.session.record = Some(Vec::new());
                play.chat_line(line);
                assert_eq!(casts(&mut play), slot.into_iter().collect::<Vec<_>>(), "{line}, pc {pc}");
            }
            assert!(said(&play).iter().any(|l| l == "/cast: no spell on gem a2."), "{:?}", said(&play));
        }
    }

    /// `/cast u1` and `/cast w1` do what the Utility Bars' own keys do: the
    /// same message for the same slot, on both interfaces. An empty one, and
    /// sets on a server without them, send nothing.
    #[test]
    fn cast_takes_items_and_weapon_sets() {
        use crate::hudmenu::{ITEMS_BAR, SETS_BAR};
        for pc in [false, true] {
            let mut play = fixture(pc);
            play.gear.on = true;
            for (k, id) in [(0, 71), (2, 72)] {
                play.dump.inventory.items.push(net::dump::NetItem { quantity: 1, equip_slot: -1, quick_slot: k, inv_index: id as u32, item: net::dump::Item { id, p4c: 2, name: format!("Potion {k}"), ..Default::default() }, ..Default::default() });
            }
            build(&mut play);
            let sent = |play: &mut Play, f: &dyn Fn(&mut Play)| -> Vec<Vec<u8>> {
                play.session.record = Some(Vec::new());
                f(play);
                play.session.record.replace(Vec::new()).unwrap().into_iter().map(|(_, d)| d).collect()
            };
            for (word, bar, n) in [("u1", ITEMS_BAR, 0), ("u3", ITEMS_BAR, 2), ("w5", SETS_BAR, 4)] {
                assert!(play.hud_menus.slot_entry(bar, n).is_some(), "the fixture has {word}");
                let cast = sent(&mut play, &|p| p.chat_line(&format!("/cast {word}")));
                assert_eq!(cast.len(), 1, "{word}, pc {pc}");
            }
            for word in ["u2", "u5"] {
                assert!(sent(&mut play, &|p| p.chat_line(&format!("/cast {word}"))).is_empty(), "{word}");
            }
            play.gear.on = false;
            assert!(sent(&mut play, &|p| p.chat_line("/cast w5")).is_empty());
            assert!(said(&play).iter().any(|l| l == "/cast: nothing on utility slot u2."), "{:?}", said(&play));
        }
    }

    /// The slots of the 0x0032s sent since last asked.
    fn casts(play: &mut Play) -> Vec<u8> {
        let sent = play.session.record.replace(Vec::new()).unwrap();
        sent.into_iter().filter_map(|(_, d)| d.windows(6).find(|w| w[..6] == [0x32, 0, 0x55, 0, 0, 0]).map(|w| w.as_ptr() as usize - d.as_ptr() as usize).map(|i| d[i + 6])).collect()
    }

    /// A macro in play: it starts from its spell gem, a second press is
    /// dropped, and `/assist`'s "none" ends it before its cast. The control:
    /// a target given, and the cast goes.
    #[test]
    fn a_macro_casts_only_with_its_target() {
        for found in [true, false] {
            let mut play = fixture(true);
            play.hold_macro(w("Nuke"), w("/assist\n/cast a1"));
            play.bar_slot_key(0, 2);
            play.bar_slot_key(0, 2);
            assert!(play.macro_run.running());
            play.bar_slot_key(0, 2);
            play.macro_tick();
            play.msg_007b(if found { 0x200 } else { u32::MAX });
            play.session.record = Some(Vec::new());
            let end = std::time::Instant::now() + std::time::Duration::from_millis(500);
            while play.macro_run.running() && std::time::Instant::now() < end {
                play.macro_tick();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert!(!play.macro_run.running());
            assert_eq!(casts(&mut play), if found { vec![0] } else { vec![] });
            assert_eq!(said(&play).iter().any(|l| l == "Macro stopped: no target."), !found);
            assert_eq!(said(&play).iter().filter(|l| l.starts_with("One macro at a time")).count(), 1);
        }
    }

    /// A macro on the bars of both interfaces: put on an empty gem (○ on the
    /// Controller's bar, a slot's key on a computer's), drawn there, and used
    /// from it, it casts.
    #[test]
    fn a_macro_goes_on_both_interfaces_bars_and_casts() {
        for pc in [false, true] {
            let mut play = fixture(pc);
            build(&mut play);
            play.hold_macro(w("Heal"), w("/cast a1\n/wait 1"));
            let press = |play: &mut Play| {
                if pc {
                    play.bar_slot_key(0, 2);
                } else {
                    play.hud_menus.sel = 0;
                    play.hud_menus.menus[0].sel = 2;
                    play.hud_key(crate::hudmenu::Key::Use);
                }
            };
            press(&mut play);
            assert_eq!(play.macro_gems.get(2).map(|g| g.title()), Some("Heal".to_string()), "pc {pc}");
            assert!(!play.macro_run.running(), "placing it does not run it");
            build(&mut play);
            assert_eq!(play.hud_menus.slot_entry(0, 2), Some((MSG, 2)));
            press(&mut play);
            assert!(play.macro_run.running(), "pc {pc}");
            play.session.record = Some(Vec::new());
            play.macro_tick();
            assert_eq!(casts(&mut play), [0], "pc {pc}");
        }
    }

    /// A macro renamed in its menu is renamed on the bars of both interfaces
    /// (its lines too); another gem is left alone. Put on the slot it is on
    /// after the edit it stays; again with no edit, it comes off, as ever.
    #[test]
    fn a_renamed_macros_gem_is_renamed() {
        use crate::quickchat::Out;
        for pc in [false, true] {
            let mut play = fixture(pc);
            play.macro_who();
            for (slot, name, line) in [(2, "Nuke", "/cast a1\n/wait 1"), (3, "Heal", "/cast a1\n/wait 1")] {
                play.macro_gems.on.insert(slot, Gem { name: w(name), line: w(line) });
            }
            let was = (w("Nuke"), w("/cast a1\n/wait 1"));
            let is = (w("Big Nuke"), w("/icon 2\n/cast a1\n/wait 2"));
            play.quick_outs(vec![Out::Edited([was, is.clone()]), Out::Bar(is.0.clone(), is.1.clone())]);
            build(&mut play);
            let titles = |p: &Play| p.macro_gems.on.values().map(|g| g.title()).collect::<Vec<_>>();
            assert_eq!(titles(&play), ["Big Nuke", "Heal"], "pc {pc}");
            assert_eq!(play.macro_gems.get(2).unwrap().line, is.1);
            assert!(play.place_macro(2));
            assert_eq!(titles(&play), ["Big Nuke", "Heal"], "it stays");
            play.quick_outs(vec![Out::Bar(is.0, is.1)]);
            assert!(play.place_macro(2));
            assert_eq!(titles(&play), ["Heal"], "off");
        }
    }

    /// A gem's macro does not start itself or another: a `/cast` at a macro
    /// gem's slot does nothing. Nor does a button macro start one, from a
    /// gem or the quick chat.
    #[test]
    fn nothing_loops_a_macro() {
        for (pc, slot) in [(false, "a3"), (true, "a3"), (true, "3")] {
            let mut play = fixture(pc);
            play.macro_who();
            play.macro_gems.on.insert(2, Gem { name: w("Loop"), line: w(&format!("/cast {slot}\n/wait 1")) });
            build(&mut play);
            play.run_macro_gem(2);
            assert!(play.macro_run.running());
            play.session.record = Some(Vec::new());
            play.macro_tick();
            assert!(!play.macro_run.running(), "{slot}: no spell there, ended");
            assert!(casts(&mut play).is_empty());
            // the button macro's presses, then the player's own
            let mut play = fixture(pc);
            play.button_macro = true;
            play.macro_who();
            play.macro_gems.on.insert(2, Gem { name: w("Heal"), line: w("/cast a1\n/wait 1") });
            play.run_macro_gem(2);
            assert!(!play.macro_run.running(), "its gem");
            play.quick_outs(vec![crate::quickchat::Out::Say(w("/cast a1\n/wait 1"))]);
            assert!(!play.macro_run.running(), "its choice");
            play.chat_line("/assist Bob");
            assert!(!play.macro_run.running());
            assert_eq!(said(&play).iter().filter(|l| l.starts_with("A button macro")).count(), 1);
            play.button_macro = false;
            play.session.record = Some(Vec::new());
            play.macro_run = Default::default();
            play.start_macro(&w("/cast a1"));
            assert!(play.macro_run.running(), "the player's own press");
        }
    }

    /// Macros and `/cast` are a player's: none in a run a script plays. (Run
    /// again with `EQOA_SAY` or `EQOA_PAD` set, it checks the other half.)
    #[test]
    fn a_scripted_run_has_no_macros() {
        let hand = ["EQOA_SAY", "EQOA_PAD"].iter().all(|v| std::env::var_os(v).is_none());
        let mut play = fixture(true);
        play.session.record = Some(Vec::new());
        play.chat_line("/cast a1");
        assert_eq!(casts(&mut play).len(), hand as usize);
        play.say_choice(&w("/cast a1\n/wait 1"));
        assert_eq!(play.macro_run.running(), hand);
    }

    /// The other way: a line macro's cast is a message to the server, not a
    /// press, so a button macro whose trigger is every button there is hears
    /// nothing of it. The control: the player's own ○ sets it off.
    #[test]
    fn a_line_macro_sets_off_no_button_macro() {
        use crate::binds::{Binds, Input, Macro};
        use crate::input::{Report, bit};
        use crate::macros::{Held, Run};
        let mut b = Binds::default();
        b.macros[0] = Macro { triggers: (0..16).map(|n| vec![Input::Button(n)]).collect(), buttons: bit::CROSS, ..Default::default() };
        for pc in [false, true] {
            let mut play = fixture(pc);
            play.session.record = Some(Vec::new());
            play.start_macro(&w("/follow\n/cast a1"));
            let (mut run, mut t, mut sent) = (Run::default(), 0.0, Vec::new());
            let end = std::time::Instant::now() + std::time::Duration::from_millis(1000);
            while play.macro_run.running() && std::time::Instant::now() < end {
                play.macro_tick();
                sent.extend(casts(&mut play));
                t += 33.0;
                let pad = run.frame(t, true, false, &Held::default(), &Report::default(), &b);
                assert!(pad.buttons == 0 && !run.pressing(t), "no button, no button macro");
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(sent, [0], "it did cast");
            t += 33.0;
            let held = Held { buttons: bit::CIRCLE, ..Default::default() };
            run.frame(t, true, false, &held, &Report::default(), &b);
            assert!(run.pressing(t), "the control");
        }
    }

    /// `/macro` typed in the chat line leaves the menus up, not the game;
    /// `/macro stop` does not open them.
    #[test]
    fn slash_macro_opens_from_the_chat_line() {
        for (line, mode) in [("/macro", 30), ("/macro stop", 0)] {
            let mut play = fixture(true);
            play.open_chat_line();
            assert_eq!(play.mode, 2);
            play.edit.set_text(&w(line));
            play.edit_done(0x0B0F_0000);
            assert_eq!((play.mode, play.quick.visible()), (mode, mode == 30), "{line}");
        }
    }

    #[test]
    fn the_command_lists_and_clears() {
        let mut play = fixture(true);
        play.hold_macro(w("Bow"), w("|1"));
        play.bar_slot_key(0, 4);
        play.macrogem_command("");
        assert!(said(&play).iter().any(|l| l == "Spell gem 5: Bow (|1)"), "{:?}", said(&play));
        play.macrogem_command("clear 5");
        assert!(play.macro_gems.on.is_empty());
    }
}
