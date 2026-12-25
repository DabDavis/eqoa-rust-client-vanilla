//! Unit and GPU integration tests for the icon cache behind `eqoa.icons` (ability, effect and UI icons).
//!
//! The cache is reached through `eqoa.icons.resource` / `eqoa.icons.ui`; `ICON_SHIM` gives the tests the short
//! `GetTexture(id, options)` / `GetUITexture(id)` calls (texture, width, height) over them.

use crate::modhost::ui::imgui::Bridge;
use crate::modhost::vm::host::Host;
use crate::modhost::ui::icons::{self, DecodedIcon, IconProvider, MAX_CACHED_ICONS};
use crate::modhost::ui::textures::Textures;
use dear_imgui_rs::Context;
use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo, WgpuRenderer};
use render::wgpu;
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};

/// `GetTexture` / `GetUITexture` over `eqoa.icons`: the texture, its width and height, or three nils.
const ICON_SHIM: &str = r#"
    local function triple(r)
        if r then return r.texture, r.width, r.height end
        return nil, nil, nil
    end
    -- `trim_color = true` asks for the icon's own padding color to be trimmed: the host's test service finds it and
    -- the call passes it as the explicit Color `eqoa.icons.resource` takes
    local function options_for(id, options)
        if type(options) == 'table' and options.trim_color == true then
            local copy = {}
            for k, v in pairs(options) do copy[k] = v end
            copy.trim_color = SERVICES.test_padding_color(id)
            return copy
        end
        return options
    end
    IconShim = {
        GetTexture = function(id, options)
            if type(id) ~= 'number' then return nil, nil, nil end
            return triple(eqoa.icons.resource(id, options_for(id, options)))
        end,
        GetUITexture = function(id, options)
            if type(id) ~= 'number' then return nil, nil, nil end
            return triple(eqoa.icons.ui(id, options))
        end,
        Acquire = function() end,
        Release = function() end,
    }
"#;

/// Attaches the icon cache to the test host, puts the host in a loaded world (`eqoa.icons` refuses outside one) and
/// gives its Lua the `IconShim` calls.
fn attach(host: &Host, textures: Rc<RefCell<Textures>>) -> Rc<RefCell<icons::IconCache>> {
    let cache = icons::attach_icon_cache(&host.lua, textures).unwrap();
    crate::modhost::api::core::CORE.with(|c| c.borrow_mut().view.in_world = true);
    let services = crate::modhost::vm::services::get(&host.lua).unwrap();
    services
        .set(
            "test_padding_color",
            host.lua
                .create_function(|lua, id: u32| {
                    let found = icons::with_active_provider(|p| p.decode_icon(id))
                        .and_then(|i| icons::detect_padding_color(&i.rgba, i.width, i.height));
                    let Some([r, g, b, a]) = found else {
                        return Ok(mlua::Value::Nil);
                    };
                    let color = lua.create_table()?;
                    for (key, v) in [("r", r), ("g", g), ("b", b), ("a", a)] {
                        color.set(key, f64::from(v) / 255.0)?;
                    }
                    Ok(mlua::Value::Table(color))
                })
                .unwrap(),
        )
        .unwrap();
    host.lua.load(ICON_SHIM).exec().unwrap();
    // the host's per-call instruction budget (the tests' loops run many calls in one chunk)
    host.execute("").unwrap();
    cache
}

struct TestGpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    context: Context,
    renderer: Rc<RefCell<WgpuRenderer>>,
}

impl TestGpu {
    fn new() -> Option<Self> {
        let instance = wgpu::Instance::default();
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let mut context = Context::create();
        context.set_ini_filename::<PathBuf>(None).unwrap();
        let renderer = Rc::new(RefCell::new(
            WgpuRenderer::new(
                WgpuInitInfo::new(
                    device.clone(),
                    queue.clone(),
                    wgpu::TextureFormat::Rgba8Unorm,
                ),
                &mut context,
            )
            .ok()?,
        ));
        Some(Self {
            device,
            queue,
            context,
            renderer,
        })
    }
}

/// Helper to render a quad using ImGui background draw list and read back the sampled pixel.
fn render_and_read_pixel(
    gpu: &mut TestGpu,
    bridge: &Bridge,
    host: &Host,
    lua_code: &str,
    sample_x: u32,
    sample_y: u32,
) -> [u8; 4] {
    gpu.context.io_mut().set_display_size([64.0, 64.0]);
    gpu.context
        .io_mut()
        .set_display_framebuffer_scale([1.0, 1.0]);
    gpu.context.frame();

    bridge.invoke(|| host.lua.load(lua_code).exec()).unwrap();

    let target = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("test render target"),
        size: wgpu::Extent3d {
            width: 64,
            height: 64,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = target.create_view(&Default::default());
    let mut encoder = gpu.device.create_command_encoder(&Default::default());

    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("test pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });

        let frame = gpu
            .context
            .render(gpu.renderer.borrow_mut().renderer_consumer().unwrap());
        gpu.renderer
            .borrow_mut()
            .render(frame, &mut pass, FramebufferExtent::new(64, 64))
            .unwrap();
    }

    let readback = gpu.device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("readback buffer"),
        size: 64 * 64 * 4,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        target.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &readback,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(64 * 4),
                rows_per_image: Some(64),
            },
        },
        target.size(),
    );
    gpu.queue.submit(Some(encoder.finish()));

    let slice = readback.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| tx.send(res).unwrap());
    gpu.device
        .poll(wgpu::PollType::wait_indefinitely())
        .unwrap();
    rx.recv().unwrap().unwrap();

    let data = slice.get_mapped_range().unwrap();
    let o = ((sample_y * 64 + sample_x) * 4) as usize;
    let pixel = [data[o], data[o + 1], data[o + 2], data[o + 3]];
    drop(data);
    readback.unmap();
    pixel
}

