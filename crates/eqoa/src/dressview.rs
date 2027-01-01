//! `eqoa dress <body> <out.png> [look...]`: one body off the disc dressed in
//! a look as the game dresses a creature (`play::dress_look`: the text slots,
//! and `slotless` on a body with none), drawn standing (its idle, as
//! `SetLocomotion(0)` leaves it) from the front, the front a little to its
//! left, its left and behind, side by side, under the GM preview's daylight
//! (the sun over the camera's shoulder), with no window, framed on the body
//! (not its wings or tail). For judging armour on bodies by eye.
//!
//! The look, as words: `set=N` (the five worn slots in armour set N),
//! `armor=a,b,c,d,e` (chest, bracer, gloves, legs, boots), `tint=T` (every
//! slot's tint), `robe=R`, `rtint=T`, `dye=RRGGBB` (the live game's colour on
//! every slot and the robe), `hair=c,l,s`, `face=F`, `at=ms` (the idle's
//! time), `size=WxH` (one view's). None of them: the body bare. Held items:
//! `main=ID`, `off=ID`, `shield=ID` (ITEM.ESF DictIDs in hex, the three item
//! slots), each hung as `AttachItem` hangs it, on the node the body names for
//! its slot when the body holds items; `race=1` draws the body as a player's
//! in a body one of a server's races wears (`racebody`: it holds them
//! whatever its header says). `action=N` plays the sprite's action N from the
//! start (23: the first hand's attack) instead of standing. `tilt=DEG` looks
//! from that far above (negative: below) the body's middle instead of the
//! usual 14 degrees: into a hollow armour at the collar, say. `cape=N` puts
//! cape style N on it (`cape`, as a player's character wears one on a server
//! with capes), `capecolor=RRGGBB` in that colour.
//! `opts=R:a,b,c` dresses it in the steps a, b, c of race R's option rows
//! (`raceopts`), out of the list go-eqoa-server sends (`$EQOA_RACE_OPTIONS`, a
//! file of 0x7E23's body): the body row's step is the body drawn, the others
//! its parts' colours and textures; `sex=1` a female's steps.
//! `maincolor=RRGGBB` (and `offcolor=`, `shieldcolor=`) draws that hand's
//! item in its own colour, as the live look's held-item colours draw it
//! (`aura`: its glow in the colour's hue, the rest lightly tinted);
//! `night=1` draws it under a night's dim light, where a glow shows.
//! `trim=RRGGBB` draws the trim of the armour, robe and helm (every texture
//! whose art has trim, `vi::cust::TRIMMED`, `render::trimart`) in that colour
//! on every slot, as go-eqoa-server's trim dyes do
//! (`render::recolor::trimmed`); `trim=a,b,c,d,e,f` one a slot (chest,
//! bracer, gloves, legs, boots, helm; `-` none; the robe's top takes the
//! chest's, its skirt the legs'). The look is dressed by the tables
//! of go-eqoa-server's armour (`s2::Rules::cust_with`): set 9 is the ornate
//! plate, and the rest as retail's.
//! `npctint=RRGGBBAA` and `npcglow=RRGGBBAA` draw the body in an NPC's body
//! tint and glow as go-eqoa-server's `npctint` sends them (`npctint::apply`);
//! a glow brings its aura's shell (`aura::npc_shell`, `render::shell`), and
//! `aura=default|none|shell|particles|both|trim|trimshell`, `aurasrc=DictID` and
//! `auranodes=N` name the aura as the server's layout 3 does
//! (`net::npctint::Aura`); particles (`aura::body_emitters`: the source's,
//! the Sword of Virtue's by default, on the body's nodes in the glow's hue)
//! are run from the start to `at=` (8000 shows them steady).
//! `pieceaura=slot:RRGGBBAA[:kind[:DictID[:nodes]]]` (slot chest, bracer,
//! gloves, legs, boots, helm or robe; `body` the body and underclothes under
//! the armour, `aura::body_aura`; `cape` the cape's, `aura::cape_aura`; `main`
//! and `off` the item held in that hand, kind `epic` or `particles`,
//! `aura::hand_aura`: `pieceaura=main:0:epic:5FD4AE7C` the Sickle of Avhi
//! Escron's look on it; `main2` and `off2` the hand's second aura,
//! `aura::hand_auras`, drawn beside its first) puts an aura on a worn piece as the
//! channel's `net::entity::PieceAura` does (`aura::pieces`); kind `trim` or
//! `trimshell` lights the plate's trim (`aura::piece_trims`), and a black or
//! near-black colour (000000FF) is a dark aura (`net::npctint::dark`).
//! `pieceaura=helm:0:hat:F0FAB933` puts a hat another body has built in on
//! the head in place of the helm (`hat`: the kappa's straw hat);
//! `pieceaura=hat:0:hat:AA489CBB` puts it in the helm's hat apart, as a
//! 365-byte channel does, a `pieceaura=helm:...:shell` then drawn on it.
//! `petdye=RRGGBBAA,RRGGBBAA` and `petmask=0,2,5` draw a pet's two dyed
//! areas as go-eqoa-server's Pet Groomers put them on (`petdye::apply`: area 2
//! the palette materials of the mask, area 1 the rest); `petareas=1` prints
//! each material's triangles and textures, for a petdyeareas row.
//! `helm=N` puts on armour set N's helm (`SetHelm`, on the node and seated
//! as a player's character wears it: `slotless::helm_on`), in the helm's
//! tint (`tint=T`); `helmfit=0` seats it as the PS2 does, without this
//! client's fit to a skeleton's skull (`slotless::helm_fit`), to judge the fit
//! by. `era=2002` draws the body, its helm and what it holds in the 2002
//! disc's art (`$EQOA_2002_ISO`), as the world draws them with F9.
//! `items=2002` or `items=frontiers` draws the armour, robe and helm off that
//! disc whatever the body is off (Item Art, `era::dress`).
//! `frame=head` frames the views on the head (the node the body names for
//! it and the nodes under it) instead of the body.
//! `helmseat=A,sx,sy,sz,ox,oy,oz` (or `A,s,ox,oy,oz`) seats the helm on node
//! `A` (`named`: the body's node of the human's helm node's name; `head`: its
//! head's; or a node's number) stretched and moved as given in that node's
//! frame, in place of the seat the body has (`slotless::HEAD_SEATS`): to
//! judge a seat by before writing it down.

use esf::Library;
use glam::{Mat4, Vec3};
use render::{Renderer, View, wgpu};
use vi::character::{AnimCache, load_csprite};
use vi::csprite::Rand;
use vi::fpu::{Ee, F};
use vi::geom::Matrix44;
use vi::hsprite::AnimScene;
use vi::vect::Vect3;

/// The files a body and what it holds need, in the order the game registers
/// them.
pub const FILES: &[&str] = &["CHARCUST.CSF", "CHARFACE.CSF", "CHAR.ESF", "ITEM.ESF", "SPELLFX.CSF"];

