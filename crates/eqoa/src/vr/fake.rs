//! A small OpenXR runtime for the tests, with real Direct3D 12 or Vulkan
//! images. It checks call order and hands its images over as render targets,
//! sRGB-typed, like a real one.

use std::collections::VecDeque;
use std::ffi::{CStr, c_char, c_void};
use std::sync::{Mutex, MutexGuard};

use ash::vk;
use ash::vk::Handle as _;
use glam::{Quat, Vec3};
use openxr::sys;
use openxr::sys::Handle as _;
use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::core::Interface;

use super::xr::*;
use render::wgpu;

type R = sys::Result;
pub const OK: R = R::SUCCESS;

// ---------------------------------------------------------------- the runtime

#[derive(Clone, Copy)]
pub enum Told {
    State(sys::SessionState),
    InstanceLoss,
    SpaceChange(i64),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Layer {
    World { poses: [sys::Posef; 2], fovs: [sys::Fovf; 2], chains: [u64; 2] },
    Panel { pose: sys::Posef, size: (f32, f32), chain: u64, flags: u64 },
}

#[derive(Clone)]
pub enum Image {
    Dx12(ID3D12Resource),
    Vulkan(vk::Image, vk::DeviceMemory),
}

/// The Vulkan objects the app gave the runtime.
#[derive(Clone)]
pub struct VulkanDevice {
    instance: ash::Instance,
    card: vk::PhysicalDevice,
    device: ash::Device,
    queue: vk::Queue,
    family: u32,
}

pub struct Chain {
    images: Vec<Image>,
    size: (u32, u32),
    next: usize,
    acquired: Option<usize>,
    waited: bool,
    released: Option<usize>,
}

pub struct Mock {
    pub luid: AdapterLuid,
    pub apis: Vec<XrApi>,
    /// Extensions asked of the app's Vulkan, and the version.
    pub instance_needs: String,
    pub device_needs: String,
    pub min_vulkan: (u16, u16),
    /// Take the other graphics card.
    pub other_card: bool,
    pub asked_needs: bool,
    pub vk_instance: usize,
    pub vulkan: Option<VulkanDevice>,
    pub headset: bool,
    pub formats: Vec<i64>,
    pub size: (u32, u32),
    /// The largest swapchain.
    pub max_picture: (u32, u32),
    /// The images never come: what each wait for one was given, in ns.
    pub stuck: bool,
    pub waits: Vec<i64>,
    pub device: Option<ID3D12Device>,
    pub queue: usize,
    pub told: VecDeque<Told>,
    pub chains: Vec<Chain>,
    pub running: bool,
    /// 0 idle, 1 waited, 2 begun.
    pub phase: u8,
    pub time: i64,
    pub should_render: bool,
    pub tracked: bool,
    pub head: (Vec3, Quat),
    pub frames: Vec<Vec<Layer>>,
    /// The space each layer of the last frame was given in.
    pub spaces: Vec<u64>,
    pub calls: Vec<&'static str>,
    pub lose_session: bool,
    /// The next session end is a pause, not the exit.
    pub pause: bool,
    /// How many frames were begun; each ended is in `frames`.
    pub begun: usize,
    /// Every path asked for, its number its place and one.
    pub paths: Vec<String>,
    /// The actions by name, the same way.
    pub actions: Vec<String>,
    /// What each controller kind was bound to: action, input.
    pub bound: Vec<(String, Vec<(String, String)>)>,
    /// Controller kinds this runtime doesn't know.
    pub unknown: Vec<&'static str>,
    pub attached: bool,
    /// The controllers there, and the game's (not the headset's menu's).
    pub focused: bool,
    /// Each action held: action, hand (0 left), value.
    pub inputs: Vec<(&'static str, usize, [f32; 2])>,
    /// Each button changed since the last sync, whatever it is now.
    pub changed: Vec<(&'static str, usize)>,
    pub aims: [(Vec3, Quat); 2],
    /// Vibrations: hand, strength, ms; stopped, 0 and 0.
    pub shakes: Vec<(usize, f32, i64)>,
}

static MOCK: Mutex<Option<Mock>> = Mutex::new(None);
static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

pub fn mock<T>(f: impl FnOnce(&mut Mock) -> T) -> T {
    f(MOCK.lock().unwrap_or_else(|e| e.into_inner()).as_mut().expect("mock set up"))
}

pub const EYE_GAP: f32 = 0.064;
/// The two spaces: the room's, and the head's own, which moves with it.
pub const SEAT: u64 = 3;
pub const HEAD: u64 = 4;

impl Mock {
    fn poses(&self) -> [sys::Posef; 2] {
        [-0.5, 0.5].map(|side| {
            let (at, q) = (self.head.0 + self.head.1 * Vec3::X * EYE_GAP * side, self.head.1);
            sys::Posef {
                orientation: sys::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w },
                position: sys::Vector3f { x: at.x, y: at.y, z: at.z },
            }
        })
    }

    fn fovs() -> [sys::Fovf; 2] {
        // Lopsided like a headset's: more view outwards than towards the nose.
        let left = sys::Fovf { angle_left: -0.9, angle_right: 0.7, angle_up: 0.75, angle_down: -0.85 };
        [left, sys::Fovf { angle_left: -0.7, angle_right: 0.9, ..left }]
    }
}

/// The two-call idiom.
unsafe fn fill<T: Copy>(items: &[T], room: u32, count: *mut u32, out: *mut T) -> R {
    // SAFETY: the caller passes OpenXR's own arguments: `out` has `room` items.
    unsafe {
        *count = items.len() as u32;
        if room == 0 {
            return OK;
        }
        if (room as usize) < items.len() {
            return R::ERROR_SIZE_INSUFFICIENT;
        }
        std::ptr::copy_nonoverlapping(items.as_ptr(), out, items.len());
    }
    OK
}

// SAFETY, for every function below: the pointers come from the openxr crate,
// which passes live structs of the types OpenXR gives.

pub fn extension_name(api: XrApi) -> &'static [u8] {
    match api {
        XrApi::Vulkan => b"XR_KHR_vulkan_enable",
        XrApi::Dx12 => b"XR_KHR_D3D12_enable",
    }
}

unsafe extern "system" fn extensions(_: *const c_char, room: u32, count: *mut u32, out: *mut sys::ExtensionProperties) -> R {
    let names = mock(|m| m.apis.iter().map(|&api| extension_name(api)).chain([&b"XR_KHR_D3D11_enable"[..]]).collect::<Vec<_>>());
    let list: Vec<_> = names
        .into_iter()
        .map(|name| {
            // SAFETY: all-zero is valid for this struct.
            let mut e: sys::ExtensionProperties = unsafe { std::mem::zeroed() };
            e.ty = sys::ExtensionProperties::TYPE;
            e.extension_version = 1;
            for (to, from) in e.extension_name.iter_mut().zip(name) {
                *to = *from as c_char;
            }
            e
        })
        .collect();
    unsafe { fill(&list, room, count, out) }
}

unsafe extern "system" fn create_instance(info: *const sys::InstanceCreateInfo, out: *mut sys::Instance) -> R {
    unsafe {
        assert_eq!((*info).enabled_extension_count, 1);
        let name = CStr::from_ptr(*(*info).enabled_extension_names).to_bytes();
        assert!(mock(|m| m.apis.iter().any(|&api| extension_name(api) == name)));
        *out = sys::Instance::from_raw(1);
    }
    OK
}

unsafe extern "system" fn instance_properties(_: sys::Instance, out: *mut sys::InstanceProperties) -> R {
    unsafe {
        (*out).runtime_version = sys::Version::new(1, 2, 3);
        (*out).runtime_name[0] = b'M' as c_char;
        (*out).runtime_name[1] = 0;
    }
    OK
}

unsafe extern "system" fn get_system(_: sys::Instance, _: *const sys::SystemGetInfo, out: *mut sys::SystemId) -> R {
    if !mock(|m| m.headset) {
        return R::ERROR_FORM_FACTOR_UNAVAILABLE;
    }
    unsafe { *out = sys::SystemId::from_raw(7) };
    OK
}

unsafe extern "system" fn system_properties(_: sys::Instance, _: sys::SystemId, out: *mut sys::SystemProperties) -> R {
    let (width, height) = mock(|m| m.max_picture);
    unsafe {
        (*out).graphics_properties.max_swapchain_image_width = width;
        (*out).graphics_properties.max_swapchain_image_height = height;
    }
    OK
}

unsafe extern "system" fn view_sizes(_: sys::Instance, _: sys::SystemId, _: sys::ViewConfigurationType, room: u32, count: *mut u32, out: *mut sys::ViewConfigurationView) -> R {
    let (width, height) = mock(|m| m.size);
    let one = sys::ViewConfigurationView {
        ty: sys::ViewConfigurationView::TYPE,
        next: std::ptr::null_mut(),
        recommended_image_rect_width: width,
        max_image_rect_width: 4096,
        recommended_image_rect_height: height,
        max_image_rect_height: 4096,
        recommended_swapchain_sample_count: 4,
        max_swapchain_sample_count: 4,
    };
    unsafe { fill(&[one, one], room, count, out) }
}

unsafe extern "system" fn blend_modes(_: sys::Instance, _: sys::SystemId, _: sys::ViewConfigurationType, room: u32, count: *mut u32, out: *mut sys::EnvironmentBlendMode) -> R {
    unsafe { fill(&[sys::EnvironmentBlendMode::ADDITIVE, sys::EnvironmentBlendMode::OPAQUE], room, count, out) }
}

unsafe extern "system" fn requirements(_: sys::Instance, _: sys::SystemId, out: *mut sys::GraphicsRequirementsD3D12KHR) -> R {
    let luid = mock(|m| m.luid);
    unsafe {
        (*out).adapter_luid.LowPart = luid.low;
        (*out).adapter_luid.HighPart = luid.high;
        (*out).min_feature_level = 0xb000;
    }
    OK
}

/// Vulkan 1.0 calls through the loader DLL, as a runtime would make them.
pub fn vulkan_entry() -> &'static ash::Entry {
    static ENTRY: std::sync::OnceLock<ash::Entry> = std::sync::OnceLock::new();
    // SAFETY: loads the system's Vulkan loader.
    ENTRY.get_or_init(|| unsafe { ash::Entry::load() }.expect("Vulkan"))
}

