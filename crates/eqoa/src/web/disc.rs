//! The player's disc image in a browser: a `File` the page hands over
//! (nothing is uploaded or downloaded), read a slice at a time. Reads there
//! are asynchronous, so a whole file is fetched before the game reads it, and
//! anything that walks the image synchronously (the ISO directory, a world
//! file's record headers) runs against an [`iso::Sparse`] cache that is
//! filled between attempts.

use iso::{Entry, Sparse};
use js_sys::Uint8Array;
use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use wasm_bindgen::JsValue;
use wasm_bindgen_futures::JsFuture;

pub struct WebDisc {
    file: web_sys::File,
    len: u64,
    pub entries: Vec<Entry>,
    /// What the synchronous walks have needed so far.
    pub sparse: Sparse,
}

fn err(e: JsValue) -> String {
    crate::discs::read_error(e.as_string().unwrap_or_else(|| format!("{e:?}")))
}

/// The most of a read that is in the page's own memory at once (`read_blob`).
const PIECE: u64 = 16 << 20;

/// `len` bytes at `off` of the image. The game's memory for them is taken first and
/// filled a piece at a time, so a large file (CHAR.ESF, 148 MB) is not also whole in
/// the page's memory while it is copied; a browser that refuses the memory is said so
/// (petition 7131: an allocation refused at world entry, which stopped the game with
/// no word but "unreachable").
pub(super) async fn read_blob(file: &web_sys::File, off: u64, len: usize) -> Result<Vec<u8>, String> {
    let end = (off + len as u64).min(file.size() as u64);
    let mut out = Vec::new();
    out.try_reserve_exact(end.saturating_sub(off) as usize).map_err(|_| {
        format!("the browser refused {} MB of memory: close other tabs, then reload the page", (end - off) >> 20)
    })?;
    let mut at = off;
    while at < end {
        let to = (at + PIECE).min(end);
        let blob = file.slice_with_f64_and_f64(at as f64, to as f64).map_err(err)?;
        let buf = JsFuture::from(blob.array_buffer()).await.map_err(err)?;
        let piece = Uint8Array::new(&buf);
        let start = out.len();
        out.resize(start + piece.length() as usize, 0);
        piece.copy_to(&mut out[start..]);
        at = to;
    }
    Ok(out)
}

/// A file's extent in the image, as `esf::ReadAt`, over the cache: a read
/// of bytes not fetched yet is `WouldBlock`.
struct Window<'a> {
    sparse: &'a mut Sparse,
    base: u64,
    len: u64,
}

impl esf::ReadAt for Window<'_> {
    fn len(&self) -> u64 {
        self.len
    }

    fn read_at(&mut self, off: u64, buf: &mut [u8]) -> std::io::Result<()> {
        if off + buf.len() as u64 > self.len {
            return Err(std::io::ErrorKind::UnexpectedEof.into());
        }
        iso::Source::read_at(self.sparse, self.base + off, buf)
    }
}

/// Zone reads finished and not yet handed over: (zone, its bytes).
type Done = Rc<RefCell<VecDeque<(usize, std::io::Result<Vec<u8>>)>>>;

/// A deferred world's zones (`stream::ZoneSource`): each read is a slice of
/// the image, finished on a later frame.
pub struct WebZones {
    file: web_sys::File,
    base: u64,
    done: Done,
}

impl crate::stream::ZoneSource for WebZones {
    fn request(&mut self, zi: usize, off: u64, len: usize) {
        let (file, done, at) = (self.file.clone(), self.done.clone(), self.base + off);
        wasm_bindgen_futures::spawn_local(async move {
            let r = read_blob(&file, at, len).await.map_err(std::io::Error::other);
            done.borrow_mut().push_back((zi, r));
        });
    }

    fn poll(&mut self) -> Option<(usize, std::io::Result<Vec<u8>>)> {
        self.done.borrow_mut().pop_front()
    }
}

impl WebDisc {
    pub async fn open(file: web_sys::File) -> Result<Self, String> {
        let len = file.size() as u64;
        let mut d = WebDisc { file, len, entries: Vec::new(), sparse: Sparse::new(len) };
        d.entries = d.drive(iso::list).await.map_err(|e| crate::discs::open_error(&e))?;
        Ok(d)
    }

    /// A file of the origin's private storage read as a disc of that one
    /// file, named `name`: a server's world built off the disc
    /// (`super::worlds`), its container opened and its zones read as a disc
    /// world's are.
    pub fn of_file(file: web_sys::File, name: &str) -> WebDisc {
        let len = file.size() as u64;
        let entries = vec![Entry { path: name.to_string(), lba: 0, size: len as u32 }];
        WebDisc { file, len, entries, sparse: Sparse::new(len) }
    }

