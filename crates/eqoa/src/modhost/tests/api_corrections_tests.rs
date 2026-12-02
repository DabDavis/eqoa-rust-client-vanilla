//! The last corrections before the `eqoa/1` freeze (the D2 spec pass's list), the parts that need
//! no `Play`: descriptors that were missing, a record without its fields, the names a failure reports, the
//! sequence numbers of a core-side loss, and the low items. The `Play`-driven items are in
//! `modhost/play/api_corrections_play_tests.rs`.
use crate::modhost::vm::host::Host;
use crate::modhost::api::core::{CORE, Core};
use crate::modhost::api::events as native_events;

fn status(host: &Host, path: &str) -> String {
    host.lua
        .load(format!("return eqoa.capabilities.get('{path}').status"))
        .eval()
        .unwrap()
}


/// Item 8: the two constant tables are described like `eqoa.items.slots`, not only their keys.
#[test]
fn case_8_constant_tables_have_their_own_descriptor() {
    let host = Host::new().unwrap();
    for (table, key) in [("eqoa.entities.status", "poisoned"), ("eqoa.abilities.scope", "target")] {
        assert_eq!(status(&host, table), "supported", "{table}");
        assert_eq!(status(&host, &format!("{table}.{key}")), "supported", "{table}.{key}");
    }
    // the control the descriptor is held to: the table the mod reads is there
    host.execute("assert(eqoa.entities.status.poisoned == 4 and eqoa.abilities.scope.target == 1)").unwrap();
}

