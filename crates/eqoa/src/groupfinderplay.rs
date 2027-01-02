//! The group finder in play (`groupfinder.rs`): the icon at the minimap's corner
//! and Community > Group Finder while the server offers it
//! (`Session::group_finder`), its asks and its window (mode [`MODE`], the
//! client's own). A child of `play`, for `Play`'s fields.

use super::Play;
use crate::groupfinder::{Finder, FinderUp, FinderWnd, Icon, MSG_GROUP_FINDER, Told, View, ask_open};

/// `VIWndGame`'s mode for the window: none of the game's (0-44), nor the
/// client's other windows'.
pub const MODE: i32 = 72;

/// The lists, the window and the start menu's entry.
#[derive(Default)]
pub struct GroupFinder {
    pub data: Finder,
    wnd: FinderWnd,
    /// the window to open with the next HUD frame, which has the raster
    open: bool,
    /// it is `/lfg` that opens it: on Look for group
    looking: bool,
    /// the server was told the window is open
    told: bool,
    /// a standing came that the window has not taken
    fresh: bool,
    keys: Vec<(i32, bool)>,
    /// the start menu's entry as last set (`group_finder_menu`)
    menu: Option<bool>,
    /// the welcome (`finderwelcome`): still to come on this install (`None`: not asked yet),
    /// what it waits for, and it is what opens the window
    welcome: Option<bool>,
    wait: crate::finderwelcome::Wait,
    greet: bool,
}

impl GroupFinder {
    /// The welcome is up, or about to be: its pictures are wanted.
    pub fn welcoming(&self) -> bool {
        self.greet || self.wnd.welcoming()
    }

    /// The welcome is not to come any more; whether it still was.
    pub fn welcomed(&mut self) -> bool {
        self.welcome.replace(false) != Some(false)
    }
}

impl Play {
    /// The mode is the group finder's.
    pub fn group_finder_owns(&self) -> bool {
        self.mode == MODE
    }

    /// Its edit box has the keys.
    pub fn group_finder_typing(&self) -> bool {
        self.group_finder.wnd.typing()
    }

    /// A key for the window, handled with the next HUD frame.
    pub fn group_finder_key(&mut self, key: i32, down: bool) {
        self.group_finder.keys.push((key, down));
    }