    /// Another reader of the same image, with a cache of its own (a task
    /// that reads while others do).
    pub fn copy(&self) -> WebDisc {
        WebDisc { file: self.file.clone(), len: self.len, entries: self.entries.clone(), sparse: Sparse::new(self.len) }
    }

    /// The player's image (the music reads it as it plays, `bgm`).
    pub fn file(&self) -> web_sys::File {
        self.file.clone()
    }

    /// `len` bytes at `off` of the image.
    pub async fn read_at(&self, off: u64, len: usize) -> Result<Vec<u8>, String> {
        read_blob(&self.file, off, len).await
    }

    /// Runs `f` against a file's extent until it stops asking for bytes the
    /// cache lacks.
    async fn drive_window<T>(&mut self, e: &Entry, mut f: impl FnMut(&mut dyn esf::ReadAt) -> Result<T, esf::Error>) -> Result<T, String> {
        let (base, len) = (e.lba as u64 * iso::SECTOR, e.size as u64);
        loop {
            let r = f(&mut Window { sparse: &mut self.sparse, base, len });
            match r {
                Err(esf::Error::Io(x)) if x.kind() == std::io::ErrorKind::WouldBlock => {
                    for (off, n) in std::mem::take(&mut self.sparse.missing) {
                        let b = self.read_at(off, n as usize).await?;
                        self.sparse.fill(off, &b);
                    }
                }
                Err(x) => return Err(format!("{}: {x}", e.path)),
                Ok(v) => return Ok(v),
            }
        }
    }

    /// The directory of the resource file `e` (`esf::ResourceDir`: CHAR.ESF's
    /// table of its bodies), read as the synchronous walks are, against the
    /// cache: the file's header and its table's chunks are fetched, never its
    /// objects. None when the file has no directory to go by.
    pub async fn resource_dir(&mut self, e: &Entry) -> Result<Option<esf::ResourceDir>, String> {
        let (base, len) = (e.lba as u64 * iso::SECTOR, e.size as u64);
        loop {
            match esf::ResourceDir::read(&mut Window { sparse: &mut self.sparse, base, len }) {
                Ok(dir) => {
                    // what the walk fetched is not needed again
                    self.sparse = Sparse::new(self.len);
                    return Ok(Some(dir));
                }
                Err(esf::Error::Io(x)) if x.kind() == std::io::ErrorKind::WouldBlock => {
                    for (off, n) in std::mem::take(&mut self.sparse.missing) {
                        let b = self.read_at(off, n as usize).await?;
                        self.sparse.fill(off, &b);
                    }
                }
                Err(esf::Error::Io(x)) => return Err(format!("{}: {x}", e.path)),
                Err(_) => return Ok(None),
            }
        }
    }

    /// `len` bytes at `off` of the image, begun now: several begun together
    /// are read together (`read_blob` awaits one).
    pub fn start_read(&self, off: u64, len: usize) -> Result<JsFuture, String> {
        let end = (off + len as u64).min(self.len);
        let blob = self.file.slice_with_f64_and_f64(off as f64, end as f64).map_err(err)?;
        Ok(JsFuture::from(blob.array_buffer()))
    }

    /// A container off the disc: a world (an OBJF whose first record is
    /// 0x8000) with its zones left there (`Container::open_deferred`, as
    /// `stream::open_file` opens one natively), anything else whole.
    pub async fn container(&mut self, name: &str) -> Result<esf::Container, String> {
        let e = self.find(name).ok_or_else(|| format!("{name}: not on the disc"))?.clone();
        let len = self.len;
        self.container_at(name, &e).await.map_err(|why| crate::discs::cut_why(len, &e, why))
    }

    async fn container_at(&mut self, name: &str, e: &Entry) -> Result<esf::Container, String> {
        let world = self
            .drive_window(e, |w| {
                let mut h = [0u8; 24];
                if w.len() < 36 {
                    return Ok(false);
                }
                w.read_at(0, &mut h).map_err(esf::Error::Io)?;
                if &h[..4] != b"FJBO" {
                    return Ok(false);
                }
                let start = i64::from_le_bytes(h[16..24].try_into().unwrap());
                let mut r = [0u8; 2];
                if start < 0 || start as u64 + 2 > w.len() {
                    return Ok(false);
                }
                w.read_at(start as u64, &mut r).map_err(esf::Error::Io)?;
                Ok(u16::from_le_bytes(r) == 0x8000)
            })
            .await?;
        if !world {
            return esf::Container::open(self.read(name).await?).map_err(|x| format!("{name}: {x}"));
        }
        let c = self.drive_window(e, |w| esf::Container::open_deferred(w)).await?;
        // what the walk over the headers fetched is not needed again
        self.sparse = Sparse::new(self.len);
        Ok(c)
    }

