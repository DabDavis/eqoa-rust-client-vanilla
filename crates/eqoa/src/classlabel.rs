//! A class a server has and the game does not (the owner, 2026-11-28: the
//! Totemcaller). go-eqoa-server keeps such classes in a table of its own, and on
//! the wire each passes as a class of the game's (`net::classlabel`): what it
//! wears, its icon, the game's tables are that class's on every client, and
//! nothing here changes them. What this client does change is the word: the
//! server tells it, by character name, who reads differently and what their
//! class's words are, and every place that shows a named character's class asks
//! here first ([`long`], [`short`]). A name not on the list shows the game's
//! word, and a server that sends no list is the game as it was.
//!
//! One list a program, a thread's own (tests running at once never see each
//! other's). Unlike the race labels it is not emptied at a world entry: the
//! server sends it before the world (character select shows it) and again at
//! each world entry.

use net::classlabel::Labels;
use std::cell::RefCell;

thread_local! {
    static LABELS: RefCell<Labels> = RefCell::default();
}

/// The list the server sent, whole: the last one standing.
pub fn set(labels: Labels) {
    LABELS.with_borrow_mut(|l| *l = labels);
}

/// The session's new list, if it brought one: taken (the pregame's and the
/// world's pump).
pub fn take_from(s: &mut net::session::Session) {
    if let Some(l) = s.class_labels.take() {
        set(l);
    }
}

/// No list.
pub fn clear() {
    set(Labels::new());
}

/// The class line's word for the character of this name, if it reads differently.
pub fn long(name: &str) -> Option<String> {
    LABELS.with_borrow(|l| l.get(name).map(|x| x.long.clone()))
}

/// The short columns' word for the character of this name, if it reads differently.
pub fn short(name: &str) -> Option<String> {
    LABELS.with_borrow(|l| l.get(name).map(|x| x.short.clone()))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// `(class, short, names)`s the list on this test's thread: the Totemcaller's
    /// id and wire class.
    pub(crate) fn given(classes: &[(&str, &str, &[&str])]) {
        let mut l = Labels::new();
        for (long, short, names) in classes {
            let label = std::rc::Rc::new(net::classlabel::Label { id: 15, wire: 8, long: (*long).into(), short: (*short).into() });
            for n in *names {
                l.insert((*n).into(), label.clone());
            }
        }
        set(l);
    }

    /// Each name its class's words; a name not on the list has none; a later
    /// list replaces the whole.
    #[test]
    fn the_list_names_who_reads_differently() {
        clear();
        assert_eq!(long("Totemguy"), None, "the control: no list");
        given(&[("Totemcaller", "TOT", &["Totemguy"])]);
        assert_eq!((long("Totemguy").as_deref(), short("Totemguy").as_deref()), (Some("Totemcaller"), Some("TOT")));
        assert_eq!(long("totemguy"), None, "as the server spells it");
        given(&[]);
        assert_eq!(long("Totemguy"), None, "the whole list replaced");
    }
}
