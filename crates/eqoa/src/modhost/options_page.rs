//! The mod host's page on the Extended options menu: "Mods & Addons", the active mods' toggle rows and the
//! Addon Manager row. It has the five functions the options menu calls on its outside child (`extra`): `pages`, `items`,
//! `change`, `activate` and `value_text`. The saved settings' child has the other four (`saved.rs`: `write`, `parse`,
//! `migrate_defaults` and `reset_test_client`).
//!
//! The file is attached as a child of `options` (it names the options' own items by `crate::options::` paths,
//! which a descendant may use whatever its depth). A build with rows of its own attaches this file one level
//! lower, as a child of its own page, and reuses the assembly here (`categories`, `dynamic_tables`, `rows`) with
//! its rows passed in; the host's own page is then not used.
use crate::options::{CATEGORIES, Category, EXTENDED_ITEMS, FOLDER_MOST, Note, pages_fit, same};
use crate::settings::ClientOptions;
use vi::ui::{Vui, wide};

/// `upstream`'s categories, then `page` as one more: `M` categories in all.
pub(crate) const fn categories<const M: usize>(upstream: &[Category], page: Category) -> [Category; M] {
    let n = upstream.len();
    assert!(M == n + 1);
    let mut all = [page; M];
    let mut i = 0;
    while i < n {
        all[i] = upstream[i];
        i += 1;
    }
    all
}

/// The folder of the first menu the host's own page is listed in: a folder of its own, as upstream's ten
/// (`FOLDER_MOST`) are all taken and each folder's pages come together.
pub(crate) const F_HOST: &[&str] = &["Mods & Addons"];

/// Whether the pages after upstream's first `base` (which `folders_fit(CATEGORIES)` checks) are all in
/// `folder`, a folder no upstream page has, each with a name of its own, and fit its menu (`FOLDER_MOST`).
pub(crate) const fn folder_fits(cats: &[Category], base: usize, folder: &[&str]) -> bool {
    if cats.len() <= base || cats.len() - base > FOLDER_MOST {
        return false;
    }
    let mut i = base;
    while i < cats.len() {
        if cats[i].folder.len() != 1 || !same(cats[i].folder[0], folder[0]) {
            return false;
        }
        let mut j = 0;
        while j < i {
            if same(cats[j].name, cats[i].name) || (j < base && same(cats[j].folder[0], folder[0])) {
                return false;
            }
            j += 1;
        }
        i += 1;
    }
    true
}

/// The game's own rows, then `own`: every row the menu registers.
pub(crate) fn rows(own: &'static [(i32, &'static str)]) -> impl Iterator<Item = &'static (i32, &'static str)> {
    EXTENDED_ITEMS.iter().chain(own.iter())
}

