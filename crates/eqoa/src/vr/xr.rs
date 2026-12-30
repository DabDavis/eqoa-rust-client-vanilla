//! Seated PC VR through OpenXR on Vulkan or Direct3D 12, without the Khronos
//! loader.
//!
//! Start order: `XrSystem::start` (finds the runtime and what it asks of the
//! chosen graphics API), `make_graphics` (wgpu's instance, adapter, device and
//! queue as the runtime needs them), then `open_session`. Each frame: `poll`,
//! `begin_frame`, draw both eyes, submit, `end_frame`.
//!
//! Colour. The eye textures are `Rgba8Unorm` and hold gamma-encoded bytes. The
//! headset images are typed sRGB, which tells the compositor the bytes are
//! encoded. The bytes get there by a texture copy (`vkCmdCopyImage`,
//! `CopyTextureRegion`), which both APIs allow between the two formats and which
//! never converts. An UNORM view of the headset image is not used: that needs an
//! image made for it, which the runtime decides.
//!
//! Resource states. wgpu never sees the headset images. wgpu moves its own eye
//! textures to their copy-source state (`transition_resources`, so its tracking
//! stays right); a command list of ours then takes the headset image from render
//! target to copy target and back, the state OpenXR requires at both hand-overs.
//!
//! Vulkan devices. This uses XR_KHR_vulkan_enable, not `enable2`. With the first
//! the runtime names the extensions it needs and wgpu-hal makes the instance and
//! the device itself, through the callbacks it has for added extensions, so its
//! validation layer, ray tracing and other set-up stay its own. With `enable2`
//! the runtime makes both, and all of that would have to be copied here.
//!
//! Queue. OpenXR and wgpu share one queue, and nothing else may use it while an
//! OpenXR call or a copy of ours runs (on Vulkan two submits at once are not
//! allowed at all). All of that happens inside `&mut self` methods here, so the
//! rule holds as long as the app submits, presents and configures surfaces on
//! the thread that drives this session.

use render::wgpu;
use std::ffi::{CStr, CString, c_void};
use std::fmt;
use std::mem::ManuallyDrop;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use ash::vk;
use ash::vk::Handle as _;
use glam::{Mat4, Quat, Vec3};
use openxr as xr;
use openxr::sys;
use openxr::sys::Handle as _;

use super::hands::Hands;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB,
};
use windows::core::Interface;

type Dx12 = wgpu::hal::api::Dx12;
type Vulkan = wgpu::hal::api::Vulkan;

/// The format the app renders eyes and the panel in.
pub const EYE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// The graphics API the headset is drawn with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum XrApi {
    Vulkan,
    Dx12,
}

const STEREO: xr::ViewConfigurationType = xr::ViewConfigurationType::PRIMARY_STEREO;

// ---------------------------------------------------------------- errors

#[derive(Debug, Clone, PartialEq)]
pub enum XrError {
    /// No OpenXR runtime is registered on this PC.
    NoRuntime,
    /// A runtime is registered but it can't be used.
    RuntimeLoad(String),
    /// The runtime works but reports no headset.
    NoHeadset,
    /// The runtime or the renderer can't do Direct3D 12.
    NoD3D12(String),
    /// The runtime or the card can't do Vulkan as the other one needs it.
    NoVulkan(String),
    /// The renderer is on another graphics card than the headset.
    WrongAdapter(String),
    /// `begin_frame` was called while the session isn't running.
    NotRunning,
    /// The session or the runtime went away.
    Lost(String),
    /// Any other OpenXR failure.
    OpenXr(String),
    /// A Direct3D failure in the copy to the headset.
    Graphics(String),
}

impl fmt::Display for XrError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoRuntime => f.write_str("No VR runtime is installed (no active OpenXR runtime)."),
            Self::RuntimeLoad(why) => write!(f, "The VR runtime won't load: {why}."),
            Self::NoHeadset => f.write_str("No VR headset is connected."),
            Self::NoD3D12(why) => write!(f, "VR needs Direct3D 12: {why}."),
            Self::NoVulkan(why) => write!(f, "VR can't use Vulkan: {why}."),
            Self::WrongAdapter(why) => write!(f, "The game is on the wrong graphics card for the headset: {why}."),
            Self::NotRunning => f.write_str("The VR session isn't running."),
            Self::Lost(why) => write!(f, "The VR session was lost: {why}."),
            Self::OpenXr(why) => write!(f, "VR error: {why}."),
            Self::Graphics(why) => write!(f, "VR graphics error: {why}."),
        }
    }
}

impl std::error::Error for XrError {}

fn xr_error(call: &str, code: sys::Result) -> XrError {
    let text = format!("{call} returned {code:?}");
    match code {
        sys::Result::ERROR_SESSION_LOST
        | sys::Result::ERROR_INSTANCE_LOST
        | sys::Result::ERROR_RUNTIME_UNAVAILABLE => XrError::Lost(text),
        _ => XrError::OpenXr(text),
    }
}

fn d3d_error(what: &str, e: windows::core::Error) -> XrError {
    XrError::Graphics(format!("{what}: {e}"))
}

// ---------------------------------------------------------------- finding the runtime

fn load_error(why: impl Into<String>) -> XrError {
    XrError::RuntimeLoad(why.into())
}

/// The active runtime's manifest: `XR_RUNTIME_JSON`, else the 64-bit registry.
fn active_manifest() -> Result<PathBuf, XrError> {
    match std::env::var_os("XR_RUNTIME_JSON") {
        Some(path) if !path.is_empty() => Ok(PathBuf::from(path)),
        _ => registry_manifest().ok_or(XrError::NoRuntime),
    }
}

fn wide(text: &std::ffi::OsStr) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    text.encode_wide().chain([0]).collect()
}

fn registry_manifest() -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::System::Registry::{HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6464KEY, RegGetValueW};
    let key = wide("SOFTWARE\\Khronos\\OpenXR\\1".as_ref());
    let value = wide("ActiveRuntime".as_ref());
    let mut text = vec![0u16; 4096];
    let mut bytes = (text.len() * 2) as u32;
    // SAFETY: the strings end in 0 and `bytes` is the buffer's size.
    let status = unsafe {
        RegGetValueW(
            HKEY_LOCAL_MACHINE,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ | RRF_SUBKEY_WOW6464KEY,
            std::ptr::null_mut(),
            text.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let len = text.iter().position(|&c| c == 0)?;
    (len > 0).then(|| PathBuf::from(std::ffi::OsString::from_wide(&text[..len])))
}

#[derive(Debug, PartialEq)]
struct RuntimeLibrary {
    path: PathBuf,
    /// The manifest may rename the entry point.
    negotiate: String,
}

/// Reads a runtime manifest's text. A bare library name is left to the system's
/// search path; a relative path is relative to the manifest.
fn parse_manifest(manifest: &Path, text: &str) -> Result<RuntimeLibrary, XrError> {
    let bad = |why: String| load_error(format!("{}: {why}", manifest.display()));
    let json: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| bad(format!("not valid JSON ({e})")))?;
    let runtime = &json["runtime"];
    let library = runtime["library_path"]
        .as_str()
        .filter(|p| !p.is_empty())
        .ok_or_else(|| bad("no runtime.library_path".into()))?
        .replace('/', "\\");
    let path = if library.contains('\\') {
        // `join` keeps `library` alone when it is absolute.
        manifest.parent().unwrap_or(Path::new("")).join(&library)
    } else {
        PathBuf::from(library)
    };
    const NEGOTIATE: &str = "xrNegotiateLoaderRuntimeInterface";
    let negotiate = runtime["functions"][NEGOTIATE].as_str().unwrap_or(NEGOTIATE).to_owned();
    Ok(RuntimeLibrary { path, negotiate })
}

/// The runtime's own xrGetInstanceProcAddr, as an address. A process has one
/// runtime.
static RUNTIME_PROC_ADDR: AtomicUsize = AtomicUsize::new(0);

/// Sits between the openxr crate and the runtime for what the real loader
/// would answer. The crate asks for some global functions with an instance,
/// and panics on "success" with a null pointer.
unsafe extern "system" fn proc_addr(
    instance: sys::Instance,
    name: *const std::ffi::c_char,
    function: *mut Option<sys::pfn::VoidFunction>,
) -> sys::Result {
    let address = RUNTIME_PROC_ADDR.load(Ordering::Acquire);
    if address == 0 || name.is_null() || function.is_null() {
        return sys::Result::ERROR_VALIDATION_FAILURE;
    }
    // SAFETY: only `entry_from_runtime` sets the address, from this type.
    let runtime = unsafe { std::mem::transmute::<usize, sys::pfn::GetInstanceProcAddr>(address) };
    // SAFETY: `name` ends in 0 and `function` is writable, as checked callers pass.
    unsafe {
        *function = None;
        let mut code = runtime(instance, name, function);
        if code.into_raw() >= 0 && (*function).is_some() {
            return code;
        }
        match CStr::from_ptr(name).to_bytes() {
            b"xrGetInstanceProcAddr" => {
                *function = Some(std::mem::transmute::<sys::pfn::GetInstanceProcAddr, sys::pfn::VoidFunction>(proc_addr));
                return sys::Result::SUCCESS;
            }
            b"xrCreateInstance" | b"xrEnumerateInstanceExtensionProperties" if instance != sys::Instance::NULL => {
                code = runtime(sys::Instance::NULL, name, function);
                if code.into_raw() >= 0 && (*function).is_some() {
                    return code;
                }
            }
            _ => {}
        }
        *function = None;
        if code.into_raw() < 0 { code } else { sys::Result::ERROR_FUNCTION_UNSUPPORTED }
    }
}

/// Wraps a runtime's xrGetInstanceProcAddr for the openxr crate.
///
/// # Safety
/// `get` must be a working OpenXR xrGetInstanceProcAddr that stays loaded.
pub(crate) unsafe fn entry_from_runtime(get: sys::pfn::GetInstanceProcAddr) -> Result<xr::Entry, XrError> {
    RUNTIME_PROC_ADDR.store(get as usize, Ordering::Release);
    // SAFETY: the caller vouches for `get`, which `proc_addr` forwards to.
    unsafe { xr::Entry::from_get_instance_proc_addr(proc_addr, &()) }
        .map_err(|e| load_error(format!("it lacks a basic function ({e:?})")))
}

/// The active runtime, started once in a process.
fn runtime() -> Result<xr::Entry, XrError> {
    static STARTED: Mutex<Option<xr::Entry>> = Mutex::new(None);
    let mut started = STARTED.lock().unwrap_or_else(|e| e.into_inner());
    if started.is_none() {
        *started = Some(load_runtime()?);
    }
    started.clone().ok_or(XrError::NoRuntime)
}

/// The graphics APIs the active runtime takes, Vulkan first. Needs no headset.
pub fn offered_apis() -> Result<Vec<XrApi>, XrError> {
    apis_of(&runtime()?)
}

pub(crate) fn apis_of(entry: &xr::Entry) -> Result<Vec<XrApi>, XrError> {
    let offered = entry
        .enumerate_extensions()
        .map_err(|e| load_error(format!("xrEnumerateInstanceExtensionProperties returned {e:?}")))?;
    let both = [(XrApi::Vulkan, offered.khr_vulkan_enable), (XrApi::Dx12, offered.khr_d3d12_enable)];
    Ok(both.into_iter().filter(|(_, has)| *has).map(|(api, _)| api).collect())
}

