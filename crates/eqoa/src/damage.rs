//! The floating damage numbers (`VIClientPart4FD28`, CLIENT 0x00BE8DF0 ..
//! 0x00BE9C9C, at `VIClient+0x4FD28`; the name is the decomp's, provisional).
//! 0x00DB reports a hit: `DamageFromSelf` for one the player made, over the
//! defender, and `DamageFromOther` for one on the player, over the player
//! (only from a walk camera that is not first person, with no manual camera
//! up); the game options' `m_x92` turns both off. A number rises and falls
//! over its target's slot 4 for a second, grows, fades in and out and shakes
//! for its first 0.6 s, white for a hit made, yellow for one taken, green for
//! a heal, in "damage_font.tga" (FX.CSF: a 4 x 4 grid of digits).
//!
//! The game projects through its own camera into its 640x448 screen; here
//! the point goes through the view that is drawn and into the HUD's frame
//! (`render::ui::frame_from_ndc`), cut only to the window, so a number over a
//! creature off the frame's sides is still drawn there.
//!
//! The game moves them once a frame of its own (`frames.rs`), 30 a second. A
//! faster display draws them where they have got to since (`between`): as
//! high, large and faded as that much later, and shaken part of the way to
//! where the game's next frame throws them. A frame of the game's own is as
//! the game draws it.
//!
//! Combat Text at Split Rows (Extended > Combat > Damage Numbers; jibrish,
//! 2026-12-11: "2 rows of floating combat text ... outbound damage you do on
//! the left row and inbound heals or damage on the right row side by side",
//! with no boxes or labels, just the rows) draws none of that: each number
//! goes to a row beside the player, the left for what the player does to
//! another, the right for what lands on the player (a heal it casts on
//! itself too). A row's numbers rise from the player's chest, the newest at
//! the foot, each pushing the ones above it up so that none covers another,
//! for 1.3 s, 40 of them at most (the game's 32 over creatures), the oldest
//! giving way to a new one. They neither shake nor grow, and keep to the
//! screen as the camera turns, first person too. The colours are the game's
//! (and Number Colors') as ever. Each row is a piece of the HUD
//! (`hudlayout::Piece::HitRow`, `TakenRow`), drawn under the rest of it and
//! moved, and sized, in Move HUD (`/hud`).

// The decomp's own literal for the bounce, 3.1415, not pi.
#![allow(clippy::approx_constant)]

use glam::{Mat4, Vec3};
use render::ui::Quad;
use vi::csprite::Rand;

/// `VIDamageNumber`, 44 bytes on the console.
#[derive(Clone, Copy, Debug, Default)]
struct Number {
    amount: i32,
    /// From the actor's position to its slot 4, taken on the first frame.
    offset: [f32; 3],
    /// 0 a hit the player made, 1 one it took.
    z: i16,
    /// `m_slot[m_z]` when added: which bounce height.
    slot: i16,
    defender: u32,
    /// 0 when added; gone past 1 (1.1 a second).
    time: f32,
    /// the colour a server's patch sends with it (the reference server's S2: three
    /// bytes after 0x00DB's body), in place of the game's white, yellow or
    /// green
    rgb: Option<[u8; 3]>,
    /// its size over the game's (`numsize`), 1 the game's
    size: f32,
}

/// Where a number's entity is this frame (`GetActorPos`), and its slot 4
/// (`CalcSlotWorldTransform(4)`'s translation) when it is a character whose
/// sprite has that slot.
#[derive(Clone, Copy, Debug)]
pub struct Target {
    pub pos: [f32; 3],
    pub slot4: Option<[f32; 3]>,
}

/// A number this frame: where it floats, and what `Draw` is handed; its
/// creature, and that creature's point it floats from (`Target::pos`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shown {
    pub at: Vec3,
    pub amount: i32,
    pub color: [f32; 4],
    pub time: f32,
    pub size: f32,
    pub defender: u32,
    pub from: Vec3,
    /// how high it bounces
    pub height: f32,
}

/// How far a number's digits are thrown while it shakes: each one's four
/// corners, -1 to 1 across and down (`Draw`'s `rand()`s).
type Jolt = Vec<[[f32; 2]; 4]>;

/// A number laid out on a frame of the game's: its creature, where it
/// floats from that creature's point (`rel`: slot 4's offset and the
/// bounce), where that was then (`at`, for a creature gone since), how high
/// it bounces and what `Draw` is handed; and its digits thrown, this frame
/// and the game's next.
struct Laid {
    defender: u32,
    rel: Vec3,
    at: Vec3,
    height: f32,
    amount: i32,
    color: [f32; 4],
    time: f32,
    size: f32,
    jolt: [Jolt; 2],
}

/// A number in a row (Split Rows): its row (0 left, what the player did; 1
/// right, what it took), its life (gone past 1, `ROW_LIFE` seconds), how far
/// up its row it is drawn now (frame units over the foot), and as `Number`.
#[derive(Clone, Copy, Debug)]
struct Row {
    amount: i32,
    side: u8,
    time: f32,
    lift: f32,
    rgb: Option<[u8; 3]>,
    size: f32,
}

/// Split Rows' numbers at most, both rows together (the game's 32, and a
/// little more).
pub const ROW_POOL: usize = 40;
/// A row number's life, in seconds.
const ROW_LIFE: f32 = 1.3;
/// How far up a number rises over its life, unpushed (frame units).
const ROW_RISE: f32 = 120.0;
/// The rows' middles, left and right of the frame's middle, and their foot
/// (the player's chest on a walk camera), in the 640x448 frame.
const ROW_DX: f32 = 105.0;
const ROW_FOOT: f32 = 272.0;
/// A number pushed this far up is gone: the rows' tops.
const ROW_TOP: f32 = 215.0;
/// Half a row's column, across (four digits at its first size fit).
const ROW_HALF_W: f32 = 45.0;

/// Combat Text (Extended > Combat > Damage Numbers): the game's numbers over
/// creatures, or the two rows beside the player.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Classic,
    Split,
}

impl Layout {
    pub fn name(self) -> &'static str {
        match self {
            Layout::Classic => "Classic",
            Layout::Split => "Split Rows",
        }
    }

    /// Its `client.opt` value.
    pub fn key(self) -> &'static str {
        match self {
            Layout::Classic => "classic",
            Layout::Split => "split",
        }
    }

    pub fn from_key(v: &str) -> Option<Self> {
        match v {
            "classic" => Some(Layout::Classic),
            "split" => Some(Layout::Split),
            _ => None,
        }
    }

    /// The other one (two choices, either way).
    pub fn step(self) -> Self {
        match self {
            Layout::Classic => Layout::Split,
            Layout::Split => Layout::Classic,
        }
    }
}

