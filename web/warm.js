// Drawing programs built by the browser while the game goes on, before the
// client asks for them (web/main.js imports this before the client's eqoa.js).
//
// On WebGL2, wgpu's GL backend links a program and asks at once whether that went well
// (wgpu-hal-30.0.1 src/gles/device.rs:527 link_program, :535
// get_program_link_status), and the page stands still until the browser's
// Direct3D has compiled it: 3 to 5 seconds for each of Improved Water's, some
// 20 in all the first time it was turned on. With
// KHR_parallel_shader_compile the browser compiles several at once and off
// the page, for whoever does not ask; and a program it has built once it
// gives again in some 30 ms. (A browser without the extension has no rehearsal: the
// client makes them as it always did.)
//
// On WebGPU wgpu makes a pipeline with createRenderPipeline, which answers at
// once; but the first frame that draws with it waits for it, some 7 seconds
// for the water's. createRenderPipelineAsync has the browser build it
// beforehand, and the same pipeline asked for again while that one is kept is
// that one.
//
// So the client makes them twice (crates/eqoa/src/web/mod.rs's `warm`, as
// `viewer.rs` has it for the water). First as a rehearsal, between `begin`
// and `end`: the sources go to the browser as they would, but every question
// that would wait for the answer is answered here (it compiled, it linked, no
// uniform is where you ask), and the client drops what it made; the programs
// are kept here until the browser has done with them (`step` says so). Then in
// earnest, out of the browser's memory. Outside a rehearsal the browser's own
// functions are in place.

const COMPLETION_STATUS = 0x91b1;
const COMPILE_STATUS = 0x8b81;
const LINK_STATUS = 0x8b82;
// a browser that never says it is done is not waited for
const PATIENCE_MS = 90000;

// what has been rehearsed on a WebGL2 context: key -> { programs, since }
const rehearsed = new WeakMap();
// and on WebGPU's device: key -> { left, kept, since }
const onDevice = new Map();
let now = null;

function context() {
  const canvas = document.getElementById('eqoa');
  // (the context it has: none is made by asking for the kind it is of)
  return canvas && window.WebGL2RenderingContext ? canvas.getContext('webgl2') : null;
}

const webgpu = () => !!(window.GPUDevice && window.GPUDevice.prototype.createRenderPipelineAsync);

// WebGPU's: the pipelines asked for are built beside the game, and kept.
function beginOnDevice(key) {
  const proto = window.GPUDevice.prototype;
  const own = { createRenderPipeline: proto.createRenderPipeline };
  const entry = { left: 0, kept: [], since: performance.now() };
  proto.createRenderPipeline = function createRenderPipeline(d) {
    entry.left++;
    // (one refused is refused again in earnest, where the client is told)
    proto.createRenderPipelineAsync.call(this, d).then((p) => entry.kept.push(p), () => {}).finally(() => { entry.left--; });
    // a device lost is another's to start again on
    if (!entry.lost) entry.lost = this.lost.then(() => onDevice.clear());
    return {};
  };
  now = { proto, own };
  onDevice.set(key, entry);
}

function stepOnDevice(key) {
  const known = onDevice.get(key);
  if (!known) return 'rehearse';
  if (known.left && performance.now() - known.since < PATIENCE_MS) return 'wait';
  // (kept till the client has made its own of them)
  setTimeout(() => { known.kept = []; }, 10000);
  return 'make';
}

// Stand-ins for the calls wgpu makes a pipeline with that would wait.
function standIns(own, programs) {
  return {
    getShaderParameter(s, q) { return q === COMPILE_STATUS ? true : own.getShaderParameter.call(this, s, q); },
    getShaderInfoLog() { return ''; },
    linkProgram(p) { programs.push(p); own.linkProgram.call(this, p); },
    getProgramParameter(p, q) { return q === LINK_STATUS ? true : own.getProgramParameter.call(this, p, q); },
    getProgramInfoLog() { return ''; },
    useProgram() {},
    getUniformBlockIndex() { return 0; },
    uniformBlockBinding() {},
    getUniformLocation() { return null; },
    uniform1i() {},
    // kept till it is built (`step`)
    deleteProgram(p) { if (!programs.includes(p)) own.deleteProgram.call(this, p); },
  };
}

// What the client is to do about the programs it calls `key`: 'rehearse' them
// now (between `begin` and `end`), 'wait' (they are being built) or 'make'
// them.
export function step(key) {
  const gl = context();
  if (!gl) return webgpu() ? stepOnDevice(key) : 'make';
  const parallel = gl && !gl.isContextLost() && gl.getExtension('KHR_parallel_shader_compile');
  if (!parallel) return 'make';
  const known = rehearsed.get(gl)?.get(key);
  if (!known) return 'rehearse';
  if (known.programs.length && performance.now() - known.since < PATIENCE_MS
    && !known.programs.every((p) => gl.getProgramParameter(p, COMPLETION_STATUS))) return 'wait';
  for (const p of known.programs) gl.deleteProgram(p);
  known.programs = [];
  return 'make';
}

export function begin(key) {
  const gl = context();
  if (now) return;
  if (!gl) { if (webgpu()) beginOnDevice(key); return; }
  const proto = window.WebGL2RenderingContext.prototype;
  const own = {};
  const programs = [];
  const stand = standIns(own, programs);
  for (const name of Object.keys(stand)) own[name] = proto[name];
  Object.assign(proto, stand);
  now = { proto, own };
  if (!rehearsed.has(gl)) rehearsed.set(gl, new Map());
  rehearsed.get(gl).set(key, { programs, since: performance.now() });
}

export function end() {
  if (now) Object.assign(now.proto, now.own);
  now = null;
}

window.eqoaWarm = (what, key) => (what === 'step' ? step(key) : what === 'begin' ? begin(key) : end());