fn load_runtime() -> Result<xr::Entry, XrError> {
    use windows_sys::Win32::Foundation::{ERROR_MOD_NOT_FOUND, GetLastError};
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_DEFAULT_DIRS, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LoadLibraryExW, LoadLibraryW,
    };
    let manifest = active_manifest()?;
    let manifest = std::path::absolute(&manifest).unwrap_or(manifest);
    let text = std::fs::read_to_string(&manifest).map_err(|e| load_error(format!("can't read {}: {e}", manifest.display())))?;
    let library = parse_manifest(&manifest, &text)?;
    let shown = library.path.display();

    let name = wide(library.path.as_os_str());
    // SAFETY: loads the DLL the PC's owner registered as the VR runtime; `name`
    // ends in 0. The second try is the real loader's, for a DLL with its own
    // dependencies beside it. It is never unloaded.
    let (module, code) = unsafe {
        let mut module = LoadLibraryW(name.as_ptr());
        let mut code = GetLastError();
        if module.is_null() && code == ERROR_MOD_NOT_FOUND && library.path.is_file() {
            module = LoadLibraryExW(
                name.as_ptr(),
                std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DEFAULT_DIRS | LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
            );
            code = GetLastError();
        }
        (module, code)
    };
    if module.is_null() {
        return Err(load_error(format!("{shown}: {}", std::io::Error::from_raw_os_error(code as i32))));
    }
    let symbol = CString::new(library.negotiate).map_err(|_| load_error("bad function name in the manifest"))?;
    // SAFETY: `module` is loaded and `symbol` ends in 0.
    let negotiate = unsafe { GetProcAddress(module, symbol.as_ptr().cast()) }
        .ok_or_else(|| load_error(format!("{shown} is not an OpenXR runtime")))?;
    // SAFETY: OpenXR fixes the signature of this export.
    let negotiate = unsafe {
        std::mem::transmute::<unsafe extern "system" fn() -> isize, sys::pfn::NegotiateLoaderRuntimeInterface>(negotiate)
    };
    let get = negotiate_with(negotiate).map_err(|why| load_error(format!("{shown}: {why}")))?;
    // SAFETY: the runtime just gave us this function and stays loaded.
    unsafe { entry_from_runtime(get) }
}

fn negotiate_with(negotiate: sys::pfn::NegotiateLoaderRuntimeInterface) -> Result<sys::pfn::GetInstanceProcAddr, String> {
    // Interface version 1 is the only one there is.
    let loader = sys::NegotiateLoaderInfo {
        struct_type: sys::LoaderInterfaceStructs::LOADER_INFO,
        struct_version: 1,
        struct_size: size_of::<sys::NegotiateLoaderInfo>(),
        min_interface_version: 1,
        max_interface_version: 1,
        min_api_version: sys::Version::new(1, 0, 0),
        max_api_version: sys::Version::new(1, 0x3ff, 0xfff),
    };
    let mut runtime = sys::NegotiateRuntimeRequest {
        struct_type: sys::LoaderInterfaceStructs::RUNTIME_REQUEST,
        struct_version: 1,
        struct_size: size_of::<sys::NegotiateRuntimeRequest>(),
        runtime_interface_version: 0,
        runtime_api_version: sys::Version::new(0, 0, 0),
        get_instance_proc_addr: None,
    };
    // SAFETY: both structs are filled in as the loader interface asks.
    let code = unsafe { negotiate(&loader, &mut runtime) };
    if code.into_raw() < 0 {
        return Err(format!("it refused to start ({code:?})"));
    }
    if runtime.runtime_interface_version != 1 {
        return Err(format!("unknown interface version {}", runtime.runtime_interface_version));
    }
    if runtime.runtime_api_version.major() != 1 {
        return Err(format!("unsupported OpenXR version {}", runtime.runtime_api_version));
    }
    runtime.get_instance_proc_addr.ok_or_else(|| "it gave no functions".into())
}

// ---------------------------------------------------------------- graphics card

/// A graphics card's id on this PC until the next restart.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdapterLuid {
    pub low: u32,
    pub high: i32,
}

/// The card a wgpu adapter is on; None if it isn't a Direct3D 12 adapter.
pub fn adapter_luid(adapter: &wgpu::Adapter) -> Option<AdapterLuid> {
    // SAFETY: only reads the adapter's description.
    let desc = unsafe { adapter.as_hal::<Dx12>()?.raw_adapter().GetDesc1() }.ok()?;
    Some(AdapterLuid { low: desc.AdapterLuid.LowPart, high: desc.AdapterLuid.HighPart })
}

/// The result of a wgpu future, which is there at the first poll on native.
fn ready<T>(future: impl Future<Output = T>) -> Option<T> {
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    match std::pin::pin!(future).poll(&mut context) {
        std::task::Poll::Ready(value) => Some(value),
        std::task::Poll::Pending => None,
    }
}

fn pick_luid<T>(items: Vec<T>, want: AdapterLuid, luid: impl Fn(&T) -> Option<AdapterLuid>) -> Option<T> {
    items.into_iter().find(|item| luid(item) == Some(want))
}

/// The Direct3D 12 adapter the headset is on. `instance` must have been made
/// with `Backends::DX12`.
pub fn find_adapter(instance: &wgpu::Instance, want: AdapterLuid) -> Result<wgpu::Adapter, XrError> {
    let adapters = ready(instance.enumerate_adapters(wgpu::Backends::DX12)).unwrap_or_default();
    if adapters.is_empty() {
        return Err(XrError::NoD3D12("no Direct3D 12 graphics card was found".into()));
    }
    let names: Vec<String> = adapters.iter().map(|a| a.get_info().name).collect();
    pick_luid(adapters, want, adapter_luid)
        .ok_or_else(|| XrError::WrongAdapter(format!("the headset's card is not among: {}", names.join(", "))))
}

// ---------------------------------------------------------------- poses

/// An eye's field of view as tangents. Left and down are normally negative.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyeFov {
    pub left: f32,
    pub right: f32,
    pub up: f32,
    pub down: f32,
}

impl EyeFov {
    fn from_angles(fov: xr::Fovf) -> Self {
        Self {
            left: fov.angle_left.tan(),
            right: fov.angle_right.tan(),
            up: fov.angle_up.tan(),
            down: fov.angle_down.tan(),
        }
    }

    /// Right-handed, looking down -Z, depth 0 (near) to 1 (far).
    pub fn projection(&self, near: f32, far: f32) -> Mat4 {
        let (w, h) = (self.right - self.left, self.up - self.down);
        Mat4::from_cols_array(&[
            2.0 / w, 0.0, 0.0, 0.0,
            0.0, 2.0 / h, 0.0, 0.0,
            (self.right + self.left) / w, (self.up + self.down) / h, far / (near - far), -1.0,
            0.0, 0.0, near * far / (near - far), 0.0,
        ])
    }
}

/// Where "forward" and the seat are: a position and a turn about the vertical.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Baseline {
    yaw: Quat,
    position: Vec3,
}

impl Baseline {
    const IDENTITY: Self = Self { yaw: Quat::IDENTITY, position: Vec3::ZERO };

    fn from_head(position: Vec3, orientation: Quat) -> Self {
        let mut forward = orientation * Vec3::NEG_Z;
        // Looking nearly straight up or down: the top of the head tells the way.
        if forward.x.hypot(forward.z) < 0.1 {
            forward = orientation * Vec3::Y * -forward.y.signum();
        }
        Self { yaw: Quat::from_rotation_y((-forward.x).atan2(-forward.z)), position }
    }

    /// Runtime pose to app pose.
    fn to_app(self, position: Vec3, orientation: Quat) -> (Vec3, Quat) {
        let back = self.yaw.conjugate();
        (back * (position - self.position), (back * orientation).normalize())
    }

    /// App pose to runtime pose.
    fn to_runtime(self, position: Vec3, orientation: Quat) -> (Vec3, Quat) {
        (self.yaw * position + self.position, (self.yaw * orientation).normalize())
    }
}

fn from_posef(p: xr::Posef) -> (Vec3, Quat) {
    let (v, q) = (p.position, p.orientation);
    (Vec3::new(v.x, v.y, v.z), Quat::from_xyzw(q.x, q.y, q.z, q.w))
}

fn to_posef(position: Vec3, q: Quat) -> xr::Posef {
    xr::Posef {
        orientation: xr::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w },
        position: xr::Vector3f { x: position.x, y: position.y, z: position.z },
    }
}

// ---------------------------------------------------------------- session state

/// Why VR ended.
#[derive(Debug, Clone, PartialEq)]
pub enum XrEnd {
    /// The player or the app closed VR.
    Exited,
    /// The headset or the runtime went away.
    Lost,
    /// Something failed.
    Failed(XrError),
}

#[derive(Debug, Clone, PartialEq)]
pub enum XrStatus {
    /// Not showing yet, or paused: don't call `begin_frame`.
    Waiting,
    /// Call `begin_frame` and `end_frame`.
    Running,
    /// Drop the session and go back to the flat screen.
    Ended(XrEnd),
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Step {
    None,
    Begin,
    End,
}

#[derive(Default)]
struct Machine {
    running: bool,
    ended: Option<XrEnd>,
}

impl Machine {
    /// What to do on a new session state. The first ending is kept.
    fn on_state(&mut self, state: xr::SessionState) -> Step {
        if self.ended.is_some() {
            return Step::None;
        }
        match state {
            xr::SessionState::READY if !self.running => {
                self.running = true;
                Step::Begin
            }
            xr::SessionState::STOPPING if self.running => {
                self.running = false;
                Step::End
            }
            xr::SessionState::EXITING => {
                self.end(XrEnd::Exited);
                Step::None
            }
            xr::SessionState::LOSS_PENDING => {
                self.end(XrEnd::Lost);
                Step::None
            }
            _ => Step::None,
        }
    }

    fn end(&mut self, why: XrEnd) {
        self.running = false;
        self.ended.get_or_insert(why);
    }

    fn status(&self) -> XrStatus {
        match &self.ended {
            Some(why) => XrStatus::Ended(why.clone()),
            None if self.running => XrStatus::Running,
            None => XrStatus::Waiting,
        }
    }
}

// ---------------------------------------------------------------- copy to the headset

/// What differs between the graphics APIs.
pub(crate) trait Api: xr::Graphics<Format = u32> + Sized {
    /// The headset image formats, sRGB first. The plain one keeps the bytes too,
    /// but a compositor may take them as linear.
    const SRGB: u32;
    const PLAIN: u32;
    /// wgpu's texture and the runtime's image, as the API knows them.
    type Source;
    type Image;
    type Copier;

    /// "The headset can't be drawn to with this API."
    fn unusable(why: String) -> XrError;
    fn source(texture: &wgpu::Texture) -> Result<Self::Source, XrError>;
    /// Checks and keeps an image the runtime made.
    fn import(image: Self::SwapchainImage, size: (u32, u32)) -> Result<Self::Image, XrError>;
    fn copier(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self::Copier, XrError>;
    /// Submits the copies: sources in copy-source state, images render targets
    /// before and after.
    fn run(copier: &mut Self::Copier, pairs: &[(&Self::Source, &Self::Image)]) -> Result<(), XrError>;
    /// Waits until the GPU has done all copies.
    fn wait(copier: &Self::Copier);
}

/// Copies wgpu textures into headset images, bytes unchanged.
pub(crate) struct HeadsetCopier<A: Api> {
    // Dropped before the device it was made on.
    pub(crate) raw: A::Copier,
    queue: wgpu::Queue,
    device: wgpu::Device,
}

impl<A: Api> HeadsetCopier<A> {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, XrError> {
        Ok(Self { raw: A::copier(device, queue)?, queue: queue.clone(), device: device.clone() })
    }

    /// Each target must be in its render target state and is back in it
    /// afterwards. Work already submitted to the wgpu queue runs first.
    pub(crate) fn copy(&mut self, pairs: &[(&EyeTexture<A>, &A::Image)]) -> Result<(), XrError> {
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("xr hand-over") });
        encoder.transition_resources(
            std::iter::empty(),
            pairs.iter().map(|(source, _)| wgpu::wgt::TextureTransition {
                texture: &source.texture,
                selector: None,
                state: wgpu::TextureUses::COPY_SRC,
            }),
        );
        self.queue.submit([encoder.finish()]);
        let raw: Vec<_> = pairs.iter().map(|(source, target)| (&source.raw, *target)).collect();
        A::run(&mut self.raw, &raw)
    }

    /// wgpu doesn't know about our copies, so its textures must not be released
    /// while one may still be reading them.
    pub(crate) fn wait_idle(&self) {
        A::wait(&self.raw);
    }
}

impl<A: Api> Drop for HeadsetCopier<A> {
    fn drop(&mut self) {
        self.wait_idle();
    }
}

/// A texture the app draws into, copied to a headset image each frame.
pub(crate) struct EyeTexture<A: Api> {
    pub(crate) texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    raw: A::Source,
}

