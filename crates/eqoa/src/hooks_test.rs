//! What an observer (`hooks::Observer`) is told: in the order the game does
//! things, at any frame rate, and nothing when there is none. The frame tests
//! run `Play::frame` on a made-up world and a graphics adapter (a software
//! one counts) and SKIP, loudly, without one; the others need neither a disc
//! nor an adapter.

use super::*;
use crate::hooks::Observer;
use std::cell::RefCell;
use std::rc::Rc;

/// What a recorder was told, in order.
#[derive(Clone, Default)]
struct Log(Rc<RefCell<Vec<String>>>);

impl Log {
    fn take(&self) -> Vec<String> {
        std::mem::take(&mut *self.0.borrow_mut())
    }
    fn push(&self, line: String) {
        self.0.borrow_mut().push(line);
    }
}

struct Recorder(Log);

impl Observer for Recorder {
    fn frame(&self, _: &Play, _: &Walker, _: &Library, game_frame: bool) {
        self.0.push(if game_frame { "frame*" } else { "frame" }.into());
    }
    fn event(&self, _: &Play, event: &Event) {
        let text = format!("{event:?}");
        let name = text.split(|c: char| !c.is_alphanumeric()).next().unwrap_or("");
        self.0.push(format!("event:{name}"));
    }
    fn handled(&self, _: &Play) {
        self.0.push("handled".into());
    }
    fn text(&self, text: &str, _: [f32; 4], _: Option<(u16, u16)>) {
        self.0.push(format!("text:{text}"));
    }
    fn hit(&self, _: &Play, attacker: u32, amount: i32, defender: u32, _: Option<[u8; 3]>, _: Option<net::session::NumberTag>) {
        self.0.push(format!("hit:{attacker:x}:{amount}:{defender:x}"));
    }
    fn art_changed(&self) {
        self.0.push("art".into());
    }
}

/// A play with no observer of its own, and one with a recorder.
fn play_with(log: Option<&Log>) -> Play {
    let mut p = commands::play();
    p.target = 0x200;
    p.observers.clear();
    if let Some(log) = log {
        p.observers.push(Box::new(Recorder(log.clone())));
    }
    p
}

/// A world of one empty leaf: enough for `Play::frame` to run.
fn synthetic_walker() -> Walker {
    fn record(kind: u16, children: u32, body: Vec<u8>) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend(kind.to_le_bytes());
        out.extend(1i16.to_le_bytes());
        out.extend((body.len() as i32).to_le_bytes());
        out.extend(children.to_le_bytes());
        out.extend(body);
        out
    }
    let tree = record(0x8230, 0, vec![0; 8]);
    let base = record(0x8200, 1, tree);
    let root = record(0x8000, 1, base);
    let mut lib = esf::Library::new();
    let file = lib.add("synthetic-world", esf::Container::parse_records(root));
    let mut world = vi::world::World::load(&lib, file).unwrap();
    world.leaves.push(0);
    world.zones.push(Default::default());
    Walker::arrive(world, crate::walker::Spawn { pos: [0.; 3], heading: 0., placing: crate::walker::Placing::AsGiven })
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    renderer: Renderer,
    walker: Walker,
    lib: Library,
}

impl Rig {
    fn new() -> Option<Rig> {
        let instance = wgpu::Instance::default();
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("SKIP: no graphics adapter");
            return None;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let renderer = Renderer::new(&device, &queue, render::TARGET_FORMAT);
        Some(Rig { device, queue, renderer, walker: synthetic_walker(), lib: Library::new() })
    }

    /// One frame drawn at `ms`, the game's own or not.
    fn frame(&mut self, p: &mut Play, ms: i64, game_frame: bool) {
        let gpu = Gpu { renderer: &mut self.renderer, device: &self.device, queue: &self.queue };
        p.frame(&mut self.walker, &self.lib, gpu, ms, game_frame, None);
    }
}

