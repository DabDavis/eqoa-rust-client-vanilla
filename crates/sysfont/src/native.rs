//! The fonts installed on the machine, found by their files' names. A file
//! is anyone's: what it says is checked, and a face that fails is passed over.

use crate::shape::{Face, SS, Shape, Style};
use ab_glyph::{Font as _, FontRef, PxScale, VariableFont as _};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

/// The largest file read, the most entries looked at and how deep.
const MOST_BYTES: u64 = 160 << 20;
const MOST_ENTRIES: usize = 30_000;
const MOST_DEPTH: usize = 6;

/// A font's file, in small letters without its extension (a `*` at either end
/// stands for anything), and the family wanted of a collection.
type Named = (&'static str, &'static str);

const LETTERS: &[Named] = &[
    ("arial", "Arial"),
    ("segoeui", "Segoe UI"),
    ("tahoma", "Tahoma"),
    ("helvetica", "Helvetica"),
    ("roboto-regular", "Roboto"),
    ("liberationsans-regular", "Liberation Sans"),
    ("arimo*", "Arimo"),
    ("dejavusans", "DejaVu Sans"),
    ("notosans-regular", "Noto Sans"),
    ("notosans[*", "Noto Sans"),
    ("opensans-regular", "Open Sans"),
    ("ubuntu-r", "Ubuntu"),
    ("cantarell*", "Cantarell"),
    ("freesans", "FreeSans"),
    ("droidsans", "Droid Sans"),
    ("arial unicode", "Arial Unicode MS"),
];

const JAPANESE: &[Named] = &[
    ("yugothm", "Yu Gothic UI"),
    ("yugothr", "Yu Gothic UI"),
    ("meiryo", "Meiryo UI"),
    ("msgothic", "MS UI Gothic"),
    // Hiragino Sans, whose file's name is Japanese
    ("*w3", "Hiragino Sans"),
    ("notosanscjk*", "Noto Sans CJK JP"),
    ("notosansjp*", "Noto Sans JP"),
    ("sourcehansans*", "Source Han Sans"),
    ("ipaexg", "IPAexGothic"),
    ("ipag*", "IPAGothic"),
    ("takao*gothic", "TakaoGothic"),
    ("vl-gothic*", "VL Gothic"),
];

const KOREAN: &[Named] = &[
    ("malgun", "Malgun Gothic"),
    ("gulim", "Gulim"),
    ("applesdgothicneo", "Apple SD Gothic Neo"),
    ("applegothic", "AppleGothic"),
    ("notosanscjk*", "Noto Sans CJK KR"),
    ("notosanskr*", "Noto Sans KR"),
    ("sourcehansans*", "Source Han Sans K"),
    ("nanumgothic", "NanumGothic"),
    ("nanumbarungothic", "NanumBarunGothic"),
    ("undotum", "UnDotum"),
    ("baekmuk*", "Baekmuk Dotum"),
];

const CHINESE: &[Named] = &[
    ("msyh", "Microsoft YaHei UI"),
    ("simsun", "SimSun"),
    ("simhei", "SimHei"),
    ("pingfang", "PingFang SC"),
    ("hiragino sans gb", "Hiragino Sans GB"),
    ("stheiti light", "Heiti SC"),
    ("notosanscjk*", "Noto Sans CJK SC"),
    ("notosanssc*", "Noto Sans SC"),
    ("sourcehansans*", "Source Han Sans SC"),
    ("wqy-microhei", "WenQuanYi Micro Hei"),
    ("wqy-zenhei", "WenQuanYi Zen Hei"),
];

/// Tried after the language's own: anything with most of them.
const ANY: &[Named] = &[("arial unicode", "Arial Unicode MS"), ("droidsansfallback*", "Droid Sans Fallback"), ("*cjk*", ""), ("*unifont*", "Unifont")];

/// The faces to try, best first.
fn faces(lang: &str, style: Style) -> Vec<Named> {
    let own = match lang.get(..2).unwrap_or("") {
        "ja" => [JAPANESE, CHINESE, KOREAN],
        "ko" => [KOREAN, JAPANESE, CHINESE],
        _ => [CHINESE, JAPANESE, KOREAN],
    };
    let letters = if style == Style::Letter { LETTERS } else { &[] };
    letters.iter().chain(own.iter().copied().flatten()).chain(ANY).copied().collect()
}

