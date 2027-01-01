// The hidden input's half of typing (main.js, "A phone's or a tablet's own
// keyboard" to the page's side buttons), run against a page of stand-ins:
//   node web/typedtest.mjs
// What a browser's own input method sends was written down from the UI Events
// and Input Events specs; a real one is still to be tried by hand.
import { readFileSync } from 'node:fs';
import { strict as assert } from 'node:assert';

const src = readFileSync(new URL('./main.js', import.meta.url), 'utf8');
const from = src.indexOf("const typed = document.createElement('input');");
const to = src.indexOf('// The mouse\'s side buttons');
assert(from > 0 && to > from, 'main.js moved: mend the marks here');
const part = src.slice(from, to);

function page({ languages, letters }) {
  const log = [];
  const doc = { activeElement: null, body: { append() {} }, getSelection: () => ({ isCollapsed: true }) };
  const element = (name) => {
    const on = {};
    const el = {
      name, value: '', style: {}, on, width: 640, setAttribute() {}, setSelectionRange() {},
      getBoundingClientRect: () => ({ left: 10, top: 20, width: 320, height: 240 }),
      addEventListener: (t, f) => (on[t] ??= []).push(f),
      focus() { if (doc.activeElement !== el) { doc.activeElement = el; fire(el, 'focus', {}); } },
      dispatchEvent: (e) => log.push(`${e.type} ${e.shiftKey ? 'shift+' : ''}${e.key}`),
    };
    return el;
  };
  const fire = (el, type, e) => {
    const ev = { type, target: el, stopped: false, prevented: false, isComposing: false, keyCode: 0, stopImmediatePropagation() { ev.stopped = true; }, preventDefault() { ev.prevented = true; }, ...e };
    for (const f of win[type] ?? []) f(ev);
    if (!ev.stopped) for (const f of el.on[type] ?? []) f(ev);
    return ev;
  };
  const win = {};
  const canvas = element('canvas');
  const typed = element('typed');
  doc.createElement = () => typed;
  const window = {};
  const shown = [];
  const scope = {
    document: doc, window, navigator: { languages, language: languages[0] }, location: { search: '' }, $: () => canvas,
    addEventListener: (t, f) => (win[t] ??= []).push(f), onCanvas: (t, f) => (canvas.on[t] ??= []).push(f),
    KeyboardEvent: class { constructor(type, o) { Object.assign(this, { type, ...o }); } }, HTMLCanvasElement: class {},
    requestAnimationFrame: (f) => f(), setTimeout: (f) => f(), clientReady: true,
    field_up: () => true, field_text: () => '', field_paste() {}, field_cut() {}, chat_copy_text: () => null, chat_copied() {},
    field_letters: () => letters, field_compose: (t) => shown.push(t), field_caret: () => [100, 50, 2, 20],
  };
  new Function(...Object.keys(scope), part)(...Object.values(scope));
  canvas.focus();
  const input = (v, isComposing = false) => { typed.value = v; fire(typed, 'input', { isComposing }); };
  return { window, doc, canvas, typed, log, shown, key: (k, o = {}) => fire(doc.activeElement, 'keydown', { key: k, ...o }), up: (k, o = {}) => fire(doc.activeElement, 'keyup', { key: k, ...o }), input, fire, touch: () => fire(canvas, 'pointerdown', { pointerType: 'touch' }), click: () => fire(canvas, 'pointerdown', { pointerType: 'mouse' }) };
}
const REST = '    ';
const downs = (p) => p.log.filter((l) => l.startsWith('keydown')).map((l) => l.slice(8));

// Japanese on a computer: the input has the keys, the text is shown as it is
// made and typed once, and the keys of making it stay out of the game
{
  const p = page({ languages: ['ja'], letters: true });
  p.window.eqoaWantText(true);
  assert.equal(p.doc.activeElement.name, 'typed');
  p.fire(p.typed, 'compositionstart', {});
  assert.equal(p.typed.style.left, '60px', 'at the caret');
  p.key('Process', { isComposing: true, keyCode: 229 });
  p.input(`${REST}に`, true);
  p.input(`${REST}日本`, true);
  p.key('Enter', { isComposing: true, keyCode: 229 });
  assert.deepEqual([downs(p), p.shown], [[], ['に', '日本']]);
  p.fire(p.typed, 'compositionend', { data: '日本' });
  assert.deepEqual(downs(p), ['日', '本']);
  assert.equal(p.shown.at(-1), '');
  p.input(REST); // Firefox's own input event after it
  p.key('Enter', { keyCode: 13, shiftKey: true });
  p.up('w');
  assert.deepEqual(p.log.slice(-2), ['keydown shift+Enter', 'keyup w']);
  assert.deepEqual(downs(p), ['日', '本', 'shift+Enter']);
  p.click();
  assert.equal(p.doc.activeElement.name, 'typed', 'a click on the game leaves it the keys');
  p.window.eqoaWantText(false);
  assert.equal(p.doc.activeElement.name, 'canvas');
}
// an accent, a letter, Backspace
{
  const p = page({ languages: ['pl', 'en'], letters: true });
  p.window.eqoaWantText(true);
  p.input(`${REST}ł`);
  p.key('Backspace');
  assert.deepEqual(downs(p), ['ł', 'Backspace']);
}
// English (the control): the canvas keeps the keys, till a dead key comes
{
  const p = page({ languages: ['en-US', 'en'], letters: true });
  p.window.eqoaWantText(true);
  assert.equal(p.doc.activeElement.name, 'canvas');
  assert(!p.key('a').stopped);
  assert(p.key('Dead').stopped);
  assert.equal(p.doc.activeElement.name, 'typed');
}
// a name's box, and no box (the controls)
{
  const p = page({ languages: ['ja'], letters: false });
  p.window.eqoaWantText(true);
  assert(!p.key('Dead').stopped);
  assert.equal(p.doc.activeElement.name, 'canvas');
}
// a phone's keyboard as it was: a word shown as it is typed, Enter in a plain
// one sends; not in one of another alphabet, whose Enter is its method's
{
  const p = page({ languages: ['ja'], letters: true });
  p.touch();
  p.window.eqoaWantText(true);
  p.typed.focus();
  p.input(`${REST}he`, true);
  p.input(`${REST}hey`, true);
  p.key('Enter', { isComposing: true, keyCode: 229 });
  assert.deepEqual(downs(p), ['h', 'e', 'y', 'Enter']);
  p.fire(p.typed, 'compositionend', { data: 'hey' });
  p.input(`${REST}に`, true);
  p.key('Enter', { isComposing: true, keyCode: 229 });
  p.input(`${REST}😀`, false);
  assert.deepEqual(downs(p).slice(4), ['に', 'Backspace']);
  assert.deepEqual(p.shown, []);
}
console.log('typed: ok');
