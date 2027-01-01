//! Auto-cast and auto targeting, the client's own (the server owner's of
//! 2026-11-11: "lets add auto-cast to abilities to fire off
//! cooldown/timer/buff gone/pet's die similar to the mercs, also auto
//! targeting").
//!
//! An ability on a quick bar the player marks as auto (a right click on its
//! row, a long press on a touch screen, ○ or E held a second on it, or
//! `/autocast`) is used by the client itself when it is ready and its
//! condition holds, through the same `Send0032` a press sends: the server
//! sees an ordinary cast, its own refusals and lockouts as ever, and nothing
//! new goes on the wire (so a PS2-only server is served alike). Its
//! condition is the slot's kind ([`Kind`]), guessed from the ability's scope
//! and its description ([`guess`]) and changed with `/autocast`:
//!
//! - Attack: in a fight (the attack held, or a creature hit the player, its
//!   pet or its group, or they hit one, in the last [`FIGHT_MS`]) with the
//!   target a living creature (an NPC's plate, not a merchant's) within the
//!   ability's range as the server measures it ([`Foe`]): off its recast, it
//!   fires;
//! - Buff: its effect (by its name in the player's effects, channel 0x43:
//!   go-eqoa-server and the reference server put a spell's name there) is not on the
//!   player, or a long one ([`REFRESH_LONGER`]) is within [`REFRESH_BEFORE`]
//!   of the end the client last saw it run to (a server sends no time left of
//!   the player's own effects, so the length is learned, the longest seen);
//!   cast at the player;
//! - Buff on the pet (an ability of scope 3: the server lands it on the
//!   player's pet whatever is targeted, cast.go's castTargetsLocked): only
//!   with a pet out; its effect is looked for in the pet's effects
//!   (go-eqoa-server's 0x7E33, with Extended > Pet Effects on: each with its
//!   time left, so it is cast again within [`REFRESH_BEFORE`] of its end),
//!   and on the player's own (a server that put a pet's buffs there). A
//!   server that sends no pet's effects (a PS2's, or Pet Effects off): a cast
//!   the server began (its lockout, 0x00CD) holds the slot for the buff's
//!   length ([`length`]: its description's "5min", else [`LENGTH_MS`]), and a
//!   pet died, let go or summoned anew ends the hold (petition 1616: a pet
//!   buff was cast three times and switched off, its effect never on the
//!   caster's bar);
//! - Pet: the player has no pet (none summoned, or it died or was let go);
//! - Heal: the player below [`HEAL_PCT`] of its hit points and the heal's
//!   own effect (a heal over time) not on it; cast at the player. With Group
//!   Heals (Extended > Combat > Auto-Cast Group Heals, on by default, for a
//!   cleric, a druid or a shaman alone: [`heals_group`]; Heirloom petition
//!   3915, the server owner's call of 2026-12-03), a heal cast at a target
//!   goes to whoever of the player, its group's members (a merc in the group
//!   is one) and its own mercs is lowest below [`HEAL_PCT`], in the heal's
//!   range and without the heal's effect on them ([`Mate`]); a group heal
//!   fires when any of them is; a heal on the caster alone stays the player's.
//! - Potion: an Alchemist makes another batch when the timer clears and
//!   there's room for more. Making one never drinks or throws it.
//!
//! The order, as the server's mercs choose (`entity/merccast.go`): a heal,
//! the pet, out of a fight the buffs, the attacks, in a fight the buffs,
//! then potion making. Within a kind, the bars' order (the player's own).
//! One auto cast at a time, [`GAP_MS`]
//! apart and never in a cast (its window and the server's 0.4 s after), and
//! never while dead, invisible (a cast ends it), with a window up (a menu,
//! a merchant, a trade), or short of the ability's power (it waits). The
//! client does not know a stun, a silence or a sitting player: the server
//! refuses those casts as it refuses a press. EverQuest Online Adventures
//! casts on the move (the walk walks through a cast), so moving blocks none.
//!
//! A cast the server never began (no lockout came for it, 0x00CD: refused,
//! no target, out of range, short of power) whose outcome is not seen either
//! (a buff's effect, a pet) is a miss: tried again later and later, and after
//! [`MISSES_OFF`] such the slot is taken off auto, the player told. A buff the
//! server began whose effect shows nowhere the client looks (the pet's on a
//! server that sends none of them, one a stronger buff keeps off) is no miss:
//! the slot is held for the buff's length (petition 1616).
//!
//! Auto targeting (Extended > Combat > Auto Target, off by default, or
//! `/autotarget`): with no target, or a dead one, the nearest living creature
//! that hit the player in the last [`FIGHT_MS`] is targeted, else the nearest
//! fighting its pet or group. This uses recent hits and the current enemy
//! published for each NPC. With Auto Target Swap (Extended >
//! Combat, off by default; Heirloom petition 3921, the server owner's call of
//! 2026-12-03), a friendly target (the player, a group member, a merc, a pet,
//! a merchant or another friendly NPC: no foe's plate) is left too, for the
//! nearest living creature that hit the player itself lately ([`AutoCast::
//! swap_target`]); one that hit only the pet or the group does not pull a
//! healer off the friend it is healing. Servers that omit NPC targets still
//! provide any hits visible to this client through 0x00DB.
//!
//! What is auto is kept for each character (`autocast.opt`, a line a
//! character, as the quest guide keeps its own), by the ability's id, so it
//! follows the ability round the bars; Extended > Combat > Auto-Cast turns it
//! all off (`/autocast off`).

use net::dump::Ability;
use std::collections::BTreeMap;

/// What an auto slot waits for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Heal,
    Pet,
    Buff,
    Attack,
    Potion,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Heal => "heal",
            Kind::Pet => "pet",
            Kind::Buff => "buff",
            Kind::Attack => "attack",
            Kind::Potion => "potion",
        }
    }

    pub fn parse(s: &str) -> Option<Kind> {
        Some(match s.to_ascii_lowercase().as_str() {
            "heal" | "heals" => Kind::Heal,
            "pet" | "summon" => Kind::Pet,
            "buff" | "buffs" => Kind::Buff,
            "attack" | "nuke" | "dmg" | "damage" | "art" => Kind::Attack,
            "potion" => Kind::Potion,
            _ => return None,
        })
    }

    /// When it fires on ability `a`, for the chat box: a buff on the pet's
    /// (scope 3) is its; a heal not on the caster alone, with Group Heals
    /// (`group`), the group's.
    pub fn when_for(self, a: &Ability, group: bool) -> &'static str {
        if self == Kind::Buff && a.scope == 3 {
            return "when its effect is gone from your pet";
        }
        if self == Kind::Heal && group && a.scope != 0 {
            return "when you, a group member or your merc is below half health";
        }
        self.when()
    }

    /// When it fires, for the chat box.
    pub fn when(self) -> &'static str {
        match self {
            Kind::Heal => "when you are below half health",
            Kind::Pet => "when you have no pet",
            Kind::Buff => "when its effect is gone from you",
            Kind::Attack => "off its timer in a fight, at your target",
            Kind::Potion => "when ready until the stack is full",
        }
    }
}

/// The least time between two auto casts.
pub const GAP_MS: i64 = 1500;
/// What the server keeps a cast busy past its cast time (go-eqoa-server's
/// `castBusy`, the reference server's 0.37-0.55 s).
pub const BUSY_MS: i64 = 400;
/// A hit given or taken this recently keeps a fight on.
pub const FIGHT_MS: i64 = 10_000;
/// A Heal slot fires below this share of the player's hit points (or, with
/// Group Heals, a group member's or a merc's).
pub const HEAL_PCT: i32 = 50;

/// The classes whose auto heals go to the group with Group Heals on: the
/// cleric (9), the druid (7) and the shaman (8; the Totemcaller passes as
/// one on the wire, `classlabel`). Every other keeps its heals its own.
pub fn heals_group(class: u8) -> bool {
    matches!(class, 7..=9)
}

/// One of the player's side an auto heal may go to (Group Heals): a group
/// member (a merc in the group is one) or the player's own merc, in view.
#[derive(Clone, Debug, PartialEq)]
pub struct Mate {
    pub id: u32,
    /// its health, 0-255 (channel 0x40's, a plate's `p19`)
    pub hp: u8,
    pub distance: f32,
    /// its effects' names where the server sends them (Group Effects), so a
    /// heal over time on it is not cast again
    pub effects: Vec<String>,
}

/// Below `pct` of 255.
fn mate_low(hp: u8, pct: i32) -> bool {
    hp > 0 && i32::from(hp) * 100 < pct * 255
}
/// The same slot is not tried again sooner than this after it was tried.
pub const RETRY_MS: i64 = 3000;
/// At a press (the Smart Button, `onehand`) not sooner than this after its
/// cast is over: enough for the server to refuse it or start its timer, and
/// no longer, or one with a single attack would wait on nothing.
pub const PRESS_RETRY_MS: i64 = 1000;
/// A buff's effect, or a pet, not seen this long after the cast's time: a
/// miss.
pub const SEE_MS: i64 = 8000;
/// The wait after a miss, times the misses in a row.
pub const MISS_WAIT_MS: i64 = 30_000;
/// After this many misses in a row the slot is taken off auto.
pub const MISSES_OFF: u32 = 3;
/// A buff seen to last at least this long is cast again before its end...
pub const REFRESH_LONGER: i64 = 60_000;
/// ...this long before.
pub const REFRESH_BEFORE: i64 = 6000;
/// A buff's length when the client has neither seen it run nor read it in
/// its description (go-eqoa-server's and the lists' usual, "5min").
pub const LENGTH_MS: i64 = 300_000;
/// Auto targeting picks at most one target this often.
pub const TARGET_GAP_MS: i64 = 1000;

/// What a word of an ability's name and description says of it.
fn has(s: &str, words: &[&str]) -> bool {
    words.iter().any(|w| s.contains(w))
}

/// Whether the words name a heal. "Health" alone does not: a buff raises it
/// (Live petition 6384: the wizard's Minor Shielding, "increasing armor class
/// and maximum health", read "heal" in it, so it was auto as a heal, cast
/// below half health and never as it ran out; the druid's Woodskin too).
/// Health given or restored is a heal's: Riverwash's "health to the group",
/// a pact's "some of your health to the target".
fn heals(d: &str) -> bool {
    has(d, &["restores health", "restore health", "health to the group", "health to the target"]) || has(&d.replace("health", " "), &["heal", "increase hitpoints by", "increase hp by", "mend"])
}

/// Whether ability `a` heals its target and is paid for in the caster's own
/// health: the necromancer's pacts ("Transfer some of your health to the
/// target": twice what they heal, on the server) and covenants (three times:
/// "Target, Increase Hitpoints by 540, Decrease Hitpoints 1620 to Self"), the
/// Sacrifice of the Combat Masteries. A heal at a friend, so Mouseover
/// Casting's, and never auto: an auto heal goes to the player for being hurt,
/// and the price is paid first and can kill.
pub fn pays_own_health(a: &Ability) -> bool {
    let d = a.desc.to_lowercase();
    a.scope == 1 && (has(&d, &["your health to the target", "costs the caster", "heals the target. costs the target"]) || (d.starts_with("target, increase hitpoints by") && d.contains("decrease") && has(&d, &["to self", "self only"])))
}

/// Whether a "form of" ability is an illusion's form (no kind for auto-cast);
/// one whose words name only a change kept up, no look, is a buff (Heirloom
/// petition 3841: the monk's Form of the Master, "Increase STR/DEX/STA/AGI by
/// 300, Increase AC by 1500, 30min", could not be made auto). A change of
/// "appearance" that raises the caster's own stats is a buff's form too, as
/// the other forms' "wolf form" is (Live petition 5945: the shaman's Form of
/// the Mauler, "Changes your appearance, raising your STR by 95 and maximum HP
/// by 350 for 30 minutes", could not be made auto, the only form so worded).
fn an_illusions_form(a: &Ability, d: &str) -> bool {
    let raises = names_a_change(a) || has(d, &["raising your", "raises your"]);
    d.contains("form of") && (!raises || has(d, &["illusion", "look like", "turns you", "transform"]) || (d.contains("appearance") && !has(d, &["raising your", "raises your"])))
}

/// A Glamour as the server's records have the line (Live petition 7921: the
/// enchanter's Glamour: Gnome, "Group member, Gnome form, Faction Change, DEX
/// 5 to 25, AGI 5 to 25, ... 60min"): a friend's stats raised for an hour,
/// whatever body comes with it, so a buff kept up like any other. An illusion
/// stays no kind (`guess`: only a look, wanted when the player wants it), and
/// so does a Glamour whose words give no length ("CM: Illusion and faction
/// change.").
fn glamour(a: &Ability) -> bool {
    (0..=2).contains(&a.scope) && a.name.to_ascii_lowercase().starts_with("glamour") && length(&a.desc).is_some()
}

/// Whether the words name a size change ("Grow", "growth"), which is no
/// kind for auto-cast; a verb's "grows" is not one (Heirloom petition 3824:
/// the kerran's Claw, "the harder as it grows", could not be made auto), nor
/// a change "growing with your level" (Live petition 8049: the cleric's
/// Divine Wisdom and Minor Blessing; the Endures, Shadow Tunic), nor a growl
/// (Growl of Battle).
fn grows_size(s: &str) -> bool {
    s.match_indices("grow").any(|(i, _)| !["s", "l", "ing with"].iter().any(|w| s[i + 4..].starts_with(w)))
}

/// What a self-cast Alchemist recipe puts in the pack. The book gives us
/// the description, not the created item's id. Some early spells and the
/// epics describe the use of the potion instead of naming the item.
fn potion_product(a: &Ability) -> Option<String> {
    if a.scope != 0 {
        return None;
    }
    let name = a.name.to_ascii_lowercase();
    let (prefix, recipe) = name.strip_prefix("ascended ").map_or(("", name.as_str()), |n| ("ascended ", n));
    let desc = a.desc.to_ascii_lowercase();
    let item = match recipe {
        "unstable mixture" => "unstable potion",
        "crude refinement" => "watery draught",
        "faulty refinement" => "weak draught",
        "refinement" => "draught",
        "crude sublimation" => "faulty ethereal potion",
        "sublimation" => "ethereal potion",
        "crude quickening" => "faulty alacrity potion",
        "infusion" => "tonic",
        "reconstructive" => "reconstructive",
        "refreshing concoction" => "refreshing concoction",
        "severupidus' cocktail of death" => "cocktail of death potion",
        "severupidus' cocktail of torment" => "severupidus' cocktail",
        _ => {
            // "SELF Summons Acidic Potion", "Summon Acidic Potion X3",
            // "CM: Creates 1 Major Corrective", "Creates 3 Minor Tonics."
            // (Live petition 8092), "Makes a Frosty Potion."
            let line = desc.strip_prefix("ascended (+10%): ").unwrap_or(&desc);
            let line = line.strip_prefix("self ").or_else(|| line.strip_prefix("cm: ")).unwrap_or(line);
            let counted = line.strip_prefix("creates ").and_then(|l| l.split_once(' ')).filter(|(n, _)| n.parse::<u32>().is_ok());
            let product = match counted {
                Some((_, made)) => made,
                None => ["summon ", "summons ", "makes a ", "produces a "].iter().find_map(|verb| line.strip_prefix(verb))?,
            };
            let product = product.trim_end_matches('.').trim_end_matches(" x3");
            // several are named together, the pack's record names one
            let product = match counted {
                Some((n, _)) if n != "1" => product.strip_suffix('s').unwrap_or(product),
                _ => product,
            };
            let product = product.strip_prefix("self ").unwrap_or(product);
            match product.split_ascii_whitespace().last()? {
                "potion" | "draught" | "tonic" | "corrective" | "restorative" | "cocktail" | "vaccine" | "pill" => product,
                _ => return None,
            }
        }
    };
    Some(format!("{prefix}{}", item.strip_prefix(prefix).unwrap_or(item)))
}

/// As in inventory::add_item, a stack can grow even in a full pack, but
/// once full it won't spill into another slot.
fn can_brew(a: &Ability, pack: &[net::dump::NetItem]) -> bool {
    let Some(product) = potion_product(a) else { return false };
    match pack.iter().find(|it| it.item.name.eq_ignore_ascii_case(&product)) {
        Some(it) if it.item.max_stack > 1 => it.quantity < it.item.max_stack,
        Some(it) if it.item.lore != 0 => false,
        _ => pack.len() < crate::inventory::pack_cap(),
    }
}

