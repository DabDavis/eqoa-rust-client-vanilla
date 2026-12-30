//! A language's file, `<code>.eqlang`: the interface's strings and the game's
//! text in one, as a player downloads it (`tools/pack_bin.py` in the language
//! lab writes it, and describes it byte by byte):
//!
//!   "EQOALANG", the format's version (u16), the code (its length, a byte)
//!   how many w, u and g entries, the text's length (u32 each), a check (u64)
//!   the w entries' rows (u16) and keys, the g entries' keys (48 bits: `pack::key`)
//!   the text, LZMA (`lzma`): the translations, each ended by a NUL
//!
//! Anything that is not a whole file of this format is an error, never a
//! panic: the client says so and plays in English.

use crate::pack::{Game, HASH, Pack, hash_on};
use crate::{lzma, pack};

/// The format this client reads. A file of another is not read, and
/// `languages.txt` names each file's, so none is downloaded.
pub const FORMAT: u16 = 1;

const MAGIC: &[u8; 8] = b"EQOALANG";
/// More text than any language has: a head that asks for more is no head.
const MOST_TEXT: usize = 64 << 20;

/// Why a file is not a language's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Bad {
    /// not such a file at all
    Other,
    /// of another format than this client's
    Format(u16),
    /// cut off, or changed since it was made
    Spoiled,
}

impl std::fmt::Display for Bad {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Bad::Other => write!(f, "not a language file"),
            Bad::Format(v) => write!(f, "a language file of format {v}, where this client reads {FORMAT}"),
            Bad::Spoiled => write!(f, "cut off or spoiled"),
        }
    }
}

/// The format of the file that starts with `b`; None when it is no such file.
pub fn format(b: &[u8]) -> Option<u16> {
    Some(number(b.strip_prefix(MAGIC)?.get(..2)?) as u16)
}

/// The bytes of a file, taken from its front.
struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], Bad> {
        let (a, b) = self.0.split_at_checked(n).ok_or(Bad::Spoiled)?;
        self.0 = b;
        Ok(a)
    }

    fn number(&mut self, n: usize) -> Result<u64, Bad> {
        Ok(number(self.take(n)?))
    }

    fn size(&mut self) -> Result<usize, Bad> {
        Ok(self.number(4)? as usize)
    }
}

fn number(b: &[u8]) -> u64 {
    b.iter().rev().fold(0, |n, &b| n << 8 | b as u64)
}

/// A file read: the code of its language, and its entries.
pub fn read(file: &[u8]) -> Result<(String, Pack), Bad> {
    let mut b = Bytes(file);
    if b.take(8).ok() != Some(MAGIC) {
        return Err(Bad::Other);
    }
    let format = b.number(2)? as u16;
    if format != FORMAT {
        return Err(Bad::Format(format));
    }
    let head = b.0;
    let n = b.take(1)?[0] as usize;
    let code = String::from_utf8(b.take(n)?.to_vec()).map_err(|_| Bad::Spoiled)?;
    let (words, own, game, size) = (b.size()?, b.size()?, b.size()?, b.size()?);
    let head = &head[..1 + n + 16];
    let check = b.number(8)?;
    if size > MOST_TEXT || [words, own, game].iter().any(|&n| n > size) {
        return Err(Bad::Spoiled);
    }
    let keys = b.0;
    let rows = b.take(2 * words)?;
    let word_keys = b.take(6 * words)?;
    let game_keys = b.take(6 * game)?;
    let keys = &keys[..8 * words + 6 * game];
    let props = b.take(5)?[0];
    let text = lzma::unpack(props, b.0, size).ok_or(Bad::Spoiled)?;
    if hash_on(hash_on(hash_on(HASH, head), keys), &text) != check {
        return Err(Bad::Spoiled);
    }
    let text = String::from_utf8(text).map_err(|_| Bad::Spoiled)?;
    let mut at = 0;
    let mut next = || -> Result<&str, Bad> {
        let t = &text[at..];
        let t = &t[..t.find('\0').ok_or(Bad::Spoiled)?];
        at += t.len() + 1;
        Ok(t)
    };
    let mut w = Vec::with_capacity(words);
    for (row, key) in rows.chunks_exact(2).zip(word_keys.chunks_exact(6)) {
        w.push((number(row) as i32, number(key), next()?.to_string()));
    }
    let mut u = Vec::with_capacity(own);
    for _ in 0..own {
        u.push((next()?.to_string(), next()?.to_string()));
    }
    let game = Game::new(game_keys.chunks_exact(6).map(number), text[at..].to_string()).ok_or(Bad::Spoiled)?;
    Ok((code, Pack::of(w, u, game)))
}

