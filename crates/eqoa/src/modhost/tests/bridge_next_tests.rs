use super::*;
use dear_imgui_rs::Context;

#[test]
fn host_review_color_flags_accept_legacy_unused_bits() {
    modern_script(
        "eqoa.imgui.Begin('flags');local rgb=eqoa.imgui.ColorEdit3('rgb',{0.1,0.2,0.3},1+32768+65536);assert(#rgb==3);assert(not pcall(function() eqoa.imgui.ColorEdit3('bad',{0,0,0},1048576+2097152) end));eqoa.imgui.End()",
    );
}

#[test]
fn host_review_rounded_flags_translate_legacy_closed() {
    modern_script(
        "eqoa.imgui.Begin('flags');local d=eqoa.imgui.GetWindowDrawList();local a,b=eqoa.imgui.vec2(0,0),eqoa.imgui.vec2(40,40);d:AddImageRounded(test_tex,a,b,a,b,-1,5,48+1);assert(not pcall(function() d:AddImageRounded(test_tex,a,b,a,b,-1,5,2) end));eqoa.imgui.End()",
    );
}

fn modern_script(source: &str) {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    host.lua
        .globals()
        .set(
            "test_tex",
            mlua::LightUserData(std::ptr::dangling_mut::<std::ffi::c_void>()),
        )
        .unwrap();
    context.frame();
    let result = bridge.invoke(|| host.execute(source));
    drop(context.render_legacy());
    result.unwrap();
}

#[test]
fn host_modern_color_edit3_returns_fresh_rgb_and_changed() {
    modern_script(
        "eqoa.imgui.Begin('rgb');local input={0.25,0.5,0.75,0.2};local rgb,changed=eqoa.imgui.ColorEdit3('color',input);assert(#rgb==3 and rgb~=input and rgb[2]==0.5 and changed==false and input[4]==0.2);local defaults=eqoa.imgui.ColorEdit3('defaults',{});assert(#defaults==3 and defaults[1]==0 and defaults[3]==0);eqoa.imgui.End()",
    );
}



#[test]
fn host_modern_slider_accepts_avoids_literal_percentage_safely() {
    modern_script(
        "eqoa.imgui.Begin('percent');local n,changed=eqoa.imgui.SliderFloat('threshold',0.25,0.05,0.9,'25%');assert(n==0.25 and changed==false);assert(not pcall(function() eqoa.imgui.SliderFloat('unsafe',0.25,0.05,0.9,'%n') end));eqoa.imgui.End()",
    );
}

#[test]
fn host_modern_group_error_recovers_native_stack() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    context.frame();
    assert!(
        bridge
            .invoke(|| host.execute("eqoa.imgui.Begin('group');eqoa.imgui.BeginGroup();error('intentional')"))
            .is_err()
    );
    assert!(bridge.frame.borrow().stack.is_empty());
    bridge.invoke(|| host.execute("eqoa.imgui.Begin('group');eqoa.imgui.BeginGroup();eqoa.imgui.Text('recovered');eqoa.imgui.EndGroup();eqoa.imgui.End()")).unwrap();
    drop(context.render_legacy());
}

#[test]
fn host_modern_rounded_image_geometry_budget_and_epoch() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    host.lua
        .globals()
        .set(
            "test_tex",
            mlua::LightUserData(std::ptr::dangling_mut::<std::ffi::c_void>()),
        )
        .unwrap();
    context.frame();
    bridge.invoke(|| host.execute("local a,b=eqoa.imgui.vec2(0,0),eqoa.imgui.vec2(40,40);saved=eqoa.imgui.GetBackgroundDrawList();saved:AddImageRounded(test_tex,a,b,a,b,-1,20,0)")).unwrap();
    let charged = bridge.frame.borrow().geometry;
    assert!(charged > 4 * 24);
    let native = unsafe { sys::igGetBackgroundDrawList(std::ptr::null_mut()) };
    assert!(
        unsafe { (*native).VtxBuffer.Size } > 4,
        "rounded corners must tessellate"
    );
    assert!(bridge.invoke(|| host.execute("local a,b=eqoa.imgui.vec2(0,0),eqoa.imgui.vec2(40,40);for i=1,4096 do saved:AddImageRounded(test_tex,a,b,a,b,-1,2000) end")).unwrap_err().to_string().contains("geometry budget"));
    drop(context.render_legacy());
    context.frame();
    assert!(
        bridge
            .invoke(|| host
                .execute("local p=eqoa.imgui.vec2();saved:AddImageRounded(test_tex,p,p,p,p,-1,5)"))
            .unwrap_err()
            .to_string()
            .contains("expired")
    );
    drop(context.render_legacy());
}