#[cfg(test)]
thread_local! { static PAGES_ON: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// Whether the page is in the menu: always in production. The options' own fixtures keep their game-only tables;
/// a test that walks the complete runtime menu opts in with `EnterPages`.
pub(crate) fn pages_on() -> bool {
    #[cfg(test)]
    return PAGES_ON.with(|on| on.get());
    #[cfg(not(test))]
    true
}

/// Test guard: the page is in the menu while it lives.
#[cfg(test)]
pub(crate) struct EnterPages;
#[cfg(test)]
impl EnterPages {
    pub(crate) fn enter() -> Self {
        PAGES_ON.with(|on| on.set(true));
        Self
    }
}
#[cfg(test)]
impl Drop for EnterPages {
    fn drop(&mut self) {
        PAGES_ON.with(|on| on.set(false));
    }
}

#[cfg(desktop)]
type Entry = (usize, Vec<(i32, String)>, &'static [Category], &'static [(i32, &'static str)]);
#[cfg(desktop)]
thread_local! {
    static CACHE: std::cell::RefCell<Vec<Entry>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// The tables with the active mods' toggle rows in them. `pages` is the build's pages with its own last, `items`
/// its rows; the first `dynamic` rows of that last page and the last `dynamic` of `items` are the toggles' places
/// (the defaults), and the active mods' rows take them. When the active rows are the defaults the tables are
/// returned as given. Each distinct set of active rows is built once and kept for the run: the tables are
/// `'static`, so the boxes are leaked on purpose.
#[cfg(desktop)]
pub(crate) fn dynamic_tables(
    pages: &'static [Category],
    items: &'static [(i32, &'static str)],
    dynamic: usize,
) -> (&'static [Category], &'static [(i32, &'static str)]) {
    let active = crate::modhost::ui::toggles::active_mod_items();
    let own = pages.len() - 1;
    let is_default = active.len() == dynamic
        && active
            .iter()
            .zip(&items[items.len() - dynamic..])
            .all(|((id, l), (def_id, def_l))| id == def_id && l == def_l);
    if is_default {
        return (pages, items);
    }
    let key = pages.as_ptr() as usize;
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((_, _, pages, items)) = cache.iter().find(|(k, a, _, _)| *k == key && *a == active) {
            return (*pages, *items);
        }
        let mut pages_vec = pages.to_vec();
        // the toggle rows the active mods offer, then the page's other rows
        let page: Vec<i32> = active.iter().map(|(id, _)| *id).chain(pages[own].items[dynamic..].iter().copied()).collect();
        pages_vec[own].items = Box::leak(page.into_boxed_slice());
        let pages_slice: &'static [Category] = Box::leak(pages_vec.into_boxed_slice());
        let mut items_vec = items[..items.len() - dynamic].to_vec();
        for (id, label) in &active {
            let leaked_label: &'static str = Box::leak(label.clone().into_boxed_str());
            items_vec.push((*id, leaked_label));
        }
        let items_slice: &'static [(i32, &'static str)] = Box::leak(items_vec.into_boxed_slice());
        cache.push((key, active, pages_slice, items_slice));
        (pages_slice, items_slice)
    })
}

/// A toggle row's step (left or right): the active mod's toggle flips. An action row (the Addon Manager, a
/// build's own) acts on ✕ (`activate`), not on a step.
pub(crate) fn change(_c: &mut ClientOptions, _item: i32) -> bool {
    #[cfg(desktop)]
    {
        if crate::modhost::ui::toggles::is_button(_item) {
            return false;
        }
        if _item >= crate::modhost::ui::toggles::MOD_OPTION_BASE {
            return crate::modhost::ui::toggles::toggle_by_item(_item);
        }
    }
    false
}

/// A row of the host's acted on (✕): true when it was one of these.
pub(crate) fn activate(_item: i32) -> bool {
    #[cfg(desktop)]
    if crate::modhost::ui::toggles::activate_button(_item) {
        return true;
    }
    crate::modhost::option_rows::activate(_item)
}

/// What a row of the host's shows at its right, none for any other row.
pub(crate) fn value_text(_vui: &Vui, _item: i32, _c: &ClientOptions) -> Option<Vec<u16>> {
    #[cfg(desktop)]
    {
        if crate::modhost::ui::toggles::is_button(_item) {
            return Some(wide("Open"));
        }
        if let Some(text) = crate::modhost::option_rows::value_text(_item) {
            return Some(wide(text));
        }
        if _item >= crate::modhost::ui::toggles::MOD_OPTION_BASE {
            let on_off = |on| wide(_vui.words.get(if on { 551 } else { 552 }, _vui.language));
            return crate::modhost::ui::toggles::value_by_item(_item).map(on_off);
        }
    }
    #[cfg(not(desktop))]
    let _ = wide;
    None
}

// ---- the host's own page, for a build that has no rows of its own (`options.rs` attaches this file) ----

/// The host's rows alone, ahead of the active mods' toggle rows.
const OWN: &[(i32, &str)] = crate::modhost::option_rows::ROWS;
#[cfg(desktop)]
const CATEGORY: Category = Category { name: "Mods & Addons", items: crate::modhost::option_rows::IDS, note: Note::None, folder: F_HOST };
#[cfg(desktop)]
const PAGES: [Category; CATEGORIES.len() + 1] = categories(CATEGORIES, CATEGORY);
#[cfg(desktop)]
const _: () = assert!(pages_fit(&PAGES));
#[cfg(desktop)]
const _: () = assert!(folder_fits(&PAGES, CATEGORIES.len(), F_HOST));

/// The menu's categories: upstream's and the host's page.
#[allow(dead_code)]
pub(crate) fn pages() -> &'static [Category] {
    #[cfg(desktop)]
    if pages_on() {
        return dynamic_tables(&PAGES, OWN, 0).0;
    }
    CATEGORIES
}

