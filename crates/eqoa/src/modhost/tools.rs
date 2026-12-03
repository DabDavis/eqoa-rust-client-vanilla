//! Headless author tools, compiled as a child of addons to use its production installers.

use mlua::Table;
use serde_json::{Value as Json, json};
use std::{
    cell::RefCell, collections::BTreeMap, fmt::Write as _, io::Write as _, path::PathBuf, rc::Rc,
};

const USAGE: &str = "usage: eqoa mod-api [--format md|json] [--out <file>] [--build-names]";

#[derive(Debug)]
struct GraphicsUnavailable(String);

impl std::fmt::Display for GraphicsUnavailable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "mod-api graphics unavailable: {}", self.0)
    }
}

impl std::error::Error for GraphicsUnavailable {}

pub fn run(args: &[String]) -> Option<crate::Result<()>> {
    (args.first().map(String::as_str) == Some("mod-api")).then(|| command(&args[1..]))
}

fn command(args: &[String]) -> crate::Result<()> {
    let mut format = None;
    let mut out = None;
    let mut build_names = false;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--build-names" if !build_names => build_names = true,
            "--format" if format.is_none() => {
                format = Some(args.next().ok_or(USAGE)?.as_str());
                if !matches!(format, Some("md" | "json")) {
                    return Err(USAGE.into());
                }
            }
            "--out" if out.is_none() => {
                out = Some(args.next().filter(|s| !s.is_empty()).ok_or(USAGE)?)
            }
            _ => return Err(USAGE.into()),
        }
    }
    let names = if build_names { Names::Build } else { Names::Shared };
    let mut reference = reference_of(names)?;
    if out.is_none() {
        // Only a terminal is told which client this is: a file the print writes carries no build, so the same bytes
        // come out of every build (the committed reference).
        reference["metadata"] = metadata(reference["metadata"]["generated_utc"].as_str().unwrap_or(""), true);
    }
    let text = match format.unwrap_or("md") {
        "json" => format!("{}\n", serde_json::to_string_pretty(&reference)?),
        _ => markdown(&reference),
    };
    if let Some(path) = out {
        std::fs::write(path, text)?;
    } else {
        std::io::stdout().lock().write_all(text.as_bytes())?;
    }
    Ok(())
}

/// Only a scratch package is mounted. No player config, disc or real addon is read.
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> crate::Result<Self> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        for _ in 0..100 {
            let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("eqoa-mod-api-{}-{n}", std::process::id()));
            match std::fs::create_dir(&dir) {
                Ok(()) => return Ok(Self(dir)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.into()),
            }
        }
        Err("cannot create mod-api scratch package".into())
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Which names a print lists: the host's own (what every build of the client has) or the names the running build
/// adds to them (`build_slots::extra_api`; none for a build that sets none).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Names {
    Shared,
    Build,
}

fn reference() -> crate::Result<Json> {
    reference_of(Names::Shared)
}

fn reference_of(names: Names) -> crate::Result<Json> {
    reference_with_instance(render::wgpu::Instance::default(), names)
}

fn reference_with_instance(instance: render::wgpu::Instance, names: Names) -> crate::Result<Json> {
    with_reference_host(instance, |host| collect_reference(host, names))
}

