//! Settings Transfer in the world (`acctsettings`; jibrish, 2026-12-07: "would
//! it be possible to give players the option to import UI settings between
//! clients / characters?", then "Build both"): each frame what the server said
//! of the account's settings (its offer, the list, asked for once after each
//! offer, a set asked for and a save's result) goes to the Options window's
//! rows; a row's ✕ is done here (a save, a set asked for, a code copied, the
//! paste box opened); and a set that came, or a code pasted, is put in place
//! (`settings::transfer::load`), the game's options read again with their
//! volumes and camera, and the window's Triangle made what was loaded.

use super::Play;
use crate::acctsettings::{self, Row};
use crate::options::OptionsUp;

/// The paste box's purpose (the client's own: 0x7EB8 is the opcode's) and
/// its title.
pub const PASTE_PURPOSE: u32 = 0x7EB8_0001;
const PASTE_TITLE: &str = "Paste a settings code";
/// What a Copy row says once its code is on the clipboard.
const COPIED: &str = "Copied to the clipboard";

impl Play {
    /// Each frame: the server's offer and list to the rows, the list asked
    /// for once after each offer; each result said on its row; the set Load
    /// from Account asked for put in place when it comes. A server that never
    /// offers it leaves all of it as it started, and is asked nothing.
    pub(super) fn account_settings_frame(&mut self) {
        let offer = self.session.account_settings;
        self.options_wnd.transfer.in_world = true;
        self.options_wnd.transfer.offered = offer.is_some();
        if std::mem::take(&mut self.session.account_list_due) {
            self.session.ask_account_sets();
        }
        if let Some(list) = self.session.account_list.take() {
            self.options_wnd.transfer.set_list(list);
        }
        for r in std::mem::take(&mut self.session.account_results) {
            eprintln!("acctsettings: the server's answer to sub-op {} for {:?}: status {}", r.op, r.name, r.status);
            let row = if r.op == net::session::ACCOUNT_SETTINGS_DELETE { Row::Load } else { Row::Save };
            self.options_wnd.transfer.said = Some((row, acctsettings::result_text(&r, offer.map_or(0, |o| o.sets))));
        }
        for (name, set) in std::mem::take(&mut self.session.account_sets_got) {
            if self.acct.loading.as_deref() != Some(name.as_str()) {
                continue;
            }
            self.acct.loading = None;
            let what = acctsettings::set_label(&name);
            let said = if set.is_empty() {
                // let go since the list came: the list again
                self.session.ask_account_sets();
                format!("No {} set now", acctsettings::set_label(&name))
            } else {
                match crate::settings::transfer::load(&set, false) {
                    Ok(l) => {
                        self.settings_loaded(&l);
                        format!("Loaded {what}")
                    }
                    Err(e) => e.to_string(),
                }
            };
            self.options_wnd.transfer.said = Some((Row::Load, said));
        }
    }

    /// A Settings Transfer row's ✕, as the Options window asked
    /// (`OptionsUp::Transfer`): this device's set saved under its kind's
    /// name, the set picked asked for, the code copied, or the paste box
    /// opened over the window.
    pub(super) fn account_settings_up(&mut self, row: Row) {
        match row {
            Row::Save => {
                let Some(offer) = self.session.account_settings else { return };
                let device = acctsettings::Device::here();
                let set = crate::settings::transfer::build(&self.options, crate::settings::transfer::Kind::Account);
                let said = if set.len() > offer.most {
                    format!("Too big to save ({} KB)", set.len().div_ceil(1024))
                } else if self.session.save_account_set(device.name(), &set) {
                    eprintln!("acctsettings: {} bytes saved as {:?}", set.len(), device.name());
                    "Saving...".to_string()
                } else {
                    acctsettings::NOT_HERE.to_string()
                };
                self.options_wnd.transfer.said = Some((Row::Save, said));
            }
            Row::Load => {
                let Some(name) = self.options_wnd.transfer.picked().map(|s| s.name.clone()) else { return };
                if self.session.get_account_set(&name) {
                    self.acct.loading = Some(name);
                } else {
                    self.options_wnd.transfer.said = Some((Row::Load, acctsettings::NOT_HERE.to_string()));
                }
            }
            Row::Copy | Row::CopyUi | Row::CopyKeys => {
                let Some(kind) = row.code_kind() else { return };
                let set = crate::settings::transfer::build(&self.options, kind);
                let said = if set.len() > acctsettings::SET_MOST { "Too big for a code" } else { copy_code(acctsettings::code(&set)) };
                eprintln!("acctsettings: a {kind:?} code of {} bytes: {said}", set.len());
                self.options_wnd.transfer.said = Some((row, said.to_string()));
            }
            Row::Paste => {
                self.options_wnd.transfer.said = None;
                self.open_edit(PASTE_PURPOSE, acctsettings::CODE_BOX, -1, false);
                self.edit.title = crate::ui::wide(PASTE_TITLE);
            }
        }
    }