impl<A: Api> EyeTexture<A> {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue, (width, height): (u32, u32)) -> Result<Self, XrError> {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("xr eye"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: EYE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        // Cleared once, so a frame the app didn't draw is black, not leftovers.
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("xr eye clear"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        queue.submit([encoder.finish()]);
        let raw = A::source(&texture)?;
        Ok(Self { texture, view, raw })
    }

    fn size(&self) -> (u32, u32) {
        (self.texture.width(), self.texture.height())
    }
}

// ---- Direct3D 12

/// Lends a COM pointer to a D3D12 struct without touching its reference count.
fn lend(resource: &ID3D12Resource) -> ManuallyDrop<Option<ID3D12Resource>> {
    // SAFETY: same layout; ManuallyDrop never releases it, and every struct made
    // with it is used while `resource` is alive.
    unsafe { std::mem::transmute_copy(resource) }
}

fn barrier(resource: &ID3D12Resource, before: D3D12_RESOURCE_STATES, after: D3D12_RESOURCE_STATES) -> D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER {
        Type: D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,
        Flags: D3D12_RESOURCE_BARRIER_FLAG_NONE,
        Anonymous: D3D12_RESOURCE_BARRIER_0 {
            Transition: ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER {
                pResource: lend(resource),
                Subresource: D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                StateBefore: before,
                StateAfter: after,
            }),
        },
    }
}

fn top_level(resource: &ID3D12Resource) -> D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION {
        pResource: lend(resource),
        Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
        Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
    }
}

struct CopySlot {
    allocator: ID3D12CommandAllocator,
    list: ID3D12GraphicsCommandList,
    /// The fence value that says the GPU is done with this slot.
    done: u64,
}

/// Copies on Direct3D 12, between RENDER_TARGET states.
pub(crate) struct Dx12Copier {
    raw_queue: ID3D12CommandQueue,
    fence: ID3D12Fence,
    slots: [CopySlot; 3],
    submitted: u64,
}

impl Dx12Copier {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Self, XrError> {
        let (raw_device, raw_queue) = raw_d3d12(device, queue)?;
        let slot = || -> windows::core::Result<CopySlot> {
            // SAFETY: plain object creation on a live device.
            unsafe {
                let allocator: ID3D12CommandAllocator = raw_device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
                let list: ID3D12GraphicsCommandList =
                    raw_device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &allocator, None::<&ID3D12PipelineState>)?;
                list.Close()?;
                Ok(CopySlot { allocator, list, done: 0 })
            }
        };
        let make = || -> windows::core::Result<_> {
            // SAFETY: as above.
            let fence: ID3D12Fence = unsafe { raw_device.CreateFence(0, D3D12_FENCE_FLAG_NONE)? };
            Ok((fence, [slot()?, slot()?, slot()?]))
        };
        let (fence, slots) = make().map_err(|e| d3d_error("making the copy commands", e))?;
        Ok(Self { raw_queue, fence, slots, submitted: 0 })
    }

    fn record_and_run(&mut self, pairs: &[(&ID3D12Resource, &ID3D12Resource)]) -> windows::core::Result<()> {
        let value = self.submitted + 1;
        let slot = &mut self.slots[(value % 3) as usize];
        let turn = |before, after| pairs.iter().map(|(_, target)| barrier(target, before, after)).collect::<Vec<_>>();
        // SAFETY: the fence wait means the GPU has finished with this slot's
        // allocator. All resources outlive the work: wgpu's are released only
        // after `wait_idle`, the headset's by the runtime's own rules.
        unsafe {
            if self.fence.GetCompletedValue() < slot.done {
                self.fence.SetEventOnCompletion(slot.done, Default::default())?;
            }
            slot.allocator.Reset()?;
            slot.list.Reset(&slot.allocator, None::<&ID3D12PipelineState>)?;
            slot.list.ResourceBarrier(&turn(D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_COPY_DEST));
            for (source, target) in pairs {
                slot.list.CopyTextureRegion(&top_level(target), 0, 0, 0, &top_level(source), None);
            }
            slot.list.ResourceBarrier(&turn(D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_RENDER_TARGET));
            slot.list.Close()?;
            self.raw_queue.ExecuteCommandLists(&[Some(slot.list.cast()?)]);
            self.raw_queue.Signal(&self.fence, value)?;
        }
        slot.done = value;
        self.submitted = value;
        Ok(())
    }

    fn wait_idle(&self) {
        // SAFETY: with no event handle the call returns once the value is reached,
        // or at once if the device is lost.
        unsafe {
            if self.fence.GetCompletedValue() < self.submitted {
                let _ = self.fence.SetEventOnCompletion(self.submitted, Default::default());
            }
        }
    }
}

impl Api for xr::D3D12 {
    const SRGB: u32 = DXGI_FORMAT_R8G8B8A8_UNORM_SRGB.0 as u32;
    const PLAIN: u32 = DXGI_FORMAT_R8G8B8A8_UNORM.0 as u32;
    type Source = ID3D12Resource;
    type Image = ID3D12Resource;
    type Copier = Dx12Copier;

    fn unusable(why: String) -> XrError {
        XrError::NoD3D12(why)
    }

    fn source(texture: &wgpu::Texture) -> Result<ID3D12Resource, XrError> {
        // SAFETY: the pointer is only cloned (reference counted).
        unsafe { texture.as_hal::<Dx12>().map(|t| t.raw_resource().clone()) }.ok_or_else(not_dx12)
    }

    fn import(image: *mut c_void, size: (u32, u32)) -> Result<ID3D12Resource, XrError> {
        import_image(image, size)
    }

    fn copier(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<Dx12Copier, XrError> {
        Dx12Copier::new(device, queue)
    }

    fn run(copier: &mut Dx12Copier, pairs: &[(&ID3D12Resource, &ID3D12Resource)]) -> Result<(), XrError> {
        copier.record_and_run(pairs).map_err(|e| d3d_error("copying to the headset", e))
    }

    fn wait(copier: &Dx12Copier) {
        copier.wait_idle();
    }
}

fn not_dx12() -> XrError {
    XrError::NoD3D12("the renderer is not running on Direct3D 12".into())
}

fn raw_d3d12(device: &wgpu::Device, queue: &wgpu::Queue) -> Result<(ID3D12Device, ID3D12CommandQueue), XrError> {
    // SAFETY: the pointers are only cloned (reference counted).
    unsafe {
        let raw_device = device.as_hal::<Dx12>().ok_or_else(not_dx12)?.raw_device().clone();
        let raw_queue = queue.as_hal::<Dx12>().ok_or_else(not_dx12)?.as_raw().clone();
        Ok((raw_device, raw_queue))
    }
}

/// Takes a reference to a runtime's image after checking a raw copy into it is valid.
pub(crate) fn import_image(pointer: *mut c_void, size: (u32, u32)) -> Result<ID3D12Resource, XrError> {
    // SAFETY: the runtime gives live ID3D12Resource pointers; null is None here.
    let image = unsafe { ID3D12Resource::from_raw_borrowed(&pointer) }
        .cloned()
        .ok_or_else(|| XrError::Graphics("the runtime gave a null image".into()))?;
    // SAFETY: only reads the description.
    let desc = unsafe { image.GetDesc() };
    let same_bytes = [DXGI_FORMAT_R8G8B8A8_TYPELESS, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM_SRGB].contains(&desc.Format);
    if !same_bytes || desc.SampleDesc.Count != 1 || desc.Width < size.0 as u64 || desc.Height < size.1 {
        return Err(XrError::Graphics(format!(
            "unusable headset image: format {}, {} samples, {}x{}",
            desc.Format.0, desc.SampleDesc.Count, desc.Width, desc.Height
        )));
    }
    Ok(image)
}

// ---- Vulkan

fn vk_error(what: &str, e: vk::Result) -> XrError {
    XrError::Graphics(format!("{what}: {e:?}"))
}

fn not_vulkan() -> XrError {
    XrError::NoVulkan("the renderer is not running on Vulkan".into())
}

/// Copies on Vulkan, between COLOR_ATTACHMENT_OPTIMAL layouts.
pub(crate) struct VulkanCopier {
    device: ash::Device,
    queue: vk::Queue,
    pool: vk::CommandPool,
    /// The commands, their fence, and whether they were ever submitted.
    slots: [(vk::CommandBuffer, vk::Fence, bool); 3],
    next: usize,
}

/// What an image is used for on one side of a barrier.
type Use = (vk::PipelineStageFlags, vk::AccessFlags, vk::ImageLayout);
const DRAWN: Use = (
    vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT,
    vk::AccessFlags::from_raw(vk::AccessFlags::COLOR_ATTACHMENT_READ.as_raw() | vk::AccessFlags::COLOR_ATTACHMENT_WRITE.as_raw()),
    vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL,
);
const COPIED_TO: Use = (vk::PipelineStageFlags::TRANSFER, vk::AccessFlags::TRANSFER_WRITE, vk::ImageLayout::TRANSFER_DST_OPTIMAL);

impl VulkanCopier {
    /// `device` is a copy of wgpu's function table, which must outlive this.
    pub(crate) fn new(device: ash::Device, queue: vk::Queue, family: u32) -> Result<Self, vk::Result> {
        let pool_info = vk::CommandPoolCreateInfo::default().flags(vk::CommandPoolCreateFlags::RESET_COMMAND_BUFFER).queue_family_index(family);
        // SAFETY: plain object creation on a live device. `Drop` releases what
        // was made if a later step fails.
        unsafe {
            let pool = device.create_command_pool(&pool_info, None)?;
            let mut made = Self { device, queue, pool, slots: Default::default(), next: 0 };
            let info = vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(3);
            let commands = made.device.allocate_command_buffers(&info)?;
            for (slot, commands) in made.slots.iter_mut().zip(commands) {
                *slot = (commands, made.device.create_fence(&Default::default(), None)?, false);
            }
            Ok(made)
        }
    }

    pub(crate) fn run(&mut self, pairs: &[(&VulkanSource, &vk::Image)]) -> Result<(), vk::Result> {
        let layers = vk::ImageSubresourceLayers { aspect_mask: vk::ImageAspectFlags::COLOR, mip_level: 0, base_array_layer: 0, layer_count: 1 };
        let (device, slot) = (&self.device, &mut self.slots[self.next]);
        let turn = |from: Use, to: Use| {
            let barriers: Vec<_> = pairs
                .iter()
                .map(|(_, image)| {
                    vk::ImageMemoryBarrier::default()
                        .image(**image)
                        .src_access_mask(from.1)
                        .dst_access_mask(to.1)
                        .old_layout(from.2)
                        .new_layout(to.2)
                        .src_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .dst_queue_family_index(vk::QUEUE_FAMILY_IGNORED)
                        .subresource_range(vk::ImageSubresourceRange {
                            aspect_mask: vk::ImageAspectFlags::COLOR,
                            base_mip_level: 0,
                            level_count: 1,
                            base_array_layer: 0,
                            layer_count: 1,
                        })
                })
                .collect();
            // SAFETY: recorded into the buffer begun below.
            unsafe { device.cmd_pipeline_barrier(slot.0, from.0, to.0, vk::DependencyFlags::empty(), &[], &[], &barriers) };
        };
        // SAFETY: the fence wait means the GPU has finished with these commands.
        // All images outlive the work: wgpu's are released only after `wait_idle`,
        // the headset's by the runtime's own rules. The queue is ours alone here
        // (see the top of the file).
        unsafe {
            if slot.2 {
                device.wait_for_fences(&[slot.1], true, u64::MAX)?;
            }
            device.begin_command_buffer(slot.0, &vk::CommandBufferBeginInfo::default().flags(vk::CommandBufferUsageFlags::ONE_TIME_SUBMIT))?;
            turn(DRAWN, COPIED_TO);
            for (source, target) in pairs {
                let region = vk::ImageCopy::default().src_subresource(layers).dst_subresource(layers).extent(vk::Extent3D {
                    width: source.size.0,
                    height: source.size.1,
                    depth: 1,
                });
                device.cmd_copy_image(
                    slot.0,
                    source.image,
                    vk::ImageLayout::TRANSFER_SRC_OPTIMAL,
                    **target,
                    vk::ImageLayout::TRANSFER_DST_OPTIMAL,
                    &[region],
                );
            }
            turn(COPIED_TO, DRAWN);
            device.end_command_buffer(slot.0)?;
            // Between here and the submit nothing would ever signal the fence.
            slot.2 = false;
            device.reset_fences(&[slot.1])?;
            device.queue_submit(self.queue, &[vk::SubmitInfo::default().command_buffers(&[slot.0])], slot.1)?;
        }
        slot.2 = true;
        self.next = (self.next + 1) % 3;
        Ok(())
    }