/// Item 9: each draw-list method is in the registry as `eqoa.imgui.DrawList.<Name>`, read from the methods the draw
/// list really has: every described name is callable on a live draw list, and nothing else is described.
#[test]
fn case_9_draw_list_methods_are_described_from_their_registration() {
    let mut context = dear_imgui_rs::Context::create();
    context.set_ini_filename::<std::path::PathBuf>(None).unwrap();
    context.io_mut().set_display_size([256., 192.]);
    context.io_mut().set_delta_time(1. / 60.);
    context.font_atlas().try_claim_legacy_renderer().unwrap().build();
    let host = Host::new().unwrap();
    let bridge = crate::modhost::ui::imgui::Bridge::install(&host).unwrap();
    host.execute(
        r#"
        described = {}
        for _, c in ipairs(eqoa.capabilities.list('eqoa.imgui.DrawList')) do
            if c.path ~= 'eqoa.imgui.DrawList' then described[#described + 1] = c.path:sub(#'eqoa.imgui.DrawList.' + 1) end
            assert(c.status == 'supported' or c.path == 'eqoa.imgui.DrawList', c.path .. ' is ' .. c.status)
        end
        table.sort(described)
        local want = {'AddCircle', 'AddCircleFilled', 'AddImage', 'AddImageRounded', 'AddLine', 'AddNgon',
            'AddNgonFilled', 'AddRect', 'AddRectFilled', 'AddText', 'AddTriangle', 'AddTriangleFilled',
            'PopClipRect', 'PushClipRect'}
        assert(#described == #want, 'described: ' .. table.concat(described, ' '))
        for i, name in ipairs(want) do assert(described[i] == name, 'described: ' .. table.concat(described, ' ')) end
        assert(eqoa.capabilities.get('eqoa.imgui.DrawList.AddQuad').status == 'unknown')
    "#,
    )
    .unwrap();
    context.frame();
    bridge
        .invoke(|| {
            host.execute(
                r#"
                local dl = eqoa.imgui.GetBackgroundDrawList()
                for _, name in ipairs(described) do
                    assert(type(dl[name]) == 'function', name .. ' is described but not a method')
                end
            "#,
            )
        })
        .unwrap();
    drop(context.render_legacy());
}

/// The ImGui bridge has one name: the old globals (`ImGui`, `ImGuiWindowFlags`, `ImGuiCond`, `ImGuiCol`, `ImVec2`, ...) do not exist, and the
/// enum tables and the draw-list names are under `eqoa.imgui`.
const ONE_IMGUI_NAME: &str = r#"
    assert(ImGui == nil, 'global ImGui')
    assert(ImGuiWindowFlags == nil, 'global ImGuiWindowFlags')
    assert(ImGuiCond == nil, 'global ImGuiCond')
    for _, g in ipairs({'ImGuiCol', 'ImGuiInputTextFlags', 'ImGuiChildFlags', 'ImGuiTreeNodeFlags', 'ImGuiTabBarFlags',
        'ImGuiTabItemFlags', 'ImGuiHoveredFlags', 'ImVec2', 'ImVec4', 'ImDrawList'}) do
        assert(_G[g] == nil, 'global ' .. g)
    end
    for _, n in ipairs({'Col', 'InputTextFlags', 'ChildFlags', 'TreeNodeFlags', 'TabBarFlags', 'TabItemFlags', 'HoveredFlags'}) do
        assert(type(eqoa.imgui[n]) == 'table', n)
    end
    assert(eqoa.imgui.Col.Text ~= nil and eqoa.imgui.Col.PlotHistogram ~= nil)
    assert(getmetatable(eqoa.imgui.vec2(1, 2)) ~= nil or type(eqoa.imgui.vec2(1, 2)) == 'userdata')
    assert(type(eqoa.imgui.Begin) == 'function')
    assert(type(eqoa.imgui.WindowFlags) == 'table' and eqoa.imgui.WindowFlags.NoTitleBar ~= nil)
    assert(type(eqoa.imgui.Cond) == 'table' and eqoa.imgui.Cond.Always ~= nil)
    assert(eqoa.capabilities.get('eqoa.imgui.WindowFlags.NoTitleBar').status == 'supported')
    assert(eqoa.capabilities.get('eqoa.imgui.Cond.Always').status == 'supported')
    -- every table of ImGui's numbers a mod reads is a name of the API
    for _, path in ipairs({'eqoa.imgui.Col.Text', 'eqoa.imgui.InputTextFlags.EnterReturnsTrue', 'eqoa.imgui.ChildFlags.Border',
        'eqoa.imgui.TreeNodeFlags.DefaultOpen', 'eqoa.imgui.TabBarFlags.None', 'eqoa.imgui.TabItemFlags.None', 'eqoa.imgui.HoveredFlags.None'}) do
        assert(eqoa.capabilities.get(path).status == 'supported', path)
    end
    assert(eqoa.capabilities.get('eqoa.imgui.DrawList.AddLine').status == 'supported')
    assert(eqoa.capabilities.get('ImGui.Begin').status == 'unknown')
    assert(eqoa.capabilities.get('ImGuiWindowFlags.NoTitleBar').status == 'unknown')
    assert(eqoa.capabilities.get('ImDrawList.AddLine').status == 'unknown')
"#;

#[test]
fn imgui_is_reached_only_through_eqoa_imgui() {
    let host = Host::new().unwrap();
    let _bridge = crate::modhost::ui::imgui::Bridge::install(&host).unwrap();
    host.execute(ONE_IMGUI_NAME).unwrap();
    // the control: the old shape (the globals installed beside `eqoa.imgui`) fails the same check
    host.execute("ImVec2 = {}; ImGuiCol = eqoa.imgui.Col; ImGui = eqoa.imgui; ImGuiWindowFlags = eqoa.imgui.WindowFlags; ImGuiCond = eqoa.imgui.Cond").unwrap();
    assert!(host.execute(ONE_IMGUI_NAME).is_err(), "the check must fail when the old globals exist");
}


/// Item 12: a load that fails reports, in `error.capability`, a name the registry has.
#[test]
fn case_12_a_failed_load_names_a_capability_that_exists() {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    let host = Host::new().unwrap();
    host.execute(
        "named = {}; eqoa.events.on('resource.failed', function(e) named[#named + 1] = e.data.kind .. '=' .. e.data.error.capability end)",
    )
    .unwrap();
    for kind in ["texture", "font", "sound"] {
        native_events::resource(&host.lua, kind, mlua::Value::Nil, Some("could not be loaded")).unwrap();
    }
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        assert(#named == 3, 'failures delivered: ' .. #named)
        for _, entry in ipairs(named) do
            local cap = entry:match('=(.*)$')
            -- the name is a function of the API (a registered capability, or a member that answers with its refusal here)
            local v = eqoa
            for part in cap:sub(#'eqoa.' + 1):gmatch('[^.]+') do v = v[part] end
            assert(eqoa.capabilities.get(cap).status ~= 'unknown' or type(v) == 'function', entry .. ' names a capability that does not exist')
        end
    "#,
    )
    .unwrap();
}

/// Item 13: a loss inside the core (pending deltas discarded before they became events) has no event
/// numbers: `events.dropped` gives the count and the stream, and no made-up `first_seq`/`last_seq`.
#[test]
fn case_13_core_side_loss_reports_no_made_up_sequence_numbers() {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::api::core::discard_deferred();
    let host = Host::new().unwrap();
    host.execute("drops = {}; eqoa.events.on('events.dropped', function(e) drops[#drops + 1] = e.data end)").unwrap();
    crate::modhost::api::core::observe_text("old-world line", [1.; 4]);
    CORE.with(|c| c.borrow_mut().reset("zone"));
    crate::modhost::api::core::flush_deferred();
    native_events::dispatch(&host).unwrap();
    host.execute(
        r#"
        local d
        for _, x in ipairs(drops) do if x.streams[1] == 'source.generation' then d = x end end
        assert(d ~= nil, 'the core-side loss was not reported')
        assert(d.count == 1, 'count ' .. tostring(d.count))
        assert(d.first_seq == nil and d.last_seq == nil,
            'made-up sequence numbers: ' .. tostring(d.first_seq) .. '..' .. tostring(d.last_seq))
    "#,
    )
    .unwrap();
}

/// Low item: `eqoa.input.bind` called again for the same id replaces the callback: one press, one call.
#[test]
fn low_input_bind_twice_runs_one_callback_per_press() {
    CORE.with(|c| *c.borrow_mut() = Core::default());
    crate::modhost::controls::reset_in_memory();
    let host = Host::with_test_capabilities(&[]).unwrap();
    host.execute(
        r#"
        first, second = 0, 0
        assert(eqoa.input.bind({id = 'go', label = 'Go', default_key = '9'}, function() first = first + 1 end))
        assert(eqoa.input.bind({id = 'go', label = 'Go', default_key = '9'}, function() second = second + 1 end))
    "#,
    )
    .unwrap();
    CORE.with(|c| {
        c.borrow_mut().emit(
            "input.key",
            serde_json::json!({"key":"9","down":true,"repeat":false,"synthetic":false,"text":""}),
        )
    });
    native_events::dispatch(&host).unwrap();
    host.execute("assert(first == 0 and second == 1, 'first ' .. first .. ', second ' .. second)").unwrap();
    crate::modhost::controls::reset_in_memory();
}

/// Low item: the functions that take no arguments include `chat.channel` and `combat.counters` (the
/// list named `chat.channel` and `combat.counters`, which do not exist, so those two ignored arguments).
#[test]
fn low_no_argument_functions_refuse_an_argument() {
    let host = Host::new().unwrap();
    host.execute(
        r#"
        for _, name in ipairs({'chat.channel', 'combat.counters', 'group.get'}) do
            local m, f = name:match('^(.-)%.(.*)$')
            local v, err = eqoa[m][f](1)
            assert(v == nil and err and err.code == 'invalid_argument', name .. ' took an argument: ' .. tostring(err and err.code))
        end
    "#,
    )
    .unwrap();
}

/// The hidden session's idle timeout the spec quotes, 15 seconds (scope `own`), pinned
/// through a clock seam: still open after 14.9 s without use, ended at 15 s.
#[test]
fn fix5_hidden_session_idle_timeout_is_15_seconds() {
    use crate::modhost::api::window_takeover::{self as wt, TakeoverKind, TakeoverScope};
    use std::time::Duration;
    wt::reset_all_for_test();
    wt::takeover(1, "idle_pin", TakeoverKind::Loot, TakeoverScope::Own).unwrap();
    assert!(wt::activate_hidden_for_test(1, TakeoverKind::Loot, 9001));
    assert!(wt::is_hidden_active(TakeoverKind::Loot));
    wt::age_hidden_session_for_test(TakeoverKind::Loot, Duration::from_millis(14_900));
    wt::sync_sessions_with(|_, _, _| Ok(()), |_, _| true);
    assert!(wt::is_hidden_active(TakeoverKind::Loot), "ended before 15 s without use");
    wt::age_hidden_session_for_test(TakeoverKind::Loot, Duration::from_secs(15));
    wt::sync_sessions_with(|_, _, _| Ok(()), |_, _| true);
    assert!(!wt::is_hidden_active(TakeoverKind::Loot), "still open after 15 s without use");
    wt::reset_all_for_test();
}
