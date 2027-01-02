// node web/warmtest.mjs: warm.js's rehearsal over a stand-in for WebGL2
// that counts what would have made the page wait, and one for WebGPU.
import assert from 'node:assert';

let waits = 0;
class WebGL2RenderingContext {
  constructor(parallel) { this.parallel = parallel; this.built = false; this.gone = []; this.lost = false; }
  isContextLost() { return this.lost; }
  getExtension() { return this.parallel ? {} : null; }
  getShaderParameter() { waits++; return true; }
  getShaderInfoLog() { waits++; return 'x'; }
  linkProgram(p) { p.linked = true; }
  getProgramParameter(p, q) { if (q === 0x91b1) return this.built; waits++; return true; }
  getProgramInfoLog() { waits++; return 'x'; }
  useProgram() { waits++; }
  getUniformBlockIndex() { waits++; return 3; }
  uniformBlockBinding() { waits++; }
  getUniformLocation() { waits++; return {}; }
  uniform1i() { waits++; }
  deleteProgram(p) { this.gone.push(p); }
}
let gl;
globalThis.window = { WebGL2RenderingContext };
globalThis.document = { getElementById: () => ({ getContext: () => gl }) };
const { step, begin, end } = await import('./warm.js');

// a program as wgpu makes one, then dropped
const make = () => {
  const p = {};
  assert.equal(gl.getShaderParameter({}, 0x8b81), true);
  gl.linkProgram(p);
  assert.equal(gl.getProgramParameter(p, 0x8b82), true);
  gl.getProgramInfoLog(p); gl.useProgram(p); gl.uniformBlockBinding(p, gl.getUniformBlockIndex(p, 'a'), 1);
  gl.uniform1i(gl.getUniformLocation(p, 'b'), 2);
  return p;
};

// without the extension: made as ever
gl = new WebGL2RenderingContext(false);
assert.equal(step('water'), 'make');

gl = new WebGL2RenderingContext(true);
const own = WebGL2RenderingContext.prototype.linkProgram;
assert.equal(step('water'), 'rehearse');
begin('water');
const p = make();
gl.deleteProgram(p);
end();
assert.equal(waits, 0, 'the rehearsal waited');
assert.ok(p.linked, 'the browser was not given it');
assert.equal(gl.gone.length, 0, 'let go before it was built');
assert.equal(WebGL2RenderingContext.prototype.linkProgram, own, "the browser's own functions are not back");
assert.equal(step('water'), 'wait');
gl.built = true;
assert.equal(step('water'), 'make');
assert.deepEqual(gl.gone, [p], 'kept for good');
assert.equal(step('water'), 'make', 'once built, always');
assert.equal(step('water over other lights'), 'rehearse');
make();
assert.ok(waits > 0, 'in earnest the browser is asked');
// a context lost while it was waited for
begin('lost'); make(); end();
gl.built = false; gl.lost = true;
assert.equal(step('lost'), 'make');

// WebGPU: no WebGL2 context on the canvas
gl = null;
const asked = [];
let lose;
class GPUDevice {
  constructor() { this.lost = new Promise((r) => { lose = r; }); }
  createRenderPipeline() { return 'now'; }
  createRenderPipelineAsync(d) { return new Promise((yes, no) => asked.push({ d, yes, no })); }
}
globalThis.window.GPUDevice = GPUDevice;
const device = new GPUDevice();
const turn = () => new Promise((r) => { setImmediate(r); });
assert.equal(step('water'), 'rehearse');
begin('water');
device.createRenderPipeline('a');
device.createRenderPipeline('b');
end();
assert.equal(device.createRenderPipeline('c'), 'now', "the browser's own is not back");
assert.deepEqual(asked.map((x) => x.d), ['a', 'b']);
asked[0].yes('A');
await turn();
assert.equal(step('water'), 'wait', 'one is not built');
asked[1].no(new Error('refused'));
await turn();
assert.equal(step('water'), 'make');
lose();
await turn();
assert.equal(step('water'), 'rehearse', 'another device has none of it');
console.log('ok');
process.exit(0);
