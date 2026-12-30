//! The pipelines the driver compiled, kept on the disk by the game between
//! runs (a Vulkan pipeline cache: `wgpu::PipelineCache`).
//!
//! A driver compiles each pipeline the first time it sees it and keeps what
//! it compiled in a cache of its own, but NVIDIA's is kept per program file:
//! every client update started cold. Entering the world with Dynamic
//! Lighting, Sun Shadows and Ray Tracing on took 11 s and Improved Water 4 s,
//! and turning Traced Light on 27 s more (RTX 5070 Laptop, 2026-12-07); the
//! same file started again, under 0.1 s each. This cache is the game's, kept
//! by the card (`wgpu::util::pipeline_cache_key`: vendor and device), so a
//! new client file finds what the last one compiled.
//!
//! - Only where it can: natively, once the game names a folder
//!   (`set_folder`), on a device asked for `Features::PIPELINE_CACHE`
//!   (`packed::device_descriptor`, where the adapter has it: Vulkan). Else
//!   nothing changes: `of` gives `None` and every pipeline is made as before.
//! - Read when a renderer is made (`open`, from `Renderer::new`). wgpu checks
//!   the file's header (its own version, the card, the driver): a stale or
//!   damaged file gives an empty cache (`fallback`); any other refusal is
//!   caught in an error scope and an empty one made in its place.
//! - Every pipeline the renderer makes is given it (`of`).
//! - Written back once pipelines were made and none for `QUIET` (`settle`,
//!   called each frame), on a thread of its own, only when its bytes changed: beside
//!   its name, then renamed over it, so a reader never sees half a file
//!   (clients open at once: the last to write wins, whole).
//! - A device made in another's place (a planned remake, a lost device)
//!   writes the old one's first (`open`).
//! - A file over `MOST` starts over empty: a pipeline cache only grows, and
//!   each update that changes a shader leaves the old pipelines in it.

#[cfg(not(target_arch = "wasm32"))]
pub use native::{flush, how, keeps, of, open, set_folder, settle, MOST, QUIET};
#[cfg(not(target_arch = "wasm32"))]
pub(crate) use native::wanted;

#[cfg(target_arch = "wasm32")]
pub use page::{flush, how, of, open, set_folder, settle};
#[cfg(target_arch = "wasm32")]
pub(crate) use page::wanted;