    /// How a page reads a decoration's asset zone (`decorlights::set_asset_reader`):
    /// on a reader of its own, the world file's headers, then the zone's bytes,
    /// a frame or more later.
    pub fn asset_reader(&self) -> crate::decorlights::AssetReader {
        let (file, len, entries) = (self.file.clone(), self.len, self.entries.clone());
        Box::new(move |name, zone| {
            let out: crate::decorlights::ZoneBytes = Default::default();
            let mut d = WebDisc { file: file.clone(), len, entries: entries.clone(), sparse: Sparse::new(len) };
            let (o, name) = (out.clone(), name.to_string());
            wasm_bindgen_futures::spawn_local(async move {
                let r = async {
                    let c = d.container(&name).await?;
                    let zn = *c.zones().get(zone as usize).ok_or_else(|| format!("{name}: no zone {zone}"))?;
                    let (off, n) = c.node(zn).deferred.ok_or_else(|| format!("{name}: zone {zone} is not deferred"))?;
                    let base = d.find(&name).ok_or("the world left the disc")?.lba as u64 * iso::SECTOR;
                    d.read_at(base + off, n).await
                }
                .await;
                *o.borrow_mut() = Some(r);
            });
            out
        })
    }

    /// `stream::open_world` in a page (`stream::set_world_opener`): on a
    /// reader of its own, the world file opened with its zones left on the
    /// disc and the zones round the arrival read, as the first world was
    /// (`container`, `fill`).
    pub fn world_opener(&self) -> crate::stream::Opener {
        let (file, len, entries) = (self.file.clone(), self.len, self.entries.clone());
        Box::new(move |name, x, z| {
            let out: crate::stream::Arrival = Default::default();
            // off the disc of the art drawn when that disc has the world
            // (`era::world_era`: Tunaria off the 2002 disc), and saying so
            let d2 = (crate::era::world_era(name) == esf::Era::Y2002).then(super::disc_2002_copy).flatten();
            // a server's own world off its file in the origin's storage
            // (`super::worlds`), else the disc's
            let frontiers = super::worlds::disc_of(name).unwrap_or_else(|| WebDisc { file: file.clone(), len, entries: entries.clone(), sparse: Sparse::new(len) });
            let (o, name) = (out.clone(), name.to_string());
            wasm_bindgen_futures::spawn_local(async move {
                let t = web_time::Instant::now();
                let mut r = open_world(&name, x, z, d2, frontiers, t).await;
                // a server's world whose file's snapshot failed a read (its
                // file taken away under the page: entry 1323's NotFoundError):
                // taken anew off the origin's storage, and tried once more
                if let Err(e) = &r
                    && let Some(fresh) = super::worlds::reopen(&name).await
                {
                    super::log(&format!("{name}: {e}: trying again with the file opened anew"));
                    r = open_world(&name, x, z, None, fresh, t).await;
                }
                // Reopening cannot recover a file that is no longer in storage.
                if r.as_ref().is_err_and(|e| e.contains("NotFoundError")) {
                    match super::worlds::rebuild(&name).await {
                        Ok(Some(fresh)) => r = open_world(&name, x, z, None, fresh, t).await,
                        Ok(None) => {}
                        Err(e) => r = r.map_err(|first| format!("{first}; rebuilding the cached world failed: {e}")),
                    }
                }
                *o.borrow_mut() = Some(r);
            });
            out
        })
    }

    /// `stream::set_source_factory`'s argument: every deferred world's zones
    /// read as slices of this image.
    pub fn zone_sources(&self) -> crate::stream::Factory {
        let d = WebDisc { file: self.file.clone(), len: self.len, entries: self.entries.clone(), sparse: Sparse::new(0) };
        Box::new(move |lib, f| {
            // the world's own disc's: Tunaria off the 2002 disc (`era`)
            let name = &lib.files[f].0;
            let z = match lib.era_of(f) {
                esf::Era::Y2002 => super::disc_2002_copy().and_then(|d2| d2.zone_source(name)),
                // a server's own world's out of its file in the origin's
                // storage (`super::worlds`)
                esf::Era::Frontiers => super::worlds::disc_of(name).and_then(|w| w.zone_source(name)).or_else(|| d.zone_source(name)),
            };
            z.map(|z| Box::new(z) as Box<dyn crate::stream::ZoneSource>)
        })
    }

