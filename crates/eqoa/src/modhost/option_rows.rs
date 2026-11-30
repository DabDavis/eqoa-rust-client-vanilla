//! The mod host's own rows on the options menu (the Mods & Addons ones), listed apart from the build's: the
//! menu is made by joining the two lists (`options.rs`). A build with no rows of its own still has these.

/// The host's rows, in menu order: id and label.
pub(crate) const ROWS: &[(i32, &str)] = &[
    #[cfg(desktop)]
    (1053, "Addon Manager"),
];

/// The same rows' ids, for the page that lists them.
pub(crate) const IDS: &[i32] = &[
    #[cfg(desktop)]
    1053,
];

/// A row of the host's acted on (✕): true when it was one of these.
pub(crate) fn activate(_item: i32) -> bool {
    #[cfg(desktop)]
    if _item == 1053 {
        crate::modhost::request_open();
        return true;
    }
    false
}

/// What a row of the host's shows at its right, none for any other row.
pub(crate) fn value_text(_item: i32) -> Option<&'static str> {
    #[cfg(desktop)]
    if _item == 1053 {
        return Some("Open");
    }
    None
}

/// `head`, then `middle`, then `tail`, as one array of `N` rows.
pub(crate) const fn join_rows<const N: usize>(head: &[(i32, &'static str)], middle: &[(i32, &'static str)], tail: &[(i32, &'static str)]) -> [(i32, &'static str); N] {
    assert!(head.len() + middle.len() + tail.len() == N);
    let mut all = [(0, ""); N];
    let mut n = 0;
    let mut i = 0;
    while i < head.len() {
        all[n] = head[i];
        n += 1;
        i += 1;
    }
    i = 0;
    while i < middle.len() {
        all[n] = middle[i];
        n += 1;
        i += 1;
    }
    i = 0;
    while i < tail.len() {
        all[n] = tail[i];
        n += 1;
        i += 1;
    }
    all
}

/// `head`, then `tail`, as one array of `N` ids.
pub(crate) const fn join_ids<const N: usize>(head: &[i32], tail: &[i32]) -> [i32; N] {
    assert!(head.len() + tail.len() == N);
    let mut all = [0; N];
    let mut n = 0;
    let mut i = 0;
    while i < head.len() {
        all[n] = head[i];
        n += 1;
        i += 1;
    }
    i = 0;
    while i < tail.len() {
        all[n] = tail[i];
        n += 1;
        i += 1;
    }
    all
}
