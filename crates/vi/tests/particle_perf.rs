//! The spells' particles' cost on the CPU (Spell Effects, `System::set_limit`),
//! measured: a `System<Ee>` (the EE's float model, as the spells' system runs)
//! full of 2,000 (the game's, Spell Effects 24), 5,333 (64), 8,000 (96) and
//! 16,000 live particles, a hundred to an emitter, and `render` (each moved,
//! slowed, pulled down, aged, grown and handed out as a billboard) timed a
//! frame at a time: the median and the mean over 300 frames of 33 ms, after
//! 30 to warm up. Each size twice: the default definition with gravity and
//! friction, and the same with an attractor on every emitter (a normalise a
//! particle more, the dearest case). The particles live 1,000 s, so none dies
//! and every frame moves them all.
//! Ignored by default (a timing, not a check): run with
//! `cargo test -p vi --release --test particle_perf -- --ignored --nocapture`.

use std::time::Instant;
use vi::csprite::Rand;
use vi::fpu::{Ee, F};
use vi::particle::{Definition, System};
use vi::vect::Vect3;

/// A system holding exactly `n` live particles, a hundred to an emitter.
fn full(n: usize, attractor: bool) -> System<Ee> {
    let mut s = System::<Ee>::new(0, n);
    let mut d = Definition::<Ee>::default();
    d.attrs.birthrate = F::new(800.0);
    d.attrs.lifespan = F::new(1000.0);
    d.attrs.friction = F::new(0.5);
    d.attrs.velocity_var = F::new(0.5);
    d.attrs.set_gravity_on(1);
    let def = s.add_definition(d);
    let mut rand = Rand(1);
    // an eighth of a second at 800 a second: a hundred each
    s.delta_time = F::new(0.125);
    for k in 0..n.div_ceil(100) {
        let e = s.create_emitter(def);
        let em = s.emitter(e);
        em.set_location(Vect3::of(k as f32 * 3.0, 1.0, 0.0));
        if attractor {
            em.attractor = Some((Vect3::of(k as f32 * 3.0, 2.0, 1.0), F::new(4.0)));
        }
        s.update(e, &mut rand);
    }
    assert_eq!(s.live(), n, "full");
    s
}

/// `render`'s milliseconds a frame: (median, mean, billboards a frame).
fn time(s: &mut System<Ee>) -> (f64, f64, usize) {
    let mut t = 0i64;
    let mut drawn = 0;
    for _ in 0..30 {
        t += 33;
        drawn = s.render(t).iter().map(|(_, b)| b.len()).sum();
    }
    let mut ms = Vec::with_capacity(300);
    for _ in 0..300 {
        t += 33;
        let at = Instant::now();
        let out = s.render(t);
        ms.push(at.elapsed().as_secs_f64() * 1000.0);
        std::hint::black_box(out);
    }
    let mean = ms.iter().sum::<f64>() / ms.len() as f64;
    ms.sort_by(f64::total_cmp);
    (ms[ms.len() / 2], mean, drawn)
}

#[test]
#[ignore]
fn spell_particles_render_cost() {
    if cfg!(debug_assertions) {
        eprintln!("(a debug build: run with --release for the numbers that count)");
    }
    for (n, setting) in [(2000, "24, the game's"), (5333, "64, the default"), (8000, "96"), (16000, "twice 96")] {
        for attractor in [false, true] {
            let mut s = full(n, attractor);
            let (median, mean, drawn) = time(&mut s);
            assert_eq!(drawn, n, "every one drawn");
            assert_eq!(s.live(), n, "none died");
            println!("{n:>6} particles (Spell Effects {setting}){}: render {median:.3} ms a frame median, {mean:.3} mean", if attractor { ", attractors" } else { "" });
        }
    }
}