unsafe extern "system" fn vulkan_requirements(_: sys::Instance, _: sys::SystemId, out: *mut sys::GraphicsRequirementsVulkanKHR) -> R {
    mock(|m| {
        m.asked_needs = true;
        unsafe {
            (*out).min_api_version_supported = sys::Version::new(m.min_vulkan.0, m.min_vulkan.1, 0);
            // Lower than wgpu's 1.3: allowed.
            (*out).max_api_version_supported = sys::Version::new(1, 2, 0);
        }
    });
    OK
}

unsafe extern "system" fn vulkan_instance_extensions(_: sys::Instance, _: sys::SystemId, room: u32, count: *mut u32, out: *mut c_char) -> R {
    let text = mock(|m| m.instance_needs.clone()) + "\0";
    unsafe { fill(text.as_bytes(), room, count, out.cast()) }
}

unsafe extern "system" fn vulkan_device_extensions(_: sys::Instance, _: sys::SystemId, room: u32, count: *mut u32, out: *mut c_char) -> R {
    let text = mock(|m| m.device_needs.clone()) + "\0";
    unsafe { fill(text.as_bytes(), room, count, out.cast()) }
}

/// The cards, a separate one before one built into the processor.
pub fn cards(instance: &ash::Instance) -> Vec<vk::PhysicalDevice> {
    // SAFETY: only reads.
    unsafe {
        let mut cards = instance.enumerate_physical_devices().unwrap();
        cards.sort_by_key(|&c| instance.get_physical_device_properties(c).device_type != vk::PhysicalDeviceType::DISCRETE_GPU);
        cards
    }
}

unsafe extern "system" fn vulkan_card(_: sys::Instance, _: sys::SystemId, vk_instance: *const c_void, out: *mut *const c_void) -> R {
    let (asked, other) = mock(|m| {
        m.vk_instance = vk_instance as usize;
        (m.asked_needs, m.other_card)
    });
    if !asked {
        return R::ERROR_GRAPHICS_REQUIREMENTS_CALL_MISSING;
    }
    unsafe {
        let instance = ash::Instance::load(vulkan_entry().static_fn(), vk::Instance::from_raw(vk_instance as u64));
        *out = cards(&instance)[other as usize].as_raw() as *const c_void;
    }
    OK
}

