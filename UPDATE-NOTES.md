# Update notes

What each dev build changed, for players, newest first: a section a build, added
in the same push as the changes it describes. The dev release's page shows them
(`release/notes.sh`, from `.github/workflows/dev.yml`); an edit to this file alone
is put on the page by `.github/workflows/notes.yml`.

## 2027-01-02 · The EQOA button

- **New in the PC interface: an EQOA button at the bottom right, where Settings was.** Click it or press **B**, and everything is there: your bags,
  abilities, character, quests, map and groups, then mail, friends, guild, macros, options and the rest, each with its key.
- **Put what you use most beside it.** Press and hold anything in the panel, and it comes off as an icon. Drop it on one of the slots to swap them. Right-click
  adds something to a free slot, or takes it out.
- A red mark tells you about new mail, training points to spend, or players asking to join your group.
- **New keys in the PC interface: I for Inventory, K for Abilities, J for Quests, L for Group Finder.** Those keys turned the camera before; the right mouse
  button, Home, End, Page Up and Page Down still do. Keys you have changed stay as you set them, and you can change these in Controls.
- Windows opened with these keys or the button now close back to the game, not to the Start menu.
- **Playing with a controller?** Nothing changes: no button, no panel. If you want the panel, put **EQOA Menu** on a button in Controls. The D-pad moves, ✕ selects and
  △ closes it.
- **Don't want it?** **Alt+B** hides the button and its slots, and shows them again. It is also in Extended > HUD > HUD Layout.

## 2027-01-02 · No more purple water at night

- With Improved Water on, the sea at night is a dark moonlit blue under the violet sky, not purple, and so is the water your feet throw up.

## 2027-01-02 · Built-in graphics: no work for what a wall hides

- **On a PC with built-in graphics and Dynamic Lighting on, the game no longer lights what you can't see behind a wall or a hill.** It helps most indoors: on our test PC's built-in AMD graphics, a house in Freeport ran 8 to 30% faster, Freeport's docks 3 to 9%, open fields about 5%, and a Freeport street about the same.
- A few pixels can come out a shade different, far too little to see. PCs with a graphics card of their own, phones and the browser draw as before.

## 2027-01-02 · Small NPC titles

- An NPC's title, such as "Alchemist Spells 1-20" over a spell merchant, is now a small, soft line above the name. It shows only when you are close, and never hides anyone's name.

## 2027-01-02 · Sun shafts come from the sun

- **Under water, the shafts of sunlight now show only toward the sun.** Before, they stood in front of you whichever way you turned.
- **They fade as you go deeper,** and are almost gone on the deep sea floor.

## 2027-01-02 · Telling a household from a boxer

- **The client now makes up a random ID once and sends it to the game server when you log in**, so that players who share an internet connection can be told from one player with several windows. It is only counted for now: no limit has changed.
- The ID is random. Nothing about your computer, your files or you is read for it, and the server keeps only a scrambled copy while you play. It is kept as `device.txt` with your settings, or in your browser's storage.

## 2027-01-02 · A tutorial for your first ten levels

- **New characters get a tutorial: 20 things to do, in four chapters, from your first steps to level 10.** One is up at a time, and
  doing it moves you on: take a quest, hand it in, wear what you earned, win a fight, visit the coachman.
- **It leads you to your class's quests**: who to talk to next, which way, and how far.
- **It sends you to your town's Announcements stone for the free bonus XP** before your first quest pays, on servers that have it.
- **Hide** makes it a small bar that still says what is next. **Later** puts one thing off, and it comes back. Your progress is kept
  when you log out. On a controller, Select hides it and holding Select is Later.
- **Type `/tips off` to pause it and `/tips` to go on.** `/tips all` shows every tip to read, on any character.
- Don't want it at all? Turn **Show me the basics** off on the last page when you make the character.

## 2027-01-02 · New characters choose how to play

- **Making a character now ends with one question: PC, Controller or Original.** PC gives three rows of abilities, chat
  tabs and item links. Controller gives three ability bars, chat tabs and item links. Original is the game's own screen.
- Skip it with Triangle or Escape for Original. Nothing is picked when it opens, so pressing X too soon does nothing.
- If you have played another character here, you can also take its settings.
- You can change all of it later in Options. Characters you already have are not changed.

## 2027-01-02 · A world map that shows you where to go

- **New: a list beside the map.** Your quests come first, then what is near you, each with how far and which way. Click one to see it and mark it.
- **New: a switch for each kind of marker,** with how many there are: new quests, camps, travel, towns and player tips. Your own quests always show.
- **New: buttons for the kind of quest you want,** such as Hunt & Gather, Spells, Armor and Wereforms. You can also type them, or a town or camp, in the map's search (F).
- **New: new quests say Good, Evil or Neutral** under their mark, on their card and in the list, by whose town gives them. This, and the buttons for CM Unlocks and Gear, show once your server has its half.
- **Changed: what the quest marks mean.** A yellow "!" is a new quest to take. A yellow "?" is someone to talk to, or a hand-in you have everything for. A grey "?" is a hand-in you still need something for. A blue "!" or "?" is the same for a quest you can repeat. Crossed swords are where to hunt, and a coin bag is a seller who has something your quest needs. Grey, blue and the coin bag show once your server has its half. A quest that gives your class an ability now has a yellow "!" too; its name on the card is still green.
- **Changed: camps show their levels in place of "XP",** and only those near your level until you press All. Camps that crowd together share one badge until you zoom in. A white ring is a popular camp.
- **Changed: on a controller,** L1 and R1 pick the kind, the D-pad goes through the list, X marks the spot and Start has the rest. Zoom is L2 and R2.
- **Changed: a coach is a little horse** in place of the horseshoe, on the map, the minimap and the list.
- **Changed: places wizards and druids port to are a teal ring.** Point at one to see the spells.

## 2027-01-02 · Jump swims up

- **In water, your jump button now swims you up.** Hold it to keep rising, or tap it to rise a little. It works in every camera view, with Space, V, or whatever key or controller button you put on Jump. The old ways to swim up still work.

## 2027-01-01 · Under the water

- **Dive, and it looks like a sea.** With Improved Water on, you now see the surface from below, with the sky in a round window overhead. Shafts of sun come down, light dances on the
  bottom, and you can see much farther than before.
- **Underwater Life, a new row** in Options > Extended > Graphics > Effects: Off, Light or Full. Schools of fish, lone hunters, rays and jellyfish swim in the sea, with kelp, sea grass, crabs, lobsters
  and starfish below them. Rivers and lakes have their own fish and weed.
- Fish swim off when you come close and gather again once you leave. Kelp bends out of your way.
- It is all scenery: nothing there can be targeted, fought, caught or bumped into. It is off until you turn it on.
- Not in VR yet.

## 2027-01-01 · Improved Water: wakes, ripples and storm waves

- **The water now answers to you.** With Improved Water on, every stroke, kick and step stirs the water where it lands, throws up drops and leaves churned water and a rippling wake,
  jumping in sends out a ring, and so does a fishing cast. Ripples spread, bounce off the shore and die away.
- The surface has real shape and light: fine ripples that catch the sun and sky, and a gentle swell on open water.
- Shallow water is clearer: the bottom bends under the ripples, and sunlight dances over it in the shallows.
- Rain makes rings on the water.
- **The sea gets rough in bad weather.** With Improved Water on, rain, snow and blowing sand now raise real waves on open
  water. Light rain gives a chop. A heavy storm brings high swells with white foam breaking along the crests, and
  surf runs up the shore. Swimmers ride the waves.
- The sea builds up over about half a minute as a storm comes in, and takes a little longer to settle after it passes.
- Rivers, ponds and other sheltered water stay calm, and in clear weather the sea has only its gentle swell.
- The waves are only for looks: swimming and fishing work as before, and boats do not rock. With Advanced Weather, a storm's
  mist no longer has a hard edge over the sea. Improved Water is in Options > Extended >
  Graphics > World.
- **In a browser,** turning Improved Water on no longer freezes the game. The ordinary water shows for some seconds
  while the browser gets the new one ready.

## 2027-01-01 · More frames a second, and the same picture

- **The game does less work for each frame, so busy places run faster.** On our test PC (GeForce RTX 5070 laptop) at High, Highpass went from about 64 to 94 frames a second, the Elephant Graveyard temple from about 61 to 84, and Freeport's docks from about 52 to 64. Heavy rain with Advanced Weather on Ultra went from about 39 to 53. Nothing is turned down and nothing should look different: if something does, please tell us with `/bug`.
- **The gain is mostly the processor's. Where the graphics chip is the limit, expect less**: with the same PC's built-in graphics it was anywhere from nothing to about a third more, by the place.
- **PCs with built-in graphics** no longer draw the ground outside your view.
- **Edge Smoothing** costs your graphics card a little less.
- **In the browser**, a zone's ground is drawn only where you look, and creatures take less work to draw.
- **Fixed: a storm's puddles and lying snow could vanish when you changed a graphics option.** They now stay.
- **Fixed: turning Texture Packs off didn't give back the graphics memory they used** until you closed the game.
- **Fixed: one shortage of graphics memory could push most of a texture pack back to the game's own pictures** until you restarted. A pack now gives up its memory a step at a time.

## 2027-01-01 · Invite from the buddy list

- **The buddy list's menu has Invite**: pick a buddy and choose **Invite** to ask them into your group from anywhere, as typing `/invite name` does.

## 2027-01-01 · Link a quest into chat

- **You can put a quest from your Quest Journal into the chat line as a link**, as you can an item: **Shift+click** it, or press **○** on a pad. Clicking the link shows the quest's name, its level, who gave it and what it says to do.
- Players on a PS2 or an older client see the quest's name as ordinary text.
- The Live Server has it from its next update (3 AM Central); until then the journal is as before.

## 2027-01-01 · Texture packs after a lot of travel

- **Fixed: after enough travel with a texture pack on, the pictures of each new place were read twice until you restarted the game.** They were read ahead, found no room in memory, and were read again once you got there.
- **Dump Textures does much less work on the game's own frames.** It also skips what it already saved.

## 2027-01-01 · No more slowdown near a damaged spot in the disc image

- **Fixed: if part of your disc image couldn't be read, the game tried to read it again on every frame while you were near that place.** That could slow the game badly there, and with World Distance raised it also kept farther land from loading. It now waits a little longer between tries.

## 2027-01-01 · Android: one keyboard for mail and reports too

- **With a controller on Android, writing mail, a reply or a report now shows only the game's keyboard**, as chat does.
  Touch the screen to type on your phone's keyboard instead.

## 2027-01-01 · Dense or far foliage no longer flickers

- **Fixed: with Foliage Density above 1x or Foliage Distance past 100%, nearby plants could flicker as you turned
  the camera.** Near ones are drawn farthest first again, as the game draws them.

## 2027-01-01 · Clear old rolls from chat

- Type **/clearrolls** to clear every roll from your chat box, so the next ones start fresh. **/clearrolls 5** clears
  only the rolls more than 5 minutes old. The rest of your chat stays, and nobody else's chat changes.

## 2027-01-01 · Advanced Weather: a low sun no longer whites out the sky

- **Fixed: early and late in the day, a storm could turn the whole sky white toward the sun, blowing sand most of all.** Glow made it worse. The sky now keeps the storm's colour.
- The sea no longer shows a fine weave under a storm at those hours.

## 2027-01-01 · Browser: the game goes on without Improved Sky if it won't load

- **Fixed: on some Android phones, the page could stop with "The graphics stopped" after the phone reset its graphics.** If the browser won't take Improved Sky again, the game now carries on with its own sky and tells you.

## 2027-01-01 · A little less slowdown after long trips

- **Fixed: after a lot of travel in one sitting, every frame took a little longer than it should.** Fires, smoke and other effects from places you had already left were still being worked out each frame.

## 2026-12-31 · Starting on older Intel graphics

- **Fixed: on some Windows PCs with Intel graphics, the game closed by itself right as it started.**

## 2026-12-31 · Auto-cast keeps the shaman's forms as buffs

- **Auto-cast no longer takes Roaring Mask, Bear Form, Form of the Mauler or Ursus Guise for a pet summon.** A slot it had changed to a pet slot becomes a buff again by itself.

## 2026-12-31 · Support says AI may read tickets first

- **The Support form (F3, /bug, /feature and replies) now says that tickets may be read by AI first.**

## 2026-12-31 · Chess: small fixes

- Your clock no longer reads short after the board was hidden. The server's time was always right.
- If you were only watching, "Wait for a player" no longer starts at the last game's bet.
- A chat line you are typing stays when your game begins, and you are told it's your move when another window is open.

## 2026-12-31 · Craps: the dice are seen on the table

- **At a craps table you now see the throw.** The dice leave the shooter's hand, bounce off the far wall and come to rest
  on the numbers that were rolled. Everyone near the table sees the same throw.
- The felt shows every bet and what it pays. Your chips go to your bet, then they are paid or taken, and the puck shows
  the point: ON at its number, OFF when there is none.
- This shows only on a server that has a craps table and has turned the throws on. The odds and pays are the same.

## 2026-12-31 · Chess in Muniel's Tea Garden

- **Play chess against another player.** On servers that have them, four chess tables stand in Muniel's Tea Garden in
  Freeport. Talk to one to sit down, or to watch a game being played there.
- Each player has 10 minutes for all their moves. If your clock runs out, you lose.
- You can bet up to 100,000 tunar. Both players bet the same, and the winner gets it all. You always see the bet before
  you agree to play, and you can play for no bet.
- Everyone starts with a rating of 1200, which goes up and down as you win and lose. Finish 5 rated games to be on the
  leaderboard, which you can open at any table.
- You can chat during a game: Enter, `/`, T or R opens the chat line, or R3 on a controller.
- Play with the mouse, touch, the keyboard or a controller. You can close the board during a game and come back to it by
  talking to the table, but your clock keeps running.

## 2026-12-31 · The server list marks the test server

- **The Heirloom Test Server is back**, and the server list shows **Test Server** in red.
## 2026-12-31 · Group Finder: a short welcome

- **The first time you're standing still with nothing going on, three picture cards show you the Group Finder**: how to
  get into a group, and how to list your own. They come once, never in a fight or a group, and Not now closes them.
- Fixed: after you registered from the Group menu or with `/lfg on`, Auto join stayed off the next time you pressed
  Look for group. It is on again unless you turn it off yourself.

## 2026-12-30 · Touch controls: upright and sideways each keep their own layout

- **Fixed: touch controls you had moved with the phone upright were squashed together when you turned it sideways**, the
  arrows on one another and on the stick. The game now keeps one layout for upright and one for sideways.
- **Options > Extended > Touch Screen** changes the way you're holding the phone: Move Controls, Stick Size, Button
  Size, Edge Margin and Reset Touch Layout. Opacity and Button Layout are still for both.
- If you've moved your controls before, both ways start from that layout. Turn the phone to the side that looks wrong
  and use **Touch Layout > Reset Touch Layout**. The other side stays as it is.

## 2026-12-30 · Android: the app no longer closes by itself

- **Fixed: on Android the game closed by itself after a few minutes, in whatever you were doing.** Android gives every
  app a fixed number of one kind of memory slot, and the updates of the last days had taken the game past it. It now
  takes a single one. If yours still closes after this update, please tell us your device and what you were doing.
- Nothing else changes in this update, on any system.

## 2026-12-30 · Character select waits for your colours

- **Fixed: at the first look at character select, your character showed its armour and undergarment plain for a
  moment before their colours came.** The figure now appears once, in its colours.

## 2026-12-30 · No leftover copy after an update on Windows

- **Fixed: after an update on Windows, the old program (its name ending in `.old`) stayed beside the game.** It is now
  removed a few moments after the new one starts. While another window of the game is still running the old version,
  it stays until a later start.

## 2026-12-30 · Older graphics cards on Windows

- **Fixed: on Windows PCs with an older graphics card, the game ran without the card and was very slow.** Since the end
  of November this hit cards too old for Vulkan and DirectX 12, such as the GeForce 400 and 500 series and Intel HD
  Graphics up to the 4600. The game now uses such a card through OpenGL. If it's still slow on yours, press F3 and tell
  us.
- On Steam Deck and other handhelds, ending the game from Steam no longer sends a crash report.

## 2026-12-30 · Logging out no longer freezes the game, and cleaner puddles

- **Fixed: on a computer short of memory, the game could stand still for a minute or more when you logged out or lost
  the connection.** On Windows it then closed and started again. The game now clears the world away in the background,
  so the server list comes up at once. Closing the window makes it disappear at once, too.
- On Windows, the game starts itself again only when it is truly stuck, not when it is just slow for a while.
- **Fixed, with Advanced Weather: what you see mirrored in a puddle had jagged edges**, worst in far puddles under a tree
  or a wall.

## 2026-12-30 · Graphics: Original

- **New graphics choice: Original**, the game as it looked on the PS2. Find it below Ultra in Options > Extended >
  Graphics. It keeps the game's own grass and plants, ambient effects, rain and snow, and round shadows, and turns off
  every graphics effect this client added.
- **Low has not changed:** it turns everything off for speed, the game's grass included.

## 2026-12-30 · Trees and rocks keep their look in heavy rain, and smoother rings, corners and night skies

- **Fixed, with Advanced Weather: in heavy rain, pines, boulders and the feet of trees turned grey**, as if snow lay on
  them, and the wet ground showed its triangles. Steep things now keep their own look in the rain, and the wet shine
  goes smoothly over hills.
- **Smoother on fast displays:** the ring under your target, the camera above you after a death, and long names and
  effect rows that scroll by now move on every picture your display shows. They used to move 30 times a second.
- **Fixed, with Ambient Occlusion: rows of dark dots crawled along the corners of rooms** as you walked.
- **Fixed, with Improved Sky: the band of far stars had hard edges and was too strong.** It is finer and fainter now.
- **Fixed: the first character on your character list swung their weapon three times** when the list came up. Once is
  enough.

## 2026-12-30 · Android: more room for the game

- On Android the game now has the same working space (its stack) as on a PC, four times what it had.
- **This doesn't stop the Android app from closing by itself.** These notes first said that it might. The cause has been
  found since, and a fix is being tested. Until that is out, the app can still close.
- Nothing else changes in this update, on any system.

## 2026-12-30 · No more shadow trails behind running characters, and steady grass

- **Fixed: with Traced Light on (Ultra has it), a running character left dark smears behind them**, on the ground and
  round their outline. The same goes for the shadows of torches and other fixed lights.
- **Fixed: with Ray Tracing and Traced Light on, the little golden grass flickered as you turned the camera.** Each blade
  went dark when you saw it from behind. Now a blade looks the same from every side.

## 2026-12-30 · VR: a spell ring in your hand

- **New in VR, with motion controllers: the Spell Ring.** Hold your pointing hand's grip and your first ability bar opens as
  a ring of five at your hand. Tilt that hand's stick toward an ability to pick it, pull the trigger to use it, and let
  go of the grip to close the ring. You can keep walking with the other stick.
- **Your other bars are there too.** Hold both grips for bar 2, or press A and B with the ring open to go through your
  bars, items and weapon sets.
- **Options > Extended > System > VR Controls > Spell Ring** turns it off, which gives the grip back its old use.
- **New: Turn Direction**, on the same page. *Right Is Right* is how it was: push the stick right and you turn right in
  every camera. *As in the Game* turns the way the game does on a screen.
- **VR Controls is a page of its own now**, with Snap Turn and Motion Controllers. The headset itself, View Lock, Voice
  Commands and Fill Window are still on VR (Early Alpha).

## 2026-12-30 · Waterspouts

- **New: waterspouts.** In a heavy rainstorm, look out over the sea or a big lake: a funnel may come down out of the
  clouds, throw up spray and wander with the wind for a minute or two. Everyone nearby sees the same one in the same
  place. They are only to look at and do no harm.
- You see them with Advanced Weather on (Options > Extended > Graphics > Effects). Light and medium rain have none.

## 2026-12-30 · Item Art (ALPHA)

- **New, and still in ALPHA: choose which game your gear looks like.** If you have added your pre-Frontiers (2002) disc,
  **Item Art (ALPHA)** in Options > Extended > Graphics > World draws armor, robes, helms and item icons from either disc,
  whatever World Art is set to: **Match World** (as before), **Frontiers** or **Pre-Frontiers**.
- **We have only looked at it in pictures so far**: all eight armor sets with their helms, off a real 2002 disc, on every
  race. If something doesn't sit right on you, press F3 and tell us your race, your sex and what you were wearing.
  Match World puts everything back.
- Weapons and shields should not change: they have the same models on both discs. Items only Frontiers has keep their look.

## 2026-12-30 · Even snow, and Auto Cast through point notices

- **Fixed: light and medium snow lay on the ground in ugly white spots.** With Advanced Weather on, snow now lies as an
  even cover: light snow is a dusting, medium hides most of the ground, and heavy covers it all in soft drifts.
- **The regular Badi is golden again on the Live Server, and a Pet Groomer can dye her clothes.** She had been wearing the
  Badi Elder's body. The groomers know her after the next server update.
- **Fixed: Auto Cast stopped while the "You have received a mastery point!" window was up.** That window and the training
  points' one no longer hold Auto Cast or Auto Target. Any other window still does.

## 2026-12-30 · Cancel Cast is out again for now

- **Cancel Cast has been taken out**: the Y key, its place in the Action Menu and `/cancel` do nothing now. We had
  reports of trouble with cancelling on Android and want to find the cause first. If a cast of yours is still cut off
  after this update, please tell us with F3 what you were pressing at the time.

## 2026-12-30 · Crash reports for graphics driver crashes, and steadier movement in VR

- **On Windows, the game now keeps a crash report when the graphics driver crashes** or the computer runs out of memory.
  Until now the window just disappeared and nobody could tell why. The report goes to the GMs by itself at your next
  login, like the others.
- **VR: walls, trees and other things close to you should shake less as you move.** Your character now moves by the time
  the headset shows each picture, not by when the game began drawing it.

## 2026-12-30 · Cancel Cast

- **New: press Y to stop the spell you are casting**, when you picked the wrong one or something more urgent comes up.
  Typing `/cancel` does the same. It works on servers that have it: the Live Server gets it with its update at 3:00 am
  Central.
- What the cast cost stays spent: its power, its reagents and its recast. You can start another spell at once. When the
  cast time is over the spell is on its way, and it is too late to stop it.
- Auto Cast waits three seconds after you stop a cast, so your next spell goes first.
- The key is on the Controls page as **Cancel Cast**, where you can also give it a controller button. If you already use Y
  for something else, that stays, and Cancel Cast has no key until you give it one.

## 2026-12-30 · No more purple storms

- **Fixed: a sandstorm at night turned everything purple.** The game's clear night sky is violet, and the storm's haze
  took that color up close. A storm's air now has the storm's own color, as dark or as bright as before.
- **Fixed: violet patches on the ground between the drifts of snow.** Snow now covers those spots first.
- **Fixed: dark patches flickering on distant hills in snow, sand and rain** as you moved.

## 2026-12-29 · Two ranger buffs on Auto Cast, and the mouse wheel in menus

- **Fixed: a click can now put Tracker's Instinct and Tracker's Wisdom on Auto Cast.** The game took these two ranger
  buffs for tracking and refused them.
- **Fixed: turning the mouse wheel over an open menu could also change the chat tab lying under it.**

## 2026-12-29 · HD texture packs: far less graphics memory, fewer freezes

- **HD texture packs take much less graphics memory, and look exactly the same.** The game no longer keeps the sharpest
  version of textures too far away for you to see it. In Freeport, a pack eight times the game's size went from 715 MB to
  about 130 MB compressed, and from 900 MB to about 500 MB uncompressed.
- **Fixed: a freeze of up to two seconds as you entered the world with a pack on.** The HUD's HD pictures now come in over
  the next moments, so you may see the game's own icons first.
- **Fixed: players in dyed or tinted armor coming into view could freeze the game** for up to half a second for each piece.
- **On a card with little memory, a pack stays sharp where it used to be made blurrier to fit.**
- On Windows, reading a pack no longer competes with the game for the processor.

## 2026-12-29 · Thick, far foliage without the slowdown

- **Foliage Density and Foliage Distance cost far less now, and look the same.** Where plants stand thick, as round
  Neriak's gate, they took up to a third of each frame's work on High and Ultra: now next to nothing. If you had turned
  them down for speed, try them again. On Retail nothing changes.

## 2026-12-29 · No more freeze as you come into the world

- **Fixed: the game could freeze for several seconds as you came into the world**, or when you turned on a picture
  option, the first time after an update or a new graphics driver. What Dynamic Lighting, water and weather need is now
  made ready in the background, and they come on a moment later.
- **The browser version says why a browser cannot run the game.** In Edge the setting "Enhance your security on the web"
  stops it, even in a current version: the page now names it and says what to do.

## 2026-12-29 · A sharper Edge Smoothing, PlayStation controllers on a Mac, and more fixes

- **Edge Smoothing no longer blurs the picture.** It smooths the sides of things better than before and leaves what is
  painted on them sharp.
- **Fixed: on a Mac, a PlayStation controller could stop answering in the game over Bluetooth.** The game now reads it
  itself, vibration included.
- **Fixed: with the 2002 art on (F9), a skin color you chose showed only on the face, or not at all.** It is now on the
  whole body there too.
- **Fixed: a spell cast over snow could turn the whole screen white** with Dynamic Lighting on and Glow on Full. Snow no
  longer lies on armor, either.
- **Fixed: dwarves, gnomes, halflings, trolls and ogres leave their footprints when they run.**
- **Fixed: a creature far away in a crowd could walk past a ledge and stand in the air.**
- **On the map, 56 camps now name the right zone.** Sunnyvale is in Jared's Blight, around Darvar Manor.
- **The time on a buff's icon rounds up**: a three-minute buff now starts at 3m instead of 2m.

## 2026-12-29 · More of the game in Spanish and Chinese

- **What the server says is translated too, in Spanish and Simplified Chinese**: fights, merchants, bankers, raids,
  errors and command help. What players type stays as they typed it.
- **So are the screens before the game**: the launcher and its tips, the login and character screens, the browser
  version's page and the Android app's messages.
- **Group Finder, One-Handed Mode and this month's other new options** are in both languages.
- **Fixed in both: wrong words, and labels that were cut off.**
- These are still first translations: if a line reads wrong, tell us which. The other eight languages keep the server's
  messages in English for now.

## 2026-12-29 · Group Finder: Auto join on, lowest levels first

- **Find a Group now starts with the lowest level groups at the top.** The button over the list, or left and right on a
  controller, still turns it to highest first.
- **Auto join now starts on**, both when you look for a group and when you list your own. Turn it off to choose for
  yourself; it stays off until you close the game.

## 2026-12-29 · Texture packs keep their textures

- **Fixed: with a texture pack on, armor, faces, hair and other textures could go back to the game's own**, after logging
  out and in for one, and stay that way until you restarted the game.
- **Fixed: with more HD textures in view than your Pack Memory holds, the game kept throwing them out and loading them
  again.** What doesn't fit is now shown less sharp instead, and stays put.

## 2026-12-29 · Skin colors that match, and spells in a snowstorm

- **Fixed: a skin color you choose is now the same on the face, the neck and the body.** Before, each took it its own way,
  so an elf's neck stood out against the chest. The dark colors keep more of the light and shadow on a face, too.
- **Fixed: in a snowstorm and other thick weather, a spell keeps its own look** instead of turning into a big white ball
  that hid whoever cast it. A shine on armor no longer turns white there either.

## 2026-12-29 · Auto Cast, and the item text in the bank and the pack

- **Fixed: Auto Cast now takes the buffs that grow with your level**: Divine Wisdom, Minor Blessing, Shadow Tunic, the
  Endures and Growl of Battle.
- **Fixed: Auto Cast also takes the potions that come three at a time**: Infusion, Distillation and Purification.
- **Fixed: with the keys or a controller, the item text in the bank and the pack follows your selection** even when the
  mouse rests over the list. Move the mouse a little and it takes over again.

## 2026-12-29 · Smooth looking with R1 held, and a smooth character select

- **Fixed: with R1 (or L1) held, the right stick turns your view at your display's full frame rate** instead of 30 times a
  second. It turns just as fast as before.
- **Fixed: character select and creation move at your display's frame rate too**: the camera going round your character, its
  movements and the fires.

## 2026-12-28 · Running straight on a controller

- **Fixed: a controller no longer pulls your run to one side** when your thumb leans a little off straight up. The stick now
  has the same room for that as a PS2 controller. Turning, diagonals and full sidesteps work as before; a light sidestep takes a slightly firmer push.

## 2026-12-28 · A warning on Texture Packs

- **Graphics > Texture Packs now warns you at the top, in red**, that HD texture packs cause lag. An 8 GB graphics card is
  the recommended minimum and 12 GB is recommended; with less than 8 GB, use them at your own risk. With 12 GB or more, set
  Pack Memory to 8 GB. The settings themselves work as before.

## 2026-12-28 · Group Finder: every group in one list

- **Find a Group shows every group looking for players**, each with the levels it takes. You no longer step through the
  levels one at a time.
- **Sort by level**, highest first or lowest first, with the button over the list, or left and right on a controller.
- **Type `/lfg` to open the Group Finder** right on Look for group. `/lfg on` puts you on its looking for
  group list, and `/lfg off` takes you off.
- **Community > Group > Register still works.** Players who use it show in the Group Finder too, so groups can invite
  them. Players in the Group Finder show in the old search.

## 2026-12-28 · The Group Finder button

- **The Group Finder button now looks like part of the minimap**: it is the frame's corner, with the same border, instead
  of a grey square stuck over it. It still turns gold while you are listed.
- **New: hide it** with **Extended > Map & Quests > Map > Group Finder Button** (on by default). Community > Group Finder
  still opens the finder, and chat still tells you when someone asks to join.

## 2026-12-28 · Loot Rules in the Group menu

- **New: a group's leader sets the loot rule right from Community > Group > Loot Rules**: Free for All or Need Before Greed,
  and Master Looter too in a raid. The rule in force has a star. It is still under Community > Group > Raid as well.

## 2026-12-28 · Ready for New Year's Eve

- **New: this build can draw a New Year's party at Muniel's Tea Garden in Freeport.** Nothing shows until a server turns
  the event on. When it does: a ball comes down its rod at each US time zone's midnight, with signs that count down, big
  fireworks, dragon breath rockets, and confetti from the Party Poppers you use on each other.
- **Champagne makes the screen sway** for ten seconds a glass. With Screen Shake off, the picture stays still.

## 2026-12-28 · Linked items, Glamours and camp levels

- **Fixed: □ turns the page of a linked item** whenever its window says Page 1/2. It worked only while R2 was held.
- **Fixed: auto-cast knows the enchanter's Glamours as buffs.** Right-click one and it is kept up; no **/autocast** needed.
- **Camp levels on the map no longer count one stray creature:** the Pirates of Klick read 31-34 instead of 14-34. The Undead
  Village near Darvar Manor carries its own name now, Sunnyvale, at 24-34.

## 2026-12-28 · Move the spell tooltip

- **New: `/hud` moves the spell tooltip**, in the PC and the Controller interface. Type **/hud**, drag the **Spell Tooltip**
  sample where you want it, or drag a corner to resize it (50% to 200%), then press **Lock**. Every spell's description
  then shows there. Until you move it, it stays by the spell bar. Each interface keeps its own place.
- **The Controller interface shows spell descriptions too**: rest the mouse on a spell in the quick menu or on the
  stacked spell bars. Pressing a button puts it away.

## 2026-12-28 · Advanced Weather runs faster, and storms clear slowly

- **Storms take less of your graphics card's time** at On and Ultra, and look the same, but for one thing: in heavy rain
  you see a little less far.
- **When a storm ends, the sky clears over about 8 seconds** instead of 2. Puddles, snow and sand still take their own time
  to go.
- On most computers, turning it on for the first time no longer holds the game up: the storm appears once it is ready.

## 2026-12-28 · The web page brings itself up to date

- **Fixed: a tab brought back from days ago could say "The client did not load"** and leave the reload to you. Such a page
  now loads the newest version by itself.

## 2026-12-28 · Advanced Weather: storms you can stand in

- **New: Options > Extended > Graphics > Effects > Advanced Weather** (Off, On or Ultra; off until you turn it on).
  Rain soaks the ground and fills puddles that ripple and mirror what stands over them. Snow and sand settle on the
  ground and go again after. The fog drifts in banks and catches the sun, the lamps and the lightning, which now
  strikes in forked bolts. Nothing falls under a roof, and a rainbow may follow the rain.
- It uses the lighting you have on: Sun Shadows cut the light through the storm, and with Ray Tracing the puddles'
  reflections are traced. It costs some frame rate while there is weather, and nothing when it is clear.
- In a VR headset the storms are the game's own for now.
- **To look at one now, type /weatherpreview rain** (or snow, sand, whiteout; light, moderate or heavy): a storm on your
  own screen only, until **/weatherpreview off**. The command had answered "Unrecognized command" ever since it came; it
  works now.

## 2026-12-28 · The game wakes up with the PC

- **Fixed: a PC that had slept with the game open could wake to a frozen game,** for minutes after a night, if its sound
  had no speakers or headphones to play on when it went to sleep. The game now carries on at once.

## 2026-12-28 · Shadows on snow are grey

- **Fixed: Sun Shadows on snow were bright blue.** A shadow now keeps the colour of the ground round it, only darker, so
  on snow it is grey. The same goes for every other ground that lay in a coloured shadow; where shadows looked right,
  they look the same.

## 2026-12-28 · D turns right

- **Fixed: with A/D Keys on Turn, D turned the view to the left and A to the right** in the Tether camera, unless you set
  the Camera Pitch Axis to Inverted, and that turned the mouse round as well. D now turns the view to the right and A to
  the left in every camera, with either setting. J, L and the controller's stick keep the original game's way.

## 2026-12-28 · One-Handed Mode

- **Play with one hand.** Options > Extended > Accessibility > One-Handed. Pick a layout: Mouse, the left or right side of
  the keyboard, the number pad, or either half of a controller. Every key can be changed on the Controls page, and
  Off brings your own keys back just as they were.
- **Smart Button:** each press uses your next ready ability, and it is outlined on your bar before you press. Choose what
  it uses in the Action Menu. On Slagbreath it shows your next ability; to have it cast, ask for control assistance
  under Support.
- **Go To Target** walks the last few steps to a nearby target you picked, and stops in reach, or at spell range for
  casters and archers.
- **Action Menu:** large buttons for everything else, from spells and items to your group, the camera, the map and
  chat. Chat opens the on-screen keyboard when your layout has no letters.
- **On-screen buttons** for the main actions, on the side your hand is on. Move them with Move HUD and make them larger on
  the same page.
- **Fewer holds:** attack and chat history are a tap on and a tap off, and Steering Lock turns with the mouse with nothing
  held down.

## 2026-12-28 · Group Finder

- **New: the Group Finder.** Click the three people at the corner of the minimap, or use Community > Group Finder in the
  Start menu. It lists the groups that want your class and level, each with a short note and one button.
- **Look for group.** One press puts you on the Players list, where any group leader can invite you.
- **Auto join.** Turn it on when you look for a group, and the first group with Auto join that fits takes you in without
  asking. If there is none, you are grouped with others who have it on. Whoever pressed Look for group first goes first. It is off
  until you turn it on, and it will not move you while you are away or dead.
- **List your own group** on the My Group page, even when you are alone. Choose who you want for each of the three seats: a
  role (tank, healer, damage, melee, caster), one class, or several. Write a note of up to 50 characters if you like. With
  Auto join off, you answer Yes or No to each player who asks.
- Your group stays listed until it is full, you take it off, or you log out. The icon turns gold while you are listed or
  looking, and shows how many players are asking to join.
- You see it on a server once that server has the Group Finder. The old group search and Register work as before.
- **Damage numbers move at your frame rate.** They rose, grew and faded in 30 steps a second, as the original game's, so
  they looked choppy on a fast display. Now they are drawn on their way at every frame, in both Combat Text styles.

## 2026-12-28 · No long stop when lights and water first appear

- **Fixed: the game could stand still for 2 to 13 seconds as you came into the world, or after an update**, with lights,
  shadows or Improved Water on (Windows, Linux and Android, except with DirectX 12). Your graphics driver was building what
  they are drawn with, and the game waited for it. That now happens beside the game: the world is there at once, and the
  lights and the water come on by themselves a few seconds later.
- **The HUD keeps its places for each shape of the window.** What you move in full screen stays in full screen, and the
  window's arrangement comes back with the window.
- **"Ignore Guild" stays on** when you log in again. Until now every login turned guild chat back on.
- **The arrow keys and the controller's d-pad always work in menus**, whatever the Controls page says. One could lose
  "right" there and then not get to it again. Defaults on that page also puts lost keys of the PC interface back.
- **Item links in the chat can be clicked while a character's question is open**, so you can look at a quest's rewards
  before you choose one.
- The game knows guild chat and tells in the words of the original game's servers ("Name tells the guild: ..."), which the
  servers will use from their next updates on.
- **Bug reports now say why the graphics were lost**, and how often, when your graphics driver gave up.

## 2026-12-28 · Fixed: the camera stuck looking down on your character

- **Fixed: in third person the view could stick looking down on your character**, and the mouse would not move it until you zoomed into first person and back out. It started on steep ground. The mouse now moves the view from there at once, and back on flat ground the view returns to the angle you chose.
- On a steep hill the camera now rises only as far as the ground makes it, once you have tilted the view yourself. It used to jump to nearly overhead.

## 2026-12-28 · VR: no more black bars on the PC screen

- **In VR, the game's window on your PC is now filled**, so recordings and streams have no black bars at the sides. The
  top and bottom of the view are trimmed to fit. What you see in the headset is the same as before.
- Prefer the whole view with the bars? Turn **Fill Window** off (Options > Extended > System > VR (Early Alpha)).

## 2026-12-27 · Busy places run faster on a computer

- **Towns, raids and other busy places run faster when you play on a computer**, with nothing looking different. The game
  now spreads a frame's drawing work over several of your processor's cores; until now one core did nearly all of it. In
  Freeport's busiest room on our test laptop a frame took about a third less time. How much you gain depends on your
  computer, and most of it is where your processor, not your graphics card, holds the game back.
- **Creatures cost less to show**, everywhere.
- VR gains as much. The web page's and Android's drawing works as before.

## 2026-12-27 · VR: hold the view still, and talk to the game (early alpha)

- **New VR option: View Lock.** The picture stays fixed to your head, so moving the headset moves nothing. Play lying down or
  without moving; the stick or the mouse does all of the turning. **It can cause nausea**, so it is Off to start with and asks
  twice. To let go at once, hold the camera button (Select, or the stick you point with pressed in) or press the , key.
- **New VR option: Voice Commands**, in English. Hold the ; key (on motion controllers, hold the walking stick pressed in), say one
  command, such as "next target" or "use slot one", and the game does what that key does. "Voice help" lists them all. It is Off
  to start with. The microphone is open only while you hold the button, and what you say stays on your PC.
- **Hide the screen from your controllers in VR:** hold the grip and press the stick in. The H key does it too, as before.
- Both options are in Options > Extended > System > VR (Early Alpha). Their keys can be changed on the Controls page.

## 2026-12-27 · Web page: a game window behind another keeps its connection

- Playing several characters in the web page: a window left behind another could fall further and further behind the server, seconds at first, and be logged out after a few minutes. It keeps up now.

## 2026-12-27 · Fixed: the game froze indoors

- **Fixed: the game could freeze for 8 seconds, or for a minute or more, inside a city or building.** It happened when
  the camera came exactly level with a doorway, and Neriak, with its many doorways in a row, had it most. At high frame
  rates it was more likely. A frozen game can also have been closed as "stopped working". Thank you to the players whose
  reports showed where it happened.

## 2026-12-27 · Mail from the Who list

- **Mail in the Who list now works.** Pick a player in the list, choose Mail, and a letter to them opens with their name
  filled in. Until now that choice did nothing.

## 2026-12-27 · 64 more XP camps on the map

- **The map marks 64 more XP camps**: every creature camp in Runnyeye, two snake pits in Northwestern Ro (a player told
  us they were missing), and many more across Tunaria, Rathe and Odus. The camps were last collected before a lot of
  creatures were added to the world.
- **15 camps show their right levels again.** Icetomb, for one, said 46-49 and is 50-51.
- Two camps where nothing stands any more are gone, and the snake pits' neighbor in Northwestern Ro is now marked as the
  Nasehir's, who live there today.
- **Community > Guild now has "Find a Guild"** for the guilds you can apply to. It was called Guild List, the same as
  the game's own entry with your guild's members.

## 2026-12-27 · Your moves and presses no longer wait in a crowd

- **Fixed: with Characters Shown set high, the game could hold your own moves and presses back for seconds**, then send
  them all at once. It happened when about 100 or more characters moved around you, in towns, raids and busy camps, and
  it looked like lag. The settings from 104 up had it; the normal 48 did not. If you turned Characters Shown down because
  of it (Options > Extended > Graphics > Characters), you can turn it up again.
- **In busy places your moves and presses also go out a little sooner** with Characters Shown above the game's own 24.

## 2026-12-27 · Reports name the step behind a long stop

- **If the game stands still for a second or more, your bug report now names the one step that took longest.** Until now
  it only said which part of the frame the time went in, and each part is many steps. A player's web page stood still for
  14 seconds and that was all we had to go on. If the game stops on you like that, please send a report (F3) afterwards.

## 2026-12-27 · A frozen game starts again by itself on Windows

- **When your graphics driver stops answering, the game now closes and starts again by itself after a minute** (Windows).
  One player had this twice in an hour: both of their windows stood dead until they closed them by hand. If it happens,
  please install your graphics card's newest driver too: the game can only start again, not repair the driver.
- **If your game freezes, its report now names the exact step it stopped in**, whether it was waiting or busy, and what
  your graphics settings were.
- **Crash reports from Windows now say where in the game the crash happened.** Until now most of that came through blank.
- **Android: when the update will not install, the app now says why** in Android's own words, and has a button to download
  the newest app instead. Until now it only said "The update is not installed", even when your phone had blocked it.
- **Samsung phones: Auto Blocker stops the app's updates**, and the app now tells you so. Turn it off for the update
  (Settings > Security and privacy > Auto Blocker) and back on afterwards.
- Reports also carry your graphics driver's version. They still hold no account name, chat or folder names of yours, and
  they go only to the server you play on, at your next login.

## 2026-12-27 · Start opens the Start menu in PC mode

- **Start on a controller now opens the Start menu in PC mode**, as Escape does. It used to open Settings, even after you
  moved the Start menu to another button in Options > Controls.
- **Settings is still there**: press F10, click **Settings**, or use Start > Options. To open it with a controller button,
  give the **Settings** row one in Options > Controls.

## 2026-12-27 · Controllers read twice on Windows

- **Fixed: some controllers were read twice on Windows**, the second time with the sticks mixed up. Your character drifted
  to the side or the camera turned by itself, and no dead zone helped. Logitech pads with the switch on **X** (F310, F510,
  F710) had it, and some Xbox pads. If you set Controller Focus to Pad 1 to get around it, you can put it back on Auto.
- **Fixed: some other controllers could make your character run off** when you switched to another program on Windows.

## 2026-12-27 · Stick drift, keys for menus, and the Quest Helper

- **New option: Stick Dead Zone** (Options > Extended > Gameplay > Movement & Travel). If a worn controller stick moves you
  or the camera by itself, raise it until that stops.
- **A key can open one menu.** The Controls page (press F1, or Options > Controls) has new rows that open Inventory,
  Ability, Quest, Class Mastery, Factions, Character Summary and Mail. None has a key until you give it one. Press it
  again to close the menu.
- **New option: Slot Highlight** (Options > Extended > Accessibility > Color Vision): the color of the outline around the
  chosen slot on the stacked spell bars and the utility bars. Gold is hard to see for some players; there are eleven more to pick.
- **The Quest Helper is easy to get back.** Its key (U) hid the quest marks and the tracker without a word. It now says so
  in the chat, and the map keeps its Quests button: click it and they are back.
- **`/mastery` works in the chat line.** Type a mastery's name after it to buy its next ranks at once; the game asks first.
- **A frozen game leaves a note.** If the game stops answering for 8 seconds, it writes down what it was doing and sends
  that with the crash reports at your next login. A few of you freeze on the bridge in Neriak: this should help us find out
  why.

## 2026-12-26 · The game in ten languages

- **You can play in another language.** Options > Extended > System > Language: Spanish, Brazilian Portuguese, French,
  German, Russian, Japanese, Korean, Simplified Chinese, Polish or Turkish. Pick one, wait for the page to say it is
  ready, and restart.
- **It is optional.** A language is a download of about 1.5 MB, made only when you pick it. In English nothing is
  downloaded and nothing changes.
- **Auto Download**, under Language, keeps your language up to date when the game starts. Turn it off and only picking a
  language downloads anything.
- **You can type and read these languages in chat and mail**, with your own keyboard, the ones that make up a word as you
  type (Japanese, Korean, Chinese) among them. Players on a PlayStation 2 see plain letters.
- **These are first translations.** Mistakes are likely: tell us the line. What the server says in a fight, and most
  spell descriptions, are still in English.

## 2026-12-26 · VR headsets on Windows (early alpha)

- **New: play in a PC VR headset.** In Options, open **Extended > System > VR (Early Alpha)**, read the
  warning, press twice on **VR Headset** to accept it and turn it on, and choose **Save Changes**. Close the game, start
  your headset's PC software (Quest Link, Virtual Desktop or SteamVR), then start the game. It is Off to start with.
- **This is an early alpha: use with care.** It has only been tested in a simulated headset, not yet in a real one,
  and may have bugs, freezes or flicker. It may cause nausea, dizziness or eye strain: stop at once if you feel
  unwell. You can't see the room around you: clear your play area and be aware of your surroundings. Tell us what
  works and what doesn't, with your headset's name.
- **You sit in the world**, with your HUD on a clear panel in front of you, and names, damage numbers and target rings
  at each creature's own distance. Login, loading screens and cutscenes show on a flat screen in front of you.
- **Motion controllers.** Point with your main hand. The trigger targets what you point at, or clicks a window. The other
  hand's stick walks and your main hand's stick turns. **Motion Controllers** picks the hand that points, or turns
  them off. A gamepad, or the mouse and keyboard, still works.
- **A gamepad's right stick** turns the view the way you push it in every camera while you're in the headset.
- **Snap Turn** turns you 30 degrees at a time. Choose 45, or Smooth.
- **VR: recentre** (the . key, or hold the menu button on Quest controllers) makes where you are looking straight
  ahead. Index controllers have no menu button here, so use the . key or SteamVR's own recentre.
- In the headset, fights don't turn your view for you in first person or with the follow camera.
- **Shadows are ray traced in the headset** where your graphics card can, if you have Dynamic Lighting on with Sun
  Shadows or Light Shadows.
- Off in the headset for now: Improved Water, Character Reflections, Ambient Occlusion, Glow, Edge Smoothing, Traced
  Light and Traced Reflections.
- Only your first game window uses the headset.
- Button prompts still show the PlayStation's symbols.

## 2026-12-26 · Were form armor, and the second item bar

- **New option: Were Form Armor** (Options > Extended > Graphics > Characters), off by default. Turn it on and were forms are
  drawn wearing your armor, robe and cape.
- **The second item bar works without Stacked Spell Bars.** It is a page of the carousel after your items.

## 2026-12-26 · An LFG channel, and a fourth chat tab

- **New chat channel: LFG.** Type `/l` and your message (`/L` works too), and everyone hears it, as they do a shout.
  It has its own tab, LFG, in the chat box.
- **You can make it the channel you talk in**, as you can Say, Group, Shout and Guild: type `/l` alone, or pick LFG in
  Community > Chat Modes. It is also a quick chat command (Edit Action > Command > LFG), so it can go on a spell gem or
  in a macro, and R2 Changes Channel steps to it.
- **You can close it.** With LFG's tab shown, click [Close LFG] (PC interface), or type `/l off` in either interface.
  `/l on` opens it again. Options has it too: Extended > Chat > Chat Tabs > LFG.
- **There are now four chat tabs besides Main**, up from three. Any kind of line can go to any of them.
- **The tabs' names have a divider between them.**

## 2026-12-26 · Guild and buddy menus keep their person

- **Promote, demote, kick, message, mail and remove now act on the person whose menu you opened.** If the list changed
  while the menu or its question was up (someone new joining, or logging in while sorted by Online), they could act on
  whoever had moved into that row.

## 2026-12-26 · Town colours stay as you zoom the map

- **A town keeps its colour when you zoom the map in close.** Where the map wrote the area's own name over the
  town, it came out white. It now takes the town's colour: blue for good, red for evil.

## 2026-12-26 · One keyboard for chat on Android

- **On Android, chat no longer shows the phone's keyboard and the game's on top of each other.** While the phone's
  keyboard is up for the chat line, the game's letter grid is put away.
- **With a controller, opening chat shows only the game's keyboard**, for the d-pad. Tap the chat text if you would
  rather type with the phone's keyboard (the web page has worked this way).

## 2026-12-26 · Tab takes the nearest one on a hill again

- **Tab and R1 no longer put creatures up or down a hill after farther ones.** The rule that takes creatures on your
  own floor first now counts another floor only when the ground, a floor or a ceiling is between you and the
  creature. Ones you can see up or down a slope are taken nearest first again.

## 2026-12-26 · A guild list you can apply from

- **Community > Guild > Guild List** (or type `/guilds`) shows the guilds looking for members, how many are on, and
  their message. Pick one to apply. Guild officers see who has applied, accept or decline them, and write the
  guild's message there. A PS2 types `#guilds` and `#apply <guild>`.
- It works on Heirloom now and on Slagbreath from the 3 AM Central update on December 27.

## 2026-12-26 · The d-pad no longer goes two ways at once on the spell bars

- **A d-pad press that lands off-centre no longer also moves across.** On an Xbox pad, up with a little left could
  switch bar and walk along it at once (most noticeable with stacked bars). On the spell and quick bars, a direction
  pressed across one you are already holding is now ignored until you let it go. Windows, the map and macros are
  as before.

## 2026-12-26 · A graphics reset that cannot be recovered from says so instead of crashing

- **A graphics reset no longer ends in a crash when the new graphics device will not make something.** After a
  reset (a phone or a driver can do this at any time), the game rebuilds its graphics; if the new device refused part
  of that, the game crashed at the first frame. Now it stops with its usual message: reload the page, or on a
  computer the game starts itself again.

## 2026-12-26 · Emotes in ratwere and golem form on Slagbreath

- **The ratwere and golem forms now wave, bow, point and cheer on Slagbreath too.** The last build did it only on
  servers that have new races of their own.

## 2026-12-26 · Spell descriptions on the spell bar, emotes in ratwere form, a graphics crash

- **Rest the mouse on a spell on the spell bars to read it**: what the spell book says of it, with its whole
  description, shown above the bar.
- **The ratwere and the clay golem now wave, bow, point and cheer.** Their bodies have no emotes of their own, so
  they stood still.
- **The game no longer stops with "Surface is not configured for presentation"** (seen on Windows with an AMD card
  and Vulkan). It now makes a new graphics device and carries on.

## 2026-12-25 · Web page: less memory while reading the disc

- **The page needs less memory while it reads your disc**, so it is less likely to stop on the way into the world.
  If the browser still refuses the memory, the page now says so and asks you to close other tabs.

## 2026-12-25 · Web page: the frame rate after switching tabs

- **The status line no longer shows 1000+ fps right after you switch back to a tab that was hidden**, as with
  several windows open. It now counts the frames over the time that really passed.

## 2026-12-25 · Android: a controller's d-pad

- **The d-pad some phones send without a key code is read now**, as the Switch Pro Controller's over Bluetooth.
- A bug report from an Android phone now says which controllers are connected, what they last sent, and the phone's
  model and Android version, so a button that still does nothing can be found.

## 2026-12-25 · Ray Tracing: missing shadows are back

- **With Ray Tracing and Light Shadows on, your lantern casts everyone's shadow again.** You, the people next to
  you and the things around you lost their shadows from it whenever somebody stood close by.
- **Someone standing by a torch or a lamp no longer removes the shadows it casts.** Now only the lamp itself
  casts none for its own flame.
- **Low and close things cast their shadows with Ray Tracing**: a bench on the floor beside it, a wall right up
  under its coping in the sun. (Not on a Mac yet.)
- Nothing changes with Ray Tracing off.

## 2026-12-25 · Hide the stat maximums

- **Extended > HUD > Status Windows > Stat Maximums**: turn it Off to see your stats alone on the character
  screen's Summary, without the caps after them. It is On to start with.

## 2026-12-25 · Spell sounds when zoomed out; a lighter web map

- With **Camera Distance** turned up, your own spells, buffs and footsteps, and creatures' sounds, are heard again:
  sounds are now heard from no farther back than the game's own camera.
- In a browser short of memory, the map behind the game draws only the ground round you, so the tab is less likely
  to run out. Opening the map draws the rest as before.

## 2026-12-25 · The Switch Pro Controller on Windows

- A Nintendo Switch Pro Controller plugged into a Windows PC no longer presses
  buttons by itself in the Windows program: its buttons, d-pad and sticks now
  reach the game as they are pressed, also in a window behind another. It does
  not vibrate yet.

## 2026-12-25 · The Kerplunk Outpost coach is on the map

- The map now shows the coach marker at Kerplunk Outpost, with the routes to
  Grobb and Dark Solace ending at the coachman.

## 2026-12-25 · Macros of up to five lines

- **New: write a macro of up to five lines.** It does its lines in order, once,
  then ends. Type **/macro** and tap a direction to write one there. Or open the
  quick chat (Z, or L2 on a controller), hold a direction, and choose Edit
  Action, then Macro. Tap that direction to use it, or choose Put on Spell Bar
  in the macro window to give it an empty gem, in either interface. A controller
  gets the on-screen keyboard, even if you typed something before. The server
  saves it with your character.
- **Name it** in the macro window. Rename or change it there later, and its gem on
  your bars changes too.
- **Pick its icon** in the macro window: ten spell and ability pictures, or a red,
  green or blue square. With none picked, the gem shows the macro's name.
- **/cast a1** casts the first gem on your first spell bar. The bars are a, b, c
  and d: ten gems each in the PC interface (a is the bottom row), five each on
  the Controller's. **/cast u1** uses utility slot 1 (u5 to u8 are the second
  item bar) and **/cast w1** takes up weapon set 1 (w5 is bare hands). /cast 7
  and /cast Minor Healing work too, and so does typing /cast in chat.
- **/wait 2** waits two seconds (1 to 30).
- A macro can use /cast twice, with a /wait between the two. /target, /assist and
  /follow need no wait.
- A macro can send one chat message, whichever channel it goes to.
- Macros can also use /target, /assist, /raidassist, /follow, chat (/g, /t, /rsay
  and the rest), group and raid invites, ready checks and /roll. **/assist Bob**
  targets Bob, then takes Bob's target.
- A macro that targets waits for the target. If there is none, it stops, so it
  never casts on the one you had before.
- One press is one run. Only one macro runs at a time, and holding or mashing the
  button does not repeat it: let go for a second first, or three seconds for a
  macro that both targets and casts. A button macro from the Macros page
  cannot start one, and these cannot start a button macro.
- **/macro stop** ends one that is running. The Macros page in Options, which
  presses buttons for you, is unchanged.

## 2026-12-25 · Fewer stops, and clearer words when one happens

- On a Steam Deck, or anywhere the Windows version runs through Proton or
  Wine, the game no longer switches to DirectX 12, which stopped it at every
  start with a graphics error. If yours stopped that way, just start it again.
- A graphics start that fails no longer sticks: the next start tries another
  graphics system.
- In a browser, a page whose graphics stop for a moment recovers more often
  instead of ending: with WebGL2 it no longer waits for graphics the browser
  never took away, moves to a fresh canvas when the browser does not give them
  back, gets over a single repeat right after, and no longer piles up memory
  while it waits.
- In a browser, long sessions use much less graphics memory, so "out of
  graphics memory" stops should be rarer.
- In a browser, if the disc image can no longer be read (moved, changed, or on
  a drive that went away), a file on it is cut short, or the browser will not
  give the game more memory, the message now says so and what to do.
- In a browser, picking a file that is not a disc image (a zip not yet
  unpacked, say) now says what to choose instead of a technical error.
- In a browser, an add-on's own error no longer shows up as a problem with the
  game.
- On an iPhone or Mac in Lockdown Mode, the page now says that it turns off
  something the game needs (turn it off for this site), not a code error.

## 2026-12-25 · A mail icon

- While you have mail, a red envelope shows at the bottom right of the screen:
  a gram you have not read, or one with items or tunar still on it for you to
  take. It goes away once you have read and taken them. It keeps clear of the
  chat box, the bars and a phone's touch buttons, and /hud moves and resizes it.
  It is there on servers that support it.

## 2026-12-25 · The map shows one plane at a time

- In the Secret Zones, the map and the minimap now show only the plane you are
  on: the Plane of Disease (Last Home) or the Zaoran Plateau, with its own names,
  marks and group members. A world looked at from the list of places still shows
  whole.

## 2026-12-24 · Crafting in the auction search

- The auction search's Equip Type list has CRAFTING, just under NONE: it finds
  the tradeskill gems up for auction, whichever class is picked. It is there on
  servers that support it.

## 2026-12-24 · A warning for a cut-short disc image

- In a browser, picking a disc image that was cut short (a dump or a copy that
  stopped early) now says so, with its size and the full one. It plays on, but
  parts of the game will not load: dump or copy the disc again.

## 2026-12-23 · No more flickering decorations

- The Christmas tree's ribbon, lights and ornaments, and other decorations, no
  longer flicker in and out of what they hang on as the camera moves.
- Around Freeport, and other places far out on the map, the whole picture also
  trembled slightly with every movement of the camera. It moves smoothly now,
  textures and name plates included.

## 2026-12-23 · Sign-in: another account's name clears the saved password

- Typing a different account name on the login page now empties the password box.
  The saved password belonged to the first account, and was sent with the new
  name until the server answered "Too many failed logins". A password you typed
  yourself stays, and typing the saved name again brings its password back.
- Log In with an empty password box asks for the password instead of trying.

## 2026-12-23 · Very wide windows no longer crash

- A window wider than 8192 pixels, spread over several monitors, stopped the
  game. It now draws at the window's size where the graphics card can.

## 2026-12-23 · Sign-in: typing over a saved password, and why a login failed

- The password box opens empty. A saved password could not be seen under its
  stars, and typing added to it, so the login failed with the right password
  typed. Finishing with nothing typed keeps the saved one. This mostly hit
  second and later windows, which keep their own saved sign-in.
- A refused sign-in shows the server's reason when it gives one.

## 2026-12-22 · The guild and buddy lists sort

- The Who list and the guild list now open sorted by name every time; Update in
  the Who list keeps the column you chose.
- The guild list sorts the way the Who list does on your server: left and right
  (or L1 and R1) move the sort to the column before or after, with arrows marking
  it, and a click on a heading sorts by it.
- The buddy list opens sorted by name and sorts the same way, in a scrolling
  frame like the Who list's.

## 2026-12-22 · A refused sign-in says why, and small fixes

- When the login server refuses a sign-in you now see its reason, not "lost
  connection".
- Windows: a window behind others no longer acts as if a controller were plugged
  in when none is.
- A group member not yet placed, or left out of the group's update, no longer
  shows on the map or compass at a wrong spot.

## 2026-12-22 · Our server has a new address

- The eqoaclassic servers moved to a faster machine. Nothing to change if you
  connect to **eqoaclassic.com**. If your server is named by its number, it is
  now 217.77.4.245, and **Forgot Password** opens our password page for it.

## 2026-12-22 · Quitting no longer reports a crash

- On some Windows graphics cards, closing the game could end in a crash report,
  and the next start then switched to DirectX 12. Quitting now just quits.

## 2026-12-22 · Servers can limit automation

- **A server can now limit what the game does for you by itself.** Heirloom does
  not, and nothing changes there. Where it is limited, Auto Cast works for buffs
  on yourself, buffs on your pet and Alchemist potions. Attacks, heals, group
  spells and pet summons are cast by hand.
- A macro's Press To Toggle and Frequency are off there too. Macros still press
  several buttons at once while you hold them.
- Auto Target, Auto Loot, the DPS meter, quest helper, buff window and extra bars
  are not affected. Your own settings are kept for servers without limits.
- If a disability makes you need one of these, ask a GM: they can turn it back on
  for your account.

## 2026-12-22 · Minor Shielding on Auto Cast

- **Minor Shielding** and **Woodskin** on Auto Cast are cast again as they run
  out. The word "health" in their text made the game take them for heals, so
  they waited until you were below half health. If you already have them on
  Auto Cast, you do not need to change anything.
- **Regenerative Aura**, **Celebration of Health**, **Marr's Blessing**,
  **Hydrate** and **Zoomies** had the same problem. For these, turn Auto Cast
  off and on again once.
- **Pacts, covenants and Sacrifice** can no longer be set to Auto Cast. You pay
  for them with your own health, and an auto cast on yourself could kill you.
  Casting them yourself, by a press or with Mouseover Casting, works as before,
  and Mouseover Casting now sends covenants to your friend too.
- The mermaid's **water pets** on Auto Cast are summoned when you have no pet,
  no longer when you are hurt.

## 2026-12-22 · A crash in the bug report form fixed

- Pressing **Down** right after **F3**, while the form was still reading your
  inbox and its list of topics was not drawn yet, could stop the game. The press
  now counts: the list appears with the next topic selected.

## 2026-12-22 · Night Breath on Auto Cast

- **Night Breath and Enshrouding Breath** can now be set to Auto Cast as buffs.
  The game took "Breath" in a name for a water-breathing spell. Frost Breath,
  Stolen Breath and others like them now go on Auto Cast as attacks.

## 2026-12-22 · Tab and R1 pass over every familiar

- **Tab and R1 no longer pick your Thexian Bonewing, Mini Metal Moogie or
  Champion's Wisp** while you look for a creature to fight, just as they already
  passed over Healbot. You can still click a familiar to target it.

## 2026-12-22 · We moved to a new server: please restart now

- EQOA Classic runs on a **new, faster server**. If you were already playing
  when we moved, you are still connected through the old one, which **shuts
  down today**. Restart the game (or reload the page) and log back in, and you
  are on the new one.
- Your characters, items and settings are all there. Nothing was reset by the
  move.
- **PS2 and PCSX2 players who start with EQOABOOT.ELF**: download it again from
  eqoaclassic.com/ps2. Old copies stop working when the old server shuts down.

## 2026-12-21 · Each character keeps its own settings

- Every character now has **its own settings**: the PC or Controller interface,
  the Options and Extended pages, the HUD layout and the windows. Changing them
  on one character no longer changes them on your others.
- This fixes the **PC interface coming back** after you chose the Controller:
  with two windows on one account, the other window's save put it back.
- Nothing is lost: the first time you play each character, it starts with the
  settings you have now. A new character starts with those of the one you last
  played in that window.
- Keys, buttons and macros are still shared by every character.

## 2026-12-21 · Tab and R1 take your own floor first

- **Tab** (**R1** on the pad) now goes to creatures on your own level first,
  in front of you and then nearest, before any on a floor above or below. It
  used to take one through the floor when it was closer to the middle of the
  view, most of all with the camera tilted down.
- Those above or below you are still in the cycle, after the ones on your
  level. This is so in both the PC and the Controller interface.

## 2026-12-21 · Dirge of Succor on Auto Cast

- The bard's group song **Dirge of Succor** can now be set to Auto Cast as a
  buff. Before this, any spell with "Succor" in its name was treated as an
  evacuation spell, so the song could not be set to auto.

## 2026-12-21 · Far-off combat sounds in a crowd

- With **NPC/PC Display** above 24, the sounds of other players' combat arts
  (strikes, kicks, backstabs, arrows) are now heard only from the 24 nearest,
  as a PS2 hears them. Some of these sounds carry 150 to 250 units, so in
  a busy town you heard every fight at a training ground across the city.
  Their visuals still show. At 24 or fewer, nothing changes.

## 2026-12-20 · Four optional PC mouse cursors

- In PC mode, open **Options → Extended → HUD → Mouse**. Select **Qeynos Crest**,
  **Faydark Leaf**, **Neriak Fang** or **Menu Arrow** to try it immediately.
  Menu Arrow points the blue menu marker up and left, with the click at its tip.
- **Cursor Size** adjusts all four designs from 16 to 64 pixels and starts at 20.
  Choose **Save Changes** to keep your settings. **System** keeps your usual
  pointer and size and stays the default.

## 2026-12-20 · New versions wait for you

- The web page no longer reloads into a new version while you play. A short
  line says a new version is ready; Reload asks once more before it leaves
  the game, What's new shows the notes, Later puts it away. Before you start
  playing, the page still loads the new version by itself.

## 2026-12-20 · Deftness in Auto Cast

- Auto Cast: a buff whose words say "Raises" (the shaman's Deftness) is no
  longer taken for a pet spell when a pet arrives as it is cast; a slot it
  turned into a pet slot goes back to a buff on its own.

## 2026-12-20 · The touch pad over the map

- On a touch screen the on-screen controller now shows over the map. It was
  hidden under the map while still taking taps, so a press could land on a
  button you could not see. Where a map button (such as Quests) sits on a
  controller button, the map button is the one shown and tapped.

## 2026-12-20 · Minor Healing in Auto Cast

- Auto Cast: Minor Healing (and any heal named "Minor") is treated as a heal,
  cast when health drops. It was read as a buff ("min" taken for minutes).

## 2026-12-20 · Mouseover casting from the bars

- Mouseover Casting: a spell you click on a bar now goes to your target. Before,
  a groupmate or pet drawn behind the bar on screen could be taken as the one
  under your mouse. Mouseover casting from your keys works as before.

## 2026-12-20 · Group target keys

- Target: group 2 to group 5 now always pick the members in the order the group
  window lists them. Before, when you were not the last in the group's roster, two
  of the keys could target the same member.

## 2026-12-20 · Name tags and health bars

- Under **Options > Extended > Accessibility > Name Tags**, choose On, Off or Auto
  for [PC], [NPC], [Pet], [Merc] and [PvP] separately. Auto follows your color
  mode or High Contrast. Your previous Name tags choice carries over to all five.
- Bar markers and High Contrast now outline health percentages so you can see
  the bar behind the numbers.

## 2026-12-20 · Darker custom colors
- Choose Berry or Teal on any Custom page under **Options > Extended > Accessibility**.
  Both follow Green in the color list.

## 2026-12-20 · Color vision and visual cues

- Open **Options > Extended > Accessibility > Color Vision** to try Protanopia,
  Deuteranopia or Tritanopia. High Contrast works on its own or with any palette.
  The original appearance stays on until you choose a change.
- Turn on written con colors, signed damage and healing, bar markers, map symbols,
  name tags, effect marks or chat tags separately. Auto follows the color mode
  and High Contrast.
- The five Custom pages let you choose a color for each part of the HUD.
  Editing a swatch selects Custom. You can switch back to a preset without
  losing your choices.

## 2026-12-20 · Separate first-person and third-person turn speeds

- In **Options > Extended > Gameplay > Camera**, you can now slow down
  first-person aiming while keeping third-person turns fast. Both sliders
  start at your previous Camera Turn Speed and go from 25% to 300%.
- These settings apply to the controller stick and keyboard. Follow and
  both orbit views use **3rd Person Turn Speed**.

## 2026-12-19 · Slower camera turns

- In **Options > Extended > Gameplay > Camera**, move **Camera Turn Speed**
  one step below the old minimum to turn at 25% speed with the stick or keyboard.
  Your current setting stays the same.

## 2026-12-19 · Group targeting

- When a selected group member leaves view and comes back, the target panel
  shows them again without another click or press of L1.

## 2026-12-19 · Clear a key in Controls

- In **Options > Controls**, highlight a **Keyboard** cell and click **Clear key**.
  You can also press Square (Q by default) before starting a rebind.
  Back out one screen and choose **Save Changes** to keep it.
- Empty keyboard cells now say **Unbound**. A dash (`-`) means the minus key is assigned.

## 2026-12-19 · A music player for the game's soundtrack

- New: **Extended > Gameplay > Music Player**. Turn it on and listen to any of
  the game's music from your own disc, by name: the title theme, every city,
  Frontiers' zones and the battle tracks.
- **Track** picks the song (left and right step through the list; while it
  plays, the new one starts at once). **Shuffle** plays them in a random order,
  and **Repeat** plays the list round (All), one song over and over (One), or
  the list once (Off).
- While it is on it plays in place of the zone's and the fight's music, at your
  Music Volume. Turn it off and the zone's music comes back.

## 2026-12-19 · A rat over a boss's head

- Bosses can't be turned into a rat any more: the Transmutive Potion still
  lands all its debuffs on them, but they keep their own shape.
- While those debuffs last, the boss shows a rat icon over its head, so you
  can tell it's been hit.

## 2026-12-19 · Counts on your item and weapon bars

- Your item quick slots now show how many of that item you carry in the
  corner: potions, rations and anything else that stacks.
- A weapon set with a bow or crossbow shows how many arrows or bolts you have
  left.
- Don't want them? Turn off **Extended > HUD > Action Bars > Bar Counts**
  (with a controller it's under **HUD > Status Windows**).

## 2026-12-19 · Android: no crash when the screen isn't ready yet

- On some Android devices (emulators especially) the game closed straight
  away at start, when the screen wasn't ready to draw yet. It now waits a
  moment and tries again instead.

## 2026-12-19 · Auto-Cast Take Turns is now an option

- Auto-cast is back to how it was: the first ready ability on your bars goes
  first, so your earlier slots keep priority.
- Want them to take turns instead? Turn on **Extended > Combat > Auto-Cast
  Take Turns**: each ready attack then fires in order of how long it has
  waited, so a quick-recasting set (Taunt, Provoke, Bait and Incite, say) no
  longer keeps a later one such as **Goad** from ever going off.

## 2026-12-18 · Every auto-cast attack takes its turn

- With several attacks or taunts on auto-cast, the ones first on your bars no
  longer hog every turn: each one that is ready now fires in turn. Before, a
  quick-recasting set (Taunt, Provoke, Bait and Incite, say) could keep a
  later one such as **Goad** from ever going off.

## 2026-12-18 · Clicking a board talks to it again

- A mouse click on a bulletin board (the **Mercenary Recruitment** board,
  Real Estate Listings, the Board of Memories) or on an NPC with a title over
  its name now talks to it. Before, the click could land on the name over it
  instead, and nothing happened.

## 2026-12-18 · Spell sets for your mercenaries

- A mercenary's spell window has a **Sets** button (**L2** on a controller,
  **Z** on the keyboard, or click it). Save your merc's ten spells as a named
  set, then load it again any time with one choice.
- Sets are kept by class: a set you save on one wizard is there for every
  wizard you hire. Up to 10 sets a class.
- Pick a set to **Load**, **Save Over** it with the spells on now,
  **Rename** or **Delete** it.
- Loading leaves a slot empty if your merc can't cast that spell yet, and
  chat says how many.
- **Unmemorize** (one spell) and **Unmemorize All** are in each spell's popup
  in the window, as in your own spell book.
- In chat (on a PS2 too): **/merc spellset list**, **save**, **load** or
  **delete** followed by a set's name, and **/merc unmem all** or
  **/merc unmem 3** for one slot.

## 2026-12-18 · /inspect answers in the tab you are looking at

- What **/inspect** lists (and why it can't) now shows in the chat tab you are
  looking at, as other typed commands' answers do; it could end up in the
  **Experience** tab.

## 2026-12-18 · Inspect a player's gear

- Target a player near you and type **/inspect**: chat lists what they are
  wearing, one item a line. Click an item's name to see it, as with any item
  link.
- It needs **Item Links** on (**Options > Extended > Chat**) and a server that
  offers it; elsewhere /inspect says so.
- A macro that presses ○ no longer turns a quick-bar slot's Auto-Cast on or
  off when it holds ○ for a second; only your own hold does.

## 2026-12-18 · Macros on any key, any frequency

- A macro's trigger can now be almost any key, letters included. If a key
  already does something on the Controls page, the macro takes it, and that
  control is left with no key until you give it one there (the page tells you
  which). Take the trigger off, or clear the macros, and the key goes back.
- Escape, Enter, F3, F11 and F12 stay as they are and can't be triggers.
- A macro's **Frequency** can be any number of frames now, not only 1 to 60:
  press ✕ (Enter) on it and type the number (0 is Off, up to 65,535).

## 2026-12-17 · Search your bank

- The bank's item page has a **Search** button under your inventory (**L2** on a
  controller). Type part of an item's name and press Enter: both your bank and
  your inventory show only the items whose names have it, capitals or not.
  It works together with the Filter button.
- To see everything again, open Search, delete the words and press Enter.
  Escape closes the box and keeps your last search.
- The button is there with **Inventory Style** set to **Bags** (**Options >
  Extended > UI > Inventory**). Searching only changes what the bank shows you.

## 2026-12-17 · Sort your bank by class

- The bank's **Sort** button now has **Class**, after Type. Items for a single
  class come first, class by class, then items several classes can use, then
  everything else. Within each group, gear goes from head to feet, as with Type.
- The button is there with **Inventory Style** set to **Bags** (**Options >
  Extended > UI > Inventory**). Sorting only changes how the bank is shown to you.

## 2026-12-17 · Hold to Scroll

- **Extended > HUD > Action Bars > Hold to Scroll** (off by default): with a
  controller, hold a direction to keep moving along the ability bar. The first
  step is at once; after half a second it keeps going until you let go or press
  something else. Off, it's one step for each press, as in the original game.

## 2026-12-17 · Browser graphics recovery

- When the browser briefly loses its graphics, the game carries on again. Since
  today's earlier update, the browser version could stop with an error instead.
- In browsers that use WebGL2, the land and buildings now come back as well.
  Until now, only the sky and your character did.

## 2026-12-17 · Improved Water in Mayfly Glade

- With Improved Water on, the river in Mayfly Glade no longer has a
  sharp-edged patch of the original water running across it.

## 2026-12-17 · Chat punctuation

- You can now type and paste symbols like `$`, `<`, `>`, `[`, `]` and `&` in chat.
  The chat font stays the same. The vertical bar (`|`) is reserved for formatting.

## 2026-12-17 · No more freeze when entering the world

- With a texture pack on, the game could freeze for two to five seconds just as
  you entered the world. It was unpacking the pack's HUD pictures one by one,
  and then doing it all again for the map. They now go straight to the graphics
  card, once.
- The map and the HUD share their pictures, with or without a pack, which saves
  graphics memory and shortens the start on slower computers and in the browser.

## 2026-12-17 · Footprints in sand and snow

- **Extended > Graphics > Characters > Footprints** (off by default): you, other
  players and two-legged creatures near you leave footprints when walking on
  sand or snow. They fade away after half a minute.
- Only the picture changes: nothing about how you move, and other players don't
  see yours unless they turn it on too.

## 2026-12-17 · Gear wear and repair prices

- Your gear's condition now stays current from the moment you enter the world,
  in the inventory and in a blacksmith's repair prices. It used to keep up only
  after your first visit to a blacksmith in a session.

## 2026-12-16 · Targeting, groups and fights

- **Auto Target** picks a creature fighting your group member or pet even when
  only the other player is told of the hits.
- A fallen group member stays selected for resurrection while attackers hit
  you, and a selected group member who moves out of view stays selected.
- After you accept the invitation to rejoin your group, your groupmates' health
  bars show even when everyone is standing still.
- Your character stops swinging when its target dies or disappears, with the
  attack button held too. The corpse stays selected for looting.

## 2026-12-16 · Keys, chat and touch

- A movement key no longer sticks when the system reports its release under
  another name.
- In Quick Chat you can let go of the key that opened the menu while you hold an
  arrow to edit its shortcut.
- Holding a scroll key at the end of the chat history rings the bell once, not
  over and over.
- On a touch screen, the map's own buttons (Quests and the others) work where a
  virtual controller button lies under them.

## 2026-12-16 · Goldfeather Eyrie and the Mac's first start

- Taking the coach to Goldfeather Eyrie after visiting the Warrens lands you on
  the ice at the stable instead of dropping you through it.
- On a Mac, choosing the disc at the first start comes before the game's window
  opens, where it used to crash.

## 2026-12-16 · Port spots on the map

- The map and the minimap now mark where **wizard and druid ports** land: a blue
  **W** for wizards, a green **D** for druids, and **WD** where both can port.
  Point at one (or tap it) to see the spells that go there and their levels.
- Freeport and Highpass Hold, where the port lands beside the coach, say it on
  the coach's own card.
- **Map Markers** hides them along with the camps and coaches.

## 2026-12-16 · Hats and helms on pixies and fairies

- In pixie and fairy forms, hats and helms now sit down on your head, not on top
  of your hair.

## 2026-12-16 · Power drains are not attacks

- With **Attack With Abilities** on, the necromancer's power path (Power Gale,
  Power Squall and the rest) and Soul Tap no longer start your auto-attack.
  Spells that also take health, such as Siphon Life, still do. An ability you
  set to auto-cast as an attack still starts it, as before.

## 2026-12-16 · Damage shields are not attacks

- With **Attack With Abilities** on, casting a damage shield on a friend or a
  friend's pet (the magician's Chilly, Icy, Freezing, Frigid and Glacial Aura,
  and the Thistlecoat + line) no longer starts your auto-attack on them. A right
  click on one of these in the spell bar now makes it an auto buff.

## 2026-12-16 · Sun Shadows on Radeon

- Fixed a crash on some AMD Radeon graphics cards when turning on Sun Shadows
  with Traced Light enabled or entering the world with both already on.

## 2026-12-16 · Freecam goes twice as far

- **Freecam** (F2 or /freecam) now flies the camera up to **56 away from your
  character**, twice as far as before: high enough to look down on Freeport's
  walls from about 20 bodies over them. It still never goes through a wall, a
  floor or a roof, your character can still be attacked while the camera is
  away, and dying, zoning or being moved away still ends it.
- The camera now stops dead when you let go. It used to creep on as if on ice.

## 2026-12-16 · Hats on animal forms

- A Santa Hat now sits on your head in wolf, bear, lion, lioness, leopard,
  panther, rat and feral gator forms. It used to float above it.

## 2026-12-16 · Heirloom Christmas event

- The named king has a new surprise

## 2026-12-16 · Graphics driver resets on Windows

- When Windows resets the graphics driver while the game is loading something
  with DirectX 12, the game now starts its graphics again and goes on. It used
  to close.

## 2026-12-16 · Web page in older browsers

- The web page starts again in older versions of Chrome and Edge (before 121),
  where it stopped with an error right after reading the disc. It draws with
  WebGL2 there; updating the browser makes it faster.

## 2026-12-16 · Weapons at character select

- Weapons that come with the server, such as the Rimetalons, now show at
  character select. They used to show as a question mark.

## 2026-12-16 · Jal'Raeth robes and dyes

- The Jal'Raeth knight's own metal shoulders no longer poke out through a robe
  or over chest armor.
- The cloth hanging below a Jal'Raeth now takes the color of its robe, or of its
  leggings when it wears no robe, so a dye colors it too. Undyed white pieces
  leave the cloth as it was.

## 2026-12-15 · Skeletons in robes

- A skeleton's robe now keeps swinging with its steps when the camera is
  farther away. It used to freeze, and the legs walked through it.

## 2026-12-15 · Blood count for vampires

- If you have Feed, a blood icon now sits first in your buffs with the number
  of Units of Blood you are carrying. It goes up as you feed, down as you spend
  it, and shows 0 when you run out.
- It is on by default. To hide it, turn off Options > Extended > HUD >
  Status Windows > Blood Count. It needs the Buff Window on.

## 2026-12-15 · Pet window and the group

- With Controller settings, a pet window you've moved stays where you put it
  when you join or leave a group. It no longer gets pushed down by the group
  window. If you placed it while in a group, it may sit a little higher now:
  move it once more and it stays. A pet window you haven't moved still goes
  under the group, unless you've moved the group window away from it.

## 2026-12-15 · Item comparison in your inventory

- In the inventory's Bags view, comparing a piece of gear with many stats no
  longer covers the item's name. As at the bank, the item keeps its top lines
  and the stats that change come first.
- When a comparison is too long to show in full, in your inventory or at the
  bank, its last line says how many stats were left out.

## 2026-12-15 · Focus mana, point popups and mercenary stats

- The Focus Target bar shows its mana under its health when your focus is in
  your group or raid, so you can keep an eye on one caster. It follows the
  Power Bars setting.
- New: Options > Extended > HUD > Status Windows > Point Popups. Turn it off
  and a new training point or class mastery point is a line in your chat
  instead of a window to close. It's on by default.
- The mercenary menu has a Stats page: health, power, armor, stats and resists
  of a mercenary that is out, on servers that send them.

## 2026-12-15 · Mail: attaching from a full pack

- The Attach list in Compose Mail no longer runs off the screen when you carry
  a lot. It shows ten items at a time and scrolls: use the mouse wheel or up
  and down, or left and right to jump a page. A count such as 25/93 shows where
  you are in the list.

## 2026-12-15 · Minimap in town

- The minimap stays zoomed in the whole time you're in a town, indoors and out.
  It no longer jumps out to the wide view as you walk between buildings or
  close a window. It goes back to the wide view once you leave town.

## 2026-12-15 · Windows graphics crash: DirectX 12 after it

- On Windows with Vulkan, the crash "Trying to destroy a
  SwapchainAcquireSemaphore that is still in use by a SurfaceTexture" could
  still happen, for some players again and again. If it happens once, the game
  now starts on DirectX 12 from then on, where it does not occur. Ray Tracing
  needs Vulkan: turning it on again in Options tries Vulkan once more.

## 2026-12-15 · Item comparison at the bank

- At the bank's Bags page, comparing a piece of gear with many stats no longer
  covers the item's name and stats. The item keeps its top lines, and the
  comparison shows the stats that change first, as many as fit.

## 2026-12-15 · Browser play on iPhone and iPad

- In the browser, the game no longer stops on an iPhone or iPad when the camera
  tries to take the mouse. Those browsers can't lock the pointer, so the camera
  turns by dragging instead.

## 2026-12-14 · Mythic Lord Nagafen's Cinder Brand

- On Heirloom, a flame now points to the player carrying Cinder Brand.
  If you see the countdown, move away from the raid before it ends.
  Step out of the fire pool when it lands.

## 2026-12-14 · Rime Mark in Icetomb

- On Heirloom, a snowflake points to each player marked by the Named King.
  If you're marked, move away from the raid before the countdown ends.
  When the ice pool lands, step out of it.

## 2026-12-14 · Buff tooltips

- Hovering over a buff now shows its full name, time and controls even when
  you move the bar to the bottom of the screen. This also fixes clipped
  effect tooltips on group members and your target.

## 2026-12-14 · Independent map tooltip

- In both PC and Controller mode, use `/hud` to move, resize or pin **Map Tooltip**
  separately from **Quick Bars**. Moving the bars leaves the tooltip in place.
  Until you place the tooltip, it appears beside the minimap.

## 2026-12-14 · Graphics presets, terrain, rain and material detail

- In Extended > Graphics, Low leaves all four new effects off. Medium adds
  Terrain Blending and Wet Surfaces. High also enables Material Detail.
  Ultra adds Procedural Grass.
- Your saved settings stay in place. Reapply a preset for its new values or
  adjust individual options. Changing a preset option shows Custom.
- In World, Terrain Blending softens transitions between ground textures.
  Wet Surfaces darkens the ground in rain and adds a sheen that fades as it dries.
- In Lighting & Shadows, Material Detail uses Dynamic Lighting and your
  local textures to bring out surface detail and highlights.
- In Foliage, Procedural Grass adds swaying blades on grassy ground.
  Keep Foliage Shown above zero to see them.

## 2026-12-14 · Walk Through Players

- You can walk through players on your Ignore List even if you typed their names with different capitalization.
- To walk through everyone, turn on **Walk Through Players** under Extended > Gameplay > Movement & Travel. It starts off.
- In Heroic Raids you can always walk through other players. Your usual setting applies again when you leave.

## 2026-12-14 · Auto-Cast for Alchemist potions

- Turn on **Auto-Cast** for a potion recipe by right-clicking its quick-bar slot, long-pressing on touch, holding **○** or **E** for a second, or typing **/autocast** followed by the slot number.
- You'll make another batch when the spell is ready and you have enough power and room. Brewing pauses when the stack fills and resumes when there's space. It leaves your target selected and never drinks or throws the potions.
- If **/autocast** lists an old recipe as a buff, toggle that slot off and on once to switch it to potion making.

## 2026-12-14 · Move and resize the Controller interface

- Type **/hud** or turn on **Move HUD**. Press **L3** to toggle the cursor, move it with the left stick and hold **X** to drag a panel or its corner. Mouse and touch work too. Choose **Lock** when done.
- Resize visible HUD pieces from 50% to 200%, including the quick bars, chat, target details and raid prompts. Use **Pin** to keep a piece in place. The map tooltip stays beside the minimap.
- Open Inventory, the Spell Book or an item comparison while editing to move and resize it. Controller windows fit their contents so you can still see your selection. PC and Controller keep separate layouts.

## 2026-12-14 · Search the Extended options

- **New: Extended > Search...** (the last row of Extended's first menu). Type a few words, like "shadows" or "map", and you get every setting whose name, page or folder has them. Pick one and its page opens with that setting selected. Works with a keyboard, a controller's on-screen keyboard, or touch.

## 2026-12-14 · HD Map

- **New option: Extended > Map & Quests > Map > HD Map** (off by default). It draws the map's zone pictures at twice the detail, so the map stays sharp on large and tall screens and when zoomed in. The first time you open the map with it on, the zones are drawn again in HD and kept for next time. It uses more graphics memory, so leave it off on phones and older computers.

## 2026-12-14 · Clicks land on the creature you click

- **Clicking right on a creature's body now targets it**: its head, torso, arms and legs as they are drawn and animated. Before, a click on an arm or the edge of a body could miss, or pick a bigger creature standing beside it.

## 2026-12-13 · The whole map sharp on big screens

- On a large or wide screen, the edges of the map stayed grainy when zoomed in. It now keeps a sharp picture for every part on screen.

## 2026-12-13 · The Named King's sacrifices

- Target the King in Icetomb to see how many sacrifices he has absorbed. The gold number on the Sacrifice icon stays visible even with Debuff Icons and Buff Timers off.

## 2026-12-13 · The map stays sharp on wide screens

- **The map no longer flickers between sharp and grainy on wide screens**, and no longer causes pauses of about a second while it's open. On a wide window it kept throwing away detailed pieces still on screen and redrawing them; it now keeps every piece you can see.

## 2026-12-13 · No more clicks on creatures right under the camera

- **A creature right below or beside the camera, out of view, no longer catches your clicks.** Its clickable reach could stretch across the whole screen; it's now limited to a sensible size around creatures you can actually see.

## 2026-12-13 · The quest tracker always shows your quest

- **The quest tracker no longer shows only "+1 more"** when your quest has more lines than fit. It now shows as much of the quest as fits.

## 2026-12-13 · Repair All shows its button

- **The blacksmith's Repair All bar now shows the square button to press** instead of the letters "|s" in front of it.

## 2026-12-13 · Clicks no longer pick players off screen

- **Clicking a creature no longer sometimes picks a player who isn't on your screen.** A creature's clickable area now only counts where the creature actually stands and at its own size, so a click on Bruce Buffer gets Bruce Buffer. Bug reports also now always name the creature a click picked, wherever it was. A creature that has just left no longer leaves a clickable spot behind where it stood.

## 2026-12-13 · Clicks no longer pick creatures far away

- **Clicking a creature no longer sometimes targets a different creature far away** (a click on a treant picking a shriek in the distance, or a right click showing another creature's loot). A distant creature the game hadn't fully animated yet could catch clicks from almost anywhere on screen; it no longer does, so the creature under your pointer gets the click.

## 2026-12-13 · Bug reports say what your last click hit

- **A bug report now includes what your last click on a creature picked, and why the creatures near the pointer were or weren't picked.** If clicking a creature doesn't work, click it once, then file a bug report straight away: it helps track down the cause. Nothing else changes.

## 2026-12-13 · Big creatures clickable all over, close up too

- **A big creature (a treant, say) can now be clicked anywhere on its body, even close up, and a dead one anywhere on its corpse.** The last two updates still failed when the camera was near a large body, or over a large corpse lying lengthways: then only its head took the click. Clicks now meet the body itself in the world, however close the camera is.

## 2026-12-13 · Clicking a big creature works with others around it

- **Clicking a big creature's body now picks it even when other creatures, mercs or pets stand behind it.** With the last update, anyone standing behind a big creature could still take a click aimed at its body. Now the creature nearest to you under the pointer is the one picked. The clickable area also reaches a little further out on big bodies, to cover leaves, horns and limbs beyond the skeleton (a treant's crown, for one).

## 2026-12-13 · Big creatures can be clicked anywhere on their body

- **A left or right click now hits anywhere on a creature's body**, not only a narrow upright strip from its feet to its name. Large and long creatures (drakes, giants, horses and the like) had only a small clickable part, often around the ring at their feet, and it could take several clicks to find it. When a small creature stands in front of a big one, clicking on the small one still picks it.

## 2026-12-13 · Enduring Energize can be an auto buff

- **The Enduring Energize combat art can now be set to Auto-Cast**, kept up on your pet like the necromancers' pet buffs. Its description says it "heals" the pet over time, and the game read that as a pet heal (which it doesn't auto-cast) rather than as part of a buff. No other spell's auto-cast kind changed.

## 2026-12-13 · No more freezes when a crowd comes into view with a texture pack

- **With a texture pack on, a crowd coming into view no longer freezes the game for a second or more.** Dyed, tinted and trimmed armour is made from the pack's textures by recolouring them, and the game made every such piece in sight in the same frame, at the pack's full size: in a busy camp that could be 20 to 40 large textures at once, over 200 MB in one frame, and with several windows open the frame rate fell to single figures. Now each piece shows the game's own texture first and turns into the pack's a moment later, a few a frame, within the same allowance the pack's other textures already keep to. The glow of an aura on armour trim waits the same way.
- Without a texture pack nothing changes.

## 2026-12-13 · The page keeps going when a tablet's graphics reset

- **The web page no longer stops with "wgpu error: Validation failure."** When a browser's graphics reset under the game (seen on an iPad), the browser could refuse a call just as it happened, and the page stopped with a crash report. Now that is handled like any other graphics reset: the graphics are made again and the game goes on.

## 2026-12-12 · Damage shields cast on a target can be auto buffs

- **Bladecoat + can now be set to Auto-Cast as a buff.** A damage shield cast on someone ("damages those who strike you") was read as an attack because of its damage, so it couldn't be made an auto buff. Now it is kept up like your other buffs. The level 60 epic's Shield of 1000 Needles is read the same way. No other spell's auto-cast kind changed.

## 2026-12-12 · No crash report on closing the game (Windows)

- **Closing the game on Windows no longer reports a crash.** Since the last build, quitting could leave a "threads should not terminate unexpectedly" crash report behind, offered again at the next start. Nothing was lost in play: it happened only as the game was already closing. It came from the new helper cores that pose characters in crowds, which Windows stops before the game has finished closing; the game no longer waits for them then.

## 2026-12-12 · More of your processor at work in crowds

- **Crowded places draw more frames a second on Windows, Mac and Linux.** Each frame, every character and creature near you is posed: its skeleton set to where its animation is at that moment. The game did that on one core of your processor. Now up to four cores share that work. On a test laptop at Freeport's docks it took about 40% off that part of the frame and about a tenth off the whole frame.
- Nothing looks or moves differently: each pose is worked out exactly as before, just on another core, and everything around it still happens in the same order.
- In a browser and on Android the game keeps to one core, as before.

## 2026-12-12 · Faster in crowded towns

- **Busy places like Freeport's docks draw more frames a second.** Every creature near you is set on the ground each frame. That check had been testing each one against every other character and every piece of ground in the area. Now it first skips the ones that are clearly too far away to touch. On a test laptop this took about a third off that work and roughly a tenth off each frame in a crowd.
- Nothing looks or moves differently: everything the check skips is something it would have passed over anyway.
- The game also stopped looking for a 2002 disc file on every frame when you play with Frontiers art.

## 2026-12-12 · Combat Text: Split Rows

- **New option: Extended > Combat > Damage Numbers > Combat Text.** Classic is the game's numbers, floating over whoever was hit. **Split Rows** puts them in two rows beside your character instead: on the left, the damage and heals you do to others; on the right, the damage and heals that land on you, your own heals on yourself included.
- In Split Rows each new number starts at the bottom of its row and pushes the older ones up, so none cover each other, and up to 40 can show at once (Classic shows 32). The rows stay put when you turn the camera, in first person too, and keep your Number Colors and Number Sizes.
- **Move the rows with Move HUD** (`/hud`): they show up as "Your Hits" and "Hits on You", and can be dragged and resized like any other piece.

## 2026-12-12 · Icetomb: the Frost Breath is outlined in red

- **In the Icetomb raid, the Named King's Frost Breath now has a red outline on the ground,** like Cinder Brand's, so the area it will hit is easy to see.

## 2026-12-11 · Downloads for Windows, Linux and Android are back

- **The Windows, Linux and Android downloads went missing this afternoon.** They are back, and a game that could not update will now.

## 2026-12-11 · Repair All at the blacksmith

- The blacksmith's **Repair All** button shows the total in tunar and repairs every repairable item you wear or carry. Click or tap it, or press Square.

## 2026-12-11 · Auto-cast takes Boot and other attacks

- **The warrior's Boot can be set to auto-cast.** So can Punt and the Flurries (Flowing, Pulsing and Staccato) and Pandemonium, which auto-cast couldn't tell were attacks.
- **Rend, Slash and the Glorious taunts (Taunt, Provoke, Bait, Goad, Incite) are now used as attacks.** Auto-cast took them for buffs or heals. If one of yours was already on auto-cast, turn it off and on again.

## 2026-12-11 · DPS Meter Lines works with quests tracked

- **The DPS meter shows the number of rows you pick in DPS Meter Lines.** With quests on your screen it was held to about three rows, whatever the option said. Now a number you pick comes first, and the quest tracker uses the space above it. The meter's usual place holds 9 to 11 rows; for 15 or more, drag the meter somewhere with more room with Move HUD.
- Left at All, the meter now takes whatever space your tracked quests aren't using.

## 2026-12-11 · Improved Water at Spider Mine

- Improved Water now covers the gently sloped part of the Spider Mine river, closing the sharp seam in its reflections.

## 2026-12-11 · Android: a crash when the graphics restart

- **Android: the game no longer closes when the phone resets its graphics.** It tried to draw on the screen a second time before letting go of the first, which Android refuses, and the game stopped. This was the crash report ending in NATIVE_WINDOW_IN_USE.

## 2026-12-10 · Icetomb raid warnings

- The Red Queen's calls appear above the action, including when chat is hidden. Rime pools and the Named King's final Frost Breath show their outlines on the floor.
- The full encounter is offered through Test Heroic Raids on Heirloom after the matching server update.

## 2026-12-10 · The macro (quick chat) editor opens in the PC interface

- **Holding a direction on the quick-chat menu (Z) opens its editor again in the PC interface**, where you rename a choice, change its line or put it on a spell bar. If you had resized or pinned the Quick Chat window, the editor opened outside the window, so all you saw was a scroll bar. The Quick Chat window now always grows to show its branch menus and the editor, and keeps where you put it, its zoom and its pin; it no longer has a resize grip, as it sizes itself.

## 2026-12-10 · Max Brightness and Saturation

- **Two new picture settings under Options > Extended > Graphics > Display, below Brightness.**
  - **Max Brightness** (50 to 100%, a point at a time) sets how bright the world's white gets, as a share of your display's own white. Turn it down if bright skies, snow or sand are too glaring, on an HDR monitor especially. The game draws a standard (non-HDR) picture, so it can't name a brightness in nits: on an HDR display, Windows' "SDR content brightness" is the 100%, and this dims from there.
  - **Saturation** (0 to 200%, a point at a time) makes the world's colours stronger or softer: 100% is the game's colours, 0% is black and white, 200% twice as vivid.
- Both work with Brightness, Edge Smoothing and Glow, and change only the world: the HUD, windows and names keep their colours. At 100% each changes nothing, and costs nothing.

## 2026-12-10 · Were forms are drawn without armour, as on live

- **A player in a were form no longer has their armour stretched over the animal's body.** On live, were forms showed no armour; here pieces of chest, legs, robes and helms were pulled over the werewolf, the lion, the bear and the others, and looked awkward. Every were form (Werewolf Form and Wolfwere, Ratwere, Lionwere and Lionesswere, Bearwere, Gatorwere, and the feral, dire, sabretooth and primordial forms) is now drawn in its own hide: no armour, robe, helm, cape or armour glow. What you hold is unchanged, and your armour comes back the moment the form ends.
- A lizardman in their own body still wears their armour, even though the primordial gator form uses the same body.

## 2026-12-10 · Helms fit a gnoll's neck

- **A helm on a gnoll now sits over its neck instead of sinking into it.** The gnoll's thick neck and mane came out through the back and sides of every helm, and a chain helm's mail hung inside the neck. Helms on gnolls are now a little wider and deeper and sit slightly higher and further back, so the neck is inside each helm and the chain helm's mail lies on it. Other races' helms are unchanged.

## 2026-12-10 · Move the Target Details card in the Controller interface

- **Move HUD now moves the Target Details card in the Controller interface too** (the card that opens when you target yourself or a player and press Square). Turn on Move HUD (Extended > HUD Layout), target someone, and drag the card where you want it; it stays there. The card shows while Move HUD is on, so you don't have to hold Square while you drag it. It keeps its size, as before. The PC interface already worked this way.

## 2026-12-10 · The inventory's resist preview matches your character sheet

- **An item's resists now preview the figure your character sheet will show once you wear it.** Since the server began sending resists the way the sheet adds them up, the inventory's "now -> worn" line added the item to a raw base and showed nonsense such as a +10 fire resist helm reading -30. It now starts from the sheet's own figure and adds what the item changes, including the share of resist an item's Wisdom gives (a seventh of it), so the same helm reads 7 -> 17. Merchants' and the blacksmith's previews say the same. Other stats are unchanged.

## 2026-12-10 · Weres & Vampires quest filter

- **The map's Quests list has a new filter, Weres & Vampires**: the quests of the wolf, bear, rat, lion and gator were lines, the werehunters' and the vampires', and the quests that lead to them.
- On a quest's card, a quest of one of those lines now says so, for example *Starts the ratwere line* on its first quest and *Part of the ratwere line* on the rest, whichever filter is on. (This needs the server's update too; until then the filter shows every quest.)
## 2026-12-10 · No more yellow lines along edges under the torches

- **Fixed: since today's soft lamp shadows, thin yellow or orange lines could show along the edges of steps, ledges, slabs and pillars,** often as a dashed line across a dark floor (Icetomb's raid arena, with its fires below the floor, showed them everywhere). This only happened with Traced Light on and Light Shadows traced. Where a surface no torch could reach met a surface facing a torch, the pixels along the edge took the torch's full light, straight through the rock.
- Those edges now trace their own shadow, as they did before the soft shadows came in, so the lines are gone. Everything else looks the same: the soft lamp shadows are unchanged in Guk and Freeport.

## 2026-12-10 · The Icetomb arena has its own music

- **The Icetomb raid arena plays its own song: "Carol of the Bells (The Black Crown)".** It starts when your arena introduction ends (at once if you have already seen it) and plays while you are in the arena, in a fight and out of one, in place of the battle music. It stops when the Named King falls or when you leave.
- It follows your **Music Volume** (and Master Volume), as the battle music does, so it is as loud or as quiet as you have the music, and silent with the music off. With **Battle Music** set to None it does not play either.
- The song is downloaded the first time you enter the arena (about 5 MB) and kept for next time. Until it is in, the battle music plays as before.
- It needs the server's new update. A PlayStation 2 keeps its usual music.

## 2026-12-10 · Auto Target Swap leaves you targeting yourself

- **Fixed: with Auto Target Swap on, targeting yourself to heal or buff yourself in a fight was swapped straight back to the creature or duel opponent hitting you,** so a heal meant for you went to them instead (a cleric's heal landed on her duel opponent). Auto Target Swap now never takes your target off yourself; a friend you target (a merc, a group member) is still swapped for your attacker as before.

## 2026-12-10 · Create User Name asks only a user name, a password and an e-mail

- **Create User Name no longer asks for your name, address, birthday or gender.** When the game could not get the server's own account pages (a phone or a browser whose update did not come through, for example with the server set to an address instead of eqoaclassic.com), it showed the disc's old form, with first and last name, country, postal code, birth date and gender, and wouldn't go on until they were filled in. Those fields are now greyed out: the cursor and taps skip them, nothing is checked or sent from them, and the help beside the form says they are not needed.
- **The e-mail address is needed to make the account.** It becomes your account's address, and the server sends a link to it to verify your account. Create Account with the e-mail left empty now says so instead of making an account without one.
- With the server's own account pages (the usual case), the form is as before; only an empty e-mail is now caught. Accounts that already exist are not asked anything.

## 2026-12-10 · Your spells, abilities and quick chat are back

- **Fixed: after today's earlier update, a login came in with an empty spell book and ability bars, and the L2 quick-chat menu showed four "?" instead of your lines.** Nothing was lost: your spells, abilities, quest list and quick-chat lines were all still on the server, but the game stopped reading them when you entered the world. Update (or reload the page) and log in again, and they are all there as before.

## 2026-12-10 · Santa's sleigh stays on the sand

- **Fixed: Santa's sleigh sometimes floated over Santa's head** by Freeport's Christmas tree, with Santa standing on the sand under it instead of at the reins. It could happen when you logged in, or came back from character select, near the tree: if the sleigh reached you a moment before the list of decorations did, the game treated it as a creature for that moment and stood it on top of itself, a step higher each frame. It then stayed up there until you walked away from it or closed the game.
- The sleigh now stays where the server puts it, and Santa stays at the reins.

## 2026-12-10 · No flash of light when the camera comes back through a ceiling

- **With Dark Places on Torches Only (Traced Light on Bounce), a room no longer flashes too bright when your camera comes back through its ceiling.** A far camera can pass through a few ceilings it doesn't bump into, such as the icy ceiling over Icetomb's altar room. While the camera was on the other side, the lighting adjusted itself to the dark cave or the sky it saw there, so when it came back the room was lit for that other place and took most of a second to settle: 85% too bright in Icetomb's altar room, and a flash every time the camera bobbed through.
- The game now checks each frame whether something solid stands between your character and the camera. While it does, the lighting keeps the room's own brightness, so the room comes back exactly as it was.
- While the camera is in the same place as your character, nothing changes, to the pixel. Freecam is left as it was, and what the camera shows while it is outside the room is unchanged.

## 2026-12-10 · Hold R2 and press Square to change chat tabs

- **With a controller, hold R2 and press Square to go to the next chat tab.** Each press moves on to the next tab you have set up (Extended > UI > Chat Tabs), or the next chat window you have pulled out on its own, and after the last it goes back round to Main. It is the same as holding C and pressing Tab on a keyboard. Let go of R2 and the chat closes as before.
- If an item link's window is open, Square while holding R2 still turns its description's page, as before.
- Without chat tabs nothing changes.

## 2026-12-10 · Soft lamp shadows: no more hard squares of light in Guk

- **Torches and lanterns cast soft-edged shadows** with Ray Tracing, Light Shadows and Traced Light on. Each lamp's shadow used to be cut by a single ray to one exact point, so its edges were as sharp as a knife. A lantern hung beside an opening or a wall's corner painted straight-edged rectangles and wedges of light across the room, and where many lanterns overlap (Guk's blue lanterns) the walls were cut into flat steps of blue with straight edges. A lamp's flame is now a small glowing ball: a shadow's edge fades out over a width that grows the farther it falls from what casts it, the way a real flame's does. Every shadow is still there, a lantern's own frame and bracket included; the hard lines are gone.
- **Faster too.** Torches and lanterns no longer send a ray from every pixel on screen: Traced Light traces their shadows at its own half size, gathers them over a few frames and smooths them without crossing an edge. In Guk with every lighting option on, a frame went from about 17 ms to 14.5 ms in the lantern room and from 22 ms to 16.5 ms in the next (an RTX 5070 laptop); outdoors, with fewer lamps, about the same.
- Your own light, spell lights and glowing weapons keep their sharp shadows (they move, so they keep a ray of their own at every pixel), and characters' bodies take every lamp's shadow as before. A wall or floor just turned into view takes a moment to soften.
- Without Traced Light, or with Light Shadows off, nothing changes.

## 2026-12-10 · Bestiary pages turn with the arrow keys

- **The bestiary's pages now turn with the keyboard's left and right arrows**, and Escape or Backspace closes it. Before, the arrows went to walking, so only a controller's d-pad or a click on the "<" and ">" of the page line could turn a page.

## 2026-12-10 · Dungeon introductions

- A configured instance can show a camera tour and fight title on your first entry. Your tour starts when your arena is loaded. Use Escape, Start, Triangle or the on-screen Skip control to return to your character. The party can pull once everyone has finished or skipped.
- For cutscene authors, /scenemark captures the camera position and look point. Cutscene Studio can render the tour with the native client’s Ultra lighting, effects and game font. During a tour, local lighting and weather follow the camera. Icetomb’s tour reveals Tunare in the lower chamber, then The Named King and his glowing ice axe on the upper dais. Ice fog stays visible as the camera moves.

## 2026-12-10 · Auto-cast: Corrupt is a buff

- **Auto-cast no longer fires the necromancer's Corrupt at your enemy.** Its description ("your strikes drain the enemy's health and power to you") read as an attack's, so an auto Corrupt was cast at the foe. A proc that works through your own hits is now kept up on you as a buff, as the server treats it.

## 2026-12-09 · Light Shadows, Sun Shadows and Round Shadows cost less, same picture

- **Light Shadows cost about a third of what they did where characters are around, and the picture is exactly the same, to the pixel.** Each light's shadow is drawn as six views around it, and every character near a light was drawn into nearly all six, because the game only knew a rough box round each character, padded on every side so it would cover any pose. The game now works out where each character's body can actually be in its current pose, and draws it only into the views it can really appear in. On Freeport's docks with every lighting option on, the lights' shadow drawing went from about 2,300 drawing commands a frame to about 750.
- **Sun Shadows and the main picture use the same tighter boxes**, so a character just off the edge of the screen, or of a sun-shadow layer, is no longer drawn there.
- **Round Shadows** (the soft round shadows under characters) do less arithmetic for each character: the game now works out only the few body points the round shadow actually reads, and only for characters close enough to get one.
- Together, on Freeport's docks with every lighting option on, the processor's work per frame fell by about 15% (14.3 ms to 12.2 ms on an RTX 5070 laptop, the same on a laptop's built-in graphics, by day and walking at night), about 69 to 82 frames a second where the processor is the limit. With an upscaled texture pack the gain is the same and the pack's memory and uploads don't change.
- Nothing else changes. Every shadow, character and light looks exactly as before.

## 2026-12-09 · Lighting holds still: fewer speckles, flicker and dancing shadows

- **Traced Light on Bounce no longer speckles or shimmers.** Walls, floors and dim rooms lit by bounced light used to boil with small blinking specks, worst where light comes in through a gap or off a bright patch. Each spot's light is now smoothed against how noisy it really is, so the specks are gone while the dark edges where a wall meets the floor stay as they were. A still view settles to the same brightness as before; it just stops twinkling (5 to 7 times less frame-to-frame flicker in our test spots).
- **Holiday light strings no longer make shadows dance.** As a string's bulbs twinkled, the light it casts slid back and forth along the string, so every shadow near it swung while nothing moved. The light now stays where the string is, even when all of one colour's bulbs go dark at once (Freeport's gate by night), and holds at about the bulbs' average brightness while they twinkle.
- **With Ray Tracing, glowing weapons and spell lights no longer make shadows crawl.** A glow swaying in an idle stance moved its light a little every frame, and every shadow it cast crept back and forth. Its light now holds its place until it really moves, as Light Shadows' maps already did.
- **Your own lantern's shadows no longer crawl as night falls, indoors or in the rain** (Light Shadows without Ray Tracing). Its shadows were redrawn every frame while its light grew.
- **No more hard line across the ground in sun shadows** where they switch to a coarser level of detail (Sun Shadows without Ray Tracing). The two levels now blend over a short band.
- **Torches Only's eye adjusts at the same speed at any frame rate.** It adjusted four times slower at 30 frames a second than at 120.
- Painted Fill and Sky Light keep their look. With these options off, nothing changes.

## 2026-12-09 · Quest filters on the map

- **New: the map's Quests button opens a list of quest filters**: All Quests, **Spells**, **Armor**, **New Places**, **Epic & Path**, **Hunt & Gather**, and Hide Quests. J on a keyboard and R3 on a pad open it too; up and down move through it, Enter (✕) or a click picks a row, Escape (△) or J closes it. A line under the map's title then names the filter, for example *Quests: Spells*, and the filter is kept for next time.
- With a filter on, the map and the minimap mark only that kind of quest: Spells, quests that give your class a spell or ability; Armor, quests that give you armor or a shield; New Places, quests that open travel to a new place (the Plane of Disease, the Plane of Sky, Zaoran Plateau and the rest); Epic & Path, the 30, 40 and 49 path quests, the tank exemplars and the level 60 epics; Hunt & Gather, the hunt and gather quests.
- **Each filter also marks the quests that lead to those**, the earlier quests of the same chain, and their card says where they lead, such as *Leads to Further Training (level 3)* or *Leads to travel to the Plane of Sky*. A quest that opens a place says *Opens travel to ...*.
- **The next quest of each chain shows before you can take it**: if you have finished the level 30 path quest and are not level 40 yet, the level 40 path quest is marked, faded, and its card says *For level 40: not yet*. A quest that needs no earlier quest shows this way when it is within ten levels of yours. A filter also shows quests below your level that you haven't done, not only those near it.
- On a server without filters the Quests button shows or hides the quest marks as before. All Quests is exactly the map you had.

## 2026-12-09 · Higher frame rates where many characters are around, same picture

- **More frames a second in busy places, and the picture is exactly the same, to the pixel.** On a gaming graphics card the game is usually held back by the computer's processor rather than the card, and this cuts the processor's work for each frame.
- **Characters, NPCs and pets behind you or off the side of the screen are no longer drawn into the picture.** Before, every character within view distance was drawn every frame, even the ones the camera could not see. They still cast their shadows and show in the water as before. On Freeport's docks with every lighting option on, each frame now sends about a third as many drawing commands, and the frame rate went from about 57 to about 75 on an RTX 5070 laptop.
- **Sun Shadows draw only what can cast a shadow into your view**, and only the part of each shadow layer your view can use. On a laptop's built-in graphics the sun's shadows cost 20 to 40% less: in Neriak, from about 3.8 ms of each frame to about 2.3 ms.
- Nothing else changes. Characters you can see are drawn exactly as before.

## 2026-12-09 · A Mercenaries menu, and hiding other people's mercs

- **Every mercenary option is now in one place: Options → Extended → Mercenaries.** It has two pages:
  - **Visibility**: Others' Mercs, Group Mercs, Raid Mercs (see below), then **Merc Names** (was under HUD → Name Plates) and **Mercs in Raid List** (was under HUD → Group & Raid).
  - **Numbers & DPS Meter**: **Mercenary Numbers** (was on the Game page of Options), the **Merc Damage** and **Merc Heals** number colours (were under Combat → Damage Numbers → Number Colors), and the DPS meter's merc options, renamed for their new page: **Hide in DPS Meter** (was "Hide Mercs") and **Own DPS Meter Rows** (was "Mercs as Own Rows").
- Your settings carry over: nothing you had set changes, only where you find it.
- **Others' Mercs, Group Mercs and Raid Mercs**, each Shown or Hidden:
  - **Others' Mercs** (Hidden to start, as the server already had them): mercenaries hired by players who are not in your group or raid. This is the `/hide mercs` and `/show mercs` commands as an option: changing it sends the command for you when you close Options, and typing either command changes the option to match. **If you had typed `/show mercs`, set Others' Mercs to Shown once.**
  - **Group Mercs** (new, Shown to start): your group members' mercenaries.
  - **Raid Mercs** (new, Shown to start): mercenaries in your raid's other groups.
  - **Your own mercenary is always shown.**
- A hidden mercenary isn't drawn at all: no body, gear, shadow or name, and its spells, swings and sounds don't play. Your clicks go through it to whatever is behind, and you walk through it. You can still target a hidden group or raid mercenary from the group window or the raid list, to heal or buff it.
- The Mercenaries menu only appears on servers that have mercenaries.

## 2026-12-09 · Texture packs: sharper compressed textures, and an 8 GB memory choice

- **Compressed texture packs look much closer to the pack itself.** With Pack Compression on (or on Auto with a pack too large for your graphics card's memory), a pack's textures are now kept as BC7 instead of BC3. They take the same memory, a quarter of the uncompressed size, with far less of BC3's blocky colour and banding: on a 4x test pack, about 7 to 8 dB closer to the original.
- **See-through edges stay exactly as the pack made them.** Leaves, fences and other cut-out textures keep their solid and clear parts exactly, so no holes or new speckles appear where the old compression kept them too.
- The first time each texture is compressed it takes longer than before (it is then kept in the game's cache folder, so it is quick every time after). Textures you already had cached as BC3 are compressed again once, as you come across them.
- **Pack Memory has an 8 GB choice** (Extended > Graphics > Texture Packs), shown as **8 GB (Heavy)**: it lets a large upscaled pack keep far more of its textures in your graphics card's memory, so fewer are let go or drawn smaller. It is heavy on graphics memory and meant for cards with 12 GB or more; the page says so beside it. Auto stays the default, and is unchanged.
- On a graphics card with less room, a size you pick is held to what the card can spare (its memory less a quarter, at least 2 GB, for the game's own drawing, but never less than Auto would give), and shared between game windows open together; the page then says how much, such as "Heavy: 6144 MB on this card" on an 8 GB card.
- Choosing 8 GB does not turn Pack Compression's Auto off for a large pack: a pack over 4 GB is still compressed, so the extra memory holds more of it.

## 2026-12-09 · Less processor work each frame in busy places, same picture

- **The game asks a little less of your computer's processor each frame where characters are around, and the picture is exactly the same, to the pixel.** Every frame, each character's position and pose, and those of what it wears and holds, go to the graphics card, along with the moving parts of the scenery (flags, boats and the like). Before, each went on its own, through a small buffer made and thrown away every time: on Freeport's docks, about 120 a frame. Now a frame's all go together, in one.
- On Freeport's docks with every option on, each frame takes 2 to 4% less of the processor's time: about 0.4 ms less on an RTX 5070 laptop and 0.2 to 0.3 ms less on a laptop's built-in Radeon graphics. On a gaming graphics card the processor is usually what holds the frame rate back, so that time goes to more frames a second.
- **Upscaled texture packs are unaffected**: their textures load as before, and the pack keeps everything it kept. With a 4x pack on, the frame time falls by the same 2 to 4%.
- The downloaded game only (PC, Mac, Linux and Android): the browser page already sends these its own way and is unchanged. Nothing else changes.

## 2026-12-09 · Character Reflections: characters reflect in the water

- **New option: Character Reflections** (Extended → Graphics → World, under Improved Water; Off by default, on in the **Ultra** graphics preset, and it needs **Improved Water** on). Characters near the water, you, other players, NPCs and pets, are reflected in it, upside down under the waterline, swaying with the ripples: a foot at the waterline holds still while a head sways.
- With it on, the water reflects the way real water does, and the way most games draw it: how much it reflects depends only on the angle you look at it. Looking down into it you mostly see into the water (your legs, the sand); looking across it, it turns into a mirror. So someone wading farther out shows a clear reflection, while your own, seen from the camera above and behind you, stays faint, as it would in real life. The open water far out also mirrors the sky and the shore more strongly than before.
- Everything shows in the one reflection, nearest first, so the shore, a pier and the characters line up as they should. A reflected character is lit as the character is, by the sun, and at night by the lamps around it.
- It works with or without Ray Tracing. Characters swimming are under the water, so they have no reflection. The desktop game only for now; the browser page draws Improved Water as before. Off, the water is exactly as it was.

## 2026-12-09 · Ray Tracing on AMD Radeon cards: no more black screen

- **Fixed: on AMD Radeon graphics, Traced Light on Bounce turned the picture black** within a second or two (the Ultra preset turns it on). A rare ray hitting a sliver of a triangle came back with no usable direction on Radeon cards, and that one bad spot spread across the whole screen. Such rays are now skipped, and Bounce on a Radeon looks the same as on other cards. Nothing changes on other cards.
- **Fixed: a crash entering the world with Ray Tracing on** when the graphics driver had just reset. The game now recovers and carries on, as it already did elsewhere.
- **Fixed: on a card that can ray trace but doesn't support Traced Light, having Traced Light or Traced Reflections saved in your options** (from the Ultra preset, say) **stopped the game as you entered the world.** Ray Tracing now runs on its own there.

## 2026-12-09 · Wisps cast as wisps

- **Wisps now cast with the will o' wisp's own animations**, the ones the world's wisps use, instead of a human's. Before, the spell's glow gathered where a hidden human's hands would be, below the wisp, and the wisp just bobbed along with the human's head. Now the glow gathers on the wisp itself, and the wisp draws back and darts forward as wild wisps do when they cast, then settles back in place. A Wisp that is hit flinches as a wisp too.
- The wisp also floats gently as wild wisps do while you stand or walk, where before it was still.
- **Weapon swings are unchanged**: a Wisp's weapons still swing as a human's, and a combat art's glow stays on the blade.
- You see this on your own Wisp and on other players' Wisps. A Wisp in another form (an illusion) casts as that form, as before.

## 2026-12-09 · Auto Weapon Swap works with Auto-Cast

- **Auto Weapon Swap now works for abilities that Auto-Cast uses**, not only ones you press yourself. With both on, an auto-cast bow ability takes up your first weapon set with a bow, and an auto-cast blade ability takes your blade set back up, just as pressing them does.

## 2026-12-09 · Group targeting in a raid skips other groups' mercs

- **In a raid, the group target key (`~` on keyboard, L1 on a controller) no longer steps through every other group's mercenary.** It cycles you, your group (your own merc included), the raid's other players in sight and your pet, so you get back to your own group quickly.
- This follows **Mercs in Raid List** (Options > Extended > UI > Group & Raid). Off, the default, hides the other groups' mercs from the raid list and from this key. On shows them in both again.
- You can still target any merc by clicking it, or its row in the raid list when shown. Tab and R1 work as before.

## 2026-12-09 · Show FPS in every client, under System

- **New on PC, Mac, Linux and Android: Show FPS.** Turn it on in **Options → Extended → System → Performance** and your frames a second show in the top right corner of the screen, on the game's menus and in the world. It's off until you turn it on.
- In the browser, **Show FPS** has moved to the same place (it was on Graphics → Display) and still shows on the status line under the game.

## 2026-12-09 · Torches Only: torch light no longer cuts out or pops in

- **Fixed: with Traced Light's Dark Places on Torches Only, a room could go black the moment you turned away from its torch.** Torches Only makes torches reach two and a half times as far, but a torch behind you or just off the edge of the screen was still being dropped by its old, shorter reach, even while it lit the wall in front of you. Turning in place in a cave or dungeon now keeps the room lit.
- **Fixed: a torch-lit archway at the end of a long dark hall stayed black until you got close, then switched on.** Torches stopped giving light once you were 100 units away, where the game stops drawing their flames. With Torches Only that left far halls pitch black, so torches now keep lighting their surroundings from much further off, the way they already did with Painted Fill.
- Painted Fill and every other lighting choice are unchanged, and outdoors at night looks the same.

## 2026-12-09 · No more speckles on characters as they move under Bounce

- **Fixed: with Traced Light on Bounce, characters' faces and hands were covered in moving dots and blotches** while they walked, ran or fought. Bounce builds its light up over many frames, which a moving body never gave it time to do. Characters now take their bounced light from the light all round them, the way they face, so they stay smooth as they move. The sun, torches and their shadows on a character are as before, and the rest of the world is unchanged.

## 2026-12-08 · Three settings codes: options, UI and keybinds

- **Copy Settings Code now copies your options only**: the Options window and the Extended settings. It no longer carries your HUD layout, window positions or keybinds, so pasting it never moves your screen around or changes your keys.
- **New: Copy UI Code** copies your UI alone: HUD layouts, window positions and sizes, HUD and nameplate size, chat box layout, action bars and whether you play the PC or controller interface.
- **New: Copy Keybinds Code** copies your keys, controller buttons and macros alone.
- **Paste Settings Code** loads any of the three codes and changes only what that code holds. Find them all in Extended → System → Saving & Sharing.
- Save to Account still saves all of it (options, UI and keybinds) together.

## 2026-12-08 · Your own light no longer floods dark places at night

- **Fixed: at night indoors, your own light lit up the whole room** and washed out everything around you (Guk, Klick'Anon, Blackburrow and other dark places). With Traced Light's Dark Places set to **Torches Only**, the torches indoors are made stronger, reach further and the view is brightened, and the light that follows your character at night was getting all of that too. It now shines just as it does outdoors at night. The torches and the daytime look are unchanged.

## 2026-12-08 · Painted Fill without the blue sparkles

- **Fixed: with Traced Light on Bounce and Dark Places on Painted Fill, the wall under an awning or canopy sparkled** (Freeport's gate by its violet braziers: blue specks that came and went, plain from across the square). Painted Fill adds the game's own painted light where a spot can't see the sky overhead, and how much of the sky a spot sees is now gathered over more frames, so the fill there is even and holds still. Under an awning that still lets some sky in, the fill is a little softer than before; caves and rooms are as they were.

## 2026-12-08 · R2 Changes Channel shows the new channel right away

- **Fixed: with R2 Changes Channel on, changing the channel looked like it did nothing**, most of all with chat tabs. Hold **R2** and press **right** or **left** on the D-pad to step through Say, Group, Shout and Guild. The "Chat Mode" line now shows at once in the chat box you're looking at, even while R2 is still held. Before, it stayed hidden until you let go of R2, and with chat tabs it went to the tab that gets Say lines. Turn the option on in Options > Extended > UI > Chat > **R2 Changes Channel**.

## 2026-12-08 · Multiboxing is much lighter: windows in the back draw at 30

- On PC, a game window that isn't the one you're playing in now draws **30 frames a second**, the game's own pace, instead of your screen's full refresh (144 or more on many laptops and handhelds). Three boxes on a handheld's built-in graphics went from pegging the graphics chip to using a small part of it each, so the machine stays cool and quiet. The window you're playing in is unchanged.
- Autofollow and everything else in the back boxes work as before: 30 a second is the speed the game itself runs at.
- This is **Slow in Background** (Extended → System → Multi-boxing), now **On by default**, and it now covers a window that's merely behind the one you're using, not just a minimised or covered one. Turn it Off in a window to keep that window at its full frame rate in the back.

## 2026-12-08 · Chaotic Flux no longer starts a fight

- **Casting Chaotic Flux on a friend no longer turns on your auto-attack.** The game had read its "chance to deal additional damage" as an attack spell; it is a buff now, for auto-cast and Mouseover Casting too.

## 2026-12-08 · Glowing black marble sorts as a gem

- **Glowing black marble now counts as a gem** in the bank's and bags' Gems and Crafting filters and their sort, like the Zaoran Plateau's other glowing gems.

## 2026-12-08 · A red dot on the chat tab with a tell waiting

- **A chat tab with an unread tell now shows a small red dot** in its top right corner, so a tell is easy to spot while another tab is open. Click the tab (or open it with **/tab**) and the dot goes away. Only tells and whispers to you light it; your own tells and the automatic AFK reply don't. Tabs with other unread lines still turn green as before.

## 2026-12-08 · Form of the Mauler can be auto-cast

- The shaman's **Form of the Mauler** can now be set to auto-cast like the other forms. Its description ("Changes your appearance, raising your STR...") had it taken for an illusion, which auto-cast leaves alone.

## 2026-12-08 · First Person Body: see your own body in first person

- **New option: First Person Body** (Extended → Gameplay → Camera, under Screen Shake; Off by default). In first person (**P**, or the wheel past the closest zoom) your own character is drawn round the camera, with what it holds: **look down** and you see your hands with your weapon and shield, your arms, your legs and your feet, and your legs stride under you as you walk; in a fight your arm and weapon swing up into the bottom of the view. Your head, hair and helm are left out, so nothing gets in the way, and your cape and your own name are hidden while you look out of your eyes.
- With it on, the camera looks from your character's own face: a gnome or a dwarf sees from lower down and a troll from higher up than the game's first person, and the view leans a little forward as you look down, the way a head bows over the chest. Third person is just as it was.
- In a form with no hands (a wolf, a mouse), first person stays as it always was. An illusion is seen from its own body's face, unless that body is much bigger or smaller than yours, when first person stays as it always was too. Off, first person is exactly the game's.

## 2026-12-08 · Put your characters in your own order

- **Move your characters up and down the character select list**, so the ones you play most can sit at the top. Highlight a character, then press **Shift+Up** or **Shift+Down** on the keyboard, **L1** or **R1** on a controller, or click (or tap) the **small up and down arrows** at the right end of its bar. The legend at the bottom shows the keys for your interface (L1 R1 Move, or Shift and the arrows on the PC interface), and you can click those too.
- **The order stays**: it is kept for your account on each server, so it is the same the next time you start the game. New characters go at the bottom until you move them, and a deleted character simply leaves the list.
- Moving a character never changes which one you play or delete: the game still picks the character you highlighted. Nothing changes until you move one, and the server sees nothing new.

## 2026-12-08 · Compare Gear when you inspect a link, a merchant's or an auction's gear

- With **Compare Gear** at **Always** (**Options → Extended → Gameplay → Loot & Inventory**), a piece of armour or a weapon you inspect outside your bags now shows the same comparison box beside it: its stats against what you are wearing in that slot, gains in **green** and losses in **red**. It works for an item **linked in chat**, a **merchant's** wares (and your own items when selling), and the **auction**: search results, your lots and your bids, and an item you are putting up from the bank.
- It compares with exactly what wearing it would take off, as in your bags: a two-handed weapon against your weapon and off-hand together, a ring or an earring against a free slot or the one it would replace. Gear your class cannot wear says so at the top of the box.
- At a merchant, **□** (Square, **Q** on the keyboard, or a click on the description) opens a piece of gear in the inspect window with its comparison, even when its text fits. With two links open on a 4:3 screen, the box shows beside the newer one; a wide screen shows both.
- **Bags Only** (the default) and **Off** are unchanged: no box outside the bags.

## 2026-12-08 · Phones whose graphics chip has small textures start again

- Some phones' graphics chips (a PowerVR GE8320, for one) refused to start the game: it asked them for textures larger than they can make. It now asks each chip for what it has, and everything it draws already fits. Nothing changes on any device that started before.

## 2026-12-08 · Personal Light: turn off the light round your own character

- **New option: Personal Light** (Extended → Graphics → Lighting & Shadows, under Dynamic Lighting). The game hangs a warm light over your character at night and in storms, like a lantern. **On** (the default) keeps it as it has always been; **Off** turns it off, so the night, a dungeon or a snowstorm is lit only by the world's own light: the moon, torches, lamps and spells.
- It works with every lighting: the game's own, Dynamic Lighting, and Traced Light (Sky and Bounce). It changes at once, and turned back on the light is there at once.
- Only your own light goes. Torches, lamps, spells, glowing weapons and what other players wear still light as before.

## 2026-12-08 · Traced Light: no dark half of the screen when you turn

- **Fixed: with Traced Light on Bounce, turning the camera quickly darkened the side you turned toward**, often half the screen, with a hard slanted edge, on every frame of the turn. It showed most by night outdoors. In a dark room the same side went bright instead. The game traces its light just after drawing each frame, so anything a turn brings into view has no light traced for it yet, and it got a rough guess. The lower your frame rate and the faster you turn, the more of the screen that was. Now it gets the light the rest of the screen has for surfaces facing the same way, blended smoothly from the edge of what was already traced, and it settles into its own traced light a frame later. Sky Light gets the same fix.
- Nothing changes with Traced Light off, and the extra work is small.

## 2026-12-08 · Faster Light Shadows and Sun Shadows, same picture

- **Light Shadows and Sun Shadows now cost less to draw, and look exactly the same, to the pixel.** The gain is largest on laptops with built-in graphics.
- **Walking with your lantern, or near moving spell lights**, each moving light's shadows were redrawing the whole zone's ground six times every frame. They now draw only the ground near the light: about five times less work. On a laptop's built-in graphics in Freeport at night, the lights' shadows went from about 6 ms of each frame to about 1 ms.
- **Towns with swinging lanterns, flags and other moving props** (Neriak above all): every light redrew every such prop in the zone, every frame. Each light now draws only the props near it. In Neriak the lights' shadows went from over 1 ms of each frame to almost nothing.
- **Sun Shadows** draw only the ground each shadow layer covers: 10 to 25% less sun-shadow work.
- Nothing changes with these options off.

## 2026-12-08 · Graphics presets: Low, Medium, High, Ultra

A new entry at the top of Options > Extended > Graphics sets every graphics option at once. It reads **Graphics: Medium** (or Low, High, Ultra), or **Graphics: Custom** once you change an option yourself. Open it, pick **Low**, **Medium**, **High** or **Ultra** and press again to apply. Your screen settings (Display Mode, Frame Rate Limit, VSync, Brightness, Field of View), Fog, the particle and ground fog styles, Dark Places, World Art and texture packs are never changed.

- **Low:** everything off, for phones and built-in graphics: no plants, ambient effects or rain drops, the PS2's 24 characters and 24 spell effects.
- **Medium:** Dynamic Lighting with sun and light shadows, Improved Sky, plants drawn twice as far that lean away as you pass, Texture Filtering 4x, 48 characters.
- **High:** adds HDR Lighting, Glow (Halo), Ambient Occlusion, Edge Smoothing, Improved Water, twice the plants out to three times as far, 96 characters, and World Distance 1.5x.
- **Ultra:** everything at its most: ray tracing with Bounce light and traced reflections (on a card that can trace rays), Texture Filtering 16x, shadows out to 1000, 204 characters out to 1000, every character at full detail, World Distance 3x (2x in a browser or on a phone).
- **New installs start on a preset that suits the device:** Low on phones, built-in graphics and older browsers, Medium on other computers and browsers, High on strong graphics cards. Ultra is never picked for you. If you already play, nothing changes until you pick a preset.

## 2026-12-08 · Dark Places: choose how caves and rooms look under Traced Light

- **New option: Dark Places** (Extended → Graphics → Ray Tracing, under Traced Light; for its **Bounce** way). The game lit its caves, dungeons, Neriak and its rooms by painting light into their walls, which Bounce replaces with traced light. Choose how those places look: **Painted Fill** (the default) keeps the game's painted light there as a soft fill, dimmer in tight corners, with torches, braziers and your lantern traced over it, close to the colours you know; **Torches Only** lights them by their torches, braziers and your lantern alone, brighter and reaching farther, and your eyes adjust indoors: warm pools of light and real darkness between them. Under the open sky both look the same.
- **Klick'Anon and Guk are a little softer under Torches Only**: Klick'Anon's pale stone glared yellow, and Guk's blue lanterns (which now light blue) flooded its halls, so in those two the lamps are a little weaker and reach a little less far, and your eyes open up a little less in the dark. Everywhere else Torches Only is unchanged. Walking in or out, the light changes over about a second.
- Switching it takes effect at once, with no pause. It costs well under a millisecond a frame on an RTX 5070 laptop. Nothing changes unless Traced Light is on.

## 2026-12-08 · World Distance

A new option, **World Distance**, in Options > Extended > Graphics > World, under Fog. Retail by default.

- The game loads the world round you in pieces, and each piece's ground and everything on it (trees, rocks, buildings) appears once you come within a set distance of it. **Retail** keeps the game's distance. **1.5x, 2x and 3x** load the land that many times as far out, so far hills, trees and buildings are already there instead of popping in as you walk toward them.
- It shows most with **Fog** turned down. At the game's fog, the fog hides most of the extra land.
- Farther costs more: 2x loads about four times as much land as Retail and 3x about nine times, which takes more graphics memory and can lower the frame rate. In the browser and on phones it goes up to 2x.
- Loading screens take no longer: the farther land comes in round you just after.

## 2026-12-08 · Freecam: fly the camera free for videos and screenshots

- **Freecam**: press **F2** (or type **/freecam**) and the camera leaves your character to fly on its own, for videos and screenshots. **W/S** fly along where you look, **A/D** to the side, **the mouse** (hold a button and drag), **I/J/K/L** or **the right stick** look round, **Page Up/Page Down** go straight up and down, **Shift** goes slower, and the **wheel** gives a nudge forward or back. A controller's left stick flies it too.
- It goes **28 away from your character in every direction**, enough to rise 4 to 5 bodies over Freeport's walls, and **never through a wall, a floor or a roof**.
- **Your character is not protected**: it stands where you left it and anything that attacks it hits it as always. Keep an eye on it.
- A notice at the top of the screen says how to leave: **F2 again or /freecam**. **H** (Hide UI) hides the notice with the rest of the screen for a clean picture. Dying, zoning or being moved away ends Freecam and brings the camera back. F2 can be moved, or put on a controller button, on the Controls page (F1).

## 2026-12-08 · Blue lanterns light the stone round them

- **The blue lanterns now cast blue light** (Guk's, the jungle camp's in Tunaria, the Archons' in the Rathe). With Dynamic Lighting on, each one lights the walls and floor round it in a deep blue. Before, their light was faint and hardly showed on the stone. With Traced Light on Bounce, Guk was black round its lanterns, with only the glass glowing. Nothing changes with Dynamic Lighting off, and torches, braziers and the bluish lamps of the north light as before.

## 2026-12-08 · Improved Sky

A new option, **Improved Sky**, in Options > Extended > Graphics > World, off by default. It keeps the game's sky (its pictures, its colour for each hour and place, the sun, the moon and the stars) and shades it, so the sky no longer looks like a single flat colour:

- **A gradient:** the sky is deeper overhead and paler toward the horizon. At sunrise and sunset it turns warmer low on the sun's side and a little darker on the far side. The sun and its glow look just as they always have.
- **Distant land and sea fade into the sky's own colour** at the horizon, so there is no line where they meet. Improved Water's reflections show the same sky.
- **A layer of clouds:** the game's own clouds again, nearer and drifting more slowly, which gives the sky depth, in storms too. There are fewer at night.
- **At night:** fainter stars that twinkle and thin out toward the horizon, a soft halo round the moon and a faint band of far stars.

## 2026-12-08 · Traced Light: no more line across the shrubs

- **Fixed: with Traced Light on Bounce, a line across the screen cut every shrub, grass tuft and mushroom in two**: white below it, dark blue-grey above it. It followed the camera, and showed most on hillsides that rise above the camera. Small plants were lit as if their sunny side faced away whenever they stood higher than the camera, so above the camera's height they got no sun. Plants are now lit from above wherever the camera is, as the game always lit them.

## 2026-12-08 · Glow: Halo or Full, and holiday lights that don't wash out

- **Glow now has two looks** (Graphics > Lighting & Shadows > Glow: Off, Halo, Full). **Halo** puts the glow round bright things and not on top of them: the moon keeps its craters, and bulbs, fires and spells keep their colour with a soft light round them. **Full** is Glow as it was: the glow over bright things too, so the moon's lit side and anything near white goes solid white. If you had Glow on, you now have Halo; pick Full to get the old look back.
- **Holiday lights with HDR Lighting on**: each string of lights now lights what's round it as one light, a little past full at most. Before, each of a string's six colours lit it separately, all on the same spot, and HDR Lighting turned the cloth, counters and people under the lights white (the bank booth in Freeport, anyone wearing a String of Lights). Without HDR Lighting nothing changes.

## 2026-12-08 · No more flickering sky at a storm's edge

- **Fixed: the sky, the low sun and the far hills flickering between two looks** where a storm's area ends, for example on the shore north of Freeport at dusk while a sandstorm blew in the desert next door. Even a storm's faintest edge switched on its whole look (fog close in, the low sky all fog colour, the sun dulled), so a few steps back and forth flipped it on and off, and the water's reflections with it. It happened with every graphics setting, ray tracing on or off.
- **A storm now comes in as it grows:** its fog, its low sky and its fading of name plates build up with its strength, the whole of it from a light storm. Light, moderate and heavy storms look as before; their edges and the first seconds of their fade-in are gentle now, and the Weather slider below 100% thins a light storm's look too.

## 2026-12-08 · No more stripes on the swarm and other faint effects

- **Fixed: fine vertical stripes over the Red Swarming Death, weapon glows, dust, smoke and ground fog.** With Particle Style or Ground Fog Style at PS2 (the default), the game blends these faint effects the way the PlayStation 2 did, including its dither: a fixed grid that makes some pixels a shade brighter than the ones beside them. On a TV the picture's blur hid that grid. On a computer screen it showed as stripes, more so since Render Scale was taken out (its x2 smoothed them away). The grid is now smoothed the way a TV did: the effects keep the same dim PS2 look, without the stripes.

## 2026-12-08 · Traced Light without the sparkles

- **Fixed: with Traced Light on Bounce, the ground, walls and trees sparkled at night** wherever many lights were about (Freeport's holiday lights round the well, a crowd's glowing weapons, auras and strings of lights, a town's torches): small bright specks that came and went over every lit surface. The light the lamps bounce off the world is now gathered steadily: the same light, without the specks.

## 2026-12-08 · Render Scale taken out

The Render Scale option (x2 and x4) is gone from Graphics > Image Quality: it was too heavy for most machines. If you had it on, the game now draws at its normal size, which is much faster. For smoother edges, use Edge Smoothing and Texture Filtering on the same page.

## 2026-12-08 · Ray Tracing works after the game fell back to DirectX 12

- **Fixed: Ray Tracing, Traced Light and Traced Reflections did nothing on some cards that can trace.** If the game had ever stopped while starting on Vulkan (closed during start-up, a driver update, a crash), it switched to DirectX 12 for good to be safe. The game's DirectX 12 can't trace rays, so every ray tracing option stayed off, and the menu wrongly said "This card cannot trace".
- **Now, when Ray Tracing is on and the game is on DirectX 12, it checks whether your card can trace with Vulkan.** If it can, the game remakes its graphics on Vulkan once, like after a driver reset, and keeps Vulkan for the next starts. If Vulkan fails again, the game goes back to DirectX 12 as before and doesn't try by itself again; turning Ray Tracing off and on tries once more.
- **The menu says why ray tracing isn't running:** "Needs Vulkan; tries it" on DirectX 12, "Needs Sun Shadows on" or "Needs Dynamic Lighting" when those are off, and "Vulkan failed; Off, On retries" after a failed try. Traced Light and Traced Reflections say "Needs Ray Tracing on" only when Ray Tracing is off.

## 2026-12-08 · The Extended menu, reorganised

Every option is still there and keeps what you set; many are in a new place, sorted by what they change, and some have clearer names.

- **Eight folders** in place of Graphics, UI, Other, Touch Controls and Multi-boxing settings: **Graphics**, **HUD**, **Chat**, **Map & Quests**, **Combat**, **Gameplay**, **Touch Screen** and **System**. No folder lists more than nine pages, and every window's title says where you are, for example "HUD > Action Bars" or "Combat > Damage Numbers".
- **Graphics**: Display, Image Quality (Render Scale, Texture Filtering, Edge Smoothing, Mipmaps), Lighting & Shadows (every row that needs Dynamic Lighting is now on its page, under it, and Glow is next to HDR Lighting), Ray Tracing (its own page, right after Lighting & Shadows), Effects (Spell Effect Limit, Particle Style, Ambient Effects, Ground Fog Style and Weather), World (Fog, Improved Water, World Art), Foliage, Characters, and Texture Packs (Textures and Texture Cache together).
- **HUD**: HUD Layout, Size & Sharpness, Action Bars (every spell, utility and item bar row, Hotkey Label Size and Spell Cooldowns), Status Windows (Buff Window, Buff Timers, Stat Window, Faction Tracker), Group & Raid (Pet Buffs is next to Group Buffs), Target (Target of Target, Target Level, Debuff Icons) and Name Plates.
- **Chat**: Chat Window (every chat box row, its sizes included) and Chat Tabs. **Map & Quests**: Map (Minimap Scroll Frame is here now), Quests (Quest Helper, Quest Tracker and the overhead quest marks) and Minimap Colors.
- **Combat**: Casting & Targeting, Attacks & Weapons, **Damage Numbers** (a folder: Number Sizes and Number Colors, the merc colours with the rest) and DPS Meter. **Gameplay**: Camera, Movement & Travel (A/D Keys is here now) and Loot & Inventory (Auto-Loot is here now).
- **System**: Updates & Loading, Saving & Sharing (Auto-Save Settings, Shared Shortcuts and the four Settings Transfer rows, which were under Other) and Multi-boxing.
- **Master Volume, Playback Device and Sound in Background are on the game's own Sound page** (Options → Sound), under its four rows: all the sound in one place.
- **Touch Screen** is listed on phones and once you've touched the screen; a computer that has never been touched doesn't list it.
- **Reset HUD Layout, Reset Touch Layout, Reset DPS Meter and Rebuild Pack Cache ask twice**: the first press says "Press again", the second does it. Moving off the row cancels.
- **Sizes show their unit in the value** ("HUD Size 120%") instead of in the name, where it fits beside the name.
- **Renamed** (the old name in brackets): Display Mode (Display), Frame Rate Limit (Frame Rate), Characters Shown (NPC/PC Display), Draw Distance (NPC/PC Distance), Round Shadows (Shadows), World Art (Art), Foliage Shown (Flora), Ambient Effects (Environment), Ground Fog Style (Ground Fog), Particle Style (Particles), Spell Effect Limit (Spell Effects), HUD Art Filter (HUD), Text Filter (Text), HUD Size (HUD Scale %), Name Plate Size (Nameplate Size %), Overhead Quest Marks (Quest Markers: it was always the ! and ? over heads), Camp & Coach Markers (Map Markers), Mercs in Raid List (Raid Mercenaries), Pet Buffs (Pet Effects), Group Buffs (Group Effects), Merc Names (Mercenary Names), Show on New Message (Wake on New Chat), Type in Chat Box (Inline Keyboard Chat), R2 Changes Channel (R2 Channel Switch), Walk Through Pets (Pets Pass Through), Shared Shortcuts (Same Shortcuts), Auto-Save Settings (Auto Save Options), Slow in Background (Slow When Not Focused), Playback Device (Output Device), Reset HUD Layout (Reset HUD), and on Touch Screen Stick Size, Button Size, Opacity, Edge Margin, Move Controls and Reset Touch Layout. Overlapping Names and Mercs in Raid List now say On and Off.

## 2026-12-08 · The browser page enters the world again

- The browser page stopped as you entered the world after tonight's update ("time not implemented on this platform"). It enters as before now.

## 2026-12-08 · Ray tracing: sun and lamp shadows, Traced Light, Traced Reflections

- **New option: Ray Tracing** (Extended → Graphics → Ray Tracing, its first row). With Dynamic Lighting and Sun Shadows on, the sun's shadows are traced by your graphics card's ray tracing hardware instead of drawn into shadow maps: crisp at every distance out to the fog, no blocky or shimmering edges, and trees' leaves cast their shapes. With **Light Shadows** on too, fires, braziers, lanterns and your own light cast traced shadows as well: every light in reach (not only the nearest eight), and none of the six shadow maps a light used to draw.
- **New option: Traced Light** (under Ray Tracing; needs it on). **Sky** keeps the game's own picture and darkens its painted light where the sky is hidden: under eaves and trees, in alleys and doorways, at the foot of walls. **Bounce** lights the world as light really travels: the sun, the sky and the lamps, and one bounce of each off whatever they hit, in place of the light painted into the zones. It works with Light Shadows on.
- **New option: Traced Reflections** (under Traced Light; needs Ray Tracing and Improved Water on). The water's reflections become real rays through the world: palms, posts, walls and people standing beside the water show in it even when they are off the screen or hidden behind something, and far shores reflect too, not only what stands within a few steps. Where what it mirrors is on the screen, the reflection is the game's own picture of it.
- **Speed** (an RTX 5070 laptop on Freeport's docks, while playing): traced shadows run as fast as the shadow map (about 140 frames a second each), drawing nothing extra where the shadow map draws the scene four more times every frame; Traced Light runs about 120. On a slower card or a busier scene the difference may be larger: if frames matter most, keep it off.
- Needs the desktop game on a card that traces rays (NVIDIA RTX, AMD RX 6000 or newer, Intel Arc); the browser can't. Turning Ray Tracing, Traced Light or Traced Reflections on remakes the game's graphics once a run, like after a driver reset. The very first time, your card also prepares their shaders, which can take 20 seconds or more; the game keeps them, so later runs and updates take a fraction of a second. Each is off by default: nothing changes unless you turn it on.
- **Fixed: on a laptop with two graphics chips**, after the game remade its graphics (a driver reset, or the options above), it now stays on the fast chip instead of moving to the built-in one.

## 2026-12-08 · No freeze entering the world after an update

- **Fixed: the first time you entered the world after each update, the game froze for a few seconds** while your graphics driver prepared the game's shaders all over again (with Dynamic Lighting, the shadows and Improved Water on, about 5 seconds on an RTX laptop). The game now keeps its prepared shaders itself, so after an update only the ones that changed are prepared again. Turning one of those options on for the first time still takes a moment, once.
- This works where the game draws with Vulkan (most NVIDIA and AMD cards). The game's cache folder holds a few megabytes for it (`eqoa-rs/pipelines`, beside the texture packs' cache); deleting it is safe.

## 2026-12-08 · The browser page's heading

- On eqoaclassic.com the browser page is now headed **EQOA Classic: play in your browser**, and its first line says it is a fan-made client for *EverQuest Online Adventures: Frontiers*. Nothing else changes.

## 2026-12-07 · Loot rolls stay up when you die

- **Fixed: dying took your Need Before Greed rolls away.** The black death screen covered the roll windows, and your controller did nothing until you came back to life, so a roll could run out while you lay dead.
- **Now the roll windows stay on top of the death screen**, and you can answer them while dead: click Need, Greed or Pass, or hold R2 and press right on the controller (C and the right arrow on the keyboard), as when alive.
- The windows stay up through your respawn and any zone change, until you choose or the roll's time runs out.
- With a server update, logging back in (or reconnecting) also brings back any roll you have not answered yet.

## 2026-12-07 · Auto-cast keeps your first ability first

- **Fixed: auto-cast sometimes skipped your first auto ability at the start of a fight** (for example True Shot or Manticore Tail) and used the next one first. As a creature came into range, auto-cast fired a step before the server counted it in range. The server refused it, auto-cast waited 3 seconds to try that ability again, and the next one went first.
- Auto-cast now measures range the way the server does, so the first ability on your bar fires as soon as the server will take it. It also reaches large creatures from as far as the server lets you, so melee abilities fire on them from where you stand.
- Auto heals on group members use the server's measure too.

## 2026-12-07 · Click Target of Target to target it

- **Click the Target of Target bar to target what it shows.** A left click or a tap on the bar (Extended → HUD → Target → Target of Target) targets your target's target: the player a monster is hitting, or the monster a friend is fighting. Where you moved or resized the bar, the click works there.
- A click anywhere else works as before.

## 2026-12-07 · The new-version notice no longer stops you

- **"A new version is ready" is now a small notice at the top of the screen**, as on the browser page, instead of a big window in the middle. It no longer takes your keys, your controller or the camera: you keep moving, fighting and casting while it is up.
- **Click or tap Restart now** to play the new version (you sign in again), or **Later** to put it away for half an hour. Scroll its list of what is new with the mouse wheel over it, or drag it.
- **Or ignore it**: it goes away by itself after a minute, and the new version starts the next time you start the game anyway.
- Extended → System → Updates & Loading → Update Notices still turns it off.

## 2026-12-07 · Take your settings to another device

- **New: Settings Transfer** (Extended → Other → Settings Transfer). Move your options, HUD layouts, keys and macros between the computer, the browser and your phone, or to another account.
- **Save to Account** keeps this device's settings on the server, under PC, Controller or Touch. **Load from Account** picks one of the saved ones ("PC - Dec 7"): press ✕ once, then ✕ again to replace your settings with it. Each kind of device keeps one save, and saving again replaces it.
- **Copy Settings Code** puts the same settings on the clipboard as a code. **Paste Settings Code** opens a box: paste a code and press Enter to load it. Codes work on any server. Android can paste a code but not copy one: use Save to Account there.
- **Your graphics stay as they are.** Loading never changes this device's Graphics settings (shadows, lighting, frame rate, fog and the rest), so a phone never gets a gaming PC's shadows. Your sound output device stays too. Your login, server, character quick bars and map waypoints never move either.
- Save to Account and Load from Account need a server update; until the server has it, they say "Not on this server".

## 2026-12-07 · Auto-cast keeps long buffs for their whole length

- **Fixed: auto-cast recast a long buff every minute** (for example Panther's Alacrity, 30 minutes). If the buff had once dropped early, for example at a zone change, auto-cast took that short time as the buff's length. Every early recast then stopped it from ever seeing the full length, so it kept recasting every minute.
- With the Buff Window on, auto-cast now goes by the time left that the server reports, and recasts a buff only in its last 6 seconds. With it off, auto-cast works as before.

## 2026-12-07 · Auto Weapon Swap

- **New option: Auto Weapon Swap** (Extended → Other → Combat, under Weapon Swap Back). Off by default.
- **On, an ability picks up its own weapon from your weapon sets.** Use a bow ability while holding your blades and the first weapon set with a bow is taken up, then the ability goes off; use a blade ability next and the first set holding that kind of blade comes back. The earliest set on the bar wins (set 1 before set 2, and so on). An ability that needs empty hands uses Bare Hands.
- Only your weapon sets are used, never other weapons in your bags. If no set holds the right weapon, the ability is refused as before.
- With Weapon Swap Back on too, pressing the set the ability took up puts back what you were holding.
- Weapon sets can change at most once every quarter second, by a press or an ability.
- Needs a server update; until the server has it, the option does nothing.

## 2026-12-07 · Four new picture options

All four are off unless you turn them on, and with them off the game looks exactly as before.

- **Texture Filtering** (Extended → Graphics → Video, after Render Scale): Off, 2x, 4x, 8x or 16x. Ground, roads and floors seen at a slant stop shimmering and crawling as you move. Surfaces you face straight on look as they always have. Higher numbers smooth steeper slants and cost a little more.
- **Edge Smoothing** (Video, after Texture Filtering): softens the jagged stair-step edges on walls, trees, fences and characters, for much less than Render Scale costs. Names over heads stay sharp.
- **HDR Lighting** (Extended → Graphics → Lighting, after Shadow Distance): needs Dynamic Lighting on. Spells, glowing weapons and fires can now light characters and things brighter than their own colour, fading softly toward white instead of stopping flat. Sunlight and your own light stay as they were, and anywhere no light is that strong looks the same as before.
- **Glow** (Lighting, the last row): the brightest things on screen (fires, spells, the sun, brightly lit spots) give off a soft glow. Names over heads don't glow. With Edge Smoothing or Glow on, names are drawn over spell effects instead of under them.

## 2026-12-07 · Capes on hunched races

- **Capes now lie down a hunched back.** On a race whose back leans forward to its shoulders (most of all the ratman), a cape used to stand up behind it like a board, its collar well off the shoulders. It now comes down the back as it does on a human.
- **Capes no longer sink into the ground** on races with low hips (the ratman, the kobold, the aviaks): the bottom of the cape now ends at the feet.

## 2026-12-07 · Buy all available ranks of a mastery

- **New choice when you buy a mastery rank: Buy all available ranks.** In Class Mastery, open a rank you can buy and press Buy: when the mastery has more ranks after it and your points pay for at least two, you get three choices, **Yes**, **Buy all available ranks** and **No**. Buy all buys that rank and then the ranks after it, one at a time, while the window shows "Buying mastery...".
- It buys only the ranks whose requirements you met when you made the choice. If the ranks it buys raise a stat (or your points spent) enough to open a further rank, that rank is left for you to buy yourself. Example: 100 base CHA meets Beauty 1 and 2, so it buys those two, even if they raise your CHA to what Beauty 3 needs.
- It stops at the first rank you can't buy or can't pay for. Master Classes and removing a mastery keep the usual Yes/No question.

## 2026-12-07 · Improved Water

- **New option: Improved Water** (Extended → Graphics → World, last row). Off by default, the game's water as it always was.
- **On, lakes, rivers and the sea come alive**: small ripples move across the water, the sun glints on them, the water reflects the sky and the walls, docks and hills beside it (most when you look along it), and it fades into the sand where it is shallow, with a little foam at the shore.
- Only flat water surfaces change; waterfalls, lava, slime and swamps look as before. Swimming and everything else play the same.
- It is built to cost little: the rest of the world draws exactly as before, and the extra work happens only while water is on screen. Turning it on, the zones around you pick up the new water one at a time over a second or two.

## 2026-12-07 · Hide mercenary names

- **New option: Mercenary Names** (Extended → UI → Name Plates, the last row). **Show** draws every mercenary's name as before. **Hide Others** hides other players' mercenaries' names and keeps your own's. **Hide All** hides every mercenary's name, yours too. The "<Name's Mercenary>" tag under the name goes with it.
- Pets, players and creatures keep their names whatever you pick. You can still target a mercenary, and the target window still shows its name.

## 2026-12-07 · No crash when the graphics card refuses a piece of the world

- **The game no longer stops with "Buffer with 'group vertices' label is invalid" (or 'group indices').** When the graphics card turns down a piece of the world (most often short of memory, around a texture pack or just after the game got its graphics back), the game now makes its graphics again in place, as it does after a driver reset, and goes on. If it happens again within a minute, the game handles it as it already handles a driver that keeps resetting.

## 2026-12-06 · Two dyes for the Swarming Death

- **The Red Swarming Death takes two colours: one for its cloud, one for the little face and hands inside it.** The Pet Groomer asks which to dye (the cloud, the face and hands, or both), and each keeps its own colour: dye only the face and the cloud stays as it was.
- **A dyed face and hands now show their colour.** Before, a dye on them only darkened them, and a blue or green one made them all but vanish; now they glow in the dye's colour, as faint as they always are.

## 2026-12-06 · Spell Effects: more spell visuals at once

- **New option: Spell Effects** (Extended → Graphics → Lighting, after Particles). A slider from 24 to 96 sets how many spell visuals can play at once. The default is 64.
- **24 is the PS2's own numbers**: spells look exactly as they do on a PS2, which shows 24 at a time, so in a busy fight some spells show no visual.
- **Above 24** more spells show at once, with more particles, and your own spells come first: when every place is taken, your spell replaces the oldest of someone else's, and in a crowded fight other players' effects thin out before yours do. 96 shows the most and costs a little more of your computer's time.
- On a server that supports it, setting it above 24 also lets the server send a few extra PC-only spell visuals.

## 2026-12-06 · The Windows graphics crash, round two

- **The graphics crash on Windows with Vulkan** ("SwapchainAcquireSemaphore ... still in use by a SurfaceTexture") could still happen in rarer cases after the earlier fix today. Where it would have crashed, the game now sets up its graphics again and keeps going.

## 2026-12-06 · Another graphics crash fixed

- **Fixed a crash when the graphics driver resets** ("RenderBundleEncoder::finish ... Parent device is lost"), seen on AMD cards. The game now recovers its graphics and keeps going, as it already did when it noticed the reset first.

## 2026-12-06 · A graphics crash on Windows fixed

- **Fixed a crash on Windows with Vulkan** ("Trying to destroy a SwapchainAcquireSemaphore that is still in use by a SurfaceTexture"). After the graphics driver hiccupped, resizing the window, alt-tabbing or the game recovering its graphics could crash the game. It now rebuilds the window's drawing surface instead.

## 2026-12-06 · Mercenaries below Inventory

- **Mercenaries** now appears directly below **Inventory** in the main menu on servers that offer it.

## 2026-12-06 · No rain at character select

- **Logging out in a storm no longer leaves the rain and wind playing** at the character select screen and the server list.

## 2026-12-06 · Stack counts on buff icons

- **A buff or debuff that stacks now shows its count on its icon**, at the top right in gold, in the Buff Window (Extended → UI → HUD → Buff Window). The Mythic Sky Twins' hardening is the first to use it: each raider's effects show each twin's colour and stacks.

## 2026-12-05 · Auto-cast knows more attacks and heals

- **Auto-cast now treats these as attacks:** Melodic Blades, Suffocating Sphere, Caltrops, and the rogue's Rush, Assault, Mug and Ambush.
- **Auto-cast now treats Bind Wounds and Wild Growth as heals.**
- A slot already set to auto keeps its old setting: right-click it twice (off, then on), or type `/autocast <spell> attack`.

## 2026-12-05 · Auto-cast knows the bard's armor debuffs

- **Clashing Verses, Crashing Verses and Jarring Verses are attacks to auto-cast**: they go at your foe in a fight, not at you or a friend as a buff. The same goes for Heavy Arms and Lumbering Arms. A slot already set to auto keeps the old setting: right-click it twice (off, then on), or type `/autocast Clashing Verses attack`.

## 2026-12-05 · No crash from a stylus or mouse on Android in the browser

- **The browser game no longer stops on some Android phones and tablets** when a stylus, or a mouse connected to the phone, lifts without a button change.

## 2026-12-05 · No crash after the graphics card resets

- **The game no longer crashes right after recovering from a graphics reset** (a driver reset, a sleep and wake, a browser's graphics restart). Every creature is rebuilt on the new device at once.

## 2026-12-04 · Optional second item quickbar

- Set **Extended → UI → HUD → Item Quickbars** to **2** for four extra slots. Open an item's **Prepare** menu to choose a slot in **Bar 2**. Your second bar's assignments are saved per character on the device. In `/hud`, drag **Utility Bars** to move both bars together.

## 2026-12-04 · A separate filter for raid chat

- **Raid** has its own filter under **Extended > UI > Chat Tabs**. Raid chat goes to Main until you assign it to a tab.

## 2026-12-04 · Mercenary roster menu

- On mercenary-enabled servers, open **Mercenaries** between Character and Inventory. Browse your three mercenaries with the arrows or L1/R1. Stance, Movement and class-specific Mode are on the overview; Build contains tags, path information, pets, earned were forms, names and armor visibility. Spellbar and Gear open the existing mercenary windows. Mouse, touch and controller use the same choices.

## 2026-12-04 · Texture packs load gradually on creatures

- Texture pack files and cache entries load in the background. Creatures can appear with the game's own textures while their replacements upload over several frames. When a pack changes, nearby zones update one at a time using their existing geometry. Bug reports include texture pack settings and can show whether a freeze happened while updating creatures or textures.

## 2026-12-04 · Auto-cast knows debuffs

- **Debuffs such as the shadow knight's Malice now count as attacks for auto-cast**, not buffs.

## 2026-12-04 · Crash reports keep the first error

- When the game hits two errors at once, the crash report now keeps both instead of only the second, so we can see what actually went wrong.

## 2026-12-04 · Auto-cast knows curses and taps

- **Shadow knight curses and taps now count as attacks for auto-cast**: Pain Touch, Deadly Grasp, Death's Embrace, Harm Touch, Tap Strength and the Blood- taps. Before, only their Combat Mastery versions (such as Pain Touch +) did.

## 2026-12-04 · Place your touch controls

- On Android or a mobile browser, turn on **Options > Extended > Touch Controls > Layout > Move Touch Pad**, then return to the game.
- Drag either joystick or any individual button to where your thumb rests. Pinch with two fingers to resize the controls.
- Tap **Save** to keep the layout and lock it for play. **Cancel** restores your last layout. **Reset** previews the default positions and sizes.

## 2026-12-04 · Long item text is in pages

- **An item window with more text than fits now says "Page 1/2" at the bottom**, with an arrow on each side. Before, it said "Wheel for more 11/14", which was easy to miss.
- **Click or tap the right arrow for the next page, the left arrow to go back.** Clicking the words "Page 1/2" also goes to the next page, and back to the first after the last.
- The mouse wheel turns a page a notch. On a phone or tablet, drag up or down over the text. On a controller, **□** still turns the page, and its button shows beside "Page".
- A creature's details window (right-click a creature) uses the same pages.

## 2026-12-04 · The map names Tunaria's dark corner

- **The dark block in the bottom left of Tunaria's full map is now labelled "Frontiers".** That corner is where the Dead Hills lie. They have a map of their own (press **Places** on the full map to see it), so Tunaria's map leaves the corner dark. The other dark edges are open sea and stay unlabelled.

## 2026-12-03 · Find camps for your level on the map

- **The full map has a new Level button** (or press **L** with the map open). Type a creature level, such as 44, and press Enter. Every XP camp with creatures of that level lights up in gold with its name, even zoomed out, and the other camps fade. A line under the map's title says how many camps are lit.
- Press Level again to change the level. Clear the box and press Enter to turn the filter off.
- On a controller, type **/camplevel 44** in chat to set it, or **/camplevel** on its own to clear it.

## 2026-12-03 · The bank compares gear on hover

- **The bank's Bags view now compares gear when you point at it.** Point the mouse at an item on either side and its description shows, with the comparison against what you're wearing under it, the same as in your inventory's Bags. Before, the bank only described the item you had clicked, and never compared it.
- **Gear you can't wear is now darkened and framed in red**, in the bank's Bags view and in your inventory's Bags view, so the items that matter to you stand out. The red tint it was meant to have never showed.

## 2026-12-03 · Auto target can leave a friendly target

- **New: Options → Extended → Combat → Auto Target Swap** (off unless you turn it on). With Auto Target on, it moves your target off a friendly one, such as your mercenary, a group member or a merchant, when a creature attacks you. It targets the nearest creature that is hitting you.
- A creature that is hitting only your group or your pet doesn't pull your target away, so a healer stays on the friend they are healing. A creature you have targeted is never swapped.

## 2026-12-03 · Auto-cast heals your group

- **Clerics, druids and shamans: a heal set to auto-cast now heals your group too.** It goes to whoever is lowest below half health: you, a group member, or your mercenary. It skips anyone out of the heal's range, and anyone who already has that heal over time on them.
- A group heal set to auto-cast fires when anyone in your group drops below half health, not only you.
- Don't want this? Turn off **Options → Extended → Combat → Auto-Cast Group Heals**, and your auto heals go back to healing only you. Other classes' auto heals still heal only themselves.

## 2026-12-03 · The minimap keeps the dungeon view

- **The minimap no longer flips to the surface map in dungeons open to the sky in places**, such as the ruins just inside Guk. Once it shows the dungeon's floors, it keeps them until you have been out under open sky for about 5 seconds (it was 2).

## 2026-12-03 · Undead nukes count as attacks

- **The cleric's and necromancer's undead nukes now count as attacks** (Disrupt Death, Torment Death and the others whose text reads "Magical energy assaults undead creatures"). Auto-cast and Attack With Abilities now start your auto-attack with them, just as with any other nuke.
- **An ability you set to auto-cast as an attack** (**/autocast <name> attack**) now always starts your auto-attack when it fires, whatever its text says.

## 2026-12-03 · Auto-cast starts your auto-attack

- **An attack ability set to auto-cast now starts your auto-attack**, the same as pressing it yourself, when Attack With Abilities is on (Extended > Other > Combat). Before, an auto-cast Disrupt Death, nuke or strike left your auto-attack off.

## 2026-12-03 · Size the minimap's tooltip

- **The minimap's tooltip shows the full card again**: a quest giver's quests, what they say and their rewards, a camp's levels and drops, a coach's routes. Today's one-line tooltip is gone.
- **Make the tooltip bigger or smaller.** Turn on Move HUD (**/hud**, or **Options → Extended → HUD Layout**). A sample **Map Tooltip** card shows beside the minimap. Drag one of its corners to resize it, from 50% to 200%. The whole box scales, text included.
- The tooltip still opens beside the minimap, level with the mark under your pointer, so it can't be moved. Its size is saved with your HUD layout, and **Reset** puts it back to 100%.

## 2026-12-02 · Chat text size

- **Make the chat text bigger or smaller.** **Options → Extended → UI → Chat** has a new **Chat Text Size** row. Each press of left or right changes it by one, from 14 to 32. The game's size is 21.
- It changes every chat window at once: the main chat box and any tabs you have pulled out into their own windows, and the line you type in. The rows grow or shrink with the text, so long lines wrap to fit, and Chat Rows still decides how many lines show.
- It works with a controller and on a computer, and it is saved with your other options.

## 2026-12-02 · Quick chat on your spell bars

- **Put any quick chat line on a spell bar** and use it like a spell: with its key, a click, or ○ on a controller. Good for emotes, /follow and the things you say often.
- To add one, open the quick chat (**Z**, or **L2** on a controller) and hold the line's direction to edit it. Choose **Put on Spell Bar** (under **Done**). Then click an empty slot on your spell bars or press that slot's key. On a controller, select the slot with the d-pad and press **○**. **Escape** or **△** cancels.
- A macro gem shows as a blue gem with the line's name on it. On a computer, hold it down for two seconds to pick it up, like a spell gem. Then click another slot to move it, or right-click away from the bars to take it off. Putting the same line on its slot again also takes it off.
- Macro gems only go on empty slots. If you memorize a spell onto a macro gem's slot, the spell takes it.
- Type **/macrogem** to list your macro gems, or **/macrogem clear 3** to take gem 3 off. Macro gems are saved for each character on this computer. The server doesn't keep them, so another computer won't show them.

## 2026-12-02 · Sort your bank

- With **Inventory Style** set to **Bags** (**Options → Extended → UI → Inventory**), the bank's **Items** page has a new **Sort** button under **Filter**. Click it, or press **○** on a controller, to go through **Bank Order**, **A-Z**, **Z-A** and **Type**. The bank remembers your choice.
- **Type** puts gear first, grouped by where it is worn from head to feet (helms together, chest pieces together, legs together, boots together and so on, then weapons, shields and held items), A-Z within each group. Then come quest items, then gems, then everything else.
- Quest items are the game's best guess: items a quest asks for, and NO TRADE items that are not food, drink, potions, scrolls or crafting parts.
- Sorting only changes how the bank is shown to you. Nothing moves on the server, and taking an item out works as before. The inventory's side of the bank page keeps your **Bag Sort**.

## 2026-12-02 · Dyes show on the swarm pets

- **A dyed Red Swarming Death now shows its dye.** It is drawn as a cloud of particles, so the Pet Groomer's dye had almost nothing to colour; now its swarm takes the dye's colour. The same goes for the other swarm-bodied pets. A very dark dye gives a dim, dark swarm rather than an invisible one. Other pets look as before.

## 2026-12-02 · Spell buttons that stayed dark

- **A spell button no longer stays dark after its recast.** Sometimes, after a lag spike or a moment with the game in the background, a button kept its dark lock after the spell was ready again (it still cast). Now the lock clears on its own about a second after the recast ends.

## 2026-12-02 · Freezes named in bug reports

- **A bug report (F3 or /bug) now tells the GMs about your recent freezes**: if the game stood still for a second or more in the last half hour, the report says when, for how long and what the game was busy with. That helps track down freezes like Freeport's while the Turkey King is up. Send a report right after one. Nothing is sent unless you send a report.

## 2026-12-02 · Auto-cast for the monk's Form of the Master

- **Form of the Master can be set to auto-cast** like any other buff: right-click its row on a quick bar (long press on a touch screen). The client read "Form of" in its name as an illusion, and those can't be made auto. A form that changes how you look still can't.

## 2026-12-02 · Hide mercenary numbers

- **Mercenary Numbers**: a new switch in Options > Game, under Damage Numbers. Turn it Off to stop seeing your mercenaries' damage and healing numbers, damage from pets your mercenaries summon, and the heals other players' mercenaries land on you. Your own numbers, your pet's, and the hits you take stay, and the DPS meter still counts your mercenaries. It is On until you turn it off; pick Save Changes to keep it. Heals from pets your mercenaries summon, and other players' mercenaries' heals over time, still show. The switch is there only on servers with mercenaries. Hiding damage from your mercenaries' pets needs the server update that goes with this.

## 2026-12-02 · No wait for the Christmas decorations' art (PC)

- **The PC client now reads the Christmas decorations' art in the background**: the globes on Freeport's tree, the presents' wrapping paper and the tinsel. Before, the game stopped and waited while it read them from your disc on your first moment in the world, which could hold the picture still for a moment, longest on a hard drive. They look the same as before. The web page already read them in the background.

## 2026-12-02 · Auto-cast for the kerran's Claw

- **The kerran's Claw can be set to auto-cast** again like any other attack: right-click its row on a quick bar (long press on a touch screen). Its description says it hits harder "as it grows", and the client read that as a size spell, which can't be made auto.

## 2026-12-01 · Resize damage and healing numbers

- **You can now make the floating damage and healing numbers bigger or smaller**: go to **Extended > UI > Interface Size**. There are four sliders: **Damage Dealt %**, **Damage Taken %**, **Healing Done %** and **Healing Taken %**. Each goes from **50% to 200%**, starts at **100%** (the size they are now), and changes the next number you see.
- Numbers from your pet and your mercenaries count as **Damage Dealt** and **Healing Done**. So does healing yourself.

## 2026-12-01 · Laptops with two graphics chips

- **The PC client now asks for the faster graphics card** when a computer has two, such as a gaming laptop. Before, it could use the slower built-in graphics instead, which can mean fewer frames a second in crowded places like Freeport. The web page hasn't changed.
- Support reports show which card the game is using. Want the built-in graphics instead, to save battery? Set the environment variable `WGPU_POWER_PREF` to `low` before starting the game.

## 2026-12-01 · Mail between Vanilla and Sandbox

- **Mail works between the two servers**: write to **v.Name** for someone on Vanilla or **s.Name** for someone on Sandbox, the same names you use in tells. A name on its own still means someone on your server. **Reply** and **Reply All** go back to the right server, and one letter can go to people on both.
- **Mail to the other server is text only**: items and tunar can't be sent there.
- **The Board of Memories is one board on both servers**: you can see and write to everyone on it, and manage your own characters, from either server. Letters go to all of their characters that can get mail, on both. If someone shows a character from the other server, you'll see it as v.Name or s.Name.
- **The board's window works after server updates again**: you no longer get the plain menus if you were online when the server was updated.
- This needs the server update that comes with it.

## 2026-12-01 · Christmas decorations: steady while you zoom

- **The Christmas tree's lights and ornaments no longer flicker as you zoom**: the fir's needles used to cut each light's glow and bite into the glass ornaments, a different cut at every step of the zoom. The glows and ornaments now sit just in front of the boughs, the same size on screen. The same goes for the lights on Freeport's walls, the well and the stalls.

## 2026-12-01 · String of Lights: steady while you zoom

- **The String of Lights cape no longer flickers as you zoom the camera in and out**: the cape used to cut each bulb's glow with a hard edge wherever you looked along it (over the shoulders, round its sides, down its back from close above), a different cut at every step of the zoom. The glows now sit in front of the cape, the same size on screen.
- **Its cord and bulbs hold still while the camera moves**: they were drawn a few millimetres off, a different way each time the camera moved, which made the thin cord and the small bulbs shimmer. Far out in the world (Freeport, for one) this showed most. The same steadiness reaches every other particle, spell bolt, weapon trail and holiday decoration.

## 2026-11-30 · Quest marks over crowded givers

- **A quest giver's "!" or "?" is no longer hidden by a creature standing in front of him**: with Overlapping Names at Hide (the default), a nearer name that overlapped the giver's used to win, and the giver's name went with his mark (Grand Defiler J`Narus behind his Spectral Servant, for one). Now the marked name is kept and the nearer one is hidden instead. Overlapping Names at Show draws both, as before.

## 2026-11-30 · Board of Memories: a form to register

- **Registering has a form**: choose **Register a character** at the Board of Memories and pick your old **server**, then type your **character name** and, if you like, your **guild**. Before, the board only asked for your name in chat, which was easy to miss, so it looked as if nothing happened. Pick **Another server** if yours isn't listed. If something can't be accepted, the form says why and keeps what you typed.
- **Add an alt** uses the same form, with your main's server and guild filled in. Change them if your alt's were different.
- This needs the server update that comes with it.

## 2026-11-30 · iPhone and iPad: no crash entering the world

- **The page no longer stops on iPhones and iPads as you enter the world** with Sun Shadows or Light Shadows on ("setPipeline: validation failed"): on those devices both shadows are left off for now, whatever the options say, while we find which part Apple's browser refuses. Everything else draws as before.

## 2026-11-30 · Auto-cast: taunting shouts

- **Auto-cast fires the warrior's shouts again** (Taunting, Provoking, Baiting, Inciting and Goading Shout): their "Increase Hate" read as a buff, so auto-cast cast them at you and switched them off. They are now attacks, fired at your target in a fight like the other taunts. If you had turned one off, mark it auto again.

## 2026-11-30 · Map: Quintashi's camps

- **The World map no longer says Quintashi is a rare** at the Kerran Priests, the Hama Dryads of the Abyssmal Sea and the southern Kerrans: he never spawned there. His lair still shows him.

## 2026-11-30 · Lighter PS2 particles

- **Faint particles cost less to draw** (Extended > Particles at PS2, the default): the Red Swarming Death's swarm, flies, smoke and the like no longer make the PS2 blending work over the whole screen when one of them is behind the camera. The picture is exactly the same. If the swarm still slows your game a lot, Particles at Exact is lighter still.

## 2026-11-29 · Board of Memories: find old friends

- **Find the people you used to play with**: a new board by Freeport's well, the **Board of Memories**, lists who players were on older servers. Choose **Find old friends** to read it: filter by any mix of name, guild and server with **□** (Q), and sort with **○** (C) or by clicking a heading. Sorting keeps the earlier order for ties, so sort by guild and then by server to group each server's guilds.
- **Write without knowing who they are now**: choose a name and then **Mail them**. Your letter goes once to every character on their account that can get mail. You won't see who they are here unless they reply or choose to show it.
- **Add yourself**: choose **Register a character** at the board and enter your old name, server and, if you like, guild. **My characters** is where you add alts and show or hide your character here. It is hidden until you show it.
- **Watch for names in red**: the number beside a red name is how many accounts say they were that character. Check who you are talking to before you trust them.
- This needs the server update that comes with it.

## 2026-11-29 · Auto-cast: Provoke, stances, resist buffs

- **More abilities can be set to auto-cast**: Provoke is taken for an attack (it is used on your target in a fight), and stances such as the warrior's Fortitude and self buffs with "resistance" in their name (Elemental Resistance) are taken for buffs kept up. Before, auto-cast could not tell when to use them.

## 2026-11-29 · Missing worlds are rebuilt as you enter

- **A missing world no longer has to log you out** (browser page): if your browser loses its saved copy of a world, such as the Neriak Duel Arena, the game now tries to build it again from your disc and finish taking you there. The loading screen can stay up longer while it does. If it can't be rebuilt, you're still logged out, and the message says why.

## 2026-11-29 · Play right after the page opens

- **Pressing Play before the game has finished downloading works** (browser page): the page now waits for the game to finish loading and then starts it, instead of stopping with "Cannot read properties of undefined (reading 'boot')". The same goes for the model viewer's button.

## 2026-11-28 · Key names on your spell bars

- **The whole key shows on each slot** (PC interface): key names on the spell bars are now smaller and stay in the top half of the slot, so a slot on **Shift+1** says **Shift+1** instead of a big **S..** that hid the number. Longer combinations use one letter for each held key, so **Ctrl+Shift+1** shows as **C+S+1**, and long key names are shortened (**PgDn**, or **M4** for Mouse 4). You can still make them smaller with **Hotkey Label Size %** under **Options → Extended → UI → Interface Size**. It now sets the largest size, so near 100% you may not see a change.

## 2026-11-28 · Wisp mercenaries

- **A Wisp mercenary looks like a Wisp**: a mercenary of the Wisp race now shows its wisp glowing in its helm's place with its armour around it, as a Wisp player in its Raiment does, instead of a plain human body. This needs the server update that came with it.

## 2026-11-28 · Controllers on Android's browser

- **Pads on the web page on Android read right**: in Chrome (and other Chromium browsers) on Android, a controller the browser does not know by name (many 8BitDo pads in D-input mode, DualShock 4 copies, generic pads) now has its right stick, its d-pad and its buttons where they belong. Before, the right stick's up and down could come from the wrong axis, the d-pad could do nothing, and the face buttons could be swapped.

## 2026-11-28 · Auto-cast sees every buff

- **Auto-cast buffs stop recasting when you carry many buffs**: a buff set to auto-cast (buff) is now seen as up even when it is your ninth buff or later (the game's own strip shows eight), so it is no longer cast again and again while it is on you. This needs the Buff Window (Extended > UI > HUD), on by default.

## 2026-11-28 · Dyed shields

- **Shield dyes show**: a shield dyed at the dyer now takes the dye's colour the way armour does. Before, a dye only tinted a shield's grey metal a quarter of the way, so a dark or deep colour left it looking undyed. Weapons are tinted as before.

## 2026-11-28 · No speed-up jumping into walls

- **Jumps keep your run speed**: jumping into a wall, a rock or up a slope no longer makes you slide along it faster and faster while you are in the air. In the air you now carry the speed you jumped with, as you do in the open.

## 2026-11-28 · Quiet bank pages

- **No din when turning a bank page**: turning the bank to its next or previous page plays its one click again, not a sound for every item leaving and arriving.

## 2026-11-28 · Target rings on signs

- **Rings at the sign, not in the dirt**: targeting a sign or a statue that the server stands an invisible body in (Isle of Dread's Graumord signpost), the target and con rings now sit up at its face instead of lying on the ground at its foot.

## 2026-11-28 · Heroic Nagafen’s cinder pools

- The damage circle around each cinder pool now has a bright red rim.

## 2026-11-28 · Mercenary surnames

- **Surnames for mercenaries**: on a server that has them, `/merc [name or 1-3] surname <surname>` gives your mercenary a surname, shown after its name on its name plate and in its details box, as a player's surname is; `/merc [name or 1-3] surname clear` takes it off.

## 2026-11-27 · A merc's Master Class on its target window

- **Master Class shown**: considering a mercenary that has a Master Class (Sorcerer, Templar and the like) now shows it where its class was, as a player's does; a healer's Defensive or Offensive stays beside it.

## 2026-11-27 · Mobile defaults to 30 FPS

- The Android app and mobile browsers now start at 30 FPS to reduce power use during play. You can choose 60 or Display under **Options > Extended > Graphics > Video > Frame Rate**. The game honors your saved choice.

## 2026-11-27 · DPS meter: damage taken, every merc, how many lines

- **Damage taken**: on a server that counts it, **DPS Meter Columns** has a new choice, **DPS + Taken**, showing the damage each player took a second (**DTPS**) beside their DPS, so a tank can see whether a change cuts what they take; **DPS Meter Sort** (or `/dps taken`) ranks the meter by it. A merc's damage taken is part of its owner's line, or its own row with **Mercs as Own Rows**.
- **Every merc has a row**: with **Mercs as Own Rows** on, each merc out in your group shows on the meter from the start of the fight, even before it has done anything, so a healer merc no longer goes missing from the damage view.
- **DPS Meter Lines** (Extended → UI → DPS Meter): how many rows the meter shows, **All** (as many as fit, the default) or **5** to **25**. The wheel and a click still page through the rest.

## 2026-11-27 · Mouse buttons and the wheel in Key Bindings

- In **Options → Controls** a row's key can now be a mouse input: the middle button (**Middle Mouse**), the side buttons (**Mouse 4**, **Mouse 5** and more) or the wheel (**Wheel Up**, **Wheel Down**): pick the row's key, then click or scroll. A wheel notch is one tap of the row (on Autorun it turns autorun on and off) and no longer zooms; an unbound wheel still zooms as before. Mouse binds work in the world only, not over the chat box, the minimap or an open window, and the left and right buttons stay as they are.

## 2026-11-27 · Foliage Distance

- A new **Foliage Distance** row in **Options → Extended → Graphics → Foliage** draws the grass and plants farther out: **Retail** (the game's, exactly as before, the default), **1.5x**, **2x** or **3x** (2x the most in the browser and on phones). Farther out the plants grow in gradually toward the edge as you run, instead of ending at a ring; 3x with 3x Foliage Density costs the most.

## 2026-11-27 · Map camps show their creatures' levels

- **The map's camps** show the levels of the creatures there now, not the guide's: the Salt Mine's siloths said 45-50 while they were 39-41.

## 2026-11-27 · Cures are no longer auto-cast attacks

- **Auto-cast** no longer turns a cure into an attack: right-clicking an Antidote, Curative, Purity or other spell that removes poison, disease or harmful effects used to make it an Attack (or a Buff) slot fired at your foe or at yourself for nothing; now it says it can't tell when to use it, and casting one at a friend no longer starts your auto-attack. Poison and disease attacks are auto-cast as before.

## 2026-11-27 · Mouseover Casting for utility spells

- **Mouseover Casting** (PC interface) now also sends your targeted **utility spells** to the pet or groupmate under the mouse: invisibility, illusions and glamours, cures (Antidote, Curative, Purity) and a few heals and buffs it missed before (Bind Wounds, Wild Growth, Forest's Succor, Tracker's Wisdom). Charms, lulls, calms, roots, pickpockets, gates and resurrections still go at your target, and auto-cast still never casts utility spells on its own.

## 2026-11-27 · Mail an item with no message

- A tell-gram that carries an item or tunar now sends with just a recipient and a subject: the message box can be left empty. Before, Send refused it (the only sign a red line in the chat behind the window), so the attachment seemed not to take. A gram with nothing attached still needs a message, as before.

## 2026-11-27 · Field of View

- A new **Field of View** slider in **Options > Extended > Graphics > Video** lets you see more of the world around you: from 45 up to 95 degrees in steps of 5. The original game's view, 55, is the default, so nothing changes until you move it.
- It works in first and third person and as you move it. A wide window still shows more at the sides as before, and everything at the edges of the wider view is drawn: creatures, plants, name plates, shadows and effects. Targeting picks the same creature it always did.

## 2026-11-27 · Feet on Slopes on stairs and steep ground

- **Feet on Slopes** no longer flips your knees backwards or twitches your legs on stairs and steep ground: the knees stay bent forward, each foot follows a step up or down smoothly, and the fit no longer switches off and on between steps.

## 2026-11-27 · Trade items to your mercenary

- You can now hand items to **your own mercenary** with the ordinary trade: target it and press **Trade**, as you would with another player. The trade window opens at once with your merc already accepting; put in what you want it to have and accept. The items go into its inventory, the same as giving them through its own window (what its window would not take, it will not take here either, and it takes no tunar).
- Another player's mercenary, a pet or an NPC still cannot be traded with. It needs the server's update (live).

## 2026-11-27 · A custom race's looks at Customize Character

- **Customize Character** (at character select) now shows a custom race's own appearance options, as at creation: its body variants, colours and textures. Pick and accept them there; colours you saved before come back when the body you pick has those parts. It needs the server's update (live).

## 2026-11-27 · Crash reports say when the page ran out of memory

- When the browser page stops with **"RuntimeError: unreachable"** because it was refused memory, its crash report now says how big the game's memory was and how much it had asked for, so the GMs can tell a game that grew out of control from a computer with no memory left to give (several windows multiboxing on one machine).
- The page's memory line in the log now comes at once when the game's memory has grown a lot, not only every ten minutes, and on WebGL2 it no longer shows a falling, negative count of graphics buffers.

## 2026-11-26 · Feet on the ground on hills

- Characters no longer sink their feet into hills. Going up or down a slope (or standing across one), a troll's, an ogre's or anyone's uphill foot used to go into the ground, knee deep on a steep hill. Now each foot stands on the ground under it: the body is lowered to the downhill foot and the uphill knee bends. This is for you, other players and the NPCs that walk on two legs.
- It is on by default. If you prefer the original game's look, turn off **Extended > Graphics > Characters > Feet on Slopes**.

## 2026-11-26 · Windows: no crash at start in the OpenGL setup

- On Windows the client no longer asks for OpenGL when it starts: it uses Vulkan or DirectX 12, as it already drew with. On some machines (an AMD Radeon Vega 8 among them) Windows' OpenGL setup could close the game while it was starting, even though the game draws with Vulkan.

## 2026-11-26 · Bank pages from the bank window

- At the banker, on the **Items** page, you can now turn your bank's page without typing **/bank next**: press **R1** for the next page and **L1** for the one before (**Page Down** and **Page Up** on the keyboard). With **Inventory Style** set to **Bags** there are **Page** buttons under the bank's grid too, to click or tap. The chat says which page you are on, and the bank's side starts again from its top.
- On a server whose bank has no pages, the server just tells you so.

## 2026-11-26 · A creature's details and loot chart

- **Right-click a creature** to see its details in a window at the top of the screen: its level, class, how it cons to you and its hit points, then what it can drop, grouped as what it carries, its loot tables, its region's drops and quest items, each with its chance a kill (**every kill**, **common**, **uncommon** or **rare**, and the percent). The chances are read from the same tables its corpse rolls with, so the chart shows what *can* drop, not what will. Your own quest's items say so.
- The mouse wheel scrolls a long chart; click its **x**, or press **Escape** or **△**, to close it. Townspeople, players, pets and corpses are right-clicked as before.
- Only on servers that offer it (eqoaclassic's Heirloom); elsewhere a right-click is as it was.

## 2026-11-26 · A kappa's shell over its robe

- A **Kappa**'s shell stays its own: a robe, a tunic or a breastplate goes on its front, sides and arms, under the shell, instead of being stretched across the shell's back.

## 2026-11-26 · A Wisp in its raiment shows no skin

- A **Wisp** wearing its gear (Wisp's Raiment) no longer shows a human's skin through its armour or robe: where a robe or a tunic is cut open (a female Wisp's robe at the chest, a tunic's bare arms) there is nothing, as everywhere else on a Wisp.

## 2026-11-26 · Surnames on name plates

- On a server that has them, players can take a **surname** with `/surname <name>` from level 20. The client now shows it after the player's first name **over their head** and in the **details box** (□ on a player), for example *Cora Stoneheart*. Pets and mercenaries are unchanged. On a server without surnames nothing changes.

## 2026-11-26 · See each merc on the DPS meter

- New option **Mercs as Own Rows** under **Options → Extended → UI → DPS Meter** (off unless you turn it on). On, each mercenary gets its **own row** on the DPS meter again, for example *Kel (Dab's merc)*, in the mercs' purple, ranked with the players by damage, healing or power, and its figures are no longer counted in its owner's row. Off, mercs stay part of their owner's row as now. **Hide mercs** still hides them all.
- It works in **Fight** and **Overall**. It needs the server's new update; on a server without it the row says so and the meter is as before.

## 2026-11-26 · Feed your merc from its inventory

- Food and drink you have given your **mercenary** now have a **Use** option in its inventory window (the **Carried** tab): the merc eats or drinks it right away, and gets the same health or power over time it would get eating or drinking on its own. A new meal replaces the one it is eating; a drink replaces the one it is drinking. Mercs with no power will not take a drink.
- Typing works too: `/merc use <item>` (for example `/merc use elven wine`, or `/merc Kel use jerky` with several mercs). It needs the server's new update.

## 2026-11-26 · M in a town opens the town's map

- Pressing **M** while you are in a town or city (Freeport, Qeynos, Neriak, Halas, Oggok and the others the map knows) now opens the map zoomed in on that town, like picking it from **Places**. Press **M** again (✕ on a controller) for the world map as you left it, and **M** once more to close. Outside towns, M opens the world map as before.
- Turn it off under **Options → Extended → UI → Map → Town Map First** if you would rather M always opened the world map.

## 2026-11-26 · The compare box no longer covers your bags

- With **Inventory Style** at **Bags**, the **Compare Gear** box now sits in the column to the right of the grid, at the bottom, instead of under the item you are on: it never covers the bag slots, so you can always see where you are in the row. In the Retail List it stays beside the list as before.

## 2026-11-26 · Save and load the HUD layout from Options

- **Options → Extended → UI → HUD Layout** now has **Save HUD Layout** and **Load HUD Layout**, beside **Move HUD** and **Reset HUD**, so you no longer need to type `/hud save` or `/hud load`.
- **Save HUD Layout**: shows **New Layout** (saved as *Layout 1*, *Layout 2* and so on) or, with left and right, one of your saved layouts to save over. Press ✕ (or click) to keep the HUD as it is now; the page says what it was saved as.
- **Load HUD Layout**: left and right pick a saved layout, ✕ puts it on the HUD. (It was called *HUD Layouts* under HUD Extras.) `/hud save`, `/hud load`, `/hud delete` and `/hud list` still work.

## 2026-11-26 · Bank as bags, with a filter

- With **Inventory Style** set to **Bags** (**Options → Extended → UI → Inventory**), the bank's **Items** page now shows your pack and your bank the same way: as grids of the items' icons, with stack counts, worn items framed in gold and what you cannot wear washed red, in your **Bag Sort** order. The selected item's description stays in the middle.
- New **Filter** under the description: **All**, **Equipment**, **Gems**, **Crafting** or **Consumables**, on both sides at once. Press □ (or click the button) to change it.
- Move around with the d-pad or arrows (right from your pack's last column goes to the bank, left from the bank's first column back), and ✕ or a click on the selected item moves it, the same as before. With **Retail List** the bank is unchanged.

## 2026-11-26 · Quieter sound

- The **Fx Volume** and **Music Volume** sliders under **Options → Sound** now go lower than before: below the old lowest step they go down in finer steps (half, a fifth, a tenth of it) before silence, so the game can be very quiet without being muted. Your saved volumes are kept as they were.
- New **Master Volume** under **Options → Extended → Other → Sound**: turns the whole game's sound down (music, effects, ambience and the menus' sounds together), from 100% (as before) down to 1% and off, with finer steps near the bottom.

## 2026-11-26 · Bestiary

- New **Character → Bestiary** (on servers that keep one): every kind of creature you have fought, listed by the zone it comes from, with how many you have killed and the day you first met it. Creatures in a heroic dungeon are listed under that dungeon. Turn the pages with **←** and **→** (or click the ends of the page line), and leave with **△** (Escape). It starts counting from the server's update, so creatures you fought before are not in it yet.

## 2026-11-26 · Drag the scroll bar's blue knob

- In the **chat box**, with its history up (scrolled back), **press the blue knob on the scroll bar and drag it**: the history goes with the mouse (or your finger), from the oldest lines at the top of the bar to the newest at its foot, so a long history is a quick drag away. Let go at the foot and the chat is live again. A click on the bar **above or below the knob** pages the history older or newer.
- In the game's **windows with a scroll bar** (the PS2-style windows, with the PC interface off), the same drag: hold the knob and move, and the list follows the pointer a row at a time.
- The bars look as ever.

## 2026-11-26 · No map on Night 4

- On the Plane of Sky's **Night Chain 4**, the isle whose floor has squares that are not really there, the **minimap** no longer shows the floor: standing on the isle it is blank and says *The sky hides the way*. The **map** (M) shows the isle as a plain square, so neither gives away which squares are false. Everywhere else both are as before.

## 2026-11-26 · Lore items at the auction house

- **Lore** items can now be put up for auction at a banker, like any other item: they are no longer greyed out in the sell list. **No Trade** and **No Rent** items still cannot be sold there.
- You still can only hold one of a Lore item: the auction house will not let you bid on or buy one while you already have one (in your pack, worn or in your bank), and tells you so.

## 2026-11-26 · Track a faction on screen

- New **Faction Tracker**: keep one faction's standing on screen while you play, without opening the faction window. It shows the faction's name and its standing as a **number** (red when negative, blue when positive), a **bar** (the faction window's own bar: red to the left, blue to the right), or **both**.
- To pick a faction, open **Factions**, press **✕** on a faction to see its standing, then **✕ Track** (or click it). Press **✕** on the tracked faction again to stop. You can also type `/track faction <name>` (part of the name works, for example `/track faction militia`) and `/track off`.
- The standing updates as it changes: kills, quests, everything that moves it. Your choice is kept for each character and is still there the next time you log in.
- Settings are under **Options → Extended → UI → Faction Tracker**: **Faction Tracker** (off until you pick a faction) and **Faction Tracker Shows** (**Number**, **Bar** or **Both**). The tracker sits above the DPS meter on the right, and you can move it with **Move HUD**. It needs the server's new update; on a server without it nothing is shown.

## 2026-11-26 · Click the Focus Target window to target it

- A **left click** (or a tap) on the **Focus Target** window now makes your focus your current target, the same as the Target Focus key. A focus that has left your view or died is let go of already, so its window is not there to click. There is no new controller button: bind **Target Focus** to one under Controls if you want it on a pad.

## 2026-11-26 · More foliage, and foliage that moves

- New **Foliage** page under **Options → Extended → Graphics**, both off unless you choose them:
- **Foliage Density**: **Retail** (the game's grass and plants, exactly as before), **2x** or **3x**. More plants grow on the same ground the game plants on, in the same mix, and the same ones every time you come back. The game's own plants are all still there; the extra ones are added among them. 3x costs the most on slower computers and phones.
- **Foliage Reacts**: **On** makes the grass and plants lean away from you and from the players and creatures walking through them, and spring back slowly once they have passed.

## 2026-11-26 · Yellow quest marks in the coach list

- In a coachman's list of stops, the **?** that marks a stop on a quest you are doing is now drawn **yellow**, like the quest marks over NPCs' heads, and sits at the end of the line after the period (for example *Get me a horse to Aviak Village.* **?**). It follows **Quest Markers** under **Options → Extended → UI → Name Plates**: turned off, it stays white.

## 2026-11-26 · Click a name in chat to send them a tell

- On the **PC interface**, the name at the start of someone's chat line (a say, shout, tell, whisper, group, raid or guild line) lights up under the mouse: **click it** and the chat line opens with `/tell <Name> ` already typed, ready for your message. Tags such as **[GM]**, **[OG]**, **[HC]** or **[AFK]** and a raid's **[L]**/**[H]** are left out, so the tell reaches them. NPCs' lines and the server's notices are not clickable.

## 2026-11-26 · Auto-cast takes the vampires' Feed

- A vampire's **Feed** can now be marked for **auto-cast** with a right click, a long press or ○/E held on its quick slot, like any attack: it fires off its timer in a fight, at your target. Before, auto-cast said it could not tell when to use Feed.

## 2026-11-26 · Guild roster rows and the minimap's name box

- The **guild roster** no longer draws one member's name on top of the next: a member of a race the game has no short name for (a froglok) used to leave the rest of the list one line short. Each member now has a row of their own.
- The box that names what is under the mouse on the **minimap** (an NPC's name, a camp, a coach) now always sits beside the minimap, never over it: to its left as before, or to its right when the minimap has been moved to the left of the screen.

## 2026-11-25 · Hide mercs on the DPS meter

- The **DPS meter** combines mercenary contributions with their owner's totals. The purple part of each bar shows the mercenary share. Turn on **Hide mercs** on the meter or under **Options → Extended → UI → DPS Meter** to exclude those contributions from Fight and Overall. The updated server sends the full breakdown for raids.

## 2026-11-25 · Self-only spell targeting

- Spells marked **Self** cast on you even when you have someone else selected. Casting keeps your current target selected.

## 2026-11-25 · Target of Target health bar

- Enable **Target of Target** under **Options → Extended → UI → HUD Extras**
  to see the name and health of your current target's target in a smaller
  version of the target bar. It starts off.
  Use **Move HUD** to drag it into place or resize it from a corner in either
  interface.

## 2026-11-25 · Mercs on their own DPS meter lines

- The **DPS meter** now gives each mercenary its own line, by its name and its owner's (for example *Kellasis (Cucumber's merc)*), with its own damage, healing and power given, ranked with the players by whatever the meter is sorted by. Merc lines are drawn a shade dimmer, with a fainter bar. Your own merc's line is tinted like your own. The pet row under your line now shows only your summoned or charmed pet. Overall keeps each merc apart, even if a player or another player's merc has the same name. This needs the server's new meter; on an older server the meter works as before.

## 2026-11-25 · Bags inventory and Compare Gear

- New **Inventory Style** under **Options → Extended → UI → Inventory**: **Retail List** (the game's tabbed list, as before) or **Bags**, which shows your whole pack as a grid of item icons, like the bags in EQ and most MMOs. Stacks show their count on the icon, worn items have a gold frame and a **W**, and gear your class cannot wear is tinted red. The grid shows how full your pack is (for example **16/40**).
- In the bags, move with the d-pad or click an item, then press **X** (or click it again) for the same choices the list gives: equip or use, inspect, quick slot, move, destroy (and Link Item, Give to Merc and Hide Look where they apply). **Move** picks the item up: put it down on another slot with **X**. The mouse wheel scrolls a pack bigger than the grid.
- **Bag Sort** lays the bags out by **Pack Order**, **Slot**, **Type** or **Name**: press **□** (Square) or click the Sort button over the grid to change it.
- New **Compare Gear**: select or hover over a piece of gear you are not wearing and a box shows its stats next to what you are wearing in that slot, with the difference in **green** (better) or **red** (worse). It compares with exactly what wearing it would take off: a two-handed weapon against your weapon and shield, a ring against a free finger (nothing) or the ring it would replace. **Bags Only** (the default) shows it in the bags; **Always** in the Retail List too; or **Off**.

## 2026-11-25 · Resize the minimap on the Controller interface

- The **Controller interface's minimap** can now be made bigger or smaller, the way the PC interface's HUD pieces are: turn on **Move HUD** (**Options → Extended → UI → HUD Layout**, or type `/hud`), then drag the small grip at a corner of the minimap. Its size is kept for the Controller interface (the PC interface keeps its own), and **Reset HUD** puts it back.

## 2026-11-25 · The web page starts again on older Edge and Chrome

- On Edge or Chrome version 131 (and other browsers whose WebGPU is that age), the page stopped with "Cannot read properties of undefined (reading 'description')" as the game loaded. It now starts and plays; updating the browser is no longer needed for it.

## 2026-11-25 · Wing beats stop with their creature

- A flying creature's wing beat (bats, the winged fiends, the forest qex and others) no longer keeps flapping in your ears after the creature is gone: it stops when the creature leaves, when you port, coach or zone away, and when it flies out of earshot.

## 2026-11-25 · Damage Taken colour, your own name plate, coach talk, minimap colours, faster sidestep

- **Options → Extended → UI → Number Colors** has a new row, **Damage Taken**: the colour of the numbers when a creature (or anyone else) hits you. Default keeps the game's yellow.
- **Options → Extended → UI → Name Plates → Own Name Plate**: turn it on to see your own name over your character, drawn like everyone else's. Off by default.
- **Options → Extended → Other → Movement → Coach Talk on Arrival** (off by default): when a coach sets you down, you talk to the coachman there at once, his travel list open.
- **Options → Extended → UI → Minimap Colors**: friendly NPCs' squares on the minimap are coloured by what they do: spell merchants, smiths, merchants, bankers, trainers, coachmen and quest givers, each with its own colour you can change (Default keeps the old colour). **Spell Merchants Shown → My Class** colours only the spell merchants who sell your class's spells. With a mouse, point at a square to see the NPC's name and what they do.
- **Options → Extended → Other → Movement → Strafe Speed**: **Match Forward** makes sidestepping as fast as running forward. **Retail** (the default) keeps the game's slow sidestep.

## 2026-11-25 · Untracked quests stay readable, flight sticks no longer turn you

- A quest you take off the quest tracker now stays plainly listed in the **Quest Journal**, in dark grey: the light grey it was drawn in before matched the journal's background, so the quest looked gone.
- A controller axis that sits off its middle from the moment it connects (a flight stick's throttle or slider, a wheel's pedal) no longer turns or moves your character on its own: it is ignored until you bring it back to its middle once. Ordinary gamepads work as before.

## 2026-11-25 · Optional FPS display

- The browser client hides its FPS counter by default. Toggle **Show FPS** under **Options → Extended → Graphics → Video** and choose **Save Changes** to keep your choice.

## 2026-11-25 · Controller chat on touch browsers

- Opening chat with a physical controller on a touch browser shows EQOA’s letter grid. Use the D-pad to move, ✕ to pick a letter, and R2 to send. Tap the chat box to use your device’s keyboard.

## 2026-11-25 · Healing and power on the DPS meter

- The **DPS meter** can now show **healing per second (HPS)** and **power given per second** beside the DPS, on a server that counts them. Pick **DPS Meter Columns** under **Options → Extended → UI → DPS Meter** (**DPS**, as before; **DPS + HPS**; or **DPS + HPS + Power**), and **DPS Meter Sort** to rank the list and draw its bars by damage, healing or power. Healing counts what your heals actually restored (no overhealing), your pet's and mercenary's heals included; power counts the power you gave others (Clarity, power songs and spells, a shared power tap), not your own.
- Or type `/dps hps`, `/dps power` or `/dps damage` to rank by one (its column shown), and `/dps columns` to step through the columns.

## 2026-11-25 · Character names up to 15 letters

- A new character's **name can now be up to 15 letters** (it was 12), on a server that takes them. Names still need at least three letters, letters only.

## 2026-11-25 · Focus Target

- New **Focus Target**: target a creature and press **[** (or type **/focus**) to make it your focus. A small window above your target box then shows it all the time: its name in its con colour, its health and how far away it is, while you target other things. Press **]** (or type **/focus target**) to target your focus again in one press. Handy for healers watching the tank, tanks watching a loose add, or anyone keeping an eye on a named monster.
- Press **[** again on the same target, or with nothing targeted, to let the focus go (or type **/focus clear**). The focus also goes by itself when the creature dies or leaves your view.
- Both keys can be changed on the **Controls** page (**Set Focus** and **Target Focus**), and a controller button can be given to either; none is set by default. You can move the focus window like the rest of your HUD.
- Fixed a crash when the graphics driver resets (Windows sometimes resets it, and a reset under several game windows could stop them all): the game now waits a moment for the graphics to come back and carries on where you were, as it already did after a sleep and wake.

## 2026-11-25 · Auto Loot, Attack With Abilities, choose your tracked quests, debuffs in the target window, spell cooldowns after a fast click

- New **Auto Loot** option under **Options → Extended → Other → General** (Off by default): with it on, opening a corpse takes every item on it for you, one after another, as if you had picked each one. **NO TRADE** items are left on the corpse so you never pick one up by accident, and so are Lore items you already carry and anything your pack has no room for: the loot window stays open showing what is left, for you to take or leave. A corpse it empties closes by itself. Coins come as they always do. It never takes from a raid corpse you are the master looter of. Servers that keep the game's own interface turn it off.
- New **Attack With Abilities** option under **Options → Extended → Other → Combat** (Off by default): with it on, using an attack ability on a monster (a kick, a bash, a taunt, a strike or an attack spell) also starts your auto attack, just as pressing the attack button does, once the server has taken the ability. It never does for heals, buffs or spells on yourself or your group, nor on a friendly target, and does nothing if you are already attacking. With the attack button held to fight (the game's way), it stops when the monster dies, when you change target, or when you press attack and let go. Servers that keep the game's own interface turn it off.
- **Choose which quests the quest tracker shows**: in the **Quest Journal**, pick a quest and press **□** (Square, or click the □ Untrack button at the bottom) to take it off the tracker under the minimap; press it again to put it back. Quests you untrack show grey in the journal. Every quest is tracked until you untrack it, each character keeps its own choice, and a quest you finish or drop is tracked again if you take it later.
- Your **debuff icons** on a monster now show in your **target window**, beside its con and health, laid out like the tiny buff icons on your group members' bars: the same size, with the time left on each while **Buff Timers** is on, and its name and time when you hover the mouse over one. Prefer them under the monster's name as before? **Options → Extended → UI → Name Plates → Debuff Icons** now picks **Target Window** (the default), **Name Plate** or **Off**. If you had Debuff Icons on, they are now in the target window; if you had them off, they stay off.
- Fixed the **Spell Cooldowns** sweep sometimes vanishing when you pressed a spell again right as it came ready: the spell had been cast and was really on its recast, but its icon showed it ready and pressing it did nothing. The icon now keeps the sweep and the lock until the recast is truly over.

## 2026-11-25 · Smoother near the Freeport coach and its Christmas tree

- The frame rate no longer drops near the **Freeport plaza's Christmas decorations** (the coach and the tree): their bulbs are now prepared once instead of every frame. They look the same as before.

## 2026-11-25 · Item icons whole on the quick slots

- The **item icons** on your quick slots now show the whole potion, gem or stone (they were cut off on the sides) and are drawn taller, filling more of the slot.

## 2026-11-25 · Group members' buff names and timers

- The tiny buff icons beside your **group members' bars** now work like your own Buff Window's: hover the mouse over one to see the buff's **name** and how long it has left, and each icon shows its **time left** ("45s", "12m", "2h"), in yellow in its last minute, counting down as you play. The numbers follow **Buff Timers** under **Options → Extended → UI → HUD Extras**, as your own buffs' do. Needs a server that sends them; on one that does not, the icons show as before.

## 2026-11-25 · Your debuffs under the monsters' names

- On a server that sends them, the debuffs, damage over time, roots and snares you (or your pet or mercenary) have on a monster now show as small icons under its name, with the time left on each while **Buff Timers** is on, so you can see when to cast them again. Only your own show, not other players'. **Options → Extended → UI → Name Plates → Debuff Icons** turns them off.

## 2026-11-25 · Typing keeps the HUD, cooldowns on spell icons, HUD layouts, mouseover casting, melee in the Stat Window

- In the **PC** interface, pressing **Enter** to chat no longer hides your HUD: you now type straight into the chat box, with everything else still on screen. To go back to the old full-screen typing window, turn **Inline Keyboard Chat** off under **Options → Extended → UI → Chat**. The Controller interface is unchanged.
- **Wake on New Chat** (**Options → Extended → UI → Chat**) now wakes a faded chat box only for a line in the **tab you are looking at**: looting, experience and faction lines going to another tab just mark that tab as unread. Pick **Any Tab** on the same row to have every new line wake it, as before.
- Hovering or clicking a buff in the **Buff Window** now shows its name box **right at the icon** (under it, or over it near the bottom of the screen), drawn on top of your ability bars and kept on screen, instead of under the buff bar where a moved bar could hide it.
- Fixed a crash in the browser (seen in Firefox after hours with the tab in the background): when the browser takes the game's picture away mid-frame, that frame is now skipped instead of the game stopping.
- The **item icons** on your quick slots (potions, gems and stones) are now drawn the shape of a spell icon, instead of a wide, short strip that did not fit the ability bar.
- You can now type the **#** sign in chat and every other text box (it was ignored before). Pasting text with a # in it keeps it too.
- An **item link's window** that is too short for the item's whole description now says **More** at its foot: press **□** (Square) with the chat history held to page through the rest (it starts over at the top after the end), or scroll the **mouse wheel** over the window.
- The **minimap** no longer keeps switching between its inside view and the outside map in big halls and caves (seen in the raid dungeon): once it shows the inside view it stays there until you are really out under the sky.
- **Spell cooldowns on your bars**: after you cast, the spell's icon on your ability bars darkens and clears like a clock hand sweeping round as it gets ready again, with the **seconds left** in its middle. Turn it off with **Spell Cooldowns** under **Options → Extended → UI → HUD Extras**.
- **Hotkey Label Size %** under **Options → Extended → UI → Interface Size** (PC interface): make the key names on your spell bars smaller, down to 40%. It starts at 100%, as before.
- **Save your HUD layouts**: type `/hud save fullscreen` (any name) to keep your HUD as it is now, every piece where you put it and its size, and the HUD Scale, then `/hud load fullscreen` to put it back, `/hud list` to see them and `/hud delete <name>` to remove one. Handy for one layout full screen and another for a half-screen window when multiboxing. You can also pick and load a saved layout with **HUD Layouts** under **Options → Extended → UI → HUD Extras**.
- **Mouseover Casting** (PC interface) under **Options → Extended → Other → Combat**: with it on, a heal or buff cast from your bars goes to your **pet or groupmate (or their merc) under the mouse**, without changing your target. **Mouseover First** always takes the one under the mouse; **Target First** casts at your target when it is friendly and at the one under the mouse otherwise. Off by default.
- **Capes** now rest on the shoulders of humans (and other races whose capes stood up above them) instead of floating a little above.
- The **Stat Window** (F4 or `/stats`) now shows your real **offence and defence** on a server that sends them: **Melee**, how much one hit of your main hand does to a creature of your own level (or **Ranged**, one arrow, while a ranged weapon is equipped), and **Taken**, how much a creature of your own level hits you for after your AC and agility. They are the numbers the server's combat rolls use, and they update as your gear, buffs, stats and level change. They appear under your resists once the server has sent them; a server that does not send them shows the window as before.

## 2026-11-24 · Buff names and timers, a Stat Window, item icons on the quick slots

- Hover the mouse over a buff or debuff in the **Buff Window** to see its name and how long it has left, without clicking. Each of your buffs now also shows its **time left** on its icon ("45s", "12m", "2h"), in yellow in its last minute. Turn the numbers off with **Buff Timers** under **Options → Extended → UI → HUD Extras**.
- New **Stat Window**: press **F4** (or type `/stats`) to show a small panel with your health and power, **HoT** and **PoT**, **AC**, your seven stats (with what your gear and buffs add, in green) and your six resists. It stays up as you play and updates as they change. Press F4 again or click its **X** to close it; type `/hud` to move or resize it. It is also under **Options → Extended → UI → HUD Extras**, and F4 can be changed on the Controls page.
- Your **item quick slots** (potions and gems) now show the **item you prepared** on them instead of the plain gem or potion picture, on the Utility Bars and on the controller's quick menu, so a Spirit of the Wolf stone and a travel stone no longer look alike. Hover the mouse over a slot on the Utility Bars to see the item's name. To go back to the plain pictures, set **Item Slot Icons** to **Slot** under **Options → Extended → UI → HUD Extras**.

## 2026-11-24 · Smaller HUD and name plates, Follow camera zoom, A/D turning

- **HUD Scale %** under **Options → Extended → UI → Interface Size** now works in the Controller interface too: shrink the whole HUD down to 50% (or grow it to 150%) for more of the world on screen, without hiding it. Each piece shrinks toward its own corner of the screen, and clicking it still works. It starts at 100%, so nothing changes until you move it, and the Controller and PC interfaces each keep their own size.
- **Nameplate Size %** in the same place now goes down to **30%**, where it stopped at 50%, and now works in the Controller interface too. It starts at 100%, and each interface keeps its own size.
- The **Follow** camera (Options → Interface → 3rd Person Camera: Follow) now zooms with the **mouse wheel** (or a pinch), out as far as **Camera Distance** under **Extended → Other → Camera** allows. Zoom in past its closest to go into first person. It starts at the same distance as before.
- New **A/D Keys** row under **Extended → Other → Camera**: **Strafe** (the default, as before) or **Turn**. On Turn, A and D turn your character left and right in first person and the Follow camera, and swing the camera round in the other cameras. While you steer with the mouse they still sidestep. A controller is unchanged.

## 2026-11-24 · Zoom out again after a hill pulls the camera in

- When a hill or wall behind you pulls the third-person camera in close to your character, scrolling the **mouse wheel** out now moves it back out right away, as far as there is room, even when your zoom was already at its widest. Before, the wheel did nothing until you stepped away or went into first person and back.

## 2026-11-24 · Right click loots past your merc and pet

- A **right click** (or a double click) on a corpse opens it even when your pet, your merc, a groupmate or a groupmate's merc stands in front of it: your own side no longer gets in the way. Anything else (a creature, a merchant, another player) still takes the click when it is nearer, as before. Small creatures such as goblins and their corpses are easier to click. A left click still targets whatever is nearest, and the controller's targeting is unchanged.

## 2026-11-24 · Busy chat panes scroll back down

- The mouse wheel reaches the newest line again in a busy chat pane, such as a detached **Combat** pane in a fight: each notch down now passes the lines that came in since the last one, and at the bottom the pane follows live chat again.

## 2026-11-24 · Tab and R1 targeting in the PC interface

- In the PC interface, **Tab** and **R1** pick the next target ahead of your character in the direction the camera looks, so zooming the camera in or out no longer changes which creature comes first. The Controller interface targets from the camera, as the PS2 did.

## 2026-11-24 · Instanced duels in Neriak

- **Community → Duel → Instanced duel** challenges the player you have selected to a private match in a sealed Neriak arena (Heirloom). Both fighters lose their buffs on arrival, a 60-second countdown runs once both have loaded, and everyone is restored to full health and mana at 1. Mind the four lava pockets. When the fight ends, each fighter goes back to where they started. Mr. Moogie's **Recent duels** lists the last ten results.

## 2026-11-24 · Keyboard chat starts on Main

- Press **Chat Expand** (**C** by default) on the keyboard to select **Main** immediately in either interface. While holding it, the first **Tab** moves to the next chat view.

## 2026-11-24 · Chat Tabs settings

- Choose where each kind of chat goes under **Options → Extended → UI → Chat Tabs**. All ten settings are on one page.

## 2026-11-24 · Independent pet panel on PC

- The pet's health and mana panel stays where you put it when a group member or mercenary joins or leaves. Type `/hud` to move the pet and group panels independently.

## 2026-11-24 · Chat history controls

- While holding **Chat Expand** (default **C**), tap **Tab** to cycle through chat tabs and panes from left to right, and use **Up** or **Down** to scroll the selected view one line at a time. In the PC interface each hold starts on **Main**; in the Controller interface it starts on the tab shown, as before.
- In the PC interface, **Left** and **Right** scroll by the selected pane's configured number of lines. Hold **Shift** with either arrow for its usual item-link or channel action while chat is expanded. Buff navigation and raid prompts still get their arrow shortcuts first.
- Mouse-wheel scrolling resumes live chat and releases the scrollbar when you reach the newest line.

## 2026-11-24 · Rearrange spell gems on PC

- On the desktop spell bars, hold the left mouse button for two seconds to pick up a gem. Left-click a slot to place it. An occupied slot hands its gem to your cursor. An empty slot completes the move.
- Left-click empty space to return the gems to their original slots and cancel any unfinished swaps. Right-click empty space to unmemorize the gem you're carrying.

## 2026-11-24 · Resizable PC HUD and chat fading

- Type `/hud` and drag a gold corner arrow to size a HUD piece from 50% to 200%. The minimap, character and target frames, equipment switch bar, chat panes and other pieces each remember their size. Drag the body to move a piece. Click **Lock** at the top to finish.
- To size all equipped spell rows together, use **F10 → Extended → UI → HUD Layout → Spell Bar Size %**. It adjusts the same setting as the spell bars' corner arrows.
- Chat tabs sit against the top edge of their pane. **Resize** in the HUD editor changes the pane's width and line count. The corner arrows also scale its text.
- Under **Extended → UI → Chat**, choose a **Chat Fade Delay** from 1 to 120 seconds, or leave it **Off**. After the delay each idle pane fades over one second. Hover, scroll or type to bring chat back. Enable **Wake on New Chat** if incoming messages should also reveal their pane.
- PC windows such as the Start menu, Options, Inventory and NPC dialogue no longer show their title bar, zoom, **Pin**, **Reset** and resize corner during play. They keep the size, place and zoom you gave them, and still scroll when they need to. Type `/hud`, then open a window to change its layout again.

## 2026-11-24 · Jump landings

- Gnomes, dwarves, halflings, trolls and ogres no longer stand frozen and slide along the ground after a running jump: their standing landing now lasts as long as a human's, then the run or walk carries straight on.

## 2026-11-23 · Spell gem artwork and PC window scrollbars

- Equipped spells on the PC bars show their colored gem and spell symbol together, using the artwork assigned to each ability.
- PC windows open with their contents visible. Narrowing a window can show a horizontal scrollbar, and shortening it can show a vertical one. The bars disappear when the contents fit again. The Spell Book list still responds to the mouse wheel.
- Main and detached PC chat panes show the history scrollbar only while scrolling through more lines than the pane can display.
- On the PC title screen, scroll through the Controls list with the wheel or arrow keys. The fixed window opens without a scrollbar.

## 2026-11-23 · PC and Controller interfaces

- Choose **PC** or **Controller** at the top of Options. Press **F10** from the title or in the world. In PC mode you can also click **Settings** or press Start on a controller. In Controller mode, use **Start → Options**. Switching saves the choice immediately and restores that interface's layout.
- PC starts with four ten-slot spell bars at bottom center. Keys **1–9** and **0** activate equipped gems 1–10 on the bottom row. Choose one to four rows in **Extended → UI → HUD → Spell Bar Rows**. The Spell Book can equip up to 40 different gems on supporting servers. Hiding a bar preserves its spells, and a new assignment becomes active when the server confirms it.
- Where the server supports weapon sets, the independent **Equipment Switch** bar offers your four prepared sets and bare hands. The item quick slots have their own bar.
- Open **Options → Controls** to bind any visible bar and gem to its own key or combination. For example, assign **Shift+1** to Bar 2, Gem 1 and **Ctrl+2** to Bar 3, Gem 2. Choose **Save Changes**. For browser tab-switch combinations, use the game's fullscreen mode in a browser with keyboard lock.
- In PC mode, drag the title bar to move Inventory, the Spell Book and other gameplay windows. Drag the bottom-right corner to resize width and height, or use **−** and **+** to scale the contents. Each window remembers its layout. **Pin** locks it and **Reset** restores its default layout after unpinning.
- In PC chat, select a tab and click **Detach tab** to open it separately. **Dock** brings the same history back. Type `/hud` to drag and resize individual windows or pin a HUD piece in place.

## 2026-11-23 · HUD size and keyboard chat

- In Extended > UI > Interface Size, adjust the HUD and overhead names independently or choose the chat box's width and number of rows. You can also type `/hud` and drag **Resize** on the chat box. Drag the rest of the box to move it.
- In Extended > UI > Chat, adjust the background opacity or turn on **Inline Keyboard Chat**. Press Enter to type in the chat box, Enter again to send, or Escape to cancel. A controller's chat button opens the usual keyboard.
- Use `/sa` for Say, `/s` for Shout, `/g` for Group and `/gu` for Guild. Submit a shortcut by itself to select that channel for subsequent messages, or include a message to use it once. Use `/t Name message` for a tell and `/r message` to reply.

## 2026-11-23 · Mercenaries of the newer races show their gear
- A mercenary of one of the server's own races whose body has no armour of its own (the Jal'Raeth, the gargoyle, the dryad, the merfolk and the others) now shows its armour, its helm and its weapons as a player of that race does. Before, it was drawn bare, holding its weapons in the wrong place or not at all.

## 2026-11-23 · 180 more hunting camps on the map
- The map (M) shows about 180 more hunting camps: every sizeable group of creatures the server has that the map was missing, in Tunaria, the Rathe and Odus, each with its creatures' levels (for example the shriek camp in Wktaan's 4th Talon, the Isle of Dread's breath stealers, the Tomb of Kings' Holciel and the Tae Ew of Cazic-Thule), and Zentar's Keep's own hexbones and Bogman Village's rancidbone trolls.

## 2026-11-23 · Lizardmen's helms fit their heads
- A lizardman's helm is now bigger and sits further over the head, so the back and sides of the head and the jaw no longer poke through it. Before, every helm sat on top like a small cap, and on the strapped, bare and hierophant scales the head showed through the back and sides of it. The spines along the top and the snout still come out through the helm, as they are meant to.

## 2026-11-23 · Sandstorms no longer flash clear
- **A heavy sandstorm (or whiteout or snowstorm) no longer goes clear for a moment** when you turn the camera. The storm now thins and thickens smoothly: a storm that really ends fades out over a couple of seconds instead of vanishing in one frame.
- **Walking under an arch, a palm or an awning in a storm** now eases the storm back over about a second instead of jumping between thick and thin.

## 2026-11-23 · No more falling through blue space after dying in one world and waking in another
- When you die and your bind point is in another world (or the server moves you to another world), you now wait on the loading screen until that world is in, standing still, then wake at your bind point. Before, especially in the web page, your character could be put back where you died but in the new world, with no ground under it, and fall through empty blue space until you logged out.
- If the new world's files still have not come after half a minute, the game tries reading them once more. If that fails too, you are logged out where the server has you and told why, instead of being left on the loading screen or in the void.

## 2026-11-22 · Your group's buffs on their bars, and a smaller buff bar when you have many
- On a server that sends them, each group member's buffs now show as tiny icons on their bar in the group window, to the right of their health and power. Extended > UI > Group & Raid > Group Effects turns them off.
- With more than eight buffs on you, the buff window's icons shrink a little so ten fit in a row (two rows hold twenty), instead of a second full-size row taking up more of the screen.

## 2026-11-22 · Auto-cast fires damage spells that read like buffs
- Marking a damage spell or debuff auto now makes it an attack, cast at your target in a fight, for spells whose description reads partly like a buff: Lightning Blast, Supernova, Lightning Nova, Lightning Storm, Lightning Maelstrom, Mana Blast, Dissipate, the bards' Blades, the alchemists' fire and mix potions, and others. Before, they were taken for buffs, cast at yourself, refused by the server, and switched off after three tries.
- A slot still marked from before is switched off the old way once; mark it auto again (or type /autocast Lightning Blast attack) and it stays an attack.

## 2026-11-22 · Web page: ✕ and □ on third-party PS4 controllers
- In the web page, a PS4-style controller the browser has no layout for (a "DS4 Wired Controller" or another DualShock 4 copy, in Chrome or Edge on Windows and macOS, or Firefox on Windows) now has ✕, ○ and □ where they are printed. Before, its □ worked as ✕, its ✕ as ○ and its ○ as □, at logging in, in chat boxes and in the world. Controllers the browser knows, a real DualShock 4 included, are read as before.

## 2026-11-22 · Frogloks jump higher
- On a server with jumps, a froglok's jump goes twice as high as everyone else's (about its own height) and stays in the air a little longer. Every other race jumps as before. The server must allow the higher jump too: on one that does not yet, a froglok's higher jump is put back down.

## 2026-11-22 · Your mercenary's commands in its details box
- On a server that sends them, holding □ (Q) on your own mercenary lists its /merc commands under its name and level. Another player's mercenary and monsters still show only their name and level.

## 2026-11-22 · Web page: a lost world no longer leaves you on the loading screen
- In the web page, moving into one of the server's own worlds (the heroic dungeons, the Homelands) whose copy the browser had let go of now opens it again from the browser's storage and carries on.
- If it still cannot be opened, you are logged out where the server has you and the page says why, instead of staying on "Loading, please wait" until the server drops you.
- A second window of the page (another server, or a log in again) no longer deletes or rebuilds a world another window is playing in.
- With "Remember my disc images" ticked, the disc picker opens with one click again; it no longer says "User activation required".
- When one of the server's worlds cannot be built from your disc, the notice now says the real reason (a zone of your disc, or the built world, not matching the server's) instead of always blaming your disc.

## 2026-11-22 · Every loot roll can be answered
- With more than three loot rolls open, the roll strips now scroll, so no roll times out unseen. The d-pad or the arrow keys walk past the third strip, the mouse wheel over the strips (or a finger's drag on them) scrolls them, and "+N above" / "+N more" beside them can be clicked to page through.
- A count turns red when a roll it hides has 15 seconds or less left.

## 2026-11-22 · Quick chat after a server restart
- When the server restarts and puts you back where you stood (or you respawn), an open quick-chat (L2) menu now closes, as on the PS2. It no longer stays open on the submenu you left it in, so your next press can't send a command from there by mistake, such as setting your pet to Passive.
- L2 no longer opens the quick chat behind a loading screen, where it took your presses without showing them and used them all at once when the screen went away.

## 2026-11-21 · Trolls, ogres, dwarves, gnomes and halflings land a jump standing
- A troll, ogre, dwarf, gnome or halfling no longer doubles over into what looked like an attack as it lands a jump: it comes down from the jump and stands up, as the other races do.

## 2026-11-21 · Two web page crashes fixed: switching tabs while looking with the mouse, and a graphics card that hangs
- The web page no longer stops with "RefCell already borrowed" when you switch tabs, minimise the browser or resize its window while holding a mouse button to look around.
- When the graphics card hangs in the web page, the game now waits longer for the browser to give its graphics back and carries on where you were instead of stopping after a minute. If the browser still refuses, the page says to reload it, and no longer switches you to WebGL2 for nothing.

## 2026-11-21 · The web page recovers instead of stopping when Safari's graphics restart
- In Safari (Mac, iPhone, iPad), the page no longer stops with "The client stopped: TypeError ... setVertexBuffer" when the browser's graphics restart in the middle of a frame. The game makes its graphics again and carries on, as it already did for the browser's other graphics errors.

## 2026-11-21 · No crash when Windows takes the game's window away
- The game no longer crashes on Windows when its window is minimised, moved to another monitor, or the display goes to sleep and wakes. It waits until the window is back, then carries on drawing.
- After the graphics card's driver resets, the game no longer crashes setting its window up again.

## 2026-11-21 · Follow takes group members only on the Live server
- On the Live server, Follow (/follow and the quick command) follows members of your group only, as the original game did. Targeting anyone else says "You must target a group member to follow."
- On the Heirloom Test Server, any player can still follow any player.

## 2026-11-21 · Health as a number over the bars
- A new option shows health as a percentage (for example "87%") over the health bars: each group member's, your pet's, your target's and your own, and at the right of each name in the raid list.
- Turn it on in Options > Extended > UI > Group & Raid > Health Numbers. It is off until you turn it on.
- A group member whose health the game does not know yet shows no number. Others' health is only known as a share, so it is shown as a percentage, not as hit points.

## 2026-11-21 · Stacked spell bars stay put against the screen's edge
- Stacked Spell Bars (and the Utility Bars) moved against the screen's edge are no longer pushed in when the name of a spell or item you select would run off the screen: the bars stay where you put them, and the name slides over to stay on the screen.

## 2026-11-21 · Hide the Quest Helper with a key

- Press U to hide or show the Quest Helper: the quest marks on the map and the minimap, and the quest tracker under the minimap. It stays as you leave it, the same as Options > Extended > Map > Quest Helper.
- U can be moved to another key or a controller button in Options > Controls (the Quest Helper row).

## 2026-11-20 · A gargoyle's left-hand weapon the right way up
- A Gargoyle's weapon in the left hand was drawn upside down, its blade pointing at the ground. It is held
  as the right hand's is now, mirrored, as every other race holds a weapon in its off hand.

## 2026-11-20 · The play page shows how many are online
- The page you start the game from in your browser now says how many players are in the world, on each
  server, before you press Start (it updates every minute).

## 2026-11-20 · The camera holds still on a diagonal run with the right mouse button
- Holding the right mouse button while running with W and A or D (the diagonal) no longer makes the camera
  shake left and right: it stays right behind your character, as it does running straight ahead.

## 2026-11-20 · Both mouse buttons with A or D angle the run
- Running with both mouse buttons held, A or D now angles your run a little to the left or right: your
  character turns and runs that way with the ordinary running animation, not the sidestep, while the camera
  keeps looking where you are looking. Let go of A or D and you run straight ahead again.

## 2026-11-20 · Stacked Spell Bars with a controller: left and right along the bar, names shown
- With Stacked Spell Bars on, the d-pad (and the arrow keys) now follow how the bars are laid out: left and right
  move along the bar you are on, and up and down go to the bar above or below.
- Playing with a controller, the name of the spell or item the selection is on shows just above the bars for a
  while after you move it, as the old carousel showed it. With the keyboard and mouse the bars stay without it.

## 2026-11-19 · Stacked Spell Bars stay stacked with a controller
- With Stacked Spell Bars on, pressing anything on a controller no longer turns the bars back into the old
  five-slot carousel: they stay stacked, and the d-pad walks and uses them as the arrow keys do. Only a finger
  on a touch screen still brings back the carousel.

## 2026-11-19 · Mail carries items and tunar
- On a server that offers it, the mail's Compose window has two more rows: Attach, to pick an item from your pack
  (and how many of a stack), and Tunar, to send coin with the letter. A letter that carries something goes to one
  name. The server decides what can be mailed: No Trade, No Rent and worn items cannot, and a Lore item only to
  someone who has none.
- A letter that carries something shows "+" before its subject in the Inbox, and says what it carries under its
  text. Choose Take from its options to put the item in your pack and the tunar in your purse; with a full pack it
  stays on the letter. Deleting a letter before taking what it carries sends it back to whoever sent it.
- On any other server the mail is as before.

## 2026-11-19 · A tidier Hardcore and [OG] choice
- The Hardcore and [OG] rows on the last page of character creation no longer spill past the panel. Each row
  is now just its name and On or Off, with one short line under them saying what the row you are on means,
  fitted to the panel. Creating with either on still asks you to confirm first and says it all.

## 2026-11-19 · [OG] is chosen for each character
- On a server with [OG] characters, the last page of character creation now has an "[OG]" row under the
  stats (and under "Hardcore" where that is offered too): turn it on for a character that plays the game as
  it was, with the basic upgrades only: no map, minimap or item links, and no mouse or touch in the world.
  Creating with it on asks you to confirm first, since it can never be undone. With both rows shown, up and
  down choose the row, left and right turn it; a click on a row turns it too.
- [OG] used to be chosen for a whole account when the account was made. Now each character chooses for
  itself, and character select shows "[OG]" under an [OG] character, as it shows "Hardcore".

## 2026-11-19 · Item stats while you sell at the auction
- When you put an item up for auction, the text beside your bank's list now shows the item's stat bonuses
  (Strength, Stamina, AC and the rest) under its usual lines, so you can see what you are selling without
  opening Inspect first. □ (Q on a keyboard) still opens the whole description with the item's text.

## 2026-11-19 · The Christmas tree holds still
- The Christmas tree's red ribbon and gold tinsel no longer flicker through the boughs as you move. They used
  to turn with your view and cut into the tree along a line that crawled as you walked; now the ribbon lies flat
  round the tree and both sit just outside its boughs, the same from wherever you look.

## 2026-11-19 · Fungusmen show their armour
- A fungusman who chose a skin (the bark) on the character page now shows the armour they wear again, on every
  fungusman body: blue, red and pale. Until now the chosen skin was drawn over the armour and hid it, so only
  fungusmen on the plain skin showed theirs. The same holds for any race whose chosen colours cover part of a
  body.

## 2026-11-19 · Crash reports are back
- When the game crashes, a crash report goes to the eqoaclassic team so the crash can be found and fixed. In
  the browser it is sent at once, even when the page stops before you log in, and the crash notice says it
  was sent; the downloaded game sends it the next time it starts. A report holds the error, the game's last
  log lines, your system and browser and its graphics: never your account name or password.

## 2026-11-19 · White dye is white
- Armour dyed White by an Armor Dyer now shows white, keeping its stitching, plates and trim. Until now White
  left the armour exactly as undyed, in its own browns and greys. Undyed armour and every other dye look as
  before. It needs the server's half too: on a server without it, White still looks undyed.

## 2026-11-19 · Four stacked spell bars, in one column or two, and Utility Bars
- **Stacked Spell Bars show every bar you have**: with Extended > UI > HUD > Ability Bars at 3 or 4, bars 3
  and 4 stand above the chat box too, not only the first two.
- **Spell Bar Layout** (Extended > UI > HUD Layout): Stacked puts them in one column, bar 1 on top; 2 Columns
  puts bars 1 and 2 at the left and bars 3 and 4 beside them, side by side.
- **Bars 3 and 4 take keys**: the Controls page has a row for each of their slots (Bar 3: slot 1 to Bar 4:
  slot 5), as bars 1 and 2 have. A key put on one casts what is on that slot, whether the bars are stacked or
  not.
- **Move them anywhere**: turn on Move HUD (Extended > UI > HUD Layout, or /hud) and drag the Spell Bars, to
  the left of the screen for example; they stay where you put them. They move as one block, even with Spell
  Bar Opacity at 0.
- **Utility Bars**: with Stacked Spell Bars on, your item quick slots (and your weapon sets with bare hands,
  on a server that has them) are bars of their own too, no longer hidden away in the carousel. Utility Bar
  Layout (Extended > UI > HUD Layout) puts them at the upper left, side by side as columns, or below, as rows
  on the chat box under your spell bars. A click uses a slot, Move HUD moves them on their own, and the
  Controls page has a key row for each item slot (Item slot 1 to 4) and each weapon set (Weapon set 1 to 4,
  and bare hands).

## 2026-11-18 · Auto Target leaves a healer alone
- **Auto Target no longer takes a creature that heals you** (a familiar such as Healbot) for one fighting you:
  only a hit on you or your side counts, never a heal.

## 2026-11-18 · Small bodies' shields and weapons at a distance
- **A fairy's or a pixie's shield and weapons stay their size as you zoom out**: a Druid in Fey Mask (or a
  Fairy) held a shield that grew three times larger once the camera was a few steps back, and its weapons did
  the same farther out. They are now drawn at the hands' size at every distance (and the fairy's shield is no
  longer shrunk too small up close). The original game drew them this way too; this client puts it right.

## 2026-11-18 · The keyboard in a mercenary's windows
- **A mercenary's spell window and inventory take the keyboard** like your own spell book and item menu: the
  arrow keys move through them, Enter (or E) picks and Escape closes, and Page Up/Down turns a spell's
  description. Before, only a controller or the mouse worked there.

## 2026-11-18 · Hardcore characters
- **Make a Hardcore character** on a server that has them: the last page of character creation has a
  Hardcore row (left or right turns it on), and creating with it on asks you to confirm. It is for good: a
  Hardcore character's first death is its last, with no respawn and no resurrection, and it shows as
  "[HC] Name" to everyone in the world.
- **When a Hardcore character falls**, the screen says what slew it and where, and a few seconds later you are
  back at the server list (your login kept). Its slot stays on character select as a memorial, greyed, with
  when it fell ("Fallen 2026-11-18 08:45 UTC"), what slew it and where; it cannot enter the world again, and
  Delete removes it as any character.

## 2026-11-18 · [OG] accounts on the Vanilla Test server
- **An [OG] account plays the game as it was** on the Vanilla Test server: every extra this client adds is off
  (as below), the map, the minimap and item links included and locked off, and the mouse and the touch screen
  do nothing in the world (the keyboard and controllers play). Your frame rate, widescreen and graphics
  settings stay. Everywhere else, and before you enter the world, nothing changes. An account is made [OG]
  when it is created, and its characters show as "[OG] Name" there.

## 2026-11-18 · The game's own screens on the Vanilla Test server
- **On a server that asks for the game as it was** (the Vanilla Test server), the extras this client adds are
  off while you play there: the quest helper (its tracker, the quest marks on the map and the "!" and "?" over
  quest givers), a target's level in the target box, the DPS meter, Number Colors and Merc Colors (every number
  in the game's own colour), the stat caps in Character > Summary (the value alone, as on a PS2), the group's
  power bars, the buff window (the game's own effects strip instead), the pet's effects under its bar,
  auto-cast and auto target, and the third and fourth ability bars and Stacked Spell Bars (the game's two
  bars). Their rows in Extended say "Off on this server" and do not change. The server's /con, which named a
  creature's level, is off there too.
- **The map, the minimap and item links start off there**: their rows say "Off by default on this server", and
  you can turn them on in Extended. What you choose there is kept for that server and does not change your
  choice anywhere else.
- **Your own choices are kept**: on any other server everything is back exactly as you set it.

## 2026-11-18 · Texture packs: precache, compression, a cache that makes later starts fast
- **Texture packs load ahead of you**: when a zone comes into range its pack textures are loaded before you
  reach it, so walking into a town shows the pack's textures at once far more often instead of the game's
  own first.
- **Several textures load at once**: a pack's files are now read by several helpers at a time, and what is
  on screen always goes first.
- **Precache Textures** (Extended > Texture Cache): on, the whole pack is loaded into memory in the
  background as you play, nearest needs first, and it stops by itself before it takes too much memory. On
  by default.
- **Pack Compression** (Extended > Texture Cache): on a graphics card that supports it, a pack's textures
  can be kept compressed, four times smaller, so far more of a large pack fits in the card's memory before
  any is let go or drawn smaller. Auto (the default) compresses only a pack too large for the card's memory;
  On always; Off never. DDS packs that are already compressed are now kept compressed as they are.
- **Faster starts with a pack**: the first time a PNG texture is loaded it is also saved, ready to use, in
  the game's cache folder (never in your pack's folder), so the next time the game starts it loads far
  faster. Rebuild Pack Cache (Extended > Texture Cache) clears it if you ever need to.
- **Several game windows share**: windows open together share the saved textures on disk and in memory,
  and with Texture Pack Memory on Auto they split the graphics card's memory between them instead of each
  taking a third of it.

## 2026-11-18 · Texture packs load all their textures again
- **Texture packs show all their textures again**: since the last update a large pack could stop loading
  textures once it had filled the memory set aside for it, most of all in busy places like Freeport, and the
  game's own textures showed instead. Now the pack's textures you have not seen for the longest are let go to
  make room and load again when you come back to them. Only if what is on screen alone is more than the memory
  allows are some drawn at half size or smaller, and the game's own texture is the last resort.
- **More memory for packs on a graphics card**: it now takes a third of the card's own memory (from 1 GB up to
  4 GB) where the card says how much it has. Built-in graphics keep the smaller amount that stops them running out.
- **Texture Pack Memory** (Extended > Textures, beside Texture Packs): Auto, or 512 MB, 1 GB, 2 GB or 4 GB. The
  page says what the pack's textures take, such as "Pack textures: 812 of 1024 MB", with "(held)" when some
  were let go or drawn smaller to stay within it. If your graphics still run out of memory the game recovers
  with a smaller amount, as before.

## 2026-11-18 · The catapult's spoon throws with its arm
- **The catapult's spoon swings with its arm**: the cup at the end of the arm now goes up with it on every throw,
  and the boulder leaves from the spoon.

## 2026-11-18 · The catapult's wheels and arm, two-tone dyes, everywhere
- **The catapult pet stays a catapult in every world**: after a teleport to Odus or any land whose ground has no
  catapult it no longer turns back into its old body; the catapult is read off your disc wherever you are.
- **Its wheels roll**: they turn as it moves, forward and back, and stop when it stands.
- **Its arm throws**: at each shot the arm swings up fast, lets the boulder go from its tip at the top of the swing,
  and winds back down slowly. The ram still lunges at each swing.
- **Two colours at the Pet Groomer**: its wood and stone take one dye, its iron the other.

## 2026-11-18 · The colour picker on a controller, R2 to change chat channels
- **The dyers' colour picker works on a controller**: the d-pad or the left stick moves between the sliders,
  the recent colours and OK/Cancel (held, it keeps going), left and right change the value (L1/R1 or L2/R2 by
  ten), ✕ picks the colour, △ or ○ cancels. The row you are on is framed in yellow, and the bottom of the
  window shows the buttons.
- **No more preset colours at the dyers**: choosing what to dye now opens the colour picker straight away
  (the Weapon Enchanter asks "Its own colours" or "Pick any colour..."). Your recent colours are still in the
  picker, and its new **No dye** button, between OK and Cancel, takes the dye off just the piece you chose.
- **R2 Channel Switch** (Extended > UI > Chat, off unless you turn it on): hold R2 and press left or right on
  the d-pad to switch the chat channel (Say, Group, Shout, Guild); the new channel is shown in the chat box.
  On a keyboard, hold C and press the arrows.

## 2026-11-18 · Christmas lights on the cape, a tidier Gingerbread Man, golems emote
- **The String of Lights looks like a string of lights**: the bulbs now run all the way round the cape's edge
  (both sides, across the shoulders and along the hem), straight down its middle and in a zigzag across it, and
  each bulb is a bigger, solid coloured bulb that shows by day as well as glowing by night.
- **The Gingerbread Man's face sits in its face**: its icing eyes are in the golem's eye sockets and its smile at
  its mouth, and the icing round its wrists sits at the wrists (it was round the hands).
- **Golems emote**: in the Gingerbread Man's look, or as a clay, stone or iron golem, your character now waves,
  bows, points and cheers as everyone else does (before, it only stood there).

## 2026-11-17 · Look around while you run
- **Hold the left mouse button while running to look around**: the camera swings freely and your character keeps
  running the way it was going. Let go and the camera eases back behind you in about a quarter second. (Before,
  the left button turned your character while you moved, as the right button does.)
- **Both mouse buttons run straight ahead where the camera faces**, and the movement keys and the controller's
  stick are ignored while both are held. To run diagonally, hold the right button with W and A or D.
- Standing still the left button looks around as before, and the right button still turns your character with the
  camera.

## 2026-11-17 · An item's stats before you auction it
- **See an item's stats before you put it up for auction**: in the bank's auction page, press □ (Q on the
  keyboard), or click or tap the item's text, to see everything about the selected item, its stat bonuses and
  its description too; it works from the sell form as well (click its Item row). △ closes it, and your prices
  stay as you typed them.

## 2026-11-17 · Ability quests in green
- **Ability quests stand out on the map**: a quest that teaches your class a new ability now has a **green** "!"
  or "?" on the map and the minimap, its name green with "- Ability" after it on the mark's card, and green in the
  quest tracker, so you can tell it from the other quests at a glance (thanks to a player). Needs the Heirloom Test
  Server's update; elsewhere the client's own quest guide marks its class quests the same way.

## 2026-11-17 · A pet in a siege catapult
- **Pets in a prop's body**: a server can dress a pet as a piece of scenery, such as Tunaria's siege catapult. It
  rams forward at each of its swings and, at its strikes, hurls a boulder from its arm in an arc onto its target.
  It keeps its name, can be targeted, and never blocks your way.

## 2026-11-17 · Rudolph's nose, moved
- **Rudolph's nose glows where the GMs put it**: moving the glow now shows at once, without restarting the game.

## 2026-11-17 · Weather where you stand, a smooth sleigh ride
- **The weather goes by where your character stands**, not where the camera is: swinging the camera under an
  awning, through a wall or across a region's edge no longer changes the sky, how hard it rains or the wind.
- **A smooth sleigh ride**: the sleigh, its team, Santa and its riders now glide along a smooth curve through the
  server's updates, a fraction of a second behind them, turning smoothly too, with no nudge as each update comes.
- **Rudolph's nose sits on his nose**: the glow was above his head; it now starts on his nose and moves with it.

## 2026-11-17 · Rudolph's nose, a steadier sleigh ride
- **Rudolph's nose glows on his nose**: the red glow now moves with his head as he runs, instead of hanging where
  his nose would be standing still.
- **A steadier sleigh ride**: each correction from the server now eases in over a third of a second, so the
  sleigh, its team and its riders no longer shake, and the view from the deck is smooth.

## 2026-11-17 · Robes on treants
- **A robe fits a treant**: in a treant's form (the druid's Spirit Form), a robe is now worn as a long gown: the
  robe's chest and sash over the upper trunk and its skirt down to the roots, which keep their bark. Before, the
  sash sat at the foot of the trunk and the skirt was stretched out along one of the roots.

## 2026-11-17 · Smoother sleigh, no flicker on the tree
- **Santa and his riders stay in the sleigh**: on the sleigh tour, Santa at the reins and the players riding along
  are no longer dropped through the sleigh, or onto a roof it flies over, between the server's updates.
- **A smoother flight**: the sleigh, its team, Santa and its riders now glide along together between updates
  instead of being set down and lifted again.
- **No more flicker on the decorations**: the tree's ribbon and tinsel, and the ribbons on the presents, no longer
  flicker where they overlap the boughs, the paper or each other.

## 2026-11-17 · No stars through a sandstorm
- **The stars, moon and sun no longer shine through a storm**: a heavy sandstorm, whiteout or snowstorm now hides
  them completely, and a lighter one dims them in proportion. By day the sun no longer glows through a heavy
  sandstorm.
- **No more sky where the walls should be**: in a storm, distant walls and cliffs fade into the storm itself, not
  into a starry sky. Low down, the sky is always the storm's colour.
- **Heavy snow fills the sky too**: a heavy snowstorm's sky now turns the colour of the storm, as a sandstorm's does.

## 2026-11-17 · Weapon Swap Back
- **Press a weapon set again to swap back**: with Extended > Other > Combat > Weapon Swap Back on, using a weapon set
  from the HUD switches to it as before, and using the same set again puts back exactly what you had in your hands.
  Two swords, the bow's set, the bow; the bow's set again, the same two swords. Bare hands works the same way, to
  sheathe and draw your weapons.
- Off by default. Your items are moved by the server, never copied: an item you sold, banked or traded since is
  simply left out.

## 2026-11-17 · Chat tabs, stacked spell bars, targeting mercenaries
- **What someone says stays in the tab for says**: a /say, an NPC's words or a quick chat line with a word like
  "hit", "resist", "loot" or "xp" in it went to the Combat (or Loot, Experience) tab; it goes where you send says now.
- **The Stacked Spell Bars move on their own** with Move HUD on: they were part of the chat box and moved with it.
  They start where they were, over the chat box; drag either one and the other stays put.
- **The crosshair targets mercenaries**: in first person (and with the camera all the way in) aiming at a mercenary
  targets it, as it does a creature, to heal or buff it. Pets are still passed over, as on the PS2.
- **The web page survives the browser running short of graphics memory** when making a buffer: it makes its
  graphics again, with a texture pack given less memory, where it stopped with a crash before.

## 2026-11-17 · Zone ambience now follows the Music volume
- **Zone ambience now follows the Music volume**: the background sounds of each place (and the wind in snow and
  sandstorms) are turned down by Music Volume, not Fx Volume, so Music at 0 makes the world quiet of everything but
  its effects; Fx at 0 silences only the effects (swings, spells, the interface).

## 2026-11-17 · Santa's reindeer in Santa Hats
- **Santa's reindeer can wear Santa Hats**, sitting between their ears and moving with their heads as they rear and
  fly (they floated above their heads before).

## 2026-11-17 · Two-tone hats
- **Hats take two dyes**, as two-tone armour does: the helm dye colours the hat, the **helm trim** dye its trim: the
  kappa straw hat's steel spike, the Santa Hat's white band and bobble, the turban's tail. Without a trim dye the trim
  keeps its own colours. The Equipment Dyer's "Helm trim" (and a GM's #dye helmtrim) sets it.

## 2026-11-17 · Any colour at the dyers
- **The Equipment Dyer, the Pet Groomer and the Weapon Enchanter now offer "Pick any colour..."** after their
  colour families: a colour picker opens with a colour square, a hue strip, hue, saturation, value and red, green,
  blue sliders with their numbers (and how strong a pet's dye is), the colour in hex, the colour before beside the
  new one, your recent colours and the dyer's own as swatches, and OK and Cancel. Your character (or pet, or weapon's
  aura) shows the colour while you pick it; Cancel puts it back. It works with the mouse (drag the square, the strip
  or a slider), a controller (up and down a row, left and right its value, L1 and R1 by ten, Start or OK to dye,
  Triangle to cancel), the keyboard (arrows, Tab, Enter, Escape, and typing a hex colour such as 3FA7D6) and a
  touch screen.

## 2026-11-17 · Toymaker Tinsel's new toys
- **The String of Lights**: a cape with a string of tiny twinkling lights in many colours along its edges, over your
  shoulders and down its sides, on a thin green cord. The lights move with you, and glow at night.
- **The Candy Cane Staff** is striped red and white, with a twinkle at its tip.
- **The Gingerbread Man**: become a gingerbread man with white icing eyes, a smile, three buttons and wavy icing at the
  wrists and ankles.
- **The Santa Hat's white ball no longer glows at night**: it is lit like the rest of the hat.

## 2026-11-17 · Bushy tinsel
- **The Christmas tree's gold tinsel is real tinsel now**: short twisted pieces along the garland, bushy from every side,
  where it was a flat strip.

## 2026-11-17 · Ride Santa's sleigh over Freeport
- **Santa's sleigh tour**: talk to Santa Claus by the Christmas tree and choose the sleigh ride; Santa calls everyone
  aboard, and anyone standing on or beside the sleigh when it leaves flies with him and the whole team over Freeport's
  harbor, gates and quarters, with Santa saying a word at each. You ride on the sleigh's deck the whole way and are
  set down beside the tree at the end.
- **You can run onto the sleigh** without jumping, and walk through Santa's team.

## 2026-11-17 · Volumes stay where you set them
- **Fx Volume and Music Volume are kept the moment you change them**: before, a volume turned down or off was only
  kept with Save Changes, so backing out of Options with Triangle put the old volume back, and a window closed any
  other way lost it at the next zone into a new world, login or start. The volumes are now kept as you move the
  slider, at 0 silent.

## 2026-11-17 · No more "Out of Memory" crashes with texture packs
- **The game no longer crashes with "wgpu error: Out of Memory"** on graphics chips with little memory of their own
  (laptops' Intel Iris Xe and other integrated graphics), most of all with a texture pack on in a busy place like
  Freeport. A texture pack's pictures are now kept within a graphics memory budget (256 MB on integrated graphics,
  1 GB on a graphics card); past it, the rest show the game's own textures. A pack's pictures larger than 1024
  (integrated) or 2048 (a card) a side are drawn at that size. If the graphics memory still runs out, the game makes
  its graphics again with a smaller budget and plays on, instead of closing.

## 2026-11-17 · Brighter Christmas globes, a steady ribbon
- **The Christmas tree's glass globes are brighter**: each shows its colour clearly by day and glows at night.
- **The tree's red ribbon no longer flickers** against the boughs, near or far.

## 2026-11-17 · Hats have an inside
- **Looking up under a hat** (the Santa Hat, the kappa's straw hat, the turban) now shows its inside, a shade darker,
  instead of seeing straight through it. The Santa Hat's white bobble is now round from every side.

## 2026-11-17 · The froglok's jump
- **Frogloks jump like frogs**: a froglok player now springs off with its legs thrown out straight below it, reaches
  down with them coming back, and lands in a deep crouch, from the froglok's own leap. Before, it borrowed the
  human's knee bend, which stood it stiff through the jump and stretched it tall as it landed. Every froglok body
  (the robed and spiked ones too), as its own player sees it and as other players on this client see it.

## 2026-11-17 · A robe's hem takes its trim
- **The dark robe's skirt now has a trimmed hem**: a trim dye on the legs colours the robe's lower band too, so Santa's
  robe has a white hem like a Santa suit.

## 2026-11-17 · Santa wears his hat
- **Santa Claus now wears his Santa Hat** by the tree: the hat a creature is given by its name was dropped because
  it changes none of its colours, so he showed his own red cloth cap.

## 2026-11-17 · Brighter Christmas globes, a steady ribbon
- **The Christmas tree's glass globes are brighter**: each shows its colour clearly by day and glows at night.
- **The tree's red ribbon no longer flickers** against the boughs, near or far.

## 2026-11-17 · The Santa Hat
- **Santa's hat**: a red pointed cap with a white band and a white bobble on the end, cut from the gnome's cap and
  fitted to any head (every race, illusions and were forms too). Santa Claus wears one; Toymaker Tinsel sells them
  for Holly Tokens. A helm dye colours the red, the white stays white.

## 2026-11-17 · Dark dyes on hats
- **A dark or black helm dye now darkens a hat** (the kappa's straw hat in black is black): before, a black dye only
  greyed it, so it looked undyed. Bright dyes still colour a dark hat (the turban), a little more softly.

## 2026-11-17 · Storms no longer clear as the camera turns
- **Snow, whiteouts and sandstorms stay put when you turn the camera**: turning the camera could swing it under a
  tree, an awning or an arch, and the storm then thinned to almost nothing (heavy snow looked clear) until it
  swung out again. The storm now goes by where your character stands, not where the camera is.
- **A storm's fog is as thick whichever way you face**: it is now measured from your eyes in every direction, so
  the ground at your feet no longer shows clear or fogged by which way the camera points.

## 2026-11-17 · Hats fit illusions
- **A hat (the Turban of Twisted Virtue, the kappa's straw hat) now sits on whatever body you wear**: an ogre pill,
  an illusion, a were form or a custom race's body. It is fitted as a helm would be, to that head, and fitted again
  when the illusion starts and ends; before, the turban could float over a troll's or a gnome's head or sit forward
  on an ogre's.
- A were's beast form, which wears no helm, now shows the hat too.

## 2026-11-17 · Globe bulbs, tinsel and wrapped presents
- **New Christmas decorations**: strings of glass globes in many colours, garlands of gold and silver tinsel and of red
  rope, and presents wrapped in patterned cloth, where a server puts them (Freeport's tree and its square). Their art
  is read from your own disc, whatever world it comes from.

## 2026-11-16 · Santa's sleigh stays on the ground
- **Decorations stay where they are placed**: a decoration made of a zone's art (Santa's sleigh) no longer drifts up
  into the sky; it stands on the sand where the server puts it.

## 2026-11-16 · Name plates in front of the presents
- **Names no longer disappear behind the presents**: the presents and the lights' cord round the Christmas tree were
  drawn over the names of players and NPCs standing among them. They are now drawn with the world, so a name in
  front of a present shows whole.

## 2026-11-16 · Presents under the Christmas tree
- **Presents under Freeport's Christmas tree**: wrapped boxes in red, green, blue, gold, silver and purple, some
  stacked, with ribbons and bows, round the foot of the tree.
- The tree's lights now follow its boughs.

## 2026-11-16 · Sandstorms blow fine dust, not discs
- **A sandstorm now looks like blowing sand**: thousands of fine, faint grains streaking past on the wind, sand
  skimming low over the ground, and soft sheets of dust drifting across, all in the storm's colour. The round flakes
  that flew at your face are gone, and nothing pops up right in front of the camera.

## 2026-11-16 · Christmas lights
- **Seasonal decorations from the server**: when a GM puts the Christmas season up on eqoaclassic.com, a great fir
  stands lit in Freeport's north plaza, wound with **twinkling lights in many colours** on a dark green cord, and a **gold star** on top.
  At night the lights glow on the sand round it (with Dynamic Lighting on).
- The fir is art from your own disc (a fir of Tunaria's northern forests), read while the season is up.
- A PS2 sees the plaza tree too, as a treant, without the lights.

## 2026-11-16 · Auras on hats
- **An aura put on your helm now lights a hat you wear** (the Turban of Twisted Virtue, say) instead of turning it
  back into a cloth cap: the glow, sparkles or trim wrap the hat.
- **Hats can be dyed**: the Equipment Dyer's helm colour (or a GM's dye) colours the hat; undyed, it keeps its own
  colours.

## 2026-11-16 · Helms on goblins, brownies, kerrans and orcs
- **Hair, caps and manes now go under a helm** on the new races' bodies, as a Dryad's do: the goblins' topknots,
  tufts, the ice goblin chieftain's mohawk and braid, the brownie's spikes and the brownie elder's red cap, the
  white tiger's and the maned lion's manes where they cover the head, the Deathfist slayer's hair and the orcs' long
  hair no longer stick out through the top or back of the helm.
- **Helms sit a little higher on goblins, brownies, the white tiger, the maned lion and the Deathfist slayer**, so
  the top of the head no longer shows through. Ears and horns still come out, as a gnoll's ears do.

## 2026-11-16 · Sandstorms in third person, and no hills through the storm
- **A sandstorm's blowing sand now shows in third person too**, not only in first person, filling the air round you
  and your character whichever camera you use, and it reads better against the dunes.
- **In a sandstorm or a whiteout the distant hills now disappear into the storm** (Freeport's mountains stood dark
  against a sand-coloured sky). The far horizon is the storm's colour, as everything nearer already was.
- **/weatherpreview whiteout** now brings the heavy snow with it, as a real whiteout does.

## 2026-11-16 · Pet dyes: clothing and body
- **The Pet Groomer now dyes a pet's clothing one colour and its body another**, as the Equipment Dyer two-tones
  armour: a djinn's vest and trousers, an efreet's kilt and bracers, a construct's plating, a zombie's rags, the
  drachnid's plated bodice apart from her spider body and skin.
- A pet that wears no clothing (a skeleton, an elemental, a spirit) is dyed whole.

## 2026-11-16 · Alt-Tab lets go of the mouse
- **On Windows, alt-tabbing (or minimising) while you look round with the mouse no longer leaves your cursor stuck in
  the game's window.** The game now hands the cursor back as soon as it loses the focus, and leaves it where it is
  instead of pulling it back into the game.
- Buttons and keys you were holding are let go as the window loses the focus. Coming back, the mouse look starts
  again only when you press and drag.

## 2026-11-16 · Sandstorms, whiteouts and fog in storms
- **Weather: the server's sandstorms and whiteouts, and fog in storms (Options -> Weather turns it down or off).**
  On eqoaclassic.com the weather now follows the ground: sandstorms blow over the deserts, snow and whiteouts on the
  icy lands, rain elsewhere, and none over lava, unless a GM calls a storm. Sand blows past you on the wind, a
  whiteout closes in to a few steps, names fade into the storm, and you hear the wind (quieter under a roof).
- **/weatherpreview sand** (or rain, snow, whiteout, clear; light, moderate or heavy) shows a weather on your own
  screen only, until **/weatherpreview off** or you travel to another world.

## 2026-11-16 · A hill giant's shadow is his shape
- **With Light Shadows on, a hill giant's lantern now throws his own shape on the ground round his feet**, as
  everyone else's does. His lantern rides inside him (he is taller than it), and his shadow was a dark square at his
  feet instead. A troll's or an ogre's head is no longer missing from its shadow either.

## 2026-11-16 · Hats worn from other bodies
- **A character can now wear a hat another body has built in**, given by a GM on eqoaclassic.com: the first is the
  kappa's wide-brimmed straw hat with its steel spike, sized to your head and worn in place of your helm (the hair
  is dressed as under a helm). Others see it on you; a PS2 shows your helm as before.

## 2026-11-16 · Dyed pets
- **Pets can be dyed** on eqoaclassic.com: a **Pet Groomer** now stands beside every Equipment Dyer. With your pet out,
  talk to the groomer and pick a colour, free, from the dyers' palette. A pet body can have **two colour areas** (the
  drachnid's torso and its spider body), each dyed apart; every other pet is dyed whole.
- Each form of a pet keeps its own colours. Everyone playing this client sees your pet's dyes; a PS2 sees its own colours.
- **An item can be such a hat too**: the first is the **Turban of Twisted Virtue**, the efreeti lord's turban, drawn
  on your head while you wear it in your helm's place.

## 2026-11-16 · Dryad helms
- **A Dryad's helm now sits right**: her locks, and the long tail down her back, no longer stick out of the top, the
  sides and the back of every helm. Under a helm her hair is tucked away, as a human's is, and the helm sits on her head
  as on a woman's.
- The Erych guardian, Haliai and Erych arbiter bodies too: their hair goes under the helm, and the helm sits a little
  larger and higher, so their heads no longer show through its top. Horns and fins still come out, as a gnoll's ears do.

## 2026-11-16 · See more players and creatures, farther
- **NPC/PC Display now starts at 48** (it was the game's 24) and **NPC/PC Distance at 200** (it was 100), in
  Options > Extended. You see more of the people and creatures round you, and farther out.
- If you had set your own numbers they are kept; you can still turn either down to the game's.

## 2026-11-16 · Auto-cast keeps Fervor up as a buff
- **Auto-cast now reads a paladin's Fervor as a buff**, not a heal: it is a damage shield you wear that heals you when
  you are hit, so auto-cast keeps it on you (casting it again when it wears off) instead of waiting for you to drop
  below half health. Other spells that heal their wearer when struck are read the same way.
- A Fervor slot you already set to auto as a heal keeps that until you change it: switch its auto off and on again,
  or type **/autocast Fervor buff**.

## 2026-11-16 · A clearer start page
- **The start page asks for one disc**: your *Frontiers* disc image. The 2002 disc, which only changes the older
  character art (F9 in the game), is now tucked under **Pre-Frontiers Models (2002), optional**: you do not need it
  to play. A 2002 disc you had remembered still shows itself.

## 2026-11-16 · Two auras on one weapon
- **A weapon can now wear two auras at once** on eqoaclassic.com, both drawn on the blade in your hand:
  **Icingdeath** carries the Sword of Virtue's glow and sparkles in blue together with its freezing drip, and
  **Twinkle** the Sword of Virtue's glow with the monk staff's twinkle at the blade's tip.
- Other players see both on your weapon too. An older client shows a weapon's first aura alone, as before.

## 2026-11-16 · The Wisp at character creation
- **Choosing the Wisp on the race page now shows the wisp**, glowing where a human's head would be, as character select
  and the world draw it. The page showed a plain human, face and all.
- **A Wisp's Color on the appearance page changes the wisp at once.** It kept the colour it was first drawn in until the
  review page.

## 2026-11-16 · The mouse on character select's scroll bar
- **Character select's scroll bar now takes the mouse**, on a server that keeps more than eight characters: click
  its top or bottom end to scroll a character, click above or below the handle to scroll a whole page, or drag the
  handle. The selected character stays selected while the list moves, as with the wheel.
- The mouse wheel over the list no longer ignores a trackpad's small turns: they add up to a row.
- The keyboard and the controller work as before.

## 2026-11-16 · The server's own account pages, and why a login is refused
- **The Station pages before the server list are now your server's own**, as a PlayStation 2 shows them after its
  patch: on eqoaclassic.com, Create User Name asks only for a name, a password twice and your e-mail address, Forgot
  Password for your name and e-mail, and Manage Account offers Change Password and Change E-mail. No billing, address
  or birthday fields.
- **A login refused because your account has no verified e-mail now says so** on its own page: "Your account needs a
  verified e-mail. Verify it at eqoaclassic.com/eqoa/password." Open the link we e-mailed you (or add your address on
  that page's E-mail tab), then log in again. Press Triangle (Escape) to go back to the login.
- A server whose patch has no Station pages shows the disc's, as before.

## 2026-11-15 · Sliders for flora, environment effects and weather
- **Options > Extended > Graphics > World's Flora and Environment are sliders now**, like Fog, from 0 to 100%.
  Flora is how much of the grass and plants round you is drawn; Environment is how strong the ground fog, dust,
  falling leaves and light shafts are, and how many birds fly in a flock.
- **A new Weather page** beside them has a **Weather** slider: how much of the rain and snow falls on your screen.
- Each starts at 100%, the game as it has always looked, so nothing changes unless you move one. 0% is the same as
  the old Off, and a setting of Off you chose before is kept.

## 2026-11-15 · Your alchemist's potions in its inventory
- **An alchemist mercenary's inventory now has a Stock tab**: the draughts, potions and cocktails your alchemists have
  brewed, each with its count. They used to be shown nowhere but the Potion stock box.
- Choose one to **Take a Stack** or **Take One** into your pack. The counts update while the window is open as your
  alchemist brews and throws.

## 2026-11-15 · Your mercenary's inventory and spell book
- **Your mercenary's Inventory opens a window like your own inventory** on eqoaclassic.com: press □ on your merc,
  choose Items, then Inventory (or type `/merc <name> inv`). Its tabs are **Worn** (what it wears, its own gear and
  its heirlooms where it wears nothing of its own), **Carried** and **Your Pack**. Beside the list are its level,
  hit points, power, AC and stats, which change as its gear does.
- Pick an item to **Equip**, **Unequip**, **Inspect** or **Take Back**. An item put on in place of another swaps them,
  the old piece going to what it carries. From Your Pack, **Give** hands it one of your items. Your own inventory
  has **Give to Merc** on each item you are not wearing while your merc is out.
- **Its Spells open a spell book like yours**, with ten slots (□ on your merc, Spells, or `/merc <name> spells`):
  Memorize puts a spell on a slot, Unmemorize takes it off, Unmemorize All empties them. Once you change them it
  casts only what its ten slots hold; until then it casts as it always has, and the slots show the ten it picks first.
- The server checks every move by the rules for a player's gear (class, race, level, two-handers, a full pack, lore
  items) and nothing is lost. A PlayStation 2 keeps the merc's boxes.

## 2026-11-15 · Tailoring in the Recipe Book
- **Character > Tradeskills > Recipe Book now lists Tailoring**, fourth after Jewelry, Armor and Weapons: choose it
  to see your tailoring recipes, as the other three show theirs. Until now only a server's patch added the row, and
  eqoaclassic.com sends none, so neither the web page nor the downloaded game had it.
- Jewelry, Armor and Weapons are where they were. A PlayStation 2 shows the row only with a patch that adds it.

## 2026-11-15 · Every race's monk kicks and strikes
- **A monk of any race now shows the monk's moves**: Flame Kick, Spinning Kick, Lightning Kick and Force Kick are
  the flying kick, and the Punches and Strikes, Lunging Mantis, Swooping Eagle, Pouncing Tiger and Roaring Dragon
  play their own moves, on an elf, a dwarf, an ogre, a troll or any race but the human, where they used to be a
  plain punch. The new races do too (a hill giant, a kerran, a gnoll...), and the Jal'Raeth and the merfolk move
  where they used to stand still. They borrow the human's moves, as the emotes do.
- You see it on your own monk and on every other player's, on eqoaclassic.com; the pixie, the fairy and the
  fungusman keep their own strike. A PlayStation 2 still shows the punch.

## 2026-11-15 · Twelve choices to a page
- **A box of choices now holds up to twelve before "More..."** on a server that sends that many (eqoaclassic.com):
  a coachman's or a waysender's stops, the Heroic Dungeons board, the Testing Heroes Vendor's wares, the Teleporter,
  a merc's spells and every other list are one box where they used to be cut at six. The Equipment Dyer's first
  question lists the armour pieces, the robe and the shield straight away, so dyeing a chest is one choice fewer.
- A list whose choices run long shows fewer a page so the box always stays on the screen. On any other server the
  boxes are as before.

## 2026-11-15 · Network Setup: eqoaclassic.com in one press
- **On the web page, Network Setup on the title is greyed out**: the page always plays on its own server, so the
  arrows pass over it and it cannot be chosen. Play and Options are as they were.
- **In the downloaded game, Network Setup has a "Use eqoaclassic.com" row** under the server's address, always
  there whatever address you have now: move down to it (the d-pad or the arrow keys) and press X (Enter), or click
  or tap it, and the game keeps eqoaclassic.com as its server and goes back to the title. The address row still
  takes any other server as before.

## 2026-11-15 · A target's level
- **The target box shows your target's level**, "Level 32" on the "Target" line above its name, on a server that
  allows it: no more guessing from the con colour alone. Extended > UI > Name Plates > Target Level turns it off.
- On such a server, **/con** in chat also tells you your target's level in a line ("a moss snake is level 22."), and
  a PlayStation 2 player can type `/t con` for the same.

## 2026-11-15 · Long spell descriptions in a window
- **A spell's description too long for the spell book's box can be read whole**: its last line ends in a □ button.
  Press □ (Q on the keyboard), or click or tap the description, and the whole description opens in the game's
  inspect window, the ability's name on top, scrolled with the d-pad, the arrow keys, the wheel or a finger; △
  (Escape), or a click off it, closes it. R1 and R2 still scroll the box itself. A description that fits looks as
  it always did.
- **The same at a merchant**: when an item's text or description is cut off (a spell scroll's, say), □ or a click on
  the description shows all of it, its stats and description together.

## 2026-11-15 · Six choices to a page
- **A box of choices (a coachman's destinations, a waysender's, a merchant-like list, a quest's answers) now shows
  up to six at once**, one under another, instead of three and "More…": a coach's five stops are all on one page.

## 2026-11-15 · Dyed Shadow Knight epics
- **A dye now colours the whole Shadow Knight epic** (Beheader of Isthiak, Downfall, the Epic Greataxe, their
  Heirloom and Ascended copies), not only the gem on the handle: the crimson blade and bands take the dye's colour.
  Any other weapon whose own colour is in its material (Virtus Ferrum's gold hilt, say) takes the dye the same way;
  steel stays lightly tinted as before.

## 2026-11-14 · Lore items at the auction
- **A Lore item is greyed out in the auction's sell list**, as the server refuses to list one ("Item is not auctionable"): no more choosing one only to be told no.

## 2026-11-14 · Safari's graphics stopping
- **On the web page in Safari (on an iPhone, iPad or Mac), the game no longer stops when the browser's graphics stop**
  ("The client stopped: … InvalidStateError: GPUCommandEncoder.beginRenderPass: Unable to begin render pass",
  "GPUDevice.createBuffer: Unable to create buffer", "GPUDevice.createCommandEncoder: Unable to make command
  encoder"): Safari ends its graphics when it runs short of memory, and the game now makes its graphics again and
  goes on, as it already did in other browsers, saying "The graphics card stopped for a moment".
- **Where it cannot**, the page says "The graphics stopped" with a Reload button instead of "The client stopped".

## 2026-11-14 · Battle music after a teleport
- **Music from the Options sound preview no longer keeps playing after a teleport** (or anything else that closes
  the Options window while its Sound page is up): the battle track the page previews now stops with the window.

## 2026-11-14 · Freezing at the tip
- **Spell-effect weapon auras** (the freezing drip) now sit at the tip of whatever is held: a sword's point, a
  staff's head, a bow's limb end, instead of at the hand.

## 2026-11-14 · New camps on the map
- **The map shows the new camps**: the Frosteye Orcs at the Snowblind Plains excavation, the Tae Ew Aggressors at
  the Stone Watchers, the Desert Bandits in Tak 'Xiv, the frogloks of the Burial Mounds, the Mossmouth Goblins, the
  hobgoblins of the Cyclops' Fortress in the Rathe, Quintashi's Lair and the beasts of The Hunt, each with its levels.
- **Camps whose creatures' levels changed show the new levels**: Cracktooth Orcs 21-30, Mossmouth Goblins 21-30, the
  Tae Ew of Brokenskull Rock 41-47, the South Barren Coast gargoyles 41-50, Tendora-Buki 46-50 and the others, and
  some camps sit closer to their creatures.

## 2026-11-14 · Hair, gnome caps and glasses in a GM's colour
- **A GM can colour a character's hair** (white, red, any colour), **a gnome's cap** and **a gnome's glasses**, each
  on its own: glasses no longer have to take the hair's colour.

## 2026-11-14 · Freezing weapons
- **Spell effects as weapon auras**: a GM can now put a spell's hand effect on the weapon in a character's hand, such
  as the ice dripping off a caster's hands ("freezing"), in any colour, at the hand or up the blade.

## 2026-11-14 · Energy shields
- **A shield or weapon can carry an energy skin**: the moving streaks of the old energy shield laid over its own
  look, in its colour, glowing at night. Dust's Heirloom Shield of Twisted Virtue keeps its square shape and its
  diamond and cross, now in crimson energy.

## 2026-11-14 · Circlets higher, bigger and in colour
- **Circlets** now sit higher, round the upper forehead and temples instead of across the eyes, and are a little
  bigger. The server can set how high each one sits, and a circlet can take a colour (Dust's is red).

## 2026-11-14 · The experience bar, checked
- **The experience bar** was checked against the server's level table at every level, at 60 (the way to your next
  mastery point) and with a death's debt: it was right, and it still draws exactly as the PlayStation 2's did. A GM's
  level 100 character no longer trips a check in test builds of the bar.

## 2026-11-14 · The web page stops dropping players out of the world
- **On the web page, the game no longer stops after a while in the world** ("The client stopped: Uint8Array@[native
  code]…", and the server seeing you vanish): the map, drawn in the background after you enter a world, made tens of
  thousands of pieces of graphics memory a minute and left every one for the browser to clean up whenever it got
  round to it; where the graphics memory ran out first, the next piece the game asked for came back empty and
  stopped it. Each piece is now given back the moment it is done with, as are the
  menus' and the text's each frame, and a piece the browser cannot give is skipped instead of stopping the game.
- If the game does stop, its message now says what went wrong as well as where, for the next bug report.

## 2026-11-14 · Character select shows the right character from the start
- **No more wrong character for a moment at character select**: on an account with more than eight characters,
  the character shown beside the list could be the one first in the short list the server sends at first (your
  most recently played) until the whole list came, so the first name was selected but another character stood
  there. The character shown now always matches the one selected, and wears its own colours from the start.

## 2026-11-14 · Bow auras at the grip; circlets
- **A weapon aura on a bow** now sits at the hand, on the bow's grip, instead of floating off past it.
- **Circlets**: a GM can now give a character a glowing circlet round the head made from an epic's effect, such as
  the monk staff's ring of light. It shows while no helm is drawn (a hidden helm counts as none).

## 2026-11-14 · Weapon aura sparkles placed along the blade
- **Where a weapon aura's sparkles sit** can now be set by the server, from the hand up to the tip: the druid staff
  glow now sits mid-blade on a scimitar instead of near its tip.

## 2026-11-14 · The Android app updates itself
- **No more downloading each new APK by hand**: the Android app now looks for a new build when it starts and every
  ten minutes while you play, downloads it in the background (a dropped connection picks up where it stopped), and
  asks you when nothing else is on the screen: "A new version is ready", with what is new in it. Install now, or
  Later (asked again in half an hour).
- **Install now** leaves the world if you are in it, then Android's own screen asks you to confirm: tap Update.
  Android closes the game to install it; open EQOA again after. Your settings, servers and disc stay as they were.
- **The first time only**, Android asks you to allow EQOA to install apps: the game takes you to that setting, turn on
  "Allow from this source" and come back. Cancel either screen and the game asks again later.
- This build has to be installed by hand one last time, from the release page; the ones after it come by themselves.

## 2026-11-14 · Weapon auras sit on the blade
- **An epic's sparkles on a borrowed weapon** now sit along that weapon's own blade, where they sit on the epic (a
  druid staff's sparkles near the top of a scimitar or an axe, not floating past its tip).

## 2026-11-14 · Move and resize the touch controls with your fingers
- **Move and resize the on-screen controls by touch** (phones, tablets and the Android app): Options > Extended >
  Touch Controls > Layout > Move Touch Pad, then leave the menu. Drag the left side, the right side or Start and
  Select wherever you like, and pinch with two fingers to make the controls bigger or smaller. They stay where you
  leave them. Tap Done on the bar when finished, or Reset to put everything back.
- **Start and Select at the bottom**: Touch Controls > Layout > Button Layout has a second layout, Bottom, that puts
  Start and Select down between the two sticks instead of at the top of the screen. Classic is the layout as it
  was.
- **All the touch settings in one place**: Touch Stick Size, Touch Button Size, Touch Opacity and Touch Edge moved
  from Other to their own Touch Controls menu, beside the new rows. Reset Touch Pad puts the sizes and the place
  back.

## 2026-11-14 · Weapon auras
- **Weapons can wear an epic's aura**: a GM can now give the weapon in a character's hand (main hand, off hand, or
  both) the look of an epic weapon: its glow by night and its particles. The first is the necromancer's Sickle of
  Avhi Escron's tainted aura, a green glow with a green mist rising off the blade, on whatever weapon that hand
  holds. It shows on any weapon held there and goes away with an empty hand.

## 2026-11-14 · Plane of Sky isles on the map
- **The map names every isle of the Plane of Sky**: "Main Isle", "Isle of Wonder", "Rain Chain 3", "Night Chain 1",
  "Snow Chain 2" and the rest are written on the isles themselves, in the map's place-name style. Where two names
  would cover each other one moves just above or below; the smaller is left out if there is no room, and comes back
  as you zoom in.

## 2026-11-14 · Plane of Sky isles by name
- **Where you are in the Plane of Sky**: the map's title, the start menu's Location and the group's waypoint line
  now name the isle you are on: "Plane of Sky (Night Chain 1)", "Plane of Sky (Rain Chain 3)", "Plane of Sky
  (Main Isle)", "Plane of Sky (Isle of Wonder)" and so on, for every isle of the Rain, Day, Night, Snow and
  Desolation chains.

## 2026-11-14 · Cleaner armor trim
- **Trim dyes stay on the trim**: the trim colour no longer speckles or smears onto the armor around it. On cloth
  it now fills the yellow bands and the cream padding whole, with clean edges, and leaves the brown leather alone;
  the stray flecks of trim colour on other sets' leather, mail and robes are gone too.

## 2026-11-14 · Helm trim auras and cape auras
- **Helm auras**: a trim aura on a helm now lights the helm's trim (the cloth helm's cream bands, and so on), as it
  already did on the rest of the armour.
- **Cape auras**: a cape can now wear an aura of its own, a glow, sparkles or both, in its own colour. Capes have no
  trim, so a trim aura on a cape makes the whole cape glow.
- **Capes on aviaks** now sit on the shoulders instead of riding up the back of the head; kappas' and hill giants'
  capes sit a little lower too.

## 2026-11-13 · Trim dyes on every armour
- **Armor trim on every set**: an Armor Dyer's trim colour now shows on cloth, leather, chain, banded, scale and the
  monk's wraps as well as the plate: cloth's yellow bands, leather's studded bands and buckles, the leather straps of
  chain and scale, the steel plates of banded armour, and so on, each set its own trim.
- Robes take it too (their top the chest's trim, their skirt the legs'), and so do most helms. A piece whose art has
  no trim (the plate's gauntlets, the plain steel helms) looks as before.

## 2026-11-13 · 154 more camps on the map
- **More camps on the map (M)**: besides the 49 popular XP camps, the map now marks 154 more of the hunting camps
  from the EQOA-Data map guide that this server really has: 137 in Tunaria and 17 on Odus. They wear a darker
  "XP" badge so the popular ones still stand out. Hover or tap one for its card: its name, where it is, the levels
  of its creatures here, the rare creatures near it and the notable drops of its area.
- A camp whose name alone would not say which it is carries its area: "Undead (Druid's Watch)", "Goblins
  (Guardian Forest)", and a side where one area has two ("Tae Ew (Dinbak, east)").
- Zoomed out, only the popular camps and the coaches are shown, as before; zoom in a few steps and the others
  appear.

## 2026-11-13 · Auto Save Options
- **Auto Save Options** (Options > Extended > Other > General, off by default): turn it on and every change you
  make in the Options window is kept as soon as you back out of the page you made it on, so you no longer have to
  go back to Save Changes. Backing out of the Options menu itself saves too, instead of putting everything back.
  Off, the game works as before: only Save Changes keeps your changes. Turning it on takes effect when you back out
  of its page.

## 2026-11-13 · Stat maximums in Character > Summary, auto-cast keeps self buffs
- **See how far each stat can go**: in Character > Summary every stat now shows its value and its maximum, as
  "346/435", so you know your target while you train. The maximum is your level's cap plus whatever your Combat
  Mastery stat-max purchases (Brawn, and the others for each stat) have added, and it updates as soon as you buy or
  remove one.
- **Auto-cast**: a buff on yourself (such as the necromancer's Ebonweave) is no longer switched to a pet slot
  when your pet changes around the time you cast it. A slot that was already switched shows as a buff again.

## 2026-11-13 · Key combinations, chat tabs, spell bar opacity, pets you walk through, shared shortcuts
- **Key combinations on the Controls page**: holding Shift, Ctrl or Alt while you pick a key now binds the
  combination (Shift+1, Ctrl+F, Alt+2...) instead of the character it types ("!"). The binding fires when you press
  that key with the same modifiers held; the key on its own keeps doing what it did. Works for macros' triggers too.
- **Chat tabs**: send any kind of chat to a tab of its own, up to three tabs besides Main, in **Options > Extended >
  UI > Chat Tabs: Talk** (say, tells, group, guild, shouts) and **Chat Tabs: Game** (combat, loot, rolls, experience,
  system). A tab's lines no longer show in Main. With the chat box open, the tabs' names sit above it: click one to
  show it (a tab with new lines turns green), or type `/tab` (next tab), `/tab 2` or `/tab Loot`. Name a tab with
  `/tabname 1 Loot` (eight characters at most). Everything stays in Main until you choose otherwise.
- **Spell Bar Opacity** (Extended > UI > HUD Layout): how solid the frames of the Stacked Spell Bars are, 0 to 100%.
  The spell icons always stay fully visible.
- **Pets pass through you**: your pet, other players' pets and mercenaries no longer block your walk or make you
  slide round them (Extended > Other > Combat > Pets Pass Through, on by default; off, they are solid as before).
- **Same Shortcuts on Every Character** (Extended > Other > General > Same Shortcuts): your L2 quick-chat menus are
  kept for your account. Turn it on and the character you are playing gives the account its menus; every other
  character of the account gets them when it enters the world, and a change on any character is kept for all.
  Off, each character keeps its own, as before.
- **Jal'Raeth helms fit better**: on the robed and channeler bodies the helm sits higher and is a little taller, so
  the brim is above the eyes and the top of the head stays inside it.

## 2026-11-13 · Glowing armour trim, and dark auras
- **Armour trim can glow**: the gold trim of plate armour (the plain plate and the ornate plate) can now light up in
  an aura's colour, the trim itself bright and a soft halo bleeding off it onto the steel, stronger along the
  armour's outline, with the same slow shimmer and pulse as the body auras. It follows every move. The server can
  give it to a creature's armour or to any worn plate piece, alone or with the shell round the piece.
- **Dark auras**: an aura in black (or nearly black) is now a shadow instead of a light. A dark shell wraps the body
  in a smoky halo that darkens what is behind it, with a faint violet sheen on its outline so it still shows at
  night; a dark trim takes the trim toward black under a dark sheen, with smoke off it. Any aura can be dark, on a
  creature or on a piece of armour. These show once the server sends them.
- **A character's own aura**: a GM can now give one character (or one mercenary) an aura on a single armour piece,
  or on their body: a body aura wraps the skin and underclothes, and any armour worn covers it up, each armour piece
  able to carry its own. Only that character shows it, not everyone wearing the same item.
- Everything without such an aura looks exactly as before.

## 2026-11-13 · Mr. Moogie's aura covers his mane
- **The aura over Mr. Moogie's mane no longer has holes.** His mane is two layers of hair back to back, and the
  shell of light was bent the wrong way where they meet, leaving dark, hole-like patches and stray bright shards in
  it. Each side of the mane now carries its own layer of the aura, so the glow wraps the mane as evenly as the rest
  of him.
- Creatures without an aura look exactly as before.

## 2026-11-13 · The minimap on a scroll
- **The minimap now hangs on a scroll, like the spell bar's**: the same parchment round the map, with a wooden roller
  and its brass knobs across the top and another across the bottom. The map inside is the same size and nothing of
  it is covered; it moves, zooms and opens the big map as before.
- Prefer the old plain border? Turn **Extended > UI > HUD Layout > Minimap Scroll Frame** off.

## 2026-11-13 · A glowing NPC's aura
- **Glowing creatures now wear one aura round their whole body**: a creature the server gives a glow, such as
  **Mr. Moogie** in Freeport, is wrapped in a single soft, form-fitting shell of light in its glow colour that
  follows its body, head, legs and tail exactly as it moves, brightest along its outline with a slow shimmer and
  pulse, as some buffs looked in Anarchy Online. It replaces the rising sparkles of the last build.
- **Auras are a template the server can give any creature or armour piece**: the shell, the Sword of Virtue's rising
  sparkles (or another item's) over the body, or both, each in its own colour; and on a worn piece alone, so a
  character's bracers can glow red and their breastplate blue. These show once the server sends them.
- Every other creature, and every player, looks exactly as before.

## 2026-11-13 · Ornate plate at character select
- **Your armour now shows at character select on the Heirloom Test Server.** A character in the server's ornate
  plate (its own armour set, with or without a trim colour) stood at character select in plain clothes, though the
  armour showed in the world. Character select now reads the plate's art off the disc the moment the
  server says it uses its own armour, and the character is drawn in it as the world draws it, trims and dye included.
- On every other server character select is exactly as before.

## 2026-11-13 · Froglok helms seated as the PS2's were
- **A Froglok's helm sits closer to its head again**, as it did on the PS2 with our old patch: lower and snugger
  over the crown, following the head as it moves, instead of riding high and loose. The sides of the head and the
  snout may show past the helm's edges, as they did there. Every helm, on frogloks robed and spiked, and on ghouls.

## 2026-11-13 · Stacked spell bars, a chat box that stays open, glowing NPCs, group loot rules and instances
- **Stacked Spell Bars** (Options > Extended > UI > HUD, off by default): on a computer your first two ability bars
  are drawn as two rows of five, one above the other, just above the chat box, a little smaller (95%) and with no
  name box popping up over them. Click a slot to use it; right-click it to turn its auto-cast. They move with the
  chat box when you move it (Move HUD). Playing with a controller or a touch screen keeps the usual bar.
- **A key for every slot**: Options > Controls now has **Bar 1: slot 1** to **Bar 2: slot 5**. Pick one, press a key,
  and that key uses the ability on that slot (with or without stacked bars). None has a key until you give it one.
- **Chat Always Shown** (Options > Extended > UI > Chat, off by default): the chat box stays open at its full size
  with your last lines in it, and no longer slides away when nothing is said.
- **Glowing NPCs**: on the Heirloom Test Server some creatures can now glow in a colour of their own, as **Mr. Moogie**
  does in a soft red. Every other creature looks exactly as before.
- **GM flight through walls** (/noclip, for the server's GMs): the client now flies straight through walls, floors
  and ceilings while it is on.
- **Group loot rules**: a group's leader now finds **Loot Rules** under Community > Group > Raid even outside a raid:
  **Free for All** or **Need Before Greed** (the rule in use is marked with *). The same as typing /grouploot.
- **Add to Instance** and **Remove from Instance** under Community > Group > Raid (in a group or a raid): they act
  on your target, as /addinstance and /removeinstance do. The server says who may.

## 2026-11-13 · Froglok helms, Mermaid robes and armour
- **A Froglok's helm now fits its head**: wider and deeper, it sits down over the whole head above the mouth,
  instead of perching on top with the sides and back of the head poking out through it. Every helm, on frogloks
  robed and spiked, and on ghouls.
- **Mermaid robes**: the sleeves now follow the arm down to the wrist with a normal cuff, instead of stopping at
  the elbow in a huge bell.
- **Mermaid chest armour and robes no longer cover the chin**: the collar now sits at the neck, where before it
  stood up over the mouth, and a Merman's broad chest no longer shows through his chest armour. Mermen, mermaids,
  sirens and the sea king, every armour set.
- Every other race's helms, armour and robes are exactly as before.

## 2026-11-13 · Target cycling skips familiars; no false crash reports when leaving the browser page
- **Tab, R1 and L1 no longer pick familiars.** Cycling targets (Tab or R1 for the next creature, ` or L1 for
  you, your group and your pet) now passes over **Healbot** and other familiars an item calls, a wizard's own
  **Familiar** (Minor Familiar to Arch Familiar, Gargoyle Familiar) and the non-combat pets (Crazy Contraption,
  Invention, Swamp Friend). This works the same on a keyboard, a controller and a touch screen.
- You can still target a familiar on purpose: **click it**, hold the target button for the **crosshair**, or press
  **6** for your pet. Combat pets are unchanged: a wizard's Guardian or a magician's, necromancer's, enchanter's or
  charmed pet is still yours with L1, and merchants and other townsfolk are still cycled to.
- **Browser page:** leaving the page while the game was in the middle of a frame (most often in Firefox, by going
  Back, typing an address or opening a bookmark) sent a false crash report at your next login: "The game client
  stopped: ... runner.rs:683:69: RefCell already borrowed". Leaving the page no longer counts as a crash, and old
  reports of it saved in your browser are dropped without being sent.
- If the browser stops the game itself while you play (Firefox's "This page is slowing down" **Stop**, or running
  out of memory), the page now says so within two seconds and offers **Reload**. Before, the game just froze.

## 2026-11-13 · Ornate plate (armor set 9) and trim dyes
- **Ornate plate** (armor set 9), the gold-and-steel plate that was on the disc all along, is now drawn on the
  Heirloom Test Server without any patch: the Ornate armor pieces show as ornate plate (with the plain plate helm),
  in the world and at character select. On a PS2, or an older client, they show as plain plate.
- **Trim dyes**: plate's **gold trim** can now be dyed apart from the rest of the armor, so a dyed suit no longer
  mutes its trim. Ask an **Armor Dyer** for **Armor trim** (the last choice), then all your armor's trim or one piece
  (chest, bracers, legs or boots). The trim takes the color you pick at its own shading; the rest of the piece keeps
  its own dye. The plain plate (set 4) and the ornate plate (set 9) have trim; other armor has none to dye.
- Armor with no trim dye looks exactly as before. Needs the Heirloom Test Server's update; on any other server
  armor is drawn as before.

## 2026-11-13 · The browser page survives a graphics driver reset
- In the browser, when the graphics card's driver resets (on Windows: the screen flickers black, and the game
  stopped with "the browser gave no new graphics device"), the game now **waits for the graphics card for about
  50 seconds** instead of 16, asking the browser afresh each time.
- If WebGPU still can't be had, the game **switches to WebGL2 and carries on**: you stay where you were, and a
  notice says it now draws with WebGL2. It stays on WebGL2 until the page is reloaded; a reload tries WebGPU again.
- The downloaded program is unchanged.

## 2026-11-13 · Weapons glow in their own colour
- A weapon or shield with a colour of its own now **glows in that colour**: its glow, sheen and sparkles take the
  colour's hue at the glow's usual brightness, and the rest of it is tinted lightly. The first is the **Heirloom
  Sword of Twisted Virtue**: the Sword of Virtue with a crimson, evil aura in place of its white-cyan one.
- **Weapon and shield dyes from the Armor Dyers now show** the same way (before, only armour dyes were drawn).
- Plain weapons look exactly as before. Shown in the world and at character select. Needs the Heirloom Test
  Server's update; on any other server weapons are drawn as before.

## 2026-11-13 · Mercenaries hidden from the raid window (a toggle shows them)
- The raid window now lists **players only**; mercenaries no longer take up its rows. You can still target a mercenary
  in the world, and L1's group cycle still reaches it.
- To see them again, with their gold coin: Options > Extended > UI > **Group & Raid** > **Raid Mercenaries** > **Shown**.

## 2026-11-13 · Feature requests, apart from bug reports
- Have an idea for the game? **Type /feature and what you would like**: the bug report window opens with
  **Feature Request** already picked and your words in it, ready to send. Feature requests now reach the GMs
  apart from the real bug reports.
- **Feature Request** is also the last choice in Bug Report's list (F3, or Support in the start menu). A PS2
  player can pick it there too, or type **#feature** and the request in chat.
- Needs the Heirloom Test Server's update; on another server /feature goes to the server as typed.

## 2026-11-12 · The map's arrow can turn with your camera
- New row **Extended > UI > Map > Map Pointer**: what your arrow on the minimap (and the map) points along.
  - **Facing** (the default, as before): the way your character faces.
  - **Camera**: the way your camera looks, as the compass does, so looking around while standing still
    turns the arrow too.

## 2026-11-12 · Mercenaries marked with a coin in the raid window
- In the raid window a **mercenary's row now shows a gold coin** where a player's shows its role (shield, staff or
  sword), so you can tell hired hands from players at a glance. Players' rows are unchanged.

## 2026-11-12 · Mercenaries in the raid window: click them to target them
- **Mercenaries now show in the raid window**, each under its owner's group, with its health and power bars.
  **Click one** to target it (or reach it with L1's group cycle), as you target any raid member: in a raid you
  could not target a mercenary before, since the raid window had no row for it.
- A mercenary takes **no place** in a raid's group of four: a group with two players and their two mercenaries still
  shows **(2/4)** in Raid > Move to Group. A mercenary goes with its owner, so its row is not dragged, and Move to
  Group on it says to move its owner instead. Needs the Heirloom Test Server's update (on an older server the raid
  window is as before).

## 2026-11-12 · The auction search reaches level 60 items by default
- The auction's search form now opens with **Max. Level 60** (it was 50, the disc's own), so level 60 items show
  without changing it first. A server whose patch sets its own maximum still uses that one.

## 2026-11-12 · Your mercenary's menu no longer leaves its info box on screen
- Pressing □ (Q) on **your own** mercenary now opens its menu alone: its info box no longer stays on screen beside
  the menu and after you close it. □ on anyone else's mercenary still shows its info box (name, class, level).

## 2026-11-12 · Mercenaries: their class at a glance, and a menu of their own
- **Press □ (Q) on a mercenary** and its details box now shows its **class** under its name, and for a
  healer whether it is **Defensive** or **Offensive**.
- **Press □ (Q) on your own mercenary** to open its menu: **Advice** from it, its **Spells** (turn any of
  them on or off), its **Stance**, a healer's **Be offensive / Be defensive**, and **Dismiss** (asked again
  before it goes). Needs a server with mercenaries (the Heirloom Test Server); on a PS2, type `/merc menu`.

## 2026-11-12 · Power bars in the group and raid windows
- **See your group's power**: a thin blue power bar now sits under each group member's health bar, for
  other players and for mercenaries in your group alike, and under your pet's health too. They move as
  people cast and as their power comes back, wherever they are, near or far.
- **The raid window** keeps its thin blue power bar under every member's health.
- **Turn them off** in Options > Extended > UI > **Group & Raid** > **Power Bars** (on by default). Raid List
  moved to the same page. On a server that does not send others' power, the windows are as before.

## 2026-11-12 · Sun Shadows and Light Shadows on Windows; your own shadow from your lantern
- **Sun Shadows and Light Shadows now work in the Windows download.** Until now they did nothing there (the
  options turned on, but no shadow was drawn); a copy built from the source code had them. Turn on **Dynamic
  Lighting** too: both shadows need it (Options > Extended > Graphics > Lighting).
- **Your own character now casts a shadow from your lantern** with Light Shadows on, as everyone else's does: a
  small shadow at your feet, and under a gargoyle (or any race) hovering in the air, the shape of its body and wings
  on the ground below.

## 2026-11-12 · Loading tips without "Did you know"

Every loading tip is now a plain sentence ("You can type /stuck to return to your bind point when you cannot move."), without the "Did you know" in front.

## 2026-11-12 · Barbarian tattoos
- **Barbarians can now choose a tattoo** when you create one: on the Customize Character page, under Face and the
  hair rows, the **Tattoo** row offers **Off**, **Bands** (the blue-grey blocks and bars) or **Crest** (the framed
  brow and eye band), on any of the four faces, **men and women alike**. A barbarian man's first step,
  **Face's own**, keeps the face as the game paints it (his second and fourth faces come with their own woad).
- **Change it later** from character select: Options > **Customize Character**.
- Other players with this client see your tattoo too. On a PS2 your barbarian shows the face you picked as the
  game has it. Needs a server that offers tattoos (the Heirloom Test Server).

## 2026-11-12 · Character select: Wisps, their colour, and more about each character
- **A Wisp now looks like a Wisp in Customize Character**, and stays one after you press Accept there (it turned
  into a plain human until you logged in).
- **Wisps have a Color**: choose your wisp's glow when you make a Wisp, or change it any time at character select's
  Customize Character. Everyone sees it in the world. Natural is the wisp's own glow.
- **Character select now shows four lines** under your character on servers that send them: its level, its CMs
  (mastery points earned, spent and unspent), its race (its own name: Ratman, Wisp, Jal'Raeth...) and its class.

## 2026-11-12 · Following from a tab in the back
- **A character on /follow keeps close behind the one it follows when its tab or window is in the back.** A tab
  you are not looking at gets fewer frames (the browser saving power, a busy computer running several clients), and
  each of those frames used to run all the steps it had missed in one straight line: the follower overshot, ran
  back and forth and dropped far behind. Each frame now catches the missed steps up one at a time, turning toward
  the one followed at every step, as it does on screen.
- A tab or window in the back also skips the work that only shows on screen (shadows, lights, mist and plants), so
  it keeps its pace better while you play in another.

## 2026-11-12 · Ambient Occlusion without the dark aura
- **Ambient Occlusion no longer draws a dark aura round characters and models.** The ground, walls and sky seen
  just past a character's outline (or a post's, a cactus's, a tree's) stayed their own colour instead of a grey
  shadow that followed the model wherever it stood. Corners, the foot of a wall and the ground right at a
  character's feet are still darkened as before. (Options > Extended > Graphics > Lighting > Ambient Occlusion;
  it is still off unless you turn it on.)

## 2026-11-12 · Tips on the title screen
- **The title screen now shows a tip** in the space under Play, Network Setup and Options, a new one every few
  seconds.
- **Tips now match your server:** on the Heirloom Test Server you see every tip; on the Live Server (and any
  other server) only tips about the client itself: lighting, the buff window, the raid window, keys, settings and
  so on. The title screen goes by the server you picked last. Options > Extended > Other > General > Loading
  Tips turns them off in both places.

## 2026-11-12 · Buffs: right-click to remove
- **Left-click a buff** to select it (its name and time left show); **left-click it again**, or anywhere else, to
  unselect it. Left-clicking another buff selects that one instead.
- **Right-click a buff to remove it**, no need to select it first. On a touch screen: **tap** to select or unselect,
  **press and hold** to remove. Harmful effects still can't be removed; the bar says so.
- **On a controller** (hold **R2**, press **L2**, then the d-pad): **✕ selects** the highlighted buff (or unselects
  it), **□ (Square) removes** it, **△ or L2** gives the d-pad back. **On a keyboard** (hold **C**, press **Z**, then
  the arrows): **Enter** selects, **Backspace** removes, **Escape** is done.

## 2026-11-12 · Quest markers over NPCs
- **A yellow "!" floats over an NPC's name when it has a quest you can take right now**, and a **yellow "?" when you
  can move one of your quests on there right now**: someone you are sent to speak with, or a turn-in you are carrying
  the items for. It changes as you go: take the quest and the "!" goes, the "?" shows where to go next.
- The game masters choose which quests show them. To start with, **every race and class's first quest** at its
  starting city or homeland has them.
- The marks are bigger up close and smaller far away, and show wherever the NPC's name does.
- Turn them off or on in **Options > Extended > UI > Name Plates > Quest Markers** (on by default). On a server that
  does not send them nothing changes.

## 2026-11-12 · The buff window and loading screen tips
- **Your buffs now have room for two rows** at the top of the screen (up to 16), and your **pet's buffs sit in a
  smaller third row** just under them, instead of under the pet's bar.
- **Click (or tap) a buff** to see its name and how long it has left. **Click it again to remove it.** Only buffs
  you would want gone can be removed: a poison or another harmful effect stays, and the chat says so. Your pet's
  buffs can be removed the same way, and so can the Tester Pro's.
- **On a controller:** hold **R2** and press **L2**, then use the d-pad to walk your buffs (left and right along a
  row, up and down between rows); each shows its name and time left. **✕ removes** the lit one, **△ or L2** gives
  the d-pad back. **On a keyboard:** hold **C** and press **Z**, then the arrows, **Enter** removes, **Escape** is done.
  You can still walk and turn meanwhile.
- **Loading screens now show a tip**: one "Did you know..." line about a command or a feature, a different one each
  time, when you enter the world, zone, coach, gate, die and return, or log out.
- Both are in Options > Extended: **UI > HUD > Buff Window** (Off brings back the old single strip) and **Other >
  General > Loading Tips**.

## 2026-11-12 · Mermaid helms sit at the brow
- A Mermaid's helm now sits forward on her head, its front at her brow as on a human, instead of a little behind
  it with her face standing out of the front. Mermaids, mermen, sirens and sea kings, every helm.

## 2026-11-12 · Square deletes in every text box
- **On a controller, Square (□) now deletes a letter in a bug report or a help request**, the same as it does in the
  chat line. After a keyboard key had been pressed (F3 for a bug report is one), the text boxes switch to their
  short keyboard layout, and Square did nothing there. It now deletes on either layout, in every box you type in:
  the chat line (in the world, in a trade and in a duel's wager), bug reports and help requests and their replies,
  mail and tells, the auction's search and sell fields, the group finder, the fishing window, gear set names, quick
  chat lines, map marker names, and the name, account and server fields before you enter the world.

## 2026-11-12 · Chat while trading
- **You can chat during a trade.** With the trade window open, Enter opens its chat line, the same way it does in
  the world; `/` starts it with a slash, T with `/tell` and R with `/reply`. Clicking or tapping the chat box opens it
  too, and R3 (or Space or G) still does. Say, tells, group, guild, shout and slash commands all work from it.
- Typing in it never touches the trade: Q, E and every other key are part of your message, and Escape closes the
  chat line first; press Escape again to cancel the trade as before. E (✕) and the mouse still pick items.
- The same goes for a duel's wager window.
- On a phone or a tablet, your own keyboard now comes up for the trade's chat line, and for the other windows you
  type in (mail, bank, help requests).

## 2026-11-12 · Ready checks
- A raid's leader or helper, or anyone in a regular group, can type **`/readycheck`**. Everyone else in the group
  gets a small **"Are you ready?"** pop-up at the right of the screen with **Yes** and **No** and 30 seconds on a
  bar. It never stops you moving or fighting: click or tap Yes or No, or on a controller hold **R2** and press
  **right**, pick with left and right and press **✕** (on a keyboard, hold **C** and use the arrows and Enter).
  You can also type `/ready` or `/notready`.
- Whoever asked hears **"Everyone is ready"**, or **"Raid not ready"** (or "Group not ready") with the names of
  who said no and who did not answer in time.

## 2026-11-12 · Mermaid capes hang from the shoulders
- A Mermaid's cape now hangs from her shoulders down her back and tail. It had been carried too high, so its collar
  rose round her head like a helm; now her head is clear above it, on every cape style and on mermaids, mermen,
  sirens and sea kings alike.

## 2026-11-12 · Mermaid helms and capes
- **Capes now show on Mermaids** (mermaids, mermen, sirens and sea kings). The cape hangs down the back over the tail
  and sways with the tail as she treads water and swims. Every cape style works.
- **Helms sit better on Mermaids**: a little lower and snugger on the head, so the crown no longer shows through the
  smaller helms. Her hair (and the enchanting siren's tiara) is tucked away under a helm, as a human's is, instead of
  streaming out of the back of it.

## 2026-11-12 · Floating races stay in the air when they emote
- A Mermaid (merman, mermaid, sirens, sea king), a Gargoyle or a Jal'Raeth no longer drops to the ground to wave,
  bow, point or cheer: they emote at the height they float at, their tail treading, their wings beating or their
  legs crossed as when they are idle. Everyone using this client sees it the same way, yours and others'.

## 2026-11-12 · The raid list in its groups, with role icons
- On a server with raids, the **raid list** now sorts everyone into **Group 1, Group 2, Group 3...** of up to four,
  each under a small label, in the order they joined. A big raid fills more columns, and the mouse wheel over the
  list steps through the groups when they do not all fit.
- Each member's health bar has a small **role icon**: a blue **shield** for Warriors, Paladins and Shadow Knights, a
  green **staff** for Clerics, Druids and Shamans, and a red **sword** for everyone else.
- The **raid leader and the raid helper** can move members between groups: drag a name onto another group (or onto
  a member of a full group, to swap the two), or target the member and choose **Community > Group > Raid > Move to
  Group**. Typed: `/raidgroup <name> <number>` and `/raidswap <name> <name>`; `/raidgroup` alone lists the groups
  in chat. Groups are for organising: experience, loot and group spells work as before.

## 2026-11-12 · Mermen may be sea kings
- A male Mermaid may now choose the **sea king**: a green-scaled merman with a fin crest, at a merman's height. He holds
  your own weapons (not his trident), wears chest armour, bracers, gloves and a helm like any merfolk, and his skin
  takes the colour choices.

## 2026-11-12 · The web page says why the game stopped
- In the web page, a rare fault could freeze the game with only a small "Something in the page failed" line, and
  the bug report you sent later said only "RefCell already borrowed". The page now stops the game at once with
  the Reload notice, and keeps the real cause for your next bug report, so it can be found and fixed.

## 2026-11-12 · Auto-cast knows your pet summonings again
- Auto-cast no longer mistakes a pet summoning (Summon Efreeti Lord, the necromancer's bones and spectres, the
  enchanter's golems, the druid's spirits, familiars...) for a buff: right-clicking one sets it to summon your pet
  when you have none, and it is never cast over a pet you already have.
- A summoning you had already set as a buff is switched to a pet summoning by itself (the chat box says so). If a
  slot set as a buff ever brings a new pet, it is switched the same way.

## 2026-11-11 · Extended is tidier, boxes keep their pace, Compact keyboard from a controller
- **Options > Extended** now opens on four entries: **Graphics** (Video, World, Lighting, Characters, Textures),
  **UI** (HUD, HUD Layout, Name Plates, Map, Number Colors, Merc Colors, DPS Meter, Chat), **Other** (General,
  Combat, Camera, Touch, Sound) and **Multi-boxing settings**. Every setting is still there, set as you left it;
  some moved to the page of their kind: Name Distance and Overlapping Names are under UI > Name Plates, the DPS
  meter's rows under UI > DPS Meter, Update Notices and Loading Screens under Other > General, the touch pad's
  sizes under Other > Touch.
- **Multi-boxing settings**: Controller Focus, Capture Controller and Sound in Background are here now, with a new
  **Slow When Not Focused**, **Off** by default: a window that is covered or minimised keeps its normal frame rate,
  so a box in the back keeps following and playing as it should. Turn it **On** in a window to have that window
  slow down to 30 frames a second while it is hidden, as before. Each window keeps its own.
- With **Options > Interface > Keyboard** on the compact setting, opening a chat or text box with the controller
  (R3) now shows the compact box too, as Enter does, whenever you have a keyboard; before, the controller always
  opened the on-screen keyboard. On a touch screen, or with the other setting, you still get the on-screen
  keyboard.

## 2026-11-11 · Forgot your password?
- On eqoaclassic, the login screen's **Forgot Password** button now opens the server's password page in your web
  browser (a new tab in the browser version), where you can ask for a new password or change the one you have. A
  box on the login screen shows the page's address too, in case your browser does not come up. On other servers
  the button is the game's own, as before.
- The play page has a **Forgot password?** link under its Start button as well.

## 2026-11-11 · A moved quick bar stays put with a long spell name
- If you moved your quick bar with **Move HUD**, selecting a spell with a long name (one that scrolls in the bar's
  title, like "Quil'Eyne's Unspeakable Hunger") made the whole bar slide across the screen as the name scrolled. The
  bar now stays where you put it, whatever the name's length; the name scrolls inside its box as before.

## 2026-11-11 · Options for the whole account, Class Mastery keeps your place
- Your options now belong to your **account**, not to a window: the Options menu's settings, every Extended row
  and where you put the HUD's pieces are the same for every character you log in with on that account, in any
  window. The first time you log in, the account takes the options you saved most recently, so nothing has to be
  set up again. Another account keeps its own. Your keys, buttons and macros stay the same for everyone on the
  computer, and quick bars, auto-cast slots and quest records stay with each character.
- The Save Changes question says once that options now save for every character on the account.
- **Class Mastery**: buying or switching a mastery no longer sends the cursor back to the top of the list. It
  stays where it was, with the list scrolled as it was, and when the mastery you bought has a next rank, that
  rank takes its place in the list and is highlighted.

## 2026-11-11 · Profanity Filter: Off, Medium or High
- **Options > Interface > Profanity Filter** now has three settings instead of On and Off: **Off** shows chat as it
  was typed, **Medium** hides only racial slurs (swears are left alone), and **High** hides every swear and slur, as
  On did. High is still the default, and if you had it On it is High now; Off stays Off.
- This needs a server that knows the new setting; on one that does not, Medium filters as High.

## 2026-11-11 · Shift+Enter finishes a long message
- In a box where Enter starts a new line (a petition or bug report's text, a mail's body), **Shift+Enter** now
  finishes the text and closes the box, as the "Shift+Enter = End" line under it always said. Enter still starts a
  new line, and Tab, R2 and the on-screen Done still finish it too.

## 2026-11-11 · Notice boards everywhere
- The papered notice board (Highpass's, used for the Mercenary Recruitment boards in the cities) now shows in every
  city and every world. It is read from your own disc when you enter the world, so it no longer depends on the
  server sending its art file.

## 2026-11-11 · More than eight characters
- On a server that allows it (eqoaclassic: up to **20 characters** an account), character select has a slot for
  every character and one empty slot to make another, eight in view at a time. Up to eight characters it looks
  exactly as before.
- The list scrolls: the d-pad, the stick or the arrow keys walk past the eighth row and the list follows, the mouse
  wheel scrolls it, and on a phone or tablet drag the screen up or down. A scroll bar at the list's right shows where
  you are. Delete Character stays under the list.
- A PlayStation 2 still shows eight: there you see your eight most recently played characters, and the others wait,
  untouched, for this client.

## 2026-11-11 · Jal'Raeth helms, leggings, boots and capes
- A Jal'Raeth's helm now sits higher and a little larger, so its head no longer pokes out of the top (the knight's
  crested head too), in every helm.
- Leggings and boots now show on a Jal'Raeth's crossed legs: the leggings on the thighs and shins, the boots on the
  feet. The skirt still covers some of them from behind.
- Capes now show on Jal'Raeth players.

## 2026-11-11 · Mermaids
- On a server with the **Mermaid** race, a mermaid (or merman, or siren) treads water when she stands and swims when
  she moves, on land as in the sea, and her attacks now show: she dives and strikes with her tail, where before she
  floated still while she fought. You see it on your own character and on every other mermaid.
- Mermaids hold a weapon in each hand and a shield on the left arm, wear chest armour, bracers and gloves over their
  upper body (no legs or boots on a tail), and wear their helm on their head.
- They wave, bow, point and cheer with their arms and head, the tail still treading water.

## 2026-11-11 · Auto-cast keeps your pet buffed
- Auto-cast now works with **pet buffs**. A pet buff's effect shows on your pet, not on your own effects, so auto-cast
  used to think it had not landed, cast it again and turned the slot off after three casts. Now it looks for the buff
  on your pet's effects (under the pet's bar) and casts it again only when it is about to wear off or is gone. If the
  server sends no pet effects (or Options > Extended > Pet Effects is off), it waits the buff's full length (for
  example the "5min" in its description) after a cast that went off before casting it again.
- A pet buff is only cast while you have a pet out, and a new pet (after yours died or you summoned another) is
  buffed right away.
- Right-clicking a pet buff on your quick bar now sets it as a buff by itself (it used to ask you to type
  /autocast).
- A slot is now turned off only when its cast does not go off three times in a row (refused, out of range, no
  pet...). A buff that did go off is never turned off just because you cannot see it on yourself.

## 2026-11-11 · Skin shades for every race
- On a server that offers them, character creation's appearance page has a **Skin** row under face and hair: every
  race (human, elf, dark elf, gnome, dwarf, troll, barbarian, halfling, erudite, ogre) can now pick from Natural
  (the race's own), Porcelain, Fair, Light, Tan, Olive, Bronze, Brown, Dark, Ebony, Ashen or Moss. A human can be as
  dark as an erudite, an erudite as light as a human. The shade covers the face, arms, hands, chest and legs, under
  any armour or robe; eyes, brows and the armour itself keep their colours.
- Already have a character? Choose **Customize Character** at character select: the Skin row is there too, and
  the new shade is kept when you enter the world.
- Everyone with this update sees your shade; older clients and the PS2 see your race's own skin.
- The rows of a server's own races (pixies, fairies) now keep the colours you chose when you press Create.

## 2026-11-11 · Your mercenary's numbers in their own colour
- The damage your mercenary does now floats up in **light blue** and its heals on you in **purple**, so you can tell
  them from your own hits (white) and heals (green) at a glance. Its swings, its spells and its damage over time are
  all light blue; its heals and its heals over time on you are purple.
- Pick other colours in **Options > Extended > Merc Colors** (Merc Damage and Merc Heals). Set one to **Default** to
  have it drawn as before: its hits white like yours, its heals green.
- This needs the server to say which numbers are your mercenary's; on a server that does not, they look as they
  always did.

## 2026-11-11 · The Jal'Raeth hold their weapons and show their armour
- A Jal'Raeth now holds its weapons in its hands: a sword or staff in the right hand, a bow or an off-hand weapon in
  the left, and a shield on the left forearm, and they swing with its arms. Before, they floated beside its knees.
- A Jal'Raeth's chest armour now shows from the front too. Its chest is deeper than a human's, so the front of the
  armour (and on the knight's body, all of it) was hidden inside it; robes, chest pieces, bracers and gloves now sit
  over the body. Leggings and boots still do not show: the Jal'Raeth's crossed legs have no place for them.

## 2026-11-11 · Smaller mercenary tags, whole shadows under the lantern
- A mercenary's "<Owner's Mercenary>" line over its name is now drawn a little smaller than the name, so the name
  stands out. The name itself is the same size as before.
- With Light Shadows on (Extended > Lighting), something that comes very close to a light no longer has a piece cut
  out of its shadow. A Jal'Raeth's helm floating up to the lantern over its head lost a large square from the middle
  of its shadow near the top of the float; the shadow now stays whole as it grows and shrinks.

## 2026-11-11 · Auto-cast and auto targeting
- An ability on your quick bars can now be set to **auto**: it is used by itself whenever it is ready. Right-click its
  slot (on a phone or tablet, press and hold it; on a controller or the keyboard, hold ○ or E for a second on it) and
  a gold **A** shows in its corner. Do the same again to turn it off.
- What an auto slot waits for depends on the ability: an attack or a combat art fires off its timer while you are in
  a fight, at your target if it is in range (it never starts a fight for you); a buff is cast again when it wears off
  you; a pet summoning when you have no pet (it died or you let it go); a heal when you drop below half health. The
  chat box tells you which it picked. If it picked wrong, type **/autocast <slot number or name> attack**, **buff**,
  **pet** or **heal** (for example `/autocast 3 buff` or `/autocast Spirit Blast attack`); **/autocast** alone lists
  your auto slots.
- It casts one thing at a time, never while you are already casting, dead, invisible, in a menu, merchant or trade
  window, or short of power (it waits for the power). Heals come first, then your pet, then buffs out of a fight and
  attacks in one. A buff that never shows on you (or a summoning that brings no pet) is tried less and less often and
  is turned off after three tries.
- **Auto Target** (off until you turn it on): when you have no target, or your target died, the nearest creature that
  is attacking you (or else your pet or group) is targeted for you. It never picks a player or a creature that isn't
  fighting you. Turn it on in **Options > Extended > Combat > Auto Target** or type **/autotarget**.
- **Options > Extended > Combat > Auto-Cast** turns every auto slot off at once (or type **/autocast off**). Your auto
  slots are kept for each character. It works on any server: the game simply presses the ability for you.

## 2026-11-11 · The installed page opens another window each time
- On a computer where the page is installed as an app (Windows 11's Start menu or taskbar), opening it again now
  starts another game window for multiboxing instead of bringing back (or reloading) the one already open.

## 2026-11-11 · Move the HUD where you want it
- You can now move the pieces of the HUD: your character's frame with the compass and bars, the group (or raid)
  bars, the pet's bar, the target's bar, the chat box, your effects, the quick bars, the minimap, the quest
  tracker, the DPS meter and the breath gauge. Turn on **Options > Extended > HUD Layout > Move HUD** (or type
  **/hud**), leave the menu, and every piece shows an outline with its name: drag one with the mouse, or with
  your finger on a phone or tablet. When you are done, press **Lock** in the bar at the top of the screen (or
  type /hud again); while locked, the HUD works as it always did.
- Where you put each piece is kept for next time, for each game window. A piece keeps its distance from the
  side of the screen it is nearest, so it stays sensible when you resize the window, and it is always kept on
  the screen.
- **Reset HUD** (in the same menu, the bar's Reset button, or /hud reset) puts everything back where the game
  puts it.
- A piece that isn't showing right now (the group bars when you're alone, the breath gauge on dry land) can be
  moved the next time it shows.

## 2026-11-11 · The mercenary's tag above its name, follow anyone
- A mercenary's "<Lonewulf's Mercenary>" line no longer covers its head: it now sits where the name used to be,
  with the name one line above it.
- You can now follow any player, not only members of your group: target them and use Follow (or type /follow). You
  stop following when they leave your view or the zone, as with a group member. Creatures, pets and mercenaries
  outside your group still can't be followed.

## 2026-11-11 · The game survives the graphics card stopping
- When the graphics card or its driver stops for a moment (Windows resets a driver that hangs, a computer wakes
  from sleep, the browser restarts its graphics: in the browser this read "The graphics stopped: the graphics
  device was lost"), the game no longer stops. The screen goes still for a moment while the game makes its
  graphics again, and then you play on where you were: you stay logged in, in your group and in your fight. In
  the browser a note at the top says it happened. This goes for every window or tab you have open, which all
  lose their graphics together when it happens.
- If the graphics card stops again within a minute, the game gives up as before: the program starts again by
  itself, and the browser page says so and from then on uses WebGL2 on that computer, which can hold where
  WebGPU keeps failing (the start card says so and has a **Try WebGPU again** button).

## 2026-11-11 · Hide the look of a worn item
- In the start menu's Inventory, Equipment tab, a worn helm, chest piece, bracers, gloves, leggings, boots, robe,
  weapon, shield, held item or cape now has **Hide Look** in its menu, right under Unequip. The item stays worn
  with all its stats and effects, but nothing of it is drawn on your character, for you and for everyone around
  you (a hidden weapon still swings as that weapon does, with nothing in the hand). Choose **Show Look** on it to
  see it again. The choice is kept for the slot, so a new helm you put on where the old one was hidden stays
  hidden until you show it, and it is the same at character select and at your next login.
- It needs the server's own update; on any other server the menu is as it was.

## 2026-11-11 · Whose mercenary is that?
- A mercenary now has a second line under its name over its head saying whose it is, such as
  "<Lonewulf's Mercenary>", so you can tell your mercenary from another player's. A mercenary's pet has no such
  line. It needs the server's own update (the Heirloom Test Server); on any other server the names are as they were.

## 2026-11-11 · Crash reports go to the server you play on
- If the game ever stops with an error, it now keeps a short **crash report** (what went wrong and where in the
  game's code, the build, your system and graphics card: never your account, your address or your files). The next
  time you log in to a server that takes them, it goes to that server's GMs as a ticket marked **Bug Report /
  Crash**, and you are told its number in chat. You don't have to write anything, and no answer is needed: it
  helps the developers find and fix the crash. Nothing is sent anywhere else, and a server that doesn't take
  them is sent nothing.

## 2026-11-11 · A Wisp keeps its cape while invisible, the Wisp's Raiment
- An invisible Wisp keeps its cape: a Wisp already shows as what hangs on an invisible body, so invisibility now leaves
  it as it was, the wisp in its helm and its cape, for you and for everyone who sees you. (Anyone else's cape still
  vanishes with them.) It needs the server's own update.
- On the Heirloom server, Trickster Flame now also teaches **Wisp's Raiment**: a Wisp keeps its own look, the wisp
  burning in its helm, and shows all its gear, armour, robe, weapons and cape, for an hour. Remove Illusion, a glamour
  or clicking it off ends it. A Wisp who already has Trickster Flame finds it in its spell book.

## 2026-11-11 · Wisps walk without a sound
- A Wisp makes no footsteps: its walking, running, turning, falling, landing and swimming are silent, yours and every
  other Wisp you meet. Its swings and spells sound as ever. In a mortal form (a glamour from its racial Trickster Flame)
  it is heard as the body it shows.
- On a server that hides a Wisp's gear (the Heirloom server), a Wisp in its own form shows only the wisp and its cape;
  in a glamour it shows its whole body in its armour and weapons.

## 2026-11-11 · Look at any world on the map, the minimap indoors, a profanity filter switch
- The map has a **Places** button (P on a keyboard, Start on a controller): a list of the worlds (Tunaria, the Rathe
  Mountains, Odus, Lavastorm, the Plane of Sky and the server's own worlds) and, under the world shown, its towns.
  Pick one to look at it from wherever you are: in Tunaria and want to see Oggok? Pick the Rathe Mountains, then
  Oggok. A world you have never been to is drawn from your disc the first time (it takes a little while, and is kept
  for next time). "Where I am", Center or closing the map takes you back to your own spot.
- The **minimap now maps indoors**: inside a building, in a cave or in a dungeon it shows the floors around you
  instead of the roof or the hillside above you, and zooms in to a room's size (the mouse wheel over it still
  zooms). Step back outside and it shows the usual map again.
- **Options > Interface > Profanity Filter**: On (as always) or Off. Off, what other players say reaches you as
  they said it. It needs the server's own update; on any other server nothing changes.

## 2026-11-11 · Dismiss your mercenary from the menu, mercenaries' names, the group search's register
- On a server with mercenaries (the Heirloom Test Server), Community > Group now has Dismiss Merc while your
  mercenary is out: it sends it away as /merc dismiss does.
- A mercenary's name over its head (and its dot on the minimap) is now the pets' blue with a slight red tint, so you
  can tell a mercenary from a pet at a glance.
- The group search (Community > Group > Search) shows at its foot whether you are registered as looking for a group;
  select it to register or unregister. Registered players now show up in every player's search, not only in a group
  leader's, so anyone can find you and invite you or send you a tell.
- In the search's list, Options > Tell now starts the tell in your chat line ("/tell <name> "), ready for you to type.
- A new setting at the search's bottom right, "Allow anyone in my group to invite" (Yes or No, kept for each
  character): when you lead a regular group and set it to No, only you can invite into it; members of your group
  see it at once. Yes (the default) lets every member invite, as before. Raid groups are not affected.
- All of this needs the server's own update too; on any other server the menu, the names and the window are as they
  were.

## 2026-11-10 · No more long wait after Enter Game World
- In the browser, your character no longer sits at the spinning figure for 10 to 30 seconds after Enter Game World
  on a server with worlds of its own (the Homelands). The page used to hold every character until it had built or
  checked those worlds, on every visit. Now only a character who is in one of those worlds waits for them, a few
  seconds; every other goes straight in, and the worlds finish building while you play (the notice at the top of
  the page still says how far the build has come).
- The program now waits those few seconds too for a character who is in a homeland. Before, a new Aviak or Kerran
  played right away from the program started in its mainland city instead of its homeland, and stayed there.
- Going in before the worlds are built no longer leaves you without them until you log in again: once they are
  built you can be sent into them (the Canyon of Banners' matches, for one). Before, the program often told you
  "Your game cannot see the arena" for the rest of that visit.
- All of this needs the server's own update too; on a server without it everything is as it was.

## 2026-11-10 · A server's own races load faster at character select
- On a server with races of its own (hill giants, fungusmen, kerrans, wisps...), character select and character
  creation used to stutter while those races' bodies were read off your disc: the whole 148 MB creature file was
  read for a handful of bodies, twice, and in the browser it was held in the page's memory. Now only the bodies
  themselves are read (a few MB), in the background, and a character already on screen is no longer redrawn from
  scratch when more bodies arrive. Everything looks the same; the bodies show sooner, the pauses from reading
  them are gone, and the browser page uses about 240 MB less memory there. (A short pause the first time a
  creature's body is dressed in armour is still there.)

## 2026-11-10 · The PS2 loader linked from the browser page
- Playing on PCSX2 or a real PS2? The browser page's start screen now links eqoaclassic's loader (EQOABOOT.ELF and how
  to use it: your own unmodified disc, no patched ISO). On a server that offers no loader nothing new is shown.

## 2026-11-10 · Item links in chat
- On a server that offers them, you can link your items in chat. In your inventory, choose an item and pick
  Link Item, or Shift+click it (in the bank too): the chat line opens with the item's name in it in purple. Type
  around it as you like and send; the name stays one piece (Backspace takes it whole). Up to four in a line. If
  you back out of the line with a link in it, it waits for you: link another item, or open chat again, and it is
  still there until you send it or clear it.
- Links in the chat box are purple. Click one to open a small window at the top middle of the screen with the
  item's icon, name and stats, as the player had it when they linked it (its condition and charges too). Two can
  be open at once; a third replaces the oldest. Close one with its x, or the newest with Escape or Triangle.
- On a controller, hold R2 (the chat history) and press left to step up through the links in the chat, right to
  step back down, and X to open the one lit. Let go of R2 and you are back in the game; next time you hold it you
  start at the bottom again. With a keyboard, hold C and use the arrow keys and Enter.
- While you hold R2 (or C), the mouse wheel scrolls the chat history wherever the pointer is.
- Extended > Chat > Item Links turns it all off (it is on by default): then links show as plain item names, as
  they do for PlayStation 2 players and older clients.

## 2026-11-10 · A monster's name and level on Q
- On a server that turns it on, pressing Q (□ on a controller) on a monster that has nothing to say shows its name
  and level, and nothing else, in the same small window a player's details open in, for about 3 seconds (or for as
  long as you hold Q). Pressing Q again, another target or opening a menu closes it sooner.
- It works from any distance, as a player's details do. A monster you can talk to still talks, and Q on everything
  else is as it was.

## 2026-11-10 · Community > Group > Raid is there
- On a server with raids, Community > Group now shows Raid, right after Leave, where you see it without
  scrolling: the start menu dropped it each time it opened. Roll and Follow are now below it (scroll down).

## 2026-11-10 · Raids: the leader's crown, loot rolls, a master looter and new commands
- In a raid the raid list shows who leads it with a gold crown by their name, its helper with a blue cross and
  its main assist with a red diamond.
- When your raid's leader sets the loot rules to Need Before Greed, each item a raid boss drops, each no-trade
  item and each item with stats (never a stack or vendor trash) pops up in a small window at the right of the
  screen, under the minimap: Need, Greed or Pass, with 120 seconds to choose. Need is greyed out if you cannot wear or use the item.
  It never stops you moving: click a choice, or on a controller hold R2 and press right to reach it, then left
  and right to pick and X to choose (up and down for another item); let go of R2 to go back. With a keyboard,
  hold C and use the arrow keys and Enter. Your roll (0 to 100) is made the moment you choose, and every roll and
  the winner show in raid chat: any Need beats any Greed. The winner's item goes straight into their pack; with a
  full pack it waits on the corpse for them alone for 5 minutes (open the corpse to take it).
- The raid's leader can set the loot rules in Community > Group > Raid > Loot Rules: Free for All, Need Before
  Greed or Master Looter. They cannot be changed while the raid is in combat, and the raid cannot be disbanded
  then either.
- With Master Looter, a raid kill that drops such an item is the leader's alone to open for 5 minutes (anyone else
  is told whose it is; then it is anyone's). Choosing an item gives the leader a menu: Take, Inspect, Assign (pick a
  raid member from a list, then confirm) and Abandon (after a confirmation, anyone may loot anything on the corpse).
- A member kicked from the raid during a fight still gets its rolls (or can be assigned an item) for what the raid
  was fighting, so no one can be kicked out of their loot just before a boss dies.
- Community > Group > Raid also has Invite (your target), Raid Flag (everyone near), Kick, Make Leader, Make
  Helper, Make Main Assist, Assist Main Assist and Leave Raid, each shown to whoever may use it.
- New commands, typed in chat (on a PS2 put /t in front: /t raidinvite Bob): /raidinvite [name] (your target
  without a name), /raidaoe (or /raid), /raidleave, /rsay to talk to the raid, /raidloot, /raidleader, /raidhelper,
  /raidkick, /raidassist (set the main assist, or with no name target what your main assist is fighting: put it
  in a quick chat line to fire it in a few presses), /invite <name> to invite anyone to your group, and /target <name> (or /tar) to target the nearest player
  or creature whose name starts that way, within 100. /help lists them all.

## 2026-11-10 · Firefox and WebGL2: no more long crashes
- In a browser drawing with WebGL2 (Firefox on Linux, Mac or a phone, older Safari), when the browser's
  graphics stopped (its graphics process restarting, the driver resetting) the game went black and ran
  on unseen for about a minute, using more and more memory, until it stopped with an unreadable error.
  Now it stops at once and says what happened, with Reload.
- With Light Shadows on in WebGL2, the shadows are drawn the way they were before today's soft edges,
  which ask less of the graphics card. A browser drawing with WebGPU (Chrome, Edge) and the game you
  download keep the soft edges.
- If a browser's graphics refuse Dynamic Lighting, Sun Shadows or Light Shadows, that option is left off
  with a notice saying so, instead of the game stopping every time you enter the world.

## 2026-11-10 · Third-party PS3 controllers: the d-pad works
- A controller whose d-pad is a "hat", as on most third-party PS3 controllers and many other PC controllers,
  now works wherever the d-pad does (the menus, the quick menus, every window): in Firefox on Windows, in
  Chrome, Edge and Firefox on Linux and Chromebooks, in Firefox on a Mac, and in the downloaded game however
  the system hands the d-pad over. A diagonal presses both of its directions. Controllers that worked before
  work as they did.
- In the downloaded game on Linux, a controller the game knows no layout for has all its buttons now (before,
  only its d-pad and left stick worked), numbered as most PlayStation-style controllers number them: □ ✕ ○ △,
  L1, R1, L2, R2, Select, Start, L3, R3; its right stick turns the camera. On Android the same for a controller
  Android has no layout for. A button in the wrong place can be moved on the Controls page.
- In the downloaded game on Windows, such a controller (two sticks, no analog triggers) no longer seems to
  hold L2 while its right stick rests: L2 and R2 are its own L2 and R2 buttons, and its right stick moves the
  camera up and down again.
- In Firefox on Windows such a controller's right stick moves the camera up and down again too.
- In Chrome on Linux, a third-party PS3 controller's right stick pushed left while pressing up on the d-pad
  no longer mixes up its buttons (L2 and R2 held, the d-pad gone) for the rest of the session.
- A bug report (F3, or /bug) now tells the GMs which controllers you have and how the game reads each one, so
  one that misbehaves can be put right.
- Safari does not show a page such a controller's d-pad at all: play in another browser, or the downloaded
  game.

## 2026-11-10 · Wisps cast no shadow, gargoyles swim, the goblin chieftain's cape
- A Wisp no longer casts a shadow: there is no round shadow under it, and with Sun Shadows or Light Shadows on,
  nothing of it casts one, not its armour, its weapons, its helm, its cape or the wisp itself. Its shadow was a
  human's, and showed what stands inside the armour. Everyone else's shadows are exactly as they were.
- A Gargoyle swims in water now. Its body has no swimming of its own, so in the water it hung upright with its
  wings spread, as if flying; it now swims the way a human does, lying along the water and stroking, moving or
  still. The Jal'Raeth, who sat cross-legged in the water, swim the same way. A pixie or a fairy still hovers in
  the water: everything they do is flying. Other players with this client see them swim; a PlayStation 2 still
  shows them as before.
- On a server with jumps, a character in one of a race's other bodies (a shadow or fire gargoyle, a goblin king,
  any body the race's appearance choices offer) now falls and lands as its race's own body does. Through a
  jump or a fall off a ledge it stood in the air as if on the ground.
- A goblin in the chieftain's body wears its cape the way the other goblins do. The chieftain's spiked shoulder
  harness made its cape more than twice a goblin's width and depth, so it stood out from its back like a board and
  hung wider than its arms; it is now sized to the goblin's shoulders and hangs down its back over the harness. The
  goblin mystic's cape is a little narrower too (its spiked shoulder pads did the same, a little); every other
  goblin's cape is exactly as before.

## 2026-11-10 · A DPS meter
- A damage meter for your fights, alone, in a group or in a raid: who did how much damage and how fast. Turn it
  on in Options > Extended > Combat > DPS Meter (it starts off). It sits on the right of the screen above the
  chat box, under the quest tracker.
- Each row is a player: their place, name, damage, damage per second and share of the whole, over a bar in
  their class's colour. Alone you see yourself and, under your row, your pet. In a group or a raid group you see
  every member; in a big raid the top rows show, your own row always among them at your place, and the mouse
  wheel or a click on the rows goes through the rest.
- A fight starts with your group's first hit and ends ten seconds after its last; the meter keeps the last fight
  on screen until the next one. Click or tap its title to switch between the fight and Overall (every fight since
  you logged in), and Reset to clear it. Or type /dps (and /dps fight, /dps overall, /dps reset, /dps on,
  /dps off). With a controller: Options > Extended > Combat has DPS Meter Shows and Reset DPS Meter.
- It counts the damage numbers you are shown, your pet's included (and a necromancer's zombie, mummy and
  spectre, whose hits show no numbers), training dummies and duels too; heals do not count.
- It needs a server that keeps a meter (eqoaclassic's, once it is updated for it). On any other server nothing
  is shown.

## 2026-11-10 · Creatures in a server's own colours
- A server can now give a creature a colour of its own, laid over its whole body, where the game has no body in
  that colour: eqoaclassic's raid dragon Yhafiran, the black and green oriental dragon, is drawn nearly black,
  the green of his scales showing, though he wears the same green dragon as the Plane of Disease's twins. Each
  creature of the name is coloured, whichever spawn it is, a respawn too; what it holds keeps its own colours,
  and the light, the time of day and the fog fall on it as on any other.
- Every other creature and character looks exactly as before. On a server that colours none (the reference server, or one
  not updated) nothing changes, and a PS2 on the same server sees the plain green dragon.

## 2026-11-10 · Macros on a page of their own, as PCSX2 has them
- Macros have their own page: Options > Macros, after Controls (in the title's Options and in play). The
  sixteen macros are listed on the left with what each presses; choose one and set it on the right, laid
  out as PCSX2's macro editor is.
- A macro's trigger is any key, controller button, stick pushed one way or L2 or R2 pulled, or several of
  them held together (a chord, up to four: L1 and ✕, say). Choose Trigger, hold them and let one go: it is
  kept. Add a Trigger gives it another (up to four, any one of which runs it), □ (or Q) takes the one
  you are on off, and Clear Triggers takes them all off. A key a row of the Controls page uses is refused;
  a controller button you put in a trigger no longer does what it did in the game, until you give it back
  on the Controls page or take the trigger off.
- What it presses, all at once: tick any of the game's buttons and the sticks' eight directions on the grid.
- Press To Toggle: on, one press of its trigger starts the macro and the next stops it; off, it runs while
  you hold its trigger.
- Frequency: Off holds what it presses; N lets go and presses again every N frames as PCSX2 counts them
  (60 a second). The game reads its pad 30 times a second, so 2 is fifteen presses a second, 4 seven and a
  half, 30 one; the same at any frame rate.
- Pressure: how far it pushes a stick (under 24% the game reads the stick at rest, from 24% you walk, from
  60% you run). Deadzone: how far a stick or trigger in its trigger has to go before it counts.
- As in PCSX2, your controller and the macros press one pad, and whichever changed a button last has it:
  a macro letting go of ✕ lets go of a ✕ you are holding too, until you press it again.
- A macro runs at the game's own frames, so it can come up to a thirtieth of a second after its trigger,
  as on a PS2.
- Macros now work with no controller plugged in (from the keyboard alone they pressed nothing).
- Macros you made before keep working: a key and a button become two triggers, and a turbo keeps its speed.
  The macro rows have left the Controls page, and its Defaults now leave your macros alone (but for the keys
  and buttons it gives back to the game).

## 2026-11-10 · Light Shadows: soft, steady edges
- With Light Shadows on, the shadows of your lantern and of torches, braziers and lamps have soft edges now.
  Up close they showed little steps along every edge, and while your lantern moved (or anything walked past a
  fire) their edges crawled and flickered a step at a time; now they glide.
- A glowing weapon or a spell no longer makes the shadows of what is round it shimmer while you stand still: they
  hold still until the glow itself moves away.
- In a page and on Android the shadows are softer and steadier too.
- It costs the graphics card a little more where many lights overlap (on an RX 580 about 0.4 ms a frame at
  1080p in Freeport's torch-lit courtyard).

## 2026-11-10 · Helms, gloves and boots on every body of the new races
- On a server with races of its own, a helm now shows on every body those races can choose: giants, goblins,
  orcs, gnolls, lizardmen, minotaurs, kobolds, ratmen, kerrans, aviaks, frogloks, kappas, satyrs, brownies,
  dryads, gargoyles, the pixie and the fairy, each kind of body in every colouring and outfit. It sits on the
  head the way it sits on a human, the face showing, with a snout, beak or muzzle through the front and ears,
  horns and crests through the top. The fungusmen still wear none: their cap is their head.
- The bodies that showed only part of their armour (a chest, bracers and legs, but bare hands and feet: the
  frogloks, kerrans, aviaks, lizardmen, gnolls, orcs, kobolds, ratmen, satyrs, and the goblin warlord's and
  warmaster's arms) now show gloves, boots and bracers too, laid on the way they are on the races that showed
  nothing. Whatever these bodies already showed looks exactly as before.
- The hooded ratman shows its armour and robe (only its bracers showed), and the ratman trickster its gloves
  and boots.
- A fairy's shield is the size of its hands (it was more than three times as big as the fairy).
- A goblin's cape fits it: a goblin stands crouched, and its cape hung down to the ground; it now ends above its
  feet. Every other race's cape is exactly as before.
- Only players' characters are dressed this way: creatures and NPCs look as they always have.

## 2026-11-10 · The Homelands end in rocks, not a fall
- The Homelands' lands no longer end at a drop into nothing: every edge of a homeland that does not lead into
  another one is closed by a ridge of the game's own rocks (Odus's mossy boulders), on land and out in the
  water alike, so you cannot walk or swim off a homeland any more.
  Where two homelands touch (Odus's homes, the coast by the Warrens) you still walk from one into the next.
- A server's world can now be decorated with the game's own art, placed where the server says: your client
  (or the web page) copies the pieces off your own disc into the world it builds, as it builds the rest, and
  draws and collides them like everything else there.
- An older client cannot build the Homelands any more: its characters of the new races start in their mainland
  cities until it updates (which it does at its next start).

## 2026-11-10 · The Homelands in the browser
- The web page now builds a server's own worlds from your disc as the program does. The first time you reach
  character select on a server that has them (the Homelands, where a server's new races start), the page builds
  the world into your browser's own storage, a part of your disc at a time, and says how far it has come at the
  top of the page (a few seconds; nothing of the game is downloaded). Your next visits find it kept and only
  check it.
- So in the browser too a new Aviak hatches in Aviak Village, and every race with a homeland starts there,
  instead of in its home city. A character you play while the world is still being built waits for it.
- It takes about 130 MB of the browser's storage. A browser that cannot keep it (a page without its storage,
  some private windows) plays as before: a character from the Homelands starts in its home city.

## 2026-11-09 · A server's own worlds, built from your disc
- A server can now have worlds of its own made of the game's own lands: the Homelands, where a server's new races
  start (an Aviak hatches in Aviak Village). The client builds such a world from your own disc the first time you
  reach character select on that server (a few seconds; nothing of the game is downloaded), keeps it, and then
  plays it like any other world. The start menu names its places, and the create page's review shows a new
  race's home as its Starting City.
- Nothing changes on a server without such worlds.

## 2026-11-09 · Damage numbers in your colours
- The numbers that float up in a fight can be coloured by what made them, so you can see at a glance that a
  proc fired or a heal over time ticked. It is in Options > Extended > Number Colors: Your Damage, Your Procs,
  Your Heals, Pet Damage, Pet Procs and Pet Heals, each Default or one of eleven colours (White, Yellow,
  Orange, Red, Pink, Purple, Blue, Light Blue, Cyan, Green, Gray), shown in its own colour on the page.
- Your Damage is your swings and bow shots, your spells and abilities, your damage over time and your damage
  shield. Your Procs is everything a proc does: a weapon's, a buff's, a worn item's, its hits and its heals.
  Your Heals is your heals and heals over time, on yourself or anyone else. Your pet's three rows are the same
  for your pet, its heals on you included.
- Default is the game's own colour (white for a hit you made, green for a heal), and every row starts on
  Default, so nothing changes until you pick a colour. Numbers on you that others made (a hit you take, a heal
  someone else gives you) always keep the game's colours.
- It needs a server that marks its numbers: eqoaclassic's does from its update of the same day. On any other
  server (the reference server, or one not updated) your numbers stay the game's colours whatever the rows say.

## 2026-11-09 · No cape on a four-legged form
- A cape is no longer drawn on a character turned into a four-legged animal (Leopard Form, the bear, wolf,
  lion and panther forms, a rat): it hung from the animal's tail. Two-legged forms (a were, a golem, the
  illusions of the races) still wear theirs.

## 2026-11-09 · GMs: every trigger in the TEST menu
- For a GM, TEST > Programming > TRIGGER now lists every trigger that is switched on, each with its number
  before its name ("140 Marr Twins..."), not only the first eight. Up and Down go through them seven at a time,
  as the game's other long menus do (Up from the top goes to the last one), and the mouse wheel and a click
  work there too.
- Picking one fires that trigger, whatever its number, as `#trigger <number>` does. A trigger made, changed,
  switched off or started from the GM panel shows in the menu at once, even while it is open.
- On a server that names only the eight lines, the menu is as it was.

## 2026-11-09 · Your pet's buffs show under your pet's name
- The buffs on your pet (its own, and the ones you cast on it) show in a small row under your pet's name and
  health, the same icons as your own buffs at half their size, and each goes away when it wears off. With the
  server's update of the same day they no longer show in your own buff row next to the compass, on any client: that
  row is your own buffs only again.
- Clicking your pet's buff row targets your pet, as clicking its name does.
- It is in Options > Extended > UI as Pet Effects, on by default. Off, your pet's buffs show nowhere, as on a
  PS2. On a server that does not send them (the reference server), there is no row.

## 2026-11-09 · The Red Swarming Death's swarm looks as it does on a PS2
- A necromancer's Red Swarming Death (and the Swarming Death, the Construct of Sorrows) is a cloud of red puffs
  round a faint horned skull. Its puffs used to pile up into one dark red blot; now they are drawn as the PS2 draws
  them, each faint puff stopping short of the next, a speckled red swarm you can see through, as on a console.
- The same goes for the other faint particles of that kind: the flies and stench round the rotting creatures
  (flesh fiends, rats of pestilence, the dead riders), smoke, rain and snow, and the dark auras some spells cast,
  which come out darker and speckled, as on a PS2.
- It is in Options > Extended > Lighting > Particles: PS2 (the game's look, the default) or Exact (as before,
  smoother and darker where many overlap). The fires and glows are unchanged.

## 2026-11-09 · Weapons cast shadows standing still
- With Light Shadows on, at night your weapons now cast a shadow from your lantern while you stand still, as they do
  while you move. A sword held across you at rest was being taken for your body (which your own lantern never
  shadows) and cast nothing. Shadows from the sun and from torches were not affected.

## 2026-11-09 · The on-screen controller: its size, opacity and edge
- On a phone or a tablet (the browser page and the Android app), Extended > Controller has four new rows for
  the on-screen controller. Touch Stick Size and Touch Button Size set the two sticks and the buttons apart,
  from half their size to twice it; Touch Opacity makes the whole controller fainter or brighter (10% to 200%);
  Touch Edge keeps it farther in from the screen's left and right sides (up to a tenth of the screen).
- Larger sizes use the room the screen has: on a phone held sideways the sticks go to twice their size and the
  buttons to about two-thirds larger, the sticks moving in toward the middle to make room. A tablet, or a phone
  held upright, has less room; where a size you pick does not fit, the controller is drawn as large as fits
  and the options page says the size it is drawn at. No control ever goes off the screen or onto another.
- Nothing changes unless you change these rows. They replace Touch Pad Size: if you had set it, both sizes
  start where it was, so your controller looks just as it did.

## 2026-11-09 · Capes over broad shoulders and round the neck
- On the big race bodies (a minotaur's hunched shoulders, say) a cape's collar now comes up over the shoulders
  instead of sinking into them, standing and in the battle stance.
- The vampire's cape and its mantle sit on the shoulders again: the last update stood the mantle out wide and
  forward round some bodies, leaving a big opening at the neck. It now closes round the neck and lies on the
  shoulders as it does on the vampire himself, and walking and running lift it only a little.

## 2026-11-09 · Fewer quest marks, and GMs travel by the map
- The minimap keeps only your own quests' "?" on its rim, pointing the way to them. A "!" (a quest you can take)
  shows on the minimap only where it lies within what the minimap shows, so its edge is no longer ringed with them.
  On the map, a "?" is drawn over a "!" beside it.
- On go-eqoa-server servers (eqoaclassic's) the "!" marks are far fewer: a quest given in every city, such as
  Armorcrafting and Jewelcrafting, is marked once, at its nearest giver, and not at all while you have it under way
  or once you have done it; only quests near your level are marked (from 10 levels below yours, as the server
  sets it); and a giver where a step of yours is to be done shows that step's "?" alone.
- GMs: with the map up, Ctrl and a click (Cmd and a click on a Mac) takes you to that spot, on the ground there;
  the map's legend says so while you are a GM. Anyone else's click puts a waypoint, as before.

## 2026-11-09 · The Jal'Raeth and the Wisp
- Two more races on a server that has them. The Jal'Raeth float cross-legged: choose their robes, a channeler's
  body or a knight's armour. They wear chest armour, bracers and gloves as a human does (their crossed legs keep
  their own garb), their helm sits on their head, their weapons float at their side, and they wave, bow, point
  and cheer.
- A Wisp is a light inside an empty suit of armour: you see only what it wears, shaped as a human would wear it,
  its weapons swinging as a human's do, and the wisp glowing inside the helm. With nothing on, it is the wisp
  alone, floating where a head would be. Other players with this client see it so; a PlayStation 2 shows a human
  in the same armour.

## 2026-11-09 · Light Shadows: no square under lamps, steady weapon glows
- With Light Shadows on, the ground under a street lamp is lit again. The lamp's light sits inside its little
  housing, and the housing's floor was darkening a square of ground under every lamp.
- A glowing weapon (an epic sword's glow) or a spell's light no longer makes the shadows of the person or weapon
  carrying it flicker on and off. Those lights still cast the shadows of walls and everything else that stands
  still, steadily; torches, braziers and your lantern still cast everyone's shadows as before.

## 2026-11-09 · Torches, lamps and spells cast shadows
- A new option, Extended > Lighting > Light Shadows (off unless you turn it on; like Sun Shadows it needs Dynamic
  Lighting on): the light of torches, braziers, candles, lamps, your lantern and spells now stops at whatever stands
  in its way. A character standing by a brazier casts a shadow away from it, a stool by a torch casts its own, and a
  torch's light no longer comes through the wall it hangs on into the room behind.
- Each moment the brightest and nearest lights cast shadows (eight on a computer, four in a browser and on a
  phone). When another light takes one's place, the old shadow fades out and the new one fades in over a quarter of
  a second, so no shadow pops in or out.
- Your own lantern does not shadow the ground round your feet; the people and things near you cast shadows away
  from you as you walk.
- Shadow Distance, a slider beside them: how far out shadows reach. At its left, where it starts, they reach as far
  as before; to the right the sun's shadows reach up to four times as far (1000) and more of the nearby lights cast
  at once, up to every lit torch and lamp you can see (sixteen on a computer, eight in a browser and on a phone).
  Farther costs more of your graphics card.
- With it off, the game looks exactly as it did.

## 2026-11-09 · Texture packs load without freezing the game
- A texture pack's pictures are now read in the background. Until a texture's replacement is ready the game draws
  its own texture there, then puts the replacement in its place a moment later, so the game no longer stops while a
  pack is read. With a large HD pack the game used to freeze for seconds on arriving in a city like Freeport; now
  it keeps moving.
- Dump Textures only ever writes the game's own textures, as the disc has them, whether a pack is loaded or not:
  never a pack's picture and never an enlarged one.

## 2026-11-09 · Texture packs in a folder beside the game
- Texture packs and texture dumps now go in a `textures` folder next to the game itself (beside `eqoa.exe` on
  Windows, beside `eqoa` on Linux and on a Mac), where they are easy to find: put a pack's files in
  `textures/SLUS-20744/replacements`, and Dump Textures writes to `textures/SLUS-20744/dumps`. Inside it the folders
  are PCSX2's, so a pack made for PCSX2 still goes in as it is.
- Options > Extended > Textures has a new row, Texture Folder: Open shows the folder in your file manager
  (Explorer, the Finder or your desktop's). Beside Back the page says where the folder is, and how many textures
  the packs in it replace. A pack you add while the game runs is read when you turn Texture Packs off and on.
- The packs and dumps you kept in the settings folder (`eqoa-rs`) are moved there the first time the game uses
  them. If they are on another disk from the game they stay where they are, and are still read.
- Where the game cannot write in its own folder (in Program Files, say), it keeps them in the settings folder as
  before, and the Textures page says so.
- An update replaces only the game's program: the `textures` folder beside it is never touched.
- In a browser and on Android nothing changes.

## 2026-11-09 · The map and the quest helper are back
- M opens the map again: the whole world drawn from your own disc, with the towns' names, the coach routes and
  stops, the XP camps and the places players suggested and a GM accepted. Click (or tap) to put a waypoint, which
  shows on the compass's rim wherever you are; in a group, O (or Q held, or Shift and a click) tells your group
  where to meet, and their map and compass show it. G stays the attack.
- The minimap is back under the quick menus (N shows or hides it), with your group, the creatures and players
  near you, your target and your waypoint. Click it to open the map; the mouse wheel over it zooms.
- The quest helper is back: a gold "!" on the map and the minimap at each quest giver you can take a quest from
  now, a "?" where a step of a quest you have is to be done, each with a card of the quest, and the quest tracker
  under the minimap ("slashed pawn belt: 0/2"); click the tracker to open your quest journal. On a server that
  does not send quest marks (the reference server), the client works them out itself, marked "(guide)".
- Both are in Options > Extended > Map, on by default: Map (the map, the minimap and the waypoints), Minimap,
  Map Markers, Quest Helper (the quest marks, the tracker and the guide) and Quest Tracker. Turn the Map and the
  Quest Helper off and the game is as it was without them.
- The Stats Box, other players' mana bars and Target of Target are not coming back.
- A macro you put on M, N, O, =, +, - or _ (free keys until now) keeps its key: that map key is then
  left without one, and you can give it another on the Controls page (F1). A key you moved there keeps it too.

## 2026-11-09 · A crash in the browser comes with your next bug report
- If the game stops in the browser ("The client stopped" or "The graphics stopped"), the next bug report you send
  (F3, or /bug in chat) carries the message it stopped with, once, so the GMs can see what went wrong without you
  copying anything. Nothing is sent until you send a report yourself.
- A bug report from the browser now says which build of the page you were on.
- When chat lines can't go out (the server reset your connection in the world and hasn't sent the world again), the
  game still sends nothing for them, as the PS2 does, but your next bug report says how many were held back.
- A crash that could come when the server's connection broke in a particular way (the game stopped the moment
  you moved) can't happen any more: the game carries on without that connection and says so in its log.

## 2026-11-09 · Posts no longer pull the camera in
- Turning the camera with something thin close by, like the posts holding up the roof of the well by the Freeport
  coach, a lamp post or a pole, the camera no longer jumps in each time one passes behind you: it stays where you
  had it, zoomed out as far as you like, and the post simply passes across the view. Walls, roofs and anything broad
  still stop the camera as before.

## 2026-11-09 · Every body of the new races
- The new races' Customize Character page now offers every other body of their creature on the disc, the named
  ones' too: goblin kings, overseers, priests and bandits; grey, black-and-tan and risen gnolls; Deathfist and
  hatebone orcs (three of them women's); two more lizardmen, a ratman trickster, three aviaks no one in the world
  wears, the fire giant reaver and King Daran, the great skeletons, a brown minotaur, and the dryad's erych and
  haliai kin. Each stands as tall as its race.
- Hair colour where the body has hair: goblins, orcs, kappas and the dryad's kin, and a kerran's mane.
- A body you choose waves, bows, points and cheers as its race does, and a great skeleton wears armour round
  its bones as a skeleton does.
- Character select shows a character you just made in the body you chose (it showed the race's usual body
  until you looked at another character).
- Characters made before keep their look.

## 2026-11-09 · A Skeleton's helm covers its skull
- With the 2002 disc's art on (F9), a Skeleton's helm no longer shows the back of its skull poking out
  through it. The helm now sits a little wider and deeper over the skull, as the Frontiers art's helm
  always has, so the whole skull stays inside it from every side and in every move.
- The old, mossy and frost bone skeletons a Skeleton can choose wear their helms a touch further forward
  in the Frontiers art too, so their cheekbones stay inside the helm's sides, and so do the great skeletons,
  with either art.
- Every other race's helm, and a skeleton creature's, is exactly as before.

## 2026-11-09 · Capes sit clear of armour
- A cape now sits off what you wear: plate, broad shoulders and a robe's skirt show through it far less as you
  stand, walk and run. Over the back and shoulders it moves with the body under it, and under a robe its lower
  part swings with the robe's hem.
- Wherever your race's walk or run would still bring the body through it (a broad back, an arm swung back), it
  hangs a little further off, only there and never by much; where nothing comes near it, it rests where it did.

## 2026-11-09 · The camera at posts and low roofs
- Steering with the right mouse button (or with the camera tilted low), the camera no longer jumps all the way in
  to your character when something close behind you is in its way, like the posts and roof of the well by the
  Freeport coach. It comes in only as far as it must, just in front of what is in the way, and goes back out to
  where you had it once the way is clear.

## 2026-11-09 · Jump on Space, and a fall from the top
- Space jumps now, on a server that has jumps (the Heirloom Test Server), and V still does. The attack (hold to
  attack, Auto Attack's toggle, a corpse's loot) is on G.
- Wherever Space makes no jump it still does what it always did: on a server without jumps (the Live Server,
  the reference server, eqoa.live) Space attacks, and with a window up it takes from a corpse, opens a trade's chat line and
  casts a fishing line, as before.
- Keys you moved on the Controls page (F1) stay where you put them. A macro you had put on G keeps G; the attack
  then has no key until you give it one there.
- Other players using this client now see your jump as you do: from the top of the arc you fall, and you land with
  your landing when you come down. Before, they saw the rise and the top standing or running, and no landing.
- The new races whose bodies had no fall of their own (froglok, giants, kerran, goblin, aviak, lizardman, kappa,
  gnoll, kobold, minotaur, ratman, satyr and gargoyle) now fall and land as a human does, fitted to their size;
  pixies, fairies and fungusmen use the nearest moves of their own, as their emotes do. Before, they stood in the
  air. That is on a server with jumps, in a jump or a fall off a ledge, for you and for others using this client;
  a PlayStation 2 still shows them standing.

## 2026-11-09 · Spells' lights no longer flash
- With Dynamic Lighting on, the light a spell throws on the ground and the walls round it now changes smoothly.
  Some spells' light flickered many times a second, jumping in brightness and in colour (white to blue and
  back) over a wide circle, which could be hard on the eyes and a risk for anyone sensitive to flashing light.
  A spell's light now swells in as the spell starts, holds steady while it plays and fades out as it ends: it
  never flashes more than three times a second, the limit photosensitivity guidance sets.
- Spells still light their surroundings in their own colours; only a lightning bolt's light, which turned
  everything round it full white, is toned down a little. The glow of an epic weapon and the light of a fiery
  creature are steadied the same way.
- Where more lights are about than the game draws at once (a town's torches at night when a spell goes off), a
  torch that gives up its place to the spell's light now dims out over a moment instead of going dark at once,
  and comes back the same way.
- Torches, braziers and lamps look as they did. With Dynamic Lighting off nothing changes.

## 2026-11-09 · A pack and a bank of 100
- On a server that has them (the Heirloom Test Server), your inventory holds 100 items and your bank 100, where the
  game holds 40 of each. What you wear counts among the 100, as it counts among the game's 40.
- Every window shows them all: the inventory's tabs, the bank, a merchant's list when you sell, a trade, a corpse,
  the forge and the auction's bank list. They scroll as they always have: hold up or down, or turn the mouse wheel;
  up from the first row goes to the last.
- On a server without them nothing changes. A character carrying more than 40 who logs in on a PS2 sees its first 40
  (what it wears first), and the server keeps the rest safe; they come back when you log in here again.

## 2026-11-09 · Jump
- On a server that has jumps (eqoaclassic can turn them on), V jumps: about half your height, straight up when you
  stand and on along your way when you run. You come down as a fall comes down and land where you came down, and
  others playing this client see you rise and land.
- The jump is on the Controls page (F1), where you can move it to another key. Every button of a controller is
  already one of the game's, so a controller has no jump button until you give it one there.
- No jump in the water, in the air, while casting, frozen or rooted, or with a window up. A server without jumps
  (the reference server, eqoa.live) never offers one, and there V does nothing. A PlayStation 2 cannot jump: it shows a
  jumping player on the ground, playing the fall for a moment.

## 2026-11-09 · Customise the new races
- On a server with races of its own, the Customize Character page now offers each new race its own choices
  instead of faces and hair it cannot wear: another kind of the same creature (hill, ice, sand and fire giants and
  cyclopes; grey, green, ice and fire goblins; hawk, raven, vulture and owl aviaks; tiger and lion kerran; red and
  pale fungusmen, and more), a satyr's face and hair, a brownie's hair, and colours for a fungusman's skin, cap,
  growths and bag, a pixie's or fairy's wings and dress, a minotaur's hide and horns, a dryad's bark and leaves and
  a giant's whole tone. Left and right step through them on the model, as with faces and hair.
- What you choose shows at character select and in the world, to every player using this client. The kind of body
  shows on every client, a PS2 included; the colours, faces and hair show on this client.
- Characters made before keep their look, and every other race looks exactly as it did.

## 2026-11-09 · Capes
- On a server that has capes (the Heirloom Test Server), your character can wear one: a cape goes in its own
  slot, so it is worn with everything else. Equip it from the Equipment tab like any other piece; its
  description says Slot: Cape.
- Capes are drawn on you, on the other players around you and at character select. They hang from the
  shoulders and move with the body: they sway as you walk and run, and fold when you swing.
- Five looks, borrowed from capes the game's own characters wear: a knight's long blue silk cape, a
  vampire's black cape with a high red-lined collar, a long pleated violet cape, Dread's maroon cape with
  its tall collar, and the same with Dread's fur mantle over the shoulders. Some come in other colours.
- Every race can wear one, the server's own races too, but those with wings (pixies, fairies and gargoyles).
  On a server without capes nothing changes.

## 2026-11-09 · A Skeleton's helm shows in the 2002 art
- With the 2002 disc's art on (F9), a Skeleton now wears its helm in the world, as character select
  already showed it. The 2002 disc's own skeleton has no place on its head for a helm, so the helm
  went unseen in the world; it now sits on the skeleton's skull, where a human wears it.
- In the 2002 art, character select and character creation now show a race's body the way the world
  shows it: the 2002 disc's own Skeleton, Goblin, Lizardman, Brownie, Gnoll, Orc and Minotaur, where
  they showed the Frontiers bodies before. A Goblin's or an Orc's helm, which their 2002 bodies wear
  in the world, now shows in character select too. With the Frontiers art nothing changes.

## 2026-11-09 · A Skeleton's armour is solid from every side
- The armour a Skeleton wears round its bones no longer lets you see through it. Looking down at its
  collar, or in through the gaps of chain and cloth, you now see the inside of the armour, not the
  ground behind it.

## 2026-11-09 · Sun Shadows move smoothly
- Shadows now move with the sun a little every frame as the day goes on. Until now they stood still for a second or
  so and then jumped to their new place, which showed most on the long shadows of the morning and the evening.
- The shadows of characters walking or running some way off keep up with them now. Farther than about 40 from the
  camera they were redrawn only every other frame, so they trailed a step behind and flickered over the character's
  own sunlit side.
- Sun Shadows ask a little more of the graphics card for it: about a third of a millisecond a frame on a Radeon RX 580,
  at 1080p and at 4K alike.

## 2026-11-09 · The new races wave, bow, point and cheer
- On a server with races of its own, every new race now does the four emotes. Most do them the way a human
  does, in their own size and shape: a Hill Giant raises its huge arm over its head to wave and bends right
  over to bow, a Kerran points, a Gnoll cheers with a fist in the air.
- Pixies, Fairies and Fungusmen, built too differently for that, use moves of their own: a Pixie raises a hand
  high to wave and dives forward to bow, a Fairy opens its wings, a Fungusman swings an arm out and tips its
  cap.
- Other players see your emote as you do. Until now a new race's emote did nothing at all (it started its
  standing animation over), which is still what a PS2 shows.
- Brownies and Skeletons, which always had the human's emotes, and everyone else, creatures included, are
  unchanged.

## 2026-11-09 · Longer bug reports
- A bug report or petition now holds up to 2,047 characters on a server that takes them: Support's request form,
  the one F3 and /bug open, and a reply from Support's inbox. That is four times as much room to say what happened,
  where, and how to make it happen again. The box scrolls as you type, and Up and Down move through its lines.
- On a server that does not take them it holds 511 characters, as on a PS2.
- Typing in a text box and pressing Up or Down straight after could close the game. It no longer does, and a long
  text no longer slows the game down while its box is open.

## 2026-11-08 · The mastery window can't hang
- If the server's answer to a mastery request (buying a mastery, opening one, your share of experience) is lost on the
  way, the window's "please wait" box now lets go after ten seconds instead of staying up for good with no way out.

## 2026-11-08 · Sun Shadows
- A new option, Options > Extended > Lighting > Sun Shadows, lets the sun cast shadows. Buildings, walls, roofs,
  trees and their leaves, rocks, hills and every character block the sunlight, and their shadows fall across the
  ground, the walls and each other. They follow the sun through the day: short at noon, long in the morning and
  the evening. Step under a roof, an awning or a tree and you stand in its shade.
- It works with Dynamic Lighting on (the page tells you when it is off). The shadows reach a good way from the
  camera and fade out beyond it. At night there are none: the game's night light comes from under the horizon.
- It is off unless you turn it on, and off the game looks exactly as before.

## 2026-11-08 · eqoaclassic.com is the server out of the box
- A new install (on a phone too) connects to eqoaclassic.com without being told: the title's Network Setup shows it, and
  logging in works at once. Until now a client that had never been given a server had none, so a phone's first login
  could not reach anyone.
- A server you typed in Network Setup is kept as it is, and so is a blank one (none). The browser page is unchanged: it
  is told its own server.

## 2026-11-08 · Fungusmen keep their bag and fungus, skeletons wear real armour
- A Fungusman in armour keeps its own bag and strap, and its glowing fungus: the growths on its
  shoulders, wrists and shins, its claws and its cap look as they always did, and the armour covers
  the rest of its body. Its upper arms now show the armour's sleeve, shoulder plate and all, instead
  of a stretched, smeared piece of chest plate.
- A Skeleton now wears its armour the way a human does, round its bones, instead of armour painted
  thinly onto each bone. Only what it wears is shown: a chest piece alone leaves its bony legs, hands
  and feet bare.
- As before, only players' characters are dressed this way, and every body that already showed
  armour looks exactly as it did.

## 2026-11-08 · Ambient Occlusion
- A new option, Options > Extended > Lighting > Ambient Occlusion, shades the places the light reaches least: where a
  wall meets the ground, the corners of a room, under a ledge or the edge of a roof, round a barrel, a post or a tree
  standing on the ground, and under the feet of everyone standing about. The world looks more solid and its objects
  sit on the ground instead of floating over it.
- Water, glows, fog, spell effects, shadows, names and the HUD are drawn over it as they always were, and it fades out
  in the distance and into the fog. It works with Dynamic Lighting, Render Scale and both Ground Fog settings, in a
  browser too.
- It is off unless you turn it on, and off the game looks exactly as it did on a PS2. On, it asks a little more of
  the graphics card: under a millisecond a frame at 1080p on a Radeon RX 580, and about one and a half at 1440p or
  4K.

## 2026-11-08 · Gargoyles hold their weapons
- On a server with races of its own, a Gargoyle now shows what it holds: its weapons in its claws and its
  shield on its left arm, at character select and in the world. The gargoyles' body was made for creatures
  that carry nothing, so a PS2 draws no weapon on it either; now a player's Gargoyle carries its gear as the
  other races do, and a bow in hand shoots its arrows. Its swings are still its own claw attacks.
- Only players' characters change: gargoyle creatures look as they always have, and so does a player
  turned into a creature by a form or an illusion. Every race that already showed its weapons looks
  exactly as before.

## 2026-11-08 · Dynamic Lighting
- A new option, Options > Extended > Lighting > Dynamic Lighting, lights the world as a PC game would: the light of
  the sky and of your lantern is worked out for every pixel instead of only at the corners of each surface, so it
  falls smoothly across the ground and the walls.
- With it on, the world's own fires light what is round them: torches, braziers, candles and street lamps throw a
  warm pool of light onto the ground and onto the characters walking past, flickering a little as a flame does.
  Spells light up their caster and the walls near them in their own colour while they play, and so do glowing
  weapons and fiery creatures.
- It is off unless you turn it on, and off the game looks exactly as it did on a PS2.

## 2026-11-08 · Armour shows on the races with creature bodies
- On a server with races of its own, the Kappa, Brownie, Pixie, Fairy, Minotaur, Dryad, Skeleton,
  Fungusman and Gargoyle (and the Hill Giant's own body) now show the armour and robes they wear. Their
  bodies were never made for armour, so nothing they wore was drawn; the armour is now laid over their
  torso, arms, hands, legs and feet the way it sits on a human, in its own colour and dye. Heads, wings,
  tails and the like keep their own look.
- Only players' characters are dressed this way: creatures and other NPCs look as they always have.
  Every body that already showed armour (the game's races, Kerrans, Goblins, Frogloks and the rest)
  looks exactly as before.

## 2026-11-08 · Texture packs and texture dumps, as PCSX2 makes them
- Texture packs made for PCSX2 now work here as they are: put the pack's files in the `textures/SLUS-20744/replacements`
  folder of the client's settings folder (`eqoa-rs`: in `~/.config` on Linux, `~/Library/Application Support` on a Mac,
  `%APPDATA%` on Windows; it is made for you the first time), then turn on Options > Extended > Textures > Texture Packs.
  PNG and DDS files of any size are read as PCSX2 reads them, subfolders too; a larger texture keeps its detail up close
  and looks as the game's does in the distance.
- Dump Textures, on the same page, writes each texture the game draws to `textures/SLUS-20744/dumps`, named as PCSX2
  names it, so a pack made from them works in PCSX2 as well (and a pack made from PCSX2's dumps works here).
- Both are off until you turn them on, and the game looks exactly as before. Not in a browser.

## 2026-11-08 · Every class for the newest races
- On a server with races of its own, character creation now offers classes for all of them. The races
  numbered past the game's own twenty (Orc, Kobold, Minotaur, Ratman, Satyr, Dryad, Skeleton, Fungusman and
  Gargoyle on the Heirloom server) showed no class to pick; they now take every class the server allows.

## 2026-11-08 · Scroll a spell description with the mouse or the keyboard
- A spell description too long for its box now scrolls on the mouse wheel over the box, and on PageUp
  and PageDown, as well as on a controller's R1 and R2. Over the list, the wheel still moves the
  selection as before.

## 2026-11-08 · Scroll a long spell description
- In the spell book, R1 and R2 scroll a description too long for its box, a line at a time (R1 up, R2
  down), as the live game did. It goes back to the top when you pick another ability.

## 2026-11-08 · /bug opens the bug report, raid frames show power, unmemorize one ability
- Typing /bug in chat now opens the bug report form (as F3 does), already set on Bug Report. Anything you
  type after /bug is put in the form's text, so you can finish it there and send it. On a server without
  bug reports, /bug goes to the server as before.
- The raid list shows each member's power as a thin blue bar under their health. Each row is a little taller,
  so a column holds 12 members (13 before) before the list starts another.
- The spell book's menu has Unmemorize: it takes the selected ability off its bar slot and leaves the rest,
  where Unmemorize All clears them all.

## 2026-11-07 · Your combat record
- On a server that keeps one, the start menu's Character has a new entry, Combat Record: your PvP kills,
  deaths and assists, your kill streak and your best, the highest-level player you have killed, your last
  kill and who last killed you, and your duels won, lost, surrendered and drawn, with the tunar your wagers
  won and lost. Triangle (or Esc) goes back to the start menu.
- It counts from when the server started keeping it, for each of your characters on that server. In chat,
  /record shows yours and /record with a name anyone's.

## 2026-11-07 · More races to make
- On a server that has them (the Heirloom Test Server), character creation offers more races: the froglok,
  hill giant, kerran, goblin, aviak, lizardman and kappa, each in the list in its alphabetical place with
  its own description, bonuses, body and starting city. Your character stands in the arena in its own body
  while you choose, and at character select too.
- Such a server can also open every class to every race: every class is then lit on the class page,
  whatever the race.
- Nothing changes on other servers, or on a server that doesn't offer them.

## 2026-11-07 · Three-letter names
- A new character's name may be three letters long (it was four). It is still letters only, A to Z.
  A PS2 keeps asking for four.

## 2026-11-07 · Auto Attack on from the start
- New players now start with Auto Attack on (Options, Game). With it off, the attack button
  has to be held down to keep fighting: a tap swings once and stops, which made a first fight
  look like a laggy server. If you already saved your options, your own choice stays; you
  can turn it either way there as before.

## 2026-11-07 · The licence
- The client's source goes under the GNU Affero General Public License (version 3 or later) in place of
  MIT, from the next build on. Nothing changes in playing it. If you hand out a changed copy or host a
  changed page, players have to be offered its source. Earlier versions stay under MIT.

## 2026-11-07 · GMs can fly
- For GMs, on a server that has the command: `/fly` turns flying on, and `/fly` again turns it off (or
  `/fly on` and `/fly off`). Nothing changes for anyone else.
- While flying, moving forward at the camera's usual angle goes straight along and holds your height. Look
  up from there to climb and down to dive, at your ordinary run speed whichever way you go. In first person,
  looking level is level. Let go and you stay where you are in the air. Your character runs and stands as it
  does on the ground, and walls and the ground still stop you.
- With a mouse, look up or down as usual. With a controller or the keyboard in the follow and orbit cameras,
  the right stick's up and down (Page Up and Page Down) look up and down while you fly, instead of zooming;
  the wheel still zooms. Your camera goes back as it was when you stop.
- Turned off, you fall and walk as normal from where you are.

## 2026-11-07 · The raid list
- In a raid group, on a server that has them, the group's bars become a list of everyone in it: each
  name over a thin health bar, in more columns as the raid grows, and past four columns the mouse wheel
  over it steps through the rest. It sits where the bars do, with your pet's bar under it.
- Click a name to target that member, when they are near enough for you to see. Someone out of sight is
  greyed, your target's name is gold, your own is blue and the dead are red. L1's cycle reaches
  everyone you can see too.
- Options > Extended > UI > Raid List turns it off, and you get the game's bars, as on any other server.

## 2026-11-07 · A server's own races
- A server can have races of its own (eqoaclassic's Hill Giant). Such a character now reads as its own race wherever
  the game shows a character's race: a target's details, your Stats page, the who list, the guild roster, the buddy
  list, the group search and a duel's invitation say Hill Giant, or HGT where the column is short, and not the race it
  plays as (Ogre, OGR). The who list and the roster sort by the word they show.
- On those same characters the title in a target's details no longer repeats the race: Titan, not Hill Giant Titan.
- Its camera, what it may wear and how it looks are as before. A server with no such race looks just as it did.

## 2026-11-07 · Picking the disc on a phone
- In a browser on an Android phone or any touch device, the disc image's picker now shows every file, as it
  already did on an iPhone. It could grey out an .iso before, so there was nothing to pick. The page still checks
  the disc you choose.

## 2026-11-07 · Copy and paste, and chat lines
- Any text box in the game (the chat line, Support and F3, mail, a tell, names) takes Ctrl+V to paste
  at the caret, Ctrl+C to copy what it holds and Ctrl+X to cut it (Cmd on a Mac), in the program and
  in a browser.
- Text you paste is kept to what the game's own keyboard can type: letters, digits, a space and
  ! " % ' ( ) * + , - . / : ; = ? @ _ ~. Other characters are left out, tabs become spaces, and curly
  quotes and long dashes become plain ones. Line ends stay in a mail's body and a Support message, and
  become spaces everywhere else. It stops at the box's own length.
- A password's box can be pasted into, but not copied or cut.
- Chat lines can be copied, in the program and in a browser, with a mouse. Press on a line in the chat
  box and drag over the lines you want: they light up. Drag past the top or bottom of the box to go on
  through the lines it has kept. Ctrl+C (Cmd+C on a Mac) copies them as plain text, a line for each
  row. Esc or a click anywhere else clears them.
- With nothing selected and no text box up, Ctrl+C copies the newest chat line.
- While the chat history is up (C or R2 held, or lines selected), the mouse wheel over the box steps
  through it. A plain click on a chat line still opens the chat line.

## 2026-11-06 · Macros
- The Controls page (Options > Controls, or F1 while you play) has sixteen macros after its keys. A
  macro presses a set of the game's buttons for you, all at once as a controller would, when you
  press its key or its controller button.
- On "Macro 1" (and 2 to 16), pick the key that does it, a controller button, or both. A controller
  button you put there does the macro and no longer what it did in the game. A key that a row of the
  page already uses is refused: move that row first.
- On "Macro 1: presses", choose ✕ and then press the buttons it should press, the controller's or the
  keys for them, together or one after another: a second after the last one they are kept.
  Backspace leaves it pressing nothing.
- Beside them, how it presses (✕ steps through the choices): Hold (while you hold its key or
  button), Toggle (on at one press, off at the next), or Turbo, pressing and letting go over and
  over, from 15 presses a second (Turbo 1) down to one a second (Turbo 15), as fast at any frame
  rate. A toggled turbo keeps going until your next press.
- Macros are kept with your keys when you Save Changes, and Defaults clears them. A server sees
  only the button presses, the same as from a controller.

## 2026-11-06 · Any group member can invite
- On a server that allows it (eqoaclassic does), anyone in a group can invite another player into it,
  not only the leader: from the target's menu or the who list, as the leader always could. The leader
  stays the leader. Elsewhere only the leader invites, as before.

## 2026-11-05 · Report a bug with F3
- On a server that takes bug reports (it tells you so when you log in), F3 opens Support's request
  form, the game's own, with Bug Report already picked and its topics open: choose what the bug is about
  (a quest, a creature, an item, a spell, combat, the game client or something else), say what
  happened, and send it. Send it from where it happened: the server keeps where you were, what you
  had targeted and what you had just been told, so the GMs can see what you saw.
- Typing /bug and what went wrong in the chat line sends one on the spot, the same way.
- A GM answers in Support's inbox in the start menu, and you are told in chat when one has.
- With the report goes a short note of this program's own: its build, your system and graphics card,
  the frame rate, and where it showed you and your target. Nothing else, and no account name. A
  server that does not take bug reports (the reference server, eqoa.live) is sent nothing, and F3 does nothing
  there.

## 2026-11-04 · 8BitDo controllers in the browser
- In Chrome and Edge on Windows and Mac, an 8BitDo controller in its D-input mode (an 8BitDo Pro 2
  with its switch on D, an SN30 Pro, a Lite 2 and their kin) now has every button where it belongs:
  B, the bottom button, is ✕, A is ○, Y is □ and X is △, L and R are L1 and R1, ZL and ZR are L2 and
  R2, − and + are Select and Start, and the d-pad works. Before, the buttons came mixed up (✕ on A,
  Start on ZR), the d-pad did nothing (so the Options window could not be stepped down to Save
  Changes without the keyboard or the mouse), and the right stick's up and down were read from the
  wrong place.
- Any other controller those browsers have no layout for now has its d-pad and right stick read
  where such controllers keep them, and no longer changes layout partway through a session: pushing
  its right stick up and to the left used to leave L2 and R2 held from then on.

## 2026-11-03 · A slow walk keeps walking
- Walking slowly with a controller no longer makes your character's legs switch between walking and
  running every moment when you head in some directions (on the way to Warlord Jurglash, for one).
  Your character now takes its steps on the same clock as a PS2, which also makes walking and running
  a little slower than before (about 2% when running), as fast as on a PS2.

## 2026-11-03 · Dying shows your body again; no stutter step on a light push
- When you die, the camera now starts where it was and swings round and down onto your body as on a
  PS2. It used to start pointing nowhere: the screen broke up into garbage (stripes, a smear of
  ground) for the first moments, longer the further out you had the camera zoomed, then jumped to
  looking straight down.
- Pushing the left stick partway, at the point between walking and running, no longer makes your
  character switch between a walk and a run several times a second. Once you push past that point you
  run until you ease off a little further back; held still, the stick walks or runs where it did.

## 2026-11-03 · Lighter work in the browser
- In the browser, the game's sums for placing and turning things (characters' bones as they move,
  collisions, the camera) now work on four numbers at once, as they already do on computers and
  phones, and take about a third less time. The results are the same to the last bit, so nothing looks
  or plays any differently.
- A browser too old for this (Safari before 16.4, so an iPhone or iPad not yet on iOS 16.4, or Firefox
  before 89) now says so when the page opens, and which browsers run the game.

## 2026-11-03 · Lighter work on Apple silicon Macs and on Android
- On Macs with Apple's own chip (M1 and later) and on Android phones and tablets, the game's sums for
  placing and turning things (characters' bones as they move, collisions, the camera) now work on four
  numbers at once, as they already did on Intel and AMD processors, and take up to a third less time.
  The results are the same to the last bit, so nothing looks or plays any differently.

## 2026-11-03 · The game on Android
- The game now runs on Android phones and tablets (Android 8.0 and later) and on Chromebooks:
  download eqoa-vanilla-android.apk from this page and open it to install it (Android asks you to
  allow installing apps from your browser or file manager). The first time, it asks for your
  Frontiers disc image in Android's own file picker, so copy the image to the device first; it keeps
  it for the next time.
- The touch screen's controller is there from the start, as in the browser on a phone. A controller
  (Bluetooth or USB) or a keyboard plays as on a computer, and Back is Escape.
- Tapping one of the game's text boxes (your account, the server's address, a character's name, a
  chat line) brings up the device's keyboard, and the game moves into the space above it while you
  type, so you see what you write.
- Going to the home screen keeps the game going for a while: come back and you are where you were.
- The app does not update itself: install the newer APK from this page over the old one, and your
  settings stay. Not on Android yet: a controller's rumble, and the 2002 art (F9).

## 2026-11-02 · A smaller touch pad, no blank screen while typing, fishing's message
- Options > Extended > Controller has a new row, Touch Pad Size: the touch screen's controller
  from 100 (its full size, the largest that fits the screen) down to 50, in steps of 5. Smaller,
  each half of the pad shrinks toward its own bottom corner, and Select and Start toward the middle,
  so more of the game shows round it.
- In the browser on a phone or a tablet, the screen no longer blanks out when the keyboard comes up
  for a chat line or goes away after it, nor when you turn the device or the page goes full screen.
- Fishing: the small dark square under the fishing messages ("You cast your line" and the rest) is
  gone, as it never showed on a PlayStation 2.

## 2026-10-31 · No more problem or crash reports
- F3 and the HUD's Report a bug button are gone, as is the offer to send a crash report at the next
  start after the game stopped: the game sends no reports of any kind. In the browser the gate's
  Report a problem and its link to the reports board are gone too.
- The game still keeps its log on your computer: eqoa.log in the game's settings folder, the run
  before as eqoa.prev.log. When the game stops on a fault, the log says why.

## 2026-10-31 · Every branch of your Master Class can be bought
- Class Mastery: some Master Classes branch into two abilities after the first rank (Spellbinder's
  Binding Grasp and Mana Flow). Having bought one, the other is no longer refused with "You cannot
  possess more than one Master Class at a time."
- On eqoaclassic, once you owned a Master Class, none of its abilities could be bought after the
  Class Mastery window had been closed and opened again (the same refusal); they can now. Buying a
  second, different Master Class is still refused.

## 2026-10-31 · Glowing weapons shine again
- Many weapons and things in the world give off a light of their own on a PS2, and this client
  had been drawing them only as bright as the light around them. The Sword of Virtue's blade,
  guard and pommel now gleam white and pale blue by day and night, as on a PlayStation 2, and so
  do Virtus Ferrum and the blades made like it (the Nitefyre Scimitar, Northwind Longsword, Blood
  Iron Longblade), and a great many glowing staves, wands, totems, rapiers and axes. The same goes
  for the glowing crystals, lamps and creatures' eyes the world has.
- Character select now shows what the PlayStation 2 shows there: the white flames on the stage's
  braziers, their sparks rising, and your weapon's glow (an epic weapon's column of light) in your
  character's hand.
- A problem report (F3) now says, for each creature round you, whether the server lets it be
  targeted: press F3 next to something you cannot target.

## 2026-10-31 · Sound in a crowd, the reference server's boon, walking while casting
- Sounds no longer cut out in a big fight or a crowd. When many creatures swing, get hit or cast
  at once, the game used to lose the sounds that did not fit its one message a frame to the sound
  chip (a PS2 does too, about one frame in ten of a 24-creature fight), and with more than the
  game's 24 creatures shown (NPC/PC Display) many more of them. Every sound now plays.
- As on a PS2, creatures behind the camera or a wall no longer make their swing, hit and step
  sounds, and with more than 24 creatures shown only the 24 nearest you are heard.
- When the reference server's boon throws everyone in Freeport into the sky, you fall at once now, as on a
  PS2. The game kept a second's loading screen for any trip of 200 or more, which held you in the
  air with nothing sent: to everyone else you hung there, and players thrown up after you landed
  on you and stood in the air. A long trip that loads a new place (Return Home, a coach to another
  town) still keeps its second.
- While casting you walk for exactly as long as on a PS2 (a hair longer than before). A problem
  report (F3) now says what is keeping you walking and what your character's legs were doing, so
  send one right when you are stuck walking or your steps stutter.

## 2026-10-30 · Your character there from your first moment in the world
- Now and then you could come into the world without your own character drawn, and with an empty compass and bars, until something about you changed. The server's first word about you had come a moment before the world itself and was thrown away; it is kept now.

## 2026-10-30 · Ground fog as the PlayStation 2 shows it
- The low fog that lies over Freeport's streets, Neriak and the rest of the world is now drawn the
  way the PlayStation 2's picture kept it. The console's screen held only 32 shades of each colour,
  so each thin layer of fog either changed the picture by a whole shade or not at all: its fog came
  out as a long, low, dimmer band, where ours was a brighter cloud. That look, with the console's
  fine dither grain in it, is the new default.
- If you prefer the brighter fog, Options, Extended, World has a new row, Ground Fog: PS2 (the
  default) or Exact. Shadows moved from World to Characters to make room for it.

## 2026-10-30 · Master Class ranks can be bought again
- Class Mastery: buying the next rank of the Master Class you already have no longer stops with
  "You cannot possess more than one Master Class at a time." Only a second, different Master Class
  is refused.

## 2026-10-30 · Spell effects' missing shapes
- Some spell effects carry moving shapes as well as sparkles, and those were never drawn. The
  warrior's Furious, Frenzied and Desperate Defense now raise their column of yellow-green flame
  round the warrior, and another effect its two green glowing forms sweeping round the caster, as
  on a PlayStation 2.

## 2026-10-30 · Spell lightning lit like the world
- The lightning of spells (a wizard's or a druid's bolt and the like) is lit by the day, the night
  and your lantern as the PlayStation 2 lights it: in daylight a blue or green bolt comes out paler
  and brighter, at night it keeps more of its own colour. It had been drawn in its bare colour at
  every hour. The trails of weapons stay as they were: the game draws them unlit.

## 2026-10-30 · Glowing weapons and spell effects as bright as on a PS2
- Every particle was drawn at half the strength the PlayStation 2 draws it with: the glow round an
  epic or magic weapon such as the Sword of Virtue, the sparkles, clouds and flashes of every spell,
  the fires, smoke and sparkles placed in the world, rain and snow, the stars, and the lightning of
  spells and the trails of weapons. They now light up as much as on a console: a glowing blade
  glows again.
- How it was found: the same character with the Sword of Virtue in hand and Minor Healing cast on
  it, side by side with the decompiled game's own drawing. The glow came out at about two thirds of
  the game's, and now matches it; the world's models, the sky's dome, water and the HUD are drawn
  as before.

## 2026-10-30 · SOE's final patch features, recovered from two retail characters' save states!
- The game kept changing after the Frontiers disc, and its final client went with SOE's servers: no
  disc ever had it. Two save states made in the live game by two retail characters still held it
  in the console's memory, and the features below were read out of it and rebuilt, as they worked
  when the servers closed. They need a server that runs them (eqoaclassic does); on the reference server and
  other servers nothing changes, except for the lines that say "on every server".
- **How close is it to SOE's?** Everything you see is SOE's own: each window's layout, text, keys and
  rules, and every message the client sends and reads, were read instruction by instruction out of
  that final client and made to do the same. (The rest of this client is checked bit for bit
  against the decompiled Frontiers disc; the final client has no decompilation, so these were read
  straight from its machine code.) What SOE's servers did with those messages went with the
  servers: where the client does not say, eqoaclassic does what we chose to fit what the client
  expects. That covers who a group search finds, how a stack's items are shared among several
  bidders, the words a reset says, and duel hits on players being halved.
- **Duels.** The start menu's Community has a Duel entry: Duel > Invite challenges your target, Duel >
  Surrender gives up the duel you are in. Quitting during a duel gives it up too.
- A challenge opens the game's own duel window: who challenges you, their guild, race, class and
  level, with ✕ to accept and △ to decline (Enter or E, and Escape, on the keyboard). It counts its
  last ten seconds down; an invitation that comes while another window is up waits until you are
  back in play.
- Accepted, both of you get the wager window, the trade window's twin: put tunar on the duel with
  ✕ on the Tunar box (no more than you carry), □ (Q) to accept, △ to take an accept back or to call
  the duel off, Space for a chat line. When both accept the duel begins, and the winner takes both
  stakes. Only tunar can be wagered: an item put in is refused with a line.
- In a duel you can attack your opponent and their pet as you would a creature, and Tab and R1
  cycle to their pet. An orange mark on the compass points to where the duel began.
- **Looking for a group.** The Group menu has Search, Register and Unregister. Register (or typing
  `/lfg on`) puts you on the list of players looking for a group, Unregister (`/lfg off`) takes you
  off it. Search opens the game's window for it: pick any races and classes and a level range (type
  -1 for the levels you could hunt with), Search, and the players found are listed with their race,
  class and level, sorted by any column with R1 or Tab and L1. ✕ on a player invites them to your
  group or sends them a tell; □ shows the window's help. A group's leader looks for players to fill
  it, a player alone for a group.
- **Auctions of stacks.** You can put up a whole stack, or part of one: the form asks how many, and
  the prices are each item's. Bidding asks how many you want, "Buy all now" buys the whole stack at
  its price each, and the bidders' list shows how many each one asked for. Items with Lore can be put
  up too. The Ogre and the Alchemist show in the auction's pickers and in an item's races and
  classes only when the server has them.
- **Mail to several players.** A letter can go to several players at once: write their names in To
  with commas or semicolons between them. If a name is nobody's, the letter is not sent and the box
  names who was not found, so you can put it right. If someone's mailbox is full, or they have too
  many unread letters from you, the chat says so in red, naming them, and everyone else gets it.
- A letter you read shows who it went to, under From, and its options have Reply All between Reply
  and Delete: it answers the sender and everyone else it went to.
- **Dyed armour.** Armour, robes and helms can be any colour, sent the way the game did it at its
  end (on eqoaclassic a game master sets them). Each dyed piece is drawn in its colour on your
  character, on everyone near you and on the character select screen. Armour that is not dyed looks
  exactly as before.
- **On every server, the reference server included:** buying a second Master Class while you have one is
  refused at once, with "You cannot possess more than one Master Class at a time." in red, where it
  used to only warn and then let you ask the server anyway.
- On every server: destroying an item asks 'Destroy item "<its name>"?', so you can see which one
  you picked, and selling one to a merchant asks 'Sell item "<its name>"?' for everything but loot.
  Both start on No.
- On every server: a petition the staff have closed no longer says only "System is temporarily
  unavailable. (Code: -8)": the game's explanation follows, that the petition may have been
  addressed (the box has room for its start, as the game's had). In your inbox, up from the first
  letter goes round to the last, and down from the last to the first. The Group menu's Show Chat
  and Hide Chat now tell the server (they did nothing).
- For GMs, on every server: the game's /rst_mastr, /rst_both, /rem_abil, /banktunar and /servdown
  are typed in the chat, and work while the server has your GM commands on.
- **Also in this build:** your own character is now drawn at the size the server gives it, as
  everyone else is: on eqoaclassic a gnome is a little smaller than before (9 tenths). How you walk
  and what you bump into are as before.

## 2026-10-29 · The who list in CM order on the reference server, as on a PS2
- On the reference server the who list now shows players in the server's own order, highest combat masteries
  first, whenever you open it again or press Update and nobody has come or gone since: the reference server's
  patch keeps the server's order then, as it does on a PS2. The first time you open it, and after
  L1 or R1 (left or right), it is sorted by the column as before.

## 2026-10-29 · One question for all your crash reports, and freezes written down
- If the game stopped more than once since you last sent its crash reports, the next start now
  asks about all of them at once and says how many there are. Send sends them all, Delete deletes
  them all, and Not now keeps them for later. Until now it asked about one at a time, the newest,
  so the same question came back at every start.
- The music is now read from the disc ahead of playing it, as the browser version does. A slow
  disc (a drive waking up, or a busy one) now only makes the music start a little late, where it
  could hold the whole game up for as long as the read took.
- When the game freezes for a second or more, it now writes down how long, and what it was doing,
  in its log. A problem report (F3) sent afterwards carries that, and when you play two windows it
  carries the other window's too, so a report of freezes says what held them up.

## 2026-10-29 · Space loots a corpse as well as opening it
- In a corpse's window Space now does what the controller's ✕ does there, the button that opened
  it: on LEAVE ALL it closes the window, on an item it takes that item, and on TAKE ALL it takes
  everything. It used to do nothing there, so you had to switch to E or Enter.

## 2026-10-29 · A steady camera while you strafe with the mouse held
- Running while holding a mouse button (the right one, or the left one while you move) and
  stepping sideways with A or D no longer makes the camera shake from side to side, which blurred
  the picture at a high frame rate. It now follows you as smoothly as with the keys alone.
- The same goes for dragging the camera round with a finger on a touch screen while you run.

## 2026-10-29 · Playing over a phone's hotspot
- The game connects on networks that give servers IPv6 addresses, as many phone hotspots do: it
  now takes a server's IPv4 address when there is one, and on a network with IPv6 alone it goes
  through the network's own way to IPv4. Before, the server list stopped there with "An address
  incompatible with the requested protocol was used".

## 2026-10-29 · Longer passwords at the login
- The Station login, the new-account page and the change-password page now take a password of up
  to 31 characters, the most the login can send. They stopped at 15, so a longer password made on
  a server's website could not be typed in.

## 2026-10-29 · A trade no longer opens over your inventory
- When the other player accepts your trade while you have your inventory (or any other part of the
  Start menu) open, the menu now closes and the trade window opens on its own, as on the PS2. Both
  used to stay up, taking your button presses, so an item you picked could look as if it had been
  copied.
- Opening the Start menu after that shows the main menu, not the inventory it was closed over.

## 2026-10-29 · The aiming crosshair reaches no farther than a tap
- Holding R1 or L1 (Tab or ` on the keyboard) to aim with the crosshair now targets only what a
  tap of the same button could: creatures within 200 of the camera. It used to take whatever lay
  nearest the crosshair however far off, even creatures too far away to be drawn, and with a long
  NPC/PC View Distance out to 1,000.

## 2026-10-29 · A creature's second body
- A server can send a creature or a player with a second body to show in place of its own (the
  live game did, for its upgraded models). This client now shows that body, and bumps into it,
  as the PS2 does: until now it always showed the first one.

## 2026-10-29 · Invisible walls stop you again
- An invisible wall that the server puts up as a creature now stops you, as on the PS2.
  The reference server uses them to keep players out of a place until a quest lets them through, and this
  client let you walk straight through them: it made a creature solid only once it had a body
  to draw, and these have none.

## 2026-10-28 · No stand-in when you enter the world
- When you enter the world or change worlds, a human man no longer stands in for your character
  for a moment before your own appears: the game draws you once the server has described you, as
  the PS2 does.

## 2026-10-28 · Steering with the mouse runs as the stick does; coaches with the menu open
- Steering with the mouse (the right button held, or either button in first person) keeps your
  run as it is with the keys or a controller again. Since yesterday's update, a mouse that moved
  held your speed at what it was when the mouse began to move: from a stand you only crept
  forward until the mouse stopped, a run you let go of slid on, and on slopes your character sank
  into the ground going up and floated over it going down.
- A coach, a boat or a port that moves you while the start menu or the inventory is open now
  closes it first and gives you your own camera back, as on the PS2. The camera had stayed in the
  menu's close-up of your character, and after opening and closing the menu again it sat at one
  angle round you instead of following behind you. Dying with the menu open is fixed the same way.
- Problem reports (F3) now say how the connection to the server is doing, so a report from a
  world where no one else shows up tells whether the server still hears you.

## 2026-10-28 · GMs see their server's names for the TRIGGER entries
- For GMs only, on a server that names its triggers (eqoaclassic): TEST, Programming, TRIGGER
  now shows each trigger's name where the PS2 shows eight lines all called TRIGGER. A trigger
  that is switched off is greyed out, and one that is going on now has a * after its name. A
  line with no trigger still says TRIGGER. Picking a line fires it as before. Every other
  player, and every other server, sees no change.

## 2026-10-28 · Goto Zone lands on the ground; fishing on eqoaclassic
- The GM's Goto Zone (TEST, Navigation) now sets you down on the ground of the square you pick,
  as the PS2 does. It left you under the ground there, and you fell.
- Fishing now works on eqoaclassic: buy a Fishing Pole from a Pole Merchant and a can of worms
  from the Tacklemaster beside him (Freeport's docks, the Oasis, Hazinak and more), wear both,
  face the water and say /fish (or use a weapon set that holds the pole).

## 2026-10-28 · Shadows under the characters, fishing, and the GM's TEST menu
- Every character near the camera now has a shadow under its feet, as on the PS2: a soft dark
  patch on the ground, and on docks, counters and steps, fading where the ground falls away.
  Inside a building, as on the PS2, only the characters you could see through its doorways
  and openings cast one. Options, Extended, World, Shadows turns them off.
- Spell lightning and weapon trails are drawn over the spells' sparks and the shadows, and
  under the rain and snow, in the PS2's order (they were drawn under the sparks).
- Fishing works as on the PS2 on a server that offers it (none of ours does yet): the Fishing
  window, its power meter (✕ or the left stick to cast and throw), the catch list (Take All,
  one item, Leave All), its messages, and the splash on the water.
- On a server that gives your account the game's GM channel, the start menu shows TEST first,
  as a GM's PS2 did, with its Buff PC and Goto windows. Every other player sees no change.
- A full buddy list on the other side now says so ("Add buddy failed: Your buddy's buddy list
  is full."), and the game answers the server's connection check and its other housekeeping
  as a PS2 does. Your position goes to the server at the PS2's own rate (every 101.7 ms; it
  was 100).

## 2026-10-28 · You can run again after casting a spell
- Since about 00:55 UTC this morning, casting a spell left you walking, unable to run, until
  you logged in again: you walk while you cast, and the game thought the cast never ended. The
  clock change below already cured it; the cast's timing is now kept the way the PS2 keeps it,
  so no clock can bring it back.
- Dying now ends the slowed walk of a spell you were casting, as on the PS2.

## 2026-10-28 · The game's clock can no longer run out mid-session
- The game's network clock now starts from a small number each time you log in, so it can
  never reach the size that stopped the loading screen this morning, and it no longer runs
  out on November 21 (it would have frozen the loading screen, the alarm and some windows'
  timing for anyone playing at that moment, until they logged in again). Nothing changes in
  how the game plays.

## 2026-10-28 · Entering the world no longer closes the game
- Since about 00:55 UTC on October 28 the game closed itself as you entered the world, on
  every server, at the loading screen. Its turning gears were timed by a clock that counts
  milliseconds from the computer's date, and that count passed a size the gears' animation
  could not hold. The gears now keep a clock of their own, and no animation can step outside
  its frames any more, whatever its clock says.

## 2026-10-28 · Character select smooth at Render Scale x2 and x4, and HUD Nearest by default
- With Render Scale at x2 or x4 (Options, Extended, Video), character select and the other
  screens before the world are smooth again. The HUD's Sharp filter (Extended, UI, HUD), which
  draws the menus' art, did far more work for each pixel than it needed, and those screens
  are covered in that art from edge to edge: at the larger scales a browser could fall below
  30 frames a second there while Freeport, crowds and all, kept up. Sharp now does about a
  quarter of the work and looks exactly as before; the start menu's windows and the HUD in
  the world are lighter with it too.
- HUD is back to Nearest by default, the PS2's own way of drawing the menus' and the HUD's
  art, which costs the least to draw. Sharp is still on that row for anyone who wants every
  texel of that art drawn evenly at any window size (if you had chosen it, choose it again).

## 2026-10-27 · The touch controls laid out as a PS4 controller
- On a phone or tablet held sideways the on-screen controller is now laid out like a
  PS4 controller, with two sticks: the left one walks and the right one turns the camera.
  The d-pad sits above the left stick and the face buttons above the right one, L1/L2 and
  R1/R2 above those, Select and Start at the top in the middle, and L3 and R3 just above
  their sticks. Each stick starts where your thumb lands near it.
- Held upright, the same controller sits along the bottom of the screen.
- Every button now fits on the screen. In a phone's browser the bottom of the game used to
  sit under the browser's toolbar, which cut off the lowest buttons.
- All the buttons stay on every screen, Station's login and the windows over the game
  among them. Over a window they are drawn a little fainter, and a tap anywhere off them
  still goes to the window.

## 2026-10-27 · Full screen in the browser, and the page as an app
- In a browser the game now goes full screen as soon as you press Start: on an Android phone
  or tablet, and on a computer in Chrome, Edge or another Chromium-based browser. Escape is
  still the game's key there: tap it as always, and hold it to leave full screen. F11 still
  switches to a window and back.
- On Android, if you leave full screen (the back gesture, another app), your next touch on
  the game puts it back.
- With another window of the game open (multiboxing), Start leaves your windows as they are.
- The page can be installed as an app. In Chrome and Edge an "Install EQOA as an app" button
  shows under Start once you have used the page a little; on an iPhone or iPad choose Add to
  Home Screen in the browser's Share menu (iPhones let no web page go full screen, so this
  is the way there). Started from your Home Screen or your apps it is full screen with none
  of the browser round it, and it keeps the game files it unpacks from your disc between
  visits, so it starts quicker.

## 2026-10-27 · Running and turning at the PS2's own speed, at any frame rate
- Running, walking, turning and swimming now go exactly as fast as on a PS2, whatever your
  display's frame rate. Before, the higher the frame rate the faster you went: at 165 frames
  a second you ran about 5% faster and turned 6% faster than a PS2 player, and the speed
  also shifted a little with where you stood and which way you faced.
- It is as smooth as before: the game still draws every frame your display shows. Only the
  movement underneath keeps the PS2's own 30 steps a second, and your character is drawn
  on the way between them, on the controls you hold that moment.

## 2026-10-27 · Character select shows your race's set alone, and your volume from the start
- Character select and creation draw your race's own set and nothing past it, as the PS2 does:
  the other races' sets no longer show in the distance behind your character, and with them
  gone the screen draws much faster.
- Your Fx and Music Volume are used from the very first sound: the loading pictures, the
  agreement and the title no longer play at full volume before your settings take hold.
- In a browser on an iPhone or iPad, the disc image can be chosen: iOS greyed it out, as it
  knows no file type for a disc image. The page still checks that it is the right disc.

## 2026-10-27 · Updates with two windows open, and lighter fireballs
- An update now goes through while another window of the game is still open on the version
  before. On Windows a running program can't be replaced, and the copy the last update set
  aside was still running in that window, so every look for an update failed ("Access is
  denied") until every window was closed. If yours has said it could not update, close every
  window of the game once and start it again.
- Where the Lavastorm throws its fireballs (round Klick'Anon), each frame takes a little less
  of your computer: the client made 31 new buffers a frame for them, and now keeps its own.

## 2026-10-27 · A sharp HUD by default, and the world's textures smooth again
- The HUD's and the windows' art is drawn sharp now unless you choose otherwise, every pixel
  the same size at any window size, as the text already was. Options > Extended > UI > HUD
  puts back the game's own look (Nearest).
- Options > Extended > World > Textures is gone: the world's textures are drawn smooth, as
  the game draws them. Crisp did not suit them.

## 2026-10-27 · Render Scale, and a sharper HUD and textures if you want them
- Options > Extended > Video > Render Scale: x2 or x4 draws the whole picture two or four
  times larger and shrinks it to fit your window, which smooths jagged edges, leaves, fences
  and thin things. x1, the default, is as before. x4 needs a good graphics card, and on a big
  window it draws at the most your card allows (the page tells you when it does).
- Options > Extended > UI > HUD: Sharp draws the HUD's and the windows' art with every pixel
  the same size at any window size, the way Text: Sharp draws the letters. Nearest, the
  default, is the game's look.
- Options > Extended > World > Textures: Crisp draws the world's walls, props, characters
  and plants sharp, each pixel of their textures a flat square. The ground, the sky, water
  and glows stay smooth, so roads still blend into grass and snow. Smooth, the default, is
  the game's look.
- Text (Sharp or Smooth) is on the UI page now, beside HUD.

## 2026-10-27 · The map, the minimap and the extra bars are gone
- This client keeps to the game: the additions it never had are taken out. Gone are the map
  (M) with its waypoints, group waypoints, XP camps, coaches, routes and community markers, the
  minimap (N), the quest markers, the quest tracker and the quest guide behind them, the Stats
  Box (B), the power bars under your group, your target and its target, and the Target of
  Target bar.
- What a computer adds stays: widescreen, any frame rate, the mouse, the touch screen, the
  keyboard and the Controls page, controllers, several windows at once and the Extended options.
- F still targets whomever your target is targeting: it is the game's Assist Target.
- Your options, keys and buttons stay as you left them.

## 2026-10-27 · Multiboxing: a window in the back keeps its frame rate
- On Windows, the game now asks Windows not to slow it down while its window is not in
  front (Windows 11 slows programs in the back to save power), so the box you are not
  playing keeps its frame rate. On a Mac it asks macOS not to put it to sleep in the back
  (App Nap) or bunch up its timers.
- In a browser, the browser decides how fast a window in the back runs: on Windows 11,
  Task Manager's Efficiency mode (the green leaf) on the browser, or a power-saving power
  mode, can slow it.
- A problem report now says how fast each window drew while it was in the back.

## 2026-10-27 · The page says when your browser is not using the graphics card
- In the browser, if the game is being drawn without your graphics card (in software, as
  Windows' "Microsoft Basic Render Driver" does), the page now says so: on the start card, in
  a message at the top you can dismiss, and beside the frame rate in the corner while you
  play. The game runs slowly that way, whatever the settings. To fix it, turn on the
  browser's graphics acceleration (Chrome or Edge: Settings > System > "Use graphics
  acceleration when available", then relaunch the browser) and update your graphics card's
  driver.
- The program does the same check, and says so in its log, which a problem report carries.

## 2026-10-27 · Network Setup: finishing the address takes you back to the title
- On the title's Network Setup, finishing the server's address (Enter, or R2's End) now
  keeps it and goes straight back to the title, ready for Play. Before, the page stayed open
  and only △ (Escape) left it. An address that is not a server address is still refused
  with a message, and the page stays so you can fix it.
- The small edit box you get when typing on a keyboard: its End and Cancel can now be
  clicked or tapped before you are in the world too (Network Setup, Station's login, a new
  character's name), as they already could in the world.

## 2026-10-27 · Tab picks targets as on a PS2 in a wide window
- In a window wider than a TV's 4:3 (most monitors), Tab (R1 on a controller) now picks the
  next target in the same order a PS2 does: creatures in front of you and close come first,
  and ones off to the side later. Before, the wider the window, the less being off to the
  side counted, so a creature near the edge of the screen was often picked before one
  straight ahead.
- Creatures you can only see because the window is wide can still be picked.

## 2026-10-27 · A waypoint for your whole group
- On the map, hold □ (or Q) for a moment to put a waypoint for your whole group. Everyone in
  your group playing this client sees it on their map, minimap and compass, in orange, with
  your name under it on the map. A quick press of □ still puts your own magenta waypoint.
- On a keyboard G does it at once, or hold Shift and click a spot; on a touch screen hold your
  finger on the spot. G can be moved on the Controls page.
- It goes where □ would put yours: the middle of the map once you have moved the map, else on
  your target, else where you stand, to call the group to you.
- It reaches your group as a line in the group's chat, so it works on any server and a player
  on a PS2 reads it too: "Someone tells the group: Waypoint in Tunaria at x 24611, z 15502 near
  Freeport". One every few seconds.
- The group's waypoint goes when you reach it, when the one who put it leaves the group or you
  do, or when you click it on the map. A newer one replaces it.

## 2026-10-27 · Waypoints and map suggestions on your target
- With someone targeted and in view (a merchant, a quest giver, a creature), □ (Q) on the map
  puts your waypoint right on them; press it again to take it away. A white ring shows your
  target on the map.
- Suggest (N, or L3 on a controller) takes your target's spot too, with their name already
  typed in for you to keep or change.
- What you choose on the map still comes first: once you move the map, □ goes in its middle,
  and Suggest takes the spot you point at or a waypoint you just put. With no target, both
  work as before.

## 2026-10-27 · No more creatures fighting you while lying dead
- A creature or a pet could come into view lying on the ground as if dead, then run after
  you and fight like that. It happened where many look alike, in a camp of one kind: when
  one came into sight just as a corpse of its kind went out of it, the game gave it the
  corpse's body. Each creature that comes into view now gets a body of its own, standing,
  as on a PS2.

## 2026-10-26 · Play on a phone or a tablet from the first screen
- On a phone or a tablet you can now play from the very first screen: tap your way through
  the licence, the title, Station's login, the server list and character select and
  creation. ✕ △ ○ □ stay on screen the whole way, and in the world the whole on-screen pad
  is there as before.
- In the browser, tapping a name or password box brings up your device's own keyboard. The
  game's on-screen keyboard still works too, by tapping its keys.
- The update notes' Back and the failed update's Restart can now be clicked or tapped.
- On a touch screen, the bug report's buttons now take a tap.

## 2026-10-26 · A Stats Box, and N for the minimap
- A Stats Box: your stats (Str to Cha, AC, max HP and power, the resists) in a small box
  under your effect icons. A buff that raises a stat shows it in blue, a debuff that lowers
  one in red. It is off unless you turn it on: Options > Extended > UI > Stats Box, or press
  B. Click or tap it to open your Summary.
- Press N to show or hide the minimap. Both keys can be moved, or given a controller
  button, on the Controls page.
- Options > Extended: Text (Sharp or Smooth) is on the Video page now.

## 2026-10-26 · Spell visuals on yourself and on a target at once
- On the Help match spell visuals page, "Lands on: the caster and a second human" plays a
  visual both ways at once: the human on the left casts it on itself while the one beside
  it casts it on a second human, so a buff, a debuff and a damage spell can be told apart
  without switching back and forth. The page remembers what you picked.
- The training dummy is gone from that preview: its small size shrank what landed on it.
  A harmful spell now lands on a second human.
- W and S step to the visual before and after in the list from anywhere on the page, the
  preview too, except while you type in a box.

## 2026-10-26 · A server's patch in the browser too
- In the browser the game now takes the server's patch, as the program does: on
  the reference server, its damage colours, robes and armour, menus, words and the rest, where the
  page played every server as the plain disc before. The patch comes from the server's
  own website (https), so a server whose site serves its patch files gives it; one that
  does not is played as before.
- The page keeps the patch between visits, so the next start fetches only what changed.

## 2026-10-26 · Community markers on the map
- The map shows places other players suggested and a GM accepted: a pin each, coloured by what it
  marks (a landmark, a camp, a quest's place, a merchant, a way to travel, a danger), its name
  beside it when you zoom in, and what it is when you point at it. X hides them with the other
  markers. The list comes from eqoaclassic.com whichever server you play on, and is kept for a
  start with no connection.
- Suggest one of your own: put your waypoint on the spot (a click on the map), or point at it, and
  press N (L3 on a controller, or the map's Suggest button). Type its name, then a note if you
  like; Enter sends it for a GM's approval, Escape sends nothing. The map says when it went.

## 2026-10-26 · Voice chat was only a test
- Voice chat was only a test, and it is out of the game and the page: the voice chat window (O)
  and the microphone badge beside the minimap, the /voice commands, Voice Chat, Voice Demo and
  Voice Volume in Options > Extended > Sound, and the push-to-talk keys (V and N) on the Controls
  page.
- The game asks nothing of your microphone any more. Your other options and keys are kept as
  they were.

## 2026-10-26 · A controller that turns up mid-game
- On Windows the game no longer stops when a controller turns up while it runs (Steam can make
  one as a window comes to the front, and two pads made it likelier): until Windows has finished
  connecting it, the game passes over what it sends, and reads it from then on.

## 2026-10-26 · New swings at once, Extended's menu
- A level reached while you play counts for your swings at once: at 20 and at 35, where a round
  gains hits, your character swings the new round straight away instead of after you log out and
  in again.
- Options > Extended's menu has room for all eight of its parts: Quests no longer sits on top
  of Select and Back.
- A problem or crash report says which version you are on and what the game found when it last
  looked for a new one, so a game that stops updating itself tells us why; a crash report also
  carries only that run's own details.

## 2026-10-26 · A voice chat window
- Press O (or type /voice in the chat) for the voice chat window: turn voice chat on or off and
  pick Push to Talk or Open Mic, see whether you are connected and how loud your microphone is,
  and which keys talk (V to your group, N to your room; change them on the Controls page).
- It lists your group and your room with a light by each person who is talking. Turn anyone up or
  down (0 to 200%) or mute them.
- Join a room from the lobby (a locked one asks for its password), leave the one you are in, or
  join a room by typing its name: that is also how you make one, with a password if you like, and
  unlisted if only people who know its name should find it.
- While voice chat is on, a small microphone sits left of the minimap: grey while you are quiet,
  green while you are heard. Click it to open the window.
- Works with the keyboard, a controller (✕ to choose, △ to close, L1 and R1 to jump between
  parts) and the mouse or touch screen.

## 2026-10-26 · Voice chat
- Talk to your group by voice: Options > Extended > Sound > Voice Chat, Push to Talk
  (hold V) or Open Mic. It is off until you turn it on, and nothing is asked of your
  microphone before then. Voice Volume sets how loud the voices are, up to twice.
- A lobby of voice rooms anyone can make: `/voice join <room>` joins one, or makes it;
  add a password to lock it (`/voice join <room> <password>`: the password never leaves
  your computer). `/voice unlisted <room>` makes one only those who know its name can
  find. `/voice rooms` lists them, `/voice who` says who is in yours, `/voice leave`
  leaves it. Hold N to talk to your room (Open Mic talks to both).
- A speaking mark lights on each groupmate's bar while they talk; the room's speakers
  show beside your own frame. Click a mark to mute someone, again to hear them.
- The voices go through the server, never from player to player, so nobody sees your
  address. The keys are on the Controls page, to move as you like.
- On a server without voice (the reference server), Voice Demo (same page) uses eqoaclassic's
  voice server instead: a demo, open to anyone who knows your group's names or your
  room's name.
- In the game itself (not the page) there is no echo cancelling yet: wear headphones
  for Open Mic.

## 2026-10-26 · Sound at 60 frames a second
- At Frame Rate 60 (or the display's) a busy moment lost sound commands: a sound could
  start at full volume however far away it was, or not start at all, and an ambient
  track that should have stopped could go on playing over the sounds after it. In a
  40-second test in the rain with a bard's songs, the last build lost 698 of them at
  60 frames a second; this one lost a handful, as the PS2's own 30 a second does.
- The few a very busy moment still has no room for (the PS2 loses those too) now go a
  frame later instead of never: a sound's volume, pan and pitch, and a track's stop.
- If the sound turns crunchy again, press F3 while it is: the report now says which
  kinds of sound commands were lost, and the log says when a voice played on with
  nothing left to stop it.

## 2026-10-26 · Quest markers and the tracker on the reference server too
- On a server that sends no quest markers or tracker of its own (the reference server), the game now
  makes its own from a guide built in: the quests of levels 1 to 20 of every home city's
  classes. A "!" at the NPC with your next quest, a "?" at whoever your quest wants next or
  where its creatures are, and the tracker under the minimap.
- It reads your quest journal to know where you are, so it can be wrong: a quest it does not
  know shows as the journal says it, and everything it made says "(guide)".
- Items are counted from your bags and what you wear ("Slashed Pawn Belt: 1/2"); kills only as
  the game saw you or your pet make them, so they say "(seen)".
- It remembers the quests it saw you finish on this computer. On our own server nothing changes:
  the server's markers and tracker are used.
- A quest name or goal too long for the tracker now goes onto a second line.

## 2026-10-26 · The map shows where your pointer is
- Under the map's title, the place under the mouse pointer, as the game counts
  it: "x 24611, z 15502" (on a controller, the place under the middle cross once
  you pan the map off yourself). Thanks for the idea.

## 2026-10-26 · Two windows, one PlayStation controller
- With two windows of the game on one PlayStation controller (Windows), a press
  made while a window is busy coming to the front is no longer lost: the game
  now keeps every report the controller sends until it can read them, as it
  already does for the keyboard. Before, the second window could ignore the
  controller for up to half a second as it came to the front.
- A problem report from one window now also carries the other windows' last
  lines on coming to the front and on their controllers, so a delay in one
  window shows up whichever window you press F3 in.

## 2026-10-26 · A quest tracker
- Under the minimap, the quests you are on and what each one wants next, counted as you go:
  "Bat Eye: 1/3", "Orc Pawn: 2/3", "Speak with Kellina". A goal you have all of turns grey.
  On a server that sends it (ours does; the reference server sends none).
- It has no box behind it, so the world shows through; when there is not room for all your
  quests it shows the first ones and how many more there are.
- Click it to open your quest journal. Turn it off under Options > Extended > Quests >
  Quest Tracker.

## 2026-10-26 · Quest markers on the map
- The map shows where your quests are, on a server that sends them (ours does;
  the reference server sends none): a gold "!" at each NPC with a quest you can take now,
  for your class, race and level, and a "?" where a quest you are on needs
  you: the NPC to see next, or the nearest places of the creatures to hunt.
- Point at a mark (or tap it, or pan the map's cross onto it with a
  controller) to see its quests: their names and levels, how the offer starts
  or what the step asks, and the rewards or what you still need. Click it, or
  tap it again, to put your waypoint on it.
- The marks sit over the XP camps and coaches, and are on the minimap too, on
  its edge while farther than it shows (point at one for its quests). J on the
  map (R3 on a pad, or the map's Quests button) hides or shows them, and so
  does Options > Extended > Quests > Quest Markers.

## 2026-10-26 · A minimap
- A minimap in the top right, under the name plate of the menus beside it: the map's own
  picture of the land round you, north up, with you as the arrow in the middle, your group in
  their colours, the creatures and players near you as dots in their names' colours, your
  target ringed and your waypoint (on its edge while it is farther than it shows).
- The map's XP camps and coaches are on it too, as the map marks them; point at one with
  the mouse for its card. Map Markers (X on the map) hides them here as well.
- Click or tap it to open the map; the mouse wheel over it zooms it in and out. It goes
  away with the rest of the HUD under Hide UI (H) and while a window is open.
- Turn it off under Options > Extended > UI > Minimap. Loading Screens moved from UI to the
  Video page to make room.

## 2026-10-26 · XP camps, coaches, routes and towns on the map
- The map (M) marks the popular XP camps with a red XP badge and every coach with the
  horseshoe the stables wear (the one on Freeport's stable sign, read from your own disc).
  Point at one, with the mouse, a tap, or the pad's middle cross once the map is panned,
  for its card: a camp's levels, the guide's note, the rare creatures near it and notable
  drops; a coach's town, its coachman and the towns it runs to.
- Click a marker, or tap it a second time, to put your waypoint on it.
- The coach routes are dashed lines between the towns they join; the coach you point at
  has its own drawn bright.
- The towns' names are on the map too, blue for good, red for evil, cream for neutral,
  the bigger town's first where they crowd, smaller as you zoom out.
- X (○ on a pad) hides or shows the markers and routes, and so does Options > Extended >
  World > Map Markers; T (Select) the town names. The camps, routes and towns are from
  EQOA-Data's map guide.

## 2026-10-26 · Lightning you can see
- Lightning spells shoot their bolts in the world now: a wizard's Static Bolt, Shocking
  Strike, Lightning Blast, Thunderbolt and the rest, and every other spell whose visual
  has lightning, yours and other players' and creatures', whoever they hit. The bolts
  were worked out all along but drawn where nothing is; the spell preview always showed
  them.
- Weapons leave their swing trails in the world now too, hidden the same way until now.

## 2026-10-26 · Target of Target above the target
- Target of Target (Options > Extended > UI) now sits just above the target's bar, with the
  health and power of whoever your target is targeting under it, as a group member's are:
  beside the target it went behind the chat box once the chat held a few lines.

## 2026-10-26 · One visual for several spells
- On the Help match spell visuals page, tick the spells that share a visual (a spell
  line's ranks often do), pick the visual once, and send: it goes for every ticked spell.
  Tick all ticks every spell your filters show (search "pact" and tick them all at
  once); Clear ticks starts over; with nothing ticked the page works as before.

## 2026-10-26 · An icon of its own
- The game has an icon of its own now: a disc, on the program and its window. Once it
  has read your disc image it shows the game's own memory card icon instead, the head a
  PlayStation 2 showed for the EQOA save (drawn from your disc and kept for the next
  start). The page has the disc as its icon too.

## 2026-10-26 · Masteries, epics and master-class spells to match
- The Help match spell visuals page now lists the class masteries, the level 60 epics and
  the master classes' spells too, each tagged as such; search "epic", "mastery" or a master
  class's name (Lich, Sorcerer...) to find them.

## 2026-10-26 · An even pulse at 30 frames a second, and the spell list shrinks as visuals are set
- With Frame Rate set to 30, the pointer beside a list's selection (the who list, the
  menus) pulses evenly again, and the HUD no longer skips a beat every few seconds: the
  cap now runs at exactly the game's own 30 frames a second.
- On the Help match spell visuals page, a spell leaves the list once GMs have set its
  visual, so what is left is what still needs a match.

## 2026-10-26 · Help match spell visuals
- A new page, eqoaclassic.com/spellfx (linked under the game's page as "Help match spell
  visuals"): pick a spell (filter by class), try the visuals off your own disc in a
  preview, and send the one that spell really had, with your name and a note if you like.
  No sign-in; GMs compare everyone's picks and set the right one. Your disc image stays
  on your computer.

## 2026-10-26 · The browser remembers your disc images properly
- In a browser, "Remember my disc images" now also keeps a disc you chose before
  ticking it: ticking it opens the picker so you choose the disc once more, and that one
  is kept. On your next visit, press Start and allow the browser to read it when it asks,
  and the game starts with your remembered disc.

## 2026-10-26 · A waypoint of your own on the map
- The map has a waypoint of your own: click or tap a spot on the map (M) to put a
  magenta marker there, and click it again to take it away. With a controller, pan the
  map and press □ to put it at the middle (Q on the keyboard does the same).
- The compass shows it as a magenta dot on its rim pointing the way to go, however far
  it is, and it goes away when you get there. It is kept for each world, and nobody
  else sees it.

## 2026-10-26 · Sound that stays clean, the training dummies' string, and remembered discs
- Sound no longer turns crunchy after a busy fight: with many spells sounding at once, a
  sound that was loading at that moment could be stored with part of it missing and play
  garbled for the rest of the session (a PS2 does the same), and a sound's stop could be
  lost and leave it looping. If a crunch ever comes back, press F3 while it lasts: the
  report now says whether any sound is stored wrong and whether your computer's sound
  output fell behind.
- The training dummies, and a few other tree-shaped creatures, no longer trail a thin
  string from their hand down to the ground: this client drew the last points of their
  hands at their feet.
- In a browser: tick "Remember my disc images in this browser" (Chrome, Edge and other
  Chromium-based browsers) and pick your discs once; next time they're put back for you,
  or offered on a button when the browser wants to ask first. The images stay on your
  computer.

## 2026-10-25 · Mana bars, rumble for PlayStation controllers, and multiboxing fixes
- Mana bars: on a server that sends them (eqoaclassic does), each group member,
  your target and your target's target show a power bar under their health.
  Options > Extended > UI > Mana Bars turns them off. The reference server doesn't send
  anyone's power, so you won't see them there.
- Target of Target now shows its health and power beside its name.
- PS4 and PS5 controllers rumble on Windows now, as on a PlayStation 2: when you
  cast a spell and when one hits you (melee never rumbled in EQOA). Options >
  Vibration turns it off.
- On a Mac, PS4 and PS5 controllers plugged in by USB rumble too. Over Bluetooth
  they don't yet.
- On Windows a PS4 controller's light no longer goes dark while the game runs.
- A short rumble is no longer lost when the game is slow for a moment, like when
  the world loads.
- Run `eqoa rumble` from a terminal to check that a controller rumbles.
- Multiboxing: a window on Controller Focus Auto no longer takes the controller
  while another window on Window is in front, so one press reaches one window.
  With Capture Controller on, a window on a Pad does the same.
- Problem reports say more when a window comes to the front: how long it had
  stopped drawing, any controller press it held back and why, and a PlayStation
  controller that stopped answering.
- In a browser, a problem report now says how the game's connection to the
  server stands, so a connection that went quiet shows in the report.

## 2026-10-25 · Clean sound in long fights, loading screens on long trips, and Klik'Anon
- Sounds no longer turn crunchy or garbled after a lot of fighting and spells. A
  sound let go while it was still loading could leave the next one made in its place
  playing the wrong noise until you restarted the game, on a PlayStation 2 too.
- A creature's own looping sound now stops when it leaves or changes.
- Return Home, coaches and other long trips now show the game's loading screen for
  about a second instead of jumping you to the new place in a blink. Options >
  Extended > UI > Loading Screens: Longer, the default, or Instant to have it gone
  as soon as the place is in.
- Klik'Anon is spelled as players know it, in the place names and on the gnomes'
  page.
- If the game closes itself while starting on your graphics card, the next start
  tries the card's other way of drawing (DirectX 12 on Windows, OpenGL on Linux) and
  keeps it once it works. Each step of the start is in the log, so a report says
  where it stopped.
- In a browser, the game keeps playing while its tab is hidden behind another one,
  so you stay logged in. Before, it stopped the moment the tab was hidden and the
  server let you go after about 8 minutes. A tab the browser puts to sleep (a laptop
  asleep) still stops.
- Problem reports now say how many sounds the game holds and how much of its sound
  memory they use.

## 2026-10-25 · Turning with the mouse keeps you running
- Turning around with the mouse while you run now keeps you running the new way at
  once. Before, a quick half turn made your character skid to a stop, stand, walk
  and only then run again. Sticks and keys turn as before.

## 2026-10-25 · Back into Sanctuary at login, the camera at a wall, and quick presses
- Logging in where you logged out in another world takes you back there: a vampire
  who logged out in Sanctuary came back to an empty hillside in Tunaria. The game
  now loads the world the server names, as a PlayStation 2 does.
- When a wall, a tree or a hill comes between you and the camera, the camera now
  comes in only as far as it has to, stopping just in front of it instead of right
  behind your head, and goes back out to the distance you chose as the way clears,
  following it out as you move. Within a few steps of you it still does what the
  game does.
- A controller button tapped quickly, or pressed just as a game window comes to the
  front, is no longer missed: the game read the controller once a frame and lost a
  press that came and went in between. Xbox controllers on Windows are still read
  once a frame.
- Options > Extended > Characters: NPC/PC View Distance is now NPC/PC Distance, and
  its number no longer runs into its name.
- Problem reports now say how each player near you is moving (what they are doing,
  how fast, and how long since the server last placed them), and, when a game
  window came to the front, which keys were still held and when your first press
  arrived.

## 2026-10-25 · Grass, shrubs and stones on the ground, and a World options page
- The ground now grows the plants the game puts on it: tufts of grass, shrubs, cacti
  and stones round you wherever the game has them, such as the dunes round Freeport,
  fading out a few steps away, as on a PlayStation 2. They had never been drawn.
- Options > Extended has a new World page: Fog, Mipmaps, Flora, Environment and Art.
  Flora turns the plants off. Environment turns off the ground fog, dust, falling
  leaves, light shafts and flocks of birds. Both are on by default. Fog and Mipmaps
  moved here from Video, and Art from Characters.

## 2026-10-25 · Textures in the distance as the PlayStation 2 draws them
- Ground, walls, trees and everything else far off now use their textures' smaller
  versions, blended by distance, as the PlayStation 2 draws them: the shimmering
  ripples on distant sand and the crawling edges of far-off palm leaves are gone.
  Up close nothing changes.
- Options > Extended > Video > Mipmaps turns this off, if you like the sharper look;
  it is on by default. Art (Frontiers' or the 2002 disc's) moved to the Characters
  page to make room.

## 2026-10-25 · A window holds you in place, and the left mouse button steers on the move
- When an NPC talks to you, or any window is up (a question, a corpse, a merchant,
  the bank, the trainer, the spell book...), you stand still and the camera stays
  where it is until you close it, as on a PlayStation 2. With autorun on, the run
  waits and goes on once the window is closed. The chat line, a tell, the quick
  chat and the chat box's history still let you move.
- While you move (the keys, a stick or autorun), holding the left mouse button now
  steers you as the right button does: you turn to where the camera looks and run
  that way. Standing still, it still looks round you without turning you.

## 2026-10-25 · Vampires can go to Sanctuary on the reference server
- On the reference server, a vampire's Sanctuary no longer answers "You can't go to Sanctuary
  (memcard patch 0 outdated)". The game now tells the reference server it plays with
  the reference server's own patch, as a PlayStation 2 with that patch does.
- What it sends with that is what the patch sends: no network adapter's address,
  an id the game makes once and keeps in that server's folder, and, with each
  ability you use, when you pressed its button and how long you held it the time
  before.
- Other servers are unchanged.

## 2026-10-25 · Names over heads in a crowd
- Options > Extended > Characters > Overlapping Names: Show puts a name over every
  character within Name Distance, even in a crowd, the nearest on top. Hide, the
  default, is the game's own rule: in a crowd, a name that would overlap a nearer
  one is not drawn.
- Names over heads no longer flicker against a head, hat or helm. Where a name sits
  is the game's own: with the 2002 art (F9) that is right on top of the head, as on
  the 2002 disc.

## 2026-10-25 · Pick where the sound plays, and full screen from the options
- In the downloaded game, Options > Extended > Sound > Output Device: play the
  game's sound on the speakers or headphones you pick. Left on Default, it now
  follows your computer's default output when you change it there; before, it
  stayed on the device that was the default when the game started. The Sound page
  shows where the sound is playing.
- In the downloaded game, Options > Extended > Video > Display: switch between a
  window and full screen. Alt+Enter does it too, as F11 already did (in a browser,
  F11 is the browser's own full screen).
- Text (Sharp or Smooth) has moved to Options > Extended > UI.

## 2026-10-25 · Damage numbers, and targets with no body
- Damage and healing numbers stay over their creature while it runs, instead of
  shaking at high frame rates.
- Creatures with no body of their own, like the Ice Statue in Geyvax Cave, can be
  targeted with R1 (or the mouse), as on a PS2, and show their target rings.

## 2026-10-25 · Coaches and ports no longer disconnect you on the reference server
- A coach or a harbor to another world, a port, or Return Home no longer
  disconnects you on the reference server with "This character has been modified by a
  customer service representative". While the new place loaded, the game went on
  telling the server it stood where it had left; it now tells the server it has
  arrived only once it stands at the new place, as a PS2 does.

## 2026-10-25 · Options > Extended sorted into pages
- Options > Extended now opens a short list: Video, UI, Controller, Camera,
  Characters and Sound. Each opens a page with just its own settings, so none of
  them scrolls any more.
- Triangle (or Escape) goes back one step: from a page to the list, from the list
  to the Options menu. Every setting keeps its value and works as before.

## 2026-10-25 · Level of Detail at any zoom, and names when zoomed out
- Level of Detail Off now keeps every character at full detail however far you zoom
  the camera out. Zoomed out, your own character's fingers, toes and face used to
  stop moving.
- With Level of Detail On, characters move as the PS2 shows them from its own camera,
  NPCs and players alike, however far you zoom out.
- Names over heads stay when you zoom out. Pulled back past the PS2's camera
  distance, the names around you used to disappear, and at the farthest zoom none
  showed at all.
- Names get smaller as you zoom out, down to half size at the farthest, so they no
  longer cover the characters; zoomed in they are the size they always were.
- Options > Extended > Characters > Name Distance: how far away names show, from the
  game's 22 up to 200.

## 2026-10-25 · Clearer text, and a Text setting
- Text is drawn evenly at every window size, names over heads too: before, at most
  sizes some letters came out a pixel thicker than others (the game's font is made
  for the PS2's small screen), which looked rough or blurry, worst in smaller
  windows.
- Options > Extended > Video > Text: Sharp (crisp, the default) or Smooth (softened,
  the way the PS2's text looked on a TV).

## 2026-10-25 · Hide the UI, and Target of Target
- Press H to hide everything drawn over the world: the HUD, the chat, the names over
  heads, the damage numbers and your target's rings. Press H again to bring it back;
  any window that opens (the start menu, an NPC's words, a message, the map...)
  brings it back too. Options > Controls moves it to another key or puts it on a
  controller button.
- Options > Extended > UI > Target of Target (off unless you turn it on): beside your
  target's bar a second bar shows who your target is targeting. On eqoaclassic it
  shows for players and monsters alike; the reference server sends it for players only, so
  there it shows when you target a player (your tank, say), not a monster.
- Press F to target your target's target: the game's own Assist Target, the server
  telling the game whom to target. Clicking the Target of Target bar does the same.
  Options > Controls can move it.

## 2026-10-25 · Shouts stay off, and Update Notices
- Ignore Shouts (in the quick chat) now stays on until you pick Restore Shouts, even
  after you log out and back in: the game remembers it, tells the server again each
  time you enter the world, and hides any shouts that still come through. Your own
  shouts still show when you shout.
- Options > Extended > UI > Update Notices: turn it off and the game never stops you
  mid-play to ask about restarting for a new version; the new version simply starts
  the next time you start the game. In a browser it hides the Reload notice the same
  way.

## 2026-10-25 · Every hit of a double or quad attack is heard
- Each hit of a double or quad attack makes its sound, yours and everyone's, as on a
  PS2: before, only the first hit of each round was heard.

## 2026-10-25 · PlayStation controllers on Bluetooth, two windows' controllers, the Steam Deck
- On Windows a DualSense (PS5 controller) on Bluetooth works again: the d-pad no
  longer holds up by itself, triangle is triangle (it opened the quick chat, as L2
  does) and the shoulder buttons do what they say. If anything is still wrong with
  yours, press F3: a report now shows exactly what the controller sends.
- With two or more game windows open, entering the world no longer counts one window
  too many for a moment, which could hand a controller to the wrong window.
- A game window you close lets go of its controller at once, so the window you open
  next gets it, even when the closed one is slow to finish shutting down.
- Steam Deck, Game Mode: when the game cannot find your disc image it now looks where
  a Deck keeps games (your Downloads, Desktop, Documents, Games or ROMs folder,
  EmuDeck's Emulation/roms/ps2, and the same on the SD card) and otherwise asks in a
  window Game Mode can show. Before, it asked in one Game Mode does not show, so the
  game could look stuck. A disc image on a USB drive is not there in Game Mode: keep it on
  the Deck or its SD card.
- The game can no longer freeze when whatever started it never reads what it
  writes out, as some launchers do.

## 2026-10-24 · The extra ability bars are back
- Options > Extended has Ability Bars again: 2 (the game's), 3 or 4. With 3
  or 4, the HUD has a third and a fourth ability bar, five abilities each,
  after the second bar when you switch bars, and the spell book's Memorize
  offers their slots too (ten at a time; moving past the tenth shows the
  next ten).
- They go with the weapon sets: on eqoaclassic, pressing right goes through
  your ability bars, then the items, then the weapon sets.
- The server keeps which ability is on which slot: eqoaclassic keeps the
  extra bars, the reference server keeps only the game's two. If the server does not
  take an ability onto bar 3 or 4, the chat says so in red.

## 2026-10-24 · SOE's final toolbars: weapon sets, two potions and two gems
- On a server that keeps weapon sets (eqoaclassic does), the HUD's menus are
  the ones the live game had at its end. Pressing right on the d-pad goes
  from your two ability bars to the items, then to a new fourth menu: four
  weapon sets of your own and "bare hands". Press X on a set to take its
  weapons up in one go; bare hands puts away everything in your hands.
- Making a set: in Items, pick a weapon on the Equipment tab (a sword, an
  axe, a bow, a staff, a fishing pole or a tool) and choose Prepare. If you
  are not holding it, you take it up first. Pick one of the four sets with up
  and down, press X and type a name (up to 15 letters). A set remembers both
  your hands as they are at that moment, so hold what you want in your off
  hand (a second weapon or a shield) before you prepare it.
- The item quick slots are the live game's too: two potions and two gems
  (stones, wands, costumes and other items you use), where the disc had one
  gem and a weapon.
- On other servers the menus stay as the disc has them.
- Options > Extended no longer has Ability Bars: the extra third and fourth
  ability bars are gone for now, and the spell book offers the game's ten
  slots again.

## 2026-10-24 · The weather after a port
- After a teleport, a coach ride or coming back to life, the sky now turns
  at once to the sky of where you arrive, as on a PlayStation 2, instead of
  fading over half a minute. A change of weather the server sent meanwhile
  waited behind that fade, so a character who travelled a lot could stay a
  change or more behind one who stood still: two windows side by side could
  show different weather.
- A problem report (F3) now says what weather each window shows, so two
  windows' reports can be compared.

## 2026-10-24 · Each window opens where you left it, and VSync
- Each game window now opens as you last had it: its size, where it was on
  your desktop, its monitor, and maximized or full screen (F11). With several
  windows open, each keeps its own. A window closed while minimized opens as
  it was before.
- No more screen tearing: the game now waits for your display's refresh
  before it shows a frame. Options > Extended > VSync (its last row) turns
  that off for the least delay, tearing allowed, still no faster than your
  display.

## 2026-10-24 · Controllers: the map on a button, PlayStation pads behind other windows
- Options > Controls: a controller's button can now be put on any of the
  keyboard's own rows: the map, its zoom, targets 1 to 6, the group keys, F9's
  art and the rest. That button then does what the key does (R3 on the map:
  R3 opens and closes the map) instead of what it did in the game, and the
  page says which row lost it. Defaults puts it all back.
- On Windows a DualShock 4 or a DualSense now works in a game window that is
  not in front, as an Xbox controller already did: with two windows open,
  each can have its own controller, PlayStation or Xbox. Over USB, Bluetooth
  or the DualShock 4's wireless adapter. Before, Windows gave a PlayStation
  controller only to the window in front. On Linux and on a Mac every window
  already read every controller.
- A problem report (F3) now lists the controllers connected, how each is read
  and which game window reads it.

## 2026-10-24 · The reference server: stacks at auction, guilds of 255
- On the reference server, gems, crafting materials and anything else that stacks can
  now be put up for auction from the bank, as the reference server's own patch lets a
  PlayStation 2 do. The original game refuses anything that stacks.
- On the reference server a guild can invite members until it has 255, as its patch
  allows; the original game stops at 128.

## 2026-10-24 · Fixes from your reports
- Holding Tab (or `) to aim and switching to another window no longer leaves
  the aim stuck when you come back: whatever you held as the window lost the
  keyboard is let go. The same for C's chat history, Q's target window and
  Space's attack.
- Pressing Escape while aiming, or while holding C for the chat history, no
  longer closes the game.
- The spell book's right column has its ten plates again, one behind each
  memorized ability's name, as on a PlayStation 2; the tell, mail and
  help-request forms show the boxes their fields are typed into, and a trade
  the boxes of its tunar.
- No more dark line in the start menu's title plate (beside "Group", among
  others) at some window sizes.
- The sky no longer jumps while it changes (rain coming or going, or another
  region's sky): the new sky fades in with the same drift as the old one.
- With NPC/PC View Distance raised, creatures and players far off in the fog
  move as smoothly as the ones near you.
- With the camera tilted down to your head's height or lower (the mouse's
  tilt), a slope or a wall behind you no longer swings the camera round, and
  your run with it: the camera comes in close behind you instead.
- A long teleport within the same world no longer leaves you under the
  ground when the place it sends you to is a little below the floor.
- Changing form back and forth (Mouse Form, Remove Illusion, any illusion)
  no longer takes a little more memory each time.
- A game that ended because no disc image was chosen is no longer offered as
  a crash at the next start.

## 2026-10-24 · A window you cannot see no longer fills the memory
- A game window that cannot be seen (behind another window, on another
  full-screen space, minimized) now keeps playing at the game's own 30 frames a
  second, using almost no processor, and no longer takes more memory every
  frame. On a Mac, two windows one behind the other could fill the memory until
  the computer froze.

## 2026-10-24 · Players, NPCs and signposts are solid
- You no longer walk through other players, NPCs or signposts: you stop at
  them, or slide round them when you are not heading straight at them, as on a
  PS2. Corpses still let you through, and so do players on your ignore list.

## 2026-10-24 · The model viewer turns at once
- In View offline, F9's 2002 model now shows as soon as the disc is read,
  not only at the next key pressed.

## 2026-10-24 · The model viewer follows F9
- In the page's View offline (and `eqoa view`), F9 now turns the model shown to
  the 2002 disc's and back; before, it read the disc but kept showing
  Frontiers' model.

## 2026-10-24 · The 2002 art: F9
- If you have the original EverQuest Online Adventures disc of 2002 (the USA
  one, SLUS-20470) as an image beside your Frontiers one, press F9 and the game
  is drawn as it looked before Frontiers: every race's body, face and hair, the
  armour, helms and robes, the creatures that game had, the windows' blue
  stone, the item icons, the spell effects and the sky. F9 again brings
  Frontiers back, at once, wherever you are.
- It works before the world too: the loading pictures, the legal screen, the
  title's painting and its music, Station's pages, the server list, character
  select and creation.
- Tunaria comes from that disc as well, with its own lighting and props, and
  keeps Frontiers' fog, dust, falling leaves, birds and ambient sounds.
  Frontiers' other worlds, and the creatures and icons Frontiers added, stay as
  they are.
- The first time, press F9 at the title or at character select: it asks for
  the disc image and remembers it, and the game remembers which art you chose.
  Options > Extended > Art does the same as F9, for a controller, and F9 can
  be moved on the Controls page.
- Without that disc nothing changes and the game plays as before. F9 in the
  world then only says, in the chat, where to choose the disc.
- Only the pictures change: the game, its words and its rules are Frontiers',
  on any server.
- In the browser: pick the 2002 disc as the page's second image, or press F9 in
  the game and pick it then.

## 2026-10-24 · Arrows fly
- A shot with a bow or a crossbow now shows its arrow or bolt flying from the
  hand to the target in a slight arc, as on a PlayStation 2, and a thrown
  weapon flies itself. Before, nothing left the hand.
- Your own shots show it, and so do other players' and creatures' when the
  server shows you their shots. As on the console, nothing is seen to fly
  when the archer also holds something in the main hand.

## 2026-10-24 · Hold R1 to aim
- Holding R1 or L1 (Tab or ` on the keyboard) for a moment now does what it
  does on a PlayStation 2: the view moves into your character's eyes, a
  crosshair appears in the middle of the screen, and whoever is nearest the
  crosshair becomes your target. A quick press still just picks the next
  target, as before.
- While you hold it, the right stick looks around (I J K L on the keyboard,
  or drag with the mouse or a finger), and your character turns to follow
  your look. You stand still meanwhile, as on the console, but the quick
  menu's up, down and use still work: aim at someone and cast at them.
- Let go and the camera goes back to its usual place, with your character
  facing where you looked. Opening the chat line ends it too.

## 2026-10-24 · More NPCs and players in view, and farther
- Options > Extended has two new rows. NPC/PC Display, a slider from 24 (the
  game's) up to 204, is how many NPCs and players, you among them, the game
  keeps in view at once: the game always showed only the nearest 24, so in a
  crowded town the rest were missing. NPC/PC View Distance, a slider from 100
  (the game's) up to 1000, is how far away they are drawn: the game stops
  drawing a player race's body (most townsfolk) 100 away.
- Who is in view is the server's choice, so NPC/PC Display works only on a
  server that offers more: eqoaclassic does, up to 204 within 1000. The reference server
  and eqoa.live keep the game's 24. The view distance draws whatever the
  server sends that far on any server. In the world, with either row chosen,
  the line at the bottom of the page says what this server gives you.
- Both raise what there is to draw: on a slower computer, or in a browser,
  lower numbers keep the game smoother. Characters farther away than the game
  would draw them move their arms and legs a little less often, which you
  will not see at that distance.

## 2026-10-24 · The sound comes back by itself
- If the sound device goes away while the game runs (headphones unplugged, the
  computer put to sleep and woken, the system's sound restarted), the game now
  finds the device that takes its place and the sound comes back by itself,
  where the game is. Before, the sound stayed off until you restarted the game.
- A game started with no sound device at all starts its sound once one is
  plugged in.

## 2026-10-24 · The game starts again after the computer sleeps
- If the computer sleeps while the game runs, the graphics card can lose
  everything the game showed on it (on Windows especially). The game used to
  stop with a crash when it next drew something. Now its window closes and
  the game starts again by itself, at its start screens, so you can log back
  in. The same happens if a graphics driver resets.
- If that happens again within half a minute of a start, the game stops
  instead of starting over and over, and offers a crash report the next time.

## 2026-10-24 · More ability bars; crash reports say when the game stopped
- Options > Extended has a new row, Ability Bars: 2 (the game's), 3 or 4. With
  3 or 4, the HUD has a third and a fourth ability bar, five abilities each,
  after the second bar when you switch bars (left and right, or a click on the
  bar's title). The spell book's Memorize offers their slots too: its list of
  slots shows ten at a time, and moving past the tenth shows the next ten.
- The server keeps which ability is on which slot, so the extra bars work
  only on a server that keeps them: eqoaclassic does, the reference server keeps only
  the game's two bars. If the server does not take an ability onto bar 3 or
  4, the chat says so in red.
- When the game offers a crash report as it starts, it now says how long ago
  the game stopped ("The game stopped 11 hours ago"), and says so when that
  was in an earlier version. Before, it said "last time" and showed the hour,
  in UTC, that the stopped game had been started.
- A crash report waits until you send it or delete it (Not now keeps it), so
  one offered right after you restart for an update can be from hours before.

## 2026-10-23 · The Who list as the reference server sorts it
- On the reference server, the Who list sorts the way the reference server's patch does. L1 and R1
  (or left and right) change the column, and arrows mark the column it is
  sorted by. The highlight stays at its place in the list instead of
  jumping to follow the player.

## 2026-10-23 · The reference server's player search, tall windows, a touch screen crash
- On the reference server, the Group menu's Search opens the reference server's own search window.
  It starts on levels around your own (45 to 60 at level 60), not every
  level. Change the race, the class or the levels, then pick Search.
- In the search window, pick a player to see where they are and their group.
  ✕ sends them a tell and □ invites them. L1 and R1, or a click on a column's
  heading, sort the list.
- In a window taller than it is wide (two game windows side by side, for
  example), the compass, gauges, buffs and quick menus stay at the top of the
  window, and the target, the F3 button and the chat stay at its bottom.
  Before, they drifted toward the middle.
- In such a window you see the world as wide as on a PS2, with more of it
  above and below, instead of zoomed in. The start menu shows your whole
  character again.
- With a touch screen, the game no longer stops when you come back into the
  world after logging out, being disconnected or restarting for an update.
- In the browser, the mouse look being refused for a moment (right after
  Escape let go of it) no longer pops up as a problem with the page.

## 2026-10-23 · Outmatched, background sound, a Mac Settings item
- Attacking something far beyond you gets the game's red "You are outmatched.
  Attacking again is not advised." and your attack stops, as on a PS2. Before,
  nothing happened and the attack stayed on.
- Options > Extended has Sound in Background: turn it Off and a game window
  that isn't in front goes quiet. It's one setting for all your windows, and
  the sound picks up again when you switch back.
- On a Mac, Settings… (⌘,) in the app menu opens the game's Options.
- With Delete Character highlighted on Character Selection, the dark panel
  fills the character view's frame exactly, in any window size, with nothing
  of the room showing at its side.
- On Character Selection and character creation, a character without a weapon
  moves from the start, with its first idle fidget as on a PS2, instead of
  standing still for five seconds.
- A problem report says what the game's sound is playing and at which volumes.

## 2026-10-23 · Sounds no longer stack
- Sounds no longer play several times on top of each other (spell casts, the
  hits of a double or quad attack). The change that gave each hit of a quad
  attack its own sound is taken back until it plays as on a PS2: for now only
  a quad attack's first hit makes the sound, as before.

## 2026-10-23 · Server updates and patches, the game's camera and fog
- Play checks your server for updates first, as on a PS2: the Update window
  shows the progress, the server's update messages open when something
  changed, and Play at Done goes on to the login. Each server's update files
  are kept in that server's own folder, so switching servers never mixes
  them. If a server's update service doesn't answer, the game plays with the
  files that server sent last time and says so.
- On a server that sends its own patch, such as the reference server, the game plays as
  that patch makes it: its 30 armour colours, armour set 9 with its helm,
  robes 4 and 5, coloured damage numbers, the auction search up to level 60,
  and Search, Register and Unregister in the Group menu.
- The world is seen through the game's own camera, as on a PS2: you see more of
  it, and the start menu's picture of your character shows all of it, head
  included.
- The game's fog: the world ends where the fog does, so far hills, trees and
  buildings fade into the sky instead of standing out as pale shapes. Options
  > Extended has a Fog slider (the game's in the middle, off at the left,
  thicker to the right); the Extended page now scrolls a row.
- The time of day follows the server's clock, so your sky, light and fog match
  everyone else's. Before, every game started at ten in the morning.
- The start menu, its windows and the merchant's window end at their bottom
  frame: the green strip below it is gone and the world shows there.
- The Who list and the guild's roster are sorted by name; ○ (C on the
  keyboard) or a click on a column's heading sorts them by another column.
- In a browser the update check and a server's own patch aren't there yet: the
  page plays the original game as before.

## 2026-10-23 · Options per window, destroy asks, weapon swaps in step
- Each game window keeps its own options: turn the sound off in one and keep it
  in another. The first window keeps the options you already have, and a new
  window starts from them. Each window remembers its own saved account; the
  keys you set on the Controls page are shared by every window.
- Destroying an item always asks first ("Destroy item?"); before, only an
  equipped, prepared or NO TRADE item did, as on a PS2.
- Switch weapons in the middle of a fight, a bow to a sword say, and your swing
  stays in step with the damage numbers instead of drifting apart.
- Gaining a Class Mastery point opens the game's own box ("You have earned 1
  mastery point."), as on a PS2, instead of a line in the chat box.
- A dead creature's target bar no longer shows its face icon.
- With the merchant, the bank or a trade open, the world shows under the chat
  box and the target instead of a green strip.
- The problem report (F3) can leave the picture out: "Send the picture of the
  screen" under your name; Tab then Space, or a click.

## 2026-10-23 · Looting, auction Inspect, the spell book, creatures' own effects
- Looting works: the item you take goes into your inventory and off the corpse
  at once. Before, it stayed on the corpse until you logged in again, and
  taking it a second time said "item not found". A corpse that won't open now
  says why.
- In the auction search, Inspect on a lot shows its full description: damage,
  slot, hit points, who can use it, its stats and its text.
- The spell book looks like the start menu: the game's band across its top
  behind the level tabs, and its side frames running all the way up the screen.
- Creatures with effects of their own show them: the necromancer's Red
  Swarming Death is a swarm, and a Flesh Fiend has its flies.

## 2026-10-23 · What's new in the update question, every hit heard
- When a new version is ready, the game's question shows what's new in it: the
  update notes of every version since yours. Scroll them with the d-pad, a
  stick, the arrow keys, the mouse wheel or by dragging the list. In a browser,
  the new-version notice lists what's new too.
- Every hit of a double or quad attack makes its sound, not just the first,
  whoever is swinging.
- Training points the server gives you, such as the rehabilitator's refund,
  show at once with the game's "You have received more training points!", no
  logging in again needed.
- In Rathe, Odus and the other worlds, the start menu's Location names the
  place you're in, not one in Tunaria.
- The map's arrow for you is smaller, and it stays the same size whether you
  zoom in or out.
- Options > Extended has Screen Shake: turn it Off and spells never shake the
  view.
- Options > Extended has Capture Controller: turn it On and a controller that
  several of your windows share (the same Pad in each) moves only the window in
  front. Alt-Tab or click to switch windows; setting it in one window sets it
  in all of them. What the window reads is now said beside Back.

## 2026-10-23 · Auction lists, a restart notice, camera turn speed
- The auction search's Class, Race, Equip Type and Att. Type open their lists
  again: pick one with ✕ or a click and the search looks only for it. The
  search's rows are the game's black on parchment, the selected one blue.
- When a new version comes out while you're playing, the game tells you in its
  own message box and asks whether to restart now. It works on any server,
  the reference server included. Yes logs you out cleanly and starts the new version (sign
  in again); No keeps you playing, and it asks again in half an hour. The box
  starts on No and never comes up while you're typing, fighting or in a menu.
- In a browser, "Later" on the new-version notice asks again after half an hour.
- Options > Extended has a Camera Turn Speed slider: how fast the controller's
  stick and the keys turn the view, from half to three times the game's speed.
  The mouse is unchanged.
- The window's title is "EQOA 1", "EQOA 2" and so on by window, with your
  character's name once you're in the world, so several windows are easy to
  tell apart.
- Character Selection and character creation's race page have their left border
  in a wide window, as they do on the right.
- Spell effects no longer erase the names over people's heads. Names are drawn
  where the game draws them, so a spell's glow shines over them as on a PS2.
- Glowing weapons glow: the Sword of Virtue, the Nitefyre and Night's Point
  blades, and the bright staves, wands and totems.
- A creature that dies while walking falls down at once instead of walking on.
- Problem reports include what each nearby character is wearing, as the server
  sent it.

## 2026-10-23 · The merchant in 4:3 too
- In a wide window a merchant's buy and sell window is the game's 4:3 picture
  too, in the middle with the world on either side, its sides closed off with
  the frame's studded posts, as the start menu's are.
- The compass stays in view while you shop.

## 2026-10-23 · The start menu in 4:3 again
- In a wide window the start menu (Start, or Escape) is the game's 4:3 picture
  again, in the middle with the world on either side, instead of stretching out
  to the window's edges. So are the inventory and the spell book.
- Its sides are closed off with the frame's studded posts, where on a TV they
  ran off the screen.
- The compass stays in view at the window's left while the menu is open.
- The buddy list and the mail's windows show the world behind them too, as
  every other window of the start menu does: their green backdrop no longer
  fills the screen and covers the compass.

## 2026-10-23 · Logging in inside, Spirit of the Wolf, invisibility
- You log back in where you logged out: inside a house, a stall or a cave you
  come back inside it, not on its roof or on the ground above the cave. Coming
  back from the dead, and arriving in another world, stand you where the
  server says too.
- Speed spells work: Spirit of the Wolf makes you run faster, and a snare
  slows you, by what the server says, as on a PS2 (on the reference server a run is
  8.8 and 11.5 under Spirit of the Wolf). Before, you always ran at the same
  speed.
- Invisibility shows: an invisible character's body is not drawn, yours too;
  what it holds, its helm and its name stay, as on a PS2.

## 2026-10-23 · Report a problem, and crash reports
- F3, or **Report a bug** under the target's bar, opens a box over the game
  (the screens before the world too): say what went wrong and press Send. A
  picture of the screen goes with it, and what the game knew at the time. Your
  note and the picture appear on the report board
  (eqoaclassic.com/eqoa/reports/board), with your name if you give one (Tab);
  the rest goes to the developer only. Your account and password are never
  sent.
- When the game crashes, or has to be killed, it asks at the next start
  whether to send what it wrote about it: Send, Not now or Delete.
- The game keeps a log, `eqoa.log`, in its settings folder.
- In the browser the same: F3, Report a bug, and the crash report when the page
  stops.

## 2026-10-23 · The game updates itself
- As it starts, the game looks for a newer build. When there is one it
  downloads it (the loading screen shows how far it is), checks it, and starts
  it in its place, before the title: every fix reaches you without another
  download.
- This is the last build you download by hand. The game needs to be able to
  write to its own folder; if it cannot, it plays as it is.
- `EQOA_NO_UPDATE=1` plays a build as it is.

## 2026-10-23 · Follow, guild chat, assist
- Follow works: target someone in your group and choose Follow in the quick
  chat's commands, or type `/follow`. You turn to them and run after them,
  slow to a walk when you are close and stop beside them, a little faster than
  a plain run so you keep up. Pushing forward or back, attacking, or them
  leaving the group ends it; following again ends it too.
- The chat mode's Guild sends what you type to your guild. It always said you
  were not in a guild.
- Assist Target targets what your target is fighting, and Assist Leader what
  your group's leader has targeted (the server has to answer them:
  eqoaclassic does from today).

## 2026-10-22 · Update notes on the release page
- The release page lists what each build changed, newest first, so the notes of
  a build stay readable after the next one replaces it.

## 2026-10-22 · Several windows at once, each with its own controller
- With several windows of the game open (multiboxing), each reads its own
  controller: the first window the first controller, the second the next,
  whichever window is in front. A window alone reads every controller, as before.
- The Options window's Extended page has **Controller Focus**, kept for each
  window: Auto (as above), Window (every controller drives the window in front),
  Pad 1 to 4 (that controller; windows set to the same one are all driven by it)
  and Off. Under it, what the window reads now.
- A controller that drops out (its battery, a wireless reconnect) comes back to
  its own window when it is back within 15 seconds.
- Windows: Xbox controllers, and those Steam Input or DS4Windows present as one,
  reach a window behind another; other controllers reach only the window in
  front, as Windows gives them.
- Windows: no console window opens beside the game.

## 2026-10-22 · Summons and resurrections
- A summons or a resurrection a server offers (eqoa.live does) puts up its
  Yes/No box, and the answer goes back. It was ignored before.

## 2026-10-22 · Linux and macOS notes
- README.txt says what Linux needs (glibc 2.34 or newer: Ubuntu 22.04, Debian 12,
  Fedora 35 or later) and how macOS lets the unsigned program run (Privacy &
  Security's Open Anyway, or `xattr`).

## 2026-10-22 · Windows: the game runs
- On Windows the game showed a white window and closed before it drew anything.
  It runs now.

## 2026-10-22 · A swapped weapon shows
- A weapon put on, taken off or swapped shows in the hand at once, yours and
  everyone's; the old one stayed until the character left view.

## 2026-10-22 · The disc in a file dialog, the menus' sounds
- The first time, the game asks for your disc image in the desktop's own file
  dialog (any name, any folder) and keeps it for the next time.
- The menus' clicks and keys are heard, and the title's music plays.
- A player in a creature's form holds no weapons.
- The window draws at the display's rate (vsync).

## 2026-10-22 · A wide title screen
- The title screen and Station's pages fill a wide window.
- No black line at the stern of the title's ship.

## 2026-10-22 · The game from its boot
- The game starts as the PS2 does: the loading screens, the legal screen and the
  licence, then the title with Play, Network Setup and Options.
- Network Setup on the title takes the server's address and keeps it.
- Play brings Station's login screen (Save Account keeps the account and the
  password), the server's news, the server list, character select and character
  creation, then the world. Quit in the start menu goes back to the server list.
- In a browser the page asks only for the disc image; you sign in on Station's
  screen.

## 2026-10-22 · The program alone
- Beside each archive, the program can be downloaded on its own (on Linux and
  macOS, `chmod +x` it after the download).

## 2026-10-22 · The first build
- EverQuest Online Adventures: Frontiers for Linux, Windows and macOS, from your
  own disc image: the game as the PS2 plays it, in a wide window, at a frame rate
  free of the game's 30, with the mouse and the touch screen, the keyboard (WASD
  walks) and the options' Controls page, 1,000 lines of chat, the Extended options
  page and the map.
