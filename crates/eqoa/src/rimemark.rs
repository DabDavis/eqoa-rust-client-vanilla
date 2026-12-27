//! Rime Mark and Cinder Brand warnings. Draw from the current pose on every
//! frame, independently of name filtering, the target and the buff window.
use super::Play;
use crate::cinderpool::MarkKind;
use glam::{Mat4, Vec2, Vec3};
use render::ui::{Quad, Ui, frame_from_ndc};
use web_time::{Duration, Instant};

type Color = [f32; 4];
const INK: Color = [0.01, 0.025, 0.062, 1.0];
const ICE: Color = [0.26, 0.91, 1.0, 1.0];
const SNOW: Color = [0.97, 1.0, 1.0, 1.0];
const GOLD: Color = [1.0, 0.76, 0.19, 1.0];
const EMBER: Color = [1.0, 0.44, 0.09, 1.0];

impl MarkKind {
    fn style(self) -> (&'static str, Color, Color) {
        match self {
            Self::Rime => ("RIME MARK", ICE, [0.02, 0.17, 0.36, 1.0]),
            Self::Cinder => ("CINDER BRAND", EMBER, [0.21, 0.025, 0.018, 1.0]),
        }
    }
}

impl Play {
    fn rime_head(&self, id: u32) -> Option<[f32; 3]> {
        if id == 0 {
            return if self.self_shown && self.fp_body_eye.is_none() && self.death.is_none() { self.self_name_at } else { None };
        }
        let slot = self.entities.slots.iter().position(|e| e.as_ref().is_some_and(|e| {
            e.id == id && self.in_scene(e) && e.p19 > 0 && e.creature.as_ref().is_some_and(|c| c.p256 == 2)
        }))?;
        let p = self.puppets.get(slot)?.as_ref()?;
        if !p.shown || p.id != id { return None; }
        p.name_at
    }

    /// The marks now: whose, the time left, which, and the solid texture and
    /// the font they are drawn with.
    fn rime_shown(&self) -> Option<(&[u32], Duration, MarkKind, usize, Option<usize>)> {
        let now = Instant::now();
        #[cfg(test)]
        let now = tests::SHOT_TIME.get().unwrap_or(now);
        let (ids, left, kind) = self.rime.marks(self.player.world, now)?;
        let (_, assets, _) = self.hud.as_ref()?;
        Some((ids, left, kind, assets.white?, assets.font))
    }

    /// Where `id`'s mark goes in the world.
    fn rime_at(&self, id: u32) -> Option<[f32; 3]> {
        let mut at = self.rime_head(id)?;
        // The plate normally sits 0.6 above the name node. Use the
        // space below it when the player has their own name hidden.
        if id == 0 && !crate::settings::own_plate() { at[1] -= 0.36; }
        Some(at)
    }

    /// The warning alone: for a HUD apart from the world.
    pub(crate) fn draw_rime_warning(&self, ui: &mut Ui) {
        let Some((ids, left, kind, tex, font)) = self.rime_shown() else { return };
        if ids.contains(&0) && self.death.is_none() {
            warning(ui, tex, font, kind, left, warning_top(&[]));
        }
    }

    /// The marks over heads alone: each place, and its quads round it.
    pub(super) fn rime_standing(&self, ui: &mut Ui) -> Vec<(Vec3, Vec<Quad>)> {
        let Some((ids, _, kind, tex, _)) = self.rime_shown() else { return Vec::new() };
        ids.iter().filter_map(|&id| self.rime_at(id)).map(|at| (Vec3::from(at), round_mark(ui, tex, kind))).collect()
    }

    pub(super) fn draw_rime_marks(&self, ui: &mut Ui, view_proj: Mat4, size: (u32, u32)) {
        let Some((ids, left, kind, tex, font)) = self.rime_shown() else { return };
        let mut heads = [Vec2::ZERO; 4];
        let mut n = 0;
        for &id in ids {
            let Some(at) = self.rime_at(id) else { continue };
            if let Some(center) = project(at, view_proj, size) {
                heads[n] = center;
                n += 1;
            }
        }
        let heads = &heads[..n];
        #[cfg(test)]
        tests::HEADS.set(heads.len());
        // Still readable in first person or with Own Name Plate off.
        if ids.contains(&0) && self.death.is_none() {
            warning(ui, tex, font, kind, left, warning_top(heads));
        }
        for &at in heads {
            mark_icon(ui, tex, at, kind, true);
        }
    }
}