/// The kind an ability's scope (0 self, 1 a target, 2 the group, 3 the pet)
/// and its words make it, or none where the client cannot tell when it
/// would be wanted (a gate, an illusion, invisibility, an item made, a
/// resurrection, a pet's own spell...): the player may still name one with
/// `/autocast`.
pub fn guess(a: &Ability) -> Option<Kind> {
    if potion_product(a).is_some() {
        return Some(Kind::Potion);
    }
    // a summoning first: its words (a wizard's familiar, "Summons Efreeti
    // Lord") would read as a buff or as no kind (petition 1654)
    if summons_pet(a) {
        return Some(Kind::Pet);
    }
    let d = format!("{} {}", a.name, a.desc).to_lowercase();
    // the vampires' Feed ("Primary method for gaining Units of Blood"): a bite
    // of the target (go-eqoa-server's line "Target, Decrease Hitpoints by 400,
    // Summon Unit of Blood") whose words name no harm, so it was guessed none
    // and could not be made auto with a click (petition 3178)
    if a.scope == 1 && d.contains("gaining units of blood") {
        return Some(Kind::Attack);
    }
    // a warrior's armour strikes and a tank's taunts, whose other words read as
    // a buff's or a heal's ("Rend": "A slashing attack rends your enemies
    // armor"; "Glorious Taunt": "Target, Increase Hate by 100 ..., Increase HP
    // by 4 to self", cast at half health): Heirloom petition 4432's sweep
    if a.scope == 1 && !d.contains("proc") && has(&d, &["slashing attack", "increase hate by"]) {
        return Some(Kind::Attack);
    }
    if glamour(a) {
        return Some(Kind::Buff);
    }
    // a heal paid in the caster's own health: its price ("Decrease Hitpoints
    // 1620 to Self") read as a harm, so a covenant was an attack, cast at the
    // foe
    if pays_own_health(a) {
        return Some(Kind::Heal);
    }
    // a target's damage or heal named outright goes past the words that
    // name no kind (Heirloom petition 4060's sweep: the rogue's Rush,
    // "Target, Pickpocket, Decrease HP via Backstab by 16", Lava Breath,
    // "Target, Decrease Hitpoints by 2000", Bind Wounds, "Target, Increase
    // Hitpoints by 250", Wild Growth's "Increase Hitpoints by 650")
    // "succor" is the evacuation's word (Succor, Lesser Succor), save in a
    // group spell that names a change: the bard's Dirge of Succor, "Group, Increase AGI by 50
    // and Increase AC by 250, 2min", a group buff, read it and was no auto
    // buff (Live petition 6314)
    // "track" is a tracking's word, save in a spell that names a change: the
    // ranger's Tracker's Instinct, "Target, Increase DEX by 25, 5min", and
    // Tracker's Wisdom, two buffs, read it in their names and were no auto
    // buffs (Live petition 8188)
    let named_outright = a.scope == 1 && has(&d, &["decrease hitpoints", "decrease hp", "dealing damage", "causing damage", "striking the target", "increase hitpoints by"]);
    // breathing underwater is no kind, a spell merely named for a breath is
    // what its words say (Heirloom petition 5103: the CM's Night Breath +,
    // "Gives your attacks a chance to deal additional damage, and raises INT
    // by 60.", a buff on oneself, could not be made auto)
    if !named_outright && (has(&d, &["gate", "teleport", "portal", "invis", "conceal", "hide", "illusion", "assume the form", "disguise", "resurrect", "ressurect", "revive", "rez ", "an item", "summon item", "creates", "draught", "charm", "lull", "pacify", "calm", "feign", "camouflage", "levitat", "underwater", "breathe", "conjure's a stone", "shrink", "forage", "bind", "evacuat", "pickpocket", "raiment", "experience", "familiar", "eye of", "mana stone"]) || grows_size(&d) || an_illusions_form(a, &d) || (d.contains("succor") && !(a.scope == 2 && names_a_change(a))) || (d.contains("track") && !names_a_change(a))) {
        return None;
    }
    // a buff on the pet (scope 3: the server lands it on the pet whatever is
    // targeted): its words, never a heal of it ("Pet Heal", "Increase
    // Hitpoints by 539") nor a harm
    if a.scope == 3 {
        let heal = has(&d, &["pet heal", "heal hp", "heals ", "heal your", "increase hitpoints by", "increase hp by", "restores health", "restore health", "mend", "repair"]);
        let buff = has(&d, &["buff", "proc", "increas", "empower", "strengthen", "reinforce", "mastery", "mark", "aura", "shield", "regenerat", "over time", "per tic", "min"]);
        // a heal that lasts, laid on with the rest of a buff, is the buff's
        // (Live petition 6065: the CM's Enduring Energize, "Raises your pet's
        // STR, STA and DEX by 30 and heals it 68 HP per tick for 30
        // minutes", read "heals " and could not be an auto buff, where the
        // necromancer's pet buffs, which never say heal, could)
        let lasts = has(&d, &["per tic", "over time", "minute", "min,", "min.", "hour"]) || d.trim_end().ends_with("min");
        return (buff && (!heal || lasts)).then_some(Kind::Buff);
    }
    // anything wider (4) the player casts
    if !(0..=2).contains(&a.scope) {
        return None;
    }
    // a cure: its words name what it takes away ("This spell will remove
    // Minor Poison from the target", "Removes poison and disease"), which
    // read as a harm below, so a right click made an Antidote an Attack slot
    // fired at the foe in a fight (owner 2026-11-27). No kind: no slot waits
    // for what it needs (the player poisoned or diseased: the client is not
    // told an effect is one), and a Buff's would cast it on a clean player
    // until its effect, which never shows, took it off. One that also makes
    // a change kept up (Spirit of the Wolf's "Increases the target's
    // movement speed. Removes harmful effects") stays as its change reads.
    if cures(a) && !names_a_change(a) {
        return None;
    }
    let harmful = has(&d, &["decrease", "damage", "injur", "assault", "strike", "rakes", "claws", "attack", "drain", "steal", "siphon", "syphon", "curse", "diminish", "resisted by", "debuff", "taunt", "hate", "provoke", "attention of your enemy", "root", "snare", "stun", "lance", "bolt", "blast", "burn", "shot", "blow", "slash", "pierce", "crush", "melee", "smite", "nuke", "lightning", "fire", "frost", "poison", "disease", "storm", "shock", "sleet", "spray", "jet", "slam", "malady", "affliction", "fever", "blight", "corrosive", "venom", "gale", "wilting", "sickening", "decaying wind", "reducing your target", "reduces your target", "reduces a target", "reducing their", "lowers the target", "striking", "dealing damage", "causing damage", "kick", "flurry", "boot upgrade", "pandemonium", "upgraded dot"]);
    // a debuff's words: "reducing your targets armor class" (Heirloom
    // petition 4058: the bard's Clashing Verses, "Surrounds your target with
    // clashing verses", read "surround" and "armor" as a buff's, was cast at
    // a friend and never at the foe), "reduces your targets strength"
    // (Heavy Arms), "reducing their strength" (Lumbering Arms)
    // a buff's own words go first: "increases the target's armor", "Defensive
    // Proc" (a proc names damage it does when the player is struck); never in
    // a harm's own words: a "debuff" is no buff, "Increase 30% based on DEX"
    // is its damage's modifier, "mind" no minutes (petition 2664: Lightning
    // Blast, "Target, ecrease Hitpoints by 708 ; Increase 30% based on DEX",
    // was guessed a buff, cast at its caster, refused and switched off)
    let w = not_lasting_words(&d);
    // a proc laid on a friend's attacks names the damage it adds ("Imbues
    // your attacks ... a chance to deal additional arcane damage": the
    // enchanter's Chaotic Flux, Live petition 5954, was guessed an attack and
    // started the auto-attack on a friend it was cast at)
    let lasting = has(&w, &["buff", "proc", "increase", "aura", "skin", "shield", "armor", "min", "regenerat", "over time", "per tic", "surround", "imbue", "your attacks", "your weapon"]);
    // a proc worn on the player's own hits, kept up: its harm is what the
    // wearer's strikes do (Heirloom petition 4349: the necromancer's Corrupt,
    // "Takes a zombie's form; your strikes drain the enemy's health and power
    // to you. Modified by INT. 5min", a friendly target's buff on the server,
    // was cast at the foe as an attack)
    let on_own_hits = lasting && has(&d, &["your strikes", "your attacks", "when you strike", "when you hit", "your melee hits"]);
    // a damage shield worn, kept up: its harm is what it does to those who
    // hit its wearer (Heirloom petition 4485: the CM's Bladecoat +, "A buff
    // that increases your armor. Damages those who strike you.", cast at a
    // target, was guessed an attack and could not be an auto buff), or the
    // friend it is cast at (Live petition 6142: the magician's Frigid Aura,
    // "Damages those who strike the target.", started the auto-attack on a
    // friend's pet with Attack With Abilities on)
    let shields_wearer = lasting && has(&d, &["damage shield", "who strike you", "who strikes you", "who strike the target", "who hit you", "who hits you", "who attack you", "who attacks you", "when you are hit", "when you are struck"]);
    if a.scope == 1 && harmful && !on_own_hits && !shields_wearer && !(lasting && !has(&d, &["decrease", "drain", "steal", "siphon", "syphon", "curse", "diminish", "resisted by", "target, decrease", "strike", "injur", "debuff", "your enemy", "reducing your target", "reduces your target", "reduces a target", "reducing their", "lowers the target", "striking", "dealing damage", "causing damage"])) {
        return Some(Kind::Attack);
    }
    let heal = heals(&d) && !has(&d, &["pet heal"]);
    // its words less "minor" (Heirloom 5007: Minor Healing, "Heals the
    // target 20 HP per tick for 24 seconds", read "min" in its own name as
    // minutes and was guessed a buff)
    // "steadily": the druid's Regenerative Aura, "steadily restores health
    // over time", ten minutes of it
    let timed = has(&w, &["min", "buff", "30m", "hour", "steadily"]);
    // a heal the player wears, set off by a hit on it (a damage shield, a
    // defensive proc): a buff, kept up, not cast at half health (petition
    // 5183: the paladin's Fervor, "A damage shield that heals you over time
    // when you are hit", a 5 minute self buff on the server)
    let worn = has(&d, &["damage shield", "when you are hit", "when hit", "when struck", "defensive proc"]);
    if heal && !timed && !worn {
        return Some(Kind::Heal);
    }
    if a.scope == 0 || a.scope == 2 || (a.scope == 1 && lasting) {
        return Some(Kind::Buff);
    }
    None
}

/// Whether Mouseover Casting (`Play::mouseover_target`) may send ability `a`
/// to the friend under the mouse: a heal or a buff cast at a target
/// (petition 2960, `guess`), or a friend's utility spell cast at a target
/// (`friend_utility`, petition 3350).
pub fn mouseover(a: &Ability) -> bool {
    a.scope == 1 && (matches!(guess(a), Some(Kind::Heal | Kind::Buff)) || friend_utility(a))
}

/// A utility spell a player casts at a friend (Heirloom petition 3350,
/// Cucumber: "can beneficial spells of all kinds become mouseover?"), which
/// `guess` names no kind on purpose, so auto-cast never starts one, but which
/// Mouseover Casting may send to the friend under the mouse: invisibility
/// (Invisibility, Camouflage, Elemental Veil, Superior Invisibility, the
/// Boons), illusions and glamours, levitation, water breathing, shrink and
/// grow, movement speed (Spirit of the Wolf), a cure (Antidote, Curative,
/// Purity), and a "Target, Increase ..." heal or buff a word of `guess`'s
/// list caught (Bind Wounds, Wild Growth, Forest's Succor).
/// Never a harm, nor one that acts on a creature (charm, lull, calm, root,
/// snare, tracking, pickpocketing), on the caster or the group whoever is
/// targeted (a gate, a teleport, a portal, an evacuation, a "Self" record),
/// on a corpse (a resurrection), nor one that makes something (a summoning,
/// an item, a potion), a feign or a bind, nor a familiar's own spells.
pub fn friend_utility(a: &Ability) -> bool {
    if a.scope != 1 || summons_pet(a) {
        return false;
    }
    let desc = a.desc.to_lowercase();
    let d = format!("{} {}", a.name, desc).to_lowercase();
    if has(&d, HARMS) {
        return false;
    }
    // what reads as a heal or buff of the target in the records' own words
    // ("Target, Increase Hitpoints by 250", "Target, Increase DEX by 25"):
    // caught by `guess`'s list only for a word of its name
    if desc.starts_with("target, increase") {
        return true;
    }
    if has(&d, &["charm", "lull", "pacify", "calm", "sooth", "aggress", "aggro", "root", "snare", "track", "pickpocket", "gate", "teleport", "portal", "evacuat", "succor", "resurrect", "ressurect", "reviv", "reanimat", "rez ", "summon", "creates", "an item", "draught", "potion", "feign", "bind", "self", "familiar", "its owner", "experience", "mask", "lich"]) {
        return false;
    }
    has(&d, &["invis", "camouflage", "conceal", "illusion", "glamour", "form", "disguise", "appearance", "levitat", "breath", "shrink", "grow", "movement speed", "run faster", "runs faster", "sow", "spirit of the wolf"]) || has(&d, CURE_WORDS)
}

/// The words of a harm, or of a debuff of a creature, that a friend's spell
/// never has (poison and disease stay out: a cure names what it removes).
const HARMS: &[&str] = &["decrease", "damage", "injur", "strike", "attack", "drain", "steal", "siphon", "resisted by", "debuff", "taunt", "hate", "stun", "slow", "bolt", "blast", "nuke", "aoe", "bite", "backstab", "foe", "claw", "rake"];

/// The words of a cure ("removes Poison", "Cures Posions", "Cure Mystical
/// Plague"; "cure " and "cures", never "secure").
const CURE_WORDS: &[&str] = &["remove", "cures", "cure ", "antidote", "curative", "purity"];

/// Whether ability `a` cures (the Antidotes, the Curatives, the Purities,
/// Cure Mystical Plague, Envaric Salve): its name or words name what it
/// takes away, and no harm of its own (Christmas Rabies, "disease damage...
/// It cannot be cured", is a harm).
pub fn cures(a: &Ability) -> bool {
    let d = format!("{} {}", a.name, a.desc).to_lowercase();
    has(&d, CURE_WORDS) && !has(&d, HARMS)
}

/// Description `d` (lowercase) without the words of a harm that read as a
/// buff's: "debuff", "mind", and a damage modifier ("increase 30% based on",
/// "modified 15% based on").
fn not_lasting_words(d: &str) -> String {
    // "Increase Hate by 450" is a taunt's harm, not a lasting gain (Live
    // petition 5745, Warsloth: the warrior's shouts, "Target, Increase Hate by
    // 100 ; Increase 10% based on STR, AOE", were guessed buffs, cast at the
    // warrior and switched off)
    let mut w = d.replace("debuff", " ").replace("mind", " ").replace("minor", " ").replace("increase hate", " ").replace("increases hate", " ");
    // "% based" alone too: Baiting Shout's record has "Increase 10% based, AOE" (petition 5745)
    while let Some(at) = w.find("% based") {
        // back over the number to its word ("increase 30", "modified 15")
        let head = w[..at].trim_end_matches(|c: char| c.is_ascii_digit() || c == '.');
        let head = head.trim_end();
        let start = ["increase", "increased", "modified", "mod"].iter().find(|m| head.ends_with(*m)).map_or(head.len(), |m| head.len() - m.len());
        w.replace_range(start..at + "% based".len(), " ");
    }
    w
}

/// Whether ability `a` summons a pet, by its name and words: a summoning
/// ("Summons", "Summon", "Calls ... to your side") of a pet, of a creature to
/// aid or fight by the player, of a familiar, a guardian, an elemental...;
/// an ability named "Summon <creature>" ("Summon Efreeti Lord": "Summons
/// Efreeti Lord"); the druids' pets, whose records say nothing ("Kindred
/// Spirit", "Spiritual Guide"). Never one that makes an item, a drink, a
/// potion, a companion (go-eqoa-server's makes no pet of those) or an aura.
pub fn summons_pet(a: &Ability) -> bool {
    let n = a.name.to_lowercase();
    let d = a.desc.to_lowercase();
    if has(&d, &["item", "creates", "drink", "potion", "charges", "companion", "aura", "illusion"]) || has(&n, &["summon:", "potion"]) {
        return false;
    }
    let named = n.starts_with("summon ");
    // "comes to her aid": the mermaid's water pets, whose "to mend her" read as
    // a heal
    let summoning = named || has(&d, &["summon", "summun", "calls ", "comes to her aid"]);
    let of_a_pet = named
        || has(&d, &["pet", "to aid you", "to your aid", "to her aid", "to your defense", "by your side", "to your side", "to fight", "familiar", "familar", "guardian", "golem", "animation", "elemental", "skeleton", "skeletal", "spectre", "zombie", "mummy"]);
    let druids = d.trim().is_empty() && a.scope == 0 && (n.starts_with("spiritual ") || ["companion spirit", "feral spirit", "frenzied spirit", "kindred spirit", "vigilant spirit"].contains(&n.as_str()));
    (summoning && of_a_pet) || druids
}

/// Whether an ability's description names a change it makes to a body (a
/// stat, a proc, a shield): a buff's words, never a summoning's. A slot whose
/// cast was followed by another pet is made a pet slot only without them
/// (petition 1997: Ebonweave, a necromancer's AC buff, was).
pub fn names_a_change(a: &Ability) -> bool {
    // "raises"/"lowers" too (Heirloom 5018: the shaman's Deftness, "Raises the
    // target's AGI and DEX by 25 for 30 minutes", cast as a pet came, was made
    // a pet slot and never put back)
    // "increasing" too (Minor Shielding, Woodskin), and "raising": the
    // shaman's forms ("Changes your appearance, raising your STR by 200 and
    // maximum HP by 650"), Roaring Mask made a pet slot by a pet that changed
    // as it was cast
    has(&a.desc.to_lowercase(), &["increas", "decreas", "raise", "raising", "lower", "proc", "regenerat", "absorb", "shield", "per tic", "over time"])
}

/// A buff's length as its description gives it ("Pet, Increase STR & DEX by
/// 10, 5min", "for thirty minutes", "1 hour"), in ms: the first number with a
/// unit of time after it.
pub fn length(desc: &str) -> Option<i64> {
    let d = desc.to_lowercase();
    let words: Vec<&str> = d.split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let unit = |u: &str| -> Option<i64> {
        Some(match u {
            "m" | "min" | "mins" | "minute" | "minutes" => 60_000,
            "h" | "hr" | "hrs" | "hour" | "hours" => 3_600_000,
            "s" | "sec" | "secs" | "second" | "seconds" => 1000,
            _ => return None,
        })
    };
    let number = |w: &str| -> Option<i64> {
        if let Ok(n) = w.parse::<i64>() {
            return Some(n);
        }
        const WORDS: [(&str, i64); 13] = [("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("ten", 10), ("fifteen", 15), ("twenty", 20), ("thirty", 30), ("forty", 40), ("fifty", 50), ("sixty", 60)];
        WORDS.iter().find(|(s, _)| *s == w).map(|&(_, n)| n)
    };
    for (i, w) in words.iter().enumerate() {
        // "5min", "30m", "1hr"
        let digits = w.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 && digits < w.len()
            && let (Ok(n), Some(u)) = (w[..digits].parse::<i64>(), unit(&w[digits..]))
        {
            return Some(n * u);
        }
        // "5 min", "thirty minutes"
        if let (Some(n), Some(u)) = (number(w), words.get(i + 1).and_then(|u| unit(u))) {
            return Some(n * u);
        }
    }
    None
}

/// Whether an effect's name (channel 0x43: at most 31 characters, the
/// server's cut) is the ability named `name`.
pub fn effect_is(effect: &str, name: &str) -> bool {
    if effect.is_empty() {
        return false;
    }
    if effect.eq_ignore_ascii_case(name) {
        return true;
    }
    let n = effect.chars().count();
    n >= 31 && name.chars().take(n).collect::<String>().eq_ignore_ascii_case(effect)
}

/// The player's target as a foe, as play sees it this frame: a living
/// creature with an NPC's plate (not a merchant's, a banker's...), and how
/// far it is.
///
/// Its reach is the server's (go-eqoa-server's castTargetsLocked, CLIENT's
/// TargetInRange): centre to centre, from where the client last told the
/// server the player stands (its 0x40) to where the server last put the
/// creature, within the ability's range plus the creature's own allowance
/// ([`reach_extra`]), and not a step past it. A cast the server refuses as
/// out of range waits [`RETRY_MS`], and the slots after it go first: a
/// leftmost slot sent from the client's own reach (one more than the
/// ability's, from the drawn places) as a creature came in was refused at
/// the edge, and the next slot fired before it (a ranger's True Shot or a
/// monk's Manticore Tail at the start of a fight, 2026-12-07).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Foe {
    pub distance: f32,
    /// the creature's reach allowance ([`reach_extra`])
    pub reach: f32,
}

/// The reach CLIENT's TargetInRange and the server add for a large creature
/// (npc flags 0x400: 3) or a huge one (0x800: 5), from its entity's flags.
pub fn reach_extra(npc_flags: u16) -> f32 {
    if npc_flags & 0x400 != 0 {
        3.0
    } else if npc_flags & 0x800 != 0 {
        5.0
    } else {
        0.0
    }
}

/// What play knows this game frame, for the choice.
#[derive(Clone, Debug, Default)]
pub struct Now<'a> {
    /// the session's clock, ms
    pub ms: i64,
    /// dead, or lying as the dead do
    pub dead: bool,
    /// in a cast: its window, or the server's busy time after it
    pub casting: bool,
    /// a window up: a menu, a merchant, a trade, the spell book...
    pub window: bool,
    pub invisible: bool,
    /// hit points and their most, power
    pub hp: i32,
    pub hp_max: i32,
    pub power: i32,
    /// Only on an Alchemist with a known self target.
    pub alchemist_pack: Option<&'a [net::dump::NetItem]>,
    pub has_pet: bool,
    /// the pet's id, when there is one
    pub pet: Option<u32>,
    /// the pet's effects with the ms left of each, from a server that sends
    /// them (0x7E33; none: it sends none, or Pet Effects is off)
    pub pet_effects: Option<Vec<(String, i64)>>,
    /// the attack held (the 0x40 carries it)
    pub attacking: bool,
    /// the target, a foe
    pub foe: Option<Foe>,
    /// the player's effects' names
    pub effects: Vec<String>,
    /// the ms left of each of the player's effects the server says (the Buff
    /// Window's set, 0x7E58; empty: no set, or no end kept)
    pub left: Vec<(String, i64)>,
    /// the ability bars shown (`Play::ability_bars`)
    pub bars: i32,
    /// the spell gem attached to the PC cursor
    pub carried: Option<i64>,
    /// Group Heals on for this character (`heals_group`), and the side its
    /// heals may go to (none: the player's alone)
    pub group_heals: bool,
    pub mates: Vec<Mate>,
    /// Auto-Cast Take Turns (Heirloom petitions 4909, 4910): the ready
    /// attacks take turns, the one sent longest ago first; off, the bars'
    /// order, the first ready slot first
    pub take_turns: bool,
    /// The Smart Button's choice (`onehand`), made at a press: a friend is
    /// healed below this percent, and the wait between two auto casts is the
    /// player's own. None: auto-cast's.
    pub pressed: Option<i32>,
}