    fn wait_idle(&self) {
        let fences: Vec<_> = self.slots.iter().filter(|s| s.2).map(|s| s.1).collect();
        if !fences.is_empty() {
            // SAFETY: the fences were submitted; a lost device returns at once.
            let _ = unsafe { self.device.wait_for_fences(&fences, true, u64::MAX) };
        }
    }
}

impl Drop for VulkanCopier {
    fn drop(&mut self) {
        self.wait_idle();
        // SAFETY: the GPU is done with them; null fences are allowed.
        unsafe {
            for slot in &self.slots {
                self.device.destroy_fence(slot.1, None);
            }
            self.device.destroy_command_pool(self.pool, None);
        }
    }
}

pub(crate) struct VulkanSource {
    pub(crate) image: vk::Image,
    pub(crate) size: (u32, u32),
}

impl Api for xr::Vulkan {
    const SRGB: u32 = vk::Format::R8G8B8A8_SRGB.as_raw() as u32;
    const PLAIN: u32 = vk::Format::R8G8B8A8_UNORM.as_raw() as u32;
    type Source = VulkanSource;
    type Image = vk::Image;
    type Copier = VulkanCopier;

    fn unusable(why: String) -> XrError {
        XrError::NoVulkan(why)
    }

    fn source(texture: &wgpu::Texture) -> Result<VulkanSource, XrError> {
        // SAFETY: the handle is only copied; `EyeTexture` keeps the texture.
        let image = unsafe { texture.as_hal::<Vulkan>().map(|t| t.raw_handle()) }.ok_or_else(not_vulkan)?;
        Ok(VulkanSource { image, size: (texture.width(), texture.height()) })
    }

    fn import(image: u64, _size: (u32, u32)) -> Result<vk::Image, XrError> {
        // Vulkan can't be asked what an image is like.
        if image == 0 {
            return Err(XrError::Graphics("the runtime gave a null image".into()));
        }
        Ok(vk::Image::from_raw(image))
    }

    fn copier(device: &wgpu::Device, _queue: &wgpu::Queue) -> Result<VulkanCopier, XrError> {
        // SAFETY: the function table and handles are only copied; `HeadsetCopier`
        // keeps the device.
        let (raw, queue, family) = unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or_else(not_vulkan)?;
            (hal.raw_device().clone(), hal.raw_queue(), hal.queue_family_index())
        };
        VulkanCopier::new(raw, queue, family).map_err(|e| vk_error("making the copy commands", e))
    }

    fn run(copier: &mut VulkanCopier, pairs: &[(&VulkanSource, &vk::Image)]) -> Result<(), XrError> {
        copier.run(pairs).map_err(|e| vk_error("copying to the headset", e))
    }

    fn wait(copier: &VulkanCopier) {
        copier.wait_idle();
    }
}

// ---- both

/// How long the headset may keep one of its images.
const IMAGE_WAIT: std::time::Duration = std::time::Duration::from_secs(1);

/// A swapchain and the texture the app draws for it.
struct Target<A: Api> {
    eye: EyeTexture<A>,
    images: Vec<A::Image>,
    swapchain: xr::Swapchain<A>,
}

impl<A: Api> Target<A> {
    fn new(session: &xr::Session<A>, device: &wgpu::Device, queue: &wgpu::Queue, format: u32, size: (u32, u32)) -> Result<Self, XrError> {
        let swapchain = session
            .create_swapchain(&xr::SwapchainCreateInfo {
                create_flags: xr::SwapchainCreateFlags::EMPTY,
                usage_flags: xr::SwapchainUsageFlags::COLOR_ATTACHMENT | xr::SwapchainUsageFlags::TRANSFER_DST | xr::SwapchainUsageFlags::SAMPLED,
                format,
                sample_count: 1,
                width: size.0,
                height: size.1,
                face_count: 1,
                array_size: 1,
                mip_count: 1,
            })
            .map_err(|e| xr_error("xrCreateSwapchain", e))?;
        let pointers = swapchain.enumerate_images().map_err(|e| xr_error("xrEnumerateSwapchainImages", e))?;
        let images = pointers.into_iter().map(|image| A::import(image, size)).collect::<Result<Vec<_>, _>>()?;
        Ok(Self { eye: EyeTexture::new(device, queue, size)?, images, swapchain })
    }

    /// The next headset image, ready to write. The game waits here: one that
    /// does not come in `IMAGE_WAIT` is an error.
    fn acquire(&mut self) -> Result<usize, XrError> {
        let index = self.swapchain.acquire_image().map_err(|e| xr_error("xrAcquireSwapchainImage", e))? as usize;
        let asked = std::time::Instant::now();
        self.swapchain.wait_image(xr::Duration::from_nanos(IMAGE_WAIT.as_nanos() as i64)).map_err(|e| xr_error("xrWaitSwapchainImage", e))?;
        // the crate takes the runtime's "timed out" for a success
        if asked.elapsed() >= IMAGE_WAIT {
            return Err(xr_error("xrWaitSwapchainImage", sys::Result::TIMEOUT_EXPIRED));
        }
        if index >= self.images.len() {
            return Err(XrError::OpenXr(format!("the runtime gave image {index} of {}", self.images.len())));
        }
        Ok(index)
    }

    fn sub_image(&self) -> xr::SwapchainSubImage<'_, A> {
        let (width, height) = self.eye.size();
        xr::SwapchainSubImage::new().swapchain(&self.swapchain).image_array_index(0).image_rect(xr::Rect2Di {
            offset: xr::Offset2Di { x: 0, y: 0 },
            extent: xr::Extent2Di { width: width as i32, height: height as i32 },
        })
    }
}

// ---------------------------------------------------------------- stage 1

/// What the runtime asks of the graphics; `make_graphics` sees to it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum XrNeeds {
    /// Vulkan (major, minor). `max` is the newest the runtime was tested with; a
    /// newer one is allowed.
    Vulkan { min: (u16, u16), max: (u16, u16) },
    /// The card, and a D3D_FEATURE_LEVEL value such as 0xb000 for 11.0.
    Dx12 { adapter: AdapterLuid, min_feature_level: i32 },
}

/// wgpu made as the runtime needs it.
pub struct XrGraphics {
    pub instance: wgpu::Instance,
    /// On the window given to `make_graphics`.
    pub surface: Option<wgpu::Surface<'static>>,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// A runtime with a headset, before any graphics device exists.
pub struct XrSystem {
    instance: xr::Instance,
    system: xr::SystemId,
    blend: xr::EnvironmentBlendMode,
    max_size: (u32, u32),
    /// The largest picture of any kind; 0 where the runtime does not say.
    max_picture: (u32, u32),
    pub runtime_name: String,
    pub needs: XrNeeds,
    /// Pixels per eye the runtime suggests.
    pub recommended_size: (u32, u32),
}

impl XrSystem {
    /// Loads the active runtime and looks for a headset. To try the other API,
    /// drop this one (and all made from it) first.
    pub fn start(app_name: &str, api: XrApi) -> Result<Self, XrError> {
        Self::from_entry(runtime()?, app_name, api)
    }

    pub(crate) fn from_entry(entry: xr::Entry, app_name: &str, api: XrApi) -> Result<Self, XrError> {
        if !apis_of(&entry)?.contains(&api) {
            let why = "the VR runtime doesn't support it".into();
            return Err(match api {
                XrApi::Vulkan => XrError::NoVulkan(why),
                XrApi::Dx12 => XrError::NoD3D12(why),
            });
        }
        let mut wanted = xr::ExtensionSet::default();
        match api {
            XrApi::Vulkan => wanted.khr_vulkan_enable = true,
            XrApi::Dx12 => wanted.khr_d3d12_enable = true,
        }
        // The crate asserts on longer names.
        let app_name: String = app_name.chars().filter(|c| c.is_ascii() && *c != '\0').take(100).collect();
        let info = xr::ApplicationInfo {
            application_name: &app_name,
            application_version: 1,
            engine_name: "wgpu",
            engine_version: 30,
            api_version: xr::Version::new(1, 0, 0),
        };
        let instance = entry
            .create_instance(&info, &wanted, &[], &())
            .map_err(|e| load_error(format!("xrCreateInstance returned {e:?}")))?;
        let runtime_name = instance.properties().map(|p| format!("{} {}", p.runtime_name, p.runtime_version)).unwrap_or_default();
        let system = instance.system(xr::FormFactor::HEAD_MOUNTED_DISPLAY).map_err(|e| match e {
            sys::Result::ERROR_FORM_FACTOR_UNAVAILABLE | sys::Result::ERROR_FORM_FACTOR_UNSUPPORTED => XrError::NoHeadset,
            e => xr_error("xrGetSystem", e),
        })?;
        let views = instance
            .enumerate_view_configuration_views(system, STEREO)
            .map_err(|e| xr_error("xrEnumerateViewConfigurationViews", e))?;
        let [left, _] = views[..] else {
            return Err(XrError::OpenXr(format!("the headset has {} views, not 2", views.len())));
        };
        let modes = instance
            .enumerate_environment_blend_modes(system, STEREO)
            .map_err(|e| xr_error("xrEnumerateEnvironmentBlendModes", e))?;
        let opaque = xr::EnvironmentBlendMode::OPAQUE;
        let blend = if modes.contains(&opaque) { opaque } else { modes.first().copied().unwrap_or(opaque) };
        let max_picture = instance
            .system_properties(system)
            .map(|p| (p.graphics_properties.max_swapchain_image_width, p.graphics_properties.max_swapchain_image_height))
            .unwrap_or_default();
        // Must be asked before a session is made.
        let needs = match api {
            XrApi::Vulkan => {
                let needs = instance
                    .graphics_requirements::<xr::Vulkan>(system)
                    .map_err(|e| XrError::NoVulkan(format!("xrGetVulkanGraphicsRequirementsKHR returned {e:?}")))?;
                let pair = |v: xr::Version| (v.major(), v.minor());
                XrNeeds::Vulkan { min: pair(needs.min_api_version_supported), max: pair(needs.max_api_version_supported) }
            }
            XrApi::Dx12 => {
                let needs = instance
                    .graphics_requirements::<xr::D3D12>(system)
                    .map_err(|e| XrError::NoD3D12(format!("xrGetD3D12GraphicsRequirementsKHR returned {e:?}")))?;
                XrNeeds::Dx12 {
                    adapter: AdapterLuid { low: needs.adapter_luid.LowPart, high: needs.adapter_luid.HighPart },
                    min_feature_level: needs.min_feature_level,
                }
            }
        };
        Ok(Self {
            instance,
            system,
            blend,
            max_size: (left.max_image_rect_width, left.max_image_rect_height),
            max_picture,
            runtime_name,
            needs,
            recommended_size: (left.recommended_image_rect_width, left.recommended_image_rect_height),
        })
    }

    /// wgpu's objects on the headset's card. `desc` gives the flags and options
    /// (its backends don't matter), `window` a window to draw in too, and
    /// `device` the features and limits the app wants of the adapter.
    pub fn make_graphics(
        &self,
        mut desc: wgpu::InstanceDescriptor,
        window: Option<wgpu::SurfaceTarget<'static>>,
        device: impl FnOnce(&wgpu::Adapter) -> wgpu::DeviceDescriptor<'static>,
    ) -> Result<XrGraphics, XrError> {
        let (instance, adapter) = match self.needs {
            XrNeeds::Dx12 { adapter, .. } => {
                desc.backends = wgpu::Backends::DX12;
                let instance = wgpu::Instance::new(desc);
                let adapter = find_adapter(&instance, adapter)?;
                (instance, adapter)
            }
            XrNeeds::Vulkan { min, .. } => self.make_vulkan(&desc, min)?,
        };
        let surface = window
            .map(|w| instance.create_surface(w))
            .transpose()
            .map_err(|e| XrError::Graphics(format!("no surface on the window: {e}")))?;
        if surface.as_ref().is_some_and(|s| !adapter.is_surface_supported(s)) {
            return Err(XrError::WrongAdapter("the headset's card can't draw in the game's window".into()));
        }
        let desc = device(&adapter);
        let (device, queue) = match self.needs {
            XrNeeds::Dx12 { .. } => ready(adapter.request_device(&desc))
                .ok_or_else(|| XrError::Graphics("no device".into()))?
                .map_err(|e| XrError::Graphics(format!("no device: {e}")))?,
            XrNeeds::Vulkan { .. } => self.make_vulkan_device(&adapter, &desc)?,
        };
        Ok(XrGraphics { instance, surface, adapter, device, queue })
    }