/// What a list of words names.
#[derive(Debug)]
pub struct Words {
    pub look: vi::cust::Look,
    /// The items in the item slots (main hand, off hand, shield): DictIDs, 0
    /// none.
    pub items: [u32; 3],
    /// The body as a player's, one of a server's races wears (`racebody`).
    pub race: bool,
    /// The action played from the start, else standing.
    pub action: Option<i32>,
    /// The idle's (or the action's) time, ms.
    pub at: i64,
    /// One view's size.
    pub size: (u32, u32),
    /// The views' height above the middle, in degrees (None: the usual).
    pub tilt: Option<f32>,
    /// The cape worn (`cape`), style 0 none.
    pub cape: net::cape::Cape,
    /// A race's option rows' steps (`opts=R:a,b,c`), and the sex they are a
    /// sex's of.
    pub opts: Option<(i32, Vec<usize>)>,
    /// Colours laid on palette entries as a server's race look lays them
    /// (`paint=E1,E2,...:VALUE`, VALUE the look's u32 in hex: go-eqoa-server's
    /// GM looks on the hair, a gnome's cap and glasses), in order.
    pub paints: Vec<(Vec<u8>, u32)>,
    pub sex: i32,
    /// The locomotion played instead of standing (`walk=N`: 1 a walk, 2 a run).
    pub walk: Option<i32>,
    /// A second body beside it (`beside=DictID,size,x,z`: a follower, at that
    /// size, that far to its right and ahead), bare, playing the same.
    pub beside: Option<(u32, f32, f32, f32)>,
    /// The helm seated with this client's fit (`slotless::helm_fit`).
    pub helm_fit: bool,
    /// The 2002 disc's art.
    pub y2002: bool,
    /// The disc its armour, robe and helm are off; None as the body's.
    pub item_art: Option<esf::Era>,
    /// Framed on the head alone.
    pub head: bool,
    /// A helm seat tried in place of the body's (`helmseat=`): the node (by
    /// `slotless::Anchor`, or a node's number) and the fit.
    pub seat: Option<(SeatNode, crate::slotless::HelmFit)>,
    /// Under a night's dim light (`night=1`), not the daylight.
    pub night: bool,
    /// An NPC's body tint and glow (`npctint=`, `npcglow=`).
    pub npc: Option<crate::npctint::Tint>,
    /// The worn pieces' auras (`pieceaura=`), as the channel carries them.
    pub pieces: [net::entity::PieceAura; net::entity::AURAS],
    /// A pet's dyes (`petdye=RRGGBBAA,RRGGBBAA` and `petmask=0,2,5`, area 2's
    /// materials), as go-eqoa-server's Pet Groomers put them on (`petdye`).
    pub petdye: Option<crate::petdye::PetDye>,
    /// Each palette material's triangles and textures printed
    /// (`petareas=1`): what a petdyeareas row names.
    pub petareas: bool,
}

/// The node a tried helm seat hangs on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SeatNode {
    Anchor(crate::slotless::Anchor),
    Node(i32),
}

