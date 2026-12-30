//! The guild list in play (`guildfinder.rs`): Community > Guild > Find a Guild in
//! the start menu while the server offers it (`Session::guild_list`), its asks
//! and its window (mode [`MODE`], the client's own), with the list as the server
//! last sent it. A child of `play`, for `Play`'s fields.

use super::Play;
use crate::guildfinder::{Finder, FinderUp, FinderWnd, MSG_GUILD_LIST, ask_list};

/// `VIWndGame`'s mode for the window: none of the game's (0-44), nor the
/// client's other windows'.
pub const MODE: i32 = 69;

/// The list, its window and the start menu's entry.
#[derive(Default)]
pub struct GuildList {
    pub data: Finder,
    wnd: FinderWnd,
    /// the window to open with the next HUD frame, which has the raster
    open: bool,
    keys: Vec<(i32, bool)>,
    /// the start menu's entry as last set (`guild_list_menu`)
    menu: Option<bool>,
}

impl Play {
    /// The mode is the guild list's.
    pub fn guild_list_owns(&self) -> bool {
        self.mode == MODE
    }

    /// Its edit box has the keys.
    pub fn guild_list_typing(&self) -> bool {
        self.guild_list.wnd.typing()
    }

    /// A key for the window, handled with the next HUD frame.
    pub fn guild_list_key(&mut self, key: i32, down: bool) {
        self.guild_list.keys.push((key, down));
    }

    /// A pointer at frame point `f` on the window: the keys to press.
    pub fn guild_list_point(&mut self, f: [f32; 2]) -> Vec<i32> {
        self.guild_list.wnd.point(f)
    }

    /// `DoAction`'s part: Community > Guild > Find a Guild asks the server for the
    /// list and opens the window, which waits for it. True when the message was
    /// its.
    pub(super) fn guild_list_action(&mut self, id: u32) -> bool {
        if id != MSG_GUILD_LIST {
            return false;
        }
        if self.session.guild_list {
            self.session.send(&ask_list());
            self.guild_list.data.waiting = true;
            self.guild_list_window();
        }
        true
    }

    fn guild_list_window(&mut self) {
        self.guild_list.open = true;
        self.guild_list.keys.clear();
        self.mode = MODE;
    }

    /// 0x7E7D: a part of the list, kept; one to show opens the window over play
    /// (the answer to /guilds typed).
    pub(super) fn guild_list_data(&mut self, data: &[u8]) {
        match self.guild_list.data.recv(data) {
            Some(true) if matches!(self.mode, 0 | MODE) => self.guild_list_window(),
            Some(_) => {}
            None => eprintln!("play: a guild list of {} bytes not read", data.len()),
        }
    }

    /// The start menu's Community > Guild > Find a Guild, there while the server
    /// offers the list (`Session::guild_list`).
    pub(super) fn guild_list_menu(&mut self) {
        let on = self.session.guild_list;
        if let Some(s) = self.start.as_mut()
            && self.guild_list.menu != Some(on)
        {
            s.set_guild_list(on);
            self.guild_list.menu = Some(on);
        }
    }

    /// The menus came again (a CLIENT image read): the entry is put in again.
    pub(super) fn guild_list_menu_again(&mut self) {
        self.guild_list.menu = None;
        self.guild_list_menu();
    }

    /// The window's open, keys and drawing, and what it asks; its close goes back
    /// to play.
    pub(super) fn run_guild_list(&mut self, vui: &vi::ui::Vui, r: &mut dyn vi::ui::Raster) {
        if std::mem::take(&mut self.guild_list.open) {
            self.guild_list.wnd.open(vui, r);
        }
        let now = vui.time;
        let mut ups = Vec::new();
        let mut cues = Vec::new();
        for (k, down) in std::mem::take(&mut self.guild_list.keys) {
            if self.mode != MODE {
                break;
            }
            ups.extend(self.guild_list.wnd.key(vui, r, &self.guild_list.data, k, down, now, &mut cues));
        }
        if self.mode == MODE {
            self.guild_list.wnd.draw(vui, r, &self.guild_list.data, now, &mut cues);
        }
        self.cues.extend(cues.into_iter().map(crate::sound::Cue::Ui));
        for up in ups {
            match up.ask() {
                Some(ask) => self.session.send(&ask),
                None => {
                    debug_assert_eq!(up, FinderUp::Close);
                    self.mode = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::{Player, Session};

    /// Play on a session nothing answers, recording what it sends.
    fn play() -> Play {
        struct Nowhere;
        impl net::session::Datagrams for Nowhere {
            fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
            fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> {
                None
            }
        }
        let mut s = Session::connect_with(Box::new(Nowhere), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        s.self_id = Some(0x100);
        s.record = Some(Vec::new());
        Play::new(s, Player::default(), Box::default())
    }

    /// The entry asks and opens the window, waiting; the list comes and is kept;
    /// the window's asks are sent and △ goes back to play. A list to show opens
    /// the window over play only. The controls: on a server that never offered
    /// it the entry does nothing, and another message is not its own.
    #[test]
    fn the_entry_asks_and_the_list_opens_over_play() {
        let mut p = play();
        assert!(p.guild_list_action(MSG_GUILD_LIST));
        assert_eq!((p.mode, p.session.record.as_deref()), (0, Some(&[][..])), "no offer: nothing");
        assert!(!p.guild_list_action(crate::record::MSG_RECORD));
        p.session.guild_list = true;
        assert!(p.guild_list_action(MSG_GUILD_LIST));
        assert!(p.guild_list_owns() && p.guild_list.data.waiting);
        assert_eq!(p.session.record.as_deref().map(|r| r.iter().map(|(_, d)| d.clone()).collect::<Vec<_>>()), Some(vec![ask_list()]));
        let data = crate::guildfinder::tests::part(1 | 2, &Default::default(), &[crate::guildfinder::tests::guild(3, "Beta", false)], &[]);
        p.guild_list_data(&data);
        assert!(!p.guild_list.data.waiting && p.guild_list.data.guilds.len() == 1);
        let (vui, mut r) = (crate::pointer::testing::vui(), crate::pointer::testing::NullRaster);
        p.guild_list_key(crate::pointer::key::CROSS, true);
        p.guild_list_key(crate::pointer::key::CROSS, false);
        p.guild_list_key(crate::pointer::key::CROSS, true);
        p.run_guild_list(&vui, &mut r);
        assert_eq!(p.session.record.as_deref().and_then(|r| r.last()).map(|(_, d)| d.clone()), FinderUp::Apply(3).ask(), "applied");
        p.guild_list_key(crate::pointer::key::TRIANGLE, true);
        p.run_guild_list(&vui, &mut r);
        assert_eq!(p.mode, 0, "△: back");
        let show = crate::guildfinder::tests::part(1 | 2 | 4, &Default::default(), &[], &[]);
        p.mode = 5;
        p.guild_list_data(&show);
        assert_eq!(p.mode, 5, "another window up: not opened over it");
        p.mode = 0;
        p.guild_list_data(&show);
        assert_eq!(p.mode, MODE, "over play");
    }
}
