//! A texture pack's stand-ins on the world's zones, each kept with only the
//! levels the eye can come to see (Jibrish, 2026-12-29: packs freeze and
//! want a great deal of graphics memory, "maybe we're holding too much for
//! too long rather than whats on screen").
//!
//! The GS takes a texel's level from the depth before the camera alone
//! (`gs_lod_k`), and so does `gs_texel`: with the game's usual bias a surface
//! is on its base out to 79 units, and a pack's texture four times the size
//! is on its own base to 40 and past its two added levels by 79. A zone is
//! drawn out to 900 and more, so nearly all of a pack's added texels were
//! held for surfaces that never sample them. Here a run of a zone's members
//! (`Run`) is bound to its texture without the first levels its distance
//! cannot reach (`skip_at`): the levels sampled are the same texels, so the
//! picture is the same, at a sixteenth of the memory for a texture four
//! times the size. As the eye comes nearer the finer one is loaded ahead of
//! being needed (`LEAD`), written by stripes within the frame's allowance
//! (`modeltex`), and the runs that want it are recorded again a few a frame;
//! what no run is bound to any more is let go after a while (`IDLE`).
//!
//! A stand-in not yet read leaves the game's own texture bound, where before
//! a placeholder of its full size in RGBA8 was made and kept, so a compressed
//! pack's textures took four times their memory whenever a zone was built
//! before they were read (`standin`; still what a user of `texture_shifted`
//! gets).
//!
//! A creature's layers, and what it wears, are bound the same way
//! (`modeltex::Slot`), by the least depth each was drawn at lately; its
//! recoloured textures too, made on the pack's workers (`Recipe`).
//!
//! The whole texture is bound at any distance where something besides the
//! depth picks the level: water (its own gradients), Mipmaps off, an alpha
//! tested layer while a shadow map is cast from it (a caster behind the eye
//! has no depth, so it takes its base), and an opaque one within Material
//! Detail's reach (which fades by the size of the texture bound).

use crate::{GpuGroup, Material, Member, Renderer, TextureSource, Textures, level_shift, packmem, solid, texel_mode};
use glam::Vec3;
use std::collections::BTreeSet;

/// Units nearer than a surface is taken to be: how far the eye may move
/// before the finer levels it then needs are in (a second and more at a run).
pub(crate) const LEAD: f32 = 30.0;
/// And how much farther than that it goes before they are let go of again.
pub(crate) const SLACK: f32 = 25.0;
/// Past this depth Material Detail (`lit.wgsl`'s `surface_detail`) is gone.
const RELIEF: f32 = 120.0;
/// Frames in which every group is looked at once.
pub(crate) const SWEEP: usize = 12;
/// Frames a run waits for the rest of its textures before it is recorded
/// again with those that have come.
const PATIENCE: u64 = 20;
/// Milliseconds a frame of recording runs again, one at least.
const RECORDING: f64 = 1.5;
/// Frames nothing draws a part before it is let go, room or not.
pub(crate) const IDLE: u64 = 600;
/// Frames before a part that could not be made is asked for again.
pub(crate) const AGAIN: u64 = 900;
/// Boxes a use keeps at most, neighbours joined past it.
const BOXES: usize = 48;

/// Where in a stand-in's key (`LibraryTextures::key`: the DictID, the disc's
/// bit 32, the pack's generation from bit 40) the levels left out are.
const PART_AT: u32 = 33;
const PART_BITS: u64 = 0x7F << PART_AT;

/// The key of the stand-in under `key` without its first `skip` levels.
pub fn part_key(key: u64, skip: u32) -> u64 {
    key & !PART_BITS | u64::from(skip + 1) << PART_AT
}

/// Whether `key` is a part's (`part_key`).
pub fn is_part(key: u64) -> bool {
    key & PART_BITS != 0 && key >> 62 == 0
}

/// How many of its first levels a stand-in of `full` may be bound without:
/// down to its surface's size, a level left at least and the base in whole
/// blocks (a BCn texture's rule, kept for all).
pub(crate) fn most_skipped(full: (u32, u32, u32), native: (u32, u32)) -> u32 {
    let most = level_shift((full.0, full.1), Some(native)).max(0.0).floor() as u32;
    (0..=most.min(full.2.saturating_sub(1))).take_while(|&k| k == 0 || (full.0 >> k) % 4 == 0 && (full.1 >> k) % 4 == 0 && full.0 >> k > 0 && full.1 >> k > 0).last().unwrap_or(0)
}