#[test]
fn host_modern_group_bounds_and_indent_roundtrip() {
    modern_script(
        "eqoa.imgui.Begin('layout');local x,y=eqoa.imgui.GetCursorPos();eqoa.imgui.Indent(17);local ix=eqoa.imgui.GetCursorPos();assert(math.abs(ix-x-17)<0.01);eqoa.imgui.Unindent(17);local ux=eqoa.imgui.GetCursorPos();assert(math.abs(ux-x)<0.01);eqoa.imgui.Indent();eqoa.imgui.Unindent();eqoa.imgui.BeginGroup();eqoa.imgui.Dummy(40,20);eqoa.imgui.EndGroup();assert(not pcall(eqoa.imgui.EndGroup));eqoa.imgui.End()",
    );
}

#[test]
fn host_modern_rounded_image_validates_handle_and_draws() {
    modern_script(
        "eqoa.imgui.Begin('image');local d=eqoa.imgui.GetWindowDrawList();local a,b=eqoa.imgui.vec2(0,0),eqoa.imgui.vec2(40,40);assert(not pcall(function() d:AddImageRounded(nil,a,b,a,b,-1,5) end));d:AddImageRounded(test_tex,a,b,eqoa.imgui.vec2(0,0),eqoa.imgui.vec2(1,1),-1,5);eqoa.imgui.End()",
    );
}

fn context() -> Context {
    let mut context = Context::create();
    context
        .set_ini_filename::<std::path::PathBuf>(None)
        .unwrap();
    context.io_mut().set_display_size([640.0, 480.0]);
    context.io_mut().set_delta_time(1.0 / 60.0);
    context
        .font_atlas()
        .try_claim_legacy_renderer()
        .unwrap()
        .build();
    context
}

#[test]
fn host_bridge_next_begin_overload_open_precedes_draw_and_always_requires_end() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    // New windows auto-fit for their initial frames even when collapsed.
    // Establish the actual native window before asserting collapsed visibility.
    for _ in 0..2 {
        context.frame();
        bridge
            .invoke(|| host.execute("eqoa.imgui.Begin('collapsed',true);eqoa.imgui.End()"))
            .unwrap();
        drop(context.render_legacy());
    }
    context.frame();
    unsafe {
        sys::igSetNextWindowCollapsed(true, sys::ImGuiCond_Always as i32);
    }
    let script=host.compile("local open,draw=eqoa.imgui.Begin('collapsed',true);assert(open==true and draw==false,'Begin must return open,shouldDraw: '..tostring(open)..'/'..tostring(draw));eqoa.imgui.End()").unwrap();
    let result = bridge.invoke(|| host.run(&script));
    // Render after the guarded invocation even on RED failure: all scopes must
    // already have been unwound before the next native frame.
    drop(context.render_legacy());
    result.unwrap();
    context.frame();
    unsafe {
        sys::igSetNextWindowCollapsed(false, sys::ImGuiCond_Always as i32);
    }
    let script=host.compile("local open,draw=eqoa.imgui.Begin('closed-input',false);assert(open==false and type(draw)=='boolean');eqoa.imgui.End();assert(select('#',eqoa.imgui.Begin('one-return'))==1);eqoa.imgui.End()").unwrap();
    bridge.invoke(|| host.run(&script)).unwrap();
    drop(context.render_legacy());
    context.frame();
    let script = host.compile("eqoa.imgui.Begin('missing-End',false)").unwrap();
    bridge.invoke(|| host.run(&script)).unwrap();
    assert!(
        bridge
            .drain_diagnostics()
            .iter()
            .any(|d| d.contains("unbalanced ImGui stacks recovered"))
    );
    assert!(bridge.frame.borrow().stack.is_empty());
    drop(context.render_legacy());
}

