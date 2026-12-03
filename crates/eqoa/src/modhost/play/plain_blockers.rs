//! Why the game is not "plain play" for mods: the names of whatever keeps `Play::addon_input_available` (and the
//! `plain` the window sessions judge by) false. Mod keys, a mod window's controller and its Escape all wait on that
//! one answer, so a flag that stays set with no window drawn silences every mod with no visible cause; this names it.
//! Read only: nothing here changes the game.
use super::Play;

impl Play {
    /// Each term of `addon_input_available`, and of the `plain` built on it (`windows::tick`), that is failing now, as a
    /// short name (`mode 2`, `info_window`, ...). Empty when the game is plain play.
    pub(crate) fn plain_blockers(&mut self) -> Vec<String> {
        let mut why = Vec::new();
        if !matches!(self.mode, 0 | 38) {
            why.push(format!("mode {}", self.mode));
        }
        if self.search.open {
            why.push("player search".into());
        }
        if self.info_wanted() {
            why.push("target info (key held or answer shown)".into());
        }
        if self.info_window.open > 0.0 {
            why.push("info window animating".into());
        }
        if self.typing.is_some() {
            why.push("typing line".into());
        } else if self.keyboard_typing() {
            why.push(format!("a line being typed (mode {})", self.mode));
        }
        if self.is_dead() {
            why.push("dead".into());
        }
        if !self.in_world_now() {
            why.push("not in the world".into());
        }
        if self.world_change.is_some() {
            why.push("zoning".into());
        }
        if self.map.open {
            why.push("map".into());
        }
        why
    }
}

/// `Some(names)` once the game has been not-plain for `STEPS` game steps in a row while it reads mode 0 or 38 (so
/// no game window of the usual kind is up), and then again every `STEPS`: the line for the log. `plain` is this
/// step's answer.
pub(super) struct Watch {
    steps: u32,
}

const STEPS: u32 = 150;

impl Watch {
    pub(super) const fn new() -> Self {
        Self { steps: 0 }
    }

    pub(super) fn step(&mut self, plain: bool, play: &mut Play) -> Option<String> {
        if plain || !matches!(play.mode, 0 | 38) {
            self.steps = 0;
            return None;
        }
        self.steps += 1;
        if self.steps % STEPS != 0 {
            return None;
        }
        let why = play.plain_blockers().join(", ");
        Some(format!(
            "mods get no keys: the game has not been plain play for {} s with its mode at {}: {}",
            self.steps / 30,
            play.mode,
            if why.is_empty() { "no term fails now" } else { &why }
        ))
    }
}
