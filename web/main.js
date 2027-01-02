// The page around the client (crates/eqoa/src/web): a gate that asks for the
// player's disc image, then the game on the canvas from its boot (web::boot:
// the loading screens, the licence and the title, Station's login screen, the
// server list, character select and creation, the world). Query parameters
// override the defaults: ?relay=ws://127.0.0.1:8790&server=203.0.113.10 for a
// local server. Notices and what goes wrong are notices.js's
// (window.eqoaNotices). gpuguard.js first: WebGPU's calls on a lost device
// give what the spec says, not Safari's InvalidStateError.
import './gpuguard.js';
// (drawing programs built while the game goes on)
import './warm.js';
import init, { boot, view, disc_id, disc_2002, update_notices, hidden_tick, field_up, field_text, chat_copy_text, chat_copied, field_cut, field_paste, field_letters, field_compose, field_caret, lose_device, gpu_threw, event_loop_stuck, event_loop_stuck_in, alloc_refused, alloc_refused_heap } from './eqoa.js';
import { canRemember, keptHandle, keepHandle, forgetHandle } from './discstore.js';

const $ = (id) => document.getElementById(id);
// the page's words in its language (index.html): what the page says is a
// function giving it, so that it can be said again when the language changes
const { T, put, game } = window.eqoaLang;
// two sentences, one after the other (Chinese puts no space between them)
const both = (first, then) => T('sentences', '{first} {then}', { first, then });
// The page's own listeners on the game's canvas, kept so that a fresh canvas
// put in its place gets them too: the client's fallback from WebGPU to WebGL2
// after a lost device that WebGPU could not make again (crates/eqoa/src/web,
// `fresh_canvas`; a canvas that has had a "webgpu" context gives no "webgl2"
// one). winit puts its own on the fresh one as it makes the window again.
const canvasHooks = [];
const onCanvas = (type, fn) => { canvasHooks.push([type, fn]); $('eqoa').addEventListener(type, fn); };
window.eqoaCanvasNew = (c) => { for (const [type, fn] of canvasHooks) c.addEventListener(type, fn); };
// the client's own graphics line ("graphics: <adapter> (<backend>)")
let clientGraphics = '';
// a software renderer's name, as WebGL's unmasked renderer, WebGPU's adapter
// info or the client's adapter names it: SwiftShader, Mesa's llvmpipe,
// softpipe and lavapipe, "Software Rasterizer"/"Software Renderer", and
// Windows' WARP, "Microsoft Basic Render Driver" (F3 20261027-003944: a
// steady 27 fps, never told why). gpustart.rs keeps the same list natively.
const SOFTWARE = /swiftshader|llvmpipe|softpipe|lavapipe|software|basic render driver/i;
let software = false; // the browser draws without the graphics card (noteSoftware)
let softwareTold = false; // its notice was raised (once a page)
// (`t`: the client's line, or a function giving the page's own)
const status = (t) => {
  if (typeof t === 'string' && t.startsWith('graphics: ')) {
    clientGraphics = t.slice(10);
    window.eqoaClientGraphics = clientGraphics; // a crash report's (notices.js)
    if (SOFTWARE.test(clientGraphics)) noteSoftware(/\(Gl\)$/.test(clientGraphics) ? 'WebGL2' : 'WebGPU');
  }
  // in the world the status line keeps saying it
  const line = () => (typeof t === 'function' ? t() : game(t));
  const slow = software && t && document.body.classList.contains('playing');
  put($('status'), slow ? () => T('status.software', '{line} · drawn without the graphics card', { line: line() }) : t && line);
};
window.eqoaStatus = status;
// notices.js's, when it loaded (it is a module of its own, before this one)
const notices = window.eqoaNotices || null;
const problem = (key, text) => (notices ? notices.problem(key, text) : console.warn(text()));

// ---- sound: an AudioContext at 48 kHz, made on the click that starts a
// session (a page may only start sound from its user's gesture), playing
// through an AudioWorklet (sound.js) what the client mixes on its own thread
// a little ahead of this context's clock (crates/eqoa/src/audio.rs, `feed`).

let audio = null;

function startAudio() {
  if (audio) {
    if (audio.ctx.state !== 'running') audio.ctx.resume().catch(() => {});
    return;
  }
  let ctx;
  try {
    ctx = new AudioContext({ sampleRate: 48000, latencyHint: 'interactive' });
  } catch {
    try {
      ctx = new AudioContext(); // the device's rate: the worklet resamples
    } catch {
      return;
    }
  }
  audio = { ctx, node: null, stats: {} };
  ctx.audioWorklet.addModule(new URL('sound.js', import.meta.url)).then(() => {
    const node = new AudioWorkletNode(ctx, 'eqoa-out', { numberOfInputs: 0, outputChannelCount: [2] });
    node.port.onmessage = ({ data }) => { audio.stats = data; };
    node.connect(ctx.destination);
    audio.node = node;
  }).catch((e) => problem('sound-worklet', () => T('sound.worklet', 'No sound: the page\'s sound worklet (sound.js) did not load ({why}).', { why: String(e) })));
}

window.eqoaAudio = {
  // 48 kHz frames this context has played, -1 while it is not running
  clock: () => (audio && audio.node && audio.ctx.state === 'running' ? audio.ctx.currentTime * 48000 : -1),
  push: (pcm) => { if (audio && audio.node) audio.node.port.postMessage(pcm, [pcm.buffer]); },
  stats: () => (audio ? { state: audio.ctx.state, rate: audio.ctx.sampleRate, ...audio.stats } : { state: 'none' }),
};

// a context the browser kept suspended starts on the next key or click
for (const ev of ['pointerdown', 'keydown']) {
  addEventListener(ev, () => { if (audio && audio.ctx.state === 'suspended') audio.ctx.resume().catch(() => {}); });
}

// The mouse look asks for the pointer through winit, which drops the promise
// a browser answers requestPointerLock with. One refused (asked again too soon
// after the player let go of it with Escape, or a page not in front) is the
// client's to see, and it does (mouse.rs, `lock_seen`: no lock came, the drag
// goes on with the cursor), not the page failing: a line in the log, no
// problem notice (F3 20261023-193535).
{
  const lock = Element.prototype.requestPointerLock;
  if (lock) {
    Element.prototype.requestPointerLock = function (...args) {
      const p = lock.apply(this, args);
      if (p && typeof p.catch === 'function') p.catch((e) => console.log(`the pointer lock was refused: ${e && e.message ? e.message : e}`));
      return p;
    };
  } else {
    // a browser with no pointer lock at all (Safari on an iPhone or iPad):
    // winit's call threw "requestPointerLock is not a function" and stopped
    // the client (Heirloom crash report 4680). No lock is a refused one, as
    // above: the drag goes on with the cursor.
    Element.prototype.requestPointerLock = function () {
      console.log('this browser has no pointer lock');
    };
  }
  if (typeof Document.prototype.exitPointerLock !== 'function') {
    Document.prototype.exitPointerLock = function () {};
  }
}

// The gamepads' motors: the Gamepad API's dual-rumble, where the browser has
// it. `strong` is the DualShock 2's large motor's level, `weak` its small
// one, each 0..1, for `ms`; both 0 stops them. `pads`: the indices of the
// pads this window reads (its Controller Focus), every one when absent.
const rumblers = () => [...(navigator.getGamepads ? navigator.getGamepads() : [])].filter((g) => g && g.connected && g.vibrationActuator);
window.eqoaCanRumble = () => rumblers().length > 0;

// The client's windows open in this browser (multibox.rs): each page takes
// the first free place, a Web Lock `eqoa-window-<n>` held while it is open
// (the browser lets go as it closes), and looks twice a second at the places
// held. Which controller each window reads, the client keeps in
// localStorage. Without Web Locks a page is alone.
const windows = { ready: false, place: -1, live: [] };
window.eqoaWindows = windows;
(async () => {
  if (!navigator.locks) return;
  for (let n = 1; n <= 16 && windows.place < 0; n++) {
    const held = await new Promise((done) => {
      navigator.locks.request(`eqoa-window-${n}`, { ifAvailable: true }, (lock) => {
        done(lock !== null);
        return lock ? new Promise(() => {}) : undefined;
      }).catch(() => done(false));
    });
    if (held) windows.place = n - 1;
  }
  const look = () => navigator.locks.query().then((q) => {
    windows.live = (q.held || []).map((l) => /^eqoa-window-(\d+)$/.exec(l.name)).filter(Boolean).map((m) => +m[1] - 1);
  }).catch(() => {});
  await look();
  setInterval(look, 500);
})().catch(() => {}).finally(() => { windows.ready = true; });

// A touch-first device (its main pointer is coarse: a phone or a tablet): the
// client shows its on-screen pad from the start.
window.eqoaTouchFirst = () => matchMedia('(pointer: coarse)').matches;
window.eqoaRumble = (strong, weak, ms, pads) => {
  for (const g of rumblers()) {
    if (Array.isArray(pads) && !pads.includes(g.index)) continue;
    const a = g.vibrationActuator;
    if (strong === 0 && weak === 0) {
      if (a.reset) a.reset().catch(() => {});
    } else {
      a.playEffect('dual-rumble', { startDelay: 0, duration: ms, strongMagnitude: strong, weakMagnitude: weak }).catch(() => {});
    }
  }
};