#[test]
fn host_bridge_next_common_widget_defaults_returns_and_native_scopes() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    let script=host.compile(r#"
        eqoa.imgui.Begin('common widgets')
        assert(type(eqoa.imgui.Button('sized',80,20))=='boolean')
        assert(type(eqoa.imgui.Button('default'))=='boolean')
        assert(type(eqoa.imgui.RadioButton('bool',false))=='boolean')
        local n,c=eqoa.imgui.RadioButton('int',2,3);assert(n==2 and c==false)
        n,c=eqoa.imgui.Combo('combo',0,{'One','Two'},2);assert(n==0 and c==false)
        n,c=eqoa.imgui.Combo('missing item',1,{'One'},2,4);assert(n==1 and c==false)
        n,c=eqoa.imgui.InputInt('input',7);assert(n==7 and c==false)
        eqoa.imgui.BulletText('literal %n %s');eqoa.imgui.TextColored(1,0,0,1,'red %n');eqoa.imgui.TextDisabled('disabled %f')
        eqoa.imgui.TextWrapped('wrap %d');eqoa.imgui.TextUnformatted('raw %s')
        eqoa.imgui.PushTextWrapPos();eqoa.imgui.TextWrapped('bounded');eqoa.imgui.PopTextWrapPos()
        eqoa.imgui.Separator();eqoa.imgui.Dummy(4,4)
        eqoa.imgui.PushStyleColor(eqoa.imgui.Col.PlotHistogram,0,1,0,1)
        eqoa.imgui.ProgressBar(0.5);eqoa.imgui.ProgressBar(-0.4*eqoa.imgui.GetTime(),80,12,'50% %n');eqoa.imgui.PopStyleColor()
        assert(type(eqoa.imgui.IsItemHovered())=='boolean' and type(eqoa.imgui.IsItemActive())=='boolean')
        eqoa.imgui.SetTooltip('literal %n');eqoa.imgui.SetKeyboardFocusHere(0)
        local open,draw=eqoa.imgui.CollapsingHeader('header',true,eqoa.imgui.TreeNodeFlags.DefaultOpen)
        assert(open==true and type(draw)=='boolean')
        assert(type(eqoa.imgui.CollapsingHeader('header flags',0))=='boolean')
        assert(type(eqoa.imgui.BeginChild('child',100,50,eqoa.imgui.ChildFlags.Border))=='boolean')
        eqoa.imgui.Text('child body');eqoa.imgui.EndChild()
        if eqoa.imgui.BeginTabBar('tabs') then
            local open,draw=eqoa.imgui.BeginTabItem('tab',true);assert(open==true and type(draw)=='boolean')
            if draw then eqoa.imgui.Text('tab body');eqoa.imgui.EndTabItem() end
            eqoa.imgui.EndTabBar()
        end
        eqoa.imgui.End()
        assert(eqoa.imgui.WindowFlags.NoNav==eqoa.imgui.WindowFlags.NoNavInputs+eqoa.imgui.WindowFlags.NoNavFocus)
        assert(eqoa.imgui.WindowFlags.NoDecoration==eqoa.imgui.WindowFlags.NoTitleBar+eqoa.imgui.WindowFlags.NoResize+eqoa.imgui.WindowFlags.NoScrollbar+eqoa.imgui.WindowFlags.NoCollapse)
        assert(eqoa.imgui.WindowFlags.NoInputs==eqoa.imgui.WindowFlags.NoMouseInputs+eqoa.imgui.WindowFlags.NoNav)
        eqoa.imgui.Begin('menu widgets',true,eqoa.imgui.WindowFlags.MenuBar)
        if eqoa.imgui.BeginMenuBar() then
            assert(eqoa.imgui.BeginMenu('disabled',false)==false)
            local selected,activated=eqoa.imgui.MenuItem('item','Ctrl+X',true,false)
            assert(selected==true and activated==false)
            assert(type(eqoa.imgui.MenuItem('one return'))=='boolean')
            eqoa.imgui.EndMenuBar()
        end
        eqoa.imgui.End()
        if eqoa.imgui.BeginMainMenuBar() then eqoa.imgui.MenuItem('main');eqoa.imgui.EndMainMenuBar() end
    "#).unwrap();
    context.frame();
    let result = bridge.invoke(|| host.run(&script));
    drop(context.render_legacy());
    result.unwrap();
    context.frame();
    bridge.invoke(|| {
        host.execute("eqoa.imgui.Begin('tree')")?;
        unsafe {sys::igSetNextItemOpen(true,sys::ImGuiCond_Always as i32);}
        host.execute("assert(eqoa.imgui.TreeNode('id','literal %n'));eqoa.imgui.Text('node');eqoa.imgui.TreePop();eqoa.imgui.End()")
    }).unwrap();
    drop(context.render_legacy());
}