    fn make_vulkan(&self, desc: &wgpu::InstanceDescriptor, min: (u16, u16)) -> Result<(wgpu::Instance, wgpu::Adapter), XrError> {
        let min = vk::make_api_version(0, min.0.into(), min.1.into(), 0);
        let wanted = self
            .instance
            .vulkan_legacy_instance_extensions(self.system)
            .map_err(|e| xr_error("xrGetVulkanInstanceExtensionsKHR", e))?;
        let wanted = extension_names(&wanted);
        let mut missing = Vec::new();
        let hal_desc = wgpu::hal::InstanceDescriptor {
            name: "wgpu",
            flags: desc.flags,
            memory_budget_thresholds: desc.memory_budget_thresholds,
            backend_options: desc.backend_options.clone(),
            telemetry: None,
            display: None,
        };
        // SAFETY: the callback only adds extensions the driver lists.
        let hal = unsafe {
            wgpu::hal::vulkan::Instance::init_with_callback(
                &hal_desc,
                Some(Box::new(|args| {
                    let has = args.entry.enumerate_instance_extension_properties(None).unwrap_or_default();
                    let has = |name: &CStr| has.iter().any(|e| e.extension_name_as_c_str() == Ok(name));
                    missing = add_extensions(args.extensions, &wanted, has);
                })),
            )
        }
        .map_err(|e| XrError::NoVulkan(format!("{e}")))?;
        no_missing(&missing)?;
        let shared = hal.shared_instance();
        // wgpu-hal asks for 1.3 at most.
        enough_vulkan(shared.instance_api_version().min(vk::API_VERSION_1_3), min)?;
        // SAFETY: a live instance made with the runtime's extensions.
        let card = unsafe { self.instance.vulkan_graphics_device(self.system, handle_pointer(shared.raw_instance().handle())) }
            .map_err(|e| xr_error("xrGetVulkanGraphicsDeviceKHR", e))?;
        let mut exposed = (!card.is_null())
            .then(|| hal.expose_adapter(vk::PhysicalDevice::from_raw(card as u64)))
            .flatten()
            .ok_or_else(|| XrError::NoVulkan("wgpu can't use the headset's card".into()))?;
        enough_vulkan(exposed.adapter.physical_device_capabilities().properties().api_version, min)?;
        // wgpu lowers these on adapters it finds itself, because its checks of
        // indirect draws count in 32 bits; asking a device for more panics.
        let (limits, top) = (&mut exposed.capabilities.limits, u64::from(u32::MAX));
        limits.max_buffer_size = limits.max_buffer_size.min(top);
        limits.max_uniform_buffer_binding_size = limits.max_uniform_buffer_binding_size.min(top);
        limits.max_storage_buffer_binding_size =
            limits.max_storage_buffer_binding_size.min(top & !(u64::from(wgpu::wgt::STORAGE_BINDING_SIZE_ALIGNMENT) - 1));
        // SAFETY: wgpu becomes the only owner of `hal`, and the adapter is its own.
        unsafe {
            let instance = wgpu::Instance::from_hal::<Vulkan>(hal);
            let adapter = instance.create_adapter_from_hal(exposed);
            Ok((instance, adapter))
        }
    }

    fn vulkan_device_extensions(&self) -> Result<Vec<CString>, XrError> {
        let names = self.instance.vulkan_legacy_device_extensions(self.system).map_err(|e| xr_error("xrGetVulkanDeviceExtensionsKHR", e))?;
        Ok(extension_names(&names))
    }

    fn make_vulkan_device(&self, adapter: &wgpu::Adapter, desc: &wgpu::DeviceDescriptor<'_>) -> Result<(wgpu::Device, wgpu::Queue), XrError> {
        // `request_device` checks these three; making a device this way doesn't.
        let refused = |why: String| Err(XrError::Graphics(format!("no device: {why}")));
        let lacking = desc.required_features - adapter.features();
        if !lacking.is_empty() {
            return refused(format!("the card lacks {lacking}"));
        }
        if desc.required_features.intersects(wgpu::Features::all_experimental_mask()) && !desc.experimental_features.is_enabled() {
            return refused("experimental features are not enabled".into());
        }
        if !desc.required_limits.check_limits(&adapter.limits()) {
            return refused("the card's limits are too low".into());
        }

        // wgpu-hal turns timeline semaphores on wherever the card has them, which
        // some runtimes count on without saying so. Of the extensions a runtime
        // names, this is the other one that does nothing without its feature; a
        // driver that lists it has the feature.
        let mut sync2 = vk::PhysicalDeviceSynchronization2Features::default().synchronization2(true);
        let wanted = self.vulkan_device_extensions()?;
        let mut missing = Vec::new();
        // SAFETY: the callback only adds extensions and a feature the card has.
        let open = unsafe {
            let hal = adapter.as_hal::<Vulkan>().ok_or_else(not_vulkan)?;
            let card = hal.physical_device_capabilities();
            let sync2 = &mut sync2;
            let missing = &mut missing;
            let wanted = &wanted;
            hal.open_with_callback(
                desc.required_features,
                &desc.required_limits,
                &desc.memory_hints,
                Some(Box::new(move |args| {
                    *missing = add_extensions(args.extensions, wanted, |name| card.supports_extension(name));
                    if args.extensions.contains(&ash::khr::synchronization2::NAME) {
                        *args.create_info = std::mem::take(args.create_info).push_next(sync2);
                    }
                })),
            )
        }
        .map_err(|e| XrError::Graphics(format!("no device: {e}")))?;
        no_missing(&missing)?;
        // SAFETY: just made from this adapter, with this descriptor.
        unsafe { adapter.create_device_from_hal::<Vulkan>(open, desc) }.map_err(|e| XrError::Graphics(format!("no device: {e}")))
    }

    /// Stage 2: the session on the device from `make_graphics` (on Direct3D 12
    /// any device on the headset's card will do). `render_scale` multiplies the
    /// recommended eye size (1.0 = as recommended).
    pub fn open_session(&self, device: &wgpu::Device, queue: &wgpu::Queue, render_scale: f32) -> Result<XrSession, XrError> {
        Ok(XrSession(match self.needs {
            XrNeeds::Dx12 { adapter, min_feature_level } => {
                let parts = self.open_dx12(device, queue, adapter, min_feature_level)?;
                Either::Dx12(Session::new(self, parts, device, queue, render_scale)?)
            }
            XrNeeds::Vulkan { .. } => {
                let parts = self.open_vulkan(device)?;
                Either::Vulkan(Session::new(self, parts, device, queue, render_scale)?)
            }
        }))
    }

    fn open_vulkan(&self, device: &wgpu::Device) -> Result<Parts<xr::Vulkan>, XrError> {
        // SAFETY: the handles are only read here, and `Session` keeps the device
        // until after the OpenXR session is destroyed.
        unsafe {
            let hal = device.as_hal::<Vulkan>().ok_or_else(not_vulkan)?;
            let has = hal.enabled_device_extensions();
            let missing: Vec<_> = self.vulkan_device_extensions()?.into_iter().filter(|name| !has.contains(&name.as_c_str())).collect();
            no_missing(&missing)?;
            let instance = handle_pointer(hal.shared_instance().raw_instance().handle());
            let physical_device = handle_pointer(hal.raw_physical_device());
            let card = self
                .instance
                .vulkan_graphics_device(self.system, instance)
                .map_err(|e| xr_error("xrGetVulkanGraphicsDeviceKHR", e))?;
            if card != physical_device {
                return Err(XrError::WrongAdapter("it must be started on the headset's card".into()));
            }
            self.instance
                .create_session::<xr::Vulkan>(
                    self.system,
                    &xr::vulkan::SessionCreateInfo {
                        instance,
                        physical_device,
                        device: handle_pointer(hal.raw_device().handle()),
                        queue_family_index: hal.queue_family_index(),
                        queue_index: hal.queue_index(),
                    },
                )
                .map_err(|e| xr_error("xrCreateSession", e))
        }
    }