// The client's wasm is built with WebAssembly's SIMD (web/build.sh: the EE
// arithmetic four lanes at once). A browser whose WebAssembly has none (Safari
// before 16.4, so an iPhone or iPad before iOS 16.4, and Firefox before 89; a
// current Edge with its "Enhance your security on the web" on; any of them on a
// processor without SSE4.1) could not compile it: it is told which browsers run
// the game and what takes SIMD away, not shown a compile error, and the client
// is not fetched. The probe is
// wasm-feature-detect's, a function returning an i8x16.popcnt of a splat.
// A browser with WebAssembly turned off altogether (Lockdown Mode, a strict
// security setting) has no `WebAssembly`: told so, not shown the
// ReferenceError (crash reports of 2026-12).
const WASM = typeof WebAssembly === 'object';
const SIMD = WASM && WebAssembly.validate(new Uint8Array([0, 97, 115, 109, 1, 0, 0, 0, 1, 5, 1, 96, 0, 1, 123, 3, 2, 1, 0, 10, 10, 1, 8, 0, 65, 0, 253, 15, 253, 98, 11]));
const NO_SIMD = 'This browser cannot run the game: its WebAssembly has no SIMD. The game runs in Safari 16.4 or later (on an iPhone or iPad, iOS 16.4 or later) and in a current Chrome, Edge or Firefox. If yours is current, look at Edge\'s setting “Enhance your security on the web”: it turns SIMD off, so add this site to the sites that never use it. A processor from before about 2011 may have none in any browser. The downloaded game needs no SIMD.';
const NO_WASM = 'This browser has WebAssembly turned off, which the game needs. Lockdown Mode on an iPhone, iPad or Mac does this (turn it off for this site), and so can a browser\'s strict security setting. The downloaded game works too.';

// The client's wasm, compiled once: the page runs it, and so does the worker
// that unpacks CLIENT off the disc (unpack.js), from the same compiled module.
const wasmModule = !SIMD ? Promise.reject(new Error(WASM ? NO_SIMD : NO_WASM)) : fetch(new URL('eqoa_bg.wasm', import.meta.url)).then((r) => {
  if (!r.ok) throw new Error(`the client did not load (${r.status})`);
  return (r.headers.get('Content-Type') || '').startsWith('application/wasm')
    ? WebAssembly.compileStreaming(r)
    : r.arrayBuffer().then((b) => WebAssembly.compile(b));
});
// (without SIMD, said once, by the client's start at the end)
if (!SIMD) wasmModule.catch(() => {});

const params = new URLSearchParams(location.search);
const store = {
  get(k) { try { return localStorage.getItem('eqoa.' + k) || ''; } catch { return ''; } },
  set(k, v) { try { localStorage.setItem('eqoa.' + k, v); } catch { /* private window */ } },
  drop(k) { try { localStorage.removeItem('eqoa.' + k); } catch { /* as above */ } },
};
const session = {
  get(k) { try { return sessionStorage.getItem('eqoa.' + k) || ''; } catch { return ''; } },
  set(k, v) { try { sessionStorage.setItem('eqoa.' + k, v); } catch { /* as above */ } },
};

// WebGL2 kept for this browser after WebGPU's graphics device was lost and no
// new one could be had (the client's web::give_up): the next loads draw on
// WebGL2 (web::webgl_chosen) until the start card's "Try WebGPU again", or
// ?webgpu in the address for one load. Kept as "<when>: <why>".
// A browser from before WebGPU told a page what its adapter is (GPUAdapter.info:
// Chrome 121) is the same: the client reads it at the start and died on "Cannot
// read properties of undefined (reading 'description')" (Chrome 116, reports
// 2026-11-25 on), so there it draws on WebGL2.
const OLD_WEBGPU = !!navigator.gpu && typeof GPUAdapter === 'function' && !('info' in GPUAdapter.prototype);
window.eqoaWebglKept = () => OLD_WEBGPU || !params.has('webgpu') && !!store.get('webglKept');
window.eqoaWebglKeep = (why) => store.set('webglKept', `${new Date().toISOString().slice(0, 16).replace('T', ' ')} UTC: ${String(why).slice(0, 300)}`);
// a test's: the graphics device lost at the next frame (gpulost::test), the
// page recovering from it as from a real loss
window.eqoaLoseDevice = () => { if (clientReady) lose_device(); };
// the browser threw from a WebGPU call on the client's device (gpuguard.js):
// the device taken as lost, a new one made (gpulost)
window.eqoaGpuThrew = (text) => { if (clientReady) gpu_threw(String(text)); };
// whether the client's event loop was left dead by an exception, or by the
// browser stopping its script (web/notices.js), and in what call ("a frame
// (RedrawRequested), 3.2 s ago")
window.eqoaLoopStuck = () => clientReady && event_loop_stuck();
window.eqoaLoopStuckIn = () => (clientReady && event_loop_stuck_in()) || '';
// the wasm heap's size, and the last allocation the client's allocator was
// refused (mem::Watched), for a crash report (web/notices.js): whether a
// page that stopped on "unreachable" had its own heap run away (at wasm's
// 4 GB) or was refused memory far under it (petition 5666)
let wasmMemory = null;
window.eqoaMemoryFacts = () => {
  const mb = (b) => `${(b / 1048576).toFixed(0)} MB`;
  const heap = wasmMemory ? `wasm heap ${mb(wasmMemory.buffer.byteLength)}` : 'wasm heap -';
  let refused = '';
  try {
    const bytes = clientReady ? alloc_refused() : 0;
    if (bytes > 0) refused = `; out of memory: an allocation of ${bytes} bytes refused with the wasm heap at ${mb(alloc_refused_heap())}`;
  } catch { /* the client is gone */ }
  return heap + refused;
};
// The page going (a reload, a navigation away, the tab closed). On a loop
// left dead (a call into the client that never returned: the browser
// stopped the script mid-frame, as Firefox does when the player navigates
// away; or an exception, web::Guarded), winit's own pagehide would panic
// ("runner.rs:683:69: RefCell already borrowed", petitions 1618, 1664, 5003,
// 5004) and that panic was kept and sent as the client's crash: this
// listener, added before winit's (the client is not started yet) and on the
// capture, keeps it from running then. A live loop's pagehide is winit's as
// before. Said to the watch too (notices.js): the page going is no crash.
addEventListener('pagehide', (e) => {
  if (e.persisted) return;
  window.eqoaUnloading = true;
  let stuck = false;
  try { stuck = !!window.eqoaLoopStuck(); } catch { /* the client is gone */ }
  if (stuck) {
    console.log(`the page leaves with the game's loop stopped in ${window.eqoaLoopStuckIn()}: winit's unload skipped`);
    e.stopImmediatePropagation();
  }
}, true);
const wsBase = (location.protocol === 'https:' ? 'wss://' : 'ws://') + location.host;
// What the page offers when nothing is given: kept only when the player
// changed it, so that a new default reaches everyone who did not.
const defaults = { relay: wsBase + '/eqoa/relay', server: '', viewargs: '' };
for (const k of Object.keys(defaults)) $(k).value = params.get(k) || store.get(k) || defaults[k];
function keepFields() {
  for (const k of Object.keys(defaults)) {
    const v = $(k).value.trim();
    if (v && v !== defaults[k]) store.set(k, v);
    else store.drop(k);
  }
}

// ---- views

function show(id) {
  $('panel').hidden = id === null;
  for (const v of ['gate']) $(v).hidden = v !== id;
}

function error(where, text) {
  put($(where + '-error'), text);
}
// what an exception says, the client's or the page's
const whyOf = (e) => () => game(String(e && e.message ? e.message : e));

// ---- the gate: the disc image, then the game from its boot

// the game or the viewer began: a reload would end it (`?ingame` for web/pagetest.py)
let started = new URLSearchParams(location.search).has('ingame');

// The game server when the game's Network Setup names none: given, or this
// page's host. Kept a name, not resolved here: the client resolves it through
// the relay for each connection itself, and fetches the server's patch over
// https by it, which an address has no certificate for.
async function serverAddress(relay) {
  const given = $('server').value.trim();
  if (given) return given;
  return location.hostname;
}

function busy(on) {
  for (const b of ['go', 'view']) $(b).disabled = on;
}

$('gate').addEventListener('submit', async (ev) => {
  ev.preventDefault();
  startAudio(); // in the gesture itself, before anything is awaited
  const file = $('iso').files[0];
  if (!file) return error('gate', () => T('disc.first', 'Pick your disc image first.'));
  fullScreen(); // in the gesture too
  keepFields();
  started = true;
  busy(true);
  error('gate', '');
  try {
    const relay = $('relay').value.trim().replace(/\/+$/, '');
    let server = '';
    try {
      server = await serverAddress(relay);
    } catch { /* the game's Network Setup can name one */ }
    // Play pressed while the client was still downloading: its exports
    // are not there yet ("Cannot read properties of undefined (reading
    // 'boot')", the owner 2026-11-29), so wait for it; a client that
    // failed to load throws here and the gate says why
    if (!clientReady) status(() => T('status.client', 'loading the client...'));
    await ready;
    await languageReady();
    // resolves once the game is running on the canvas (window.eqoaBooted)
    await boot(file, { relay, server });
  } catch (e) {
    show('gate');
    busy(false);
    error('gate', whyOf(e));
  }
});

// A language picked on this page (index.html): its file is fetched before the
// game starts, which else plays in English until the start after. Nothing is
// asked for otherwise, and what goes wrong leaves it to the game (langpack.rs).
async function languageReady() {
  const code = window.eqoaLang.starting();
  if (!code) return;
  try {
    status(() => T('status.language', 'getting the game\'s language...'));
    await (await import('./langpick.js')).fetchLanguage(code);
  } catch (e) {
    console.log(`language: ${code}: ${e && e.message ? e.message : e}: left to the game`);
  }
}

window.eqoaBooted = () => {
  window.eqoaLang.started();
  show(null);
  $('eqoa').focus();
  // the status line goes right, clear of the HUD at the bottom left
  document.body.classList.add('playing');
  if (notices) notices.running(true);
};