#[test]
fn host_bridge_next_mismatched_closed_unclosed_scopes_and_quotas_recover() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    let second = Host::new().unwrap();
    let healthy = Bridge::install(&second).unwrap();
    bridge.set_call_limit(4096);
    for source in [
        "eqoa.imgui.End()",
        "eqoa.imgui.Begin('parent');eqoa.imgui.BeginChild('child',80,30);eqoa.imgui.End()",
        "eqoa.imgui.Begin('parent');eqoa.imgui.BeginTabItem('orphan')",
        "eqoa.imgui.Begin('parent');if eqoa.imgui.BeginTabBar('bar') then eqoa.imgui.End() end",
        "eqoa.imgui.Begin('parent');if eqoa.imgui.BeginTabBar('bar') then local o,d=eqoa.imgui.BeginTabItem('item',true);if d then eqoa.imgui.EndTabBar() end end",
        "eqoa.imgui.Begin('parent');eqoa.imgui.PushTextWrapPos();eqoa.imgui.End()",
        "eqoa.imgui.Begin('parent');assert(not eqoa.imgui.BeginMenu('disabled',false));eqoa.imgui.EndMenu()",
        "eqoa.imgui.Begin('parent');assert(not eqoa.imgui.TreeNode('closed node'));eqoa.imgui.TreePop()",
        "eqoa.imgui.Begin('parent');eqoa.imgui.PushStyleColor(eqoa.imgui.Col.Text,1,0,0,1);eqoa.imgui.BeginChild('child',80,30);eqoa.imgui.PopStyleColor()",
        "eqoa.imgui.Begin('parent');eqoa.imgui.PushTextWrapPos();eqoa.imgui.BeginChild('child',80,30);eqoa.imgui.PopTextWrapPos()",
        "eqoa.imgui.Begin('parent');eqoa.imgui.InputInt('bad',0,1,100,4194304)", // callback flag with no callback must never reach native
        "eqoa.imgui.Begin('parent');eqoa.imgui.Combo('huge',0,{},257)",
        "eqoa.imgui.Begin('parent');eqoa.imgui.Button('nan',0/0,1)",
        "eqoa.imgui.Begin('parent');eqoa.imgui.TextUnformatted('text','unrelated-end')",
        "eqoa.imgui.Begin('parent');for i=1,80 do eqoa.imgui.PushTextWrapPos() end",
        "eqoa.imgui.Begin('parent');for i=1,5000 do eqoa.imgui.Separator() end",
    ] {
        if source.contains("BeginTabItem('item'") {
            // Tabs that disappear for several negative-control frames lose
            // selection. Warm this item immediately before its mismatched End.
            for _ in 0..2 {
                context.frame();
                bridge.invoke(|| host.execute("eqoa.imgui.SetNextWindowSize(400,300,eqoa.imgui.Cond.Always);eqoa.imgui.Begin('parent');if eqoa.imgui.BeginTabBar('bar') then local o,d=eqoa.imgui.BeginTabItem('item',true,eqoa.imgui.TabItemFlags.SetSelected);if d then eqoa.imgui.EndTabItem() end;eqoa.imgui.EndTabBar() end;eqoa.imgui.End()")).unwrap();
                drop(context.render_legacy());
            }
        }
        context.frame();
        let script = host
            .compile(&format!(
                "eqoa.imgui.SetNextWindowSize(400,300,eqoa.imgui.Cond.Always);{source}"
            ))
            .unwrap();
        let error = bridge.invoke(|| host.run(&script)).expect_err(source);
        assert!(!error.to_string().is_empty());
        if source.contains("BeginTabItem('item'") {
            assert!(
                error.to_string().contains("unbalanced ImGui scopes"),
                "the tab-item negative control must reach its incorrect EndTabBar: {error}"
            );
        }
        healthy
            .invoke(|| {
                second.execute("eqoa.imgui.Begin('healthy neighbor');eqoa.imgui.Text('survived');eqoa.imgui.End()")
            })
            .unwrap();
        drop(context.render_legacy());
        assert!(bridge.frame.borrow().stack.is_empty());
        assert!(bridge.frame.borrow().context.is_null());
    }
    context.frame();
    bridge
        .invoke(|| host.execute("eqoa.imgui.Begin('parent');eqoa.imgui.BeginChild('child',80,30)"))
        .unwrap();
    assert_eq!(bridge.drain_diagnostics().len(), 1);
    assert!(bridge.frame.borrow().stack.is_empty());
    drop(context.render_legacy());
    // A collapsed child still owns a mandatory EndChild, unlike a closed tree,
    // menu or tab whose false Begin creates no matching End obligation.
    for _ in 0..2 {
        context.frame();
        bridge
            .invoke(|| host.execute("eqoa.imgui.Begin('collapse parent',true);eqoa.imgui.End()"))
            .unwrap();
        drop(context.render_legacy());
    }
    context.frame();
    unsafe {
        sys::igSetNextWindowCollapsed(true, sys::ImGuiCond_Always as i32);
    }
    bridge.invoke(||host.execute("local o,d=eqoa.imgui.Begin('collapse parent',true);assert(o and not d);assert(not eqoa.imgui.BeginChild('hidden child',80,30));eqoa.imgui.EndChild();eqoa.imgui.End()")).unwrap();
    drop(context.render_legacy());
    assert!(
        bridge
            .invoke(|| host.execute("eqoa.imgui.Button('outside native frame')"))
            .is_err()
    );
    assert!(bridge.frame.borrow().context.is_null());
    context.frame();
    let duplicate=bridge.invoke(||host.execute("eqoa.imgui.Begin('duplicate menu',true,eqoa.imgui.WindowFlags.MenuBar);assert(eqoa.imgui.BeginMenuBar());eqoa.imgui.BeginMenuBar()"));
    assert!(
        duplicate
            .unwrap_err()
            .to_string()
            .contains("already active")
    );
    drop(context.render_legacy());
}