/// How many first levels no sample `depth` or farther before the camera
/// reads: the level there is `log2(depth) + reach` (`gs_texel`; `reach` the
/// layer's K and the texture's shift), and it blends the two round it.
pub(crate) fn skip_at(depth: f32, reach: f32, most: u32) -> u32 {
    let lod = depth.max(1e-6).log2() + reach;
    // (a hair under a whole level is not that level)
    (lod - 1e-3).floor().clamp(0.0, most as f32) as u32
}

fn distance((lo, hi): (Vec3, Vec3), p: Vec3) -> f32 {
    (lo - p).max(p - hi).max(Vec3::ZERO).length()
}

/// A material's stand-in, where it is bound by parts.
#[derive(Clone)]
pub(crate) struct Part {
    /// The whole stand-in's key.
    key: u64,
    most: u32,
    reach: f32,
    /// The part bound and its hold; none, the game's own.
    have: Option<(u32, packmem::Hold)>,
}

/// One texture as a run of a group uses it: where, and what is bound.
pub(crate) struct Use {
    run: usize,
    id: i32,
    part: Part,
    water: bool,
    opaque: bool,
    /// The least alpha of its layers' colours (`solid`).
    tint: f32,
    boxes: Vec<(Vec3, Vec3)>,
    /// Its materials: member, batch, pass.
    at: Vec<(u32, u32, u32)>,
    /// The part to bind when its run is recorded again.
    next: Option<u32>,
    /// A better one is asked for and not in yet.
    waits: bool,
    /// The pack has nothing for it after all.
    dead: bool,
}

/// What a group keeps of its textures' parts.
#[derive(Default)]
pub(crate) struct Uses {
    uses: Vec<Use>,
    /// Runs to record again, and the frame the first was found.
    stale: BTreeSet<usize>,
    since: u64,
    /// An alpha tested layer's texture changed: the shadows' casters too.
    recast: bool,
}

/// What a recoloured texture is made from its source's levels by, on whatever
/// thread: every level in, every level out.
pub type Recipe = std::sync::Arc<dyn Fn(Vec<esf::Image>) -> Vec<esf::Image> + Send + Sync>;

/// The renderer's own: where the sweep is, and the eye as last drawn from.
#[derive(Default)]
pub(crate) struct Sweep {
    next: usize,
    /// The eye, and the cosine of the widest angle it sees off its axis.
    pub eye: std::cell::Cell<Option<(Vec3, f32)>>,
    /// Runs recorded again, casters made again, parts asked for: this run's.
    pub counts: (u64, u64, u64),
}

/// The cosine of the widest angle off its axis a projection sees; none for
/// one with no depth in it (an orthographic one).
pub(crate) fn widest(proj: &glam::Mat4) -> Option<f32> {
    if proj.w_axis.w != 0.0 || proj.x_axis.x == 0.0 || proj.y_axis.y == 0.0 {
        return None;
    }
    let x = (1.0 + proj.z_axis.x.abs()) / proj.x_axis.x.abs();
    let y = (1.0 + proj.z_axis.y.abs()) / proj.y_axis.y.abs();
    Some(1.0 / (1.0 + x * x + y * y).sqrt())
}

/// What a material is bound to (`Renderer::worn`).
pub(crate) struct Worn {
    pub view: Option<wgpu::TextureView>,
    pub shift: f32,
    pub alpha: u8,
    /// What its bind group is kept under.
    pub key: u64,
    pub part: Part,
}

impl Renderer {
    /// Texture `id` for a zone's material, where the pack's is bound by
    /// parts: the part `want` if it is in, else the coarsest that is, else
    /// the game's own. `None` where it is not (`TextureSource::part_size`).
    pub(crate) fn worn(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, id: i32, k: f32, want: Option<u32>, src: &Textures) -> Option<Worn> {
        let full = src.part_size(id)?;
        let native = src.native_size(id)?;
        let key = src.key(id);
        let most = most_skipped(full, native);
        let mut part = Part { key, most, reach: k + level_shift((full.0, full.1), Some(native)), have: None };
        let skip = want.into_iter().chain((0..=most).rev()).find(|&s| matches!(self.textures.get(&part_key(key, s)), Some(Some(_))));
        if let Some(s) = skip {
            let at = part_key(key, s);
            let (view, shift) = self.textures[&at].clone().expect("found above");
            self.collect(at);
            part.have = self.pack.touch(at).map(|h| (s, h));
            return Some(Worn { view: Some(view), shift, alpha: self.texture_alpha.get(&at).copied().unwrap_or(0), key: at, part });
        }
        let own = src.own_key(id);
        let (view, shift) = self.own_texture(device, queue, id, src).unzip();
        let alpha = if view.is_some() { self.texture_alpha.get(&own).copied().unwrap_or(0) } else { 255 };
        Some(Worn { view, shift: shift.unwrap_or(0.0), alpha, key: own, part })
    }

