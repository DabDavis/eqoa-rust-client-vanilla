// The game's clock while its page is hidden (main.js): a hidden page gets no
// animation frames, and the browser holds its own timers back (to once a
// second, then once a minute after five minutes), but not a worker's. Told
// true, this posts a tick at the game's 30 frames a second until told false;
// each tick runs a frame of the game with nothing drawn (web::hidden_tick),
// so its network keeps the session (F3 20261025-175001).
//
// One tick at a time: the next goes once the page has said `done` to the
// last, and REST ms after it. Posted every 33 ms whatever the page was at,
// they stood in line when its frames took longer (a hidden page is given
// less of the processor, more so with other windows of the game in front),
// and what the server sent stood in the same line behind them, later by the
// second until the server let the session go (Live petition 7704).
const REST = 10;
let timer = null;
let due = false; // a tick's time has come
let out = false; // the page is at one
let from = 0; // no tick before this

function go() {
  if (!due || out || performance.now() < from) return;
  due = false;
  out = true;
  postMessage(0);
}

onmessage = ({ data }) => {
  if (data === 'done') {
    out = false;
    from = performance.now() + REST;
    setTimeout(go, REST + 1);
  } else if (data && timer === null) {
    timer = setInterval(() => { due = true; go(); }, 33);
  } else if (!data && timer !== null) {
    clearInterval(timer);
    timer = null;
    due = false;
  }
};