/// An auto cast to send: the ability (its id), and whether at the player
/// (a buff, a heal, a summoning) rather than the target, or at a friend
/// (`at`: a group heal's lowest, Group Heals).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cast {
    pub id: i64,
    pub kind: Kind,
    pub at_self: bool,
    pub at: Option<u32>,
}

/// One auto slot's last try.
#[derive(Clone, Copy, Debug, Default)]
struct Try {
    /// not before this again
    next: i64,
    /// a buff's or a summoning's outcome still to be seen, by when
    watch: Option<i64>,
    misses: u32,
    /// when it was sent
    sent: i64,
    /// the server began it (its lockout came, 0x00CD)
    began: bool,
    /// a begun buff whose effect shows nowhere the client looks: not cast
    /// again before this
    held: Option<i64>,
    /// the pet when it was sent
    pet: Option<u32>,
}

/// A creature in a fight with the player's side: when it last hit the
/// player, when it last hit the pet or the group, when the player's side
/// last hit it.
#[derive(Clone, Copy, Debug, Default)]
struct Fight {
    on_me: Option<i64>,
    on_friend: Option<i64>,
    by_us: Option<i64>,
}

/// A creature auto targeting may take, as play sees it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Seen {
    pub id: u32,
    /// an NPC's plate (`m_p256` 0): not a player, not a pet
    pub npc: bool,
    /// Its current combat target in the entity stream is a member of our side.
    pub targeting_friend: bool,
    pub alive: bool,
    pub distance: f32,
}

/// The auto slots of the character played, and what they need between frames.
#[derive(Clone, Debug, Default)]
pub struct AutoCast {
    /// by the ability's id
    pub on: BTreeMap<i64, Kind>,
    /// whose (the server id and the name), as `questguide` keys its record
    who: Option<(i64, String)>,
    /// the last auto cast sent
    last: Option<i64>,
    tries: BTreeMap<i64, Try>,
    /// each effect on the player since when (none: on before the client saw
    /// it begin), and the longest each was seen to last
    since: BTreeMap<String, Option<i64>>,
    lasted: BTreeMap<String, i64>,
    /// the effects have been looked at once (a login's are not "new")
    looked: bool,
    fights: BTreeMap<u32, Fight>,
    /// the last target auto targeting took
    targeted: Option<i64>,
    /// the pet last seen: another (or none) ends a pet buff's hold
    pet: Option<u32>,
    /// ○ or E held on the HUD's selection: its ability, since when, done
    hold: Option<(i64, i64, bool)>,
    /// what to say in the chat box
    pub said: Vec<String>,
    /// Group Heals on for the character played (play sets it each frame),
    /// for what the chat box says of a heal
    pub group_heals: bool,
    /// what the server lets the client cast by itself (play sets it each
    /// frame); none, no limits
    pub limits: Option<Limits>,
}

/// What the server lets this client cast by itself (`settings::automation`):
/// what is off, and each spell's kind as the server reads what it does. The
/// words a player sees do not say it (Roar's "increases your hit points" is a
/// heal), nor does the kind `/autocast` gave it.
#[derive(Clone, Debug, Default)]
pub struct Limits {
    pub off: u32,
    pub kinds: std::sync::Arc<BTreeMap<i64, u8>>,
}

impl Limits {
    /// The kind ability `id`, auto as `kind`, may be cast as, none where it may
    /// not (go-eqoa-server's `entity.AutoKind`: 1 a buff on its caster alone, 2 on the
    /// pet, 3 a recipe, 4 an attack, 5 a heal, 6 a group's, 7 a summoning).
    fn allowed(&self, id: i64, kind: Kind) -> Option<Kind> {
        use crate::settings::automation::{ATTACKS, GROUP_SPELLS, HEALS, PET_SUMMONS};
        let on = |bit: u32| (self.off & bit == 0).then_some(kind);
        match self.kinds.get(&id)? {
            1 | 2 => Some(Kind::Buff),
            3 => Some(Kind::Potion),
            4 => on(ATTACKS),
            5 => on(HEALS),
            6 => on(GROUP_SPELLS),
            7 => on(PET_SUMMONS),
            _ => None,
        }
    }
}

/// What the chat box says of an ability the server keeps off auto-cast.
pub fn not_here(name: &str) -> String {
    format!("{name} can't be auto-cast on this server: only buffs on you alone or your pet, and Alchemist potions, can.")
}

/// The file the auto slots are kept in.
pub const FILE: &str = "autocast.opt";

impl AutoCast {
    /// The character played: its auto slots read when it is another.
    pub fn character(&mut self, server_id: i64, name: &str) {
        if self.who.as_ref().is_some_and(|(i, n)| *i == server_id && n == name) {
            return;
        }
        *self = AutoCast { who: Some((server_id, name.to_string())), on: kept_of(&crate::settings::auto_cast_file(), server_id, name), ..Default::default() };
    }

    /// The wait between two auto casts over (the tests').
    #[cfg(test)]
    pub fn free_now(&mut self) {
        self.last = None;
    }

    /// The kind an ability auto as `kind` is cast as here, none where the
    /// server keeps it off (its mark is kept for a server that does not).
    pub fn kind_here(&self, id: i64, kind: Kind) -> Option<Kind> {
        self.limits.as_ref().map_or(Some(kind), |l| l.allowed(id, kind))
    }

    /// The auto slots that are cast here: the marks drawn on the bars.
    pub fn on_here(&self) -> std::collections::BTreeSet<i64> {
        self.on.iter().filter(|(id, k)| self.kind_here(**id, **k).is_some()).map(|(id, _)| *id).collect()
    }

    fn keep(&self) {
        if let Some((id, name)) = &self.who {
            let text = with_kept(&crate::settings::auto_cast_file(), *id, name, &self.on);
            crate::settings::save_auto_cast_file(&text);
        }
    }

    /// The slot of ability `id` auto as `kind`, or not (`None`); kept.
    pub fn set(&mut self, id: i64, kind: Option<Kind>) {
        match kind {
            Some(k) => {
                self.on.insert(id, k);
            }
            None => {
                self.on.remove(&id);
            }
        }
        self.tries.remove(&id);
        self.keep();
    }

    /// The slot of `a` turned: auto as its guess, or not. The line to say.
    pub fn toggle(&mut self, a: &Ability) -> String {
        if self.on.contains_key(&a.id) {
            self.set(a.id, None);
            return format!("Auto-cast off: {}.", a.name);
        }
        if pays_own_health(a) {
            return format!("Auto-cast can't use {}: you pay for it with your own health, and it could kill you.", a.name);
        }
        let kind = guess(a);
        if self.kind_here(a.id, kind.unwrap_or(Kind::Buff)).is_none() {
            return not_here(&a.name);
        }
        match kind {
            Some(k) => {
                self.set(a.id, Some(k));
                format!("Auto-cast on: {} ({}, {}).", a.name, k.word(), k.when_for(a, self.group_heals))
            }
            None => format!("Auto-cast can't tell when to use {}: type /autocast {} attack, buff, pet or heal.", a.name, a.name),
        }
    }

    /// A 0x00DB: `attacker` hit (or healed) `defender`; `me`, the pet and the
    /// group are the player's side.
    pub fn hit(&mut self, attacker: u32, defender: u32, ms: i64, me: Option<u32>, friends: &[u32]) {
        let ours = |id: u32| Some(id) == me || friends.contains(&id);
        if ours(attacker) && !ours(defender) {
            self.fights.entry(defender).or_default().by_us = Some(ms);
        } else if ours(defender) && !ours(attacker) {
            let f = self.fights.entry(attacker).or_default();
            if Some(defender) == me {
                f.on_me = Some(ms);
            } else {
                f.on_friend = Some(ms);
            }
        }
        self.fights.retain(|_, f| [f.on_me, f.on_friend, f.by_us].into_iter().flatten().any(|t| ms - t < 6 * FIGHT_MS));
    }

    /// The effects on the player now: when each began, and how long each that
    /// ended had lasted.
    pub fn effects(&mut self, names: &[String], ms: i64) {
        let gone: Vec<String> = self.since.keys().filter(|n| !names.contains(n)).cloned().collect();
        for n in gone {
            if let Some(Some(s)) = self.since.remove(&n) {
                let l = self.lasted.entry(n).or_insert(0);
                *l = (*l).max(ms - s);
            }
        }
        for n in names {
            if !n.is_empty() && !self.since.contains_key(n) {
                self.since.insert(n.clone(), self.looked.then_some(ms));
            }
        }
        self.looked = true;
    }

    /// Whether the buff named `name` is on the player and not near its end.
    fn buff_held(&self, name: &str, effects: &[String], left: &[(String, i64)], ms: i64) -> bool {
        let Some(e) = effects.iter().find(|e| effect_is(e, name)) else { return false };
        // the server's time left, when it says it: a length learned from a run
        // cut short (a zone, a relog) refreshed the buff every lasted-6 s, and
        // each early recast kept it from ever being learned longer (Heirloom
        // petition 4196: Panther's Alacrity, 30 minutes, recast every minute)
        if let Some(&(_, left)) = left.iter().find(|(n, _)| effect_is(n, name)) {
            return left > REFRESH_BEFORE;
        }
        match (self.since.get(e).copied().flatten(), self.lasted.get(e).copied()) {
            (Some(s), Some(l)) if l >= REFRESH_LONGER => ms < s + l - REFRESH_BEFORE,
            _ => true,
        }
    }

    /// Whether buff `a`'s effect shows where the client looks: on the
    /// player, or (a buff on the pet) in the pet's effects.
    fn shows(a: &Ability, now: &Now) -> bool {
        now.effects.iter().any(|e| effect_is(e, &a.name)) || (a.scope == 3 && now.pet_effects.as_ref().is_some_and(|l| l.iter().any(|(e, _)| effect_is(e, &a.name))))
    }

    /// Whether buff `a` is up and not near its end: on the player
    /// (`buff_held`), or on the pet with more than `REFRESH_BEFORE` left.
    fn buff_up(&self, a: &Ability, now: &Now) -> bool {
        self.buff_held(&a.name, &now.effects, &now.left, now.ms) || (a.scope == 3 && now.pet_effects.as_ref().is_some_and(|l| l.iter().any(|(e, left)| effect_is(e, &a.name) && *left > REFRESH_BEFORE)))
    }

    /// Buff `a`'s length: as the client saw it run on the player, else as its
    /// description says, else `LENGTH_MS`.
    fn length_of(&self, a: &Ability) -> i64 {
        self.lasted.iter().find(|(e, _)| effect_is(e, &a.name)).map(|(_, &l)| l).or_else(|| length(&a.desc)).unwrap_or(LENGTH_MS)
    }

    /// What each auto slot's last try came to: a buff's effect seen, or a pet,
    /// is a success; a buff the server began (its lockout, 0x00CD) whose
    /// effect is not seen is held for its length; neither by its time a miss,
    /// waited out longer each time, and the slot taken off auto after
    /// `MISSES_OFF` (said). Another pet (or none) ends the pet buffs' holds.
    fn watch(&mut self, abilities: &BTreeMap<i64, Ability>, now: &Now) {
        // a slot marked a buff that is a summoning (by its words, or a new pet
        // came of its cast, its effect seen nowhere): a pet slot, kept so
        // (petition 1654: Summon Efreeti Lord marked a buff was cast again
        // over its pet)
        let summons: Vec<(i64, String)> = self
            .on
            .iter()
            .filter(|&(_, &k)| matches!(k, Kind::Buff | Kind::Heal))
            .filter_map(|(id, &k)| abilities.get(id).map(|a| (a, k)))
            .filter(|&(a, k)| {
                summons_pet(a)
                    || (k == Kind::Buff && a.scope != 3 && !names_a_change(a) && !Self::shows(a, now) && now.pet.is_some() && self.tries.get(&a.id).is_some_and(|t| t.watch.is_some() && now.pet != t.pet))
            })
            .map(|(a, _)| (a.id, a.name.clone()))
            .collect();
        for (id, name) in summons {
            self.on.insert(id, Kind::Pet);
            self.tries.remove(&id);
            self.keep();
            self.said.push(format!("Auto-cast: {name} summons a pet, so it is cast {}.", Kind::Pet.when()));
        }
        // a slot made a pet slot by the pet its cast seemed to bring, though its
        // words name a change of the caster's own (petition 1997: Ebonweave,
        // "Self, Increase AC by 320", kept as a pet): a buff again. So is one
        // kept as a heal for the "health" it raises beside the armor class
        // (Live petition 6384: Minor Shielding, Woodskin)
        let raised = |a: &Ability| a.desc.to_lowercase().contains("increasing armor class") && !heals(&format!("{} {}", a.name, a.desc).to_lowercase());
        let buffs: Vec<(i64, String)> = self
            .on
            .iter()
            .filter_map(|(id, &k)| abilities.get(id).map(|a| (a, k)))
            .filter(|&(a, k)| (k == Kind::Pet && a.scope != 3 && !summons_pet(a) && names_a_change(a) || k == Kind::Heal && raised(a)) && guess(a) == Some(Kind::Buff))
            .map(|(a, _)| (a.id, a.name.clone()))
            .collect();
        for (id, name) in buffs {
            self.on.insert(id, Kind::Buff);
            self.tries.remove(&id);
            self.keep();
            self.said.push(format!("Auto-cast: {name} is a buff, so it is cast {}.", Kind::Buff.when()));
        }
        // a pact kept as a heal, a covenant as an attack
        let paid: Vec<(i64, String)> = self.on.keys().filter_map(|id| abilities.get(id)).filter(|a| pays_own_health(a)).map(|a| (a.id, a.name.clone())).collect();
        for (id, name) in paid {
            self.set(id, None);
            self.said.push(format!("Auto-cast off: {name} (you pay for it with your own health, and it could kill you)."));
        }
        if now.pet != self.pet {
            self.pet = now.pet;
            for (id, t) in self.tries.iter_mut() {
                if abilities.get(id).is_some_and(|a| a.scope == 3) {
                    t.held = None;
                }
            }
        }
        let mut off = Vec::new();
        let mut holds = Vec::new();
        for (id, t) in self.tries.iter_mut() {
            let Some(by) = t.watch else { continue };
            let (Some(kind), Some(a)) = (self.on.get(id), abilities.get(id)) else { continue };
            let seen = match kind {
                Kind::Buff => Self::shows(a, now),
                Kind::Pet => now.has_pet,
                // A recipe has no lasting effect. Its ordinary lockout is
                // the acknowledgement, and the pack decides the next cast.
                Kind::Potion => a.lockout > 0,
                _ => true,
            };
            if seen {
                t.watch = None;
                t.misses = 0;
                t.held = None;
                continue;
            }
            if !t.began && a.lockout > 0 {
                t.began = true;
                t.misses = 0;
                if *kind == Kind::Buff {
                    holds.push((*id, a.clone()));
                }
            }
            if now.ms >= by {
                t.watch = None;
                if !t.began {
                    t.misses += 1;
                    t.next = now.ms + MISS_WAIT_MS * t.misses as i64;
                    if t.misses >= MISSES_OFF {
                        off.push((*id, a.name.clone(), *kind));
                    }
                }
            }
        }
        for (id, a) in holds {
            let until = now.ms + (a.cast_time.clamp(0, 30) * 1000).max(0) + self.length_of(&a);
            if let Some(t) = self.tries.get_mut(&id) {
                t.held = Some(until);
            }
        }
        for (id, name, kind) in off {
            self.set(id, None);
            let what = if kind == Kind::Pet { "no pet came of it" } else { "the server never began it" };
            self.said.push(format!("Auto-cast off: {name} ({what} {MISSES_OFF} times)."));
        }
    }