    /// Where a deferred world's zones come from (`stream::set_source_factory`).
    pub fn zone_source(&self, name: &str) -> Option<WebZones> {
        let e = self.find(name)?;
        Some(WebZones { file: self.file.clone(), base: e.lba as u64 * iso::SECTOR, done: Default::default() })
    }

    /// The twin of the 2002 disc's world in file `file`, off this image,
    /// Frontiers' (`esf::Library::set_twin`), and what its zones `zones` add
    /// (`stream::add_twin_zone`): Frontiers' effect volumes and streamed
    /// audio over the 2002 disc's Tunaria, as natively.
    pub async fn twin(&mut self, lib: &mut esf::Library, file: usize, zones: &[usize]) -> Result<(), String> {
        let name = lib.files[file].0.clone();
        let c = self.container(&name).await?;
        let t = lib.set_twin(file, Some(c), esf::Era::Frontiers).ok_or("no twin")?;
        let base = self.find(&name).ok_or_else(|| format!("{name}: not on the disc"))?.lba as u64 * iso::SECTOR;
        for &zi in zones {
            let Some((off, n)) = lib.zone_range(t, zi) else { continue };
            let b = self.read_at(base + off, n).await?;
            crate::stream::add_twin_zone(lib, file, zi, b);
        }
        Ok(())
    }

    /// `stream::fill`, awaited (`VIScene::StreamFillCache`): every zone a walk
    /// at (x, z) needs before it starts, read and installed.
    pub async fn fill(&self, lib: &mut esf::Library, file: usize, x: f32, z: f32) -> Result<usize, String> {
        let name = lib.files[file].0.clone();
        let e = self.find(&name).ok_or_else(|| format!("{name}: not on the disc"))?.clone();
        let want = crate::stream::fill_set(lib, file, x, z);
        for &(zi, off, len) in &want {
            let b = self.read_at(e.lba as u64 * iso::SECTOR + off, len).await?;
            crate::stream::install(lib, file, zi, b).map_err(|why| crate::discs::cut_why(self.len, &e, why))?;
        }
        Ok(want.len())
    }

    /// `discart`'s records off this image, as natively (`discart::read_native`):
    /// kept once read. A world `lib` already has open off this disc with its
    /// zones left there (the login's Tunaria) gives its zone's place; another
    /// is opened for it (its headers walked). A piece that cannot be read is
    /// said and left out.
    pub async fn disc_art(&mut self, lib: &esf::Library) -> Vec<Vec<u8>> {
        if let Some(r) = crate::discart::cached() {
            return r;
        }
        let mut out = Vec::new();
        for p in crate::discart::PIECES {
            let r = async {
                let base = self.find(p.from).ok_or_else(|| format!("{}: not on the disc", p.from))?.lba as u64 * iso::SECTOR;
                let open = lib.file_named(p.from).filter(|&f| lib.era_of(f) == esf::Era::Frontiers && lib.is_deferred(f));
                let range = match open {
                    Some(f) => lib.zone_range(f, p.zone),
                    None => {
                        let c = self.container(p.from).await?;
                        c.zones().get(p.zone).and_then(|&z| c.node(z).deferred)
                    }
                };
                let (off, len) = range.ok_or_else(|| format!("{} has no zone {} on the disc", p.from, p.zone))?;
                crate::discart::cut(self.read_at(base + off, len).await?, p.sprite)
            }
            .await;
            match r {
                Ok(b) => out.push(b),
                Err(e) => super::log(&format!("discart: {:#010x}: {e}", p.sprite)),
            }
        }
        if out.len() == crate::discart::PIECES.len() {
            crate::discart::keep(out.clone());
        }
        out
    }

    pub fn find(&self, path: &str) -> Option<&Entry> {
        let want = path.trim_start_matches(['/', '\\']).replace('\\', "/");
        if let Some(e) = self.entries.iter().find(|e| e.path.eq_ignore_ascii_case(&want)) {
            return Some(e);
        }
        if want.contains('/') {
            return None;
        }
        let mut named = self.entries.iter().filter(|e| e.path.rsplit('/').next().is_some_and(|n| n.eq_ignore_ascii_case(&want)));
        match (named.next(), named.next()) {
            (Some(e), None) => Some(e),
            _ => None,
        }
    }

