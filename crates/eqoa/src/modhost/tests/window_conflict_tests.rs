//! Two mods want one game window: the plain message (`window_conflict`). Real mods (a `Host` each, asking through
//! `eqoa.windows.takeover` as a mod does) hold and are refused; the box's words, "once", the Mods & Addons line, and
//! what turning a mod off does are read from the production functions the box and the manager call.
//! Each test names its control: what the same steps show without the change.
use crate::modhost::vm::host::Host;
use crate::modhost::api::events as native_events;
use crate::modhost::api::window_conflict as wc;
use crate::modhost::api::window_takeover::{self, TakeoverKind};
use winit::keyboard::{Key, NamedKey};

const TAKEOVER: &[&str] = &["eqoa.windows.takeover", "eqoa.windows.session", "eqoa.events.on"];


fn mod_with(id: &str, replaces: &[&str]) -> Host {
    let host = Host::new().unwrap();
    let sess = crate::modhost::api::session(&host.lua);
    let mut s = sess.borrow_mut();
    s.addon = id.to_string();
    s.native_manifest = true;
    s.capabilities = Some(TAKEOVER.iter().map(|c| (*c).to_string()).collect());
    s.replaces = replaces.iter().map(|r| (*r).to_string()).collect();
    drop(s);
    host
}

fn names(id: &str) -> String {
    match id {
        "dialog_holder" => "Dialog Holder Window".into(),
        "turnin" => "Quest Turn-in Helper".into(),
        "third" => "Third Mod".into(),
        other => other.into(),
    }
}

const ASK: &str = "local ok, e = eqoa.windows.takeover('text_dialog', {scope = 'all'}); return ok, e and e.code, e and e.message";

fn ask(host: &Host) -> (bool, Option<String>, Option<String>) {
    host.lua.load(ASK).eval::<(Option<bool>, Option<String>, Option<String>)>().map(|(ok, code, msg)| (ok == Some(true), code, msg)).unwrap()
}

/// The two mods: the first holds the Dialog window, the second is refused.
fn two_mods() -> (Host, Host) {
    let holder = mod_with("dialog_holder", &["text_dialog"]);
    let rival = mod_with("turnin", &["text_dialog"]);
    assert!(ask(&holder).0);
    let (ok, code, msg) = ask(&rival);
    assert!(!ok && code.as_deref() == Some("busy"));
    // the result a mod gets is what it always was, byte for byte
    assert_eq!(msg.as_deref(), Some("text_dialog window is already taken over by 'dialog_holder'"));
    (holder, rival)
}





#[test]
fn every_window_a_mod_can_hold_has_a_name_in_the_message() {
    for kind in TakeoverKind::ALL_KINDS {
        let name = wc::window_name(kind);
        assert!(name.ends_with(" window") && name.len() > " window".len(), "{kind:?}: {name}");
        assert!(crate::modhost::api::window_kinds::title(kind.name()).is_some(), "{kind:?} has a game title");
        assert!(!name.contains('_'), "{name}");
    }
    assert_eq!(wc::window_name(TakeoverKind::TextDialog), "Dialog window");
    assert_eq!(wc::window_name(TakeoverKind::Loot), "Loot window");
}





fn draw_frame(context: &mut dear_imgui_rs::Context) -> bool {
    wc::begin_frame();
    let ui = context.frame();
    let open_manager = wc::draw(ui, &names);
    drop(context.render_legacy());
    open_manager
}