/// What a list of words names: the look, the items held, the idle's time and
/// one view's size.
pub fn parse(words: &[String]) -> Result<Words, String> {
    let mut look = vi::cust::Look { robe: -1, ..Default::default() };
    let (mut at, mut size) = (1500i64, (360u32, 540u32));
    let (mut items, mut race, mut action, mut tilt) = ([0u32; 3], false, None, None);
    let mut cape = net::cape::Cape::default();
    let (mut opts, mut sex) = (None, 0);
    let mut paints = Vec::new();
    let (mut helm_fit, mut y2002, mut head) = (true, false, false);
    let mut item_art = None;
    let mut seat = None;
    let mut night = false;
    let (mut walk, mut beside) = (None, None);
    let mut npc: Option<crate::npctint::Tint> = None;
    let mut pieces = [net::entity::PieceAura::default(); net::entity::AURAS];
    let (mut petdye, mut petareas): (Option<crate::petdye::PetDye>, bool) = (None, false);
    let nums = |v: &str| v.split(',').map(|n| n.trim().parse::<u8>().map_err(|e| format!("{v}: {e}"))).collect::<Result<Vec<u8>, String>>();
    let hex = |w: &str, v: &str| u32::from_str_radix(v.trim_start_matches("0x").trim_start_matches("0X"), 16).map_err(|e| format!("{w}: {e}"));
    for w in words {
        let (k, v) = w.split_once('=').ok_or_else(|| format!("{w}: a look is words like set=3, tint=8, robe=1"))?;
        match k {
            "main" => items[0] = hex(w, v)?,
            "off" => items[1] = hex(w, v)?,
            "shield" => items[2] = hex(w, v)?,
            "maincolor" | "offcolor" | "shieldcolor" => {
                let c = u32::from_str_radix(v.trim_start_matches('#'), 16).map_err(|e| format!("{w}: {e}"))?;
                let slot = ["maincolor", "offcolor", "shieldcolor"].iter().position(|n| *n == k).unwrap_or(0);
                look.item_color.get_or_insert([[255; 4]; 3])[slot] = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
            }
            "night" => night = v != "0",
            "walk" => walk = Some(v.parse().map_err(|e| format!("{w}: {e}"))?),
            "beside" => {
                let p: Vec<&str> = v.split(',').collect();
                let f = |i: usize, d: f32| p.get(i).map_or(Ok(d), |s| s.parse::<f32>().map_err(|e| format!("{w}: {e}")));
                beside = Some((hex(w, p[0])?, f(1, 1.0)?, f(2, 1.5)?, f(3, 0.0)?));
            }
            "petdye" => {
                let d = petdye.get_or_insert_with(Default::default);
                for (i, c) in v.split(',').take(2).enumerate() {
                    let h = c.trim().trim_start_matches('#').trim_start_matches("0x");
                    let c = if h.is_empty() || h == "-" { 0 } else { u32::from_str_radix(h, 16).map_err(|e| format!("{w}: {e}"))? };
                    d.area[i] = if h.len() == 6 { c << 8 | 0xFF } else { c };
                }
            }
            "petmask" if v == "rule" => petdye.get_or_insert_with(Default::default).rule = true,
            "petmask" => {
                let d = petdye.get_or_insert_with(Default::default);
                d.mask = 0;
                for n in v.split(',').filter(|n| !n.trim().is_empty()) {
                    let n: u32 = n.trim().parse().map_err(|e| format!("{w}: {e}"))?;
                    if n > 63 {
                        return Err(format!("{w}: materials 0 to 63"));
                    }
                    d.mask |= 1 << n;
                }
            }
            "petareas" => petareas = v != "0",
            "npctint" | "npcglow" => {
                let h = v.trim_start_matches('#').trim_start_matches("0x");
                let c = u32::from_str_radix(h, 16).map_err(|e| format!("{w}: {e}"))?;
                let c = if h.len() == 6 { c << 8 | 0xFF } else { c };
                let t = npc.get_or_insert(crate::npctint::Tint { color: 0xFFFF_FFFF, glow: 0, ..Default::default() });
                if k == "npctint" {
                    t.color = c;
                } else {
                    t.glow = c;
                }
            }
            "pieceaura" => {
                // slot:RRGGBBAA[:kind[:source[:nodes]]]
                let parts: Vec<&str> = v.split(':').collect();
                let usage = || format!("{w}: pieceaura=chest|bracer|gloves|legs|boots|helm|robe|body|cape|main|off|main2|off2|hat:RRGGBBAA[:shell|particles|both|none|trim|trimshell|epic|energy|circlet|hat[:DictID[:nodes]]]");
                let slot = ["chest", "bracer", "gloves", "legs", "boots", "helm", "robe", "body", "cape", "main", "off", "main2", "off2", "hat"].iter().position(|s| Some(s) == parts.first()).ok_or_else(usage)?;
                let c = u32::from_str_radix(parts.get(1).ok_or_else(usage)?.trim_start_matches('#'), 16).map_err(|e| format!("{w}: {e}"))?;
                let kind = match parts.get(2).copied() {
                    None | Some("default") => net::npctint::Aura::DEFAULT,
                    Some("none") => net::npctint::Aura::NONE,
                    Some("shell") => net::npctint::Aura::SHELL,
                    Some("particles") => net::npctint::Aura::PARTICLES,
                    Some("both") => net::npctint::Aura::BOTH,
                    Some("trim") => net::npctint::Aura::TRIM,
                    Some("trimshell") => net::npctint::Aura::TRIM_SHELL,
                    Some("epic") => net::npctint::Aura::EPIC,
                    Some("energy") => net::npctint::Aura::ENERGY,
                    Some("circlet") => net::npctint::Aura::CIRCLET,
                    Some("hat") => net::npctint::Aura::HAT,
                    Some("lights") => net::npctint::Aura::LIGHTS,
                    Some("stripes") => net::npctint::Aura::STRIPES,
                    Some("icing") => net::npctint::Aura::ICING,
                    _ => return Err(usage()),
                };
                let source = parts.get(3).map(|v| hex(w, v)).transpose()?.unwrap_or(0);
                let nodes = parts.get(4).map(|v| v.parse::<u8>().map_err(|e| format!("{w}: {e}"))).transpose()?.unwrap_or(0);
                pieces[slot] = net::entity::PieceAura { color: c.to_be_bytes(), kind, source, nodes };
            }
            "aura" | "aurasrc" | "auranodes" => {
                use net::npctint::Aura;
                let t = npc.get_or_insert(crate::npctint::Tint { color: 0xFFFF_FFFF, glow: 0, ..Default::default() });
                match k {
                    "aura" => {
                        t.aura.kind = match v {
                            "default" => Aura::DEFAULT,
                            "none" => Aura::NONE,
                            "shell" => Aura::SHELL,
                            "particles" => Aura::PARTICLES,
                            "both" => Aura::BOTH,
                            "trim" => Aura::TRIM,
                            "trimshell" => Aura::TRIM_SHELL,
                            "hat" => Aura::HAT,
                            _ => return Err(format!("{w}: default, none, shell, particles, both, trim or trimshell")),
                        }
                    }
                    "aurasrc" => t.aura.source = hex(w, v)?,
                    _ => t.aura.nodes = v.parse().map_err(|e| format!("{w}: {e}"))?,
                }
            }
            "trim" => {
                let mut t = [[0u8; 4]; 6];
                let parts: Vec<&str> = v.split(',').collect();
                for i in 0..6 {
                    let p = if parts.len() == 1 { parts[0] } else { parts.get(i).copied().unwrap_or("-") };
                    if p == "-" || p.is_empty() {
                        continue;
                    }
                    let c = u32::from_str_radix(p.trim_start_matches('#'), 16).map_err(|e| format!("{w}: {e}"))?;
                    t[i] = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
                }
                look.trim_color = Some(t);
            }
            "race" => race = v != "0",
            "cape" => cape.style = v.parse().map_err(|e| format!("{w}: {e}"))?,
            "capecolor" => cape.color = (u32::from_str_radix(v.trim_start_matches('#'), 16).map_err(|e| format!("{w}: {e}"))? << 8) | 0xFF,
            "action" => action = Some(v.parse().map_err(|e| format!("{w}: {e}"))?),
            "set" => {
                let n = nums(v)?[0];
                look.armor[..5].fill(n);
            }
            "armor" => {
                for (i, n) in nums(v)?.into_iter().take(6).enumerate() {
                    look.armor[i] = n;
                }
            }
            "tint" => look.armor_tint.fill(nums(v)?[0]),
            "robe" => look.robe = v.parse::<i8>().map_err(|e| format!("{w}: {e}"))?,
            "rtint" => look.robe_tint = nums(v)?[0],
            "dye" => {
                let c = u32::from_str_radix(v.trim_start_matches('#'), 16).map_err(|e| format!("{w}: {e}"))?;
                let rgba = [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255];
                look.armor_color = Some([rgba; 6]);
                look.robe_color = Some(rgba);
            }
            "hair" => {
                for (i, n) in nums(v)?.into_iter().take(3).enumerate() {
                    look.hair[i] = n;
                }
            }
            "face" => look.face = nums(v)?[0],
            "paint" => {
                let (e, val) = v.split_once(':').ok_or_else(|| format!("{w}: paint=entry,entry:VALUE"))?;
                let entries = e.split(',').map(|x| x.parse::<u8>().map_err(|e| format!("{w}: {e}"))).collect::<Result<Vec<_>, _>>()?;
                paints.push((entries, hex(w, val)?));
            }
            "opts" => {
                let (r, steps) = v.split_once(':').ok_or_else(|| format!("{w}: opts=race:step,step"))?;
                let race = r.parse().map_err(|e| format!("{w}: {e}"))?;
                let steps = steps.split(',').filter(|s| !s.is_empty()).map(|s| s.trim().parse::<usize>().map_err(|e| format!("{w}: {e}"))).collect::<Result<Vec<_>, _>>()?;
                opts = Some((race, steps));
            }
            "sex" => sex = v.parse().map_err(|e| format!("{w}: {e}"))?,
            "helm" => look.armor[5] = nums(v)?[0],
            "helmfit" => helm_fit = v != "0",
            "helmseat" => {
                let parts: Vec<&str> = v.split(',').collect();
                let node = match parts[0] {
                    "named" => SeatNode::Anchor(crate::slotless::Anchor::Named),
                    "head" => SeatNode::Anchor(crate::slotless::Anchor::Head),
                    n => SeatNode::Node(n.parse().map_err(|e| format!("{w}: {e}"))?),
                };
                let f: Vec<f32> = parts[1..].iter().map(|n| n.trim().parse::<f32>().map_err(|e| format!("{w}: {e}"))).collect::<Result<_, _>>()?;
                let (scale, offset) = match f.len() {
                    4 => (glam::Vec3::splat(f[0]), glam::Vec3::new(f[1], f[2], f[3])),
                    6 => (glam::Vec3::new(f[0], f[1], f[2]), glam::Vec3::new(f[3], f[4], f[5])),
                    _ => return Err(format!("{w}: helmseat=A,s,ox,oy,oz or A,sx,sy,sz,ox,oy,oz")),
                };
                seat = Some((node, crate::slotless::HelmFit { scale, offset }));
            }
            "frame" => match v {
                "head" => head = true,
                "body" => head = false,
                _ => return Err(format!("{w}: frame=head or frame=body")),
            },
            "era" => match v {
                "2002" => y2002 = true,
                "frontiers" => y2002 = false,
                _ => return Err(format!("{w}: era=2002 or era=frontiers")),
            },
            "items" => match v {
                "2002" => item_art = Some(esf::Era::Y2002),
                "frontiers" => item_art = Some(esf::Era::Frontiers),
                _ => return Err(format!("{w}: items=2002 or items=frontiers")),
            },
            "at" => at = v.parse().map_err(|e| format!("{w}: {e}"))?,
            "tilt" => tilt = Some(v.parse::<f32>().map_err(|e| format!("{w}: {e}"))?),
            "size" => {
                let (a, b) = v.split_once('x').ok_or_else(|| format!("{w}: WxH"))?;
                size = (a.parse().map_err(|e| format!("{w}: {e}"))?, b.parse().map_err(|e| format!("{w}: {e}"))?);
            }
            _ => return Err(format!("{w}: not a word of a look")),
        }
    }
    Ok(Words { look, items, race, action, at, size, tilt, cape, opts, paints, sex, walk, beside, helm_fit, y2002, item_art, head, seat, night, npc, pieces, petdye, petareas })
}

