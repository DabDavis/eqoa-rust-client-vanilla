//! Macro gems in play (`macrogems`, the client's own): a quick-chat line held
//! from its editor, put on a bar's slot, run from it, picked up and let go.

use super::Play;
use crate::macrogems::{Command, Gem, Held, MSG, Put, Run};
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
        self.cues.push(Cue::Ui(9));
        let how = if self.keyboard {
            "click a spell bar slot or press its key (Escape lets it go)"
        } else {
            "select a spell bar slot and press Circle (Triangle lets it go)"
        };
        self.add_chat(format!("{title}: {how}."), [1.0; 4]);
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
            Run::Say(line) => {
                let text = vi::ui::expand(&line, 256, false, &self.expand_context());
                self.chat_line(&String::from_utf16_lossy(&text));
            }
            Run::Nothing => {}
        }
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
                .map(|(slot, g)| format!("Spell gem {}: {} ({})", slot + 1, g.title(), String::from_utf16_lossy(&g.line)))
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