fn with_reference_host<T>(
    instance: render::wgpu::Instance,
    inspect: impl FnOnce(&crate::modhost::vm::host::Host) -> crate::Result<T>,
) -> crate::Result<T> {
    use dear_imgui_rs::Context;
    use dear_imgui_wgpu::{WgpuInitInfo, WgpuRenderer};
    use render::wgpu;

    let scratch = Scratch::new()?;
    let package = scratch.0.join("mod_api_reference");
    std::fs::create_dir(&package)?;
    std::fs::write(
        package.join("mod.json"),
        r#"{
        "schema_version":1,"api":"eqoa/1",
        "id":"mod_api_reference","name":"Mod API reference",
        "entry":"main.lua","capabilities":[]
    }"#,
    )?;
    std::fs::write(package.join("main.lua"), "return require('eqoa')")?;
    let discovered = crate::modhost::vm::discovery::discover(&scratch.0);
    if !discovered.diagnostics.is_empty() || discovered.addons.len() != 1 {
        return Err(format!(
            "mod-api package discovery failed: {:?}",
            discovered.diagnostics
        )
        .into());
    }
    let addon = &discovered.addons[0];

    let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
        .map_err(|e| GraphicsUnavailable(format!("adapter request failed: {e}")))?;
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default()))
        .map_err(|e| GraphicsUnavailable(format!("device request failed: {e}")))?;
    let mut context = Context::create();
    context.set_ini_filename::<PathBuf>(None)?;
    let renderer = Rc::new(RefCell::new(WgpuRenderer::new(
        WgpuInitInfo::new(
            device.clone(),
            queue.clone(),
            wgpu::TextureFormat::Rgba8Unorm,
        ),
        &mut context,
    )?));
    // Matches Manager::prepare's service install order, including managed visibility.
    // Nothing executes the entry chunk, a frame, a game action, or a media load.
    let host = crate::modhost::vm::host::Host::for_addon(addon)?;
    crate::modhost::vm::file_io::install(&host, addon, Some(scratch.0.join("data")))?;
    let visibility = crate::modhost::ui::hud_claims::VisibilityLease::new(Rc::new(RefCell::new(
        crate::modhost::ui::claims::HealthBarClaimsRegistry::new(),
    )))?;
    visibility.update(host.snapshot.get().health, false);
    crate::modhost::ui::hud_parts::install_hud_api(&host, &visibility)?;
    let _entry = host.compile_addon_entry(addon)?;
    let _bridge = crate::modhost::ui::imgui::Bridge::install(&host)?;

    let textures = crate::modhost::ui::textures::Textures::new(&device, &queue, renderer);
    crate::modhost::ui::textures::Textures::install_for_addon(&textures, &host.lua, addon)?;
    let sounds = Rc::new(RefCell::new(
        crate::modhost::ui::sound::SoundBank::new().map_err(|e| e.to_string())?,
    ));
    crate::modhost::ui::sound::SoundBank::install_for_addon(&sounds, &host.lua, addon)?;
    let fonts = Rc::new(RefCell::new(crate::modhost::ui::fonts::FontBank::new(
        0,
        crate::modhost::ui::fonts::current_context_epoch(),
    )));
    crate::modhost::ui::fonts::FontBank::install_for_addon(&fonts, &host.lua, addon)?;

    inspect(&host)
}

#[cfg(test)]
pub(crate) fn metadata_for_test(date: &str, terminal: bool) -> Json {
    metadata(date, terminal)
}

/// Who generated the table: the platform and the day, and for a terminal also the build's version and commit. A file
/// names no build, so the committed table is the same bytes whichever build wrote it.
fn metadata(date: &str, terminal: bool) -> Json {
    let mut out = json!({
        "platform":format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        "generated_utc":date,
    });
    if terminal {
        out["client_version"] = crate::modhost::build_slots::client_version().into();
        out["commit"] = crate::update::COMMIT.unwrap_or("unstamped local build").into();
    }
    out
}

#[cfg(test)]
pub(crate) const FROZEN_POLICY: &str = "Policy (docs/modding/VERSIONING.md, the versioning policy): eqoa/1 is additive only. A downgrade or removal of a supported name needs the owner's approval and a player note; a breaking change is eqoa/2. To record an approved addition run: python tools/eqoa1_freeze.py update; an approved removal: python tools/eqoa1_freeze.py update --allow-downgrade --reason \"why\"";