/// A synthetic icon provider for testing.
struct SyntheticProvider {
    surfaces: HashMap<u32, DecodedIcon>,
    ui_textures: HashMap<u32, DecodedIcon>,
    generation: u64,
}

impl SyntheticProvider {
    fn new() -> Self {
        Self {
            surfaces: HashMap::new(),
            ui_textures: HashMap::new(),
            generation: 0,
        }
    }

    fn add(&mut self, id: u32, w: u32, h: u32, rgba: Vec<u8>) {
        self.surfaces.insert(
            id,
            DecodedIcon {
                width: w,
                height: h,
                rgba,
            },
        );
    }

    fn add_ui_tex(&mut self, tex_id: u32, w: u32, h: u32, rgba: Vec<u8>) {
        self.ui_textures.insert(
            tex_id,
            DecodedIcon {
                width: w,
                height: h,
                rgba,
            },
        );
    }
}

impl IconProvider for SyntheticProvider {
    fn decode_icon(&self, id: u32) -> Option<DecodedIcon> {
        self.surfaces.get(&id).cloned()
    }

    fn decode_ui_texture(&self, tex_id: u32) -> Option<DecodedIcon> {
        self.ui_textures.get(&tex_id).cloned()
    }

    fn generation(&self) -> u64 {
        self.generation
    }
}

/// Helper to create a 32x32 RGBA test icon with:
/// - A flat green border (padding color) of 5px
/// - An inner 22x22 red box ([255, 0, 0, 255])
fn make_test_icon_surface() -> (u32, u32, Vec<u8>) {
    let (w, h) = (32u32, 32u32);
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let o = ((y * w + x) * 4) as usize;
            if x >= 5 && x < 27 && y >= 5 && y < 27 {
                rgba[o] = 255;
                rgba[o + 1] = 0;
                rgba[o + 2] = 0;
                rgba[o + 3] = 255;
            } else {
                rgba[o] = 0;
                rgba[o + 1] = 255;
                rgba[o + 2] = 0;
                rgba[o + 3] = 255;
            }
        }
    }
    (w, h, rgba)
}