/// The registered rows: the game's and the host's.
#[allow(dead_code)]
pub(crate) fn items() -> impl Iterator<Item = &'static (i32, &'static str)> {
    #[cfg(desktop)]
    let own = dynamic_tables(&PAGES, OWN, 0).1;
    #[cfg(not(desktop))]
    let own = OWN;
    rows(own)
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn page(items: &'static [i32]) -> Category {
        Category { name: "Test", items, note: Note::None, folder: F_HOST }
    }

    /// The assembly keeps upstream's categories in order and puts the build's page last. Control: a page that
    /// is not appended (the same count of categories, so the assert holds) is not last.
    #[test]
    fn the_page_is_appended_after_the_games_categories() {
        const IDS: &[i32] = &[1053];
        let all: [Category; CATEGORIES.len() + 1] = categories(CATEGORIES, page(IDS));
        assert!(all[..CATEGORIES.len()].iter().zip(CATEGORIES).all(|(a, b)| a.name == b.name && a.items == b.items));
        assert_eq!(all[CATEGORIES.len()].items, IDS);
        assert_ne!(all[0].items, IDS, "control: the first is upstream's, not the page");
    }

    /// Both menus' fit checks hold with the page added, and the page's rows are not game rows.
    #[test]
    fn the_hosts_page_fits_and_its_rows_are_outside_the_games() {
        let mut cats = CATEGORIES.to_vec();
        cats.push(page(crate::modhost::option_rows::IDS));
        assert!(pages_fit(&cats));
        assert!(folder_fits(&cats, CATEGORIES.len(), F_HOST));
        assert!(!folder_fits(&CATEGORIES.to_vec(), CATEGORIES.len(), F_HOST), "control: no page appended");
        assert!(!rows(&[]).any(|&(i, _)| crate::modhost::option_rows::IDS.contains(&i)), "control: the game has none of them");
        assert_eq!(rows(crate::modhost::option_rows::ROWS).count(), rows(&[]).count() + crate::modhost::option_rows::ROWS.len());
    }

    /// The page is off for the options' own fixtures, and on while a test opts in. `pages()` is the host's
    /// page last on desktop and upstream's categories alone elsewhere.
    #[test]
    fn the_page_is_in_the_menu_only_while_a_test_opts_in() {
        assert_eq!(pages().len(), CATEGORIES.len());
        let _guard = EnterPages::enter();
        #[cfg(desktop)]
        assert!(pages().len() >= CATEGORIES.len() + 1);
        #[cfg(not(desktop))]
        assert_eq!(pages().len(), CATEGORIES.len());
    }

    /// The Addon Manager row acts on ✕ and not on a step; an unknown row does nothing.
    #[cfg(desktop)]
    #[test]
    fn the_addon_manager_row_acts_on_the_button_only() {
        let mut c = ClientOptions::default();
        crate::modhost::take_open_request();
        assert!(!change(&mut c, 1053));
        assert!(!crate::modhost::take_open_request());
        assert!(activate(1053));
        assert!(crate::modhost::take_open_request());
        assert!(!activate(9999));
        assert!(!change(&mut c, 9999));
    }
}