    /// The auto cast to send now, if any (and it is noted as sent).
    pub fn choose(&mut self, abilities: &BTreeMap<i64, Ability>, now: &Now) -> Option<Cast> {
        self.watch(abilities, now);
        // no hit points, alive: the stat channel not yet told of a respawn (a
        // heal went at a full player on the rig, 2026-11-11)
        let stale = now.hp_max > 0 && now.hp <= 0;
        if now.dead || stale || now.casting || now.window || now.invisible || self.on.is_empty() {
            return None;
        }
        if now.pressed.is_none() && self.last.is_some_and(|t| now.ms - t < GAP_MS) {
            return None;
        }
        let fighting = now.attacking || now.foe.is_some() && self.fights.values().any(|f| [f.on_me, f.on_friend, f.by_us].into_iter().flatten().any(|t| now.ms - t < FIGHT_MS));
        let shown = |slot: i64| (0..5 * now.bars.max(1) as i64).contains(&slot) || (252..256).contains(&slot);
        let mut ready: Vec<(&Ability, Kind)> = self
            .on
            .iter()
            .filter_map(|(id, &k)| Some((abilities.get(id)?, self.kind_here(*id, k)?)))
            .filter(|(a, _)| Some(a.id) != now.carried && a.valid != 0 && shown(a.slot) && a.lockout <= 0 && (a.power_cost <= 0 || now.power >= a.power_cost as i32))
            .filter(|(a, _)| self.tries.get(&a.id).is_none_or(|t| now.ms >= t.next && t.watch.is_none()))
            .collect();
        // the bars' order: the first bar's slots, then the rest
        ready.sort_by_key(|(a, _)| a.slot);
        let heal_at = |a: &Ability| Self::heal_at(a, now);
        let wanted = |a: &Ability, k: Kind| match k {
            Kind::Heal => heal_at(a).is_some(),
            Kind::Pet => !now.has_pet,
            Kind::Buff => {
                let t = self.tries.get(&a.id);
                // a buff on the pet only with a pet out; up, or held for its
                // length (begun, not seen), or just sent and not yet landed:
                // not again
                !(a.scope == 3 && !now.has_pet)
                    && !self.buff_up(a, now)
                    && !t.and_then(|t| t.held).is_some_and(|h| now.ms < h)
                    && !t.is_some_and(|t| now.ms - t.sent < (a.cast_time.clamp(0, 30) * 1000).max(0) + SEE_MS)
            }
            Kind::Attack => fighting && now.foe.is_some_and(|f| a.range <= 0.0 || f.distance <= a.range + f.reach),
            Kind::Potion => now.alchemist_pack.is_some_and(|pack| can_brew(a, pack)),
        };
        let order: &[Kind] = if fighting { &[Kind::Heal, Kind::Pet, Kind::Attack, Kind::Buff, Kind::Potion] } else { &[Kind::Heal, Kind::Pet, Kind::Buff, Kind::Attack, Kind::Potion] };
        // with Auto-Cast Take Turns, attacks take turns: of those ready, the
        // one sent longest ago (never sent first), then the bars' order. By
        // the bars' order alone, the first slots, back off their timers by
        // the time their turn came round, keep a later one from ever firing
        // (Heirloom petition 4909: a paladin's Taunt, Provoke, Bait and
        // Incite, 1.5 s apart on slots 10-13, never let Goad on 14 go); some
        // want just that, a later slot only when the first are on their
        // timers (petition 4910), so it is an option, off by default
        let sent = |a: &Ability| self.tries.get(&a.id).map_or(i64::MIN, |t| t.sent);
        let pick = |k: Kind| {
            let mut of_kind = ready.iter().filter(|(a, kk)| *kk == k && wanted(a, k));
            if k == Kind::Attack && now.take_turns { of_kind.min_by_key(|(a, _)| (sent(a), a.slot)).copied() } else { of_kind.next().copied() }
        };
        let (a, kind) = order.iter().find_map(|&k| pick(k))?;
        let cast_ms = (a.cast_time.clamp(0, 30) * 1000).max(0);
        let watch = matches!(kind, Kind::Buff | Kind::Pet | Kind::Potion).then_some(now.ms + cast_ms + SEE_MS);
        let misses = self.tries.get(&a.id).map_or(0, |t| t.misses);
        self.tries.insert(a.id, Try { next: now.ms + if now.pressed.is_some() { cast_ms + PRESS_RETRY_MS } else { RETRY_MS }, watch, misses, sent: now.ms, pet: now.pet, ..Default::default() });
        // a buff cast again before its end begins again
        if kind == Kind::Buff
            && let Some(e) = now.effects.iter().find(|e| effect_is(e, &a.name))
        {
            self.since.insert(e.clone(), Some(now.ms + cast_ms));
        }
        self.last = Some(now.ms);
        let at = if kind == Kind::Heal { heal_at(a).flatten() } else { None };
        Some(Cast { id: a.id, kind, at_self: kind != Kind::Attack && at.is_none(), at })
    }

    /// Whether heal `a` is wanted now, and at whom: `Some(None)` at the
    /// player, `Some(Some(id))` at a friend (Group Heals: of the player and
    /// its side below `HEAL_PCT`, in range and without the heal's effect, the
    /// lowest, the player first in a tie), `None` not at all. A heal on the
    /// caster alone (scope 0) is the player's; a group heal (scope 2) is cast
    /// at the player when any of them is low.
    fn heal_at(a: &Ability, now: &Now) -> Option<Option<u32>> {
        let pct = now.pressed.unwrap_or(HEAL_PCT);
        let me_low = now.hp_max > 0 && now.hp * 100 < pct * now.hp_max && !now.effects.iter().any(|e| effect_is(e, &a.name));
        if !now.group_heals || a.scope == 0 {
            return me_low.then_some(None);
        }
        // the server's reach at a friend: the range, no allowance (`Foe`)
        let reach = |m: &Mate| a.range <= 0.0 || m.distance <= a.range;
        let low = now.mates.iter().filter(|m| mate_low(m.hp, pct) && reach(m) && !m.effects.iter().any(|e| effect_is(e, &a.name)));
        if a.scope == 2 {
            return (me_low || low.count() > 0).then_some(None);
        }
        // shares of 255 * hp_max, to compare the player's with the others'
        let mine = me_low.then(|| i64::from(now.hp) * 255);
        let theirs = low.min_by_key(|m| m.hp).map(|m| (m.id, i64::from(m.hp) * i64::from(now.hp_max.max(1))));
        match (mine, theirs) {
            (Some(me), Some((id, them))) => Some(if them < me { Some(id) } else { None }),
            (Some(_), None) => Some(None),
            (None, Some((id, _))) => Some(Some(id)),
            (None, None) => None,
        }
    }

    /// Auto targeting: the creature to target now, if any: with `target`
    /// none or dead, of the creatures `seen` that hit the player lately, the
    /// nearest, else the nearest fighting its pet or group.
    pub fn pick_target(&mut self, ms: i64, target_gone: bool, seen: &[Seen]) -> Option<u32> {
        if !target_gone || self.targeted.is_some_and(|t| ms - t < TARGET_GAP_MS) {
            return None;
        }
        let recent = |t: Option<i64>| t.is_some_and(|t| ms - t < FIGHT_MS);
        let near = |pick: &dyn Fn(&Seen) -> bool| {
            seen.iter()
                .filter(|s| s.npc && s.alive && pick(s))
                .min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal))
                .map(|s| s.id)
        };
        let id = near(&|s| self.fights.get(&s.id).is_some_and(|f| recent(f.on_me)))
            .or_else(|| near(&|s| s.targeting_friend || self.fights.get(&s.id).is_some_and(|f| recent(f.on_friend))))?;
        self.targeted = Some(ms);
        Some(id)
    }

    /// Auto Target Swap (petition 3921): the creature to take now in place of
    /// a friendly target, if any: of the creatures `seen` that hit the player
    /// itself lately, the nearest living one (a hit on the pet or the group
    /// alone leaves the friend targeted); one a `TARGET_GAP_MS` at most, as
    /// `pick_target`.
    pub fn swap_target(&mut self, ms: i64, seen: &[Seen]) -> Option<u32> {
        if self.targeted.is_some_and(|t| ms - t < TARGET_GAP_MS) {
            return None;
        }
        let id = seen
            .iter()
            .filter(|s| s.npc && s.alive && self.fights.get(&s.id).is_some_and(|f| f.on_me.is_some_and(|t| ms - t < FIGHT_MS)))
            .min_by(|a, b| a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal))?
            .id;
        self.targeted = Some(ms);
        Some(id)
    }

    /// ○ or E pressed (`down`) on the HUD's selection, ability `id` (none:
    /// not an ability), or let go.
    pub fn hold(&mut self, id: Option<i64>, down: bool, ms: i64) {
        self.hold = match (down, id) {
            (true, Some(id)) => Some((id, ms, false)),
            _ => None,
        };
    }

    /// The hold a second on: its ability, once.
    pub fn held_long(&mut self, ms: i64) -> Option<i64> {
        let (id, since, done) = self.hold.as_mut()?;
        if *done || ms - *since < HOLD_MS {
            return None;
        }
        *done = true;
        Some(*id)
    }
}

/// ○ or E held this long on a slot turns its auto.
pub const HOLD_MS: i64 = 1000;

/// A character's line in the file: `<server id>:<name>` then `<id>=<kind>`
/// for each auto slot, tab-separated.
fn kept_of(text: &str, server_id: i64, name: &str) -> BTreeMap<i64, Kind> {
    let me = format!("{server_id}:{name}");
    let mut out = BTreeMap::new();
    for line in text.lines() {
        let mut parts = line.split('\t');
        if parts.next() != Some(me.as_str()) {
            continue;
        }
        for p in parts {
            if let Some((id, k)) = p.split_once('=')
                && let (Ok(id), Some(k)) = (id.parse::<i64>(), Kind::parse(k))
            {
                out.insert(id, k);
            }
        }
    }
    out
}

/// The file with this character's line made `on` (dropped when empty),
/// the others' as they are.
fn with_kept(text: &str, server_id: i64, name: &str, on: &BTreeMap<i64, Kind>) -> String {
    let me = format!("{server_id}:{name}");
    let mut out: String = text.lines().filter(|l| l.split('\t').next() != Some(me.as_str()) && !l.trim().is_empty()).map(|l| format!("{l}\n")).collect();
    if !on.is_empty() {
        out.push_str(&me);
        for (id, k) in on {
            out.push_str(&format!("\t{id}={}", k.word()));
        }
        out.push('\n');
    }
    out
}

/// `/autocast`'s words.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// no word: the list
    List,
    /// `on`, `off`: the whole system (the Extended row)
    System(bool),
    /// `clear`: every slot off
    Clear,
    /// a slot by its number on the bars or an ability by name, and a
    /// kind (none: turned as a right click turns it; `off`: off)
    Slot { which: String, kind: Option<Option<Kind>> },
    Help,
}

pub const HELP: &str = "/autocast: your auto slots; /autocast <slot number or spell name> [attack|buff|pet|heal|off]; /autocast on|off|clear. Right-click a quick-bar slot (long-press on touch, hold ○ or E a second) to turn it.";

pub fn command(arg: &str) -> Command {
    let arg = arg.trim();
    match arg.to_ascii_lowercase().as_str() {
        "" | "list" => return Command::List,
        "on" => return Command::System(true),
        "off" => return Command::System(false),
        "clear" => return Command::Clear,
        "help" | "?" => return Command::Help,
        _ => {}
    }
    let (which, last) = match arg.rsplit_once(' ') {
        Some((w, l)) => (w.trim(), Some(l)),
        None => (arg, None),
    };
    // Potion is saved like any kind but only inferred from a recipe. Keep
    // "Potion" at the end of a spell name part of the name.
    let kind = last.and_then(|l| if l.eq_ignore_ascii_case("off") { Some(None) } else { Kind::parse(l).filter(|&k| k != Kind::Potion).map(Some) });
    match kind {
        Some(k) => Command::Slot { which: which.to_string(), kind: Some(k) },
        None => Command::Slot { which: arg.to_string(), kind: None },
    }
}

