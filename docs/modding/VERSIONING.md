# Versioning: what `eqoa/1` promises

Plain words for mod authors. The reference is [EQOA-API-SPEC.md](EQOA-API-SPEC.md).

**Status:** `eqoa/1` is a stable candidate; final when the upstream client takes it. The guard test described
below is on and no breaking changes are expected. The promise takes full effect at the final freeze. Until
then a rare correction can still happen, and every one is listed in the client's update notes. From the final freeze every name has the full promise below.

## What never changes under `eqoa/1`

For a mod that declares `"api": "eqoa/1"`, once frozen, none of these change:

- the name of a module, function, field or event;
- the type of a field or argument, its units (times in seconds, headings in radians, positions in game
  units) and its base (arrays and indexes start at 1);
- what an absent value means (a missing optional field is `nil`; zero HP is real, absent HP is not zero);
- what an error code means, and the shape of a result (`value, nil`, `nil, Error`, or `nil, nil` for "nothing
  there");
- the order events arrive in, and how long a reference (handle) stays valid;
- the default of an optional argument;
- the numbers of existing enums (the one exception: the tables of ImGui's own numbers, `eqoa.imgui.WindowFlags`, `Cond`, `Col`, `InputTextFlags`, `ChildFlags`, `TreeNodeFlags`, `TabBarFlags`, `TabItemFlags` and `HoveredFlags`, freeze their names only; their integers are whatever the client's Dear ImGui uses, may change with an ImGui update, and a mod must use the names, never literal numbers).

## What may be added (and does not break you)

- new functions, modules, events and capability names;
- new optional fields on records, new optional arguments;
- new values where the reference lists the values of a string field (an entity's `kind`, a dialog's
  `prompt_kind`, an event's `cause`, a `resource` event's `kind`), and new error codes for new situations.

So your mod must **ignore** event fields it does not know, treat a value or error code it does not know as
"something else", and must not assume a record has only the fields you saw.

## What is not promised

- **Numbers marked "design intent, not part of the promise" in the reference**: some quotas, limits and
  timings (for example how many subscriptions a mod may hold, or how long a hidden window session may sit
  idle). They describe how the client is tuned today. The names, shapes and meanings around them are
  promised; the exact number is not.
- **Items listed as "under review" in the reference** (a short list in the actions section).
- Anything about performance.

## `eqoa/2`

A change that would break any rule above can only ship as `eqoa/2`. It is chosen per mod in `mod.json`
(`"api": "eqoa/2"`), has its own `eqoa` table, and runs beside `eqoa/1` mods. Version 1 keeps working;
nothing is migrated for you. There is no `eqoa/2` today.

## Testing for features

- `eqoa.api` is `"eqoa/1"`. `eqoa.revision` is a whole number that goes up whenever something is added
  (it is 1 today). Use it to ask "is this client new enough?": `if eqoa.revision >= 2 then ... end`.
- For one function, field or event, ask directly. This has no side effects and writes no log:

```lua
if eqoa.capabilities.has("eqoa.effects.list") then
    local effects = eqoa.effects.list()
end
local c = eqoa.capabilities.get("eqoa.actions.cast")  -- c.status: supported | unknown
```

- `supported`: this client has the name. `unknown`: it does not (check the spelling, or the client is older than the name).
  A call that cannot work here still answers with an `Error` whose `code` says why (`unsupported`, for a platform with
  no backend, among others).
- `supported` means the function exists. It does not mean there is data right now: no player yet, a closed
  window, an unloaded asset all still return their normal empty answers.
- The `capabilities` list in `mod.json` is a different thing: it is what your mod declares to the player,
  and it is required for acting (`eqoa.actions.<name>`, `eqoa.windows.takeover`, `eqoa.map.waypoint`). It
  is not a feature test.

## If a name is marked supported but is not

The support table is generated from the code, but a mistake is possible. If `capabilities.has` says yes and
the call is really a stub (or the reverse), that is a bug in the client, not in your mod. It is corrected in
the next release by building the function or by removing the name. A test stops any supported name from disappearing or losing its
status, so such a downgrade is a deliberate exception: the project's maintainers approve it, the frozen surface
file is changed in the open, and the update notes say so. Report a case with the path and the `Capability`
record the client gave you.