/// The body drawn in the look, holding what `words` say, from four sides
/// into `out`.
#[cfg(not(target_arch = "wasm32"))]
pub fn shot(lib: &Library, model: i32, words: &Words, out: &str) -> Result<(), String> {
    let (look, at, (w, h)) = (&words.look, words.at, words.size);
    // a race's options: the body its body row chose, the look its other rows
    // make; out of `$EQOA_RACE_OPTIONS`, else the thread's (a test's)
    let opts = match &words.opts {
        Some((race, steps)) => {
            if let Ok(path) = std::env::var("EQOA_RACE_OPTIONS") {
                let data = std::fs::read(&path).map_err(|e| format!("{path}: {e}"))?;
                let o = net::raceopts::read_options(&data).ok_or_else(|| format!("{path}: not the race options"))?;
                crate::raceopts::set_options(Some(&o));
            }
            let o = crate::raceopts::options().ok_or("opts= needs EQOA_RACE_OPTIONS (a file of 0x7E23's body)")?;
            Some((o.rows(*race).to_vec(), steps.clone()))
        }
        None => None,
    };
    let model = opts.as_ref().and_then(|(rows, steps)| crate::raceopts::body_of_steps(rows, words.sex, steps)).map_or(model, |b| b as i32);
    // built whole in the art the body is drawn in (`esf::Library::view_for`)
    if words.y2002 {
        lib.set_view(esf::Era::Y2002);
        lib.set_view(lib.view_for(model));
    }
    let r = lib.lookup(model).ok_or_else(|| format!("no body {:#010x} in CHAR.ESF", model as u32))?;
    let mut anims = AnimScene::<Ee>::default();
    let mut rand = Rand(1);
    let mut cs = load_csprite(lib, r, &mut anims, &mut AnimCache::new(), &mut rand).ok_or("not a character")?;
    if words.race {
        let races = net::creation::Creation { classes: vec![],
            all_classes: false,
            races: vec![net::creation::Race { id: 11, like: 0, city: 0, bonus: [0; 7], class_mask: 0, body: [model as u32, 0], name: String::new(), short: String::new(), desc: String::new() }],
        };
        crate::racebody::grant(&mut cs, model as u32, true, Some(&races));
    }
    // `AttachItem`'s test: a node in the slot, on a sprite that holds items
    let held: Vec<(i32, u32)> = (0..3).filter_map(|i| cs.item_node(i).filter(|_| words.items[i] != 0).map(|n| (n, words.items[i]))).collect();
    let mut mesh = lib.build_model(r).ok_or("no mesh")?;
    let before = mesh.batches.len();
    // the helm, on its node and seated as a player's character wears it
    // go-eqoa-server's armour: set 9 and the trims (sets 0-8 untrimmed as retail's)
    let t = crate::s2::Rules::retail().cust_with(true);
    let mut helm = crate::slotless::helm_on(lib, model as u32, &cs, true, look.armor[5], look.helm_color(&t), &t, words.helm_fit);
    // a seat tried in place of the body's (`helmseat=`)
    if let Some((at, fit)) = words.seat {
        let node = match at {
            SeatNode::Anchor(crate::slotless::Anchor::Named) => crate::slotless::named_helm_node(lib, model as u32, cs.sex != 0).unwrap_or(-1),
            SeatNode::Anchor(crate::slotless::Anchor::Head) => cs.node_ids[7],
            SeatNode::Anchor(crate::slotless::Anchor::Node(n)) => n,
            SeatNode::Node(n) => n,
        };
        helm = (node >= 0)
            .then(|| vi::cust::helm_with(look.armor[5], &t))
            .flatten()
            .and_then(|h| lib.lookup(h as i32))
            .and_then(|r| lib.build_model(r))
            .map(|mut m| {
                let tint = look.helm_color(&t);
                m.batches.iter_mut().flat_map(|b| b.layers.iter_mut()).for_each(|l| l.color = tint);
                fit.apply(&mut m);
                (node, m)
            });
    }
    // a helm trim dye (`trim=`'s helm, the sixth)
    if let Some((_, m)) = &mut helm {
        crate::slotless::helm_trim(lib, m, look.helm_color(&t), look.trim_color.map(|c| c[5]), &t);
    }
    if look.armor[5] != 0 {
        match &helm {
            Some((node, _)) => eprintln!(
                "helm {} on node {node}{}",
                look.armor[5],
                if words.seat.is_some() {
                    " (seat tried)"
                } else if !words.helm_fit {
                    " (no fit)"
                } else if crate::slotless::helm_fit(lib, model as u32, true).or_else(|| crate::slotless::head_fit(model as u32, &cs, true)).is_some() {
                    " (fitted)"
                } else {
                    ""
                }
            ),
            None => eprintln!("helm {}: none on this body", look.armor[5]),
        }
    }
    // a hat another body has built in (`pieceaura=helm:0:hat[:DictID]`,
    // `hat::hat_on`), in place of the helm, as the world's `attach` hangs it
    let npc_hat = words.npc.and_then(|t| crate::hat::npc_hat(&t)).map(|(src, style)| (src, None, style));
    if let Some((src, hue, style)) = crate::hat::hat_of(&words.pieces).or(npc_hat) {
        let made = crate::hat::hat_on_styled(lib, model as u32, &cs, true, src, hue, style).map(|(n, mut m)| {
            // in the helm's colour (`dye=`, `tint=`), as the world dyes it
            crate::hat::dress(&mut m, style, look.helm_color(&t), look.trim_color.map(|c| c[5]), lib);
            crate::hat::two_sided(&mut m);
            (n, m)
        });
        match &made {
            Some((node, m)) => eprintln!("hat of {src:#010X} on node {node}: {} triangles", m.triangles),
            None => eprintln!("hat of {src:#010X}: none on this body"),
        }
        if made.is_some() {
            helm = made;
        }
    }
    crate::play::dress_look(lib, model, &mut mesh, &cs, look, helm.is_some(), &t, true);
    // a circlet (`pieceaura=helm:RRGGBBAA:circlet[:DictID]`, `aura::circlet`)
    // while no helm is worn, hung on the helm's node as the world's `attach` hangs it
    if helm.is_none()
        && let Some((src, hue, height)) = crate::aura::circlet_of(&words.pieces)
    {
        let made = crate::slotless::helm_on(lib, model as u32, &cs, true, crate::aura::CIRCLET_MEASURE_SET, [255; 4], &t, true)
            .and_then(|(node, measure)| lib.lookup(src as i32).and_then(|r| lib.build_model(r)).and_then(|s| crate::aura::circlet(&s, &measure, hue, height)).map(|m| (node, m)));
        match &made {
            Some((node, m)) => eprintln!("circlet of {src:#010X} on node {node}: {} triangles", m.batches.iter().map(|b| b.indices.len() / 3).sum::<usize>()),
            None => eprintln!("circlet of {src:#010X}: none on this body"),
        }
        helm = made;
    }
    // a Wisp's (`wisp`): its armour alone, the wisp hung on the helm's node as an item is
    let mut wisp = None;
    if let Some((rows, steps)) = &opts {
        let rl = crate::raceopts::look_of_steps(rows, words.sex, steps, model as u32);
        crate::raceopts::dress(lib, model as u32, &mut mesh, &rl);
        crate::wisp::dress(lib, model as u32, &mut mesh, &cs, look, Some(&rl), &t);
        wisp = crate::wisp::attachment(lib, model as u32, &cs, Some(&rl));
    }
    // the server's GM looks (`paint=`), as `raceopts::dress` lays a race look
    if !words.paints.is_empty() {
        let parts = words.paints.iter().map(|(e, v)| (net::raceopts::Kind::Colour, *v, net::raceopts::Part { entries: e.clone(), rects: Vec::new() })).collect();
        let changed = crate::raceopts::dress(lib, model as u32, &mut mesh, &net::raceopts::Look { body: model as u32, parts });
        eprintln!("paints {:?}: {}", words.paints, if changed { "laid" } else { "nothing laid" });
    }
    // an NPC's body tint and glow, and the glow's aura's nodes
    if let Some(t) = words.npc {
        crate::npctint::apply(&mut mesh, t);
    }
    // a pet's dyes, each on its area (`petdye`), and the body's materials
    if words.petareas {
        eprint!("{}", crate::petdye::areas_report(lib, &mesh, Some(&cs.text_slots)));
        // `EQOA_TEXDUMP=<dir>`: each material's textures written there as
        // <DictID>.ppm (what the rule's table was read off by eye)
        if let Ok(dir) = std::env::var("EQOA_TEXDUMP") {
            for t in mesh.batches.iter().flat_map(|b| b.layers.iter().map(|l| l.texture)) {
                if let Some(img) = lib.surface(t).and_then(|(c, s)| s.decode(&c.data)) {
                    let mut ppm = format!("P6 {} {} 255\n", img.width, img.height).into_bytes();
                    ppm.extend(img.rgba.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
                    let _ = std::fs::write(format!("{dir}/{:08X}.ppm", t as u32), ppm);
                }
            }
        }
    }
    if let Some(d) = words.petdye {
        if crate::petdye::particles_only(&mesh, crate::particles::part_emitters(lib, model as u32).len()) {
            // a body drawn by its particles alone: its glow as the world dyes it
            // (`play::build_puppet_in`; its particles are not drawn here)
            crate::petdye::apply_particle_body(&mut mesh, d, &|id| lib.lookup(id).is_some());
        } else if d.rule {
            crate::petdye::apply_rule(&mut mesh, d, &|id| lib.lookup(id).is_some());
        } else {
            crate::petdye::apply(&mut mesh, d);
        }
    }
    // the auras as the world makes them (`play::build_puppet_in`): the
    // body's own and each worn piece's, their particles and their shells
    let mut worn = Vec::new();
    let mut shells: Vec<render::shell::PartOf> = crate::aura::npc_shell_part(words.npc).into_iter().collect();
    if let Some(pt) = crate::aura::npc_particles(words.npc) {
        worn.push(crate::aura::Worn { nodes: crate::aura::body_nodes(&cs, pt.nodes), particles: pt, first: 0 });
    }
    let (piece_shells, piece_worn) = crate::aura::pieces(&mesh, &cs, &words.pieces, look.robe >= 0);
    shells.extend(piece_shells);
    worn.extend(piece_worn);
    // the trims' auras (`aura::npc_trim`, `aura::piece_trims`)
    let taken = |id: i32| lib.lookup(id).is_some();
    let mut trims: Vec<render::trimglow::TrimOf> = crate::aura::npc_trim(&mesh, words.npc, &taken).into_iter().collect();
    trims.extend(crate::aura::piece_trims(&mesh, &cs, &words.pieces, look.robe >= 0, &taken));
    // the body's own (pieceaura=body:...), under the armour
    let (body_shell, body_worn) = crate::aura::body_aura(&mesh, &cs, &words.pieces, crate::aura::covered(look));
    shells.extend(body_shell);
    worn.extend(body_worn);
    for t in &trims {
        eprintln!("trim aura in {:?}{} over batches {:?}", t.color, if t.dark { " (dark)" } else { "" }, t.batches.iter().map(|b| b.0).collect::<Vec<_>>());
    }
    let (helm_shell, helm_worn) = match &helm {
        Some((node, _)) => crate::aura::helm_aura(&words.pieces, *node),
        None => (None, None),
    };
    worn.extend(helm_worn);
    for w in &worn {
        let found = crate::aura::source_emitter(lib, w.particles.source).is_some();
        eprintln!("aura particles of {:#010X} on nodes {:?}{}", w.particles.source, w.nodes, if found { "" } else { " (no particle sprite: none)" });
    }
    for s in shells.iter().chain(helm_shell.as_ref()) {
        eprintln!("aura shell in {:?}{} over {}", s.color, if s.dark { " (dark)" } else { "" }, s.batches.as_ref().map_or("the whole body".to_string(), |b| format!("batches {b:?}")));
    }
    let mut aura = crate::particles::Held::new(0);
    let mut aura_batches = Vec::new();
    let tris = |b: &[esf::Batch]| b.iter().map(|b| b.indices.len() / 3).sum::<usize>();
    // `EQOA_DRESS_DEBUG=slots`: the made-up batches flat, a colour a slot
    // (chest red, bracer yellow, gloves green, legs blue, boots magenta);
    // `parts`: the body's own triangles a colour by where they are fitted
    // (body red, arms yellow and orange, legs blue and cyan, head grey, off
    // the spine light grey, wearing nothing black, a part the body keeps its
    // own look on purple); `nodes`: each held item's node as it is drawn (its
    // axes and place) and the item's bounds, printed (an item's length runs
    // along its node's z)
    let debug = std::env::var("EQOA_DRESS_DEBUG").unwrap_or_default();
    let flat = |l: &mut esf::Layer, c: [u8; 3]| {
        l.texture = 0;
        l.color = [c[0], c[1], c[2], 255];
    };
    if debug == "slots" {
        const C: [[u8; 3]; 5] = [[220, 40, 40], [230, 210, 40], [40, 200, 60], [50, 90, 230], [210, 50, 210]];
        let from = before.min(mesh.batches.len());
        for b in mesh.batches[from..].iter_mut().filter(|b| b.material >= crate::slotless::ENTRY) {
            let k = (b.material - crate::slotless::ENTRY) as usize;
            b.layers.iter_mut().for_each(|l| flat(l, C[k]));
        }
        // a body's own slots alike
        for b in mesh.batches.iter_mut().take(before) {
            if let Some(k) = (0..5).find(|&i| cs.text_slots[i].0 == b.material) {
                b.layers.iter_mut().for_each(|l| flat(l, C[k]));
            }
        }
    }
    if debug == "parts"
        && let Some(groups) = crate::slotless::debug_groups(lib, model, &mesh, &cs)
    {
        const C: [[u8; 3]; 9] = [[220, 40, 40], [230, 210, 40], [240, 130, 20], [50, 90, 230], [40, 200, 220], [130, 130, 130], [10, 10, 10], [190, 190, 190], [150, 60, 200]];
        let mut split = Vec::new();
        for (b, g) in mesh.batches.iter().take(before).zip(&groups) {
            for code in 0..9u8 {
                let indices: Vec<u32> = b.indices.chunks_exact(3).zip(g).filter(|(_, c)| **c == code).flat_map(|(t, _)| t.to_vec()).collect();
                if !indices.is_empty() {
                    let mut layer = b.layers.first().cloned().unwrap_or(esf::Layer { flags: 0, texture: 0, wrap: 0, blend: 0, color: [255; 4], uv_transform: [0.0; 9], lod_bias: 0.8, uv_rate: [0.0; 2], emissive: [0; 4] });
                    flat(&mut layer, C[code as usize]);
                    layer.blend = 0;
                    split.push(esf::Batch { material: b.material, layers: vec![layer], indices, lod: b.lod });
                }
            }
        }
        mesh.batches = split;
    }
    // a Wisp's body is stripped (`wisp`): fewer batches than it was dressed with
    let kept = before.min(mesh.batches.len());
    eprintln!(
        "{:#010x}: {} text slots, {} batches dressed, {} made-up batches ({} triangles of {})",
        model as u32,
        cs.text_slots.iter().filter(|s| s.0 != -1).count(),
        before,
        mesh.batches.len() - kept,
        tris(&mesh.batches[kept..]),
        tris(&mesh.batches[..kept])
    );
    // a gingerbread man's icing (`pieceaura=body:0:icing`, `toys::ice`)
    if crate::toys::iced(&words.pieces) {
        let n = mesh.batches.len();
        let ok = crate::toys::ice(&mut mesh, &cs);
        eprintln!("icing: {} ({} triangles of icing)", if ok { "on" } else { "browned only" }, mesh.batches[n.min(mesh.batches.len())..].iter().map(|b| b.indices.len() / 3).sum::<usize>());
    }
    // the cape, fitted to the body as it is built (`cape::model`)
    let cape = (words.cape.style != 0).then(|| crate::cape::model(lib, words.cape, model as u32, &cs)).flatten();
    // the String of Lights along it (`pieceaura=cape:0:lights`, `toys::cape_lights`)
    let lights = cape.as_ref().filter(|_| crate::toys::lights_worn(&words.pieces)).and_then(crate::toys::cape_lights);
    if crate::toys::lights_worn(&words.pieces) {
        match &lights {
            Some(l) => eprintln!("lights: {} bulbs, {:.3} across", l.bulbs.len(), l.size),
            None => eprintln!("lights: no cape outline to hang them on"),
        }
    }
    // a follower beside it (`beside=`), bare
    let mut follower = match words.beside {
        Some((id, ..)) => {
            let r = lib.lookup(id as i32).ok_or_else(|| format!("no body {id:#010x}"))?;
            let mut fa = AnimScene::<Ee>::default();
            let fcs = load_csprite(lib, r, &mut fa, &mut AnimCache::new(), &mut Rand(2)).ok_or("beside: not a character")?;
            Some((lib.build_model(r).ok_or("beside: no mesh")?, fcs, fa, Rand(2)))
        }
        None => None,
    };
    if words.cape.style != 0 {
        match &cape {
            Some(m) => eprintln!("cape {} ({}): {} triangles", words.cape.style, crate::cape::style(words.cape.style).map_or("", |s| s.what), tris(&m.batches)),
            None => eprintln!("cape {}: none on this body", words.cape.style),
        }
    }
    // the cape's aura (`pieceaura=cape:...`, `aura::cape_aura`), as the world's `wear_cape` puts it on
    let (cape_shell, cape_worn, cape_trim) = match &cape {
        Some(m) => crate::aura::cape_aura(m, &cs, &words.pieces, &taken),
        None => (None, None, None),
    };
    if let Some(t) = &cape_trim {
        eprintln!("cape trim aura in {:?}{} over batches {:?}", t.color, if t.dark { " (dark)" } else { "" }, t.batches.iter().map(|b| b.0).collect::<Vec<_>>());
    }
    if let Some(s) = &cape_shell {
        eprintln!("cape aura shell in {:?}{}", s.color, if s.dark { " (dark)" } else { "" });
    }
    if let Some(w) = &cape_worn {
        eprintln!("cape aura particles of {:#010X} on nodes {:?}", w.particles.source, w.nodes);
    }
    worn.extend(cape_worn);
    if words.items.iter().any(|&i| i != 0) {
        eprintln!("holds items: {} (item nodes {:?}); hung: {:?}", cs.holds_items, &cs.item_nodes[..3], held.iter().map(|(n, i)| format!("{i:#010x} on node {n}")).collect::<Vec<_>>());
    }
    // standing, at `at` ms of its idle (or of the action asked for)
    let mut t = 0;
    while t <= at {
        anims.time = t;
        match words.action {
            Some(a) if t == 0 => {
                cs.set_action(a, &anims, &mut rand);
            }
            Some(_) => {}
            None => {
                cs.set_locomotion(words.walk.unwrap_or(0), &anims, &mut rand);
            }
        }
        cs.h.process(0, &anims);
        if let Some((_, fcs, fa, fr)) = follower.as_mut() {
            fa.time = t;
            fcs.set_locomotion(words.walk.unwrap_or(0), fa, fr);
            fcs.h.process(0, fa);
        }
        if !worn.is_empty() || !held.is_empty() {
            let centre = cs.h.calc_trans_about_center(&Matrix44::identity(), &anims);
            let mut now = crate::aura::worn_emitters(lib, 0, &cs, &worn, &centre, true);
            now.extend(held_emitters(lib, &cs, &held, &words, look, &centre));
            aura_batches = aura.frame(lib, &now, &Vect3::of(0.0, 1.0, 6.0), t);
        }
        t += 16;
    }
    if !worn.is_empty() || !held.is_empty() {
        eprintln!("{}", aura.describe());
    }
    let centre = cs.h.calc_trans_about_center(&Matrix44::identity(), &anims);
    cs.h.set_blend_matrices();
    // framed on the posed body's bounds: its torso, limbs and head where it
    // has them (not wings or a tail), else everything
    let palette: Vec<[[f32; 4]; 4]> = cs.h.blend.iter().map(|m| m.to_cols()).collect();
    let world = Mat4::from_cols_array_2d(&centre.to_cols());
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    let mut framed = vec![true; mesh.pos.len()];
    if let Some(groups) = crate::slotless::debug_groups(lib, model, &mesh, &cs) {
        framed.fill(false);
        for (b, g) in mesh.batches.iter().zip(&groups) {
            for (t, &code) in b.indices.chunks_exact(3).zip(g) {
                if code <= 5 || code == 8 {
                    t.iter().for_each(|&v| framed[v as usize] = true);
                }
            }
        }
        if !framed.contains(&true) {
            framed.fill(true);
        }
    }
    // `frame=head`: on the head alone (the vertices on the node the body
    // names for its head, 7, and the nodes under it), to judge a helm by
    let head = cs.node_ids[7];
    if words.head && head >= 0 {
        let under = |mut n: i32| {
            while n >= 0 && (n as usize) < cs.h.nodes.len() {
                if n == head {
                    return true;
                }
                n = cs.h.nodes[n as usize].parent;
            }
            false
        };
        for (i, f) in framed.iter_mut().enumerate() {
            let (b, wt) = (mesh.bones[i], mesh.weights[i]);
            let k = (0..4).max_by_key(|&k| wt[k]).unwrap_or(0);
            *f = b[k] != 255 && wt[k] > 0 && under(b[k] as i32);
        }
        if !framed.contains(&true) {
            framed.fill(true);
        }
    }
    for (i, p) in mesh.pos.iter().enumerate().filter(|(i, _)| framed[*i]) {
        let (b, wt) = (mesh.bones[i], mesh.weights[i]);
        let mut q = Vec3::ZERO;
        let mut sum = 0.0;
        for k in 0..4 {
            if b[k] != 255 && (b[k] as usize) < palette.len() && wt[k] > 0 {
                q += Mat4::from_cols_array_2d(&palette[b[k] as usize]).transform_point3(Vec3::from(*p)) * wt[k] as f32;
                sum += wt[k] as f32;
            }
        }
        let q = world.transform_point3(if sum > 0.0 { q / sum } else { Vec3::from(*p) });
        lo = lo.min(q);
        hi = hi.max(q);
    }
    // the head framed with the helm on it
    if words.head
        && let Some((node, m)) = &helm
        && let Some(n) = cs.h.nodes.get(*node as usize)
    {
        let at = Mat4::from_cols_array_2d(&Matrix44::mul(&n.world, &centre).to_cols());
        for p in &m.pos {
            let q = at.transform_point3(Vec3::from(*p));
            lo = lo.min(q);
            hi = hi.max(q);
        }
    }
    // the follower's place and palette, and the frame round it too
    let follower = follower.map(|(m, mut fcs, fa, _)| {
        let (_, size, x, z) = words.beside.unwrap_or_default();
        let f = F::<Ee>::new;
        let place = Matrix44::transform(&Vect3::new(F::ZERO, F::ZERO, F::ZERO), f(size), &Vect3::new(f(x), F::ZERO, f(z)));
        let c = fcs.h.calc_trans_about_center(&place, &fa);
        fcs.h.set_blend_matrices();
        let pal: Vec<[[f32; 4]; 4]> = fcs.h.blend.iter().map(|m| m.to_cols()).collect();
        let fw = Mat4::from_cols_array_2d(&c.to_cols());
        for (i, p) in m.pos.iter().enumerate() {
            let (b, wt) = (m.bones.get(i).copied().unwrap_or([255; 4]), m.weights.get(i).copied().unwrap_or([0; 4]));
            let q = crate::toys::skinned(&pal.iter().map(Mat4::from_cols_array_2d).collect::<Vec<_>>(), Vec3::from(*p), b, wt);
            let q = fw.transform_point3(q);
            lo = lo.min(q);
            hi = hi.max(q);
        }
        (m, c, pal)
    });
    // the String of Lights where the body has its cape now (`toys::placed`)
    let lit = lights.as_ref().map(|l| net::decor::Decor { strings: vec![crate::toys::placed(l, &cs, &centre, 0)], ..Default::default() });
    let mid = (lo + hi) * 0.5;
    let fov = 30f32.to_radians();
    let reach = ((hi.y - lo.y) * 0.5 / 0.86).max((hi.x - lo.x).max(hi.z - lo.z) * 0.5 / 0.7 / (w as f32 / h as f32)) / (fov * 0.5).tan();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).map_err(|e| e.to_string())?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).map_err(|e| e.to_string())?;
    let mut r = Renderer::new(&device, &queue, render::TARGET_FORMAT);
    let textures = render::library_textures(lib);
    // the auras' shimmer at the pose's time: the same picture every run
    let shimmer = at as f32 / 1000.0;
    let mut gpu = r.upload(&device, &queue, &mesh, &[render::IDENTITY], &textures);
    if !shells.is_empty() || helm_shell.is_some() {
        r.set_shells(&device, &mut gpu, &mesh, &shells);
        // its shimmer at the pose's time: the same picture every run
        r.scroll_time = Some(at as f32 / 1000.0);
    }
    if !trims.is_empty() {
        r.set_trims(&device, &queue, &mut gpu, &mesh, &trims, &textures);
        r.scroll_time = Some(at as f32 / 1000.0);
    }
    r.set_instances(&queue, &gpu, &[centre.to_cols()]);
    if !palette.is_empty() {
        r.set_palette(&queue, &gpu, &palette);
    }
    // the cape on the body's own palette and place
    let mut cape = cape.map(|m| {
        let mut g = r.upload(&device, &queue, &m, &[render::IDENTITY], &textures);
        if let Some(s) = &cape_shell {
            r.set_shells(&device, &mut g, &m, std::slice::from_ref(s));
            r.scroll_time = Some(at as f32 / 1000.0);
        }
        if let Some(t) = &cape_trim {
            r.set_trims(&device, &queue, &mut g, &m, std::slice::from_ref(t), &textures);
            r.scroll_time = Some(at as f32 / 1000.0);
        }
        r.set_instances(&queue, &g, &[centre.to_cols()]);
        if !palette.is_empty() {
            r.set_palette(&queue, &g, &palette);
        }
        g
    });
    // the follower on its own palette and place
    let mut follower = follower.map(|(m, c, pal)| {
        let g = r.upload(&device, &queue, &m, &[render::IDENTITY], &textures);
        r.set_instances(&queue, &g, &[c.to_cols()]);
        if !pal.is_empty() {
            r.set_palette(&queue, &g, &pal);
        }
        (g, c)
    });
    // each item (and the helm) on its node's animated place under the centre
    // transform, as the game draws an attached sprite
    let mut items = Vec::new();
    let hung = held
        .iter()
        .map(|&(node, id)| {
            let mut m = lib.lookup(id as i32).and_then(|r| lib.build_model(r));
            // its own colour on its glow (`aura`), as the world draws it
            // its hand by its node (two hands may hold the same item)
            let slot = hand_of(&cs, &words, node, id);
            if let (Some(m), Some(c)) = (m.as_mut(), crate::aura::hand(look, slot)) {
                crate::aura::recolor_hand(m, c, slot);
            }
            // its hand's aura: an epic's look lent it (`aura::borrow_epic`), as `play::attach` lends it
            for (a, _) in crate::aura::hand_auras(&words.pieces, slot).into_iter().filter(|(a, _)| a.kind != net::npctint::Aura::PARTICLES) {
                let Some(m) = m.as_mut() else { continue };
                let src = crate::aura::hand_source(&a);
                let what = if a.kind == net::npctint::Aura::ENERGY { "energy skin" } else { "epic look" };
                if a.kind == net::npctint::Aura::STRIPES {
                    crate::aura::lend_hand(lib, m, &a, id);
                    eprintln!("{id:#010x}: striped as a candy cane ({} triangles)", m.triangles);
                    continue;
                }
                if crate::aura::lend_hand(lib, m, &a, id) {
                    eprintln!("{id:#010x}: the {what} of {src:#010X}{}", crate::aura::hand_hue(&a).map_or(String::new(), |h| format!(" in {h:?}")));
                } else {
                    eprintln!("{id:#010x}: no {src:#010X} to borrow from");
                }
            }
            (node, id, m)
        })
        .chain(helm.map(|(node, m)| (node, 0, Some(m))));
    for (node, id, m) in hung {
        let is_helm = id == 0;
        let (Some(n), Some(m)) = (cs.h.nodes.get(node as usize), m) else {
            eprintln!("{id:#010x}: no such item");
            continue;
        };
        let at = Matrix44::mul(&n.world, &centre);
        if debug == "nodes" {
            let row = |i: usize| format!("({:6.3} {:6.3} {:6.3})", at.m[i].x.0, at.m[i].y.0, at.m[i].z.0);
            eprintln!("node {node}: x{} y{} z{} at{}", row(0), row(1), row(2), row(3));
            let (lo, hi) = m.pos.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| (std::array::from_fn(|k| lo[k].min(p[k])), std::array::from_fn(|k| hi[k].max(p[k]))));
            eprintln!("  item {id:#010x} bounds {lo:?} .. {hi:?}");
        }
        let mut g = r.upload(&device, &queue, &m, &[render::IDENTITY], &textures);
        if is_helm && let Some(s) = &helm_shell {
            r.set_shells(&device, &mut g, &m, std::slice::from_ref(s));
        }
        // the helm's trim aura (`aura::helm_trim`), as the world's `attach` lights it
        if is_helm && let Some(t) = crate::aura::helm_trim(&m, &words.pieces, &|id: i32| lib.lookup(id).is_some()) {
            eprintln!("helm trim aura in {:?}{} over batches {:?}", t.color, if t.dark { " (dark)" } else { "" }, t.batches.iter().map(|b| b.0).collect::<Vec<_>>());
            r.set_trims(&device, &queue, &mut g, &m, std::slice::from_ref(&t), &textures);
            r.scroll_time = Some(shimmer);
        }
        r.set_instances(&queue, &g, &[at.to_cols()]);
        items.push((g, at));
    }
    if let Some((node, m)) = &wisp
        && let Some(n) = cs.h.nodes.get(*node as usize)
    {
        let at = Matrix44::mul(&n.world, &centre);
        let g = r.upload(&device, &queue, m, &[render::IDENTITY], &textures);
        r.set_instances(&queue, &g, &[at.to_cols()]);
        items.push((g, at));
    }
    // from the front, from the front a little to its left, from its left,
    // from behind
    let yaws = [0.0f32, 0.6, std::f32::consts::FRAC_PI_2, std::f32::consts::PI];
    let mut sheet = vec![0u8; (w * yaws.len() as u32 * h * 4) as usize];
    for (k, yaw) in yaws.iter().enumerate() {
        let dir = match words.tilt {
            Some(t) => {
                let (s, c) = t.to_radians().sin_cos();
                Vec3::new(yaw.sin() * c, s, yaw.cos() * c)
            }
            None => Vec3::new(yaw.sin() * 0.97, 0.24, yaw.cos() * 0.97).normalize(),
        };
        let eye = mid + dir * reach;
        let v = glam::camera::rh::view::look_at_mat4(eye, mid, Vec3::Y);
        let p = glam::camera::rh::proj::directx::perspective(fov, w as f32 / h as f32, reach * 0.05, reach * 4.0);
        let mut view = View::daylight(p * v);
        view.eye = eye;
        if words.night {
            // a night's: the sun and the ambient dim, the sky dark
            (view.sun, view.ambient, view.clear) = (Vec3::splat(0.08), Vec3::splat(0.12), Vec3::new(0.02, 0.02, 0.04));
        }
        // the sun from over the camera's shoulder, so each side is seen lit
        view.sun_dir = (Vec3::new(-dir.x, 0.0, -dir.z) * 0.6 + Vec3::new(dir.z, 0.0, -dir.x) * 0.25 + Vec3::new(0.0, -0.75, 0.0)).normalize();
        let at_eye = Vect3::new(F::new(eye.x), F::new(eye.y), F::new(eye.z));
        crate::lod::place(&mut gpu, &centre, &at_eye);
        for (g, at) in &mut items {
            crate::lod::place(g, at, &at_eye);
        }
        if let Some(g) = cape.as_mut() {
            crate::lod::place(g, &centre, &at_eye);
        }
        if let Some((g, c)) = follower.as_mut() {
            crate::lod::place(g, c, &at_eye);
        }
        // the lights' cord, lit as the decorations' (`decorlights::light_cords`)
        if let Some(d) = &lit {
            let mut cords = crate::decorlights::cords_in(d, 0, eye.to_array());
            crate::decorlights::light_cords(&mut cords, &view);
            // and each bulb's glass, unlit (`toys::glass`)
            cords.extend(crate::toys::glass(d, words.at));
            r.decor = cords;
        }
        let draws: Vec<render::Draw> = std::iter::once(render::Draw::Model(&gpu)).chain(items.iter().map(|(g, _)| render::Draw::Model(g))).chain(cape.iter().map(render::Draw::Model)).chain(follower.iter().map(|(g, _)| render::Draw::Model(g))).collect();
        let mut batches = aura_batches.clone();
        // the lights' glows from this view's eye (drawn nearer it, `decorlights::lifted`)
        if let Some(d) = &lit {
            batches.extend(crate::decorlights::batches_in(d, 0, eye.to_array(), at));
        }
        let particles = (!batches.is_empty()).then_some((v, p, batches.as_slice(), &textures as &render::Textures));
        let rgba = render::capture(&device, &queue, &mut r, w, h, &view, &draws, particles);
        for y in 0..h as usize {
            let src = &rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
            let o = (y * (w as usize * yaws.len()) + k * w as usize) * 4;
            sheet[o..o + w as usize * 4].copy_from_slice(src);
        }
    }
    let mut enc = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(out).map_err(|e| format!("{out}: {e}"))?), w * yaws.len() as u32, h);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().and_then(|mut wr| wr.write_image_data(&sheet)).map_err(|e| e.to_string())?;
    Ok(())
}