/// The ability `which` names: a number is a bar slot (the first bar's
/// first slot 1), else a name, whole, then its start (case aside).
pub fn find<'a>(abilities: &'a BTreeMap<i64, Ability>, which: &str) -> Option<&'a Ability> {
    let on_bar = || abilities.values().filter(|a| a.valid != 0);
    if let Ok(n) = which.parse::<i64>() {
        return on_bar().find(|a| a.slot == n - 1);
    }
    let w = which.to_lowercase();
    on_bar().find(|a| a.name.to_lowercase() == w).or_else(|| on_bar().find(|a| a.name.to_lowercase().starts_with(&w))).or_else(|| abilities.values().find(|a| a.name.to_lowercase() == w))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ab(id: i64, slot: i64, name: &str, desc: &str, scope: i64) -> Ability {
        Ability { id, slot, valid: 1, name: name.into(), desc: desc.into(), scope, power_cost: 10, cast_time: 2, range: 30.0, ..Default::default() }
    }

    fn book(list: &[Ability]) -> BTreeMap<i64, Ability> {
        list.iter().map(|a| (a.id, a.clone())).collect()
    }

    /// A player alive, in the world, full health, 100 power, out of a fight.
    fn calm(ms: i64) -> Now<'static> {
        Now { ms, hp: 100, hp_max: 100, power: 100, has_pet: true, bars: 2, ..Default::default() }
    }

    fn auto(on: &[(i64, Kind)]) -> AutoCast {
        AutoCast { on: on.iter().copied().collect(), ..Default::default() }
    }

    #[test]
    fn a_recipe_toggles_and_repeats_on_its_timer_without_a_buff() {
        let a = ab(4, 0, "Unstable Mixture", "Creates 3 unstable potions, which can be thrown at enemies.", 0);
        let mut list = book(std::slice::from_ref(&a));
        let mut c = AutoCast::default();
        assert!(c.toggle(&a).starts_with("Auto-cast on"));
        assert_eq!(c.on[&4], Kind::Potion);
        assert_eq!(kept_of(&with_kept("", 1, "Alc", &c.on), 1, "Alc"), c.on);
        let mut now = Now { alchemist_pack: Some(&[]), ..calm(10_000) };
        let cast = Some(Cast { id: 4, kind: Kind::Potion, at_self: true, at: None });
        assert_eq!(c.choose(&list, &now), cast);
        now.ms += RETRY_MS;
        assert_eq!(c.choose(&list, &now), None, "waiting for the server");
        list.get_mut(&4).unwrap().lockout = 1000;
        assert_eq!(c.choose(&list, &now), None);
        now.ms += 1000;
        list.get_mut(&4).unwrap().lockout = 0;
        now.power = 0;
        assert_eq!(c.choose(&list, &now), None);
        now.power = 100;
        assert_eq!(c.choose(&list, &now), cast, "no five-minute buff hold");
        c.toggle(&a);
        assert!(!c.on.contains_key(&4));
    }

    #[test]
    fn a_recipe_waits_for_room_in_its_own_stack() {
        let a = ab(7, 1, "Acidic Mixtures", "Summons Acidic Potion X3", 0);
        let mut it = net::dump::NetItem::default();
        it.item.name = "Acidic Potion".into();
        it.item.max_stack = 50;
        it.quantity = 50;
        assert!(!can_brew(&a, std::slice::from_ref(&it)), "full stack, pack has space");
        let mut pack = vec![net::dump::NetItem::default(); crate::inventory::pack_cap()];
        pack[0] = it;
        pack[0].quantity = 49;
        assert!(can_brew(&a, &pack), "stack has room in a full pack");
        pack[0].item.name = "Icy Potion".into();
        assert!(!can_brew(&a, &pack), "no slot for the new stack");
    }

    #[test]
    fn brewing_yields_to_combat_and_backs_off_on_refusals() {
        let list = book(&[ab(4, 0, "Acidic Mixture", "SELF Summons Acidic Potion", 0), ab(8, 1, "Fire Bolt", "Target, Decrease Hitpoints by 40", 1)]);
        let mut c = auto(&[(4, Kind::Potion), (8, Kind::Attack)]);
        let mut now = calm(1000);
        assert_eq!(c.choose(&list, &now), None, "not an Alchemist");
        now.alchemist_pack = Some(&[]);
        now.attacking = true;
        now.foe = Some(Foe { distance: 2.0, reach: 0.0 });
        assert_eq!(c.choose(&list, &now).unwrap().id, 8);
        now.attacking = false;
        now.foe = None;
        now.ms += GAP_MS;
        for miss in 1..=MISSES_OFF {
            assert_eq!(c.choose(&list, &now).unwrap().id, 4);
            now.ms += 2000 + SEE_MS;
            assert_eq!(c.choose(&list, &now), None);
            now.ms += i64::from(miss) * MISS_WAIT_MS;
        }
        assert!(!c.on.contains_key(&4));
        assert!(c.on.contains_key(&8));
    }

    #[test]
    fn potion_making_is_distinct_from_using_a_potion_or_summoning_other_items() {
        for (name, desc, made) in [
            ("Crude Sublimation", "Creates 3 faulty ethereal potions, an invisibility potion.", "faulty ethereal potion"),
            ("Minor Infusion", "SELF Summons Minor Tonic", "minor tonic"),
            ("Neriak Cocktail", "SELF Summon Grobb Cocktail", "grobb cocktail"),
            ("Frosty Mixture", "Makes a Frosty Potion.", "frosty potion"),
            ("Major Distillation", "CM: Creates 1 Major Corrective.", "major corrective"),
            ("Minor Infusion", "Creates 3 Minor Tonics.", "minor tonic"),
            ("Distillation", "Creates 3 Correctives.", "corrective"),
            ("Lesser Purification", "Creates 3 Lesser Restoratives.", "lesser restorative"),
            ("Ascended Freezing Mixture", "Ascended (+10%): SELF Summon Freezing Potion", "ascended freezing potion"),
        ] {
            let a = ab(9, 0, name, desc, 0);
            assert_eq!(potion_product(&a).as_deref(), Some(made));
            assert_eq!(guess(&a), Some(Kind::Potion));
        }
        for (name, desc, scope) in [
            ("Throw Acidic Potion", "Throw a potion that deals damage.", 1),
            ("Drink Potion", "Drink a potion to restore health.", 0),
            ("Alchemic Condensation", "SELF Summon Aqueous Potion (Breath Underwater)", 1),
            ("Bake", "CM: Creates 1 Halfling Pie.", 0),
            ("Brew", "CM: Creates 1 Dwarven Brew.", 0),
            ("Bake", "Creates 3 Halfling Pies.", 0),
            ("Summon: Weak Ale", "Creates drinks that give PoT out of Combat", 0),
            ("Hardening Agent", "Increases the armor class of the caster.", 0),
            ("Clay Golem", "Summons a clay golem to aid you.", 0),
        ] {
            assert_ne!(guess(&ab(9, 0, name, desc, scope)), Some(Kind::Potion), "{name}");
        }
        assert_eq!(command("Summon Returning Potion"), Command::Slot { which: "Summon Returning Potion".into(), kind: None });
    }

    /// Heirloom petition 3824: the kerran's Claw ("rakes its foe with its
    /// claws, the harder as it grows") is an Attack, not a size change; a
    /// Grow or a growth still has no kind.
    /// Heirloom petition 3841: the monk's Form of the Master names only stats
    /// kept up, so it is a Buff; a form that is an illusion still has no kind.
    #[test]
    fn a_form_that_is_only_stats_is_a_buff() {
        let master = "Increase STR/DEX/STA/AGI by 300, Increase AC by 1500, 30min";
        assert_eq!(guess(&ab(1, 0, "Form of the Master", master, 0)), Some(Kind::Buff));
        assert_eq!(guess(&ab(1, 0, "Form of the Wolf", "Illusion: Wolf. Increase run speed", 0)), None);
        assert_eq!(guess(&ab(1, 0, "Form of the Bear", "You take the form of a bear", 0)), None);
        // Live petition 5945: the shaman's Form of the Mauler raises stats with
        // its change of appearance; a change of appearance alone is still none
        let mauler = "Changes your appearance, raising your STR by 95 and maximum HP by 350 for 30 minutes. Heals you 350 HP.";
        assert_eq!(guess(&ab(1, 0, "Form of the Mauler", mauler, 0)), Some(Kind::Buff));
        assert_eq!(guess(&ab(1, 0, "Form of the Fox", "Changes your appearance to a fox for 30 minutes", 0)), None);
    }

    /// Heirloom petition 3930: the cleric's and necromancer's undead nukes
    /// ("Magical energy assaults undead creatures") named no harm, so they had
    /// no kind and never started the auto-attack.
    #[test]
    fn an_undead_nuke_is_an_attack() {
        let d = "Magical energy assaults undead creatures. Modified by WIS.";
        assert_eq!(guess(&ab(1, 0, "Torment Death", d, 1)), Some(Kind::Attack));
        assert_eq!(guess(&ab(1, 0, "Disrupt Death", d, 1)), Some(Kind::Attack));
        assert!(crate::play::starts_attack(&ab(1, 0, "Torment Death", d, 1)));
    }

    /// Heirloom petition 4058: a debuff whose only harm is what it reduces
    /// on the target ("reducing your targets armor class") was a Buff, by
    /// its "surrounds" and "armor". A buff that reduces damage taken stays one.
    #[test]
    fn a_reduction_of_the_target_is_an_attack() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        for (name, verse) in [("Clashing Verses", "clashing"), ("Crashing Verses", "crashing"), ("Jarring Verses", "jarring")] {
            let desc = format!("Surrounds your target with {verse} verses, reducing your targets armor class. Modified by DEX.");
            assert_eq!(g(name, &desc, 1), Some(Kind::Attack), "{name}");
        }
        assert_eq!(g("Heavy Arms", "This spell reduces your targets strength. Modified by CHA.", 1), Some(Kind::Attack));
        assert_eq!(g("Lumbering Arms", "Weighs down the target's arms reducing their strength. Modified by CHA.", 1), Some(Kind::Attack));
        assert_eq!(g("Talimus's Diamond Barrier", "60 epic: 2/3 Damage reduced for 30 seconds. smaller damage cap", 0), Some(Kind::Buff), "the control");
    }

    /// Heirloom petition 4060: Melodic Blades, "striking the target and
    /// disrupting their agility", had no kind ("strike" only as spelled so);
    /// the same sweep of the server's spells found damage named outright behind
    /// a word that names no kind (the rogue's pickpocket strikes, a breath) and
    /// damage over time read as a buff's "over time".
    #[test]
    fn a_strike_or_damage_named_outright_is_an_attack() {
        let g = |name: &str, desc: &str| guess(&ab(1, 0, name, desc, 1));
        assert_eq!(g("Melodic Blades", "Your blades move with a deadly melody, striking the target and disrupting their agility. Modified by STR."), Some(Kind::Attack));
        assert_eq!(g("Suffocating Sphere", "Create a sphere of arcane energy around the target dealing damage over time. Modified by CHA."), Some(Kind::Attack));
        assert_eq!(g("Caltrops", "Metal spikes dig into the target's skin causing damage and hindering pursuit."), Some(Kind::Attack));
        assert_eq!(g("Rush", "Target, Pickpocket, Decrease HP via Backstab by 16, +24hate"), Some(Kind::Attack));
        assert_eq!(g("Lava Breath", "Target, Decrease Hitpoints by 2000"), Some(Kind::Attack));
        assert_eq!(g("Bind Wounds", "Target, Increase Hitpoints by 250 ; Increase 25% based on CHA"), Some(Kind::Heal));
        assert_eq!(g("Wild Growth", "Target, Increase Hitpoints by 650, HP per tic by 325 ; Increase 25% based on CHA, 24sec"), Some(Kind::Heal));
        assert_eq!(g("Pickpocket", "Steal from the target."), None, "the control");
        assert_eq!(g("Brambleshield", "Target, Damageshield, 8.3min"), Some(Kind::Buff), "the control");
    }

    /// Heirloom petition 3991: the shadow knight's curses and taps ("This
    /// curse can cause your enemy great pain", "syphons your enemy's hit
    /// points", "A dark curse that diminishes your enemy's spirit") named no
    /// harm the guess knew ("siphon" only as spelled so), so Pain Touch had no
    /// kind while its CM, Pain Touch + ("An arcane strike"), was an Attack. A
    /// cure of a curse stays a cure.
    #[test]
    fn a_curse_or_a_syphon_is_an_attack() {
        let g = |name: &str, desc: &str| guess(&ab(1, 0, name, desc, 1));
        assert_eq!(g("Pain Touch", "This curse can cause your enemy great pain. Modified by STR."), Some(Kind::Attack));
        assert_eq!(g("Death's Embrace", "This curse can cause your enemy great pain."), Some(Kind::Attack));
        assert_eq!(g("Tap Strength", "This syphons your enemy's strength. Modified by STR."), Some(Kind::Attack));
        assert_eq!(g("Bloodleech", "Allows you to syphon your enemy's hit points."), Some(Kind::Attack));
        assert_eq!(g("Harm Touch", "A dark curse that diminishes your enemy's spirit. Modified by INT."), Some(Kind::Attack));
        assert_eq!(g("Pain Touch +", "CM: An arcane strike at the target. Modified by STR. Resisted by AR."), Some(Kind::Attack));
        assert_eq!(g("Remove Curse", "Removes a curse from the target."), None);
    }

    /// Heirloom petition 4002: Malice ("A debuff that lowers your enemy's
    /// strength, agility, stamina, and armor class") read as a buff: "armor"
    /// is a lasting word, and nothing in its harm held against it. A debuff,
    /// or a change to "your enemy", is an Attack.
    #[test]
    fn a_debuff_of_the_enemy_is_an_attack() {
        let g = |name: &str, desc: &str| guess(&ab(1, 0, name, desc, 1));
        assert_eq!(g("Malice", "A debuff that lowers your enemy's strength, agility, stamina, and armor class."), Some(Kind::Attack));
        assert_eq!(g("Scream of Pain", "Allows you to siphon your enemy's armor. Modified by INT."), Some(Kind::Attack));
        assert_eq!(g("Alesthenies' Mercy", "CM: A buff that increases the target's armor."), Some(Kind::Buff));
    }

    /// Attacks whose words name no harm, or a buff's or a heal's beside it
    /// (Heirloom petition 4432: the warrior's Boot could not be made auto).
    #[test]
    fn a_kick_a_flurry_and_a_tanks_strike_are_attacks() {
        for (name, desc) in [
            ("Boot", "A swift kick to a tender area is often all you need."),
            ("Punt", "Level 60 Epic third spell option. Power cost: 425, Cast: 1, Recast: 6. Boot upgrade. 940 dam w/ 600 str"),
            ("Pulsing Flurry", "Level 60 Epic Combat path. Power cost: 0, Cast: 0, Recast: 0."),
            ("Pandemonium", "Level 60 Epic third spell option. Power cost: 0, Cast: 0, Recast: 0. upgraded DoT"),
            ("Rend", "A slashing attack rends your enemies armor, making it susceptible to attack."),
            ("Glorious Taunt", "Target, Increase Hate by 100 ; Increase 10% based on STR, Increase HP by 4 to self ; Increase 5% based on CHA"),
        ] {
            assert_eq!(guess(&ab(1, 0, name, desc, 1)), Some(Kind::Attack), "{name}");
        }
        // the control: a proc that adds hate is still no attack
        assert_ne!(guess(&ab(1, 0, "Ward", "Target, Add Defensive Proc, Increase Hate by 100, 5min", 1)), Some(Kind::Attack));
    }

    #[test]
    fn a_claw_that_grows_is_an_attack() {
        let claw = "CM: The kerran rakes its foe with its claws, the harder as it grows and the quicker its hands. Modified by DEX.";
        assert_eq!(guess(&ab(1, 0, "Claw", claw, 1)), Some(Kind::Attack));
        assert_eq!(guess(&ab(1, 0, "Grow", "Increases the target's size", 1)), None);
        assert_eq!(guess(&ab(1, 0, "Shaman's Growth", "Makes the target larger", 1)), None);
        // Live petition 8049: a buff "growing with your level" changes no size
        for (name, desc, scope) in [
            ("Divine Wisdom", "Raises your WIS, growing with your level to +30 at level 60. Lasts 30 min.", 0),
            ("Minor Blessing", "Raises your CHA, growing with your level to +30 at level 60. Lasts 30 min.", 0),
            ("Shadow Tunic", "Raises your AC and maximum HP by 15 each, growing with your level to 75 at level 60. Lasts 5 min.", 0),
            ("Endure Fire", "Raises the target's fire resistance by 25, growing with your level to 40 at level 60, plus 5% of your AGI. Lasts 30 min.", 1),
            ("Growl of Battle", "Your steady growl can be heard over the sounds of battle encouraging your companions to fight with more fervor.", 2),
        ] {
            assert_eq!(guess(&ab(1, 0, name, desc, scope)), Some(Kind::Buff), "{name}");
        }
        assert_eq!(guess(&ab(1, 0, "Giant's Blood", "Sends the target growing to twice its size", 1)), None);
    }

    #[test]
    fn the_guess_reads_the_scope_and_the_words() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        assert_eq!(g("Fiery Burst", "Target, Decrease Hitpoints by 84", 1), Some(Kind::Attack));
        assert_eq!(g("Whirling Blades +", "CM: Lowers the target's armor. A slashing strike at the target. Modified by STR. Resisted by SLASH.", 1), Some(Kind::Attack));
        assert_eq!(g("Life Tap", "Drains the target's life force, dealing damage and restoring health to the caster.", 1), Some(Kind::Attack));
        assert_eq!(g("Group Focus", "Group Buff DEX and WIS by 15, 30min", 2), Some(Kind::Buff));
        assert_eq!(g("Deft Hands", "Self, Increase DEX by 1, 30min", 0), Some(Kind::Buff));
        assert_eq!(g("Shroud of Hate", "Defensive Proc", 0), Some(Kind::Buff));
        assert_eq!(g("Alesthenies' Mercy", "CM: A buff that increases the target's armor.", 1), Some(Kind::Buff));
        assert_eq!(g("Healing", "Heals the target. Modified by CHA.", 1), Some(Kind::Heal));
        assert_eq!(g("Mend", "Heal some of your wounds. Modified by WIS.", 0), Some(Kind::Heal));
        // a heal set off by a hit on its wearer is a buff (petition 5183)
        assert_eq!(g("Fervor", "A damage shield that heals you over time when you are hit. Modified by CHA and level.", 0), Some(Kind::Buff));
        // a proc cast on a friend's attacks is a buff, never an attack (Live 5954)
        assert_eq!(g("Chaotic Flux", "Imbues your attacks with chaotic arcane energy, giving them a chance to deal additional arcane damage.", 1), Some(Kind::Buff));
        assert_eq!(g("Fire Elementaling", "MAG Pet Summon - Fire Elemental to fight by your side.", 0), Some(Kind::Pet));
        assert_eq!(g("Decaying Flesh", "Summons a zombie to aid you.", 0), Some(Kind::Pet));
        assert_eq!(g("Primal Spirit", "Summons Pet", 0), Some(Kind::Pet));
        // go-eqoa-server's imported spells with no description: the name's words
        assert_eq!(g("Spirit Blast", "", 1), Some(Kind::Attack));
        assert_eq!(g("Shock of Spirits", "", 1), Some(Kind::Attack));
        assert_eq!(g("Group Deftness", "", 2), Some(Kind::Buff));
        assert_eq!(g("Dirge of Succor", "Group, Increase AGI by 50 and Increase AC by 250, 2min", 2), Some(Kind::Buff), "Live 6314: succor in a buff's name");
        assert_eq!(g("Succor", "Group, Evacuate to a safe point", 2), None, "the evacuation stays no kind");
        assert_eq!(g("Tracker's Instinct", "Target, Increase DEX by 25, 5min", 0), Some(Kind::Buff), "Live 8188: track in a buff's name");
        assert_eq!(g("Tracker's Wisdom", "Target, Increase DEX by 25, 30min", 1), Some(Kind::Buff));
        assert_eq!(g("Track", "Lets you track your prey.", 0), None, "a tracking stays no kind");
        assert_eq!(g("Deftness", "", 1), None, "a target's spell of no telling words: the player says");
        assert_eq!(g("Clay Golem", "Tank: Summons a clay golem that taunts enemies and restores its own health during battle.", 0), Some(Kind::Pet));
        // never guessed: travel, forms, invisibility, an item, a pet's own
        // Heirloom petition 5103: named for a breath, a buff or a harm by its words
        assert_eq!(g("Night Breath +", "CM: Gives your attacks a chance to deal additional damage, and raises INT by 60.", 0), Some(Kind::Buff));
        assert_eq!(g("Enshrouding Breath", "Self, Add Offensive Proc: Decrease Hitpoints by 77 ; Increase 30% based on DEX when it hits, 3min", 0), Some(Kind::Buff));
        assert_eq!(g("Frost Breath", "Self, aoe Decrease Hitpoints by 357, Radius 80", 1), Some(Kind::Attack));
        assert_eq!(g("Stolen Breath", "Steals the target's power. Resisted by ARCANE.", 1), Some(Kind::Attack));
        assert_eq!(g("Ballad of Breath", "Group, Underwater breath, 60sec", 2), None, "breathing underwater stays no kind");
        assert_eq!(g("Hold Breath 1", "CM: Lets you breathe underwater.", 0), None);
        assert_eq!(g("Teledic's Chilling Breath", "Level 60 Epic Stone path. Power cost: 601, Cast: 0, Recast: 1. Conjure's a stone that holds charges of Diamond shards. Lore, 4 charges", 0), None, "a stone made");
        assert_eq!(g("Gate", "Self, Gate to bind point", 0), None);
        assert_eq!(g("Lionesswere", "Assume the form of the lionesswere.", 0), None);
        assert_eq!(g("Fiery Pebble", "Summons an Item, 3 charges", 0), None);
        assert_eq!(g("Ghostly Death", "Pet, Invis, 10min", 3), None);
        assert_eq!(g("Impart", "Pet Heal", 3), None);
        // an aura on the weapon is a buff, not a pet
        assert_eq!(g("Chilling Aura", "Summons an aura that surrounds your weapon, inflicting unholy damage.", 0), Some(Kind::Buff));
        // Heirloom petition 3619 (Colosselle): Provoke's words name no harm ("gain the attention of your enemy"), a
        // stance is a buff kept up (Fortitude, a 10 minute self buff), and "stance" no longer matches "resistance"
        // (Elemental Resistance was taken for a stance and given no kind)
        assert_eq!(g("Provoke", "Allows you to gain the attention of your enemy. Modified by STR.", 1), Some(Kind::Attack));
        assert_eq!(g("Fortitude", "A defensive stance that increases your stamina.", 0), Some(Kind::Buff));
        assert_eq!(g("Elemental Resistance", "Self, Increase LR/FR/CR/AR by 10, Increase 10% based on WIS, 5min", 0), Some(Kind::Buff));
        // the vampires' Feed bites its target for a Unit of Blood (petition 3178)
        assert_eq!(g("Feed", "Primary method for gaining Units of Blood, which is used to power all Vampire abilities.", 1), Some(Kind::Attack));
    }

    /// Live petition 5745 (Warsloth): the warrior's shouts add hate ("Target, Increase Hate by 100 ; Increase 10%
    /// based on STR, AOE"), which read as a lasting increase: guessed buffs, cast at the warrior, switched off. They
    /// are attacks; the control: a buff that names hate as its gain's cause stays a buff, and a hate cut is no buff.
    #[test]
    fn a_shouts_hate_is_an_attack() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        assert_eq!(g("Taunting Shout", "Target, Increase Hate by 100 ; Increase 10% based on STR, AOE", 1), Some(Kind::Attack));
        assert_eq!(g("Provoking Shout", "Increase Hate by 450 ; Increase 10% based on STR, AOE", 1), Some(Kind::Attack));
        assert_eq!(g("Baiting Shout", "Target, Increase Hate by 560 ; Increase 10% based, AOE", 1), Some(Kind::Attack));
        assert_eq!(g("Goading Shout", "Target, Increase Hate by 900 ; Increase 10% based on STR, AOE", 1), Some(Kind::Attack));
        assert_eq!(g("Rampage", "Target, Decrease HP by 1100 ; Increase 20% based on STR, Increase Hate by 5", 1), Some(Kind::Attack));
        assert_eq!(g("Deft Hands", "Self, Increase DEX by 1, 30min", 0), Some(Kind::Buff), "the control");
    }

    /// Petition 2664: a harm whose words read as a buff's ("debuff", a damage
    /// modifier "Increase 30% based on DEX", "mind") was guessed a buff, cast
    /// at its caster, refused, and switched off after three misses. The
    /// control: buffs and heals with the same modifier stay as they were.
    #[test]
    fn a_harms_modifier_or_debuff_is_no_buff() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        assert_eq!(g("Lightning Blast", "Target, ecrease Hitpoints by 708 ; Increase 30% based on DEX", 1), Some(Kind::Attack));
        assert_eq!(g("Supernova", "Target Debuff Hp by 2736 ; Increase 30% based on DEX", 1), Some(Kind::Attack));
        assert_eq!(g("Dissipate", "Target, Debuff Hp by 32 Modified 15% based on DEX", 1), Some(Kind::Attack));
        assert_eq!(g("Lightning Storm", "Target Debuff Hp by 690, aoe 390, Mod 15% based on DEX", 1), Some(Kind::Attack));
        assert_eq!(g("Rhythmic Blades", "Debuff AGI", 1), Some(Kind::Attack));
        assert_eq!(g("Sanity Warp", "Warps the target's mind with a surge of arcane energy, dealing arcane damage. Modified by DEX.", 1), Some(Kind::Attack));
        // controls: a buff or a heal with the same modifier
        assert_eq!(g("Endure Ailment", "Target, Increase PR/DR by 15 ; Increase 15% based on WIS, 30min", 1), Some(Kind::Buff));
        assert_eq!(g("Hymn of Vigor", "Group, Increase HP per tic by 6 ; Increase 43% based on CHA, 2min", 2), Some(Kind::Buff));
        assert_eq!(g("Field Dress", "Target, Increase Hitpoints by 125 ; Increase 25% based on CHA", 1), Some(Kind::Heal));
        assert_eq!(g("Lightning Ward", "Target, buff DR, PR, FR, CR, LR by 100, 30min", 1), Some(Kind::Buff));
        assert_eq!(g("Mark of Woe", "Target, Add Offensive Proc, Damage Target when they hit , 42sec", 1), Some(Kind::Buff));
        // Heirloom petition 4349: a proc worn on the player's own hits is a buff, not an attack
        assert_eq!(g("Corrupt", "Takes a zombie's form; your strikes drain the enemy's health and power to you. Modified by INT. 5min", 1), Some(Kind::Buff));
        // Heirloom petition 4485: a damage shield cast at a target is a buff, not an attack
        assert_eq!(g("Bladecoat +", "CM: A buff that increases your armor. Damages those who strike you.", 1), Some(Kind::Buff));
        // Live petition 6142: and one worn by the friend it is cast at
        for (name, desc) in [("Chilly Aura", "Damages those who strike the target."), ("Frigid Aura", "CM: Damages those who strike the target."), ("Thistlecoat +", "CM: A buff that increases the target's armor. Damages those who strike the target.")] {
            assert_eq!(g(name, desc, 1), Some(Kind::Buff), "{name}");
            assert!(!crate::play::starts_attack(&ab(7, 0, name, desc, 1)), "{name}");
        }
        // a strike at the target itself is still an attack
        assert_eq!(g("Frost Strike", "Strikes the target for cold damage.", 1), Some(Kind::Attack));
        // and the Attack it now is fires at the target in a fight
        let list = book(&[ab(7, 0, "Lightning Blast", "Target, ecrease Hitpoints by 708 ; Increase 30% based on DEX", 1)]);
        let mut c = auto(&[(7, guess(&list[&7]).unwrap())]);
        let mut now = calm(10_000);
        now.attacking = true;
        now.foe = Some(Foe { distance: 10.0, reach: 0.0 });
        assert_eq!(c.choose(&list, &now).map(|c| (c.id, c.at_self)), Some((7, false)));
    }

    /// The owner, 2026-11-27: a cure's words name what it removes (poison,
    /// disease), which read as a harm, so a right click made an Antidote an
    /// Attack slot fired at the foe (and casting it at a friend started the
    /// auto-attack). The records as eqoaclassic has them: every cure is no
    /// kind now; the controls, every harm that names a poison or a disease,
    /// stay Attacks, and a cure that also makes a lasting change stays a buff.
    #[test]
    fn a_cure_is_no_attack_and_a_poison_or_disease_harm_still_is() {
        let list = [
            ("Minor Antidote", "This spell will remove Minor Poison from the target.", 1),
            ("Lesser Antidote", "This spell will remove Lesser Poison from the target.", 1),
            ("Minor Curative", "This spell will remove Minor Infection from the target.", 1),
            ("Antidote", "Target, Removes Poison", 1),
            ("Greater Antidote", "Target, removes Greater Poison", 1),
            ("Major Antidote", "Target, remove Major Poison", 1),
            ("Vital Antidote", "Target, removes poison", 1),
            ("Curative", "Target, Removes Infection", 1),
            ("Vital Curative", "Target, removes Infection", 1),
            ("Cure Mystical Plague", "Removes harmful effects from the target.", 1),
            ("Envaric Salve", "Removes harmful effects from the target.", 1),
            ("Minor Purity +", "CM: Removes harmful effects from the target.", 1),
            ("Purity", "Removes poison and disease", 0),
            ("Lesser Purity", "Self, Cures Posions", 0),
            ("Major Purity", "Self, Removes poison and disease", 0),
            ("Restorative", "Removes up to three harmful effects from you, the first you came by first.", 0),
            ("Purifying Winds of Nife", "Removes diseases from you and those near you.", 0),
            ("Revert Lich", "Self, Removes Lich form", 0),
        ];
        for (name, desc, scope) in list {
            let a = ab(1, 0, name, desc, scope);
            assert!(cures(&a), "{name}: a cure");
            assert_eq!(guess(&a), None, "{name}: no kind for auto-cast");
            assert!(!crate::play::starts_attack(&a), "{name}: starts no auto-attack");
            let mut c = AutoCast::default();
            assert!(c.toggle(&a).starts_with("Auto-cast can't tell"), "{name}: a right click makes no slot");
            assert!(c.on.is_empty());
        }
        // a cure at a friend stays Mouseover Casting's
        assert!(mouseover(&ab(1, 0, "Antidote", "Target, Removes Poison", 1)));
        // a cure that also makes a lasting change: its change
        assert_eq!(guess(&ab(1, 0, "Spirit of the Wolf", "Increases the target's movement speed. Removes harmful effects from the target.", 1)), Some(Kind::Buff));
        let harms = [
            ("Disease Cloud", "A cloud of infection harms your enemy. Modified by DEX."),
            ("Rabid Infection", "Inflicts a lingering disease upon the target, causing damage over time. Modified by DEX. Resisted by DR"),
            ("Plague", "Target, Decrease HP per tic by 14, 24s"),
            ("Minor Malady", "Lowers the target's STR, AGI and DEX by 10 for 2 minutes. Modified by WIS. Resisted by DR."),
            ("Infectious Spray", "TARGET Debuff HP by 1026 Modified 15% based on DEX"),
            ("Poison Dart", "Target, Decrease Hitpoints by 966"),
            ("Venom Bolt", "Strikes the target with poison for 374 damage, then 93 damage per tick for 24 seconds. Resisted by PR."),
            ("Plague Bite", "CM: A bite that festers. Modified by DEX. Resisted by DISEASE."),
            ("Cleansing Ward", "Target undead, Decrease Hitpoints by 100 ; Increase 6% based on CHA, 7.5min"),
            ("Secure", "Target, Increase AC by 400, Decrease AC to self by 200"),
        ];
        for (name, desc) in harms {
            let a = ab(1, 0, name, desc, 1);
            assert_eq!(guess(&a), Some(Kind::Attack), "{name}: still an Attack");
            assert!(!cures(&a), "{name}: no cure");
        }
        // a harm that says it cannot be cured is no cure
        assert!(!cures(&ab(1, 0, "Christmas Rabies", "Enraged Gertrude's foaming bite: 5,000 disease damage at once and every 6 seconds for a minute. It cannot be cured.", 1)));
    }

    /// Heirloom 5018: a buff whose words say "Raises" names a change, so a
    /// pet that came as it was cast never makes it a pet slot.
    #[test]
    fn a_raise_is_a_change() {
        let ab = Ability { scope: 1, name: "Deftness".into(), desc: "Raises the target's AGI and DEX by 25 for 30 minutes.".into(), ..Default::default() };
        assert!(names_a_change(&ab));
        assert!(!summons_pet(&ab));
        assert_eq!(guess(&ab), Some(Kind::Buff));
    }

    /// Heirloom 5007: "Minor" in a heal's name is no minutes: Minor Healing,
    /// a heal over seconds, is a heal; a heal kept up for minutes stays a buff.
    #[test]
    fn a_minor_heal_is_a_heal() {
        let ab = |name: &str, desc: &str| Ability { scope: 1, name: name.into(), desc: desc.into(), ..Default::default() };
        assert_eq!(guess(&ab("Minor Healing", "Heals the target 20 HP per tick for 24 seconds. Modified by CHA.")), Some(Kind::Heal));
        assert_eq!(guess(&ab("Minor Healing", "Heals the target for 50 hit points")), Some(Kind::Heal));
        assert_eq!(guess(&ab("Spirit Mending", "Heals the target 20 HP per tick for 10 min")), Some(Kind::Buff), "the control: minutes stay a buff");
    }

    /// Live petition 6384: "health" is no heal. Minor Shielding, Woodskin and
    /// the songs of regeneration are buffs, cast again as they run out; health
    /// given to the group is still a heal.
    #[test]
    fn health_raised_is_a_buff_health_given_a_heal() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        const SHIELDING: &str = "Provides a layer of magical protection, increasing armor class and maximum health.";
        const WOODSKIN: &str = "Hardens the skin like sturdy bark, increasing armor class, health, and power.";
        assert_eq!(g("Minor Shielding", SHIELDING, 0), Some(Kind::Buff));
        assert_eq!(g("Woodskin", WOODSKIN, 1), Some(Kind::Buff));
        assert_eq!(g("Regenerative Aura", "Surrounds the target with a restorative aura that steadily restores health over time. Modified by WIS.", 1), Some(Kind::Buff));
        assert_eq!(g("Celebration of Health", "A glorious hymn that increases the regeneration of your party. Modified by CHA.", 2), Some(Kind::Buff));
        assert_eq!(g("Marr's Blessing", "CM: Mithaniel Marr's light on the knight's companions: health over time and armour. Modified by WIS.", 2), Some(Kind::Buff));
        assert_eq!(g("Superior Mana Stone", "Summons a Superior Mana Stone: three uses, each health for power.", 0), None, "an item made");
        assert_eq!(g("Riverwash", "CM: The river in the kappa's bowl, poured over its companions: health to the group within 30. Modified by WIS.", 2), Some(Kind::Heal));
        assert_eq!(g("Wave of Health", "A healing wave that washes over the caster's group. Modified by CHA.", 2), Some(Kind::Heal));
        assert_eq!(g("Verdant Health", "Group, Increase Hitpoints by 166, HP per tic by 166 ; Increase 25% based on CHA, 12sec", 2), Some(Kind::Heal));
        assert_eq!(g("Zarakiel's Touch", "CM: Heals you. Modified by CHA.", 0), Some(Kind::Heal));

        // at full health it is cast when it is not on the player, and not again while it is
        let list = book(&[ab(7, 0, "Minor Shielding", SHIELDING, 0), ab(8, 1, "Woodskin", WOODSKIN, 1), ab(9, 2, "Zarakiel's Touch", "CM: Heals you. Modified by CHA.", 0)]);
        let mut c = auto(&[(7, guess(&list[&7]).unwrap())]);
        assert_eq!(c.choose(&list, &calm(10_000)).map(|x| (x.id, x.kind, x.at_self)), Some((7, Kind::Buff, true)));
        let mut c = auto(&[(7, Kind::Buff)]);
        let mut now = calm(10_000);
        now.effects = vec!["Minor Shielding".into()];
        assert_eq!(c.choose(&list, &now), None);

        // a mark kept as a heal is put right, the player told; a real heal's stays
        let mut c = auto(&[(7, Kind::Heal), (8, Kind::Heal), (9, Kind::Heal)]);
        assert_eq!(c.choose(&list, &calm(10_000)).map(|x| (x.id, x.kind)), Some((7, Kind::Buff)));
        assert_eq!(c.on, [(7, Kind::Buff), (8, Kind::Buff), (9, Kind::Heal)].into_iter().collect());
        assert_eq!(c.said.len(), 2, "{:?}", c.said);
    }

    /// A pact heals its target out of the caster's own health, twice what it
    /// gives, and can kill: auto-cast never sends one at the player. It is
    /// still Mouseover Casting's, at a friend.
    #[test]
    fn a_heal_paid_in_your_own_health_is_never_auto() {
        let list = [
            ("Dark Pact", "Transfer some of your health to the target. Modified by WIS."),
            ("Infernal Pact", "Transfer some of your health to the target."),
            ("Loathsome Pact", "Target, Increase Hitpoints by 680, Decrease Hitpoints 1360 to Self"),
            ("Gloom Covenant", "Heals the target for 25 HP. Costs the caster 76 HP."),
            ("Dark Covenant", "Target, Increase Hitpoints by 45, Decrease Hitpoints by 134 Self Only"),
            ("Infernal Covenant", "Target, Increase Hitpoints by 540, Decrease Hitpoints 1620 to Self"),
            ("Sacrifice", "CM: Heals the target. Costs the target hit points."),
        ];
        for (name, desc) in list {
            let a = ab(7, 0, name, desc, 1);
            assert_eq!(guess(&a), Some(Kind::Heal), "{name}");
            assert!(mouseover(&a), "{name}: a heal at a friend");
            assert!(!crate::play::starts_attack(&a), "{name}");
            let mut c = AutoCast::default();
            assert!(c.toggle(&a).starts_with("Auto-cast can't use"), "{name}");
            assert!(c.on.is_empty());
            let list = book(&[a]);
            for kept in [Kind::Heal, Kind::Attack] {
                let mut c = auto(&[(7, kept)]);
                let mut now = calm(10_000);
                (now.hp, now.attacking) = (30, true);
                assert_eq!(c.choose(&list, &now), None, "{name}");
                assert!(c.on.is_empty() && c.said.len() == 1, "{name}: off, and said: {:?}", c.said);
            }
        }
        // the control: a heal that costs only power
        let list = book(&[ab(7, 0, "Healing", "Heals the target. Modified by CHA.", 1)]);
        let mut c = auto(&[(7, Kind::Heal)]);
        let mut now = calm(10_000);
        now.hp = 30;
        assert_eq!(c.choose(&list, &now).map(|x| x.id), Some(7));
    }

    /// The mermaid's water pets come "to her aid, to mend her": pets, not heals.
    #[test]
    fn a_pet_that_mends_is_a_pet() {
        let a = ab(7, 0, "Water Elementaling", "CM: The sea answers the mermaid: a Water Elementaling (level 4) of the magician's water comes to her aid, to mend her and strike with cold.", 0);
        assert_eq!(guess(&a), Some(Kind::Pet));
        let list = book(&[a]);
        let mut c = auto(&[(7, Kind::Heal)]);
        let mut now = calm(10_000);
        now.has_pet = false;
        assert_eq!(c.choose(&list, &now).map(|x| x.kind), Some(Kind::Pet), "a kept heal mark is put right");
    }

    /// Live petition 7921: the enchanter's Glamours (the server's records), an
    /// hour of a friend's stats raised with whatever body, are buffs for
    /// auto-cast without `/autocast`, whatever words their form brings
    /// ("Dark Elf form", "SoW on the caster only"). The controls: an illusion
    /// and a Glamour of no length are still no kind, and the same words under
    /// another name read as they did.
    #[test]
    fn a_glamour_is_a_buff() {
        let line = [
            ("Glamour: Human", "Group member, Human form, Faction Change, Maximum HP 50 to 250, AC 50 to 150 (grows with the caster's level, 20 to 60), 60min"),
            ("Glamour: Gnome", "Group member, Gnome form, Faction Change, DEX 5 to 25, AGI 5 to 25, INT 5 to 25, Maximum Power 25 to 125 (grows with the caster's level, 20 to 60), 60min"),
            ("Glamour: Troll", "Group member, Troll form, Faction Change, STR 15 to 30, HP per tic 15 to 30, PR 30 to 60 (grows with the caster's level, 40 to 60), 60min"),
            ("Glamour: Iron Golem", "Group member, Iron Golem form, STR 20 to 30, Maximum HP 150 to 350, DR 40 to 60 (grows with the caster's level, 50 to 60), 60min"),
            ("Glamour: Brownie", "Group member, Brownie form, AGI 70, DEX 70, CHA 70, Maximum Power 250, SoW on the caster only, 60min"),
        ];
        for (name, desc) in line {
            let a = ab(1, 0, name, desc, 1);
            assert_eq!(guess(&a), Some(Kind::Buff), "{name}");
            assert!(mouseover(&a), "{name}: the friend's under the mouse, as before");
        }
        assert_eq!(length(line[1].1), Some(3_600_000), "kept up by its hour");
        assert_eq!(guess(&ab(1, 0, "Glamour: Elf", "CM: Illusion and faction change.", 1)), None, "no length: a look");
        assert_eq!(guess(&ab(1, 0, "Illusion: Dwarf", "Target, Dwarf form, Faction Change, 10min", 1)), None, "the control: an illusion");
        assert_eq!(guess(&ab(1, 0, "Wisp's Glamour", "CM: The pixie becomes a flicker of light: unseen and quicker for two minutes, until it acts or is touched.", 0)), Some(Kind::Buff), "a change to the caster by its own words, as it was: not of this line");
    }

    /// Petition 3350: a friend's utility spell (the server's records, as
    /// eqoaclassic has them) is Mouseover Casting's, though `guess` still
    /// names it no kind, so auto-cast never starts one. The controls: what
    /// acts on a creature, on the caster or a corpse, makes something, or
    /// harms, stays at the target.
    #[test]
    fn a_friends_utility_spell_is_mouseovers_and_never_auto_casts() {
        let yes = [
            ("Invisibility", "Invisibility"),
            ("Invisibility", "Changes your appearance. Makes you invisible."),
            ("Camouflage", "Invisibility"),
            ("Superior Invisibility", "Target, invis, 10min"),
            ("Nature's Boon", "Target, Invis, Sow, 10min"),
            ("Spirit's Boon", "Changes the target's appearance to a spirit's: it is invisible and runs faster for 10 minutes."),
            ("Illusion: Dwarf", "Target, Dwarf form, Faction Change, 10min"),
            ("Illusion: Troll", "Illusion only"),
            ("Glamour: Elf", "CM: Illusion and faction change."),
            ("Levitate", "Target, Levitate, 10min"),
            ("Enduring Breath", "Target, Underwater breath, 30min"),
            ("Shrink", "Shrinks the target."),
            ("Antidote", "Target, Removes Poison"),
            ("Curative", "Target, Removes Infection"),
            ("Purity +", "CM: Removes harmful effects from the target."),
            ("Bind Wounds", "Target, Increase Hitpoints by 250 ; Increase 25% based on CHA"),
            ("Wild Growth", "Target, Increase Hitpoints by 650, HP per tic by 325 ; Increase 25% based on CHA, 24sec"),
            ("Forest's Succor", "Target, Increase HP per tic by 180, 5min"),
        ];
        for (name, desc) in yes {
            let a = ab(1, 0, name, desc, 1);
            assert!(friend_utility(&a) && mouseover(&a), "{name}: a friend's");
            // Bind Wounds and Wild Growth have been heals to `guess` since
            // petition 4060 (a heal named outright passes "bind" and "grow")
            if !matches!(name, "Bind Wounds" | "Wild Growth") {
                assert!(!matches!(guess(&a), Some(Kind::Heal | Kind::Buff)), "{name}: guess's own reading never had it");
            }
        }
        // auto-cast still never starts the utilities themselves, nor a cure
        for (name, desc) in &yes[..15] {
            assert_eq!(guess(&ab(1, 0, name, desc, 1)), None, "{name}: no kind for auto-cast");
        }
        let no = [
            ("Charm", "Target, Charm ; Increase 25% based on CHA, 2.2min"),
            ("Entrancing Charm", "Charms an enemy to aid you."),
            ("Lull", "Reduces Aggression towards you."),
            ("Dumbstruck", "Target, Lull ; Increase 10% based on CHA, 18sec"),
            ("Calming Verse", "Target, Decrease NPC Aggro Range, 30sec"),
            ("Soothe", "Calms the target. Resisted by AR."),
            ("Root", "Roots entangle the target's feet preventing movement."),
            ("Clinging Darkness", "Target, Decrease Movement Speed by 30, Decrease HP per tic by 5, 48sec"),
            ("Pickpocket", "Target, Steal tunar from mob, +24Hate"),
            ("Lift", "Target, Pickpocket, +48Hate"),
            ("Revive", "Target, Ressurect Player: restore 20% experience debt"),
            ("Renew", "Player Resurrection."),
            ("Divine Reclamation", "CM: Revives a fallen ally, restoring 90% of the experience lost."),
            ("Faith's Boon", "Self, Ressurect Player: restore 40% experience debt"),
            ("Alchemic Condensation", "SELF Summon Aqueous Potion (Breath Underwater)"),
            ("Glamour: Brownie", "Self, Form, Increase Maximum Power by 50, Increase DEX & AGI by 10, SoW, 10min"),
            ("Frost Breath", "Self, aoe Decrease Hitpoints by 357, Radius 80"),
            ("Lava Breath", "Target, Decrease Hitpoints by 2000"),
            ("Stolen Breath", "Steals the target's power. Resisted by ARCANE."),
            ("Familiar Blessing (12)", "A buff that increases its owner's maximum power and power regeneration."),
            ("Secure", "Target, Increase AC by 400, Decrease AC to self by 200"),
            ("Gate", "Target, Gate to bind point"),
            ("Fire Bolt", "Target, decrease hitpoints by 40 (fire damage)"),
            ("Claw", "CM: The kerran rakes its foe with its claws, the harder as it grows and the quicker its hands. Modified by DEX."),
        ];
        for (name, desc) in no {
            assert!(!friend_utility(&ab(1, 0, name, desc, 1)), "{name}: not a friend's");
        }
        // the target's only: the same spell on the caster or the group is none
        assert!(!friend_utility(&ab(1, 0, "Nature Walk", "Self, invis and SOW, 10min", 0)));
        assert!(!mouseover(&ab(1, 0, "Selo's Song of Travel", "Group, invis & sow, 2min", 2)));
        // a heal stays Mouseover Casting's as before (petition 2960)
        assert!(mouseover(&ab(1, 0, "Healing", "Heals the target. Modified by CHA.", 1)));
    }

    #[test]
    fn an_attack_fires_off_its_timer_in_a_fight_and_not_on_it() {
        let mut list = vec![ab(7, 0, "Fiery Burst", "Target, Decrease Hitpoints by 84", 1)];
        let mut c = auto(&[(7, Kind::Attack)]);
        let mut now = calm(10_000);
        now.attacking = true;
        now.foe = Some(Foe { distance: 10.0, reach: 0.0 });
        // control: ready, in a fight, a foe in range: it fires, at the target
        assert_eq!(c.choose(&book(&list), &now), Some(Cast { id: 7, kind: Kind::Attack, at_self: false, at: None }));
        // on its timer (the server's lockout, 0x00CD): nothing, however long
        list[0].lockout = 3300;
        let mut c = auto(&[(7, Kind::Attack)]);
        for t in [10_000, 20_000, 60_000] {
            now.ms = t;
            assert_eq!(c.choose(&book(&list), &now), None, "on its timer at {t}");
        }
        // off it again: it fires
        list[0].lockout = 0;
        assert!(c.choose(&book(&list), &now).is_some());
    }

    #[test]
    fn attacks_take_turns_so_a_later_slot_is_not_starved() {
        // Heirloom petition 4909: four taunts on slots 10-13, each back off its
        // timer before its turn came round again, and Goad on 14
        let names = ["Taunt", "Provoke", "Bait", "Incite", "Goad"];
        let mut list: Vec<Ability> = names.iter().enumerate().map(|(i, n)| ab(i as i64 + 1, 10 + i as i64, n, "Target, Increase Hate by 100", 1)).collect();
        let mut c = auto(&names.iter().enumerate().map(|(i, _)| (i as i64 + 1, Kind::Attack)).collect::<Vec<_>>());
        let mut now = calm(10_000);
        now.bars = 3;
        now.attacking = true;
        now.foe = Some(Foe { distance: 5.0, reach: 0.0 });
        // off (the default, petition 4910): the bars' order, the first ready
        // slot every time
        let mut off = auto(&names.iter().enumerate().map(|(i, _)| (i as i64 + 1, Kind::Attack)).collect::<Vec<_>>());
        let mut fired_off = Vec::new();
        for step in 0..10 {
            now.ms = 10_000 + step * GAP_MS;
            for a in list.iter_mut() {
                a.lockout = 0;
            }
            if let Some(cast) = off.choose(&book(&list), &now) {
                fired_off.push(cast.id);
            }
        }
        assert!(!fired_off.contains(&5), "off: the first slots keep their turn: {fired_off:?}");
        now.take_turns = true;
        let mut fired = Vec::new();
        for step in 0..10 {
            now.ms = 10_000 + step * GAP_MS;
            // each comes off its timer before the gap's next turn
            for a in list.iter_mut() {
                a.lockout = 0;
            }
            if let Some(cast) = c.choose(&book(&list), &now) {
                fired.push(cast.id);
            }
        }
        assert!(fired.contains(&5), "Goad fired: {fired:?}");
        // the bars' order for the first round
        assert_eq!(&fired[..5], &[1, 2, 3, 4, 5]);
        // and every one takes a turn in each round after
        assert_eq!(&fired[5..], &[1, 2, 3, 4, 5]);
    }

    #[test]
    fn an_attack_waits_for_a_fight_a_foe_and_its_range() {
        let list = book(&[ab(7, 0, "Fiery Burst", "Target, Decrease Hitpoints by 84", 1)]);
        let now = calm(10_000);
        // no fight: never (it does not pull)
        let mut n = now.clone();
        n.foe = Some(Foe { distance: 5.0, reach: 0.0 });
        assert_eq!(auto(&[(7, Kind::Attack)]).choose(&list, &n), None, "a foe targeted but no fight");
        // a fight but the target no foe (none, or a friend)
        let mut n = now.clone();
        n.attacking = true;
        assert_eq!(auto(&[(7, Kind::Attack)]).choose(&list, &n), None, "no foe");
        // a foe out of range
        n.foe = Some(Foe { distance: 45.0, reach: 0.0 });
        assert_eq!(auto(&[(7, Kind::Attack)]).choose(&list, &n), None, "out of range");
        // control: in range
        n.foe = Some(Foe { distance: 25.0, reach: 0.0 });
        assert!(auto(&[(7, Kind::Attack)]).choose(&list, &n).is_some());
        // a fight told by a hit taken, not the attack held
        let mut c = auto(&[(7, Kind::Attack)]);
        c.hit(0x55, 0x10, 9_000, Some(0x10), &[]);
        let mut n = now.clone();
        n.foe = Some(Foe { distance: 5.0, reach: 0.0 });
        assert!(c.choose(&list, &n).is_some(), "hit a second ago: a fight");
        let mut c = auto(&[(7, Kind::Attack)]);
        c.hit(0x55, 0x10, 9_000 - FIGHT_MS, Some(0x10), &[]);
        assert_eq!(c.choose(&list, &n), None, "hit too long ago: none");
    }

    /// An attack reaches as far as the server lets it (castTargetsLocked:
    /// the range, plus 3 for a large creature or 5 for a huge one) and not a
    /// step further: the server refuses past it, and the slot waits
    /// `RETRY_MS`. The controls: just inside each edge, it fires.
    #[test]
    fn an_attack_reaches_as_far_as_the_server_and_no_further() {
        let list = book(&[ab(7, 0, "Fiery Burst", "Target, Decrease Hitpoints by 84", 1)]);
        let fires = |distance: f32, reach: f32| {
            let mut n = calm(10_000);
            n.attacking = true;
            n.foe = Some(Foe { distance, reach });
            auto(&[(7, Kind::Attack)]).choose(&list, &n).is_some()
        };
        assert!(fires(30.0, 0.0), "at its range, 30");
        assert!(!fires(30.5, 0.0), "half a step past it: the server refuses");
        assert!(fires(32.9, reach_extra(0x400)), "a large creature: 3 more");
        assert!(!fires(33.5, reach_extra(0x400)), "past a large creature's");
        assert!(fires(35.0, reach_extra(0x800)), "a huge creature: 5 more");
        assert!(!fires(35.2, reach_extra(0x800)), "past a huge creature's");
        assert_eq!(reach_extra(0x0180), 0.0, "an NPC's other flags add none");
        assert_eq!(reach_extra(0x0c00), 3.0, "both bits: the large one's, as TargetInRange reads them");
    }

    /// 2026-12-07 (a ranger's True Shot, a monk's Manticore Tail): with a
    /// creature coming in, the leftmost attack slot is the first the server
    /// takes. Frames 0.1 s apart, the creature 0.5 nearer each; the server
    /// refuses a cast past 35 and starts the ability's timer on one it
    /// takes. The control: a reach one past the server's (the client's
    /// before) sent True Shot at 36, the server refused it, and Lightning
    /// Shot went first while True Shot waited out its `RETRY_MS`.
    #[test]
    fn the_leftmost_attack_is_the_first_the_server_takes_as_a_foe_comes_in() {
        let shot = |id: i64, slot: i64, name: &str| Ability { range: 35.0, cast_time: 0, ..ab(id, slot, name, "Target, Decrease Hitpoints by 576", 1) };
        let first_taken = |one_more: f32| {
            let mut list = book(&[shot(1, 0, "True Shot"), shot(2, 1, "Lightning Shot")]);
            let mut c = auto(&[(1, Kind::Attack), (2, Kind::Attack)]);
            for frame in 0..100 {
                let distance = 40.0 - 0.5 * frame as f32;
                let mut n = calm(10_000 + 100 * frame);
                n.attacking = true;
                n.foe = Some(Foe { distance, reach: one_more });
                let Some(cast) = c.choose(&list, &n) else { continue };
                if distance <= 35.0 {
                    list.get_mut(&cast.id).unwrap().lockout = 6000;
                    return (cast.id, distance);
                }
            }
            panic!("no cast taken");
        };
        assert_eq!(first_taken(0.0), (1, 35.0), "True Shot, at its edge");
        let (id, _) = first_taken(1.0);
        assert_eq!(id, 2, "the control: True Shot refused at 36, Lightning Shot first");
    }

    #[test]
    fn a_buff_fires_when_its_effect_is_gone_and_not_while_on() {
        let list = book(&[ab(3, 1, "Deft Hands", "Self, Increase DEX by 1, 30min", 0)]);
        let mut now = calm(10_000);
        now.effects = vec!["Deft Hands".into()];
        let mut c = auto(&[(3, Kind::Buff)]);
        c.effects(&now.effects, now.ms);
        assert_eq!(c.choose(&list, &now), None, "on the player: none");
        now.effects.clear();
        now.ms += 5000;
        c.effects(&now.effects, now.ms);
        assert_eq!(c.choose(&list, &now), Some(Cast { id: 3, kind: Kind::Buff, at_self: true, at: None }), "gone: cast at the player");
    }

    #[test]
    fn a_long_buff_is_cast_again_before_its_end_once_its_length_is_seen() {
        let list = book(&[ab(3, 1, "Group Focus", "Group Buff DEX and WIS by 15, 30min", 2)]);
        let mut c = auto(&[(3, Kind::Buff)]);
        let on = vec!["Group Focus".to_string()];
        // seen from its start to its end: 120 s
        c.effects(&[], 0);
        c.effects(&on, 1000);
        c.effects(&[], 121_000);
        assert_eq!(c.lasted.get("Group Focus"), Some(&120_000));
        // on again from 200 s: held until 6 s before 320 s
        c.effects(&on, 200_000);
        let mut now = calm(300_000);
        now.effects = on.clone();
        assert_eq!(c.choose(&list, &now), None, "far from its end");
        now.ms = 315_000;
        assert!(c.choose(&list, &now).is_some(), "within 6 s of its end: again");
        // and that cast began it again: not again right after
        now.ms = 330_000;
        assert_eq!(c.choose(&list, &now), None, "begun again by the cast");
    }

    #[test]
    fn a_long_buff_goes_by_the_servers_time_left_over_a_length_learned_short() {
        // Heirloom petition 4196: Panther's Alacrity (30 minutes) cut off after
        // 66 s once (a zone), then recast every minute, each recast keeping the
        // learned length from ever growing
        let list = book(&[ab(3, 1, "Panther's Alacrity", "Self Buff AGI and DEX, 30min", 3)]);
        let mut c = auto(&[(3, Kind::Buff)]);
        let on = vec!["Panther's Alacrity".to_string()];
        c.effects(&[], 0);
        c.effects(&on, 1000);
        c.effects(&[], 67_000);
        assert_eq!(c.lasted.get("Panther's Alacrity"), Some(&66_000));
        c.effects(&on, 100_000);
        let mut now = calm(161_000);
        now.effects = on.clone();
        assert!(c.choose(&list, &now).is_some(), "the control: the learned 66 s alone recasts it at a minute");
        let mut c = auto(&[(3, Kind::Buff)]);
        c.effects(&[], 0);
        c.effects(&on, 1000);
        c.effects(&[], 67_000);
        c.effects(&on, 100_000);
        now.left = vec![("Panther's Alacrity".into(), 1_740_000)];
        assert_eq!(c.choose(&list, &now), None, "29 minutes left by the server's word: held");
        now.left = vec![("Panther's Alacrity".into(), REFRESH_BEFORE - 1000)];
        assert!(c.choose(&list, &now).is_some(), "5 s left by the server's word: again");
    }

    #[test]
    fn a_summoning_fires_with_no_pet_only() {
        let list = book(&[ab(9, 2, "Fire Elementaling", "MAG Pet Summon", 0)]);
        let mut now = calm(10_000);
        assert_eq!(auto(&[(9, Kind::Pet)]).choose(&list, &now), None, "a pet out");
        now.has_pet = false;
        assert_eq!(auto(&[(9, Kind::Pet)]).choose(&list, &now), Some(Cast { id: 9, kind: Kind::Pet, at_self: true, at: None }), "it died");
    }

    #[test]
    fn a_heal_fires_below_half_health() {
        let list = book(&[ab(4, 0, "Mend", "Heal some of your wounds.", 0)]);
        let mut now = calm(10_000);
        now.hp = 60;
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&list, &now), None, "60%");
        now.hp = 49;
        assert!(auto(&[(4, Kind::Heal)]).choose(&list, &now).is_some(), "49%");
    }

    /// Heirloom petition 3915: with Group Heals a heal cast at a target goes
    /// to the lowest of the side below half health (the player, a group
    /// member, a merc), in its range, without its effect on them; the player
    /// first in a tie, a heal over time already on a mate passed over. The
    /// controls: Group Heals off, the same mates leave it the player's alone
    /// (none low: no cast); a heal on the caster alone stays the player's.
    #[test]
    fn group_heals_go_to_the_lowest_of_the_side() {
        let heal = ab(4, 0, "Celestial Healing", "Heals the target. Modified by WIS.", 1);
        let list = book(std::slice::from_ref(&heal));
        let mate = |id: u32, hp: u8, distance: f32| Mate { id, hp, distance, effects: Vec::new() };
        let mut now = calm(10_000);
        now.group_heals = true;
        now.mates = vec![mate(0x10, 200, 5.0), mate(0x11, 100, 10.0), mate(0x12, 40, 80.0), mate(0x13, 0, 3.0)];
        let c = auto(&[(4, Kind::Heal)]).choose(&list, &now);
        assert_eq!(c, Some(Cast { id: 4, kind: Kind::Heal, at_self: false, at: Some(0x11) }), "the lowest in range (40/255 is out of range, 0 is dead)");
        now.hp = 30;
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&list, &now).and_then(|c| c.at), None, "the player lower (30%) than the mate (39%)");
        now.hp = 100;
        now.mates[1].effects = vec!["Celestial Healing".into()];
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&list, &now), None, "its heal over time on the only low mate in range");
        now.mates[1].effects.clear();
        let off = Now { group_heals: false, ..now.clone() };
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&list, &off), None, "control: Group Heals off, the player full");
        let off = Now { hp: 40, ..off };
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&list, &off), Some(Cast { id: 4, kind: Kind::Heal, at_self: true, at: None }), "control: off, the player's own");
        let mend = ab(5, 0, "Mend", "Heal some of your wounds.", 0);
        assert_eq!(auto(&[(5, Kind::Heal)]).choose(&book(&[mend]), &now), None, "a heal on the caster alone: the mate is no business of it");
        let group = ab(6, 0, "Group Healing", "Heals your group.", 2);
        assert_eq!(auto(&[(6, Kind::Heal)]).choose(&book(&[group]), &now), Some(Cast { id: 6, kind: Kind::Heal, at_self: true, at: None }), "a group heal: at the player, for the mate");
    }

    /// Only the cleric, the druid and the shaman heal the group by default.
    #[test]
    fn group_heals_are_the_priests() {
        let names = ["Warrior", "Ranger", "Paladin", "Shadowknight", "Monk", "Bard", "Rogue", "Druid", "Shaman", "Cleric", "Magician", "Necromancer", "Enchanter", "Wizard", "Alchemist"];
        let healers: Vec<&str> = (0u8..15).filter(|&c| heals_group(c)).map(|c| names[c as usize]).collect();
        assert_eq!(healers, ["Druid", "Shaman", "Cleric"]);
        let heal = ab(4, 0, "Healing", "Heals the target.", 1);
        assert_eq!(Kind::Heal.when_for(&heal, true), "when you, a group member or your merc is below half health");
        assert_eq!(Kind::Heal.when_for(&heal, false), Kind::Heal.when());
    }

    #[test]
    fn dead_casting_a_window_invisible_or_short_of_power_block_every_slot() {
        let list = book(&[ab(4, 0, "Mend", "Heal", 0), ab(9, 1, "Fire Elementaling", "MAG Pet Summon", 0)]);
        let mut base = calm(10_000);
        base.hp = 10;
        base.has_pet = false;
        let on = [(4, Kind::Heal), (9, Kind::Pet)];
        assert!(auto(&on).choose(&list, &base).is_some(), "control: one fires");
        for (what, f) in [
            ("dead", (|n: &mut Now| n.dead = true) as fn(&mut Now)),
            ("casting", |n| n.casting = true),
            ("a window up", |n| n.window = true),
            ("invisible", |n| n.invisible = true),
            ("no power", |n| n.power = 5),
            ("no hit points yet after a respawn", |n| n.hp = 0),
        ] {
            let mut n = base.clone();
            f(&mut n);
            assert_eq!(auto(&on).choose(&list, &n), None, "{what}");
        }
    }

    #[test]
    fn one_at_a_time_a_gap_apart_heal_first() {
        let list = book(&[ab(9, 0, "Fire Elementaling", "MAG Pet Summon", 0), ab(4, 1, "Mend", "Heal", 0)]);
        let mut c = auto(&[(4, Kind::Heal), (9, Kind::Pet)]);
        let mut now = calm(10_000);
        now.hp = 10;
        now.has_pet = false;
        assert_eq!(c.choose(&list, &now).map(|c| c.id), Some(4), "the heal before the pet, though the pet's slot is first");
        now.ms += GAP_MS - 1;
        assert_eq!(c.choose(&list, &now), None, "inside the gap");
        now.ms += 1;
        assert_eq!(c.choose(&list, &now).map(|c| c.id), Some(9), "then the pet");
        now.ms += GAP_MS - 1;
        assert_eq!(c.choose(&list, &now), None, "the heal not again before its retry");
        now.ms += 1;
        assert_eq!(c.choose(&list, &now).map(|c| c.id), Some(4), "after it (the server's lockout aside), while still low; the pet's outcome still awaited");
    }

    #[test]
    fn a_buff_that_never_shows_is_tried_later_and_then_taken_off() {
        let list = book(&[ab(3, 0, "Odd", "Self, buff", 0)]);
        let mut c = auto(&[(3, Kind::Buff)]);
        let mut now = calm(0);
        let mut casts = 0;
        for t in (0..400_000).step_by(500) {
            now.ms = t;
            if c.choose(&list, &now).is_some() {
                casts += 1;
            }
        }
        assert_eq!(casts, MISSES_OFF as usize, "tried {MISSES_OFF} times");
        assert!(!c.on.contains_key(&3), "then off");
        assert_eq!(c.said.len(), 1);
        // control: one whose effect shows stays on
        let mut c = auto(&[(3, Kind::Buff)]);
        now.ms = 0;
        assert!(c.choose(&list, &now).is_some());
        now.effects = vec!["Odd".into()];
        now.ms = 3000;
        c.choose(&list, &now);
        assert!(c.on.contains_key(&3) && c.tries[&3].misses == 0);
    }

    /// A buff on the pet (scope 3) guessed a buff; a pet's heal and its
    /// invisibility not.
    #[test]
    fn a_pet_buff_is_guessed_a_buff() {
        let g = |name: &str, desc: &str| guess(&ab(1, 0, name, desc, 3));
        assert_eq!(g("Elemental Mark", "Pet, Increase INT by 75, Add Offensive Proc, Add DS Proc, 10min"), Some(Kind::Buff));
        assert_eq!(g("Excite", "Empowers your pet, increasing its dexterity, stamina, and strength while restoring health over time. Modified by AGI."), Some(Kind::Buff));
        assert_eq!(g("Burning Mark", ""), Some(Kind::Buff));
        assert_eq!(g("Infuse", "Pet Heal"), None);
        assert_eq!(g("Renewal", "Pet, Increase Hitpoints by 539"), None);
        assert_eq!(g("Fusion", "Pet, Heal Hp by 722"), None);
        assert_eq!(g("Repair", "CM: Heals your pet. Modified by AGI."), None);
        assert_eq!(g("Ghostly Death", "Pet, Invis, 10min"), None);
        // a heal over time laid on with the buff (Live petition 6065), and its
        // spell's form; a pet's heal of its hit points at once still none
        assert_eq!(g("Enduring Energize", "Raises your pet's STR, STA and DEX by 30 and heals it 68 HP per tick for 30 minutes. Modified by AGI."), Some(Kind::Buff));
        assert_eq!(g("Energize", "Pet, Increase HP per tic by 68, Increase STR & DEX by 30, 5min"), Some(Kind::Buff));
        assert_eq!(g("Mend Pet", "Heals your pet over time, 1min"), Some(Kind::Buff));
        assert_eq!(Kind::Buff.when_for(&ab(1, 0, "Elemental Mark", "", 3), true), "when its effect is gone from your pet");
    }

    /// Petition 1654: the summonings are pets, every class's (Summon Efreeti
    /// Lord was guessed a buff); items, drinks, companions and a pet buff not.
    #[test]
    fn summonings_are_pets() {
        let g = |name: &str, desc: &str, scope: i64| guess(&ab(1, 0, name, desc, scope));
        for (name, desc) in [
            ("Summon Efreeti Lord", "Summons Efreeti Lord"),
            ("Summon Ghilan", "Summons a Ghilan"),
            ("Summon Djinn", "Summon Djinn the ultimate Air Pet to aid you"),
            ("Summon Guenhwyvar", "Calls Guenhwyvar to your side."),
            ("Lumbering Bones", "Summons a skeletal pet to aid you"),
            ("Ancient Death", "Summons a powerful spectre with a weapon to aid you."),
            ("Stone Golem", " ENC Pet Summon - Tank- Taunts and self Heals"),
            ("Steel Tempest", "Summons pet"),
            ("Kindred Spirit", ""),
            ("Spiritual Guide", ""),
            ("Lesser Familiar", "Summons a familar creature"),
            ("Minor Familiar", "Summon Pet"),
            ("Crazy Contraption 1", "CM: Summons a Crazy Contraption to aid you."),
        ] {
            assert_eq!(g(name, desc, 0), Some(Kind::Pet), "{name}");
        }
        for (name, desc) in [
            ("Summon: Weak Ale", "Creates drinks that give PoT out of Combat"),
            ("Summon: Badger", "Summons a badger companion."),
            ("Summon Returning Potion", "SELF Summon Returning Potion"),
            ("Summon Shadow Knife", "Self, Summons Item, 500 charges and summons 33 Throwing Knives"),
            ("Spirit Walk", ""),
            ("Vessel Spirit", ""),
        ] {
            assert_ne!(g(name, desc, 0), Some(Kind::Pet), "{name}");
        }
        assert_eq!(g("Elemental Mark", "Pet, Increase INT by 75, Add Offensive Proc, Add DS Proc, 10min", 3), Some(Kind::Buff), "a pet buff");
        assert_eq!(g("Ghostly Death", "Pet, Invis, 10min", 3), None);
    }

    /// A summoning already kept as a buff (marked before petition 1654's fix)
    /// is a pet slot at the next look, kept so: not cast with a pet out, cast
    /// with none. One whose words do not tell is made one when a new pet
    /// comes of its cast; a real pet buff stays a buff.
    #[test]
    fn a_summoning_kept_as_a_buff_becomes_a_pet_slot() {
        let list = book(&[ab(9, 0, "Summon Efreeti Lord", "Summons Efreeti Lord", 0), ab(5, 1, "Elemental Mark", "Pet, Increase INT by 75, 10min", 3)]);
        let mut c = auto(&[(9, Kind::Buff), (5, Kind::Buff)]);
        let mut now = calm(10_000);
        now.pet = Some(0x400);
        now.pet_effects = Some(vec![("Elemental Mark".into(), 500_000)]);
        assert_eq!(c.choose(&list, &now), None, "a pet out: the summoning not cast");
        assert_eq!((c.on[&9], c.on[&5]), (Kind::Pet, Kind::Buff));
        assert_eq!(c.said.len(), 1);
        now.pet = None;
        now.has_pet = false;
        now.pet_effects = Some(vec![]);
        assert_eq!(c.choose(&list, &now).map(|c| (c.id, c.kind)), Some((9, Kind::Pet)), "no pet: summoned");
        // words that do not tell: the pet its cast brought tells
        let list = book(&[ab(8, 0, "Yalgima's Fearsome Companion", "Level 60 Epic Spiritual path. 60 epic: Lvl 52 HUGE black panther", 0)]);
        let mut c = auto(&[(8, Kind::Buff)]);
        let mut now = calm(10_000);
        now.has_pet = false;
        assert!(c.choose(&list, &now).is_some());
        now.ms += 3000;
        now.has_pet = true;
        now.pet = Some(0x401);
        c.choose(&list, &now);
        assert_eq!(c.on[&8], Kind::Pet, "a pet came of it");
    }

    /// Petition 1997: a self buff whose effect is not seen by its name (an AC
    /// line another holds), cast as the necromancer's pet changes, stays a
    /// buff; one already kept as a pet slot is a buff again at the next look.
    #[test]
    fn a_self_buff_is_never_made_a_pet_slot() {
        let list = book(&[ab(7, 0, "Ebonweave", "Self, Increase AC by 320", 0)]);
        let mut c = auto(&[(7, Kind::Buff)]);
        let mut now = calm(10_000);
        now.has_pet = true;
        now.pet = Some(0x400);
        assert!(c.choose(&list, &now).is_some());
        now.ms += 3000;
        now.pet = Some(0x401);
        c.choose(&list, &now);
        assert_eq!(c.on[&7], Kind::Buff, "another pet came, yet its words name a buff");
        let mut c = auto(&[(7, Kind::Pet)]);
        c.choose(&list, &now);
        assert_eq!(c.on[&7], Kind::Buff, "a pet slot made of it before is a buff again");
    }

    /// The shaman's forms say "raising your STR": buffs, never pet slots, and
    /// one already kept as a pet slot is a buff again.
    #[test]
    fn a_form_raising_a_stat_is_never_a_pet_slot() {
        let list = book(&[ab(7, 0, "Roaring Mask", "Changes your appearance, raising your STR by 200 and maximum HP by 650 for 30 minutes. Heals you 650 HP.", 0)]);
        assert_eq!(guess(&list[&7]), Some(Kind::Buff));
        let mut c = auto(&[(7, Kind::Buff)]);
        let mut now = calm(10_000);
        now.has_pet = true;
        now.pet = Some(0x400);
        assert!(c.choose(&list, &now).is_some());
        now.ms += 3000;
        now.pet = Some(0x401);
        c.choose(&list, &now);
        assert_eq!(c.on[&7], Kind::Buff, "another pet came, yet its words name a buff");
        let mut c = auto(&[(7, Kind::Pet)]);
        c.choose(&list, &now);
        assert_eq!(c.on[&7], Kind::Buff, "a pet slot made of it before is a buff again");
    }

    #[test]
    fn a_buffs_length_is_read_off_its_description() {
        assert_eq!(length("Pet, Increase STR & DEX by 10, 5min"), Some(300_000));
        assert_eq!(length("Pet, Increase INT by 75, Add Offensive Proc, Add DS Proc, 10min"), Some(600_000));
        assert_eq!(length("increasing strength and dexterity for thirty minutes."), Some(1_800_000));
        assert_eq!(length("Self, lasts 1 hour"), Some(3_600_000));
        assert_eq!(length("Group Buff DEX and WIS by 15, 30m"), Some(1_800_000));
        assert_eq!(length("Pet Heal"), None);
        assert_eq!(length("Power cost: 0, Cast: 0, Recast: 0."), None);
    }

    /// Petition 1616: a buff on the pet, its effect never on the caster's
    /// bar, on a server that sends no pet's effects. Begun by the server (its
    /// lockout came): held for its length (the description's 5 minutes), then
    /// cast again, and never switched off; another pet ends the hold; with no
    /// pet, none. The control: a cast the server never began (no lockout)
    /// still counts a miss, and three switch the slot off.
    #[test]
    fn a_pet_buff_begun_waits_its_length_and_is_never_switched_off() {
        let mut list = vec![ab(5, 0, "Motivate", "Pet, Increase STR & DEX by 10, 5min", 3)];
        let mut c = auto(&[(5, Kind::Buff)]);
        let mut now = calm(10_000);
        now.pet = Some(0x400);
        assert_eq!(c.choose(&book(&list), &now), Some(Cast { id: 5, kind: Kind::Buff, at_self: true, at: None }), "the first cast");
        // the server began it: its lockout (0x00CD), 2 s cast + 1 s recast + 0.3
        list[0].lockout = 3300;
        now.ms = 10_100;
        assert_eq!(c.choose(&book(&list), &now), None);
        list[0].lockout = 0;
        let mut casts = vec![10_000];
        for t in (10_500..1_000_000).step_by(500) {
            now.ms = t;
            if c.choose(&book(&list), &now).is_some() {
                casts.push(t);
                list[0].lockout = 3300;
                now.ms = t + 100;
                c.choose(&book(&list), &now);
                list[0].lockout = 0;
            }
        }
        assert!(c.on.contains_key(&5) && c.said.is_empty(), "never switched off");
        assert_eq!(casts.len(), 4, "every 5 minutes and its cast: {casts:?}");
        for w in casts.windows(2) {
            let gap = w[1] - w[0];
            assert!((300_000..=305_000).contains(&gap), "waited its length: {gap}");
        }
        // another pet: the hold ends at once
        let mut c = auto(&[(5, Kind::Buff)]);
        now.ms = 0;
        c.choose(&book(&list), &now);
        list[0].lockout = 3300;
        now.ms = 100;
        c.choose(&book(&list), &now);
        list[0].lockout = 0;
        now.ms = 20_000;
        assert_eq!(c.choose(&book(&list), &now), None, "held");
        now.pet = Some(0x401);
        now.ms = 21_000;
        assert!(c.choose(&book(&list), &now).is_some(), "a new pet: buffed");
        // no pet: none
        let mut c = auto(&[(5, Kind::Buff)]);
        now.pet = None;
        now.has_pet = false;
        assert_eq!(c.choose(&book(&list), &now), None, "no pet");
        // refused (no lockout ever came): misses, and off after three
        let mut c = auto(&[(5, Kind::Buff)]);
        now.pet = Some(0x400);
        now.has_pet = true;
        let mut tries = 0;
        for t in (0..400_000).step_by(500) {
            now.ms = t;
            if c.choose(&book(&list), &now).is_some() {
                tries += 1;
            }
        }
        assert_eq!(tries, MISSES_OFF as usize);
        assert!(!c.on.contains_key(&5) && c.said.len() == 1, "{:?}", c.said);
    }

    /// A buff on the pet with the pet's effects sent (0x7E33): not cast while
    /// on it with time left, cast again within `REFRESH_BEFORE` of its end or
    /// when it is gone; seen there, a success.
    #[test]
    fn a_pet_buff_follows_the_pets_effects() {
        let list = book(&[ab(5, 0, "Motivate", "Pet, Increase STR & DEX by 10, 5min", 3)]);
        let mut c = auto(&[(5, Kind::Buff)]);
        let mut now = calm(10_000);
        now.pet = Some(0x400);
        now.pet_effects = Some(vec![("Motivate".into(), 200_000)]);
        assert_eq!(c.choose(&list, &now), None, "on the pet");
        now.pet_effects = Some(vec![("Motivate".into(), REFRESH_BEFORE - 1000)]);
        assert!(c.choose(&list, &now).is_some(), "near its end");
        // landed again: seen on the pet, no miss
        now.pet_effects = Some(vec![("Motivate".into(), 300_000)]);
        now.ms += 4000;
        assert_eq!(c.choose(&list, &now), None);
        assert_eq!(c.tries[&5].misses, 0);
        assert!(c.tries[&5].watch.is_none());
        now.pet_effects = Some(vec![]);
        now.ms += 20_000;
        assert!(c.choose(&list, &now).is_some(), "gone off the pet");
    }

    #[test]
    fn only_slots_on_the_bars_shown_fire() {
        let mut a = ab(4, 7, "Mend", "Heal", 0);
        let mut now = calm(0);
        now.hp = 10;
        now.bars = 1;
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&book(std::slice::from_ref(&a)), &now), None, "slot 8 with one bar");
        now.bars = 2;
        assert!(auto(&[(4, Kind::Heal)]).choose(&book(std::slice::from_ref(&a)), &now).is_some(), "with two");
        a.valid = 0;
        assert_eq!(auto(&[(4, Kind::Heal)]).choose(&book(&[a]), &now), None, "off the bars");
    }

    #[test]
    fn auto_targeting_picks_the_attacker_and_never_a_neutral_or_a_player() {
        let me = Some(0x10);
        let mut c = AutoCast::default();
        // 0x50 hit the pet, 0x51 hit the player, 0x52 is near but hit no one,
        // 0x53 a player who hit the player (a duel's), 0x54 dead
        c.hit(0x50, 0x20, 1000, me, &[0x20]);
        c.hit(0x51, 0x10, 1000, me, &[0x20]);
        c.hit(0x53, 0x10, 1000, me, &[0x20]);
        c.hit(0x54, 0x10, 1000, me, &[0x20]);
        let seen = [
            Seen { id: 0x50, npc: true, targeting_friend: false, alive: true, distance: 3.0 },
            Seen { id: 0x51, npc: true, targeting_friend: false, alive: true, distance: 9.0 },
            Seen { id: 0x52, npc: true, targeting_friend: false, alive: true, distance: 1.0 },
            Seen { id: 0x53, npc: false, targeting_friend: false, alive: true, distance: 2.0 },
            Seen { id: 0x54, npc: true, targeting_friend: false, alive: false, distance: 1.0 },
        ];
        assert_eq!(c.pick_target(2000, false, &seen), None, "a target held: none");
        assert_eq!(c.pick_target(2000, true, &seen), Some(0x51), "the one on the player, over the nearer one on the pet");
        // without it, the pet's
        let mut c2 = AutoCast { fights: c.fights.clone(), ..Default::default() };
        assert_eq!(c2.pick_target(2000, true, &seen[..1]), Some(0x50));
        // only the neutral, the player and the dead: none
        let mut c3 = AutoCast { fights: c.fights.clone(), ..Default::default() };
        assert_eq!(c3.pick_target(2000, true, &seen[2..]), None);
        // a hit long ago: none
        assert_eq!(AutoCast { fights: c.fights.clone(), ..Default::default() }.pick_target(1000 + FIGHT_MS, true, &seen), None);
        // one a second
        assert_eq!(c.pick_target(2500, true, &seen), None);
        assert_eq!(c.pick_target(3000, true, &seen), Some(0x51));
    }

    /// Petition 3921: a friendly target is left for the nearest creature that
    /// hit the player itself, never for one that hit only the pet or the
    /// group (a healer on its tank stays there), a neutral, a player or the
    /// dead; one a second; none once the hit is old.
    #[test]
    fn the_swap_leaves_a_friend_only_for_the_players_attacker() {
        let me = Some(0x10);
        let mut c = AutoCast::default();
        c.hit(0x50, 0x20, 1000, me, &[0x20]);
        c.hit(0x51, 0x10, 1000, me, &[0x20]);
        c.hit(0x55, 0x10, 1000, me, &[0x20]);
        c.hit(0x53, 0x10, 1000, me, &[0x20]);
        c.hit(0x54, 0x10, 1000, me, &[0x20]);
        let seen = [
            Seen { id: 0x50, npc: true, targeting_friend: false, alive: true, distance: 1.0 },
            Seen { id: 0x51, npc: true, targeting_friend: false, alive: true, distance: 9.0 },
            Seen { id: 0x55, npc: true, targeting_friend: false, alive: true, distance: 6.0 },
            Seen { id: 0x52, npc: true, targeting_friend: false, alive: true, distance: 1.0 },
            Seen { id: 0x53, npc: false, targeting_friend: false, alive: true, distance: 2.0 },
            Seen { id: 0x54, npc: true, targeting_friend: false, alive: false, distance: 1.0 },
        ];
        assert_eq!(c.swap_target(2000, &seen), Some(0x55), "the nearer of the two on the player");
        assert_eq!(c.swap_target(2500, &seen), None, "one a second");
        let mut c2 = AutoCast { fights: c.fights.clone(), ..Default::default() };
        assert_eq!(c2.swap_target(2000, &[seen[0], seen[3], seen[4], seen[5]]), None, "the pet's attacker, a neutral, a player, the dead: none");
        let mut c3 = AutoCast { fights: c.fights.clone(), ..Default::default() };
        assert_eq!(c3.swap_target(1000 + FIGHT_MS, &seen), None, "a hit long ago");
        let mut c4 = AutoCast { fights: c.fights.clone(), ..Default::default() };
        assert_eq!(c4.pick_target(2000, true, &seen[..1]), Some(0x50), "the control: with no target the pet's attacker is taken");
    }

    #[test]
    fn the_file_keeps_each_characters_line() {
        let mut on = BTreeMap::new();
        on.insert(7, Kind::Attack);
        on.insert(3, Kind::Buff);
        let t = with_kept("1:Other\t5=pet\n", 2, "Dab", &on);
        assert_eq!(kept_of(&t, 2, "Dab"), on);
        assert_eq!(kept_of(&t, 1, "Other").get(&5), Some(&Kind::Pet), "the other's kept");
        let t = with_kept(&t, 2, "Dab", &BTreeMap::new());
        assert!(kept_of(&t, 2, "Dab").is_empty() && t.contains("1:Other"));
    }

    #[test]
    fn the_command_reads_its_words() {
        assert_eq!(command(""), Command::List);
        assert_eq!(command("off"), Command::System(false));
        assert_eq!(command("3"), Command::Slot { which: "3".into(), kind: None });
        assert_eq!(command("Fiery Burst attack"), Command::Slot { which: "Fiery Burst".into(), kind: Some(Some(Kind::Attack)) });
        assert_eq!(command("Fiery Burst off"), Command::Slot { which: "Fiery Burst".into(), kind: Some(None) });
        assert_eq!(command("Spirit of the Wolf"), Command::Slot { which: "Spirit of the Wolf".into(), kind: None });
        let list = book(&[ab(7, 2, "Fiery Burst", "", 1)]);
        assert_eq!(find(&list, "3").map(|a| a.id), Some(7));
        assert_eq!(find(&list, "fiery").map(|a| a.id), Some(7));
        assert!(find(&list, "4").is_none());
    }

    #[test]
    fn effect_names_match_cut_at_31() {
        assert!(effect_is("Deft Hands", "deft hands"));
        let long = "A Very Long Spell Name Of Many Words";
        assert!(effect_is(&long.chars().take(31).collect::<String>(), long));
        assert!(!effect_is("A Very", long));
        assert!(!effect_is("", "x"));
    }
}
