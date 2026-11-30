// Included in manager::tests: the manager's own hand-off of a mod's settings to the background writer (needs a GPU,
// like the other manager tests: without one these return early, as `host_manager_*` do).

// The mod saves on its second frame (its first frame ends with the manager's load of the saved settings).
const SAVES_THEN_HOOKS: &str = r#"
    frames = (frames or 0) + 1
    if not hooked then hooked = true; eqoa.settings.on_save(function() return {v=2} end) end
    if frames == 2 then assert(eqoa.settings.save({v=1})) end
"#;
const SAVES_V5: &str = "frames = (frames or 0) + 1; if frames == 2 then assert(eqoa.settings.save({v=5})) end";



















const SIZED: &str = r#"
    local state = { w = 100 }
    eqoa.settings.on_save(function() return { w = state.w } end)
    eqoa.settings.on_load(function(s) if type(s) == "table" and type(s.w) == "number" then state.w = s.w end end)
    eqoa.events.on("render", function()
        if want_w then
            state.w = want_w
            want_w = nil
            assert(eqoa.settings.save({ w = state.w }))
        end
        seen_w = state.w
    end)
"#;


