//! What the mod host keeps in the player's saved settings, apart from the build's own keys. It has the four
//! functions the saved settings call on their outside child (`extra`): `write`, `parse`, `migrate_defaults` and
//! `reset_test_client`. The host has no setting of its own in the client's file: a mod's toggle is saved with the
//! mod (`ui::toggles`), so `write` and `parse` have nothing of the host's to add and `toggle_key` is the one way a
//! build's older keys reach the toggles. A build with keys of its own attaches this file one level lower and calls
//! these from its own `write`, `parse`, `migrate_defaults` and `reset_test_client`.
#![allow(dead_code)]
use crate::settings::ClientOptions;

/// A saved key that stands for one of the mods' toggles: `table` lists the keys a build knows (key, the mod's
/// package, the toggle's id). An `on` or `off` value becomes that toggle's saved value unless one is already
/// stored for it; anything else, or a key the table does not list, is left alone.
pub(crate) fn toggle_key(table: &[(&str, &str, &str)], key: &str, value: &str) {
    #[cfg(desktop)]
    {
        let on = match value {
            "on" => true,
            "off" => false,
            _ => return,
        };
        if let Some((_, addon, id)) = table.iter().find(|(k, _, _)| *k == key) {
            if crate::modhost::ui::toggles::load_persisted_toggle(addon, id).is_none() {
                crate::modhost::ui::toggles::set_toggle(addon, id, on);
            }
        }
    }
    #[cfg(not(desktop))]
    let _ = (table, key, value);
}

/// The host's keys for the saved file: none (see the top of the file).
pub(crate) fn write(_c: &ClientOptions, _text: &mut String) {}

/// A key of the host's read from the saved file: none.
pub(crate) fn parse(_c: &mut ClientOptions, _key: &str, _value: &str) {}

/// The host's own default migration: none, so the build's (or the stock defaults) stand.
pub(crate) fn migrate_defaults() -> Option<ClientOptions> {
    None
}

/// Test fixtures represent a fresh install: what the host keeps in memory is cleared.
#[cfg(test)]
pub(crate) fn reset_test_client() {
    #[cfg(desktop)]
    {
        crate::modhost::ui::toggles::reset_in_memory();
        crate::modhost::controls::reset_in_memory();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The host adds nothing of its own to the saved file and migrates nothing. With no table, `toggle_key` leaves the toggles alone (the build's tests cover the table that lists a key).
    #[test]
    fn the_host_keeps_no_key_of_its_own_in_the_saved_file() {
        let (mut c, mut text) = (ClientOptions::default(), String::new());
        write(&c, &mut text);
        assert!(text.is_empty());
        parse(&mut c, "anything", "on");
        assert!(migrate_defaults().is_none());
        #[cfg(desktop)]
        {
            reset_test_client();
            toggle_key(&[], "legacy_key", "off");
            assert_eq!(crate::modhost::ui::toggles::load_persisted_toggle("legacy_pkg", "legacy_id"), None, "no table: left alone");
        }
    }
}