#[test]
fn icon_cache_synthetic_surface_pixel_match() {
    crate::modhost::big_stack(|| {
        let mut gpu = match TestGpu::new() {
            Some(g) => g,
            None => {
                eprintln!("SKIP host_icon: no GPU adapter");
                return;
            }
        };

        let host = Host::new().unwrap();
        let bridge = Bridge::install(&host).unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures.clone());

        let mut provider = SyntheticProvider::new();
        let (w, h, rgba) = make_test_icon_surface();
        provider.add(1001, w, h, rgba);
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let res: mlua::Value = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(1001, { trim_transparent = true, trim_color = true })
                assert(tex ~= nil, "tex must not be nil")
                assert(w == 22, "width must be 22")
                assert(h == 22, "height must be 22")
                _G.test_tex = tex
                return true
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(res, mlua::Value::Boolean(true));

        let pixel = render_and_read_pixel(
            &mut gpu,
            &bridge,
            &host,
            r#"
            local draw_list = eqoa.imgui.GetBackgroundDrawList()
            local white = eqoa.imgui.GetColorU32(1, 1, 1, 1)
            draw_list:AddImage(_G.test_tex, eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(22, 22), eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(1, 1), white)
            "#,
            10,
            10,
        );
        assert_eq!(
            pixel,
            [255, 0, 0, 255],
            "rendered pixel at (10, 10) must be RED"
        );

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_trim_options_change_dimensions() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        let (w, h, rgba) = make_test_icon_surface();
        provider.add(2001, w, h, rgba);
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        let (w_untrimmed, h_untrimmed): (u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(2001)
                return w, h
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!((w_untrimmed, h_untrimmed), (32, 32));

        let (w_trimmed, h_trimmed): (u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(2001, { trim_color = true })
                return w, h
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!((w_trimmed, h_trimmed), (22, 22));

        let (w_alias, h_alias): (u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(2001, { trim = true })
                return w, h
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!((w_alias, h_alias), (32, 32));

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_miss_returns_nil_tuple_with_no_allocation() {
    crate::modhost::big_stack(|| {
        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures.clone());

        let is_nil: bool = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(999999)
                return tex == nil and w == nil and h == nil
                "#,
            )
            .eval()
            .unwrap();
        assert!(is_nil, "miss must return nil tuple");

        let zero_is_nil: bool = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local t1 = Icon.GetTexture(0)
                local t2 = Icon.GetTexture(nil)
                return t1 == nil and t2 == nil
                "#,
            )
            .eval()
            .unwrap();
        assert!(zero_is_nil, "0 and nil must return nil");

        assert_eq!(textures.borrow().cached_count_for_test(), 0);
        assert_eq!(textures.borrow().allocated_bytes_for_test(), 0);
    });
}

#[test]
fn icon_cache_cache_reuse() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        let (w, h, rgba) = make_test_icon_surface();
        provider.add(3001, w, h, rgba);
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures.clone());

        let same: bool = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local t1 = Icon.GetTexture(3001, { trim_color = true })
                local t2 = Icon.GetTexture(3001, { trim_color = true })
                return t1 ~= nil and t1 == t2
                "#,
            )
            .eval()
            .unwrap();
        assert!(same, "cache hit must return the same texture handle");
        assert_eq!(textures.borrow().cached_count_for_test(), 1);

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_held_handle_survives_eviction_pressure_and_f9_draws_valid_pixels() {
    crate::modhost::big_stack(|| {
        let mut gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };

        let host = Host::new().unwrap();
        let bridge = Bridge::install(&host).unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        let cache = attach(&host, textures.clone());

        let mut provider = SyntheticProvider::new();
        // ID 1: 10x10 RED box [255, 0, 0, 255]
        provider.add(1, 10, 10, vec![255, 0, 0, 255].repeat(100));
        // IDs 2..=75: 10x10 GREEN boxes [0, 255, 0, 255]
        for id in 2..=75 {
            provider.add(id, 10, 10, vec![0, 255, 0, 255].repeat(100));
        }
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        // Lua acquires owner and loads icon 1 into _G.h1
        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                Icon.Acquire("chat_ui")
                local h1, w, h = Icon.GetTexture(1)
                assert(h1 ~= nil)
                _G.h1 = h1
                "#,
            )
            .exec()
            .unwrap();

        // Forced eviction pressure (> 64 distinct icons requested)
        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                for i = 2, 75 do
                    Icon.GetTexture(i)
                end
                "#,
            )
            .exec()
            .unwrap();

        // Icon 1 is still referenced because _G.h1 holds a live token
        assert!(cache.borrow().cached_count() <= MAX_CACHED_ICONS);

        // Simulate F9 / 2002 art toggle
        icons::notify_art_changed();

        // New provider generation where icon 1 is BLUE [0, 0, 255, 255]
        let mut provider2 = SyntheticProvider::new();
        provider2.add(1, 10, 10, vec![0, 0, 255, 255].repeat(100));
        provider2.generation = 1;
        icons::set_custom_icon_provider(Some(Box::new(provider2)));

        // Lua requests icon 1 under the new generation
        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                local h1_new = Icon.GetTexture(1)
                assert(h1_new ~= nil)
                _G.h1_new = h1_new
                "#,
            )
            .exec()
            .unwrap();

        // Drawing _G.h1 must not error ("expired texture handle"), and must draw original RED
        let p_old = render_and_read_pixel(
            &mut gpu,
            &bridge,
            &host,
            r#"
            local draw_list = eqoa.imgui.GetBackgroundDrawList()
            local white = eqoa.imgui.GetColorU32(1, 1, 1, 1)
            draw_list:AddImage(_G.h1, eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(10, 10), eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(1, 1), white)
            "#,
            5,
            5,
        );
        assert_eq!(
            p_old,
            [255, 0, 0, 255],
            "held handle across eviction and F9 must draw valid RED pixels"
        );

        // Drawing _G.h1_new must draw the newly requested BLUE pixels
        let p_new = render_and_read_pixel(
            &mut gpu,
            &bridge,
            &host,
            r#"
            local draw_list = eqoa.imgui.GetBackgroundDrawList()
            local white = eqoa.imgui.GetColorU32(1, 1, 1, 1)
            draw_list:AddImage(_G.h1_new, eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(10, 10), eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(1, 1), white)
            "#,
            5,
            5,
        );
        assert_eq!(
            p_new,
            [0, 0, 255, 255],
            "fresh handle under new art view must draw BLUE pixels"
        );

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_disable_and_reenable_preserves_held_handle() {
    crate::modhost::big_stack(|| {
        let mut gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };

        let host = Host::new().unwrap();
        let bridge = Bridge::install(&host).unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        attach(&host, textures);

        let mut provider = SyntheticProvider::new();
        provider.add(100, 10, 10, vec![255, 128, 0, 255].repeat(100));
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                Icon.Acquire("chat_ui")
                local tex = Icon.GetTexture(100)
                assert(tex ~= nil)
                _G.held_c = tex

                -- Disable addon (Cleanup -> Icon.Release)
                Icon.Release("chat_ui")

                -- Re-enable addon (Init -> Icon.Acquire)
                Icon.Acquire("chat_ui")
                "#,
            )
            .exec()
            .unwrap();

        // Drawing held_c must succeed without expired texture handle error
        let pixel = render_and_read_pixel(
            &mut gpu,
            &bridge,
            &host,
            r#"
            local draw_list = eqoa.imgui.GetBackgroundDrawList()
            local white = eqoa.imgui.GetColorU32(1, 1, 1, 1)
            draw_list:AddImage(_G.held_c, eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(10, 10), eqoa.imgui.vec2(0, 0), eqoa.imgui.vec2(1, 1), white)
            "#,
            5,
            5,
        );
        assert_eq!(pixel, [255, 128, 0, 255]);

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_shutdown_and_reload_releases_all_textures() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        let (w, h, rgba) = make_test_icon_surface();
        provider.add(4001, w, h, rgba);
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        let cache = attach(&host, textures.clone());

        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                Icon.Acquire("chat_ui")
                _G.temp = Icon.GetTexture(4001, { trim_color = true })
                "#,
            )
            .exec()
            .unwrap();
        assert_eq!(cache.borrow().cached_count(), 1);
        assert_eq!(textures.borrow().cached_count_for_test(), 1);

        // Drop Lua variable and collect GC
        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                _G.temp = nil
                Icon.Release("chat_ui")
                "#,
            )
            .exec()
            .unwrap();
        host.lua.gc_collect().unwrap();
        cache.borrow_mut().drop_cache();

        // Cache count is 0, textures count is 0, allocated bytes is 0
        assert_eq!(cache.borrow().cached_count(), 0);
        assert_eq!(textures.borrow().cached_count_for_test(), 0);
        assert_eq!(textures.borrow().allocated_bytes_for_test(), 0);

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_budget_exhaustion_diagnostic() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        for id in 1..=70 {
            provider.add(id, 10, 10, vec![255, 255, 255, 255].repeat(100));
        }
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        let cache = attach(&host, textures);

        // Hold all 64 icons in Lua table
        let count: usize = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                Icon.Acquire("test_mod")
                _G.held_table = {}
                for id = 1, 64 do
                    _G.held_table[id] = Icon.GetTexture(id)
                end
                -- Request 65th icon: all 64 entries are live and cannot be evicted!
                local t65, w65, h65 = Icon.GetTexture(65)
                assert(t65 == nil and w65 == nil and h65 == nil, "budget exhaustion must return nil tuple")
                return #_G.held_table
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!(count, 64);
        assert_eq!(cache.borrow().cached_count(), MAX_CACHED_ICONS);

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_get_ui_texture() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        // Synthetic UI texture 10: 16x16 YELLOW box [255, 255, 0, 255]
        provider.add_ui_tex(10, 16, 16, vec![255, 255, 0, 255].repeat(256));
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        let (w, h): (u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetUITexture(10)
                assert(tex ~= nil, "GetUITexture must return texture")
                return w, h
                "#,
            )
            .eval()
            .unwrap();
        assert_eq!((w, h), (16, 16));

        // Request missing UI texture
        let miss: bool = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetUITexture(9999)
                return tex == nil and w == nil and h == nil
                "#,
            )
            .eval()
            .unwrap();
        assert!(miss, "missing UI texture must return nil tuple");

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_real_disc_ui_and_item_icon_pixel_match() {
    crate::modhost::big_stack(|| {
        let Some(path) = std::env::var("EQOA_ISO").ok().filter(|p| !p.is_empty()) else {
            eprintln!("SKIP host_icon: EQOA_ISO not set");
            return;
        };

        let mut iso = match iso::Iso::open(&path) {
            Ok(iso) => iso,
            Err(e) => {
                eprintln!("SKIP host_icon: failed to open disc {path}: {e}");
                return;
            }
        };

        // Note: SPELLICON.ESF is not present on the EQOA Frontiers disc.
        // The disc stores UI and ability plate textures in DATA2/UI.CSF and item icons in DATA/ITEMICON.ESF.
        let ui_bytes = match iso.read("UI.CSF") {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("SKIP host_icon: UI.CSF not found on disc: {e}");
                return;
            }
        };

        let item_bytes = match iso.read("ITEMICON.ESF") {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("SKIP host_icon: ITEMICON.ESF not found on disc: {e}");
                return;
            }
        };

        let ui_container = match esf::Container::open(ui_bytes) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("SKIP host_icon: UI.CSF parse error: {e}");
                return;
            }
        };

        let item_container = match esf::Container::open(item_bytes) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("SKIP host_icon: ITEMICON.ESF parse error: {e}");
                return;
            }
        };

        // Find first decodable ability/UI surface in UI.CSF
        let Some(ability_surface) = ui_container
            .surfaces
            .iter()
            .find(|s| s.decode(&ui_container.data).is_some())
        else {
            eprintln!("SKIP host_icon: no decodable surface in UI.CSF");
            return;
        };
        let stock_ability = ability_surface.decode(&ui_container.data).unwrap();
        let ability_id = ability_surface.dict_id as u32;

        // Find first decodable item surface in ITEMICON.ESF
        let Some(item_surface) = item_container
            .surfaces
            .iter()
            .find(|s| s.decode(&item_container.data).is_some())
        else {
            eprintln!("SKIP host_icon: no decodable surface in ITEMICON.ESF");
            return;
        };
        let stock_item = item_surface.decode(&item_container.data).unwrap();
        let item_id = item_surface.dict_id as u32;

        let mut lib = esf::Library::new();
        lib.add("UI.CSF", ui_container);
        lib.add("ITEMICON.ESF", item_container);
        icons::update_live_data(&lib, None, &[item_id]);

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => {
                eprintln!("SKIP host_icon: no GPU adapter");
                return;
            }
        };

        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        // Query ability icon via Lua
        let (ab_w, ab_h): (u32, u32) = host
            .lua
            .load(&format!(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture({})
                assert(tex ~= nil, "ability icon texture must not be nil")
                return w, h
                "#,
                ability_id
            ))
            .eval()
            .unwrap();
        assert_eq!(ab_w, stock_ability.width);
        assert_eq!(ab_h, stock_ability.height);

        // Byte-for-byte pixel comparison for ability icon against stock HUD decode path
        icons::with_active_provider(|p| {
            let decoded = p
                .decode_icon(ability_id)
                .expect("provider must decode ability icon");
            assert_eq!(
                decoded.rgba, stock_ability.rgba,
                "ability icon pixels must match stock HUD decode path byte-for-byte"
            );
        });

        // Query item icon via Lua
        let (it_w, it_h): (u32, u32) = host
            .lua
            .load(&format!(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture({})
                assert(tex ~= nil, "item icon texture must not be nil")
                return w, h
                "#,
                item_id
            ))
            .eval()
            .unwrap();
        assert_eq!(it_w, stock_item.width);
        assert_eq!(it_h, stock_item.height);

        // Byte-for-byte pixel comparison for item icon against stock HUD decode path
        icons::with_active_provider(|p| {
            let decoded = p
                .decode_icon(item_id)
                .expect("provider must decode item icon");
            assert_eq!(
                decoded.rgba, stock_item.rgba,
                "item icon pixels must match stock HUD decode path byte-for-byte"
            );
        });

        let snap_size = icons::snapshot_size_bytes();
        assert!(snap_size > 0, "snapshot size must be greater than zero");
        eprintln!(
            "SUCCESS host_icon: real disc ability icon {} ({}x{}) and item icon {} ({}x{}) matched stock HUD decode path byte-for-byte (snapshot: {} bytes / {:.2} MiB)",
            ability_id,
            ab_w,
            ab_h,
            item_id,
            it_w,
            it_h,
            snap_size,
            snap_size as f64 / (1024.0 * 1024.0)
        );
    });
}