/// The hand (0 main, 1 off hand, 2 shield) whose item `item` hangs on
/// `node`: by the node, as two hands may hold the same item.
fn hand_of(cs: &vi::csprite::CSprite<Ee>, words: &Words, node: i32, item: u32) -> usize {
    (0..3).find(|&i| words.items[i] == item && cs.item_node(i) == Some(node)).or_else(|| words.items.iter().position(|&i| i == item)).unwrap_or(0)
}

/// The emitters the held items carry as the world runs them (`Play::in_hand`):
/// each item's own particle sprites under its node, in its own colour, and
/// its hand's aura's (`aura::hand_emitters`), all drawn.
fn held_emitters(lib: &Library, cs: &vi::csprite::CSprite<Ee>, held: &[(i32, u32)], words: &Words, look: &vi::cust::Look, centre: &Matrix44<Ee>) -> Vec<crate::particles::InHand> {
    use crate::particles::{How, InHand};
    let mut out = Vec::new();
    for &(node, item) in held {
        let Some(n) = cs.h.nodes.get(node as usize) else { continue };
        let hand = hand_of(cs, words, node, item);
        let at = Matrix44::mul(&n.world, centre);
        let tint = crate::aura::hand(look, hand);
        for (k, e) in crate::particles::item_emitters(lib, item).into_iter().enumerate() {
            out.push(InHand { key: (0, hand, item, k), world: Matrix44::mul(&e.member, &at), def: e.def, how: How::Sprite(e.flags), drawn: true, tint });
        }
        for (a, off) in crate::aura::hand_auras(&words.pieces, hand) {
            out.extend(crate::aura::hand_emitters_at(lib, 0, hand, item, &at, &a, true, off));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words make the look they say, and the items, race and action;
    /// a stray word is refused (the control).
    #[test]
    fn looks_from_words() {
        let words = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        let w = parse(&words("set=3 tint=8 robe=1 rtint=2 at=900 size=200x300")).unwrap();
        let l = w.look;
        assert_eq!((l.armor, l.armor_tint, l.robe, l.robe_tint, w.at, w.size), ([3, 3, 3, 3, 3, 0], [8; 6], 1, 2, 900, (200, 300)));
        let l = parse(&words("armor=1,2,3,4,5 dye=c03020")).unwrap().look;
        assert_eq!(l.armor, [1, 2, 3, 4, 5, 0]);
        assert_eq!(l.armor_color, Some([[0xC0, 0x30, 0x20, 255]; 6]));
        let bare = parse(&[]).unwrap();
        assert_eq!((bare.look.armor, bare.look.robe, bare.items, bare.race, bare.action), ([0; 6], -1, [0; 3], false, None));
        let held = parse(&words("main=17F9870B off=0xB0A9CBD2 shield=2486a8d7 race=1 action=23")).unwrap();
        assert_eq!((held.items, held.race, held.action), ([0x17F9_870B, 0xB0A9_CBD2, 0x2486_A8D7], true, Some(23)));
        assert!(!parse(&words("race=0")).unwrap().race);
        assert_eq!((bare.tilt, parse(&words("tilt=60")).unwrap().tilt, parse(&words("tilt=-30")).unwrap().tilt), (None, Some(60.0), Some(-30.0)));
        let caped = parse(&words("cape=3 capecolor=c03020")).unwrap();
        assert_eq!(caped.cape, net::cape::Cape { style: 3, color: 0xC030_20FF });
        assert_eq!(bare.cape, net::cape::Cape::default(), "no cape unless asked");
        let helmed = parse(&words("set=3 helm=4 helmfit=0 era=2002 frame=head")).unwrap();
        assert_eq!((helmed.look.armor, helmed.helm_fit, helmed.y2002, helmed.head), ([3, 3, 3, 3, 3, 4], false, true, true));
        assert_eq!((helmed.item_art, parse(&words("items=2002")).unwrap().item_art, parse(&words("items=frontiers")).unwrap().item_art), (None, Some(esf::Era::Y2002), Some(esf::Era::Frontiers)));
        assert!(parse(&words("items=both")).is_err());
        assert_eq!((bare.look.armor[5], bare.helm_fit, bare.y2002, bare.head), (0, true, false, false), "no helm, the fit on, Frontiers' art and the body framed unless asked");
        assert!(parse(&words("frame=feet")).is_err());
        let seated = parse(&words("helm=4 helmseat=head,1.4,0,0.36,0.1")).unwrap();
        assert_eq!(seated.seat, Some((SeatNode::Anchor(crate::slotless::Anchor::Head), crate::slotless::HelmFit { scale: glam::Vec3::splat(1.4), offset: glam::Vec3::new(0.0, 0.36, 0.1) })));
        let stretched = parse(&words("helmseat=6,2.4,1.6,2.0,0,0.48,0.12")).unwrap();
        assert_eq!(stretched.seat, Some((SeatNode::Node(6), crate::slotless::HelmFit { scale: glam::Vec3::new(2.4, 1.6, 2.0), offset: glam::Vec3::new(0.0, 0.48, 0.12) })));
        assert_eq!(parse(&words("helmseat=named,1,0,0,0")).unwrap().seat.map(|s| s.0), Some(SeatNode::Anchor(crate::slotless::Anchor::Named)));
        assert_eq!(bare.seat, None, "the body's own seat unless asked");
        assert!(parse(&words("helmseat=head,1,2")).is_err());
        assert!(parse(&words("helmseat=chin,1,0,0,0")).is_err());
        assert!(parse(&words("sett=3")).is_err());
        assert!(parse(&words("main=sword")).is_err());
        let red = parse(&words("main=88ec092d maincolor=b0102a night=1")).unwrap();
        assert_eq!((red.look.item_color, red.night), (Some([[0xB0, 0x10, 0x2A, 255], [255; 4], [255; 4]]), true));
        assert_eq!(parse(&words("shieldcolor=0000ff")).unwrap().look.item_color, Some([[255; 4], [255; 4], [0, 0, 255, 255]]));
        assert_eq!((bare.look.item_color, bare.night), (None, false), "the disc's look and the daylight unless asked");
        assert!(parse(&words("maincolor=crimson")).is_err());
        assert!(parse(&words("era=1999")).is_err());
    }
}