    /// The first levels a layer of `reach` drawn at `depth` or farther does
    /// without, as things are drawn now (the module's exceptions); `cut`:
    /// texels of its fail the alpha test.
    pub(crate) fn skip_for(&self, depth: f32, reach: f32, most: u32, opaque: bool, cut: bool) -> u32 {
        let casts = opaque && cut && self.lit_on && (self.sun_on || self.points_on);
        let relief = opaque && self.material_detail && self.lit_on && depth < RELIEF;
        if texel_mode() < 0.5 || casts || relief { 0 } else { skip_at(depth, reach, most) }
    }

    /// The uses of a group's textures that are bound by parts, each by the
    /// run that draws its member, `runs` the members each run draws: of a
    /// terrain recorded in pieces (`parts_of`) the first of them, which
    /// stands for them all (`rebind`).
    pub(crate) fn uses_of(members: &[Member], runs: impl DoubleEndedIterator<Item = std::ops::Range<usize>> + ExactSizeIterator) -> Uses {
        let mut run_of = vec![0; members.len()];
        for (k, span) in runs.enumerate().rev() {
            run_of[span].fill(k);
        }
        let mut at = std::collections::HashMap::new();
        let mut uses: Vec<Use> = Vec::new();
        for (mi, m) in members.iter().enumerate().filter(|(_, m)| m.instances > 0) {
            for (bi, (_, passes)) in m.batches.iter().enumerate() {
                let water = m.water.get(bi).copied().unwrap_or(false);
                for (pi, p) in passes.iter().enumerate() {
                    let Some(part) = &p.part else { continue };
                    let opaque = p.blend == 0;
                    let k = *at.entry((run_of[mi], part.key, part.reach.to_bits(), water, opaque)).or_insert_with(|| {
                        uses.push(Use { run: run_of[mi], id: p.layer.texture, part: part.clone(), water, opaque, tint: 1.0, boxes: Vec::new(), at: Vec::new(), next: None, waits: false, dead: false });
                        uses.len() - 1
                    });
                    let u = &mut uses[k];
                    u.tint = u.tint.min(p.tint);
                    u.at.push((mi as u32, bi as u32, pi as u32));
                    match m.chunks.get(bi) {
                        Some(c) if !c.is_empty() => u.boxes.extend(c.iter().map(|c| (c.lo, c.hi))),
                        _ if m.moves => u.boxes.extend(m.bounds),
                        _ => u.boxes.extend_from_slice(&m.boxes),
                    }
                }
            }
        }
        for u in &mut uses {
            while u.boxes.len() > BOXES {
                u.boxes = u.boxes.chunks(2).map(|c| c.iter().copied().reduce(|(a, b), (c, d)| (a.min(c), b.max(d))).expect("a chunk of one at least")).collect();
            }
        }
        Uses { uses, ..Default::default() }
    }