/// A file made of a pack's text (`pack`'s lines), for a test: read as a
/// player's is, but hardly smaller than its text.
#[doc(hidden)]
pub fn write(code: &str, text: &str) -> Vec<u8> {
    let (mut w, mut u, mut g, mut s) = (Vec::new(), Vec::new(), Vec::new(), String::new());
    for e in pack::entries(text) {
        match e {
            pack::Entry::Word(row, key, to) => w.push((row, key, to)),
            pack::Entry::Own(en, to) => u.push((en, to)),
            pack::Entry::Game(key, to) => g.push((to, key)),
            pack::Entry::Server(en, to) => s += &pack::server_entry(&en, &to),
        }
    }
    if !s.is_empty() {
        g.push((s, pack::key(pack::SERVER_PATTERNS)));
    }
    g.sort();
    let mut head = vec![code.len() as u8];
    head.extend(code.as_bytes());
    let mut keys: Vec<u8> = w.iter().flat_map(|(row, ..)| (*row as u16).to_le_bytes()).collect();
    keys.extend(w.iter().map(|w| w.1).chain(g.iter().map(|g| g.1)).flat_map(|k| k.to_le_bytes().into_iter().take(6)));
    let said: Vec<&str> = w.iter().map(|w| &*w.2).chain(u.iter().flat_map(|(en, to)| [&**en, &**to])).chain(g.iter().map(|g| &*g.0)).collect();
    let said: String = said.iter().map(|s| format!("{s}\0")).collect();
    for n in [w.len(), u.len(), g.len(), said.len()] {
        head.extend((n as u32).to_le_bytes());
    }
    let check = hash_on(hash_on(hash_on(HASH, &head), &keys), said.as_bytes());
    let props = [0, 0, 0, 0x80, 0];
    [&MAGIC[..], &FORMAT.to_le_bytes(), &head, &check.to_le_bytes(), &keys, &props, &lzma::pack(said.as_bytes())].concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "w\t2\taf63dc4c8601ec8c\tun\\na\nu\tTarget: {}\tObjetivo: {}\nu\tBank\tBanco\nu\tNothing\t\ng\tcbf29ce484222325\tvac\u{ed}o\ng\taf63dc4c8601ec8c\tuna\n";

    #[test]
    fn a_file_there_and_back() {
        let (code, p) = read(&write("xx", TEXT)).unwrap();
        assert_eq!(code, "xx");
        assert_eq!((p.word(2, "a"), p.word(2, "b"), p.word(3, "a")), (Some("un\na"), None, None));
        assert_eq!((p.exact("Bank"), p.exact("Nothing"), p.exact("bank")), (Some("Banco"), Some(""), None));
        assert_eq!(p.text("Target: Bank", "", &|_| false, false).as_deref(), Some("Objetivo: Banco"));
        assert_eq!((p.game("a", "", &|_| false), p.game("", "", &|_| false), p.game("b", "", &|_| false)), (Some("una".into()), Some("vac\u{ed}o".into()), None));
        let text: Vec<char> = Pack::parse(TEXT).characters().into_iter().collect();
        assert_eq!(p.characters().into_iter().collect::<Vec<_>>(), text, "as the text it was made of reads");
        assert_eq!(read(&write("", "")).unwrap().0, "", "nothing in it is still a file");
    }

    /// Cut anywhere, or any one byte changed: an error that names what is
    /// wrong. The control: the file as it was.
    #[test]
    fn a_spoiled_file_is_no_pack() {
        let f = write("xx", TEXT);
        assert!(read(&f).is_ok());
        for n in 0..f.len() {
            // (the stream's last bytes may say nothing the text needs)
            match read(&f[..n]) {
                Err(e) => assert_eq!(e, if n < 8 { Bad::Other } else { Bad::Spoiled }, "{n}"),
                Ok(_) => assert!(n + 5 > f.len(), "cut at {n} of {}", f.len()),
            }
        }
        // what no text comes of: the dictionary's size, the stream's last bytes
        let stream = 8 + 2 + 3 + 16 + 8 + 8 + 12 + 5;
        assert!(f.len() > stream + 50);
        for i in 0..f.len() {
            for x in [1, 0x80, 0xff] {
                let mut g = f.clone();
                g[i] ^= x;
                match read(&g) {
                    Ok(_) => assert!((stream - 4..stream).contains(&i) || i + 5 >= f.len(), "byte {i} of {} changed unseen", f.len()),
                    Err(e) => assert!(match i {
                        0..8 => e == Bad::Other,
                        8..10 => matches!(e, Bad::Format(_)),
                        _ => e == Bad::Spoiled,
                    }, "{i}: {e}"),
                }
            }
        }
        assert_eq!(read(b"<!DOCTYPE html>").err(), Some(Bad::Other));
        let mut newer = f.clone();
        newer[8] = 2;
        assert_eq!(read(&newer).err(), Some(Bad::Format(2)));
        assert!(Bad::Format(2).to_string().contains("format 2"));
        // a head that asks for more than there could be
        let mut huge = f;
        huge[13 + 12..13 + 16].fill(0xff);
        assert_eq!(read(&huge).err(), Some(Bad::Spoiled));
    }

    /// The files `pack.py` made in a checkout of jibrish-language-packs
    /// (`$EQOA_LANG_REPO`: its dist/) hold what the text they were made of does,
    /// entry by entry; how long each takes is printed.
    #[test]
    fn the_tools_files() {
        let Some(dir) = std::env::var_os("EQOA_LANG_REPO").map(std::path::PathBuf::from) else {
            eprintln!("SKIP: no EQOA_LANG_REPO");
            return;
        };
        let list = std::fs::read_to_string(dir.join("dist/languages.txt")).unwrap();
        let mut n = 0;
        for l in list.lines().filter(|l| !l.starts_with('#')) {
            let f: Vec<&str> = l.splitn(6, ' ').collect();
            assert_eq!(crate::language(f[0]).unwrap().name, f[5]);
            let b = std::fs::read(dir.join("dist").join(f[1])).unwrap();
            assert_eq!(b.len().to_string(), f[2]);
            let t = std::time::Instant::now();
            let (code, p) = read(&b).unwrap();
            eprintln!("{code}: {} bytes read in {:.1} ms", b.len(), t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(code, f[0]);
            let part = |name: &str| std::fs::read_to_string(dir.join(&code).join(name)).unwrap();
            let text = part("interface.txt") + &part("game.txt");
            let sent = p.game.get(pack::key(pack::SERVER_PATTERNS));
            let (mut seen, mut owns, mut own) = (sent.is_some() as usize, 0, std::collections::HashSet::new());
            for e in pack::entries(&text) {
                seen += 1;
                match e {
                    pack::Entry::Word(row, key, to) => assert_eq!(p.words.get(&row), Some(&(key, to))),
                    pack::Entry::Game(key, to) => assert_eq!(p.game.get(key), Some(&*to)),
                    // (all of them in the one)
                    pack::Entry::Server(en, to) => {
                        seen -= 1;
                        assert!(sent.unwrap().contains(&pack::server_entry(&en, &to)));
                    }
                    // (the first of two; one with holes or left out is no `exact`)
                    pack::Entry::Own(en, to) => {
                        owns += 1;
                        if own.insert(en.clone()) && let Some(t) = p.exact(&en).or(p.form(&en)) {
                            assert_eq!(t, to);
                        }
                    }
                }
            }
            assert_eq!(p.words.len() + p.game.len() + owns, seen, "no entry more, none lost");
            assert!(p.game.get(pack::key("no line of the server's")).is_none());
            n += 1;
        }
        assert!(n > 0);
    }
}