/// In a page: no cache (WebGPU and WebGL2 have none, and wgpu's handles
/// are not shared between threads there).
#[cfg(target_arch = "wasm32")]
mod page {
    use std::path::PathBuf;
    pub fn set_folder(_: Option<PathBuf>) {}
    pub(crate) fn wanted(_: &wgpu::Adapter) -> bool {
        false
    }
    pub fn open(_: &wgpu::Device) {}
    pub fn how() -> Option<(&'static str, PathBuf)> {
        None
    }
    pub fn of(_: &wgpu::Device) -> Option<wgpu::PipelineCache> {
        None
    }
    pub fn settle() {}
    pub fn flush() {}
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::hash::{Hash, Hasher};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, Instant};

    /// How long no pipeline is made before the cache is written (`settle`).
    pub const QUIET: Duration = Duration::from_secs(2);

    /// The largest file read back (`open`); a larger one starts over empty.
    /// All of this game's pipelines took 3 MB (RTX 5070 Laptop, 2026-12-07:
    /// Dynamic Lighting, Sun and Light Shadows, Ray Tracing, Traced Light and
    /// Improved Water), so this is many updates' worth.
    pub const MOST: usize = 64 << 20;

    /// The folder the game keeps the cache in (`set_folder`).
    static FOLDER: Mutex<Option<PathBuf>> = Mutex::new(None);

    /// The open cache: one device's (`open`).
    static OPEN: Mutex<Option<Open>> = Mutex::new(None);

    /// A write running (`write`), so that two never overlap.
    static WRITING: AtomicBool = AtomicBool::new(false);

    struct Open {
        device: wgpu::Device,
        cache: wgpu::PipelineCache,
        file: PathBuf,
        /// How it was opened: `read` (the file's, or an empty one where wgpu
        /// found it stale), `new` (no file), `too large, started over`
        /// (`MOST`), `refused, made empty`.
        how: &'static str,
        /// Pipelines given the cache since it was last written (or read).
        made: u64,
        /// When the last of them was given it.
        last: Instant,
        /// The bytes last read or written (`digest`), so that the same are not
        /// written again.
        digest: Arc<Mutex<Option<u64>>>,
    }

    /// Names the folder the cache is kept in (`None`: no cache, as before). Set
    /// before the game's first device.
    pub fn set_folder(dir: Option<PathBuf>) {
        *FOLDER.lock().unwrap_or_else(|e| e.into_inner()) = dir;
    }

    fn folder() -> Option<PathBuf> {
        FOLDER.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Whether a device of `adapter` is asked for a pipeline cache
    /// (`packed::device_descriptor`): a folder named, and the adapter has it.
    pub(crate) fn wanted(adapter: &wgpu::Adapter) -> bool {
        folder().is_some() && adapter.features().contains(wgpu::Features::PIPELINE_CACHE)
    }

    /// The cache's file for a device of `info`, in `dir`: wgpu's key for it
    /// (`None` off Vulkan).
    fn file_in(dir: &std::path::Path, info: &wgpu::AdapterInfo) -> Option<PathBuf> {
        Some(dir.join(format!("{}.bin", wgpu::util::pipeline_cache_key(info)?)))
    }

    fn digest(data: &[u8]) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        data.hash(&mut h);
        h.finish()
    }

    /// Opens the cache for `device` (from `Renderer::new`): its file read, if
    /// any; a cache another device had written first. Nothing where the device
    /// has no `PIPELINE_CACHE` or no folder was named.
    pub fn open(device: &wgpu::Device) {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        if open.as_ref().is_some_and(|o| o.device == *device) {
            return;
        }
        // the last device's, written before its place is taken
        if let Some(old) = open.take() {
            if old.made > 0 {
                wait_writing();
                write(&old.cache, &old.file, &old.digest, false);
            }
        }
        let Some(dir) = folder() else { return };
        if !device.features().contains(wgpu::Features::PIPELINE_CACHE) {
            return;
        }
        let Some(file) = file_in(&dir, &device.adapter_info()) else { return };
        let started = Instant::now();
        let mut data = std::fs::read(&file).ok();
        let large = data.as_ref().is_some_and(|d| d.len() > MOST);
        if large {
            data = None;
        }
        let (cache, how) = match made(device, data.as_deref()) {
            Some(c) => (c, if data.is_some() { "read" } else if large { "too large, started over" } else { "new" }),
            // refused (not wgpu's own fallback): an empty one
            None => match made(device, None) {
                Some(c) => (c, "refused, made empty"),
                None => {
                    eprintln!("graphics: pipeline cache: none made");
                    return;
                }
            },
        };
        let kept = data.as_deref().filter(|_| how == "read").map(digest);
        eprintln!(
            "graphics: pipeline cache {how} ({} KB, {}, {:.0?})",
            data.as_ref().map_or(0, |d| d.len() / 1024),
            file.display(),
            started.elapsed()
        );
        *open = Some(Open { device: device.clone(), cache, file, how, made: 0, last: Instant::now(), digest: Arc::new(Mutex::new(kept)) });
    }

    /// How the open cache was opened (`Open::how`), and its file: `None`
    /// while none is open.
    pub fn how() -> Option<(&'static str, PathBuf)> {
        OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().map(|o| (o.how, o.file.clone()))
    }

    /// A cache made on `device` from `data` (wgpu falls back to an empty one
    /// where the data is stale), or `None` where the device refused it.
    fn made(device: &wgpu::Device, data: Option<&[u8]>) -> Option<wgpu::PipelineCache> {
        crate::made_safely(device, || {
            // SAFETY: `data` is what `PipelineCache::get_data` gave (`write`),
            // read back whole; wgpu checks its header and falls back on a stale
            // one (`fallback`)
            unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: Some("pipelines"), data, fallback: true }) }
        })
    }

    /// Whether what is compiled on `device` is kept: the cache is open for it.
    pub fn keeps(device: &wgpu::Device) -> bool {
        OPEN.lock().unwrap_or_else(|e| e.into_inner()).as_ref().is_some_and(|o| o.device == *device)
    }

    /// The cache for a pipeline made on `device` now (`cache:` of its
    /// descriptor): `None` where none is open for it.
    pub fn of(device: &wgpu::Device) -> Option<wgpu::PipelineCache> {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        let o = open.as_mut().filter(|o| o.device == *device)?;
        o.made += 1;
        o.last = Instant::now();
        Some(o.cache.clone())
    }

    /// Writes the cache once pipelines were made and none for `QUIET` (the
    /// game calls it each frame).
    pub fn settle() {
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        let Some(o) = open.as_mut() else { return };
        if o.made == 0 || o.last.elapsed() < QUIET || WRITING.load(Ordering::Relaxed) {
            return;
        }
        o.made = 0;
        write(&o.cache, &o.file, &o.digest, true);
    }

    /// Writes `cache` to `file` (beside it, then renamed over it) unless its
    /// bytes are those last read or written: on a thread of its own when
    /// `apart`.
    fn write(cache: &wgpu::PipelineCache, file: &std::path::Path, kept: &Arc<Mutex<Option<u64>>>, apart: bool) {
        if WRITING.swap(true, Ordering::Acquire) {
            return;
        }
        let (cache, file, kept) = (cache.clone(), file.to_path_buf(), kept.clone());
        let job = move || {
            let started = Instant::now();
            if let Some(data) = cache.get_data() {
                let d = digest(&data);
                let mut kept = kept.lock().unwrap_or_else(|e| e.into_inner());
                if *kept != Some(d) {
                    let tmp = file.with_extension(format!("tmp{}", std::process::id()));
                    let done = file.parent().is_some_and(|p| std::fs::create_dir_all(p).is_ok())
                        && std::fs::write(&tmp, &data).is_ok()
                        && std::fs::rename(&tmp, &file).is_ok();
                    if done {
                        *kept = Some(d);
                        eprintln!("graphics: pipeline cache written ({} KB, {:.0?})", data.len() / 1024, started.elapsed());
                    } else {
                        let _ = std::fs::remove_file(&tmp);
                        eprintln!("graphics: pipeline cache not written ({})", file.display());
                    }
                }
            }
            WRITING.store(false, Ordering::Release);
        };
        if apart {
            if std::thread::Builder::new().name("pipeline cache".into()).spawn(job).is_err() {
                WRITING.store(false, Ordering::Release);
            }
        } else {
            job();
        }
    }

    /// Writes the open cache now if pipelines were made since it was last
    /// written (the game closing), waiting for a write running.
    pub fn flush() {
        wait_writing();
        let mut open = OPEN.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(o) = open.as_mut().filter(|o| o.made > 0) {
            o.made = 0;
            write(&o.cache, &o.file, &o.digest, false);
        }
    }

    /// Waits (up to 5 s) for a write running on its own thread to end.
    fn wait_writing() {
        let deadline = Instant::now() + Duration::from_secs(5);
        while WRITING.load(Ordering::Acquire) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn a_vulkan_card_has_a_file_by_its_ids_and_no_other_backend_one() {
            let mut info = wgpu::AdapterInfo::new(wgpu::DeviceType::DiscreteGpu, wgpu::Backend::Vulkan);
            (info.vendor, info.device) = (0x10de, 0x2d58);
            let f = file_in(std::path::Path::new("c"), &info).unwrap();
            assert!(f.starts_with("c") && f.to_string_lossy().contains("4318_11608"), "{}", f.display());
            info.backend = wgpu::Backend::Dx12;
            assert!(file_in(std::path::Path::new("c"), &info).is_none());
        }
    }
}
