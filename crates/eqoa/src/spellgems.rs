//! Rearrange the horizontal PC spell bars with the mouse.

use super::Play;
use crate::hudlayout::{self, Beyond, Piece};
use crate::mouse::Click;
use crate::spellbook::AbilityTip;
use net::dump::Ability;
use hudlayout::Edge;
use render::ui::{Anchor, Vertical, frame_from_window};
use vi::ui::Vui;

const PICKUP_MS: u32 = 2000;
const REPLY_MS: u32 = 3000;

#[derive(Clone, Copy)]
enum Left {
    Hold { slot: i64, id: i64, since: u32 },
    /// a macro gem (`macrogems`) held down: a click runs it, two seconds
    /// pick it up
    Macro { slot: i64, since: u32 },
    Background([f32; 2]),
    Taken,
}

#[derive(Clone, Copy)]
enum After {
    Removed { destination: Option<i64> },
    Placed,
    Returned,
}

#[derive(Clone, Copy)]
struct Change {
    id: i64,
    index: i64,
    slot: i64,
    sent: u32,
    after: After,
}

struct Swap {
    slot: i64,
    placed: i64,
}

struct Carried {
    id: i64,
    origin: i64,
    swaps: Vec<Swap>,
    returning: bool,
}

impl Carried {
    fn new(id: i64, origin: i64) -> Self {
        Self { id, origin, swaps: Vec::new(), returning: false }
    }
}

#[derive(Default)]
pub(super) struct SpellGems {
    left: Option<Left>,
    cursor: Option<[f32; 2]>,
    carried: Option<Carried>,
    change: Option<Change>,
}

impl Play {
    fn spell_gems_active(&self) -> bool {
        self.mode == 0 && crate::binds::pc_shortcuts() && self.hud_menus.stacked
            && self.typing.is_none() && !self.search.open && !self.map.open
            && !self.loading.up() && !crate::hideui::hidden() && !self.hud_moving()
    }

    fn pc_gem_at(&self, at: [f32; 2], size: (u32, u32)) -> Option<i64> {
        let frame = frame_from_window(size, at);
        let bar = hudlayout::local_point(Piece::SpellBars, frame, Beyond::of(size));
        let slot = self.hud_menus.pc_slot_at(bar)?;
        (slot < i64::from(self.pc_slot_capacity()?)).then_some(slot)
    }

    pub(super) fn gem_in_slot(&self, slot: i64) -> Option<&Ability> {
        self.abilities.values().find(|a| a.valid != 0 && a.slot == slot)
    }

    pub(super) fn carried_gem(&self) -> Option<i64> {
        self.pc_gems.carried.as_ref().filter(|_| crate::binds::pc_shortcuts()).map(|gem| gem.id)
    }

    /// A gem press owns its release too. A carried gem is placed on a new
    /// slot press, so letting go after pickup leaves it on the pointer.
    pub fn spell_gem_press(&mut self, at: [f32; 2], size: (u32, u32), now: u32) -> bool {
        if !self.spell_gems_active() {
            return false;
        }
        let slot = self.pc_gem_at(at, size);
        let left = if self.pc_gems.carried.is_some() {
            if let Some(slot) = slot {
                if self.pc_gems.change.is_none() {
                    self.finish_gem(Some(slot));
                }
                Left::Taken
            } else {
                Left::Background(at)
            }
        } else if self.macro_gems.held.is_some() {
            // a macro gem held (`macrogems`): put on the slot pressed
            match slot {
                Some(slot) => {
                    self.place_macro(slot);
                    Left::Taken
                }
                None => Left::Background(at),
            }
        } else {
            let Some(slot) = slot else { return false };
            match self.gem_in_slot(slot).map(|a| a.id) {
                Some(id) => Left::Hold { slot, id, since: now },
                None if self.macro_gems.get(slot).is_some() => Left::Macro { slot, since: now },
                None => return false,
            }
        };
        self.pc_gems.left = Some(left);
        self.pc_gems.cursor = Some(at);
        self.keyboard = true;
        self.touched = false;
        true
    }

    pub fn spell_gem_release(&mut self, at: [f32; 2], size: (u32, u32), now: u32, view: Option<glam::Mat4>) -> bool {
        if self.pc_gems.left.is_none() {
            return false;
        }
        self.gem_pointer(Some(at), size);
        self.spell_gem_frame(now);
        match self.pc_gems.left.take() {
            Some(Left::Hold { .. } | Left::Macro { .. }) => {
                self.point(Click::Target(at[0] as f64, at[1] as f64), size, false);
            }
            Some(Left::Background(pressed)) if self.spell_gems_active() => {
                if let Some(view) = view && self.empty_gem_space(pressed, size, view) {
                    // a macro gem held: back to its slot, or let go
                    if !self.macro_let_go(true) {
                        self.return_gem();
                    }
                }
            }
            _ => {}
        }
        true
    }

    pub(super) fn gem_pointer(&mut self, at: Option<[f32; 2]>, size: (u32, u32)) {
        self.pc_gems.cursor = at;
        let moved = match self.pc_gems.left {
            Some(Left::Hold { slot, .. } | Left::Macro { slot, .. }) => at.and_then(|p| self.pc_gem_at(p, size)) != Some(slot),
            Some(Left::Background([x, y])) => at.is_none_or(|[px, py]|
                f64::from(px - x).hypot(f64::from(py - y)) > crate::mouse::SLOP),
            _ => false,
        };
        if moved {
            self.pc_gems.left = Some(Left::Taken);
        }
    }

    pub fn spell_gem_leave(&mut self) {
        self.pc_gems.left = None;
        self.pc_gems.cursor = None;
    }