unsafe extern "system" fn create_session(_: sys::Instance, info: *const sys::SessionCreateInfo, out: *mut sys::Session) -> R {
    unsafe {
        *out = sys::Session::from_raw(2);
        let next = (*info).next;
        if *next.cast::<sys::StructureType>() == sys::GraphicsBindingVulkanKHR::TYPE {
            let binding = &*next.cast::<sys::GraphicsBindingVulkanKHR>();
            assert_eq!(binding.instance as usize, mock(|m| m.vk_instance));
            let instance = ash::Instance::load(vulkan_entry().static_fn(), vk::Instance::from_raw(binding.instance as u64));
            let device = ash::Device::load(instance.fp_v1_0(), vk::Device::from_raw(binding.device as u64));
            let queue = device.get_device_queue(binding.queue_family_index, binding.queue_index);
            let card = vk::PhysicalDevice::from_raw(binding.physical_device as u64);
            mock(|m| {
                m.queue = queue.as_raw() as usize;
                m.vulkan = Some(VulkanDevice { instance, card, device, queue, family: binding.queue_family_index });
            });
            return OK;
        }
        let binding = &*next.cast::<sys::GraphicsBindingD3D12KHR>();
        assert!(binding.ty == sys::GraphicsBindingD3D12KHR::TYPE && !binding.queue.is_null());
        let pointer: *mut c_void = binding.device.cast();
        mock(|m| {
            m.device = ID3D12Device::from_raw_borrowed(&pointer).cloned();
            m.queue = binding.queue as usize;
        });
    }
    OK
}

unsafe extern "system" fn create_space(_: sys::Session, info: *const sys::ReferenceSpaceCreateInfo, out: *mut sys::Space) -> R {
    unsafe {
        *out = sys::Space::from_raw(match (*info).reference_space_type {
            sys::ReferenceSpaceType::LOCAL => SEAT,
            sys::ReferenceSpaceType::VIEW => HEAD,
            other => panic!("{other:?}"),
        });
    }
    OK
}

unsafe extern "system" fn formats(_: sys::Session, room: u32, count: *mut u32, out: *mut i64) -> R {
    let list = mock(|m| m.formats.clone());
    unsafe { fill(&list, room, count, out) }
}

unsafe extern "system" fn create_chain(_: sys::Session, info: *const sys::SwapchainCreateInfo, out: *mut sys::Swapchain) -> R {
    let info = unsafe { *info };
    mock(|m| {
        assert!(m.formats.contains(&info.format));
        assert_eq!((info.sample_count, info.array_size, info.mip_count, info.face_count), (1, 1, 1, 1));
        let size = (info.width, info.height);
        let image = || match &m.vulkan {
            Some(vulkan) => vulkan_image(vulkan, vk::Format::from_raw(info.format as i32), size),
            None => Image::Dx12(headset_image(m.device.as_ref().unwrap(), DXGI_FORMAT(info.format as i32), size)),
        };
        m.chains.push(Chain {
            images: (0..3).map(|_| image()).collect(),
            size: (info.width, info.height),
            next: 0,
            acquired: None,
            waited: false,
            released: None,
        });
        unsafe { *out = sys::Swapchain::from_raw(m.chains.len() as u64) };
    });
    OK
}

pub fn chain<T>(id: sys::Swapchain, f: impl FnOnce(&mut Chain) -> T) -> T {
    mock(|m| f(&mut m.chains[id.into_raw() as usize - 1]))
}

unsafe extern "system" fn chain_images(id: sys::Swapchain, room: u32, count: *mut u32, out: *mut sys::SwapchainImageBaseHeader) -> R {
    let images = chain(id, |c| c.images.clone());
    let next = std::ptr::null_mut();
    if let Image::Vulkan(..) = images[0] {
        let list: Vec<_> = images
            .iter()
            .filter_map(|i| if let Image::Vulkan(image, _) = i { Some(image.as_raw()) } else { None })
            .map(|image| sys::SwapchainImageVulkanKHR { ty: sys::SwapchainImageVulkanKHR::TYPE, next, image })
            .collect();
        return unsafe { fill(&list, room, count, out.cast()) };
    }
    let list: Vec<_> = images
        .iter()
        .filter_map(|i| if let Image::Dx12(image) = i { Some(image.as_raw()) } else { None })
        .map(|p| sys::SwapchainImageD3D12KHR { ty: sys::SwapchainImageD3D12KHR::TYPE, next, texture: p.cast() })
        .collect();
    unsafe { fill(&list, room, count, out.cast()) }
}

/// The app has waited for its copies, so the images can go at once.
unsafe extern "system" fn destroy_chain(id: sys::Swapchain) -> R {
    // Nothing there if a failing test set the mock up again.
    let (images, vulkan) = mock(|m| {
        let chain = m.chains.get_mut(id.into_raw() as usize - 1);
        (chain.map(|c| std::mem::take(&mut c.images)).unwrap_or_default(), m.vulkan.clone())
    });
    for image in images {
        if let (Image::Vulkan(image, memory), Some(v)) = (image, &vulkan) {
            unsafe { free_image(v, image, memory) };
        }
    }
    OK
}

unsafe extern "system" fn acquire(id: sys::Swapchain, _: *const sys::SwapchainImageAcquireInfo, out: *mut u32) -> R {
    chain(id, |c| {
        if c.acquired.is_some() {
            return R::ERROR_CALL_ORDER_INVALID;
        }
        c.acquired = Some(c.next);
        unsafe { *out = c.next as u32 };
        c.next = (c.next + 1) % c.images.len();
        OK
    })
}

unsafe extern "system" fn wait_image(id: sys::Swapchain, info: *const sys::SwapchainImageWaitInfo) -> R {
    let given = unsafe { (*info).timeout.as_nanos() };
    let stuck = mock(|m| {
        m.waits.push(given);
        m.stuck
    });
    if stuck {
        std::thread::sleep(std::time::Duration::from_nanos(given.clamp(0, 2_000_000_000) as u64));
        return R::TIMEOUT_EXPIRED;
    }
    chain(id, |c| {
        if c.acquired.is_none() || std::mem::replace(&mut c.waited, true) { R::ERROR_CALL_ORDER_INVALID } else { OK }
    })
}

unsafe extern "system" fn release(id: sys::Swapchain, _: *const sys::SwapchainImageReleaseInfo) -> R {
    chain(id, |c| {
        if !std::mem::take(&mut c.waited) {
            return R::ERROR_CALL_ORDER_INVALID;
        }
        c.released = c.acquired.take();
        OK
    })
}

unsafe extern "system" fn begin_session(_: sys::Session, info: *const sys::SessionBeginInfo) -> R {
    unsafe { assert_eq!((*info).primary_view_configuration_type, sys::ViewConfigurationType::PRIMARY_STEREO) };
    mock(|m| {
        m.calls.push("begin session");
        m.running = true;
        for state in [sys::SessionState::SYNCHRONIZED, sys::SessionState::VISIBLE, sys::SessionState::FOCUSED] {
            m.told.push_back(Told::State(state));
        }
    });
    OK
}