$('view').addEventListener('click', async () => {
  const file = $('iso').files[0];
  if (!file) return error('gate', () => T('disc.first', 'Pick your disc image first.'));
  fullScreen();
  keepFields();
  started = true;
  busy(true);
  try {
    await ready; // as Play: the client may still be downloading
    show(null);
    $('eqoa').focus();
    await view(file, $('viewargs').value.trim() || 'CHAR.ESF 0x70D898C6');
    if (notices) notices.running(true);
  } catch (e) {
    show('gate');
    busy(false);
    error('gate', whyOf(e));
  }
});

// The server ended the game's connection: the page starts over, so the
// sockets, the sound and the GPU go with it, and the gate says why.
window.eqoaDisconnected = (text) => {
  session.set('notice', text);
  location.reload();
};
{
  const notice = session.get('notice');
  if (notice) {
    session.set('notice', '');
    error('gate', () => game(notice));
  }
}

// A phone's or a tablet's own keyboard for the game's edit boxes (Station's
// name and password, Network Setup's address, creation's name, play's editor):
// while the client says one has the keys (window.eqoaWantText), a touch on the
// canvas puts the focus in a hidden input (in the touch, so the keyboard comes
// up: a browser shows it only for a user's gesture), and what is typed there
// goes to the canvas as the key events a keyboard's would be. Nothing typed is
// kept or logged: the input holds a few spaces between keystrokes, and what
// changed is all that is read.
const typed = document.createElement('input');
typed.id = 'eqoatyped';
typed.type = 'text';
typed.setAttribute('aria-hidden', 'true');
typed.tabIndex = -1;
for (const [k, v] of [['autocomplete', 'off'], ['autocorrect', 'off'], ['autocapitalize', 'none'], ['spellcheck', 'false'], ['inputmode', 'text'], ['enterkeyhint', 'done']]) typed.setAttribute(k, v);
// out of sight, 16 px so no browser zooms to it, at the top so none scrolls to it
typed.style.cssText = 'position:fixed;left:0;top:0;width:1px;height:1px;opacity:0;border:0;padding:0;font-size:16px;pointer-events:none';
document.body.append(typed);
const TYPED_REST = '    ';
let typedLast = TYPED_REST;
let wantText = false;
const keyTo = (key) => {
  for (const type of ['keydown', 'keyup']) $('eqoa').dispatchEvent(new KeyboardEvent(type, { key, code: '', cancelable: true }));
};
const typedRest = () => {
  typed.value = TYPED_REST;
  typedLast = TYPED_REST;
  try { typed.setSelectionRange(TYPED_REST.length, TYPED_REST.length); } catch { /* not focused */ }
};
// Letters past ASCII on a computer: the canvas gives winit its keys one by one,
// so an accent put on by a dead key and everything an input method makes
// (Japanese, Korean, Chinese) never reaches the game. While an edit box that
// takes such letters is up, the hidden input has the keys instead, for a player
// whose browser or keyboard has another language than English (or once such a
// key is pressed); an English one's keys stay the canvas's, as ever.
let otherLetters = !(navigator.languages && navigator.languages.length ? navigator.languages : [navigator.language || 'en']).every((l) => /^en\b/i.test(l))
  || !/^(en)?$/i.test(new URLSearchParams(location.search).get('lang') || '');