/// Where this system keeps its fonts.
fn places() -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = Vec::new();
    let env = |k: &str| std::env::var_os(k).map(PathBuf::from);
    if cfg!(windows) {
        v.push(env("SystemRoot").unwrap_or_else(|| "C:/Windows".into()).join("Fonts"));
        v.extend(env("LOCALAPPDATA").map(|p| p.join("Microsoft/Windows/Fonts")));
    } else if cfg!(target_os = "macos") {
        v.extend(["/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
        v.extend(env("HOME").map(|p| p.join("Library/Fonts")));
    } else if cfg!(target_os = "android") {
        v.extend(["/system/fonts", "/product/fonts"].map(PathBuf::from));
    } else {
        v.extend(env("HOME").map(|p| p.join(".local/share/fonts")));
        v.extend(env("HOME").map(|p| p.join(".fonts")));
        // a Flatpak's host fonts and NixOS's last
        v.extend(["/usr/local/share/fonts", "/usr/share/fonts", "/run/host/fonts", "/run/current-system/sw/share/X11/fonts"].map(PathBuf::from));
    }
    v
}

/// Every font file under `places`, nearest first: its name as `Named` has it,
/// and its path.
fn files_in(places: Vec<PathBuf>) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let mut dirs: VecDeque<(PathBuf, usize)> = places.into_iter().map(|p| (p, 0)).collect();
    let mut seen = 0;
    while let Some((dir, depth)) = dirs.pop_front() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for e in entries.flatten() {
            seen += 1;
            if seen > MOST_ENTRIES {
                return found;
            }
            let path = e.path();
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if matches!(ext.as_str(), "ttf" | "ttc" | "otf" | "otc") {
                if let Some(stem) = path.file_stem() {
                    found.push((stem.to_string_lossy().to_lowercase(), path));
                }
            } else if depth < MOST_DEPTH && path.is_dir() {
                dirs.push_back((path, depth + 1));
            }
        }
    }
    found.sort();
    found
}

fn files() -> &'static [(String, PathBuf)] {
    static FILES: OnceLock<Vec<(String, PathBuf)>> = OnceLock::new();
    FILES.get_or_init(|| files_in(places()))
}

fn matches(pattern: &str, name: &str) -> bool {
    match (pattern.strip_prefix('*'), pattern.strip_suffix('*')) {
        (Some(p), Some(_)) => name.contains(p.trim_end_matches('*')),
        (Some(p), None) => name.ends_with(p),
        (None, Some(p)) => name.starts_with(p),
        (None, None) => match pattern.split_once('*') {
            Some((a, b)) => name.starts_with(a) && name.ends_with(b),
            None => name == pattern,
        },
    }
}

thread_local! {
    /// The files this thread has read, while it keeps them (`keep_files`).
    static KEPT: std::cell::RefCell<Option<Vec<(PathBuf, Rc<Vec<u8>>)>>> = const { std::cell::RefCell::new(None) };
}

/// While it lives the font files this thread reads stay read: a Chinese one is
/// 20 MB, and letters come a few at a time.
#[must_use]
pub struct Files(std::marker::PhantomData<*const ()>);

pub fn keep_files() -> Files {
    KEPT.with(|k| *k.borrow_mut() = Some(Vec::new()));
    Files(std::marker::PhantomData)
}

impl Drop for Files {
    fn drop(&mut self) {
        KEPT.with(|k| *k.borrow_mut() = None);
    }
}

fn read_kept(path: &Path) -> Option<Rc<Vec<u8>>> {
    let have = KEPT.with(|k| k.borrow().as_ref().and_then(|v| v.iter().find(|f| f.0 == path).map(|f| f.1.clone())));
    have.or_else(|| {
        let data = Rc::new(read(path)?);
        KEPT.with(|k| k.borrow_mut().as_mut().map(|v| v.push((path.to_path_buf(), data.clone()))));
        Some(data)
    })
}

fn read(path: &Path) -> Option<Vec<u8>> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MOST_BYTES {
        return None;
    }
    std::fs::read(path).ok()
}

/// The face of a file that is `family` in its plain weight, upright: how far
/// each is from that, the least first. None of the family, the nearest.
fn pick(data: &[u8], family: &str) -> Option<(u32, u32)> {
    let n = ttf_parser::fonts_in_collection(data).unwrap_or(1).min(64);
    (0..n)
        .filter_map(|i| {
            let f = ttf_parser::Face::parse(data, i).ok()?;
            let (mut same, mut like) = (false, false);
            for name in f.names().into_iter().filter(|n| matches!(n.name_id, 1 | 16)) {
                let name = name.to_string().unwrap_or_default();
                same |= name == family;
                like |= name.starts_with(family);
            }
            let mut far = if same { 0 } else if like { 10_000 } else { 20_000 };
            // a face that varies is set to the plain weight (`draw_file`)
            if !f.is_variable() {
                far += (f.weight().to_number() as u32).abs_diff(400);
            }
            far += if f.is_italic() { 5_000 } else { 0 } + (f.width().to_number() as u32).abs_diff(5) * 500;
            Some((far, i))
        })
        .min()
}