    fn open_dx12(&self, device: &wgpu::Device, queue: &wgpu::Queue, adapter: AdapterLuid, min_feature_level: i32) -> Result<Parts<xr::D3D12>, XrError> {
        let (raw_device, raw_queue) = raw_d3d12(device, queue)?;
        // SAFETY: only reads the adapter's id.
        let luid = unsafe { raw_device.GetAdapterLuid() };
        if (AdapterLuid { low: luid.LowPart, high: luid.HighPart }) != adapter {
            return Err(XrError::WrongAdapter("it must be started on the headset's card".into()));
        }
        if !has_feature_level(&raw_device, min_feature_level) {
            return Err(XrError::NoD3D12(format!("the headset needs feature level {min_feature_level:#x}")));
        }
        // SAFETY: both pointers are live and `Session` keeps the device and
        // queue until after the session is destroyed.
        unsafe {
            self.instance.create_session::<xr::D3D12>(
                self.system,
                &xr::d3d::SessionCreateInfoD3D12 { device: raw_device.as_raw().cast(), queue: raw_queue.as_raw().cast() },
            )
        }
        .map_err(|e| xr_error("xrCreateSession", e))
    }
}

/// An OpenXR session as the crate hands it out.
type Parts<A> = (xr::Session<A>, xr::FrameWaiter, xr::FrameStream<A>);

/// The names in a runtime's space-separated list.
fn extension_names(list: &str) -> Vec<CString> {
    list.split([' ', '\0']).filter(|name| !name.is_empty()).filter_map(|name| CString::new(name).ok()).collect()
}

/// Adds what the runtime wants and isn't in `list` yet; returns what `has` says
/// isn't there to be had.
fn add_extensions(list: &mut Vec<&'static CStr>, wanted: &[CString], has: impl Fn(&CStr) -> bool) -> Vec<CString> {
    let mut missing = Vec::new();
    for name in wanted {
        if list.contains(&name.as_c_str()) {
        } else if has(name) {
            // wgpu-hal keeps names for the life of the process. A few bytes, once
            // each time VR starts.
            list.push(Box::leak(name.clone().into_boxed_c_str()));
        } else {
            missing.push(name.clone());
        }
    }
    missing
}

fn no_missing(missing: &[CString]) -> Result<(), XrError> {
    if missing.is_empty() {
        return Ok(());
    }
    let names: Vec<_> = missing.iter().map(|name| name.to_string_lossy()).collect();
    Err(XrError::NoVulkan(format!("the headset needs {}", names.join(", "))))
}

fn enough_vulkan(has: u32, min: u32) -> Result<(), XrError> {
    let text = |v| format!("{}.{}", vk::api_version_major(v), vk::api_version_minor(v));
    let pair = |v| (vk::api_version_major(v), vk::api_version_minor(v));
    if pair(has) < pair(min) {
        return Err(XrError::NoVulkan(format!("the headset needs version {}, this has {}", text(min), text(has))));
    }
    Ok(())
}

/// Vulkan's instance, card and device handles are pointers.
fn handle_pointer(handle: impl vk::Handle) -> *const c_void {
    handle.as_raw() as usize as *const c_void
}

impl<A: Api> Session<A> {
    fn new(system: &XrSystem, (session, waiter, stream): Parts<A>, device: &wgpu::Device, queue: &wgpu::Queue, render_scale: f32) -> Result<Self, XrError> {
        let space = session
            .create_reference_space(xr::ReferenceSpaceType::LOCAL, xr::Posef::IDENTITY)
            .map_err(|e| xr_error("xrCreateReferenceSpace", e))?;
        let head = session
            .create_reference_space(xr::ReferenceSpaceType::VIEW, xr::Posef::IDENTITY)
            .map_err(|e| xr_error("xrCreateReferenceSpace", e))?;

        let formats = session.enumerate_swapchain_formats().map_err(|e| xr_error("xrEnumerateSwapchainFormats", e))?;
        let format = [A::SRGB, A::PLAIN]
            .into_iter()
            .find(|f| formats.contains(f))
            .ok_or_else(|| A::unusable(format!("no usable headset image format in {formats:?}")))?;
        let size = scaled_size(system.recommended_size, system.max_size, render_scale);
        let eyes = [
            Target::new(&session, device, queue, format, size)?,
            Target::new(&session, device, queue, format, size)?,
        ];
        Ok(Self {
            copier: HeadsetCopier::new(device, queue)?,
            eyes,
            panel: None,
            max_picture: system.max_picture,
            input: Input::new(&system.instance, &session).inspect_err(|e| eprintln!("VR: no motion controllers: {e:?}")).ok(),
            controllers: String::new(),
            space,
            head,
            stream,
            waiter,
            session,
            instance: system.instance.clone(),
            events: xr::EventDataBuffer::new(),
            blend: system.blend,
            format,
            machine: Machine::default(),
            states: Vec::new(),
            baseline: Baseline::IDENTITY,
            // Forward starts where the player looks first.
            recentre_from: Some(i64::MIN),
            poses: [xr::Posef::IDENTITY; 2],
            // (a usual pair of eyes until the runtime says)
            held_poses: [-0.032, 0.032].map(|x| to_posef(Vec3::new(x, 0.0, 0.0), Quat::IDENTITY)),
            device: device.clone(),
            queue: queue.clone(),
        })
    }
}

fn has_feature_level(device: &ID3D12Device, level: i32) -> bool {
    let wanted = [D3D_FEATURE_LEVEL(level)];
    let mut data = D3D12_FEATURE_DATA_FEATURE_LEVELS { NumFeatureLevels: 1, pFeatureLevelsRequested: wanted.as_ptr(), ..Default::default() };
    // SAFETY: `data` is the struct this query takes, with its size.
    let answer = unsafe {
        device.CheckFeatureSupport(D3D12_FEATURE_FEATURE_LEVELS, (&raw mut data).cast(), size_of_val(&data) as u32)
    };
    answer.is_ok() && data.MaxSupportedFeatureLevel.0 >= level
}

/// `size` made no larger than `max`, its shape kept (0: no largest).
fn within(size: (u32, u32), max: (u32, u32)) -> (u32, u32) {
    let size = (size.0.max(1), size.1.max(1));
    let k = |s: u32, m: u32| if m == 0 { 1.0 } else { (m as f64 / s as f64).min(1.0) };
    let k = k(size.0, max.0).min(k(size.1, max.1));
    let one = |s: u32| ((s as f64 * k) as u32).max(1);
    if k < 1.0 { (one(size.0), one(size.1)) } else { size }
}

fn scaled_size(recommended: (u32, u32), max: (u32, u32), scale: f32) -> (u32, u32) {
    let scale = if scale.is_finite() { scale.clamp(0.25, 4.0) } else { 1.0 };
    let one = |size: u32, max: u32| ((size as f32 * scale).round() as u32).clamp(1, max.max(1));
    (one(recommended.0, max.0), one(recommended.1, max.1))
}

// ---------------------------------------------------------------- stage 2

/// One eye of a frame.
pub struct XrEye {
    pub fov: EyeFov,
    /// Metres from the recentred seat: x right, y up, -z forward.
    pub position: Vec3,
    pub orientation: Quat,
    /// Draw here; `EYE_FORMAT`, `size` pixels.
    pub view: wgpu::TextureView,
    /// The view's texture, for example to mirror an eye on the monitor.
    pub texture: wgpu::Texture,
    pub size: (u32, u32),
}

impl XrEye {
    /// World to eye.
    pub fn view_matrix(&self) -> Mat4 {
        Mat4::from_rotation_translation(self.orientation, self.position).inverse()
    }
}

/// A started frame. Give it to `end_frame`; a dropped one is discarded by the
/// runtime at the next `begin_frame`.
pub struct XrFrame {
    /// False: the headset won't show this frame, so don't draw it.
    pub should_render: bool,
    pub display_time_ns: i64,
    pub display_period_ns: i64,
    /// Left, right.
    pub eyes: [XrEye; 2],
    /// The controllers as they will be then.
    pub hands: Hands,
    /// As the runtime gave them; sent back unchanged.
    poses: [xr::Posef; 2],
    /// Held to the head (`XrSession::begin_frame`): the poses are the view's.
    locked: bool,
    fovs: [xr::Fovf; 2],
}

/// Where to show the panel texture this frame.
#[derive(Debug, Clone, Copy)]
pub struct XrPanel {
    /// The panel's centre, in the same space as the eyes.
    pub position: Vec3,
    /// Identity faces a player looking forward (the panel's front is its +Z).
    pub orientation: Quat,
    /// Width and height in metres.
    pub size: (f32, f32),
    /// Whether the texture's colours are already multiplied by its alpha.
    pub premultiplied: bool,
}

/// The session with the headset.
pub struct XrSession(Either);

enum Either {
    Vulkan(Session<xr::Vulkan>),
    Dx12(Session<xr::D3D12>),
}

/// Calls the session, whichever API it is on.
macro_rules! either {
    ($either:expr, $session:ident => $call:expr) => {
        match $either {
            Either::Vulkan($session) => $call,
            Either::Dx12($session) => $call,
        }
    };
}

impl XrSession {
    pub fn api(&self) -> XrApi {
        match self.0 {
            Either::Vulkan(_) => XrApi::Vulkan,
            Either::Dx12(_) => XrApi::Dx12,
        }
    }

    /// Handles the runtime's events. Call once per loop, between frames.
    pub fn poll(&mut self) -> XrStatus {
        either!(&mut self.0, s => s.poll())
    }

    /// The states seen since the last call, for a log.
    pub fn take_states(&mut self) -> Vec<String> {
        either!(&mut self.0, s => s.take_states())
    }

    /// Asks the runtime to close VR; `poll` later returns `Ended(Exited)`.
    pub fn request_exit(&mut self) -> Result<(), XrError> {
        either!(&mut self.0, s => s.request_exit())
    }

    /// Makes where the player looks now "forward" and where the head is now the
    /// origin, from the next tracked frame on.
    pub fn recentre(&mut self) {
        either!(&mut self.0, s => s.recentre())
    }

    /// Pixels per eye.
    pub fn eye_size(&self) -> (u32, u32) {
        either!(&self.0, s => s.eye_size())
    }

    /// False if the runtime only offered a plain UNORM format: colours may look
    /// washed out in the headset.
    pub fn colours_exact(&self) -> bool {
        either!(&self.0, s => s.colours_exact())
    }

    /// Waits for the headset (this paces the loop), starts a frame and says where
    /// the eyes will be when it is shown. `locked`: from the head itself, not
    /// the seat, the eyes, the controllers and what is shown, so that moving
    /// the head moves nothing of it.
    pub fn begin_frame(&mut self, locked: bool) -> Result<XrFrame, XrError> {
        either!(&mut self.0, s => s.begin_frame(locked))
    }

    /// Makes (or resizes) the flat panel's texture and returns the view to draw
    /// it in. The texture keeps its content between frames.
    /// Smaller, in the same shape, where the runtime takes none so large: the
    /// view's own texture says.
    pub fn make_panel(&mut self, width: u32, height: u32) -> Result<wgpu::TextureView, XrError> {
        either!(&mut self.0, s => s.make_panel(width, height))
    }

    /// Shakes both controllers at `strength` (0..1) for `ms`; 0 stops them.
    pub fn rumble(&self, strength: f32, ms: i64) {
        either!(&self.0, s => s.rumble(strength, ms))
    }

    /// The kind of controller each hand holds, as the runtime names it, when it
    /// changed since the last call; for a log.
    pub fn take_controllers(&mut self) -> Option<String> {
        either!(&mut self.0, s => s.take_controllers())
    }

    /// Ends the frame. Submit the drawing to the wgpu queue first. `eyes_drawn`
    /// false leaves the world out; `panel` needs `make_panel` before it. Nothing
    /// is shown when `should_render` was false.
    pub fn end_frame(&mut self, frame: XrFrame, eyes_drawn: bool, panel: Option<XrPanel>) -> Result<(), XrError> {
        either!(&mut self.0, s => s.end_frame(frame, eyes_drawn, panel))
    }
}

// ---------------------------------------------------------------- controllers

/// The motion controllers' actions. A session takes its actions once, before
/// its first frame, so all are made here whether or not they are used.
struct Input {
    set: xr::ActionSet,
    hands: [xr::Path; 2],
    /// Each hand's pointing pose.
    aim: [xr::Space; 2],
    stick: xr::Action<xr::Vector2f>,
    trigger: xr::Action<f32>,
    squeeze: xr::Action<f32>,
    /// In `hands::button`'s order.
    buttons: [xr::Action<bool>; 4],
    /// Each hand's buttons that were up at the last read.
    up: [u8; 2],
    shake: xr::Action<xr::Haptic>,
}

impl Input {
    fn new<A: Api>(instance: &xr::Instance, session: &xr::Session<A>) -> xr::Result<Input> {
        let set = instance.create_action_set("play", "Playing", 0)?;
        let hands = [instance.string_to_path("/user/hand/left")?, instance.string_to_path("/user/hand/right")?];
        let aim = set.create_action::<xr::Posef>("aim", "Point", &hands)?;
        let stick = set.create_action("stick", "Walk and turn", &hands)?;
        let trigger = set.create_action("trigger", "Select", &hands)?;
        let squeeze = set.create_action("grip", "Grip", &hands)?;
        let buttons = [
            set.create_action("stick_press", "Stick pressed", &hands)?,
            set.create_action("lower", "Lower button", &hands)?,
            set.create_action("upper", "Upper button", &hands)?,
            set.create_action("menu", "Menu", &hands)?,
        ];
        let shake = set.create_action::<xr::Haptic>("shake", "Vibration", &hands)?;
        let [stick_press, lower, upper, menu] = &buttons;

        // A profile the runtime doesn't know is passed over: another may do.
        let mut taken = Err(sys::Result::ERROR_PATH_UNSUPPORTED);
        for (profile, inputs) in PROFILES {
            let mut bindings = Vec::new();
            for (side, action, path) in inputs.iter() {
                for (_, hand) in ["left", "right"].iter().enumerate().filter(|(i, _)| side.is_none_or(|s| s == *i)) {
                    let p = instance.string_to_path(&format!("/user/hand/{hand}/{path}"))?;
                    bindings.push(match action {
                        Does::Aim => xr::Binding::new(&aim, p),
                        Does::Stick => xr::Binding::new(&stick, p),
                        Does::Trigger => xr::Binding::new(&trigger, p),
                        Does::Squeeze => xr::Binding::new(&squeeze, p),
                        Does::StickPress => xr::Binding::new(stick_press, p),
                        Does::Lower => xr::Binding::new(lower, p),
                        Does::Upper => xr::Binding::new(upper, p),
                        Does::Menu => xr::Binding::new(menu, p),
                        Does::Shake => xr::Binding::new(&shake, p),
                    });
                }
            }
            match instance.suggest_interaction_profile_bindings(instance.string_to_path(profile)?, &bindings) {
                Ok(()) => taken = Ok(()),
                Err(e) => eprintln!("VR: {profile} not taken: {e:?}"),
            }
        }
        taken?;
        session.attach_action_sets(&[&set])?;
        let space = |i: usize| aim.create_space(session, hands[i], xr::Posef::IDENTITY);
        Ok(Input { aim: [space(0)?, space(1)?], set, hands, stick, trigger, squeeze, buttons, up: [0; 2], shake })
    }