fn make_test_container_with_surface(dict_id: i32, w: i32, h: i32) -> esf::Container {
    let pal_entries = 256;
    let mut body = Vec::new();
    body.extend_from_slice(&dict_id.to_le_bytes());
    body.extend_from_slice(&w.to_le_bytes());
    body.extend_from_slice(&h.to_le_bytes());
    body.extend_from_slice(&1i32.to_le_bytes()); // depth = 1
    body.extend_from_slice(&1i32.to_le_bytes()); // mips = 1
    body.extend_from_slice(&(pal_entries as i32).to_le_bytes());
    let mut pal = vec![0u8; pal_entries * 4];
    pal[4] = 255;
    pal[5] = 0;
    pal[6] = 0;
    pal[7] = 255;
    body.extend_from_slice(&pal);
    body.extend_from_slice(&w.to_le_bytes());
    let mut pix = vec![0u8; (w * h) as usize];
    pix[0] = 1;
    body.extend_from_slice(&pix);

    let body_len = body.len();
    let mut rec = Vec::new();
    rec.extend_from_slice(&0x1000u16.to_le_bytes()); // SURFACE
    rec.extend_from_slice(&0i16.to_le_bytes());
    rec.extend_from_slice(&(body_len as i32).to_le_bytes());
    rec.extend_from_slice(&0u32.to_le_bytes());
    rec.extend_from_slice(&body);

    esf::Container::parse_records(rec)
}