/// Each face on the machine for `lang`, best first, until `f` says enough.
pub fn each_face(lang: &str, style: Style, mut f: impl FnMut(&mut dyn Face) -> bool) {
    let mut tried: Vec<(&Path, u32)> = Vec::new();
    for (pattern, family) in faces(lang, style) {
        // of a family's files, the one in the plain weight
        let mut paths: Vec<&PathBuf> = files().iter().filter(|(n, _)| matches(pattern, n)).map(|(_, p)| p).collect();
        paths.sort_by_key(|p| {
            let n = p.to_string_lossy().to_lowercase();
            (["regular", "-vf", "variable", "[wght]", "medium"].iter().position(|w| n.contains(w)).unwrap_or(9), n.contains("serif") || n.contains("mono"))
        });
        for path in paths.into_iter().take(4) {
            let Some(data) = read_kept(path) else { continue };
            // the readers are safe code: a panic is all a bad file could do
            let done = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let Some((_, index)) = pick(&data, family) else { return false };
                if tried.contains(&(path, index)) {
                    return false;
                }
                tried.push((path, index));
                Drawn::new(&data, index).is_some_and(|mut d| f(&mut d))
            }));
            if done.unwrap_or(false) {
                return;
            }
        }
    }
}

struct Drawn<'a> {
    font: FontRef<'a>,
    /// `PxScale` for an em of one pixel.
    per_em: f32,
}

impl<'a> Drawn<'a> {
    fn new(data: &'a [u8], index: u32) -> Option<Self> {
        let mut font = FontRef::try_from_slice_and_index(data, index).ok()?;
        font.set_variation(b"wght", 400.0);
        let per_em = font.height_unscaled() / font.units_per_em()?;
        (per_em.is_finite() && per_em > 0.0).then_some(Drawn { font, per_em })
    }
}

impl Face for Drawn<'_> {
    fn draw(&mut self, chars: &[char], em: f32) -> Vec<Option<Shape>> {
        let scale = PxScale::from(em * self.per_em);
        let per_unit = scale.y / self.font.height_unscaled();
        chars
            .iter()
            .map(|&c| {
                let id = self.font.glyph_id(c);
                if id.0 == 0 {
                    return None;
                }
                // in no outline (a picture, or a kind not read here): passed over
                let o = self.font.outline_glyph(id.with_scale(scale))?;
                let b = o.px_bounds();
                // far past an em is no letter; NaN fails too
                let most = em * 3.0 + SS as f32;
                if !(b.min.x > -most && b.min.y > -most && b.max.x < most && b.max.y < most && b.width() >= 1.0 && b.height() >= 1.0) {
                    return None;
                }
                let (w, h) = (b.width() as usize, b.height() as usize);
                let mut ink = vec![0u8; w * h];
                o.draw(|x, y, v| {
                    if let Some(p) = ink.get_mut(y as usize * w + x as usize).filter(|_| (x as usize) < w) {
                        *p = (v.clamp(0.0, 1.0) * 255.0) as u8;
                    }
                });
                let advance = self.font.h_advance_unscaled(id) * per_unit;
                let advance = if advance.is_finite() { advance.clamp(0.0, most) } else { em };
                Some(Shape { left: b.min.x as i32, top: b.min.y as i32, w, h, ink, advance })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names() {
        for (p, n, yes) in [("arial", "arial", true), ("arial", "arialbd", false), ("noto*", "notosans", true), ("*w3", "hiragino w3", true), ("*cjk*", "notosanscjk-regular", true), ("takao*gothic", "takaopgothic", true), ("takao*gothic", "takaomincho", false)] {
            assert_eq!(matches(p, n), yes, "{p} {n}");
        }
    }

    /// A folder that is not there, and one of files that are no fonts.
    #[test]
    fn no_fonts() {
        let dir = std::env::temp_dir().join(format!("sysfont-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("a/b/Bad.TTF"), b"not a font").unwrap();
        std::fs::write(dir.join("a/readme.txt"), b"").unwrap();
        let found = files_in(vec![dir.clone(), dir.join("none")]);
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(found.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["bad"]);
    }

    /// Real fonts with bytes changed, or cut short: nothing drawn, or
    /// something, and never a panic.
    #[test]
    fn broken_fonts() {
        let mut tried = 0;
        for name in ["arial", "dejavusans", "roboto-regular", "simsunb", "yugothm", "notosanscjk-regular"] {
            let Some(whole) = files().iter().find(|f| f.0 == name).and_then(|f| read(&f.1)) else { continue };
            let mut rand = 1u32;
            let mut next = || {
                rand = rand.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                (rand >> 8) as usize
            };
            let n = whole.len();
            for round in 0..120 {
                let mut d = whole[..if round % 4 == 0 { next() % n } else { n }].to_vec();
                for k in 0..64.min(d.len()) {
                    // the tables' list and heads, and anywhere
                    let at = if k % 2 == 0 { next() % d.len().min(4096) } else { next() % d.len() };
                    // a few rounds leave the list itself alone
                    if round % 3 == 0 || at > 512 {
                        d[at] = next() as u8;
                    }
                }
                tried += 1;
                let Some((_, i)) = pick(&d, "Arial") else { continue };
                let Some(mut face) = Drawn::new(&d, i) else { continue };
                for em in [64.0, 256.0] {
                    let _ = face.draw(&['H', 'g', 'œ', 'Ж', '国', '设', '한', '\u{20000}'], em);
                }
            }
        }
        eprintln!("{tried} broken fonts tried");
    }
}
