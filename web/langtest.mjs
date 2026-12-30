// The page's texts in its other languages (page-<code>.json), held to the
// English in the page itself (index.html, main.js, notices.js):
//   node web/langtest.mjs [<file for the English, {id: text}>]
// Every text has its translation with the same holes ({file}) and the same
// marks (<1>...</1>), none is of a text that is gone, and each line of the
// client's own ("=<English>") is still one it says. And every script of the
// page's parses, as the module it is: a quote left bare in a text is a page
// that loads nothing (`node --check main.js` passes it: a .js with an import in
// it is not judged).
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const here = new URL('./', import.meta.url);
const read = (f) => readFileSync(new URL(f, here), 'utf8');
const html = read('index.html');
const js = [read('main.js'), read('notices.js')].join('\n');
const bad = [];
const en = {};
const add = (id, text) => {
  if (en[id] !== undefined && en[id] !== text) bad.push(`${id}: two English texts`);
  en[id] = text;
};
const value = (literal) => new Function(`return ${literal}`)();
const STRING = String.raw`'(?:[^'\\\n]|\\.)*'`;
// an element's text, its own children marked by their number
const marked = (inner) => { let n = 0; return inner.replace(/<(\w+)[^>]*>([^<]*)<\/\1>/g, (_, t, x) => `<${++n}>${x}</${n}>`); };
for (const m of html.matchAll(/<(\w+)[^>]*\sdata-t="([\w.-]+)"[^>]*>(.*?)<\/\1>/g)) add(m[2], marked(m[3]));
for (const m of html.matchAll(new RegExp(String.raw`dataset\.t = '([\w.-]+)';\s*g\.querySelector\('[^']*'\)\.(?:textContent|innerHTML) = (${STRING})`, 'g'))) add(m[1], marked(value(m[2])));
for (const m of (html + js).matchAll(new RegExp(String.raw`\bT\('([\w.-]+)',\s*(${STRING})`, 'g'))) add(m[1], value(m[2]));
const calls = (html + js).match(/\bT\('/g).length;
const found = [...(html + js).matchAll(new RegExp(String.raw`\bT\('[\w.-]+',\s*${STRING}`, 'g'))].length;
if (calls !== found) bad.push(`${calls - found} T(...) calls this test cannot read`);
const manifest = JSON.parse(read('manifest.json'));
en['manifest.description'] = manifest.description;

const rust = [];
const walk = (d) => { for (const e of readdirSync(d, { withFileTypes: true })) { const u = new URL(e.name + (e.isDirectory() ? '/' : ''), d); if (e.isDirectory()) walk(u); else if (e.name.endsWith('.rs')) rust.push(readFileSync(u, 'utf8')); } };
walk(new URL('../crates/eqoa/src/', here));
// (as written: a quote in a string has its backslash; a line may start with a capital put there)
const said = [js, read('worlds.js'), ...rust].join('\n').replace(/\\(['"])/g, '$1').toLowerCase();

const holes = (t) => (t.match(/\{\w+\}|<\/?\d+>/g) || []).sort().join(' ');
const langs = readdirSync(here).map((f) => (/^page-(.+)\.json$/.exec(f) || [])[1]).filter(Boolean);
const lines = new Set();
for (const code of langs) {
  const to = JSON.parse(read(`page-${code}.json`));
  for (const id of Object.keys(en)) {
    if (typeof to[id] !== 'string' || !to[id].trim()) bad.push(`${code}: ${id} is not translated`);
    else if (holes(to[id]) !== holes(en[id])) bad.push(`${code}: ${id}: ${holes(en[id])} became ${holes(to[id])}`);
  }
  for (const id of Object.keys(to)) {
    if (id[0] !== '=') {
      if (!(id in en)) bad.push(`${code}: ${id} is not in the page any more`);
      continue;
    }
    lines.add(id);
    if (holes(to[id]) !== holes(id.slice(1))) bad.push(`${code}: ${id}: its holes became ${holes(to[id])}`);
    for (const part of id.slice(1).split(/\{\w+\}|(?<=[.:]) /).map((p) => p.trim())) if (part.length > 3 && !said.includes(part.toLowerCase())) bad.push(`${code}: the client does not say ${JSON.stringify(part)}`);
  }
  const kept = (manifest.description_localized || {})[code];
  if ((kept && kept.value) !== to['manifest.description']) bad.push(`${code}: manifest.json's description_localized is not page-${code}.json's`);
}
for (const code of langs) {
  const to = JSON.parse(read(`page-${code}.json`));
  for (const id of lines) if (!to[id]) bad.push(`${code}: ${id} is not translated`);
}
const dir = mkdtempSync(join(tmpdir(), 'langtest-'));
for (const f of readdirSync(here).filter((f) => f.endsWith('.js'))) {
  const copy = join(dir, f.replace(/\.js$/, '.mjs'));
  writeFileSync(copy, read(f));
  const { status, stderr } = spawnSync(process.execPath, ['--check', copy], { encoding: 'utf8' });
  if (status !== 0) bad.push(`${f} does not parse: ${/SyntaxError.*/.exec(stderr) || stderr.slice(0, 200)}, line ${(/\.mjs:(\d+)/.exec(stderr) || [])[1]}`);
}
rmSync(dir, { recursive: true });
if (process.argv[2]) writeFileSync(process.argv[2], JSON.stringify({ ...en, ...Object.fromEntries([...lines].map((l) => [l, l.slice(1)])) }, null, 1) + '\n');
for (const b of bad) console.log(b);
console.log(`${Object.keys(en).length} texts and ${lines.size} lines of the client's in ${langs.join(', ')}: ${bad.length ? bad.length + ' problems' : 'all there'}`);
process.exit(bad.length ? 1 : 0);