let letterKeys = false; // the input has the keys for this
let composing = false;
const takeLetterKeys = (tries = 20) => {
  if (!wantText || lastTouch || controllerChat || !otherLetters || letterKeys) return;
  // (the box says what it takes as it is drawn, a frame or two after it opened)
  if (!field_letters()) {
    if (tries > 0) requestAnimationFrame(() => takeLetterKeys(tries - 1));
    return;
  }
  letterKeys = true;
  typeHere();
};
const dropLetterKeys = () => {
  if (composing) field_compose('');
  composing = false;
  letterKeys = false;
};
// the input at the box's caret, where the method's own window opens beside it
const typedAtCaret = () => {
  const at = field_caret();
  if (!at || at.length < 4) return;
  const c = $('eqoa');
  const r = c.getBoundingClientRect();
  const k = c.width ? r.width / c.width : 1;
  typed.style.left = `${Math.round(r.left + at[0] * k)}px`;
  typed.style.top = `${Math.round(r.top + at[1] * k)}px`;
  typed.style.height = `${Math.max(1, Math.round(at[3] * k))}px`;
};
typed.addEventListener('compositionstart', () => {
  if (!letterKeys) return;
  composing = true;
  typedAtCaret();
});
typed.addEventListener('input', (e) => {
  // being put together: shown at the box's caret, and typed once it is done
  if (composing) {
    field_compose(typed.value.trimStart());
    return;
  }
  // what changed since the last: characters taken away (Backspace each), then the ones put in
  // (without those no edit box takes, or a Backspace would be one too many)
  const v = typed.value.replace(/[\u{10000}-\u{10ffff}]/gu, '');
  let same = 0;
  while (same < v.length && same < typedLast.length && v[same] === typedLast[same]) same++;
  for (let k = same; k < typedLast.length; k++) keyTo('Backspace');
  for (const ch of v.slice(same)) keyTo(ch === '\n' ? 'Enter' : ch);
  typedLast = v;
  // a word still being put together by the keyboard is left alone until it is done
  if (!e.isComposing) typedRest();
});
typed.addEventListener('compositionend', (e) => {
  if (composing) {
    composing = false;
    field_compose('');
    for (const ch of e.data || '') keyTo(ch);
  }
  typedRest();
});
// a key as it is, with what is held, for the canvas (`letterKeys`)
const passKey = (e) => {
  $('eqoa').dispatchEvent(new KeyboardEvent(e.type, {
    key: e.key, code: e.code, repeat: e.repeat, shiftKey: e.shiftKey, ctrlKey: e.ctrlKey, altKey: e.altKey, metaKey: e.metaKey, cancelable: true,
  }));
};
typed.addEventListener('keyup', (e) => {
  // a key held as the box opened is let go here
  if (letterKeys && !['Process', 'Dead', 'Unidentified'].includes(e.key)) passKey(e);
});
typed.addEventListener('keydown', (e) => {
  // an input method's key (Enter takes its text, Escape drops it, the arrows
  // choose): not the game's. A phone's keyboard puts every plain word together
  // too, and its Enter in one sends the line
  if ((e.isComposing || e.keyCode === 229) && (letterKeys || /[^ -~]/.test(typed.value))) return;
  if (letterKeys) {
    // what types comes as the input's text, and Backspace with nothing in it
    // is the box's; the rest as it is
    if (e.key === 'Backspace' || (e.key.length > 1 && !['Dead', 'Process', 'Unidentified', 'Delete'].includes(e.key))) {
      if (!['Shift', 'Control', 'Alt', 'AltGraph', 'Meta', 'CapsLock'].includes(e.key)) e.preventDefault();
      passKey(e);
    }
    return;
  }
  // a keyboard's keys that put nothing in the input: as they are
  if (['Enter', 'Escape', 'Tab', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight'].includes(e.key)) {
    e.preventDefault();
    keyTo(e.key);
  } else if (e.key === 'Backspace' && typed.value === '') {
    keyTo('Backspace');
    typedRest();
  }
});
const typeHere = () => {
  typedRest();
  typed.focus({ preventScroll: true });
};

// The clipboard for the game's edit boxes: Ctrl+V, Ctrl+C, Ctrl+X (Cmd on a Mac),
// while one is on the screen. They stop here, before the canvas: winit would keep
// the browser from its paste, and the paste event is the one way to read the
// clipboard that asks the player nothing. For it the focus goes to the hidden
// input, as every browser fires it there, and the text goes to the client whole,
// which filters it for the active field (`EditBox::paste`). A
// phone's paste into that input comes the same way. With no edit box up, Copy takes
// the chat lines selected, or the newest (`chat::copy_text`); its release stops here
// too, as the game never saw the press (a C let go ends R2's history).
let copyKey = null;
let pasteBack = null;
const pasteDone = () => {
  if (pasteBack) pasteBack.focus({ preventScroll: true });
  pasteBack = null;
};
addEventListener('keydown', (e) => {
  // a dead key or an input method's on the canvas: from here on the page's input
  // has the keys (`takeLetterKeys`), this one the first
  if (clientReady && wantText && !letterKeys && !lastTouch && e.target !== typed && (e.key === 'Dead' || e.key === 'Process' || e.keyCode === 229) && field_letters()) {
    otherLetters = true;
    takeLetterKeys(0);
    e.stopImmediatePropagation();
    return;
  }
  // its repeats are the copy's too, Ctrl let go first or not
  if (e.repeat && e.code === copyKey) {
    e.stopImmediatePropagation();
    e.preventDefault();
    return;
  }
  // (a Mac's browsers send no keyup for a key let go under Cmd: the next key clears it)
  if (!e.repeat) copyKey = null;
  if (!clientReady || !(e.ctrlKey || e.metaKey) || e.altKey || e.shiftKey) return;
  // by the letter, or where it is on a keyboard with no Latin letters
  const which = /^[a-z]$/i.test(e.key) ? e.key.toLowerCase() : { KeyV: 'v', KeyC: 'c', KeyX: 'x' }[e.code];
  if (!['v', 'c', 'x'].includes(which)) return;
  if (!field_up()) {
    // (text picked on the page itself is the browser's to copy; a page not served
    // over https has no clipboard to write to)
    const free = navigator.clipboard && document.getSelection().isCollapsed;
    const lines = which === 'c' && free ? chat_copy_text() : null;
    if (lines === undefined || lines === null) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (e.repeat) return;
    copyKey = e.code;
    navigator.clipboard.writeText(lines).catch((err) => console.log(`copy: ${err && err.message}`));
    chat_copied();
    return;
  }
  e.stopImmediatePropagation();
  if (e.repeat) return;
  if (which === 'v') {
    if (document.activeElement !== typed) {
      pasteBack = document.activeElement;
      typedRest();
      typed.focus({ preventScroll: true });
      // nothing to paste fires no event: the keys go back to where they were
      setTimeout(pasteDone, 100);
    }
    return;
  }
  const text = field_text();
  if (text === undefined || text === null) return;
  e.preventDefault();
  if (navigator.clipboard) navigator.clipboard.writeText(text).catch((err) => console.log(`copy: ${err && err.message ? err.message : err}`));
  if (which === 'x') field_cut();
}, true);
addEventListener('keyup', (e) => {
  if (e.code !== copyKey) return;
  copyKey = null;
  e.stopImmediatePropagation();
}, true);
// Settings Transfer's Copy Settings Code (`acctsettings`, `web::copy_text`): the
// code on the clipboard, by navigator.clipboard where the page has one (https),
// else a hidden text area's selection copied (`execCommand`, which a page over
// http still has), the focus then back where it was. Whether it went.
window.eqoaCopyText = (text) => {
  const t = String(text);
  if (navigator.clipboard && navigator.clipboard.writeText) {
    navigator.clipboard.writeText(t).catch((err) => console.log(`copy: ${err && err.message ? err.message : err}`));
    return true;
  }
  const back = document.activeElement;
  const area = document.createElement('textarea');
  area.value = t;
  area.setAttribute('readonly', '');
  area.style.position = 'fixed';
  area.style.left = '-9999px';
  area.style.opacity = '0';
  document.body.appendChild(area);
  area.select();
  let ok = false;
  try {
    ok = document.execCommand('copy');
  } catch (err) {
    console.log(`copy: ${err && err.message ? err.message : err}`);
  }
  area.remove();
  if (back && back.focus) back.focus({ preventScroll: true });
  return ok;
};
typed.addEventListener('paste', (e) => {
  const text = e.clipboardData && e.clipboardData.getData('text/plain');
  if (text === undefined || text === null || !clientReady) return;
  e.preventDefault();
  field_paste(text);
  pasteDone();
});
let lastTouch = false;
let controllerChat = false;
window.eqoaWantText = (on, fromController) => {
  wantText = !!on;
  controllerChat = wantText && !!fromController;
  if (controllerChat) lastTouch = false;
  if (!wantText || controllerChat) {
    dropLetterKeys();
    if (document.activeElement === typed) $('eqoa').focus();
    return;
  }
  // the touch that opened the box still the user's gesture: the keyboard up at once
  // (where a browser allows it; else at the next touch)
  if (lastTouch && navigator.userActivation?.isActive) typeHere();
  takeLetterKeys();
};
window.eqoaFocusTouchText = () => {
  if (controllerChat) typeHere();
};
// A pointerdown or pointerup that is not a touch and changed no button
// (`button` -1, the Pointer Events spec's "no change": Android Chrome sends
// one for a pen or an emulated mouse) panics winit 0.30's web backend
// ("no mouse button released", pointer.rs:95; crash reports 2026-11-26 and
// 2026-12-05, both Android Chrome). It presses or releases nothing, so it
// stops here, before any canvas (a rebuilt one too) hears it.
for (const type of ['pointerdown', 'pointerup']) {
  addEventListener(type, (e) => {
    if (e.button < 0 && e.pointerType !== 'touch' && e.target instanceof HTMLCanvasElement) e.stopImmediatePropagation();
  }, true);
}
onCanvas('pointerdown', (e) => {
  lastTouch = e.pointerType === 'touch';
  if (lastTouch) dropLetterKeys();
  $('eqoa').focus();
});
// a click on the game while the page's input has the keys: it has them again
onCanvas('focus', () => {
  if (letterKeys) setTimeout(() => { if (letterKeys) typeHere(); });
});
// The mouse's side buttons (3 Back, 4 Forward) on the canvas, while a row or a
// macro of the Controls is on one (window.eqoaMouseSidesBound, the game's:
// web::mouse_sides): the game's, not the browser's back and forward.
for (const type of ['mousedown', 'mouseup', 'auxclick', 'pointerdown', 'pointerup']) {
  onCanvas(type, (e) => {
    if ((e.button === 3 || e.button === 4) && window.eqoaMouseSidesBound) e.preventDefault();
  });
}
// A controller-opened chat checks where the touch landed before showing the keyboard.
onCanvas('pointerup', (e) => {
  if (wantText && !controllerChat && e.pointerType === 'touch') typeHere();
});

// ---- a DNAS module off the disc (CLIENT, for the start menu): unpacked by
// the disc's own library in a worker (unpack.js), and kept in this origin's
// private storage under the SHA-256 of what went in, so a later visit reads
// it back instead of unpacking it again.

async function cacheName(name, util, aut) {
  if (!crypto.subtle) return null; // not a secure context: no cache
  const both = new Uint8Array(util.length + aut.length);
  both.set(util);
  both.set(aut, util.length);
  const h = new Uint8Array(await crypto.subtle.digest('SHA-256', both));
  return `${name}-${Array.from(h, (b) => b.toString(16).padStart(2, '0')).join('')}.snr1`;
}

async function cacheDir() {
  return (await navigator.storage.getDirectory()).getDirectoryHandle('dnas', { create: true });
}

async function cached(file) {
  const f = await (await (await cacheDir()).getFileHandle(file)).getFile();
  const b = new Uint8Array(await f.arrayBuffer());
  // an SNR1 module, not a write that never finished
  return b.length > 4 && b[0] === 0x53 && b[1] === 0x4e && b[2] === 0x52 && b[3] === 0x31 ? b : null;
}

async function keep(file, b) {
  const w = await (await (await cacheDir()).getFileHandle(file, { create: true })).createWritable();
  await w.write(b);
  await w.close();
}

function unpackInWorker(util, aut) {
  return new Promise((resolve, reject) => {
    const w = new Worker(new URL('unpack.js', import.meta.url), { type: 'module' });
    w.onmessage = ({ data }) => {
      w.terminate();
      if (data.error) reject(new Error(data.error));
      else resolve(data.out);
    };
    w.onerror = (e) => {
      w.terminate();
      reject(new Error(e.message || 'the unpacking worker failed'));
    };
    wasmModule.then((module) => w.postMessage({ module, util, aut }, [util.buffer, aut.buffer]), reject);
  });
}

// (name, UTIL.REL, the .AUT, fresh) -> the module; the client calls it
// (web::unpack_modules), with `fresh` when the copy kept from before failed
// its check: unpacked again, and that copy replaced.
window.eqoaUnpack = async (name, util, aut, fresh) => {
  const file = await cacheName(name, util, aut).catch(() => null);
  if (file && !fresh) {
    const hit = await cached(file).catch(() => null);
    if (hit) return hit;
  }
  const out = await unpackInWorker(util, aut);
  if (file) keep(file, out).catch(() => { /* no storage here: unpacked again next time */ });
  return out;
};

// ---- a server's own worlds (crates/eqoa/src/web/worlds.rs): each built off
// the player's disc in a worker of its own (worlds.js) into this origin's
// private storage, worlds/<name>, or found kept there from a visit before by
// its size and CRC; the game then reads its zones out of that file.

// The worlds this page holds for its game, each a shared Web Lock held while
// the page lives (eqoa-world-use-<name>): web/worlds.js removes and builds
// over none a page holds (entry 1323).
const worldHolds = new Set();
function holdWorld(name) {
  if (!navigator.locks || worldHolds.has(name)) return;
  worldHolds.add(name);
  navigator.locks.request(`eqoa-world-use-${name}`, { mode: 'shared' }, () => new Promise(() => {})).catch(() => worldHolds.delete(name));
}

window.eqoaWorlds = {
  // whether this page can keep one: its private storage answers (none on plain
  // http to another host, none in some private windows) and workers run
  usable: async () => {
    if (typeof Worker === 'undefined' || !navigator.storage || !navigator.storage.getDirectory) return false;
    try {
      await navigator.storage.getDirectory();
      return true;
    } catch {
      return false;
    }
  },
  // (the disc image, the world as the server lists it, its file's name, its
  // size, progress(phase, done, total)) -> { file, how, heap }: the file kept,
  // 'built' or 'found kept', and the worker's heap at its end
  build: (disc, list, name, size, progress) => new Promise((resolve, reject) => {
    const w = new Worker(new URL('worlds.js', import.meta.url), { type: 'module' });
    w.onmessage = async ({ data }) => {
      if (data.progress) {
        progress(...data.progress);
        return;
      }
      w.terminate();
      if (data.error) {
        // quiet: this browser cannot do it at all (not a failure to tell)
        reject(Object.assign(new Error(data.error), { quiet: !!data.quiet }));
        return;
      }
      try {
        const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('worlds');
        const file = await (await dir.getFileHandle(name)).getFile();
        holdWorld(name);
        resolve({ file, how: data.done, heap: data.heap });
      } catch (e) {
        reject(e);
      }
    };
    w.onerror = (e) => {
      w.terminate();
      reject(new Error(e.message || "the world's worker failed"));
    };
    wasmModule.then((module) => w.postMessage({ module, disc, list, name, size, mine: worldHolds.has(name) }), reject);
  }),
  // the file of a world this page holds, taken anew (its last snapshot
  // failed to read): null when it is gone
  reopen: async (name) => {
    try {
      const dir = await (await navigator.storage.getDirectory()).getDirectoryHandle('worlds');
      return await (await dir.getFileHandle(name)).getFile();
    } catch (e) {
      console.log(`server worlds: ${name} could not be opened again (${e && e.message ? e.message : e})`);
      return null;
    }
  },
};

// ---- the map's pictures (the client's map, M: map/store.rs): each zone's
// tile and overview cell, kept in this origin's private storage under
// map/<the world's key>, so a world's map is drawn once. A write commits
// whole on close; a page with no storage (plain http to another host) keeps
// nothing and draws the map again each visit.

async function mapDir(key, create) {
  const root = await navigator.storage.getDirectory();
  return (await root.getDirectoryHandle('map', { create })).getDirectoryHandle(key, { create });
}

window.eqoaMapGet = async (key, name) => {
  try {
    const f = await (await (await mapDir(key, false)).getFileHandle(name)).getFile();
    return new Uint8Array(await f.arrayBuffer());
  } catch {
    return null;
  }
};

window.eqoaMapPut = async (key, name, bytes) => {
  try {
    const w = await (await (await mapDir(key, true)).getFileHandle(name, { create: true })).createWritable();
    await w.write(bytes);
    await w.close();
  } catch { /* no storage here: drawn again next time */ }
};

window.eqoaMapList = async (key) => {
  const out = [];
  try {
    for await (const name of (await mapDir(key, false)).keys()) out.push(name);
  } catch { /* none kept */ }
  return out;
};

// the same world's older pictures (another build of the map or of the
// world's file): directories named for its file but not `key`
window.eqoaMapPrune = async (key) => {
  try {
    const stem = key.slice(0, key.lastIndexOf('-'));
    const map = await (await navigator.storage.getDirectory()).getDirectoryHandle('map', { create: true });
    for await (const name of map.keys()) {
      if (name !== key && name.slice(0, name.lastIndexOf('-')) === stem) await map.removeEntry(name, { recursive: true });
    }
  } catch { /* nothing to let go */ }
};

// ---- graphics: which path the client will take (web::gfx asks for a WebGPU
// adapter the same way, else WebGL2), and how to get WebGPU where it is off.
// A page cannot change a browser's flags or open chrome:// itself, so the
// help copies each address for the player to paste.

function el(tag, { say, ...props }, ...kids) {
  const e = Object.assign(document.createElement(tag), props);
  if (say) put(e, say);
  e.append(...kids);
  return e;
}

function flag(url) {
  const copy = el('button', { type: 'button', className: 'small', say: () => T('copy', 'Copy') });
  copy.onclick = async () => {
    try {
      await navigator.clipboard.writeText(url);
      put(copy, () => T('copy.done', 'Copied: paste it in the address bar'));
    } catch {
      const r = document.createRange();
      r.selectNodeContents(code);
      getSelection().removeAllRanges();
      getSelection().addRange(r);
      put(copy, () => T('copy.selected', 'Selected: copy it with Ctrl+C'));
    }
  };
  const code = el('code', { textContent: url });
  return el('div', { className: 'flag' }, code, copy);
}

function browser() {
  const ua = navigator.userAgent;
  const brands = (navigator.userAgentData && navigator.userAgentData.brands || []).map((b) => b.brand);
  const chromium = brands.some((b) => /Chromium/.test(b)) || /Chrome\/|Chromium\/|Edg\//.test(ua);
  return {
    chromium,
    firefox: /Firefox\//.test(ua),
    safari: !chromium && /Safari\//.test(ua),
    linux: /Linux/.test(ua) && !/Android/.test(ua),
  };
}

// a step of the help: what to do, and the address it is done at
const step = (say, url) => (url ? el('li', {}, el('span', { say }), flag(url)) : el('li', { say }));
const accelerationStep = () => step(() => T('gfx.acceleration', 'Open this and turn on "Use graphics acceleration when available":'), 'chrome://settings/system');
const relaunchStep = () => step(() => T('gfx.relaunch', 'Relaunch the browser, then reload this page.'));
const whyStep = () => step(() => T('gfx.why', 'Still not on? This page says why:'), 'chrome://gpu');

function gfxHelp(b) {
  const none = () => T('gfx.none', 'WebGPU is not available here.');
  const help = $('gfx-help');
  help.replaceChildren();
  if (b.chromium && b.linux) {
    help.append(
      el('p', { say: () => both(none(), T('gfx.linux', 'Chromium-based browsers on Linux keep WebGPU behind two flags. To turn it on:')) }),
      el('ol', {},
        step(() => T('gfx.flag', 'Paste this in the address bar and set it to Enabled:'), 'chrome://flags/#enable-unsafe-webgpu'),
        step(() => T('gfx.flag2', 'The same for this one:'), 'chrome://flags/#enable-vulkan'),
        step(() => T('gfx.flags-relaunch', 'Press Relaunch at the bottom of the flags page, then reload this page.'))));
  } else if (b.chromium) {
    help.append(
      el('p', { say: () => both(none(), T('gfx.off', 'WebGPU is normally on in this browser, so graphics acceleration is probably off. To turn it on:')) }),
      el('ol', {},
        accelerationStep(), relaunchStep(), whyStep()));
  } else if (b.firefox) {
    help.append(el('p', { say: () => both(none(), T('gfx.firefox', 'Firefox offers WebGPU only on some systems (Windows, from Firefox 141); elsewhere it cannot be switched on. For WebGPU, open this page in a Chromium-based browser.')) }));
  } else if (b.safari) {
    help.append(el('p', { say: () => both(none(), T('gfx.safari', 'Safari has WebGPU from Safari 26: update the system, or open this page in a Chromium-based browser.')) }));
  } else {
    help.append(el('p', { say: () => both(none(), T('gfx.other', 'For WebGPU, open this page in a Chromium-based browser.')) }));
  }
}

async function checkGraphics() {
  const state = $('gfx-state');
  const b = browser();
  const say = (cls, text) => { state.className = 'state ' + cls; put(state, text); };
  if (params.has('webgl')) {
    say('meh', () => T('gfx.chosen', 'Graphics: WebGL2, chosen by ?webgl in the address.'));
    return;
  }
  if (OLD_WEBGPU) {
    say('meh', () => T('gfx.old', 'Graphics: WebGL2. This browser is too old for the faster WebGPU: updating it turns that on.'));
    return;
  }
  if (window.eqoaWebglKept()) {
    const when = store.get('webglKept').split(': ')[0];
    say('meh', () => T('gfx.kept', 'Graphics: WebGL2, kept since WebGPU\'s graphics device was lost and could not be made again ({when}).', { when }));
    const again = el('button', { type: 'button', className: 'small', say: () => T('gfx.again', 'Try WebGPU again') });
    again.onclick = () => { store.drop('webglKept'); location.reload(); };
    $('gfx-help').replaceChildren(el('p', { say: () => T('gfx.kept-help', 'WebGL2 costs about twice the CPU of WebGPU. If the graphics card has had its driver updated, or the crashes were one bad evening, WebGPU may hold now:') }), again);
    return;
  }
  let adapter = null;
  if (navigator.gpu) {
    try { adapter = await navigator.gpu.requestAdapter(); } catch { /* none */ }
  }
  const info = adapter && adapter.info || {};
  const fallback = info.architecture === 'swiftshader' || adapter && adapter.isFallbackAdapter || info.isFallbackAdapter
    || SOFTWARE.test([info.vendor, info.architecture, info.device, info.description].join(' '));
  if (adapter && !fallback) {
    // a line the client's adapter may yet correct (noteSoftware)
    if (!software) say('ok', () => (info.vendor ? T('gfx.webgpu-on', 'Graphics: WebGPU, on {vendor}. The fastest path.', { vendor: info.vendor.toUpperCase() }) : T('gfx.webgpu', 'Graphics: WebGPU. The fastest path.')));
    return;
  }
  if (adapter) {
    noteSoftware('WebGPU');
    return;
  }
  let renderer = '';
  try {
    const gl = document.createElement('canvas').getContext('webgl2');
    const ext = gl && gl.getExtension('WEBGL_debug_renderer_info');
    renderer = gl ? String(gl.getParameter(ext ? ext.UNMASKED_RENDERER_WEBGL : gl.RENDERER)) : '';
  } catch { /* no WebGL2 either: the client says so when it starts */ }
  if (SOFTWARE.test(renderer)) {
    noteSoftware('WebGL2');
    return;
  }
  if (software) return;
  say('meh', () => T('gfx.webgl', 'Graphics: WebGL2. It works, but costs about twice the CPU of WebGPU.'));
  gfxHelp(b);
}

// What the player can do about a browser drawing without the graphics card,
// in a few words for the notice: its graphics acceleration on, as its
// browser names it, and the graphics card's driver brought up to date.
function softwareFix(b) {
  if (b.chromium) return T('soft.chromium', 'Turn on graphics acceleration (Chrome or Edge: Settings > System > "Use graphics acceleration when available", then relaunch; chrome://gpu shows whether it is on) and update the graphics card\'s driver.');
  if (b.firefox) return T('soft.firefox', 'Turn on hardware acceleration (Settings > General > Performance: untick "Use recommended performance settings", tick "Use hardware acceleration when available", then restart Firefox) and update the graphics card\'s driver.');
  return T('soft.other', 'Turn on the browser\'s graphics acceleration in its settings, restart it, and update the graphics card\'s driver.');
}

// The browser draws without the graphics card, through `api` ('WebGPU' or
// 'WebGL2'), as the page's probe or the client's adapter found: the card's
// line says so with the steps, the status line in the world from its next
// update (status), and a notice once a page.
function noteSoftware(api) {
  software = true;
  const b = browser();
  const state = $('gfx-state');
  state.className = 'state meh';
  put(state, () => T('gfx.software', 'Graphics: {api}, drawn without the graphics card (software). The game will be slow.', { api }));
  const unused = () => T('gfx.unused', 'The browser is not using the graphics card.');
  const help = $('gfx-help');
  if (b.chromium) {
    help.replaceChildren(
      el('p', { say: () => both(unused(), T('gfx.unused-on', 'To turn graphics acceleration on:')) }),
      el('ol', {},
        accelerationStep(), relaunchStep(), whyStep(),
        step(() => T('gfx.driver', 'Update the graphics card\'s driver.'))));
  } else {
    help.replaceChildren(el('p', { say: () => both(unused(), softwareFix(b)) }));
  }
  if (softwareTold) return;
  softwareTold = true;
  const text = () => both(T('soft', 'The browser is drawing without the graphics card, so the game will be slow.'), softwareFix(b));
  if (notices) notices.notice('software-graphics', '', text, [[() => T('dismiss', 'Dismiss'), () => notices.notice('software-graphics')]]);
  else console.warn(text());
}

// ---- the disc image: which disc it is, by the program it starts
// (web::disc_id), as soon as it is picked, so a disc other than Frontiers
// is named before a session finds out without its HUD.

$('iso').addEventListener('change', async () => {
  const file = $('iso').files[0];
  const line = $('iso-what');
  put(line, '');
  line.className = 'note';
  if (!file) return;
  try {
    await ready;
    const [ok, text] = await disc_id(file);
    line.className = 'note ' + (ok ? 'ok' : 'warn');
    put(line, () => game(text));
  } catch (e) {
    line.className = 'note warn';
    put(line, whyOf(e));
  }
});

// A phone's picker turns an input's `accept` into file types, and knows none for
// a disc image's .iso, .bin or .img or knows another than the one its files are
// given, so it greys the image out: iOS in every browser there (all of them
// WebKit; Chrome on an iPhone, 2026-10-27: "it doesn't let you select the ISO"),
// and Android and any touch device the same (2026-11-07: "for mobile players cant
// select iso"). The disc is judged here anyway (SYSTEM.CNF, `disc_id`), so on those
// the inputs take any file, and the picker that can be remembered names no types.
const onIOS = /iPhone|iPad|iPod/.test(navigator.userAgent) || (navigator.platform === 'MacIntel' && navigator.maxTouchPoints > 1);
// The renderer also uses the mobile OS to choose its default frame rate.
window.eqoaMobile = onIOS || /Android/.test(navigator.userAgent) || navigator.userAgentData?.platform === 'Android';
const anyFile = window.eqoaMobile || window.eqoaTouchFirst();
if (anyFile) for (const id of ['iso', 'iso2002']) $(id).removeAttribute('accept');

// ---- the 2002 disc: EverQuest Online Adventures (USA), SLUS-20470, whose
// art F9 swaps in (crates/eqoa/src/era.rs). Optional, judged by the client's
// rules as it is picked (web::disc_2002) and held by the client; picked on
// the gate, or when F9 asks for it in the game. A disc refused is let go of,
// so the line says what is read.

$('iso2002').addEventListener('change', async () => {
  const file = $('iso2002').files[0] || null;
  const line = $('iso2002-what');
  put(line, '');
  line.className = 'note';
  try {
    await ready;
    const [ok, text] = await disc_2002(file);
    if (file) {
      line.className = 'note ' + (ok ? 'ok' : 'warn');
      put(line, () => game(text));
    }
    // in the game the gate is hidden: a refusal is a notice; a disc taken
    // clears F9's ask, and the swap it was pressed for goes on
    if (notices && started) {
      if (ok || !file) notices.notice('disc2002');
      else notices.notice('disc2002', 'bad', () => game(text), [[() => T('choose.another', 'Choose another'), () => $('iso2002').click(), true], [() => T('close', 'Close'), () => notices.notice('disc2002')]]);
    }
  } catch (e) {
    line.className = 'note warn';
    put(line, whyOf(e));
  }
  if (started) $('eqoa').focus();
});

// F9 with no 2002 disc in hand (web::hooks_2002, era::ask): the picker opened
// at once, in the key's own user activation, and a notice whose button opens
// it again (a browser that would not open it from a key, a player who
// closed it).
window.eqoaAsk2002 = () => {
  // a 2002 disc remembered from an earlier visit (`remembering`): asked for
  // in this key's activation, the picker only when it cannot be had
  if (rememberOn() && remembered.disc2002) {
    takeAgain('iso2002').then((ok) => { if (ok && notices) notices.notice('disc2002'); });
  } else {
    try { $('iso2002').click(); } catch { /* the notice's button does */ }
  }
  if (notices) {
    notices.notice('disc2002', '', () => T('disc2002.ask', 'The 2002 art comes off your own EverQuest Online Adventures (USA) disc image, SLUS-20470: pick it, and F9 swaps the art.'), [
      [() => T('disc2002.choose', 'Choose the disc'), () => $('iso2002').click(), true],
      [() => T('not-now', 'Not now'), () => notices.notice('disc2002')],
    ]);
  }
};

// ---- remembering the disc images (a tester's F3 20261025-214009: "Remember
// location"): with the box ticked, a disc is picked through the File System
// Access picker (Chromium-based browsers; `showOpenFilePicker`, its `id`
// opening it where the last image was), and its handle is kept in this
// origin's IndexedDB, never the image: the next visit puts it back in its
// input at once when the browser still allows reading it, else offers it on
// a button ("Use <file> again", whose click asks the browser). A file moved
// or deleted is said so and forgotten. Unticked (the default), or in a
// browser without the picker, the inputs are the browser's own, as before.

// per input: where its handle is kept, and its picker's own memory of a folder
const discInputs = { iso: { key: 'disc', id: 'eqoa-disc' }, iso2002: { key: 'disc2002', id: 'eqoa-disc-2002' } };
// what is kept, read once at the start: { handle, name } by key
const remembered = {};
const rememberOn = () => canRemember && $('remember').checked;

// keptHandle, keepHandle, forgetHandle: discstore.js (the community page reads them too)

// the file put in its input as if picked there (its change handler names it)
function putFile(name, file, again) {
  const dt = new DataTransfer();
  dt.items.add(file);
  $(name).files = dt.files;
  $(name).dataset.again = again ? '1' : '';
  $(name + '-again-row').hidden = true;
  $(name).dispatchEvent(new Event('change'));
}

function saySoft(name, text) {
  const line = $(name + '-what');
  line.className = 'note warn';
  put(line, text);
}

// The kept handle's file, read now: false when it cannot be (moved, deleted,
// not allowed). `ask`: asking the browser first (in a click's activation).
async function takeAgain(name, ask = true) {
  const d = discInputs[name];
  const r = remembered[d.key];
  if (!r) return false;
  let state = 'prompt';
  try {
    state = await (ask ? r.handle.requestPermission({ mode: 'read' }) : r.handle.queryPermission({ mode: 'read' }));
  } catch (e) {
    // an old handle, or asked with no activation: as not allowed
    state = `refused (${e && e.name ? e.name : e})`;
  }
  if (state !== 'granted') {
    if (ask) saySoft(name, () => T('disc.refused', 'The browser did not allow reading {file}: choose it again.', { file: r.name }));
    return false;
  }
  try {
    putFile(name, await r.handle.getFile(), true);
    return true;
  } catch {
    // moved, renamed or deleted since
    delete remembered[d.key];
    forgetHandle(d.key);
    $(name + '-again-row').hidden = true;
    saySoft(name, () => T('disc.moved', '{file} is no longer where it was last time: choose it again.', { file: r.name }));
    return false;
  }
}

// A kept disc the browser must ask for first: on a button, and said on the
// disc's line, where the eye goes; the Start button asks for it too.
function offerAgain(name) {
  const r = remembered[discInputs[name].key];
  const b = $(name + '-again');
  b.dataset.mode = 'again';
  put(b, () => T('disc.again', 'Use {file} again', { file: r.name }));
  $(name + '-again-row').hidden = false;
  { const box = $(name + '-again-row').closest('details'); if (box) box.open = true; } // a remembered 2002 disc shows itself
  const line = $(name + '-what');
  line.className = 'note';
  put(line, () => (name === 'iso'
    ? T('disc.kept', 'Remembered from your last visit: press Start or the button above to use it (the browser may ask you to allow it).')
    : T('disc2002.kept', 'Remembered from your last visit: the button above uses it (the browser may ask you to allow it).')));
}

// A disc picked the browser's own way before Remember was ticked has no
// handle to keep: a button that picks it once more in the picker that can.
function offerKeep(name) {
  const b = $(name + '-again');
  b.dataset.mode = 'keep';
  const file = $(name).files[0].name;
  put(b, () => T('disc.keep', 'Remember {file}: choose it once more', { file }));
  $(name + '-again-row').hidden = false;
  { const box = $(name + '-again-row').closest('details'); if (box) box.open = true; } // a remembered 2002 disc shows itself
}

// The picker that can be remembered, in a click's (or a tick's) activation:
// it opens where this picker last opened (its `id`).
function pickRemembered(name) {
  const d = discInputs[name];
  const opts = anyFile ? { id: d.id } : { id: d.id, types: [{ description: T('disc.type', 'Disc image'), accept: { 'application/octet-stream': ['.iso', '.bin', '.img'] } }] };
  const open = (o) => window.showOpenFilePicker(o).then(async ([handle]) => {
    const file = await handle.getFile();
    remembered[d.key] = { handle, name: file.name };
    keepHandle(d.key, remembered[d.key]);
    putFile(name, file, false);
  });
  const failed = (e) => {
    if (e && e.name === 'AbortError') {
      // closed without a pick: a disc picked the other way is still unkept
      if ($(name).files.length && !remembered[d.key]) offerKeep(name);
      return;
    }
    saySoft(name, () => T('disc.picker', 'The picker did not open ({why}): click to choose it again, or untick Remember to use the browser\'s own.', { why: e && e.message ? e.message : e }));
    if ($(name).files.length && !remembered[d.key]) offerKeep(name);
  };
  // one call, in the click's own activation: a start in the kept image's
  // folder failed when that image had moved, and the second try had no
  // activation left (entry 1323: "User activation required"); the picker's
  // `id` opens where it last did, which is that folder unless it moved
  open(opts).catch(failed);
}

if (canRemember) {
  // a pick in the browser's own picker is not the last visit's
  for (const name of Object.keys(discInputs)) $(name).addEventListener('input', () => { $(name).dataset.again = ''; });
  $('remember-row').hidden = false;
  $('remember').checked = store.get('rememberDiscs') === '1';
  $('remember-what').hidden = !$('remember').checked;
  for (const name of Object.keys(discInputs)) {
    const d = discInputs[name];
    // its button: a kept disc's "Use ... again" asks the browser for it;
    // "Remember ...: choose it once more" opens the picker that can keep it
    $(name + '-again').addEventListener('click', () => {
      if ($(name + '-again').dataset.mode === 'keep') pickRemembered(name);
      else takeAgain(name);
    });
    // the picker that can be remembered, in the click's own activation
    $(name).addEventListener('click', (ev) => {
      if (!rememberOn()) return; // the browser's own picker
      ev.preventDefault();
      pickRemembered(name);
    });
    // a disc dropped on its input arrives the browser's own way, but a
    // dropped file can give its handle (Chromium's getAsFileSystemHandle,
    // asked for inside the drop): kept as a picked one is
    $(name).addEventListener('drop', (ev) => {
      if (!rememberOn()) return;
      const item = [...((ev.dataTransfer && ev.dataTransfer.items) || [])].find((i) => i.kind === 'file');
      if (!item || typeof item.getAsFileSystemHandle !== 'function') return;
      item.getAsFileSystemHandle().then(async (handle) => {
        if (!handle || handle.kind !== 'file') return;
        const file = await handle.getFile();
        remembered[d.key] = { handle, name: file.name };
        keepHandle(d.key, remembered[d.key]);
        $(name + '-again-row').hidden = true;
      }).catch(() => { /* taken the browser's own way only */ });
    });
  }
  $('remember').addEventListener('change', () => {
    const on = $('remember').checked;
    $('remember-what').hidden = !on;
    if (on) {
      store.set('rememberDiscs', '1');
      // A disc already picked the browser's own way has no handle to keep,
      // and the box sits under the disc, so it is often ticked after the
      // pick (F3 20261026-014934: nothing was remembered): the picker that
      // can keep one opens at once, in this tick's activation, for the first
      // such disc; another, or one the picker cannot open for here, gets a
      // button that opens it.
      let opened = false;
      for (const name of Object.keys(discInputs)) {
        if (!$(name).files.length || remembered[discInputs[name].key]) continue;
        if (!opened && !(navigator.userActivation && !navigator.userActivation.isActive)) {
          opened = true;
          pickRemembered(name);
        } else {
          offerKeep(name);
        }
      }
    } else {
      store.drop('rememberDiscs');
      for (const name of Object.keys(discInputs)) {
        delete remembered[discInputs[name].key];
        forgetHandle(discInputs[name].key);
        $(name + '-again-row').hidden = true;
      }
    }
  });
  // what the last visit kept: back in its input when still allowed, else
  // offered (a disc picked meanwhile, by a quick player or a test, stays)
  (async () => {
    if (!$('remember').checked) return;
    for (const name of Object.keys(discInputs)) {
      const r = await keptHandle(discInputs[name].key);
      if (!r || !r.handle) continue;
      remembered[discInputs[name].key] = r;
      if ($(name).files.length) continue;
      if (!(await takeAgain(name, false)) && remembered[discInputs[name].key]) offerAgain(name);
    }
  })();
  // Start with no disc in its input but one kept: the browser asked for it
  // in Start's own activation (the input's `required` would stop the form
  // before its submit), then started as if it had been picked
  $('go').addEventListener('click', (ev) => {
    if ($('iso').files.length || !rememberOn() || !remembered.disc) return; // the form's own way
    ev.preventDefault();
    startAudio(); // in the gesture itself, as the form's submit does
    // not full screen yet: a full screen asked for uses the click's activation
    // up, and the browser's ask for the disc needs it; the submit asks for
    // full screen once the disc is in, if the activation lasted
    takeAgain('iso').then((ok) => { if (ok) $('gate').requestSubmit(); });
  });
}

// ---- full screen (the user, 2026-10-27: "the browser build should force
// full screen, mobile players cant figure it out", and "still allow f11 to
// non fullscreen"). Start and View put the whole page full screen in their
// own click (the page, not the canvas: the notices and the phone keyboard's
// input stay on it), where it can stay so:
// - on a phone or a tablet (`eqoaTouchFirst`), in any browser that lets a
//   page. One left (the back gesture, another app) comes back at the next
//   touch on the game, but not while an edit box has the keyboard (that touch
//   puts it up);
// - on a computer only where Escape stays the game's (its windows, its
//   menus): a browser ends a page's full screen on Escape, but Chromium-based
//   ones let the page keep it (Keyboard Lock; held, it still ends it, as the
//   browser says on entering). Firefox's and Safari's full screen stays F11's
//   alone, as before. Not with another window of the game open in this
//   browser either: multiboxing, the windows side by side.
// F11 stays the browser's: in a window its own full screen, in any full
// screen (the page's too) back to a window (Chromium takes it before the
// page there). The canvas cancels every key it is given (winit's listener),
// so F11 is kept from it, caught on its way down, and left to the browser.
// iOS lets no page on an iPhone go full screen, and an iPad's Safari ends
// one at the first key typed ("Typing is not allowed in full screen
// websites"): there the app off the Home Screen is full screen (`installWhat`).

// Escape can stay the game's in a page's full screen
const keepsEscape = !!(navigator.keyboard && typeof navigator.keyboard.lock === 'function');
// full screen already: the page's, the browser's own (F11), or an installed app's
const shownFull = () => !!document.fullscreenElement || matchMedia('(display-mode: fullscreen)').matches;
// a browser and a device where the page puts itself full screen
const canFull = () => !!document.fullscreenEnabled && !onIOS && (window.eqoaTouchFirst() || keepsEscape);
// another window of the game is open in this browser (the places multibox.rs reads)
const multiboxing = () => windows.live.some((n) => n !== windows.place);

function fullScreen() {
  if (!canFull() || shownFull()) return;
  if (!window.eqoaTouchFirst() && multiboxing()) return;
  let asked;
  try {
    asked = document.documentElement.requestFullscreen({ navigationUI: 'hide' });
  } catch (e) {
    asked = Promise.reject(e);
  }
  Promise.resolve(asked).catch((e) => console.log(`full screen refused (${e && e.message ? e.message : e})`));
}

let pcKeyboard = false;
let lockRequest = 0;
const spellKeys = Array.from({ length: 10 }, (_, digit) => 'Digit' + digit);
function syncKeyboardLock() {
  if (!keepsEscape) return;
  const request = ++lockRequest;
  if (!document.fullscreenElement) {
    navigator.keyboard.unlock();
    return;
  }
  // Ctrl+number normally changes browser tabs. The PC spell bars can use
  // that combination while the player is in the game's fullscreen canvas.
  navigator.keyboard.lock(pcKeyboard ? ['Escape', ...spellKeys] : ['Escape']).catch((e) => {
    if (request !== lockRequest || !document.fullscreenElement) return;
    if (pcKeyboard) return navigator.keyboard.lock(['Escape']);
    throw e;
  }).catch((e) => console.log(`full screen: keyboard lock refused (${e && e.message ? e.message : e})`));
}
window.eqoaKeyboardProfile = (pc) => {
  if (pcKeyboard === pc) return;
  pcKeyboard = pc;
  if (document.fullscreenElement) syncKeyboardLock();
};
document.addEventListener('fullscreenchange', syncKeyboardLock);

for (const ev of ['keydown', 'keyup']) {
  addEventListener(ev, (e) => { if (e.key === 'F11') e.stopImmediatePropagation(); }, true);
}

onCanvas('pointerup', (e) => {
  if (e.pointerType !== 'mouse' && started && !wantText && window.eqoaTouchFirst()) fullScreen();
});

// ---- installing the page as an app (the user, 2026-10-27: "we can add the
// install app feature for each"). The build's manifest (manifest.json: this
// page, full screen, the drawn disc's icons) lets a browser install the
// page: started from the Home Screen or the apps it is full screen, with
// nothing of the browser round it, and its storage is the app's (the
// modules unpacked off the disc stay: Safari clears a site's after a week
// unused, not a Home Screen app's). It draws no faster: the engine is the
// browser's. Chromium-based browsers offer the install themselves once the
// page has been used a little (`beforeinstallprompt`): the card's button asks
// for it. The others keep it in a menu, and the card says which: iOS's Share
// menu (an iPhone's only full screen), Firefox's on Android, any phone
// browser's, Safari's File menu on a Mac. Started as the app, the card says
// nothing of it.

const install = { prompt: null, said: '' };
// started as an installed app (judged as the page opens: a browser's F11 full
// screen, entered later, is the same display mode)
const asApp = navigator.standalone === true || matchMedia('(display-mode: fullscreen), (display-mode: standalone), (display-mode: minimal-ui)').matches;

function installWhat() {
  const b = browser();
  let text = null;
  if (install.said === 'accepted' || install.said === 'installed') {
    text = () => T('install.done', 'Installed: start EQOA from your Home Screen or your apps from now on.');
  } else if (install.prompt) {
    text = () => T('install.offer', 'Then it starts from your Home Screen or your apps, full screen, with nothing of the browser round it.');
  } else if (onIOS) {
    text = () => T('install.ios', 'For full screen on an iPhone or iPad, install it: in the browser’s Share menu choose Add to Home Screen, then start EQOA from your Home Screen.');
  } else if (window.eqoaTouchFirst()) {
    text = b.firefox
      ? () => T('install.firefox', 'To install it as an app (full screen, from your Home Screen), choose Install in Firefox’s menu.')
      : () => T('install.phone', 'To install it as an app (full screen, from your Home Screen), choose Install app or Add to Home screen in the browser’s menu.');
  } else if (b.safari) {
    text = () => T('install.safari', 'To install it as an app, choose File > Add to Dock in Safari.');
  }
  $('install-go').hidden = !install.prompt;
  put($('install-what'), text);
  $('install').hidden = asApp || !text;
}

addEventListener('beforeinstallprompt', (e) => {
  install.prompt = e;
  if (!install.said) install.said = 'offered';
  installWhat();
});
addEventListener('appinstalled', () => {
  install.prompt = null;
  install.said = 'installed';
  installWhat();
});
$('install-go').addEventListener('click', async () => {
  const p = install.prompt;
  if (!p) return;
  install.prompt = null;
  try {
    await p.prompt();
    install.said = (await p.userChoice).outcome; // 'accepted' or 'dismissed'
  } catch (e) {
    install.said = `failed (${e && e.message ? e.message : e})`;
  }
  installWhat();
});
installWhat();

// ---- updates: this page is one build (web/build.sh puts each in
// v/<build>/, kept as it is for good), and version.json beside the page names
// the newest. A tab left open asks now and then: on an untouched gate
// it reloads at once, nothing being lost; anywhere else it says so, and the
// player reloads when it suits them (in the game, never by itself and only
// after a second press: updateInGame): Later holds for half an hour (as the
// native game's question, update.rs's LATER), or until a newer build. The
// notice says what is new in it: the sections of the new build's update
// notes (build.sh's update-notes.md) this page's own lack, as the game's
// question does (update.rs's whats_new). With Update Notices off (the
// Extended page, settings::update_notices) it says nothing: the newest build
// is the page the next time it loads, as the native game's starts unasked.

const BUILD = (import.meta.url.match(/\/v\/([0-9a-f]+)\/main\.js(?:$|[?#])/) || [])[1] || null;
window.eqoaBuild = BUILD;
let latest = null;     // the newest build version.json named, when last asked
let clientReady = false; // the client's exports can be called (init done)
let asked = 0;
let later = null;      // the build the player said "Later" to, and until when
// how long a Later holds (`?later=<ms>` for tests)
const LATER_MS = Number(new URLSearchParams(location.search).get('later')) || 30 * 60 * 1000;

// An UPDATE-NOTES.md's sections, newest first: `## ` a title, `- ` a bullet
// and an indented line carrying it on, any other line a paragraph; markdown
// emphasis and code marks out.
function noteSections(md) {
  const out = [];
  let open = false;
  const plain = (t) => t.replace(/\*\*/g, '').replace(/`/g, '');
  for (const raw of md.split('\n')) {
    const t = raw.trimEnd();
    if (t.startsWith('## ')) {
      out.push({ title: plain(t.slice(3).trim()), bullets: [] });
      open = false;
      continue;
    }
    const s = out[out.length - 1];
    if (!s) continue;
    if (!t.trim()) open = false;
    else if (t.startsWith('- ')) { s.bullets.push(plain(t.slice(2).trim())); open = true; }
    else if (open && t.startsWith(' ') && s.bullets.length) s.bullets[s.bullets.length - 1] += ' ' + plain(t.trim());
    else { s.bullets.push(plain(t.trim())); open = true; }
  }
  return out;
}

// What is new in build `b` for this page: its notes' sections this build's
// notes lack (at most five, newest first), as text; '' when there are none
// or they could not be read.
async function whatsNew(b) {
  try {
    const get = async (u) => { const r = await fetch(u); if (!r.ok) throw new Error(String(r.status)); return r.text(); };
    const [theirs, mine] = await Promise.all([get(new URL(`../${b}/update-notes.md`, import.meta.url)), get(new URL('./update-notes.md', import.meta.url))]);
    const had = new Set(noteSections(mine).map((s) => s.title));
    const news = noteSections(theirs).filter((s) => !had.has(s.title)).slice(0, 5);
    return news.map((s) => `${s.title}\n${s.bullets.map((x) => `• ${x}`).join('\n')}`).join('\n\n');
  } catch {
    return '';
  }
}

const whatsNewText = (news) => (news ? '\n\n' + T('update.news', 'What\'s new:') + '\n' + news : '');
const LATER = () => T('later', 'Later');

async function checkUpdate(force) {
  if (!BUILD) return null; // not a built page (no v/<build>/): nothing to compare
  if (!force && Date.now() - asked < 10000) return latest;
  asked = Date.now();
  try {
    const r = await fetch(new URL('../../version.json', import.meta.url), { cache: 'no-store' });
    if (!r.ok) return latest;
    latest = (await r.json()).build || null;
  } catch {
    return latest; // offline, or the host is down: nothing to say
  }
  if (!notices) return latest;
  if (!latest || latest === BUILD) {
    notices.notice('update');
    return latest;
  }
  const untouched = !started && !$('iso').files.length && !$('iso2002').files.length;
  if (session.get('reloadedFor') === latest) {
    // reloaded for it once already and still this build: something between
    // here and the server keeps the old page
    const build = latest;
    problem('stale-page', () => T('update.stale', 'This page is build {mine}, and the server\'s is {theirs}; a reload did not bring it. Something between the browser and the server may be keeping the old page: try a hard reload (Ctrl+F5, or Ctrl+Shift+R).', { mine: BUILD, theirs: build }));
    return latest;
  }
  if (untouched) {
    session.set('reloadedFor', latest);
    location.reload();
    return latest;
  }
  if (!noticesOn()) {
    notices.notice('update');
    return latest;
  }
  if (!later || later.build !== latest || Date.now() >= later.until) {
    const news = await whatsNew(latest);
    if (started) updateInGame(latest, news);
    else {
      notices.notice('update', '', () => T('update', 'A new version of the client is out.') + whatsNewText(news), [
        [() => T('reload', 'Reload'), () => { session.set('reloadedFor', latest); location.reload(); }, true],
        [LATER, () => { later = { build: latest, until: Date.now() + LATER_MS }; notices.notice('update'); }],
      ]);
    }
  }
  return latest;
}
// The game is running: a new build never takes the page by itself (the owner,
// 2026-12-20: players dropped mid-game as each build came out, the notice's
// Reload a tap away on a phone's screen). One short line says a new version
// is ready, to load when the player is ready; Reload asks once more before it
// leaves the game, What's new opens the notes, Later puts it away.
function updateInGame(b, news, open) {
  const ready = () => T('update.ready', 'A new version is ready \u2014 reload when you are ready.');
  const later_ = [LATER, () => { later = { build: b, until: Date.now() + LATER_MS }; notices.notice('update'); }];
  const reload = [() => T('reload.ask', 'Reload\u2026'), () => notices.notice('update', '', () => T('update.sure', 'Reload now? It leaves the game, and you sign in again.'), [
    [() => T('reload.now', 'Reload now'), () => { session.set('reloadedFor', b); location.reload(); }],
    [() => T('not-yet', 'Not yet'), () => updateInGame(b, news)],
  ])];
  const acts = news && !open ? [reload, [() => T('update.show', 'What\u2019s new'), () => updateInGame(b, news, true)], later_] : [reload, later_];
  notices.notice('update', '', () => ready() + (open ? whatsNewText(news) : ''), acts);
}
// Update Notices, as the client keeps them (on until the client is loaded,
// or if it cannot say).
function noticesOn() {
  // (before the game starts, off its settings' file: asked then, the client
  // would have read its settings before a language picked here is in them)
  if (!started) return window.eqoaLang.option('update_notices') !== 'off';
  if (!clientReady) return true;
  try { return update_notices(); } catch { return true; }
}
window.eqoaCheckUpdate = () => checkUpdate(true);
setInterval(checkUpdate, 60000);
document.addEventListener('visibilitychange', () => { if (document.visibilityState === 'visible') checkUpdate(); });
addEventListener('pageshow', (e) => { if (e.persisted) checkUpdate(); });

// ---- a hidden page: no animation frames come, and the browser holds the
// page's timers back, so the game would stop and the server let its session
// go (F3 20261025-175001). A worker's timer (tick.js) is not held back: while
// the page is hidden it ticks at the game's 30 frames a second, and each tick
// runs a frame of the game with nothing drawn (web::hidden_tick), its sound
// and its network going on. A frozen page (the browser's own choice, on low
// memory or a laptop asleep) runs nothing at all.

window.eqoaHiddenTicks = 0;
function hiddenTicker() {
  let ticker;
  try {
    ticker = new Worker(new URL('tick.js', import.meta.url));
  } catch (e) {
    console.log(`no ticker for a hidden page (${e}): the game stops while the page is hidden`);
    return;
  }
  ticker.onmessage = () => {
    window.eqoaHiddenTicks++; // for web/pagetest.py
    try { hidden_tick(); } catch { /* the client stopped: its notice says so */ }
    // the frame runs in a microtask hidden_tick queued (winit's); this one
    // comes after it, and only then the next tick (tick.js)
    queueMicrotask(() => ticker.postMessage('done'));
  };
  const tell = () => ticker.postMessage(document.hidden);
  document.addEventListener('visibilitychange', tell);
  tell();
}

checkGraphics();
const ready = init({ module_or_path: wasmModule });
ready.then((wasm) => {
  wasmMemory = wasm && wasm.memory;
  clientReady = true;
  hiddenTicker();
  status(() => T('status.ready', 'ready'));
}).catch(async (e) => {
  if (!SIMD) {
    status(() => T('status.cannot', 'this browser cannot run the game: no {what}', { what: WASM ? 'WebAssembly SIMD' : 'WebAssembly' }));
    problem(WASM ? 'simd' : 'wasm', () => game(WASM ? NO_SIMD : NO_WASM));
    return;
  }
  // an older visit's page, its scripts still kept by the browser and its client
  // gone from the site: it loads the newest by itself (index.html)
  if (window.eqoaStale && await window.eqoaStale()) return;
  status(() => T('status.failed', 'could not load the client: {why}', { why: game(String(e)) }));
  problem('load', () => T('load.client', 'The client did not load ({why}). Reload the page.', { why: game(String(e)) }));
});