/// How far a mark's middle is over its head, in the frame's pixels.
const ABOVE: f32 = 31.0;

fn project(at: [f32; 3], view_proj: Mat4, size: (u32, u32)) -> Option<Vec2> {
    let clip = (view_proj.as_dmat4() * Vec3::from(at).as_dvec3().extend(1.0)).as_vec4();
    if !clip.is_finite() || clip.w <= 0.0 || clip.z < 0.0 || clip.z > clip.w
        || clip.x.abs() > clip.w || clip.y.abs() > clip.w || size.0 == 0 || size.1 == 0 {
        return None;
    }
    let [x, y] = frame_from_ndc(size, [clip.x / clip.w, clip.y / clip.w]);
    // Leave the name line clear. The point sits just above it.
    Some(Vec2::new(x, y - ABOVE))
}

fn quad(ui: &mut Ui, tex: usize, color: Color, pos: [[f32; 2]; 4]) {
    ui.push_whole(Quad { tex, blend: 3, pos, uv: [[0.5, 0.5]; 4], color, clip: None });
}

fn mark_icon(ui: &mut Ui, tex: usize, at: Vec2, kind: MarkKind, pointer: bool) {
    let (x, y) = (at.x, at.y);
    if pointer {
        for (w, tip, color) in [(9.0, 22.0, INK), (6.0, 20.0, GOLD)] {
            quad(ui, tex, color, [[x-w, y+11.0], [x+w, y+11.0], [x, y+tip], [x, y+tip]]);
        }
    }
    let (_, rim, fill) = kind.style();
    for (radius, color) in [(17.0, INK), (15.5, rim), (13.5, fill)] {
        quad(ui, tex, color, [[x, y-radius], [x+radius, y], [x, y+radius], [x-radius, y]]);
    }
    if kind == MarkKind::Cinder {
        // A forked flame with a white-hot core is distinct even without color.
        let mut fire = |color, points: [[f32; 2]; 4]| {
            quad(ui, tex, color, points.map(|[dx, dy]| [x + dx, y + dy]));
        };
        let red = [1.0, 0.18, 0.025, 1.0];
        fire(red, [[-8., 2.], [0., -6.], [8., 2.], [0., 10.]]);
        fire(red, [[-2., -11.], [3., -6.], [5., 2.], [-4., 2.]]);
        fire(EMBER, [[-7., -5.], [-2., 0.], [-4., 6.], [-8., 2.]]);
        fire(EMBER, [[7., -5.], [8., 2.], [4., 6.], [2., 1.]]);
        fire(GOLD, [[0., -7.], [5., 3.], [0., 9.], [-5., 3.]]);
        fire([1.0, 1.0, 0.85, 1.0], [[1., -2.], [3., 5.], [0., 9.], [-3., 4.]]);
        return;
    }
    let mut stroke = |a: Vec2, b: Vec2, width: f32| {
        let n = (b-a).normalize().perp() * (width * 0.5);
        quad(ui, tex, SNOW, [a-n, b-n, b+n, a+n].map(|p| p.to_array()));
    };
    for i in 0..6 {
        let ray = Vec2::from_angle(std::f32::consts::FRAC_PI_3 * i as f32);
        stroke(at, at + ray * 9.5, 1.9);
        for sign in [-1.0, 1.0] {
            stroke(at + ray * 4.0, at + ray * 6.7 + ray.perp() * (sign * 2.9), 1.5);
        }
    }
}

/// A mark's quads round its head, in the frame's pixels; `ui` is left as it was.
fn round_mark(ui: &mut Ui, tex: usize, kind: MarkKind) -> Vec<Quad> {
    let from = ui.quads.len();
    mark_icon(ui, tex, Vec2::new(0.0, -ABOVE), kind, true);
    ui.quads.split_off(from)
}

fn seconds(left: Duration) -> u64 {
    left.as_secs() + u64::from(left.subsec_nanos() != 0)
}

// Keep the alert below dungeon announcements. If that would cover a
// marker, use the gap above the hotbars instead.
fn warning_top(heads: &[Vec2]) -> f32 {
    let overlaps = |top: f32| heads.iter().filter(|p| (p.x - 320.0).abs() < 106.0
        && p.y + 24.0 > top && p.y - 19.0 < top + 40.0).count();
    if overlaps(104.0) > overlaps(275.0) { 275.0 } else { 104.0 }
}