    /// The controllers at `time`. Not `live` while the headset's own menu has
    /// them: the runtime then says every action is inactive.
    fn read<A: Api>(&mut self, session: &xr::Session<A>, seat: &xr::Space, time: xr::Time, baseline: Baseline) -> xr::Result<Hands> {
        session.sync_actions(&[(&self.set).into()])?;
        let mut out = Hands::default();
        for (i, h) in out.hand.iter_mut().enumerate() {
            let hand = self.hands[i];
            let (stick, trigger, squeeze) = (self.stick.state(session, hand)?, self.trigger.state(session, hand)?, self.squeeze.state(session, hand)?);
            out.live |= trigger.is_active;
            if stick.is_active {
                h.stick = [stick.current_state.x, stick.current_state.y];
            }
            h.trigger = if trigger.is_active { trigger.current_state } else { 0.0 };
            h.squeeze = if squeeze.is_active { squeeze.current_state } else { 0.0 };
            let was_up = std::mem::take(&mut self.up[i]);
            for (k, b) in self.buttons.iter().enumerate() {
                let s = b.state(session, hand)?;
                self.up[i] |= ((s.is_active && !s.current_state) as u8) << k;
                // (up both times and changed: pressed and let go between, a
                // press of one frame)
                let between = s.changed_since_last_sync && was_up & 1 << k != 0;
                h.buttons |= ((s.is_active && (s.current_state || between)) as u8) << k;
            }
            let at = self.aim[i].locate(seat, time)?;
            let sure = xr::SpaceLocationFlags::POSITION_VALID | xr::SpaceLocationFlags::ORIENTATION_VALID;
            if at.location_flags.contains(sure) {
                let (p, q) = from_posef(at.pose);
                h.aim = Some(baseline.to_app(p, q));
            }
        }
        Ok(out)
    }

    /// A vibration that fails is not worth ending VR for.
    fn rumble<A: Api>(&self, session: &xr::Session<A>, strength: f32, ms: i64) {
        for hand in self.hands {
            let _ = if strength > 0.0 && ms > 0 {
                let v = xr::HapticVibration::new()
                    .amplitude(strength.min(1.0))
                    .frequency(xr::FREQUENCY_UNSPECIFIED)
                    .duration(xr::Duration::from_nanos(ms.min(2000) * 1_000_000));
                self.shake.apply_feedback(session, hand, &v)
            } else {
                self.shake.stop_feedback(session, hand)
            };
        }
    }
}

#[derive(Clone, Copy)]
enum Does {
    Aim,
    Stick,
    Trigger,
    Squeeze,
    StickPress,
    Lower,
    Upper,
    Menu,
    Shake,
}

type Inputs = &'static [(Option<usize>, Does, &'static str)];

/// The controllers bound for, each hand's (0 left, 1 right, none both). A
/// runtime plays another kind through one of these.
const PROFILES: &[(&str, Inputs)] = &[
    (
        "/interaction_profiles/oculus/touch_controller",
        &[
            (None, Does::Aim, "input/aim/pose"),
            (None, Does::Stick, "input/thumbstick"),
            (None, Does::StickPress, "input/thumbstick/click"),
            (None, Does::Trigger, "input/trigger/value"),
            (None, Does::Squeeze, "input/squeeze/value"),
            (Some(0), Does::Lower, "input/x/click"),
            (Some(0), Does::Upper, "input/y/click"),
            (Some(0), Does::Menu, "input/menu/click"),
            (Some(1), Does::Lower, "input/a/click"),
            (Some(1), Does::Upper, "input/b/click"),
            (None, Does::Shake, "output/haptic"),
        ],
    ),
    (
        // no menu button of the game's: Y held is the start menu too
        "/interaction_profiles/valve/index_controller",
        &[
            (None, Does::Aim, "input/aim/pose"),
            (None, Does::Stick, "input/thumbstick"),
            (None, Does::StickPress, "input/thumbstick/click"),
            (None, Does::Trigger, "input/trigger/value"),
            (None, Does::Squeeze, "input/squeeze/value"),
            (None, Does::Lower, "input/a/click"),
            (None, Does::Upper, "input/b/click"),
            (None, Does::Shake, "output/haptic"),
        ],
    ),
    (
        "/interaction_profiles/khr/simple_controller",
        &[
            (None, Does::Aim, "input/aim/pose"),
            (None, Does::Trigger, "input/select/click"),
            (None, Does::Menu, "input/menu/click"),
            (None, Does::Shake, "output/haptic"),
        ],
    ),
];