    /// The paste box's Enter (`done`) or Escape: back to the Options window
    /// where it was opened, a code that reads put in place and said; one
    /// that does not changes nothing and says so; an empty Enter nothing.
    /// False for another box's purpose.
    pub(super) fn paste_code_done(&mut self, purpose: u32, done: bool) -> bool {
        if purpose != PASTE_PURPOSE {
            return false;
        }
        let text = String::from_utf16_lossy(&std::mem::take(&mut self.edit.text));
        self.edit.title.clear();
        self.mode = 34;
        if done && !text.trim().is_empty() {
            let said = match acctsettings::from_code(&text).and_then(|set| crate::settings::transfer::load(&set, true)) {
                Ok(l) => {
                    self.settings_loaded(&l);
                    "Code loaded".to_string()
                }
                Err(e) => e.to_string(),
            };
            self.options_wnd.transfer.said = Some((Row::Paste, said));
        }
        true
    }

    /// A set put in place: the game's options read again as at the world's
    /// entry, their volumes, output and camera applied, and the Options
    /// window's Triangle made them.
    fn settings_loaded(&mut self, l: &crate::settings::transfer::Loaded) {
        eprintln!("acctsettings: loaded {:?}; not read: {:?}", l.kept, l.unread);
        self.options = crate::settings::game_options();
        self.sound_ops.push(OptionsUp::Volume(0, self.options.fx_volume));
        self.sound_ops.push(OptionsUp::Volume(1, self.options.music_volume));
        self.sound_ops.push(OptionsUp::Output(self.options.stereo != 0));
        self.apply_camera = true;
        self.options_wnd.loaded(&self.options);
    }
}

/// The code on the clipboard: what to say. Natively the system's
/// (`clipboard`).
#[cfg(all(not(test), any(target_os = "linux", target_os = "macos", windows)))]
fn copy_code(code: String) -> &'static str {
    crate::clipboard::copy(code);
    COPIED
}

/// In a page, the browser's (`window.eqoaCopyText`, web/main.js).
#[cfg(all(not(test), target_arch = "wasm32"))]
fn copy_code(code: String) -> &'static str {
    if crate::web::copy_text(&code) { COPIED } else { "No clipboard here" }
}

/// Android has no clipboard of the game's (`clipboard`).
#[cfg(all(not(test), not(any(target_os = "linux", target_os = "macos", windows, target_arch = "wasm32"))))]
fn copy_code(_code: String) -> &'static str {
    "Use Save to Account"
}