/// One line per frozen path that is gone from `current` or no longer `supported`.
///
/// Covers NAMES and their `supported` status only. Not covered here: a supported function whose body
/// starts refusing while its registration stays; a record field no longer projected; an event no longer
/// emitted; a changed argument or return shape; names whose status comes from presence rather than a
/// registration (legacy and legacy UI layers, `ImGui.*`/`eqoa.imgui.*`, `bit.*`). Fields and events are covered by `play_records_match_declared_fields`,
/// `supported_event_inventory_has_fixture_coverage`,
/// `host_service_events_reach_lua_from_their_producers`, `world_events_come_from_play_changes`
/// and `item_records_and_window_events_use_projected_native_state`; shapes and meanings rest on
/// the spec and reviews.
#[cfg(test)]
pub(crate) fn frozen_violations(frozen: &Json, current: &Json) -> Vec<String> {
    let rows: std::collections::HashMap<&str, &Json> = current["capabilities"]
        .as_array()
        .expect("capabilities")
        .iter()
        .map(|row| (row["path"].as_str().expect("path"), row))
        .collect();
    let mut out = Vec::new();
    for path in frozen["supported"].as_array().expect("supported") {
        let path = path.as_str().expect("path");
        match rows.get(path) {
            None => out.push(format!("{path}: supported -> removed")),
            Some(row) if row["status"] != "supported" => out.push(format!(
                "{path}: supported -> {}",
                row["status"].as_str().unwrap_or("?")
            )),
            _ => {}
        }
    }
    out
}


/// The print of the names the running build adds (`--build-names`) for the build's own tests; `None` without a graphics
/// adapter (the SKIP line the gate counts).
#[cfg(test)]
pub(crate) fn build_names_print_for_test() -> Option<Json> {
    tests::with_graphics(reference_of(Names::Build))
}

fn collect_reference(host: &crate::modhost::vm::host::Host, names: Names) -> crate::Result<Json> {
    let build = crate::modhost::api::build_names(&host.lua);
    let wanted = |path: &str| build.contains(path) == (names == Names::Build);
    // Read the public Lua API, rather than the private seed/descriptor storage.
    let list: Table = host
        .lua
        .load("return require('eqoa').capabilities.list('')")
        .eval()?;
    let mut rows = Vec::new();
    for row in list.sequence_values::<Table>() {
        let row = row?;
        let path = row.get::<String>("path")?;
        if !wanted(&path) {
            continue;
        }
        let children: Table = row.get("children")?;
        let children = children.sequence_values::<String>().collect::<mlua::Result<Vec<_>>>()?;
        rows.push(json!({
            "path":path,
            "status":row.get::<String>("status")?,
            "children":children.into_iter().filter(|c| wanted(c)).collect::<Vec<_>>(),
        }));
    }
    rows.sort_by(|a, b| a["path"].as_str().cmp(&b["path"].as_str()));
    let manifest: Vec<String> = crate::modhost::api::manifest_names(&host.lua).into_iter().filter(|p| wanted(p)).collect();
    let date: String = host.lua.load("return os.date('!%Y-%m-%d')").eval()?;
    Ok(json!({
        "schema_version":1,"api":"eqoa/1",
        "metadata":metadata(&date, false),
        "capabilities":rows,
        "manifest_capabilities":manifest,
    }))
}

fn string<'a>(row: &'a Json, key: &str) -> &'a str {
    row[key].as_str().unwrap_or("")
}

fn cell(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('|', "\\|")
        .replace(['\r', '\n'], " ")
}

fn table(out: &mut String, rows: &[&Json]) {
    out.push_str("| Path |\n|---|\n");
    for row in rows {
        writeln!(out, "| `{}` |", cell(string(row, "path"))).unwrap();
    }
    out.push('\n');
}