/// A server message for the next frame (its opcode, then its body).
fn tell(p: &mut Play, op: u16, body: &[u8]) {
    let mut data = op.to_le_bytes().to_vec();
    data.extend_from_slice(body);
    let ep = p.session.drdp.system_endpoint;
    let dst = p.session.drdp.eps[ep].id;
    p.session.drdp.endpoint_send(ep, dst, &data, drdp::TYPE_GUARANTEED);
}

fn chat(p: &mut Play, text: &str) {
    let mut w = net::stream::Writer::default();
    w.wide(text);
    tell(p, 0x00CE, &w.data);
}

/// A state channel's update (the channel is the message's type).
fn state_channel(p: &mut Play, channel: u8, body: &[u8]) {
    p.session.state = net::session::State::World;
    let ep = p.session.drdp.system_endpoint;
    let dst = p.session.drdp.eps[ep].id;
    p.session.drdp.endpoint_send(ep, dst, body, channel);
}

fn lockout(p: &mut Play, index: u8, token: u32, ms: i32) {
    let mut w = net::stream::Writer::default();
    w.u8(index).u32(token).signed(ms as i64);
    tell(p, 0x00CD, &w.data);
}

/// What the game did with the same script, without a word of the observer's.
fn state(p: &Play) -> (u32, u64, i32) {
    (p.ability_token, p.event_no, p.stats.stat[0])
}

#[test]
fn an_observer_is_told_a_fight_in_order() {
    let Some(mut rig) = Rig::new() else { return };
    let log = Log::default();
    let (mut seen, mut unseen) = (play_with(Some(&log)), play_with(None));
    for p in [&mut seen, &mut unseen] {
        chat(p, "You hit a training dummy for 12 damage.");
        lockout(p, 3, 77, 1500);
        let mut stats = vec![0u8; 4 * 28 + 1];
        stats[0] = 5;
        state_channel(p, 0x42, &stats);
        rig.frame(p, 0, true);
        p.fake_damage("self", 12, "target", 0);
    }
    assert_eq!(
        log.take(),
        ["frame*", "event:Chat", "text:You hit a training dummy for 12 damage.", "handled", "event:AbilityLockout", "handled", "event:State", "handled", "hit:100:12:200"],
        "frame first, then each event with what it told, its handling last"
    );
    // the control: with none, nothing is told, and the game is where it was
    assert_eq!(state(&seen), state(&unseen));
    assert_eq!(state(&unseen).0, 77, "the script did reach the game");
    assert_eq!(state(&unseen).2, 5, "and so did the 0x42 packet");
    assert!(unseen.observers.is_empty() && log.take().is_empty());
}

/// The same script at `hz` frames a second for one second: the frames drawn,
/// the game's own among them, and what the observer was told besides frames.
fn a_second_at(hz: f64) -> (usize, usize, Vec<String>) {
    let Some(mut rig) = Rig::new() else { return (0, 0, Vec::new()) };
    let log = Log::default();
    let mut p = play_with(Some(&log));
    let mut clock = crate::frames::Frames::default();
    let (mut drawn, mut game) = (0, 0);
    let mut told = Vec::new();
    let mut next_word = 0.0;
    for i in 0..hz as usize {
        let ms = i as f64 * 1000.0 / hz;
        // a lockout every 100 ms of the game's time, whatever the rate
        if ms >= next_word {
            lockout(&mut p, 1, drawn as u32 + 1, 500);
            next_word += 100.0;
        }
        let due = clock.due(ms);
        rig.frame(&mut p, ms as i64, due);
        drawn += 1;
        game += due as usize;
        told.extend(log.take().into_iter().filter(|l| !l.starts_with("frame")));
    }
    (drawn, game, told)
}

#[test]
fn an_observer_is_told_the_same_at_30_and_165_hz() {
    let (slow, fast) = (a_second_at(30.0), a_second_at(165.0));
    if slow.0 == 0 {
        return;
    }
    assert_eq!((slow.0, fast.0), (30, 165), "frames drawn");
    assert_eq!((slow.1, fast.1), (30, 30), "the game's own frames, 30 a second at both");
    assert_eq!(slow.2, fast.2, "the same events in the same order");
    assert_eq!(slow.2.len(), 20, "ten lockouts, each told and handled");
    // the control: the frames drawn are not the game's
    assert_ne!(fast.0, fast.1);
}