unsafe extern "system" fn end_session(_: sys::Session) -> R {
    mock(|m| {
        m.calls.push("end session");
        m.running = false;
        let pause = std::mem::take(&mut m.pause);
        m.told.extend([Some(sys::SessionState::IDLE), (!pause).then_some(sys::SessionState::EXITING)].into_iter().flatten().map(Told::State));
    });
    OK
}

unsafe extern "system" fn request_exit(_: sys::Session) -> R {
    mock(|m| {
        if !m.running {
            return R::ERROR_SESSION_NOT_RUNNING;
        }
        m.told.push_back(Told::State(sys::SessionState::STOPPING));
        OK
    })
}

unsafe extern "system" fn wait_frame(_: sys::Session, _: *const sys::FrameWaitInfo, out: *mut sys::FrameState) -> R {
    mock(|m| {
        if m.lose_session {
            return R::ERROR_SESSION_LOST;
        }
        if !m.running || m.phase == 1 {
            return R::ERROR_CALL_ORDER_INVALID;
        }
        m.phase = 1;
        m.time += 11_000_000;
        unsafe {
            (*out).predicted_display_time = sys::Time::from_nanos(m.time);
            (*out).predicted_display_period = sys::Duration::from_nanos(11_000_000);
            (*out).should_render = m.should_render.into();
        }
        OK
    })
}

unsafe extern "system" fn begin_frame(_: sys::Session, _: *const sys::FrameBeginInfo) -> R {
    mock(|m| {
        m.begun += 1;
        if std::mem::replace(&mut m.phase, 2) == 1 { OK } else { R::ERROR_CALL_ORDER_INVALID }
    })
}

unsafe extern "system" fn locate_views(_: sys::Session, info: *const sys::ViewLocateInfo, state: *mut sys::ViewState, room: u32, count: *mut u32, out: *mut sys::View) -> R {
    use sys::ViewStateFlags as F;
    let of_head = unsafe { (*info).space.into_raw() } == HEAD;
    let (tracked, poses) = mock(|m| {
        let room = m.head;
        if of_head {
            m.head = (Vec3::ZERO, Quat::IDENTITY);
        }
        let poses = m.poses();
        m.head = room;
        (m.tracked, poses)
    });
    unsafe { (*state).view_state_flags = if tracked { F::ORIENTATION_VALID | F::POSITION_VALID } else { F::EMPTY } };
    let view = |i: usize| sys::View { ty: sys::View::TYPE, next: std::ptr::null_mut(), pose: poses[i], fov: Mock::fovs()[i] };
    unsafe { fill(&[view(0), view(1)], room, count, out) }
}

unsafe extern "system" fn end_frame(_: sys::Session, info: *const sys::FrameEndInfo) -> R {
    let info = unsafe { *info };
    mock(|m| {
        if std::mem::replace(&mut m.phase, 0) != 2 || info.display_time.as_nanos() != m.time {
            return R::ERROR_CALL_ORDER_INVALID;
        }
        assert_eq!(info.environment_blend_mode, sys::EnvironmentBlendMode::OPAQUE);
        let mut layers = Vec::new();
        m.spaces.clear();
        for i in 0..info.layer_count as usize {
            unsafe {
                let layer = *info.layers.add(i);
                m.spaces.push((*layer).space.into_raw());
                let check = |s: &sys::SwapchainSubImage| {
                    let c = &m.chains[s.swapchain.into_raw() as usize - 1];
                    assert!(c.released.is_some() && c.acquired.is_none());
                    assert_eq!((s.image_rect.extent.width as u32, s.image_rect.extent.height as u32), c.size);
                    s.swapchain.into_raw()
                };
                layers.push(if (*layer).ty == sys::CompositionLayerProjection::TYPE {
                    let world = &*layer.cast::<sys::CompositionLayerProjection>();
                    assert_eq!(world.view_count, 2);
                    let v = std::slice::from_raw_parts(world.views, 2);
                    Layer::World {
                        poses: [v[0].pose, v[1].pose],
                        fovs: [v[0].fov, v[1].fov],
                        chains: [check(&v[0].sub_image), check(&v[1].sub_image)],
                    }
                } else {
                    assert!((*layer).ty == sys::CompositionLayerQuad::TYPE);
                    let q = &*layer.cast::<sys::CompositionLayerQuad>();
                    Layer::Panel {
                        pose: q.pose,
                        size: (q.size.width, q.size.height),
                        chain: check(&q.sub_image),
                        flags: q.layer_flags.into_raw(),
                    }
                });
            }
        }
        m.frames.push(layers);
        OK
    })
}

unsafe extern "system" fn poll_event(_: sys::Instance, out: *mut sys::EventDataBuffer) -> R {
    let Some(told) = mock(|m| m.told.pop_front()) else { return R::EVENT_UNAVAILABLE };
    let (next, session) = (std::ptr::null(), sys::Session::from_raw(2));
    unsafe {
        match told {
            Told::State(state) => out.cast::<sys::EventDataSessionStateChanged>().write(sys::EventDataSessionStateChanged {
                ty: sys::EventDataSessionStateChanged::TYPE,
                next,
                session,
                state,
                time: sys::Time::from_nanos(0),
            }),
            Told::InstanceLoss => out.cast::<sys::EventDataInstanceLossPending>().write(sys::EventDataInstanceLossPending {
                ty: sys::EventDataInstanceLossPending::TYPE,
                next,
                loss_time: sys::Time::from_nanos(0),
            }),
            Told::SpaceChange(at) => out.cast::<sys::EventDataReferenceSpaceChangePending>().write(sys::EventDataReferenceSpaceChangePending {
                ty: sys::EventDataReferenceSpaceChangePending::TYPE,
                next,
                session,
                reference_space_type: sys::ReferenceSpaceType::LOCAL,
                change_time: sys::Time::from_nanos(at),
                pose_valid: false.into(),
                pose_in_previous_space: sys::Posef::default(),
            }),
        }
    }
    OK
}

/// Lets go of the app's device, whose DLL may be unloaded after this.
unsafe extern "system" fn destroy_session(_: sys::Session) -> R {
    mock(|m| (m.device, m.vulkan) = (None, None));
    OK
}

unsafe extern "system" fn destroy(handle: u64) -> R {
    let _ = handle;
    OK
}

