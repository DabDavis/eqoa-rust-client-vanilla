//! Which device this client is on, told to a server that asks (0x7E6A,
//! `net::session::OP_DEVICE`), so that the players of one house are not
//! counted as one player's windows (jibrish, 2027-01-01: "we have MANY people
//! connecting from the same IP, devices is critical").
//!
//! It is 16 random bytes, made the first time a server asks and kept after:
//! natively `device.txt` in the config directory, in a page the origin's
//! localStorage ([`PAGE_KEY`]), as 32 hex digits. They are random and nothing
//! else: nothing of the computer, its parts, its files or its player is read
//! for them. Every window of the client on one computer says the same, as they
//! share the config directory (a browser's pages its storage). Whoever deletes
//! it has a new one the next time. Where it cannot be kept (no config
//! directory, a browser that keeps nothing) none is said: a new one each login
//! would tell the server nothing true.

/// The length of a device's id.
pub const BYTES: usize = net::session::DEVICE_BYTES;
/// In a page, where it is kept.
#[cfg(target_arch = "wasm32")]
pub const PAGE_KEY: &str = "eqoa.device";

/// The id as it is kept.
fn to_text(id: &[u8; BYTES]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// A kept id, None when it does not read: cut short, or not ours.
fn from_text(s: &str) -> Option<[u8; BYTES]> {
    let s = s.trim();
    if s.len() != BYTES * 2 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut id = [0; BYTES];
    for (i, b) in id.iter_mut().enumerate() {
        *b = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).ok()?;
    }
    Some(id)
}

/// This device's id, made now if it has none; None where it cannot be kept.
#[cfg(not(target_arch = "wasm32"))]
pub fn id() -> Option<[u8; BYTES]> {
    id_in(&crate::settings::config_dir()?)
}

/// The id kept in `d`. Two windows that start at once agree: only one of them
/// makes the file (`create_new`), and the other reads what that one wrote,
/// waiting a moment for it.
#[cfg(not(target_arch = "wasm32"))]
fn id_in(d: &std::path::Path) -> Option<[u8; BYTES]> {
    use std::io::Write;
    let path = d.join("device.txt");
    for _ in 0..2 {
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut f) => {
                let id = random();
                if f.write_all(to_text(&id).as_bytes()).is_ok() {
                    return Some(id);
                }
                drop(f);
                let _ = std::fs::remove_file(&path);
                return None;
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                std::fs::create_dir_all(d).ok()?;
            }
            Err(_) => {
                for _ in 0..10 {
                    if let Some(id) = std::fs::read_to_string(&path).ok().as_deref().and_then(from_text) {
                        return Some(id);
                    }
                    std::thread::sleep(std::time::Duration::from_millis(5));
                }
                // one that does not read (a write cut short): made again
                std::fs::remove_file(&path).ok()?;
            }
        }
    }
    None
}

/// Random bytes: the standard library's hash keys, which the system's random
/// source gives.
#[cfg(not(target_arch = "wasm32"))]
fn random() -> [u8; BYTES] {
    use std::hash::{BuildHasher, Hasher};
    let mut id = [0; BYTES];
    for part in id.chunks_mut(8) {
        let n = std::collections::hash_map::RandomState::new().build_hasher().finish();
        part.copy_from_slice(&n.to_le_bytes()[..part.len()]);
    }
    id
}

/// This browser's id, made now if it has none; None where it keeps nothing.
#[cfg(target_arch = "wasm32")]
pub fn id() -> Option<[u8; BYTES]> {
    let window = web_sys::window()?;
    let store = window.local_storage().ok().flatten()?;
    let kept = || store.get_item(PAGE_KEY).ok().flatten().as_deref().and_then(from_text);
    if let Some(id) = kept() {
        return Some(id);
    }
    let mut id = [0; BYTES];
    window.crypto().ok()?.get_random_values_with_u8_array(&mut id).ok()?;
    store.set_item(PAGE_KEY, &to_text(&id)).ok()?;
    kept() // as kept: another page's, if it came between
}

/// The server asked: it is told, when there is an id to tell.
pub fn answer(session: &mut net::session::Session) {
    if let Some(id) = id() {
        session.send_device(&id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The id reads back as written; what was cut short or is no id is none.
    #[test]
    fn device_text() {
        let id = random();
        assert_eq!(from_text(&to_text(&id)), Some(id));
        assert_eq!(from_text(&format!("{}\n", to_text(&id))), Some(id));
        for bad in ["", "00", &"g".repeat(32), &"é".repeat(16), &"0".repeat(33)] {
            assert_eq!(from_text(bad), None, "{bad}");
        }
    }

    /// Made once and kept; another folder has another; one that does not read
    /// is made again.
    #[test]
    fn device_kept() {
        let d = std::env::temp_dir().join(format!("eqoa-device-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (a, b) = (d.join("a"), d.join("b"));
        let id = id_in(&a).unwrap();
        assert_ne!(id, [0; BYTES]);
        assert_eq!(id_in(&a), Some(id));
        assert_ne!(id_in(&b), Some(id));
        std::fs::write(a.join("device.txt"), "1234").unwrap();
        let again = id_in(&a).unwrap();
        assert_ne!(again, id);
        assert_eq!(id_in(&a), Some(again));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Windows that start at once all say the same.
    #[test]
    fn device_windows_agree() {
        let d = std::env::temp_dir().join(format!("eqoa-devices-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let ids: Vec<_> = (0..8)
            .map(|_| {
                let d = d.clone();
                std::thread::spawn(move || id_in(&d))
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|t| t.join().unwrap())
            .collect();
        assert!(ids[0].is_some() && ids.iter().all(|i| *i == ids[0]), "{ids:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
