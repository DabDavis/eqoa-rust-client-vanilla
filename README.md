# eqoa-rust-client-vanilla: an EQOA client in Rust, without mods

A native client for *EverQuest Online Adventures: Frontiers* that owns its own data
structures, rather than running a PS2 inside a program the way
a native build of the decomp does. The goal is every platform,
phones included (wgpu: Vulkan, Metal, DX12, WebGPU), 64-bit, with the feel of the
original matched exactly.

**No game data is in this repository**, and none is downloaded: you need your own
Frontiers disc image (natively the client asks for it the first time and keeps its
place, `discs.rs`; in a checkout `run/eqoa.iso`, or `$EQOA_ISO`). What the client reads out of
the game's code modules, CLIENT (the start menu, `gWorldInfo`, the race cameras) and
SUPPORT (the HUD's atlas, the UI sounds' volumes), it reads at run time, the way
the decomp's native build's gendata does. The disc holds those modules only DNAS-encrypted, so crate
`dnas` unpacks them off it with the disc's own DNAS library, on threads of their own
while the session starts, and keeps them for the next run (`eqoa-rs/dnas` in the
platform's cache directory, or `$EQOA_CACHE`; in a page, the origin's storage). The
player's decrypted images serve instead when given (`run/client.bin` or
`$EQOA_CLIENT`, `run/support.bin` or `$EQOA_SUPPORT`).

## Vanilla

The game as the PS2 plays it, with the client's own additions for a PC, a phone
or a browser (each described where it lives below):

- **Widescreen**: the HUD at a wide window's edges; the start menu, its
  windows and the merchant's window the game's 4:3 picture in the middle,
  closed at its edges.
- **Frame Rate** defaults to 30 on the Android app, mobile browsers and WebGL2.
  Players can choose 30, 60 or Display. The game's frame-based logic steps at 30.
- **The mouse and the touch screen.**
- **The keyboard**, with WASD walking, and the options' **Controls** page: every
  key and button can be moved, and a controller's button can take any of the
  keyboard's own actions (the map on R3, Hide UI, F9's art).
  To remove a single binding, highlight its **Keyboard** cell, click **Clear key**
  or press Square (Q by default), then choose **Save Changes** in Options.
  While **Press a key** is showing, click **Clear key** or press Esc to cancel
  before using Q. An empty cell reads **Unbound**. The minus key shows as `-`.
  A row's key can be the mouse's middle
  or side buttons or the wheel's two ways too (petition 3359, the owner's of 2026-11-27: `binds::mouse_name`,
  `mouse3`..`mouse16`, `wheelup`, `wheeldown`, kept in `keys.opt` as keys): a notch is a tap of the
  row, and on the world only (`Play::mouse_binds_at`: not over the chat box, the minimap, a link's or a
  creature's window, nor with a window up), where a bound wheel no longer zooms; the left and right
  buttons stay the game's pointer, no row's. A page keeps bound side buttons from the browser's back and
  forward (`web::mouse_sides`).
- **Line macros, as FFXI's** (their icons `macroicon`'s, kept as an `/icon <n>` line before the five; jibrish, 2026-12-25: "You can make a macro, its a few lines, it will do the
  lines then end", "5 lines maximum", "use the controller / Z macro menu"; `macrolines`, `macroplay`, the
  window in `quickchat`): a quick-chat choice whose text is up to five lines with line ends between them
  (127 characters in all, kept by the server as any choice's), done in order once. `/macro` opens the menus
  to pick a choice (`QuickChat::open_pick`), and the window on the one tapped. `/cast a1` to `d10` (the
  bars as drawn, ten wide on a computer's rows and five on the game's; `u1` to `u8` the item quick slots, `w1` to `w5` the weapon sets), two
  casts at most with a `/wait` (1 to 30 seconds) between them (the same day), one message to other players on any channel, and `macrolines::ALLOWED` alone (no `/` or `#` command inside
  the chat, which the server would run); a button macro
  starts none and none starts one (`macros::Run::pressing`); no macro starts another. Against turbo buttons ("if they use a turbo button is
  kinda busted"): one at a time, a press meanwhile dropped, and none starts until the presses have stopped
  for a second (three after one that targets and casts), each dropped press starting that over. A targeting
  line waits for its 0x007B, and with no target the macro ends before its cast. These are the client's own
  rules: the server sees casts and chat, and `world.automation_limits` does not turn line macros off.
- **Macros, as PCSX2's** (the user's of 2026-11-06, "pcsx2 has a nice macro system", and of
  2026-11-10, "it is not the same yet. lets also add it as its own menu entry": `macros`, `macropage`,
  `binds::Macro`, read off PCSX2's `pcsx2/SIO/Pad/Pad.cpp` and its editors): the options' own **Macros**
  page, beside Controls, sixteen macros listed on its left as PCSX2's editor lists them. Each has
  triggers (up to four, any one of which runs it), each a chord of up to four keys, controller buttons
  and sticks pushed (or L2 and R2 pulled) held together, bound as PCSX2 binds one (held, kept as one is
  let go, five seconds to give up); what it presses, all at once, of the game's sixteen buttons and the
  sticks' eight ways; Press To Toggle; a Frequency (0 held, N let go and pressed again every N fields,
  60 a second, two to each of the game's frames, at which the macros act, so the game sees what a
  PS2's would at any display rate: 2 is 15 presses a second, 4 is 7.5, 1 held or nothing by the
  trigger's half of the frame); a Pressure (how far it pushes a stick: the game reads every button as
  pressed or not; under 24% at rest, a walk from 24%, a run from 60%); a Deadzone (how far a stick or a
  trigger's pull in a trigger must go). The pad is set as PCSX2's is, the last change of each button
  and stick's way having it, a controller's or a macro's. An input stays in one place: a trigger's key
  is no row's (a row's key is taken, the row left with none until no trigger has it; Escape, Enter,
  F3, F11 and F12 are refused), its button leaves the game's field and its stick's way the
  game's stick, until a row or field takes it back (and with it every trigger it was in). Kept in
  `keys.opt` (`macro.N.trigger=key:y & pad:l1`, `.buttons`, `.toggle`, `.frequency`, `.pressure`,
  `.deadzone`; the build of 2026-11-06's `.key`, `.button` and `.turbo` read into them). Nothing new
  goes to a server: the game sees a pad's presses.
- **Copy and paste in the text boxes** (the user's of 2026-11-07, `clipboard`, `editbox`): Ctrl+V,
  Ctrl+C, Ctrl+X (⌘ on a Mac), natively and in a page (not on Android, whose keyboard pastes as
  typing). Chat and Guild Say accept printable ASCII from the keyboard and clipboard except
  `|`, which starts formatting codes on consoles. Other boxes keep their existing character
  limits (`editbox::typable`). Line ends stay only
  in the two boxes where a console's Enter types them (a mail's body, a petition).
- **Chat lines to the clipboard** (the user's of 2026-11-07, `chat`): with a mouse, natively and in a
  page (not on a phone), a drag over the chat box picks whole lines, on past its edges through the
  1,000 kept, and the Copy key takes them as plain text, a line a row, the game's `|` codes out; with
  none picked and no edit box up, the newest line. Esc or a click elsewhere clears them. The game's
  chat is drawn as it was, the highlight over it; a click on a line is still the chat line, and a drag
  anywhere else still the camera.
- **PC or Controller** is the first choice in Options. Press F10 on the keyboard
  or open Options from the title screen. In the world, PC also has a **Settings**
  button. Start on a controller opens the Start menu in both modes, and its
  Options entry opens Settings. The client starts in Controller mode
  and remembers the mode and each layout.
- **PC mouse cursor**. Open **Options → Extended → HUD → Mouse** and select
  **Qeynos Crest**, **Faydark Leaf**, **Neriak Fang** or **Menu Arrow**.
  Click the name or **Select**, or highlight a row and press Enter.
  Menu Arrow turns the blue menu marker toward the upper left, with the click
  point at its tip. The in-game menu marker keeps its usual direction.
  The **Cursor Size** slider applies to all four designs and starts at 20 pixels.
  Choose 16, 20, 24, 28, 32, 40, 48 or 64 pixels.
  Changes appear immediately. Choose **Save Changes** to keep them.
  **System** is the default and uses your usual pointer and size.
- **PC spell gems and equipment**. Keys **1–9** and **0** activate equipped gems
  1–10. Set **Extended → HUD → Action Bars → Spell Bar Rows** to show one to four
  ten-slot rows. In **Options → Controls**, choose a bar and gem, press its key
  combination (for example **Shift+1** or **Ctrl+2**), then **Save Changes**.
  In a supporting browser, use the game's fullscreen mode for combinations
  that normally switch browser tabs. In the Spell Book, memorize an ability into any visible bar and
  slot. Servers supporting expanded bars can keep **40 distinct equipped gems**
  per character. Hiding a row preserves its equipped spells. On servers with weapon sets,
  the **Equipment Switch** bar lets you click a prepared set or bare hands.
- **Item quickbars**. Set **Extended → HUD → Action Bars → Item Quickbars** to **2** for
  four more slots. In the inventory, choose **Prepare** on an item and select a
  slot in **Bar 2**. Prepare the same item there again to clear that slot.
  Assignments are saved per character on the device and kept when you return to
  one bar. Type `/hud` and drag **Utility Bars** to move both bars together.
  The second bar appears on the PC HUD and with **Stacked Spell Bars**
  in the controller interface. You can bind its slots in **Options → Controls**.
- **PC and Controller HUD layouts**. Type `/hud` to arrange the visible HUD. Drag a piece
  to move it or drag a gold corner arrow to scale it from **50% to 200%**.
  Each interface keeps its own sizes, positions and pins. **Map Tooltip** appears
  beside the minimap by default. Drag or pin it independently of **Quick Bars**
  to choose where map details appear. **Spell Tooltip**, what a spell on the bars
  says with the mouse on it, moves and scales the same way in both interfaces
  (by its bar until placed; `spellgems::tip_rect`). Use **Resize** on Chat to change
  its width and row count. Click **Pin** to lock a piece against dragging,
  **Unpin** to edit it again, and **Lock** at the top to return to play.
  In Controller mode press **L3** to toggle the editor cursor, move it with the
  left stick and hold **X** (the bottom face button) to drag. Press **L3** again
  to resume ordinary button actions. Mouse and touch also work.
  **Extended → HUD → Action Bars → Spell Bar Size** also scales the spell stack.
- **The mail icon** (the owner's of 2026-12-25, "lets add a mail icon to hud
  bottom right if player has mail"; `mailicon.rs`): on a server that says what
  is in the player's box (go-eqoa-server's 0x7E89: the unread grams and those
  still carrying something to take), the game's own red envelope at the bottom
  right while either is above 0, over the chat box and the PC interface's
  Settings and bars and clear of the touch pad (`hudlayout::stack_mail`).
  `/hud` moves and sizes it as any piece; a click on it is the world's.
- **Target of Target**. Turn it on under **Extended → HUD → Target** to
  see the name and health of whoever your selected target is targeting.
  Use **Move HUD** to position the bar and drag a corner to scale it from
  **50% to 200%**. PC and Controller each remember the bar's layout.
- **HUD Scale and Nameplate Size in either interface**. **Extended → HUD → Size &
  Sharpness → HUD Size** sizes the whole HUD from **50% to 150%** (100%, the game's, by
  default), each piece about its own corner, and clicks follow it; **Name Plate Size**
  (Name Plates)
  sizes the names over heads from **30% to 200%** (100% by default). The Controller
  interface keeps its own of each (`controller_hud_scale`, petition 2912;
  `controller_nameplate_scale`, petition 2908), so a PC choice never changes it;
  raid prompts and target details use their own `/hud` sizes in Controller mode.
- **Number sizes** (petition 3807, `numsize`). On **Extended → Combat → Damage Numbers → Number Sizes**, **Damage Dealt**,
  **Damage Taken**, **Healing Done** and **Healing Taken** size the floating
  numbers from **50% to 200%** by tens (100%, the game's, by default), each on its own,
  from the next number. Your pet's and your mercenaries' numbers reach you as your own,
  so they count as dealt and done, and so does what you do to yourself. Either interface
  uses the same sizes, no server is asked for anything, and the colours
  (**Number Colors**) are as before.
- **PC and Controller windows**. Type `/hud` before opening a window to show its layout
  controls. Drag the title bar to move the window, or drag its bottom-right
  corner to change its width and height. Use **−** and **+**
  to zoom the contents. Controller windows fit their contents inside the frame
  so D-pad selections remain visible. On PC, narrowing or shortening a window
  brings up a scrollbar on the axis that needs it.
  Enlarge the window to hide it again. **Pin** holds its layout, **Unpin** unlocks
  it and **Reset** restores its original size and placement. Inventory, the Spell
  Book, and each of two open item comparisons keep their own settings.
- **PC chat**. Click a tab along the top edge of the chat window and click
  **Detach tab** to open it separately. **Dock** brings it back with its history.
  In `/hud`, drag **Resize** to change a pane's width and line count, or use a
  corner arrow to scale the frame and text together. Under **Extended → Chat → Chat Window**,
  set **Chat Fade Delay** to **Off** or **1–120 seconds**. Each pane fades after
  you leave it idle. Hover over it to bring it back. Turn on **Show on New Message**
  to also show a pane when it receives a message. Press Enter to type, Enter again
  to send, or Escape to cancel.
  A shortcut by itself selects Say (`/sa`), Shout (`/s`), Group (`/g`) or
  Guild (`/gu`). Include a message for a one-time send, use `/t Name message`
  for a tell, or `/r message` to reply.
- **A GM's flight** (the user's of 2026-11-07, `walker`, `Session::flying`): on a server that turns it on
  (go-eqoa-server's `#fly`, opcode 0x7E1B), the game's swim path with no gravity, no surface and a land
  body's gaits and flags, going where the camera looks at the walk's own speed: an orbit's default tilt (the follow
  orbit's 15 degrees, the orbit's 25) counts as level, and first person and the follow camera, which have none, go
  by their own pitch. The console frames are kept as ever; `vi` is untouched. Nothing for anyone a server does not
  turn it on for.
- **A jump** (the user's of 2026-11-09, "lets add jump to the game"; `walker`, `jump`, `Session::jumps`): on a server
  that offers it (go-eqoa-server's `world.jump`, opcode 0x7E28, offered only to a client that answered its bug report
  offer, so never to a PS2), Space (V too; a Controls row; a controller has none until one is given it there: every
  button of the pad is the game's) jumps 0.9 high, half the walk's body: the game's own walk given a start speed up (7.1 a second) and
  the floor it remembers lifted over the jump's top, so its own gravity, air (nothing pushes in the air, the run is
  carried across, a running jump goes 5 ahead) and landing take it, with the fall's clip in the air and the landing's
  after, 0.6 s on flat ground. Not in a liquid, in the air, flying, casting, held (0x00FC or no speed) or with a window
  up, and only once a report standing has gone out since the last landing or move (the server judges a jump from one).
  Others on this client see a player in the air at the height the server sends (`jump::aloft`: CLIENT stands every
  creature on the floor within 1.5 of it, so a PS2 shows a jumper on the ground playing the fall), its fall wholly in
  by the top of its arc as drawn and its landing played once it comes down (`jump::Air`; the user's of the same day,
  "the jump needs a falling animation once you hit the zenith": its first update in the air comes 0.1-0.3 s into the
  jump, and the fall's 250 ms blend from there was half in at the top). The console frames are kept as ever, and a
  client that may jump and does not walks bit for bit as one that may not; `vi` is untouched. Space was the attack's
  until then: the attack is on G, and Space, while the jump's row has it, is still the attack's wherever it makes no
  jump (a server without jumps, a window up: `binds::KeyEdge::space_attacks`).
  Nothing on a server that does not offer it.
  In a liquid the same key swims up (Jibrish, 2027-01-01; `controls::Client::swim_up`), held or tapped, in every
  camera: `SwimUp`'s push, which the game gives only the follow orbit's right stick and Page Up.
- **1,000 lines of chat history** (the game's ring holds 31).
- **The start menu's windows over the world**, with no green backdrop behind
  them.
- **The Extended options, by folder** (2026-12-07, `options::ALL_CATEGORIES`, each
  page naming its folders): **Graphics** (Preset, Display, Image Quality, Lighting & Shadows with
  Glow beside HDR Lighting, Effects, World, Foliage, Characters, natively Texture Packs; ray
  tracing's rows a Ray Tracing page after Lighting & Shadows), **HUD** (HUD Layout,
  Size & Sharpness, Action Bars, Status Windows, Group & Raid, Target, Name Plates,
  Mouse in PC mode),
  **Chat** (Chat Window, Chat Tabs), **Map & Quests** (Map, Quests, Minimap Colors),
  **Combat** (Casting & Targeting, Attacks & Weapons, the folder Damage Numbers with
  Number Sizes and Number Colors, DPS Meter), **Gameplay** (Camera, Movement & Travel,
  Loot & Inventory), **Touch Screen** (Size & Opacity, Touch Layout; listed once a touch
  screen is used, `touch::used`), **Accessibility** (One-Handed, Color Vision and five Custom pages)
  and **System** (Updates & Loading, Saving & Sharing with
  Settings Transfer's rows, Multi-boxing, VR (Early Alpha) and VR Controls on Windows); Master Volume, Playback Device and Sound in Background on the game's
  Sound page. `options::path_of` names a row's place for help and chat lines. The
  entries below name a row's place as it was when the row came, and its name then.
- **VR Headset** (Extended > System > VR (Early Alpha), Windows only, Off by default, a warning on its page and a second press to turn it on; `vr/`): the game in a PC headset through OpenXR
  (`vr/xr.rs`), from its next start; with no runtime or headset it starts on the screen as ever. Vulkan first (the
  only one that traces rays), DirectX 12 where that fails. The world is drawn once an eye from one frame's game
  (`draw_eyes`), the 2D layer on a panel before the seat (`vr/panel.rs`), names, numbers, marks and rings where they
  stand (`vr/standing.rs`). Traced Light, Traced Reflections, Ambient Occlusion, Glow, Edge Smoothing, Improved
  Water and Character Reflections keep one view's history or size and are off in it. Extended > System > VR Controls: Motion Controllers (`vr/hands.rs`, `vr/pointer.rs`) press
  only what a pad, a key or the mouse could. Snap Turn (`vr/snap.rs`). Turn Direction: Right Is Right (the default) or
  As in the Game, whose push to the right swings the orbits' view to the left (`mouse::right_is_right`). The game moves by the times
  the headset shows its frames at, not by when each began (`vr/pace.rs`). Fill Window (On by default):
  the desktop window filled with the left eye's picture, what does not fit past its edges; Off, all of it between black bars. One window has the headset, the first
  (`multibox`). Scripted: `EQOA_VR=1|0` over the row, `EQOA_VR_API=vulkan|dx12`, `EQOA_STEREO=<eyes apart in m>[,<fov>]`
  (two eyes side by side with no headset), `EQOA_VR_HANDS` (`vr::hands::Script`), `EQOA_VOICE=<phrase>@<ms>[;...]`.
  **View Lock** (Off, a second press to turn it on; `vr::lock`) holds the picture to the head: the headset's motion turns
  nothing, the camera's tilt is drawn, the layers are given in OpenXR's VIEW space; `,` or the camera's button held lets it go.
  **Voice Commands** (Off; `vr::voice`, `vr::listen`): `;` held (the walking stick held in, on motion controllers) opens the
  microphone for one phrase of a fixed list, heard by Windows' own recogniser (SAPI) on this PC; one hold is one key's press at most.
  **Spell Ring** (On; `vr/ring.rs`): the main grip held in play is a ring of a bar's five slots at the hand (`HudMenus::draw_ring`):
  the stick picks, the trigger presses that slot's key once (`Play::bar_slot_key`), A and B turn the pages (the bars, the
  items, the weapon sets), both grips are the second bar; the HUD's pieces before it go until it closes. Off, the grip is
  the quick menu's d-pad.
  With the main grip held, the main stick pressed in is Hide UI. `vr/fake.rs` is a runtime for the tests.
- **One-Handed Mode** (Extended > Accessibility > One-Handed, `onehand.rs`, `onehandplay.rs`; jibrish, 2026-12-26: "support
  players with 1 hand with a new control scheme just for them"). Off by default, and off nothing of it runs. Nothing
  in play needs two inputs at once, a long hold (walking and steering aside) or fast pressing.
  - One-Handed Mode: Off, Mouse, Left or Right Side of the keyboard, Number Pad, Left or Right Half of a controller. A layout
    is a set of keys of its own (`onehand::preset`, kept in `keys-onehand-<layout>.opt`); while it is on the Controls
    page changes that set, Defaults puts it back, and `keys.opt` is never written, so Off is the player's own keys again.
    With a window up the same hand works it (`window_key`, `PadHand`, `Play::hand_key`); a line being typed is left alone.
    While the options are up, those that opened them go on working them (`onehand::hand`), so a layout stepped to, or
    Off, can be saved. A mouse, a number pad and half a controller type on the screen's keyboard (`screen_keyboard`). The
    right half's stick walks; in first person and the Follow camera a half's stick turns. The number pad's keys are told from the top row's by their place, in that layout alone.
  - The Smart Button uses one ability a press: the first ready one of those on the bars, as auto-cast picks
    (`autocast::AutoCast::choose`), with a record of its own, so auto-cast's marks stay. It begins the attack on a target
    in reach (Starts the Attack), heals under Heal Below, and never targets, moves or loots. The next ability is
    outlined on its bar. Smart Button: Shows Next only outlines. The Action Menu's last pages leave abilities out, a
    character at a time (`smart-button.opt`). Held it goes on where the server sets no limits; where it does
    (`net::session::OP_AUTOMATION`), it casts if flag 4 is set, a press at a time and at a target the player picked, and
    with no flag it shows the next ability.
  - Go To Target is for the last steps: one press walks to a target the player picked, no more than 40 off, straight as
    Follow does (no way round walls), to beside it or inside the range of a caster's or an archer's attacks (Go To Target Stops). It ends at a step of the player's, a press, when it is stuck, or when the target leads it away.
  - Steering Lock (`mouse::Mouse::steer_lock`): the mouse steers with nothing held; the right button, Escape or a window
    ends it. The attack's button and the chat history's are taps.
  - The button strip (`hudlayout::Piece::OneHand`: moved and sized as any piece, 100 to 200% on the page) stands on the
    hand's side, and the Action Menu holds the rest: actions, the group, the camera and steps, every spell and item slot.
- **Color vision** (Extended > Accessibility, `accessibility.rs`). Colorblind Mode
  offers Off, Protanopia, Deuteranopia, Tritanopia and Custom. High Contrast
  adds brighter HUD colors and dark backings to combat numbers and chat.
  With the mode Off, High Contrast has its own palette. The world stays as it was.
  Each visual cue has Auto (on with a palette or High Contrast), On and Off.
  To restore the original display, choose Off for the mode and High Contrast
  and return individual cues to Auto. Save Changes keeps the settings for this window.
  The first custom edit starts from the displayed palette (Protanopia when both
  options are off). Further edits use the saved Custom palette. Swatch names
  and colors appear together. The original Number Colors and Minimap Colors
  choices are retained and return when the accessibility palettes are off.
  - Con labels use the six original color names on the target and focus.
    A label appears only for a known con. Combat signs mark damage with a
    minus and healing with a plus in both layouts. Bar markers show health
    percentages where allowed and quarter marks on power gauges.
  - Name tags distinguish PC, NPC, Pet, Merc and PvP. Minimap symbols include
    B for banker, M for merchant, S for spell merchant, F for forge (smith),
    T for trainer, C for coach and ! for quest giver.
  - A plus marks a removable effect, a minus a known target debuff and a square
    an effect whose type is unspecified. No effect is classified by its name.
  - Chat uses S for say, T for tell, G for group, U for guild, R for raid,
    ! for shout, C for combat, L for loot, # for rolls, X for experience
    and * for system. Links are underlined. Copying and clicking use the original text.
- **The Music Player** (the owner's of 2026-12-19, "a mp3 player that plays the discs songs";
  Extended > Gameplay > Music Player, off until turned on; `jukebox.rs`): every music track on the
  player's own disc (`\BGM\*.BGM`, its voice folders aside, and `\MUSIC\MUSIC0`, `MUSIC1`) by name,
  Track stepping round them, Shuffle, and Repeat All, One or Off. On, the track plays on the battle
  music's BGM slot (`Sound::battle_music`), over the zone's music, a fight's and an arena's, under
  Music Volume; off, or out of the world, the slot is the game's again. A track's end is its file's
  length after it was first heard, then the next as Shuffle and Repeat say. Nothing but the disc is read.
- **Walk Through Players** (Extended > Gameplay > Movement & Travel, off by default).
  Ignored players always let you pass, even if you entered their name in a different
  case. Inside a heroic raid the server sets bit 4 of the raid state (0x7E44) for
  everyone in that instance. Leaving restores the saved choice. Walk Through Pets
  is independent.
- **Graphics Preset** (2026-12-08, `presets.rs`; the Graphics folder's first entry and its
  page's title, shown as "Graphics: Medium", or "Graphics: Custom" when the rows are none of
  them, `options::preset_label`): Low, Medium, High
  and Ultra, each row putting its preset's Graphics rows on at a second press (`arm`),
  nothing else touched (Display's rows, Fog, the PS2 blends, Dark Places, World Art, the
  texture packs are the player's). Low keeps Mipmaps and Level of Detail on for performance.
  Original, the last row, is the PS2 game's look: Low with the game's own plants, ambient
  effects, weather and round shadows, and Advanced Weather, Footprints and the Exact blends off.
  Medium adds Dynamic Lighting with both shadows, Improved Sky, Foliage Reacts and
  Distance 2x, Texture Filtering 4x, Terrain Blending and Wet Surfaces. High adds
  Material Detail, the rest of the lighting, Improved Water, 2x plants to 3x,
  96 characters to 300 and World Distance 1.5x. Ultra adds Procedural Grass
  and maximizes the other rows, including ray tracing on Bounce and World Distance 3x.
  Change any of the four new options individually to customize the preset.
  Saved settings stay in place on update. Reapply a preset to take its new values.
  A new install (no options kept, its own or its account's) takes its device's
  (`presets::recommend`, `settings::note_device`, as its adapter is made): a phone, WebGL,
  software or built-in graphics Low, a strong card or an Apple M Pro/Max/Ultra High, any
  other computer and a browser Medium, never Ultra; the Preset page names it
  ("Recommended for this device"). A scripted or offscreen run takes none unless
  `EQOA_PRESET=<low|medium|high|ultra|original|auto|off>`.
- **The Extended options** (as first built), a page for each of Video (Display: a window or full
  screen, as F11 and Alt+Enter toggle it; Brightness, Frame Rate, VSync, Render
  Scale: x1, x2 or x4, Loading Screens: Longer or Instant), World (Fog, Mipmaps,
  Flora and Environment: sliders, 0 to 100% of the plants and of the effect volumes, 100 the game's, Ground Fog: PS2
  or Exact, Art), Weather (a slider: 0 to 100% of the rain's and the snow's drops, 100 the game's), Foliage (Foliage Density: Retail, the
  game's, or 2x or 3x the plants grown by its rule, its own first; Foliage Reacts: Off, or On, the plants leaning from players and creatures and easing back; Foliage Distance: Retail, the game's 40 units, or 1.5x, 2x or 3x, 2x the most in a page and on a phone, the outer quarter growing in), Lighting (Dynamic Lighting, Sun Shadows, Light Shadows,
  Shadow Distance: 250 to 1000, Ambient Occlusion, Particles: PS2 or Exact, Spell Effects: the spell
  visuals at once, the PS2's 24 to 96, 64 by default, below), UI (Ability Bars, Update
  Notices, Text: Sharp or Smooth, HUD: Nearest or Sharp, Raid List, Pet Effects), Controller (Controller
  Focus, Capture Controller, and the touch screen's pad: Touch Stick Size and Touch Button Size,
  50 to 200% of the pad as it was, larger only as far as the screen has room; Touch Opacity, 10
  to 200%; Touch Edge, 0 to 10% of the screen in from its sides; since 2026-11-14 all of them Touch
  Controls', with Move Touch Pad, Button Layout and Reset Touch Pad; since 2026-12-30 the sizes, the edge and the
  places are kept apart for an upright window and a sideways one, `touch::tall`, each row and Reset of the one it is held in), Camera (Distance, 3rd Person Turn Speed, 1st Person Turn Speed,
  Screen Shake, First Person Body),
  Characters (Level of Detail, NPC/PC Display and Distance, Name Distance,
  Overlapping Names, Shadows, Feet on Slopes, Footprints), Sound (Master Volume, Sound in Background, Output Device: the system's
  default, followed when it changes, or a device by its name), natively Textures
  (Texture Packs, Dump Textures, and on a computer Texture Folder), Map (Map,
  Minimap, Map Markers, Quest Helper, Quest Tracker), Number Colors (Your Damage,
  Your Procs, Your Heals, Pet Damage, Pet Procs, Pet Heals) and Combat (DPS Meter, DPS
  Meter Shows, Reset DPS Meter, Auto-Cast, Auto Target, Weapon Swap Back, Auto Weapon Swap), Chat (Item Links, Chat Always
  Shown, R2 Channel Switch), Settings Transfer (Save to Account, Load from Account, Copy Settings Code, Copy UI
  Code, Copy Keybinds Code, Paste Settings Code), and the rows below.
- **The map and the quest helper** (the user's of 2026-11-09: "also add the map and
  quest helper we had in a former update"; they were taken out on 2026-10-27 with the
  others below that are not the game's, and only these two came back): Extended > Map,
  each row on by default. The Map row off takes away the map, the minimap, the
  waypoints on the compass and the group's waypoint, and the Quest Helper row the
  quests' marks, the tracker and the guide; with both off the game is as it is without
  them (M, N and the compass do nothing, a group line is a chat line, no server is
  asked for marks or a tracker and nothing is built or kept).
- **The town's map first** (Live petition 5650, "when you press m ... and you are in a city, it should pull
  up a map of the city"; `map::Map::open_on_town`, `map::places::town_at`): M within 600 of a town's middle
  (`markers_data::TOWNS`, the radius they were found with) opens the map close in on that town, as Places
  shows one; M again (✕ on a pad) is the world's view as it was left, following the player, and M once more
  closes it (the legend says so). Extended > UI > Map's Town Map First, on by default; off, M opens the
  world's view as before.
- **The map** (M), drawn from the player's own disc for every world, on any
  server, with a waypoint of the player's own (a click or a tap on the map,
  □ or Q at its middle once the map is moved, on the target while it follows
  the player, a white ring marking the target; shown on the compass's rim,
  kept per world, sent nowhere), **a group waypoint** (□ or Q held, O, Shift
  and a click, a finger held on the map; at □'s spot, else where the player
  stands) said in the group's own chat as "Waypoint in Tunaria at x 24611,
  z 15502 near Freeport", one every five seconds, which every vanilla client
  in the group with the Map on puts on its map, minimap and compass in orange
  with its sender's name (only that wording, on the group's channel, from a member of
  the group; a PS2 player reads the line; gone when reached, when its sender
  or the player leaves the group, or with a click on it), and **the map's XP
  camps and coaches**: EQOA-Data's XP camps and
  every coach marked, each with a card of what it is (a camp's levels, the
  guide's note, the rare creatures near it and notable drops; a coach's town,
  coachman and route), the coach routes as lines and the towns' names (X or
  ○ hides the markers, as Extended's Map Markers does, T or Select the names).
- **Community markers on the map**: places players suggested and a GM
  accepted, one list for every player of this client on any server, a pin
  each (its colour its kind: a landmark, a camp, a quest's place, a merchant,
  a way to travel, a danger) with its name in close and a card under the
  pointer, shown and hidden with the markers (X, ○). The list is kept on
  eqoaclassic.com and asked there when the map opens, and every ten minutes
  while it is up, whatever game server is played on: a request to our
  server, on the reference server too (the last list is kept, for a start offline). N
  (a controller's L3, the map's Suggest button) suggests one, the spot the
  player chose last: a waypoint put since the map opened, else the place
  under the pointer (a controller's middle cross once the map is moved), else
  the target's (its name typed in already), else an older waypoint, else
  where the player stands, with a name and a note typed in the game's edit
  box; it goes to eqoaclassic for
  a GM's approval, as the spell visuals' suggestions do, and nothing is sent
  without the player's Enter on a name.
- **Quest marks** on the map and the minimap (the Quest Helper's), from a server
  that sends them (go-eqoa-server does, 0x7E03/0x7E04), else the client's own
  quest guide's (below; the reference server sends none): a gold "!" at each NPC with a
  quest the player may take now (its class, race and level), a "?" where a
  step of a quest under way is to be done (an NPC to see, or the nearest
  places of the creatures a kill or loot step hunts), over the camps and
  coaches, each with a card of its quests as theirs have (their names and
  levels, the start of the offer or the step's journal line, and the rewards
  or what the step needs) under the mouse, on a tap (a second puts the
  waypoint on it, as a click does), or under the pad's middle cross; on the
  minimap too (a "?" on its rim while farther than it shows, a "!" only where
  it lies on its pictures: 2026-11-09, the owner's "they are everywhere", a
  level 60's dozens rang the rim; the tooltip under the mouse); a "?" drawn
  over a "!" beside it; J or R3 (or the map's Quests button) hides them, kept.
  **An ability quest's mark is green** (petition 2285, the owner's yes of
  2026-11-17): a quest that gives the player's class an ability, as the server
  flags it (go-eqoa-server's u8 a quest after 0x7E04's set and 0x7E06's
  tracker, `net::session::QUEST_FLAG_ABILITY`: a spell among its rewards for
  the class, by-class rewards and a choice's options too) or the guide's table
  has it (`questguide::Quest::ability`), its "!" or "?" ringed and lettered
  green (`map::quests::ABILITY`) on the map, green on the minimap, its name
  green on the card with " - Ability" after it and green on the tracker; a
  set with no flags (an older server) is read as before, none of them green.
- **A GM travels by the map**: a server that offers it (go-eqoa-server, to a
  GM's client alone with the GM's channel: 0x7E34, `Session::map_travel`) has
  the map take Ctrl and a click (⌘, or the Super key, as well) for a trip to
  the spot under it (a quest mark's, a marker's, else the ground's): Play asks
  for it (0x7E35: u32 world, f32 x, f32 z; `Session::map_travel_to`), the
  server checks the GM's level and puts the character on the ground's floor
  there, and the map closes; the legend says "Ctrl+click Travel here" ("Cmd+"
  on a Mac) only while it is offered. Anyone else's Ctrl and a click is a
  click. A playshot's `EQOA_MOUSE` takes `ctrl down|up@<ms>`.
- **The quest tracker** (the Quest Helper's, and its own Quest Tracker row),
  from a server that sends it (go-eqoa-server does, 0x7E05/0x7E06), else the
  quest guide's: the quests under way under the minimap and above the chat box, with no backing,
  the words outlined, each quest's name in gold and what its step asks
  counted under it ("Bat Eye: 0/3", "Speak with Kellina"), one counted whole
  dimmed; as many as fit, then "+N more"; a click on it opens the quest
  journal (closed, back to the world); hidden with the minimap (Hide UI, a
  window open, the map up). A line too wide wraps onto a second row.
- **The quest guide** (`questguide`, the Quest Helper's; the user: "let it be built
  into client also, so [the reference server] can benefit without server additions, though may not be as
  accurate"): on a server that offers no quest marks or tracker of its own in
  the session (3 s into the world), the same marks and tracker made by the
  client, every card and tracked quest saying "(guide)", from a table compiled
  in (`tools/gen_quest_guide.py`: EQOA-Data's 746 class quests of levels 1-20,
  MIT, as go-eqoa-server's quest files hold them, and where their people stand
  on go-eqoa-server). A journal line is a quest's step when it names its NPC
  or items, among the quests of the player's class, race, level and home city
  (the reference server's own wording: "Return to Nothard.", "Bring Norgram 2 slashed orc
  pawn belts ."); a line naming nothing it knows shows as its text. A "!" is
  for the next quest of the home city's chain (its race and class's start, or
  the city its quests named), or of a chain begun elsewhere. Items are
  counted from the inventory, worn ones too; a kill step's kills as the client
  saw them by the player's or its pet's hand, marked "(seen)". What it keeps
  of a character (`questguide.opt`: the quests it finished, its home city, the
  kills seen) never leaves the computer.
- **The minimap** (Extended > Map > Minimap, on unless turned off): the map's pictures round
  the player under the quick menus' name plate, left of their icons (out at a wide
  window's right and up a tall one's top with them), north up, with the group, the
  creatures and players in view, the target, the waypoint (on its rim while
  farther) and marks of other kinds by `map::mini::Mark` (camps, coach stops,
  quests: their tooltips under the mouse); the wheel over it zooms, a click or a
  tap opens the map; shown where the quick menus are, never under Hide UI. N
  shows or hides it, kept as the Minimap row is. **Map Pointer** (Extended > UI >
  Map, after Minimap; petition 1848): the player's dart on the minimap and the map
  turns with the walk's heading (Facing, the default, as before) or the camera's,
  the compass's (Camera: `map::Pointer`, `map::pointer_heading`, `Play::camera_heading`;
  `client.opt`'s `map_pointer=camera`, written only when Camera).
  **Minimap Scroll Frame** (Extended > UI > HUD Layout, after Reset HUD, Map's page being full; the owner's of
  2026-11-13, "make the minimap have the borders like the spell bar the scroll, with
  the rollers on top and bottom"; on by default): its border is the quick menu's
  scroll as `DrawList` draws the spell bar, SUPPORT's atlas entry 29 (the slot's
  frame, its edges as the parchment, `INSET` wide round the pictures) and 30 (the
  roller, its knobs kept and its rod stretched) across the top and, turned over,
  the bottom, 3 past the sides and 5 past the frame (`map::mini::draw_scroll`,
  `drawn`); off, the window's frame it had (`client.opt`'s `minimap_scroll=off`).
  `eqoa mapshot` with `EQOA_MINIMAP=1` draws the minimap alone.
  **Inside** (petition 1494, as FrontiersForge's minimap: `map::indoor`): under a
  ceiling (the collision world probed over the player and four points round it,
  in held half a second; out only once the middle too has open sky, held five
  seconds, so a dungeon's ruins open in patches keep it) it shows the floors round the player instead of the
  roof or the hill over them, the zones drawn by the game's renderer from straight
  above with the eye just under the ceiling (the near plane cuts the rest away),
  floors lower down fading to the dark, at a zoom of its own (the wheel's there);
  drawn again only when the player has moved a fifth of it, changed floor or the
  ceiling moved, and every two seconds.
- **The map's places** (petition 1479, `map::places`): Places (P, Start, the
  button) lists "Where I am", every world the map can draw (CLIENT's six with a
  name, the server's own held here) and the towns of the world shown; a world or
  a town is shown in place of the player's, read off the disc into the map's own
  library and drawn and cached as the player's is; "Where I am", Center or the map
  closed brings the player's back.
- **The map's camp level filter** (Heirloom petition 3889, `play::mapsuggest`,
  `map::markers::fits`): Level (L, the button) asks a creature level in the edit
  box (`/camplevel <level>` too, a pad's way; empty clears); the camps whose
  levels hold it are ringed in gold, named and shown at any zoom, the rest faded,
  and a line under the title says how many are lit. The camps' levels are the
  client's own (`markers_data`): nothing is asked of a server, and the community's
  pins, which carry no levels, are left as they are.
- **Options > Interface > Profanity Filter** (petition 1490, a GM's): On,
  as the game is at every login, or Off; told to a server that asks for it
  (go-eqoa-server's 0x7E60), whose filter it is; on any other server nothing is
  sent.
- **Terrain Blending** (Extended > Graphics > World, `terrain_blending=on`)
  pairs edges of neighbouring terrain triangles with different base textures.
  Each side samples the other side's texture near the join. The local mesh
  is unchanged for collision, movement and shadows.
- **Procedural Grass** (Graphics > Foliage, `procedural_grass=on`) grows
  tapered blades on gently sloped terrain whose local texture looks grassy.
  Fixed world cells keep the roots in place as the camera moves. The tips
  sway in the wind. Turning Foliage Shown all the way down hides them.
- **Advanced Weather** (Graphics > Effects, `advanced_weather=on` or `ultra`, off by default; `render::tempest`,
  `eqoa/src/tempest.rs`) draws a storm on the world and in the air in place of the flat fog and the sprites:
  puddles that ring under the drops and mirror the scene, snow and sand that gather and go, fog marched as a
  volume and lit by the sun, the lamps and the lightning, clouds, forked bolts as far off as their thunder says,
  and rain, snow and sand that stop at a roof. Shafts are cut by Sun Shadows' maps, or by rays with Ray Tracing,
  which the puddles and the lamps' glints take too; without either it still draws. The storms' flat fog stands
  farther off while it is on (rain's at twice the game's distance), and Wet Surfaces waits. The fog is marched at a quarter of the frame's size on Ultra and a fifth on On (a
  sixth and an eighth past 1,440 lines), laid over it by four reads where what stands there is even, the rings are drawn once a frame into a tile the ground reads, and the
  opaque half of the frame is drawn into the storm's own texture, which the ground's pass draws the frame from. A storm
  that ends thins over 8 seconds, and what it left on the ground goes in its own time. In a VR headset the game's own
  weather is drawn: its passes are for one view. In heavy rain (0.75 of the server's 1 and up, never moderate) waterspouts
  come down over open, deep water, three at most, and do nothing but show; each square's come from its storm's seed and clock
  (`tempest::due`), so every player near one sees the same. When and where it storms, its strength and its sound are
  the game's and the server's as before.
- **Wet Surfaces** (Graphics > World, `wet_surfaces=on`) darkens upward
  facing world surfaces and adds a sky sheen in rain. The effect follows
  local outdoor exposure and shelter around the player, with gradual drying.
  All three landscape options work independently of Dynamic Lighting and Material Detail. No game
  textures or geometry are distributed.
- **Material Detail** (Extended > Graphics > Lighting & Shadows,
  `material_detail=on` in client.opt) works with Dynamic Lighting.
  The shader samples four neighbours in the player's current texture to
  generate a normal at each shaded pixel. Angled light picks out ridges and
  grooves. Smooth, bright, neutral colours take a tighter highlight than
  coarse or colourful areas. These are visual estimates from the paint.
  No separate maps are downloaded, written or uploaded. The effect fades
  with distance and at grazing angles. It skips blended, scrolling and
  emissive layers, radial plants and Improved Water. Shadow tests use the
  mesh normal.
- **Dynamic Lighting** (the user's of 2026-11-08, phase 1; Extended > Lighting, off
  by default, and off the PS2's light exactly): the strip programs' light worked out
  for every pixel instead of every vertex (the sun and the personal light, the same
  colours, ranges and falloff), and up to 16 point lights more, which the console's
  raster (one point light, the personal light's) never draws: the fires the zones place
  (each additive emitter's flame: torches, braziers, candles, street lamps' halos), the
  zones' placed point lights (none on the disc's worlds), and the spells', glowing
  weapons' and fiery creatures' particles and the spells' bolts while they play; chosen
  as the engine's own emitter query would choose them (`lights.rs`, `render::lit`). A
  baked actor is not lit by the fires again: its colour buffers carry them. A spell's
  light is held from frame to frame (`lights::Moment`, petition 1321): it swells in and
  fades out over about a third of a second and never flashes more than three times a
  second, the limit photosensitivity guidance (WCAG 2.2) sets, where each frame's own,
  made of the few particles drawn then, jumped up to 18 times a second; a light that
  another takes the place of among the 16 dims out, and the other in, over a quarter of
  a second (`lights::Chooser`).
- **Ambient Occlusion** (the user's of 2026-11-08, "lets add ambient occlusion";
  Extended > Lighting, off by default, and off the game's picture exactly): the opaque
  scene's creases, corners and contacts darkened, every pixel by how much of the space
  round it is filled, as the light that fills a scene reaches less of them: a wall's foot,
  a room's corners, under ledges and eaves, round what stands on the ground and under
  everyone's feet (`render::ao`, from the frame's depth). Water, glows, the effect
  volumes' fog, the particles and spells, the blob shadows, the names and the HUD draw over
  it as they were, and it fades out with distance and into the fog.
- **Feet on Slopes** (the owner's of 2026-11-26: "make feet on slopes on by default, because it is a
  bug"; Extended > Graphics > Characters, **on by default**, `feet_on_slopes=off` in `client.opt` the
  game's own): the game stands every body on one floor point, the ground straight under its middle
  (`VIWalkControl::CalcFloor`'s 0.001 sphere, `ExtrapolateGround` for the NPCs), and never tips a living
  biped to the slope, so on a hill the uphill foot went into the ground by its reach times the slope (a
  troll's or a human's stride 0.3 m at 30 degrees, knee deep at 45; `../claude-notes/
  hill-clip-feet-on-slopes-20261126.md`). On, a biped's legs are fitted to the ground as drawn (`feet.rs`):
  the ground under each ankle looked for (its plane carried to the toe, and kept while the foot stays within
  0.4 of it), the whole body lowered to the downhill foot's ground and each knee bent (two-bone IK in the
  plane the animation bent it in) until its foot is on its own ground, the foot turned as the animation
  turned it, eased in and out over 150 ms. The player's own character, the other players and the NPCs,
  within 40 of the eye; never in the air, in or at the surface of a liquid, dead, swimming, flying, carried
  or where the ground under the body is not where it stands. A biped is two mirrored leg chains (hip, knee,
  ankle, up to two foot nodes, toe) read off the bind pose, the toes alone on the floor (`feet::legs_of`):
  289 of CHAR.ESF's 568 bodies, every player race's both sexes among them; the quadrupeds (skeleton types 2
  and 3), the fliers and floaters, the many-legged and those with a tail or a third limb on the floor are
  drawn as the game draws them. Drawing only: the node matrices the skin, the attachments and the effects
  read are changed after the pose; the walk, the collision, the positions sent and the network are the
  game's. Off, nothing runs and every node is the game's bit for bit. About 14 us a running troll a frame
  natively (two probes every few frames and the IK), 1.5 us standing.
- **Footprints** (the owner's of 2026-12-16; Extended > Graphics > Characters, **off by default**,
  `footprints=on` in `client.opt`; off, nothing of it runs and the picture is the same to the bit): a
  character walking on sand or snow leaves prints, a boot's to each foot where it comes down, turned as the
  body faces, whole for 14 s and gone by 30, 320 at the most (`footprints.rs`). The player, the other
  players and the NPCs on two legs (`feet::legs_of`) within 40 of the eye; never in the air, in a liquid,
  dead, unseen, or a Wisp. The ground is the terrain's own triangles: its base texture has to be one of the
  216 land paintings picked by eye from the disc's six worlds (the example `ground_sheet` writes them out),
  and the painting's colour under the foot sand's or snow's, so a road, a rock, a pool or a floor built over
  the sand takes none. Drawing only; the print's picture is made in code.
- **Sun Shadows** (2026-11-08; Extended > Lighting, off by default, drawn only with
  Dynamic Lighting on, and off every frame as it was): the sun's light stopped by
  what stands between a surface and the sun, which the strip programs let through
  everything. Walls, roofs, trees (their leaves cut out), rocks, hills and the
  characters cast shadows that move with the time of day, a little every frame,
  out to 250 before the camera; none at night, when the game's "sun" is under the
  horizon. The light only ever goes where the console's goes: a surface's sun is
  the lesser of its bake's and the shadow's, so what a bake darkened is not
  darkened twice (`render::sunshadow`).
- **Light Shadows** (2026-11-09, the user's "sun shadows lets make all light sources
  act similar"; Extended > Lighting, off by default, drawn only with Dynamic Lighting
  on, and off every frame as it was): the point lights' light stopped as the sun's is,
  the fires' (torches, braziers, candles, lamps), the personal light's and the
  spells'. A cube map round each of the frame's most important lights (by brightness
  times reach over distance: 8 natively, 4 in a page and on Android), what does not
  move drawn once into a cache of it once the light stands still and the characters
  and props over a copy of it each frame; a light that moves (the personal light as
  the player walks, a spell's) drawn whole each frame. When the budget hands a map on,
  the leaving light's shadow fades out and the coming one's in, a quarter of a second
  each. The personal light's own body (a skinned body whose box's footprint holds the
  lantern, and a cape; not a held weapon, whose box straddled that line in an idle
  stance and cast nothing standing still) casts only onto the ground under it, what of
  it is 0.75 under the light; a body standing round its lantern (a hill giant, 4.81
  tall, the lantern 3 over its feet; a troll's or an ogre's head) casts its whole form
  there, as from 1.65 of its height over its feet, where a human's lantern is over a
  human (`lightshadow::own_cast`: from inside the giant his hips and belly had cast a
  square at his feet with nothing of his form in it, the owner's "his shadow not
  matching his form", 2026-11-16); a body round any other light casts nothing for it,
  nor a placed thing no more than 6 across whose box holds it (a street lamp's
  housing round its light, whose floor darkened a square under every lamp); nothing
  that does not move nearer a light than 0.5 does (a character, what it wears and holds
  and a moving prop are held on that near plane, not cut by it: a Jal'Raeth's helm
  floating up to the lantern over it lost a square from its shadow's middle, the GM
  a player's petition 1591); and a light of the moment (a held item's glow, a
  spell's), which rides the body or weapon carrying it, casts what does not move alone
  (its carrier's shadow flickered as it went in and out of the carrier's box), from
  where its map was drawn while it sways within 15 cm of it (an idle weapon's glow
  crawled every edge it cast). Each shadow's edge is a tent of the map's texels three
  each way (two in a page on WebGPU and on Android), soft and gliding as a light or a
  caster moves: four comparisons half a texel apart before it let each texel that
  flipped under a moving light move the shadow up to half its depth at once, every edge
  crawling a texel at a time and showing the texels' steps up close (the owner's
  "blocky and also jittery", 2026-11-10) (`render::lightshadow`). A page on WebGL2
  (Firefox off Windows, a phone's Firefox, older Safari) keeps the one bilinear
  comparison a light it had before the tent (`Filter::One`, the same morning: "players
  say firefox webgl2 is crashing them"), and there Dynamic Lighting, Sun Shadows and
  Light Shadows are made under error scopes: one the browser's GL driver refuses is
  left off with a notice, where it was a panic at every world entry.
  **Shadow Distance** (the user's "the light shadows need a slider to raise to a
  greater distance"; a slider, the game's 250 to 1000 in 125s): the sun's far two
  cascades stretched (the third by the scale's square root, the last to the distance,
  the near two kept) and the lights shadowed raised evenly from 8 to all 16 Dynamic
  Lighting draws (4 to 8 in a page and on Android); at 250 every number as before.
  **Spell Effects** (jibrish, 2026-12-06: "default PC is 64 but they can turn it down to
  24 and maybe increase it to 96"; a slider, 24 to 96 in eights): the spells' playbacks at once
  (`vi::spell::SpellSystem::set_limit`) and their particles in step, 2,000 a 24
  (`spells::particles_for`: 5,333 at 64, 8,000 at 96), grown at once and, lowered, the running
  left to finish. Above 24 the player's own come first: a cast of the player's, the caster, the
  target or a secondary, stops the oldest of another's when every playback is taken, and
  another's emitters are born fewer as the particles pass three quarters, none when full. A
  server that offers it (go-eqoa-server's 0x7EE8) is told the number (0x7EE9,
  `Session::agree_spell_effects`). At 24 every number is the PS2's.
- **The raid list** (the user's of 2026-11-07, "show names and hp in a way to
  accomodate"; `raidlist.rs`): on a server that has raid groups (go-eqoa-server: a
  group past four, its 0x7E18-0x7E1A), every member's name over a thin health bar in
  place of the group's bars, which hold three, in up to four columns and past them
  by the wheel. A click targets a member the client can see, and L1's cycle reaches
  them. Extended > UI's Raid List, on by default; a client that does not ask gets the
  game's bars, as a PS2 does. A raid's mercs (go-eqoa-server's roster offer of 3, a kind
  byte a record) have rows only with Extended > UI > Group & Raid's **Raid Mercenaries**
  Shown (Hidden by default, the owner's of 2026-11-13: "lets hide mercs from raid group
  display"; `client.opt`'s `raid_mercs=shown`, written only when Shown, `Play::raid_rows`),
  each with a gold coin for its role icon (petition 1869); hidden, L1's cycle still reaches them.
- **The ready check** (a GM's petition 1711, 2026-11-12; `net::readycheck`, `readywnd.rs`,
  `raidplay.rs`): on a server that offers it (go-eqoa-server's 0x7E49; the answer 0x7E4A is always
  yes) a group's or a raid's `/readycheck` (the server's: a raid's leader or helper, anyone in a plain
  group) comes as 0x7E4B (u32 id, u8 seconds, the asker's name; 0 seconds closes it): a strip at the
  top of the loot rolls' column, "Are you ready?", Yes and No, the seconds left and a bar,
  the rolls a strip lower while it is up. It never stops the walk or takes a key of play: a click or a
  tap answers; R2 held and right give it the d-pad before the rolls (left and right, ✕ answers, △ or
  R2 let go hands it back), on a keyboard C held, the arrows and Enter. The answer goes as 0x7E56
  (u32 id, u8 1 ready) and closes the strip; the server tells the asker who is not ready. On any other
  server nothing is drawn or sent; a PS2 is told in a line to type `/t ready` or `/t notready`.
- **The dyers' colour picker** (the server owner's of 2026-11-17, "lets upgrade the dyer NPCs to show a RGB
  color picker"; `net::dyepick`, `dyepicker.rs`, `dyeplay.rs`): on a server that offers it (go-eqoa-server's
  0x7E95 kind 0; answered 0x7E96 kind 0 with version 1) its Equipment Dyers, Pet Groomers and Weapon Enchanters
  add "Pick any colour..." after their families (since 2026-11-18, the owner's "lets remove the color presets
  from the dyer simplify with the rgb picker", a dyer or groomer opens it as soon as the piece is chosen, and
  an enchanter asks its own colours or the picker alone); the server's open (0x7E95 kind 1: token, target, alpha flag,
  colour now, title, slots, the pet or aura to preview on, the palette) brings up the client's window (mode 63):
  a saturation/value square, a hue strip, H S V R G B (and A for a pet) sliders with their numbers, hex, new
  beside old, ten recent colours (`dyecolours.opt`), OK and Cancel, and between them No dye where the server
  speaks the picker's version 2 and it is a character's or a pet's picker (0x7E96 kind 3, the token alone: the
  dye off what it dyes); the dyer's palette is not shown. The pad
  (2026-11-18, the owner's "the rgb dye selector only works for mouse, lets make controller friendly"): the
  d-pad or the left stick, up and down a row (held, repeating), left and right a step (held, faster; the stick
  all the way, by five), L1/R1 and L2/R2 by ten, the row lit framed in yellow (the hue strip or the square too),
  ✕ on a slider or OK picks, on a swatch takes it, on Cancel cancels, Start OK, △ or ○ Cancel, a legend in the
  pad's glyphs along the bottom; the keyboard's arrows, Tab, Enter, Escape, Page Up/Down and hex typed; a press and a drag (mouse or finger,
  `Play::hud_press`) on the square, strip and sliders. While it is up the colour is drawn on the player's own
  character (its dye slots in the live channel's colours, or the hand's aura) or its pet (`petdye::preview`),
  every 100 ms at most; Cancel takes it off, OK keeps it 2.5 s for the server's own. OK answers 0x7E96 kind 1
  (token, RGBA), Cancel kind 2; a server's kind 2 closes it. On any other server nothing is offered or drawn.
- **The buff window** (a GM's petition 1761, 2026-11-12; `net::buffs`, `buffwnd.rs`,
  `buffplay.rs`): on a server that offers it (go-eqoa-server's 0x7E57, a u8 both ways; the answer is
  Extended > UI > HUD's Buff Window, on by default) the set comes as 0x7E58 (each line whose, removable,
  the effect's spell id, icon, ms left, name; the player's, then the pet's) and is drawn in the effects
  strip's place: the player's buffs in the strip's art, up to eight in a row at its size (the game's strip
  holds eight), more at three quarters of it, ten to a row, a second row for eleven to twenty (jibrish,
  2026-11-22: "when too many buffs are on the players themselves, scale down the icons a bit";
  `buffwnd::player_size`), the pet's under them at half size (in place of the row under the pet's
  bar, with Pet Effects on). A left click or a tap selects a buff and shows its name and time left; a
  left click on it again, or anywhere off the bar, lets it go (a GM's petition 1809); a right
  click or a long press on a buff asks it off at once (0x7E59: u8 whose, u32 id, u32 icon), and the
  server takes off only what is beneficial and says so in the chat. A controller: R2 held and L2 give
  the bar the d-pad until △ or L2 (left and right, up and down between the rows, ✕ selects or lets go
  of the highlighted one, □ asks it off); a keyboard: C held and Z, the arrows, Enter selects,
  Backspace asks it off, Escape lets go. The mouse over a buff names it the same way, with its time
  left, while it stays there, unframed (petition 2924, `BuffWnd::hover`). Buff Timers (Extended > UI >
  HUD Extras, on by default; the same petition) puts each of the player's buffs' time left on its icon's
  foot ("45s", "12m", "2h": `buffwnd::short_time`), yellow in its last minute; the pet's half-size row
  carries none. Blood Count (Extended > HUD > Status Windows, on by default; petition 4730): a character
  with Feed has its Units of Blood, counted over the pack's stacks, on an icon of the client's own, first
  in the row, 0 too (`buffwnd::blood_line`). A server that turns the Buff Window off
  (`settings::qol::BUFF_WINDOW`) turns all three off.
  Off, or on any other server, the game's strip (`influence`); a PS2 ignores the offer.
- **The Stat Window** (petition 2925; `statwnd.rs`, `statplay.rs`): a HUD panel, off by default, shown
  or hidden by F4 (a Controls row), `/stats` or Extended > UI > HUD Extras' Stat Window, kept, its X
  closing it, moved and sized as a piece of the HUD (`hudlayout::Piece::Stats`, at the left). It shows
  what the stat channel (0x42) tells the client: health and power now and most, HoT and PoT (stats 12
  and 13, CLIENT's words 240 and 241), AC, the seven stats with what items and spells add over the base,
  and the six resists as Character > Summary's Details shows them (CLIENT's `CurStat`). OFF and DEF MOD
  are not in the channel, so it does not show them. A server that turns the stat caps off
  (`settings::qol::STAT_CAPS`) turns it off too.
- **Focus Target** (Heirloom petition 3038; `focus.rs`): Set Focus (`[`, a Controls row, or `/focus`)
  keeps the target as a second creature, the focus; again on the same target, or with no target, lets it
  go (`/focus clear` too). Target Focus (`]`, `/focus target`) targets it with the game's 0x0010, as the
  target cycle does: nothing new goes to a server. While a focus holds, a window above the target box
  (`hudlayout::Piece::Focus`, moved as a piece of the HUD) shows its name in its con colour (the game's
  `TrackTarget` colours, of the target info in force when it was set or while it is the target; white
  with none), its health (+0x19, as the target box's gauge), its power
  under that for one of the group or raid (`Session::power_of`, the raid roster; Power Bars' setting;
  petition 4661) and its distance. It goes when the creature
  dies, leaves the entities (out of view, despawned, a world changed) or its id is another's. No
  controller button by default. Not automation, so no server's QoL bit turns it off.
- **Bags and Compare Gear** (Heirloom petition 3118; `bags.rs`, `compare.rs`, `itemmenu`): Extended > UI
  > Inventory's Inventory Style: Retail List (the game's four tabs, the default) or Bags, the item menu's pack
  as a grid of the items' own ITEMICON.ESF banners at two thirds (five across, eight rows shown, the pack's
  room in cells, a stack's count on its icon, worn items framed in gold with a W, what the class cannot wear
  darkened and framed red: Heirloom petition 3903; the red wash it had, an opaque fill under 0.5 alpha,
  never drew), laid out by Bag Sort (Pack Order, Slot, Type, Name: □ or its button). A cell's ✕ opens the
  popup its tab's row opens in the list, the same built menu (`bags::tab_of`), so every action goes out as
  the list sends it; Move carries the item to the cell ✕ lets it go on (`SwapItems`, Pack Order). The PC
  interface frames it as the list (`pcwindows`, Inventory); the mouse selects, uses, scrolls (the wheel)
  and hovers. Compare Gear (Bags Only, the default; Always, the list too; Off): an equippable item's stats
  beside the worn items wearing it would take off (`compare::replaced`: `EquipSlotFor` and `Msg003F`'s own
  rule on a copy of the list), with the difference in green or red: beside the list level with the row, and
  at Bags in the column right of the grid, never over it (Heirloom petition 3267, `itemmenu::compare_at`,
  `compare::WIDTH_BESIDE`). At Always an item inspected outside the pack has the same panel beside
  its window (Heirloom ticket 4032, `compare::Inspection`, the pack it is compared with as if the item were
  in it): a chat link's (`itemlink`: one window and its panel across the middle; two on a 4:3 picture only
  the newest's panel), a merchant's ware or the pack sold to one (□ opens gear in the inspect window, its
  text cut off or not), an auction's lot (search, my lots, my bids) and the bank's item offered there; the
  panel's lines past twelve scroll with the window's text. An
  [OG] account's (`settings::qol::LOCKED`) is the game's list with no comparison. Nothing new goes to a
  server.
- **The bank as bags, with a filter** (Heirloom petition 3265; `bank.rs`, `bags::Grid`, `bags::Filter`): at
  Inventory Style Bags the bank's item page shows the pack and the bank as the item menu's grid does
  (`bags::draw_grid`: icons, counts, worn items framed, what cannot be worn washed red), by Bag Sort, two
  cells across and seven rows each where the lists are, the item's text between them. □ or the Filter
  button shows All, Equipment, Gems, Crafting or Consumables on both sides (the client's own reading of the
  records: worn, the game's Use, a server's craft mark or a gem's name). The d-pad crosses from one side to
  the other at the edge; ✕ sends the list's own 0x1254 by the item's place. With the mouse the item under
  the pointer on either side is the one described and, with Compare Gear on, compared with what wearing it
  would take off (Heirloom petition 3903: a bank's item as if it were in the pack, `compare::compare_other`),
  the panel at the foot of the text between the grids (`bank::COMPARE_ROOM`). Retail List keeps the game's
  lists.
- **The bank's pages** (Heirloom petition 3297; `bank.rs`, `bank::page_line`): with go-eqoa-server's account bank
  (`world.account_bank`) the bank list a client holds is a page of the account's bank, turned by the server's
  own "/bank next" and "/bank prev". On the bank's item page L1 and R1 (Page Up and Page Down) send those lines
  as the chat line sends them typed (0x000B), and at Bags the Page buttons under the bank's grid press them;
  the bank's side starts from its top again, the server's reply in the chat says which page it is. Refused
  while a move waits. Nothing new goes to a server: one without pages answers the line itself.
- **Item Slot Icons** (petitions 2926, 2928; `hudmenu`): each item quick slot holding an item shows the
  item's own icon (`VIClient::ItemIcon`, the middle of its ITEMICON.ESF banner, `hudmenu::ART_CROP`) where
  the game shows the slot's gem or potion, on the Utility Bars and in the carousel's stack; the mouse over
  a Utility Bars cell names what is on it ("Empty item slot" for none), as the equipment bar's cells are
  named. Extended > UI > HUD Extras' Item Slot Icons: Item (the default) or Slot (the game's). A server
  that turns the spell bars' additions off (`settings::qol::SPELL_BARS`) keeps the game's slot icons.
- **Bar Counts** (Heirloom petition 4928; `barcounts`): an item quick slot shows in its corner how many of
  its item the pack holds (every stack of the record; a potion, a ration, anything that stacks), and a
  weapon set whose main hand is a bow or a crossbow how much of its ammunition (arrows of kind 1, bolts of
  kind 2, never worn: `HasAmmoFor`'s count), on the Utility Bars, the stacked bars and the carousel. Extended
  > HUD > Action Bars' Bar Counts (Status Windows with a controller): On (the default) or Off; off where the
  server turns the spell bars' additions off.
- **Spell Cooldowns** (petition 2946; `hudmenu::Cooldowns`): an ability's icon on the bars (the stacked
  and PC bars, the carousel's list) darkened by its recast time left, a clock's hand sweeping it clear from
  twelve, and the seconds left in its middle ("12", "3m"): the server's lockout (0x00CD's milliseconds,
  `Msg00CD`) counted from when it came, gone at its end or the server's 0 (a 0 with more than a second
  of the kept lockout still to run is the previous lockout's, after a press that cast again as it came
  ready, and is passed over: petition 3012, `Cooldowns::came`). Extended > UI > HUD Extras, on
  by default; off, the game's lock badge alone. Off with `settings::qol::SPELL_BARS`.
- **Quieter sound** (Heirloom petition 3261, "the game's sound is loud even at the lowest setting";
  `options::volume_step`, `audio::set_master`): the Sound page's Fx and Music Volume go on under the
  game's lowest step (0.1) by 0.05, 0.02 and 0.01 before silence, and back up the same way (over 0.1 a
  step is the game's tenth, so a volume kept before steps as it did); Extended > Other > Sound's Master
  Volume (100%, the game's, down to 1% and off, finer near the bottom) scales the whole output after the
  mix, eased as Sound in Background's silence is, and is kept in `client.opt` only when turned down.
- **Hotkey Label Size %** (petition 2945): the PC bars' key names at 40-100% of the font (Extended > UI >
  Interface Size, PC), the most they are drawn at: each is fitted to its cell's width and top half
  (`hudmenu::shortcut_label`), written short ("C+S+1", "M4", "CAS1") before it would go under 40%.
- **HUD layouts** (petition 2947; `hudlayout`): `/hud save <name>` keeps the HUD as it is (every piece's
  place and size, and the interface's HUD Scale) under a name, `/hud load <name>`, `/hud delete <name>`,
  `/hud list`; Extended > UI > HUD Layout's Load HUD Layout steps through them and ✕ loads one, and its Save
  HUD Layout (Heirloom petition 3266, `hudlayout::save_picked`) keeps the HUD as a new "Layout N" or over a
  name stepped to, beside Move HUD and Reset HUD. 20 at most, one
  file an interface (`hud-profiles-pc.opt`, `hud-profiles.opt`), shared by every window and account (a
  full screen's layout and a half screen's for multiboxing).
- **Mouseover Casting** (petition 2960, PC): a heal or buff cast at a target (scope 1, `autocast::guess`),
  or a friend's utility spell (petition 3350, `autocast::friend_utility`: invisibility, illusions, cures;
  never a charm, a lull, a gate or a resurrection, and still never auto-cast) goes to the friend under the mouse (the pet, the group, their mercs: `Play::own_side`) without
  targeting it: 0x0032 names its own target, which go-eqoa-server casts at. Extended > Other > Combat:
  Off (the default), Mouseover First, Target First (the target when it is a friend). Off with
  `settings::qol::AUTO_CAST`.
- **Auto Loot** (petition 3008; `loot::AutoLoot`): Extended > Other > General, Off by default. A corpse
  opened takes its items one at a time with the window's own take (`LootOne`, the next once the server
  answered the last with 0x0019, or after 2 s without), past the NO TRADE ones, a Lore one held and what
  the pack has no room for; the window stays open on what is left, a corpse it emptied is closed. Never
  on the master looter's corpse (0x7E47). The key is the item's place once a corpse's keys are their
  places (go-eqoa-server's, which reads a take's key so), else its own. Off with `qol::AUTO_CAST`.
- **Attack With Abilities** (petition 3015; `Play::attack_with_ability`): Extended > Other > Combat, Off by
  default. An attack ability at a target (`play::starts_attack`: `autocast::guess`'s Attack, or a melee
  art by its name) sent at a hostile creature starts the auto-attack as the attack button does
  (`attack_press`) when the server's lockout for it (0x00CD) comes; held-button play then ends it with the
  target's death. Off with `qol::AUTO_CAST`.
- **Tracked quests** (petition 3013; `questtrack`): □ in the quest journal takes the selected quest off
  the quest tracker or puts it back (the server's tracker's quest at the journal's place, by its name);
  an untracked one is grey there. A character's own, one file for every window (`questtrack.opt`, as the
  auto slots'); a quest the journal drops (0x007D) leaves the set.
- **Loading tips** (a GM's petition 1778, 2026-11-12; `tips.rs`, `tips.txt`): one "Did you
  know" sentence, picked at random as each loading screen comes up (world entry, a logout's way back,
  a zone or world change, a coach, a gate, a rez), under its bar in the 4:3 frame's middle, never the
  last one again; one tip a player command, a client command or a feature, in `tips.txt` (built in,
  edited as text). Each tip is tagged (petition 1811): `all:` (the client's own features and the game's own
  commands) everywhere, `heirloom:` (the server's commands, NPCs, features) only when the shard last picked
  (`settings::home_shard`) is Heirloom's; the title screen shows one too under Play / Network Setup /
  Options, a new one every 8 s, by the same shard (none picked yet: `all` only). Extended > Other > General's Loading Tips, on by default.
- **A raid's windows** (a GM's petitions 1448 and 1451, 2026-11-10; `net::raid`,
  `raidplay.rs`, `rollwnd.rs`, `masterloot.rs`): on a server that offers them (go-eqoa-server's
  0x7E42; its answer 0x7E43 is always yes) the client is sent the raid's state (0x7E44: who leads,
  its helper, its main assist, its loot rule, whether it is in combat), each loot roll it is
  offered (0x7E45) and, as a master looter, whom it may give a corpse's items to (0x7E47); it sends
  a roll's choice (0x7E46) and the raid menu's commands (0x7E48). Every rule is the server's.
  **Marks**: in the raid list a gold crown by the leader's name, a blue cross by its helper's, a
  red diamond by its main assist's (on the group's bars too while the raid list is off).
  **Rolls**: a strip a roll at the frame's right between the minimap and the chat box (over the quest
  tracker's place, clear of the raid list's columns and the effects along the top), the oldest on
  top, three at once: the item's icon and name, Need, Greed and Pass under them (Need dimmed where
  the server says the player can neither wear nor use it), and its time on a bar, red in its last
  15 seconds. It is never in the way: the walk, the camera and every key of play go on; a click on
  a choice makes it; with R2 held (the chat box's
  history, where the walk goes on) right gives it the d-pad: left and right the choice, up and
  down the roll, ✕ makes it, △ or R2 let go hands the d-pad back; on a keyboard C held and the
  arrows and Enter, the same. A choice closes its strip at once; the server rolls 0-100 for a Need
  or a Greed and says every roll and the winner in raid chat. While R2 holds a strip, the item's
  description (its stats too) shows beside them. **Community > Group > Raid** in the start menu
  (after Leave, on the seventh bar, the last the menu shows without scrolling; the live game's
  Group menu, made again at every opening of the start menu, keeps it: petition 1460):
  in no raid, Invite (the target) and Raid Flag (everyone near, the server's `/raidaoe`); in one,
  Assist Main Assist and Leave Raid; the helper's Invite, Raid Flag and Kick (the target) too; the
  leader's Loot Rules (Free for All, Need Before Greed, Master Looter: the one in force marked
  with a star, all three dimmed and refused while the raid is in combat), Make Leader, Make Helper
  and Make Main Assist (the target) too. The group's own Disband is refused while the raid is in
  combat (a line says so), so its leader stays in it; and in a raid the client leads as the state
  says (the game sets its leader flag from the roster's first member alone and never clears it, so
  a leader who handed the lead on with `/raidleader` went on taking itself for one). **Master looter**: on a corpse the server
  makes the player the master looter of, the choice of an item opens a menu beside the corpse
  list instead of taking it: Take (the game's), Inspect (its whole description), Assign (one
  rectangle beside it listing the raid, ten at a time, up and down through the rest; ✕ or a
  click asks "Assign <item> to <name>?" in the game's Yes/No box) and Abandon (asks first, saying
  that anyone may then loot anything on the corpse). Every other corpse is the game's window. The
  raid's typed commands (`/raidinvite`, `/rsay`, `/raidloot` and the rest, `/help` lists them)
  are the server's: the client sends them on as typed, as it sends every command it does not
  know, and a quick chat line's (L2's, the game's own: a `/raidassist` there assists the main
  assist in a few presses; the macros press buttons and type nothing). On any other server none of
  it is drawn or sent.
- **The pet's effects under its bar** (the server owner's of 2026-11-09, "[a necromancer] is
  showing pets buffs as if on him, put the buff icons under the pet name plate";
  `hud::pet_effects_pieces`): CLIENT shows a pet's effects nowhere, so on a server
  that sends them (go-eqoa-server's 0x7E32/0x7E33: each effect's icon, time left and
  name, whenever they change) a row of their icons goes under the pet's bar, the
  player's own effects' strip at half its size, each gone as it runs out; a click on
  it targets the pet. The player's own effects window (channel 0x43) stays the
  player's own, on every client. Extended > UI's Pet Effects, on by default; off, or
  on a server that sends none, nothing is drawn, as on a PS2.
- **The group members' effects** (jibrish, 2026-11-22: "add very small / tiny icon versions for
  the buffs group members have"; `hud::member_effects_pieces`): CLIENT shows no one's effects but
  the player's own, so on a server that sends them (go-eqoa-server's 0x7EC0 offers, a u32 both
  ways; 0x7EC1: each other member's id as the roster names it and its effects' icons, whenever they
  change) each member's effects go as tiny icons (10 pixels of the 640x448 frame, on a translucent dark tile
  each, a pixel apart) into its bar's room right of its health and power gauges, nine to a row in two rows, past
  the poison and disease icons when it shows them; what does not fit is left out. Extended > UI >
  Group & Raid's Group Effects, on by default; off, or on a server that sends none, nothing is
  drawn, as on a PS2. A server that turns Pet Effects off (`qol::PET_EFFECTS`) turns this off too.
- **Your debuffs under the creatures' plates** (Heirloom petition 2997: "Debuffs cast on evil NPCs
  (combat) give an icon under their ID plate with remaining time on the debuff (so you know when to
  refresh)"; `play::debuff_marks`, `play::debuff_quads`): CLIENT's name plates carry a name alone, so
  on a server that sends them (go-eqoa-server's 0x7EC2 offers, a u32 both ways; 0x7EC3: each creature
  on the client's slots by its channel id, with the harmful effects the player, its pet or its mercs
  put on it, each its icon, whose, ms left (0 no end) and name, whenever they change) each such
  creature's plate gets a row of small icons under it (14 pixels of the 640x448 frame at the plates'
  size, on a translucent dark tile each, six to a row, centred), the plates `labels` keeps only, each
  with its time left at its foot while Buff Timers is on (`buffwnd::short_time`, yellow in its last
  minute), counted down between sets (`Session::npc_debuffs_left`). Drawn under the HUD after it, as
  the damage numbers. Extended > UI > Name Plates' Debuff Icons picks where (Heirloom petition 3020,
  Cucumber: "It should be moved to their target/con area to align with the group buffs"): Target
  Window, the default, draws the target's alone in the target box beside its con, as Group Effects'
  tiny icons sit on a member's bar (`hud::target_effects_pieces`: the same size, rows and room, the
  name and time left under the mouse, the times with Buff Timers); Name Plate under every creature's
  plate as above; Off, or on a server that sends none, nothing is drawn, as on a PS2 (a client.opt
  from before reads on as Target Window, off as Off). A server that turns Pet Effects off
  (`qol::PET_EFFECTS`) turns this off too.
- **Icons over creatures' heads** (the server owner's of 2026-12-19: a boss keeps its body under
  the rat potion, "put a rat icon over the boss' head"). From a server that offers them
  (go-eqoa-server's 0x7EA2, answered 1 always; 0x7EA3 the whole set, each creature's channel id, a
  kind and a DictID, `Session::npc_overhead_of`) a kept plate's creature gets the icon over its name,
  or over its quest mark (`play::head_icons`): 20 pixels high at the plates' size, an item's
  ITEMICON.ESF icon twice as wide, a spell's UI.CSF one square, at the plate's fade, drawn with the
  Debuff Icons under the HUD. A boss the Transmutive Potion hits carries the Mechanical Rat Tail's.
  CLIENT draws none, and a server that offers none sends none.
- **Icetomb sacrifices**. The Named King's target bar shows a Sacrifice icon with the total
  absorbed this pull. The dungeon HUD sends the count for the King's object ID on each viewer's
  connection. The icon and its gold number stay visible with Debuff Icons or Buff Timers off.
- **Number colours by what made them** (the server owner's of 2026-11-09, of a player's
  ask "to see/change colors of damage/procs/healing for player/pets similar to the way SS
  does": "we can add the number colors to extended menu"; `numcolor.rs`): CLIENT colours
  a floating number by its sign and by who made it, and a pet's hit reaches its owner as
  the owner's own, so on a server that says what made each (go-eqoa-server's tags: 0x7E38
  offers, 0x7E39 answers 1 while a row is not Default, then one byte after 0x00DB's body,
  `net::session::number_tag`) the player's own figures and its pet's are drawn in the
  colour chosen for their row: Your Damage (a swing, a spell or ability, a damage over
  time's tick, a damage shield), Your Procs, Your Heals (and a heal over time's tick), and
  the pet's three. Extended > Number Colors, each row Default (the game's own colour) or one
  of `numcolor::PALETTE`, every row Default by default; an untagged number, a number taken,
  a heal received and a server's patch's own colours (the reference server's S2) are the game's as ever.
- **Mercenaries** appears after Character on a server offering the roster menu. Left/right or L1/R1 browse three hires. The overview holds Stance, Movement and applicable Mode; Build holds tags, path information, pets, earned were forms, names and armor visibility. Spellbar and Gear reuse the mercenary spell and equipment windows. The disc supplies the frames, font, controls and model preview. Choices come from the server and use the same commands as `/merc`.
- **Mercenary Numbers** (jibrish, 2026-11-28: "a toggle to display mercenary damage and healing numbers
  on your screen or not"): Options > Game, under Damage Numbers, On by default. Off, the floating numbers
  mercenaries make are not drawn: the player's own mercs', by the tag's merc bit (the tags are asked for
  while it is off, whatever the colours), damage by those mercs' own pets, by the merc's and the pet's bits
  together (tag layout 3; its colour stays the pet's; a server of layout 2 tells it as the player's pet's,
  so it is drawn there), and another player's merc's heal on the player, by who made it.
  Only the drawing is skipped (`Play::damage_indication`): the DPS meter is the server's. The row is
  there only on a server that tells its mercenaries (go-eqoa-server's 0x7E5B, where `world.mercs` is on).
  Still drawn (jibrish: "the heals are fine"): a merc's own pet's heals (tagged as the player's pet's) and the
  ticks of another player's merc's heal over time (told as the player's own, untagged).
- **A DPS meter** (the server owner's of 2026-11-10, "lets add dps meters, will work solo,
  group, raid"; `dpsmeter.rs`): the game has none, so on a server that keeps one
  (go-eqoa-server's 0x7E3A offers, 0x7E3B answers 1 while the row is on, 0x7E3C is the
  fight, 0x7E3D a reset; `net::session::DpsMeter`) a panel on the HUD's right, under the
  quest tracker and above the chat box (out at a wide window's right, up a tall one's
  top), lists who in the player's group did how much damage and how fast: alone the
  player and its pet, in a group or a raid group every member, the most first, at most
  ten rows at once and the player's own always among them at its place (the server
  sends a raid's top 24), the wheel and a click on the rows stepping through the rest.
  A row is its place and name, its damage, its DPS (over the fight's length, the same
  for every row) and its share, over a bar as long as its damage against the top's in
  its class's colour, its pet's part dimmer, and under the player's own a row for its
  pet. The server counts what each player is told it did (its own and its pet's floating
  numbers of damage), and a fight ends ten seconds after the group's last; the panel
  keeps the last fight until the next, and Overall sums every fight since the login. A
  click or a tap on its title shows the other (Fight or Overall), on Reset clears it all;
  `/dps` (`/dps fight`, `overall`, `reset`, `on`, `off`) does the same from the
  keyboard. Extended > Combat: DPS Meter (off by default), DPS Meter Shows and Reset DPS
  Meter, for a controller. Off, or on a server that keeps none (the reference server, eqoa.live),
  nothing is drawn or asked, as on a PS2.
- **A faction tracker** (Heirloom petition 3216, Cucumber: "track one chosen faction on screen,
  outside the faction window"; `factiontrack.rs`): one faction's standing on the HUD, as a
  number (red below zero, blue above), the faction window's bar (from its middle, red to the
  left and blue to the right, darker toward the ends) or both. The faction is picked in the
  faction window (✕ on a faction shows its box, whose ✕ Track follows it and ✕ again on the one
  followed stops; a click on the box's ✕ too) or typed, `/track faction <name>` (a part of one
  name will do: the server's whole name for it is kept), `/track off`; it is kept by name for
  the character (`factiontrack.opt`, a line a character), so it is there at the next login,
  and picking one turns the tracker on. The game sends standings only while its window is open
  (0x0AC4, 0x07E2), so on a server that offers its own (go-eqoa-server's 0x7E86; 0x7E87 names
  the faction, "" none; 0x7E88 is its standing, at once and whenever a kill's, a quest's or a
  GM's change moves it) the panel follows it; the window's pages set it too. It sits in the
  quest tracker's column above the DPS meter (or the chat box), the quest tracker over it, and
  moves with Move HUD (Faction Tracker). Extended > UI > Faction Tracker: Faction Tracker (off
  by default) and Faction Tracker Shows (Number, Bar, Both). Off, with none picked, or on a
  server that offers none (a PS2's, world.vanilla_ui, an [OG] character), nothing is drawn or
  asked.
- **Automation limits** (go-eqoa-server's `world.automation_limits`, opcode 0x7EA4, `net::session::
  OP_AUTOMATION`; `settings::automation`): on a server that sets them, auto-cast uses only what the
  server calls a buff on the player alone, a buff on its pet or a recipe (`autocast::Limits`, by the spell's
  data there, not its words or `/autocast`'s kind), and a macro's Press To Toggle and
  Frequency are off, but for what a GM exempts the account from. Auto Target, Auto Loot and the player's
  settings are kept.
- **Auto-cast and auto targeting** (the server owner's of 2026-11-11, "lets add auto-cast to
  abilities to fire off cooldown/timer/buff gone/pet's die similar to the mercs, also auto
  targeting"; `autocast.rs`, `autoplay.rs`): an ability on a quick bar the player marks
  auto (a right click on its row, a long press on a touch screen, ○ or E held a second on
  it, or `/autocast`; a gold "A" in its icon's corner) is used by the client itself when it
  is off its timer (the server's lockout, 0x00CD) and its slot's condition holds: an attack
  in a fight (the attack held, or a hit given or taken in the last 10 s) at a living
  creature targeted within the ability's range; a buff when its effect (by name, channel
  0x43) is not on the player, or, once its length has been seen, 6 s before its end; a
  summoning with no pet; a heal below half health. An Alchemist's potion recipe casts
  on the Alchemist when ready, after other auto slots, while the pack or the existing
  stack has room. The usual toggle recognizes the recipe and keeps it per character.
  Auto-Cast Group Heals (Heirloom petition
  3915; on by default, a cleric's, a druid's or a shaman's alone): a heal cast at a target
  goes to the lowest of the player, its group (a merc in the group is one) and its own mercs
  below half health, in its range and without its effect on them (Group Effects), as a press
  at them would; a group heal fires for any of them; every other class's heals stay its
  own. The kind is guessed from the
  ability's scope and words and named with `/autocast <slot or name> attack|buff|pet|heal|off`.
  As the server's mercs choose: a heal, the pet, out of a fight the buffs, the attacks; one
  at a time, 1.5 s apart, never in a cast, dead, invisible, with a window up or short of
  power; a buff whose effect never shows (or a summoning with no pet after) is tried later
  and later and taken off auto after three. Auto Target (off by default, `/autotarget`):
  with no target or a dead one, the nearest creature that hit the player lately, else its
  pet or group, is targeted (0x0010), never a player, a pet or one that hit none of them;
  with Auto Target Swap (Heirloom petition 3921, off by default) a friendly target (a merc,
  a group member, a friendly NPC, the player) is left too, for the nearest creature that
  hit the player itself (one on the pet or the group alone leaves a healer on its friend).
  With Auto-Cast Take Turns (Heirloom petitions 4909/4910, off by default) the ready auto
  attacks take turns, the one sent longest ago first, so quick ones early on the bars do
  not keep a later one from firing; off, the first ready slot on the bars goes first.
  Each is what a press sends, so the server sees ordinary casts and targets and nothing
  new goes on the wire (any server, a PS2's too). The auto slots are kept per character
  (`autocast.opt`, by the ability's id); Extended > Combat: Auto-Cast (on: no slot is auto
  until marked), Auto-Cast Group Heals, Auto-Cast Take Turns, Auto Target and Auto Target Swap.
- **Weapon Swap Back** (a GM's of 2026-11-16, "I have 2 swords equipped / I hit button to
  switch to bow, I now have bow / I go and hit the same button again, and now its those same 2
  swords"; work board 1581; `gear::use_message`): with Extended > Other > Combat > Weapon Swap
  Back on (off by default), a weapon set used from the HUD sends 0x0022 with one more byte,
  `0x01`, and the server (go-eqoa-server's `gearswap.go`) puts back exactly the rows the set
  took off when the same set is used again while the hands are as it left them; bare hands
  sheathes and draws. The server moves rows, never copies them: one sold, banked or traded
  since is left out. An old server reads the set alone.
- **Auto Weapon Swap** (jibrish, 2026-12-07: "automatically equip a weapon of the type
  required by the ability, if its on one of their ... equipment hot bars"; `Play::use_skill_tail`):
  with Extended > Other > Combat > Auto Weapon Swap on (off by default), an ability used, by a
  press or by Auto-Cast (2026-12-08: "does not work on autocast", whose 0x0032 sent no byte),
  sends 0x0032 with one more byte after the target, `0x01`, and when the hands do not hold the weapon
  the ability needs, the server (go-eqoa-server's `gearauto.go`) takes up the first weapon set
  on the bar (set 1 to 4, then bare hands for an ability that wants empty hands) that holds it,
  as pressing that set does, and the ability goes on. Never an item that is in no set; with no
  set that fits, the ability is refused as before. The server changes sets a quarter second
  apart at most, a press's or an ability's. On a patch whose 0x0032 carries S2's record of the
  pad, the byte is not sent. An old server reads the ability alone.
- **Settings Transfer** (jibrish, 2026-12-07: "would it be possible to give players the option to import UI
  settings between clients / characters?", then "Build both"; `acctsettings`, `settings::transfer`,
  `acctplay`): Extended > Other > Settings Transfer takes a player's settings to another device or account,
  as a set: `EQS`, a version byte (1) and named entries, the whole raw deflate. It holds the Options window's
  settings (`GameOptions::to_card`, never the login or the home shard), the Extended rows as kept (not the
  server's `qol` mask) less each window's own lines and less every Graphics row (`transfer::GRAPHICS_KEYS`),
  both interfaces' HUD layouts, the account's `windows-pc`, `windows-controller`, `interface-pc` and `interface-controller`, the named
  HUD layouts and the keys, buttons and macros; never a window's place, the waypoints, the quest guide, the quick
  bars, the auto slots, a server list or a disc's file. Save to Account keeps it on a server that offers it
  (go-eqoa-server's 0x7EB8 at every world entry, `net::session::OP_ACCOUNT_SETTINGS`: up to 4 sets of 12,000
  bytes an account, by name) as `pc`, `pad` or `touch` (the device: a touch-first page or Android, else the
  interface played); Load from Account steps round the account's list ("PC - Dec 7") and loads at a second ✕;
  the three code rows (2026-12-08, `transfer::Kind`) each put one part of it on the clipboard as `EQOA:` and
  base64url (natively `clipboard`, in a page `window.eqoaCopyText`; Android has none): Copy Settings Code the
  options (`game`, `client`), no UI and no keys; Copy UI Code the UI alone (`interface`, the interface played as
  client.opt keeps it, then the HUD layouts, `windows-*`, `interface-*` and the named layouts); Copy Keybinds
  Code the keys, buttons and macros alone. Paste Settings Code reads any of them from the game's edit box; a
  code's `client` keeps the device's interface settings (`ClientOptions::with_interface`), so only a UI code
  changes the UI. Loaded,
  every entry is read by its own reader first (one that does not read is skipped), kept where its own path
  keeps it (the account's files and the window's), the graphics and the window's own lines staying the
  device's and the named layouts merged by name; everything is read again (the options' generation, the keys,
  `Play::options` with its volumes and camera) and the Options window's Triangle made what was loaded. A server
  that never offers it is asked nothing (Save and Load say "Not on this server"); a PS2 ignores the offer.
  Proof: `acctsettings`', `settings`' (`a_set_carries_the_settings_and_not_the_devices_own`,
  `the_graphics_keys_are_the_graphics_fields`), `options`' (`the_settings_transfer_rows`,
  `graphics_rows_are_the_transfers_graphics_keys`), `acctplay`'s and `net::session`'s unit tests, each with its
  control.
- **R2 Channel Switch** (the server owner's of 2026-11-18, "for switching chat channels hold r2 then dpad
  left/right can switch channels if players have that on"; `Play::chat_channel_step`): with Extended > UI >
  Chat > R2 Channel Switch on (off by default), R2 held (the chat box's history, mode 33) with the d-pad's
  left or right steps the channel plain text goes to, Say, Group (in a group), Shout, Guild (in a guild),
  round, as the quick chat's entries set it (0x000E, its "Chat Mode" line in the box); left and right then
  walk no item links. A loot roll's or a ready check's strip up keeps right as it was (the strip's). On a
  keyboard: C held and the arrows. Off, R2 is the game's.
- **A render scale and a sharp HUD**: Render Scale was taken out on 2026-12-08
  (the owner: too heavy; a kept `render_scale=` is read and ignored). It drew the whole picture, the world and everything over it, two or
  four times the window's size each way and averages it down, which smooths
  every edge, leaf and fence and changes nothing else (the game's texture
  levels go by distance, not by pixels), at the most the graphics card allows
  where the window is too large (Video's page says so); HUD Sharp (off unless
  chosen: the default is Nearest, the game's sampling, as Sharp costs more to
  draw: the user, 2026-10-28) draws the windows' and the HUD's art with every
  texel as wide as every other at any window size (Nearest makes some a pixel
  wider than others). The world's textures stay as
  the game filters them: a crisp filter for them was tried and taken out the
  same day (the user: "world textures cant render proper without smooth. so
  only use for UI, Text").
- **More ability bars**: the Extended page's Ability Bars adds a third and a
  fourth, five abilities each, on the HUD and in the spell book, on a server
  that keeps abilities past the game's ten slots. On a computer, Stacked Spell
  Bars draws every bar as a row above the chat box, in one column or in two
  columns of two (Spell Bar Layout), each slot a key of its own on the
  Controls page and the block moved wherever the player puts it (Move HUD);
  the item quick slots and the weapon sets stand beside them as Utility Bars,
  at the upper left in columns or below in rows (Utility Bar Layout), keyed
  and moved the same way. The d-pad and the arrows walk them as they lie: left
  and right along the bar, up and down to the bar above or below; with a
  controller the selection's name shows over them while the bar is lit (a
  player's petition 2457).
- **SOE's final toolbars**, on a server that keeps weapon sets (go-eqoa-server
  does): the item quick slots take two potions and two gems, and a fourth HUD
  menu holds four named weapon sets and bare hands, a set made by Prepare on a
  weapon and taken up from the HUD, as the live game had them at its end.
- **SOE's final mail**, on a server that offers it (go-eqoa-server's 0x7E0A;
  the reference server and eqoa.live keep the game's): a gram to several names, the ones
  unknown named in the box and the ones not delivered to named in red with
  why, the To line in the reader and its Reply All. When the offer says mail
  also goes to another server (its bit 2, answered), a name may begin with that
  server's mark as a tell's does, "v.Bob" or "s.Bob", in the To line and in
  Reply and Reply All; the live client drops the dot. On every server, as the
  live game had them: one Master Class at a time (a second refused in red),
  the destroy and sell boxes naming the item (selling loot still asks
  nothing), a closed petition's -8 saying it has been addressed, the inbox's
  rows going round, and the GMs' /rst_mastr, /rst_both, /rem_abil,
  /banktunar and /servdown. The live game's words they need are
  `livewords.rs`'s, put into every WORDS.TXT that lacks them.
- **SOE's final group search and auction stacks**, on a server that sends the
  live game's feature word (go-eqoa-server does; the reference server does not, and keeps
  the disc's): the Group menu's Search, Register and Unregister and `/lfg`,
  the window that lists the players looking for a group by race, class and
  level; a stack put up at the auction by the item, a bid for some of a lot or
  all of it, as the live game had them at its end. The auction search's equip
  types also have CRAFTING, the tradeskill gems (this client's own, on a server
  whose offer, 0x7E0B, has bit 2).
- **A group finder** (jibrish, 2026-12-27; `groupfinder.rs`, `groupfinderplay.rs`), on a server that offers it
  (go-eqoa-server's 0x7EDA/0x7EDB): an icon on the minimap's frame at its bottom left corner (edged as the minimap is; Extended > Map & Quests > Map > Group Finder Button hides it, `client.opt`'s `finder_button=off`), Community > Group Finder and `/lfg` alone
  (which opens on Look for group; `/lfg on` and `off` put the player on its list and take it off) open the
  groups looking for players (by level, lowest or highest first), the players looking for a group, and the player's own group's listing (three seats, each a
  role or any classes, the levels, a note). Auto join (on until turned off), on for both a group and a player, joins them unasked. The server keeps the lists and holds the note to its strictest word filter. A
  server that never offers it shows neither the icon nor the entry.
- **Chess** (jibrish, 2026-12-31; `chess.rs`, `chessplay.rs`), on a server that offers it (go-eqoa-server's 0x7EE4/0x7EE5):
  talking to a chess table opens its board: two players, 10 minutes a side, a bet each or none, ratings and a leaderboard;
  anyone else watches. The server sends the legal moves and keeps the clocks and the bets; the client draws and asks. The
  keys that open the chat line in play open one over the board. A server without tables shows none of it.
- **A guild list to apply from** (a player's request, ticket 7153; `guildfinder.rs`,
  `guildfinderplay.rs`), on a server that offers it (go-eqoa-server's 0x7E7C): Community > Guild >
  Guild List, or `/guilds`, shows the guilds taking applications, with their members, how many are
  on, their leader and message; ✕ on one applies or takes the application back. An officer's ○
  turns to the applicants (✕ accepts or declines) and □ sets the guild's message or takes it off
  the list. A PS2 does the same by typing `#guilds`, `#apply <guild>`, and officers `#applications`,
  `#gaccept`, `#gdecline` and `#guildad`.
- **Duels as the live game had them**, on a server that has them (its
  feature word, 0x07F5, with the duel bit: go-eqoa-server's; the reference server and
  eqoa.live have none): Community > Duel > Invite and Surrender, the live
  client's duel window (`VIWndDuel`: the invitation with its countdown, and
  the wager, the trade window's twin, tunar staked), and the opponent and its
  pet in reach as the live `TargetInRange` and `CycleTarget` allow (the user,
  2026-10-29: "port the duel window to vanilla too").
- **A server's own race by its own name**, on a server that has them
  (go-eqoa-server's custom races, each passing as a race of the game's on the
  wire; `racelabel.rs`): where the game shows a named character's race, the
  server's word for it (the user, 2026-11-07: "my race says ogre, but lets make
  it Hill Giant, Titan as MC"). Its camera and what it may wear stay the race it
  passes as.
- **A server's own worlds, built off the player's disc**, on a server that has them (go-eqoa-server's
  offer, 0x7E30; `serverworlds`, `net::serverworlds`; the owner's of 2026-11-08: "new world with a zone for
  each new race"): a world made of the disc's own zones where they stand on the disc, the Homelands where a
  server's races start. The server sends each zone's disc file, index and CRC and the file's CRC (0x7E31),
  never the zones; the client builds the same file off its own disc (the server's `Compose` in Rust, byte for
  byte), keeps it in the cache by its CRC (`worlds/`), and says which it holds. The world table answers past
  its own, the file opens deferred as a disc world does, the start menu's Location and the review's Starting
  City name the server's places. Another disc's zone is refused, and the server keeps that player on the
  disc's worlds. A page builds it too, in a worker into the browser's private storage (README "In a
  browser", `web::worlds`); one that cannot keep it does not take the offer, and a character of such a world
  starts in its city.
  **Which characters wait for them** (petition 1468, 2026-11-10): the server places a login by what the
  client holds when its character is played, so a character of a server's world played before the worlds are
  answered would start in its mainland city, for good. The server says which characters those are (0x7E54,
  `net::serverworlds::read_chars`, `Session::pick_needs_worlds`: the whole set, before the list and after
  every later character list), and `pregame::client` holds one it names until the worlds are answered
  (`pick_waits`, `held_pick`, a minute at most), natively as in a page; every other goes in at once. With a
  server that never says, a page holds every character and a native client none, as both did before (a page
  held every one for 10 to 36 s a login on eqoaclassic, nearly all of it the list's way there; natively a
  homeland character played early started in its city). A character that goes in before the worlds' list is
  in loses the rest of it with the lobby connection (the server empties that queue at the promotion): the
  session asks for the list again on the game connection (0x7E30 1 at `TYPE_CONNECT`, when the offer was
  taken and no list is being built), so the worlds are built while the game is played and the server can
  still send the player into them (its arena, a GM's move). The answer itself can fall in the same gap: one
  sent after the character was played and before the game connection opened went on a connection the server
  had already left (a page's kept worlds checked 60 ms after its pick: the session held none for the visit),
  so such an answer is told again on the game connection (`Session`'s `picked`, `worlds_retell`).
  A zone may be given **extras** (the list's version 2): the disc's art placed in it as actors of its own,
  each a ZoneActor after its room's own, the records of art the zone lacks copied in off the player's disc
  with every record they name (`serverworlds::extras`, the server's `internal/worlds/extras.go` byte for
  byte, in `compose_into`'s zone loop, the art read through its `Disc`, so a page builds them too); the
  Homelands' open edges are closed with ridges of rocks that way.
- **Armour on bodies made without it** (the user's of 2026-11-08, "Lay armour textures on", a
  prototype; `slotless`): a body with no texture slots (the kappa, brownie, pixie, fairy, minotaur,
  dryad, skeleton, fungusman, gargoyle and hill giant a server's races wear) shows the armour, robe and
  dye in its look, laid over its torso, arms, hands, legs and feet as they sit on a human: its triangles
  are carried onto HumanMale (HumanFemale for a female body) bone by bone, and take the slot and texture
  coordinates of what a human shows there in the same look. Heads, necks, wings and tails keep their
  own look, and so do the parts of a body's own model the user named (`slotless::KEPT`: the
  fungusman's bag and strap, and its fungus, "the fungus that protrudes"); a triangle skinned to the
  spine that runs along an arm to the elbow is the arm's (the fungusman's upper arms, which have no
  vertex of their own, take the human's sleeve). The skeleton, whose bones are too thin to carry
  armour, wears a human's armour itself (the user: "fit armor on skeletons like humans ... dont make
  the armor model formfitting"): it is built on HumanMale's skeleton, so HumanMale's own surfaces for
  each worn slot go on its bones, drawn from inside too (a hollow shell round thin bones: culled as a
  human's skin is, its far side was seen through), and its bones under them are hidden; where nothing
  is worn they stay bare. Its bones move as far from the camera as the human's do
  (`slotless::keep_shell_moving`): the disc rests a skeleton's skirt bones from 5, and a robe stood still
  there with the legs walking through it. Its helm goes on HumanMale's head node where its body names none (the 2002
  disc's skeleton, on the 2002 HumanMale's skeleton: `slotless::helm_node`), and sits so the skull
  stays inside it (the owner, 2026-11-09: "the skeleton helm has its head clipping out the back
  slightly"; `slotless::helm_fit`): that human's node carries none of the stretch SOE gave Frontiers'
  skeleton's own helm node (a FixScale of 1.1 across and front to back), so the back of the skull came
  out through every 2002 helm by 4 to 13.5 mm. Each skeleton a player may wear has its helm stretched
  about its node and moved front to back by a table measured off the meshes (`slotless::SEATS`, printed
  by `tests::measure_helm_fits`): the least change that holds every vertex of the skull half a
  millimetre inside each of the eight helms, in every pose (the skull rides the helm's node rigidly in
  every action); Frontiers' own skeleton needs none, the three its options offer (skulls a tenth larger)
  a few millimetres for their cheeks. The great skeletons a Skeleton player may choose are built on the
  troll's skeleton (its 43 nodes, every bind pose but the skull's top) and wear the troll's armour so
  (`slotless::SHELL_BODIES`); their helms, on their own node in Frontiers (SOE's FixScale 1.4, 1.2, 1.2)
  and on the 2002 HumanMale's in the 2002 art (whose skeleton the 2002 disc builds them on), take a few
  millimetres for their cheeks too (`SEATS`). A body whose texture slots name some of the five worn
  slots and not the others (2026-11-10, the owner: "some of the new playable races variant models dont
  support visual equipment yet": 79 of the 148 bodies the server's races may wear, every creature's with
  slots of its own, the froglok's, kerran's, aviak's, lizardman's, gnoll's, orc's, kobold's, ratman's and
  satyr's: a chest, bracers and legs, no gloves or boots) keeps its own slots as a PS2 dresses them and
  gains the ones it lacks as a slotless body does, over the triangles its own slots' entries do not draw
  (`slotless::lacking`, `bare_part`); a body with all five (every player race's) is dressed exactly as
  before (held to every CSprite on the disc). A NodeIDList naming one foot for both footstep slots (the
  ratman trickster's) is read with the other foot the node mirrored across the root.
  **Helms** on those bodies (the owner, the same day: "the helmets are not showing for many races"): no
  creature's body names a helm node in Frontiers (the 2002 disc's goblins and some of its orcs do, SOE's
  own seat: their node of the human's helm node's name, scaled 0.9 and 1.19), so a player's helm hung
  nowhere on 136 of them. Each family's bodies now hang it on that named node at the top of the head, or,
  where it is low on the head (the lizardman's skeleton, the gnolls' and minotaurs' too, the kobold's and
  the ratman's) or missing (the froglok's, kerran's, aviak's, kappa's, pixie's, fairy's and satyr's), on the
  head node moved to the top of it, stretched to the head (`slotless::HEAD_SEATS`, judged by eye: the head
  inside the helm as a human's is, a snout, beak or muzzle through the face, ears, horns and crests through
  the top). The fungusmen wear none (`HEADLESS`: their cap is their head; a helm hides under it or swallows
  the body). A body naming a helm node of its own (the fire-weaver orc's) keeps it; NPCs keep none.
  Players' characters only (a creature whose name colour is a player's, 2, and the pregame's figures):
  NPCs keep the look the PS2 gave them (the user: "Players only").
  `eqoa dress <body> <out.png> [set=N robe=R dye=RRGGBB ...]` draws a body in a look from four sides;
  `helm=N` with its helm (`helmfit=0` as the node alone seats it), `era=2002` in the 2002 disc's art,
  `frame=head` framed on the head, `helmseat=A,s,ox,oy,oz` (or `A,sx,sy,sz,ox,oy,oz`; `A` `named`,
  `head` or a node's number) a helm seat tried in place of the body's.
- **Weapons on a server's race whose body holds none** (petition 1278, a Gargoyle: "gargoyles dont show
  equiped weapons"; `racebody`): a CSprite whose header says `npc` 0 holds no items on a PS2 (`AttachItem`
  returns at once while `m_flags & 1` is clear), and the gargoyles' body (0xB4D2D132) is one, the only one
  of the bodies go-eqoa-server's races wear. A player's character drawn in a body one of the server's races
  wears (creation's list, 0x7E1F) holds its items as a race's body does: on the nodes its ASlotList names (the
  gargoyle's two hands), its shield, where the body names no node for one, on the off hand's hand; its hands
  take their weapons' types and projectiles (its swings stay its own two claw attacks). NPCs, forms and
  illusions keep the PS2's look, and every body that held items before holds them on the same nodes (held to
  every CSprite on the disc). The fairy's shield node (16), which its animations leave at its art's size while
  they draw both its hands' at 0.3 (the pixie's draw all three so), is given a FixScale of 0.3 for such a player
  (`racebody::SHIELD_FIX`): its shield was three and a third times the fairy's size. `eqoa dress <body> <out.png>
  main=ID off=ID shield=ID [race=1] [action=N]` draws what it holds.
- **Emotes on a server's own races** (the user's of 2026-11-08, "lets add emotes to the new playable races";
  `raceemote`): a wave, bow, point or cheer is an action every client looks up in the body's own play list
  (`PlayEmote` on the player's sprite, 0x0775 on another's), and eighteen of the bodies go-eqoa-server's races
  wear have none (the brownie's and the skeleton's have the human's own): `SetDefaultEntries` gives them the
  idle, so such a player's emote was its idle starting over, as it still is on a PS2. A player's character in
  one of them, on a server with races of its own, plays what a small table chosen by sight says
  (`raceemote::TABLE`): the human's emote carried onto the body's skeleton where it is built on the human's bone
  names (the body's own bone lengths, its tail and wings at rest), else its own nearest (the pixie's, fairy's
  and fungusman's). Another body a race's options offer a player (the ice giant's, a goblin king's, the faun's)
  plays its race's own body's (`raceemote::poses_of`: the body row's first step). The emote's entry itself is replaced, so a player's own emote and another player's are the
  same; NPCs and every other body keep the game's (held to every CSprite on the disc). The golems and the ratwere an
  illusion or a toy puts on a player (`raceemote::FORMS`) take the human's four as well, on any server of ours, told
  by its races' options: Slagbreath has them and no races of its own (petition 7201). `eqoa emotes <body>
  <out.png> [wave bow point cheer N human:N ...]` draws a body's emotes, or its actions, a row each. The fall
  and the landing the same way (2026-11-09, "Yes, borrow the human's"; `raceemote::grant_air`): of the table's
  bodies only the brownie's, dryad's, orc's and skeleton's have their own (every player race's body has), the
  rest stood in the air; on a server with jumps a player's character in one of them takes the human's fall
  (looping) and landing (once) carried onto it, or its own nearest (`AIR_OWN`: the pixie's, fairy's and
  fungusman's), in its own view and every other player's, a jump and a fall off a ledge alike; so does one in
  another body its race's options offer (the shadow gargoyle, a goblin king), by the body worn
  (`raceemote::race_of`, 2026-11-10: it was looked up as itself, not listed, and stood in the air). The swim too
  (2026-11-10, petition 1456: "gargs fly in the water instead of swim"; `raceemote::grant_swim`): a body in
  water plays its entry 12 (swimming) or 13 (treading), and of every body the races wear only the gargoyles' six,
  the Jal'Raeth's three, the pixie's and the fairy's have neither, so they played the idle (a gargoyle stood
  upright, its wings out, as if it flew; a Jal'Raeth sat cross-legged); a player's character in a gargoyle's or a
  Jal'Raeth's body on a server with races of its own takes the human's swim carried onto it (one clip, looping,
  for both; a gargoyle's wings held as its idle holds them, standing up off its back as it lies along the water),
  the pixie and the fairy keep their hover (`SWIM_NONE`: all they have flies, and the human's would not carry);
  `EQOA_SWIM` in a walk shot (`EQOA_BODY`).
- **The Wisp** (a race of go-eqoa-server's own, 31; the owner, 2026-11-09: "the armor will form like a human and also
  the weapons swing like humans. like when humans are invis, but the wisp is inside the helm"; `wisp`): a human's body
  of its sex, marked by a race option the server lays always (a texture row of one step, `wisp`, whose value is the
  will o' wisp's body, CHAR.ESF 0x8143DC70, no texture: an older client lays nothing). Drawn as its worn slots' triangles
  alone (where `ApplyLook` lays armour or a robe; no skin, face or hair), the wisp a head across on the helm's node
  inside any helm, hung with the held items and the helm (`play::attach`): the player's own, others', character select
  and the create pages. A PS2 shows a human in its armour. It casts no shadow (petition 1449, a GM: "people can
  tell its just an invisible human"; `wisp::is`): no blob shadow (its caster keeps its place in the queue and draws none,
  `shadows::Caster::casts`, so every other's is as it was), and nothing of it, its armour, what it holds, its helm, the
  wisp or its cape, in Sun Shadows' or Light Shadows' maps (`render::GpuModel::casts`, set on each of its puppet's
  models as they are made); the player's own by its entity, from its first frame. **The Jal'Raeth** (30): their three bodies wear a helm on
  the head node they name (`slotless::HEAD_HELMS`: they name no helm node), the human's chest, bracers and gloves
  carried onto their skeleton by bone names (`slotless::named_shell_of`: their hands and feet hang off the root, so
  the fit by limbs finds none; the human's chest node, which they lack, carried by its parent's, and the shell put
  outside their deeper chest and the knight's own plate, `slotless::wrap`), leggings and boots on their own crossed legs
  (`slotless::crossed_legs`: each leg read off the mesh, its triangles carried onto the human's leg of that side), a
  helm seated over their taller heads (`slotless::HEAD_SEATS`), a cape (`cape::worn_bones`: the hands their held items
  hang under), what they hold in their hands (`racebody::HAND_SEATS`: a node under each hand and the left forearm
  as the human's item nodes sit, in place of their own item nodes at the knee, where the knights' blade discs float),
  and the human's emotes on their upper body (`raceemote::TABLE`).
- **The Mermaid** (a race of go-eqoa-server's own, 32; a GM's petition 1620: "Add mermaid as a playable
  race ... It works functionally the same as the others"): the merfolk's four bodies (the merman, the mermaid and the
  two sirens of Odus, `racebody::MERFOLK`), one 24-node skeleton and a sea creature's play list (0, 12 swim, 13 tread,
  14, 34, 44 the swimming attack: no walk and no swing of its own). The player's own character treads water standing
  and swims moving, on land too (`seabody`: its walk's gait shown as the water's), so a swing plays its attack
  (`SetAnimation` turns an attack into 44 only while the body plays 12, 13 or 44); every other player sees the same
  from the server (byte 58, go-eqoa-server's `swimmerbody.go`). Their spine and arms have names of their own and run
  as the human's do, so they are given the human's names (`raceemote::MERFOLK_NAMES`): the human's emotes move their
  upper body, the human's chest, bracers and gloves are carried onto it (`slotless::named_shell_of`; the women's
  breasts and shells wrapped at 0.2, `slotless::wrap_reach`), no legs or boots on the tail. Their NodeIDList names one
  hand for both items and none for the shield: they hold their items in both hands and the shield on the left forearm
  (`racebody::HAND_SEATS`), and their helm sits on the head node (`slotless::HEAD_SEATS`). A PS2 draws a mermaid
  player's own character in its idle and its own swings as nothing.
- **Capes**, on a server that has them (go-eqoa-server's `world.capes`, the Heirloom Test
  Server's; the server owner, 2026-11-08: "lets add a new equip slot for heirloom server only.
  capes for all. there are many capes we can borrow from for various styles."; `cape`): the
  server offers them after the first character list (0x7E25) and this client answers at once;
  from then on a cape item comes as wear slot 28, worn in equip slot 22 (no retail table has
  either: a PS2, and this client on any other server, gets the item as a plain one and never
  the slot), the list's characters' capes by server id (0x7E27) and the capes of the players
  seen by entity id (0x7E26), each the whole set. The item menu equips one as any wearable
  (`inventory::can_wear_in`, `infotext`: Slot: Cape). The art is the disc's own capes
  (`cape::STYLES`, by the style the server's item names): the silver knight's (0xD1300BD3),
  Magnus Jaeger's (0xCE1B8083), the Dawn Maiden's (0xD7540FDA) and Dread's (0xDC3B3450),
  alone or with its fur mantle, each its body's cape materials cut out, and drawn in the
  item's colour when it has one. Every player race's body is built on one of two skeletons
  (forty nodes or forty-three, the same bone for bone across the races); a cape goes on the
  one it was made on as it is, on the other bone for bone by role, and on a server's races'
  bodies by their parts (spine by height, head, arms from the hands, legs from the thighs), so
  a cape whose corners ride the arms folds with them; wider and further back on a broader
  body. A goblin (race 13's own body and every one its options offer, `cape::CROUCHED`; the
  owner, 2026-11-10: "on goblins they are too big") is bound standing and rests in a crouch,
  its shoulders at 0.70 of their bind height, so a cape sized on its bind pose hung to the
  ground: its cape is sized as it stands, its height by that share (`cape::standing`), and across by its shoulders'
  joints, not by what it wears over them (`cape::shouldered`; the owner, 2026-11-10, of a player in the goblin
  chieftain's body: "it isnt sitting well": the chieftain's spiked harness, skinned to its chest, measured its torso
  past its shoulders, and its cape went on two and a half times a goblin's width and depth, standing out from its
  back like a board; the mystic's pads a little), every other body's exactly as before. It names the wearer's nodes in its bind pose and is drawn on the body's own palette,
  swaying with the robe-tail bones every player skeleton's walk swings. Players' characters
  only, in the world, on the player and at character select (the bodies a list's capes are
  cut from read out of CHAR.ESF there, `res::Res::want_bodies`); bodies with wings (the
  pixie's, the fairy's, the gargoyle's) wear none. With none worn nothing is made or drawn.
  `eqoa dress <body> <out.png> cape=N [capecolor=RRGGBB]` draws one; `EQOA_CAPE_DEBUG=1`
  says how a cape was fitted.
- **A pack and a bank past CLIENT's 40**, on a server that has them (go-eqoa-server's `world.pack_slots`,
  `world.bank_slots`, the Heirloom Test Server's 100 each; the server owner, 2026-11-09: "lets increase inventory and
  bank space to 100"; `net::session::OP_ITEM_LISTS`, `inventory::pack_cap`, `bank_cap`): CLIENT's `VIItemList` is 40
  records and no more (`ItemInternal[40]`, `AddItem(.., 40)` everywhere; `Read` takes a dump's count with no check),
  so the server offers more after the first character list (0x7E29: 1, the pack's, the bank's) and this client answers
  at once with what it holds of each (the offer's, at most 255: the server names a record by a byte); before every
  MemoryDump the server says the sizes in force (0x7E2A), which the lists fill to (`add_item`'s capacity at every
  site: loot, a purchase, a trade's copy, a catch, a craft's copy, the bank's 0x1251, the stat preview) and every
  window shows: the item menu's four tabs (the definitions' 40 each, or the pack's), the bank's two lists, the
  merchant's selling list (its wares stay a merchant's 40), the trade's, the corpse window's, the forge's, the
  auction's bank list (its `Init(80)`, or the bank's) and the experiment's components, each scrolling as the game's
  lists do. Worn items count among the pack's, as among CLIENT's 40. A server that never says, a shard switched to,
  and a PS2 keep 40 of each; the server sends a PS2 the first 40 (worn first) and keeps the rest for the character.
- **A server's race's own customisation**, on a server that sends it (the user, 2026-11-08: "lets add char
  customization to the new races, if any other faces and hair add them, but if not add color swaps";
  go-eqoa-server's offer, 0x7E22, the options, 0x7E23, and the looks chosen, 0x7E24; `net::raceopts`,
  `raceopts.rs`, `render::recolor`): a creature's body has none of the text slots the retail look's rows dress,
  so the server lists what each race's body does have, read off the disc by sight: other bodies of the same
  creature (the giants' kinds, the goblins' tribes, the aviaks' birds, the kerrans' coats, ...), a player race's
  face or hair on a head that already wears one (the satyr's, the brownie's), and parts a colour is laid on (the
  fungusman's skin, cap, growths and bag; wings, dresses, a minotaur's hide and horns; a giant's tone). The
  appearance page shows those rows in place of face and hair for such a race (each its word and the step's name,
  stepped left and right on the live model, the whole body framed; more than four scroll), and Create sends the
  steps after 0x002B's own fields (none for a race with none: 0x002B is the game's bytes). A body chosen is the
  character's model, which every client draws, a PS2 too, at its size against the race's own (the entity
  channel's scale); a colour or a face is told to clients that asked, by character name, and drawn only on the
  body it was chosen on: a part is the triangles of some palette entries within some rectangles of the texture,
  and a colour a copy of the part's texture recoloured (HSL: a dye over its own shading, or a tone that shifts its
  own colours) under a name of its own, so the rest of the body and every creature sharing the texture keep
  theirs. The first step of every row is the body as it is, byte for byte; NPCs, bodies with slots, the retail
  races and a server that sends nothing are drawn as before. `eqoa dress <body> <out.png> opts=R:a,b,c`
  (`$EQOA_RACE_OPTIONS`, a file of 0x7E23's body) draws a race in its steps.
- **The game's ten races' skin shades**, on a server that sends them (the server owner, 2026-11-11: "humans, ogres,
  gnomes, elfs, etc. can have dark skin like erudites, erudites can have light skin like humans"; go-eqoa-server's
  `world.skin_shades`, the same messages as a server's race's options): this client answers the offer 2 (a game
  race's rows shown under the four; a server sends a game race's rows only to such a client), and the appearance
  page and select's Customize Character show a Skin row under face and hair (scrolling, as more than four rows
  do), Create sending its step after 0x002B's fields and Customize's Accept after 0x002A's five ints. A shade is a
  colour (`render::recolor::SKIN`, mode 3: an absolute hue, saturation and lightness) laid by `raceopts::dress` on
  the first layer of each of the body's skin entries only where that layer holds the body's own skin texture or a
  face (`vi::cust::is_face`): the disc's bodies keep their skin on a layer under the armour's (two-layer limbs, which
  `SetArmorSlot` never touches) or on a single-layer limb an armour's texture replaces (then left alone), and an
  erudite's or a barbarian's skin is the human's times a layer colour, which the shade makes white. Each skin
  texture's own skin (its texels' mean hue and saturation, median lightness: `SkinRef`) is moved to the shade's,
  texel by texel as far as it is skin (an eye's white, an iris, a troll's brown creases keep their colour), its
  lightness by a curve that keeps black and white, every mip level from the base's skin; so a human's and an
  erudite's skin come out the same colour in the same shade. None in the 2002 art (its bodies lay their entries out
  otherwise). A PS2, an older client and a server that sends none draw the race's own skin.
- **An NPC's body in a server's tint**, on a server that names one (the server owner, 2026-11-10: Yhafiran, "the
  black and green oriental dragon", wears the disc's only green oriental dragon, 0xB5C8A651, the Plane of Disease
  twins' body, and "vanilla draws Yhafiran tinted toward black and green"; go-eqoa-server's table `npctint`, its
  offer 0x7E3E, this client's answer 0x7E3F and the set 0x7E40; `net::npctint`, `npctint.rs`): the server names a
  colour 0xRRGGBBAA for an NPC name, the whole set at once after the answer and again when a GM changes it, and every
  creature whose channel name keys the same (trimmed, any case, a trailing $ off, as the server keys a name), a
  player's character never, is built with each layer colour of its body times the tint's red, green and blue (as much
  of it as its alpha says): the colour the strip programs modulate each texel by, where a live look's dye goes, so the
  light, the time of day and the fog fall on it as on any body. Every spawn of the name, a respawn under a new id and
  its corpse alike; its held items and helm keep their colours; a tint that comes, changes or goes makes it anew
  (`play::apply`). No tint, a white one or alpha 0 draws the body byte for byte as before, and so does every server
  that sends none; a PS2 draws the green dragon. `eqoa shot <file> <model> <out.png> [camera] tint=RRGGBBAA` (and
  `eqoa view ... tint=`) draws a model in one: Yhafiran's 0x2A7333FF (red 0.16, green 0.45, blue 0.20).
- **A monster's name and level on Q**, on a server that offers it (a GM's petition 1459, 2026-11-10:
  "press the mob information button on monster (Q by default on keyboard). This should ONLY show the monsters name
  and level, nothing else"; go-eqoa-server's `world.mob_info`, its offer 0x7E4C, this client's answer 0x7E4D and its
  answer to a talk 0x7E4E; `Play::mob_info_shown`): Q (□) on a monster sends the game's talk (0x0004) as ever, and
  when the server answers that the monster has nothing to say (or stands out of the talk's reach), its name and the
  server's level are drawn in the target's details box as CLIENT's `DrawTargetInfo` draws a pet's (the name, then word
  503 and the level), for `MOB_INFO_MS` (3 s) from the answer however short the press (a tap is let go before the
  answer comes; the petition asks for a press) and as long as the press is held, as a player's details are; a click
  is a tap. Another press of □ or Q, a change of target, a menu or the map opened, or the monster's death or leaving
  view closes it sooner. A monster that talks still talks, any other server is as before, and a PS2 on the same server
  is shown the two lines in a dialogue box.
- **A creature's details and loot chart on a right click**, on a server that offers it (Heirloom petition 3163,
  2026-11-26: "view a mob's loot chart: right-click a mob to view its details like stats and loot table", the
  maintainer approved; go-eqoa-server's `world.mob_details`, its offer 0x7E86, this client's ask 0x7E87 and the answer
  0x7E88, `net::mobdetails`): a right click on a monster (no player, pet, townsperson or corpse;
  `Play::mob_details_click`) targets it, asks, and opens `mobwnd`'s window at the top middle in the item links' band:
  the name and its x, the level, class, con and hit points, and what its corpse can hold grouped by where it comes
  from (what it carries, its loot tables, its region's categories, quest items), each with its chance a kill as the
  server read it off its loot model, in words (every kill; common from 25%, uncommon from 5%, rare below) and the
  percent. The wheel scrolls it; its x, Escape or △ close it (before the item links' windows). Anywhere else, or on
  any other server, a right click is what it was (a talk, a corpse opened).
- **A target's level in the target box**, on a server that offers it (Live petition 5130, a player's, "Would it be
  possible to con an enemy to see what level it is?", the owner 2026-11-15: "yes lets allow"; go-eqoa-server's
  `world.con_level`, its offer 0x7E70, layout 1, answered with nothing): "Level" (word 503) and the target's level,
  the entity channel's (byte 140, the level its con colour is of), drawn on the "Target" heading's line, ending where
  the name's bar under it ends (`hud::draw_target`, `Play::target_level`). Extended > UI > Name Plates' Target Level, setting
  `target_level`, on by default; off, or on any other server, the game's box. A PS2 on the same server types `/t con`
  for the server's line "<name> is level N.".
- **Inspect**, on a server that offers it (Heirloom petition 4854: see another player's gear; go-eqoa-server's offer
  0x7ECA, the ask 0x7ECB with the target's id, the answer 0x7ECC: the id, a status, the player's name and each worn
  item's slot, item-link id and name; `net::session::read_inspect_gear`, `Session::inspect`): `/inspect` asks for the
  target's worn gear where the server offered it and Item Links are in force; the server judges whom (a player in
  sight, not a hidden GM, in reach), and the answer is chat lines, the name and then an item a line, each item's name
  an item link (`Play::inspect_gear`), a click opening it as any link.
- **Item links in chat**, on a server that offers them (a GM's petition 1463, 2026-11-10: "In other games,
  like EQ1, you can shift click an item and if your chat is open it puts a link to that item. If people click it, they
  can view the items stats, name, icon"; go-eqoa-server's offer 0x7E4F (both ways: this client's answer is Extended >
  Chat > Item Links), a typed line with links 0x7E50, a relayed line with links 0x7E51, a link asked for 0x7E52 and its
  record 0x7E53; `net::itemlink`, `itemlink.rs`, `linkplay.rs`): the item menu's Link Item (after Inspect, every tab),
  a Shift+click on an item there or on either list of the bank's item page, closes the window and opens the chat line
  with the item's name in it at the caret, drawn in the links' purple and kept one unit (`editbox::TextLink`: the
  caret steps over it, typing never lands inside it, Backspace at its end takes it whole), at most four a line and
  the names counted in its 127; a line given up with a link in it is kept until it is sent or emptied (a plain open
  and the next link bring it back). It goes as 0x7E50 in place of its retail message (0x000B, a shout's 0x0C01 2,
  the guild's 0x0578 12; a slash command's own word off, its links counted from what is sent; a command such as /bug
  goes plain), each link its record's list and key, and the server makes a snapshot of the record as the player holds
  it. A line the server relays with links comes as 0x7E51, the retail message whole after the links' places, read as
  that message always is (`Event::ChatLinks`, then the line's own event); the chat box keeps each link's place through
  its wrap (`chat::RowLink`) and draws it purple, a click on one (`chat::Let::Link`) opens it, and with the history
  held (R2, or C: mode 33) left walks up through the links (the view following), right back down, ✕ or Enter opens the
  lit one, and the history let go forgets the walk; the wheel scrolls the history wherever the pointer is while it is
  held. A link opened asks for its record once (`itemlink::Links`): at most two windows at the top middle, in the band
  between the gauges and the minimap (wider than 4:3, widened by what the window shows beyond each side), a third
  replacing the oldest, each the item's icon, name and `infotext`'s `link_item` lines (Inspect's, the stat bonuses as
  many to a row as fit, cut over the chat box), and its own x; Escape or △ close the newest. A text longer than its
  window ends in "Page 1/2": a click on that, the wheel or a drag over the window, or □ turns the page, □ whenever such
  a window is up (`Play::link_page_key`, Live petition 7930). Item Links off (or any other server): no Link Item, no
  links drawn or opened, and the server, told so, sends the plain names a PS2 is sent.
  `EQOA_MOUSE`'s `linkclick [k]` clicks the newest link drawn, or the kth before it.
- **The combat record**, on a server that keeps one (go-eqoa-server's offer, 0x7E20,
  and its record, 0x7E21; the reference server and eqoa.live have none, and show no entry): the
  start menu's Character > Combat Record, the client's own window (`record.rs`,
  `recordplay.rs`; the user, 2026-11-07: "lets add a combat record for pvp and duels to
  the menu for players, has lifetime kills, deaths, etc."): the character's lifetime
  PvP (kills, deaths, assists, the kill streak and the best, the best, last kill and
  last death) and duels (won, lost, surrendered, drawn, the tunar its wagers won and
  lost), asked for as it opens and drawn as the server words it, under a title bar as
  the game's windows are; Triangle goes back. The server's `/record` and the info
  window's lines are every client's.
- **More NPCs and players in view, and farther**: the Extended page's NPC/PC
  Display, the game's 24 up to 204, on a server that offers more
  (go-eqoa-server does; the reference server and eqoa.live keep the game's 24), and
  NPC/PC Distance, the game's 100 up to 1000: characters drawn that far
  on any server, and sent from that far by one that offers it.
- **Names from farther**: Characters' Name Distance, the game's 22 up to 200;
  zoomed out past the game's camera the names shrink together, to half their
  size at the farthest. Overlapping Names: Hide, the game's rule (a name whose
  plate meets a nearer one's is not drawn, so a crowd shows a few), or Show,
  every name, the nearest over the rest.
- **The GM's trigger names**, on a server that names its triggers
  (go-eqoa-server does; the user's "let vanilla show the name of the
  trigger", 2026-10-28): a GM's TEST menu shows each TRIGGER line's name
  (greyed out when the trigger is switched off, a * after it while it runs)
  where the game shows eight lines all called TRIGGER; on a server that lists
  them all (go-eqoa-server since 2026-11-09, the user's "can we add the
  triggers to client menu also in gm menus"), the TRIGGER menu is a line a
  trigger that is on, its number before its name, scrolled seven at a time as
  the game's longer menus are, each line firing its own trigger.
- **Dyes**, on a server that sends SOE's live game's look (go-eqoa-server does;
  the user's "lets use new state channel for eqoaclassic, but also have legacy
  support so [the reference server] runs", 2026-10-29): the live game's state channel and
  character list carry a colour for each armour slot, held item and the robe
  where the Frontiers disc's carry one of its 15 tints, and each armour slot,
  the robe and the helm are drawn in theirs as the live client drew them on
  this disc's art (the colour in the tint's place; it had ArmorGroups this
  disc lacks). An undyed slot comes in its tint's colour and looks as it
  always has; a server that never offers the look (the reference server, eqoa.live) is
  read as the disc's.
- **Ornate plate and trim dyes**, on go-eqoa-server (the owner, 2026-11-13):
  this client answers the live look's offer with bit 2 (`LIVE_LOOK_ARMOR`),
  and a server that grants it (the look in force's third u32) has it draw
  armour set 9, the ornate gold-and-steel plate CHAR.ESF holds under the plain
  plate's DictIDs (registered under the reference server's S2's five ids, `s2::ORNATE_RECORDS`,
  wearing set 4's helm), with no patch (`s2::set_server_armor`, `Rules::cust_with`);
  and read six trim colours after the live channel (225 bytes) and record (95):
  the trim of every armour piece, robe and helm whose art has one
  (`vi::cust::TRIMMED`, 51 textures: the plate's gold, cloth's yellow bands,
  leather's studded bands, chain's and scale's leather, banded's steel plates,
  ...; each texture's texels by its own rule, `render::trimart`, read off the
  disc's art by eye, crisp and cleaned of specks (`Trim::mask`, 2026-11-14: "a
  bit of color smear not kept in the main trim areas"), 2026-11-13: "armor trim for cloth isnt showing, also make
  sure leather, chain, etc. all sets can be trimmed") is drawn in its colour
  (`render::recolor::trimmed`: the piece's colour baked into a copy of its
  texture, `MUL`, its trim in the colour's hue at the trim's own brightness,
  `TRIM`, the layer white); a robe's top takes the chest's trim, its skirt the
  legs', the helm the helm's (`slotless::helm_trim`); the 2002 art (F9) the
  plate's gold alone. With no trim colour a piece is drawn exactly as before.
  `eqoa dress <body> <out.png> set=9 dye=RRGGBB trim=RRGGBB helm=N`.
- **Bug reports with F3**, on a server that takes them (go-eqoa-server's
  0x7E0E; the reference server and eqoa.live make no offer, and F3 does nothing there):
  Support's request form, the game's own, opened from the world on Bug Report
  with its topics open; with each petition this client files (the form, or a
  typed `/bug` or `#bug`), a note of its own first (0x7E0F, `bugnote.rs`: its
  build, the platform and graphics adapter, the frame rate, where it shows the
  player and its target), which the server keeps for the GMs beside the
  server's own view. The user, 2026-11-05: "we can add something to the
  webclient". Support's request form and its reply hold as long a text as
  the server says it takes (the offer's second u32: go-eqoa-server's 2,047
  characters, a PS2's form 511; petition 1300, 2026-11-08), sent in DRDP's
  pieces, which that server puts back together. A typed `/feature` (petition
  1841, the owner's "add feature req") opens the same form with Bug Report's
  Feature Request topic already picked (`cs::FEATURE_REQUEST`, go-eqoa-server's
  subcategory 100, the last of the server's list, so any client can pick it),
  the words in its text; a server whose list lacks it leaves the topics open,
  and a server that made no offer is sent the line as typed (its `#feature`
  the same, the note first).
- **Hide UI** (H): everything drawn over the world hidden until H again or a
  window opens.
- **Dungeon introductions** play on first entry to an instance with an authored camera path. The server holds combat for players still loading or watching. Escape, Start, Triangle and the on-screen Skip control end your own tour. Use `/scenemark` to capture a camera position and look point for the server’s Cutscene Studio.
- **Heirloom Christmas event** — The named king has a new surprise
- **Freecam** (F2, or `/freecam`; the server owner's of 2026-12-08, for videos
  and screenshots; `freecam`): the camera leaves the character and
  flies on its own within 28 of the head in every direction (it clears
  Freeport's walls by 4 to 5 bodies), never through a wall; the character
  stands where it is, the server hears nothing of it, and an attack on the
  character lands as ever. A notice at the top says how to leave it, which H
  hides; a death, a world entry or the body moved out of reach ends it.
- **First Person Body** (Extended > Gameplay > Camera, off by default; Heirloom
  ticket 4021, "see your arms and weapons in first person ... look down and see
  your lower body"; `play::fp_body_geometry`, `play::fp_body_eye`): in first
  person the player's own body is drawn without its head (every triangle on
  the head node or under it, and the neck's above the head's joint), with only
  what its hands hold attached, its cape and own plate hidden; the eye moves to
  that body's face (ahead along its heading and to its height) and a little
  further ahead as it looks down. A body that holds no items (a form) or whose
  face is far from the game's eye (an illusion of another size) keeps the
  game's first person, as do Freecam's view, the start menu's framing, the
  manual camera and death. Off, nothing changes; the server hears nothing of it.
- **Move HUD** (the server owner's of 2026-11-11, "lets add click to drag HUD
  UI elements and also reset button"; `hudlayout`): Extended > HUD Layout's
  Move HUD, or `/hud`, outlines every HUD piece drawn (the frame with the
  compass and gauges, the group or raid, the pet, the target, the minimap, the
  quest tracker, the DPS meter, the faction tracker, the effects, the chat box, the breath gauge,
  the quick bars, the mail icon) once the menu is left, with a bar at the top (Lock, Reset);
  the mouse's left button or a finger drags a piece. Locked, every click on
  the HUD is the game's as ever. A piece is kept per window (`hud.opt`) and per account (see Options per account) as a
  distance from the screen's side nearest it (left, middle, right; top,
  middle, bottom, by thirds) and drawn on the screen whatever its size
  (`Ui::shift`; nothing moved, every quad as before). Reset HUD (the row, the
  bar, `/hud reset`) puts them back. Proof: `hudlayout`'s unit tests (place,
  clamp, the file, drag and reset, `/hud`, each with a control), the Extended
  page's, and playshots on go-eqoa-server (`EQOA_MOUSE`'s `hud press|move|
  release`) and a window on Xvfb driven by xdotool.
- **Options per account** (a GM's petition 1621, 2026-11-11, "account bound, not just character
  bound"; `settings::set_account`): from a login the Options window's settings, the Extended rows and the HUD's
  layout are read from and kept in the account's files (`acct_<server>+<login>.{game,client,hud}.opt`, a page's
  `eqoa.acct_...`), the window's own written beside them; the account's first login makes them from the window's
  set kept most recently (a page: this window's). The keys, buttons and macros stay the computer's; the saved login,
  home shard, Controller Focus, waypoints and the window's place stay the window's; quick bars, auto slots and the
  quest guide's record a character's. **Since 2026-12-21 each character keeps its own of these** (the server owner:
  "give each character its own settings file"; two windows on one account wrote one file, and the one still in the PC
  interface put it back over the Controller the other had chosen; `settings::set_character`, called as the world is
  entered): the options, the Extended rows with the interface played, both interfaces' HUD layouts, windows and
  profiles, in `acct_<server>+<login>+<id>-<name>.*.opt`. A character with none starts from the one last played in
  the window, else the account's; the title and character select look as that window's last character left them
  (`character.opt`, window n's `character-<n>.opt`). The shared shortcuts and the characters' order stay the
  account's. Save Changes' question carries "Options now save for this character only." until a Yes
  (`character-notice.opt`). Proof: `settings`' unit tests, each with its control.
- **Characters in the player's order** (Heirloom ticket 3622, approved by the server owner 2026-12-08: "move your
  characters up and down in the character selection list"; `charorder`, `pregame/client/select.rs`): the
  highlighted character moves a place up or down by Shift+Up/Down, L1/R1, the arrows at its bar's right end (the
  list's scroll bar caps) or the legend's Move glyphs (L1 R1 on the Controller interface, Shift and the arrows on
  the PC's). Kept for the account and the shard (`acct_<server>+<login>.charorder.opt`, a line a shard, by the
  characters' server ids); a list comes in that order, a new character after the ordered ones in the server's order,
  one no longer listed left out. Nothing until a move: the server's order. Nothing new on the wire: playing, deleting
  and customising go by the server id. Not in Settings Transfer's set (a code can go to another account). Proof:
  `charorder`'s, `select`'s and `client`'s unit tests, each with its control; end to end on go-eqoa-server.
- **Class Mastery's cursor kept** (a GM's petition 1622): after a buy or a switch the lists are made
  again (`SelectCategory`, which put the cursor on the first line) keeping each list's line and scroll, and the next
  rank of a bought rank's chain put in its place and selected (`ClassMastery::refresh_kept`; nothing new on the wire;
  the game's order otherwise). Proof: `classmastery`'s unit test, the game's refresh its control.
- **A description read whole** (a player's petition 2107, approved 2026-11-15): a spell book
  description longer than its four rows, or a merchant's item whose text or description is cut off, ends the box's
  last row in □ (wrapped short of it); □, the keyboard's Q, or a click or a tap on the box opens it in the item
  menu's `VIWndInspect`, the game's own (`itemmenu::Inspect`: the ability's name and description, the item's
  `Info::inspect_item`), the arrows, the wheel and a finger scrolling it, △ or a click off it closing it. One that
  fits is drawn as the game draws it. The inventory's items had the game's Inspect already. An ability's
  description is read into CLIENT's 256 bytes (`dump::read_ability`: 127 characters), so a server's longer text
  never reaches the window; an item's into 512. Proof: `spellbook`'s
  and `merchant`'s `a_cut_off_description_opens_whole` (every word drawn in the window; a description that fits
  the control).
- **Ignore Shouts kept** until Restore Shouts, across logins (the game keeps
  none, and a server forgets it at the next login).
- **Several windows at once** (multiboxing): each window reads its own
  controller, the first window the first controller, the second the next, in
  front or not; the Extended page's Controller Focus picks another (windows
  that pick the same one are all driven by it), or follows the window in
  front. On Windows the Xbox controllers and the DualShock 4 and DualSense
  alike reach a window behind another.
- **Each window where it was**: natively a window opens with the size, place,
  monitor and maximized or full-screen state (F11, Alt+Enter or Video's Display) it last had, each of
  several windows its own.
- **Full screen in a browser, and the page as an app**: Start puts the page full
  screen (a phone's or a tablet's in any browser that lets a page, iOS's none, and again
  at a touch once it is left; a computer's in a Chromium-based browser, which keeps Escape the
  game's; not while multiboxing), and F11 stays the browser's own, to a window and
  back. The page installs as an app (the card's button, or the browser's menu; on an
  iPhone, whose browsers let no page go full screen, Add to Home Screen), started full
  screen with none of the browser round it.
- **The 2002 art** (F9, or the Extended page's Art): the game drawn as
  EverQuest Online Adventures looked before Frontiers, out of the player's own
  USA disc of 2002 (SLUS-20470) beside the Frontiers one: every race's body,
  face, hair, armour, helms and robes, the creatures that disc has, Tunaria's
  lighting, props and textures (with Frontiers' fog, dust, leaves, flocks and
  ambient sound kept), the windows' blue stone, the item icons, the spell
  effects, the loading pictures, the title, Station's pages and character
  select. Swapped at once, both ways, and kept. Only the art: the game, its
  words and its rules are Frontiers'.
- **PCSX2's texture packs and dumps** (the user, 2026-11-08: "Vanilla loads
  PCSX2 replacement packs as they are ... and can dump its textures under
  PCSX2's names, so one pack works in both"; `texpack.rs`, `esf::pcsx2`):
  natively, Extended > Textures. Texture Packs (off unless chosen) draws a
  texture a pack in `textures/SLUS-20744/replacements` names (PCSX2's folder
  and file names, read at any depth; PNG and DDS, its BC1/2/3/7 and
  uncompressed forms, any size) in its place: a larger one with its own
  levels, sampled that many levels farther on, so it adds detail near and
  keeps the game's texel density far; a texture off the 2002 disc looks in
  `textures/SLUS-20470`. Dump Textures (off unless chosen) writes each texture
  made to `textures/SLUS-20744/dumps` under every name PCSX2 gives it, the
  picture PCSX2 dumps byte for byte. A name is PCSX2's texture cache's own
  hash of what the game puts in the GS's memory for the surface (its levels
  as GS blocks, its CLUT), reproduced from the surface record as
  `VIEESurfCache` uploads it; held to PCSX2's dumps of the game (below, the
  `esf` row). Off, every texture is the game's own, byte for byte; a change to
  either row makes every texture again (`App::retexture`). A pack's textures
  are kept within a budget of graphics memory (`render::PackLimits`; the
  owner's report of 2026-11-18, "some textures are not being loaded from
  texture packs": the budget of 2026-11-17 counted every one ever made and
  let none go, so past it every new one was the game's own for the rest of
  the run) by what is drawn (`render::packmem`): a model or zone group holds
  the stand-ins it was made with and stamps them at each draw, and a new one
  past the budget lets go of the least recently drawn nothing holds (dropped,
  not destroyed: anything still bound keeps it valid), which is made again
  from what the pack read when next wanted; where what is held fills the
  budget the new one is made a level smaller each way at a time down to its
  surface's size, and only past that is the game's own (made again at its
  size once nothing holds it and there is room). Extended > Textures'
  Texture Pack Memory sets the budget (Auto, 512 MB, 1, 2, 4 or 8 GB, the
  last shown as Heavy, its note saying it is for cards of 12 GB or more);
  Auto is 256 MB on an integrated chip and on a card a third of its memory
  where Vulkan says it (`render::device_memory`), 1 to 4 GB, else 1 GB; a
  size set by hand is held within a discrete card's room where its memory is
  known (`render::pack_room`: its memory less a quarter, 2 GB at least, split
  between the windows open, never under Auto's); each out-of-memory error
  halves it (`gpulost`). Its note says what the pack
  takes ("Pack textures: 812 of 1024 MB", "(held)" once one was let go or
  made smaller); a 4x pack of the textures a run to Freeport makes (1,391)
  is about 2 to 2.6 GB with its levels. The `textures`
  folder is beside the program (the user, 2026-11-09: "lets put the
  dumps/replacements in a folder next to the binary, so players can find it
  easy"; `texpack::place`): the program's own folder (the release's archive's
  or its bare download's), a Mac app's the folder holding the `.app`, an
  AppImage's the folder of `$APPIMAGE` (the release has neither). Where the
  game cannot write there (Program Files, /usr/bin, a read-only mount) it is
  the config directory's, as before, and the page says so; on Android always.
  The config directory's from before is moved over the first time it is
  wanted (one rename: on the same disk only), else read after the new one.
  The updater renames only the program, so the folder outlives updates. On a
  computer Texture Folder (Open) shows the folder in the system's file manager
  (Explorer, `open`, `xdg-open`), and the page's note says where it is; a run
  that keeps no settings (the test commands) has no folder. Packs load off the
  frame (the owner, 2026-11-09: "lets make texture packs load async"): the
  folder is read on a thread (every file's header with it), and each stand-in
  is read and decoded on the pack's own thread the first time it is wanted;
  its texture is made at once at its final size with the surface's own levels
  drawn into it by the GPU (`render::standin`), and the read levels are
  written into that same texture at a frame's start (8 MB a frame), so no bind
  group or render bundle is made again. Arriving at Freeport with 570
  stand-ins 4x the size (317 MB decoded) froze the old build ~4-6 s; now the
  worst frame is ~50 ms. A shot reads them as it asks (`texpack::sync_now`),
  and `EQOA_TEXTURES_SYNC=1` does so in a live run, to measure against.
  A dump is always the surface's own record's texture, never a stand-in.
  Since 2026-11-18 (the owner: "lets look at PCSX2 how they do texture packs
  like precaching and we can make a better version"; PCSX2's read first)
  a pack's files are
  made ready by `texcache`: each file once, as its whole level chain (its own
  levels, then each half the last), every surface it stands in for a run of
  that chain (texel for texel the levels before); by a pool of workers (the
  processors less one, 1 to 4) taking the most wanted first: what a frame
  is drawing, then the zones coming in, then the precache. A zone's stand-ins
  are queued as its bytes arrive (`stream::install`, at 1,050; it is drawn
  at 900), so most are ready when its models are made, and a ready one is
  made a texture at its size at once, no placeholder (a file the disk cache
  holds is mapped on the spot when a zone comes in or a frame asks: tens of
  microseconds), up to 8 MB a frame (a compressed one counted a quarter);
  past that a frame makes placeholders that workers fill, so a zone all
  ready does not upload in one frame. Extended > Texture
  Cache: **Precache Textures** (off by default, as PCSX2's) queues every
  file of the pack behind those, kept in memory within a budget (an eighth
  of the system's, 256 MB to 2 GB, split between the windows open;
  `EQOA_PACK_RAM_MB`), the least wanted and least recently used let go
  first; the precache stops, and says so, where the budget is full of what
  was drawn (PCSX2's keeps the whole pack in memory, unbounded). The device
  is asked for BCn where the adapter has it (`render::packed`): a BC1, BC2,
  BC3 or BC7 DDS whose chain reaches one texel is kept as its blocks (never
  decoded; slices of the file mapped read-only) and made a BCn texture, a
  level dropped at a time where the budget is short; **Pack Compression**
  (Auto, Off, On; Auto when the pack at its size is more than the card's
  budget, counted at 4 GB at most) makes a decoded PNG BC7 (`bc7`: Intel's
  ISPC Texture Compressor through `intel_tex_2`'s prebuilt kernels, and
  each block checked so that a block of one alpha, a cutout's solid and
  clear, and every texel's side of the GS's 0x80 come back exact; BC3 before
  2026-12-09, whose cache files are made again as BC7): a quarter of the
  memory, so four times as much of a pack fits. A card without BCn (a
  page's, most phones) is given RGBA as before, and so is a PNG on Android
  (no encoder there: no x86_64 Android kernel, and a phone draws no BCn; a
  DDS's own blocks are still kept where the device draws them). A file decoded is written to a disk cache (`eqoa-rs/texpack` in
  the platform's cache folder, never the pack's; keyed by its path, size,
  time of change and form) and mapped from it in later runs instead of
  decoded; **Rebuild Pack Cache** deletes it. Several windows (each a
  program, `multibox`) share what can be shared: the mapped files are one
  copy in the system's page cache, one window writes the cache at a time
  (`.writer.lock`), and Texture Pack Memory's Auto, and the memory budget,
  are split between the windows open. The cards' memory itself cannot be
  shared between programs through wgpu. Since 2026-12-29 (Jibrish: packs
  freeze and want a great deal of graphics memory) the zones' textures, the
  creatures' and what they wear are bound by parts (`render::detail`): the
  GS picks a texel's level by its depth alone, so a stand-in is kept without
  the first levels no sample at its distance reads, the finer part loaded
  ahead of being needed and let go some seconds after its last use; the
  picture is the whole ones' byte for byte (`render/tests/detail.rs`). A part
  is made in the pack's own form, never the full-size RGBA8 placeholder,
  which is left to what draws through `texture_shifted` (the particles, the
  sky). A recolour of a stand-in (a dye, a tint) is made on the workers
  (`Pack::request_recoloured`), and a zone's names are looked up on a thread
  as it arrives. Its notes: "In memory: 300 of
  1024 MB" (or "Precaching", "(full)"), "40 BCn; 812 cached, 10 decoded",
  "Cache: 1840 MB on disk". `EQOA_TEXTURES_LOG=1` says each file made ready.
- **A merc's inventory and spell windows** on a server that offers them (the
  server owner's of 2026-11-15; go-eqoa-server's 0x7E72-0x7E77, `net::mercwin`,
  `mercwnd`, `play::mercplay`): the merc's menu's Items > Inventory and
  `/merc <name> inv` open the player's own item menu over what the merc holds,
  tabs of its own (Worn: its own and, where it wears nothing of its own,
  its heirlooms; Carried; Your Pack, what it may be given; an alchemist's
  Stock, its owner's brewed potions with their counts, Take a Stack or Take
  One), its name, level,
  hit points, power, AC and stats over the item's description; each popup the
  game's Equip, Unequip and Inspect with Take Back and Give. The menu's Spells
  and `/merc <name> spells` open the player's spell book over the merc's book
  with its ten slots: Memorize puts a spell on one, Unmemorize takes it off,
  Unmemorize All empties them, and the merc casts only what they hold once
  set. Its Sets button (L2, Z, a click; `mercsets`) keeps the ten as named
  spell sets for the merc's class, offered on every merc of that class the
  character hires: Save as New Set (a name typed), and a set's Load, Save
  Over, Rename and Delete; on a server that sends no sets, no button. The
  inventory's own popups have Give to Merc while the merc is out.
  Every move is asked of the server and shown when its state comes back; on
  any other server, and on a PS2, the merc's boxes.
- **Sorted lists**: the Who list and the guild's roster by name each time
  they open, or by any column with ○ (C on the keyboard) or a click on its
  heading (the game keeps the server's order). On a server whose patch sorts
  the Who list, the guild's roster takes that sort's keys and marks too: L1 and
  left a column back, R1 and right one on, the column sorted by between the
  patch's marks, and a sort leaving the cursor at its place in the list as the
  patch's Who list does. The buddy list by name each time it opens, or by the
  column before with left or L1 and the one after with right or R1, or a click
  on its heading, marked the same way, levels the lowest first (the game lists
  buddies by id).
- **The buddy list's rows in a scrolling frame**, as the Who list's and the
  guild's roster's are (the game draws them on the window bare).
- **The Board of Memories** (on a server that has one): its window lists who
  the players were on other servers, in the Who list's rows. ○ (C) or a
  heading sorts it, ties keeping the order before; □ (Q) looks for part of a
  name, a guild and a server together; a row's popup writes to its player,
  whom the server alone knows. A name two or more accounts claim is in red,
  with how many. Register a character and Add an alt, at the board, open a
  form for the server, the name and, if it had one, the guild
  (`memoryform.rs`). On any other server there is none.
- **Network Setup** on the title: the address of the server to play on (on a
  PS2 it starts the console's network utility), and a "Use eqoaclassic.com"
  row always there under it that keeps eqoaclassic.com. On the web page it is
  greyed out and passed over: the page's server is its own.
- **Updates**: a downloaded build puts the release's newer one in its place
  as it starts, before the title.

## Playing a release

One build is published, **dev**: rebuilt from `master` on every push, for Linux
(x86-64), Windows (x86-64), macOS and Android, on the
[releases page](https://github.com/DabDavis/eqoa-rust-client-vanilla/releases/tag/dev).
Each build replaces the one before, so only the newest can be downloaded; the
release page's update notes (`UPDATE-NOTES.md`) say what each build changed.

On Android (8.0 and later: phones, tablets, Chromebooks) it is
`eqoa-vanilla-android.apk`: open the download to install it, allowing the browser or
the file manager to install apps when Android asks. On a Samsung, Auto Blocker
(Settings > Security and privacy) stops it, and each update: turn it off for the
install. It asks when there is a newer build (Install now), and Android asks once
more before it installs it; the newest one downloaded here installs over the old one
too, its settings kept, as both carry the project's key. The first time it asks for
the disc image in Android's own file picker, so copy the image to the device first;
it keeps the pick. It plays as the other builds do, the touch screen's controller
there from the start, a controller or a keyboard as on a computer, and the device's
keyboard for the game's text boxes (README "Android").

The program's icon is a drawn disc of its own (`icon_art.rs`: no game art; the
Windows `.exe` carries it in its resources, made by `build.rs` from the same
drawing, and the pages have it as `web/disc.svg`) until it has read the
player's disc image; from then on it is the game's own memory card icon, the
3D head a PS2's browser showed for the save, drawn from SUPPORT's
`VIMemCardIconData` on the player's disc (`saveicon.rs`) and kept as
`saveicon.png` in the config directory, so the next start with that disc opens
with it (`icon.rs`: the window under Windows and X11, the Dock on a Mac;
Wayland shows a program's icon only through a desktop entry, for which the
Linux archive carries `eqoa.png`). `eqoa icon <size> <out.png> [save]` writes
either.

It is the `eqoa` program, in an archive with its README and licence, or on its
own (`eqoa-vanilla-linux-x86_64`, `eqoa-vanilla-windows-x86_64.exe`,
`eqoa-vanilla-macos`: on Linux and macOS `chmod +x` it after the download). You
need your own *Frontiers* disc image (SLUS-20744) and an account on a server
(or make one on Station's login screen, where the server allows it). Start
`eqoa` (`eqoa.exe` on Windows; `./eqoa` on Linux and macOS). The first time, it
asks for the disc image in the desktop's own file dialog, whatever the image is
called and wherever it is, checks that it is *Frontiers* (by the program its
SYSTEM.CNF starts, as the page does) and keeps its place for the next time.
`eqoa /path/to/image.iso`, or the image dropped on `eqoa.exe`, plays and keeps
that image instead, and `EQOA_ISO=/path/to/image.iso` names one for a run. The
game starts as the console does: the loading screens, the legal screen and the
licence, then the title. On the title, **Network Setup** takes the server's
address (a host name or an IPv4 address, kept for the next time); **Play**
brings Station's login screen (your account and password; Save Account keeps
both, the password in plain text, as the memory card kept them), the server's
news, the server list, character select (with creation on an empty slot) and
the world. Quitting from the start menu goes back to the server list, as on a
PS2. `eqoa boot <server>` starts with that server instead of the kept one, and
`eqoa play <server> <account>` (password in `EQOA_PASSWORD`, `EQOA_CHAR=<name>`)
goes straight into the world, for scripts. The game's options, the keys, the
server and the disc image's place (`disc.opt`, its path alone) are kept in
`eqoa-rs` in the config directory (`~/.config/eqoa-rs`, `~/Library/Application
Support/eqoa-rs`, `%APPDATA%\eqoa-rs`). Several windows open at once each read
their own controller (the first window the first; the Extended page's Controller
Focus picks another, the same for several, or the window in front; on Windows a
controller that is not an Xbox one, or passed off as one, reaches only the window
in front). On Windows `eqoa.exe` opens no console window: started from a terminal,
its messages print there. On Linux it needs glibc 2.34 or newer
(Ubuntu 22.04, Debian 12, Fedora 35 or later), ALSA (`libasound2`), libudev and a
Vulkan or OpenGL driver; the file dialog is the desktop's (its XDG
desktop portal, else zenity), and where there is neither the image is named on
the command line. On a Steam Deck in Steam's Game Mode (gamescope, which shows
no desktop portal's window) a disc not known or not there (one kept on a USB
drive, which Game Mode does not mount) is first looked for where a Deck keeps
its games (the home folder and its Downloads, Desktop, Documents, Games and ROMs
folders, EmuDeck's `Emulation/roms/ps2`, and the same on the microSD card under
`/run/media`, a folder down), then asked for in zenity's dialog. The builds are not
signed: the first time, macOS refuses one that came through a browser; allow it
in System Settings, Privacy & Security ("Open Anyway"), or run `xattr -d
com.apple.quarantine eqoa`. Windows' SmartScreen may ask the first time ("More
info", "Run anyway").

**The 2002 art.** With your own *EverQuest Online Adventures* (USA) disc image
of 2002 (SLUS-20470) beside the *Frontiers* one, **F9** (or Options > Extended >
Art) draws the game as it looked then, anywhere from the loading screens to the
world; F9 again goes back. The first time, F9 at the title or at character
select asks for that image in the file dialog and keeps its place
(`disc2002.opt`), and the choice is kept too (`EQOA_2002_ISO=/path/to/image.iso`
names one for a run). In the world it says so in the chat instead: the dialog
holds the window while it is open, and a server lets a silent session go within
seconds. Without the disc nothing changes: a kept image that is gone counts as
none, and one that does not open leaves Frontiers' world. The European discs of
2003 already carry nearly all of Frontiers' art and the 2002 betas lay their
files out apart, so only the USA disc is taken. What only Frontiers has (its new
creatures and worlds, its new icons) stays as Frontiers draws it.

**A downloaded build updates itself.** As it starts (`eqoa`, `eqoa boot`, `eqoa
<image>`), a thread reads the release's `update.txt`, which the release's build
writes beside its programs: the commit it was built from, and each platform's
program with its SHA-256 and size. When the commit is not this build's, the
program is downloaded beside this one, held to that hash and size, and put in
its place by two renames (this one aside as `eqoa.old`, which the next start
removes; on Windows, while another window of the game still runs the one the last
update set aside, which nothing may remove or replace, as `eqoa.old-1` and on); the
boot's loading picture says how far the download is, and before
the title the window closes and the new build starts in its place, with the
same arguments. A build made anywhere but the release's CI carries no channel
and never updates itself; `EQOA_NO_UPDATE=1` leaves a release's build as it is
for a run, and a failure (no network, a folder it may not write to, a download
that is not the one named) is said in the log and the game plays on. While the
game runs it asks the release again (three minutes after the start, then every
ten; the release, not the game server, so on any server), puts a newer build in
place the same way, and asks the player whether to restart now in a window of
the game's own that lists what is new in it (the sections of the release's
update notes this build's own lack, every version's since if several came out),
once nothing else is on the screen, nothing is being typed and the controls have
been let go a moment: Restart now leaves the world as Quit does and starts the
new build; Later (the choice it starts on) asks again in half an hour. A page
asks the same of its player (Reload / Later), with what is new in it.

**The program's messages are kept** in `eqoa.log` in the config directory (the
run before as `eqoa.prev.log`; a second window open beside the first keeps
`eqoa-2.log`, and so on); a frame that came a second or more after the last is
one of them (`stall.rs`: how long, when in UTC, the frame's longest phases or the
time outside it, the game's waits for the sound's driver, the disc's slowest read,
the game server's last datagram), as is each window's coming to the front
(`arrival.rs`), and a fault's message and backtrace. In a page the browser's
console is the log.

## Method

The language is not what makes the feel exact; the method is. Each system is ported
from the matching decomp ([eqoa-decomp](https://github.com/DabDavis/eqoa-decomp)) one at
a time and proved against a reference:

- **Game logic** (walking, camera, collision, animation) uses the EE's float model,
  crate `ee`: round toward zero, denormals flushed on the way in and out, saturation
  instead of infinity, conditioned compares, an adder with one guard bit. Every rule
  but the last was measured in a running game through the tracer; the
  tracer runs PCSX2's interpreter, whose adder keeps every bit, and the guard bit is
  PCSX2's recompiler's, which the game plays on. Rust never fuses `a*b+c` on its own,
  so written order is executed order.
- **The reference** is the decomp's native build, which runs the game's own functions on the host: a
  test gives the original and the rewrite the same inputs and compares the bits.
  Until that harness exists, crates are held to the fixtures the earlier ports were.
- **Rendering** need not be bit-exact. The VU1 microcode is fully read, and the decomp's native build's
  GPU strip programs already redo its maths as shaders; meshes are drawn directly with
  that maths, with no DMA, VIF or GS.

## First slice

A test of the feel before anything broad: load a zone and the player's character off
the disc, port `VIWalkControl` and `VIWalkCamera`, draw with the strip-program shaders,
and compare against the decomp's native build frame by frame. If that matches, the rest is breadth:
UI, network (DRDP), sound.

## Crates

| crate | what | checked against |
|---|---|---|
| `ee` | the EE FPU: `mul` `add` `sub` `div` `sqrt` `lt` `le` `eq`; and `ee::libm`, newlib as SUPPORT has it compiled: `sinf` `cosf` `powf` (with its `_XOPEN_` wrapper) `atanf` `atan2f` (wrapper too) `acosf` `sqrtf` `fmodf` `scalbnf`. The adder aligns the smaller operand with one guard bit and no sticky bit, as PCSX2's recompiler models the EE (`FPU_ADD_SUB`): bits shifted past the guard are dropped first, and an operand 25 or more exponents below adds only its sign, so `x + -tiny` is `x`. The earlier Go port's goldens were measured through the tracer's `call`, which runs PCSX2's interpreter, whose adder keeps every bit (the exact sum toward zero): that one is `ee::interp` (with `interp::libm`, the same newlib over it), kept for the ports checked against it. With it a body creeping on a trace of velocity moved a float step toward the world's origin every walk tick for twenty seconds after a stop (2026-10-20, F3: the slide). Computed natively and branch-free, inlined into the game logic (about half a million calls a frame in play, more than half with a zero operand): the f64 product or sum truncated to 24 bits by a mask, the alignment's masks by selects; `mul4`/`add4` take four lanes at once (`Matrix44::mul`, `apply`): on SSE2 on x86_64 (the alignment's shifts as a float's conversion), on NEON on aarch64 (phones, tablets, Apple's Macs: the shifts by a register) and on SIMD128 on wasm32 built with it (the page, `web/build.sh`: the shifts as SSE2's, its conversion unsigned and saturating), one lane at a time elsewhere | goldens measured on the console; `interp::libm` bit for bit against an earlier Go port's ports over a 24,000-input corpus (`tools/vimath-corpus` writes it), except `atan2f(denormal, ±0)`, where the wrapper's `c.eq.s` flushes the denormal (disassembly at 0x0012711C) and the Go does not, and `libm` where the adders part (`cosf(pi)` is -1 exactly); and against its first implementation, kept verbatim in `tests/reference.rs` (the reference for `interp`), and `FPU_ADD_SUB` written out step for step (for `add`/`sub`): `sqrt` and `operand` over all 2^32 patterns, the binary operations and compares over 1,592 chosen values pairwise and random pairs in every regime the shortcuts branch on (`EE_PAIRS=100000000` checked 500M), four lanes against four calls (NEON's under `qemu-aarch64` too, 400M lanes, and on GitHub's arm64 machines; SIMD128's as WASI programs under node, the suite on one thread there, 400M lanes); five planted shortcut bugs and a bound one exponent too loose each fail it, and the alignment's edge one exponent off (scalar and four-lane) or without its partial mask, and eight planted in NEON's (the edge, a kept bit, each range test's boundary, the truncation, the exponent-255 clamp, lanes swapped, masks swapped), ten in SIMD128's (the same, its conversion signed, its high lanes widened from the low). `cargo run --release -p ee --example lanes` times four lanes against one at a time |
| `iso` | ISO 9660 walk, read one file | the disc |
| `dnas` | The disc's DNAS-encrypted modules (the `.AUT`s: SUPPORT, CLIENT, SETUP, STATION, MCERR) unpacked as `VILauncher::UnpackAndVerify` unpacks them, by the disc's own DNAS library: `UTIL.REL` (on the disc in the clear) loaded and relocated as SN's DLL loader does it, its imports (libc, the kernel's semaphores, libcdvd's S-command RPC) bound to stand-ins, and an interpreter for the EE's integer core running its constructors, its init and the four personalize and extract calls (each word decoded once, the library's self-decrypting code decoded again when it is rewritten); then the inflate. The standard functions the library spends half its instructions in are computed natively (`src/native.rs`): SHA-1's compression, RC6-32/20 and BSAFE's CBC decrypt over it, libgcc's `__muldi3`, `dpmul`, `litodp` and `dptoul`, BSAFE's bignum multiply-accumulate and the stream's buffer reader, each only where its code's CRC-32 is the proved one (else interpreted) and free to decline a call to the interpreter; DNAS's own state machine stays interpreted. No key and no part of the library is in the code. About 110M interpreted instructions a module: 1.2 s natively (5.5 s interpreting all 320M), 1.9-2.7 s in Chromium; the client unpacks CLIENT and SUPPORT on threads of their own (a page's workers) and keeps them (`eqoa/src/modules.rs`) | `tests/discs.rs`: every module with a reference on hand, byte for byte against what the game's own `UnpackAndVerify` returned in PCSX2: the Frontiers disc's SUPPORT and CLIENT through its ISO, and 30 more off six other discs (EQOA's 2002-10-20 beta, USA, Europe, Europe En/Fr/De and its demo, the Frontiers beta of 2003-07-18); one bit flipped in a `.AUT`'s header, body or trailer is refused by the library itself. `tests/natives.rs`: every native call of two whole unpacks (246,000 and 250,000) against the interpreter running the function, the registers a call keeps, its result and every byte either wrote (an undo log), and 200,000 calls of the pure ones on random arguments; a native wrong in its result, its bytes or by a stray write fails it |
| `esf` | CSF inflate, the OBJF record tree, DictIDs, surfaces (and their mip levels, `tests/mips.rs`), PrimBuffers (a flora sprite's 0x1230 too, `ParseFloraPrimBuffer`'s packings: every one of ODUS's 182 inside its header's box, `tests/flora.rs`), materials, sprites flattened to models; `Library`, the dictionary across files; zones (terrain with pre-translations, actors); a world opened with its zones left on the disc (`Container::open_deferred` through a `ReadAt`: the root and the world walked header by header, every zone a stub naming its byte range; TUNARIA is 20,772 bytes read in 180 reads instead of 997 MB), a zone parsed on its own (`parse_records`), and `Library::add_zone`, which registers a zone's DictIDs at its world's place (ranked by the record's offset), so lookups answer as with the whole file loaded; PCSX2's names for a surface (`pcsx2`: TEX0Hash, the XXH3-64 of its levels as the GS's memory holds them, PSMT8's and PSMT4's blocks swizzled; CLUTHash; TEX0's bits) and the picture PCSX2 dumps of it | PCSX2's own dumps of the game in the tracer (`tests/pcsx2.rs` with `$EQOA_PCSX2_DUMPS`, best `--release`: of 571 dumps from the licence to Freeport, 537 named by a surface, 198 surfaces of 12 files, 8- and 4-bit, 16 to 512 a side, mip chains and their dumped levels, every one's pixels the surface's; the other 34 are the fonts' glyph caches, filled as the game runs and named by nothing on the disc); `go-eqoa-esf-tools-v2`: per-surface CRCs (801 surfaces) and per-model geometry (766 models: counts, bbox bits, position CRC); which records register a DictID, and that the first file loaded wins, from the decomp; the deferred open's world-level records, and each zone parsed alone, against the whole parse record for record (`tests/deferred.rs`; a changed byte and a range one byte late fail) |
| `vi` | the game logic, ported from the decomp and generic over a float model: `VIWalkControl`, `VIWalkCamera`, `VICameraEffect`; and **`VIScene::Collide`**: the world and zone BSPs, rooms, collision buffers (all three packings), placed actors and their insertion, Simple/Sub/Group/LOD sprites, `GetEnvFlags` and the liquid-surface ray, loaded from the world file as `VIESFParse` loads it (`world.rs`). Zones come later (`World::add_zone`): a world whose library has only some zones builds those, and each one added inserts the actors already in that reach into it; every room it touched is put back in the whole load's insertion order (zone, room, placement), so a walk meets the same actors in the same order however the zones came. Append only (no `ResetToProxy` yet). Every actor names a sprite its own zone holds (all six worlds, `esf/examples/zone_dups.rs`). The actors made in play (`CreateActor`, `SetActorTransform`, `SetActorSprite`, `SetActorCollideable`, `ReleaseActor`: the creatures) go into the rooms they reach and out of those they leave (`RemoveActor`), after each room's own actors, and a `VICSprite` collides as its capsule (`SetDefaults`' `m_capsule`: from the feet 2 up, 0.5 round, in the actor's space), as nothing while its copy is dead, never with a ray | **bit for bit against the decomp compiled for the host** (the decomp's native build's `make oracle`), under the `Ieee` model: 18 walk-control and 11 camera methods, and `VICameraEffect`'s manual camera (`Apply` with its slerped blend, `BeginManual`, `EndManual`, `Update`; ops 250-253); `VIMatrix44` Transform/InvertAffine/Mul, `VIPlane`, the transformed `VICollSphere::Init`, the triangle/edge/vertex sweeps, and `CollideObj` over 102 real TUNARIA buffers; the BSP walk against brute force over every room and actor (3,000 sweeps). Negative controls fail; zone by zone (`tests/world_zones.rs`: the zones within 1,050 of Freeport added in a scrambled order) against the same zones at once and against the whole file: room lists, 3,000 floors, sweeps, rays and environment flags bit for bit; a reversed room and a zone left out fail; the actors made in play (`tests/world_actors.rs`): a signpost stops a walk's sweep at its capsule grown by the sweep's radius, and not beside it, over it, through the floor or camera filters, as a ray, dead, not collideable, moved away or released; a creature walking 600 m across Freeport is in exactly the rooms a fresh actor there would be in, and the walk meets it as brute force does (a walk that skips them and an `UpdateActor` that leaves them in their old rooms both fail) |
| `lang` | the game in other languages: the packs (`<code>.eqlang`, the interface and the servers' text; none is in the program: a player who picks a language has its file fetched, once, by `eqoa`'s `langpack`, and one who plays in English fetches nothing) and the look-up, by row and the English's hash for WORDS.TXT (`eqoa`'s `spelling::words`), by the whole English string for the rest, where it is drawn (`vi::ui`'s text boxes, `render::ui`'s fonts). What a player typed or is called is drawn under a `lang::keep` and never translated; what is compared, sent or saved stays English (`StringTable::english`). Extended > System > Language, `client.opt`'s `language=<code>`, read as the client starts; Auto Download under it (`language_auto=off`) keeps a start from fetching a file or a newer one, a pick alone doing so; `EQOA_LANG=<code>` (a page's `?lang=`) before it, `EQOA_LANG_PACK=<file or folder>` in place of the kept file, `EQOA_LANG_URL=<base>` in place of the release. English, the default, changes nothing | its own tests; `vi/tests/lang_same.rs` holds the UI's calls with no language to a golden recorded before the crate |
| `stackof` | another thread's calls, read from outside while it stands still, for a freeze's report (`eqoa`'s `freeze`): the thread stopped for as long as its stack takes to copy (well under a millisecond), then all from the copy, so that nothing can fault or wait on a lock the thread holds. On Windows its calls followed to the thread's beginning by each module's own unwind codes, a graphics driver's too (`unwound`); where they lead no further, and on Linux, a scan: every word that points behind a call instruction of a loaded module, marked `?`, as a call that ended can be left in it. A module's file name and an offset each, with a Windows module's nearest exported name; the program's own module is `self`, and nothing off the stack itself leaves. `tools/callnames.py REPORT` names the client's own from the program and symbols each release keeps for 90 days (`symbols-windows`, `symbols-linux`). Windows and Linux on x86-64; nothing elsewhere. On Windows also what ends the program where no panic is (`end.rs`, `on_end`): a fault or refused memory, handed by the thread it happened to, which may have no stack or memory left, to one kept ready that says what it was and that one's calls while it waits; an end the program goes on from after all (its thread seen out of the place) is taken back, and after three of a kind that kind is told only as the program's last | unit tests on both systems (the release workflow runs Windows'): a thread that waits three calls deep is seen in all three and goes on; one that runs in circles is told from one that waits; a hundred looks leave it running; on Windows the calls followed are the ones `RtlCaptureStackBackTrace` gives on the thread itself; a made-up module with each kind of unwind code, one function's taken away the control; the bytes of each form of call, with jumps and pushes the controls; on Windows real ends, each in a program of its own that must end as it would have: a read of nothing, a call to nowhere (named by who called), a full stack, a fault under a window's callback, refused memory; a fault put right and memory done without, taken back, the controls |
| `locals` | `thread_local!` for Android, all of the program's over one of the system's keys: std's takes one each there, of 128 a process, and the client had 157 ("out of TLS keys, aborting"). A crate with any takes it in std's place at its root, on Android alone | std's behaviour, and the keys counted (`tests/one_key.rs`, on Linux); that every crate with one takes it (`tests/roots.rs`) |
| `vi` (animation) | `VIHSprite` (the pose evaluator: plays, their timing and 250 ms blends, freezes, LOD rest frames, the hierarchy, bind pose and inverse, centre transform, skin palette), `VIHSpriteAnim` (full and packed clips, triggers), `VICSprite` (66-entry play list, priorities, `SetDefaultEntries`, `SetDefaults`, the `SetLocomotion`/`SetAnimation` arbiter and its two-layer sync), `VIWalkControl::UpdateSprite`, and the loader for CSprite records | **bit for bit against the decomp** (oracle op 500 builds the human from CHAR.ESF as a real VICSprite in a bare VIScene): 320 steps of a locomotion script, all 40 node matrices equal at every step; planted bugs fail |
| `vi` (time of day) | `VIScene::InitTimeOfDay`'s 24 hourly lights, sun directions and sky colours; `SetupTimeOfDayLights`/`Fog`/`Sky`'s interpolation; the world's terrain-profile grid, `VIWorld::SetProfiles` and `CalcProfileBlend`; `CalcTimeOfDayClipPlanes` and `CalcFarPlane` (`tod::clip_planes`, `Grid::far_plane`: the fog's distances and the camera's far plane) | **bit for bit against the decomp** for the table, the 22 profiles and 4,200 blends over TUNARIA's real grid (oracle ops 600, 601), and the clip planes and far plane at 3,000 points of it (op 1500); planted bugs fail. The Setup* combinations write the raster and are not compared |
| `vi` (atmosphere) | `VIAtmosphere` whole (`vi::atmosphere`): `Init` (the 200 weather particles out of the module's noise, the wind table, the 128 stars), `SetWeather`/`SetDefaultSky`/`SetPlaneOfSky`, `Update` (the sun, corona and moon rotations), `ProcessWeather` (the 10-unit box at the camera, rain and snow by the effect mix, each column dropped to the ground or a liquid surface, splashes), `ProcessTransitions` (the 30-second fade: sun/corona/moon alphas, the dome's third layer, the intensity table, the rain's two voices and the thunder), the lightning (`ResetLightning`, `RecomputeLightningPatches`, `GetLightning`), `RenderStars` (the shooting star too), `RenderWeather`/`RenderSplashes`, the Lavastorm's fireballs on `vi::particle`, `SetSkyColor`; and `VIScene::SetSky`. `vi::tod`: the overcast weight (`GetOvercastInterp` × the profiles'), the Lavastorm weight, the flash on the sun. **The weather types are 1-3 rain and 4-6 snow** at 0.15/0.5/1, read off the code (`vi.h`'s names say rain, snow, sleet, sandstorm, Lavastorm, thunderstorm) | **frame by frame against the decomp** (the decomp's native build's `build/oracle_atmos`: `viatmosphere.cpp` with `vimaterial.cpp` and the particle TUs over a recording raster, sound device and scene; `vi/tests/oracle_atmos.rs`): 4,200 frames through night skies, a rain fade, a queued change, snow, an instant change, FX.CSF's own Lavastorm, clearing and both planes of sky, every billboard (785,578), sound call (13,199), sky sprite and model-view, flash (227 frames), material layer, the fade state and all 200 particles equal bit for bit under `Ieee`; a planted difference and a mutated constant fail |
| `vi` (effect volumes) | `VIEffectVolume`, `VIBoid` and `VIEffectVolumeSprite::Raster` (`vi::effect`): `GlobalInit`'s cards, the five kinds (falling leaves, light shafts with the sun-following flag, ground fog, dust storm, a flock of boids steered by Reynolds' rules with their locomotion), the hour window with its five-minute ramps, the distance fade, the 60 Hz wall-clock step, the re-seed when the box drifts; recorded as `VIRFan` fans (material, colour, normal, uv and position of all six vertices) and boid sprites with their model-views. A mote born on frame 60 reads `sDustCard[60]`, past the table (the oracle's build has `sFogCard[0]` there); `Set(x, y, z)`'s three draws in `VIBoid::Init` are evaluated last argument first, as the oracle's compiler does. In the client (`fx.rs`), each zone actor placing one (`ParseEffectVolumeSpriteObj`'s record: the box, then the art, then type, hours, distance, strength, density, surface, sprite and flags) gets its own copy as `CreateActor` and `VIEffectVolumeSprite::Copy` make it, when its zone streams in (`World::stream`'s rule) and gone with it; each frame the ones `VIScene::RasterActor` would draw (not hidden, nearer than the sprite's 500, in view) step and render as its deferred pass does (`Process` on the wall clock, `Render` under objectToWorld × view): the fans through `render::fans`, the boids as copies of the flock's CSprite, `SetLocomotion` 1 diving and 0 climbing, posed and skinned as `VIHSprite::Raster` poses them. Tunaria places 7,502 (fog 4,536, leaves 1,576, flocks 729, dust 467, shafts 194; `eqoa volumes <world>` lists a world's): fog always on or from 18:00 to 07:45, shafts that follow the sun from 05:45 to 20:00, every one seen to 100. `EQOA_FX=0` (a page's `?nofx`) leaves them out | **frame by frame against the decomp** (the decomp's native build's `build/oracle_effect`; `vi/tests/oracle_effect.rs`): the cards, then 900 frames of one volume of each kind under a camera circling through their fade distances over a day, a clock that stutters and hitches and a box moved to re-seed: 24,792 fans, 2,727 boid sprites, every scene call and each volume's state with all its particles equal bit for bit under `Ieee`; a planted difference and a mutated card fail. The client's half by `fx.rs`'s tests: the record as the parser reads it, a fan into the world, the camera, `RasterActor`'s tests, and off the disc Neriak's ground fog (F3 20261021-010712, "dont see effect volumes"), its night fog by the hour and its flock flapping and gliding at 30 and 165 Hz, each with a control (six planted bugs each fail one); by eye: the plaza's mist live on go-eqoa-server, a dust storm, a light shaft, falling leaves, the birds |
| `vi` (radial flora) | `VIRadialFloraSystem` whole and `VIZoneRadialFlora` (`vi::flora`): the 3 x 3 grid of 40-unit swatches round the camera (`Update`'s slide and its wrap at +/-25 sub-cells into the next cell, `CalcRadialLoc`, `CalcZoneIndex`), `CreateFloraInsts` (newlib's `rand()` seeded off the sub-cell, so a swatch always grows the same plants: a triangle's set weight times its area in plants, at most 500, each model by a binary search over the set's cumulative weights, a random point, heading and scale, tilted to the ground for a distribution whose id has bit 0), `Render` (the 700 within 40 units the frustum keeps, sorted, drawn farthest first, faded from 10), `Precalc`; what it plants on, `VIScene::QueryIntersection` under the flora's filter (no actor: the world and zone trees, each room once, its sprite under the identity, `VICollide::QueryObj`'s three buffer walks, a PackVGF vertex's flora byte the index), `VIQueryTriList` with `VIClipper`, and `VIFrustum`'s two culls; the zones' flora tables (0x32D0 in the zone base, of version 1) and flora sprites (0x2F00); the grid's `GetWorldGridCenter`, `CalcWorldGridOffset` and box | `tests/oracle_flora.rs`: the decomp's native build's `build/oracle_flora` (viradialflorasystem.cpp over a scene in raw memory, libsupport's list, clipper, frustum and grid, newlib's rand) bit for bit over Precalc on three zones, a walk across a cell boundary into another zone, a jump, a Reset and a world one row high: 412,957 plants made and 7,335 drawn, Render's 700 met, a planted difference failing; `tests/oracle_collide.rs`: `QueryObj` under the real `VIQueryTriList` (op 440) on 102 of TUNARIA's buffers, 1,632 boxes and 38,610 triangles bit for bit, a box a float step off failing; `tests/world_flora.rs`: the walk against brute force over every room round Freeport (400 boxes, the same triangles; without the pre-translations they differ), 40,190 plants at 12 places, 99.95% of them on ground the walker stands on, the same plants after a Reset |
| `vi` (shadows) | `VIScene::RenderShadow` (`vi::shadow`): six of the skeleton's slots (0 and 1 halved) bounded in the actor's frame, inflated 0.2, back into the world from the feet's -1 to +0.5; the scene's up-facing triangles in that box (`VIQueryTriList`, 200 at most, within 80 degrees) through `QueryIntersection` under a default `VIActorFilter`, which takes every actor (`World::query_intersection_actors`: the ground and the placed props; a character's sprite has none); each lifted 0.04, its UV the local box's, its alpha `(1 - clamp(feet - y, 0, 1)) * 0.65`; `RasterActor`'s queue (a CSprite actor rastered within 50 of the eye, `m_farPlane`'s 2500 squared, 128 at most; `shadows.rs`) in the order `VIScene::Render`'s walk rasters the actors (`World::raster_actors`, `RenderByPortals` down to `RasterActor`'s tests: from the camera's room, outdoors the world by the frustum, indoors the room and each room a portal in view leads into, under the volume the clipped portal makes, `vi::clipstack`'s `VIClipStack` and `VIFrustum`; the rooms' boxes and portals as `ParseZoneRoom` reads them, each portal's plane by `CalcPortalPlane`), so a character behind a wall casts none | **bit for bit against the decomp**: the decomp's native build's `oracle_shadow` (op 1600) compiles viscene.cpp over a recording raster and runs RenderShadow itself (314 cases, 7,888 triangles, every raster call's floats; a node moved 0.01 the control); the actor walk against brute force on the disc (600 boxes round Freeport; the rooms alone the control); `VIClipStack` and `CalcPlanes` bit for bit against the decomp's native build's ops 1700 and 1701 (200 frusta, 150 scripted sessions: the frustum pushed, spheres and boxes culled, portals clipped, one with a corner on a plane, a clipped portal pushed and tested under); on TUNARIA every portal as its record has it (2,662), and the walk from inside closed rooms (of 112 views that stayed inside, the frustum alone took actors behind the walls in 101) and from outdoors (every one of 395 actors of the camera's own room in view rastered); a caster behind a wall queued by the frustum alone, the control, and not by the walk |
| `vi` (picking) | `VIPickSegment` and `VIRaster`'s pick family (`vi::pick`: both Culls, `Pick`, `PointInTriangle`, `CalcHitColor` with `VIMatrix33`'s Gauss-Jordan, the strip walk, `PickPrimBuffer`'s transform and static light) over prim buffers decoded as the parser leaves them (packed colours `>> 1` then `<< 1`, PackVUNCG with the zone's pre-translations); the world's zone actors carry their static colour (`m_p70`) and static lightings (0x32B0: colour buffers handed out per simple sprite, `GetNextColorBuffer`); `VIScene::Pick` under `VISceneOutdoorsFilter` (world and zone trees, rooms, static actors; group, LOD and simple sprites) and `CalcOutdoorsIntensity` (`vi::world::Outdoors`), which the ambient tracks, the atmosphere, the lightning and the lantern read | `tests/oracle_pick.rs`: 6,000 leaf cases and 4,000 PackVUNC walks (vertex colours and colour buffers) byte for byte, a planted difference fails; `tests/lighting_fit.rs`: 49,979 of 49,982 colour buffers fit their sprite's vertex count (shifted one actor: 47%); `tests/outdoors_probe.rs` on TUNARIA round Freeport: open ground 0.974, floors under cover 0.675. An animated HSprite does not pick |
| `vi` (pad) | `VIPad` (`vi::pad`, SUPPORT's): libpad's state machine (a pad not ready torn down, its motors stopped), the actuator handshake (two actuators, a DualShock, `scePadSetActAlign`, answered by `scePadGetReqState` a read later), `Read`'s unpack into a `VIConsolePad` (the four sticks through `ScaleStick`, a dead zone from 88 to 167 of 0..255; each button one inverted bit as a float), `VibrateLf`/`VibrateHf`/`StopVibration` and `Process` (a motor stopped when its time is up, the pad told once a frame when anything changed); over a `Libpad` the platform supplies | **call for call against the decomp** (the decomp's native build's `build/oracle`, ops 50-52: the oracle interposes the `scePad*` calls libsupport imports, each answering from a script and logging itself): `ScaleStick` over all 256 bytes; 20,000 single calls from random states and 400 runs of 60 calls (a pad found, the handshake, rumble, unplugged, found again), each compared by its return, the pad's bytes, the `VIConsolePad` and every libpad call with its arguments; every call and branch reached (counted). Planted: L1 and R1 crossed, a handshake call dropped, an expiry a tick late, a dead zone a step wider, a scale an ulp off: each seen |
| `vi` (quick chat) | `VITextSet` (`vi::textset`, CLIENT's): the 256-set table by path id (`MakeId`, `ChildId`, `Get`, `Child`, `GetChild`, `Mark`, `Remove`), `VIClient::LoadTextSets` (a record's empty string or lone space leaves its pair as it was, a slot outside 0..3 skipped), and the escapes a choice's title holds (`VIWndMenu4::ParseEscape`, `Expand`: `%W<n>%` the word, the rest dropped, a word near the end cut where `strcpy16` takes the room left in characters as bytes) | **bit for bit against CLIENT's own functions** (oracle op 810: the decomp's native build's oracle loads build/libclient.so and runs `VITextSet`, `LoadTextSets`, `ParseEscape` and `Expand` on a script): `MakeId` over [-1, 3]^3, `ChildId` over every id and child (a depth-3 set's past 0 runs off the table: 260 for its second), 4,572 steps over three seeded scripts (trees built and cut, loads with empty strings, lone spaces, NULs, stray slots and repeated sets, the escapes over random strings) and the whole table after each; two planted slips (a lone space kept, a '%' after the letter taken as the end) and a one-character change to the digit test fail |
| `drdp` | DRDP, the game's network library, for the client role: the wire buffer and varints, the state channels' XOR-and-RLE deltas, guaranteed messages in 1,300-byte fragments, best effort, acks and flush numbers, RTT and timeouts, instances and resets, routes and the leaky bucket, the CRC trailer with the protocol version. Sends go to an outbox; datagrams come in behind their sender's address | **byte for byte against the decomp** (`build/oracle_drdp`: the decomp's library compiled with only the socket replaced): two instances through a lossy, reordering, duplicating network, 132,000 replies over six seeds; and a real PS2 capture against the reference server replayed into one client (the 26 KB MemoryDump, 24 state channels); a 1 ms clock fault fails |
| `net` | The client above DRDP: the Station login (TCP 9735: the 148-byte request with the password DES-CBC under `des_string_to_key("LPSS-V1.0$@Z>.ADJ")`, the 168-byte reply, the AES-256 UDP token), `VIMemStream`'s zigzag and strings, and `VIClient`'s session: the version hello and 0x0904, the server list on type 252, `ConnectShard` and 0x0001, the character list, 0x002A, the promotion (a type-255 notice), the MemoryDump head that places the player (its DRDP source is the player's id), and `Msg000D`'s world entry in ONE datagram as every PS2 capture's is: 0x0014, `GroupChanged`'s 0x000E (the chat mode kept), 0x00C9/0x00CA (the options' Faction and Loot Messages bits, clear) and the first frame's 0x40 at the dump's place (the reference server leaves a player whose first 0x40 comes in a later packet out of its world: its own entity is all it sends, and it never moves it). Then the world: the 0x40 self-state (`SendPosition`, in `vi::selfstate`) every 100 ticks of the game's clock (VITimer's 983.04 a second: 101.7 ms, as a PS2 times it; 0x07B2 sets another), and the entities on channels 0x00-0x17 (`ChannelEntity`'s slot rules, `VIEntity`/`VICreatureEntity::ReadUpdate`, `Extrapolate`'s blend), CLIENT's 24 slots; on a server that offers more (go-eqoa-server's 0x7E00 after the first 0x0014, two u32s both ways, the entity slots and the view distance, `session::OP_ENTITY_VIEW`) up to 204, as many as NPC/PC Display asks within the offer and from as far as NPC/PC Distance asks (`Play::agree_entity_view`), slot n on `entity::channel_of_slot(n)`: 24-63 on 0x18-0x3F and 64-203 on 0x6C-0xF7, every state channel CLIENT reads as nothing else (0x40 is the group, 0x42 the stats, 0x43 the effects, 0x44-0x6B `Channel44`'s records); a server that offers none (the reference server, eqoa.live) is told nothing and the game's 24 are read. SOE's live game's look (go-eqoa-server's 0x7E0C after the session's first character list, answered 1, `session::OP_LIVE_LOOK`; its 0x7E0D says what is in force, `Session::live_look`, kept through the promotion): the character lists after it are the live CLIENT's records (71 raw bytes: no robe tint, ArmorGroup variants where the disc's has tints, then the held items', armour slots' and robe's RGBA; `CharRecord::of_live`), and an entity channel of 201 bytes is read as its `VICreatureEntity::ReadUpdate` reads it (a retail save state's 0x013D2870: the colours after the armour sets, each armour slot's colour then its variant, no tints; `entity::LiveColors`); a channel of the disc's 162 is the disc's whatever is in force. The network's housekeeping as CLIENT keeps it: 0x07E0 answered with 0x07E1 (the game connection's eleven counters as `VINetStats` writes them), 0x0790's probe (0x0992 outside any connection to the endpoint it names, at most once a connection timeout; a type-0xF8 0x0993 with its token answered with 0x0791), 0x07B2's interval, 0x03D8's word 591. `eqoa login`, `eqoa play` and `eqoa playshot <host> <user> <out.png> [ms]` (password in `EQOA_PASSWORD`) | live against go-eqoa-server: login to standing in Freeport in about a second, all 24 entity slots filled and drawn, the player's model as the server names it. Live against the reference server (2026-10-21): with the world entry's 0x40 all 24 slots fill at once, without it (the old order) only the player's own; `world_entry_carries_the_first_self_state` holds the datagram to the PS2's order, a dump cut short the control (0x00C9/0x00CA alone). A state channel's update that comes before the world entry is kept and handed out right after its `WorldEntry`, in order (`state_before_the_world_entry_comes_right_after_it`; a new game connection forgets them): the screens before the world read no channel, and a server sends one again only when it changes, so one dropped left the player's own body, compass and bars out until then (1 playshot in 4 on a test server, 2026-10-30). **The 0x40 encoder against the console**: all 413 self-states the PS2 sent in the the reference server capture re-encode to its own bytes. The 0x07E1 is the PS2's own answer in a PS2 capture in `pcaps/`, text and size; live (2026-10-28) against a go-eqoa-server with a test hook: the counters logged at world entry, the 0x40 every 254-308 ms after a 0x07B2 of 250 (106-117 ms before it), the probe's 16 bytes and the 0x0791 for its echo, word 591 in the chat |
| `net` (MemoryDump) | `Msg000D` whole (`net::dump`): `VIPlayer::Read`, the quick-chat sets, quests, the inventory and the bank with its lots and bids (`ReadNetItem`, `VIItem`), a corpse, `VIAbility`s, the speed, the crafting slots, Combat Mastery; the stat channel 0x42 (`ReadStats`) | `tests/dump_capture.rs`: the reference server's 26,084-byte dump out of a PS2 capture in `pcaps/` (replayed through the Rust DRDP) reads to the 39 zero bytes every retail dump ends with, the crafting slots on retail's markers; cut into its last field it reads short |
| the pregame | What the PS2 shows from the disc's boot to the world, in SLUS's scene order (`eqoa/src/pregame/`; `eqoa`, or `eqoa boot [server]`): the launcher's loading pictures (`boot.rs`: DATA3/LOADING0-3.16, raw 640x448 16-bit, `VIDisplayLoadingScreen`'s order, the first by newlib's unseeded `rand()`); SETUP (`setup/`: `VIWndLegal`; `VIWndEula` off the disc's licence, `ComputeTextRows`' quirks kept, declining keeps it up; `VIWndSplash`'s title with `VISplashFx`'s birds and Frontiers' island layer, the `splash_screen` XM, `VIFader`; Options is `VIWndOptions`, SETUP's code; Network Setup is the client's: the server's address, kept by Done, which goes back to the title); STATION (`station/`: STATION.PAK's files (`VIFlatFileSystem`), its PS2GUIPage XML pages as libxml 2.3.6 accepts them, `VIWndGenericRenderer`'s pages, actions and dialogs over `VIStationAPI` on TCP 9735 (`net::auth`: every request and reply at the decomp's offsets), Create User Name's two pages, the password change, Save Account in `game.opt` (+0x10 the name, +0x50 the password in plain text, +0x90 the flag, as the card kept them), the news by HTTP from `options.cfg`'s NewsURL at the server's host; 59.94 frames a second, as STATION ran); CLIENT (`client/`: `LoadWorld`'s "PreGame Load" under the loading screen's gears; `VIWndServerSelect` (the 50-frame wait, four tries, the home shard kept in `game.opt` at +0x98, the sort with its half-name `memcmp`); `VIWndCharacterSelect` (the slots, Delete with its Yes/No box, the Options box, the preview in the race's home set of ARENA.CSF (`stage.rs`: its twelve dioramas, the race camera's framing, the 8:00 light and sky; what is drawn of it `VIWorld::RenderByPortals`' choice: the camera's room alone, its own sprite (a terrain patch, its floor and walls) and its actors, when the room is closed to the sky, which every set's is, so a set shows none of the others behind it, `pregame/stage.rs` `room_alone`), the flourish every 5 s, the race's music); `VIWndCharCustFrontiers`; creation's five pages (`client/create/`: race and city, class and the stat points, name and Generate Name, appearance, review); `VIWndDisconnect`); then `Play` takes the session (`host.rs`: the world's files read on a thread, in a page by its reader), and the start menu's Quit or a lost connection comes back as `Msg0777Done` has it (the server list, Station or the title). In a window wider than 4:3 the title's and STATION's pictures (one 640x448 picture in two halves, banded stone, bar, painting, bar, stone) carry on past the frame (`pregame/wide.rs`, the client's own): the stone and the bars mirrored at the frame's edge, the painting's rows the picture's own stone, so the painting stands framed in the wall; the cuts are held to the disc's surfaces. Left out: the controller and language screens, the intro movie, the memory card's checks and boxes, the network interface's configuration, DNAS, customer service. The patcher runs (the row "the patcher"). | 108 unit tests, each with a negative control, and bugs planted that fail them (SETUP 8, STATION 5, creation 13, character select 4); STATION's renderer on the disc's own pages over a scripted server (the login's bytes and both answers, Save Account, a new account, a password change, the news); the race and class tables token for token against the decomp's `virace.cpp` and `viclass.cpp`; the decomp's native build running the real screens as the reference, shots side by side; live on go-eqoa-server, natively and in a page through the relay: from an empty config through the typed login, the news, the server list and character select into the world; accounts made with Create User Name; characters made through creation, listed and deleted; a logout back to the server list and in again. The world's renderer is unchanged by it (`shot` PNGs byte for byte before and after). |
| the patcher | SETUP's Verant patcher (`eqoa/src/patcher/`, out of `decomp/modules/setup/src`), run as `RunPatcher` runs it after the title's Play and before STATION, in its window (`pregame/setup/patchwnd.rs`: `VIWndPatcher`'s "Update" with its status words, the bar (`VIUIWindow::DrawProgress`) and the card notice; Done's View Messages and Play; the failure box's Restart, back to the title, where a PS2 reboots; the cancel box on No; `VIWndReadMessage`'s release notes, seven rows at a time, opened by themselves when the patch changed files). The manifest is `data\psvrpath.dat`'s path on port 7000 of the server Network Setup keeps (`EQOA_PATCH_PORT` for a test server), fetched with `VUrl`'s exact request (GET with Host alone) and judged by its rules: Content-Length mandatory, case-sensitive and met; every file gzipped (`Http_get`: the header skipped, raw deflate); a file judged by SIZE unless the distribution says UseCRC, fetched whole, its CRC checked after every download; deletes after downloads; a Restart file cancelling the rest; nothing written unless all of it succeeded. The card is the server's own folder (`servers.rs`: `<config>/servers/<host>/`, the files flat as the PS2's `BASLUS-20744EQONLINE` holds them, and `patch.json`, the last finished patch's record): each server keeps its own, the user's word (2026-10-23). Past the patch the game's words are the folder's WORDS.TXT (`Res::set_server_words`), the disc's again at the title. A patch port that does not answer plays the folder as it stands, with a notice when it has a patch, straight on when it has none (the client's: a PS2 fails there). Natively on a thread (`pregame::link::patch`); in a page (which cannot reach port 7000, nor fetch http from an https page) over the server's own web server: `patcher::web` fetches the paths the manifest names from `https://<server>/<path>` and plays `run` over what was fetched (`patcher::replay`) until it asks for nothing new, only that last play writing the folder, which is the origin's localStorage (`servers::page`; the install id kept there too). The page hands the game its host's name, not its address, so the https fetch has a certificate to match. A server whose web server does not serve its patch files is unreachable, and its folder is played as it stands (the manifest answered with an error, a 404 page as eqoaclassic.com's, or no answer in 10 s, as natively a patch port that does not connect in 10 s; a listed file the site lacks still fails the patch); only the play that stands is logged, the plays before it answering what was not fetched yet with nothing. A run that keeps nothing (the test commands) patches nothing. Not here: the delta download (`NeedsPartialPatch` is 0 on a PS2 too), a Restricted distribution's file, DNAS. | 22 unit tests with negative controls and planted bugs that fail them: VUrl's request and Content-Length (every split of a reply), gzip and the uncompressed 0-byte image, `FindPatchImage`'s match, a first patch's requests and folder, a second with nothing to do, UseCRC against SIZE, a bad CRC writing nothing, deletes after downloads, Restart, an unreachable server against a 404, the window's keys and pointer, Play to STATION through the stage; live against go-eqoa-server's patch port (six files, each byte for byte the manifest's CRC and size; a second Play with nothing to change; a dead port's notice) and, read only, the reference server's (its six files identical to its patch of 2026-10-15, its notes shown). |
| the server's patch | A server whose patcher delivers an S2 (the reference server's) has its players run the retail disc as S2 makes it (`s2.rs`): the S2 in the server's folder checked as the reference server's SS stub checks it and applied as it applies it (its records, then the RLC1 relocations), each feature read at the address S2 hooks, a hook absent or not the shape its reader knows leaving that feature retail's; with no S2 in the folder, or one the stub refuses, everything is retail's, as before. What it changes here: the armour tints (`vi::cust::Tables`: the reference server's 30, the clamp gone), the set clamp (set 9: five CHAR.ESF surfaces registered under the patch's own DictIDs, `esf::Library::alias`) and set 9's helm (set 4's), robes 4 and 5 out of its art file (`ss-art.csf`, in the library after ADDART.CSF; robe 0 without it), the damage number's colour (three bytes after 0x00DB's body), the Auctions window's Max. Level (60) and what it sells (`VIWndAuction::CanSell`'s stack test as S2 rewrites it, `s2::StackTest`: a stack sells on the reference server, F3 20261024-113115), a guild's cap (`CanInvite`'s: 255 where the game has 128), the world table (8 worlds; one no disc carries comes whole out of the folder), the game's words (the folder's WORDS.TXT first), and CLIENT's data as S2 leaves it (`client_image::ClientImage::patched`): the Group menu's Search, Register and Unregister (0x1503, 0x1504). Search opens S2's own window (`searchwnd.rs`, F3 20261023-194630): its filter (race, class, the lowest and highest level, opening on the player's own range as S2 sets it, from about three quarters of the level to a third over it), 0x1502 asked with it and answered by 0x1501/0x1500 (kept whether the window is up or not), eight rows sorted by a column (L1 and R1, or a heading clicked), the selected player's Location and Group lines, ✕ a tell, □ an invite; while it is up it has every key and holds the player and the camera, and the HUD's menus are hidden; the HUD itself stays drawn under it and the world round it (S2 skips the HUD and lays its full-screen backdrop: the client's, as round Start's windows). Its words and tables are read out of the patch where its code names them; a build of another shape shows the search in the game's who window instead, asked for the player's levels too (`playersearch.rs`). What the live S2 tells the server is sent as it sends it (the user's call, 2026-10-25: the reference server refuses a vampire's Sanctuary, "memcard patch 0 outdated", to a client that does not): the shard connection's hello (`s2::Hello`, read off S2's cave: DiscVersion 21, the boot patch's SS block word, 3 as the reference server's disc patch has it now, the patch's build, 0x31, and the 28-byte device block, with no hardware address, as S2 sends from a PS2 whose network query finds none, and an install id minted once and kept as `ii` in the server's folder, as S2 keeps it on the card; the login connection's hello stays 18, as on a PS2) and UseSkill's 11 more bytes, S2's record of the pad (`s2::Presses`: when the last pad key was pressed, the frame, that key's hold the time before, whether the press was the player's own, the key), kept from this client's own input (the pad's keys through `SetKey`, the keyboard's arrows and E and a click on the HUD's menus as the pad keys they stand for; a script's presses are not the player's). The July S2's hello (19) is not sent: our own server takes 19 for that S2 with its hard-disk loader after it and would offer that loader's 30 worlds. Not taken: S2's sort of the retail who list (the client's own ○ sort stands), 0x07E1's heap lines, 0x1505/0x1507, its PS2 memory layer. The session's rules are `s2::get()`; `EQOA_S2_DIR=<folder>` plays by a folder's S2 | `s2`'s tests against the reference server's live S2 (2026-10-15), its July build and our server's (`$EQOA_S2_BUILDS`, else beside this repository; skipped when absent): every feature as the notes measured it, the hello and the record of the pad read off the live S2's caves (the July build's and ours, 19 with no device block, not taken), the hello's bytes and the install id's file (minted and written, read back, a short file minted over; retail's rules and a part this client cannot make send retail's), S2's record as its caves keep it (a stick's key and one past the buttons the controls), 0x0032 with the record and without (retail's rules, the control), ConnectShard's hello and retail's 18 (the control); live on the reference server (2026-10-25, the user's account): the shard hello 42 bytes, DiscVersion 21, answered and played on; Sanctuary's 0x0032 22 bytes, and Sanctuary taking the vampire to world 7 (`SECRETS.ESF`, the reference server's second Secrets in S2's table), the refusal gone; the stub's refusals on patches built in the test, retail without a patch (the control); `vi::cust`'s tables (robe 4 in tint 20, a robe without its art, set 9, the helm, retail's tables equal to `apply_look`; three planted bugs each fail it); the Group menu read through the patch from the disc's CLIENT (8 entries without, 11 with, reached from the start menu); set 9's five records surfaces in CHAR.ESF; a world out of the folder; the folder's words; the damage colour and the Auctions level in play, each with its control. `searchwnd`'s tests: the level range (S2's at every level; the stand-in's 1 to 60 the control), every word and table read out of the live S2 (no patch, and one pair moved off its register, refused), 0x1500's fields by the body's length, the sort by each column, the filter's and the list's keys, the lines' formats, the pointer (nothing to hit before a draw), where each text is drawn; in play, the live S2's Search opening its window with nothing asked, its Search asking 45 to 60 for a level-60 player, △ letting go, the search flag alone the who window. Live on the local go-eqoa-server with `EQOA_S2_DIR` at a copy of the reference server's patch: the Group menu's Search, Register (word 1815) and Unregister; the window at 640x448 and 1280x720, opening on 1 to 4 for a level-1 character and 45 to 60 for a level-60 one, then (`EQOA_SEARCH_FOUND=12` standing in for the answer go-eqoa-server does not give) the list scrolled, a player's Location and Group lines, the tell's chat line, all of it by clicks too; robe 4 drawn out of ss-art.csf in tint 20 and set 9 in CHAR.ESF's plate, retail's robe 0 and bare body beside them |
| `eqoa play` | On a server: the world streamed around the player, seen through the game's camera (`VICamera::Init`'s 55 degrees of the picture's height and the frame's 10/7 across a 4:3 picture, carried on past its sides in a wider window and past its top and bottom in a narrower one (the width's view the game's there: two windows side by side had kept the height's 55 degrees, the world drawn larger by the window's height over the frame's, F3 20261023-203207), `walker::projection`; until 2026-10-23 45 degrees, a quarter too close: the start menu's view cut a dark elf's head, F3 20261023-091325), NPCs dressed, armed and animated between updates (each in the body `VIEntity::GetModel` gives: the channel's second model, bytes 32-35, in its model's place when the server sends one, kept as `Changed` keeps it, so it is drawn at once and, cleared to 0, stays drawn until the model itself changes (`ReadUpdate` hands `Changed` the old `m_model`, not the old `GetModel()`), or the entity comes from another dimension; the collision actor is of the same body; until 2026-10-29 the second model was read and never used), name plates (`VINameSprite`'s two phases in the game's Arial), chat (0x0A7A/0x0A7B in, and 0x00CE, the server's error line, in red; `ChatLine` out: `/say`, `/g`, `/gu`, `/s`, `/t`, `/r` on their channels; a command it does not know goes to the server as typed, the client's own as the reference server's S2 forwards them (the game answers word 826 itself), so a server's commands take a slash: go-eqoa-server's GM `/goto`, `/summon`, `/spawn`; the profanity filter's state, 0x0045, as `Msg0045` shows it), targeting (`CycleTarget`, 0x0010, its order measured through the game's 4:3 camera in a window of any shape, as `TargetCentre`'s, F3 20261026-154639; `TrackTarget`'s selection rings, UI.CSF's "Selection_Rings" drawn over the scene with the Z test off at the target's slot 4, eased to its con colour (0x0010's second byte), `rings.rs` over `render::overlay`), attacking (`ToggleAutoAttack` held, 0x000F and the 0x40's byte; the server's refusal of an outmatched fight, 0x077A: word 1196 in red, auto-attack off and 0x077B back). Talking (`InteractWithTarget` on Q by the npc's flags; the reply 0x0046 through `VIClientText::Expand` into `VIWndPrivChat`'s box, queued as `m_dialogs` is; Enter answers it). Teleports in the world (0x00B2: `Msg00B2`/`Respawn`, answered with 0x0049, landing on the floor `Respawn`'s cast finds from 3 over the server's place to 3 under it, not a roof over it; before it `SetMode(0)` over whatever window is up, the start menu closed with the play camera put back, so the follow orbit lands behind the player and not the menu's framing of the character, F3 20261028-021802; coach travel and GM `#tele` both arrive this way; another world's file, by `gWorldInfo`'s six disc paths, replaces the world and the walk begins again there, on the floor the same casts find: Freeport to Odus by `#goto`). The world entry stands the player where the dump puts it (`Msg000D`'s `SetLocation` at its place, no floor looked for), so a login in a house or a cave comes back inside it; until 2026-10-23 every arrival stood on the topmost floor there, the roof or the land over the cave. Every move and world entry is covered by the loading screen (`VIClient::LoadingProgress`, `loading.rs`), as `EnterWorld` covers its `StreamFillCache`: the logo and the bar out of UI.CSF's "sheet1" and the atlas (the Frontiers layout; the bar is art, the game measures no progress) and UI.CSF's "Loading_Gears" turning in the corner through the camera's projection (kept at the right side in a wider window), over black, up until the zones round the arrival are in and drawn (`stream::Streamer::settled`: within 900, measured flat for the read and whole for the GPU, every zone uploaded at once meanwhile), the walker held there and put down on them after; 60 s at most. Natively a load is a frame or two, in a page as long as its reads (F3 2026-10-21: a coach ride's arrival was a blue void until its zones came). A dump in play (`Msg000D`: a respawn is one, at the bind point) puts the player at its place as the world entry does, then ends a death; a warp does not. The player's own body is hidden as `UpdateGame` hides it: in first person, in the follow camera when the camera is inside the head (`m_p00088`), and under npc flag 0x200; an invisible creature's (`ApplyLook`'s `Flag1`, state byte 154's bit 1), the player's too, has its skins hidden (`SetSkinsVisible`), what it holds, its helm and its name kept. The run speed is the server's as `UpdateGame` takes it: the dump's `m_speed`, then 0x00F8's and Class Mastery's 5 and 6 through `SetSpeed` (its walk speed 3, or 0 with a run speed of 0), 1.05 times it while following (the reference server: 8.833333, 11.483333 under Spirit of the Wolf); until 2026-10-23 the walk kept its own 8.83 and no speed buff moved it. Creatures are solid as the game makes them: every entity is an actor in the collision world (`VIEntity::CreateActor`, placed where it is drawn as `Extrapolate` places it, `Play::place_actors`; the player's own, `place_self_actor`, at the walk's committed place), of its model's sprite whether that draws anything or not (`VIClientPart06D00::LoadRes`; model 0 is the null sprite, nothing), so the walk stops at players, NPCs and signposts (an NPC with a character's model) and slides round them, at a character's capsule grown by the walk's sphere (`VICSprite::Collide`, the walk's `VISceneFilter` passing over only the player's own actor); the floor and camera probes pass through them, a corpse lets the walk through, and so does a creature the ignore list names (`RefreshCollision`, again at 0x1003-0x1005); the other players' walks stop at the player and at each other the same way; until 2026-10-24 the walk went through every creature. A creature with nothing to draw is solid too: the reference server's blockers are CHAR.ESF's 0x6F412342, a SimpleSprite with an empty prim buffer and a collision buffer, a closed box 5 a side about the entity's place (times its scale) whose faces point out, so a walk stops at it from outside and leaves it freely from inside; until 2026-10-29 such an entity had no actor here (the actor was made with the drawn body) and players walked through them (F3 20261028-233048). Server-driven actions (0x0775) and the level and experience (0x0020). Groups: `InviteEntity` (0x0625), the invitation's prompt (0x0773), `AcceptInvite`/`DeclineInvite`, leave/remove/disband, the roster (0x0772) and the members' health and place (state channel 0x40). Summons and resurrections: 0x00D3's Yes/No box (`Msg00D3`: the caster's name, then word 610 or 611, run together as the console runs them, put up over whatever window was open), answered with 0x00D4 (`SendD4On`/`SendD4Off`). Abilities: the dump's list kept by 0x00B3/B4/B5/B6/B8/CD with `Msg00B4`..`Msg00CD`'s rules, used from the HUD's menus as `Send0032` (token, slot, target). Keys are the game's own keyboard (`VIWndGame::OnKeyDown`/`OnKeyUp`, `VIWndHUDMenu::OnKeyDown`, the codes `VIKeyboard::Read` gives) where they do not collide with walking on WASD, the user's choice (2026-10-20): WASD walks (the client's), the arrows are the quick menus' d-pad (up and down the selection, left and right the menu) and E uses it (the game has W/S/A/D on the quick menus and the arrows walking), Home and End orbit the follow camera, Page Up and Page Down pitch or zoom (`UpdateControls`' `m_keys[21..=24]`, `controls::Client::keys`); Space attacks, Tab targets the next creature, ` or ~ cycles the player, the group and the pet (L1's `CycleTarget(1)`), 1 to 6 pick the player, the group's others and the pet (`SelectTarget`), Q talks, X toggles autorun, C held scrolls the chat box's history (as R2), Enter (as R3) or `/` opens the say box, the edit box R3 opens (`/` begun with "/"), R and T with `/reply` and `/tell` (`Play::chat_key`; a plain line before the HUD is up); Z opens the quick-chat menus as L2 does (below: the arrows are their directions there, held to edit, Enter the chat line and in the editor X, as E is, Escape, Backspace or Z back out). The client's own beside them: I/J/K/L a right stick, F5-F8 the group's actions, F11 full screen (natively the window opens as it was last left: its size, place, monitor, maximized or full screen, kept per window in the config directory's `window.opt`/`window-<n>.opt` by `winplace.rs`, a place no monitor shows any more dropped, F3 20261024-063145), F1 the options' Controls page (the row "the options": every key here can be moved to another there, and its last lines say which key is which button in a window: ✕ Enter or E, △ Escape or Backspace, □ Q, so a trade's Confirm Trade is Q; in the corpse's window Space is ✕ too, as the attack that opened it is on the pad, F3 20261029-024647). Without the HUD (no TEXTURES.TXT) the chat log and the target's name are drawn plainly | live against go-eqoa-server; `eqoa playshot` with `EQOA_CHAR`, `EQOA_SAY`, `EQOA_TAB`, `EQOA_TARGET`, `EQOA_ATTACK`, `EQOA_DIE` (0x005E then, client side) drives it headless, `EQOA_LOADING_HOLD=ms` (in a page `?loadinghold=ms`) holds the loading screen up that long for a shot; `own_actor_shown`'s arms by unit test with a control; creatures' collision by `walker::tests` (a run at a signpost: stopped 1.1 short of it, slid round it 0.6 off the line, never within its capsule, the player's own actor changing nothing; the control runs through), `place_actor` over an entity's time in a slot (`play::entity_actors`), and live against a private go-eqoa-server: stopped 1.1 short of Freeport's Sign Post and 1.2 short of a standing player, where the build before ran through both; a blocker by `play::entity_actors::the_player_stops_at_a_blocker_that_draws_nothing` (a run through `place_actors` stopped at the box's face less the walk's sphere at scale 1 and 2, an entity of model 0 nothing to it; the build before ran through) and live on a private go-eqoa-server, an NPC of model 0x6F412342 6 ahead: stopped at z 15697.6 (its face 15698.2), where the build before ran on to 15721.1, and the decomp's native build (the decomp's CLIENT) on the same server and run stopped at 15697.6 too; the loading screen by `loading.rs`'s tests (the 2D half blit for blit and its original-game control, the corner's place at 4:3 and 16:9, the wait, the gears off the disc turning inside the corner) and `stream`'s `settled_round` (a planted whole-only measure fails), live natively (a far `#goto` across Tunaria, Lavastorm and back) and in a page at world entry, WebGPU and WebGL2 |
| `vi` (characters) | `VICSpriteCust`'s tables and `ApplyLook` (`SetRobe`, `SetArmorSlot`, `SetHair`, `SetFace`) over a CSprite's 19 text slots; items and the helm attached at their nodes (`AttachItem`, `SetHelm`), items only on a sprite whose header says it holds them (`Init`'s `npc`: a creature a form or an illusion makes of a player holds none, its weapons still on its channel); creatures between updates (`ExtrapolateMove`/`ExtrapolateGround`, and a player's own `VIWalkControl` via `SetUpdatePhysics`) | by eye on a live server: Freeport's NPCs in their armour, helms, faces, hair and weapons. Which sprites hold items, on the disc (`vi/tests/csprite_items.rs`): every race's model, neither creature the reference server turned a bard into (`pcaps/`). The tables are the decomp's constants; the oracle has no raster to apply them through yet |
| `vi` (combat, words) | `GetSwing`, `SwingEffect`, `SwingDelay`, `AttackAnim` (`vi::swing`), `VIHashResourceID`, `VICSprite::SetAction`, `VIStringTable` (WORDS.TXT); in `eqoa play`, `AutoAttackTick` with `TargetInRange`, `CheckPower`, `HasAmmoFor`; after a weapon swap in a fight (the swing a due tick makes changed) the swing timer follows the server's rounds, the client's own (`attackclock.rs`: each round's first own hit puts the next swing where a fresh press would, one server round on; no swap, the game's timer) | **the swing tables equal the decomp over their whole domains** (175,180 entries; oracle op 800 loads CLIENT); `SetAction` in the animation oracle's script; the string table's rules by unit test. The swing's spell effect (`SwingEffect`) is cast through the spell effects (`spells.rs`) |
| `vi` (spell effects) | `VISpellEffectSystem` (24 playbacks, handles, the minute's backstop), `VISpellEffectDriver`, `VISpellEventDriver` with all 17 event types (emitters placed at an actor's node or orbiting it, motif blends, attractors, actions and attacks, waits on an action, the clock, the cast time or an animation's "Spell FX" trigger, projectiles in their four flights, lightning at the target, sounds and sprites made and moved, camera shakes, rumble), `VILightning` (`vi::lightning`), the 0xC200 record; in `eqoa play`, `CastingCombat` (0x00B1), `Msg0776` and the player's swing (a swing's attack event plays the hand as the creature's sprite holds it: an empty hand 11, hand to hand, as `VICSprite` starts and detaches, and every hand of a sprite that holds no items; a held item's type off the entity channel, the player's off what the dump says is worn), a ranged swing's projectile (`ApplyItems`' second model, which `AttachItem` keeps for the second hand alone: a bow's arrow 0x845FECDD, a crossbow's bolt 0x08F54A95, a thrown weapon itself; the first hand's is the scene's null sprite and is shot first, so a creature with anything in its first hand shoots nothing seen, and a sprite that holds no items, a form, none) flown as an actor of its own, drawn (particles, lightning strips, the projectiles in flight: `Spells::flying`, `Play::draw_projectiles`) and the sound sprites they make heard (`UpdateSoundEmitters`' second half). `EQOA_SPELL=n` with `eqoa shot ... walk` casts SPELLFX's n-th effect offline, `EQOA_RANGED=7`, `9` or `10:<DictID>` with it a ranged weapon in the caster's second hand | **call for call against the decomp**: the decomp's native build's `build/oracle_spell` (the spell, particle and lightning TUs over a fake world) and the same fake here (`tests/oracle_spell.rs`): all 238 SPELLFX effects, 16,000 frames, 46,895 world calls, 511,901 lightning strip records and 3,512,650 billboards equal bit for bit; a planted record, a longer wait and a changed world rule fail. In the client by eye (`EQOA_SPELL`); its strips (the lightning, and the weapon trails) are drawn by the world's billboard pass alone, the bolts lit as the strip program lights a vertex (`VILightning::Render` runs inside the spell effects' `Process`, before `VIScene::Render`'s `EnableAllLights(0)` for the trails: the ambient, the sun by the raster's normal, which only the light shafts and falling leaves set, and the point light; `spells::light_bolts`, its test against the strip program's sum, the unlit bolt the control), the trails their own colour, after the sky's, and in it after the particle system's billboards and the shadows and before the weather's, as `VIScene::Render` draws the spell effects and `VITrailFxRender` (`render/tests/overlay_order.rs`: a particle, a strip and a weather billboard on one pixel; `render/tests/strips.rs`: a bolt under the sky's billboards; the sky's pass, its view's translation zeroed, had taken them, so no bolt or trail was seen in the world until F3 20261026-041245, while the preview, which has no sky, drew them); live on a go-eqoa-server of one's own: a GM's `#fx 0x0B67DB25` from the player to a training dummy and to another player, and another player's seen, in shots. The projectiles (`spells::tests`): off the disc, Range1 cast by a human with a bow flies the arrow from the next frame to a target off its heading, nearer each frame, pointing at it, and lets it go there (a planted transform without the flight's angles and a projectile never found fail); a weapon in the first hand and no projectile at all fly nothing seen (the controls); `SecondModel` and each hand's projectile against controls. Live on a go-eqoa-server of one's own (a test bow, arrows and a throwing knife on a character in a copy of the database): the arrow and the knife fly from the hand to a training dummy's chest, by eye. The animated sprites an effect makes (`NewCreateSprite`'s copy of an HSprite: 0x1DAEB5B7, the warrior's Furious/Frenzied/Desperate Defense, makes 0xB72087E1's flame column, and 0x4DB80385 the two green spirits 0xA09C0316 and 0x3BC88851, each a skin over a 45-node skeleton) are posed and drawn (`Spells::pose`, `meshes`): each record read once, a copy restarted as the effect asks (`EraseAllPlay`, then the default clip once, looped or as the clip says, from then), posed every frame at its actor (`VIHSprite::Raster`: a mesh at its node's world under the centre transform, a skin with the skeleton's blend matrices, the skin attached as `AttachSkin` attaches it, without which the blend matrices stay zero), gone with its actor; checked by `spells::tests` (the column on node 1 growing from a quarter of its size, both skins over 45 matrices; the controls: no skin attached, before the event and after the end) and live against the decomp's native build on a go-eqoa-server of one's own (a GM trigger playing each visual on the player: the column and the spirits as the game draws them, absent before). Not ported: the fade (unused on the disc); the effects have a particle system of their own |
| the pad | The game's own controller, `VIConsole`'s pad and the client's use of it (`input.rs`, `controls.rs`): libpad on the host, port 0 every source OR'd as the decomp's native build's `platform/pad.c` ORs them (the gamepads natively through gilrs (SDL's layout) and in a page straight off the Gamepad API (`padmap`: the spec's standard layout; Firefox on Linux's own, which reads evdev and takes its codes at their word, so a pad xpad drives (a name with X-Box or Xbox, or a vendor xpad takes by interface) comes with X and Y swapped and its triggers on axes 4 and 5 (Firefox gives an axis as 0 until it first moves: xpad's count once moved, any other pair once both have read -1 together, as a generic HID pad's right stick sits there); no mapping positionally, or in xpad's joydev order when axes 2 and 5 rest at -1 (not where 5 is a hat's: a PS3 pad's right stick left with its d-pad up turned it so for good); `?padxy=swap|keep` overrides), all positional, A ✕, B ○, X □, Y △, Back Select; the triggers past a third as L2/R2; a script, `EQOA_PAD`). A d-pad that is a hat switch (most third-party PS3 pads': 2026-11-10, "some third party ps3 controllers dpads arent being registered") is the d-pad wherever it comes, a diagonal both of its sides: natively gilrs's d-pad buttons where its filter makes them of the hat, else its DPadX and DPadY axes (a mapping with a part of the hat, a pad with both), else the hat's own axes by their codes where the mapping (SDL's, made for a pad of the same USB ids with d-pad buttons) names neither (evdev's ABS_HAT0X/Y, Windows.Gaming.Input's first switch, IOKit's usage 0x39; `input::GilrsRead`), all three OR'd, one press; in a page by its HID usages at axis 9 in Chromium outside Linux and in Firefox on Windows (read as the standard layout before, its d-pad on buttons it lacks), on the last two axes for a pad with too few buttons for a d-pad at 12 to 15 through joydev (Chrome on Linux) and Firefox's evdev (a pad with no BTN_GAMEPAD), once they have rested at 0 together and given only -1, 0 and 1, and on the one axis Firefox on macOS lists it at, once it has rested past 1 (`padmap::Dpad`); Safari shows a page no such hat. A controller no mapping knows is read by its buttons' numbers as most PlayStation-style pads number them (`bit::NUMBERED`: □ ✕ ○ △, L1 R1 L2 R2, Select, Start, L3 R3; gilrs's own layout on Windows): on Linux a HID joystick's BTN_TRIGGER on, which gilrs's own layout names none of, its right stick on Z and Rz; on Android Generic.kl's BUTTON_1 on; on Windows, one with fewer than six axes (X Y Z Rz) has its L2 and R2 on its 7th and 8th buttons and its right stick's up and down on its 4th axis, which gilrs's own layout (a DualShock 4's six) made L2, held whenever the stick rested. A bug report's note says each controller, how it is read and where its d-pad came from (`input::note`), each stick axis scaled by 1.33 and clamped as PCSX2's DualShock 2 is by default (a modern stick runs in a circle, a DualShock 2's nearly fills its square: a full diagonal runs). A button pressed and let go between two frames is not lost: each source keeps the presses it saw since its last read (`input::Latch`: gilrs's events, every report HID's drain reads; XInput answers only the state at the moment it is asked), down for that read and up the next, a tap a frame long, taken every read whether the window reads that controller or not, so none waits for a later window (F3 20261025-111324). Before that a gamepad's stick goes through the host's radial dead zone (`input::STICK_DEAD_ZONE`, 0.3 of the stick's travel natively and 0.37 in a page, the edge a page had through gilrs; `?deadzone=` in a page, `EQOA_DEADZONE` natively; a script and the touch pad are exact): `ScaleStick`'s dead zone ends at 0.236 after the 1.33, and a modern stick may rest 0.24 to 0.265 off its middle (Microsoft's figures), a worn one further: one resting past the edge walked the player sideways or turned it slowly with nothing held (F3, a PowerA pad in Chrome; until 2026-10-20 a page read the pads through gilrs, whose own radial 0.1 put this edge at 0.37 of the travel there). `VIPad::Read` once a frame (a pad lost reads as all zeros, as `VIConsole::GetInput` clears it), then `VIClient::PadKeys`: each field whose zero-ness changed is key `128 + i` to `SetKey`, which hands it to the window that has the keys: the edit boxes (the soft keyboard), the NPC, bank, support and mail windows, the start menu and every window it opens, the dialogs; in play `VIWndGame::OnKeyDown`/`OnKeyUp` (Start the start menu, Select the camera style, ✕ attack held, □ talk or the target's details held, △ let the target go (`ClearTarget`), R1 the next creature in view, L1 the player, the group and the pet in turn (`CycleTarget(1)`, each cycle starting from its first when changed to), the d-pad and ○ the HUD's quick menus, R3 the chat line in the edit box, L3 autorun (`ToggleP74`, "Autorun: On"), R2 held the chat box's history (`VIWndChat`'s scroll, mode 33: up and down, repeating), L2 the quick-chat menus (the row "the quick chat")). L1 or R1 held 300 ms on in play (` or Tab, a key's repeat nothing, as the PS2's keyboard has none) is the manual camera (mode 38, `VIWndGame::OnDrawSelf`'s hold, `BeginManualCamera`, `Play::manual_frame`): the eye goes to the character's own (the actor's place, the race camera's `m_p34` above it), looking the walk's way or, from the orbit camera, the view's, blended in over 0.2 s (`VICameraEffect::Apply`'s cosine-eased slerp; at once from first person; nothing from the free orbit, mode 1), the body hidden once it is all the way in; the right stick looks (`UpdateControls`: 0.05 a frame of the game's at full tilt, `controls::Client::step`; the pitch turned round by Camera Pitch Axis in every camera, short of straight up or down), and the body turns to the look once it is about 18 degrees off (not in the orbit camera); walking, autorun and the camera's own controls are locked (`UpdateMode` 38 leaves `SetP06DC0(0, 0)`); the HUD stays as in play and its quick menu keeps the keys (up, down and ○; left and right switch nothing, `hudmenu`'s `switch`). Each frame of the game's the creature nearest the middle of the game's picture is the target (`TargetCentre`: a character by its slot 4, the selectable ones in view, not the player, the pet or one of a player's side; none when there is none; in a wider window measured in the game's 4:3 picture and found in the whole view, `centre_choice`) under the crosshair (`DrawReticle`: ADDART.CSF's AT_Reticle.tga in the frame's middle, full on a new target, fading back to half). Let go (or R3, Enter, /, R, T, a quest stage's dialog) is `ResetView`: the walk facing where it looked, the camera back behind it, blended out over 0.2 s. A drag of the mouse or a finger aims with it (`mouse::aim`, the client's: an angle a pixel, as first person turns by it). The client's own besides: a manual camera that a window's `SetMode` took mode 38 from (a teleport, a respawn) ends there, where the PS2 leaves the eye until the next look. `UpdateControls` (`controls.rs`) on the sticks in every camera mode: first person and the follow camera move, turn on the right stick and pitch; mode 1 turns on the left stick and orbits on the right; the orbit camera moves relative to the view, orbits and zooms on the right stick (swims under liquid); the options' Camera Pitch Axis; facing the target while fighting and for a second after a swing; autorun until the stick passes 0.7; the player's own cast walks (`CastingCombat`'s window); the start menu's framing locks movement and the camera; follow (`ToggleFollow`, the quick command or `/follow`, on a targeted member of the group: turned to, the camera orbiting round in the follow orbit, run at, walked to within 6 and stopped at 3, turned to first past 60 degrees, pitched to it under liquid; ended by the attack, the stick past 0.7, the member gone, a death or a teleport; 1.05 times the run speed meanwhile, the speed being the walk's own, as the client applies none of the server's); 0x00FC roots (`IsTimedOut`, 8 s with nothing arriving, is ported but not applied: go-eqoa-server sends nothing while nothing changes, which would stop a player standing still; the reference server's capture is never silent for more than 2.6 s). The keyboard is a pad's sticks too (WASD the left, I/J/K/L the right; with the mouse's right button held A and D sidestep in the follow orbit too, the row below), and the game's own keyboard axes (`Client::keys`, `m_keys[21..=24]`) take Home and End (the follow orbit's turn) and Page Up and Page Down (pitch, the orbit's zoom); its arrows are the d-pad here, the quick menus' keys, because WASD walks (the game's keyboard has W/S/A/D on the quick menus and the arrows walking); the keys held are let go when the window loses the keys (another window, the report's dialog), each as its release would be (`App::let_go_keys`: Wayland sends no release at all, so the aim, C's history, Q's window and Space's attack held on, F3 20261024-085139), as the mouse's buttons are; a key already down as the window comes to the front (winit's synthetic press) does nothing until pressed again. A pad lost in play says so (word 1805) and stops the attack and autorun. The edit boxes' face is the game's one `sPadOnly`, set each frame: a keyboard in use with the options' Soft Keyboard on shows the compact legend, a pad or a touch screen the soft keyboard. Rumble: the spell effects' vibrate events (`Rumble`: the small motor, or the large one at a level, for its time, with the options' Vibration on) through `VIPad`'s motors to gilrs's force feedback natively and the Gamepad API's dual-rumble in a page (`window.eqoaRumble`). `EQOA_PAD_TRACE=1` prints each key as the game gets it; `EQOA_GAMEPAD=0` reads no controller. Which controllers a window reads is its Controller Focus (the Extended page, `input::pick`): Auto alone reads every one, as the client always did (on Windows while it is in front, as Windows.Gaming.Input gave them); with other windows of the client open on the computer (multiboxing, `multibox.rs`: each takes a place, the first free, a lock file in the config directory's `windows/` held while it runs or a Web Lock in a page, one place a program whichever of its threads asks (it was each thread's: the world's loader took a second at the world's entry), let go as the window's loop ends, before the teardown, and says beside it the controller it reads) one each, worked out alike in every window: a Pad's first, then each Auto window keeps its own (and waits 15 s for it when it goes, so a controller waking comes back to its window and no other moves), then the first window the first controller, the second the next, or the first nobody reads; read in front or not. A window in the back keeps its pace: natively the program asks the system not to slow it there (`nothrottle`, at the start: on Windows power throttling off for its speed and its timers, as `powercfg /powerthrottling disable` does; on a Mac an activity, user-initiated and latency-critical, held for its life, so no App Nap and no timer coalescing, idle sleep still allowed), and the log's focus lines and a report's state say how fast a window drew in its last stretch in the back (`arrival`; a tester, 2026-10-27: "if multibox, background window has low fps"). Window reads every one while the window is in front, Pad 1 to 4 that one (several windows on the same Pad are all driven by it at once: one controller for several windows), Off none. The controllers' order: on Linux by device node (the order the system made them in), on Windows XInput's players first (the Xbox controllers and those that pass for one, read through XInput, which answers a window behind another, as Windows.Gaming.Input does not), then the DualShock 4s and DualSenses read over HID (`hidpad.rs`: in front or behind, USB or Bluetooth or the DualShock 4's adapter, read only, a DualSense's report 0x01 by its link (the reduced one on Bluetooth at any length a read pads it to, the full one on USB), as Linux's hid-playstation tells them, not by the read's length (F3 20261024-204603); each pad's first report of every ID in the log and a report's `[controllers]`, by their interfaces' order; gilrs's reading of one passed over, its motors kept, and for 2 s while HID has not read one just plugged in; F3 20261024-165502), then every other controller, gilrs's, which reaches only the window in front; on a Mac the DualShock 4s and DualSenses first, read over IOKit (`hidpad/mac.rs`: each opened by itself and shared with every other program, its reports as they come. gilrs opens the system's whole list or nothing there, so one pad another program held alone left it with none, and it reads by the names a pad's descriptor gives, which the full reports of a Bluetooth pad, 0x11 and 0x31, do not have: petition 8127), then gilrs's; elsewhere gilrs's slot, in a page the Gamepad API's index. The motors are driven only on the controllers the window reads. The player's own buttons (the options' Controls page, `binds::PadEdge`, the client's): the controllers' buttons (gilrs's natively, the Gamepad API's through `padmap` in a page, and `EQOA_PAD`'s, which stands for a controller) each on one of the game's 16 fields before `VIPad::Read` (✕ and ○ swapped is the physical ○ arriving as ✕, 134, everywhere the game reads it) or on a row of the client's keys (targets 1-6, F9, Hide UI...; the field it left then has none, `binds::NO_BUTTON`), which presses that row's key through the keyboard's dispatch (`App::pad_rows`, `App::keyboard`; F3 20261024-145732, -164553); the touch screen's pad, which draws the game's glyphs, is left as it is, and the sticks stay sticks. While the page waits for a button the one pressed is its, and the game sees nothing of it until it is let go; the log says what was moved when the keys are read (`keys and buttons: ...`). The macros (the options' Macros page, `macros::Run`, PCSX2's `SetMacroButtonState`, `ApplyMacroButton` and `UpdateMacroButtons`): their triggers read the controllers' buttons as held (a capture's held back), their sticks past the host's dead zone, and L2's and R2's pull where a controller says it (`Report::triggers`: gilrs's, XInput's, HID's, Android's, a page's buttons' travel; at rest under 30 of 255, Microsoft's trigger threshold, `macros::TRIGGER_REST`; else the button); a stick's way in a trigger is the trigger's and at rest to the game (`Binds::mask_ways`). After the bindings and the touch screen's pad, the pad the game reads is set as PCSX2's is, each button and stick's way by the last to change it, a source's or a macro's; the triggers' edges and the fields (two a game frame: at the game's frame and half way, in their order by time) are taken at the game's frames, where the macros' turns reach the pad. A macro set up makes the pad read as connected from then on, so one run from the keyboard presses the game's pad with no controller there (before, the pad read as unplugged and its presses never reached the game) | `vi::pad` against the decomp (above); `UpdateControls`' calls per mode, the option, the locks, autorun, the facing and follow against the C by unit test (a recording walk), each with its counter-case; the host's dead zone by unit test (a stick resting at 0.24, 0.265 or -0.29 is a push to the game without it, rest with it; past it a push is unchanged) and in a page (`drive.py --gamepad`, a pad resting at 0.34: `?deadzone=0` walks the player round, the default leaves it still); three walks `shot` byte for byte as before (forward, into the river, an orbiting strafe). Live on go-eqoa-server through `EQOA_PAD` in a playshot: Start opens the start menu (its ✕/△ hints), the d-pad and ✕ the inventory, R3 the chat line with the soft keyboard and its pad legend, the left stick walks, L3 autoruns until the stick pulls back. In a page through `drive.py --gamepad` (a scripted pad behind `navigator.getGamepads`, read by gilrs): Start, the d-pad and A to the inventory, the stick walking into the sea; read by `padmap` since (by its fields: the stand-in is a plain object): button 2 □ (no swap there), Start the start menu and △ out of it, the stick running and let go stopping. `padmap` by unit test (Firefox's evdev layout with xpad's pad and with a DualSense, the standard layout, no mapping, Firefox's 0 before an axis moves, the tester's pad at rest through `VIPad`; each with its control, ten planted bugs each failing one) and live in Firefox ESR 140 (headless) with a uinput clone of the tester's PowerA pad (20d6:2005, xpad's ranges, its rest read off it): shown after a button, X □ and Y △, L2 and R2 from their axes' first press and not at 0.41 of the travel, 30 s at rest with the body, the camera and the position unchanged, the right stick orbiting and let go to rest. The keys let go on a blur in headless Chromium (Firefox fires no blur headless): w pressed, the canvas blurred, w let go on the body, the keys held empty and the run stopped. A DualSense found by gilrs natively (with rumble), idle: no key. Controller Focus and multiboxing: `input::pick` by unit test (alone, in order, one pad for two windows, a lost pad waited for, a spare passed over, a chosen Pad first, a shared Pad, each with its control), `multibox`'s places over real lock files, each window's setting kept beside the others'; live natively with uinput Xbox 360 pads (python-evdev) and two or three windows sharing one config directory (`EQOA_PAD_TRACE`: each press to its own window only; a pad unplugged and back, gone past 15 s, a chosen Pad 3, two windows on Pad 2, Window with the X focus moved); in a page, two windows of a headless Chromium seeing the same two stand-in pads (each its own, then the one left every pad again); on Windows 11 (GitHub's `windows-11-arm`, ViGEmBus pads: two Xbox 360, a DualShock 4) the same, the window behind reading its XInput pad, the DualShock only in front, nothing alone behind another program, two windows on Pad 1 both driven, Window following the clicked window. Since `hidpad`: its reports by unit test (DualShock 4 USB, Bluetooth reduced and full, the adapter; DualSense USB, Bluetooth reduced and full with its CRC; the hat, the triggers, the sticks; each with a planted bug), and on `windows-11-arm` with ViGEmBus's DualShock 4 (an Xbox 360 pad beside it, two Auto windows, run 40126690027): each press reached its own window, the DualShock's behind the other window too, and again after it was unplugged and plugged back in, with no second reading of it through Windows.Gaming.Input. A Mac's: `hidpad/slots.rs` by unit test, and on GitHub's macOS 15, Intel and Apple silicon (2026-12-29), a pretend DualShock 4 on Bluetooth (an IOHIDUserDevice): its reduced and its full reports read, a tap between two reads, its motors run and stopped, one held alone by another program read within 2 s of being let go, two pads at once; the control, gilrs beside it: nothing of a full report, and no pad at all while one was held alone. The bindings by unit test (nothing moved is every button its own field over all 65,536 sets, a swap and a three-way keep it a permutation, a press while awaited kept from the game until let go and pressed again, each with its planted bug) and live (the row "the options": `EQOA_PAD` natively, `drive.py --gamepad` in a page). The manual camera: `VICameraEffect`'s half against the decomp (oracle ops 250-253: `Apply` with its blend, `BeginManual`, `EndManual` and `Update` over 20,000 states, the object and the eye bit for bit; the blend without its ease, the control, differs in 6,031 of 6,174 blended cases; a 1e-6 slip in the ease fails at the second case); the look at 30 and 165 Hz (and stepped every frame drawn, the control, five times as far), the hold (200 ms not yet, a window up giving it up, the free orbit and no player beginning nothing), `BeginManualCamera` in every camera mode, `ResetView` (the walk's heading, the orbit behind, the blend out; no player, the control), the eye following the player and never left behind, `TargetCentre`'s choice (the game's picture's measure against the drawn view's, the control), the crosshair's fade at 30 and 165 Hz, the hidden body and the quick menu's keys, each by unit test with its control; live on go-eqoa-server through `EQOA_PAD` (R1 held 3.5 s and the right stick: the crosshair over the one creature in view, targeted; turned away, no target; let go, the panther turned to where it looked and the camera behind it). The d-pad from a hat (2026-11-10): natively by unit test (evdev's hat codes, Windows.Gaming.Input's nine switch positions and IOKit's nine values as gilrs-core gives them, gilrs's DPadX and DPadY, each of the eight ways; a d-pad sent three ways at once one press through `VIPad` and `PadKeys`; a pad with d-pad buttons as it was; Linux's numbered buttons and Z/Rz stick, Android's BUTTON_1 on, Windows' short DirectInput pad, each with its control), in a page by unit test (Firefox on Windows by usages, its hat at 9 and its rests; joydev's and Firefox's last two axes; Firefox on macOS' axis found by its rest; a stick's or a trigger's axes never the d-pad, a 16-button pad's buttons, xpad's joydev order kept for xpad's pads and not taken by a PS3 pad's hat, each with its control); live natively with a uinput clone of a third-party PS3 pad (13 BTN_TRIGGER buttons, X Y Z Rz, a hat; `eqoa rumble` with `EQOA_PAD_TRACE`, the Controller Focus on it) under gilrs's own layout and under three `SDL_GAMECONTROLLERCONFIG` mappings (the d-pad on buttons, half a hat, the whole hat): every way and diagonal as libpad's bits, the face buttons by number, the right stick on Z/Rz (before, per a gilrs probe on the same pad: the hat only under gilrs's own layout and the whole hat, no face buttons or right stick under gilrs's own); in a page in headless Chromium with stand-in pads behind `navigator.getGamepads` (joydev's 13 buttons and six axes; Firefox on Windows' by its user agent, the hat at 9): each way to the game's keys, the PS button no up, Rz the right stick's y |
| the device's ID | A server that asks (0x7E6A, after the world's entry) is told 16 random bytes this client made once and keeps with its settings (`device.rs`: `device.txt`, in a page `eqoa.device`), to tell a house's players from one player's windows. Nothing of the machine is read for it. A server that does not ask is told nothing. |
| the mouse and the touch screen | The PS2 reads neither; these are the client's, laid over the game's inputs. In play, the mouse (`mouse.rs`) is World of Warcraft's (the user's choice, F3 2026-10-21): a held button that drags takes the pointer (a page's Pointer Lock, asked for at the drag, within the press's activation, so a click never hides the cursor, and in the press itself once a browser has refused it twice running, `Mouse::lock_seen`; a refusal is a line in the log, not a problem notice: `web/main.js` catches the promise winit drops, F3 20261023-193535; natively winit's `Locked`), the cursor hidden and the look on the mouse's own motion (`DeviceEvent::MouseMotion`: a page's `movementX`, natively the device's counts), so no screen edge stops it; where there is no lock (X11, Windows) the pointer is `Confined` to the window, the cursor's moves are the look and it is put back to the window's middle as it nears an edge (`Mouse::recentre`: under X11's grab every raw motion comes twice); let go, the cursor is back where the press was; a window or the start menu opening, a lost focus, Escape (which a browser keeps to end its lock) and a death let go of it, clicking nothing. The left button looks round the orbiting cameras without turning the body (across the orbit angle, the view turning the way the mouse goes; up and down the tilt, from 45 degrees under the head to 75 overhead (`mouse::tilt`: in mode 3 the default pitch its own snaps go back to, so near a wall it still takes the game's alternate pitch); low, the ground pulls the camera in as the game's sweep pulls it in from anything, only as far as the ground needs, and it looks up past the body at the sky). The right button steers: in the follow orbit the body turns to the view as the hold begins, then the body and the camera behind it turn together, and the walk is on the body's own axes (`controls::Client::steer`, the client's: W and S forward and back, A and D a sidestep at the game's walk speed with its strafe animation, as first person walks; the camera is put back behind every frame, since the game re-derives the orbit from where the camera was, and where the game would swing it round to a clear angle it comes in instead, only as far as what is in the way needs (`camreach::come_in`; it came in to its closest until 2026-11-09, which in Freeport's well took it all the way in to the character); the mouse's heading wins over the fight's turn to the target); while the player moves (the keys, a stick, autorun: `Mouse::moving`) the left button in the follow orbit looks round as it does standing, and the run goes on the way it went (a GM's ask of 2026-11-17, World of Warcraft's left button): the follow orbit's walk goes the way the camera looks, so the view it goes by is kept as the look began (`Mouse::walk_view`, `controls::Client::walk_view`, handed to `ViewRelativeMove` in the camera's place; a GM's flight keeps the tilt it climbs by too) and the camera is held where the look puts it, against the game's drag round behind a run going another way, with no swing round (`camreach`, as steered); a run begun under the held button goes the way the camera looks then; let go on the move, the camera eases back behind the run (`Mouse::ease_back`: what is left of the way shrinking by e every 60 ms, at least 1.5 radians a second, about a quarter second from half a turn; ours) and the walk takes the camera's view again; a stop, the right button, a window or another camera let the view go at once, the camera left where it is (from 2026-10-25 until then the left button on the move steered as the right does, F3 20261025-044637). Both buttons run forward, steered, and nothing else walks meanwhile: the keys' and the sticks' walk are left out (`mouse::both_run`, a GM's ask of 2026-11-17: "It should override other movement keys"; A and D had added a sidestep, a diagonal, which the right button with W and A still runs); in the follow orbit A and D (a stick to the side in proportion) turn that run an eighth of a turn off the view instead, the body turned to its way and running with the run's animation, never the strafe's, the camera behind the view (`Mouse::lean`, `controls::Client::lean`; a GM's petition 5331, 2026-11-20). Steered, the camera is put behind the body (or the view) as each frame draws it before the camera's `Process` (`Walker::camera_behind_as_drawn`): with a diagonal under the right button the body had gone on a frame drawn's way across the camera's line and the view swung up to 0.4 degrees a frame (a GM's petition 2479). A body the mouse turns takes its run round with it, on a floor or in a liquid (the velocity's forward and sideways parts put on the new heading's axes, its fall kept; F3 20261025-163410, a tester's, the user's choice): the game's walk had braked against the old run, backed, stood and walked before running the new way, about 300 ms at 30 frames a second after a half turn; sticks and keys turn as the game turns. In first person and the follow camera either button turns the body at once (`mouse::set_heading`: full circles) and pitches it within the walk's range (in first person 89.4 degrees up and down, the game's `PITCH_LIMIT`; at a liquid's surface the pitch is the stick's dive). The Camera Pitch Axis option turns the pitch round (in the orbits the orbit too), as it does the stick's; with no button held the keys are as they were. The wheel zooms the follow orbit, in from where the camera is and out from the distance chosen, past the closest into first person (as P's style 0) and out of it back to the camera it left, at its distance and tilt (`mouse::Zoom`, `camstyle::zoom_in`/`zoom_out`, `Play::wheel_style`); the follow orbit zooms out to 11, the client's, where the game stops at 8 (`camstyle::FOLLOW_MAX_DISTANCE`). A wall pulls the follow orbit in as the game's sweep does (`MoveCamera`'s flag 4, at 23.5 a second, to 3.5, then its closest) and the game keeps that distance; here (`camreach`, the client's; F3 20261025-060553, the user's: "only zoom what is needed then zoom back out to where it was") a pull stops 0.1 in front of what is in the way when that is farther out than 3.5 (the sweep's sphere keeps it 0.5 off the surface; pulled again only once the obstacle comes 0.1 nearer, so it does not rock), and the camera eases back out toward the distance chosen as far as the way is clear (the distance the wheel, the stick's zoom or a style chose; from rest to at most 12 a second, 3.5 to 11 in about 1.3 s), following an obstacle out as the body moves; within 3.5 everything is the game's (the pull to 3.5, the alternate pitch, the angle hunt, its closest), and with nothing in the way the camera is the game's bit for bit. Something thin in the way moves it not at all (`camreach::PastThin`, the client's; F3 2026-11-09, the user, zoomed out in Freeport's well: "the posts collision make the cam zoom"): every sweep the camera makes goes on past a post, a pole or a beam narrower than its sphere is across (nothing within 0.5 to either side of where the sweep met it, a far side within 0.6 behind it), while a wall, a roof's underside, a broad trunk or a wall just behind a post stops it as before. A click targets the creature under it (`Play::creature_at`: of the creatures whose upright from the feet to the name plate passes within a quarter of its screen height, the nearest), a double or right click talks to it (`InteractWithTarget`) or opens its corpse; on the HUD a click uses a quick menu's row (its title bar the next menu), opens the chat line from the chat box (as R3), and targets the player, a group member or the pet from their frames (as L1's cycle). On the windows (`pointer.rs`, `Play::point`) a pointer is the keys each window takes. Every button glyph drawn is that button: the HUD's raster notes where each of the atlas's button glyphs went, with the words drawn after it (`EQOA_GLYPHS=1` prints them), so every legend ("✕ Select  △ Exit", "R2 End", "(R1)") is clickable; the side arrow (atlas 128) is not one, it points in as often as out. A window notes where it drew its rows, tabs and fields (`pointer::Hits`): a click selects a row (the move's sound) and a click on the selection uses it, as ✕; a popup's row, an option list's, a message's choice and a box's button are used at once, and a click off a popup closes it (a box and an editor keep it: what was typed is not lost); tabs, pages and the other of two lists step there with the keys that switch them; a value changed with left and right (the options' sliders, the trainer's points, Class Mastery's pages) takes a click's side of it; a digit picker puts its cursor on the digit, and above or below it is up or down; where a window's own move does more than move (the trainer's item list, the options' page rows) the click presses up or down to get there. A right click is △, the wheel (a notch a step) and a finger's drag are up and down. A pointer's keys go through a queue, one a frame, each held until the HUD's next frame has drawn: the windows' `KeyFlash` acts only on a key still down when it draws. Every window has it: the start menu and its sub-menus, the inventory (tabs, rows and their popups, the quick-slot column, the quantity picker, the destroy box), the spell book (abilities, level tabs, slots, popup), the who list, the buddy and ignore lists, the guild roster, the options (the Controls page's rows and cells, a click on the selection waiting for its key, any click giving up), the quest journal, the trainer, Class Mastery, the factions, the tradeskill windows, the corpse, the merchant, trading (its three lists, the money and quantity pickers), the bank and the auction (sell page, search form, results, bids), mail (compose, inbox, reader), tells, the blacksmith, the customer-service forms, dialogs, boxes, the edit box's soft keyboard. The touch screen (`touch.rs`): an on-screen controller in the game's own glyphs (SUPPORT's atlas: the face buttons, L1-R2, Start, Select, L3, R3, the d-pad's arrows), one more source on the pad's port, so it does all a pad does, laid out as a DualShock 4 (the user, 2026-10-27: "in landscape have ps4 controller layout, aka dual analog"): two floating sticks low and in from the sides (a finger put down near one is its centre; the left walks, the right turns the camera, as a controller's do), the d-pad above the left one and the face buttons above the right one, L2 L1 and R1 R2 over those (under the HUD's compass and bars), Select and Start at the top in the middle, L3 and R3 just over their sticks; in a window taller than wide the same controller along the bottom, Select, Start, L3 and R3 between the sticks. Sized by the window's height, less where it is too narrow for the sticks to keep apart, so every shape keeps all of it on the screen. Extended > Controller has it drawn otherwise (a player's ask of 2026-11-02 and a GM's petition 1386 of 2026-11-09, "Mobile clients and mobile browser need the ability to adjust the on screen controler size"; `touch::Opts`, client.opt's `touch_stick`, `touch_buttons`, `touch_opacity`, `touch_edge`, each written only when not the pad as it was, which is drawn to the pixel when they are left as they come): Touch Stick Size and Touch Button Size, 50 to 200% of the pad as it was in fives, Touch Opacity, 10 to 200% of its alphas in tens (at most opaque), and Touch Edge, 0 to 10% of the window's shorter side in from its left and right edges. They took over Touch Pad Size (the whole pad's 50 to 100%, an older client.opt's `touch_size`, which gives both sizes and is then drawn as it was). Since 2026-11-14 the touch rows are a group of their own, Extended > Touch Controls (a GM's petition 2084): Size & Look (those four) and Layout. Layout's Move Touch Pad opens an editor when the player returns to the world. Drag either joystick or any button independently, or pinch to resize. Reset previews the original sizes and positions for the selected preset. Save keeps the layout and locks the controls for play. Cancel discards the preview. A manually placed joystick stays anchored under the thumb. Custom positions are relative to the available screen width and height, and controls without a custom position follow their existing layout, including older group moves. Button Layout is Classic, or Bottom (`touch_layout=bottom`, `touch::lowered`): Select and Start low between the sticks, side by side where there is room, else one over the other, a gap off every disc (taller than wide L3 and R3 take their row first); where large sticks or buttons leave too little room they are drawn smaller, to 80%, and past that stay where Classic has them. Reset Touch Pad puts the sizes, the edge and every move back. Both sizes at most the pad's and no edge, it is the pad drawn smaller toward where it is held, each half toward its bottom corner and Select and Start (taller than wide, L3 and R3 too) toward the middle of their edge, as Touch Pad Size drew it. Otherwise each part is where the full pad has it at its own size (a larger one grown in place: the shoulders under the HUD, the clusters under them, a stick from its bottom and outer gaps; the sides' parts the edge farther in), then moved as far as it needs to keep off the others (wider than tall, each stick no farther out than its cluster, the cluster's middle above the stick's, the stick and its L3 then in toward the middle; taller than wide, L3, R3, Select and Start between the sticks up off them, the clusters over all of them, the shoulders over the clusters: `touch::place`); and where that leaves something off the screen, past the edge, meeting another, up in the HUD wider than tall or above the window's lower 60% taller than wide, the sizes past what fits come down together, the larger first, as far as they must (`touch::layout`), which the page says beside Back ("Buttons drawn at 126% here"). Grown alike everywhere the full pad was already the most that fits (grown by a tenth, a shoulder meets the HUD wider than tall and L3 or Select a stick upright); so moved, a phone held wide (about 2.2 to 1) takes the sticks at 200% and the buttons at 167%, both at once about 146%, a 16:9 screen 164% and 143%, a tablet held wide 126% and about 120% (at Touch Edge's 10% it is drawn at 95%), a phone held upright 145% and 127%, a tablet upright 140% and 123%. A finger's slop and a double tap's spread stay the full pad's at any size. Over a window and on the game's screens before the world (Station's soft keyboard and its R2 End among them) every button stays the pad's, drawn fainter, and a stick takes only a finger put down inside its ring: a finger anywhere else is the window's, a tap as a click (missing by up to six frame pixels) and a drag scrolling it; over the quick-chat menus a tap on a choice is that direction tapped, and a mouse press on a choice holds its direction until it is let go (a click is a tap, half a second the editor); a finger dragged elsewhere in play looks as the mouse does, two pinch the orbit's distance, a tap targets and a double tap talks. Shown from the first touch, or from the start on a touch-first page (`(pointer: coarse)`); a key or a controller hides it. Its discs are put on each session's 2D layer (`render::ui::Ui::serial`): kept from the first session's, they named textures past the next one's end, and the game stopped the first time the pad was drawn after a logout, a kick or the update's restart (five crash reports of 2026-10-23 from one touch screen). A mouse says a keyboard is at hand (the edit box's compact face, with the options' Soft Keyboard on), a finger that none is. `EQOA_MOUSE` (`click`, `rclick`, `wheel`, `drag`, `press`/`release`, `move`), `EQOA_TOUCH=1`, `EQOA_TOUCHES` and `EQOA_TAP` script them in a playshot; `drive.py --mouse/--touch` in a page | unit tests: clicks, double clicks, right clicks and drags; a drag taking the pointer (4,000 pixels of the mouse's own motion looked with, a page's two events for a move counted once, a confined cursor's moves not; a still press takes nothing and clicks), no motion of its own, a refused grab, a confined cursor (its moves the look, not the raw motion, put back to the middle once, that move no look and a move folded into it counted), a page refused its lock in two drags' moves asking in the press (its own motion finding the drag, a click still a click; a lock granted between, or one refusal, changing nothing), a window, Escape and a page's lock lost or granted late letting go, one of two buttons let go; the right button turning the body to the view and then the body and the camera together (the left alone as the control), a steered angle snap, first person's full turns, its pitch stopping at 89.4 degrees, the option, the surface's dive (the touch screen's look as the control), the wheel; on a floor (a test room) a sidestep in a line with the strafe animation and the right button's diagonal with W and A, against the game's turn to its way and the camera dragged round unless put back; the left button on the move (a test room, at 30 and 165 frames a second): the run's way kept within 0.03 radians while the view swung 1.6 radians round and the camera held there, then the camera eased back behind the run in 0.2 to 0.3 s, the same at both rates, the run going on its way through the ease and after it (the control: the view not handed to the walk, and the run turns with the camera); standing still nothing kept, a run begun under the button going the camera's way, and the right button, a stop, a window and another camera letting the view go with no ease; both buttons forward alone, whatever the keys and sticks walk; `UpdateControls`' steer; the way back out after a pull (from rest, at most 12 a second, the same time at 30 and 165 Hz, nothing for part of the way, the choice from the stick's zoom and a style but not a preset), each failing with its planted bug; the layout in thirty-two window shapes, small and large phones and tablets either way up among them: left as they come the options draw master's layout to the bit (and an old Touch Pad Size's at each of its steps), the overlay's quads master's to the bit at the default opacity (the controls: a step of a size, an edge of 1%, 90% opacity); at every row's ends alone and together, every button and both sticks' rings on the screen and the edge in from its sides, none meeting, under the HUD wider than tall and in the lower 60% taller than wide, all sixteen there, laid out as a DualShock 4's (the same layout mirrored as the control), drawn at most at the sizes asked and at them where they fit, a larger ask never drawn smaller, half size fitting every shape at the widest edge; larger than the pad was where there is room (the control: the full pad grown alike by a tenth fits none of those shapes); the opacity every alpha's share and nothing else; a finger on each drawn button holding that button and on each stick's middle pushing that stick, at every row's end on every shape (the control: the full pad's ✕ is elsewhere on 200% buttons); a smaller pad the full one drawn toward its corners, the full pad where it always was; fingers held, each stick's push on its own axes, looks, pinches, taps and double taps, and what a window up leaves to the window (a stick's zone off its ring: in play the control); a glyph and its label, hits on top, steps; for every window a pointer test drawn through a null raster (a row selected then used, popups, tabs, pickers, boxes, the unfocused child), each failing with its hit notes taken out. Live (playshots on go-eqoa-server, `EQOA_MOUSE`'s `move`): the right button and 500 pixels turned the body and the camera 4 radians together, the camera behind; A, a sidestep at 3.1 m/s along the body's left (loco 10), the heading kept; both and A (before 2026-11-17, when both buttons came to leave A out; the right button with W and A runs it now), the diagonal at 9.1 m/s, 45 degrees off the heading; in walk shots on Tunaria's ground (2026-11-17, `EQOA_MOUSE` and `EQOA_TRACE_WALK`), W held and the left button's 100 pixels swung the camera a quarter turn round and held it there 1.9 s, the body's heading and its run's way 0.000 all along, and let go the camera was back behind the run within 0.3 s (from half a turn too); the right button's same drag turned the body and its run 3.08 radians (the control); both buttons with D held ran forward on the body's heading, D left out; standing still, the look stayed where it was let go; first person 1.54 turns in three moves, then straight up; the left button's tilt to 45 degrees under pulled the camera from 9.69 to 1.5 off the ground, looking up at the sky past the body, and tilted back it eased out to 9.69 in 1.3 s. In a page (headless Chromium, WebGPU, `drive.py --mouse`): a right press and 20 pixels took the Pointer Lock, 240 more turned the body and the camera 1.92 radians with the cursor held, and let go the lock went; Escape let go without opening the start menu, the release after it no click; both buttons and A ran the diagonal (9.1 m/s, 45 degrees off the heading; before 2026-11-17, when both buttons came to leave A out); a page made to grant the lock only inside a press (`--init` refusing it elsewhere, as Firefox may) turned two drags with the cursor and asked the third's in the press, held. Firefox itself is not checked: headless, and headed on an Xvfb with no window manager, it refuses every lock. Natively on an X server (Xvfb, xdotool): the right button and 1,010 pixels turned 8.08 radians (16 before the confined pointer took the cursor's moves), the cursor kept in the middle, and let go it was back at the press. A drag of 150 pixels turns the view right (the character seen side on, facing right); a click on Archivist Vaal where he is drawn targets him (the server's 0x0010 reply fills the bar), a right click asks to talk (the server's log: too far, 11.3 > 10); a tap on the Mercenary targets him; the touch stick walks; a click on the player's frame targets the player. On the windows, live on go-eqoa-server: the wheel moved the start menu's selection two bars and a click on its "✕ Select" opened the inventory, a right click went back; the Equipment tab clicked, a row clicked (its stats beside it), clicked again (its popup); Community, Mail and Compose by clicks, then Subject twice (its editor); the who list's row twice (its Tell/Invite/Mail popup); the options' Sound page, and a click left of Fx Volume's knob turned it down a step; the merchant's Buy; the spell book's ability twice (selected, its popup); a quest twice (the delete box); the trainer's Agility; earlier, the soft keyboard's h, i and End sent "hi", a dialog's second option answered 1. At a phone's 2400x1080, a finger's drag moved the start menu two bars and a tap on its legend opened the inventory |
| the HUD | `VIUI` over a 2D layer (`render::ui`: quads in the 640x448 frame, the GS's blend modes, a blit or a fill turned over on one axis not drawn, as VU1's `VIRFan` culls it by its winding (`ui::drawn`: the fishing window's message box, which `VIUIWindow::Init` sizes (-1, -1), drew its fill as a small dark square under the message's bar until 2026-11-02, a player's report), the frame kept 4:3; in a wider window each piece of the HUD keeps to its own side (`Anchor`: the frame, gauges, group, effects and target's bar left, the chat box, quick menus, breath gauge and target's details right; in a narrower one, two windows side by side or a phone held upright, where the frame fills the width in the middle of the height, each keeps to the top or the bottom the same way (`Vertical`, F3 20261023-203207: the frame, gauges, group, effects, quick menus and breath gauge up, the target's bar, the F3 button and the chat box down, the target's details, the boxes and the menus with the frame; the pointer finds each where it was drawn); the strip a fixed chat box lays under itself and the target, the backdrop's lower part, the client leaves out with it, `ui::chat_strip`, F3 20261023-080729) and a full-screen menu takes back under it what it covers on a 4:3 screen, where a box (the say box, a dialog, the quick chat, the options) leaves the HUD at the sides (F3 2026-10-21: the say box took the compass and the gauges back under it); a piece with the frame the frame's whole width runs the window's whole width (the backdrop every full-screen window but the start menu puts under itself, atlas entry 32 over the frame's top 332 lines, the client leaves out: the world shows round those windows, the user's choice, `ui::window_backdrop`) (the whole screen set back as the viewport is none, `render::ui::viewport_of`: a long name scrolled in the target's bar or a quick menu had left every backdrop after it at the frame's sides, F3 2026-10-21; every window the start menu opens checked at 16:9) (`Anchor::Wide` is a piece laid out wider than the frame, cut to the window's sides; `Anchor::Frame` one kept in the frame and cut to it, never run across the window, that takes no piece of the HUD back under it); a blit bigger than its surface repeats it, as the blit material's CLAMP_1 0 makes the GS do: the menus' panels and frame edges; every quad but a font's is drawn 1/32 of a frame pixel up and left (`render::ui::SAMPLE_BIAS`), so that a target pixel whose centre falls on a texel's edge takes the texel its frame pixel's centre would, as the GS does with `VIRaster::Blit`'s half-pixel corners: at 1.5x the title's sail, mirrored, took its atlas cell's black frame at its stern every other step; nothing moves at 640x448, `render/tests/ui_sampling.rs`); a font's quads, the labels' and name plates' too, are drawn as the Extended page's Text says (`render::ui::TextFilter`): Sharp, the default, "sharp bilinear" (a texel's own colour across it, the next one's mixed only over a band round its edge, a whole pixel from two pixels a texel and narrowing to none as a texel nears one pixel: at the fractional scale of almost every window the nearest texel made some of the font's two-texel strokes a pixel wider than others, F3 20261024-200725's 955x670 at 1.5), or Smooth, bilinear, as the GS magnifies a font; each glyph has a clear ring of its own in its atlas, coloured by its ink (`ui::pack`), and is drawn one texel wider onto it with no sample bias (`render/tests/text_filter.rs`, `render/tests/plates.rs`): the atlas (`GetUITexture`, SUPPORT's table: `read_atlas`), `Blit`/`BlitEx`/`BlitHorz`/`BlitVert`/`BlitRect`/`BlitBar`/`BlitFrame`/`BlitFillFrame`, "ArialUI" (`DrawString`, `DrawCenteredString`, '?' for a missing glyph), `VIUIWindow` (`Draw`, `TextBox`, `DrawTextInternal` with its inline icons), `VIUITextScroll`; `VIWndGame::OnDrawSelf` (frame, compass and the group's patches on it (`DrawPatch`: each other member within 2000 at its bearing, in its index's colour, ADDART.CSF's art; the target's blinks), health/power/experience gauges, the target's bar with its scrolling name, health and disposition from 0x0010, the disposition's face gone while the target lies dead: `Process` drops the info at its +0x19's 0), `VIWndChat` + `VIChatText` (the box that slides up, 20-second lines, the game's wrap; the history R2 scrolls holds the last 1,000 lines, the client's, where the game's ring of 32 holds 31) Hide UI (`hideui.rs`, the user's, 2026-10-25): H, a Controls row a controller's button can take, hides what is drawn over the world (the 2D layer's quads, the name plates and labels, the damage numbers, the rings), the world, its characters and the spell effects left; H again, or any window or box coming up (the start menu, an NPC's words, a message box, the quick chat, a line being typed, a death, the update prompt, the F3 dialog), brings it back; never the loading screen, and a world entry shows it; while it is hidden a click on the HUD's place goes to the world; the touch screen's pad stays (`EQOA_HIDE_UI=<ms>[;<ms>]` presses it in a playshot). F (a Controls row) asks the game's Assist Target (0x00CB), so the server picks the target. | **`vi::ui` (VIUI, VIUIWindow, VIUITextScroll) records the decomp's raster calls exactly**: `tests/oracle_ui.rs` drives 4,733 calls (every atlas id through every blitter, tiling, bars, frames, words, window animation, `TextBox`'s flags, inline icons at a fixed clock, 700 frames of both scroll styles) through the decomp's native build's `oracle_ui` (the decomp's UI TUs over a recording raster) and here; 11,980 raster calls equal; planted bugs fail; the atlas is SUPPORT's on both sides (here `run/support.bin`, else the disc's unpacked by `dnas`), and `tests/atlas.rs` checks it reads whole (252 entries numbering themselves, mode 0, alpha 1, rows and rectangles in range) and that a table off by one entry, a misnumbered entry or a short image is refused. `net/tests/effects.rs`: `Channel43`'s rules (the 132-byte stride against go-eqoa-server's 66, the 31-character name, the count past 8, nothing read after an error), each with a control; unit tests: the damage numbers' list, bounce slots, glyph grid, delta, cull and fade, the patches' bearing. The HUD and chat box (CLIENT) by eye on a live server: a two-account group's patch; effects and damage injected in a playshot (`EQOA_EFFECTS`, `EQOA_DAMAGE`), as go-eqoa-server fills no effects and swings only in reach. Also drawn: the active effects' icons (`VIWndInfluence` at (143, 15), the bar `UpdateMode` shows in play and over the boxes that leave the HUD up; state channel 0x43 read as `Channel43` reads it, 132-byte records, at most eight; their names scroll in the start menu's Status line), the floating damage numbers (`VIClientPart4FD28`: 0x00DB's `DamageFromSelf` over the defender and `DamageFromOther` over the player, 32 numbers, three bounce heights a side, FX.CSF's damage font growing, fading and shaking over slot 4 for a second, off under the options' Damage Numbers; projected through the drawn view into the frame, so not cut at its sides), the pet's bar (`DrawPet`, 0x007E/0x007F), the breath gauge under liquid (`DrawStatus`), the target's details box (`DrawTargetInfo`, Q held on a player), and the three quick menus (`VIWndHUDMenu`: `DrawList` with the abilities' icons and lockout badge, `DrawStack`; `UpdateQuickBars`' `BuildAbilityMenu0/1` and `BuildQuickMenu`; the arrows are the d-pad, E is X, the camera moves to I/J/K/L), with the Extended page's Ability Bars at 3 or 4 the client's bars 3 and 4 (`hudmenu`: slots 10-14 and 15-19, built and drawn as menu 1 is, between bar 2 and the items round the carousel; the spell book's Memorize offers their slots, its ten rows showing them ten at a time; what is on a slot is the server's to keep, 0x0033 putting an ability there and 0x0032 using it: go-eqoa-server keeps any slot, the reference server only the game's ten (measured 2026-10-23: slots 10 and 13 never answered, slot 3 answered), and a memorize past them left unanswered for 3 s is said in red; F3 20261023-151656, the user's word), and, on a server that keeps weapon sets, SOE's final live client's layout (`gear.rs`, read off the `c:/eqoa-live-1500` build in the retail save states; the user's, 2026-10-24: "lets build the soe final layout"): the server says so by sending the sets (0x0021: u8 set, its name, the main and off hands' items, at world entry), and from then on the item quick slots take a potion (type 2) on 0-1 and a gem (type 7) on 2-3 (its `Msg000A`, `SetQuickMenuItem`, `ChangeSlot`, the slot icons {5, 5, 3, 3}), and its fourth menu, round the carousel after the items (after the client's bars too; `hudmenu`: its `BuildGearMenu` and `DrawGear`) holds the four sets and bare hands, each its weapon kind's icon and a shield's badge (`GetGearSetIcon`, `GetGearSetBadge`: UI.CSF's "sword", "weapons_melee", "weapons_ranged", "Wand", "trade_skills", "defence_active", "Fist"), X taking one up (0x0022; 4 bare hands); the item menu's Prepare on a weapon (a primary, one- or two-handed weapon, a bow, an item held, a fishing pole or a tool) puts it on when it is not worn and picks a set (`AssignSlot`, `ChangeGearSlot`, `DrawGearSlots`), and X names it in a `VIWndEdit` (16 characters, its title word 160, "NAME CONFIGURATION" where the disc's WORDS.TXT has "UNUSED", as 159 is "bare hands"), sent as 0x0021 (u8 set, the name); the set is the two hands as worn then, the server's to keep. A server that sends no set leaves the disc's layout. The start menu (Escape in play, the character framed by `ApplyRaceCamera` from CLIENT's `gRaceCameras`: `VIWndStartMenu`'s frame (its band, rails and side panels run off a TV's sides; in a window wider than 4:3 it stays the game's 4:3 picture in the middle, band and all (`Anchor::Frame`), the HUD at the window's sides beside it, compass and all (the user's, 2026-10-23: from 2026-10-20 its panels went out to the window's sides), and a post closes each of its edges, the client's: the middle frame's studded side from the screen's top down to the bottom rail's corner, `startmenu::close_sides`; and it ends at its bottom rail's bar, the client's: the rail's last six rows fade into the full-screen backdrop's teal, and are left out with that backdrop (`ui::Cut`, `startmenu::RAIL_BAR`; F3 20261023-084953, the user: "cut off the rest under the bottom horizontal frame"), the spell book, the inventory's posts and the merchant's frame the same; the inventory over it stays in the picture too, the post drawn again over its own left panel; and so does the spell book, whose side panels run off a TV's sides too, its top the start menu's band (the game's own backdrop shows there round its tabs; F3 20261023-075225) and its posts from the screen's top as the start menu's, over its rows and slots, which reach the picture's edges), `VIWndMainMenu` with its seven bars, the character's bar, the stats column with `UpdateLocation`'s zone and ninth and the effects, sub-menus over it, `VIKeyFlash`'s repeat; its menus are CLIENT's data, read with gWorldInfo out of the decrypted image (`run/client.bin`; in a page, unpacked off the disc by `dnas`) through its relocations; entries go to `DoAction` or the mode-13 path; Quit asks with the message box, then logs out as `Process` does: 0x09B0 flushed at once, then `Disconnect(9, 1)`, a page's login screen saying "Logged out."). The group's bars (`DrawGroup`, from 0x0772's roster and state channel 0x40) and `VIWndMBox`, the Yes/No box an invitation asks with. The spell book (`VIWndSpellBook`, the start menu's Ability: level tabs, six ability plates (`BlitAbilityIcon`), the selected one's stats and description, the slots, five or ten; its popup Memorize/Arrange/Unmemorize All as `Send0033`/`Send003A`/`Send00FE`, answered by 0x00B4/0x00B6/0x00FF; 0x00FD sets an ability usable). The who list (`VIWndWhoList` over `VIClientPart38334`: 0x0E01/0x0E02 with a serial, ten rows of name, race, class and level, "searching..." while the reply is out; `VIWndOptionList`'s Tell, through the edit box as `/t`, and Invite, `InviteToGroup` with the row's id; the client's own sort, F3 20261023-085524/-090229: by name from the start, ○ (C) or a click on a heading for race, class or level, the selected row kept, Tell and Invite to the row shown, where the game keeps the server's order; on a server whose patch sorts the list itself, the reference server's S2, its sort instead (`wholist::PatchSort`, F3 20261023-185531): L1 and R1 or left and right go round the columns, the selection keeping its place in the list, the heading sorted by between the patch's marks and the patch's legend, its ranks, marks, places and words read out of the patch). `VIWndEdit`, the edit box its entries open (the soft keyboard, or the compact legend for a keyboard, the default here: `EQOA_SOFT_KEYBOARD=1`): Message, buddies, ignore, report. The spell book (`VIWndSpellBook`, the start menu's Ability: level tabs, six ability plates (`BlitAbilityIcon`), the selected one's stats and description, the slots, five or ten; its popup Memorize/Arrange/Unmemorize All as `Send0033`/`Send003A`/`Send00FE`, answered by 0x00B4/0x00B6/0x00FF; 0x00FD sets an ability usable). The inventory (the start menu's "Inventory": `VIWndItemMenu` over `VIWndList`/`VIWndMenu`/`VIWndMiniMenu`, the four tabs `UpdateQuickBars` rebuilds each frame with `VIInfoText`'s predicates, each item's sub-menu, the selected item's description with `StatWithItem`'s "Str: 5 -> 7", `VIWndInspect`, `VIWndQuantity`, the destroy prompt (for every item, as SOE's final live client asks: a worn, quick-slotted or NO TRADE one with words 916-918, as the disc's, and an ordinary one with the live 1841, 'Destroy item "<name>"?', where the disc's destroyed it at once; `VIWndItemMenu::Use`, live 0x013738E0), the quick-slot mode; item icons from ITEMICON.ESF, "?" where one is missing; the inventory kept by 0x003B-0x0040, 0x000A and 0x0060 with `VIItemList`'s rules; use/equip 0x003E, destroy 0x003C, arrange 0x003D, prepare 0x000A, and the HUD's quick item uses it too). The NPC and player windows: the corpse (`VIWndLoot`, mode 1: 0x0018/0x0016, take one 0x0019, take all 0x001A with `Msg001A`), the merchant (`VIWndMerchant`/`VIWndMercMenu`, mode 10: 0x00B7, buy 0x004A, sell 0x004B with its worn/quick-slotted/no-trade prompt and, as SOE's final live client (`Sell`, live 0x013858A0), 1842's 'Sell item "<name>"?' for anything but a misc item (loot sells at once), price, coin and `StatWithItem` lines; in a window wider than 4:3 it stays the game's 4:3 picture as the start menu does, the HUD beside it, a post closing each of its edges from the top rail down to the bottom one, the client's (until 2026-10-23 its left panel, rails and right frames ran to the window's sides)), and trading (`VIWndTrade`/`VIWndTradeList`/`VIWndDeposit`, modes 15/16: 0x0057 and 0x0056's sub-opcodes, `TradeA`/`TradeB`'s numbering, the accept glow, money, chat line); `VIWndQuantity` with its total. Live on a lane server with go-eqoa-server's loot/trade handlers. Mail and the tell forms (`gram.rs`, `mail.rs`): `VIClientPart2EFD0`, the gram client (0x0D01 requests with the inner 0x0D41 as a blob, 0x0D41 replies gated by its state; unit tests on the bytes and the gate), `VIWndComposeGram` (Mail > Compose, mode 23; the reader's and the buddy list's reply copies), `VIWndGramInbox` and `VIWndReadGram` (Mail > Inbox, mode 24: the list, the text, Reply with "Re: ", Delete), `VIWndTell` and `VIWndReply` (modes 28/29, "/t name text" to `ChatLine`); `EQOA_MAIL_TEXT=a|b|c` types the fields in a playshot. Live against a lane server with go-eqoa-server's mail handler: compose, the inbox, read, reply, delete and the unknown-recipient box. SOE's final live client's mail (read off a retail character's save state, `c:/eqoa-live-1500`), after a server's offer (go-eqoa-server's 0x7E0A, answered 1; `Grams::live`): sub-ops 1 and 3 with no envelope, a send to every name `ParseRecipients` finds (letters, ',' or ';' between, capitalised; the To 512 long), its answers 9 (the unknown names in the box, the live 890 and ": ") and 4 (the names not delivered to, red, one line a reason, then the window closes), 839 said by the window, the To line under From in the reader and its Reply All (the sender in the player's own place, `JoinNames` with ';'); unit tests on the bytes, each answer, the windows and Reply All, with the disc's forms as the controls. The inbox's Next and Prev go round, as the live client's, on every server. |
| the quick chat | `quickchat.rs`: L2 in play (the keyboard's Z) opens `VIWndMenu4` (CLIENT, mode 30) over the MemoryDump's quick-chat sets (`LoadTextSets` into `vi::textset`, every dump; the server keeps them): four bars at (175, 18) with the d-pad's arrows, each choice's label (`%W<n>%` its word) with a branch's mark or an empty choice's; the HUD's quick menus stay up under it (L2 opens it without `UpdateMode`) and the effects' bar goes. A tap runs the choice: a line is said (`VIClientText::Expand`'s `%1`..`%4`: the name, level, class and target), `|<n>` is quick command n of 34 (`DoAction`: the four emotes, invite, boot, leave, ignore the target (the edit box with its name), the privacy list, shouts and the guild's chat heard or not (0x0C01's flag, the guild's; Ignore Shouts is the client's to keep, `settings::shouts`, `shouts=off` in `client.opt`, each window its own: the game keeps none and a server forgets it at the next login, so the client tells it again once a login, `Play::tell_shouts`, and drops another player's shout that still comes, `chat::is_shout`: 0x0A7B's (63, 255, 63) and "<name> shouts: "; the player's own shout is kept; the user's, 2026-10-25), say, group, shout and guild, reply, tell, the chat line, the two assists, roll, the pet's seven, follow, the time (`VITimeOfDay::GetLocalTime`, the machine's clock, its weekday as shipped: a leap February is a day out) and the alarm (`VIAlarm`: an edit box for its H:MM, a message box when it rings; `/alarm` and `/time` in the chat line too); Stop Ignoring has no case in `DoAction` and does nothing, as in the game), then the menus close; a branch opens its set in a menu 16 pixels on over this one, which dims to 0.3 (each lights from nothing when it gets the keys), three deep. Held for 16 of the game's frames (about half a second at any display rate) a direction opens `VIWndMenu4Edit` on its choice: the name in its own `VIWndEdit` at (32, 190), the line as a text or one of the 34 commands from a list that glides a row in six frames (the EE's adder: five steps of 0.2 make 0.99999994), a line made a branch or a branch a line, Done or back; Done sends 0x006C (the choice), 0x006A (a new branch's empty set) and 0x006B (each set a branch made a line held); "Def. Menu4" (0x0B080000) puts back the built-in tree (`DefaultTextSets`, its commands numbered as shipped), sent. △, L2, Escape and Z close the menus, Enter and R3 open the chat line in their place, and every other key passes from the window with the keys down the chain to the game window as the game passes it (✕ let go stops the attack). On a pointer a bar is its direction tapped, a mouse press holds it (half a second: the editor), and the editor's rows and command list take clicks; the touch screen's pad keeps its d-pad over a menu. Here and not in the game: a set the dump did not give reads as an empty one (the game reads through a null pointer), and a choice with both a line and a branch runs the line and closes (the game then leaves its hidden branch with the keys). `EQOA_QUICK_TEXT=a\|b` types into the editor's edit box in a playshot | `vi::textset` against CLIENT's own (above). Unit tests: a tap's line and command (and a number past 33 doing nothing), a branch dimming the root and lighting itself, keys passed up (△ closing, L3's release going nowhere), the hold's 16 frames at 30 Hz and on `frames.rs`'s clock at 165 Hz, the editor's rename through its edit box and command pick with the 0x006C it sends, a branch made (0x006C, 0x006A) and dropped (0x006B for its tree), cancel, the list's glide in the EE's six frames (the host's five as the control), the defaults (19 0x006A and the root's four 0x006C), sscanf's `|%d`, a pointer on the bars, the editor's rows and the list (each failing without its hit notes), the alarm and the weekday; the touch pad's d-pad over the menus with another window as the control. Live on the local go-eqoa-server through `EQOA_PAD`: its root (eqoa.live's 25 default sets) drawn, a branch over the dimmed root, "Yes" said and heard back, Wave run and the menus closed, a held branch's "Branch Options", the command list at Cheer, a rename sent as 0x006C (set 1, slot 2, the line and the new label, which its box cut to "I don't ..."); go-eqoa-server does not keep 0x006A/B/C yet, so a change lasts until the next dump |
| the updater | `update.rs`, the downloaded builds only: the dev release's `update.txt` (dev.yml's: `version`, `commit`, a `build <platform> <file> <sha256> <size>` line for linux-x86_64, windows-x86_64 and macos), read on a thread of its own as the game starts; another commit's program downloaded to `<exe>.new` (ureq over rustls), held to its size and SHA-256, put in place by two renames (the running one aside to `<exe>.old`, or the first `<exe>.old-<n>` free while that one cannot be removed: Windows removes and replaces no running program, and another window may still run the one the last update set aside, F3 20261027-054237; a read-only one made writable first and the read-only flag never carried to the new program; every one removed that can be at the start; the old one back when the second fails), `<exe>.lock` keeping a second window of the game out of it; the boot waits for it at its last loading picture (30 s at most, a line on the picture while it downloads), then closes the window and `exec`s (Windows: starts) the new program with the same arguments and `EQOA_UPDATED`, which does not ask again as it starts. While the game runs (`watch`, the program `EQOA_UPDATED` started too) the same thread looks again 3 minutes after the start and every 10 after: another commit's program put in place, or found there (another window's, the start's download that came after the title; not one with this program's own bytes), is offered with what is new in it: the release's `update-notes.md` (dev.yml uploads UPDATE-NOTES.md under that name before `update.txt`, notes.yml again for an edit to the notes alone), read by the same thread, set against the build's own UPDATE-NOTES.md (`include_str!`): the sections it lacks, newest first (`whats_new`; none new, or none read, is a line naming the release page). The question is the game's titled window (`updatewnd.rs`, `VIUIWindow` set 0 as `VIWndMessage`): the sections' titles and bullets in a framed list with its scroll bar (`DrawFrameVScroll`), the pad's ✕ △ ○ □ as the UI's inline glyphs, then Restart now / Later, starting on Later; up once `Play::quiet`/`Pregame::quiet` have held two seconds (the controls let go, sticks included), taking only its own keys (Enter, Escape, the cursor keys, Page Up/Down, Home, End; the pad's ✕, △ and d-pad), the wheel, a stick (the walk's sticks and the look are its while it is up), a drag on the list and a click on a choice; left alone three minutes it is a Later. Restart now logs out as Quit does (0x09B0) and the window closes for the same relaunch, Later asks again after 30 minutes (`EQOA_UPDATE_EVERY=<s>` shortens all three for tests). The channel and commit are baked in by CI (`EQOA_UPDATE_CHANNEL`, `EQOA_BUILD_COMMIT`; dev.yml refuses a program that does not carry its commit); `EQOA_NO_UPDATE`, `EQOA_OFFSCREEN` and the scripted commands leave it out, `EQOA_UPDATE_URL=<base>` reads a server of one's own instead (offscreen too) | unit tests over a server of the test's own: the manifest's lines, another commit put in place (the old aside, nothing left over), this commit, the same bytes under another commit and no answer leaving it, a download of another hash or size or none leaving the program as it was, a second window leaving it to the first, the rollback, the boot's wait, a program aside that cannot be removed (a directory in its place: another name taken, and taken again at the next update) and the start's clean-up finding every one by its name; three planted bugs each fail one. End to end on this machine: a build of one commit, started, downloaded a build of another off `python3 -m http.server`, put it in its place and `exec`ed it, which said so and removed the old one; started again, it asked once and stayed. The question while the game runs: unit tests (the watch offering another program put in place or found there, not this commit's nor one with this program's own bytes; the box up only with a program ready and the moment quiet, starting on No, a No keeping it down for its while, a window of the game's putting it away unanswered, left standing a No, a click on its buttons, only its own keys; the pregame's quiet screens), four planted bugs each failing one; `web/pagetest.py`'s Later coming back after its while. End to end, two release builds of different commits and `python3 -m http.server`: at the title the box came up once the served `update.txt` moved on, ✕ on No put it away and left the title's menu as it was, it came back after its while, and Yes started the other build (the old one gone at its start); in the world, against a go-eqoa-server built from its head, Yes logged out (the server's `Logout: … (0x09B0)`) and the new build logged straight back in. What is new in it: unit tests (the notes' sections, bullets joined and markdown out; the sections a build lacks, several when builds were skipped, none, an empty file; the built-in notes reading newest first; the notes fetched beside the manifest, a release without them an error; the window's wrapping, an address broken after a '/'; its list's lines, titles and the line naming the release page; keys, a page, Home and End, a stick and the wheel kept inside the list; Later first; a press on a choice and a drag on the list), five planted bugs each failing one; `web/pagetest.py`'s notice saying what is new (and not when nothing is), a planted bug failing it; dev.yml's publish and notes.yml's step run against a stand-in `gh` (update-notes.md uploaded with the programs before update.txt and kept by the old-asset sweep; again after an edit to the notes alone; nothing when the program changed too). End to end, served notes with two sections newer than the build's: at the title the window listed both (the pad's glyphs inline, the markdown out), a stick scrolled it, ✕ on Later put it away and left the title's menu as it was, it came back, and Restart now started the other build; in the world, the d-pad scrolled it, Restart now logged out (the server's `Logout`) and the new build logged straight back in; a release without the notes showed the line naming the release page and still offered the restart; in a real window on the Xvfb display, the wheel (xdotool) scrolled the list and a drag moved it with the pointer |
| the log | `logfile.rs` natively: stderr through a pipe (`dup2`ed over fd 2 on Unix and `SetStdHandle` on Windows), a thread handing each line on to `eqoa.log` and to where stderr went, through a thread of its own (a launcher's pipe that nothing reads stops no frame); a window past the first, `multibox`'s place, keeps `eqoa-<n>.log`; at the close stderr is put back and the pipe read to its end before the log's last line, `[eqoa] closed` (a run ended by an error, a disc image not chosen, closes its log in `main` too); a panic's message and backtrace into the log, its message straight to the terminal, as the pipe's reader is a thread a panic does not wait for; `caught` steps over a library's own fault (gilrs's lookup of a controller it holds no state for yet). A graphics device lost natively (`gpulost.rs`; F3 crash 20261024-001640, a Windows PC let sleep with the game running: wgpu then refuses every buffer, and `create_buffer_init` panics on the first) closes the window at the next event and starts the game again in its place, as the update's restart does; the panic of an upload in the frame that lost it starts it again from the hook, its log closed; a device lost within 30 s of a start ends the run, its log saying why (no loop). `EQOA_GPU_LOST_TEST=<ms>[,frame]` destroys the device then, `frame` uploading after it. A call of the game's that does not come back for 8 s once the world is drawn (`freeze.rs`) is written as a crash's report is, from a thread of its own: the call, the frame's last phase and what it was at (which message of the server's, which model), the sound's driver, the disc's read, what the graphics card is set to, and the calls the game's thread is in and whether it waits or runs (`stackof`); once more at 30 s and at 60; taken away if the game comes back. At 60 s on Windows a game that will not come back (in the graphics driver, or waiting in the same calls as at 30 s) is started again in its place, the driver answering no call by then. `EQOA_FREEZE_TEST=<at>,<for>` stands the game still. A program that ends where no panic is (`lastwords.rs`; Windows: a fault, in the graphics driver's code as a rule, or memory the system refused, `mem::Watched`) is written so too, as it ends: what it was, whose thread and its calls, where the game was in its frame, the graphics lost before it, the memory of that moment; nothing once the window is closed but the log's line. `EQOA_END_TEST=<at>,read\|memory` ends it. In a page `web/notices.js` says what goes wrong: a part gone is a notice to dismiss (`web::problem`), the client stopped one to reload by (`web::crash`) | unit tests (a caught panic comes back as its message, nested too, the same panic outside `caught` the control; a terminal that reads nothing stops no line of the log, the stuck writer the control); `web/pagetest.py` (the client stopped is one notice, with Reload); `EQOA_GPU_LOST_TEST` offscreen (`eqoa boot`): the device lost between two events, and lost before an upload (the crash's own panic, 'vertices' label is invalid), each closed its log and started the game again; lost 8 s after the start, no start again |
| memory | `mem.rs`: what the log says of the memory (F3 crash 20261026-220031: a Windows client on an Intel UHD under DX12 stopped after 11 hours at Freeport's busiest spot with Rust's "memory allocation of 229376 bytes failed", the size of 2,048 of the HUD's 112-byte quads (its list outgrowing 1,024: the last straw, no leak's own allocation); nothing it sent could tell a leak from a machine short of memory). Taken every 10 s on a frame that draws (`tick`; the allocator's report every minute, it lists every allocation): the process's resident memory and its peak and what it holds as its own (Windows' `K32GetProcessMemoryInfo`, the working set and the commit charge, what an allocation fails on, each with its peak; Linux's `/proc/self/status`, VmRSS, VmHWM, RssAnon and VmSwap; a Mac's `proc_pid_rusage`, resident, footprint and the footprint's peak), the machine's (`GlobalMemoryStatusEx`'s free memory and commit charge and limit, `/proc/meminfo`'s, a Mac's `hw.memsize` and memory pressure level), wgpu's counts (its `counters` feature: buffers and bind groups, the bytes under buffers and textures; wgpu-hal 30's Vulkan counts no textures made) and, under Vulkan and DX12, its allocator's blocks, the biggest three and the five labels holding most (on an integrated GPU these are the machine's memory too); a page's wasm heap and Chromium's JavaScript heap. The log has a `[memory]` line every 10 minutes (`EQOA_MEM_EVERY=<s>` for a test's run) | unit tests (sizes, /proc's lines with a longer key as the control, this process measured and an empty sample as the control, the allocator summed by label and a report from before saying when, the log's line once a period, the samples between kept as the last the control); an hour's soak offscreen at Freeport's busy spot on go-eqoa-server (1920x1009 at 60 frames a second, Vulkan on an RX 580; three bot clients in and out every 1-4 minutes, 69 logins each a new entity, 1,660 chat lines, a spell visual every 20 s, a teleport round four spots each minute): the process's own memory 287 MB from the first minute to the last, the allocator 512 MB reserved and 159-166 MB used all hour, its buffers (1,900-2,430) and bind groups (1,570-1,740) rising and falling with what was in view, the texture cache settling at 315 textures, and the GPU driver's own figures (amdgpu's fdinfo: 520 MB of VRAM, 16 MB of GTT) flat as well; a traveller (a teleport every 15 s to 61 places across Tunaria) went from 278 MB to 1.1 GB, about 14 MB a place, its textures from 55 to 320 MB, and kept all of it standing at Freeport after: no zone is let go (`stream.rs` drops a zone's GPU group past the outer radius; the library and the collision world keep it, where `VIWorld::StreamLeaf` releases it, `ReleaseStatic`, `RemoveActorsFromZone`, `ResetToProxy`), the texture cache neither; at most the whole of Tunaria (1,980 MB, its 1,485 distinct textures 233 MB) |
| the options | The start menu's Options (`VIWndOptions`, mode 34, `options.rs`; on a Mac also the app menu's Settings… with ⌘,, the system's own place for them, `macos.rs`: an item added to the menu winit makes, its action setting a flag the frame takes, opening the Options window in the world (not over another window) and the title's Options in the pregame (when the title's menu has the keys); ⌘, as a key too): Game (Faction Messages, Loot Messages, Damage Numbers; the client's Mercenary Numbers on a server with mercenaries), Interface (Auto Attack, 3rd Person Camera, Camera Pitch Axis, Soft Keyboard, Vibration), Sound (Battle Music, Fx and Music Volume, Sound Output) and Save Changes (asked with the Yes/No box, "Saving..." four frames); the camera, pitch, volumes, output, music and keyboard change as they are moved, the messages, Auto Attack and Vibration only once saved, and Triangle on the menu puts the moved ones back. Kept as the game keeps `VIGameOptions` (`settings.rs`): `game.opt`, the game's 1,024 bytes (vi.h's layout, little-endian, the magic at +0x3FC) with the login Station's Save Account keeps (+0x10..+0x90) and the server list's home shard (+0x98), read at each login before the options are used (the two sound classes' volumes set from it as `VIWndInitFromMC` sets them; not the output mode, which the console does not set either) and written by Save Changes (`SaveOptions`); natively in `$EQOA_CONFIG`, else `eqoa-rs` in the config directory (`~/.config/eqoa-rs`, `~/Library/Application Support/eqoa-rs` on a Mac, `%APPDATA%\eqoa-rs` on Windows) for `eqoa play` (a `playshot` or `shot` keeps and reads nothing without `$EQOA_CONFIG`), in a page the origin's localStorage (`eqoa.game.opt`), which may refuse (a private window: the defaults, nothing kept). Each window of several keeps its own options by its place (`multibox`; F3 20261023-082517, the user's choice): window 1 in `game.opt` and `client.opt` as ever, window n in `game-<n>.opt` and `client-<n>.opt` (a page's `eqoa.game-<n>.opt`, `eqoa.client-<n>.opt`), so one window plays with sound and another without; a window that has kept none yet starts from window 1's options and home shard, not its saved account (two windows cannot play one account); Controller Focus and Capture Controller stay in `client.opt`, which a later window's save updates, window 1's own lines left as they are; the keys and buttons (`keys.opt`) are the computer's, and a save writes them only when its Controls page changed them, so a window saving its sound never puts back keys another window changed since. The client's own **Extended**, between Sound and Save Changes (its words the client's, the menu a row longer; the user's, 2026-10-25: "our options, extended is getting hard to parse for folks, lets make it Extended, then Video, UI, Controller, etc."): a menu of its own in the options menu's window and place, titled Extended (the menu not drawn under it, whose words would show through), of Video, World, UI, Controller, Camera, Characters and Sound, each opening a page laid out as the game's pages are (a row down, the legend two under the last; no page more than six rows, so none scrolls, and a seventh row is a compile error, `options::PAGE_MOST`); Triangle goes back a step (a page to the categories, its category still lit; the categories to the options menu). Kept beside the game's in `client.opt` and put back by Triangle as they are. **Video**: Display (natively: Window or Full Screen, borderless on the window's monitor: the window's own state, which F11 and Alt+Enter toggle too, Alt+Enter's Enter never reaching the game, and the row shows after either; it changes at once and stays, kept with the window's place, `winplace`, and Triangle leaves it; `display.rs`; not on a page, whose full screen is the browser's F11; F3 20261024-201507, "Cant get the client out of windowed mode", the user's, 2026-10-25), Brightness (a slider: the scene through a curve, `(level/255)^(2^((5 - step)/5))`, the HUD left as drawn; the middle step no pass at all), Frame Rate (30, 60 or the display's: until chosen, a page on WebGL2 keeps 30, `?uncapped` the display's, and everything else the display's; natively the window sleeps until a capped frame is due), VSync (natively On, the default, shows a frame at the display's refresh, `PresentMode::Fifo`, where AutoVsync's FifoRelaxed tore on a late frame, F3 20261024-065802; Off the first of Immediate, Mailbox, Fifo the surface offers, the loop capped at the monitor's refresh; `vsync=off` in `client.opt`, each window's own; inert in a page, where the browser paces), Loading Screens (Longer, the default: a trip of 200 or more that has a PS2 read zones off the disc (`loading::needs_read`: one within 900 of the arrival that was not within 900 of where it stood; none for the reference server's boon, all of Freeport moved into its sky at once, where a held walk stood in the air a second with nothing sent and the players moved after it were put on it), or into another world, a 0x00B2's or a dump's, keeps the game's own loading screen up at least a second, `loading::FAR_HOLD_MS`, as a PS2 shows it while `EnterWorld` reads the zones round a far arrival off the disc, where this client has them in about a millisecond and Return Home jumped from one place to the other, F3 20261025-171303; Instant: down as soon as the place is in; `loading=instant` in `client.opt` only when Instant; the user's, 2026-10-25: "so if players want the instant or the longer loading screens") and Text (Sharp, the default: the game's font with even strokes at any window size, `render::ui::TextFilter`: a texel's own colour across it and the next one's mixed only over a band round its edge, a whole pixel from two pixels a texel and narrowing to none as a texel nears one pixel, where the nearest texel had made some of the font's two-texel strokes a pixel wider than others at the fractional scale of almost every window; Smooth: bilinear, as the GS magnifies a font, F3 20261024-200725's "smooth out the text as per live"; every font, the HUD and windows, the pregame, the labels and the name plates; `text=smooth` in `client.opt` only when Smooth; the user's, 2026-10-25). **World** (the user's, 2026-10-25: Fog, Mipmaps and Art off Video and Characters, beside Flora and Environment): Fog (a slider of ten steps, the game's in the middle: its distance fog and far plane, `fog.rs`; to the left the fog begins later and still ends at the plane, at the end off, the world drawn as far as it is loaded; to the right the distances and the plane come in, to half; inside a liquid the game's own fog stays; F3 20261023), Mipmaps (On, the default and the game's: every texture's mip levels down to 16 a side, sampled as the GS samples them, the level by the depth before the camera and blended between two, `render::gs_lod_k`; Off, the base level alone, sharper near and shimmering in the distance; `mipmaps=off` in `client.opt` only when Off; the user's, 2026-10-25: "default on, but toggle in Extended, Video", and on World with the rest the same day), Flora (On, the default and the game's: the radial flora, `VIRadialFloraSystem`'s plants grown round the camera out of each zone's flora tables and drawn within 40 units, faded from 10, `flora.rs`; Off, none, every plant let go and grown again when it is turned on; `flora=off` in `client.opt` only when Off; the user's, 2026-10-25: "add a toggle to turn it off, but on by default"), Shadows (On, the default and the game's: each character's blob shadow within 50 of the camera, on the ground and on the props under it, `shadows.rs`, `vi::shadow`, `render::shadow`; Off, none; `shadows=off` in `client.opt` only when Off), Environment (On, the default and the game's: the effect volumes, ground fog, dust, falling leaves, light shafts and the flocks of birds, `fx.rs`; Off, none drawn, each taking up where it is when it is turned on again; `environment=off` in `client.opt` only when Off; the user's, 2026-10-25) and Art (Frontiers' or the 2002 disc's, as F9 swaps it; on Video until Mipmaps took its place, then on Characters). **UI**: Ability Bars (the game's 2, or 3 or 4: the HUD's quick menus and the spell book's slots, `hudmenu`; `ability_bars=N` in `client.opt` only when not 2; the user's, 2026-10-23) and Update Notices (one setting for every window: off, the game never asks to restart into a newer build, which starts the next time the game does, `update::asks`, and a page puts up no Reload notice; `update_notices=off` in `client.opt` only when off; the user's, 2026-10-25). **Controller**: Controller Focus (which controllers this window reads: Auto, Window, Pad 1 to 4 or Off, the row "the pad"; each window's own by its place among the client's windows open, `controller.<window>` in `client.opt`, a save keeping the other windows' as the file has them) and Capture Controller (one setting for every window, `capture_controller=on` in `client.opt` only when on: a Pad that several windows open share drives only the one in front, the others read it at rest until they are, none while none is in front, `input::captured`, this window's own focus test, so it holds on Windows where XInput answers a window behind; a Pad no other window has, and Auto, Window and Off, as ever; off, every window on the Pad moves at once, as before; a save of it in one window reaches the others within half a second, `settings::look_shared` at `multibox`'s look; the user's, 2026-10-23); beside the Back legend what the window reads now ("Window 1: controller 2 in front"). **Camera**: Camera Distance (a slider: the follow orbit's zoom-out ceiling, and since petition 2909 the Follow camera's too (3rd Person Camera: Follow, style 2, which the game holds at 3.38 and the wheel and a pinch now zoom between 1.5 and the ceiling, past its closest into first person and back to the distance it left, `mouse::zoom`; unzoomed it is the game's), the game's 8 to 50 in steps of 3, the client's 11 until moved; the levels and off distances stay measured from the game's farthest camera, `lod::eye`), 3rd Person Turn Speed and 1st Person Turn Speed (one slider per view for stick and keyboard turning. Third person covers Follow and both orbits. Each runs from 25% to 300% in steps of 25 percentage points. Both use the previous shared speed or 100% by default. Mouse and touch look are unchanged, `camstyle::turn_speed`; F3 20261023, Liav's) Screen Shake (On, the game's: the spell effects' shake events shake the view; Off, never: `camstyle::screen_shake` ends a shake before the camera applies it, the eye only; F3 20261023, Liav's) and A/D Keys (petition 2909: Strafe, the default, A and D the left stick's sideways push as before; Turn, they are J and L, the right stick's: first person and the Follow camera turn the body, the orbits swing round, and while the mouse steers they sidestep still; the keyboard's alone, `viewer::key_controls`). **Characters**: Level of Detail (On: the game's levels, the body's mesh and its skeleton's animation (`lod::anim_level`), from where the game's camera could be; Off: every LOD body's near level out to its off distance and every node of every skeleton animated, at any zoom: zoomed out, the player's own body had frozen its fingers, toes and face, its animation level taken from the real camera; NPCs, posed at a fixed level since the first server play, take the game's levels with it on), NPC/PC Display (a slider and its number before it: the NPCs and players kept in view, the player's own among them, the game's 24 to 204 in eights, 200 to 204 the last step; on a server that offers more it is told the number at once and fills that many, nearest first, from its next pass, and a lowered number drops what was past it here at once; `entity_slots=N` in `client.opt` only when not 24), NPC/PC Distance (a slider and its number: how far characters are drawn, the game's 100 to 1000 in fifties; every character at least as far as the game draws it, a player race's body to 100 and any other to its own off distance, 500, an LOD body past its last level at that level (`lod::view_dist`, `lod::chosen`), on any server; one that offers it looks for them that far, at least its own 300; past the game's distance a character's pose is taken one frame drawn in four, in its slot's turn, its place every frame (`FAR_POSE_EVERY`: with 203 in view at 600, 25 ms a frame became 17 here), and past the slider's not at all; `entity_view=N` in `client.opt` only when not 100; the user's, 2026-10-24) and Name Distance (a slider and its number: how far from where the game's camera could be a name plate is drawn, the game's 22, then 30 to 200 in tens, `play::PlateView`; at most as many plates as NPC/PC Display's slots, the game's 24 at least, only of characters drawn; past the game's camera every plate one size smaller, to half at the farthest zoom and never under a window pixel a texel, `lod::plate_scale`; `name_distance=N` in `client.opt` only when not 22; the user's, 2026-10-25) and Overlapping Names (Hide, the game's `VINameSprite::RasterDeferred`: the plates nearest first, each dropped whose rect on the PS2's screen meets one already kept, so a crowd within Name Distance showed five names of twenty-four, F3 20261025-025611; Show, every plate kept and drawn farthest first, the nearest over the rest, as plates test the scene's depth and write none; `overlapping_names=show` in `client.opt` only when Show; the user's, 2026-10-25; a plate is projected in doubles, as the models' eye-relative view-projection is made: in floats its depth was off by up to 0.28 of depth at Freeport's coordinates, a different amount each frame, and flickered against a head reaching the name, as every 2002 body's does: their name node sits 0.04 to 0.2 over the head where Frontiers' sits 0.2 to 0.4, as on the 2002 disc, F3 20261025-025540); with NPC/PC Display or Distance chosen in the world, beside Back what this server gives ("This server: 204 within 1000", or "This server: 24 (the game's)" on one that offers none). **Sound**: Sound in Background (one setting for every window as Capture Controller is, `background_sound=off` in `client.opt` only when off: off, a window not in front (natively without the focus, a minimised one included; in a page its document without it, a hidden tab) is not heard, the output's gain faded to nothing over 10 ms and back (`audio::set_heard`), the driver mixing on so the game's sound keeps its clock; on, as before, every window heard; the user's, 2026-10-23, for multiboxing) and natively Output Device (F3 20261024-201433, a player's game playing into Windows' default output, a television, while they listened elsewhere; the user's, 2026-10-25: Default, the system's default output, followed when it changes, cpal saying nothing of that, so a thread reads the default's name every two seconds and a frame only compares, the stream opened again through the watch's own path with the driver on the wall clock between the two; or a device the system lists, by its name, the default meanwhile while it is not connected and back on it once it is listed again, `audio::retarget`, `audio::lister`; the devices listed once at the start and then while the page shows or a device chosen is missing, each new listing said in the log; `output=<name>` in `client.opt` only when one is chosen, each window's own; the log's `audio on` line says how the device was picked and a report lists the system's outputs; with ALSA, on Linux, the default is ALSA's own `default`, which PulseAudio or PipeWire send where the sound server's default is; "Default" in the value's frame, where "System Default" did not fit); beside Back where the sound plays now ("Plays on Speakers (Realtek(R) Audio)"). A page of six rows goes without the game's empty title bar and keeps its top where an eight-row page's is, under the options window's title tab. The client's own **Controls** page after it (`bindpage.rs`, `binds.rs`; F3 20261021, two testers'; F1 from play opens the window straight on it): a row for each key of the default layout, every one the client's keyboard dispatch takes outside an edit box, with what it does in play (the game's WORDS.TXT words where it has them: Attack, Chat, Reply, Tell...), its key and the pad's button the game pairs it with (`VIWndGame::OnKeyDown`'s case lists: Space ✕, Q □, Tab R1, `` ` `` L1, Z L2, C R2, X L3, Enter R3, Escape Start, P Select; the client's E ○, the arrows the d-pad, W/A/S/D and I/J/K/L the sticks), then Defaults; the selected row's help (what the key and the button are in a window), and two lines that answer the windows' legends for the keyboard: which keys are ✕, △, □, ○, R1 and R3 there now. ✕ on a row's key or button waits ("Press a key"), the next key or button goes there (Escape, the button on △ or a click gives up; F11 and F12 are refused); a key or button another row had swaps with it, said under the list; the sticks stay sticks; △'s row (let the target go), which the game's keyboard has no key for, takes one that presses △ through the pad's path (`SetKey` 132: `ClearTarget` in play, Back in a window). The keyboard moves at the input's edge (`binds::KeyEdge`): a key a row was moved onto is that row's default key to the whole dispatch (play, every window), the row's old key does nothing, a key lets go as what it was pressed as, and text typed into an edit box (the chat line, the editors, the quick chat's) is never remapped; a key moves with all it does (E is the quick menu's use in play and ✕ in a window). The controller's 16 buttons are a permutation onto the game's fields (`binds::PadEdge`, the row "the pad"). A key or button put on a row that was in a macro's trigger takes it back, and the trigger with it, said under the list; Defaults keeps the macros but for their triggers of a row's key or of a button. The changes apply at once; Save Changes keeps them in `keys.opt` beside `client.opt` (`key.<row>=<key>`, `pad.<field>=<button>`, read back move by move, so a file edited by hand still has no key twice; a page's `eqoa.keys.opt`), Triangle on the menu puts them back. Kept per device, as the PS2 keeps every option on its card, not per character: every character on the machine plays with them. The client's own **Macros** page after Controls (`macropage.rs`, the menu a row longer again, its window ten rows grown upward so its bottom and the title's menu under it stay where they were; the pages open round the game's middle as before): PCSX2's macro editor's layout, the sixteen macros and Defaults listed on the left (each with what it presses, dim while it cannot run), the one selected on the right: its triggers (Trigger, then "or" for each other; Add a Trigger while it has fewer than four; Clear Triggers), Press To Toggle (On or Off), Frequency (a slider and its number, Off or 1 to 60; ✕ on it opens the game's edit box for any number of frames up to 65,535, PCSX2's top, petition 4853; one set higher steps down from there), Pressure (1 to 100%) and Deadzone (0 to 100%), and the grid of what it presses in PCSX2's order (↑ → ↓ ←, △ ○ ✕ □; Select, Start, L1, L2, R1, R2, L3, R3; the sticks' eight ways), the ticked framed. Up and down along the list or the macro's rows, ✕ or right into a macro and △ out (and from the list to the menu), left and right a value (L1 and R1, ` and Tab, by ten) or the grid's cursor, ✕ binds a trigger, turns Press To Toggle or ticks a cell, □ (Q) takes a trigger off; a held direction repeats. A trigger is bound as PCSX2's `InputBindingWidget` binds one: the keys, buttons and sticks past half held together, kept at the first let go (a stick back under half; one pushed as the wait began counts only once let go), four at most, five seconds or Escape or a click giving up, Backspace taking off the trigger being bound again; a key a row is on, or F3, F11 or F12, refused and the wait going on. A pointer: a macro's row selects it (selected, ✕), a row's label selects it (selected, ✕, or a value stepped on), a value's halves left and right, a click on a slider's bar its knob there, a grid cell its cursor (there, ✕) | unit tests with negative controls: the card's bytes against vi.h's offsets and `Load`'s rules, kept and read back (a refusing store: the defaults), `client.opt`'s text, each window's own options (two places: window 2's save leaving window 1's files byte for byte, window 2 starting from window 1's options without its account, the shared lines in `client.opt`, a place learned late, `keys.opt` not put back by a window that did not change it; five planted bugs, each failing its test; live, two native windows on the local go-eqoa-server sharing one config directory: window 2 turned Fx and Music Volume to nothing and saved, `game-2.opt` held 0 and 0 and no account, window 1 having kept nothing; both started again, window 1's Sound page at full, window 2's at nothing), the pages by keys (each category's rows in order, each row's ends, Triangle a step at a time, Save Changes keeping both files) and by pointer (the categories chosen at once and none behind an open page, each page's labels, halves and knobs), every row on one page, a full page under the title tab, each note on its page; Output Device's round (a device chosen and not connected kept in it), the default followed, a device chosen kept whatever the default does and one not connected found again once listed, and Display shown at once and put right by the window's own state, each with its control; seven planted bugs, each failing a test, and a seven-row category refused at compile time; live in the pregame's Options at 1280x720 and 720x1080, every page; Output Device on PulseAudio with two null sinks and the sound cards hidden from the game (a user namespace, `/dev/snd` a tmpfs): `default` then `pulse` chosen and Default again, a new stream each, PulseAudio moving the stream with its own default; Display on an Xvfb with xfwm4: F11, Alt+Enter and the row each full screen (`_NET_WM_STATE_FULLSCREEN`) and back, the row showing Window after F11, the title's menu not taking Alt+Enter's Enter; the frame cap at 60 to 165 Hz, `lod::eye` at 11 and 50; the Controls page: the default table read against `viewer.rs`' own source (every key it matches outside an edit box a row's) and the game's pairs, nothing moved the identity (every key, all 65,536 button sets), moves, swaps and a shifted alternate, `keys.opt` round trip and a hand-edited file, a key let go as pressed across an edit box opening, a captured button kept from the game until let go, the page by keys (a capture, Escape and △ giving up, F11 refused, Defaults, a held direction's repeat at 400 then 90 ms, the list's scroll) and by pointer, the windows' keys line, the menu's Triangle putting them back and Save Changes keeping them, each failing with its planted bug; the macros and the Macros page by unit test, each with its control (`macros`, `binds`, `macropage`): a chord wholly held and either of two triggers, a stick's way and a trigger's pull past and under the deadzone, Press To Toggle, a frequency's presses and their lengths at 30, 60 and 165 Hz against the fields (1 held or never by the trigger's half of a frame), a stick's pressure through `stick_byte` and `ScaleStick` (rest, walk, run), the pad set by the last change, the inputs in one place through 3,000 random moves and keys.opt round trips, keys.opt of today and of 2026-11-06, the page by keys, by pointer and in its window at ARIALUI's height; `render/tests/curve.rs`; at the middle Brightness step a zone `shot` byte for byte the one before, at step 8 each of its 518,400 pixels the curve's byte of the one before. Live against the local go-eqoa-server by `EQOA_START_KEYS` (Options is the start menu's ninth entry): Auto Attack, Fx Volume and the four Extended rows set and saved, game.opt's bytes the PS2's (+0x08 0.7, +0x95 Auto Attack, the magic, the login zero), client.opt's lines; logged in again, the Interface page with Auto Attack on and the Extended page as saved, the picture brighter and the HUD as drawn; the follow camera out to 50 with the characters round the pier drawn. In a page on WebGL2: 30 frames a second until Frame Rate 60 was chosen, then 60; saved, and in a new browser on WebGPU the same origin's localStorage gave Auto Attack and the Extended page back, drawn at 60. Natively (`EQOA_OFFSCREEN=1280x720`, Freeport, the RX 580 here) the display's rate ran 156-165 frames a second, 30 held 30.3 and 60 held 60.0, the CPU's time a frame unchanged (the window sleeps). The Controls page, live on go-eqoa-server: natively by `EQOA_PAD` in a playshot (Start, Options, Controls, down to Attack, right, ✕, ○): "Attack (hold): ○. Quick menu: Use: ✕.", and the script's ✕ (the game's ○ now) no longer saved, its ○ did; `keys.opt` held the swap, and logged in again the physical ✕ came as 135 and the ○ as 134, opening the start menu's entry. In a page (headless Chromium on WebGPU, `drive.py --keys/--gamepad`): F1 opened it; Walk forward onto ↑ (W took the quick menu's up), saved: ↑ held 2 s ran 18 m and W did not walk; a new session read it back from localStorage; ↓ held ran the list to Defaults, which put everything back; the gamepad's d-pad, A and B swapped ✕ and ○, B then reopened the page as ✕, and Triangle twice put back what was kept; one tester's case, the quick menu's Use (✕ in a window) onto Q, which Talk's E took: the windows' line read "✕ Enter, Q · □ E", Q selected in the start menu, and "qw e" typed into the chat line as itself; Let the target go on B: Tab targeted the Training Master, B let it go |
| the map | M (the client's own: the game has none; F3 20261021), full screen over the game (`map/`): the world the player is in, drawn from the player's disc, zone by zone. A zone is a cell of the world's 2,000-unit grid (so it is in all six worlds; Lavastorm's first is x 4357..6000 in its cell) and its record holds every palette and texture its terrain names, so it is read alone (the streaming's `ZoneSource`; natively on a thread), its terrain built a few patches at a time (`esf::Container::build_terrain`) and its placed actors one sprite at a time (as the scene places them, their colours their static light; animated HSprites left out), drawn from straight above by a `Renderer` of the map's own with the light pinned from the north-west and no fog into a 512-texel tile (3.9 world units a texel), read back (`render::map::TileShot`) and let go with its textures: no more than a zone is held. A piece of that a step (patches, a sprite, a texture decoded, an upload, the picture, its cell, a few rows of its PNG), 2 ms a frame behind the game from 5 s after a world is entered and 6 ms while the map is up (at most 12% and 35% of a frame, so a 165 Hz display keeps most of its rate), the zones the walk has read first, then nearest the player (or the map's middle while it is up). Kept as PNGs (the tile and its 128-texel overview cell) under a key of the world's records, so a world is drawn once on a machine: natively `eqoa-rs/map/<key>` in the cache directory (`$EQOA_MAP_CACHE`), in a page the origin's private storage (`main.js`'s `eqoaMap*`). Drawn (`render::map::MapLayer`, trilinear, mips made here): the overview (one texture a world, its mips whole per cell), the tiles the view wants (40 at most on the GPU, from the cache), a cell not drawn yet plain, the grid; the cells' names, the game's (`ZoneName`'s grid by `UpdateLocation`'s cell within `gWorldInfo`'s bounds, WORDS.TXT's words; CLIENT read at run time); the title the start menu's location line with the world's name (`gWorldInfo`'s word at +0x08: "Tunaria: Freeport (SE)"); the group's other members in the compass's colours; the player a dart pointing its heading's way, north up as the compass has it, both the HUD's size at every zoom (the dart 7 of the frame's 448 lines to its tip, a member's dot 2.5: `view::marker_radius`; F3 20261023, Liav's: 0.022 of the window's height and 6 pixels covered a zone's square zoomed out). M (free in `VIWndGame::OnKeyDown`'s table; not while an edit box has the keys) or a click or tap on the HUD's compass (the touch screen's way) opens it on the player's area, 2,500 units across the shorter side, following the player; Escape, M, Backspace, △ (Start), a right click or Close close it, as does a window coming up or a death. The wheel (about the pointer, which stops the following), the right stick, + and - (L1 and R1 a step, L2 and R2 held) and a pinch zoom from a world unit a pixel out to the whole world; a drag, the left stick, the arrows, WASD and the d-pad pan, by the clock; ✕, Space or Home go back to the player. Its buttons and the pad legend's glyphs take a pointer (`Map::point`). No pad combination opens it yet (a tester's "TBD"). `eqoa mapshot <world> <out.png> [x z heading scale secs]` builds and draws it offline; `EQOA_MAP=ms` opens it in a playshot; `EQOA_MAP_TRACE=1` (a page's `?maptrace`) prints any build step over 2 ms | Unit tests, each with its control: north up and east right, to the window and back, a zoom keeping the point under the pointer, the limits (a unit a pixel; the whole of Tunaria with room), the marker's heading (the compass's convention), the markers' size (the frame's lines, not the zoom; the old size the control), a held pan the same at 30 and 165 frames a second, the sticks, the mouse's drag, click and wheel (about the pointer, the following given up), a pinch following the fingers, the keyboard (an M's repeat does not close what it opened), the tiles a view wants, the cells (Tunaria's, Lavastorm's), the names (`ZoneName` a row and column back), the ninth, the cache key, the cache's listing (a tile kept with its cell), the nearest zone first, the tile drawn north up from straight above, a zone made a piece a frame (Freeport's: hundreds of frames with no time to spare, one with), PNGs whole and a few rows at a time, the buttons through `pointer::testing`'s raster, the compass. `esf/tests/terrain_alone.rs`: zones of all six worlds built from their records alone equal the library's terrain, piece by piece too, every texture in the record. Live on the local go-eqoa-server: Freeport (a 3D shot from straight above against the map at a unit a pixel: the walls, the coast and the piers line up), Tunaria's north-west and south-east corners against `#pos` (z past 32,000 is the 0x40's own clamp, CLIENT's `[-4000, 32000]`), Lavastorm (`#goto 4768 100 4500 3`: rebuilt for its two zones, "Lavastorm Mountains: Solusek's Eye"). Measured: natively Tunaria in 25 s with the map up (6.2 s of work, 121 MB peak); in Chromium on WebGPU 36-43 s (10-11 s of work, no step over 5 ms) at 60 fps, the wasm heap 278 MB through it (266 on a visit with it kept), the next visit's 350 files read back in 0.5 s; on WebGL2 59 s at 30 fps, the heap unchanged Its markers (`map/markers.rs`, the user's F3 pass 18 asks): EQOA-Data's 49 XP camps (github.com/Jadiction/EQOA-Data, MIT) at go-eqoa-server's places for them, and (2026-11-13, the owner's "lets add more xp camps to the map") the 154 other camps of its map go-eqoa-server has (its `mapcamps.go`: shown by the name it gives, a generic or repeated one with its zone and a side; a darker badge; a card of "Camp, levels" (every camp's, the guide's too, its creatures' levels on the server: `gen_map_markers.py` reads them out of npcs, Live petition 5675), their zone, rare creatures and drops; left out past `OTHERS_FROM` (8 units a pixel; at 11 their badges overlap), where the guide's and the coaches stay: `Marker::shown_at`, the pointer too), every coachman where it spawns, the coach map's routes and EQOA-Data's 36 towns (Tunaria's where the server's coach menus put them, Odus's by a fit of the camps' points, Oggok in Rathe: Frontiers' Tunaria has no zone where the guide's sheet puts it) in `map/markers_data.rs`, written by `tools/gen_map_markers.py`; a coach wears the stable sign's horseshoe (surface 0x9BE57886, on Freeport's sign by Coachman Ronks, in no file but the world's zones) read off the player's disc at run time (a zone in play, one the map reads, or that zone peeked once) and kept in the map's cache, a drawn horseshoe meanwhile; a card under the mouse, a finger's tap (a second tap, or a click, puts the waypoint on it) and the pad's middle cross; routes dashed (the pointed coach's whole and bright), town names on a plate by side, placed biggest first clear of the arrow, the chrome and the map's own names. Tested: the markers in their worlds, the cards' text, a hit test with a control, the tap/click/toggle routes, the horseshoe kept in the cache and found in a zone's records, the routes once each to their stops, dashes cut to the window, names giving way, the chrome's footprint. The community's markers (`map/community.rs`, `mapsuggest.rs`; the user's 2026-10-26 "Players can submit waypoints to be added to the in-game map. Submissions would require official approval, similar to our spellfx", one list on eqoaclassic for every player on any server, suggested from the map): `GET <base>mapmarks` (`BASE` eqoaclassic's account server through its web server, `EQOA_MAPMARKS=<base>` another; none offscreen, and `mapshot` only with it) when the map first opens in a run and every 10 minutes while it is up, natively on a thread with the last ETag (`If-None-Match`; a 304 keeps the list), in a page the browser's fetch with `cache: "no-cache"` (it revalidates with its own); the list kept in the map's cache (`store`, "community/marks.json", its ETag in it) for a start offline; a list that does not read, or an error, keeps the one held, said once in the log. A pin each (`community::draw_pins`: a head of the kind's colour on a point to the spot, over the camps), its name in close (`NAMES_FROM`) placed as the towns' are and clear of them, a card under the mouse, a tap (a second tap, or a click, puts the waypoint on it) and the pad's cross, over a camp's or coach's card; X hides them with the markers. L3 (N, the Suggest button, beside the others) asks for the spot (this world's waypoint, else the pointer's place but not the button's own, else the pad's cross once panned, else the middle; `Map::take_suggest`); Play puts the map away for the game's edit box (purposes `0x7E30_0001`/`0x7E30_0002`): the name (2-40 letters, else refused here, nothing sent), then a note (up to 200, an empty Enter none); `POST <base>mapmarks/suggest` `{world, x, z, name, note, client}` on a thread (a page's fetch), the map back where it was, under its title "Sending the marker...", then "Sent for a GM's approval." or the list's own sentence for six seconds; Escape at either step sends nothing. Tested, each with its control and its planted bug failing it: the list's body (a mark with no place or name passed over, an unknown kind `Other`, no list or no JSON none), a suggestion's body (cut by characters) and its answers (the server's sentence, a 200 refusal, a gateway's page), asked only while the map is up, kept, asked again with the ETag and kept on a 304, the cache's list on a start with no server (none kept, none shown), a bad list and a 500 keeping the held one, the pins under the pointer (another world's never, a tap then the waypoint, the pad's cross, hidden by X), the spot's order (the button's pointer not a spot), the notice under the title, and the whole suggestion through the edit box's own keys against a stand-in server (Enter's body, Escape at either step, a one-letter name, the list's refusal shown, an empty note sent). The target and the group's waypoint (F3 20261026-231048, Liav's, and -212034; `map/group_waypoint.rs`, `groupmark.rs`): while the map follows the player □ goes on the target in view (`Context::target`, ringed white; once the map is panned its middle wins), and Suggest takes the spot chosen last (this visit's waypoint, the pointer or the pad's cross, the target with its name typed in the box, an older waypoint, the middle); □ held 0.6 s by the clock (Q held), O (binds' `map_group_waypoint`; G till the attack took it), Shift and a click (the viewer's `ModifiersChanged`) or a finger held still (`TouchPad::take_holds`) asks Play to say the spot in the group's chat through `/g` (0x000E 2, 0x000B, 0x000E back), one every 5 s, as "Waypoint in <world> at x <n>, z <n>[ near <area>]" (the map's world and cell names, WORDS.TXT's); 0x069E is its own `Event::GroupChat`, and a line there in exactly those words from a member of the roster (the player's own too) puts the group's waypoint, orange on the map (its sender's name and distance under it), the minimap's rim and the compass's, one at a time, gone when reached after being away, when its sender or the player leaves the group, or with a click on it (the reference server words its group lines the same, its players' F3 chat logs show). Tested, each with its control and two planted bugs failing them: the line's round trip and every other wording refused (a say, a shout, a tell, a fraction, a sign, seven digits, more before or after), names in any case, the event of its own (0x0A7A's same words a plain line), the target's spot following and the middle panned, □ held the same in seconds at 30 and 165 Hz (a repeat and the release nothing, a close forgetting it), Shift's click and a finger's hold (a coach's own spot, not on a button), reached only after being away, gone with its sender and the group, the spot Suggest takes in each case, the world named both ways, the legend's words only in a group, and Play's whole round: G in a group says the line in the group's channel with the mode put back (out of a group nothing, a second within 5 s nothing), a member's line puts it and a non-member's, a say's, an unnamed world's and other words do not. |
| the minimap | Extended > Map > Minimap, on by default (with the Map row on) (`map/mini.rs`; the user, F3 pass 18: "a minimap next to spellbar top right, but under the name plate, should fit nicely"): in the HUD's frame at (474, 50)..(586, 162), under the quick menu's title bar (to y 44) and left of its icons (from x 589), placed as they are (`Anchor::Right`, `Vertical::Top`); the map's overview and tiles round the player at 6 world units a frame pixel (the wheel over it: 2 to 25), its tiles kept on the GPU beside the map's (`take_pictures`' wanted list and its LRU) and asked of the cache when missing, nothing read off the disc for it; north up, as the map has it (the compass already turns with the camera); the creatures and players in view as dots in their names' colours (corpses and the group left out), the group in the compass's colours, the target ringed, the waypoint (on the rim while farther), an "N", the player's dart over the rest; marks of other kinds (`Mark`: a `MarkKind` of `Camp`, `Coach`, `QuestOffer` or `QuestStep`, a world, a place, its tooltip's lines in their colours; every source's gathered in `Play::mini_marks`): a camp a tent, a coach stop a horseshoe, a quest's gold "!" or "?" over the others and on the rim while farther; the topmost mark's tooltip under the mouse, left of the minimap and below the plate, its lines wrapped at 220 frame pixels. Shown where the quick menus are (in play, no window up, no player search), never with the map up, under Hide UI or behind the loading screen; drawn in a pass of its own between the names and the HUD (`Renderer::draw_text_around`, a playshot's `render::capture_around`), so the HUD and its windows stay on top. A click or a tap on it opens the map (`hud::Pick::Minimap`); a scripted wheel or pointer over it in a playshot (`EQOA_MOUSE`) zooms it or shows a tooltip. Its own cost: 22 µs a frame to compose and 35 µs to encode (Freeport, 1280x960, 150 fps) | Unit tests, each with its control: its place under the plate beside the icons, out with the HUD's right side, the HUD's pointer note at 4:3, 16:9 and a tall window (off: none there), the wheel's limits and where it is found, a far waypoint and a far quest on the rim, a picture cut to what is shown, the marks' placing by world and kind, the tooltip the topmost mark's, a long line wrapped at its spaces, the option kept only when off, the Extended pages' rows by pointer. Live on a private go-eqoa-server: Freeport at 1280x960, 1920x1080 and 900x1200, Lavastorm, Hide UI and the start menu (none drawn), a click (the map up), the wheel out and in, test marks and a tooltip (a throwaway build) |
| the character windows | The start menu's Character and Quest entries (CLIENT): the quest journal (`VIWndQuestLog`, mode 22: the MemoryDump's quests, 0x007C adds one and 0x007D drops one, Remove asks and sends 0x007D); the stat trainer (`VIWndTrainer`, Summary, mode 12: training points onto the seven stats under `Adjust`'s rules, the class's stats pulsing, Save Changes as `TrainStats` 0x001D, More for the nine derived stats, the equipped items giving each, 0x001D's refresh); Class Mastery (`VIClientPart4EC58` over 0x1401/0x1402 with its token and one request at a time, `VIWndClassMastery`'s rank chains in two `VITextList`s, the points window, the inspector with `VIWndMessage` asking to buy or switch, the requirements; as SOE's final live client, a second Master Class (category 4) refused with word 1840 in red, no box, and its reset, sub-op 10, read); the factions (`VIClientPart4F078`'s 0x0AC4/0x07E2 pages with a sequence number, `VIWndFaction`'s standing bars and the detail box). Tradeskills: the next row | live against go-eqoa-server by eye (journal filled with `EQOA_QUESTS`, the trainer's two pages, the captured mastery tree, 34 faction pages); unit tests: `Msg007C`/`007D` and 0x007D's bytes, `Adjust` and `TrainStats`, `Chain`, the part's list/flags/request gate, `VICMNode::Read` (a negative count fails it), the faction sequence check, `VITextList`'s clamps |
| the guild | `guild.rs`: `VIClientGuild` (0x0468: the name and message of the day, the roster by id, the words, the chat flag, a chat line in the guild colour, word 717 for an addition), `VIClientPart2EF24` (every command 0x0578 with a sub-opcode and its `Can*` check; the invitation from 0x057A, refused as busy (2) unless the game is idle and as already in a guild (4); 0x0579's results) and `VIWndGuild` (modes 20 and 21: six columns, eleven rows, the member menu (tell, promote, demote, kick) and its box, the invitation box with 45 s to answer; the client's own sort, F3 20261023-090229: by name from the start, ○ (C) or a click on a heading for rank, race, class, level or online, the member menu and its box acting on the member shown, where the game lists them by id). The start menu's Community > Guild entries: roster, chat, invite, the chat toggle, the message of the day, quit, create, set the message, disband. The invitation's yes sends sub 9 and its no sub 10: 9 is the join, so the decomp's provisional names for those senders (`Decline`, `Accept`) are swapped. `EQOA_GUILD=create <name>@ms;invite <name>@ms` in a playshot (create skips the client's full-group check). | unit tests (the roster, the rank checks with their negative cases, the commands' bytes, the invitation box; the sort by each column with the id order as the control, ○ keeping the selection, a kick and a tell going to the member shown and not the one at that place by id, a heading's click, each failing with its planted bug); live on a go-eqoa-server with the guild handlers (lane-guild): create, the roster, an invitation shown and accepted, guild chat both ways, promote through the member menu, quit through the start menu |
| tradeskills | Character > Tradeskills (CLIENT): `VIClientPart3834C` (`eqoa::craft`: the six skill slots from the MemoryDump, the server's token, the recipe book, the recipe opened, the inventory as the combine sees it and the combine; requests 0x1101 by sub-op, 1 remove, 2 create, 3 move, 4 combine (zigzag ids), 5 scribe, 6 the skill's list, 7 a recipe's detail; replies 0x1102: the skill report with the level, XP and rank words, the move's renumbering, the experiment's results, its taken components and made item, the discovery's question); `VIWndRecipe` (mode 6: the components and recipes, the pop-up's Create Item, Inspect, Arrange and Remove, "Getting Recipes...") and `VIWndExperiment` (mode 37: the components with three options each, the four combine slots, square to combine); `VIInfoText::DescribeRecipe` | unit tests with negative controls (the request bytes and one-at-a-time, `Recv08`'s renumbering against a swap, the report's text, the detail's lists, the combine's limits); live against a lane server (go-eqoa-server `craft.go`, a stand-in recipe book: the server has no recipe data): open, create, inspect, arrange, remove, the experiment's add and combine. Not drawn: the boxes' item icon; the game's `qsort` order for equal orders (stable here) |
| the blacksmith and customer service | `blacksmith.rs`: `VIWndBlacksmith` (mode 19: 0x0061 opens it from play with the smith's id, triangle sends 0x0063 and closes, 0x0063 in closes too; the inventory in a framed list, stacks counted, anything not worn barred, a worn-down item marked; the description, `GetInvItemRepairCost` against the coin, six stat lines coloured against what is worn; X repairs, 0x0062). `cs.rs`: `VICSClient` (0x0AA1 out with a sub-op; 0x07B0 in with the sub-op and a status, each reply only when waited for, `StatusToError`, `OnConnect`), `VIWndCSRequest` (Support > first entry, mode 31: Topic and Subtopic pickers less the hidden ones, the message in a four-row editor, Submit and its checks; the lists, then the inbox, fetched on opening; a full inbox of 100 ends it in red), `VIWndCSInbox` (mode 32: ticket number and topic, the unread envelope, the arrows' repeat) and `VIWndReadCS` (`Wrap` as shipped, Reply through an embedded request form, Delete); as SOE's final live client's three windows, a -8 failure adds a new line and its word 1888 (the petition has been addressed) and the inbox's header is "%S" and the live 841, "Ticket #"; `support.rs` ties them to play. `EQOA_CS_TEXT` types the message in a playshot | unit tests with negative controls (the repair cost and who may repair; the CS wire, the state gating against a reply not waited for, deletion, `Wrap`); live against a lane server (go-eqoa-server `support.go`, tickets in memory, and the blacksmith on main): a repair (569 tunar, the hit points whole, the coin down), the window closed; a request filed, the inbox, the reader, a reply (the text fetched again, word 864), a delete (word 987) |
| the bank and the auction | A banker (`InteractWithTarget`'s 0x124D) opens `VIWndBank` (mode 11, `bank.rs`, `bankplay.rs`): its menu (Bank Money, Bank Items, the auction when the dump's bank has one, Exit); the money page (`VIWndMoneyMenu` over `VIWndDeposit` in modes 1/2); the item page (the inventory and the bank side by side, `DescribeInvItem`/`DescribeBankItem` between them, `VIWndQuantity` for a stack). `VIBankControl` (`auction.rs`): 0x1254/0x1255 with the waiting state (a request only when idle, else sound 9), 0x1250/0x1251/0x1253 and 0x00D7 ending it; the auction's 0x1205 requests (sell, bid, a page, my lots or bids, the bidders) and `Recv1206`'s ten replies over the bank's lots and bids and the page state (numbered pages, the page before kept, words 1787/1798/1799 in cyan). `VIWndAuction`, the sell form (minimum bid, buyout, hours; Ok confirmed). `VIWndAuctionSearch` (mode 39, `auctionwnd.rs`, from the start menu's bank tables, which `OpenStartMenu` picks by the bank's auction flag): the search form, the result page in a `VIWndMenu` with Inspect/Bid per lot, the lot, its bidders, the bid form with buyout, the summary panel with the player's bid (`FindBid`), the searching box; the form's four pickers (class, race, wear slot, attack type: a list of the game's rows, seven at a time, taken into the form and the query), and the window's colours (`VIUICOLOR`: black, the selection's dark blue); the page's Inspect (`Inspect(lot)`: `VIInfoText::DescribeAuctionItem`, its four `DescribeAuction*` over the lot's own count, hit points and charges, `infotext.rs`, in a `VIWndInspect`: the arrows scroll it, △ gives the page its keys back). | Unit tests (the pages' keys, the requests' bytes, `Recv1206`'s pages and lists, the search's states, the pickers' rows and words, the query they make, the colours, Inspect's text by the lot's kind (eight lots: each describer, the order they are tried in, a lot of none) and its window (keys, scroll, △, a click on the popup's Inspect, the page's rows waiting under it)), each with a negative control; seen live on a lane server with go-eqoa-server's minimal in-memory auction: the bank's pages, Jade out of the bank, 1 tunar banked, the sword put up for auction, a search finding it, a bid of 5640 shown back as the player's bid; then (2026-10-23) Cleric, Dwarf, FEET and 1HS picked (Cleric by keys and by two clicks, the wear slots scrolled and wheeled) and the search's request carrying them (class bit 9, race bit 4, wear slot 11, attack type 1) |
| the live game's features | SOE's final live CLIENT (`c:/eqoa-live-1500`, read out of two retail characters' save states), on a server that sends its feature word: `live.rs` keeps 0x07F5's u32 (VIClient+0x813C, `live::features()`, none until one comes: then the disc's rules, the reference server's), whose bits gate what follows: 0x01 the auction's menus (the Start menu's bank tables and the bank menu's row, where the disc reads the MemoryDump's flag), 0x02 race 9 and class 14 in the auction's pickers and an item's race and class lines, 0x08 the auction's stacks. The auction (`auction.rs`, `auctionwnd.rs`) takes the live forms whole: the sell form's ten rows (a quantity up to the bank's stack and prices per item with 0x08, its fee by the item, CanSell letting stacks and lore go), the bid form's quantity (from the player's bid's count to the lot's), the floor (the lot's minimum or the page's third column), "Buy all now ... each", word 1858 for the buy-out price on less than the stack, Send06 with the count, the buy-out the whole stack; the summary (High bid, the floor, the player's bid as count@price), the bidders' Quantity column, 137 keeping the leader's column; go-eqoa-server's offer 0x7E0B answered 1 while 0x08 is on, 0 off, again when it changes (`liveplay.rs`). The group search (`groupsearch.rs`, `liveplay.rs`, mode 42): `VIWndGroupSearch` (the form: race and class pickers ticking any number, ANY and CLEAR, Min. and Max. Lvl typed, -1 the range `LevelRange` gives on the EE's floats; the list in `VIUIListBox` (`listbox.rs`, a SUPPORT class only the live game has) sorted by name, race, class or level with R1/Tab and L1; the count found, the selected player's Location; Options: Invite to group (0x0625) or Tell; the help; "Searching...") and `VIClientPart2EFC8`'s half: 0x0801 sub 1 (Show/Hide Chat; the disc's 0x0B01 to a server with no word), 2 and 3 (Register, Unregister, `/lfg on|off|register|unregister`; refused with word 1848 in a group one does not lead), 4 (the search, the class mask first; one at a time), 0x0840 sub 0x40 (the players); the Group menu gains Search, Register and Unregister after the disc's eight. The client's own: a search no server answers is given up after 30 s (the live game waits for ever). The live words past the disc's table are `livewords.rs`' (rows 1840-1889). | Unit tests of every message both ways (bytes), the feature word's gates (each bit and none, as a control), the sell and bid forms' fields, keys, boxes and wire under 0x08, without it and with no word, CanSell's three rules, 137, `LevelRange` on worked values, the sort's four columns, the window's states, keys, levels, pickers, Options, help and a pointer on each part (no notes before a draw: nothing hit), the Group menu's entries off CLIENT's image (the disc's eight unchanged with no word), `/lfg`'s words and `/lfg` alone; `livewords`' 50 rows word for word against the live game's own `VIStringTable` in a retail save state (`$EQOA_LIVE_STATE`) |
| fishing | `VIClientPart3FC10` and `VIWndFishing` (CLIENT `viclientpart3fc10.cpp`, `viwndfishing.cpp`; `fishing.rs`, `fishplay.rs`): 0x0F02's ten cases (Start opens mode 36 from play, else the session is cancelled; Stop; Ready; Caught takes the catch's item into the inventory; Waiting; 6 closes the catch list; Loot opens it; Missed, Lost, Damaged and their words), the 0x0F01s (Cast with the quality after the pole's (wear 20) and the bait's (21) checks and words 1464-1466, Cancel, Reel, Pull, Keep), and Msg00B2 cancelling a session going. The window: the power meter on the game's clock (VITimer's ticks: falling over 500..1500 after a cast, rising over 1500..2500, a release or the left stick pushed forward throwing it; the quality from the power: 0 in 56..63, 5 in 41..78, 15 else), the catch list (Take All, each item, Leave All) with its description box, the 5,000-tick message box, the chat line (Enter) and C held to scroll the chat box; `FindWater` on the scene (a ray ten ahead, an environment ray for water, a solid under it) and `LoadTargetEffect`'s splash (SPELLFX.CSF's 0x2B6BF329) on the water. The cast is on the LEFT stick (`m_keys[3]`). go-eqoa-server offers it since 2026-10-28 (`handlers/fishing.go`: a session on a quick slot's use of the pole, a weapon set holding one, or /fish; Return Home's can of worms made wear slot 21 by its `tools/seed_fishing.py`) | the decomp line by line: every 0x0F01's bytes and every 0x0F02 case, Tick's boundaries in ticks (the EE's chopped 0.7 x 120 = 83 against IEEE's 84 the control), the quality's edges, the catch list off 0x0F02 7's bytes, `pointer::testing`, the window at 30, 60, 144 and 165 Hz, each with a control; `FindWater` on TUNARIA.ESF's Freeport docks, every outcome. Live (2026-10-28) against a go-eqoa-server with a test hook: a whole session (a missed cast, a perfect one, the catch kept, Pull, Stop) and the splash on the water |
| duels | The live game's duel (SOE's final CLIENT, eqoa-live-1500, read in a retail save state; the Frontiers disc has none): its duel part (`VIClient+0x50DE8`, `duel.rs`: 0x1502's fifteen sub-ops, 0x1501's ten requests, the invitation queue, `IsDueling`), `VIWndDuel` (`duelwnd.rs`, 1,160 bytes, vtable 0x013F87D0: `DrawInvite`'s window, text, scroll and countdown on the client's clock; `DrawWager`, `VIWndTrade` copied with its own title (1867), legend, "Cancel duel?" box and accept glow; `VIWndDeposit`'s live mode 4), `VIWndGame`'s modes 43 and 44, the live Community menu's Duel and the compass's orange patch at the duel's centre (`DrawPatch`'s tail; `duelplay.rs`, `hud.rs`); go-eqoa-server offers the window's messages with its 0x7E09 (`net`, answered at once) and sends the feature word 0x07F5, whose bit 0x10 the challenge and the surrender need. The live words the disc's WORDS.TXT lacks (1859-1869, 1872, 1883) are carried as the live game's (`duel::live_word`), a server's own WORDS.TXT winning where it has the row | `duel`'s, `duelwnd`'s and `duelplay`'s tests: every message's bytes against the live code's reads and writes, the window's keys and drawing, the menu's entry against the live menu's place (with CLIENT's image), `TargetInRange` on Freeport's ground (with the disc); end to end between two clients on go-eqoa-server (2026-10-29: a challenge from the menu and from `/duel`, the wager paid, the hits at half, a defeat, a surrender, a lapse, a decline) |
| a server's own races | Not the game's: go-eqoa-server keeps races CLIENT has no slot for in a table (`racedefs`) and tells every client, on every wire site, the game's race each passes as, so items, cameras and `$Race` stay that race's. Where it opens them at creation (its `world.open_races`, and `world.all_classes` for every class for every race) it offers after the first character list (0x7E1E, answered 1) and sends the races before the world (0x7E1F, `net::creation`: id, the game's race whose stage place, cameras, music and starting city it takes, a human's city, bonuses, classes, bodies, name, short name, description); the create pages read them through `create/tables.rs` (a thread's own offer, the session's): the race page lists them in their alphabetical places with their text, the class page lights their classes (or every class for every race), the review gives their bonuses and city; their bodies are CHAR.ESF's, which the pregame does not read, so it reads them out of it as the console streams an object: found in the file's own directory (its 0x9000 table, `esf::ResourceDir`, the game's `VILoader::Find`), each body's CSprite record (self-contained) read alone and parsed off the frame's thread (`pregame::files::cut`: natively a thread, in a page slices of the disc image between frames; a few MB of the 148, where until 2026-11-10 the whole file was read and parsed for them, in a page into its memory), their `like` race's body standing in until then and a figure made again only where what it was built of changed (`Figure::refresh`, by the questions its build asked of the library, `esf::Library::record`), and the framing scaled to the body's height (`create::body_framing`); character select draws them so too. A server that never offers it, and this client before it, are the game's alone. This client answers its offer (0x7E1C) and is told, by character name, who reads differently and that race's two words (0x7E1D, the whole list each time; a second race needs nothing new here). `racelabel.rs` keeps the list (one a program, none at a new world entry; a thread's own, so tests do not meet) and each place a named character's race is drawn asks it first: the info window (`Play::target_info_text`), the trainer's header, the who list and its sort, the guild roster and its sort, the buddy list, the group search's list, the duel invitation, a patch's search window. Character select shows no race. An item's race list (`infotext`) stays the wire race's: it says who may wear it. The group search's sort by race (`Lfg::sort`, CLIENT's rank table) and a patch's sort of the who list (`PatchSort`, S2's) keep the wire race's rank | `racelabel`'s test: the list's bytes as the server writes them, one cut short at every byte kept out, a later list replacing the whole; a test at each site that a name on the list shows the word and one not on it the game's; `net`'s: the offer answered, a short one and a 0 not; end to end on go-eqoa-server with Lagerbottoms and Drizzt on a copy of the live data (2026-11-07). Creation's: `net::creation` (the server's own bytes, every cut refused, another version refused), the session's offer answered and its races kept (a cut list leaves them), `tables`' list places, classes, bodies and stand-ins and `review`'s cities (each with a control: no offer, the game's), `res::cut_bodies` (a cut body builds as the whole file does, its sprite loads) and `sprite_height` (the default scale counted; the control, the bare skeleton) against the disc; end to end on go-eqoa-server's `open-races` with every race made through the pages, entering its city in its body, a build without it and a server with the switches off showing the game's alone (2026-11-07) |
| a server's races' own options | Each race's own choices as go-eqoa-server lists them (its offer 0x7E22, answered 1 by the session; its options 0x7E23, `net::raceopts::read_options`, kept as the session's `race_options`; the looks chosen 0x7E24, `read_looks`, kept on the session until the game takes them, so the pregame, the world and a straight login all get them): a row a body (the character's model), a colour or a texture, each step named, a body's at its size against the race's own, each colour or texture row with its parts by body (palette entries, and rectangles of the texture a triangle's UV centre must fall in). The appearance page shows a race's rows for its sex in place of the four (`misc.rs` `Opts`: a row of one step or of a part the chosen body lacks hidden, a body row making the model anew, four in view scrolling, the review framing a little farther); Enter hands up every row's step (`take_options`), Create sends them after 0x002B's own fields (`raceopts::choices_block`, none for none); the review, character select (by name) and the world (a player's puppet by its channel name; another look or none rebuilds it, `apply`) draw the look with `raceopts::dress`, only on the body it was chosen on. A colour is a recoloured copy of the part's texture (`render::recolor`: HSL, a dye or a tone), named apart (`recolored`: never a DictID the library has) and resolved by `LibraryTextures` from its source's levels, a texture pack's too, under a key of its own; an untextured layer's colour and the material's emissive are recoloured in place. A body a race's options offer holds a player's items as its race's own (`racebody`), is read by the pregame with the race's own (`tables::bodies`, `stand_in`) and stands at its size (`Figure::scale`, `body_framing`) | `net::raceopts`' tests (the server's bytes, every cut refused, another version and an unknown kind refused, the choices' bytes), the session's (the offer answered, a cut one and a 0 not; the options kept, a cut list leaving them; the looks kept until taken), `newchar`'s (none chosen: 0x002B byte for byte the game's; chosen: its bytes plus the block), `render::recolor`'s (0 and an unknown mode leave every colour; a dye's hue with the shading kept; alpha kept; names stable, distinct, never a taken one), `raceopts`' (a colour on a whole entry and within a rect, nothing for a colour of 0, a texture the library lacks or an entry the model lacks; a look only on its own body; the disc's fungusman: every first step the body as built batch for batch, the cap recoloured alone, the texture its source's texels recoloured under another key, the source unchanged, a human untouched; drawn on the GPU: every first step the plain body's PNG byte for byte, a crimson cap not), `misc`'s (a race's rows, stepping, a body hiding a row, Enter's steps, the form's steps back, scrolling; the control: a human has the four), and the `racebody` sweep unchanged; contact sheets of every race's steps; end to end on go-eqoa-server's `race-options` (2026-11-08): a fungusman made through the pages in the red body, ash skin, gold cap and teal growths, shown so on the review, at character select and in the world |
| the GM's channel | `VIClientPart382E8` (CLIENT `viadmin.cpp`; `admin.rs`, `adminplay.rs`): 0x0700 turns it on (sub-op 35, a zigzag int: above 0 the commands, not 0 the menu entry) or asks a Yes/No question with a name (50: word 1189, Yes 0x0701 48, No 49). On, the start menu keeps its first entry, TEST (`OpenStartMenu`): Avatar (the target's actions, Buff PC, Broadcast, Render), Navigation (Goto Zone, Goto Location, Goto Player, Run Speed), Design, Programming (Show BPS, Trigger, Network, Server Load) and Version. Every command is one 0x0701 (a sub-op and its fields as `Show`, `DoText`, `Send16`/`Send17`/`Send33`/`Toggle19` write them) or 0x0702 (`Do2`); a command that asks first opens the game window's edit box (`ShowNameClear`, `ShowTargetPlayerName`); `/create`, `/mastery`, `/tradelvl` while on, and SOE's final live client's `/rst_mastr`, `/rst_both`, `/rem_abil` (0x0701 57-59 and the text), `/banktunar` (56 and a zigzag number) and `/servdown` (101); the auction's hours in minutes for a GM (`InMinutes`). The TEST menu's own entries act on what the client has: the creatures' walk and glide (Extrapolate, Interpolate), the hour held (day-night), the personal light, the weather, Flora, Hide UI, Fast run, Show BPS, DISPLAY POS, Toggle Stats. Windows: `VIWndBuffPC` (mode 27, `buffpc.rs`), `VIWndGoto` (mode 4, `gotownd.rs`: `MoveToGrid`'s square, `MoveTo`'s floor cast from 300 above to 300 below, again once the zones there are in, `Placing::MoveTo`, as `EnterWorld` streams them before it casts), `VIWndNetStat` and `DrawNetStats` (`netstat.rs`, the server-load channels 0x44-0x6B). The network simulation's values (sub-op 18) are sent and set on the route; the socket-level lag-and-loss simulator under them is not in `drdp`. go-eqoa-server sends it to a GM's account since 2026-10-28 (`handlers/gmchannel.go`). Not retail: a server that names its triggers offers the names beside the channel (0x7E07, a u32, answered 2 by `net::session`, `TRIGGERS_ALL`, as a PS2 ignores it; a server from before 2026-11-09 takes any answer but 0 as 1) and sends them, the whole set each time they change (0x7E08: a u8 count, each trigger's u8 line 0-7, u8 flags, bit 0 on and bit 1 running, and a name of at most 32 bytes of UTF-8; `admin::read_triggers`); Programming's TRIGGER lines then show the names (`Menus::labels`, keyed by `Do2`'s message and the entry's id, a `Label`), one switched off drawn in a dim grey (a greyed teal selected: `Label::dim`), " *" after one running, a name too wide for its bar cut with "..." before that tail (`startmenu::fit_label`), an unnamed line the game's word. A server that lists every trigger sends the whole table in 0x7E08's place for the answer 2 (0x7E36: a u16 count, each trigger's u32 slot, u8 flags and name; `admin::read_trigger_list`), and the TRIGGER menu is then a line a trigger that is on, by slot (`adminplay::set_trigger_list`: the client's own message `MSG_TRIGGER_SLOT` with the slot for its id, labelled "slot name", an unnamed one's slot and the game's word; CLIENT's eight lines kept in `Menus::trigger_lines` and put back with no list or none on), seven bars shown and scrolled as `VIWndMainMenu` scrolls any longer menu, an open menu's selection kept within its lines when the list changes (`MainMenu::refit`); a line fires its own slot (0x7E37, a u32, `admin::fire_slot`), where `Do2`'s byte reaches the first 256 | every 0x0701 sub-op's bytes against the decomp's writes, `Recv0700`, the start menu with and without TEST off CLIENT's image, the trigger names read and drawn on their bars (with no names, the game's word; one switched off in the dim colours, on in black and the selected teal) and their keys on the image's TRIGGER entries, the whole list read, made into the TRIGGER menu (on the image's TEST tree too, CLIENT's eight put back) and paged through `VIWndMainMenu`'s own keys, its lines firing 0x7E37, both windows through `pointer::testing`, the slash commands, the auction's minutes, the flow through `Play` over a recording session, each with a control. Live (2026-10-28) against go-eqoa-server with a test hook (0x0700 35 at world entry for an acctlevel 1 account, every 0x0701 logged and decoded): the TEST menu, Navigation and the Goto window, Goto's teleport, BROADCAST echoed, the prompt answered, KILL on the target, the simulation's values, TRIGGER, the position and BPS readouts |
| `snd` | The sound, as the PS2 makes it: the SPU2 (the decomp's native build's `spu2.c`: ADPCM, Gaussian interpolation, ADSR, the two cores' mix), SNDDRV, the IOP's sound driver (`modules/snddrv`: the command handlers, the 100 Hz XM thread, the BGM stream, the XM player reading its module in place), with the IOP's threads as state machines on the SPU2's sample clock; and `VISoundDevice`, `VIWave`, `VIXm` (the EE half: playbacks and handles, priority stealing, the SPU and XM-pool allocators, uploads a block a frame, the BGM request slots and cross-fade), generic over the float model | **sample for sample against the decomp**: the decomp's native build's `build/oracle_snd` runs the decomp's SNDDRV over the same SPU2 on a deterministic coroutine IOP, and the decomp's own VISoundDevice above it. `tests/oracle_snd.rs`: UI.CSF's waves, AMBTRACK.ESF's modules and two BGMs through every command, 1,924,000 frames and the status blocks equal; `tests/oracle_snddev.rs`: 2,233 calls as the game makes them, 729 packets equal to the byte, 1,132,000 frames equal. Planted samples, the ADPCM rounding, the XM pan law and the BGM fade step each fail them. Found: `VIWave::Create` sets volume 1 and pan 0 over the record's. Departures, each only where the console loses a command, each with its test, control and planted bug: nothing that finds the 128-word packet full is dropped, where the console's `SoundCmd` drops it (a crowd's frame: a pack's swings and hits started at once, 26 words a sound, and a 24-creature fight overflows the packet about one frame in ten): it and what comes after it wait in the device's backlog and go in the packets after the first, in order, at once while the IOP takes them (`tests/device_backlog.rs`, `tests/device_upload.rs`; with the console's own rule, `SoundDevice::console_drops`, `tests/oracle_snddev.rs`'s packets are the decomp's, its crowd's full frame included); an upload's next block waits for the last one's copy; and the client's own frames: between two of the game's frames a playing sound's volume, pan and pitch are held for the game's frame (`SoundDevice::set_between`, told by the viewer every frame drawn), so Frame Rate 60 and 165 send the console's packets word for word and make its sound sample for sample (`tests/device_cadence.rs`; F3 20261026-075325: 698 commands lost in 40 s at 60 before it, live). The creatures' sounds as the console makes them (`play.rs`, F3 pass 25): a creature's sound triggers trip only where `VIHSprite::Process` runs, for an actor `RasterActor` rasters (`World::raster_actors` under the drawn view) and the target, so one behind the camera or a wall plays no swing, hit or step (`Play::keep_rastered_trips`; this client poses every creature within its off distance); and with more than the game's 24 shown (NPC/PC Display) only the 24 nearest the listener make theirs, the PS2's slots (`heard_slots`, `hush`) |
| `eqoa` (sound) | `audio.rs`: SNDDRV on the audio device's callback thread (cpal, 48 kHz, resampled when the device will not take it), the EE's SIF to it (a call at once, one waiting for a vblank left running and the link busy, as `sceSifCheckStatRpc`); the output watched once a frame (`Watch`): a device gone (its own word, `DeviceNotAvailable`, as WASAPI and Core Audio say it; or no callback in 2 s, as an ALSA device lost does) puts the driver on the wall clock (its frames dropped, the game's sound keeping its clock) while an output is looked for at once, then after 1 s and waits doubling to 30 s, and the first stream that calls back takes the driver back where it is; a start with no output looks the same way; the log says when it stopped, a failure once, and when one plays (F3 crash 20261024-001640's log: a PC woken from sleep, its device gone, the sound lost until a restart); `EQOA_AUDIO_LOST_TEST=<ms>[,silent]` takes the device as gone, or pauses its stream; `sound.rs`: `VIScene::SetSoundTrack` (the ambient tracker music of the terrain profile under the camera, day and night, its 15-second cross-fades, `amb_underwater` under water), the music regions (`VIStreamAudioSprite`, 0x2E00, on BGM slot 1), `VIBattleMusic`'s streamed half (a random `battleNN.bgm` on slot 0 while the player's combat byte is set), `VIUI::SoundPlay` and `PlayCue` (UI.CSF and FX.CSF resident and flushed up at start, names from UISOUND.TXT, volumes from SUPPORT's `sUISounds`: level up, dialogs, the answer box, `respawn` at world entry), and the characters' sounds (`vi::csprite`: the play list's sound per layer, fired by the animation's Primary/Secondary Sound triggers in `VICSprite::Process` at `CalcVolumeAndPan`'s volume and pan with a `rand()` pitch, and the continuous sound; a creature's waves shared while it is loaded); `vi::emit`: `QueryEmittersAtLocation` and the sprites' `QueryEmitters`, `VICamera`'s view matrix. `eqoa listen <world> <x> <z> <s> <out.wav> [hour] [walk] [cues] [fight]` renders it offline. In a page the driver runs on the game's thread, mixed a little ahead of the page's audio clock for an AudioWorklet that only plays what it is handed (`Audio::feed`, `web/sound.js`), and the music, which a page can read only asynchronously, is read whole before the device may start it (`bgm.rs`: `Disc::ready`, asked through `Link::bgm_ready`); natively too, on a thread of its own (`bgm::read_on_a_thread`), so the driver, under the lock the output's callback and the game's thread both take, never waits on the disc (F3 20261029-025532: a callback once mixing for 8,363 ms) | `audio.rs`'s tests: a device gone left for another at once and said back only at the new stream's first callback (a stream calling back every 30 ms for a minute the control), a stream silent 2 s gone and not a frame sooner, a stream that opens but never plays a failed look, the looks' waits (1, then 2, 4, 8, 16, 30 s), each failure said once, the driver on the wall clock while there is no output and waiting with it off; each failing with its planted bug; live (`eqoa boot`, cpal on PulseAudio): the device taken as gone, and its stream paused, each stopped, opened again and played. `bgm.rs`'s test: a BGM streamed through the page's cache, its file handed over frames after it was asked for, equals the disc's stream for 20 seconds sample for sample, never read before it is there (a copy one bit off differs); natively, through the thread with a read 400 ms slow, the same, and no call of the driver's held for half of it (the control: the driver's own slow read holds its call for all of it); the gate leaves `oracle_snd`/`oracle_snddev` equal. The emitter query against brute force over every placed actor (`vi/tests/emitters.rs`: TUNARIA's 1,101 music regions, 4,404 points, keys and order equal; a moved key or the wrong room fails it). The scene logic is otherwise held to the decomp by reading and by its WAVs (footsteps every 400 ms walking, the battle track and back), not yet by an oracle. The weather's intensity damps the ambient track, and the atmosphere's rain (`rain_lt`, two voices) and thunder (`lightning_far02`) play out of SKY.CSF (resident). The tracks are damped by the outdoors probe (`vi::world::Outdoors`). The effects' sound sprites (SPELLFX's: a swing's hits among them) are heard by `spells.rs` as `VIScene::UpdateSoundEmitters` hears them: each sound actor has its own copy of its sprite (`CreateActor` copies a sprite whose `GetInstType` is 1), so its own voice, pan and attenuation, started the first frame its sphere holds the camera and stopped when it no longer does or the actor goes; 32 at most. Measured against the decomp's native build on a quad attack: one start a strike, 14 against 14 (the client's earlier one voice a sprite started 3, so a quad attack's strikes after the first were silent). Not ported: groups' battle music |
| `render` | wgpu: instanced models, a texture cache by DictID, the strip programs' lighting (colour + ambient + sun, alpha as sun visibility; the ambient each material's own plus its emissive colour, as `VIRaster::UploadPerMaterial` uploads it, so an emissive material stays lit by night: the Sword of Virtue's blade and some 280 items', the world's crystals and lamps, creatures' eyes, `render/tests/emissive.rs`, against PCSX2 in shots of both clients side by side) and back-face culling, GPU skinning (`VIRStrip4`'s four weighted palette matrices), and linear fog on view depth as `VIRaster::SetFog` sets it, the world's far plane the fog's (`CalcFarPlane`, `fog.rs`; the sky's its own), colour arithmetic on the bytes as the GS does it (no sRGB anywhere), and one pass per material layer with `VIMaterial::ConstructTextPass`'s GS state: the alpha test or one of four blend modes (add, subtract, alpha, multiply), colour-only writes for blended layers, wrap modes, the UV transform and its scroll, the layer colour as c/255; every texture's mip levels as the surface cache keeps them (down to 16 a side, `esf::Surface::decode_levels`) and sampled as TEX1 makes the GS (`VIEESurfCache::Set`: MMIN trilinear, LCM 0, so the level is log2(w) + K, w the depth before the camera, the strip programs' 1/Q, and K the layer's bias as `(char)(int)(bias * -127)` sixteenths, `gs_lod_k`; the game's default 0.8 keeps the base to about 80 units, level 1 to 160, level 2 to 320), the effect volumes', particles', strips' and rings' made-in-code materials at the default bias, all on the base under Extended's Mipmaps Off (`set_mipmaps`; `tests/mipmaps.rs` on the GPU); offscreen capture; a streamed zone uploaded as one group (`upload_group`): one vertex, index, instance and static-light buffer, materials shared across groups by texture, sampler and uniform, an identity palette shared, and its commands recorded into render bundles in runs of 32 models, in order, a run wholly outside the view frustum skipped (wgpu tracks every resource a frame names at every submit, which was 14,000 round Freeport); every model drawn relative to the eye (`View::eye`: the instance's translation less the eye first, the view-projection with the eye at the origin built in doubles), so a world position near Freeport's x 25,300, where a float steps 2 mm, never reaches the GPU: the product had given each model a depth error of centimetres (a helm over a head, a lamp on a table trading places), and Mesa's GLSL (GL, and Firefox's WebGL2 on Linux) multiplies `model * pos` first, which let the obelisks' glow shell, 3 cm behind their stone, come through; a character whose body is a skinned LOD sprite (the player races' models: a near mesh to 10, a far one to 100) draws one level (`GpuModel::level`, `Batch::lod`), as `VILODSprite::Raster` picks it by distance, and none of it past its off distance (`VIScene::RasterActor`; `eqoa/src/lod.rs`), both measured from no farther than the game's camera could be: the follow orbit's eye drawn in along its line to the game's 8.0 (`lod::eye`), so the client's longer zoom only moves the camera back (the player's own body keeps its near level, F3 20261021-001920, and as many characters are drawn round the player as at the console's farthest); the options' Level of Detail off draws every LOD body's near level out to its off distance; both levels at once put the far mesh's triangles through the near one's skin; the passes write colour only, so the target's alpha stays 1 (a page's WebGL2 canvas is composited with it, and a picture taken of it wrapped every alpha-tested edge's colour round); the options' Brightness (the client's: the PS2 left it to the TV) puts the finished scene through a table of 256 levels before the labels, the overlay and the HUD, which keep the game's (`render::curve`: by the stored byte, so the same on every GPU, WebGL2's too; at the middle step no pass at all); the options' Render Scale draws the whole frame, scene, plates, labels and 2D layer, 2 or 4 times the target's size each way into a texture of its own with its own depth buffer and averages each block into a pixel, of the stored bytes, rounded half up (`render::scale`: at 1 no pass; no side past 8192, `scale::fit`, x3 or x2 where x4 does not fit); and the options' HUD Sharp draws the 2D layer's other textures as Text's Sharp draws a font, kept to the quad's own texels, a clear texel mixed by its alpha alone (`ui::HudFilter`, ui.wgsl's `mix_clear`); the radial flora's plants as `VIRStrip6` draws them (`upload_flora`, each sprite a model with room for 700, its runs in the drawing order `Draw::Instances`): no normal or vertex colour, so the ambient plus the sun times 0.15 and the point light's falloff times 0.15 at the distance in the plant's own space, and its fade the vertex alpha (`tests/flora.rs`); immediate-mode fans as `VIRFan` draws them (`render::fans`, the effect volumes'): each fan's front face (its first four vertices: the volumes' fans are both faces of a quad and `VIRFan`'s fixed winding parity culls one), lit as `VIRStrip` lights a vertex (colour + ambient + sun + the point light, clamped), fogged, the texel modulated (alpha the texel's times the vertex's) and blended by the material's mode, Z tested and not written; one instance buffer a frame and a draw call per material run, after the sky's billboards and before the particles, as `VIScene::Render` draws its deferred actors; the ground fog's fans, under the options' Ground Fog at PS2 (the default), blended as the GS blends them into the game's 16-bit frame (`render::fog16`: `VIRaster::Init` makes the frame PSMCT16S and sets DTHE in all four draw environments, and a material without the dither flag, an effect volume's, is drawn under DIMX 0x2031312020313120, entries 0 to 3, so every blend adds the pixel's entry and cuts the low three bits: a fan's lift of four levels or less never shows, a darkening of four or less shows twice over, and the fog stops a good way short of its own colour): a blend cannot read the frame each fan finds, so the fans add up their number, alpha, alpha squared and alpha times colour on each pixel into two float textures, Z tested as they are drawn, then in a second pass alpha times the colour's distance from that mean squared into a third, over a copy of the frame before them, and the GS's own steps run over as many fans, a standard deviation's alpha above the mean and one below and a standard deviation's colour above and below, in turn (the count and every sum kept; alphas leaning so far that the one below would be under 0, as many equal fans as keep the sums of the alphas and of their squares; a fan of As 0, which changes nothing, not counted), from the copy as five bits a channel, under each of the matrix's four entries and the four averaged, as a television showed them (its blur spread each 4 by 2 cell of the matrix over its neighbours: under the pixel's own entry a PC's sharp pixels showed a fixed pattern of columns over a swarm, a weapon's glow and the fog, 2026-12-08), the frame changed by what they change it; equal fans come out as the GS's exactly, averaged over the entries, every pixel; the reference is the GS a fan at a time (`set_ps2_sequential`, `EQOA_FOG16=sequential`: a copy and three passes a fan), and over Freeport's sign post's fog at night the sums come within 1 to 2 levels of it, where a blend of eight bits a channel is 6 to 9 too bright (equal fans of the sums alone, or the four entries averaged, posterised the fog into blotches the GS does not draw); made only while a fan of the fog is drawn and only over the rectangle its fans cover, and on no frame larger than 3840 by 2160 (`fog16::MAX_PIXELS`: the copy and the sums are 24 bytes a pixel; a larger one, a Render Scale above 4K, draws the fog as it is); where the target cannot be copied (a page's canvas, a GL window) the scene goes through the curve's texture (`Curve::set_through`), and an adapter without float colour buffers to blend (`fog16::supported`) draws the fog as it is; the characters' blob shadows (`render::shadow`: `SetSky`'s material, shadow.tga modulated, blend mode 3, clamped on both axes, Z tested and not written, fogged, back faces culled as `VIRFan` culls them, `SetZBias(15)` as the GS has it, a constant 2490 of the screen Z, which is a shift of 1/w, its pull taken from the game's camera (8 at most) as every other RasterActor distance; drawn after the particle system's billboards and before the weather's); the billboard program's draws (`render::billboard`: the particles, a held item's glow among them, the weather, the stars and the lightning patches, and the spells' bolts and the weapons' trails) the texel modulated by the colour as the GS's MODULATE does (the program sends it × 128) and covering by the texel's alpha times their own, whether the layer tests or blends: the program sends the alpha × 64 when the layer blends (`BeginBillboards`' alpha scale, × 128 when it tests), MODULATE makes As the texel's 0..255 times that over 128, and the blend takes As over 128 (0x80 one), so the 64 is what keeps a texel of 255 from blending twice over, not a half (read as one, every particle, epic weapon's glow and bolt drew at half the game's cover until 2026-10-30); Dynamic Lighting (`lit`, Extended > Lighting, off by default): a second set of model pipelines, shader.wgsl's text with `lit.wgsl`'s entry points after it, that light per fragment what the strip programs light per vertex (the vertex colour, ambient, emissive and static light per vertex; the sun by the interpolated normal made a unit again, times the sun visibility; the view's `lights` with the personal light first, 16 in all, each the programs' (1 − d/r)·N·L̂; clamped to 1; a radial flora plant `VIRStrip6`'s falloff × 0.15), a fixed light (a fire's) left out on a baked instance (`GpuModel::baked`, `GroupPart::baked`, `fs_lit_baked`), the lights in a uniform of their own (group 3) with a mask of them for each of 24 by 16 screen tiles, each light's sphere box projected on the CPU, a fragment taking its tile's alone (exact: a point in reach is inside the sphere, whose projection is inside the box's); a group records lit bundles beside its own while it is on (`relight`), and a view without lights (the loading screen's gears, a window's model) draws the PS2's way; Ambient Occlusion (`ao`, Extended > Lighting, off by default; the client's, the PS2 has none): the opaque scene's creases and contacts darkened, per pixel (the game's light is per vertex, and Freeport's terrain triangles are 15 units across), between `draw`'s opaque pass and its blended one, so water, glows, the sky's billboards, the effect volumes' fans, the particles, the bolts and trails, the blob shadows, the plates, the labels and the 2D layer draw over it as they were; each pixel's position relative to the eye out of the frame's own eye-relative view-projection inverted in doubles (a world position at Freeport steps 2 mm; the whole inverse, as `view_proj` is made in floats and its w row keeps a millimetre of the eye's translation), its normal out of its neighbours' (the nearer on each axis, not across an edge); twelve samples on a spiral reaching 3 units, each counted by how far it rises above the pixel's plane (past a sine of 0.1) and gone at the radius, their depths out of a pyramid of the depth, four levels of the floats' bits side by side in an RGBA8 texture that WebGL2 draws into too, coarser the farther the sample (Scalable Ambient Obscurance's: read off the depth itself, scattered reads were 2.5 of 4 ms at 3840x2160); at half the window's size, a quarter past 1,440 lines, and the Render Scale's frame as much smaller again (x3 as x2), its reach a share of the frame's height, so the picture is the window's at any size and scale; blurred across and down without crossing a depth edge, multiplied into the frame at its size from the four nearest small values by their depths, alpha kept, faded out from 150 to 250 and with the fog; the frame's depth (made `TEXTURE_BINDING`, the window's and the scale's) read as an unfilterable float through a nearest sampler (wgpu's GL backend leaves a depth texture's own filters linear, which GLES 3.0, ANGLE's WebGL2 among it, counts as incomplete for a texelFetch); run only in the `draw` that `ao::Ao::prepare` readied (the world's frame and a shot's: not the loading screen's gears, the pregame's scenes or a window's model, nor `draw_viewport`); `EQOA_AO` (a page's `?ao=`) on, off, factor, depth or normals over the option, `EQOA_AO_RADIUS`/`EQOA_AO_INTENSITY` for tuning; off, no pass at all | by eye; `render/tests/lighting.rs` (a light's pool between a floor's vertices, which the per-vertex light misses, the control; every pixel of a pool through the tiles against the programs' term, the control a mirrored mask that misses it; the sun per fragment between two tilted normals; a baked instance, a fixed light and the personal light; a plant; a group relit; Dynamic Lighting on drawing a view without lights byte for byte as a renderer that never turned it on); Dynamic Lighting Off byte for byte the build before it in six `shot`s (Freeport by night and by day, aimed at a torch, Neriak, zone 84, the human); `render/tests/ao.rs` (a floor and a wall at Freeport's x 25,300: the floor at the wall's foot darkened and every pixel of the open floor and the open wall not; the same factor there as at the origin, half the radius the control; the view depth and the normals as they are; nothing brightened and alpha kept; a glow added after it adds as much on as off, where darkened with the scene, the control, it would add a quarter less; with Dynamic Lighting, through the Brightness curve, at Render Scale x2 and past 1,440 lines; all fog fading it whole; a camera with no inverse; no `prepare`, and `draw_viewport`, none; off and never on byte for byte; `-- --ignored`: its GPU cost by the GPU's timestamps); Ambient Occlusion Off byte for byte the build before it in six `shot`s (a Freeport room, Freeport's sand by night, Neriak's plaza, the river, zone 84, the human) on Vulkan and on GL, at Render Scale x2 and with Dynamic Lighting on; on, the same picture from the option and from `EQOA_AO`, at x1, x2 and x4, with Dynamic Lighting and with either Ground Fog (the PS2's fog, which reads the frame, steps a channel a 5-bit level up in a few hundred dithered pixels over a darkened one; Exact none); its cost by the GPU's timestamps on the RX 580 here, at Freeport's wall, in a room and on its sand by night: +0.80 to 0.86 ms a frame at 1920x1080, +1.28 to 1.33 at 2560x1440 (half its size, 1280x720), +1.46 to 1.56 at 3840x2160 (a quarter), +1.47 to 1.52 at 1920x1080 x2 and +3.7 to 3.8 at x4 (the passes at 1920x1080: the pyramid 0.07, the occlusion 0.39, the blur 0.10, multiplying it in 0.16 and the pass split 0.07; multiplying it in grows with the frame, 0.65 at 3840x2160 and 2.6 at x4), 0.56 to 2.64 over the test's street of boxes; in a page (Chromium on the RX 580) WebGPU at 60 fps and WebGL2 at its 30 with it on, the same picture; a window covered for 4 s (`EQOA_COVERED`) and two windows at once draw it as one does; `render/tests/fans.rs` (a fan's pixel against the GS's arithmetic: blended once, lit, fogged, added); `render/tests/billboards.rs` (the particles' and strips' buffers are kept from frame to frame, a vertex buffer and two frame uniforms for each of the sky's, the strips' and the world's draws, and a bind group a texture: each frame draws what it is given and nothing of the last, the same pixels as a renderer drawing it first, through a buffer grown past its first 64 KB, and the sky's and the world's drawn in one submit each from their own; made anew each frame they were 31 uniform buffers, 62 bind groups and a vertex buffer under the Lavastorm's fireballs, 0.3 ms of a frame natively; two planted bugs each fail one); `render/tests/billboard_alpha.rs` (a particle's pixel against the GS's arithmetic in integers: added and alpha-blended, white and coloured at half its alpha, a strip the same, as much as a model's blended layer of the same texel adds, and an opaque one tested at As ≥ 128, passing at the particle's full alpha and not at 0.9; the half the billboards blended by before, the control, fails it); live against the decomp's native build on a go-eqoa-server of one's own, in shots of both clients: the Sword of Virtue's glow in hand, its lit area at each strength and its light 61-83% of the game's before and 98-108% after, by day and by night; Minor Healing's visual on the player, its light 72% before and 113% after: the the decomp's native build frame is 16-bit, each blend truncated to 5 bits, so a cloud of faint additions comes out lower there); `esf/tests/lod.rs` (every CSprite's levels against its level sprites built alone), `render/tests/alpha.rs` and `render/tests/curve.rs` (all 256 levels through a table on the GPU, a shot through it, and none again the shot as drawn); `render/tests/scale.rs` (every block's average rounded half up at 2, 3 and 4, the control truncated; a shot with a plate, a label and a 2D quad at 2 and 4 byte for byte the shot 2 and 4 times its size averaged on the CPU), `hud_filter.rs` (every texel's light its width at 2.25, Nearest's whole pixels the control; the nearest texel at a whole scale; a cell and a fill kept to their texels; a clear black texel never darkening an edge; a font Text's); at the defaults four `shot`s (Freeport, Neriak, a zone, the human) byte for byte the same as before Render Scale (x1) and HUD (no HUD in them); the batching and culling change no pixel: six `shot`s (a zone, walks in Tunaria and Odus, the river, the human) byte for byte the same as before, `shot` scrolling its layers by the script's time so a shot is the same picture every run; `render/tests/shadow.rs` (a shadow 0.02 under an opaque ground drawn only for its bias; no bias, the other winding, nothing set the controls); Shadows Off byte for byte the picture before the pass (a build of the commit before it); `render/tests/fog16.rs` (fog fans over a frame against the GS's own steps in integers, under each DIMX entry and averaged: one strong, six middling and twelve faint equal fans exactly at every pixel, every pixel alike (no pattern of the matrix), the faint red lift never showing and the blue darkening more than at eight bits; mixed fans within 6 over the frame; the sequential reference exactly at every pixel, mixed fans too; the pixels no fan covers untouched and the fans drawn as they are by a renderer not told it can add the sums up, the controls; the dither left out fails it; `-- --ignored` its cost); live on a go-eqoa-server of one's own against the decomp's native build's software GS (`VI_GS=cpu`, the GS's arithmetic: what the fog adds over the frame without it in the box it fills, the decomp's native build's own offset taken off by a wall beside it), at Freeport's sign post's blue fog by night (0.9, 6.2, 11.3) there, (3.8, 9.6, 14.3) here and (8.9, 17.4, 23.5) as it was, by day (-2.6, 2.6, 8.6), (-1.7, 4.7, 12.7) and (3.6, 12.2, 21.0), and at the white night fog east of it (33.9, 36.5, 33.1), (35.7, 37.4, 34.8) and (57.4, 60.0, 56.0), the sequential reference within 1 to 3 levels of the decomp's native build at all three; its cost 0.55 ms more a 1920x1080 frame than the fog as it is on an RX 580 (60 overlapping fans), the page at its rate either way (WebGPU 60 fps, WebGL2 its 30) with no more CPU; and the world's particles of blend mode 3 (the Red Swarming Death's swarm, the rotting creatures' flies and stench, smoke, some spells' dark auras, rain and snow: every particle's and weather's material is `SetDither(0)`'s too) the same way with the options' Particles at PS2 (`Renderer::set_ps2_particles`, `billboard.rs`; Exact, a window's viewport, or a renderer that cannot add the sums up, draws them as they are), their sums from the billboard program's fragments (`billboard.wgsl` `fs_sums`, `fs_spread`) into the same copy and sums (one set for the fans and the particles): many faint puffs stop short of their colour, each its own, where eight bits a channel piled the swarm's fifty-odd on a pixel into a dark mass (`render/tests/particles16.rs`: one strong, six middling, twelve faint and fifty swarm-like equal particles the GS's integers exactly at every pixel, the fifty short of the colour eight bits reach; mixed within 6 over the frame and over half of it; the sequential reference exactly, mixed too; the switch off, no sums and an additive particle drawn as they are and the pixels none covers untouched, the controls; the runs never marked fails it; `-- --ignored` its cost, +0.5 ms a 1920x1080 frame on an RX 580 with a whole swarm in view); live on a go-eqoa-server of one's own beside the decomp's native build's software GS at the same moment (its DMA recorded, `VI_DMA_REC`, and replayed through `VI_GS=cpu`; its GPU path rounds each blend where the GS cuts, so its swarm is redder and brighter than a PS2's): the swarm's pixels (39.5, 11.8, 12.3) on the GS, (42.0, 12.0, 12.4) here and (49.5, 13.0, 12.2) at eight bits a channel, and the sequential reference within 3 levels of the sums; a spell's dark aura (SPELLFX's 11th, 0x8E4AA1F7) darker and speckled, as the GS shows a faint darkening twice over, the sums within a level of the reference; Exact the old picture byte for byte (eight spells' shots), and PS2 too where no particle of mode 3 is drawn. The additive particles (the fires, the glows, most spells) are still blended at eight bits, where the GS's cut takes off every lift under five levels |
| `render` | wgpu: instanced models, a texture cache by DictID, the strip programs' lighting (colour + ambient + sun, alpha as sun visibility; the ambient each material's own plus its emissive colour, as `VIRaster::UploadPerMaterial` uploads it, so an emissive material stays lit by night: the Sword of Virtue's blade and some 280 items', the world's crystals and lamps, creatures' eyes, `render/tests/emissive.rs`, against PCSX2 in shots of both clients side by side) and back-face culling, GPU skinning (`VIRStrip4`'s four weighted palette matrices), and linear fog on view depth as `VIRaster::SetFog` sets it, the world's far plane the fog's (`CalcFarPlane`, `fog.rs`; the sky's its own), colour arithmetic on the bytes as the GS does it (no sRGB anywhere), and one pass per material layer with `VIMaterial::ConstructTextPass`'s GS state: the alpha test or one of four blend modes (add, subtract, alpha, multiply), colour-only writes for blended layers, wrap modes, the UV transform and its scroll, the layer colour as c/255; every texture's mip levels as the surface cache keeps them (down to 16 a side, `esf::Surface::decode_levels`) and sampled as TEX1 makes the GS (`VIEESurfCache::Set`: MMIN trilinear, LCM 0, so the level is log2(w) + K, w the depth before the camera, the strip programs' 1/Q, and K the layer's bias as `(char)(int)(bias * -127)` sixteenths, `gs_lod_k`; the game's default 0.8 keeps the base to about 80 units, level 1 to 160, level 2 to 320), the effect volumes', particles', strips' and rings' made-in-code materials at the default bias, all on the base under Extended's Mipmaps Off (`set_mipmaps`; `tests/mipmaps.rs` on the GPU); offscreen capture; a streamed zone uploaded as one group (`upload_group`): one vertex, index, instance and static-light buffer, materials shared across groups by texture, sampler and uniform, an identity palette shared, and its commands recorded into render bundles in runs of 32 models, in order, a run wholly outside the view frustum skipped (wgpu tracks every resource a frame names at every submit, which was 14,000 round Freeport); every model drawn relative to the eye (`View::eye`: the instance's translation less the eye first, the view-projection with the eye at the origin built in doubles), so a world position near Freeport's x 25,300, where a float steps 2 mm, never reaches the GPU: the product had given each model a depth error of centimetres (a helm over a head, a lamp on a table trading places), and Mesa's GLSL (GL, and Firefox's WebGL2 on Linux) multiplies `model * pos` first, which let the obelisks' glow shell, 3 cm behind their stone, come through; a character whose body is a skinned LOD sprite (the player races' models: a near mesh to 10, a far one to 100) draws one level (`GpuModel::level`, `Batch::lod`), as `VILODSprite::Raster` picks it by distance, and none of it past its off distance (`VIScene::RasterActor`; `eqoa/src/lod.rs`), both measured from no farther than the game's camera could be: the follow orbit's eye drawn in along its line to the game's 8.0 (`lod::eye`), so the client's longer zoom only moves the camera back (the player's own body keeps its near level, F3 20261021-001920, and as many characters are drawn round the player as at the console's farthest); the options' Level of Detail off draws every LOD body's near level out to its off distance; both levels at once put the far mesh's triangles through the near one's skin; the passes write colour only, so the target's alpha stays 1 (a page's WebGL2 canvas is composited with it, and a picture taken of it wrapped every alpha-tested edge's colour round); the options' Brightness (the client's: the PS2 left it to the TV) puts the finished scene through a table of 256 levels before the labels, the overlay and the HUD, which keep the game's (`render::curve`: by the stored byte, so the same on every GPU, WebGL2's too; at the middle step no pass at all); the options' Render Scale draws the whole frame, scene, plates, labels and 2D layer, 2 or 4 times the target's size each way into a texture of its own with its own depth buffer and averages each block into a pixel, of the stored bytes, rounded half up (`render::scale`: at 1 no pass; no side past 8192, `scale::fit`, x3 or x2 where x4 does not fit); and the options' HUD Sharp draws the 2D layer's other textures as Text's Sharp draws a font, kept to the quad's own texels, a clear texel mixed by its alpha alone (`ui::HudFilter`, ui.wgsl's `mix_clear`); the radial flora's plants as `VIRStrip6` draws them (`upload_flora`, each sprite a model with room for 700, its runs in the drawing order `Draw::Instances`): no normal or vertex colour, so the ambient plus the sun times 0.15 and the point light's falloff times 0.15 at the distance in the plant's own space, and its fade the vertex alpha (`tests/flora.rs`); immediate-mode fans as `VIRFan` draws them (`render::fans`, the effect volumes'): each fan's front face (its first four vertices: the volumes' fans are both faces of a quad and `VIRFan`'s fixed winding parity culls one), lit as `VIRStrip` lights a vertex (colour + ambient + sun + the point light, clamped), fogged, the texel modulated (alpha the texel's times the vertex's) and blended by the material's mode, Z tested and not written; one instance buffer a frame and a draw call per material run, after the sky's billboards and before the particles, as `VIScene::Render` draws its deferred actors; the ground fog's fans, under the options' Ground Fog at PS2 (the default), blended as the GS blends them into the game's 16-bit frame (`render::fog16`: `VIRaster::Init` makes the frame PSMCT16S and sets DTHE in all four draw environments, and a material without the dither flag, an effect volume's, is drawn under DIMX 0x2031312020313120, entries 0 to 3, so every blend adds the pixel's entry and cuts the low three bits: a fan's lift of four levels or less never shows, a darkening of four or less shows twice over, and the fog stops a good way short of its own colour): a blend cannot read the frame each fan finds, so the fans add up their number, alpha, alpha squared and alpha times colour on each pixel into two float textures, Z tested as they are drawn, then in a second pass alpha times the colour's distance from that mean squared into a third, over a copy of the frame before them, and the GS's own steps run over as many fans, a standard deviation's alpha above the mean and one below and a standard deviation's colour above and below, in turn (the count and every sum kept; alphas leaning so far that the one below would be under 0, as many equal fans as keep the sums of the alphas and of their squares; a fan of As 0, which changes nothing, not counted), from the copy as five bits a channel, under each of the matrix's four entries and the four averaged, as a television showed them (its blur spread each 4 by 2 cell of the matrix over its neighbours: under the pixel's own entry a PC's sharp pixels showed a fixed pattern of columns over a swarm, a weapon's glow and the fog, 2026-12-08), the frame changed by what they change it; equal fans come out as the GS's exactly, averaged over the entries, every pixel; the reference is the GS a fan at a time (`set_ps2_sequential`, `EQOA_FOG16=sequential`: a copy and three passes a fan), and over Freeport's sign post's fog at night the sums come within 1 to 2 levels of it, where a blend of eight bits a channel is 6 to 9 too bright (equal fans of the sums alone, or the four entries averaged, posterised the fog into blotches the GS does not draw); made only while a fan of the fog is drawn and only over the rectangle its fans cover, and on no frame larger than 3840 by 2160 (`fog16::MAX_PIXELS`: the copy and the sums are 24 bytes a pixel; a larger one, a Render Scale above 4K, draws the fog as it is); where the target cannot be copied (a page's canvas, a GL window) the scene goes through the curve's texture (`Curve::set_through`), and an adapter without float colour buffers to blend (`fog16::supported`) draws the fog as it is; the characters' blob shadows (`render::shadow`: `SetSky`'s material, shadow.tga modulated, blend mode 3, clamped on both axes, Z tested and not written, fogged, back faces culled as `VIRFan` culls them, `SetZBias(15)` as the GS has it, a constant 2490 of the screen Z, which is a shift of 1/w, its pull taken from the game's camera (8 at most) as every other RasterActor distance; drawn after the particle system's billboards and before the weather's); the billboard program's draws (`render::billboard`: the particles, a held item's glow among them, the weather, the stars and the lightning patches, and the spells' bolts and the weapons' trails) the texel modulated by the colour as the GS's MODULATE does (the program sends it × 128) and covering by the texel's alpha times their own, whether the layer tests or blends: the program sends the alpha × 64 when the layer blends (`BeginBillboards`' alpha scale, × 128 when it tests), MODULATE makes As the texel's 0..255 times that over 128, and the blend takes As over 128 (0x80 one), so the 64 is what keeps a texel of 255 from blending twice over, not a half (read as one, every particle, epic weapon's glow and bolt drew at half the game's cover until 2026-10-30); Dynamic Lighting (`lit`, Extended > Lighting, off by default): a second set of model pipelines, shader.wgsl's text with `lit.wgsl`'s entry points after it, that light per fragment what the strip programs light per vertex (the vertex colour, ambient, emissive and static light per vertex; the sun by the interpolated normal made a unit again, times the sun visibility; the view's `lights` with the personal light first, 16 in all, each the programs' (1 − d/r)·N·L̂; clamped to 1; a radial flora plant `VIRStrip6`'s falloff × 0.15), a fixed light (a fire's) left out on a baked instance (`GpuModel::baked`, `GroupPart::baked`, `fs_lit_baked`), the lights in a uniform of their own (group 3) with a mask of them for each of 24 by 16 screen tiles, each light's sphere box projected on the CPU, a fragment taking its tile's alone (exact: a point in reach is inside the sphere, whose projection is inside the box's); a group records lit bundles beside its own while it is on (`relight`), and a view without lights (the loading screen's gears, a window's model) draws the PS2's way; Sun Shadows (`sunshadow`, Extended > Lighting, off by default, drawn only with Dynamic Lighting on): a shadow map of four cascades (a 2D depth array, 2,048 a side natively, 1,024 in a page and on Android), the spheres round the view's depth slices 0 to 19, 19 to 43, 43 to 94 and 94 to 250, each drawn every frame (drawn in turn, as at first, the far two left a moving thing's shadow where it had been at every other frame, and its sunlit side in it), each an orthographic view along the sun as it is that frame, built in doubles relative to the eye and snapped to its texels, which stay put in the world as the camera moves and as the sun turns (`sunshadow::Grid`: each cascade takes back what the turn moves the middle of its slice by, so a point moves within its texels by its depth from there times the turn, and the shadows move with the sun a little every frame; taken in eighths of a degree, as at first, they stood still for 1.25 s and then jumped, and the light's axes turned from the world's origin instead swept the texels through Freeport a dozen a frame), the sun's path's own axis the map's up; drawn each frame the sun is up from the frame's opaque layers whose first layer is opaque, both faces, a vertex whose normal is turned from the sun put back 0.5 along the light (a cave's roof or a ceiling casts; an awning's patches and a roof's planks a little over its top do not shadow it), a layer whose texels' least alpha times its colour's is 0.5 or more as depth alone and any other alpha tested as fs_main tests it (leaves cut out); a zone's casters recorded at its upload in clusters of members by the 48-unit cell their box's middle is in (the terrain and the sprites placed all over the zone apart), each culled against a cascade's box (an ordinary cluster only as far toward the sun as a caster 150 over what it shadows could reach from), and the models by the world box their instances were last set to; not the flora, the sky, a blended layer, the particles or anything `draw` does not draw; the world then through a third set of model pipelines, lit.wgsl's text with its sun line taking the lesser of the strip programs' sun visibility (colour.a × static.a, a bake's) and the map's (four bilinear comparisons a texel apart from a point moved off the surface along its normal by 1.5 texels times the sine of the sun's angle and 1 texel toward the sun, faded out from 212.5 to 250 before the camera; the seams not blended: an edge moves by under a pixel as one passes it, and blending cost 0.16 ms at 1080p) and a plant's sun the map's, a module of their own (the lit pipelines alone untouched), and the groups' runs through bundles recorded for them; no shadows while the sun is under the horizon (from half a degree up to full at six) or its light is black; Light Shadows (`lightshadow`, Extended > Lighting, off by default, drawn only with Dynamic Lighting on): a cube map round each of the frame's most important point lights (brightness times reach over distance, 8 natively and 4 in a page and on Android, a light holding a map keeping it until another's rank passes its by half again, each shadow fading in and out over 0.25 s as maps change hands), six faces along the world's axes widened each side by the filter's reach and a texel more, layers of a 2D depth array of 16 bits (512 a side natively, 256 in a page and on Android; a layer more than the maps use, as wgpu's GL backend makes a square 2D texture of a multiple of six layers a cube map array, which a 2D array's comparison samples as nothing); a map's static casters (the groups' members that do not move, culled instance by instance against the light's sphere and each face) drawn once into a cache once the light has stood still 0.1 s and again only when a zone in its reach comes or goes, the movers (models, animated props) over a copy of the cache each frame in the faces they are in (a pass writing the cache's depth: wgpu's GL backend copies a texture through a colour attachment), a moving light drawn whole each frame; what is nearer a light than 0.5 casts nothing for it, nor a body whose own box holds it, nor the personal light's own body (a skinned body by its box's footprint; a held item by its own box: a sword held across the body at rest straddled the lantern's line and cast nothing, petition 1389), nor a placed thing no more than 6 across whose box holds it (its fixture: a street lamp's housing, whose floor filled the downward face and darkened a square under every lamp); a light of the moment (a held item's glow, a spell's) casts what does not move alone (riding its carrier, it flipped the carrier's shadow on and off); a light of the moment's map held where it was drawn while the light sways within 15 cm of it; the receivers lit.wgsl's text with the point term times the light's visibility (a tent of the map's texels three each way natively, nine bilinear comparisons, two each way and four in a page and on Android, from a point moved off the surface along its normal as far as the tent reaches), with the sun's map too while Sun Shadows are on | by eye; `render/tests/lighting.rs` (a light's pool between a floor's vertices, which the per-vertex light misses, the control; every pixel of a pool through the tiles against the programs' term, the control a mirrored mask that misses it; the sun per fragment between two tilted normals; a baked instance, a fixed light and the personal light; a plant; a group relit; Dynamic Lighting on drawing a view without lights byte for byte as a renderer that never turned it on); Dynamic Lighting Off byte for byte the build before it in six `shot`s (Freeport by night and by day, aimed at a torch, Neriak, zone 84, the human); `render/tests/sun_shadows.rs` (a box's shadow beside it on a floor seen from above, the open floor as Dynamic Lighting alone draws it within a level, near the origin and out at Freeport's x 25,300, and an open floor under a sun ten degrees up, every pixel; a cut-out casting its shape as a model and as a group's member; a blended layer, a plant and the sky casting nothing; a skinned model casting where its palette puts it; a ceiling casting and an underside 0.1 over its card not; a baked visibility the upper bound; a group casting once relit; a cascade drawing the clusters it reaches; frames byte for byte the first while nothing moves, and after turns byte for byte a renderer drawing the view first; the shadow of a tall box at Freeport lengthening a little at almost every frame as the sun turns a hundredth of a degree a frame, the control the same turn in eighths of a degree standing still and then jumping; a box running 0.15 a frame 74 and 149 off casting where it is at every frame, which the far cascades drawn in turn failed (its shadow back and on by turns); Sun Shadows off, turned off, under a sun below the horizon or black, and with Dynamic Lighting off, byte for byte a renderer that never had them; with no bias six of these fail, with no back-face push or with back faces culled the ceiling's does, with one cluster the culling's does), `sunshadow`'s unit tests (each cascade holds its slice, on texels the sun has turned a while; the map moves by whole texels through a hundred steps across Freeport, the control on a grid centred on the camera; the map follows the sun as it is, the ground by a slice's middle still within its texel and the ground 10 off it a few hundredths of a texel a turn, standing and walking, the controls fresh texels each turn (the ground at a new place in its texel at every turn) and the sun in eighths of a degree; the solid rule; lit.wgsl's sun line there to change); `render/tests/light_shadows.rs` (a box beside a light shadowing the floor away from it and the open floor as Dynamic Lighting alone draws it within a level, near the origin and at Freeport's x 25,300, Light Shadows off the control; the personal light's body leaving its feet lit where the same light as a fire's shadows past the body's edge, and a body round a light casting nothing; a group cast from its cache, drawn once, and a character walking past shadowing where it is and not where it was; ten lights past the budget handed on as the eye walks the row, no pixel changing by more than 20 a frame at 60 frames a second, the control a second a frame jumping; a light moving a millimetre a frame changing no pixel by 48 of its shadow's 112 levels in a frame (the four comparisons before the tent, 64), the control 2.5 cm a frame; a light of the moment swaying 3 cm changing none by more than 2, the control a fire swayed so; with Sun Shadows both shadows by day and by night the frame Light Shadows alone draw; off, turned off and on without Dynamic Lighting byte for byte a renderer that never had them; on Vulkan and on GL), `lightshadow`'s unit tests (every direction in its face and at its depth, the opposite face behind; a box in the faces it meets; lit.wgsl's point lines there to change; every receivers' module, the narrow filter's too, validating; a map's hold and reach); Sun Shadows Off, and on with Dynamic Lighting off, byte for byte the build before them in six `shot`s on Vulkan and on GL (Freeport at noon, at night, from above at 16:30, Neriak, zone 84, the human), Dynamic Lighting with them off the same; `render/tests/fans.rs` (a fan's pixel against the GS's arithmetic: blended once, lit, fogged, added); `render/tests/billboards.rs` (the particles' and strips' buffers are kept from frame to frame, a vertex buffer and two frame uniforms for each of the sky's, the strips' and the world's draws, and a bind group a texture: each frame draws what it is given and nothing of the last, the same pixels as a renderer drawing it first, through a buffer grown past its first 64 KB, and the sky's and the world's drawn in one submit each from their own; made anew each frame they were 31 uniform buffers, 62 bind groups and a vertex buffer under the Lavastorm's fireballs, 0.3 ms of a frame natively; two planted bugs each fail one); `render/tests/billboard_alpha.rs` (a particle's pixel against the GS's arithmetic in integers: added and alpha-blended, white and coloured at half its alpha, a strip the same, as much as a model's blended layer of the same texel adds, and an opaque one tested at As ≥ 128, passing at the particle's full alpha and not at 0.9; the half the billboards blended by before, the control, fails it); live against the decomp's native build on a go-eqoa-server of one's own, in shots of both clients: the Sword of Virtue's glow in hand, its lit area at each strength and its light 61-83% of the game's before and 98-108% after, by day and by night; Minor Healing's visual on the player, its light 72% before and 113% after: the the decomp's native build frame is 16-bit, each blend truncated to 5 bits, so a cloud of faint additions comes out lower there); `esf/tests/lod.rs` (every CSprite's levels against its level sprites built alone), `render/tests/alpha.rs` and `render/tests/curve.rs` (all 256 levels through a table on the GPU, a shot through it, and none again the shot as drawn); `render/tests/scale.rs` (every block's average rounded half up at 2, 3 and 4, the control truncated; a shot with a plate, a label and a 2D quad at 2 and 4 byte for byte the shot 2 and 4 times its size averaged on the CPU), `hud_filter.rs` (every texel's light its width at 2.25, Nearest's whole pixels the control; the nearest texel at a whole scale; a cell and a fill kept to their texels; a clear black texel never darkening an edge; a font Text's); at the defaults four `shot`s (Freeport, Neriak, a zone, the human) byte for byte the same as before Render Scale (x1) and HUD (no HUD in them); the batching and culling change no pixel: six `shot`s (a zone, walks in Tunaria and Odus, the river, the human) byte for byte the same as before, `shot` scrolling its layers by the script's time so a shot is the same picture every run; `render/tests/shadow.rs` (a shadow 0.02 under an opaque ground drawn only for its bias; no bias, the other winding, nothing set the controls); Shadows Off byte for byte the picture before the pass (a build of the commit before it); `render/tests/fog16.rs` (fog fans over a frame against the GS's own steps in integers, under each DIMX entry and averaged: one strong, six middling and twelve faint equal fans exactly at every pixel, every pixel alike (no pattern of the matrix), the faint red lift never showing and the blue darkening more than at eight bits; mixed fans within 6 over the frame; the sequential reference exactly at every pixel, mixed fans too; the pixels no fan covers untouched and the fans drawn as they are by a renderer not told it can add the sums up, the controls; the dither left out fails it; `-- --ignored` its cost); live on a go-eqoa-server of one's own against the decomp's native build's software GS (`VI_GS=cpu`, the GS's arithmetic: what the fog adds over the frame without it in the box it fills, the decomp's native build's own offset taken off by a wall beside it), at Freeport's sign post's blue fog by night (0.9, 6.2, 11.3) there, (3.8, 9.6, 14.3) here and (8.9, 17.4, 23.5) as it was, by day (-2.6, 2.6, 8.6), (-1.7, 4.7, 12.7) and (3.6, 12.2, 21.0), and at the white night fog east of it (33.9, 36.5, 33.1), (35.7, 37.4, 34.8) and (57.4, 60.0, 56.0), the sequential reference within 1 to 3 levels of the decomp's native build at all three; its cost 0.55 ms more a 1920x1080 frame than the fog as it is on an RX 580 (60 overlapping fans), the page at its rate either way (WebGPU 60 fps, WebGL2 its 30) with no more CPU; and the world's particles of blend mode 3 (the Red Swarming Death's swarm, the rotting creatures' flies and stench, smoke, some spells' dark auras, rain and snow: every particle's and weather's material is `SetDither(0)`'s too) the same way with the options' Particles at PS2 (`Renderer::set_ps2_particles`, `billboard.rs`; Exact, a window's viewport, or a renderer that cannot add the sums up, draws them as they are), their sums from the billboard program's fragments (`billboard.wgsl` `fs_sums`, `fs_spread`) into the same copy and sums (one set for the fans and the particles): many faint puffs stop short of their colour, each its own, where eight bits a channel piled the swarm's fifty-odd on a pixel into a dark mass (`render/tests/particles16.rs`: one strong, six middling, twelve faint and fifty swarm-like equal particles the GS's integers exactly at every pixel, the fifty short of the colour eight bits reach; mixed within 6 over the frame and over half of it; the sequential reference exactly, mixed too; the switch off, no sums and an additive particle drawn as they are and the pixels none covers untouched, the controls; the runs never marked fails it; `-- --ignored` its cost, +0.5 ms a 1920x1080 frame on an RX 580 with a whole swarm in view); live on a go-eqoa-server of one's own beside the decomp's native build's software GS at the same moment (its DMA recorded, `VI_DMA_REC`, and replayed through `VI_GS=cpu`; its GPU path rounds each blend where the GS cuts, so its swarm is redder and brighter than a PS2's): the swarm's pixels (39.5, 11.8, 12.3) on the GS, (42.0, 12.0, 12.4) here and (49.5, 13.0, 12.2) at eight bits a channel, and the sequential reference within 3 levels of the sums; a spell's dark aura (SPELLFX's 11th, 0x8E4AA1F7) darker and speckled, as the GS shows a faint darkening twice over, the sums within a level of the reference; Exact the old picture byte for byte (eight spells' shots), and PS2 too where no particle of mode 3 is drawn. The additive particles (the fires, the glows, most spells) are still blended at eight bits, where the GS's cut takes off every lift under five levels |
| `eqoa` | the client binary: `ls`, `tree`, `zones`, `volumes` (a world's effect volumes), `view` (winit window) and `shot` (PNG, no window); walking (`walker.rs`, driven by `VIClient::UpdateControls` in each camera mode, `controls.rs`) on the game's own collision world, the zone and its neighbours drawn; world files streamed off the disc zone by zone, as the PS2 streams them (`stream.rs`): the world opens deferred, the zones within the inner radius of the spawn are read before the walk starts (`fill`, `VIScene::StreamFillCache`), and then each zone within 1,050 of the player is asked of a `ZoneSource` (the disc image natively; the browser plugs in its own through `set_source_factory`) and goes into the library and the collision world when its bytes come. `EQOA_WHOLE_WORLD=1` reads a world whole, as before. `EQOA_PERF=1` (in a page `?perf`) prints each frame's CPU time by phase every five seconds, `EQOA_OFFSCREEN=WxH` draws on the GPU the environment names without presenting (a GPU with no display to present on measures as it plays), `EQOA_QUIT=s` ends a run, `EQOA_WALK` drives the window as it drives `shot`. A window that gives nothing to draw on (covered: on macOS wgpu answers `Occluded` at once while no part of it can be seen; a timeout; a surface outdated or lost) still submits the frame's uploads, which wgpu keeps until a submission takes them, and runs the game at 30 frames a second (`Gfx::acquire`, `HIDDEN_GAP`); `EQOA_COVERED=<from>-<to>` (ms) counts the window as covered then, as Linux never does | by eye; `shot TUNARIA.ESF walk 84 … 1000 1`: peak memory 1,980 MB whole, 348 MB zone by zone, the PNG byte for byte the same; walks of up to three minutes across zones and into water end in the same state either way; a covered window (`EQOA_COVERED`, an offscreen walk): memory flat and 5% of a core, where frames skipped without the submission (the client until 2026-10-24) grew 60 MB a second, more than half of it GPU memory, at a full core (F3 20261024-093648: two windows froze a Mac) |

```bash
cargo test          # the disc tests skip, loudly, without run/eqoa.iso and ../esfviewer/
cargo run --release -- zones TUNARIA.ESF                 # 175 zones
cargo run --release -- view TUNARIA.ESF zone 84          # Freeport's river; WASD, Q/E, Shift, drag
cargo run --release -- view CHAR.ESF 0x70D898C6          # the human; drag, scroll, ←/→
cargo run --release -- shot TUNARIA.ESF zone 84 out.png [x y z yaw pitch]
cargo run --release -- view TUNARIA.ESF walk 84          # walk: WASD, ←/→ orbit, ↑/↓ zoom, drag
cargo run --release -- shot TUNARIA.ESF walk 84 out.png 3000 1   # hold forward 3 s of game time
EQOA_SPAWN=24900,13660,3.14 cargo run --release -- shot TUNARIA.ESF walk 84 out.png 7000 1   # into the river
EQOA_SPAWN=25087,8786,0,0.5 cargo run --release -- shot TUNARIA.ESF walk 45 out.png 3000   # Neriak's misty plaza, under its roof
cargo run --release -- volumes TUNARIA.ESF               # every effect volume it places
```

Walking in TUNARIA uses the game's own collision world, streamed: the zones
round the character are read off the disc as it goes (the whole file is 175
zones, 55,633 buffers and 229,777 placed actors; a walk round Freeport holds
a handful of zones and about 350 MB in all): the character stands on
terrain and on placed objects, slides round a tree stump, and in the river
gets the water flags, the swimming locomotion state and the surface height from
the environment ray, then climbs out on the far bank.

### The oracle, and the two float models

The `vi` crate is written once, generic over a float model. `Ee` is the console
(crate `ee`: chop, flush, saturate, conditioned compares) and is what the client
runs. `Ieee` is the decomp's native build's arithmetic (SSE single precision, no contraction,
glibc's libm), and exists for one reason: the decomp's native build's `build/oracle` runs the
decomp's own functions on raw object bytes, and under `Ieee` this port must
return the same bytes. That proves the control flow, the constants and the
operation order; the `ee` crate's console goldens prove the arithmetic. The
structs are `#[repr(C)]` in the EE's layout (checked against the oracle's
`sizeof`/`offsetof` first), so nothing is translated on the way across.

```bash
# the oracle binaries come from a native build of the decomp (not published)
cargo test --release -p vi        # the oracle tests skip, loudly, without it
```

The 32-bit glibc and the host's agree on `sinf`, `cosf`, `powf`, `atan2f`,
`fmodf` and `sqrtf` over 20,000 samples each (`libm_matches`), which the
comparison rests on.

### Speed

Measured in play on a local go-eqoa-server, standing in Freeport (four zones
of Tunaria, 24 creatures), i7-3770 and RX 580, with `EQOA_PERF=1
EQOA_OFFSCREEN=1280x720` (each frame's CPU time by phase, drawn on the GPU and
not presented): 4.1 ms a frame, 243 fps uncapped; it was 13.0 ms (77 fps).
What it was spent on, and what took it away:

- wgpu's command validation and tracking, 8.5 ms: every zone part a model of
  its own, ~2,700 draws and ~14,000 resources tracked at each submit. A zone
  is now one group (merged buffers, shared materials, render bundles in
  ordered runs) and a run outside the view is skipped: 1.4 ms.
- The EE float model, every game-logic operation a call: now inlined and
  branch-free, the matrix product four lanes at a time. `play` (creatures'
  poses and ground) 3.5 ms to 2.1.

In Chromium the game's thread spends 4.9 ms a frame on WebGPU (9.9 before)
and 9.4 ms on WebGL2 (25 ms and 39 fps before, wgpu's GL path being the
costlier one). The sound driver's SPU2 is under 0.4 ms of that, and natively
on a thread of its own.

The effect volumes (`EQOA_PERF`'s "volumes", `fx::bench` for the CPU alone):
0.2 ms a frame in Neriak's plaza (15 volumes rastered, 200 fans) and 1.2 ms
in the densest place found, a dust storm in zone 16 (3 volumes, 1,330
fans), most of it the EE's arithmetic placing four corners a fan
(`Matrix44::apply`, now four lanes at a time: it was 1.4 ms); in a page on
WebGL2, 0.25 ms at the local server's docks (2 volumes, 75 fans, 5 boids).
`EQOA_FX=0` (`?nofx`) leaves them out, for comparing. On the GPU
(`fx::bench::fans_cover`, `EQOA_FX_SPOT=<world>,<x>,<y>,<z>,<hour>`: a spot's
fans laid on a 1000x1000 screen from a camera 3.3 behind at 15 degrees, the
ground hiding what is under it, then drawn over the ground's depth): at
Klick'Anon after midnight (F3 crashes 20261026-233805/6: two 50 x 3.7 x 50
night-fog boxes of 150 puffs each, 298 fans, which is no cap) 1.0 to 1.9
screens of fragments, the deepest pixel under 40 puffs, 0.10 ms on the RX 580
(1.3 whole-screen blended layers); Odus's same pair at most 3.7 screens, 0.19
ms; the dust storm's 1,325 fans 1.8 screens. The console draws the same fans
(`VIEffectVolume`'s counts, fades and hours; `VIRFan` drops only the back face
and what lies wholly outside a clip plane), into a 640x448 frame.

### The game's frame at any display rate

The console's loop runs 30 frames a second (CLIENT's 20 ms floor, then the
raster's wait for a field); the client draws at the display's rate, 165 a
second on one tester's monitor. What the game moves by its clock (the walk
and camera in 32 ms ticks, animation, particles, the weather, the effect
volumes at most 60 steps a second) runs every frame drawn, all but the walk,
which keeps the console's own frames (`walker.rs`, `Kept`): its damped
integrator's accelerations are set for the 32 ms tick, so stepped once a frame
drawn it reached a higher top speed in shorter steps (a run on flat ground 9.11
m/s at 60 Hz and 9.30 at 165 against 8.85, a turn 6% faster), and at Tunaria's
places each frame's add was also cut to the floats' step, so the speed shifted
with the rate and the heading too. Each frame drawn now puts the walk back to the
last console frame (two fields, 33.37 ms), steps the console frames come since
as the console steps them (`Process` by the game clock's step, VITimer's count of
983.04 a second: 32 or 34 a frame, three frames in five one 32 ms tick and the
others a tick and a 2 rest; counted in milliseconds every frame had a 1 or 2 rest,
and the gait read off that alone flipped between a walk and a run walking slowly
toward a lower coordinate, where the chopped add rounds a step up), and draws that frame
on its way to the next (`Process` on a copy, on the frame's controls): the place,
heading, pitch and height offset as far along as the frame drawn is, in doubles,
the rest (floor, water, locomotion) as the console frame has it. Its tests keep
every console frame bit for bit as a console at 29.97 frames a second does, at
60, 165 and 240 Hz and with frames 1.5 ms early or late; the run drawn moves every
frame and is as straight as the console's own frames to within a float step
(1.95 mm at x 22000); a place given between frames, a landing, the camera's
no-turn flag and a stall each have theirs, each with its control. The mouse's
look, which turns the body at once (the client's own), is made on the kept frame
(`Walker::rewind` first, once a frame), as a control: made on the frame drawn it
read as a place given, and while the mouse moved no console frame was stepped
(the run from a stand crept, a run let go of slid on, slopes sank it and floated
it). The place that look gives the follow orbit's camera (behind the body, or
round it) is then moved onto the walk as last drawn (`Walker::camera_as_drawn`),
where the camera's `Process` would find it with the keys alone: left round the
kept frame, a sidestep put the body drawn off the camera's line, and the camera
swung 0.7 to 4 degrees round it and back at the console's rate (the eye jumped
0.2 a frame at 144 Hz, against 0.012 with the keys alone). `Process` runs
twice a console frame (the frame, and the one ahead again when the controls
change), so the walk costs about what it did at 144-165 Hz, half at 240 and up to
twice at 60 (0.1 ms a frame more). What it counts in frames runs on a clock of the game's frames,
30 a second (`frames.rs`): the HUD and every window (`VIKeyFlash`'s repeat
after 16 frames, `VIUIWindow` opening by 0.15 a frame, `VIUITextScroll`'s two
pixels a frame and 30-frame pause, the quick menus' light, the glows, the
"..." dots) is made once a frame of the game's and its quads drawn again in
between (`render::ui::Ui::keep`/`again`); the damage numbers are laid out
then (their `rand()`s are the game's) and placed through every view drawn;
`TrackTarget`'s colour easing, `DeathCamera`'s swing and `VICameraEffect`'s
shake samples step on it too. Run every frame at 165 Hz they went 5.5 times
as fast: the target's name rocked at 330 pixels a second with 0.18 s pauses
(the console's 60 and 1 s), the menus' first repeat came after 97 ms (533).
`frames.rs`'s tests drive the repeat, the name's scroll and the rings at 30,
60, 144 and 165 Hz against the console's times, each with its control. A key
let go before its first pulse still fires once (a keyboard's tap can fall
between two of the game's frames; a pad read once a frame cannot), and a
finger's drag pushes the stick for a sixtieth of a second a pixel, whatever
the rate (the mouse turns by its own motion, an angle a pixel, and the
follow orbit's way back out after a pull runs by the clock).
`EQOA_FRAME_MS=n` gives a `shot` or `playshot` frames n ms long.

### The dictionary

The game keeps one dictionary per stage, and every file it loads registers into
it; a record whose DictID is already present is skipped, so **the first file
loaded wins** (`ParseSurfaceObj` finds before it adds; `VIMap::Insert` keeps an
existing key). It matters: CHAR.ESF and CHARCUST.CSF share 16 DictIDs and 8 of
them carry different bytes (`cargo run --release -p eqoa --example dict_overlap`).
GroupSprite members are read as the decomp reads them, (angles, scale,
translation), not as the Go tools do.
Which records register is read off the decomp's 27 `m_dict->Add` sites, not off
the Go tools, whose table missed point sprites (all 362 of ITEM.ESF's
unresolved GroupSprite members) and registered version-0/1 PrimBuffers. A scene
loads its own file first, then CHARCUST.CSF and CHARFACE.CSF; the game's real
order per stage is not yet measured.

### The 2002 art

`era.rs`, `esf::Library`'s 2002 view, `render::TextureSource` keys; measured file
by file. The two discs name their art
alike (a DictID is the hash of the art's name), so a file off the 2002 disc **stands
in** for its Frontiers namesake (`Library::stand_in`): it registers in a second
dictionary just ahead of it, and lookups answer from that one while the library's
view is 2002's (`set_view`, `with_view`). What the 2002 disc lacks (Frontiers' new
creatures and worlds, its new icons) is still found in Frontiers' files. A 2002
record byte for byte its namesake's is registered as that record (worked out once
per pair, `same_as_namesake`), so what did not change stays one texture and one
model; ITEM.ESF, the arena, Arial and the sounds are the same on both discs.

- **A model is built whole in one view** (`Library::view_for`): one the 2002 disc
  has, out of the 2002 dictionary; one only Frontiers has, out of Frontiers'
  records alone (8 of Frontiers' 171 new creatures name an animation or a texture
  whose 2002 namesake differs). A creature remembers the view it was built in and
  is made again when the art turns; so are the player's body, the HUD's layer,
  the rings, the gears, the spell effects and the sky.
- **Textures are cached by record**: the renderer keys a texture by its DictID and
  whether its record is off the 2002 disc (`Library::texture_key`).
- **Item Art (ALPHA)** (Graphics > World; `era::dress`, `Library::set_items`): the armour's and robes'
  textures, the helms with every record they are built of, and ITEMICON.ESF's icons answer from
  the disc it names whatever the view, so either disc's gear goes on either disc's bodies. The
  garments' textures are one set for every race on both discs. ITEM.ESF being the same on both,
  what is in hand does not change. Kept as `item_art=2002` or `item_art=frontiers`; Match World,
  the default, writes nothing.
- **The HUD atlas stays Frontiers'** (`era::kept`): SUPPORT's table cuts its rects
  out of UI.CSF's `sheet1`, and the 2002 sheet is laid out otherwise where
  Frontiers added art; the windows' tiles, the icons and the font come over
  (`UiAssets::add_surfaces_of` takes a 2002 file's surfaces only where the view
  answers with it).
- **Tunaria comes off the 2002 disc** (`era::world_era`; the other worlds are
  Frontiers' always): the same ground, its own baked lighting, a few props
  otherwise. Its zone list is an older format (record 0x8210 version 1, each
  zone's entry followed by its name). F9 swaps it under the walk
  (`viewer::swap_world_art`, `stream::reopen`): the zones round the player read
  off the other disc and drawn, the collision world, particles, effect volumes,
  the sound's world and the map's chrome made again, the walk where it was
  (150-260 ms natively).
- **With Frontiers' additions**: the 2002 disc's zones place no effect volumes
  (fog, dust, leaves, shafts, flocks) and no streamed audio; Frontiers' Tunaria is
  kept as its twin (`Library::set_twin`, its zones left on the disc), each zone is
  read with its twin's (`stream::Twinned`), and what the twin's zone places of
  those two kinds, with the records they name, goes into the 2002 zone's rooms
  after its own (`Container::additions`, `Library::add_zone_extras`; the rooms
  match on both discs). Round the Freeport spawn: Frontiers' 102 placements, each
  at its place.
- **Before the world**, the pregame reads each art file's 2002 copy beside the
  disc's (`era::read`) and waits for both: the loading pictures (2002's in
  DATA2), the title's painting with the original game's effects layer, Station's
  and the server list's blue stone, character select and creation with 2002
  figures (a server's race's body too: the same bodies cut out of that disc's
  CHAR.ESF, by that disc's directory, stand in for Frontiers' cut, `res::stand_in_cut`, so a body is the
  one the world draws, its helm node with it), CLIENT's loading screen in the
  original layout. F9 there makes again
  what each stage built (`Host::art_changed`, `Figure::remake`). The title plays
  the 2002 disc's theme in its art.
- **The disc**: judged by its SYSTEM.CNF and its DATA2 (`era::judge`), natively
  picked in the file dialog the first time F9 or the Art row asks before the world
  (in the world the chat says where: a modal dialog holds the session's loop,
  `viewer::ask_disc`), kept in `disc2002.opt`; in a page, the form's second input,
  whose picker holds nothing. The choice is `client.opt`'s `art=2002`; it is in
  effect only with the disc at hand (`era::current`; a kept path that is gone is
  none), and a 2002 world that does not open is Frontiers' (`stream::open_world`,
  world entry).
- Tests: `EQOA_2002_ISO=<image>`, and `EQOA_ART_AT=<ms>;<ms>` presses F9 in a
  scripted run.

### Not yet

- Above the login: Group > Show/Hide Chat, Mail from the who list's popup (the buddy list's
  is wired, and the mail window itself is ported), the battle music on the group leader's
  fight (the player's own is), the player's own corpse tipped to the slope
  (`CalcPitchRollToLandscape` is ported and held to the oracle, not called). Groups' actions
  are also on F5-F8. `drdp` leaves out endpoint transfer, the master and leader roles and
  ICMP (see its crate docs), and the socket-level lag-and-loss simulator the GM's Network
  values drive.
- Shadows: character select's stage casts none (not checked against the game); a creature
  whose model is not on the disc casts none (the game's `"!Character"` stand-in would).
- The 2D layer culls nothing, where the PS2's 2D fans (VU1's `VIRFan`) cull a triangle by
  its screen winding: a mirrored blit is drawn here and most likely not on a PS2. One is
  known: the fishing message box's fill, `VIUIWindow::Init` with a size of (-1, -1), a blit
  of (-25, 23), a small dark square under the message's bar here. A side by
  side with the decomp's native build would settle it before the 2D layer is changed.

- The pregame: the intro movie (SETUP plays it between the licence and the title), the memory
  card's checks and boxes, customer service (`VICSInterface`, its own session) and STATION's
  billing pages past their requests' bytes. Character select's stage draws no particles (the
  torch in the humans' hall is unlit) and poses its models on the game's 30 frames a second.
  A disconnect's server code is not carried to `VIWndDisconnect`, so reasons 0 and 10 show
  no "(code)".

- Collision: `VICapsule` (a CSprite's sphere `Collide`) is ported and held to
  the oracle, and the creatures are world actors (README `eqoa play`); a creature
  whose model is not on the disc is neither drawn nor solid here, where the game
  draws and collides `DEBUG.CSF`'s "!Character" in its place. The ray half
  (`VICollRay`: the leaves and `CollideObj` against the oracle, the scene walk
  against brute force with the sphere's) is ported. `VIHSprite` props (900 placements of 67
  sprites in Tunaria) collide through each node attachment under its posed node,
  as `VIHSprite::Collide` does, but that is checked only by the BSP walk test,
  not against the oracle.
  The world level (BSP walk, rooms, actor insertion) is checked against brute
  force, not yet against the oracle: that needs the decomp's native build to load the world.
- newlib's huge-angle `sinf`/`cosf` reduction (|x| > 2^7·π/2) and `acosf`'s
  |x| > 1 path are not ported (as in the Go); those fall back to the host.
- Character animation: `SetItemAction` (a no-op) is not ported. Death is
  (`SetDeath` against the animation oracle; creatures at state 14, the player at
  0x005E with `ResetCamera` (first person becomes the follow camera) and
  `DeathCamera`'s orbit, "You have died." on the notice bar over its first two
  seconds and the 4-second fade, drawn after every window as `Process` draws it;
  the server's next dump ends it, by reading).
  Weapon trails are (`vi::trail` against `oracle_trail`; `ProcessWeaponTrails`
  on the weapon group's two point sprites, by reading).
- The walk camera's orbit and distance springs on the console's frames: they are
  built as the walk's integrator is (accelerations for the 32 ms tick) and still
  step every frame drawn, so the camera swings round and settles a little faster at a
  higher rate. The walk keeps the console's frames (The game's frame at any display
  rate).
- Time of day: `InitTimeOfDay`'s table, `SetupTimeOfDayLights` (with the
  overcast weight and the lightning flash), `SetupTimeOfDayFog` (the four
  env-flag fogs too) and the sky colour of `SetupTimeOfDaySky` are ported
  (`vi::tod`), over the world's terrain-profile grid (`VIWorld::CalcProfileBlend`,
  `SetProfiles`). In a game the hour is the server's, as `VIClient::UpdateTimeOfDay`
  keeps it: 0x0013 (`SetTime`) sets two `VISyncTime` clocks on the local VITimer
  (983.04 ticks a second; a later reading blended in over 60,000 of them, never
  jumped to: `net::session::SyncTime`), and the hour is clock B's, modulo
  3,600,000 of its units as 24 hours (`Session::time_of_day`); before any 0x0013,
  and with no server, it runs from 10:00 at 24 h per hour; `EQOA_HOUR` pins it.
  The fog's distances are `CalcTimeOfDayClipPlanes`', and the far one is the
  camera's far plane (`CalcFarPlane`, `Grid::far_plane`: `VIWalkCamera::SetCamera`
  hands it `VICamera::Init` each frame), so nothing past the fog is drawn; the
  sky keeps a far plane of its own (`fog.rs`). The table, the profiles, the
  blend and the clip planes are held to the oracle (ops 600, 601, 1500); the
  Lights/Fog/Sky functions that combine them write the raster, so they are not.
- The sky and the weather (`eqoa/src/weather.rs`, `sky.rs`): the atmosphere
  is held to the oracle; in the client its two rays go through the scene's
  ray walk, the fireballs ride their own particle system, and the stars and lightning
  patches are drawn after the world at the far plane (the game draws them
  before it with Z off), which differs only behind a blended surface.
  `EQOA_WEATHER=t[,fade]` sets the weather in `shot`, `view` and `listen`;
  the server sets it with 0x00C5 (fade) and 0x00C7 (instant), taken in the
  messages' order with the sky set at once where a port or a dump left the
  player (`play::Atmos`, `Weather::take`: `Respawn` and `Msg000D` end with
  `SetSky(m_camera, 1)`; another world's waits until it is entered). Before,
  only the first frame set the sky at once, and every port faded it over 30 s
  with the weather held behind it (F3 20261024-090748: two windows sent the
  same eight changes on the reference server, 80 ms apart, took them alike standing
  still). Each `play: weather` line in the log gives the server's hour.
- Baked lighting is drawn for placed actors (a lit actor draws its own copy with
  its colour buffers; LOD sprites draw level 0, which takes the first) and the
  static colour per instance, but not checked against the console yet. The personal light (the lantern, `vi::tod::PersonalLight`,
  ramped as `SetupTimeOfDayLights` does) is the strip programs' point term;
  lighting is per vertex as VU1's (the game also tessellates near the point
  light, which is not done here). The two passes are the scene's: a material whose
  first layer is opaque draws whole at once, one whose first layer blends is
  deferred whole (`MaterialHasDepthSort`); the deferred pass runs in model
  order, not the game's tree-walk order (rooms, flora, actors): the flora after
  the zones and before the characters and the volumes, so only a zone's placed
  props' blended layers come before it, where the game draws them after.
- Zone streaming is `VIWorld::StreamLeaf`'s radial rule (load within 900 of a
  zone's bounds, let go past 950, a zone a frame, all at once under the loading
  screen) for drawing only: collision still loads the whole file (two seconds for
  Tunaria), and `VIZone::Stream`'s finer per-static radii (500/550) are not ported.
- A lighting band along terrain patch edges (zone 84 at x = 25000): not a gap,
  the edges' vertex colours or normals; to revisit with the real lighting.

## In a browser

The same client builds for `wasm32-unknown-unknown` and runs in a page
(`web/`): WebGPU where the browser has a working adapter, else WebGL2 (the
renderer asks for nothing WebGL2 lacks, and the adapter there is the canvas's
own, so the device is made on the page's canvas before the event loop). The
wasm is built with WebAssembly's SIMD (`web/build.sh`; `ee`'s four lanes, the
matrix sums a third less time in Chromium and Firefox): Safari runs it from 16.4
(an iPhone or iPad from iOS 16.4) and Firefox from 89, and a browser without
(also a current Edge with its "Enhance your security on the web" on, and any of
them on a processor without SSE4.1) is told which browsers run the game and
what takes it away (`web/main.js`, `web/pagetest.py` "simd").
Mobile browsers and pages using WebGL2 default to 30 frames a second.
`web::frame_due` skips early animation frames so the game's clocks see the
elapsed time. Players can change Frame Rate in Video options or use
`?uncapped` to override the browser default. A browser
drawing without the graphics card (a software renderer, by WebGL's unmasked
renderer, WebGPU's adapter info or the client's adapter: SwiftShader, llvmpipe,
softpipe, lavapipe, a "Software" renderer, or Windows' WARP, "Microsoft Basic
Render Driver", F3 20261027-003944) is told so: on the gate's card with its
browser's steps, in a notice once, and on the status line in the world
(`web/main.js` `noteSoftware`, `web/pagetest.py` "software"); natively the log
says so (`gpustart::software`). The
player picks their own disc image in the page; it is read there a slice at a
time (`File.slice`), never uploaded, and nothing from it is served. An image
cut short (a dump or copy that stopped early: a file of the disc runs past its
end) is warned of as it is picked, with its size and the full one
(`discs::cut_short`, `web/pagetest.py`); Start still takes it. With
"Remember my disc images in this browser" ticked (Chromium-based browsers,
which have the File System Access picker), a pick goes through
`showOpenFilePicker` and its handle, never the image, is kept in the origin's
IndexedDB: the next visit puts the image back in its input when the browser
still allows reading it, else offers it on a "Use <file> again" button whose
click asks, and Start asks for it in its own click; ticked after a disc was
picked the browser's own way, the picker opens at once to keep it (or a
"Remember <file>" button offers it); a dropped file's handle is kept too; a
file moved since is said so and forgotten, and unticking forgets both
(`web/main.js`, `web/pagetest.py` "remember"). What the
game reads synchronously is fetched first; whatever walks the image (its
directory, a world file's record headers) runs against `iso::Sparse`, a cache
that answers `WouldBlock` for bytes it lacks and is filled between attempts
(`tests/sparse.rs`: the listing in 2 fetches, 128 KB, equal to the file's).

Beside the game's page the same build has `fxview.html`, the spell-visual
preview go-eqoa-server's GM panel frames on its Spell visuals page (`gm.preview_url`;
`crates/eqoa/src/fxview.rs`, `web/fxview.js`): a robed human casts a visual as
a server's 0x00B1 plays it (`spells::cast_of` reads the bytes, `spells.rs` plays
them on the two characters' own skeletons) at a training dummy (body 0x66262F1C
at its rows' size, 0.25), a second human or itself, again and again, under an
orbit camera; or (`both`) at a second human while a third, behind the caster,
casts it at itself in the same frame, so a visual's look on its caster and on a
target are seen side by side (two casts, not one at two targets: a cast's area
targets get only the events flagged for them). The panel hands it the six files it reads off the GM's own disc as
Blobs (opened on its own it asks for the image) and the visual by postMessage,
origins checked both ways (`https://gm.eqoaclassic.com`, or a loopback panel
named with `?panel=`); its host lets only the panel frame it. Natively
`eqoa fxview [visual [secs]]` is the same in a window and `eqoa fxview <visual>
<out.png> [ms,...] [secs]` draws PNGs (`EQOA_FX_AIM=caster|human|dummy|both`); off
the disc its test (`fxview::tests`) finds a visual that moves its caster and
shows particles and sees it cast again once nothing of it is left. Nothing
changes for a player who opens the game's page.

`spellfx.html` beside it is the community page that matches spells to their
visuals (`web/spellfx.js`; the user, 2026-10-26: "our community effort to help
match the spell fx to the correct spells", "a form that any player can fill
out ... no sign in gates"): every spell the server knows (go-eqoa-server's
account service, `GET /eqoa/account/api/spellfx/spells`), filtered by class, by
a search and by "still on a stand-in visual", and every visual on the player's
own disc, which the preview reads and lists (`fxview::visuals`, the
`started` message); a spell picked plays what it plays now as its own cast
(its cast time; a harmful one at a second human, the rest at the caster, or
what "Lands on" says, kept for the next visit: the caster and a second human
at once, a second human, the caster; never the dummy, whose quarter size
shrinks what lands on it), a visual tried plays as that spell's, W and S step
to the visual before and after from anywhere on the page (the preview too, not
while typing), and "This visual is <spell>'s" sends the pick with an optional name
and note (`POST .../suggest`; a pick for the same spell from the same place
replaces the last; GMs compare and accept them in the GM panel). The preview
is the build's own copy of `fxview.html`, framed on this origin and handed the
disc image as a File (`fxview-disc`); the image is never sent. A disc
remembered on the game's page is remembered here too (`web/discstore.js`, the
handles in IndexedDB both pages read). The lists scroll in their own boxes
beside the preview, which never moves away; on a phone it is held at the top.
`web/pagetest.py`'s spellfx checks hold the page's half to a stand-in server.

The page asks only for the player's disc image (the gate; the relay and the
offline viewer are folded under "Server and viewer"); Start runs the game from
its boot on the canvas, as natively: the loading screens, the licence, the title,
Station's login screen (sign-in and Create User Name are the game's own pages),
the news, the server list, character select and creation, the world. The
pregame's files are read off the image as each stage asks for them
(`pregame::files`), the world entry's in `world_library`'s order on a reader of
their own. A page can open neither a UDP socket nor a TCP connection, so the
session's datagrams (`net::session::Datagrams`: a UDP socket natively), Station's
connection (its login, account creation and password change) and the news
page's HTTP go through a relay, behind the pregame's `link`: go-eqoa-server's
`cmd/wsrelay`, which speaks the decomp's native build's `tools/wsrelay.py` protocol, one
WebSocket for the DRDP datagrams and one per TCP connection (the relay must
reach the server's ports 9735 and 7000 for them). A server named by host name in
Network Setup is resolved by the relay; with none set, the page's own host is
the server. The page's title greys Network Setup out and passes over it
(`Splash::no_network`, the owner, 2026-11-15), so the page's own is the one. A world opens with its zones left on the disc and the ones round
the player read before the walk starts (`stream::fill_set`, awaited), the rest
as the walk comes near them (`web::disc::WebZones`, a `stream::ZoneSource`
whose reads finish on a later frame): in Freeport at the display's rate, 60
fps in Chromium, with 248 MB of wasm heap (the whole file read was 1.8 GB).
A world change (a teleport into another world, 0x00B2) is the same reads
(`stream::open_world`: the world file opened on a reader of its own and the zones
round the arrival read) while the old world plays on under the loading screen,
then the walk begins again there on the frame they are in: Lavastorm in 21-35 ms,
Tunaria with four zones in 260-400 ms, and back to 60 fps a second later. The
game's clock runs on through it, as VITimer does (the viewer used to restart it,
which put the creatures' animations before their start and panicked on a frame
of -1).

**A hidden page plays on.** A page behind another tab gets no animation frames,
and the browser holds its timers back (Chromium: to once a second, then about
once a minute after five minutes hidden), so the game stopped, its session sent
nothing, and the server let it go after its 50 pings: a tab left for eleven
minutes came back to "disconnected" (F3 20261025-175001). A worker's timer is not
held back, so while the page is hidden `web/tick.js` ticks at the game's 30
frames a second and each tick runs the frame an animation frame would
(`web::hidden_tick`, a user event on the event loop), the window counted as
covered: the game, its sound and its network go on and nothing is drawn, as a
covered window's frames natively (`HIDDEN_GAP`). Measured with another tab in
front: in Chromium 30.3 ticks a second through a 7-minute hide (no gap over 76
ms) while the page's own timer fell to about one a minute, in Firefox 30.1 (its
own timer at one a second); a page hidden for 12.5 minutes on a server with
eqoaclassic's settings kept its session, ran 30 frames a second, came back
where it stood and walked on, where the page before it was dropped 8.4 minutes
in and came back to "Connection problem" 30 seconds after it was shown; about a
quarter of one core while hidden. A page the browser freezes or discards (a
laptop asleep, low memory) runs nothing and still loses its session.

**The 2002 art in a page.** The form has a second, optional input for the 2002 disc
(EverQuest Online Adventures (USA), SLUS-20470), judged as it is picked by the
client's own rules (`web::disc_2002` over `era::judge_listing`) and read a slice at a
time like the first; like the first it is picked each visit. F9 with none asks for
it: the hidden input's picker inside the key's own activation, and a notice with
**Choose the disc** for a browser that opens no picker from a key; the swap goes on
once it is in. Its files come through one reader (`era::set_reader`, raw, by last
part: the world's stand-ins and the pregame's copies alike); the world loader and
the world opener take Tunaria off it with Frontiers' as its twin, and the zone
sources pick the image by the file's disc (`Library::era_of`). Swapping in Freeport:
its files, 112 MB, read in about 300 ms, the heap from 277 to 387 MB, a second at
about 46 fps (the containers open on the game's thread), then 60.
`?auth_port=`, `?game_port=`, `?patch_port=` and `?news_port=` point a page at a test
server's ports; `web/drive.py --iso-2002 <image>` puts the 2002 disc in the second
input, `--ask-2002 <image>` answers F9's picker with it, `--start-when line:<text>`
counts the script from a log line.

The start menu reads CLIENT's data and the HUD SUPPORT's, which the disc holds only
encrypted. The page unpacks both off the player's disc with `dnas`, each in a Web
Worker of its own (`web/unpack.js`) that instantiates the same compiled module, so
the game's thread never runs them: they start as soon as the disc is open and take
1.9 s and 2.7 s in Chromium, side by side (5.9 s and 6.3 s before the natives), and the frame rate stays at 60 while
they run. What they unpacked is kept in the origin's private storage (OPFS) under
the SHA-256 of `UTIL.REL` and the `.AUT`, so a later visit has both at once (a
page without `crypto.subtle`, plain http to another host, unpacks them every time).
On a first visit the HUD and the start menu come when they do, a few seconds into
the world if it was entered quickly.

**A server's own worlds in a page** (README "A server's own worlds", `web::worlds`,
`web/worlds.js`): the page builds them off the player's disc as the program does, in a
worker of its own that instantiates the same module, into the origin's private storage
(OPFS, `worlds/world<id>-<crc>.ESF`). The composer (`serverworlds::compose_into`) reads a
zone's record off the image at a time (`FileReaderSync`), checks its CRC, moves its
offsets and writes it to the file as it goes (`FileSystemSyncAccessHandle`); the file's
CRC is then read back. Neither the worker (17 MB of heap at its end) nor the game (228 MB
at character select, with the build or without) ever holds the world, 133 MB for the
Homelands. In headless Chromium with the image in the system's cache the first build
takes 1.4 s (the worker up and the disc listed 0.26 s, the 19 zones read and written
0.43 s, the file read back 0.69 s) and a later visit's check of the copy kept 0.4 s; in
Firefox 1.8-2.4 s and 0.6 s; with the image out of the cache on a busy machine (load
35) about 3 s in either; end to end at character select on a loaded machine, 3.7-5.4 s.
A notice at the page's top says how far it has come, and a character played meanwhile
whose login needs the world (the server says which: README "A server's own worlds") waits
for it (`pregame::client`'s `held_pick`, a minute at most), so the server places it by
what the page holds; any other goes in at once, and the build goes on while it plays. A
later visit finds the copy by its size and
CRC; one damaged since is built again; pages build a world one at a time (a Web Lock
on its name). The game then reads the file as a disc of that one file
(`WebDisc::of_file`): at a login there, at a move into it and for its zones as the walk
nears them, deferred like any world. A page that cannot keep it (no private storage:
plain http to another host, some private windows) does not take the offer, and a
character of such a world starts in its city; one whose build fails (another disc, the
storage full) answers without it and says so in a notice. `web/pagetest.py`'s worlds
checks hold the page's half to Aviak Village alone.

```bash
cargo install wasm-bindgen-cli --version 0.2.129   # once: the version Cargo.lock pins
web/build.sh                                        # web/dist: the page, version.json and the build, v/<build>/
EQOA_WEB_DEST=user@host:/path/to/play/ web/deploy.sh
web/pagetest.py --iso run/eqoa.iso                  # the page's updates, notices and what it catches
web/drive.py --iso run/eqoa.iso --view 'CHAR.ESF 0x70D898C6' --shot 6=human.png   # headless Chromium
web/drive.py --base https://host/eqoa/play/ --iso run/eqoa.iso --boot --keys 13=ArrowRight:100 \
    --keys 13.6=Enter:100 --keys 17=Enter:100 --type 21=<user> --shot 30=station.png
```

Each build is a directory of its own, `v/<build>/`, named by the digest of its files,
the page and the commit (`web/build.sh`), so nothing under that name ever changes: the
host serves `v/` as immutable and revalidates only the page and `version.json`.
`web/deploy.sh` publishes the build's directory first, then the page that names it, then
`version.json`. Builds stay two days, and the newest three always, for the pages still
running them: a page fetches its worker and its worklet a while after it opened. A page
already open asks for `version.json` every minute and whenever it is shown again. On the
gate with no disc picked it reloads at once; anywhere else it says a new version
is out and the player reloads when it suits them; a reload that brings the old page back
is a problem notice, not another reload. Until 2026-10-20 a deploy rewrote the files in
place one at a time: a page loaded during one could mix two builds (a tester's did, to
the second), and a tab left open never heard of a new build.

What goes wrong in the page is a notice at its top (`web/notices.js`). A panic, a wasm
trap or a lost graphics device stops the client: a notice says so, with Reload. On
WebGL2 the device is the canvas's context, and wgpu is never told the browser took it
away (its graphics process restarted, a driver reset, the graphics memory run out): the
game ran on, unseen, its frames' uploads held until the heap's 4 GB ran out a minute
later and it stopped on a bare `unreachable` (Firefox, 2026-11-10); the canvas's
`webglcontextlost` now stops it at once with "The graphics stopped" (`web::watch_webgl`;
checked with `WEBGL_lose_context`: the heap held, the notice up). What only
takes a part away is a notice to dismiss: a disc other than Frontiers, named by the program it starts as soon as it is picked (`web/disc.rs`;
with the European discs and the Frontiers beta there is no HUD and no start menu, with
the first USA disc and the 2002 betas no world: each measured through the page), a
module that would not unpack on the Frontiers disc (unpacked once more past the page's
copy first), a file of the page that did not load, no sound, a failed world change.
`web/pagetest.py` checks the page's half: the update paths, the client stopping, a page
whose build is gone, the disc line, the full screen and the install. Each check has its control. `drive.py --scale`
is the display's own scale: at Windows' 125% and 150%, on WebGPU and on WebGL2, the HUD
draws as at 100% and the canvas holds the device's pixels.

Start (and View) put the page full screen in their own click (`web/main.js` "full
screen"; the user, 2026-10-27: "the browser build should force full screen, mobile
players cant figure it out", then "still allow f11 to non fullscreen"): the whole page,
not the canvas, so the notices and the phone keyboard's input stay on it. On a phone or a tablet (a coarse pointer, `eqoaTouchFirst`) in any browser that
lets a page; one left (the back gesture, another app) comes back at the next touch on
the game, but not while an edit box has the keyboard (that touch puts it up). On a
computer only where Escape stays the game's: a browser ends a page's full screen on
Escape, and Chromium-based ones let the page keep it (Keyboard Lock: a tap is the
game's, held about a second and a half it ends the full screen, as the browser says on
entering; the game sees the held key's repeats), so Firefox's and Safari's stays F11's
alone, as before; and not with another window of the game open in the browser
(multiboxing: the windows side by side). A full screen asked for uses the click's
activation up, so Start with a remembered disc the browser must ask for first asks for
the disc and leaves the full screen to the submit, which gets it while the activation
lasts. F11 stays the browser's own: in a window its full screen, in any full screen (the
page's too) back to a window, Chromium taking F11 there before the page sees it. The
canvas cancels every key it is given (winit's listener calls `preventDefault`), which
kept F11 from the browser, so the page catches F11 on its way down and leaves it to the
browser; the canvas follows the window's size, and the HUD its shape. A new size is the
surface's as the next frame drawn begins (`Gfx::resize`), not when the browser says the
canvas was resized: configuring the surface sizes the canvas, which clears it, and that word
comes after the animation frame's drawing and before the paint, so a canvas configured there
was painted empty until a frame was drawn on it (a player's report of 2026-11-02: on a phone
the screen blanked out whenever they typed a message, the keyboard resizing the page a step a
frame as it slid up, and again as it went). Measured in headless Chromium on WebGPU
(`drive.py --resize`, a ResizeObserver made after winit's reading the canvas, and the
compositor's screencast): before, every resize left the canvas empty at the paint and a slide
of 20 steps showed 7 blank frames; after, none, the last frame shown stretched for that moment.
WebGL2 kept its old picture through a resize either way. The canvas is the
visible area (`100dvh`): a phone browser's `100vh` is the height with its toolbars hidden,
which left the bottom of the game (the touch pad's lowest buttons) under them wherever the
page is not full screen (Safari on an iPhone, any phone browser before Start). iOS lets no page
on an iPhone go full screen (none in Safari 27's beta either), and an iPad's Safari ends
one at the first key typed ("Typing is not allowed in full screen websites"): there the
card says how to install the page instead. Natively Alt+Enter toggles full screen as
well; in a page it is the game's Enter, and the Extended page's Display is not there.
Checked headed on an Xvfb with a window manager, keys pressed through X (Chromium 154,
the game booted on SwiftShader): Start full screen with Escape locked, an Escape tap
reaching the canvas with the full screen kept, F11 to a window, to the browser's own
full screen and back, the canvas never seeing F11; before that, `drive.py --headed`
with F11 through X (the page 1192x609, then the screen's 1600x900, then back, the
canvas's buffer each time), and `--resize` (the game at 60 fps after each new size).
`web/pagetest.py` "fullscreen" holds the page's half.

The page installs as an app (the user, 2026-10-27: "we can add the install app feature
for each"): each build carries `manifest.json` (`display: fullscreen`, its `start_url`
and `scope` the page beside `v/`) and the program's drawn disc as PNG icons
(`tools/webicons`, made by `build.sh` off `icon_art.rs`: 192 and 512, a maskable 512
inside the circle every launcher's mask keeps, and iOS's opaque `apple-touch-icon.png`).
Started from the Home Screen or the apps it is full screen with none of the browser
round it, and its storage is the app's, so the modules unpacked off the disc stay
(Safari clears a site's after a week unused, not a Home Screen app's); it draws no
faster, the engine being the browser's. No service worker: Chromium 154 finds nothing in
the way of installing it without one (`Page.getInstallabilityErrors`). Chromium-based
browsers offer the install once the page has been used a little (`beforeinstallprompt`),
and the card's "Install EQOA as an app" asks for it; elsewhere the card says which menu
has it (iOS's Share menu, Firefox's on Android, any phone browser's, Safari's File > Add
to Dock on a Mac), and started as the app it says nothing (`web/pagetest.py`
"install").

The page takes `?relay=` and `?server=` (an IPv4 address; by default the
page's own host, as the relay resolves it), `?webgl` for WebGL2 where
WebGPU works (the same frame, 60 fps in Chromium through ANGLE), `?padtrace`
(each pad key and gamepad event in the console), `?ao=` (the Ambient Occlusion's
modes over the option, as `EQOA_AO`: on, off, factor, depth, normals) and, for the
viewer's walk, `?spawn=x,z[,heading[,y]]` (as `EQOA_SPAWN`). Not in the browser yet: a 3D
preview on the character screens; CHAR.ESF (148 MB) is still read whole.

A gamepad works in a page as natively (the page reads the Gamepad API itself,
`padmap`: every button and axis, and the layout each browser gives, Firefox on
Linux's own for an Xbox pad included, a hat switch as the d-pad wherever the browser
shows one (not Safari); a pad shows up after its first button press,
as browsers expose them; `?padxy=swap` or `?padxy=keep` for a pad whose X and Y
the rule gets wrong), its
motors through the API's dual-rumble (`window.eqoaRumble`, main.js). On a phone or a
tablet (a page whose pointer is coarse, `window.eqoaTouchFirst`) the touch screen's
pad is there from the start. `drive.py` plays them: `--gamepad SECONDS=STEPS` (a
scripted pad behind `navigator.getGamepads`), `--mobile` (CDP's touch emulation),
`--touch SECONDS=STEPS` (CDP touch events on the canvas) and `--mouse SECONDS=STEPS`
(clicks, right clicks, the wheel, drags with either button, buttons held across steps). A
right click reaches the game: winit keeps the canvas's context menu shut. A drag in play
takes the Pointer Lock (asked for in the pointer's move past the slop, inside the press's
transient activation; after two refusals running, in the press), which headless Chromium
grants to CDP's mouse events; a browser keeps Escape to end its lock (the page sees it
gone), and an Escape that reaches the page lets go as well.

The sound is the native client's. A page can give the driver no thread of its own,
so it runs on the game's: once a frame (and at each animation frame a 30-fps page
skips) it is mixed up to the page's audio clock plus a lead and the frames are handed
to an AudioWorklet (`web/sound.js`) that only plays them, at 48 kHz (resampled where
the context will not run at that rate). The lead is what a sound the game starts
waits before it is heard, so it is sized by how far the audio clock moved between two
feeds over the last ten seconds (`audio::lead_for`: the third largest move, half again
and 5 ms, 30-300 ms); the clock moves in the blocks the browser's output takes (10.7
ms in Chromium, 30 in Firefox on Linux). Key to the worklet, in the world: 53-61 ms
median where it was 76-100 (and 150 in Firefox's first minute, its lead at 200). A
feed later than the lead leaves a short gap and pauses the driver for it, so nothing
is skipped. The AudioContext is made on the click that starts
the game (Start), as a page may only start sound from its user's gesture. The streamed music is read
whole off the disc (7 to 9 MB, 40-190 ms in Chromium) before the device starts it,
and the last three files are kept. In Chromium, in Freeport: 60 fps with the sound,
the region's music read and playing, no underrun after the world's first frames; the
status line shows the lead and the underruns, and `eqoaAudio.stats()` the worklet's
counts and level.

## Android

The same client as an Android app (`android/`): Android 8.0 (API 26) and later, for
phones and tablets (arm64-v8a) and the emulator and Chromebooks (x86_64), one APK for
both. `android/build.sh` makes it with the SDK's own tools, no Gradle: the game is
main.rs built as the library Android's NativeActivity loads (`cargo build -p eqoa
--example eqoa-android --features android`, for each ABI with the NDK's compilers;
`src/android_lib.rs` is main.rs under another name, so Cargo does not see one file in
two targets, and nothing builds it unless asked), and the activity is
`android/java/.../EqoaActivity.java`, the platform's NativeActivity and a little Java of
its own, which needs nothing outside the platform. The launcher icon is the
program's drawn disc (`tools/webicons --android`); nothing of the game's goes into
the APK. It is signed with the key at `~/.config/eqoa-android/eqoa.jks` (made the
first time, its password beside it; `$EQOA_ANDROID_KEYSTORE` names another): Android
installs a new APK over an old one only when both have the same key, so keep it.

Android starts the game in its own thread at `android::android_main`, and the
activity hands it what a desktop's system would, over JNI (`crates/eqoa/src/android.rs`
is the game's half):

- **The disc image**: picked the first time in Android's own file picker (any file:
  a disc image has no type of its own), judged as a desktop's pick is (*Frontiers*
  taken, another EverQuest Online Adventures disc asked about, anything else refused
  and the picker again) and kept: the next start opens it again before the game
  starts. The picker opens the file in another process and hands the app a
  descriptor, which the game opens as `/proc/self/fd/<n>` (`iso::open_file`: a
  duplicate for each reader, so every read of the image is by position,
  `iso::read_exact_at`, natively too). The 2002 disc (F9) cannot be chosen yet.
- **Input**: the activity takes every input event itself (the window's input queue
  is not given to the native side: winit's Android backend takes every motion event
  for a touch, a controller's sticks included, and has no way to a phone's keyboard)
  and hands touches and keys to the window's loop (`App::android_input`), into the
  paths winit's would take (`App::finger`, `App::key_input`). The touch screen's pad
  is there from the start. A controller is read as on the other platforms
  (`input::Gamepads`): its buttons by position as SDL's layout (Android names them as an
  Xbox controller's; a HID joystick's, Generic.kl's BUTTON_1 on, by number as PlayStation-style
  pads number them), its sticks (AXIS_X and AXIS_Y; the right one AXIS_Z and AXIS_RZ,
  or AXIS_RX and AXIS_RY where it has no RZ), its hat as the d-pad, its triggers as L2
  and R2 past a third; no motors yet. A keyboard types as a desktop's; Back is the
  game's Escape, and the volume keys stay the system's.
- **The device's keyboard**: up while an edit box of the game's has the keys (as a
  page's, `note_typing`), typing into an editor that holds a few spaces between
  keystrokes (as the page's hidden input does), with no suggestions or corrections,
  so what changed is all that is read: each character as a key, a Backspace for each
  one taken away. While it is up the game is drawn in the window above it, its whole
  frame at that size (`Gfx::fit_keyboard`: the render scale's texture laid into the
  window's top, `Scale::set_into_top`), as a page's browser shrinks the page for it;
  the frame is the window's again when it goes. After a trip to the home screen it is
  back only for an edit box that still has the keys.
- **The background**: Android takes the window's surface away (`suspended`); the
  game goes on, drawing nothing, at a covered window's pace (30 frames a second, as a
  hidden page's), its sound and its network with it, for as long as Android lets an
  app in the back run (it may freeze or end one), and back in front `resumed` makes
  the surface again. A run's end ends the process: winit's event loop is made once a
  process.
- **Its files**: the settings, the servers' folders and the log in the app's own
  folder (`files/config`, `$EQOA_CONFIG`), the unpacked modules in its cache
  (`$EQOA_CACHE`); Android's backup is off (the settings name the account, and Save
  Account keeps its password). The log is logcat's too (tag `eqoa`).

**Its updates**: an installed app cannot put another program in its place and Android
installs nothing unasked, so a newer build is the release's APK, which Android installs
over the old one at the player's word (`update`'s module doc). An APK CI built carries
the channel and its commit (dev.yml's `android` job, as the desktop's), and the
release's `update.txt` names its APK (`build android eqoa-vanilla-android.apk <sha256>
<size>`). The app asks the release at its start and every ten minutes, never holding
up the boot; another commit's APK comes into the app's cache (`cache/update/`,
`$EQOA_UPDATE_DIR`) under its commit, resumed by a Range where a phone's line cut it,
held to its size and hash, and kept, so the next start does not download it again (the
installed APK's own bytes, `$EQOA_APK`, are no update). The game's own question asks,
Install now / Later, when nothing else is up; Install now logs out of the world as the
desktop's Restart now does, and the activity (`installUpdate`) writes the APK into a
`PackageInstaller` session, whose commit puts up Android's own confirm screen. The first
time, Android's leave to install apps (`REQUEST_INSTALL_PACKAGES`, "install unknown
apps" for the app) is missing: the player is told why and sent to its setting
(`ACTION_MANAGE_UNKNOWN_APP_SOURCES`), and the install goes on when they come back with
it. Android closes the game to install; the player's files stay (the same key). A
cancel, a refusal or a failure is told in a toast or a dialog and the question comes
again after half an hour. Test it as the desktop's: two `--debug` builds of different
`EQOA_BUILD_COMMIT`s (with `EQOA_UPDATE_CHANNEL=dev`), the second's APK and an
`update.txt` naming it on a server of one's own, the first started with `-e
EQOA_UPDATE_URL http://10.0.2.2:<port>/ -e EQOA_UPDATE_EVERY 20`. One window, so no
multiboxing; a mouse's hover and wheel do nothing yet.

The emulator plays it: an x86_64 system image with KVM, `-gpu host` (Vulkan on the
machine's graphics card through gfxstream, headless with `-no-window`), the machine
itself at 10.0.2.2 (a server of one's own that gives that address out, with
`server_ip: "10.0.2.2"`). A debug build (`--debug`) is debuggable and takes the
game's `EQOA_*` settings from its start's extras, as a desktop's run takes them from
its environment (`adb shell am start -n io.github.dabdavis.eqoa/.EqoaActivity -e
EQOA_AUTH_PORT 19735 ...`; `-e EQOA_INPUT_TRACE 1` logs every input event the activity
hands over, tag `eqoa-input`); a release build ignores them. `adb shell input tap`
presses and lets go within a millisecond, shorter than any frame, so the touch pad's
buttons are pressed with `input swipe x y x y 120`; `input gamepad keyevent` is a
controller.

## Sharing back

Building a launcher, a fork or a client of your own from this one? Fixes and improvements sent
back here help every player: a pull request, or an issue saying what you changed, is welcome.
Contributions are taken under the same licence.

## Licence

GNU Affero General Public License, version 3 or (at your option) any later version (`LICENSE`).
If you hand out a changed copy or host a changed page, players have to be offered its source.
The map's XP camps, coach routes and towns and the quest guide's quests are EQOA-Data's
(github.com/Jadiction/EQOA-Data, MIT), by way of `tools/gen_map_markers.py` and
`tools/gen_quest_guide.py`.

Commits up to `1e23e80` (2026-11-07) were released under the MIT licence and stay available under
it at those commits; `NOTICE` keeps its notice for the code they hold.

The licence grants no rights in *EverQuest Online Adventures* itself: the game and its data belong
to their owners, and the client reads a disc you own.