#[test]
fn host_bridge_next_real_mouse_and_keyboard_change_widget_returns() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    host.lua
        .globals()
        .set(
            "input_flags",
            sys::ImGuiInputTextFlags_AutoSelectAll | sys::ImGuiInputTextFlags_EnterReturnsTrue,
        )
        .unwrap();
    let script=host.compile(r#"
        eqoa.imgui.Begin('interaction',true,eqoa.imgui.WindowFlags.NoTitleBar)
        bx,by=eqoa.imgui.GetCursorScreenPos();clicked=eqoa.imgui.Button('click',100,24)
        hovered=eqoa.imgui.IsItemHovered();active=eqoa.imgui.IsItemActive()
        rx,ry=eqoa.imgui.GetCursorScreenPos();radio,radio_changed=eqoa.imgui.RadioButton('choice',radio or 0,1)
        if focus then eqoa.imgui.SetKeyboardFocusHere();focus=false end
        value,input_changed=eqoa.imgui.InputInt('value',value or 7,0,0,input_flags)
        eqoa.imgui.End()
    "#).unwrap();
    let run = |context: &mut Context| {
        context.frame();
        unsafe {
            sys::igSetNextWindowPos(
                Vec2(20., 20.).raw(),
                sys::ImGuiCond_Always as i32,
                Vec2(0., 0.).raw(),
            );
            sys::igSetNextWindowSize(Vec2(320., 240.).raw(), sys::ImGuiCond_Always as i32);
        }
        bridge.invoke(|| host.run(&script)).unwrap();
        drop(context.render_legacy());
    };
    run(&mut context);
    run(&mut context);
    let xy = |x: &str, y: &str| {
        [
            host.lua.globals().get::<f32>(x).unwrap() + 5.,
            host.lua.globals().get::<f32>(y).unwrap() + 5.,
        ]
    };
    context.io_mut().add_mouse_pos_event(xy("bx", "by"));
    run(&mut context);
    assert!(host.lua.globals().get::<bool>("hovered").unwrap());
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, true);
    run(&mut context);
    assert!(host.lua.globals().get::<bool>("active").unwrap());
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, false);
    run(&mut context);
    assert!(
        host.lua.globals().get::<bool>("clicked").unwrap(),
        "real release must activate Button"
    );
    run(&mut context);
    assert!(!host.lua.globals().get::<bool>("clicked").unwrap());
    context.io_mut().add_mouse_pos_event(xy("rx", "ry"));
    run(&mut context);
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, true);
    run(&mut context);
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, false);
    run(&mut context);
    assert_eq!(host.lua.globals().get::<i32>("radio").unwrap(), 1);
    assert!(host.lua.globals().get::<bool>("radio_changed").unwrap());
    host.lua.globals().set("focus", true).unwrap();
    run(&mut context);
    run(&mut context);
    context.io_mut().add_input_characters_utf8("42");
    run(&mut context);
    context
        .io_mut()
        .add_key_event(dear_imgui_rs::Key::Enter, true);
    run(&mut context);
    assert_eq!(
        host.lua.globals().get::<i32>("value").unwrap(),
        42,
        "actual text+Enter must update InputInt"
    );
    assert!(host.lua.globals().get::<bool>("input_changed").unwrap());
    context
        .io_mut()
        .add_key_event(dear_imgui_rs::Key::Enter, false);
    run(&mut context);
}

#[test]
fn host_bridge_next_scope_failure_unwinds_before_healthy_neighbor_gpu_readback() {
    use dear_imgui_wgpu::{FramebufferExtent, WgpuInitInfo, WgpuRenderer};
    use render::wgpu;
    let instance = wgpu::Instance::default();
    let adapter = match pollster::block_on(instance.request_adapter(&Default::default())) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("SKIP bridge scope recovery GPU: {e}");
            return;
        }
    };
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let mut context = Context::create();
    context
        .set_ini_filename::<std::path::PathBuf>(None)
        .unwrap();
    let mut renderer = WgpuRenderer::new(
        WgpuInitInfo::new(
            device.clone(),
            queue.clone(),
            wgpu::TextureFormat::Rgba8Unorm,
        ),
        &mut context,
    )
    .unwrap();
    let victim = Host::new().unwrap();
    let victim_bridge = Bridge::install(&victim).unwrap();
    let neighbor = Host::new().unwrap();
    let neighbor_bridge = Bridge::install(&neighbor).unwrap();
    let good=neighbor.compile("eqoa.imgui.GetBackgroundDrawList():AddLine(eqoa.imgui.vec2(0,40),eqoa.imgui.vec2(256,40),eqoa.imgui.GetColorU32(0,1,0,1),6);eqoa.imgui.Begin('neighbor');eqoa.imgui.Text('healthy');eqoa.imgui.End()").unwrap();
    for source in [
        "eqoa.imgui.Begin('victim');eqoa.imgui.BeginChild('child',80,60);eqoa.imgui.PushTextWrapPos();error('controlled child')",
        "eqoa.imgui.Begin('victim');if eqoa.imgui.BeginTabBar('bar') then local o,d=eqoa.imgui.BeginTabItem('item',true);if d then eqoa.imgui.PushStyleColor(eqoa.imgui.Col.Text,1,0,0,1);error('controlled tab') end end",
        "eqoa.imgui.Begin('victim');eqoa.imgui.PushStyleColor(eqoa.imgui.Col.Text,1,0,0,1);eqoa.imgui.BeginChild('child',80,60);eqoa.imgui.PopStyleColor()",
        "eqoa.imgui.Begin('victim');assert(not eqoa.imgui.BeginMenu('disabled',false));eqoa.imgui.EndMenu()",
    ] {
        context.io_mut().set_display_size([256., 192.]);
        context.io_mut().set_delta_time(1. / 60.);
        context.frame();
        let bad = victim.compile(source).unwrap();
        assert!(victim_bridge.invoke(|| victim.run(&bad)).is_err());
        assert!(victim_bridge.frame.borrow().stack.is_empty());
        neighbor_bridge.invoke(|| neighbor.run(&good)).unwrap();
        let target = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("scope recovery"),
            size: wgpu::Extent3d {
                width: 256,
                height: 192,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = target.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let frame = context.render(renderer.renderer_consumer().unwrap());
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            renderer
                .render(frame, &mut pass, FramebufferExtent::new(256, 192))
                .unwrap();
        }
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 256 * 192 * 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(1024),
                    rows_per_image: Some(192),
                },
            },
            target.size(),
        );
        queue.submit([encoder.finish()]);
        let (send, recv) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |r| send.send(r).unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        recv.recv().unwrap().unwrap();
        let pixels = buffer.slice(..).get_mapped_range().unwrap();
        let pixel = &pixels[(40 * 256 + 128) * 4..][..4];
        assert!(
            pixel[0] < 30 && pixel[1] > 220 && pixel[2] < 30,
            "healthy neighbor must render after {source}: {pixel:?}"
        );
    }
}