unsafe extern "system" fn unexpected() {
    panic!("a function the mock doesn't have was called");
}

// The controllers. An action space is 10 and its hand.

fn number(list: &mut Vec<String>, name: String) -> u64 {
    let at = list.iter().position(|n| *n == name).unwrap_or_else(|| {
        list.push(name);
        list.len() - 1
    });
    at as u64 + 1
}

unsafe extern "system" fn string_to_path(_: sys::Instance, s: *const c_char, out: *mut sys::Path) -> R {
    let s = unsafe { CStr::from_ptr(s) }.to_str().unwrap().to_string();
    unsafe { *out = sys::Path::from_raw(mock(|m| number(&mut m.paths, s))) };
    OK
}

unsafe extern "system" fn path_to_string(_: sys::Instance, p: sys::Path, room: u32, count: *mut u32, out: *mut c_char) -> R {
    let s = mock(|m| m.paths[p.into_raw() as usize - 1].clone()) + "\0";
    let s: Vec<c_char> = s.bytes().map(|b| b as c_char).collect();
    unsafe { fill(&s, room, count, out) }
}

unsafe extern "system" fn create_action_set(_: sys::Instance, _: *const sys::ActionSetCreateInfo, out: *mut sys::ActionSet) -> R {
    unsafe { *out = sys::ActionSet::from_raw(1) };
    OK
}

unsafe extern "system" fn create_action(_: sys::ActionSet, info: *const sys::ActionCreateInfo, out: *mut sys::Action) -> R {
    let name = unsafe { CStr::from_ptr((*info).action_name.as_ptr()) }.to_str().unwrap().to_string();
    mock(|m| {
        assert!(!m.attached && !m.actions.contains(&name), "{name}");
        unsafe { *out = sys::Action::from_raw(number(&mut m.actions, name)) };
    });
    OK
}

unsafe extern "system" fn suggest(_: sys::Instance, info: *const sys::InteractionProfileSuggestedBinding) -> R {
    let info = unsafe { *info };
    let list = unsafe { std::slice::from_raw_parts(info.suggested_bindings, info.count_suggested_bindings as usize) };
    mock(|m| {
        if m.attached {
            return R::ERROR_ACTIONSETS_ALREADY_ATTACHED;
        }
        let path = |p: sys::Path| m.paths[p.into_raw() as usize - 1].clone();
        let profile = path(info.interaction_profile);
        if m.unknown.iter().any(|u| profile.ends_with(u)) {
            return R::ERROR_PATH_UNSUPPORTED;
        }
        let list = list.iter().map(|b| (m.actions[b.action.into_raw() as usize - 1].clone(), path(b.binding))).collect();
        m.bound.push((profile, list));
        OK
    })
}

unsafe extern "system" fn attach(_: sys::Session, _: *const sys::SessionActionSetsAttachInfo) -> R {
    mock(|m| if std::mem::replace(&mut m.attached, true) { R::ERROR_ACTIONSETS_ALREADY_ATTACHED } else { OK })
}

unsafe extern "system" fn sync(_: sys::Session, _: *const sys::ActionsSyncInfo) -> R {
    mock(|m| if !m.attached { R::ERROR_ACTIONSET_NOT_ATTACHED } else if m.focused { OK } else { R::SESSION_NOT_FOCUSED })
}

/// Whether the action is active, and its value.
fn state_of(info: *const sys::ActionStateGetInfo) -> (sys::Bool32, [f32; 2]) {
    let info = unsafe { *info };
    mock(|m| {
        let (name, hand) = (&m.actions[info.action.into_raw() as usize - 1], hand_of(m, info.subaction_path));
        let v = m.inputs.iter().find(|i| i.0 == name && i.1 == hand).map_or([0.0; 2], |i| i.2);
        if m.focused { (true.into(), v) } else { (false.into(), [0.0; 2]) }
    })
}

fn hand_of(m: &Mock, p: sys::Path) -> usize {
    m.paths[p.into_raw() as usize - 1].ends_with("right") as usize
}

unsafe extern "system" fn state_float(_: sys::Session, info: *const sys::ActionStateGetInfo, out: *mut sys::ActionStateFloat) -> R {
    let (on, v) = state_of(info);
    unsafe { ((*out).is_active, (*out).current_state) = (on, v[0]) };
    OK
}

unsafe extern "system" fn state_bool(_: sys::Session, info: *const sys::ActionStateGetInfo, out: *mut sys::ActionStateBoolean) -> R {
    let (on, v) = state_of(info);
    let changed = mock(|m| {
        let (name, hand) = unsafe { (&m.actions[(*info).action.into_raw() as usize - 1], hand_of(m, (*info).subaction_path)) };
        m.changed.iter().any(|c| c.0 == name && c.1 == hand)
    });
    unsafe { ((*out).is_active, (*out).current_state, (*out).changed_since_last_sync) = (on, (v[0] > 0.5).into(), changed.into()) };
    OK
}

unsafe extern "system" fn state_stick(_: sys::Session, info: *const sys::ActionStateGetInfo, out: *mut sys::ActionStateVector2f) -> R {
    let (on, v) = state_of(info);
    unsafe { ((*out).is_active, (*out).current_state) = (on, sys::Vector2f { x: v[0], y: v[1] }) };
    OK
}

unsafe extern "system" fn action_space(_: sys::Session, info: *const sys::ActionSpaceCreateInfo, out: *mut sys::Space) -> R {
    unsafe { *out = sys::Space::from_raw(10 + mock(|m| hand_of(m, (*info).subaction_path)) as u64) };
    OK
}

unsafe extern "system" fn locate_space(space: sys::Space, base: sys::Space, _: sys::Time, out: *mut sys::SpaceLocation) -> R {
    use sys::SpaceLocationFlags as F;
    let (seen, (at, q)) = mock(|m| {
        let (at, q) = m.aims[space.into_raw() as usize - 10];
        let (head, turn) = if base.into_raw() == HEAD { m.head } else { (Vec3::ZERO, Quat::IDENTITY) };
        (m.focused && m.tracked, (turn.inverse() * (at - head), turn.inverse() * q))
    });
    unsafe {
        (*out).location_flags = if seen { F::ORIENTATION_VALID | F::POSITION_VALID } else { F::EMPTY };
        (*out).pose = sys::Posef { orientation: sys::Quaternionf { x: q.x, y: q.y, z: q.z, w: q.w }, position: sys::Vector3f { x: at.x, y: at.y, z: at.z } };
    }
    OK
}