#[test]
fn icon_cache_zone_streaming_does_not_trigger_resnapshot() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(100, 32, 32));

        // Initial update snapshots UI.CSF
        icons::update_live_data(&lib, None, &[]);
        let count1 = icons::snapshot_count();
        let bytes1 = icons::snapshot_size_bytes();
        assert_eq!(bytes1, 4096); // 32x32x4 decoded RGBA

        // Simulate zone streaming: add multiple unrelated world/zone containers
        for i in 1..=10 {
            let mut zone_c = esf::Container::empty();
            zone_c.data = vec![0u8; 100_000]; // 100 KB each (1 MB total)
            lib.add(format!("TUNARIA.ESF#{i}+"), zone_c);
        }

        // Call update_live_data again as happens per frame
        icons::update_live_data(&lib, None, &[]);

        // Snapshot count must NOT increase, and snapshot size must remain only the icon containers
        assert_eq!(
            icons::snapshot_count(),
            count1,
            "adding unrelated files (zone streaming) must NOT trigger a re-snapshot or copy"
        );
        assert_eq!(
            icons::snapshot_size_bytes(),
            bytes1,
            "snapshot size must not clone streamed zone containers"
        );
    });
}

#[test]
fn icon_cache_server_art_outside_ui_resolves_after_prefetch() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(1001, 32, 32));
        lib.add(
            "SS-ART.CSF",
            make_test_container_with_surface(77777, 32, 32),
        );

        // Prefetch id 77777 (server art outside UI.CSF)
        icons::update_live_data(&lib, None, &[77777]);
        assert!(
            icons::snapshot_has_icon(77777),
            "prefetched server art icon must be present in snapshot"
        );

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        let (loaded, w, h): (bool, u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(77777)
                return tex ~= nil, w or 0, h or 0
                "#,
            )
            .eval()
            .unwrap();

        assert!(
            loaded,
            "server art icon outside UI.CSF must resolve after prefetch"
        );
        assert_eq!((w, h), (32, 32));
    });
}