fn markdown(doc: &Json) -> String {
    let metadata = &doc["metadata"];
    let mut out = String::from("# Mod API support table\n\nGenerated, do not edit.\n\n");
    out.push_str("- API: eqoa/1 (revision 1)
");
    for (label, key) in [
        ("Client", "client_version"),
        ("Commit", "commit"),
        ("Platform", "platform"),
        ("Date (UTC)", "generated_utc"),
    ] {
        // a file names no build (see `metadata`); a terminal's print does
        if !metadata[key].is_null() {
            writeln!(out, "- {label}: {}", cell(string(metadata, key))).unwrap();
        }
    }
    out.push_str("\nGenerated by `eqoa mod-api`. The names are the same on every platform except sound, which a platform without a sound backend refuses.\n\nEvery name listed here is supported; a name that is not listed is unknown (`eqoa.capabilities.get(path).status` is `unknown`). JSON includes every path and its children. Regenerate it with `eqoa mod-api --out <file>`.\n\n");
    let mut modules: BTreeMap<String, Vec<&Json>> = BTreeMap::new();
    let (mut events, mut fields, mut imgui, mut aliases) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let manifest_names: Vec<&str> = doc["manifest_capabilities"].as_array().map(|a| a.iter().filter_map(|p| p.as_str()).collect()).unwrap_or_default();
    let mut manifest = Vec::new();
    for row in doc["capabilities"].as_array().unwrap() {
        let path = string(row, "path");
        let parts: Vec<_> = path.split('.').collect();
        if manifest_names.contains(&path) {
            manifest.push(row);
        } else if path.starts_with("eqoa.imgui")
            || path.contains("DrawList.")
        {
            imgui.push(row);
        } else if !path.starts_with("eqoa.") {
            aliases.push(row);
        } else if path.contains(".data.")
            || parts
                .iter()
                .skip(1)
                .any(|s| s.starts_with(char::is_uppercase))
        {
            fields.push(row);
        } else if path.starts_with("eqoa.events.")
            && !matches!(parts[2], "on" | "off" | "once" | "after")
        {
            events.push(row);
        } else {
            modules.entry(parts[..2].join(".")).or_default().push(row);
        }
    }
    for (name, rows) in modules {
        writeln!(out, "## {name}\n").unwrap();
        table(&mut out, &rows);
    }
    for (name, rows) in [
        ("Manifest capabilities (listed in mod.json, nothing to call)", manifest),
        ("Events", events),
        ("Record fields", fields),
        ("ImGui / DrawList", imgui),
        ("Globals", aliases),
    ] {
        writeln!(out, "## {name}\n").unwrap();
        table(&mut out, &rows);
    }
    format!("{}\n", out.trim_end())
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| s.to_string()).collect()
    }

    pub(crate) fn with_graphics<T>(result: crate::Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(error) if error.is::<GraphicsUnavailable>() => {
                eprintln!("SKIP mod-api reference: {error}");
                None
            }
            Err(error) => panic!("mod-api install failed: {error}"),
        }
    }

    /// The media records that need an ImGui context but no GPU: checked on every machine, CI included.
    #[test]
    fn media_records_without_a_gpu_match_their_fields() {
        crate::modhost::big_stack(|| {
            let scratch = Scratch::new().unwrap();
            let package = scratch.0.join("media_fields");
            std::fs::create_dir(&package).unwrap();
            std::fs::write(
                package.join("mod.json"),
                r#"{"schema_version":1,"api":"eqoa/1","id":"media_fields","entry":"main.lua","capabilities":[]}"#,
            )
            .unwrap();
            std::fs::write(package.join("main.lua"), "-- fixture").unwrap();
            let addon = crate::modhost::vm::discovery::discover(&scratch.0).addons.remove(0);
            let mut context = dear_imgui_rs::Context::create();
            context.set_ini_filename::<PathBuf>(None).unwrap();
            let host = crate::modhost::vm::host::Host::for_addon(&addon).unwrap();
            let _bridge = crate::modhost::ui::imgui::Bridge::install(&host).unwrap();
            let fonts = Rc::new(RefCell::new(crate::modhost::ui::fonts::FontBank::new(
                0,
                crate::modhost::ui::fonts::current_context_epoch(),
            )));
            crate::modhost::ui::fonts::FontBank::install_for_addon(&fonts, &host.lua, &addon).unwrap();
            crate::modhost::native_tests::install_field_check(&host).unwrap();
            host.execute(
                r#"
                fields('client.DisplayMetrics', eqoa.client.display())
                -- reason: only a font that fell back to the default
                fields('fonts.FontInfo', eqoa.fonts.default(), 'reason')
            "#,
            )
            .unwrap();
        });
    }

    /// The media record that needs a GPU texture. Without a GPU adapter it prints a SKIP the gate counts.
    #[test]
    fn texture_record_matches_its_fields() {
        crate::modhost::big_stack(|| {
            match with_reference_host(render::wgpu::Instance::default(), |host| {
                crate::modhost::native_tests::install_field_check(host)?;
                host.execute(
                    "fields('textures.TextureInfo', eqoa.textures.rgba(string.char(255, 0, 0, 255), 1, 1))",
                )?;
                Ok(())
            }) {
                Ok(()) => {}
                Err(error) if error.is::<GraphicsUnavailable>() => {
                    eprintln!("SKIP texture_record_matches_its_fields: {error}");
                }
                Err(error) => panic!("{error}"),
            }
        });
    }

    /// `eqoa.textures.formats.*` are not names of the API (PNG and RGBA are what `load` and `rgba` take): the registry
    /// answers `unknown` for each, and for the formats this client does not decode.
    #[test]
    fn texture_formats_are_not_capability_names() {
        crate::modhost::big_stack(|| {
            match with_reference_host(render::wgpu::Instance::default(), |host| {
                host.execute(
                    r#"
                    for _, f in ipairs({'png', 'rgba', 'jpeg'}) do
                        local c = eqoa.capabilities.get('eqoa.textures.formats.' .. f)
                        assert(c.status == 'unknown' and not eqoa.capabilities.has(c.path), f)
                    end
                    assert(eqoa.capabilities.get('eqoa.textures.formats').status == 'unknown', 'no formats table is described')
                    assert(eqoa.capabilities.get('eqoa.textures.load').status == 'supported')
                "#,
                )?;
                Ok(())
            }) {
                Ok(()) => {}
                Err(error) if error.is::<GraphicsUnavailable>() => {
                    eprintln!("SKIP texture_formats_are_not_capability_names: {error}");
                }
                Err(error) => panic!("{error}"),
            }
        });
    }

    #[test]
    fn without_adapter_is_an_explicit_skip() {
        let mut descriptor =
            render::wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        descriptor.backends = render::wgpu::Backends::empty();
        let instance = render::wgpu::Instance::new(descriptor);
        assert!(with_graphics(reference_with_instance(instance, Names::Shared)).is_none());
    }

    #[test]
    fn scratch_cleans_during_unwind() {
        let scratch = Scratch::new().unwrap();
        let path = scratch.0.clone();
        let caught = std::panic::catch_unwind(move || {
            std::fs::write(scratch.0.join("partial-output"), "partial").unwrap();
            panic!("exercise scratch cleanup on a failed assertion");
        });
        assert!(caught.is_err());
        let survived = path.exists();
        if survived {
            std::fs::remove_dir_all(&path).unwrap();
        }
        assert!(!survived, "scratch directory survived unwinding");
    }

    #[test]
    fn command_dispatch_and_output() {
        assert!(run(&args(&[])).is_none());
        assert!(run(&args(&["boot"])).is_none());
        let dir = Scratch::new().unwrap();
        let out = dir.0.join("surface.json");
        let Some(()) = with_graphics(crate::run(&args(&[
            "mod-api",
            "--format",
            "json",
            "--out",
            out.to_str().unwrap(),
        ]))) else {
            return;
        };
        let json: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&out).unwrap()).unwrap();
        assert!(
            json["capabilities"]
                .as_array()
                .unwrap()
                .iter()
                .any(|row| row["path"] == "eqoa.player.get")
        );
        let md = dir.0.join("surface.md");
        let Some(()) =
            with_graphics(run(&args(&["mod-api", "--out", md.to_str().unwrap()])).unwrap())
        else {
            return;
        };
        let text = std::fs::read_to_string(md).unwrap();
        for section in [
            "Generated, do not edit",
            "## eqoa.player",
            "## Events",
            "## Record fields",
            "## ImGui / DrawList",
            "## Globals",
        ] {
            assert!(text.contains(section), "missing {section}");
        }
        let fields = text.split("## Record fields\n\n").nth(1).unwrap();
        assert!(
            fields.contains("`eqoa.Color.a`"),
            "root record fields must be in the record section"
        );
    }

    /// A host whose slots register one name of their own, from a scratch package (no GPU).
    fn print_of_a_host_with_a_build_name(
        names: Names,
        in_slot: bool,
    ) -> Json {
        fn fixture(host: &crate::modhost::vm::host::Host) -> mlua::Result<()> {
            crate::modhost::api::describe(&host.lua, "eqoa.player.fixture_name");
            Ok(())
        }
        std::thread::Builder::new().stack_size(16 << 20).spawn(move || {
            let scratch = Scratch::new().unwrap();
            let package = scratch.0.join("fixture_names");
            std::fs::create_dir(&package).unwrap();
            std::fs::write(
                package.join("mod.json"),
                r#"{"schema_version":1,"api":"eqoa/1","id":"fixture_names","entry":"main.lua","capabilities":[]}"#,
            )
            .unwrap();
            std::fs::write(package.join("main.lua"), "-- fixture").unwrap();
            let addon = crate::modhost::vm::discovery::discover(&scratch.0).addons.remove(0);
            let slots = if in_slot {
                crate::modhost::build_slots::Slots { extra_api: fixture, ..crate::modhost::build_slots::NEUTRAL }
            } else {
                crate::modhost::build_slots::NEUTRAL
            };
            let _scoped = crate::modhost::build_slots::Scoped::new(slots);
            let host = crate::modhost::vm::host::Host::for_addon(&addon).unwrap();
            if !in_slot {
                // the same name, registered by hand after the host is installed: nothing marks it as the build's
                fixture(&host).unwrap();
            }
            collect_reference(&host, names).unwrap()
        }).unwrap().join().unwrap()
    }

    fn paths(print: &Json) -> BTreeSet<String> {
        print["capabilities"].as_array().unwrap().iter().map(|r| r["path"].as_str().unwrap().to_string()).collect()
    }

    fn lists_as_child(print: &Json, name: &str) -> bool {
        print["capabilities"].as_array().unwrap().iter().any(|r| r["children"].as_array().unwrap().iter().any(|c| c == name))
    }

    /// A name a build registers through its `extra_api` slot is the build's: the default print (the host's table, the same
    /// for every build) leaves it out, with its place in the parent's children, and `--build-names` prints it alone. The
    /// control: the same name registered outside the slot is the host's, and the default print has it.
    #[test]
    fn a_name_from_the_build_slot_is_left_out_of_the_default_print() {
        let shared = print_of_a_host_with_a_build_name(Names::Shared, true);
        assert!(!paths(&shared).contains("eqoa.player.fixture_name"), "the build's name is not in the default print");
        assert!(!lists_as_child(&shared, "eqoa.player.fixture_name"), "nor in a parent's children");
        assert!(paths(&shared).contains("eqoa.player.get"), "the host's own names are");
        let build = print_of_a_host_with_a_build_name(Names::Build, true);
        assert_eq!(paths(&build), BTreeSet::from(["eqoa.player.fixture_name".to_string()]), "--build-names prints only the build's");
        // control: outside the slot it is the host's own name
        let outside = print_of_a_host_with_a_build_name(Names::Shared, false);
        assert!(paths(&outside).contains("eqoa.player.fixture_name"), "registered outside the slot, it prints");
        assert!(lists_as_child(&outside, "eqoa.player.fixture_name"), "and its parent lists it");
        assert!(paths(&print_of_a_host_with_a_build_name(Names::Build, false)).is_empty(), "and the build has no names of its own then");
    }

    /// A file a print writes names no client version and no commit; a terminal's print does. The same table is the same
    /// bytes whichever build wrote it.
    #[test]
    fn a_printed_file_names_no_build_and_a_terminal_print_does() {
        let table = |terminal| {
            let doc = json!({"metadata":metadata("1970-01-01", terminal),"capabilities":[]});
            markdown(&doc)
        };
        let file = table(false);
        assert!(file.contains("- API: eqoa/1 (revision 1)") && file.contains("- Platform: ") && file.contains("- Date (UTC): 1970-01-01"), "{file}");
        assert!(!file.contains("Client:") && !file.contains("Commit:"), "a file names no build: {file}");
        assert!(metadata("1970-01-01", false)["client_version"].is_null() && metadata("1970-01-01", false)["commit"].is_null());
        let terminal = table(true);
        assert!(terminal.contains("- Client: ") && terminal.contains("- Commit: "), "control: a terminal's print names the client: {terminal}");
    }

    #[test]
    fn command_refuses_invalid_options() {
        for options in [
            vec!["mod-api", "--format", "xml"],
            vec!["mod-api", "--out"],
            vec!["mod-api", "--format"],
            vec!["mod-api", "extra"],
            vec!["mod-api", "--build-names", "--build-names"],
        ] {
            let error = run(&args(&options)).unwrap().unwrap_err().to_string();
            assert!(
                error.contains("usage: eqoa mod-api"),
                "{options:?}: {error}"
            );
        }
    }

    #[test]
    #[cfg(windows)]
    fn support_table_matches_the_running_client() {
        const REGENERATE: &str = "Rebuild eqoa, then run: eqoa mod-api --format md --out docs/modding/SUPPORT-TABLE.md AND eqoa mod-api --format json --out docs/modding/eqoa-1-surface.json";
        let Some(mut current) = with_graphics(reference()) else {
            return;
        };
        let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/modding");
        let saved: serde_json::Value = serde_json::from_slice(
            &std::fs::read(docs.join("eqoa-1-surface.json")).expect(REGENERATE),
        )
        .expect(REGENERATE);
        // Provenance belongs to the generation run, not the API contract.
        current["metadata"] = saved["metadata"].clone();
        assert_eq!(current, saved, "{REGENERATE}");
        let saved_md = std::fs::read_to_string(docs.join("SUPPORT-TABLE.md")).expect(REGENERATE);
        assert_eq!(
            markdown(&current),
            saved_md.replace("\r\n", "\n"),
            "{REGENERATE}"
        );
    }

    fn frozen_record() -> Json {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/modding/eqoa-1-frozen.json");
        serde_json::from_slice(&std::fs::read(path).expect("docs/modding/eqoa-1-frozen.json"))
            .expect("frozen record is JSON")
    }

    /// The frozen record, turned into a surface that has exactly its names (no GPU needed).
    fn surface_of_frozen(frozen: &Json) -> Json {
        let rows: Vec<Json> = frozen["supported"]
            .as_array()
            .unwrap()
            .iter()
            .map(|path| json!({"path":path,"status":"supported","children":[]}))
            .collect();
        json!({"capabilities":rows})
    }

    /// The executed negative and positive controls of the check itself, on every machine.
    #[test]
    fn eqoa1_frozen_surface_controls() {
        fn rows(s: &mut Json) -> &mut Vec<Json> {
            s["capabilities"].as_array_mut().unwrap()
        }
        let frozen = frozen_record();
        let base = surface_of_frozen(&frozen);
        assert!(frozen_violations(&frozen, &base).is_empty());
        let mut gone = base.clone();
        let first = rows(&mut gone).remove(0);
        assert_eq!(
            frozen_violations(&frozen, &gone),
            vec![format!("{}: supported -> removed", first["path"].as_str().unwrap())]
        );
        let mut down = base.clone();
        rows(&mut down)[0]["status"] = json!("unknown");
        assert!(frozen_violations(&frozen, &down)[0].ends_with("supported -> unknown"));
        let mut grown = base.clone();
        rows(&mut grown).push(json!({"path":"eqoa.new_name","status":"supported","children":[]}));
        assert!(frozen_violations(&frozen, &grown).is_empty());
        // A frozen leaf may gain a supported child: additions never fail the guard.
        let mut child = base.clone();
        let leaf = rows(&mut child)[0]["path"].as_str().unwrap().to_string();
        rows(&mut child)[0]["children"] = json!([format!("{leaf}.new_child")]);
        rows(&mut child).push(json!({"path":format!("{leaf}.new_child"),"status":"supported","children":[]}));
        assert!(frozen_violations(&frozen, &child).is_empty());
        assert!(!frozen["supported"].as_array().unwrap().iter().any(|p| p == "eqoa.new_name"));
    }

    #[test]

    #[cfg(windows)]
    fn eqoa1_frozen_surface_only_grows() {
        let Some(current) = with_graphics(reference()) else {
            return;
        };
        let bad = frozen_violations(&frozen_record(), &current);
        assert!(
            bad.is_empty(),
            "eqoa/1 frozen surface changed:
  {}
{FROZEN_POLICY}",
            bad.join("\n  ")
        );
    }
}