pub struct Damage {
    slot: [i16; 2],
    numbers: [Number; 32],
    /// `m_active` and `m_free`, head first.
    active: Vec<usize>,
    free: Vec<usize>,
    rand: Rand,
    /// The scene particle system's frame delta (`VIParticleSystem::Render`:
    /// the clock's step capped at 0.1 s, the mean of the last eight), which
    /// `VIClient` hands `Process`.
    last: Option<i64>,
    history: [f32; 8],
    /// The numbers `frame` laid out: each one's creature and where it floats
    /// from it, and its digits as `Draw` drew them.
    laid: Vec<Laid>,
    /// Split Rows' numbers, oldest first, and the last frame's delta.
    rows: Vec<Row>,
    dt: f32,
    /// Seconds since the game's last frame, at the frame being drawn
    /// (`between`): 0 on one of the game's.
    ahead: f32,
    /// The font the numbers are drawn in, and the UI's white texel.
    tex: Option<usize>,
    white: Option<usize>,
}

impl Default for Damage {
    /// `Init`: all 32 numbers on the free list, in order.
    fn default() -> Self {
        Damage { slot: [0; 2], numbers: [Number::default(); 32], active: Vec::new(), free: (0..32).collect(), rand: Rand(1), last: None, history: [0.0; 8], laid: Vec::new(), rows: Vec::new(), dt: 0.0, ahead: 0.0, tex: None, white: None }
    }
}

impl Damage {
    /// `AddDamage`: a free number, set up and put at the end of the active
    /// list; the side's bounce slot moves on (0, 1, 2). With none free,
    /// nothing.
    #[cfg(test)]
    pub fn add(&mut self, defender: u32, amount: i32, z: i16) {
        self.add_colored(defender, amount, z, None);
    }

    /// `add_sized` at the game's size.
    #[cfg(test)]
    pub fn add_colored(&mut self, defender: u32, amount: i32, z: i16, rgb: Option<[u8; 3]>) {
        self.add_sized(defender, amount, z, rgb, 1.0);
    }

    /// `AddDamage` with the colour a server's patch sent (`s2`: the reference server's
    /// damage colours), the game's own without one, drawn `size` times the
    /// game's size (`numsize`), which it keeps.
    pub fn add_sized(&mut self, defender: u32, amount: i32, z: i16, rgb: Option<[u8; 3]>, size: f32) {
        if self.free.is_empty() {
            return;
        }
        let n = self.free.remove(0);
        self.numbers[n] = Number { amount, offset: [0.0; 3], z, slot: self.slot[z as usize], defender, time: 0.0, rgb, size };
        self.active.push(n);
        self.slot[z as usize] = (self.slot[z as usize] + 1) % 3;
    }

    /// A number in a row (Split Rows): the left (`side` 0) for one the player
    /// made on another, the right (1) for one on the player. With 40 up, the
    /// oldest goes.
    pub fn add_row(&mut self, amount: i32, side: u8, rgb: Option<[u8; 3]>, size: f32) {
        if self.rows.len() >= ROW_POOL {
            self.rows.remove(0);
        }
        self.rows.push(Row { amount, side: side.min(1), time: 0.0, lift: 0.0, rgb, size });
    }

    /// How many numbers are up.
    #[cfg(test)]
    fn len(&self) -> usize {
        self.active.len()
    }

    /// The particle system's delta for a frame at `now_ms`.
    fn delta(&mut self, now_ms: i64) -> f32 {
        let dt = (((now_ms - self.last.unwrap_or(now_ms)) as i32) as f32 * 0.001).min(0.1);
        self.last = Some(now_ms);
        let sum = (self.history[..7].iter().sum::<f32>() + dt) * 0.125;
        self.history.copy_within(0..7, 1);
        self.history[0] = dt;
        sum
    }