    /// The right button pressed while a gem press holds the left: the two
    /// are the mouse's run, not a cast or a pickup. The left's press is given
    /// back to the mouse (true) and its release is no longer the gem's.
    pub fn spell_gem_handoff(&mut self) -> bool {
        self.pc_gems.left.take().is_some()
    }

    pub fn spell_gem_right(&mut self, at: (f64, f64), size: (u32, u32), view: glam::Mat4) -> bool {
        // a macro gem held (`macrogems`): a right click off the bars takes it
        // off (one from the quick chat let go)
        if self.macro_gems.held.is_some() && self.spell_gems_active() {
            if self.empty_gem_space([at.0 as f32, at.1 as f32], size, view) {
                self.macro_let_go(false);
            }
            return true;
        }
        if self.pc_gems.carried.is_none() || !self.spell_gems_active() {
            return false;
        }
        if self.pc_gems.change.is_none() && self.empty_gem_space([at.0 as f32, at.1 as f32], size, view) {
            self.finish_gem(None);
        }
        true
    }

    fn empty_gem_space(&self, at: [f32; 2], size: (u32, u32), view: glam::Mat4) -> bool {
        let frame = frame_from_window(size, at);
        let over_hud = hudlayout::drawn_all().iter().any(|&(p, [x0, y0, x1, y1])| !p.clicks_through() &&
            frame[0] >= x0 && frame[0] < x1 && frame[1] >= y0 && frame[1] < y1);
        !over_hud && !self.links.covers(frame)
            && !self.raid.ready.covers(frame)
            && !self.rolls_cover(at, size)
            && self.creature_at((at[0] as f64, at[1] as f64), size, view).is_none()
    }

    fn return_gem(&mut self) {
        let Some(gem) = self.pc_gems.carried.as_mut() else { return };
        gem.returning = true;
        if self.pc_gems.change.is_none() {
            self.return_next_gem();
        }
    }

    fn gem_returning(&self) -> bool {
        self.pc_gems.carried.as_ref().is_some_and(|gem| gem.returning)
    }

    /// Put the displaced gem back first. This displaces the gem that replaced
    /// it, which can then undo the preceding placement.
    fn return_next_gem(&mut self) {
        let Some(gem) = self.pc_gems.carried.as_ref() else { return };
        let id = gem.id;
        let (slot, expected) = gem.swaps.last().map_or((gem.origin, None), |swap| (swap.slot, Some(swap.placed)));
        let occupant = self.gem_in_slot(slot).map(|a| a.id);
        if expected.is_none() && occupant == Some(id) {
            self.pc_gems.carried = None;
            return;
        }
        let Some(a) = self.abilities.get(&id).filter(|_| occupant == expected) else {
            self.interrupt_gem_return();
            return;
        };
        let (next_slot, after) = if a.valid == 0 {
            (slot, After::Returned)
        } else {
            // A placement already sent before cancellation can still succeed.
            (a.slot, After::Removed { destination: Some(slot) })
        };
        self.request_gem_change(id, next_slot, after);
    }

    fn interrupt_gem_return(&mut self) {
        if let Some(gem) = self.pc_gems.carried.as_mut() {
            gem.returning = false;
        }
        self.add_chat("The spell bar changed while the gem was being returned.".into(), [1.0, 0.25, 0.25, 1.0]);
    }

    fn gem_returned(&mut self, slot: i64, displaced: Option<i64>) {
        let Some(gem) = self.pc_gems.carried.as_mut() else { return };
        let expected = gem.swaps.pop().map(|swap| swap.placed);
        match displaced {
            Some(id) if displaced == expected => {
                gem.id = id;
                self.return_next_gem();
            }
            Some(id) => {
                *gem = Carried::new(id, slot);
                self.interrupt_gem_return();
            }
            None => {
                self.pc_gems.carried = None;
                if expected.is_some() {
                    self.interrupt_gem_return();
                }
            }
        }
    }

    pub(super) fn spell_gem_frame(&mut self, now: u32) {
        if self.pc_gems.change.is_some_and(|c| now.wrapping_sub(c.sent) >= REPLY_MS) {
            self.pc_gems.change = None;
            if let Some(gem) = self.pc_gems.carried.as_mut() {
                gem.returning = false;
            }
            self.add_chat("The server has not confirmed the spell gem change.".into(), [1.0, 0.25, 0.25, 1.0]);
        }
        if self.pc_gems.carried.as_ref().is_some_and(|gem| !self.abilities.contains_key(&gem.id)) {
            self.pc_gems.carried = None;
        }
        if let Some(Left::Hold { slot, id, since }) = self.pc_gems.left {
            if !self.spell_gems_active() || self.gem_in_slot(slot).is_none_or(|a| a.id != id) {
                self.pc_gems.left = Some(Left::Taken);
            } else if now.wrapping_sub(since) >= PICKUP_MS {
                self.pc_gems.left = Some(Left::Taken);
                self.pc_gems.carried = Some(Carried::new(id, slot));
            }
        }
        if let Some(Left::Macro { slot, since }) = self.pc_gems.left {
            if !self.spell_gems_active() || self.macro_gems.get(slot).is_none() {
                self.pc_gems.left = Some(Left::Taken);
            } else if now.wrapping_sub(since) >= PICKUP_MS {
                self.pc_gems.left = Some(Left::Taken);
                self.pick_up_macro(slot);
            }
        }
    }

    fn finish_gem(&mut self, destination: Option<i64>) {
        let Some(a) = self.pc_gems.carried.as_ref().and_then(|gem| self.abilities.get(&gem.id)) else { return };
        if a.valid == 0 {
            self.place_gem(a.id, destination);
        } else if Some(a.slot) == destination {
            // Putting the gem back reveals its original slot.
            self.pc_gems.carried = None;
        } else {
            self.request_gem_change(a.id, a.slot, After::Removed { destination });
        }
    }