#[test]
fn host_bridge_chat_widgets_and_stack_unwinding() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();

    // Frame 1: Exercise new widgets inside window
    context.frame();
    let script = host.compile(r#"
        assert(eqoa.imgui.Cond.FirstUseEver == 4, 'eqoa.imgui.Cond.FirstUseEver missing')
        assert(eqoa.imgui.Col.FrameBg ~= nil, 'eqoa.imgui.Col.FrameBg missing')
        assert(eqoa.imgui.Col.FrameBgHovered ~= nil, 'eqoa.imgui.Col.FrameBgHovered missing')
        assert(eqoa.imgui.Col.Tab ~= nil, 'eqoa.imgui.Col.Tab missing')

        eqoa.imgui.SetNextWindowPos(10, 20, eqoa.imgui.Cond.Always)
        eqoa.imgui.SetNextWindowSize(300, 200, eqoa.imgui.Cond.Always)
        local visible = eqoa.imgui.Begin('TestChatWidgets')
        assert(visible, 'window should be visible')

        local wx, wy = eqoa.imgui.GetWindowPos()
        assert(wx >= 0 and wy >= 0, 'GetWindowPos returned invalid')

        local aw, ah = eqoa.imgui.GetContentRegionAvail()
        assert(aw > 0 and ah > 0, 'GetContentRegionAvail positive')

        local fh = eqoa.imgui.GetFrameHeight()
        assert(fh > 0, 'GetFrameHeight positive')

        local lh = eqoa.imgui.GetTextLineHeight()
        assert(lh > 0, 'GetTextLineHeight positive')

        local sy = eqoa.imgui.GetScrollY()
        local max_sy = eqoa.imgui.GetScrollMaxY()
        assert(sy >= 0 and max_sy >= 0, 'Scroll values non-negative')
        eqoa.imgui.SetScrollHereY(1.0)

        eqoa.imgui.SetCursorScreenPos(15, 25)
        eqoa.imgui.SetNextItemWidth(100)

        local btn = eqoa.imgui.InvisibleButton('inv_btn', 50, 20)
        assert(type(btn) == 'boolean')

        local txt, entered = eqoa.imgui.InputTextWithHint('##hint_test', 'type here', 'hello', eqoa.imgui.InputTextFlags.EnterReturnsTrue)
        assert(txt == 'hello', 'InputTextWithHint returns current text')
        assert(type(entered) == 'boolean')

        -- ID stack push/pop string & int
        eqoa.imgui.PushID('string_id')
        eqoa.imgui.PushID(42)
        eqoa.imgui.PopID()
        eqoa.imgui.PopID()

        -- PushStyleColor and multi-pop
        eqoa.imgui.PushStyleColor(eqoa.imgui.Col.Text, 1.0, 0.0, 0.0, 1.0)
        eqoa.imgui.PushStyleColor(eqoa.imgui.Col.WindowBg, 0.0, 1.0, 0.0, 1.0)
        eqoa.imgui.PopStyleColor(2)

        -- Selectable
        local sel = eqoa.imgui.Selectable('Option 1', true)
        assert(type(sel) == 'boolean')

        -- Combo (returns false when closed)
        local combo_open = eqoa.imgui.BeginCombo('test_combo', 'preview')
        assert(type(combo_open) == 'boolean')
        if combo_open then
            eqoa.imgui.Selectable('item', false)
            eqoa.imgui.EndCombo()
        end

        -- Popup
        eqoa.imgui.OpenPopup('test_popup')
        if eqoa.imgui.BeginPopup('test_popup') then
            eqoa.imgui.Text('popup text')
            eqoa.imgui.EndPopup()
        end

        -- Mouse queries
        local dragging = eqoa.imgui.IsMouseDragging(0)
        assert(type(dragging) == 'boolean')
        local hovering = eqoa.imgui.IsMouseHoveringRect(0, 0, 100, 100)
        assert(type(hovering) == 'boolean')
        local focused = eqoa.imgui.IsWindowFocused()
        assert(type(focused) == 'boolean')
        local hovered = eqoa.imgui.IsWindowHovered()
        assert(type(hovered) == 'boolean')

        eqoa.imgui.End()
    "#).unwrap();
    bridge.invoke(|| host.run(&script)).unwrap();
    drop(context.render_legacy());

    // Frame 2: Unbalanced EndCombo when not opened
    context.frame();
    let broken_combo = host
        .compile(
            r#"
        eqoa.imgui.Begin('broken_combo')
        eqoa.imgui.EndCombo()
    "#,
        )
        .unwrap();
    let err = bridge.invoke(|| host.run(&broken_combo)).unwrap_err();
    assert!(err.to_string().contains("unbalanced"));
    drop(context.render_legacy());

    // Frame 3: Unbalanced EndPopup when not opened
    context.frame();
    let broken_popup = host
        .compile(
            r#"
        eqoa.imgui.Begin('broken_popup')
        eqoa.imgui.EndPopup()
    "#,
        )
        .unwrap();
    let err = bridge.invoke(|| host.run(&broken_popup)).unwrap_err();
    assert!(err.to_string().contains("unbalanced"));
    drop(context.render_legacy());

    // Frame 4: Unbalanced PopID when nothing pushed
    context.frame();
    let broken_id = host
        .compile(
            r#"
        eqoa.imgui.Begin('broken_id')
        eqoa.imgui.PopID()
    "#,
        )
        .unwrap();
    let err = bridge.invoke(|| host.run(&broken_id)).unwrap_err();
    assert!(err.to_string().contains("unbalanced"));
    drop(context.render_legacy());

    // Frame 5: Stack unwinding on PushID leak
    context.frame();
    let broken_unwind = host
        .compile(
            r#"
        eqoa.imgui.Begin('broken_unwind')
        eqoa.imgui.PushID('leak')
        error('simulated unwind error')
    "#,
        )
        .unwrap();
    let err = bridge.invoke(|| host.run(&broken_unwind)).unwrap_err();
    assert!(err.to_string().contains("simulated unwind error"));
    drop(context.render_legacy());

    // Frame 6: Ensure healthy next frame after unwinding all errors
    context.frame();
    let clean = host
        .compile(
            r#"
        eqoa.imgui.Begin('clean')
        eqoa.imgui.Text('clean frame after unwinding')
        eqoa.imgui.End()
    "#,
        )
        .unwrap();
    bridge.invoke(|| host.run(&clean)).unwrap();
    drop(context.render_legacy());
}