#[test]
fn icon_cache_prefetch_set_follows_game_state_lists() {
    crate::modhost::big_stack(|| {
        use std::collections::BTreeMap;
        let mut abilities = BTreeMap::new();
        let mut ab1 = net::dump::Ability::default();
        ab1.icon_front = 54321;
        ab1.icon_back = 12345;
        abilities.insert(1, ab1);

        let mut hud_menus = crate::hudmenu::HudMenus::default();
        hud_menus.defs[0].entries = vec![crate::hudmenu::Entry {
            icon_back: -1, art: -1, icon2: 33333,
            x08: 44444,
            msg: 0,
            id: 0,
            count: -1,
        }];

        let mut effects = net::dump::Effects::default();
        effects.count = 2;
        effects.icon[0] = 66666;
        effects.icon[1] = 77777;

        let inventory = vec![net::dump::NetItem {
            item: net::dump::Item {
                icon: 88888,
                icon2: 99999,
                ..Default::default()
            },
            ..Default::default()
        }];

        let ids = icons::collect_prefetch_ids(&abilities, &hud_menus, &effects, &inventory);

        assert!(ids.contains(&54321), "must contain ability icon_front");
        assert!(ids.contains(&12345), "must contain ability icon_back");
        assert!(ids.contains(&33333), "must contain hudmenu icon2");
        assert!(ids.contains(&44444), "must contain hudmenu x08");
        assert!(ids.contains(&66666), "must contain effect icon 0");
        assert!(ids.contains(&77777), "must contain effect icon 1");
        assert!(ids.contains(&88888), "must contain item icon");
        assert!(ids.contains(&99999), "must contain item icon2");
    });
}

#[test]
fn icon_cache_lazy_fallback_queues_and_resolves_on_next_frame() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(1001, 32, 32));
        lib.add(
            "ADDART.CSF",
            make_test_container_with_surface(88888, 32, 32),
        );

        // Frame 1: update without prefetching 88888
        icons::update_live_data(&lib, None, &[]);
        assert!(
            !icons::snapshot_has_icon(88888),
            "88888 must not be in snapshot before prefetch or lazy lookup"
        );

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        // Frame 1 Lua call: not in snapshot -> returns nil, queues for next frame
        let frame1_loaded: bool = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(88888)
                return tex ~= nil
                "#,
            )
            .eval()
            .unwrap();
        assert!(
            !frame1_loaded,
            "frame 1 lookup must return nil and queue hash"
        );

        // Frame 2: update_live_data drains the pending queue and loads 88888 from ADDART.CSF
        icons::update_live_data(&lib, None, &[]);
        assert!(
            icons::snapshot_has_icon(88888),
            "frame 2 must have resolved and loaded queued hash 88888"
        );

        // Frame 2 Lua call: now resolved and returns texture!
        let (frame2_loaded, w, h): (bool, u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(88888)
                return tex ~= nil, w or 0, h or 0
                "#,
            )
            .eval()
            .unwrap();
        assert!(frame2_loaded, "frame 2 lookup must succeed for queued hash");
        assert_eq!((w, h), (32, 32));
    });
}

#[test]
fn icon_cache_real_disc_enumerated_ability_icons_resolve() {
    crate::modhost::big_stack(|| {
        let Ok(iso_path) = std::env::var("EQOA_ISO") else {
            eprintln!("SKIP host_icon: EQOA_ISO not set");
            return;
        };
        let mut iso = match iso::Iso::open(&iso_path) {
            Ok(iso) => iso,
            Err(e) => {
                eprintln!("SKIP host_icon: failed to open disc {iso_path}: {e}");
                return;
            }
        };

        let ui_bytes = match iso.read("UI.CSF") {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("SKIP host_icon: UI.CSF not found on disc: {e}");
                return;
            }
        };

        let ui_container = match esf::Container::open(ui_bytes) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("SKIP host_icon: failed to parse UI.CSF: {e}");
                return;
            }
        };

        let mut lib = esf::Library::new();
        let file_idx = lib.add("UI.CSF", ui_container);
        icons::update_live_data(&lib, None, &[]);

        let c = lib.file(file_idx);
        let ability_surfaces: Vec<esf::Surface> = c
            .surfaces
            .iter()
            .filter(|s| s.width == 32 && s.height == 32)
            .cloned()
            .collect();

        assert_eq!(
            ability_surfaces.len(),
            48,
            "UI.CSF must contain exactly 48 32x32 ability icon surfaces"
        );

        let opts = icons::TrimOptions {
            trim_transparent: true,
            trim_color: true,
            color: None,
        };

        let mut matched = 0;
        for s in &ability_surfaces {
            let stock_img = s
                .decode(&lib.file(file_idx).data)
                .expect("stock HUD decode must succeed on UI.CSF ability surface");

            assert!(
                icons::snapshot_has_icon(s.dict_id as u32),
                "snapshot must contain UI.CSF ability surface {}",
                s.dict_id
            );

            icons::with_active_provider(|p| {
                let decoded = p
                    .decode_icon(s.dict_id as u32)
                    .expect("provider must decode ability surface");
                assert_eq!(
                    decoded.rgba, stock_img.rgba,
                    "provider decoded pixels must match stock HUD decode byte-for-byte"
                );
            });

            let trimmed = icons::trim_rgba(&stock_img.rgba, stock_img.width, stock_img.height, opts);
            assert!(
                trimmed.is_some(),
                "trim must succeed on UI.CSF ability surface {}",
                s.dict_id
            );
            matched += 1;
        }

        assert_eq!(matched, 48);
        let snap_size = icons::snapshot_size_bytes();
        eprintln!(
            "SUCCESS host_icon: all 48/48 enumerated ability icon surfaces from UI.CSF resolved, matched stock HUD byte-for-byte, and trimmed ok (snapshot size: {} bytes / {:.2} MiB)",
            snap_size,
            snap_size as f64 / (1024.0 * 1024.0)
        );
    });
}