unsafe extern "system" fn shake(_: sys::Session, info: *const sys::HapticActionInfo, v: *const sys::HapticBaseHeader) -> R {
    let v = unsafe { *v.cast::<sys::HapticVibration>() };
    mock(|m| m.shakes.push((hand_of(m, unsafe { (*info).subaction_path }), v.amplitude, v.duration.as_nanos() / 1_000_000)));
    OK
}

unsafe extern "system" fn stop_shake(_: sys::Session, info: *const sys::HapticActionInfo) -> R {
    mock(|m| m.shakes.push((hand_of(m, unsafe { (*info).subaction_path }), 0.0, 0)));
    OK
}

unsafe extern "system" fn profile(_: sys::Session, _: sys::Path, out: *mut sys::InteractionProfileState) -> R {
    unsafe { (*out).interaction_profile = sys::Path::from_raw(mock(|m| number(&mut m.paths, "/interaction_profiles/oculus/touch_controller".into()))) };
    OK
}

/// As stingy as the spec allows: global functions only without an instance,
/// nothing for the loader's own, and "success" with a null pointer for one.
unsafe extern "system" fn get_proc(instance: sys::Instance, name: *const c_char, out: *mut Option<sys::pfn::VoidFunction>) -> R {
    macro_rules! function {
        ($f:expr, $t:ident) => {
            // SAFETY: OpenXR hands all functions out as this type.
            Some(unsafe { std::mem::transmute::<sys::pfn::$t, sys::pfn::VoidFunction>($f) })
        };
    }
    let global = instance == sys::Instance::NULL;
    // SAFETY: `name` ends in 0.
    let name = unsafe { CStr::from_ptr(name) }.to_str().unwrap();
    let found = match name {
        "xrEnumerateInstanceExtensionProperties" if global => function!(extensions, EnumerateInstanceExtensionProperties),
        "xrCreateInstance" if global => function!(create_instance, CreateInstance),
        // Success with nothing: the openxr crate would panic on this one.
        "xrEnumerateApiLayerProperties" => {
            unsafe { *out = None };
            return OK;
        }
        "xrGetInstanceProcAddr" | "xrEnumerateInstanceExtensionProperties" | "xrCreateInstance" => return R::ERROR_FUNCTION_UNSUPPORTED,
        _ if global => return R::ERROR_HANDLE_INVALID,
        "xrGetInstanceProperties" => function!(instance_properties, GetInstanceProperties),
        "xrGetSystem" => function!(get_system, GetSystem),
        "xrGetSystemProperties" => function!(system_properties, GetSystemProperties),
        "xrEnumerateViewConfigurationViews" => function!(view_sizes, EnumerateViewConfigurationViews),
        "xrEnumerateEnvironmentBlendModes" => function!(blend_modes, EnumerateEnvironmentBlendModes),
        "xrGetD3D12GraphicsRequirementsKHR" => function!(requirements, GetD3D12GraphicsRequirementsKHR),
        "xrGetVulkanGraphicsRequirementsKHR" => function!(vulkan_requirements, GetVulkanGraphicsRequirementsKHR),
        "xrGetVulkanInstanceExtensionsKHR" => function!(vulkan_instance_extensions, GetVulkanInstanceExtensionsKHR),
        "xrGetVulkanDeviceExtensionsKHR" => function!(vulkan_device_extensions, GetVulkanDeviceExtensionsKHR),
        "xrGetVulkanGraphicsDeviceKHR" => function!(vulkan_card, GetVulkanGraphicsDeviceKHR),
        "xrDestroySwapchain" => function!(destroy_chain, DestroySwapchain),
        "xrDestroySession" => function!(destroy_session, DestroySession),
        "xrCreateSession" => function!(create_session, CreateSession),
        "xrCreateReferenceSpace" => function!(create_space, CreateReferenceSpace),
        "xrEnumerateSwapchainFormats" => function!(formats, EnumerateSwapchainFormats),
        "xrCreateSwapchain" => function!(create_chain, CreateSwapchain),
        "xrEnumerateSwapchainImages" => function!(chain_images, EnumerateSwapchainImages),
        "xrAcquireSwapchainImage" => function!(acquire, AcquireSwapchainImage),
        "xrWaitSwapchainImage" => function!(wait_image, WaitSwapchainImage),
        "xrReleaseSwapchainImage" => function!(release, ReleaseSwapchainImage),
        "xrBeginSession" => function!(begin_session, BeginSession),
        "xrEndSession" => function!(end_session, EndSession),
        "xrRequestExitSession" => function!(request_exit, RequestExitSession),
        "xrWaitFrame" => function!(wait_frame, WaitFrame),
        "xrBeginFrame" => function!(begin_frame, BeginFrame),
        "xrLocateViews" => function!(locate_views, LocateViews),
        "xrEndFrame" => function!(end_frame, EndFrame),
        "xrPollEvent" => function!(poll_event, PollEvent),
        "xrStringToPath" => function!(string_to_path, StringToPath),
        "xrPathToString" => function!(path_to_string, PathToString),
        "xrCreateActionSet" => function!(create_action_set, CreateActionSet),
        "xrCreateAction" => function!(create_action, CreateAction),
        "xrSuggestInteractionProfileBindings" => function!(suggest, SuggestInteractionProfileBindings),
        "xrAttachSessionActionSets" => function!(attach, AttachSessionActionSets),
        "xrSyncActions" => function!(sync, SyncActions),
        "xrGetActionStateFloat" => function!(state_float, GetActionStateFloat),
        "xrGetActionStateBoolean" => function!(state_bool, GetActionStateBoolean),
        "xrGetActionStateVector2f" => function!(state_stick, GetActionStateVector2f),
        "xrCreateActionSpace" => function!(action_space, CreateActionSpace),
        "xrLocateSpace" => function!(locate_space, LocateSpace),
        "xrApplyHapticFeedback" => function!(shake, ApplyHapticFeedback),
        "xrStopHapticFeedback" => function!(stop_shake, StopHapticFeedback),
        "xrGetCurrentInteractionProfile" => function!(profile, GetCurrentInteractionProfile),
        // SAFETY: handles are 64-bit integers, so this matches the ABI.
        _ if name.starts_with("xrDestroy") => {
            Some(unsafe { std::mem::transmute::<unsafe extern "system" fn(u64) -> R, sys::pfn::VoidFunction>(destroy) })
        }
        _ => Some(unexpected as sys::pfn::VoidFunction),
    };
    unsafe { *out = found };
    OK
}

