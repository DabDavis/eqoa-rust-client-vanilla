// The game's own file of a language picked on the page (main.js's
// languageReady; imported then alone), fetched before the game starts so that
// this start is in it: the client itself fetches one as it starts and plays in
// it from the next on. As crates/eqoa/src/langpack.rs's page half has it: off
// the list beside the page (lang/languages.txt), held to the size and the
// SHA-256 named there, kept in this origin's storage as `eqoa.lang.<code>`,
// fifteen bits a letter, no other language's beside it. The client checks what
// it finds there again, so what goes wrong here costs one start in English.

const FORMAT = '1'; // crates/lang's file::FORMAT

function letters(b) {
  const out = [];
  const letter = (v) => out.push(0x100 + (v & 0x7fff));
  letter(b.length);
  letter(b.length >> 15);
  let bits = 0, n = 0;
  for (const x of b) {
    bits = (bits << 8 | x) & 0x3fffffff;
    n += 8;
    if (n >= 15) {
      n -= 15;
      letter(bits >> n);
    }
  }
  if (n > 0) letter(bits << (15 - n));
  let s = '';
  for (let k = 0; k < out.length; k += 8192) s += String.fromCharCode(...out.slice(k, k + 8192));
  return s;
}

export async function fetchLanguage(code) {
  const key = `eqoa.lang.${code}`;
  if (localStorage.getItem(key)) return; // (a newer one is the client's to look for)
  const base = new URL('lang/', location.href.split(/[?#]/)[0]);
  // a slow or silent host does not hold the game up
  const signal = AbortSignal.timeout(20000);
  const get = async (name) => {
    const r = await fetch(new URL(name, base), { cache: 'no-cache', signal });
    if (!r.ok) throw new Error(`${name}: ${r.status}`);
    return r;
  };
  const row = (await (await get('languages.txt')).text()).split('\n').map((l) => l.trim().split(/\s+/)).find((f) => f[0] === code && f[4] === FORMAT);
  if (!row || !/^[\w-][\w.-]*$/.test(row[1])) throw new Error('there is no file of it yet');
  const b = new Uint8Array(await (await get(row[1])).arrayBuffer());
  const sum = Array.from(new Uint8Array(await crypto.subtle.digest('SHA-256', b)), (x) => x.toString(16).padStart(2, '0')).join('');
  if (b.length !== Number(row[2]) || sum !== row[3].toLowerCase()) throw new Error(`${row[1]} is not the file the list names`);
  for (const k of Object.keys(localStorage)) if (k.startsWith('eqoa.lang.')) localStorage.removeItem(k);
  localStorage.setItem(key, letters(b));
}