#[cfg(test)]
thread_local! {
    /// The tests' clipboard: never the system's.
    static COPIED_CODE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn copy_code(code: String) -> &'static str {
    COPIED_CODE.with(|c| *c.borrow_mut() = Some(code));
    COPIED
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::{AccountSet, AccountSetResult, AccountSettingsOffer, Player, Session};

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
        Play::new(s, Player::default(), Default::default())
    }

    /// What the session sent of 0x7EB8 since the last look.
    fn sent(p: &mut Play) -> Vec<Vec<u8>> {
        let r = p.session.record.replace(Vec::new()).unwrap_or_default();
        r.into_iter().map(|(_, m)| m).filter(|m| m.len() >= 2 && m[..2] == [0xB8, 0x7E]).collect()
    }

    fn said(p: &Play, row: Row) -> Option<String> {
        p.options_wnd.transfer.said.as_ref().filter(|s| s.0 == row).map(|s| s.1.clone())
    }

    /// A server that makes no offer (a PS2's, the reference server's: the
    /// control) is asked nothing, whatever a row asks. With the offer the
    /// list is asked for once; Save sends this device's set under "pad"
    /// (the game's options as they are now in it), its result and the list
    /// go to the rows; Load asks for the set picked and puts it in place when
    /// it comes (a set not asked for left), the options read again with their
    /// volumes and camera, and a set of nothing asks for the list again.
    #[test]
    fn the_account_keeps_a_set_and_gives_it_back() {
        crate::settings::testing::reset(false);
        let mut p = play();
        sent(&mut p);
        for _ in 0..3 {
            p.account_settings_frame();
        }
        for row in [Row::Save, Row::Load] {
            p.account_settings_up(row);
        }
        assert!(sent(&mut p).is_empty(), "the control: nothing to a server that made no offer");
        assert!(!p.options_wnd.transfer.offered && p.options_wnd.transfer.in_world);
        // the offer: the list asked for once
        p.session.account_settings = Some(AccountSettingsOffer { version: 1, most: 12_000, sets: 4 });
        p.session.account_list_due = true;
        p.account_settings_frame();
        p.account_settings_frame();
        assert_eq!(sent(&mut p), [vec![0xB8, 0x7E, 1]], "the list, once");
        assert!(p.options_wnd.transfer.offered);
        // a save
        p.options.battle = 6;
        p.account_settings_up(Row::Save);
        let m = sent(&mut p);
        assert_eq!((m.len(), &m[0][..7]), (1, &[0xB8, 0x7E, 3, 3, b'p', b'a', b'd'][..]), "saved as pad");
        let n = u32::from_le_bytes(m[0][7..11].try_into().unwrap()) as usize;
        let set = m[0][11..].to_vec();
        assert_eq!(n, set.len());
        let entries = acctsettings::unpack(&set).unwrap();
        assert_eq!(entries[0].0, "game");
        assert_eq!(crate::options::GameOptions::from_card(&entries[0].1).map(|o| o.battle), Some(6), "the options as they are now");
        assert_eq!(said(&p, Row::Save).as_deref(), Some("Saving..."));
        p.session.account_results.push(AccountSetResult { op: 3, name: "pad".into(), status: AccountSetResult::DONE });
        p.session.account_list = Some(vec![AccountSet { name: "pad".into(), bytes: n as u32, saved_at: 1_796_601_600 }]);
        p.account_settings_frame();
        assert_eq!(said(&p, Row::Save).as_deref(), Some("Saved as Controller"));
        assert_eq!(p.options_wnd.transfer.picked().map(|s| s.name.as_str()), Some("pad"));
        // a load
        p.options.battle = 1;
        p.sound_ops.clear();
        p.account_settings_up(Row::Load);
        assert_eq!(sent(&mut p), [vec![0xB8, 0x7E, 2, 3, b'p', b'a', b'd']]);
        p.session.account_sets_got.push(("touch".into(), set.clone()));
        p.account_settings_frame();
        assert_eq!(p.options.battle, 1, "a set not asked for is left");
        p.session.account_sets_got.push(("pad".into(), set.clone()));
        p.account_settings_frame();
        assert_eq!(p.options.battle, 6, "put in place");
        assert!(said(&p, Row::Load).is_some_and(|s| s == "Loaded Controller"), "{:?}", said(&p, Row::Load));
        assert!(p.sound_ops.contains(&OptionsUp::Volume(0, p.options.fx_volume)) && p.apply_camera, "the volumes and the camera applied");
        // a set let go since the list: nothing changes, the list again
        p.account_settings_up(Row::Load);
        sent(&mut p);
        p.session.account_sets_got.push(("pad".into(), Vec::new()));
        p.account_settings_frame();
        assert_eq!(said(&p, Row::Load).as_deref(), Some("No Controller set now"));
        assert_eq!(sent(&mut p), [vec![0xB8, 0x7E, 1]]);
        crate::settings::testing::reset(false);
    }

    /// Copy Settings Code puts this device's set on the clipboard as a code
    /// (the tests' clipboard), and Paste Settings Code's box, on any server,
    /// loads one: the options as they were copied, back on the Options
    /// window with what happened said. A text that is not a code changes
    /// nothing and says so (the control); Escape and an empty Enter nothing.
    #[test]
    fn a_code_copied_and_pasted() {
        crate::settings::testing::reset(false);
        let mut p = play();
        p.account_settings_frame();
        p.options.battle = 3;
        p.account_settings_up(Row::Copy);
        let code = COPIED_CODE.with(|c| c.borrow_mut().take()).expect("a code");
        assert!(code.starts_with(acctsettings::CODE_PREFIX));
        assert_eq!(said(&p, Row::Copy).as_deref(), Some(COPIED));
        assert!(sent(&mut p).is_empty(), "nothing sent");
        // each copy row its own code: the options, the UI, the keys
        for (row, first) in [(Row::Copy, "game"), (Row::CopyUi, "interface"), (Row::CopyKeys, "keys")] {
            p.account_settings_up(row);
            let c = COPIED_CODE.with(|c| c.borrow_mut().take()).expect("a code");
            let entries = acctsettings::unpack(&acctsettings::from_code(&c).unwrap()).unwrap();
            assert_eq!(entries[0].0, first, "{row:?}");
            assert!(row == Row::CopyKeys || entries.iter().all(|(n, _)| n != "keys"), "{row:?}: no keys");
            assert_eq!(said(&p, row).as_deref(), Some(COPIED));
        }
        let paste = |p: &mut Play, text: &str, done: bool| {
            p.mode = 34;
            p.account_settings_up(Row::Paste);
            assert_eq!((p.mode, p.edit.purpose), (2, PASTE_PURPOSE), "the paste box");
            assert_eq!(String::from_utf16_lossy(&p.edit.title), PASTE_TITLE);
            assert_eq!(p.edit.paste(text, 0), text.chars().count(), "the box takes it whole");
            if done {
                p.edit_done(PASTE_PURPOSE);
            } else {
                assert!(p.paste_code_done(PASTE_PURPOSE, false));
            }
            assert_eq!((p.mode, p.edit.title.is_empty()), (34, true), "back on the options");
        };
        p.options.battle = 8;
        paste(&mut p, "hello there", true);
        assert_eq!((p.options.battle, said(&p, Row::Paste).as_deref()), (8, Some(acctsettings::NOT_A_CODE)), "the control: not a code");
        paste(&mut p, &code, false);
        assert_eq!(p.options.battle, 8, "Escape: nothing");
        paste(&mut p, &code, true);
        assert_eq!((p.options.battle, said(&p, Row::Paste).as_deref()), (3, Some("Code loaded")));
        crate::settings::testing::reset(false);
    }
}