    /// The zones' textures looked over, a twelfth of the groups a frame: the
    /// parts their distance wants asked for, those in bound (their runs
    /// recorded again within the frame's allowance). `at` is where the eye is
    /// taken to be until something has been drawn. Called each frame, after
    /// the zones have streamed.
    pub fn tend_detail<'a>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, groups: impl Iterator<Item = &'a mut GpuGroup>, at: Vec3, src: &Textures) {
        let Some(generation) = crate::pack().map(|p| p.generation()) else { return };
        let mut groups: Vec<&mut GpuGroup> = groups.filter(|g| g.uses.uses.first().is_some_and(|u| u.part.key >> 40 & 0xFF_FFFF == generation)).collect();
        if groups.is_empty() {
            return;
        }
        let (eye, cos) = self.sweep.eye.get().unwrap_or((at, 0.4));
        let n = groups.len();
        for k in 0..n.div_ceil(SWEEP) {
            let g = &mut groups[(self.sweep.next + k) % n];
            self.look_over(&mut g.uses, eye, cos, src);
        }
        self.sweep.next = (self.sweep.next + n.div_ceil(SWEEP)) % n;
        let (started, now) = (web_time::Instant::now(), self.pack.frame());
        for g in groups {
            while let Some(&run) = g.uses.stale.iter().find(|&&r| now > g.uses.since + PATIENCE || !g.uses.uses.iter().any(|u| u.run == r && u.waits)) {
                if started.elapsed().as_secs_f64() * 1e3 > RECORDING {
                    return;
                }
                self.rebind(device, queue, g, run, src);
            }
            if g.uses.recast && g.uses.stale.is_empty() {
                if started.elapsed().as_secs_f64() * 1e3 > RECORDING {
                    return;
                }
                g.uses.recast = false;
                self.recast(device, g);
            }
        }
    }

    /// What each of a group's uses should be bound to from `eye`.
    fn look_over(&mut self, g: &mut Uses, eye: Vec3, cos: f32, src: &Textures) {
        let budget = crate::pack_limits().budget;
        let now = self.pack.frame();
        for u in g.uses.iter_mut().filter(|u| !u.dead) {
            let p = &u.part;
            let alpha = p.have.as_ref().and_then(|(s, _)| self.texture_alpha.get(&part_key(p.key, *s))).copied();
            // alpha tested, once its texels are known
            let cut = u.opaque && alpha.is_some_and(|a| !solid(a, u.tint));
            let d = u.boxes.iter().map(|&b| distance(b, eye)).fold(f32::MAX, f32::min);
            let want = |lead: f32| {
                if u.water { 0 } else { self.skip_for((d - lead).max(0.0) * cos, p.reach, p.most, u.opaque, cut) }
            };
            let near = want(LEAD);
            let target = match p.have {
                Some((h, _)) if near >= h => want(LEAD + SLACK).max(h),
                _ => near,
            };
            let key = part_key(p.key, target);
            u.waits = false;
            if let Some((h, hold)) = &p.have
                && *h == target
                && self.pack.touch(key).is_some_and(|x| std::sync::Arc::ptr_eq(&x, hold))
            {
                // as wanted; one made smaller for want of room made again
                // once there is plenty
                if self.pack.short_of(key, budget - budget / 8) {
                    self.let_go(key);
                }
                continue;
            }
            if matches!(self.textures.get(&key), Some(Some(_))) {
                self.pack.touch(key);
                u.next = Some(target);
            } else {
                u.waits = self.model_textures.requested(key);
                if !u.waits && self.model_textures.refused(key).is_none_or(|f| now > f + AGAIN) {
                    if src.request_part(u.id, key, target) {
                        self.model_textures.register_part(key, src.native_size(u.id));
                        self.sweep.counts.2 += 1;
                        u.waits = true;
                    } else {
                        u.dead = true;
                    }
                }
                // meanwhile one coarser that is in, over the game's own
                u.next = if p.have.is_none() { (target + 1..=p.most).find(|&s| matches!(self.textures.get(&part_key(p.key, s)), Some(Some(_)))) } else { None };
            }
            if u.next.is_some() && g.stale.insert(u.run) && g.stale.len() == 1 {
                g.since = now;
            }
        }
    }

    /// Run `run` of `g` bound to the parts found for it and recorded again.
    fn rebind(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, g: &mut GpuGroup, run: usize, src: &Textures) {
        let mut uses = std::mem::take(&mut g.uses);
        uses.stale.remove(&run);
        uses.since = self.pack.frame();
        let mut changed = false;
        for u in uses.uses.iter_mut().filter(|u| u.run == run) {
            let Some(next) = u.next.take() else { continue };
            for &(m, b, p) in &u.at {
                let old = &g.members[m as usize].batches[b as usize].1[p as usize];
                let (layer, decal, was_solid) = (old.layer.clone(), old.decal, old.solid);
                let new = self.material_at(device, queue, &layer, src, decal, Some(next));
                uses.recast |= new.blend == 0 && (new.solid != was_solid || !new.solid);
                if let Some(part) = &new.part {
                    u.part.have = part.have.clone();
                }
                g.members[m as usize].batches[b as usize].1[p as usize] = new;
            }
            changed = true;
        }
        if changed {
            self.sweep.counts.0 += 1;
            // (a terrain in pieces: every one of them)
            let span = g.runs[run].part.span.clone();
            for k in (run..g.runs.len()).take_while(|&k| k == run || g.runs[k].part.span == span).collect::<Vec<_>>() {
                g.runs[k] = self.record_group_run(device, g, g.runs[k].part.clone());
            }
            // what every run is bound to now, held while it is
            let mut holds: Vec<packmem::Hold> = Vec::new();
            for (_, h) in uses.uses.iter().filter_map(|u| u.part.have.as_ref()) {
                if !holds.iter().any(|x| std::sync::Arc::ptr_eq(x, h)) {
                    holds.push(h.clone());
                }
            }
            g.part_holds = holds;
        }
        g.uses = uses;
    }

    /// `g`'s casters recorded again: an alpha tested layer's texture changed.
    fn recast(&mut self, device: &wgpu::Device, g: &mut GpuGroup) {
        self.sweep.counts.1 += 1;
        // Light Shadows' kept maps are of the texture before
        g.id = crate::GROUP_ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // what is traced takes its cutouts' masks as the group was uploaded
        let traced = g.sun.take().and_then(|s| s.rt);
        g.sun = self.sun_drawn().map(|(_, sun)| match traced {
            Some(rt) => sun.kept_casters(rt),
            None => sun.casters(self, device, g),
        });
        g.sun_gen = self.sun_gen;
    }

    /// Runs recorded again, casters made again and parts asked for so far.
    pub fn detail_counts(&self) -> (u64, u64, u64) {
        self.sweep.counts
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A part's key is no other part's, not the whole's, keeps the pack's
    /// generation where `packmem::Budget::stale` reads it, and is told.
    #[test]
    fn a_parts_key_is_its_own() {
        let whole = 0x1234_5678u64 | 1 << 32 | 7 << 40;
        let keys: Vec<u64> = (0..5).map(|s| part_key(whole, s)).collect();
        for (i, k) in keys.iter().enumerate() {
            assert!(is_part(*k) && !keys[..i].contains(k) && *k != whole);
            assert_eq!(k >> 40, 7);
            assert_eq!(k & !PART_BITS, whole);
        }
        assert!(!is_part(whole));
        assert!(!is_part(part_key(1 << 63 | whole, 2)), "a recolour's key is a hash");
    }

    /// No sample at a depth reads a level that is left out there: the level
    /// `gs_texel` takes blends `floor(lod)` and the next, so the first read
    /// is `floor(lod)`, held to at every depth out to 2,000 for the game's
    /// usual bias and others. The control: one more left out is read.
    #[test]
    fn what_is_left_out_is_never_sampled() {
        for bias in [0.4, 0.8, 1.0, 1.1] {
            for shift in 0..4u32 {
                let reach = crate::gs_lod_k(bias) + shift as f32;
                let mut left = 0;
                for i in 1..20_000 {
                    let depth = i as f32 * 0.1;
                    let first = (depth.log2() + reach).max(0.0).floor() as u32;
                    let s = skip_at(depth, reach, shift);
                    assert!(s <= first, "bias {bias} shift {shift} depth {depth}: {s} left out, {first} read");
                    // and no more kept than a level's edge accounts for
                    assert!(s + 1 >= first.min(shift));
                    left += s;
                }
                assert!(shift == 0 || left > 0, "something is left out far off");
            }
        }
        // the game's bias, a texture four times the size: whole to 40, a
        // level less to 79, its surface's size past it
        let reach = crate::gs_lod_k(0.8) + 2.0;
        assert_eq!([39.0, 41.0, 79.0, 80.0, 900.0].map(|d| skip_at(d, reach, 2)), [0, 1, 1, 2, 2]);
    }

    /// How far a stand-in may be cut: to its surface's size, in whole blocks.
    #[test]
    fn a_part_is_never_smaller_than_the_surface() {
        assert_eq!(most_skipped((512, 256, 10), (128, 64)), 2);
        assert_eq!(most_skipped((128, 64, 8), (128, 64)), 0);
        assert_eq!(most_skipped((64, 64, 7), (128, 128)), 0, "a smaller stand-in");
        assert_eq!(most_skipped((16, 16, 5), (2, 2)), 2, "4 x 4 at the least");
        assert_eq!(most_skipped((512, 512, 1), (128, 128)), 0, "one level");
        assert_eq!(most_skipped((300, 300, 9), (100, 100)), 0, "150 is not in blocks");
    }

    /// The corner of a 55 degree, 16:9 view is seen at two thirds of its
    /// distance; an orthographic one (the indoor map's) has no depth.
    #[test]
    fn the_widest_angle_of_a_view() {
        let p = glam::camera::rh::proj::directx::perspective(55f32.to_radians(), 16.0 / 9.0, 1.0, 1000.0);
        let c = widest(&p).unwrap();
        let t = (55f32.to_radians() / 2.0).tan();
        assert!((c - 1.0 / (1.0 + t * t * (1.0 + (16.0f32 / 9.0).powi(2))).sqrt()).abs() < 1e-5, "{c}");
        assert!(widest(&glam::camera::rh::proj::directx::orthographic(-1.0, 1.0, -1.0, 1.0, 0.1, 9.0)).is_none());
    }
}