    /// A pointer at frame point `f` on the window: the keys to press.
    pub fn group_finder_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        self.group_finder.wnd.point(f)
    }

    /// `DoAction`'s part: Community > Group Finder opens the window. True
    /// when the message was its.
    pub(super) fn group_finder_action(&mut self, id: u32) -> bool {
        if id != MSG_GROUP_FINDER {
            return false;
        }
        self.open_group_finder();
        true
    }

    /// The window opened, on a server that has the finder.
    pub(super) fn open_group_finder(&mut self) {
        if self.session.group_finder {
            self.group_finder.open = true;
            self.group_finder.looking = false;
            self.group_finder.greet = false;
            self.group_finder.keys.clear();
            self.mode = MODE;
        }
    }

    /// `/lfg` alone: the window on Look for group. False on a server without the
    /// finder (the line goes on as typed).
    pub(super) fn group_finder_command(&mut self) -> bool {
        self.open_group_finder();
        self.group_finder.looking = self.session.group_finder;
        self.session.group_finder
    }

    /// The icon at the minimap's corner, none on a server without the finder or
    /// with Group Finder Button off.
    pub(super) fn group_finder_icon(&self) -> Option<Icon> {
        let s = &self.group_finder.data.standing;
        (self.session.group_finder && crate::settings::client().finder_button).then_some(Icon { listed: s.listed.is_some() || s.looking.is_some(), asking: s.asking.len() })
    }

    /// 0x7EDB: the player's standing, a part of the list, or a group begun without
    /// an invitation, which is what its roster waits on (`AcceptInvite`'s state).
    pub(super) fn group_finder_data(&mut self, data: &[u8]) {
        let asked: Vec<u32> = self.group_finder.data.standing.asking.iter().map(|a| a.id).collect();
        match self.group_finder.data.recv(data) {
            Some(Told::Standing) => {
                self.group_finder.fresh = true;
                if self.group_finder.data.standing.asking.iter().any(|a| !asked.contains(&a.id)) {
                    self.cues.push(crate::sound::Cue::Ui(15)); // a box's: someone waits on an answer
                }
            }
            Some(Told::List) => {}
            Some(Told::Grouped) => {
                if !self.group.in_group {
                    self.group.clear();
                    self.group.in_group = true;
                    self.refuse_invites();
                }
            }
            None => eprintln!("play: a group finder message of {} bytes not read", data.len()),
        }
    }

    /// The start menu's Community > Group Finder, there while the server
    /// offers it.
    pub(super) fn group_finder_menu(&mut self) {
        let on = self.session.group_finder;
        if let Some(s) = self.start.as_mut()
            && self.group_finder.menu != Some(on)
        {
            s.set_group_finder(on);
            self.group_finder.menu = Some(on);
        }
    }

    /// The menus came again (a CLIENT image read): the entry is put in again.
    pub(super) fn group_finder_menu_again(&mut self) {
        self.group_finder.menu = None;
        self.group_finder_menu();
    }

    /// The tutorial's card tells of the finder (`tutorial`): no welcome after it.
    pub(super) fn group_finder_welcomed(&mut self) -> bool {
        self.group_finder.welcomed()
    }

    /// The welcome, once an install: when the player is alone, looks for no group yet, and
    /// has stood still a while in the world with nothing up. Never in a run a script plays,
    /// but where `EQOA_FINDER_WELCOME` asks for it.
    fn group_finder_welcome(&mut self, now: i64) {
        if self.group_finder.welcome == Some(false) || !self.session.group_finder || self.tutorial.on() {
            return;
        }
        let asked = std::env::var_os("EQOA_FINDER_WELCOME").is_some();
        let due = *self.group_finder.welcome.get_or_insert_with(|| asked || crate::input::by_hand() && std::env::var_os("EQOA_OFFSCREEN").is_none() && crate::settings::finder_welcome_due());
        if !due {
            return;
        }
        let s = &self.group_finder.data.standing;
        let free = s.alone() && s.looking.is_none() && !self.group.in_group && self.group.invites.is_empty() && crate::settings::client().finder_button && !self.loading_up() && self.quiet();
        if self.group_finder.wait.over(free, self.last_pos, now) {
            self.greet_group_finder();
        }
    }

    /// The welcome up, and kept as shown: another window of the game open beside this one, or
    /// a crash under it, does not show it again.
    pub(super) fn greet_group_finder(&mut self) {
        self.group_finder.welcome = Some(false);
        if !crate::settings::finder_welcome_seen() {
            eprintln!("play: the group finder's welcome could not be kept as shown");
        }
        self.open_group_finder();
        self.group_finder.greet = self.mode == MODE;
    }

    /// The window's open, keys and drawing, and what it asks; its close goes back
    /// to play. The server is told as it opens and as it goes, whatever took it
    /// down.
    pub(super) fn run_group_finder(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        // an invitation: its box, which comes up over play alone, is what those looking wait
        // for
        if self.mode == MODE && self.group_finder.wnd.idle() && !self.group.in_group && !self.group.invites.is_empty() {
            self.mode = 0;
        }
        let now = vui.time;
        self.group_finder_welcome(now);
        let up = self.mode == MODE;
        if !up && !self.group_finder.told {
            self.group_finder.greet = false;
            return;
        }
        let range = self.lfg_range();
        let v = View { now, level: self.dump.player.level as i32, range };
        let g = &mut self.group_finder;
        if up != g.told {
            g.told = up;
            g.data.waiting = up;
            self.session.send(&ask_open(up));
        }
        if std::mem::take(&mut g.open) {
            if std::mem::take(&mut g.greet) {
                g.wnd.open_welcome(vui, r, &g.data, &v);
            } else if std::mem::take(&mut g.looking) {
                g.wnd.open_looking(vui, r, &g.data, &v);
            } else {
                g.wnd.open(vui, r, &g.data, &v);
            }
        }
        if std::mem::take(&mut g.fresh) {
            g.wnd.take(&g.data, &v);
        }
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut g.keys) {
            if ups.contains(&FinderUp::Close) {
                break;
            }
            ups.extend(g.wnd.key(vui, r, &g.data, &v, k, down, &mut cues));
        }
        if up {
            g.wnd.draw(vui, r, &g.data, &v, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for u in ups {
            match u.ask() {
                Some(ask) => self.session.send(&ask),
                None => self.mode = 0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::liveplay::tests::play;
    use crate::groupfinder::{FinderUp, MSG_GROUP_FINDER, Standing, ask_open, tests};

    /// The entry opens the window where the server has the finder, which is told as
    /// it opens and as it goes, whatever took it down. The control: no offer, no
    /// window, no icon.
    #[test]
    fn the_window_is_told_open_and_closed() {
        let mut p = play();
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let sent = |p: &mut super::Play| p.session.record.as_mut().map(|r| r.drain(..).map(|(_, d)| d.to_vec()).collect::<Vec<_>>()).unwrap();
        assert!(p.group_finder_action(MSG_GROUP_FINDER) && p.mode == 0 && p.group_finder_icon().is_none());
        assert!(!p.group_finder_action(1));
        p.session.group_finder = true;
        assert!(p.group_finder_action(MSG_GROUP_FINDER) && p.group_finder_owns() && p.group_finder_icon().is_some());
        crate::settings::set_client(crate::settings::ClientOptions { finder_button: false, ..Default::default() });
        assert!(p.group_finder_icon().is_none() && p.group_finder_owns(), "the button hidden, the finder still there");
        crate::settings::testing::reset(false);
        p.run_group_finder(&vui, &mut r);
        p.run_group_finder(&vui, &mut r);
        assert_eq!(sent(&mut p), [ask_open(true)], "once");
        p.group_finder_data(&tests::list(3, &[tests::group(5, "Ann", (1, 60), "")]));
        p.run_group_finder(&vui, &mut r);
        for k in [crate::pointer::key::CROSS] {
            p.group_finder_key(k, true);
            p.group_finder_key(k, false);
        }
        p.run_group_finder(&vui, &mut r);
        assert_eq!(sent(&mut p), [FinderUp::Join(5).ask().unwrap()]);
        p.mode = 5; // another window over it
        p.run_group_finder(&vui, &mut r);
        p.run_group_finder(&vui, &mut r);
        assert_eq!(sent(&mut p), [ask_open(false)], "once");
    }

    /// `/lfg` typed in the chat box opens the window, which stays as the box closes;
    /// nothing is sent but that it is open. `/lfg on` and `off` go to the server as typed,
    /// which puts the player on the finder's list. The controls: with no finder `/lfg` goes
    /// as typed, and `/lfg on` is the group search's register.
    #[test]
    fn slash_lfg_opens_the_window() {
        let mut p = play();
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let sent = |p: &mut super::Play| p.session.record.as_mut().map(|r| r.drain(..).map(|(_, d)| d.to_vec()).collect::<Vec<_>>()).unwrap();
        let say = |p: &mut super::Play, s: &str| {
            p.mode = 0;
            p.edit.text = crate::ui::wide(s);
            p.edit_done(0x0B0F_0000);
        };
        say(&mut p, "/lfg");
        assert!(!p.group_finder_owns() && sent(&mut p).len() == 1, "no finder: as typed");
        p.session.group_finder = true;
        for line in ["/lfg", "/LFG "] {
            say(&mut p, line);
            assert!(p.group_finder_owns(), "{line}");
            p.run_group_finder(&vui, &mut r);
            assert_eq!(sent(&mut p), [ask_open(true)], "{line}");
            p.mode = 0;
            p.run_group_finder(&vui, &mut r);
            assert_eq!(sent(&mut p), [ask_open(false)]);
        }
        crate::live::set_features(crate::live::Features(Some(0x1B)));
        for line in ["/lfg on", "/lfg OFF", "/lfg auto"] {
            say(&mut p, line);
            let typed = sent(&mut p);
            assert!(!p.group_finder_owns() && typed.len() == 1 && typed[0][..2] != [0x01, 0x08], "{line}: {typed:?}");
        }
        p.session.group_finder = false;
        say(&mut p, "/lfg on");
        assert_eq!(sent(&mut p), [[0x01, 0x08, 2]], "the control");
        crate::live::set_features(crate::live::Features(None));
    }

    /// An invitation as the window is up: the window makes way for its box, but not while
    /// a note is written.
    #[test]
    fn an_invitation_is_seen() {
        let mut p = play();
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.session.group_finder = true;
        p.group_finder_data(&tests::standing(&Standing { may: true, ..Default::default() }));
        p.open_group_finder();
        p.run_group_finder(&vui, &mut r);
        assert!(p.group_finder_owns(), "the control: none, it stays");
        for k in [crate::pointer::key::CIRCLE, crate::pointer::key::CIRCLE, crate::pointer::key::DOWN] {
            p.group_finder_key(k, true);
            p.group_finder_key(k, false);
            p.run_group_finder(&vui, &mut r);
        }
        p.group_finder_key(crate::pointer::key::CROSS, true);
        p.run_group_finder(&vui, &mut r);
        assert!(p.group_finder_typing());
        p.group.invites.push(crate::group::Invite { id: 7, name: "Ann".into() });
        p.run_group_finder(&vui, &mut r);
        assert!(p.group_finder_owns(), "a note is being written");
        p.group_finder_key(crate::pointer::key::R2, true);
        p.run_group_finder(&vui, &mut r);
        p.run_group_finder(&vui, &mut r);
        assert_eq!(p.mode, 0);
    }

    /// The welcome comes to one alone who has stood still with nothing up, and once: kept, it
    /// is not due again. The controls: no finder, one on the list already, one in a group, or
    /// a window up, and it waits.
    #[test]
    fn the_welcome_comes_once() {
        let mut p = play();
        let (mut vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        let mut wait = |p: &mut super::Play| {
            for _ in 0..3 {
                vui.time += 4000;
                p.run_group_finder(&vui, &mut r);
            }
            p.group_finder.welcoming()
        };
        p.group_finder.welcome = Some(true); // as on an install that has not seen it
        p.loading.wait = None; // in the world
        assert!(crate::settings::finder_welcome_due() && !wait(&mut p), "no finder");
        p.session.group_finder = true;
        p.group_finder_data(&tests::standing(&Standing { may: true, looking: Some(true), ..Default::default() }));
        assert!(!wait(&mut p), "on the list");
        p.group_finder_data(&tests::standing(&Standing { may: true, ..Default::default() }));
        p.group.in_group = true;
        assert!(!wait(&mut p), "in a group");
        p.group.in_group = false;
        p.mode = 5;
        assert!(!wait(&mut p), "a window up");
        p.mode = 0;
        assert!(wait(&mut p) && p.group_finder_owns());
        assert!(!crate::settings::finder_welcome_due(), "kept as it comes");
        p.group_finder_key(crate::pointer::key::TRIANGLE, true);
        assert!(!wait(&mut p) && p.mode == 0, "Not now, and not again");
    }

    /// A group begun without an invitation: the roster after the server's word makes
    /// the group, and the leader leads. The control: without the word, as in CLIENT,
    /// it is dropped.
    #[test]
    fn a_group_begins_without_an_invitation() {
        let mut p = play();
        let names = ["Me".to_string(), "Ann".into()];
        p.group.roster(&[0x100, 7], &names, Some(0x100));
        assert_eq!(p.group.count(), 0);
        p.group_finder_data(&[1, 3]);
        p.group.roster(&[0x100, 7], &names, Some(0x100));
        assert!(p.group.count() == 2 && p.group.leader);
        p.group_finder_data(&[1, 3]);
        assert_eq!(p.group.count(), 2, "said again, the group stays");
        p.group_finder_data(&tests::standing(&Standing::default()));
        assert_eq!(p.group.count(), 2);
    }
}