#[test]
fn host_recovery_warning_history_and_queue_are_bounded() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    for variant in 0..=MAX_RECOVERY_DIAGNOSTICS {
        context.frame();
        let groups = variant % 32;
        let pushes = if variant >= 32 {
            "eqoa.imgui.PushTextWrapPos()"
        } else {
            ""
        };
        let ids = if variant >= 64 {
            "eqoa.imgui.PushID('leak')"
        } else {
            ""
        };
        bridge
            .invoke(|| {
                host.execute(&format!(
                    "eqoa.imgui.Begin('leak')\n{pushes}\n{ids}\nfor i=1,{groups} do eqoa.imgui.BeginGroup() end"
                ))
            })
            .unwrap();
        drop(context.render_legacy());
    }
    let warnings = bridge.drain_diagnostics();
    assert_eq!(warnings.len(), MAX_RECOVERY_DIAGNOSTICS + 1);
    assert!(warnings.last().unwrap().contains("suppressed"));
    assert_eq!(
        bridge.frame.borrow().recovered.len(),
        MAX_RECOVERY_DIAGNOSTICS
    );
    for _ in 0..3 {
        context.frame();
        bridge
            .invoke(|| host.execute("eqoa.imgui.Begin('leak')"))
            .unwrap();
        drop(context.render_legacy());
        assert!(
            bridge.drain_diagnostics().is_empty(),
            "draining must not re-enable a repeated warning"
        );
    }
}