// ---------------------------------------------------------------- graphics helpers

/// Runs commands on the runtime's side and waits for them.
pub fn run_vulkan(v: &VulkanDevice, record: impl FnOnce(vk::CommandBuffer)) {
    // SAFETY: a pool of our own, used on the only thread using the queue.
    unsafe {
        let pool = v.device.create_command_pool(&vk::CommandPoolCreateInfo::default().queue_family_index(v.family), None).unwrap();
        let info = vk::CommandBufferAllocateInfo::default().command_pool(pool).command_buffer_count(1);
        let commands = v.device.allocate_command_buffers(&info).unwrap();
        v.device.begin_command_buffer(commands[0], &Default::default()).unwrap();
        record(commands[0]);
        v.device.end_command_buffer(commands[0]).unwrap();
        v.device.queue_submit(v.queue, &[vk::SubmitInfo::default().command_buffers(&commands)], vk::Fence::null()).unwrap();
        v.device.queue_wait_idle(v.queue).unwrap();
        v.device.destroy_command_pool(pool, None);
    }
}

/// An image as a runtime makes it: in COLOR_ATTACHMENT_OPTIMAL.
pub fn vulkan_image(v: &VulkanDevice, format: vk::Format, (width, height): (u32, u32)) -> Image {
    let info = vk::ImageCreateInfo::default()
        .image_type(vk::ImageType::TYPE_2D)
        .format(format)
        .extent(vk::Extent3D { width, height, depth: 1 })
        .mip_levels(1)
        .array_layers(1)
        .samples(vk::SampleCountFlags::TYPE_1)
        .usage(vk::ImageUsageFlags::COLOR_ATTACHMENT | vk::ImageUsageFlags::TRANSFER_DST | vk::ImageUsageFlags::TRANSFER_SRC);
    // SAFETY: plain object creation on a live device.
    unsafe {
        let image = v.device.create_image(&info, None).unwrap();
        let needs = v.device.get_image_memory_requirements(image);
        let kinds = v.instance.get_physical_device_memory_properties(v.card);
        let kind = (0..kinds.memory_type_count)
            .find(|&i| {
                needs.memory_type_bits & 1 << i != 0
                    && kinds.memory_types[i as usize].property_flags.contains(vk::MemoryPropertyFlags::DEVICE_LOCAL)
            })
            .unwrap();
        let info = vk::MemoryAllocateInfo::default().allocation_size(needs.size).memory_type_index(kind);
        let memory = v.device.allocate_memory(&info, None).unwrap();
        v.device.bind_image_memory(image, memory, 0).unwrap();
        let ready = vk::ImageMemoryBarrier::default()
            .image(image)
            .new_layout(vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL)
            .dst_access_mask(vk::AccessFlags::COLOR_ATTACHMENT_WRITE)
            .subresource_range(vk::ImageSubresourceRange::default().aspect_mask(vk::ImageAspectFlags::COLOR).level_count(1).layer_count(1));
        let stages = (vk::PipelineStageFlags::TOP_OF_PIPE, vk::PipelineStageFlags::COLOR_ATTACHMENT_OUTPUT);
        run_vulkan(v, |c| v.device.cmd_pipeline_barrier(c, stages.0, stages.1, Default::default(), &[], &[], &[ready]));
        Image::Vulkan(image, memory)
    }
}

/// # Safety
/// The GPU must be done with the image.
unsafe fn free_image(v: &VulkanDevice, image: vk::Image, memory: vk::DeviceMemory) {
    unsafe {
        v.device.destroy_image(image, None);
        v.device.free_memory(memory, None);
    }
}

/// An image as a runtime makes it: typed, one mip, in RENDER_TARGET state.
pub fn headset_image(device: &ID3D12Device, format: DXGI_FORMAT, (width, height): (u32, u32)) -> ID3D12Resource {
    let heap = D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, ..Default::default() };
    let desc = D3D12_RESOURCE_DESC {
        Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
        Width: width as u64,
        Height: height,
        DepthOrArraySize: 1,
        MipLevels: 1,
        Format: format,
        SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
        Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
        ..Default::default()
    };
    let mut image = None;
    // SAFETY: plain object creation on a live device.
    unsafe { device.CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &desc, D3D12_RESOURCE_STATE_RENDER_TARGET, None, &mut image) }.unwrap();
    image.unwrap()
}

/// Reads an image that is in its render target state, through wgpu: wrapped
/// with that initial state, so wgpu's own barrier starts from it too.
pub fn read_headset(gpu: &Gpu, image: &Image, size: (u32, u32)) -> Vec<u8> {
    let extent = wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 };
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let desc = wgpu::TextureDescriptor {
        label: Some("headset image"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    };
    let state = wgpu::TextureUses::COLOR_TARGET;
    // SAFETY: the description matches the image, the state is the real one, and
    // the callback leaves the Vulkan image to its owner.
    let texture = unsafe {
        match image {
            Image::Dx12(image) => {
                let hal = wgpu::hal::dx12::Device::texture_from_raw(image.clone(), format, wgpu::TextureDimension::D2, extent, 1, 1);
                gpu.device.create_texture_from_hal::<wgpu::hal::api::Dx12>(hal, &desc, state)
            }
            Image::Vulkan(image, _) => {
                let hal_desc = wgpu::hal::TextureDescriptor {
                    label: None,
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUses::COPY_SRC | state,
                    memory_flags: wgpu::hal::MemoryFlags::empty(),
                    view_formats: vec![],
                };
                let hal = gpu.device.as_hal::<wgpu::hal::api::Vulkan>().unwrap().texture_from_raw(
                    *image,
                    &hal_desc,
                    Some(Box::new(|| {})),
                    wgpu::hal::vulkan::TextureMemory::External,
                );
                gpu.device.create_texture_from_hal::<wgpu::hal::api::Vulkan>(hal, &desc, state)
            }
        }
    };
    let bytes = read_texture(gpu, &texture);
    // Back to the state the runtime expects.
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.transition_resources(
        std::iter::empty(),
        [wgpu::wgt::TextureTransition { texture: &texture, selector: None, state: wgpu::TextureUses::COLOR_TARGET }].into_iter(),
    );
    gpu.queue.submit([encoder.finish()]);
    bytes
}