#[test]
fn text_hit_and_art_reach_an_observer() {
    let log = Log::default();
    let (mut seen, mut unseen) = (play_with(Some(&log)), play_with(None));
    log.take();
    seen.add_chat("A line.".into(), [1.0; 4]);
    assert_eq!(log.take(), ["text:A line."]);
    seen.fake_damage("self", 5, "target", 0);
    assert_eq!(log.take(), ["hit:100:5:200"]);
    seen.art_changed(esf::Era::default());
    // the art turned, and the line the game says of it
    let told = log.take();
    assert!(told.len() == 2 && told[0] == "art" && told[1].starts_with("text:Art: "), "{told:?}");
    // the control: none, nothing told, and the game takes the same lines
    unseen.add_chat("A line.".into(), [1.0; 4]);
    unseen.fake_damage("self", 5, "target", 0);
    unseen.art_changed(esf::Era::default());
    assert!(log.take().is_empty() && unseen.observers.is_empty());
    assert!(!unseen.chat.is_empty(), "the play without an observer took the lines");
    assert_eq!(seen.chat, unseen.chat, "the same lines in the chat box, told or not");
}

/// The text of `play.rs` from the start of function `name` to the next one at
/// its indent.
fn body_of(source: &str, name: &str) -> String {
    let start = source.find(name).unwrap_or_else(|| panic!("{name} is not in play.rs"));
    let rest = &source[start..];
    let after = &rest[name.len()..];
    let end = after.find("\n    pub fn ").into_iter().chain(after.find("\n    fn ")).min().map_or(rest.len(), |n| n + name.len());
    rest[..end].to_string()
}

#[test]
fn the_call_lines_stand_where_the_game_is() {
    let source = include_str!("play.rs");
    let at = |body: &str, line: &str| body.find(line).unwrap_or_else(|| panic!("`{line}` is not there"));
    let frame = body_of(source, "pub fn frame(&mut self, walker: &mut Walker");
    let begin = at(&frame, "self.take_modules(sound.as_deref_mut());");
    let told = at(&frame, "o.frame(self, walker, lib, game_frame);");
    let drawn = at(&frame, "self.drawn = self.drawn.wrapping_add(1);");
    let events = at(&frame, "for e in events {");
    let event = at(&frame, "o.event(self, &e);");
    let handled = at(&frame, "o.handled(self);");
    assert!(begin < told && told < drawn && drawn < events, "the game's step, then the observers' frame, before the game's frame begins");
    assert!(events < event, "an event is told inside the loop of events");
    assert!(event < frame[event..].find("match e {").map_or(usize::MAX, |m| m + event), "told before the game handles it");
    assert!(frame[event..].find("match e {").is_some_and(|m| m + event < handled), "handled after the game has");
    let rest = &frame[handled..];
    assert!(rest.find("for e in events").is_none() && rest.find("match e {").is_none(), "handled last in the loop");
    assert!(rest.find("self.agree_entity_view();").is_some_and(|end| rest[..end].matches('}').count() >= 2), "the loop ends after it");
    assert!(body_of(source, "fn add_chat_to(&mut self, text: String").contains("o.text(&text, color, self.speaker_of(&text, color));"));
    assert!(body_of(source, "pub fn art_changed(&mut self, era: esf::Era)").contains("o.art_changed();"));
    let hit = body_of(source, "fn damage_indication_tagged(");
    let guide = at(&hit, "self.guide.hit(");
    let told = at(&hit, "o.hit(self, attacker, amount, defender, rgb, net::session::number_tag(rest, tags));");
    let silent = at(&hit, "self.options.no_damage != 0");
    assert!(guide < told && told < silent, "a figure is told after the game's own bookkeeping and before the option that hides it");
}