#[test]
fn icon_cache_ui_texture_budget_does_not_starve_get_texture() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        // 64 distinct UI textures
        for id in 0..64 {
            provider.add_ui_tex(id, 16, 16, vec![255, 255, 0, 255].repeat(256));
        }
        // 1 ability icon
        let (w, h, rgba) = make_test_icon_surface();
        provider.add(9001, w, h, rgba);
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        let cache = attach(&host, textures);

        // Fill all 64 UI texture slots (host.execute resets the instruction budget to 200,000)
        host.execute(
            r#"
            local Icon = _G.IconShim
            Icon.Acquire("ui_test")
            _G.ui_held = {}
            for id = 0, 63 do
                _G.ui_held[id + 1] = Icon.GetUITexture(id)
                assert(_G.ui_held[id + 1] ~= nil)
            end
            "#,
        )
        .unwrap();
        assert_eq!(cache.borrow().ui_cached_count(), 64);

        // Calling GetTexture must NOT return nil (it has its own independent 64-texture budget)
        let (icon_tex_loaded, ab_w, ab_h): (bool, u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(9001, { trim_color = true })
                return tex ~= nil, w, h
                "#,
            )
            .eval()
            .unwrap();
        assert!(
            icon_tex_loaded,
            "filling UI textures must not starve GetTexture"
        );
        assert_eq!((ab_w, ab_h), (22, 22));

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_after_render_cleans_unreferenced_stale_textures() {
    crate::modhost::big_stack(|| {
        let mut provider = SyntheticProvider::new();
        provider.add(1001, 10, 10, vec![255, 0, 0, 255].repeat(100));
        icons::set_custom_icon_provider(Some(Box::new(provider)));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        textures
            .borrow_mut()
            .set_budget(crate::modhost::ui::textures::ADDON_BUDGET);
        let cache = attach(&host, textures.clone());

        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                Icon.Acquire("stale_test")
                _G.stale_held = Icon.GetTexture(1001)
                assert(_G.stale_held ~= nil)
                "#,
            )
            .exec()
            .unwrap();

        // F9 / art change
        icons::notify_art_changed();

        // Provider gen 1
        let mut provider2 = SyntheticProvider::new();
        provider2.add(1001, 10, 10, vec![0, 0, 255, 255].repeat(100));
        provider2.generation = 1;
        icons::set_custom_icon_provider(Some(Box::new(provider2)));

        // Requesting under gen 1 moves old texture to stale_textures
        host.lua
            .load(
                r#"
                local Icon = _G.IconShim
                _G.fresh_held = Icon.GetTexture(1001)
                assert(_G.fresh_held ~= nil)
                "#,
            )
            .exec()
            .unwrap();
        assert_eq!(cache.borrow().stale_count(), 1);

        // Drop the held old handle in Lua and collect GC
        host.lua
            .load(
                r#"
                _G.stale_held = nil
                "#,
            )
            .exec()
            .unwrap();
        host.lua.gc_collect().unwrap();

        // Call cleanup_active_stale (as called per-frame by after_render) WITHOUT calling GetTexture
        icons::cleanup_active_stale();

        // Stale texture must be cleaned up immediately
        assert_eq!(
            cache.borrow().stale_count(),
            0,
            "stale textures without live Lua handles must be freed during after_render without GetTexture"
        );

        icons::set_custom_icon_provider(None);
    });
}

#[test]
fn icon_cache_steady_frames_zero_atlas_and_safelibrary_clones() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(1001, 32, 32));

        let mut abilities = std::collections::BTreeMap::new();
        let mut ab = net::dump::Ability::default();
        ab.icon_front = 1001;
        abilities.insert(1, ab);

        // Initial frame: initialize library and snapshot
        let ids = icons::get_cached_or_collect_prefetch_ids(
            &abilities,
            &crate::hudmenu::HudMenus::default(),
            &net::dump::Effects::default(),
            &[],
        );
        icons::update_live_data(&lib, None, &ids);

        // Baseline frame: registers steady fingerprint
        let base_ids = icons::get_cached_or_collect_prefetch_ids(
            &abilities,
            &crate::hudmenu::HudMenus::default(),
            &net::dump::Effects::default(),
            &[],
        );
        icons::update_live_data(&lib, None, &base_ids);

        // Simulate an active provider holding an Arc to SafeLibrary (strong_count > 1)
        let _held_provider_arc = icons::clone_snapshot_arc().expect("snapshot must exist");

        // Reset counters before steady frames
        icons::reset_test_counters();

        // Run 10 steady frames with unchanged abilities
        for _ in 0..10 {
            let steady_ids = icons::get_cached_or_collect_prefetch_ids(
                &abilities,
                &crate::hudmenu::HudMenus::default(),
                &net::dump::Effects::default(),
                &[],
            );
            // Fingerprint unchanged -> steady_ids is empty
            assert!(
                steady_ids.is_empty(),
                "steady frame prefetch ids must be empty"
            );
            icons::update_live_data(&lib, None, &steady_ids);
        }

        // Even if prefetch_ids is passed with already-cached abilities, zero clones occur
        for _ in 0..5 {
            icons::update_live_data(&lib, None, &[1001]);
        }

        assert_eq!(
            icons::atlas_clone_count(),
            0,
            "steady frames must perform zero atlas clones"
        );
        assert_eq!(
            icons::safe_library_clone_count(),
            0,
            "steady frames must perform zero SafeLibrary clones"
        );
    });
}

