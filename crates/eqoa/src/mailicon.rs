//! The HUD's mail icon (the server owner, 2026-12-25: "lets add a mail icon
//! to hud bottom right if player has mail"): the game's own red envelope
//! (UI.CSF's atlas entry 223) at the bottom right while the player has mail.
//! Not the game's: a PS2 keeps its screen.
//!
//! The server says (`OP_MAIL_STATUS`, go-eqoa-server's 0x7E89): a u8 version
//! 1, a u16 of the unread grams in the player's box and a u16 of those still
//! carrying tunar or an item it can take, read or not. The icon is up while
//! either is above 0. Sent at every world entry and keep restart and as the
//! box changes; a server that never sends it never shows the icon.
//!
//! Its piece (`hudlayout::Piece::Mail`), unplaced, is at the lowest free spot
//! of the right edge (`hudlayout::stack_mail`): over the chat box, the PC
//! interface's Settings and bars, and clear of the touch pad's discs. Move HUD
//! moves and sizes it as any piece, drawn there while the HUD moves whether or
//! not there is mail. A click on it in play is the world's.

use crate::hudlayout::{self, Beyond, Piece};
use render::ui::{Anchor, Vertical};
use vi::ui::{Raster, Vui};

/// The server's mail status.
pub const OP_MAIL_STATUS: u16 = 0x7E89;

/// The atlas entry drawn: the red envelope (222 beside it is a grey one).
const ENVELOPE: i32 = 223;
/// Its size in frame pixels: the entry's 19 by 16, and half again.
const SIZE: [i32; 2] = [29, 24];
/// Its shadow, this far right of it and down.
const SHADOW: i32 = 2;
/// How far in from the frame's right and bottom, unplaced.
const MARGIN: i32 = 6;

/// What the server said of the player's mail.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Status {
    pub unread: u16,
    pub waiting: u16,
}

impl Status {
    /// The server's message; one cut short or of another version is not taken.
    pub fn recv(&mut self, data: &[u8]) {
        if let [1, a, b, c, d, ..] = *data {
            *self = Status { unread: u16::from_le_bytes([a, b]), waiting: u16::from_le_bytes([c, d]) };
        }
    }

    pub fn has_mail(self) -> bool {
        self.unread > 0 || self.waiting > 0
    }
}

/// Where the piece (the envelope and its shadow) is drawn before it is moved:
/// the frame's bottom right.
pub fn natural() -> [i32; 4] {
    [640 - MARGIN - SIZE[0] - SHADOW, 448 - MARGIN - SIZE[1] - SHADOW, 640 - MARGIN, 448 - MARGIN]
}

/// The icon, at its place: a shadow for a bright ground, and the envelope.
pub fn draw(vui: &Vui, ui: &mut crate::ui::UiRaster) {
    let b = Beyond { side: ui.ui.side(), top: ui.ui.top() };
    hudlayout::stack_mail(natural(), b, &crate::touch::covered());
    ui.ui.anchor = Anchor::Right;
    ui.ui.vertical = Vertical::Bottom;
    let m = hudlayout::begin(ui.ui, Piece::Mail);
    let [x, y, ..] = natural();
    ui.blit(vi::ui::icon_id("black"), 0, [x + SHADOW, y + SHADOW], [0, 0], SIZE, 3, 0.45);
    let e = vui.entry(ENVELOPE);
    ui.stretch_blit(vui.entry_id(&e), e.flags, [x, y], SIZE, e.uv0, e.uv1, 3, 1.0);
    hudlayout::end(ui.ui, m);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// go-eqoa-server's bytes (`buildMailStatus`), the opcode taken off: the
    /// icon is up for an unread gram or a waiting parcel, out for neither, and
    /// a message cut short or of another version changes nothing.
    #[test]
    fn the_servers_status_says_whether_there_is_mail() {
        let mut s = Status::default();
        assert!(!s.has_mail(), "nothing said");
        s.recv(&[1, 2, 0, 0x2C, 1]);
        assert_eq!(s, Status { unread: 2, waiting: 300 });
        assert!(s.has_mail());
        for bad in [&[][..], &[1, 0, 0, 0], &[2, 0, 0, 0, 0]] {
            s.recv(bad);
            assert_eq!(s, Status { unread: 2, waiting: 300 }, "{bad:?}");
        }
        s.recv(&[1, 0, 0, 1, 0]);
        assert!(s.has_mail(), "read, its parcel waiting");
        s.recv(&[1, 1, 0, 0, 0]);
        assert!(s.has_mail(), "unread");
        s.recv(&[1, 0, 0, 0, 0]);
        assert!(!s.has_mail());
    }
}