    /// A whole file off the disc, by path (case ignored; a bare name matches
    /// a file anywhere when exactly one has it, as `iso::Iso::find`).
    pub async fn read(&self, path: &str) -> Result<Vec<u8>, String> {
        let e = self.find(path).ok_or_else(|| format!("{path}: not on the disc"))?.clone();
        self.read_at(e.lba as u64 * iso::SECTOR, e.size as usize).await
    }

    /// The program the disc starts, as its SYSTEM.CNF names it
    /// (`discs::boot_program`): which disc this is.
    pub async fn boot(&self) -> Option<String> {
        crate::discs::boot_program(&self.read("SYSTEM.CNF").await.ok()?)
    }

    /// The warning for an image cut short (`discs::cut_short`), against the
    /// size its volume descriptor gives (byte 80 of sector 16).
    pub async fn cut_short(&self) -> Option<String> {
        let v = self.read_at(16 * iso::SECTOR + 80, 4).await.unwrap_or_default();
        let volume = <[u8; 4]>::try_from(v).map_or(0, |b| u32::from_le_bytes(b) as u64 * iso::SECTOR);
        crate::discs::cut_short(self.len, &self.entries, volume)
    }

    /// Runs a synchronous walk against the cache, fetching what it lacks,
    /// until it stops asking.
    pub async fn drive<T>(&mut self, mut f: impl FnMut(&mut Sparse) -> Result<T, iso::Error>) -> Result<T, iso::Error> {
        loop {
            match f(&mut self.sparse) {
                Err(iso::Error::Io(e)) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    for (off, n) in std::mem::take(&mut self.sparse.missing) {
                        let b = self.read_at(off, n as usize).await.map_err(|e| iso::Error::Io(std::io::Error::other(e)))?;
                        self.sparse.fill(off, &b);
                    }
                }
                r => return r,
            }
        }
    }
}

/// A world's opening for `WebDisc::world_opener`: its container and the zones
/// round the arrival at (`x`, `z`), off the 2002 disc `d2` when that one
/// places a zone there, else off `frontiers` (with Frontiers' twin for the
/// 2002 art). `t` is when the move began.
async fn open_world(name: &str, x: f32, z: f32, d2: Option<WebDisc>, frontiers: WebDisc, t: web_time::Instant) -> Result<crate::stream::Opened, String> {
    let name = name.to_string();
    // the 2002 disc's world where it places the arrival
    // (`super::places`), else Frontiers'
    let mut off_2002 = None;
    if let Some(mut d2) = d2 {
        let c = d2.container(&name).await?;
        match super::places(&c, x, z) {
            true => off_2002 = Some((d2, c)),
            false => super::log(&format!("art: the 2002 disc's {name} places no zone at the arrival: Frontiers' world instead")),
        }
    }
    let era = if off_2002.is_some() { esf::Era::Y2002 } else { esf::Era::Frontiers };
    let mut frontiers = frontiers;
    let (d, c) = match off_2002 {
        Some(both) => both,
        None => {
            let c = frontiers.container(&name).await?;
            (frontiers.copy(), c)
        }
    };
    let mut lib = esf::Library::new();
    let f = lib.add(&name, c);
    let base = d.find(&name).ok_or("the world left the disc")?.lba as u64 * iso::SECTOR;
    let mut zones = Vec::new();
    for (zi, off, n) in crate::stream::fill_set(&lib, f, x, z) {
        zones.push((zi, d.read_at(base + off, n).await?));
    }
    // the 2002 disc's world with Frontiers' as its twin, for
    // its effect volumes and streamed audio (`stream::wants_twin`),
    // its zones read with the arrival's
    let (mut twin, mut twin_zones) = (None, Vec::new());
    if crate::stream::wants_twin(era) {
        let c = frontiers.container(&name).await?;
        let tbase = frontiers.find(&name).ok_or("the world left the disc")?.lba as u64 * iso::SECTOR;
        let t = lib.add("twin", c);
        for &(zi, _) in &zones {
            if let Some((off, n)) = lib.zone_range(t, zi) {
                twin_zones.push((zi, frontiers.read_at(tbase + off, n).await?));
            }
        }
        twin = Some(std::mem::replace(&mut lib.files[t].1, esf::Container::empty()));
    }
    super::log(&format!("{name} opened ({era:?}), {} zones read round the arrival ({} ms)", zones.len(), t.elapsed().as_millis()));
    Ok::<_, String>(crate::stream::Opened { container: std::mem::replace(&mut lib.files[f].1, esf::Container::empty()), zones, era, twin, twin_zones })
}