fn warning(ui: &mut Ui, tex: usize, font: Option<usize>, kind: MarkKind, left: Duration, top: f32) {
    let secs = seconds(left);
    let (title, tint, _) = kind.style();
    let accent = if secs <= 2 { GOLD } else { tint };
    for (x0, y0, x1, y1, color) in [
        (234.0, top, 406.0, top + 40.0, INK),
        (235.0, top + 1.0, 405.0, top + 2.0, accent),
        (235.0, top + 38.0, 405.0, top + 39.0, accent),
        (365.0, top + 7.0, 366.0, top + 33.0, [0.18, 0.42, 0.55, 1.0]),
    ] {
        quad(ui, tex, color, [[x0,y0], [x1,y0], [x1,y1], [x0,y1]]);
    }
    mark_icon(ui, tex, Vec2::new(255.0, top + 20.0), kind, false);
    let Some(font) = font else { return };
    let mut label = |s: &str, mid: f32, y: f32, h: f32, max_w: f32, color| {
        let text = crate::ui::wide(s);
        let f = &ui.fonts[font];
        let width = f.string_width(&text).max(1) as f32;
        let scale = (h / f.height.max(1) as f32).min(max_w / width);
        for q in ui.text_quads(font, mid - width * scale * 0.5, y, scale, color, &text) {
            ui.push_whole(q);
        }
    };
    label(title, 318.0, top + 3.0, 14.0, 87.0, tint);
    label("Move away!", 318.0, top + 18.0, 17.0, 87.0, SNOW);
    label(&format!("{secs}s"), 385.0, top + 9.0, 22.0, 34.0, accent);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cinderpool::Rime;

    // Loading the offline world may itself take longer than the entire cast.
    thread_local! {
        pub(super) static SHOT_TIME: std::cell::Cell<Option<Instant>> = const { std::cell::Cell::new(None) };
        pub(super) static HEADS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    }

    fn packet(world: u8, instance: u32, left: u32, ids: &[u32]) -> Vec<u8> {
        let mut msg = vec![0xff, world];
        msg.extend(instance.to_le_bytes());
        msg.push(3);
        msg.extend(left.to_le_bytes());
        msg.push(ids.len() as u8);
        for id in ids { msg.extend(id.to_le_bytes()); }
        msg
    }

    fn brand(world: u8, instance: u32, left: u32, ids: &[u32]) -> Vec<u8> {
        let mut msg = packet(world, instance, left, ids);
        msg[6] = 4;
        msg
    }

    #[test]
    fn cinder_brand_is_one_carrier_and_only_that_player_gets_the_clock() {
        let mut r = Rime::default();
        let now = Instant::now();
        let later = now + Duration::from_secs(2);
        r.receive(&brand(18, 9, 6000, &[0]), now);
        let (ids, left, kind) = r.marks(18, later).unwrap();
        assert_eq!((ids, seconds(left), kind), (&[0][..], 4, MarkKind::Cinder));
        assert_eq!(kind.style().0, "CINDER BRAND");
        assert!(!r.active(), "the warning is not the pool");
        assert!(r.marks(20, now).is_none());
        r.receive(&brand(18, 9, 4000, &[100010]), later);
        for bad in [brand(18, 9, 2000, &[0, 100010]), brand(18, 9, 0, &[0]),
            brand(18, 10, 0, &[]), packet(18, 9, 0, &[])] {
            r.receive(&bad, later);
            assert_eq!(r.marks(18, later).unwrap().0, &[100010]);
        }
        assert!(r.marks(18, now + Duration::from_secs(6)).is_none());
        r.receive(&brand(18, 9, 0, &[]), later);
        assert!(r.marks(18, later).is_none());
        r.receive(&packet(20, 1, 6000, &[0, 42]), later);
        r.receive(&brand(20, 1, 0, &[]), later);
        assert_eq!(r.marks(20, later).unwrap().2, MarkKind::Rime);
    }

    #[test]
    fn rime_mark_snapshot_follows_slots_and_expires_without_a_clear() {
        let mut r = Rime::default();
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        r.receive(&packet(20, 1, 6000, &[0, 100002, 100003, 100004]), now);
        assert!(!r.active(), "pre-impact marks must not create a pool");
        assert_eq!(r.marks(20, now).unwrap().0, &[0, 100002, 100003, 100004]);
        assert_eq!(seconds(r.marks(20, at(999)).unwrap().1), 6);
        assert_eq!(seconds(r.marks(20, at(1000)).unwrap().1), 5);
        assert!(r.marks(19, now).is_none());
        r.receive(&packet(20, 1, 3000, &[123456]), at(3000));
        assert_eq!(r.marks(20, at(3000)).unwrap().0, &[123456]);
        assert_eq!(seconds(r.marks(20, at(5999)).unwrap().1), 1);
        assert!(r.marks(20, at(6000)).is_none());
    }

    #[test]
    fn rime_mark_bad_packets_and_other_instances_cannot_clear_this_warning() {
        let mut r = Rime::default();
        let now = Instant::now();
        let good = packet(20, 7, 6000, &[0]);
        r.receive(&good, now);
        for len in 0..good.len() { r.receive(&good[..len], now); }
        for bad in [
            packet(20, 7, 5000, &[1,2,3,4,5]), packet(20, 7, 6000, &[0,0]),
            packet(20, 7, 1, &[]), packet(20, 7, 0, &[1]), packet(20, 0, 1000, &[3]),
            packet(20, 8, 0, &[]), packet(19, 7, 0, &[]), packet(20, 7, 15001, &[3]),
        ] {
            r.receive(&bad, now);
            assert_eq!(r.marks(20, now).unwrap().0, &[0]);
        }
        r.receive(&packet(20, 7, 0, &[]), now);
        assert!(r.marks(20, now).is_none());
        r.receive(&good, now);
        r.clear();
        assert!(r.marks(20, now).is_none());
    }

    #[test]
    fn rime_mark_alert_clears_the_overhead_marker() {
        assert_eq!(warning_top(&[]), 104.0);
        assert_eq!(warning_top(&[Vec2::new(315.0, 128.0)]), 275.0);
        assert_eq!(warning_top(&[Vec2::new(315.0, 185.0), Vec2::new(478.0, 111.0)]), 104.0);
    }

    #[test]
    fn rime_mark_tracks_the_drawn_head_without_an_own_plate() {
        let mut p = crate::play::commands::play();
        p.self_shown = true;
        p.self_name_at = Some([0.0, 0.0, 0.5]);
        let screen = |p: &Play| project(p.rime_head(0).unwrap(), Mat4::IDENTITY, (1280, 720)).unwrap();
        assert_eq!(screen(&p), Vec2::new(320.0, 193.0));
        p.self_name_at = Some([0.9, 0.0, 0.5]);
        assert!(screen(&p).x > 640.0, "a visible head on the widescreen edge");
        assert!(p.rime_head(123456).is_none());
        p.self_shown = false;
        assert!(p.rime_head(0).is_none());
        for point in [[0.0, 0.0, -1.0], [2.0, 0.0, 0.5], [f32::NAN, 0.0, 0.5]] {
            assert!(project(point, Mat4::IDENTITY, (640, 480)).is_none());
        }
    }

    /// A mark made round its head is the flat game's moved there, and the HUD
    /// it is made beside is as it was. The control: elsewhere it is not.
    #[test]
    fn a_mark_round_its_head_is_the_flat_one() {
        let _gpu = crate::GPU_TEST.lock().unwrap_or_else(|e| e.into_inner());
        let Some(mut ui) = crate::ui::tests::layer() else {
            eprintln!("SKIP: no graphics adapter");
            return;
        };
        for kind in [MarkKind::Rime, MarkKind::Cinder] {
            ui.begin((640, 480));
            quad(&mut ui, 0, INK, [[1.0; 2]; 4]);
            let round = round_mark(&mut ui, 0, kind);
            assert_eq!(ui.quads.len(), 1);
            let at = project([0.25, 0.1, 0.5], Mat4::IDENTITY, (640, 480)).unwrap();
            mark_icon(&mut ui, 0, at, kind, true);
            let flat = &ui.quads[1..];
            assert_eq!(flat.len(), round.len());
            let off = |by: Vec2| flat.iter().zip(&round).flat_map(|(f, r)| f.pos.into_iter().zip(r.pos)).map(|(f, r)| (Vec2::from(f) - Vec2::from(r) - by).length()).fold(0.0, f32::max);
            assert!(off(at + Vec2::Y * ABOVE) < 1e-3, "{}", off(at + Vec2::Y * ABOVE));
            assert!(off(at) > 30.0, "the control");
        }
    }

    /// With the HUD on its panel: the warning on it and the mark over the head
    /// apart, in the world. The control: another player's mark warns nobody.
    #[test]
    #[ignore = "offline GPU fixture requires a local disc and output directory"]
    fn offline_warning_is_the_panels_and_the_mark_the_worlds() {
        use crate::play::offline_hud_test::{fixture_play, offline_assets};
        use render::wgpu;
        let (lib, _, _) = offline_assets();
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).unwrap();
        let (device, queue) = pollster::block_on(adapter.request_device(&render::packed::device_descriptor(&adapter))).unwrap();
        let mut renderer = render::Renderer::new(&device, &queue, render::TARGET_FORMAT);
        let mut p = fixture_play();
        p.session.conn = None;
        p.take_modules(None);
        p.attach_ui(&mut renderer, &device, &queue, render::TARGET_FORMAT, &lib);
        p.self_shown = true;
        p.self_name_at = Some([3.0, 2.0, 1.0]);
        let ui = renderer.ui.as_mut().unwrap();
        for (id, warned) in [(0, true), (123456, false)] {
            let now = Instant::now();
            p.rime.receive(&packet(p.player.world as u8, 1, 5000, &[id]), now);
            ui.begin(crate::vr::panel::SIZE);
            p.draw_rime_warning(ui);
            assert_eq!(!ui.quads.is_empty(), warned);
            assert!(ui.quads.iter().flat_map(|q| q.pos).all(|[x, y]| (230.0..410.0).contains(&x) && (100.0..150.0).contains(&y)), "in the frame's middle");
            let n = ui.quads.len();
            let marks = p.rime_standing(ui);
            assert_eq!((marks.len(), ui.quads.len()), (usize::from(warned), n));
            if warned {
                assert_eq!(marks[0].0, Vec3::from(p.rime_at(0).unwrap()));
            }
        }
    }

    #[test]
    #[ignore = "offline GPU fixture requires a local disc and output directory"]
    fn offline_rime_mark_png() {
        capture_marks("rime", &[0, 0x200]);
    }

    #[test]
    #[ignore = "offline GPU fixture requires a local disc and output directory"]
    fn offline_cinder_brand_png() {
        capture_marks("brand", &[0]);
        capture_marks("observer", &[0x200]);
    }

    fn capture_marks(name: &str, ids: &[u32]) {
        use crate::play::offline_hud_test::{fixture_play, offline_assets};
        let (mut lib, src, output) = offline_assets();
        crate::settings::testing::reset(false);
        for (pc, size) in [(true, (1280, 720)), (false, (640, 480))] {
            crate::settings::set_ui_mode(pc).unwrap();
            let mut p = fixture_play();
            p.session.conn = None;
            p.session.drdp = drdp::Drdp::create_client(drdp::Addr { ip: [127, 0, 0, 1], port: 5000 }, p.session.now());
            let other = p.entities.slots[1].as_mut().unwrap();
            other.pos = [4958.5, 57.7, 17042.0];
            other.actor_pos = other.pos;
            other.scale = 1.0;
            other.model = crate::viewer::HUMAN as u32;
            other.drawn_model = other.model;
            let c = other.creature.as_mut().unwrap();
            c.p256 = 2;
            c.name = "Raider".into();
            let now = Instant::now();
            SHOT_TIME.set(Some(now));
            HEADS.set(0);
            let encode = if name == "rime" { packet } else { brand };
            p.rime.receive(&encode(p.player.world as u8, 1, if pc { 5000 } else { 2000 }, ids), now);
            let script = crate::viewer::Script { ms: 1000, controls: Default::default() };
            let path = output.join(format!("{name}-{}.png", size.0));
            crate::viewer::shot_with(&mut lib, &src, None, Some(script), size, path.to_str().unwrap(), Some(p)).expect("offline HUD");
            SHOT_TIME.set(None);
            assert_eq!(HEADS.get(), ids.len(), "only the marked players get pointers");
        }
    }
}