pub fn read_texture(gpu: &Gpu, texture: &wgpu::Texture) -> Vec<u8> {
    let (width, height) = (texture.width(), texture.height());
    let row = (width * 4).next_multiple_of(256);
    let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = gpu.device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None },
        },
        texture.size(),
    );
    gpu.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    gpu.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: None }).unwrap();
    let mapped = buffer.slice(..).get_mapped_range().unwrap();
    mapped.chunks(row as usize).flat_map(|r| &r[..width as usize * 4]).copied().collect()
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub adapter: wgpu::Adapter,
    pub luid: AdapterLuid,
    _instance: wgpu::Instance,
    _turn: MutexGuard<'static, ()>,
}

/// The device the game asks for on a card that traces.
pub fn device(adapter: &wgpu::Adapter) -> wgpu::DeviceDescriptor<'static> {
    render::rt::set_wanted(true);
    render::packed::device_descriptor(adapter)
}

pub fn descriptor() -> wgpu::InstanceDescriptor {
    wgpu::InstanceDescriptor {
        flags: wgpu::InstanceFlags::DEBUG | wgpu::InstanceFlags::VALIDATION,
        ..wgpu::InstanceDescriptor::new_without_display_handle()
    }
}

/// The fastest card, by its Direct3D 12 id.
pub fn fastest_card() -> AdapterLuid {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..descriptor() });
    let options = wgpu::RequestAdapterOptions { power_preference: wgpu::PowerPreference::HighPerformance, ..Default::default() };
    let first = pollster::block_on(instance.request_adapter(&options)).expect("a Direct3D 12 card");
    let luid = adapter_luid(&first).unwrap();
    assert_eq!(adapter_luid(&find_adapter(&instance, luid).unwrap()), Some(luid));
    assert!(matches!(find_adapter(&instance, AdapterLuid { low: 1, high: 77 }), Err(XrError::WrongAdapter(_))));
    luid
}

/// Whether this PC has the API at all (said where not): a test of it is
/// skipped there.
pub fn has(api: XrApi) -> bool {
    let backends = if api == XrApi::Vulkan { wgpu::Backends::VULKAN } else { wgpu::Backends::DX12 };
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends, ..wgpu::InstanceDescriptor::new_without_display_handle() });
    let there = pollster::block_on(instance.request_adapter(&Default::default())).is_ok();
    if !there {
        println!("SKIPPED: this PC has no {api:?}");
    }
    there
}

/// Graphics as the mock runtime needs them, with the debug layers when this PC
/// has them; none where it has not the API (`has`). The mock is left set up.
pub fn gpu(api: XrApi) -> Option<Gpu> {
    let turn = ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    if !has(XrApi::Dx12) || !has(api) {
        return None;
    }
    let luid = fastest_card();
    set_up(luid);
    let made = start(api).unwrap().make_graphics(descriptor(), None, device).unwrap();
    assert!(made.surface.is_none());
    let backend = if api == XrApi::Vulkan { wgpu::Backend::Vulkan } else { wgpu::Backend::Dx12 };
    assert_eq!(made.adapter.get_info().backend, backend);
    made.device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("wgpu: {e}")));
    Some(Gpu { device: made.device, queue: made.queue, adapter: made.adapter, luid, _instance: made.instance, _turn: turn })
}

/// Fails on any debug-layer warning or error; says so if there is no layer.
pub fn check_debug_layer(gpu: &Gpu) {
    // SAFETY: only reads the messages kept by the device.
    unsafe {
        let Some(hal) = gpu.device.as_hal::<wgpu::hal::api::Dx12>() else {
            println!("Vulkan: not validated");
            return;
        };
        let raw = hal.raw_device().clone();
        let Ok(messages) = raw.cast::<ID3D12InfoQueue>() else {
            println!("D3D12 debug layer: NOT INSTALLED, states not validated");
            return;
        };
        let count = messages.GetNumStoredMessages();
        println!("D3D12 debug layer: {count} messages");
        assert_eq!(count, 0);
    }
}

// ---------------------------------------------------------------- set up

/// Asked for by the mock: some wgpu enables anyway, some only for this.
pub const INSTANCE_NEEDS: &str = "VK_KHR_get_physical_device_properties2 VK_KHR_external_memory_capabilities";
pub const DEVICE_NEEDS: &str = "VK_KHR_timeline_semaphore VK_KHR_synchronization2 VK_KHR_swapchain VK_KHR_dedicated_allocation";

pub fn set_up(luid: AdapterLuid) {
    *MOCK.lock().unwrap_or_else(|e| e.into_inner()) = Some(Mock {
        luid,
        apis: vec![XrApi::Dx12, XrApi::Vulkan],
        instance_needs: INSTANCE_NEEDS.into(),
        device_needs: DEVICE_NEEDS.into(),
        min_vulkan: (1, 1),
        other_card: false,
        asked_needs: false,
        vk_instance: 0,
        vulkan: None,
        headset: true,
        // BGRA, plain and sRGB: DXGI's numbers, then Vulkan's.
        formats: vec![87, 28, 29, 44, 37, 43],
        size: (400, 440),
        max_picture: (8192, 8192),
        stuck: false,
        waits: Vec::new(),
        device: None,
        queue: 0,
        told: [sys::SessionState::IDLE, sys::SessionState::READY].map(Told::State).into(),
        chains: Vec::new(),
        running: false,
        phase: 0,
        time: 0,
        should_render: true,
        tracked: true,
        head: (Vec3::new(1.0, 1.5, 2.0), Quat::from_rotation_y(1.2)),
        frames: Vec::new(),
        spaces: Vec::new(),
        calls: Vec::new(),
        lose_session: false,
        pause: false,
        begun: 0,
        paths: Vec::new(),
        actions: Vec::new(),
        bound: Vec::new(),
        unknown: Vec::new(),
        attached: false,
        focused: true,
        inputs: Vec::new(),
        changed: Vec::new(),
        aims: [(Vec3::ZERO, Quat::IDENTITY); 2],
        shakes: Vec::new(),
    });
}

pub fn start(api: XrApi) -> Result<XrSystem, XrError> {
    // SAFETY: `get_proc` is a working runtime for what this module calls.
    XrSystem::from_entry(unsafe { entry_from_runtime(get_proc) }?, "test \u{e9}\0", api)
}

pub fn last_frame() -> Vec<Layer> {
    mock(|m| m.frames.last().cloned().unwrap())
}

/// The bytes the compositor would show for a swapchain.
pub fn shown(gpu: &Gpu, id: u64) -> (Vec<u8>, (u32, u32)) {
    let (image, size) = mock(|m| {
        let c = &m.chains[id as usize - 1];
        (c.images[c.released.unwrap()].clone(), c.size)
    });
    (read_headset(gpu, &image, size), size)
}
