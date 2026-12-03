//! What the mod host keeps in the player's saved settings, apart from the build's own keys. It has the four
//! functions the saved settings call on their outside child (`extra`): `write`, `parse`, `migrate_defaults` and
//! `reset_test_client`. The host has no setting of its own in the client's file: a mod's toggle is saved with the
//! mod (`ui::toggles`), so `write` and `parse` have nothing of the host's to add. A build with keys of its own attaches this file one level lower and calls
//! these from its own `write`, `parse`, `migrate_defaults` and `reset_test_client`.
#![allow(dead_code)]
use crate::settings::ClientOptions;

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

    /// The host adds nothing of its own to the saved file and migrates nothing.
    #[test]
    fn the_host_keeps_no_key_of_its_own_in_the_saved_file() {
        let (mut c, mut text) = (ClientOptions::default(), String::new());
        write(&c, &mut text);
        assert!(text.is_empty());
        parse(&mut c, "anything", "on");
        assert!(migrate_defaults().is_none());
    }
}