    fn place_gem(&mut self, id: i64, destination: Option<i64>) {
        if let Some(slot) = destination {
            self.request_gem_change(id, slot, After::Placed);
        } else {
            self.pc_gems.carried = None;
        }
    }

    fn request_gem_change(&mut self, id: i64, slot: i64, after: After) {
        let Some(a) = self.abilities.get(&id) else { return };
        let index = a.display_index;
        self.pc_gems.change = Some(Change { id, index, slot, after, sent: self.session.now() });
        self.send_memorize(index, slot);
    }

    /// Each 0x0033 toggles the spell and clears the destination. Wait for the
    /// source to come off before sending a move's second toggle.
    pub(super) fn spell_gem_acknowledged(&mut self, index: i64, slot: i64, displaced: Option<i64>) {
        let Some(c) = self.pc_gems.change.filter(|c| (c.index, c.slot) == (index, slot)) else {
            // The book can memorize a carried spell while its window is open.
            if self.pc_gems.carried.as_ref().and_then(|gem| self.abilities.get(&gem.id)).is_some_and(|a|
                a.display_index == index && a.valid != 0)
            {
                self.pc_gems.carried = None;
            }
            return;
        };
        self.pc_gems.change = None;
        let valid = self.abilities.get(&c.id).filter(|a| a.display_index == index && a.slot == slot).map(|a| a.valid != 0);
        match (c.after, valid) {
            (After::Removed { destination: Some(_) }, Some(false)) if self.gem_returning() => self.return_next_gem(),
            (After::Removed { destination }, Some(false)) => self.place_gem(c.id, destination),
            (After::Placed, Some(true)) => {
                if let Some(gem) = self.pc_gems.carried.as_mut() && let Some(id) = displaced {
                    gem.id = id;
                    gem.swaps.push(Swap { slot, placed: c.id });
                } else if !self.gem_returning() {
                    self.pc_gems.carried = None;
                }
                if self.gem_returning() {
                    self.return_next_gem();
                }
            }
            (After::Returned, Some(true)) => self.gem_returned(slot, displaced),
            _ if self.gem_returning() => self.interrupt_gem_return(),
            _ => {}
        }
    }

    /// The piece the spells are in: the stacked bars, or the Controller's
    /// quick menus.
    fn spells_piece(&self) -> Piece {
        if self.hud_menus.stacked { Piece::SpellBars } else { Piece::QuickMenus }
    }

    /// The spell gem the mouse rests on, and where, in either interface.
    fn described_gem(&self, size: (u32, u32)) -> Option<(&Ability, [f32; 2])> {
        if self.touched || self.mode != 0 || self.typing.is_some() || self.search.open || self.map.open
            || self.loading.up() || crate::hideui::hidden() || self.hud_moving()
        {
            return None;
        }
        let at = self.pc_gems.cursor?;
        if crate::binds::pc_shortcuts() {
            if !self.spell_gems_active() || self.pc_gems.left.is_some() || self.carried_gem().is_some() || self.macro_gems.held.is_some() {
                return None;
            }
            return Some((self.pc_gem_at(at, size).and_then(|slot| self.gem_in_slot(slot))?, at));
        }
        let p = hudlayout::local_point(self.spells_piece(), frame_from_window(size, at), Beyond::of(size));
        Some((self.abilities.get(&self.hud_menus.ability_at(p)?)?, at))
    }

    /// A key or a pad's button in the Controller interface puts the tooltip
    /// away until the mouse moves: the pointer may be left lying on a gem.
    pub(super) fn gem_tooltip_away(&mut self) {
        if !crate::binds::pc_shortcuts() {
            self.pc_gems.cursor = None;
        }
    }

    /// The spell gem the mouse rests on, described by it (petition 7142:
    /// "tooltips on spells when hovering over them on spellbar so i dont have
    /// to open ability tab"): none while one is pressed or held, nor after a
    /// finger. Over or under the whole bar, not only the gem's row, or where
    /// the player placed it (`Piece::SpellTooltip`).
    pub(super) fn draw_gem_tooltip(&self, vui: &Vui, r: &mut crate::ui::UiRaster<'_>, size: (u32, u32)) {
        let Some((gem, at)) = self.described_gem(size) else { return };
        let tip = AbilityTip::of(vui, r, gem);
        let [x, y] = frame_from_window(size, at);
        let [top, foot] = hudlayout::drawn(self.spells_piece()).map_or([y - 24.0, y + 24.0], |[_, y0, _, y1]| [y0, y1]);
        draw_tip(vui, r, &tip, [x - 18.0, top, 36.0, foot - top], Beyond::of(size));
    }

    /// Move HUD's sample of the tooltip, noted as its piece (before
    /// `hudlayout::frame_end`): where one for the bar's middle goes, or where
    /// it was placed.
    pub(super) fn draw_gem_tooltip_sample(&self, vui: &Vui, r: &mut crate::ui::UiRaster<'_>, size: (u32, u32)) {
        let b = Beyond::of(size);
        let tip = AbilityTip::sample(vui, r);
        let [x0, y0, x1, y1] = hudlayout::drawn(self.spells_piece()).unwrap_or([320.0, 224.0, 320.0, 224.0]);
        let rect = draw_tip(vui, r, &tip, [x0, y0, x1 - x0, y1 - y0], b);
        hudlayout::note(Piece::SpellTooltip, rect, [rect[0] + b.side, rect[1] + b.top]);
    }