/// Spellbook 2: IsMouseDown, IsMouseReleased and GetMouseDragDelta, read from ImGui's own mouse state
/// the way IsMouseDragging is. Values while up, pressed, dragged, released and after; and the argument checks.
#[test]
fn spellbook2_mouse_button_state_and_drag_delta_follow_the_real_mouse() {
    let mut context = context();
    let host = Host::new().unwrap();
    let bridge = Bridge::install(&host).unwrap();
    let probe = host
        .compile(
            r#"
        eqoa.imgui.Begin('mouse probe', true, eqoa.imgui.WindowFlags.NoTitleBar)
        down, released, right_down = eqoa.imgui.IsMouseDown(0), eqoa.imgui.IsMouseReleased(0), eqoa.imgui.IsMouseDown(1)
        down_default, released_default = eqoa.imgui.IsMouseDown(), eqoa.imgui.IsMouseReleased()
        dx, dy = eqoa.imgui.GetMouseDragDelta(0, 0)
        ddx, ddy = eqoa.imgui.GetMouseDragDelta()
        dragging = eqoa.imgui.IsMouseDragging(0)
        eqoa.imgui.End()
    "#,
        )
        .unwrap();
    let frame = |context: &mut Context| {
        context.frame();
        bridge.invoke(|| host.run(&probe)).unwrap();
        drop(context.render_legacy());
    };
    let get = |name: &str| host.lua.globals().get::<mlua::Value>(name).unwrap();
    let flag = |name: &str| matches!(get(name), mlua::Value::Boolean(true));
    let num = |name: &str| match get(name) {
        mlua::Value::Number(n) => n,
        mlua::Value::Integer(n) => n as f64,
        other => panic!("{name} is {other:?}"),
    };
    // nothing pressed: all quiet, the delta is zero
    context.io_mut().add_mouse_pos_event([100.0, 100.0]);
    frame(&mut context);
    assert!(!flag("down") && !flag("released") && !flag("right_down") && !flag("dragging"));
    assert_eq!((num("dx"), num("dy")), (0.0, 0.0));
    // pressed: down (the left button; the default argument is the left button too), not released, not yet moved
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, true);
    frame(&mut context);
    assert!(flag("down") && flag("down_default") && !flag("released") && !flag("right_down"));
    assert_eq!((num("dx"), num("dy")), (0.0, 0.0));
    // dragged 30 right and 10 up: still down, and the delta from where it was pressed
    context.io_mut().add_mouse_pos_event([130.0, 90.0]);
    frame(&mut context);
    assert!(flag("down") && flag("dragging"));
    assert_eq!((num("dx"), num("dy")), (30.0, -10.0));
    assert_eq!((num("ddx"), num("ddy")), (30.0, -10.0), "the default threshold has been passed");
    // released: not down, released for exactly this frame, the delta still readable on it
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Left, false);
    frame(&mut context);
    assert!(!flag("down") && flag("released") && flag("released_default"));
    assert_eq!((num("dx"), num("dy")), (30.0, -10.0));
    frame(&mut context);
    assert!(!flag("down") && !flag("released"), "released lasts one frame");
    assert_eq!((num("dx"), num("dy")), (0.0, 0.0));
    // the right button is its own button
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Right, true);
    frame(&mut context);
    assert!(flag("right_down") && !flag("down"));
    context
        .io_mut()
        .add_mouse_button_event(dear_imgui_rs::MouseButton::Right, false);
    frame(&mut context);
    // bad arguments are errors (ImGui indexes its button arrays with the number), good ones are not
    context.frame();
    bridge
        .invoke(|| {
            host.execute(
                r#"
        eqoa.imgui.Begin('bad arguments', true, eqoa.imgui.WindowFlags.NoTitleBar)
        for _, name in ipairs({'IsMouseDown', 'IsMouseReleased', 'GetMouseDragDelta'}) do
            for _, bad in ipairs({5, -1, 99, 'left', {}}) do
                local ok, err = pcall(eqoa.imgui[name], bad)
                assert(not ok, name .. '(' .. tostring(bad) .. ') must be an error')
            end
            assert(pcall(eqoa.imgui[name], 4), name .. '(4): the last button is allowed')
        end
        assert(not pcall(eqoa.imgui.GetMouseDragDelta, 0, 1 / 0), 'infinite threshold')
        assert(not pcall(eqoa.imgui.GetMouseDragDelta, 0, 0 / 0), 'NaN threshold')
        assert(not pcall(eqoa.imgui.GetMouseDragDelta, 0, 'x'), 'text threshold')
        local ok, err = pcall(eqoa.imgui.IsMouseDown, 7)
        assert(tostring(err):find('mouse button must be 0 to 4'), tostring(err))
        eqoa.imgui.End()
    "#,
            )
        })
        .unwrap();
    drop(context.render_legacy());
    // outside a frame they refuse like every other ImGui call
    for call in ["eqoa.imgui.IsMouseDown(0)", "eqoa.imgui.IsMouseReleased(0)", "eqoa.imgui.GetMouseDragDelta(0)"] {
        assert!(bridge.invoke(|| host.execute(call)).is_err(), "{call} outside a frame");
        assert!(bridge.frame.borrow().context.is_null());
    }
}