#[test]
fn icon_cache_newly_learned_ability_resolves_on_next_frame() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(1001, 32, 32));
        lib.add(
            "SS-ART.CSF",
            make_test_container_with_surface(77777, 32, 32),
        );

        let mut abilities = std::collections::BTreeMap::new();
        let mut ab1 = net::dump::Ability::default();
        ab1.icon_front = 1001;
        abilities.insert(1, ab1);

        // Frame 1: only ability 1
        let ids1 = icons::get_cached_or_collect_prefetch_ids(
            &abilities,
            &crate::hudmenu::HudMenus::default(),
            &net::dump::Effects::default(),
            &[],
        );
        icons::update_live_data(&lib, None, &ids1);
        assert!(icons::snapshot_has_icon(1001));
        assert!(!icons::snapshot_has_icon(77777));

        let gpu = match TestGpu::new() {
            Some(g) => g,
            None => return,
        };
        let host = Host::new().unwrap();
        let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
        attach(&host, textures);

        // Player learns new ability with icon 77777
        let mut ab2 = net::dump::Ability::default();
        ab2.icon_front = 77777;
        abilities.insert(2, ab2);

        // Frame 2: prefetch detects list change
        let ids2 = icons::get_cached_or_collect_prefetch_ids(
            &abilities,
            &crate::hudmenu::HudMenus::default(),
            &net::dump::Effects::default(),
            &[],
        );
        assert!(ids2.contains(&77777));
        icons::update_live_data(&lib, None, &ids2);

        // Newly learned ability's icon resolves on next frame!
        assert!(
            icons::snapshot_has_icon(77777),
            "newly learned ability icon must resolve on next frame after list changes"
        );

        let (loaded, w, h): (bool, u32, u32) = host
            .lua
            .load(
                r#"
                local Icon = _G.IconShim
                local tex, w, h = Icon.GetTexture(77777)
                return tex ~= nil, w or 0, h or 0
                "#,
            )
            .eval()
            .unwrap();
        assert!(loaded);
        assert_eq!((w, h), (32, 32));
    });
}

#[test]
fn icon_cache_unresolvable_id_looked_up_once_not_every_frame() {
    crate::modhost::big_stack(|| {
        let mut lib = esf::Library::new();
        lib.add("UI.CSF", make_test_container_with_surface(1001, 32, 32));

        // Reset counters
        icons::reset_test_counters();

        let unresolvable = 999999u32;

        // Frame 1: looked up in library, not found, recorded in failed lookups
        icons::update_live_data(&lib, None, &[unresolvable]);
        assert_eq!(
            icons::lookup_attempt_count(),
            1,
            "first encounter of unresolvable ID must attempt lookup exactly once"
        );

        // Frames 2..10: repeated encounter must NOT retry lookup
        for _ in 2..=10 {
            icons::update_live_data(&lib, None, &[unresolvable]);
        }
        assert_eq!(
            icons::lookup_attempt_count(),
            1,
            "unresolvable ID must not be retried every frame"
        );

        // Simulate art / library view change
        lib.set_view(esf::Era::Y2002);
        icons::update_live_data(&lib, None, &[]);

        // After art/library change, retry is permitted once
        icons::update_live_data(&lib, None, &[unresolvable]);
        assert_eq!(
            icons::lookup_attempt_count(),
            2,
            "unresolvable ID may retry once after an art/library change"
        );
    });
}

#[test]
fn icon_cache_high_bit_surface_id_resolves_as_u32_and_zero_control() {
    let mut lib = esf::Library::new();
    let negative_id = -1000i32; // 0xFFFFFC18 as u32: the container stores the id signed
    let expected_u32 = negative_id as u32;
    lib.add("SPELLICON.ESF", make_test_container_with_surface(negative_id, 32, 32));

    icons::update_live_data(&lib, None, &[expected_u32]);
    assert!(icons::snapshot_has_icon(expected_u32), "a surface with bit 31 set is indexed by its u32 hash");

    let Some(gpu) = TestGpu::new() else {
        eprintln!("SKIP icon_cache_high_bit_surface_id_resolves_as_u32_and_zero_control: no GPU available");
        return;
    };
    let host = Host::new().unwrap();
    let textures = Textures::new(&gpu.device, &gpu.queue, gpu.renderer.clone());
    attach(&host, textures);

    let (loaded, w, h): (bool, u32, u32) = host
        .lua
        .load(format!(
            r#"
            local tex, w, h = IconShim.GetTexture({expected_u32})
            return tex ~= nil, w or 0, h or 0
            "#
        ))
        .eval()
        .unwrap();
    assert!(loaded, "eqoa.icons.resource with the unsigned hash must resolve");
    assert_eq!((w, h), (32, 32));

    // negative control: hash 0 (what a max(0) clamp of the negative hash would ask for) answers nothing
    let loaded_zero: bool = host.lua.load("return IconShim.GetTexture(0) ~= nil").eval().unwrap();
    assert!(!loaded_zero, "control: hash 0 resolves nothing");
}