    pub(super) fn draw_cursor_gem(&self, vui: &Vui, r: &mut crate::ui::UiRaster<'_>, size: (u32, u32)) {
        // a macro gem held (`macrogems`): by the pointer, as a carried gem
        if let Some(held) = self.macro_gems.held.as_ref() {
            let Some(at) = self.pc_gems.cursor.filter(|_| self.spell_gems_active()) else { return };
            let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
            (r.ui.anchor, r.ui.vertical) = (Anchor::Middle, Vertical::Middle);
            crate::hudmenu::draw_cursor_macro(vui, r, &crate::macroicon::Plate::of(&held.gem), frame_from_window(size, at), Beyond::of(size).screen());
            (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
            return;
        }
        if self.gem_returning() || self.pc_gems.change.is_some_and(|c| matches!(c.after, After::Removed { destination: None })) {
            return;
        }
        let Some(gem) = self.carried_gem().and_then(|id| self.abilities.get(&id)) else { return };
        let Some(at) = self.pc_gems.cursor.filter(|_| self.spell_gems_active()) else { return };
        let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
        (r.ui.anchor, r.ui.vertical) = (Anchor::Middle, Vertical::Middle);
        crate::hudmenu::draw_cursor_gem(vui, r, gem, frame_from_window(size, at), Beyond::of(size).screen());
        (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
    }
}

/// Where a tooltip of `size` goes on screen `b`: by `cell` (x, y, w, h: under
/// it, else over it), or where the player put Move HUD's `sample`. A placed
/// one keeps the sample's edge that is nearest the screen's side, so a long
/// description put at the bottom grows up and one at the right grows left.
fn tip_rect(size: [f32; 2], sample: [f32; 2], cell: [f32; 4], b: Beyond) -> [f32; 4] {
    let screen = b.screen();
    let [left, top] = [screen[0], screen[1]];
    let [x, y] = match hudlayout::layout().get(Piece::SpellTooltip) {
        None => crate::buffwnd::info_at(cell, size.map(|v| v.ceil() as i32), screen.map(|v| v as i32)).map(|v| v as f32),
        Some(place) => {
            let shift = place.shift(Piece::SpellTooltip, b);
            let [dx, dy] = hudlayout::clamp(shift, [left, top, left + sample[0], top + sample[1]], b);
            let spare = [sample[0] - size[0], sample[1] - size[1]];
            let grown = [
                dx + match place.h { Edge::Start => 0.0, Edge::Middle => spare[0] / 2.0, Edge::End => spare[0] },
                dy + if place.v == Edge::End { spare[1] } else { 0.0 },
            ];
            let [dx, dy] = hudlayout::clamp(grown, [left, top, left + size[0], top + size[1]], b);
            [left + dx, top + dy]
        }
    };
    [x, y, x + size[0], y + size[1]]
}

/// `tip` drawn at `tip_rect`'s place and the piece's size (the whole box, its
/// text too), over the whole screen: the rectangle it covers.
fn draw_tip(vui: &Vui, r: &mut crate::ui::UiRaster<'_>, tip: &AbilityTip, cell: [f32; 4], b: Beyond) -> [f32; 4] {
    let factor = f32::from(hudlayout::piece_scale_percent(Piece::SpellTooltip)) / 100.0;
    let sized = |t: &AbilityTip| t.size.map(|v| v as f32 * factor);
    let rect = tip_rect(sized(tip), sized(&AbilityTip::sample(vui, r)), cell, b);
    let (anchor, vertical) = (r.ui.anchor, r.ui.vertical);
    (r.ui.anchor, r.ui.vertical) = (Anchor::Middle, Vertical::Middle);
    let from = r.ui.quads.len();
    let at = [rect[0].round(), rect[1].round()];
    tip.draw(vui, r, at.map(|v| v as i32));
    let grow = render::ui::HudScale { origin: at, factor };
    for q in &mut r.ui.quads[from..] {
        grow.quad(q);
        q.clip = Some(render::ui::WHOLE);
    }
    (r.ui.anchor, r.ui.vertical) = (anchor, vertical);
    [at[0], at[1], at[0] + rect[2] - rect[0], at[1] + rect[3] - rect[1]]
}

#[cfg(test)]
mod tests {
    use super::*;
    use net::session::{Datagrams, Player, Session};
    use render::ui::window_from_frame;

    const SIZE: (u32, u32) = (1280, 720);

    struct Offline;
    impl Datagrams for Offline {
        fn send_to(&mut self, _: &[u8], _: [u8; 4], _: u16) {}
        fn recv_from(&mut self) -> Option<(Vec<u8>, [u8; 4], u16)> { None }
    }

    fn pointer(x: f32, y: f32) -> [f32; 2] {
        window_from_frame(SIZE, hudlayout::frame_point(Piece::SpellBars, [x, y], Beyond::of(SIZE)))
    }

    fn fixture() -> Play {
        crate::settings::testing::reset(false);
        crate::settings::set_client(crate::settings::ClientOptions {
            pc_mode: true, pc_action_rows: 4, ..crate::settings::client()
        });
        hudlayout::reset();
        let mut session = Session::connect_with(Box::new(Offline), ([127, 0, 0, 1], 5000), ([127, 0, 0, 1], 10070), "test", [0; 32]).unwrap();
        session.expansion = 2;
        session.self_id = Some(0x100);
        let mut play = Play::new(session, Player::default(), Box::default());
        play.loading = Default::default();
        play.mode = 0;
        play.ability_token = 0x55;
        play.session.record = Some(Vec::new());
        for (id, display_index, slot) in [(10, 3, 0), (20, 4, 39)] {
            play.abilities.insert(id, Ability { id, display_index, slot, scope: 1, valid: 1, ..Default::default() });
        }
        let bars = play.hud_bars();
        play.hud_menus.build(&play.abilities, &play.dump.inventory, &play.gear, bars);
        play.hud_menus.sync_pc_slots(&play.abilities, None);
        play.hud_menus.stacked = true;
        play.hud_menus.draw_pc_bars(&crate::pointer::testing::vui(), &mut crate::pointer::testing::NullRaster, 440, 150, bars, 4);
        play
    }

    fn packets(play: &mut Play) -> Vec<Vec<u8>> {
        std::mem::take(play.session.record.as_mut().unwrap()).into_iter().map(|(_, data)| data).collect()
    }

    fn click(play: &mut Play, at: [f32; 2], now: u32) {
        assert!(play.spell_gem_press(at, SIZE, now));
        assert!(play.spell_gem_release(at, SIZE, now, Some(glam::Mat4::IDENTITY)));
    }

    fn titles(play: &Play) -> Vec<&'static str> {
        play.ring_pages().iter().map(|p| p.title).collect()
    }

    /// The headset's ring has every bar with something on it and the first two
    /// always, and each of its slots is the very slot its bar's key uses, on a
    /// computer's rows and a controller's bars.
    #[test]
    fn the_rings_pages_are_the_bars() {
        let mut play = fixture();
        assert_eq!(titles(&play), ["Bar 1", "Bar 2", "Bar 8"], "slots 0 and 39");
        play.hold_macro(crate::ui::wide("Sit"), crate::ui::wide("/sit"));
        assert_eq!(titles(&play), ["Bar 1", "Bar 2", "Bar 3", "Bar 4", "Bar 5", "Bar 6", "Bar 7", "Bar 8"], "a macro to put on one");
        play.macro_gems.held = None;
        packets(&mut play);
        let last = play.ring_pages()[2];
        assert!(play.ring_slot(&last, 4) && !play.ring_slot(&last, 3));
        play.bar_slot_key(last.bar, last.first + 4);
        assert!(packets(&mut play).iter().any(|p| p.starts_with(&[0x32, 0])), "slot 39 cast");
        // a controller's: its own bars, the first's packed ones, the items
        crate::settings::set_client(crate::settings::ClientOptions { pc_mode: false, ..crate::settings::client() });
        play.abilities.insert(30, Ability { id: 30, display_index: 5, slot: 252, scope: 1, valid: 1, ..Default::default() });
        play.dump.inventory.items.push(net::dump::NetItem { quick_slot: 2, equip_slot: -1, item: net::dump::Item { p4c: 2, ..Default::default() }, ..Default::default() });
        let bars = play.hud_bars();
        play.hud_menus.build(&play.abilities, &play.dump.inventory, &play.gear, bars);
        assert_eq!(titles(&play), ["Bar 1", "Bar 2", "Bar 1 More", "Items"]);
        let more = play.ring_pages()[2];
        assert_eq!((0..5).map(|n| play.ring_slot(&more, n)).collect::<Vec<_>>(), [true, false, false, false, false]);
        packets(&mut play);
        play.bar_slot_key(more.bar, more.first);
        assert!(packets(&mut play).iter().any(|p| p.starts_with(&[0x32, 0])), "slot 252 cast");
        // every page draws, whatever its slots hold and whichever is picked
        let vui = crate::pointer::testing::vui();
        for page in play.ring_pages() {
            for pick in [None, Some(0), Some(4)] {
                play.hud_menus.draw_ring(&vui, &mut crate::pointer::testing::NullRaster, [320, 224], &page, pick, &|_, _| crate::ui::wide("A name far too long for its place"));
            }
        }
    }

    /// The Controller interface's quick menus and stacked bars describe their
    /// spells too; a pad's button puts it away until the mouse moves.
    #[test]
    fn the_controllers_spells_are_described() {
        let mut play = fixture();
        crate::settings::set_ui_mode(false).unwrap();
        hudlayout::testing_reset();
        for a in play.abilities.values_mut() {
            a.p14 = 1;
        }
        let bars = play.hud_bars();
        play.hud_menus.build(&play.abilities, &play.dump.inventory, &play.gear, bars);
        for stacked in [true, false] {
            play.hud_menus.stacked = stacked;
            if stacked {
                play.hud_menus.draw_stacked(&crate::pointer::testing::vui(), &mut crate::pointer::testing::NullRaster, 331, 150, bars, crate::hudmenu::Layout::default());
            }
            let b = Beyond::of(SIZE);
            let piece = play.spells_piece();
            let on = (0..640).step_by(6).flat_map(|x| (0..448).step_by(6).map(move |y| [x as f32, y as f32]))
                .find(|&p| play.hud_menus.ability_at(p) == Some(10)).expect("the spell on the bars");
            let at = window_from_frame(SIZE, hudlayout::frame_point(piece, on, b));
            play.gem_pointer(Some(at), SIZE);
            assert_eq!(play.described_gem(SIZE).map(|(a, _)| a.id), Some(10), "stacked {stacked}");
            play.gem_tooltip_away();
            assert!(play.described_gem(SIZE).is_none(), "stacked {stacked}: a button pressed");
            play.gem_pointer(Some([640.0, 360.0]), SIZE);
            assert!(play.described_gem(SIZE).is_none(), "stacked {stacked}: off the bars");
        }
        crate::settings::testing::reset(false);
        hudlayout::testing_reset();
    }

    /// Placed in Move HUD the tooltip stays there whatever spell it is of,
    /// in each interface apart: at the bottom right a long one grows up and
    /// left, and none leaves the screen.
    #[test]
    fn a_placed_tooltip_stays_where_it_was_put() {
        crate::settings::testing::reset(false);
        let piece = Piece::SpellTooltip;
        let sample = [200.0, 60.0];
        let cell = [300.0, 400.0, 36.0, 40.0];
        for pc in [false, true] {
            crate::settings::set_ui_mode(pc).unwrap();
            hudlayout::testing_reset();
            hudlayout::set_unlocked(true);
            for b in [Beyond::default(), Beyond::of(SIZE)] {
                let auto = tip_rect(sample, sample, cell, b);
                assert_eq!(auto, [218.0, 338.0, 418.0, 398.0], "over the bar");
                let [l, t, r, f] = b.screen();
                let drag = |to: [f32; 2]| {
                    let a = tip_rect(sample, sample, cell, b);
                    hudlayout::frame_begin();
                    hudlayout::note(piece, a, [a[0] - l, a[1] - t]);
                    hudlayout::frame_end();
                    assert_eq!(hudlayout::press([a[0] + 50.0, a[1] + 30.0], b), hudlayout::Press::Piece(piece));
                    hudlayout::drag_to([to[0] + 50.0, to[1] + 30.0], b);
                    assert!(hudlayout::release());
                };
                drag([l, t]);
                assert!(hudlayout::layout().get(piece).is_some(), "the corner is a place too");
                let long = [300.0, 200.0];
                assert_eq!(tip_rect(long, sample, cell, b), [l, t, l + 300.0, t + 200.0]);
                drag([r - 210.0, f - 70.0]);
                let at = tip_rect(sample, sample, cell, b);
                assert!((at[2] - (r - 10.0)).abs() <= 1.0 && (at[3] - (f - 10.0)).abs() <= 1.0, "{at:?}");
                let grown = tip_rect(long, sample, cell, b);
                assert_eq!([grown[2], grown[3]], [at[2], at[3]]);
                let huge = tip_rect([600.0, 440.0], sample, cell, b);
                assert!(huge[0] >= l && huge[1] >= t && huge[2] <= r && huge[3] <= f, "{huge:?}");
                hudlayout::reset();
                assert_eq!(tip_rect(sample, sample, cell, b), auto);
            }
        }
        crate::settings::testing::reset(false);
        hudlayout::testing_reset();
    }

    #[test]
    fn the_gem_under_the_mouse_is_described() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        let empty = pointer(201.0, 433.0);
        let described = |play: &Play| play.described_gem(SIZE).map(|(a, _)| a.id);
        play.gem_pointer(Some(source), SIZE);
        assert_eq!(described(&play), Some(10));
        play.touched = true;
        assert_eq!(described(&play), None, "a finger's");
        play.touched = false;
        play.gem_pointer(Some(empty), SIZE);
        assert_eq!(described(&play), None, "an empty slot");
        play.spell_gem_leave();
        assert_eq!(described(&play), None, "the pointer gone");
        assert!(play.spell_gem_press(source, SIZE, start));
        assert_eq!(described(&play), None, "pressed");
        assert!(play.spell_gem_release(source, SIZE, start + PICKUP_MS, None));
        assert_eq!(described(&play), None, "carried");
    }