// Dropped top to bottom: the copier first, because it waits for the GPU.
struct Session<A: Api> {
    copier: HeadsetCopier<A>,
    eyes: [Target<A>; 2],
    panel: Option<Target<A>>,
    max_picture: (u32, u32),
    /// None where the runtime takes no controllers: VR goes on without.
    input: Option<Input>,
    controllers: String,
    space: xr::Space,
    /// The head's own, for a locked frame.
    head: xr::Space,
    stream: xr::FrameStream<A>,
    waiter: xr::FrameWaiter,
    session: xr::Session<A>,
    instance: xr::Instance,
    events: xr::EventDataBuffer,
    blend: xr::EnvironmentBlendMode,
    format: u32,
    machine: Machine,
    states: Vec<xr::SessionState>,
    baseline: Baseline,
    /// Recentre on the first tracked frame shown at or after this time.
    recentre_from: Option<i64>,
    poses: [xr::Posef; 2],
    /// The eyes from the head.
    held_poses: [xr::Posef; 2],
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl<A: Api> Session<A> {
    fn poll(&mut self) -> XrStatus {
        while self.machine.ended.is_none() {
            let step = match self.instance.poll_event(&mut self.events) {
                Ok(None) => break,
                Ok(Some(xr::Event::SessionStateChanged(e))) => {
                    self.states.push(e.state());
                    self.machine.on_state(e.state())
                }
                Ok(Some(xr::Event::InstanceLossPending(_))) => {
                    self.machine.end(XrEnd::Lost);
                    Step::None
                }
                // The player recentred with the headset's own button.
                Ok(Some(xr::Event::ReferenceSpaceChangePending(e))) => {
                    if e.reference_space_type() == xr::ReferenceSpaceType::LOCAL {
                        self.recentre_from = Some(e.change_time().as_nanos());
                    }
                    Step::None
                }
                Ok(Some(_)) => Step::None,
                Err(e) => {
                    self.fail("xrPollEvent", e);
                    break;
                }
            };
            let result = match step {
                Step::None => Ok(()),
                Step::Begin => self.session.begin(STEREO).map(drop).map_err(|e| ("xrBeginSession", e)),
                Step::End => self.session.end().map(drop).map_err(|e| ("xrEndSession", e)),
            };
            if let Err((call, e)) = result {
                self.fail(call, e);
            }
        }
        self.machine.status()
    }

    /// Records a failure as the end of VR, so `poll` reports it too.
    fn fail(&mut self, call: &str, code: sys::Result) -> XrError {
        self.end_with(xr_error(call, code))
    }

    fn end_with(&mut self, error: XrError) -> XrError {
        self.machine.end(match error {
            XrError::Lost(_) => XrEnd::Lost,
            ref e => XrEnd::Failed(e.clone()),
        });
        error
    }

    fn take_states(&mut self) -> Vec<String> {
        self.states.drain(..).map(|s| format!("{s:?}")).collect()
    }

    fn request_exit(&mut self) -> Result<(), XrError> {
        self.session.request_exit().map_err(|e| xr_error("xrRequestExitSession", e))
    }

    fn recentre(&mut self) {
        self.recentre_from = Some(i64::MIN);
    }

    fn rumble(&self, strength: f32, ms: i64) {
        if let Some(i) = &self.input {
            i.rumble(&self.session, strength, ms);
        }
    }

    fn take_controllers(&mut self) -> Option<String> {
        let input = self.input.as_ref()?;
        let name = |hand: &xr::Path| {
            let p = self.session.current_interaction_profile(*hand).ok().filter(|p| *p != xr::Path::NULL)?;
            self.instance.path_to_string(p).ok()
        };
        let [l, r] = input.hands.each_ref().map(|h| name(h).unwrap_or_else(|| "none".into()));
        let now = format!("left {l}, right {r}");
        (std::mem::replace(&mut self.controllers, now.clone()) != now).then_some(now)
    }

    fn eye_size(&self) -> (u32, u32) {
        self.eyes[0].eye.size()
    }

    fn colours_exact(&self) -> bool {
        self.format == A::SRGB
    }

    fn begin_frame(&mut self, locked: bool) -> Result<XrFrame, XrError> {
        if !self.machine.running {
            return Err(XrError::NotRunning);
        }
        let state = self.waiter.wait().map_err(|e| self.fail("xrWaitFrame", e))?;
        self.stream.begin().map_err(|e| self.fail("xrBeginFrame", e))?;
        let time = state.predicted_display_time;
        let space = if locked { &self.head } else { &self.space };
        let located = self.session.locate_views(STEREO, time, space);
        let (flags, views) = match located {
            Ok((flags, views)) if views.len() == 2 => (flags, views),
            other => {
                // A started frame has to be ended.
                let _ = self.stream.end(time, self.blend, &[]);
                return Err(match other {
                    Err(e) => self.fail("xrLocateViews", e),
                    Ok((_, views)) => self.end_with(XrError::OpenXr(format!("{} views, not 2", views.len()))),
                });
            }
        };

        // Untracked parts keep their last good value.
        let turned = flags.contains(xr::ViewStateFlags::ORIENTATION_VALID);
        let placed = flags.contains(xr::ViewStateFlags::POSITION_VALID);
        let kept = if locked { &mut self.held_poses } else { &mut self.poses };
        for (kept, view) in kept.iter_mut().zip(&views) {
            if turned {
                kept.orientation = view.pose.orientation;
            }
            if placed {
                kept.position = view.pose.position;
            }
        }
        let poses = *kept;
        if !locked && turned && placed && self.recentre_from.is_some_and(|from| time.as_nanos() >= from) {
            let ((left, turn), (right, _)) = (from_posef(poses[0]), from_posef(poses[1]));
            self.baseline = Baseline::from_head((left + right) / 2.0, turn);
            self.recentre_from = None;
        }
        let baseline = if locked { Baseline::IDENTITY } else { self.baseline };
        let eye = |i: usize| {
            let (position, orientation) = from_posef(poses[i]);
            let (position, orientation) = baseline.to_app(position, orientation);
            let target = &self.eyes[i].eye;
            XrEye {
                fov: EyeFov::from_angles(views[i].fov),
                position,
                orientation,
                view: target.view.clone(),
                texture: target.texture.clone(),
                size: target.size(),
            }
        };
        Ok(XrFrame {
            should_render: state.should_render,
            display_time_ns: time.as_nanos(),
            display_period_ns: state.predicted_display_period.as_nanos(),
            eyes: [eye(0), eye(1)],
            hands: self.input.as_mut().and_then(|i| i.read(&self.session, if locked { &self.head } else { &self.space }, time, baseline).ok()).unwrap_or_default(),
            poses,
            locked,
            fovs: [views[0].fov, views[1].fov],
        })
    }

    fn make_panel(&mut self, width: u32, height: u32) -> Result<wgpu::TextureView, XrError> {
        let size = within((width, height), self.max_picture);
        if self.panel.as_ref().is_none_or(|p| p.eye.size() != size) {
            self.copier.wait_idle();
            self.panel = None;
            self.panel = Some(Target::new(&self.session, &self.device, &self.queue, self.format, size)?);
        }
        self.panel.as_ref().map(|p| p.eye.view.clone()).ok_or(XrError::NotRunning)
    }

    fn end_frame(&mut self, frame: XrFrame, eyes_drawn: bool, panel: Option<XrPanel>) -> Result<(), XrError> {
        if !self.machine.running {
            return Err(XrError::NotRunning);
        }
        let time = xr::Time::from_nanos(frame.display_time_ns);
        let eyes_drawn = eyes_drawn && frame.should_render;
        let panel = panel.filter(|_| frame.should_render && self.panel.is_some());
        if let Err(error) = self.hand_over(eyes_drawn, panel.is_some()) {
            let _ = self.stream.end(time, self.blend, &[]);
            return Err(self.end_with(error));
        }

        let eye = |i: usize| {
            xr::CompositionLayerProjectionView::new().pose(frame.poses[i]).fov(frame.fovs[i]).sub_image(self.eyes[i].sub_image())
        };
        let views = [eye(0), eye(1)];
        let (space, baseline) = if frame.locked { (&self.head, Baseline::IDENTITY) } else { (&self.space, self.baseline) };
        let world = xr::CompositionLayerProjection::new().space(space).views(&views);
        let quad = panel.zip(self.panel.as_ref()).map(|(at, target)| {
            let (position, orientation) = baseline.to_runtime(at.position, at.orientation.normalize());
            let blend = xr::CompositionLayerFlags::BLEND_TEXTURE_SOURCE_ALPHA;
            let flags = if at.premultiplied { blend } else { blend | xr::CompositionLayerFlags::UNPREMULTIPLIED_ALPHA };
            xr::CompositionLayerQuad::new()
                .layer_flags(flags)
                .space(space)
                .eye_visibility(xr::EyeVisibility::BOTH)
                .sub_image(target.sub_image())
                .pose(to_posef(position, orientation))
                .size(xr::Extent2Df { width: at.size.0, height: at.size.1 })
        });
        let mut layers: Vec<&xr::CompositionLayerBase<'_, A>> = Vec::with_capacity(2);
        if eyes_drawn {
            layers.push(&world);
        }
        if let Some(quad) = &quad {
            layers.push(quad);
        }
        let ended = self.stream.end(time, self.blend, &layers);
        ended.map_err(|e| self.fail("xrEndFrame", e))
    }

    /// Copies what the app drew into the next headset images and releases them.
    fn hand_over(&mut self, eyes: bool, panel: bool) -> Result<(), XrError> {
        let eye_targets = if eyes { &mut self.eyes[..] } else { &mut [] };
        let panel_target = if panel { self.panel.as_mut() } else { None };
        let mut targets: Vec<&mut Target<A>> = eye_targets.iter_mut().chain(panel_target).collect();
        if targets.is_empty() {
            return Ok(());
        }
        let indices = targets.iter_mut().map(|t| t.acquire()).collect::<Result<Vec<_>, _>>()?;
        let pairs: Vec<_> = targets.iter().zip(&indices).map(|(t, &i)| (&t.eye, &t.images[i])).collect();
        self.copier.copy(&pairs)?;
        for target in targets {
            target.swapchain.release_image().map_err(|e| xr_error("xrReleaseSwapchainImage", e))?;
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- tests

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::{FRAC_PI_2, PI};

    fn manifest(library: &str) -> Result<RuntimeLibrary, XrError> {
        let text = serde_json::json!({"file_format_version": "1.0.0", "runtime": {"library_path": library}}).to_string();
        parse_manifest(Path::new("C:\\VR\\rt\\openxr.json"), &text)
    }

    #[test]
    fn manifest_paths() {
        let path = |library| manifest(library).unwrap().path;
        assert_eq!(path("D:\\other\\rt.dll"), PathBuf::from("D:\\other\\rt.dll"));
        assert_eq!(path("D:/other/rt.dll"), PathBuf::from("D:\\other\\rt.dll"));
        assert_eq!(path(".\\bin\\rt.dll"), PathBuf::from("C:\\VR\\rt\\.\\bin\\rt.dll"));
        assert_eq!(path("../rt.dll"), PathBuf::from("C:\\VR\\rt\\..\\rt.dll"));
        // A bare name is not tied to the manifest's folder.
        assert_eq!(path("rt.dll"), PathBuf::from("rt.dll"));
    }

    #[test]
    fn manifest_contents() {
        let at = Path::new("C:\\VR\\openxr.json");
        for bad in ["", "{", "[]", "{}", r#"{"runtime":{}}"#, r#"{"runtime":{"library_path":7}}"#, r#"{"runtime":{"library_path":""}}"#] {
            assert!(matches!(parse_manifest(at, bad), Err(XrError::RuntimeLoad(_))), "{bad:?}");
        }
        let good = "\u{feff}{\"runtime\":{\"library_path\":\"a.dll\",\"functions\":{\"xrNegotiateLoaderRuntimeInterface\":\"other\"}}}";
        assert_eq!(parse_manifest(at, good).unwrap().negotiate, "other");
        assert_eq!(manifest("a.dll").unwrap().negotiate, "xrNegotiateLoaderRuntimeInterface");
    }

    #[test]
    fn negotiation_checks() {
        unsafe extern "system" fn get(_: sys::Instance, _: *const std::ffi::c_char, _: *mut Option<sys::pfn::VoidFunction>) -> sys::Result {
            sys::Result::ERROR_FUNCTION_UNSUPPORTED
        }
        macro_rules! runtime {
            ($interface:expr, $major:expr, $get:expr, $code:expr) => {{
                unsafe extern "system" fn f(l: *const sys::NegotiateLoaderInfo, r: *mut sys::NegotiateRuntimeRequest) -> sys::Result {
                    // SAFETY: `negotiate_with` passes live structs.
                    let (l, r) = unsafe { (&*l, &mut *r) };
                    // The C structs' sizes on 64-bit Windows.
                    assert_eq!((l.struct_type.into_raw(), l.struct_version, l.struct_size), (1, 1, 40));
                    assert_eq!((r.struct_type.into_raw(), r.struct_version, r.struct_size), (3, 1, 40));
                    r.runtime_interface_version = $interface;
                    r.runtime_api_version = sys::Version::new($major, 1, 0);
                    r.get_instance_proc_addr = $get;
                    $code
                }
                negotiate_with(f)
            }};
        }
        assert!(runtime!(1, 1, Some(get), sys::Result::SUCCESS).is_ok());
        assert!(runtime!(2, 1, Some(get), sys::Result::SUCCESS).is_err());
        assert!(runtime!(1, 2, Some(get), sys::Result::SUCCESS).is_err());
        assert!(runtime!(1, 1, None, sys::Result::SUCCESS).is_err());
        assert!(runtime!(1, 1, Some(get), sys::Result::ERROR_INITIALIZATION_FAILED).is_err());
    }

    #[test]
    fn extension_lists() {
        let wanted = extension_names("VK_a VK_b  VK_c\0");
        assert_eq!(wanted, [c"VK_a", c"VK_b", c"VK_c"].map(CString::from));
        assert!(extension_names("").is_empty());
        let mut list = vec![c"VK_own", c"VK_b"];
        // Already there: neither added twice nor looked up.
        let missing = add_extensions(&mut list, &wanted, |name| name == c"VK_a");
        assert_eq!((list, missing), (vec![c"VK_own", c"VK_b", c"VK_a"], vec![CString::from(c"VK_c")]));
        assert_eq!(no_missing(&[]), Ok(()));
        assert!(matches!(no_missing(&[c"VK_c".into()]), Err(XrError::NoVulkan(why)) if why.contains("VK_c")));
    }

    #[test]
    fn vulkan_versions() {
        let v = |major, minor, patch| vk::make_api_version(0, major, minor, patch);
        assert_eq!(enough_vulkan(v(1, 3, 0), v(1, 1, 0)), Ok(()));
        // The patch number doesn't count.
        assert_eq!(enough_vulkan(v(1, 2, 0), v(1, 2, 170)), Ok(()));
        assert!(enough_vulkan(v(1, 1, 300), v(1, 2, 0)).is_err());
        assert!(enough_vulkan(v(1, 9, 0), v(2, 0, 0)).is_err());
    }

    #[test]
    fn luid_needs_both_halves() {
        let luid = |low, high| AdapterLuid { low, high };
        let cards = vec![("a", Some(luid(5, 1))), ("vulkan", None), ("b", Some(luid(5, 0))), ("c", Some(luid(6, 0)))];
        let pick = |want| pick_luid(cards.clone(), want, |c| c.1).map(|c| c.0);
        assert_eq!(pick(luid(5, 0)), Some("b"));
        assert_eq!(pick(luid(6, 0)), Some("c"));
        assert_eq!(pick(luid(6, 1)), None);
    }

    #[test]
    fn fov_tangents_and_projection() {
        let fov = EyeFov::from_angles(xr::Fovf { angle_left: -PI / 4.0, angle_right: 0.5, angle_up: 0.6, angle_down: -0.7 });
        assert!((fov.left + 1.0).abs() < 1e-6 && (fov.right - 0.5463).abs() < 1e-4);
        assert!((fov.up - 0.6841).abs() < 1e-4 && (fov.down + 0.8423).abs() < 1e-4);
        // The field's corners land on the picture's corners, near and far on 0 and 1.
        let projection = fov.projection(0.1, 100.0);
        let low = projection.project_point3(Vec3::new(fov.left, fov.down, -1.0) * 0.1);
        let high = projection.project_point3(Vec3::new(fov.right, fov.up, -1.0) * 100.0);
        assert!(low.abs_diff_eq(Vec3::new(-1.0, -1.0, 0.0), 1e-4), "{low}");
        assert!(high.abs_diff_eq(Vec3::new(1.0, 1.0, 1.0), 1e-4), "{high}");
        // Lopsided: straight ahead is not the middle.
        assert!(projection.project_point3(Vec3::new(0.0, 0.0, -1.0)).x > 0.2);
    }

    #[test]
    fn recentre_maths() {
        // Looking left (+90 degrees about y), up a bit, head tilted, off to a side.
        let head = Vec3::new(1.0, 1.5, 2.0);
        let turn = Quat::from_rotation_y(FRAC_PI_2) * Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.3);
        let base = Baseline::from_head(head, turn);
        assert!(base.yaw.abs_diff_eq(Quat::from_rotation_y(FRAC_PI_2), 1e-5));
        let (position, orientation) = base.to_app(head, turn);
        assert!(position.length() < 1e-6);
        // Pitch and roll are the player's own and stay.
        assert!(orientation.abs_diff_eq(Quat::from_rotation_x(0.4) * Quat::from_rotation_z(0.3), 1e-5));
        // Leaning towards the new forward, runtime -x, is app -z.
        let (forward, _) = base.to_app(head + Vec3::NEG_X, turn);
        assert!(forward.abs_diff_eq(Vec3::NEG_Z, 1e-5), "{forward}");
        let (back, back_turn) = base.to_runtime(forward, orientation);
        assert!(back.abs_diff_eq(head + Vec3::NEG_X, 1e-5) && back_turn.abs_diff_eq(turn, 1e-5));
        // Straight down and straight up still give the way the body faces.
        for pitch in [-FRAC_PI_2, FRAC_PI_2, -1.55, 1.55] {
            let yaw = Quat::from_rotation_y(0.7);
            let found = Baseline::from_head(head, yaw * Quat::from_rotation_x(pitch)).yaw;
            assert!(found.abs_diff_eq(yaw, 1e-3), "pitch {pitch}: {found}");
        }
    }

    #[test]
    fn state_machine() {
        use xr::SessionState as S;
        let mut m = Machine::default();
        assert_eq!((m.on_state(S::IDLE), m.status()), (Step::None, XrStatus::Waiting));
        assert_eq!((m.on_state(S::READY), m.status()), (Step::Begin, XrStatus::Running));
        assert_eq!(m.on_state(S::READY), Step::None);
        for state in [S::SYNCHRONIZED, S::VISIBLE, S::FOCUSED, S::VISIBLE] {
            assert_eq!((m.on_state(state), m.status()), (Step::None, XrStatus::Running));
        }
        // Headset taken off and put on again.
        assert_eq!((m.on_state(S::STOPPING), m.status()), (Step::End, XrStatus::Waiting));
        assert_eq!(m.on_state(S::STOPPING), Step::None);
        assert_eq!((m.on_state(S::IDLE), m.on_state(S::READY)), (Step::None, Step::Begin));
        assert_eq!((m.on_state(S::STOPPING), m.on_state(S::EXITING)), (Step::End, Step::None));
        assert_eq!(m.status(), XrStatus::Ended(XrEnd::Exited));
        // An ending is final, and the first one counts.
        assert_eq!((m.on_state(S::READY), m.on_state(S::LOSS_PENDING)), (Step::None, Step::None));
        assert_eq!(m.status(), XrStatus::Ended(XrEnd::Exited));

        let mut m = Machine::default();
        m.on_state(S::READY);
        assert_eq!(m.on_state(S::LOSS_PENDING), Step::None);
        assert_eq!(m.status(), XrStatus::Ended(XrEnd::Lost));
    }

    #[test]
    fn eye_size_scale() {
        assert_eq!(scaled_size((2000, 2200), (4000, 4000), 1.0), (2000, 2200));
        assert_eq!(scaled_size((2000, 2200), (4000, 4000), 0.5), (1000, 1100));
        assert_eq!(scaled_size((2000, 2200), (3000, 4000), 2.0), (3000, 4000));
        assert_eq!(scaled_size((2000, 2200), (4000, 4000), f32::NAN), (2000, 2200));
    }
}