    /// `Process`'s list: each number in turn, dropped once its entity is
    /// gone or has no actor, or once it is past its second; its offset taken
    /// on its first frame; moved on and bounced. `find` is `FindEntity` over
    /// the 24 slots, answering for an entity with an actor.
    pub fn step(&mut self, now_ms: i64, find: impl Fn(u32) -> Option<Target>) -> Vec<Shown> {
        let vision = crate::accessibility::current();
        let dt = self.delta(now_ms);
        self.dt = dt;
        let mut out = Vec::new();
        let mut k = 0;
        while k < self.active.len() {
            let i = self.active[k];
            let n = &mut self.numbers[i];
            let Some(e) = find(n.defender).filter(|_| n.time <= 1.0) else {
                self.active.remove(k);
                self.free.push(i);
                continue;
            };
            if n.time == 0.0 {
                n.offset = e.slot4.map_or([0.0; 3], |s| [s[0] - e.pos[0], s[1] - e.pos[1], s[2] - e.pos[2]]);
            }
            n.time += dt * 1.1;
            let mut at = Vec3::from(e.pos) + Vec3::from(n.offset);
            let height = BOUNCE[n.slot as usize];
            at.y += bounce(n.time, height);
            let color = if let Some(color) = vision.combat(n.amount, n.z != 0) {
                color
            } else if let Some([r, g, b]) = n.rgb {
                [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
            } else if n.amount > 0 {
                [0.0, 1.0, 0.0, 1.0]
            } else if n.z != 0 {
                [0.8, 0.8, 0.1, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };
            out.push(Shown { at, amount: n.amount, color, time: n.time, size: n.size, defender: n.defender, from: Vec3::from(e.pos), height });
            k += 1;
        }
        out
    }

    /// `Process`'s drawing: each number inside the camera's frustum (its
    /// near 0.1 and far 900) projected into the HUD's frame and drawn.
    #[cfg(test)]
    pub fn quads(&mut self, shown: &[Shown], view_proj: Mat4, size: (u32, u32), tex: usize) -> Vec<Quad> {
        let mut out = Vec::new();
        for s in shown {
            let h = view_proj * s.at.extend(1.0);
            if !in_frustum(h) {
                continue;
            }
            let at = render::ui::frame_from_ndc(size, [h.x / h.w, h.y / h.w]);
            self.draw(&mut out, tex, at, s.amount, s.color, s.time, s.size);
        }
        out
    }

    /// `Process` on a frame of the game's (`frames.rs`): the numbers moved
    /// on, and those in the frustum laid out as `Draw` draws them (its
    /// `rand()`s are the game's, a frame each). Where they go on the screen
    /// is `place`'s, every frame drawn, so a number keeps to its creature
    /// while the view and the creature move between the game's frames.
    pub fn frame(&mut self, tex: Option<usize>, white: Option<usize>, now_ms: i64, view_proj: Mat4, find: impl Fn(u32) -> Option<Target>) {
        let shown = self.step(now_ms, find);
        self.laid.clear();
        step_rows(&mut self.rows, self.dt);
        (self.tex, self.white, self.ahead) = (tex, white, 0.0);
        if tex.is_none() {
            return;
        }
        for s in shown {
            if !in_frustum(view_proj * s.at.extend(1.0)) {
                continue;
            }
            let jolt = [roll(&mut self.rand, s.amount), Vec::new()];
            self.laid.push(Laid { defender: s.defender, rel: s.at - s.from, at: s.at, height: s.height, amount: s.amount, color: s.color, time: s.time, size: s.size, jolt });
        }
        // the next frame's, looked at early: what its `rand()`s will be
        // unless a number comes or goes
        let mut next = self.rand.clone();
        for l in &mut self.laid {
            l.jolt[1] = roll(&mut next, l.amount);
        }
    }

    /// The frame drawn next is at `now_ms`, the game's last having been
    /// `frame`'s: the numbers are drawn as they are by then, no further on
    /// than the game's next will have them.
    pub fn between(&mut self, now_ms: i64) {
        self.ahead = self.last.map_or(0.0, |last| ((now_ms - last) as f32 * 0.001).clamp(0.0, self.dt));
    }

    /// A number laid out, as it is at the frame drawn: how far it has risen
    /// since, and its digits' quads about where it floats.
    fn drawn(&self, l: &Laid) -> (Vec3, Vec<Quad>) {
        let t = l.time + self.ahead * 1.1;
        let risen = Vec3::Y * (bounce(t, l.height) - bounce(l.time, l.height));
        let part = if self.dt > 0.0 { self.ahead / self.dt } else { 0.0 };
        let jolt: Jolt = l.jolt[0]
            .iter()
            .zip(&l.jolt[1])
            .map(|(now, next)| std::array::from_fn(|c| std::array::from_fn(|k| now[c][k] + (next[c][k] - now[c][k]) * part)))
            .collect();
        let vision = crate::accessibility::current();
        let mut quads = Vec::new();
        lay(&mut quads, self.tex.unwrap_or_default(), [0.0, 0.0], l.amount, l.color, t, l.size, &jolt);
        decorate(&mut quads, self.white, l.amount, &vision);
        (risen, quads)
    }

    /// The laid-out numbers through this frame's view, into the HUD's frame:
    /// the quads to draw under the HUD. Each floats from its creature where
    /// `find` says it is drawn this frame (the game moves both on its own
    /// frames; a display's rate moves the creature between them, and a
    /// number kept at the game's frame's point lagged its runner and jumped
    /// after it), else from where it was laid out.
    pub fn place(&self, view_proj: Mat4, size: (u32, u32), find: impl Fn(u32) -> Option<[f32; 3]>) -> Vec<Quad> {
        let mut out = Vec::new();
        for (at, quads) in self.standing(find) {
            let h = view_proj * at.extend(1.0);
            if !in_frustum(h) {
                continue;
            }
            let p = render::ui::frame_from_ndc(size, [h.x / h.w, h.y / h.w]);
            for mut q in quads {
                for v in &mut q.pos {
                    v[0] += p[0];
                    v[1] += p[1];
                }
                q.clip = Some(render::ui::WHOLE);
                out.push(q);
            }
        }
        out
    }

    /// The laid-out numbers and where each floats (`place`'s point), for a
    /// picture of two eyes: their quads round it.
    pub fn standing(&self, find: impl Fn(u32) -> Option<[f32; 3]>) -> impl Iterator<Item = (Vec3, Vec<Quad>)> {
        self.laid.iter().map(move |l| {
            let (risen, quads) = self.drawn(l);
            (find(l.defender).map_or(l.at, |p| Vec3::from(p) + l.rel) + risen, quads)
        })
    }

    /// A row as the HUD draws it (`hudlayout::Piece::HitRow`, `TakenRow`:
    /// moved where the player put it), in the frame where it stands unmoved,
    /// beside the frame's middle: its column, unseen (what the HUD outlines,
    /// picks up and keeps on the screen, the same whether a number is up or
    /// not). None before the font is in.
    pub fn row_column(&self, side: u8) -> Option<Quad> {
        let x = row_x(side);
        let [l, t, r, b] = [x - ROW_HALF_W, ROW_FOOT - ROW_TOP - 16.0, x + ROW_HALF_W, ROW_FOOT + 16.0];
        Some(Quad { tex: self.tex?, blend: 3, pos: [[l, t], [r, t], [r, b], [l, b]], uv: glyph_uv(0), color: [0.0; 4], clip: None })
    }

    /// And the row's numbers, as they are at the frame drawn.
    pub fn row_numbers(&self, side: u8) -> Vec<Quad> {
        let Some(tex) = self.tex else { return Vec::new() };
        let vision = crate::accessibility::current();
        let mut rows = self.rows.clone();
        step_rows(&mut rows, self.ahead);
        let mut out = Vec::new();
        for r in rows.iter().filter(|r| r.side == side) {
            let mut quads = Vec::new();
            let color = vision.combat(r.amount, r.side != 0).unwrap_or_else(|| row_color(r));
            draw_row(&mut quads, tex, r.amount, color, r.time, r.size);
            decorate(&mut quads, self.white, r.amount, &vision);
            for q in &mut quads {
                for v in &mut q.pos {
                    v[0] += row_x(side);
                    v[1] += ROW_FOOT - r.lift;
                }
            }
            out.append(&mut quads);
        }
        out
    }

    /// `Draw`: `lay` with the `rand()`s it draws.
    #[cfg(test)]
    #[allow(clippy::too_many_arguments)]
    fn draw(&mut self, out: &mut Vec<Quad>, tex: usize, pos: [f32; 2], amount: i32, col: [f32; 4], t: f32, size: f32) {
        let jolt = roll(&mut self.rand, amount);
        lay(out, tex, pos, amount, col, t, size, &jolt);
    }
}

/// How high a number bounces, by its slot (`m_slot`).
const BOUNCE: [f32; 3] = [0.8, 1.0, 1.25];

/// How far up a number that bounces `height` is at `t` of its second.
fn bounce(t: f32, height: f32) -> f32 {
    (t * 3.1415 * 0.7).sin() * height
}

/// `Draw`'s `rand()`s for the digits of |amount|: two a corner, drawn whether
/// it shakes or not; the y's first, as the oracle's compiler evaluates a
/// call's arguments.
fn roll(rand: &mut Rand, amount: i32) -> Jolt {
    let mut one = || ((rand.rand() & 0xFF) - 128) as f32 * (1.0 / 128.0);
    let digits = amount.wrapping_abs().to_string().len();
    (0..digits)
        .map(|_| {
            std::array::from_fn(|_| {
                let y = one();
                [one(), y]
            })
        })
        .collect()
}

/// `Draw`: the digits of |amount| from `pos` less half their width and
/// 13 up, each 12x24 scaled by 0.9 + 1.2 t and 10 apart, fading in over
/// 0.2 s and out from 0.5, each corner thrown up to 10 pixels while it
/// shakes (`jolt`). All of it, the shake too, is `size` times that about
/// `pos` (`numsize`; 1, the game's, to the bit).
#[allow(clippy::too_many_arguments)]
fn lay(out: &mut Vec<Quad>, tex: usize, pos: [f32; 2], amount: i32, col: [f32; 4], t: f32, size: f32, jolt: &Jolt) {
    let a = if t < 0.2 {
        t / 0.2
    } else if t > 0.5 {
        1.0 - (t - 0.5) * 2.0
    } else {
        1.0
    };
    let vision = crate::accessibility::current();
    let steady = vision.contrast || vision.cue(crate::accessibility::Cue::Signs);
    let shake = if !steady && t < 0.6 { 1.0 - t / 0.6 } else { 0.0 };
    let a = a.clamp(0.0, 1.0);
    let text = amount.wrapping_abs().to_string();
    let len = text.len() as f32;
    let scale = (t * 1.2 + 0.9) * size;
    let mut p = [pos[0] - (len * 10.0 * 0.5 * scale + scale), pos[1] - scale * 13.0];
    let corners = [[0.0, 0.0], [scale * 12.0, 0.0], [scale * 12.0, scale * 24.0], [0.0, scale * 24.0]];
    for (c, thrown) in text.bytes().zip(jolt) {
        let uv = glyph_uv(c as i32 - '0' as i32);
        let mut q = [[0.0f32; 2]; 4];
        for ((v, c), j) in q.iter_mut().zip(corners).zip(thrown) {
            let [x, y] = j.map(|j| j * 10.0 * shake * size);
            *v = [p[0] + c[0] + x, p[1] + c[1] + y];
        }
        out.push(Quad { tex, blend: 3, pos: q, uv, color: [col[0], col[1], col[2], a], clip: None });
        p[0] += scale * 10.0;
    }
}

/// The rows moved on by `dt`: each number older, gone past its life or
/// its row's top; each rising, and pushed up to clear the newer one
/// under it.
fn step_rows(rows: &mut Vec<Row>, dt: f32) {
    for r in rows.iter_mut() {
        r.time += dt / ROW_LIFE;
    }
    for side in 0..2u8 {
        let mut floor: Option<f32> = None;
        for r in rows.iter_mut().rev().filter(|r| r.side == side) {
            r.lift = (r.time * ROW_RISE).max(floor.unwrap_or(f32::MIN));
            // the next one up clears this one's digits
            floor = Some(r.lift + 24.0 * 1.15 * r.size + 2.0);
        }
    }
    rows.retain(|r| r.time <= 1.0 && r.lift <= ROW_TOP);
}

/// The middle of the row of `side`, across the frame.
fn row_x(side: u8) -> f32 {
    320.0 + if side == 0 { -ROW_DX } else { ROW_DX }
}

/// The disc's damage texture only supplies digits. Use the UI's white texel
/// for a sign and a dark backing, in the same space and fade as the digits.
fn decorate(digits: &mut Vec<Quad>, white: Option<usize>, amount: i32, vision: &crate::accessibility::Vision) {
    let sign = amount != 0 && vision.cue(crate::accessibility::Cue::Signs);
    if !sign && !vision.contrast { return; }
    let (Some(tex), Some(first)) = (white, digits.first().copied()) else { return };
    let scale = (first.pos[2][1] - first.pos[0][1]) / 24.0;
    let [x,y] = first.pos[0];
    let dx = if sign { 6.0 * scale } else { 0.0 };
    let right = digits.last().unwrap().pos[2][0] + dx;
    for digit in digits.iter_mut() {
        for p in &mut digit.pos { p[0] += dx; }
    }
    let rect = |l,t,r,b,color| Quad {
        tex, blend: 3, pos: [[l,t],[r,t],[r,b],[l,b]], uv: [[0.5;2];4], color, clip: None,
    };
    let left = x - dx;
    let mid = y + 12.0*scale;
    if vision.contrast {
        let bg = [0.0,0.0,0.0,first.color[3]];
        digits.insert(0, rect(left-scale, y, right+scale, y+24.0*scale, bg));
    }
    if sign {
        let mark = |s: f32, c| {
            let radius = (5.0+s)*scale;
            let thick = (1.4+s)*scale;
            let center = left+5.0*scale;
            [rect(center-radius,mid-thick,center+radius,mid+thick,c),
             rect(center-thick,mid-radius,center+thick,mid+radius,c)]
        };
        for (s,c) in [(1.0,[0.0,0.0,0.0,first.color[3]]),(0.0,first.color)] {
            let [h,v] = mark(s,c);
            digits.push(h);
            if amount > 0 { digits.push(v); }
        }
    }
}

/// A row number's colour: the patch's, else the game's (green a heal,
/// yellow one on the player, white one it made).
fn row_color(r: &Row) -> [f32; 4] {
    if let Some([red, g, b]) = r.rgb {
        [red as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0]
    } else if r.amount > 0 {
        [0.0, 1.0, 0.0, 1.0]
    } else if r.side != 0 {
        [0.8, 0.8, 0.1, 1.0]
    } else {
        [1.0, 1.0, 1.0, 1.0]
    }
}

/// A row number's digits about its point (centred on it): the game's glyphs
/// at 1.15 times its first size (and `size`), popping in from 1.5 over the
/// first 0.1 of its life, fading in over that and out over the last 0.3; no
/// shake.
fn draw_row(out: &mut Vec<Quad>, tex: usize, amount: i32, col: [f32; 4], t: f32, size: f32) {
    let a = if t < 0.08 {
        t / 0.08
    } else if t > 0.7 {
        (1.0 - t) / 0.3
    } else {
        1.0
    }
    .clamp(0.0, 1.0);
    let scale = (1.15 + 0.35 * (1.0 - t / 0.1).max(0.0)) * size;
    let text = amount.wrapping_abs().to_string();
    let mut x = -(text.len() as f32) * 10.0 * 0.5 * scale - scale;
    let y = -12.0 * scale;
    for c in text.bytes() {
        let pos = [[x, y], [x + scale * 12.0, y], [x + scale * 12.0, y + scale * 24.0], [x, y + scale * 24.0]];
        out.push(Quad { tex, blend: 3, pos, uv: glyph_uv(c as i32 - '0' as i32), color: [col[0], col[1], col[2], a], clip: None });
        x += scale * 10.0;
    }
}

/// Inside the camera's frustum as `Process` tests it (its near 0.1 and far
/// 900), for a point in clip space.
fn in_frustum(h: glam::Vec4) -> bool {
    h.w > 0.1 && h.w <= 900.0 && h.x.abs() <= h.w && h.y.abs() <= h.w
}

/// `GlyphUV`: a digit's four corners in the 4 x 4 grid.
fn glyph_uv(digit: i32) -> [[f32; 2]; 4] {
    let v = (digit >> 2) as f32 * 0.25;
    let u = (digit % 4) as f32 * 0.25;
    [[u, v], [u + 0.25, v], [u + 0.25, v + 0.25], [u, v + 0.25]]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(id: u32) -> impl Fn(u32) -> Option<Target> {
        move |e| (e == id).then_some(Target { pos: [10.0, 0.0, 20.0], slot4: Some([10.5, 2.0, 20.0]) })
    }

    #[test]
    fn accessibility_signs_and_backing_follow_both_layouts() {
        use crate::settings;
        settings::testing::reset(false);
        let mut c = settings::client();
        c.vision.contrast = true;
        settings::set_client(c);
        let mut d = Damage::default();
        let target = |_| Some(Target { pos: [0.0,0.0,0.2], slot4: None });
        d.frame(Some(1), Some(2), 0, Mat4::IDENTITY, target);
        d.add(7, -120, 0);
        d.add_row(120, 1, None, 1.0);
        d.frame(Some(1), Some(2), 33, Mat4::IDENTITY, target);
        let (_, hit) = d.drawn(&d.laid[0]);
        let heal = d.row_numbers(1);
        for q in [&hit, &heal] {
            assert_eq!(q.iter().filter(|d| d.tex == 1).count(), 3);
            assert_eq!(q[0].color[..3], [0.0;3]);
            assert_eq!(q[0].tex, 2);
            assert!(q.iter().all(|d| d.color[3] == q[0].color[3]));
        }
        assert_eq!((hit.len(),heal.len()),(6,8), "backing, three digits and outlined minus or plus");
        assert_eq!(hit[1].color[..3], c.vision.color(crate::accessibility::Ink::Hit).unwrap()[..3]);
        assert_eq!(heal[1].color[..3], c.vision.color(crate::accessibility::Ink::Heal).unwrap()[..3]);
        c.vision.contrast = false;
        settings::set_client(c);
        d.frame(Some(1),Some(2),66,Mat4::IDENTITY,target);
        assert_eq!((d.drawn(&d.laid[0]).1.len(), d.row_numbers(1).len()), (3,3));
        settings::testing::reset(false);
    }

    #[test]
    fn numbers_cycle_their_bounce_and_the_list_holds_32() {
        let mut d = Damage::default();
        for k in 0..5 {
            d.add(7, -(k + 1), 0);
        }
        d.add(9, -3, 1);
        let slots: Vec<i16> = d.active.iter().map(|&i| d.numbers[i].slot).collect();
        assert_eq!(slots, [0, 1, 2, 0, 1, 0]);
        assert_eq!(d.slot, [2, 1]);
        for _ in 0..40 {
            d.add(7, -1, 0);
        }
        assert_eq!(d.len(), 32);
        // the 26 that fitted moved the slot; the 14 that did not, did not
        assert_eq!(d.slot[0], (2 + 26) % 3);
    }

    /// Split Rows: the player's hits go left, what lands on it right, beside
    /// the frame's middle and whatever the view; a new one at the foot pushes
    /// the older up so no two cover each other; 40 at most, the oldest giving
    /// way; gone after 1.3 s.
    #[test]
    fn split_rows_stack_beside_the_player_and_hold_40() {
        let mut d = Damage::default();
        let none = |_: u32| None::<Target>;
        d.frame(Some(1), None, 0, Mat4::IDENTITY, none);
        d.add_row(-47, 0, None, 1.0);
        d.frame(Some(1), None, 100, Mat4::IDENTITY, none);
        d.add_row(-52, 0, None, 1.0);
        d.add_row(-22, 1, None, 1.0);
        d.add_row(96, 1, None, 1.0);
        for k in 0..4 {
            d.frame(Some(1), None, 200 + k * 33, Mat4::IDENTITY, none);
        }
        // the classic list is untouched: none over a creature, nothing placed
        assert!(d.active.is_empty() && d.laid.is_empty());
        assert!(d.place(Mat4::IDENTITY, (640, 448), |_| None).is_empty());
        let (lcol, rcol) = (d.row_column(0).unwrap(), d.row_column(1).unwrap());
        let (left, right) = (d.row_numbers(0), d.row_numbers(1));
        let quads: Vec<Quad> = left.iter().chain(&right).copied().collect();
        assert_eq!(quads.len(), 2 + 2 + 2 + 2, "four numbers of two digits");
        let mid = |q: &Quad| (q.pos[0][0] + q.pos[2][0]) * 0.5;
        let (left, right): (Vec<&Quad>, Vec<&Quad>) = (left.iter().collect(), right.iter().collect());
        assert_eq!((left.len(), right.len()), (4, 4));
        // each column unseen, and round its numbers
        for (col, nums) in [(lcol, &left), (rcol, &right)] {
            assert_eq!(col.color[3], 0.0);
            assert!(nums.iter().all(|q| q.pos.iter().all(|p| p[0] >= col.pos[0][0] && p[0] <= col.pos[2][0] && p[1] >= col.pos[0][1] && p[1] <= col.pos[2][1])));
        }
        assert!(left.iter().all(|q| mid(q) > 320.0 - ROW_DX - 40.0 && mid(q) < 320.0 - ROW_DX + 40.0));
        assert!(right.iter().all(|q| mid(q) > 320.0 + ROW_DX - 40.0 && mid(q) < 320.0 + ROW_DX + 40.0));
        // the colours: white made, green healed, yellow taken
        assert_eq!(left[0].color[..3], [1.0, 1.0, 1.0]);
        assert!(right.iter().any(|q| q.color[..3] == [0.0, 1.0, 0.0]) && right.iter().any(|q| q.color[..3] == [0.8, 0.8, 0.1]));
        // in each row the newer number's digits are wholly under the older's
        for side in 0..2u8 {
            let lifts: Vec<f32> = d.rows.iter().filter(|r| r.side == side).map(|r| r.lift).collect();
            assert!(lifts[0] - lifts[1] >= 24.0 * 1.15, "row {side}: {lifts:?}");
        }
        // the column stays put while numbers come and go
        d.add_row(-5, 0, None, 1.0);
        d.frame(Some(1), None, 340, Mat4::IDENTITY, none);
        assert_eq!(d.row_column(0).unwrap().pos, lcol.pos);
        // 40 at most, the oldest giving way
        for k in 0..50 {
            d.add_row(-(k + 1), (k % 2) as u8, None, 1.0);
        }
        assert_eq!(d.rows.len(), ROW_POOL);
        assert_eq!(d.rows[0].amount, -11, "the first 10 given way");
        // and all gone after their 1.3 s
        for k in 0..60 {
            d.frame(Some(1), None, 400 + k * 33, Mat4::IDENTITY, none);
        }
        assert!(d.rows.is_empty() && d.row_numbers(0).is_empty() && d.row_numbers(1).is_empty());
    }

    /// Combat Text's two choices and their `client.opt` keys.
    #[test]
    fn combat_text_layouts_step_and_keep() {
        assert_eq!(Layout::default(), Layout::Classic);
        assert_eq!((Layout::Classic.step(), Layout::Split.step()), (Layout::Split, Layout::Classic));
        for l in [Layout::Classic, Layout::Split] {
            assert_eq!(Layout::from_key(l.key()), Some(l));
        }
        assert_eq!(Layout::from_key("rows"), None);
    }

    #[test]
    fn the_digit_grid_is_four_by_four() {
        assert_eq!(glyph_uv(0)[0], [0.0, 0.0]);
        assert_eq!(glyph_uv(5)[0], [0.25, 0.25]);
        assert_eq!(glyph_uv(9)[2], [0.5, 0.75]);
        // control: column-major would put 1 under 0
        assert_ne!(glyph_uv(1)[0], [0.0, 0.25]);
    }

    #[test]
    fn the_delta_is_capped_and_averaged_over_eight_frames() {
        let mut d = Damage::default();
        assert_eq!(d.delta(1000), 0.0);
        assert_eq!(d.delta(1033), 0.033 * 0.125);
        // a 2-second stall counts as 0.1
        let s = d.delta(3033);
        assert!((s - (0.033 + 0.1) * 0.125).abs() < 1e-7, "{s}");
    }

    #[test]
    fn a_number_floats_from_slot_4_for_a_second_then_frees() {
        let mut d = Damage::default();
        d.add(5, -12, 0);
        d.add(5, 40, 1);
        d.add(6, -1, 1);
        let mut frames = 0;
        let mut first = None;
        for f in 0..200 {
            let shown = d.step(f * 33, at(5));
            if f == 20 {
                first = Some(shown.clone());
            }
            if d.len() == 0 {
                break;
            }
            frames += 1;
        }
        // the one over entity 6 went at once; the others a second or so on
        assert!((28..=45).contains(&frames), "{frames} frames");
        assert_eq!(d.free.len(), 32);
        let s = first.unwrap();
        assert_eq!(s.len(), 2);
        // over the slot, bounced: entity 5 at (10, 0, 20), slot 4 at (10.5, 2, 20)
        assert_eq!((s[0].at.x, s[0].at.z), (10.5, 20.0));
        let bounce0 = (s[0].time * 3.1415 * 0.7).sin() * 0.8;
        assert_eq!(s[0].at.y, 2.0 + bounce0);
        assert_eq!((s[0].color, s[1].color), ([1.0, 1.0, 1.0, 1.0], [0.0, 1.0, 0.0, 1.0]));
        // the heal is its side's (z 1) first: bounce slot 0 as well
        let bounce1 = (s[1].time * 3.1415 * 0.7).sin() * 0.8;
        assert_eq!(s[1].at.y, 2.0 + bounce1);
    }

    /// A number a server's patch coloured (the reference server's S2) is drawn in that
    /// colour, hit or heal, made or taken; one with none in the game's (the
    /// control).
    #[test]
    fn a_patchs_colour_is_the_numbers() {
        let mut d = Damage::default();
        let at = |id: u32| move |e: u32| (e == id).then_some(Target { pos: [0.0; 3], slot4: None });
        d.add_colored(5, -30, 0, Some([255, 128, 0]));
        d.add_colored(5, 12, 1, Some([0, 0, 255]));
        d.add(5, -30, 0);
        let s = d.step(33, at(5));
        assert_eq!(s.len(), 3);
        assert_eq!(s[0].color, [1.0, 128.0 / 255.0, 0.0, 1.0]);
        assert_eq!(s[1].color, [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(s[2].color, [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn the_digits_grow_fade_and_stop_shaking() {
        let mut d = Damage::default();
        let quads = |d: &mut Damage, t: f32| {
            let mut out = Vec::new();
            d.draw(&mut out, 0, [320.0, 224.0], -123, [1.0; 4], t, 1.0);
            out
        };
        // past 0.6 s, still: the corners exact
        let q = quads(&mut d, 0.7);
        assert_eq!(q.len(), 3);
        let s = 0.7f32 * 1.2 + 0.9;
        let p0 = [320.0 - (3.0 * 10.0 * 0.5 * s + s), 224.0 - s * 13.0];
        assert_eq!(q[0].pos[0], p0);
        assert_eq!(q[0].pos[2], [p0[0] + s * 12.0, p0[1] + s * 24.0]);
        assert_eq!(q[1].pos[0][0], p0[0] + s * 10.0);
        assert_eq!(q[0].uv[0], glyph_uv(1)[0]);
        assert!((q[0].color[3] - 0.6).abs() < 1e-6);
        // at 0.1 s it is fading in and every corner is thrown, by up to 10 x 5/6
        let q = quads(&mut d, 0.1);
        assert!((q[0].color[3] - 0.5).abs() < 1e-6);
        let s = 0.1f32 * 1.2 + 0.9;
        let p0 = [320.0 - (3.0 * 10.0 * 0.5 * s + s), 224.0 - s * 13.0];
        let off = [q[0].pos[0][0] - p0[0], q[0].pos[0][1] - p0[1]];
        assert!(off[0].abs() <= 10.0 * (1.0 - 0.1 / 0.6) && off[1].abs() <= 10.0 * (1.0 - 0.1 / 0.6));
        assert!(off != [0.0, 0.0], "a shaking digit's corner did not move");
        // eight rand()s a digit, shaking or not
        let mut a = Damage::default();
        let mut b = Damage::default();
        quads(&mut a, 0.7);
        for _ in 0..24 {
            b.rand.rand();
        }
        assert_eq!(a.rand.0, b.rand.0);
    }

    /// A number's size (`numsize`) grows or shrinks all of it, its shake
    /// too, about where it floats, at every moment of its second, and changes
    /// nothing else (its colour and fade, its `rand()`s); 1 is the game's to
    /// the bit. It is kept from when the number came to where it is drawn.
    #[test]
    fn a_numbers_size_is_all_of_it_about_its_point() {
        let at = [320.0f32, 224.0];
        let quads = |t: f32, size: f32| {
            let (mut d, mut out) = (Damage::default(), Vec::new());
            d.draw(&mut out, 0, at, -123, [1.0; 4], t, size);
            (out, d.rand.0)
        };
        for t in [0.05f32, 0.3, 0.7] {
            let (game, rand) = quads(t, 1.0);
            for size in [0.5f32, 2.0] {
                let (q, r) = quads(t, size);
                assert_eq!((q.len(), r), (game.len(), rand));
                for (a, b) in game.iter().zip(&q) {
                    assert_eq!((a.color, a.uv), (b.color, b.uv));
                    for (v, w) in a.pos.iter().zip(&b.pos) {
                        for k in 0..2 {
                            let want = at[k] + (v[k] - at[k]) * size;
                            assert!((w[k] - want).abs() < 1e-3, "size {size} at {t}: {} for {want}", w[k]);
                        }
                    }
                }
            }
        }
        // through the frames the game lays out and the display places
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let find = |id: u32| (id == 3).then_some(Target { pos: [0.0, 0.0, -12.0], slot4: None });
        let width = |size: f32| {
            let mut d = Damage::default();
            d.add_sized(3, -8, 0, None, size);
            for f in 0..30 {
                d.frame(Some(7), None, 1000 + f * 33, vp, find);
            }
            let q = d.place(vp, (640, 448), |id| find(id).map(|t| t.pos));
            assert_eq!(q.len(), 1, "one digit, past its shake");
            q[0].pos[1][0] - q[0].pos[0][0]
        };
        let game = width(1.0);
        assert!(game > 10.0, "{game}");
        assert!((width(2.0) - game * 2.0).abs() < 1e-3 && (width(0.5) - game * 0.5).abs() < 1e-3);
    }

    #[test]
    fn only_numbers_in_the_frustum_are_drawn() {
        let view = glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * view;
        let mut d = Damage::default();
        let show = |z: f32, x: f32| Shown { at: Vec3::new(x, 0.0, z), amount: -5, color: [1.0; 4], time: 0.7, size: 1.0, defender: 0, from: Vec3::ZERO, height: 0.0 };
        // ahead, behind, past the far plane, off to the side
        let q = d.quads(&[show(-10.0, 0.0), show(10.0, 0.0), show(-901.0, 0.0), show(-10.0, 50.0)], vp, (640, 480), 0);
        assert_eq!(q.len(), 1);
        // straight ahead is the frame's centre, less the number's offset
        let s = 0.7f32 * 1.2 + 0.9;
        assert!((q[0].pos[0][0] - (320.0 - (10.0 * 0.5 * s + s))).abs() < 1e-3);
    }

    /// Laid out on a frame of the game's and placed through the same view,
    /// the quads are `Draw`'s through that view, its `rand()`s and all; placed
    /// through a view turned since, they follow the number on the screen
    /// (where the game's frame left them they would lag the creature).
    #[test]
    fn numbers_laid_out_once_a_frame_follow_the_view_between() {
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let find = |id: u32| (id == 3).then_some(Target { pos: [1.0, 0.0, -12.0], slot4: Some([1.0, 2.0, -12.0]) });
        let (mut a, mut b) = (Damage::default(), Damage::default());
        a.add(3, -42, 0);
        b.add(3, -42, 0);
        // the same frames through `step` + `quads` and through `frame` + `place`
        let mut drawn = Vec::new();
        let mut placed = Vec::new();
        for t in [1000, 1033, 1067, 1100] {
            let shown = a.step(t, find);
            drawn = a.quads(&shown, vp, (640, 448), 7);
            b.frame(Some(7), None, t, vp, find);
            placed = b.place(vp, (640, 448), |id| find(id).map(|t| t.pos));
        }
        assert_eq!(drawn.len(), 2, "two digits");
        for (d, p) in drawn.iter().zip(&placed) {
            for k in 0..4 {
                assert!((d.pos[k][0] - p.pos[k][0]).abs() < 1e-3 && (d.pos[k][1] - p.pos[k][1]).abs() < 1e-3, "{:?} {:?}", d.pos, p.pos);
            }
            assert_eq!(d.color, p.color);
        }
        assert_eq!(a.rand.0, b.rand.0, "the same rand()s");
        // the view turned a little before the next of the game's frames: the
        // digits move with the point they float over
        let turned = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::new(0.05, 0.0, -1.0), Vec3::Y);
        let moved = b.place(turned, (640, 448), |id| find(id).map(|t| t.pos));
        let dx = moved[0].pos[0][0] - placed[0].pos[0][0];
        assert!(dx < -5.0, "the view turned right, the number moves left ({dx})");
        for (m, p) in moved.iter().zip(&placed) {
            assert!((m.pos[2][0] - m.pos[0][0] - (p.pos[2][0] - p.pos[0][0])).abs() < 1e-3, "the same digit, moved whole");
        }
    }

    /// A creature that runs on between two of the game's frames (a display
    /// faster than 30 Hz) takes its number with it: laid out where it was
    /// and placed where it is drawn now, the number is where one laid out
    /// there would be, digits, bounce and shake alike (F3 20261024-201347,
    /// "pop-up numbers very jittery when moving"). The control: placed from
    /// where it was laid (a creature not found, as every number was placed
    /// before), it stays behind its runner.
    #[test]
    fn a_number_keeps_to_its_creature_between_the_games_frames() {
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let at = |x: f32| move |id: u32| (id == 3).then_some(Target { pos: [x, 0.0, -12.0], slot4: Some([x, 2.0, -12.0]) });
        let (mut was, mut now) = (Damage::default(), Damage::default());
        was.add(3, -42, 0);
        now.add(3, -42, 0);
        for t in [1000, 1033] {
            was.frame(Some(7), None, t, vp, at(1.0));
            now.frame(Some(7), None, t, vp, at(1.5));
        }
        let here = |x: f32| move |id: u32| at(x)(id).map(|t| t.pos);
        let ran = was.place(vp, (640, 448), here(1.5));
        let there = now.place(vp, (640, 448), here(1.5));
        assert_eq!(ran.len(), 2);
        for (a, b) in ran.iter().zip(&there) {
            for k in 0..4 {
                assert!((a.pos[k][0] - b.pos[k][0]).abs() < 1e-3 && (a.pos[k][1] - b.pos[k][1]).abs() < 1e-3, "{:?} {:?}", a.pos, b.pos);
            }
        }
        // the control: from where it was laid, half a unit behind
        let left = was.place(vp, (640, 448), |_| None);
        let dx = there[0].pos[0][0] - left[0].pos[0][0];
        assert!(dx > 5.0, "left behind by {dx} pixels");
        assert_eq!(left.iter().map(|q| q.pos).collect::<Vec<_>>(), was.place(vp, (640, 448), here(1.0)).iter().map(|q| q.pos).collect::<Vec<_>>());
    }

    /// Two eyes take the same numbers from one frame, however often they look:
    /// none is older, moved or shaken anew, and each is where `place` puts it,
    /// off its creature. The control: another of the game's frames moves them.
    #[test]
    fn two_eyes_see_one_frames_numbers() {
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let find = |id: u32| (id == 3).then_some(Target { pos: [1.0, 0.0, -12.0], slot4: Some([1.0, 2.0, -12.0]) });
        let mut d = Damage::default();
        d.add(3, -42, 0);
        d.frame(Some(7), None, 1000, vp, find);
        d.frame(Some(7), None, 1033, vp, find);
        let here = |id: u32| find(id).map(|t| t.pos);
        let look = |d: &Damage| d.standing(here).map(|(at, q)| (at, q.iter().map(|q| (q.pos, q.color)).collect::<Vec<_>>())).collect::<Vec<_>>();
        let (rand, time) = (d.rand.0, d.numbers[d.active[0]].time);
        let left = look(&d);
        assert_eq!(left.len(), 1);
        assert_eq!(left, look(&d), "the right eye's");
        assert_eq!((rand, time), (d.rand.0, d.numbers[d.active[0]].time));
        let flat = d.place(vp, (640, 480), here);
        let h = vp * left[0].0.extend(1.0);
        let [x, y] = render::ui::frame_from_ndc((640, 480), [h.x / h.w, h.y / h.w]);
        assert_eq!(flat.len(), left[0].1.len());
        for (f, (pos, _)) in flat.iter().zip(&left[0].1) {
            assert!((f.pos[0][0] - pos[0][0] - x).abs() < 1e-3 && (f.pos[0][1] - pos[0][1] - y).abs() < 1e-3);
        }
        d.frame(Some(7), None, 1066, vp, find);
        assert_ne!(left, look(&d), "the control: the next frame");
    }

    /// A display faster than the game's 30 a second draws the numbers on their
    /// way (a player's report, 2026-12-28: they stepped at 30 a second at 170):
    /// higher, larger, more faded in and shaken on, from one of the game's frames
    /// to just where the next has them, both layouts. A frame of the game's own
    /// is as it was; no display frame, however late, runs past the next.
    #[test]
    fn numbers_move_between_the_games_frames() {
        let proj = glam::camera::rh::proj::directx::perspective(45f32.to_radians(), 4.0 / 3.0, 0.3, 6000.0);
        let vp = proj * glam::camera::rh::view::look_to_mat4(Vec3::ZERO, Vec3::NEG_Z, Vec3::Y);
        let find = |id: u32| (id == 3).then_some(Target { pos: [1.0, 0.0, -12.0], slot4: Some([1.0, 2.0, -12.0]) });
        let mut d = Damage::default();
        let mut now = 1000;
        let mut frame = |d: &mut Damage| {
            now += 40;
            d.frame(Some(7), None, now, vp, find);
            now
        };
        for _ in 0..9 {
            frame(&mut d); // the delta's mean steady
        }
        d.add(3, -42, 0);
        d.add_row(-42, 0, None, 1.0);
        for _ in 0..2 {
            frame(&mut d);
        }
        let look = |d: &Damage| {
            let (over, row) = (d.place(vp, (640, 448), |id| find(id).map(|t| t.pos)), d.row_numbers(0));
            [over, row].map(|q| {
                assert_eq!(q.len(), 2, "two digits");
                q.iter().map(|q| (q.pos, q.color[3])).collect::<Vec<_>>()
            })
        };
        let near = |a: &[Vec<([[f32; 2]; 4], f32)>; 2], b: &[Vec<([[f32; 2]; 4], f32)>; 2]| {
            a.iter().flatten().zip(b.iter().flatten()).all(|(a, b)| (a.1 - b.1).abs() < 1e-3 && a.0.as_flattened().iter().zip(b.0.as_flattened()).all(|(a, b)| (a - b).abs() < 2e-2))
        };
        for _ in 0..12 {
            let at = d.last.unwrap();
            let was = look(&d);
            d.between(at);
            assert_eq!(look(&d), was, "the game's own frame, as it is");
            let mut on = vec![was.clone()];
            for late in [10, 20, 30, 40] {
                d.between(at + late);
                on.push(look(&d));
            }
            assert!(on.windows(2).all(|w| w[0] != w[1]), "each on its way");
            d.between(at + 90);
            assert_eq!(&look(&d), on.last().unwrap(), "held at the next");
            frame(&mut d);
            let then = look(&d);
            assert!(near(on.last().unwrap(), &then), "{:?} {then:?}", on.last());
            assert!(!near(&was, &then), "the control: a frame moves them");
            // half way is between the two, digit by digit
            for ((a, m), b) in was.iter().flatten().zip(on[2].iter().flatten()).zip(then.iter().flatten()) {
                for ((a, m), b) in a.0.as_flattened().iter().zip(m.0.as_flattened()).zip(b.0.as_flattened()) {
                    assert!((m - (a + b) * 0.5).abs() < 0.35, "{a} {m} {b}");
                }
            }
        }
    }

    /// The next frame's shake is the game's own, looked at early: with the
    /// same numbers up it is what that frame then draws, and looking takes no
    /// `rand()` of the game's.
    #[test]
    fn the_next_shake_is_the_games() {
        let vp = Mat4::IDENTITY;
        let find = |_: u32| Some(Target { pos: [0.0, 0.0, 0.2], slot4: None });
        let (mut d, mut plain) = (Damage::default(), Damage::default());
        for (id, n) in [(3, -42), (4, 118)] {
            d.add(id, n, 0);
            plain.add(id, n, 0);
        }
        d.frame(Some(7), None, 1000, vp, find);
        plain.step(1000, find);
        for n in [-42, 118] {
            roll(&mut plain.rand, n);
        }
        assert_eq!(d.rand.0, plain.rand.0);
        let next: Vec<Jolt> = d.laid.iter().map(|l| l.jolt[1].clone()).collect();
        assert_eq!((next[0].len(), next[1].len()), (2, 3));
        d.frame(Some(7), None, 1033, vp, find);
        assert_eq!(d.laid.iter().map(|l| l.jolt[0].clone()).collect::<Vec<_>>(), next);
    }
}