    fn pick_first(play: &mut Play, start: u32) {
        let source = pointer(167.0, 433.0);
        assert!(play.spell_gem_press(source, SIZE, start));
        assert!(play.spell_gem_release(source, SIZE, start + PICKUP_MS, None));
        assert_eq!(play.carried_gem(), Some(10));
    }

    #[test]
    fn short_click_casts_and_holding_picks_up_without_casting() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        assert!(play.spell_gem_press(source, SIZE, start));
        assert!(play.spell_gem_release(source, SIZE, start + 1999, None));
        assert_eq!(packets(&mut play), [vec![0x32, 0, 0x55, 0, 0, 0, 0, 255, 255, 255, 255]]);

        assert!(play.spell_gem_press(source, SIZE, start + 3000));
        play.spell_gem_frame(start + 4999);
        assert_eq!(play.carried_gem(), None);
        play.spell_gem_frame(start + 5000);
        assert_eq!(play.carried_gem(), Some(10));
        assert!(play.spell_gem_release(source, SIZE, start + 5100, None));
        assert_eq!(play.carried_gem(), Some(10));
        play.bar_slot_key(0, 0);
        assert!(packets(&mut play).is_empty());

        assert!(play.spell_gem_press(source, SIZE, start + 5200));
        assert!(play.spell_gem_release(source, SIZE, start + 5300, None));
        assert_eq!(play.carried_gem(), None);
        assert_eq!(play.gem_in_slot(0).unwrap().id, 10);
        assert!(packets(&mut play).is_empty(), "putting a gem back needs no server change");
    }

    #[test]
    fn the_right_button_during_a_gem_press_is_the_run_not_a_cast() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        assert!(!play.spell_gem_handoff(), "no gem press, nothing to hand back");
        assert!(play.spell_gem_press(source, SIZE, start));
        assert!(play.spell_gem_handoff());
        play.spell_gem_frame(start + PICKUP_MS);
        assert_eq!(play.carried_gem(), None, "no pickup while running");
        assert!(!play.spell_gem_release(source, SIZE, start + PICKUP_MS, None), "the release is the mouse's");
        assert!(packets(&mut play).is_empty(), "nothing cast");
    }

    #[test]
    fn a_confirmed_replacement_passes_the_displaced_gem_to_the_cursor() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        let occupied = pointer(473.0, 346.0);
        let empty = pointer(201.0, 433.0);
        assert_eq!(play.pc_gem_at(occupied, SIZE), Some(39));
        assert!(play.spell_gem_press(source, SIZE, start));
        assert!(play.spell_gem_release(source, SIZE, start + 2000, None));
        assert!(play.spell_gem_press(occupied, SIZE, start + 2200));
        assert!(play.spell_gem_release(occupied, SIZE, start + 2250, None));
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);
        play.ability_slot(3, 0);
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 39]]);
        assert_eq!(play.gem_in_slot(39).unwrap().id, 20, "the destination hasn't been confirmed yet");
        play.ability_slot(3, 39);
        assert_eq!(play.gem_in_slot(39).unwrap().id, 10);
        assert_eq!(play.carried_gem(), Some(20));

        assert!(play.spell_gem_press(empty, SIZE, start + 2500));
        assert!(play.spell_gem_release(empty, SIZE, start + 2550, None));
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 4, 1]]);
        play.ability_slot(4, 1);
        assert_eq!(play.gem_in_slot(1).unwrap().id, 20);
        assert_eq!(play.carried_gem(), None);
    }

    #[test]
    fn moving_away_cancels_the_hold_and_only_a_blank_right_click_discards() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        let [x, y] = source;
        let f = frame_from_window(SIZE, source);
        hudlayout::frame_begin();
        hudlayout::note(Piece::SpellBars, [f[0] - 10.0, f[1] - 10.0, f[0] + 10.0, f[1] + 10.0], [0.0; 2]);
        hudlayout::frame_end();
        let blank = pointer(400.0, 200.0);
        assert!(play.spell_gem_press(source, SIZE, start));
        play.gem_pointer(Some(blank), SIZE);
        play.gem_pointer(Some(source), SIZE);
        assert!(play.spell_gem_release(source, SIZE, start + 2100, None));
        assert_eq!(play.carried_gem(), None);
        assert!(!play.spell_gem_right((640.0, 360.0), SIZE, glam::Mat4::IDENTITY));
        assert!(packets(&mut play).is_empty());

        assert!(play.spell_gem_press(source, SIZE, start + 3000));
        assert!(play.spell_gem_release(source, SIZE, start + 5000, None));
        assert!(play.spell_gem_right((f64::from(x), f64::from(y)), SIZE, glam::Mat4::IDENTITY));
        assert_eq!(play.carried_gem(), Some(10));
        assert!(packets(&mut play).is_empty());
        assert!(play.spell_gem_right((640.0, 360.0), SIZE, glam::Mat4::IDENTITY));
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);
        play.ability_slot(3, 0);
        assert!(play.gem_in_slot(0).is_none());
        assert_eq!(play.carried_gem(), None);
    }

    #[test]
    fn an_unconfirmed_destination_leaves_the_gem_available_for_another_slot() {
        let mut play = fixture();
        let start = play.session.now();
        let source = pointer(167.0, 433.0);
        let destination = pointer(473.0, 346.0);
        assert!(play.spell_gem_press(source, SIZE, start));
        assert!(play.spell_gem_release(source, SIZE, start + 2000, None));
        assert!(play.spell_gem_press(destination, SIZE, start + 2200));
        assert!(play.spell_gem_release(destination, SIZE, start + 2250, None));
        play.ability_slot(3, 0);
        assert_eq!(packets(&mut play).len(), 2);
        let timeout = play.pc_gems.change.unwrap().sent + REPLY_MS;
        play.spell_gem_frame(timeout);
        assert_eq!(play.carried_gem(), Some(10));
        assert_eq!(play.gem_in_slot(39).unwrap().id, 20);
        assert!(packets(&mut play).is_empty());
        assert!(play.spell_gem_press(source, SIZE, timeout + 50));
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);
        play.ability_slot(3, 0);
        assert_eq!(play.gem_in_slot(0).unwrap().id, 10);
        assert_eq!(play.carried_gem(), None);
    }

    #[test]
    fn an_empty_space_click_returns_the_gem_but_a_drag_or_hud_click_keeps_it() {
        let mut play = fixture();
        let start = play.session.now();
        let blank = [640.0, 360.0];
        let hud = [950.0, 160.0];
        let [x, y] = frame_from_window(SIZE, hud);
        hudlayout::frame_begin();
        hudlayout::note(Piece::Player, [x - 12.0, y - 12.0, x + 12.0, y + 12.0], [0.0; 2]);
        hudlayout::frame_end();
        assert!(!play.spell_gem_press(blank, SIZE, start));
        pick_first(&mut play, start);

        click(&mut play, hud, start + 2100);
        assert_eq!(play.carried_gem(), Some(10));
        assert!(play.spell_gem_press(blank, SIZE, start + 2200));
        play.gem_pointer(Some([660.0, 360.0]), SIZE);
        assert!(play.spell_gem_release(blank, SIZE, start + 2300, Some(glam::Mat4::IDENTITY)));
        assert_eq!(play.carried_gem(), Some(10));

        click(&mut play, blank, start + 2400);
        assert_eq!(play.carried_gem(), None);
        assert_eq!(play.gem_in_slot(0).map(|a| a.id), Some(10));
        assert!(packets(&mut play).is_empty());
    }

    #[test]
    fn returning_after_repeated_swaps_restores_the_original_layout() {
        let mut play = fixture();
        let start = play.session.now();
        play.abilities.insert(30, Ability { id: 30, display_index: 5, slot: 1, valid: 1, ..Default::default() });
        let second = pointer(201.0, 433.0);
        let last = pointer(473.0, 346.0);
        pick_first(&mut play, start);
        click(&mut play, last, start + 2100);
        play.ability_slot(3, 0);
        play.ability_slot(3, 39);
        click(&mut play, second, start + 2200);
        play.ability_slot(4, 1);
        click(&mut play, last, start + 2300);
        play.ability_slot(5, 39);
        assert_eq!(play.carried_gem(), Some(10));
        assert_eq!(packets(&mut play).len(), 4);

        click(&mut play, [640.0, 360.0], start + 2400);
        assert!(play.gem_returning());
        for (index, slot) in [(3, 39), (5, 1), (4, 39), (3, 0)] {
            assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, index, slot]]);
            play.ability_slot(i64::from(index), i64::from(slot));
        }
        assert_eq!(play.carried_gem(), None);
        assert!(packets(&mut play).is_empty());
        assert_eq!(play.gem_in_slot(0).map(|a| a.id), Some(10));
        assert_eq!(play.gem_in_slot(39).map(|a| a.id), Some(20));
        assert_eq!(play.gem_in_slot(1).map(|a| a.id), Some(30));
    }

    #[test]
    fn a_cancel_while_the_source_is_coming_off_returns_it_after_confirmation() {
        let mut play = fixture();
        let start = play.session.now();
        pick_first(&mut play, start);
        click(&mut play, pointer(473.0, 346.0), start + 2100);
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);

        click(&mut play, [640.0, 360.0], start + 2200);
        assert!(play.gem_returning());
        assert!(packets(&mut play).is_empty());
        play.ability_slot(3, 0);
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);
        play.ability_slot(3, 0);
        assert_eq!(play.carried_gem(), None);
        assert_eq!(play.gem_in_slot(0).map(|a| a.id), Some(10));
        assert_eq!(play.gem_in_slot(39).map(|a| a.id), Some(20));
    }

    #[test]
    fn a_cancel_during_an_unconfirmed_empty_slot_drop_returns_the_gem() {
        let mut play = fixture();
        let start = play.session.now();
        pick_first(&mut play, start);
        click(&mut play, pointer(201.0, 433.0), start + 2100);
        play.ability_slot(3, 0);
        assert_eq!(packets(&mut play).len(), 2);

        click(&mut play, [640.0, 360.0], start + 2200);
        play.ability_slot(3, 1);
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 1]]);
        play.ability_slot(3, 1);
        assert_eq!(packets(&mut play), [vec![0x33, 0, 0x55, 0, 0, 0, 3, 0]]);
        play.ability_slot(3, 0);
        assert_eq!(play.carried_gem(), None);
        assert_eq!(play.gem_in_slot(0).map(|a| a.id), Some(10));
        assert!(play.gem_in_slot(1).is_none());
    }

    #[test]
    fn returning_preserves_an_unrelated_spell_book_change() {
        let mut play = fixture();
        let start = play.session.now();
        pick_first(&mut play, start);
        click(&mut play, pointer(473.0, 346.0), start + 2100);
        play.ability_slot(3, 0);
        play.ability_slot(3, 39);
        assert_eq!(packets(&mut play).len(), 2);

        play.abilities.insert(30, Ability { id: 30, display_index: 5, slot: -1, ..Default::default() });
        play.ability_slot(5, 39);
        click(&mut play, [640.0, 360.0], start + 2200);
        assert!(packets(&mut play).is_empty());
        assert_eq!(play.gem_in_slot(39).map(|a| a.id), Some(30));
        assert_eq!(play.carried_gem(), Some(20));
        assert!(!play.gem_returning());
    }

    /// A macro gem (`macrogems`) on a computer's bar: a click runs it (its
    /// line said); held two seconds it is picked up, a click on another slot
    /// puts it there, a spell's slot refuses it, and a right click off the
    /// bars takes it off. The server hears only the line said.
    #[test]
    fn a_macro_gem_runs_on_a_click_and_held_moves_or_comes_off() {
        let mut play = fixture();
        let w = |s: &str| s.encode_utf16().collect::<Vec<u16>>();
        play.hold_macro(w("Hi"), w("hello there"));
        play.bar_slot_key(0, 1);
        assert_eq!(play.macro_gems.get(1).map(|g| g.title()), Some("Hi".to_string()));
        let start = play.session.now();
        let (spell, one, two) = (pointer(167.0, 433.0), pointer(201.0, 433.0), pointer(235.0, 433.0));
        packets(&mut play);
        assert!(play.spell_gem_press(one, SIZE, start));
        assert!(play.spell_gem_release(one, SIZE, start + 100, None));
        assert!(!packets(&mut play).is_empty(), "the line said");

        assert!(play.spell_gem_press(one, SIZE, start + 1000));
        play.spell_gem_frame(start + 2999);
        assert!(play.macro_gems.held.is_none());
        play.spell_gem_frame(start + 3000);
        assert_eq!(play.macro_gems.held.as_ref().map(|h| h.from), Some(Some(1)));
        assert!(play.spell_gem_release(one, SIZE, start + 3100, None));
        assert!(play.macro_gems.held.is_some(), "still held after letting go");
        assert!(play.spell_gem_press(spell, SIZE, start + 3500));
        assert!(play.spell_gem_release(spell, SIZE, start + 3600, None));
        assert!(play.macro_gems.held.is_some(), "a spell's slot refuses it");
        assert_eq!(play.gem_in_slot(0).map(|a| a.id), Some(10));
        assert!(play.spell_gem_press(two, SIZE, start + 4000));
        assert!(play.spell_gem_release(two, SIZE, start + 4100, None));
        assert_eq!((play.macro_gems.get(1), play.macro_gems.get(2).map(|g| g.title())), (None, Some("Hi".to_string())));

        assert!(play.spell_gem_press(two, SIZE, start + 5000));
        play.spell_gem_frame(start + 7000);
        assert!(play.spell_gem_release(two, SIZE, start + 7100, None));
        assert!(play.spell_gem_right((640.0, 360.0), SIZE, glam::Mat4::IDENTITY));
        assert!(play.macro_gems.held.is_none() && play.macro_gems.on.is_empty(), "taken off");
        assert!(packets(&mut play).is_empty(), "nothing sent for moving it");
    }
}
