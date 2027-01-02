#!/usr/bin/env python3
"""pagetest -- the page's own behaviour, in a headless Chromium: updates,
notices and what the page catches.

Serves a copy of web/dist (build.sh's output), then plays deploys against an
open page by writing new builds and version.json under it:

  update    an untouched page reloads into a new build at once; one with a
            disc picked is told, with what is new in it (the sections of its
            update notes the page's lack), and Later holds for its while
            (`?later=`) or until a newer build; Reload
            brings the newest; a reload that still brings the old page is a
            problem, not a second reload
  crash     the client stopping (web::crash) is a notice to reload by, and
            one only
  gpuguard  WebGPU's calls on a device the browser throws from as Safari's
            does once its graphics process is gone (gpuguard.js's simulate)
            give stand-ins, not the InvalidStateError: the device's buffers,
            encoders, passes, textures and queue, the client told once; a
            device that threw nothing is called as before, and another error
            (a TypeError) is thrown as before (the controls). Run alone with
            --only gpuguard
  missing   a page whose build is gone (an older visit's, kept by the browser)
            loads itself again, once; if that brings the same page, its
            status line says so. Alone: --only missing
  hidden    a hidden page's game is ticked at 30 frames a second (tick.js, a
            worker's timer, which a hidden page's own are not), a shown one's
            not at all; a slow one is given one tick at a time, so what the
            server sends does not wait behind them. Alone: --only hidden
  disc      the disc is named when picked (with a second image in --other-iso)
  worlds    a server's own world (go-eqoa-server's one-zone Aviak Village,
            its sizes and CRCs) is built off the disc picked in the page's
            worker into the origin's private storage, saying how far it came,
            the worker's heap under 64 MB; the next time
            found kept; a copy damaged since is built again; another disc's
            zone is refused and nothing kept under its name; a page without
            the storage (a stand-in: none) cannot keep one
  2002      the 2002 disc (--iso-2002) is taken in the second input, the
            Frontiers disc there refused; F9's ask opens its picker inside
            the key's activation (not without one) and puts up its notice,
            whose button opens it again and takes the disc picked
  remember  with Remember ticked a disc's handle is kept (a file of the
            origin's own storage stands in for one): the next visit puts it
            back in its input, or offers it on a button when the browser must
            ask; unticked it is forgotten; a file moved since is said so; a
            ticked click opens the picker that can be remembered; ticked
            after a pick, that picker opens at once (or a button offers it);
            Start asks the browser for a kept disc in its click; a picker
            that can't start in the kept folder opens without it (the picker
            is a stand-in: the real one can't be driven headless)
  typed     while the client says an edit box has the keys, a touch puts
            the focus in the page's input (a phone's own keyboard comes up
            with it), and what is typed there comes to the canvas as key
            events, none of it kept; with none, a touch puts no keyboard up
  spellfx   the community page (spellfx.html): the server's spells (a
            stand-in answers <api>/spells), filtered by class and by a
            stand-in visual; a pick needs a spell and a visual; the pick is
            sent as the server takes it, a refusal said, the name kept for the
            next visit; a cast lands by the spell (a harmful one at a second
            human, never the dummy), or on the caster and a second human at
            once, kept; W and S step through the visuals from the page and
            from the preview, not while typing; the game's page links it (the
            preview and the disc's visuals are drive's: a visual list is
            handed over as the preview sends it)
  fullscreen  Start puts the page full screen in its click where it can stay
            so: a computer whose browser keeps Escape for the game (Keyboard
            Lock), Escape locked; a touch device, where a touch on the game
            puts it back once it is left, not while an edit box has the
            keyboard (the touch puts that up). Not without Keyboard Lock (a
            stand-in), not with another window of the game open, not on an
            iPhone; a computer's left stays left at a click
  install   the page names its build's manifest, Chromium finds nothing in
            the way of installing it (a page without one: errors), the icons
            are PNGs in the build; the card's button (a stand-in offer) asks
            the browser's prompt, and says what came of it; a
            browser that has not offered it: nothing on a computer, its menu
            on a phone (Firefox's named), the Home Screen on an iPhone; none
            of it started as the app
  software  a browser drawing without the graphics card (a stand-in: no
            WebGPU, WebGL2 naming Windows' Microsoft Basic Render Driver; then
            the client's graphics line naming it) is told so on the card's
            line, in a notice (once) and on the status line in the world; a
            graphics card is not
  simd      a browser whose WebAssembly has no SIMD (a stand-in: the page's
            probe refused) is told which browsers run the game, on the status
            line and in a notice with nothing to reload by, and the client is
            not fetched; with SIMD the client loads and no such notice

Each check has its negative control. Needs the `websockets` package.

    web/build.sh && web/pagetest.py --iso run/eqoa.iso
    web/pagetest.py --serve --http-port 8794   # the site alone, for drive.py --base
"""
import argparse, asyncio, functools, http.server, json, os, re, shutil, socketserver, subprocess, sys, tempfile, threading, time, urllib.request
from pathlib import Path

import websockets

HERE = Path(__file__).resolve().parent

# what the community page's server (go-eqoa-server's account service) answers
# at <api>/spells, four spells of four classes, three still on a stand-in (Test Bolt's visual is set)
SPELLFX_SPELLS = [
    {"id": 1, "name": "Test Bolt", "level": 3, "classes": [13], "line": "Target, Decrease Hitpoints by 10", "harmful": True,
     "target": "Target", "cast": 2.0, "visual": "0x11111111", "standin": False},
    {"id": 2, "name": "Test Heal", "level": 1, "classes": [9, 7], "line": "Target, Increase HP by 20", "harmful": False,
     "target": "Target", "cast": 1.5, "visual": "0x22222222", "standin": True, "kind": "heal"},
    {"id": 3, "name": "Test Ward", "level": 5, "classes": [9], "line": "Self, Increase AC by 5, 30min", "harmful": False,
     "target": "Self", "cast": 3.0, "visual": "0x33333333", "standin": True, "kind": "buff"},
    {"id": 4, "name": "Test Tap", "level": 8, "classes": [11], "line": "Target, Drain HP by 30", "harmful": True,
     "target": "Target", "cast": 2.5, "visual": "0x44444444", "standin": True, "kind": "damage", "got": "master class", "master": "Lich"},
]
SPELLFX_API = "/eqoa/account/api/spellfx"


class Site:
    """A copy of web/dist to play deploys on."""

    def __init__(self, dist):
        tmp = Path("~/.cache/eqoa-rs-web").expanduser()
        tmp.mkdir(parents=True, exist_ok=True)
        self.root = Path(tempfile.mkdtemp(prefix="site-", dir=tmp))
        shutil.copytree(dist, self.root, dirs_exist_ok=True)
        self.first = json.loads((self.root / "version.json").read_text())["build"]
        self.page = (dist / "index.html").read_text()
        # the community page's picks, as its server was sent them
        self.picks = []

    def deploy(self, build, page=True, version=True, notes=None):
        """A build named `build` (a copy of the first's files, `notes` put on
        top of its update notes): its directory, then the page naming it,
        then version.json, as deploy.sh goes."""
        d = self.root / "v" / build
        if not d.exists():
            shutil.copytree(self.root / "v" / self.first, d)
            (d / "build.json").write_text(json.dumps({"build": build, "commit": "test"}))
            if notes:
                old = (d / "update-notes.md").read_text()
                (d / "update-notes.md").write_text(old.replace("\n## ", f"\n{notes}\n## ", 1))
        if page:
            index = self.root / "index.html"
            index.write_text(self.page.replace(f"v/{self.first}/", f"v/{build}/"))
            # each build's page later than the last, as builds are made
            # minutes apart: the server's revalidation goes by whole seconds
            self.made = max(getattr(self, "made", 0), time.time()) + 2
            os.utime(index, (self.made, self.made))
        if version:
            (self.root / "version.json").write_text(json.dumps({"build": build, "commit": "test"}))

    def serve(self, port):
        site = self

        class Handler(http.server.SimpleHTTPRequestHandler):
            extensions_map = {**http.server.SimpleHTTPRequestHandler.extensions_map, ".wasm": "application/wasm", ".js": "text/javascript"}

            def log_message(self, *a):
                pass

            def end_headers(self):
                # as nginx: the page and version.json revalidated, builds kept
                self.send_header("Cache-Control", "public, max-age=31536000, immutable" if self.path.startswith("/v/") else "no-cache")
                super().end_headers()

            def answer_json(self, code, answer):
                data = json.dumps(answer).encode()
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

            def do_GET(self):
                if self.path.split("?")[0] == SPELLFX_API + "/spells":
                    return self.answer_json(200, {"spells": SPELLFX_SPELLS})
                return super().do_GET()

            def do_POST(self):
                route = self.path.split("?")[0]
                body = self.rfile.read(int(self.headers.get("Content-Length", 0)))
                code, answer = 404, {"ok": False, "error": "no such route"}
                if route == SPELLFX_API + "/suggest":
                    code, answer = site.pick(body)
                data = json.dumps(answer).encode()
                self.send_response(code)
                self.send_header("Content-Type", "application/json")
                self.send_header("Content-Length", str(len(data)))
                self.end_headers()
                self.wfile.write(data)

        socketserver.ThreadingTCPServer.allow_reuse_address = True
        httpd = socketserver.ThreadingTCPServer(("127.0.0.1", port), functools.partial(Handler, directory=str(self.root)))
        httpd.daemon_threads = True
        threading.Thread(target=httpd.serve_forever, daemon=True).start()
        return httpd

    def pick(self, body):
        """The community page's pick, checked as its server checks it (the
        contract: a spell, a visual, a name and a note of their lengths);
        the name 'flood' is refused as an address that sent too many."""
        try:
            req = json.loads(body)
        except ValueError:
            return 400, {"error": "bad body"}
        if req.get("name") == "flood":
            return 429, {"error": "Too many picks from here: try again in an hour."}
        ok = (isinstance(req.get("spell"), int) and isinstance(req.get("visual"), str) and req["visual"].startswith("0x")
              and isinstance(req.get("name", ""), str) and len(req.get("name", "")) <= 32
              and isinstance(req.get("note", ""), str) and len(req.get("note", "")) <= 200)
        if not ok:
            return 400, {"error": "a spell, a visual, a name of 32 and a note of 200 at most"}
        self.picks.append(req)
        return 200, {"ok": True, "count": sum(1 for p in self.picks if p["spell"] == req["spell"])}


class Page:
    """One Chromium tab over the DevTools protocol."""

    def __init__(self, ws):
        self.ws, self.seq, self.pending, self.lines = ws, 0, {}, []
        # file choosers the page opened (Page.setInterceptFileChooserDialog)
        self.choosers = []

    async def reader(self):
        async for raw in self.ws:
            m = json.loads(raw)
            if "id" in m and m["id"] in self.pending:
                self.pending.pop(m["id"]).set_result(m.get("result", m.get("error")))
            elif m.get("method") == "Page.fileChooserOpened":
                self.choosers.append(m["params"])
            elif m.get("method") == "Runtime.consoleAPICalled":
                self.lines.append(" ".join(str(x.get("value", x.get("description", ""))) for x in m["params"]["args"]))
            elif m.get("method") == "Runtime.exceptionThrown":
                d = m["params"]["exceptionDetails"]
                self.lines.append("EXCEPTION " + d.get("exception", {}).get("description", d.get("text", "")))

    async def call(self, method, **params):
        self.seq += 1
        fut = asyncio.get_running_loop().create_future()
        self.pending[self.seq] = fut
        await self.ws.send(json.dumps({"id": self.seq, "method": method, "params": params}))
        return await asyncio.wait_for(fut, 30)

    async def js(self, expr):
        r = await self.call("Runtime.evaluate", expression=expr, awaitPromise=True, returnByValue=True)
        return (r or {}).get("result", {}).get("value")

    async def until(self, expr, secs=15):
        end = time.monotonic() + secs
        while time.monotonic() < end:
            try:
                v = await self.js(expr)
            except (asyncio.TimeoutError, websockets.ConnectionClosed):
                v = None
            if v:
                return v
            await asyncio.sleep(0.1)
        return None

    async def open(self, url):
        await self.call("Page.navigate", url=url)
        return await self.ready()

    async def ready(self):
        return await self.until("document.readyState === 'complete' && document.getElementById('status').textContent === 'ready' && window.eqoaBuild")

    async def stay(self):
        """Marks this page: a reload clears the mark (`reloaded`)."""
        await self.js("window.__stay = 1")

    async def stayed(self):
        return await self.js("window.__stay") == 1

    async def reloaded(self):
        return await self.until("!window.__stay && document.readyState === 'complete' && document.getElementById('status').textContent === 'ready' && window.eqoaBuild")

    async def key(self, k, code, vk):
        for kind in ("keyDown", "keyUp"):
            await self.call("Input.dispatchKeyEvent", type=kind, key=k, code=code, windowsVirtualKeyCode=vk)

    async def pick(self, iso, selector="#iso"):
        doc = await self.call("DOM.getDocument")
        node = await self.call("DOM.querySelector", nodeId=doc["root"]["nodeId"], selector=selector)
        await self.call("DOM.setFileInputFiles", nodeId=node["nodeId"], files=[str(Path(iso).resolve())])

    async def gesture(self, expr):
        """`expr` evaluated as from the user's own gesture (its activation)."""
        r = await self.call("Runtime.evaluate", expression=expr, userGesture=True, awaitPromise=True, returnByValue=True)
        return (r or {}).get("result", {}).get("value")


async def oldgpu(a, page, check, base):
    """A WebGPU with no GPUAdapter.info (before Chrome 121): the client died on
    it as the disc was read (reports 2026-11-25 on); it draws on WebGL2."""
    hook = await page.call("Page.addScriptToEvaluateOnNewDocument", source="if (self.GPUAdapter) delete GPUAdapter.prototype.info;")
    await page.open(base)
    has = await page.js("!!navigator.gpu && !('info' in GPUAdapter.prototype)")
    check("the stand-in browser has WebGPU and no adapter info", has is True, str(has))
    said = await page.until("document.getElementById('gfx-state').textContent")
    check("the card says WebGL2 and why", "too old" in (said or ""), str(said))
    if Path(a.iso).exists():
        await page.pick(a.iso)
        await page.until("!document.getElementById('go').disabled")
        await page.gesture("document.getElementById('go').click()")
        on = await page.until("window.eqoaClientGraphics", 60)
        check("the client starts, on WebGL2", "WebGL" in (on or "") or "Gl" in (on or ""), str(on))
        bad = [l for l in page.lines if "reading 'description'" in l]
        check("nothing read the missing info", not bad, "; ".join(bad[:2]))
    await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=hook["identifier"])


async def gpuguard_first(page, check, url):
    """The passes' checks go in at a page's first loss (`armPasses`): a page
    that has had none calls the browser's own, and the first stand-in ever
    made, handed to the real pass and the real bundle being recorded when the
    device died, does nothing already."""
    await page.open(url)
    r = await page.js("""(async () => {
      const g = window.eqoaGpuGuard;
      if (!g || !g.installed || !navigator.gpu) return { skip: 'no WebGPU here' };
      const before = window.eqoaGpuThrew;
      let told = 0;
      window.eqoaGpuThrew = () => told++;
      try {
        const adapter = await navigator.gpu.requestAdapter();
        if (!adapter) return { skip: 'no adapter' };
        const own = () => /native code/.test(Function.prototype.toString.call(GPURenderPassEncoder.prototype.setVertexBuffer));
        const dev = await adapter.requestDevice();
        const out = { losses: g.lossesTold, stubs: g.stubsMade, own: own() };
        const live = dev.createBuffer({ size: 64, usage: GPUBufferUsage.VERTEX });
        const tex = dev.createTexture({ size: [4, 4], format: 'rgba8unorm', usage: GPUTextureUsage.RENDER_ATTACHMENT });
        const enc = dev.createCommandEncoder();
        const rp = enc.beginRenderPass({ colorAttachments: [{ view: tex.createView(), loadOp: 'clear', storeOp: 'store' }] });
        const be = dev.createRenderBundleEncoder({ colorFormats: ['rgba8unorm'] });
        rp.setVertexBuffer(0, live);
        be.setVertexBuffer(0, live);
        g.simulate();
        try {
          // the pass's own calls first: they throw nothing on a dead device
          rp.setVertexBuffer(0, live);
          out.toldByPass = g.lossesTold - out.losses;
          // the first call that throws, its stand-in at once in the same pass
          const late = dev.createBuffer({ size: 64, usage: GPUBufferUsage.VERTEX });
          out.lateStub = g.isStub(late);
          rp.setVertexBuffer(0, late);
          rp.setIndexBuffer(late, 'uint32');
          rp.setBindGroup(0, dev.createBindGroup({}));
          rp.setPipeline(dev.createRenderPipeline({}));
          be.setVertexBuffer(0, late);
          rp.executeBundles([be.finish()]);
          rp.draw(3);
          rp.end();
          dev.queue.submit([enc.finish()]);
          out.threw = null;
        } catch (e) { out.threw = `${e.name}: ${e.message}`; }
        out.armed = !own();
        await new Promise((r) => setTimeout(r, 50));
        out.told = told;
        try { dev.destroy(); } catch (e) { /* a dead one's */ }
        return out;
      } finally { window.eqoaGpuThrew = before; }
    })()""") or {}
    if r.get("skip"):
        check(f"gpuguard: first loss skipped ({r['skip']})", True)
        return
    check("gpuguard: before any loss a pass's calls are the browser's own", r.get("own") is True and r.get("losses") == 0 and r.get("stubs") == 0, str(r))
    check("gpuguard: the page's first loss, in the middle of a pass and a bundle: its first stand-in does nothing there", r.get("lateStub") is True and "threw" in r and r["threw"] is None, str(r))
    check("gpuguard: and the client is told once, the checks in place from then", r.get("toldByPass") == 0 and r.get("told") == 1 and r.get("armed") is True, str(r))


async def gpuguard(page, check, url):
    """gpuguard.js on a real device: Safari's InvalidStateError from a lost
    device's calls (petitions 5074, 5076, 5105, 5106) made by its simulate."""
    await page.open(url)
    r = await page.js("""(async () => {
      const g = window.eqoaGpuGuard;
      if (!g || !g.installed || !navigator.gpu) return { skip: 'no WebGPU here' };
      const told = [];
      const before = window.eqoaGpuThrew;
      window.eqoaGpuThrew = (t) => told.push(t);
      try {
        const adapter = await navigator.gpu.requestAdapter();
        if (!adapter) return { skip: 'no adapter' };
        const dev = await adapter.requestDevice();
        const out = {};
        // the controls, on a device that threw nothing: real objects, and a
        // TypeError thrown as before
        const live = dev.createBuffer({ size: 16, usage: GPUBufferUsage.VERTEX, mappedAtCreation: true });
        out.liveReal = live instanceof GPUBuffer && !g.isStub(live) && live.getMappedRange().byteLength === 16;
        live.unmap();
        try { dev.createBuffer({}); out.typeError = 'none'; } catch (e) { out.typeError = e.name; }
        const tex = dev.createTexture({ size: [4, 4], format: 'rgba8unorm', usage: GPUTextureUsage.RENDER_ATTACHMENT });
        // Safari's throwing from now on
        g.simulate();
        const pass = () => {
          const enc = dev.createCommandEncoder();
          const rp = enc.beginRenderPass({ colorAttachments: [{ view: tex.createView(), loadOp: 'clear', storeOp: 'store' }] });
          rp.setViewport(0, 0, 4, 4, 0, 1);
          rp.draw(3);
          rp.end();
          dev.queue.submit([enc.finish()]);
        };
        let threw = null;
        try {
          const b = dev.createBuffer({ size: 64, usage: GPUBufferUsage.VERTEX, mappedAtCreation: true });
          out.bufStub = g.isStub(b) && b.size === 64;
          out.mapped = new Uint8Array(b.getMappedRange(0, 64)).length;
          b.unmap();
          b.destroy();
          pass();
          pass();
          dev.queue.writeBuffer(live, 0, new Uint8Array(16));
          out.mapAsync = typeof live.mapAsync(GPUMapMode.READ).then;
          out.texStub = g.isStub(dev.createTexture({ size: { width: 8, height: 2 }, format: 'rgba8unorm', usage: GPUTextureUsage.TEXTURE_BINDING }));
        } catch (e) { threw = `${e.name}: ${e.message}`; }
        out.threw = threw;
        await new Promise((r) => setTimeout(r, 50));
        out.told = told.slice();
        // a new device after it is the browser's again
        const dev2 = await (await navigator.gpu.requestAdapter()).requestDevice();
        const b2 = dev2.createBuffer({ size: 8, usage: GPUBufferUsage.VERTEX });
        out.newReal = b2 instanceof GPUBuffer && !g.isStub(b2);
        out.lossesTold = g.lossesTold;
        // Chrome short of memory (Threnody's and Dust's crash reports): a
        // buffer mapped at its making it finds no memory for is a RangeError;
        // taken as the device lost, a stand-in given, the client told so
        const dev3 = await (await navigator.gpu.requestAdapter()).requestDevice();
        const told3 = told.length;
        try {
          const big = dev3.createBuffer({ size: 2 ** 40, usage: GPUBufferUsage.VERTEX, mappedAtCreation: true });
          out.rangeStub = g.isStub(big);
        } catch (e) { out.rangeThrew = `${e.name}: ${e.message}`; }
        await new Promise((r) => setTimeout(r, 50));
        out.rangeTold = told.slice(told3);
        // a pass begun on a live device that dies while it is recorded (Safari,
        // Heirloom petition 2358): a stand-in buffer handed to the real pass
        // does nothing, no TypeError; the control: the browser's pass refuses
        // an object that is no buffer, a TypeError
        const dev4 = await (await navigator.gpu.requestAdapter()).requestDevice();
        const tex4 = dev4.createTexture({ size: [4, 4], format: 'rgba8unorm', usage: GPUTextureUsage.RENDER_ATTACHMENT });
        const enc4 = dev4.createCommandEncoder();
        const rp4 = enc4.beginRenderPass({ colorAttachments: [{ view: tex4.createView(), loadOp: 'clear', storeOp: 'store' }] });
        try { rp4.setVertexBuffer(0, {}); out.passControl = 'none'; } catch (e) { out.passControl = e.name; }
        g.simulate();
        try {
          const late = dev4.createBuffer({ size: 64, usage: GPUBufferUsage.VERTEX });
          out.lateStub = g.isStub(late);
          rp4.setVertexBuffer(0, late);
          rp4.draw(3);
          rp4.end();
          out.passThrew = null;
        } catch (e) { out.passThrew = `${e.name}: ${e.message}`; }
        await new Promise((r) => setTimeout(r, 50));
        try { dev.destroy(); dev2.destroy(); dev3.destroy(); dev4.destroy(); } catch (e) { out.threw = out.threw || `${e.name}: ${e.message} (destroy)`; }
        return out;
      } finally { window.eqoaGpuThrew = before; }
    })()""") or {}
    if r.get("skip"):
        check(f"gpuguard: skipped ({r['skip']})", True)
        return
    check("gpuguard: a device that threw nothing is called as before (control)", r.get("liveReal") is True, str(r))
    check("gpuguard: another error is thrown as before (control)", r.get("typeError") == "TypeError", str(r))
    check("gpuguard: a lost device's calls throw nothing", "threw" in r and r["threw"] is None, str(r))
    check("gpuguard: its buffer a stand-in of its size, mapped bytes to write", r.get("bufStub") is True and r.get("mapped") == 64, str(r))
    check("gpuguard: its texture a stand-in, its map a promise", r.get("texStub") is True and r.get("mapAsync") == "function", str(r))
    told = r.get("told") or []
    check("gpuguard: the client told once, with the call", len(told) == 1 and told[0].startswith("GPUDevice.createBuffer: ") and r.get("lossesTold") == 1, str(told))
    check("gpuguard: a new device after it is the browser's", r.get("newReal") is True, str(r))
    check("gpuguard: a real pass refuses an object that is no buffer (control)", r.get("passControl") == "TypeError", str(r))
    check("gpuguard: a stand-in handed to a pass begun before the death does nothing (petition 2358)", r.get("lateStub") is True and "passThrew" in r and r["passThrew"] is None, str(r))
    if r.get("rangeStub") is False and not r.get("rangeTold"):
        check("gpuguard: skipped the RangeError (this browser made the huge buffer an error object, no throw)", True)
    else:
        rt = r.get("rangeTold") or []
        check("gpuguard: createBuffer's RangeError (no memory) gives a stand-in, nothing thrown", r.get("rangeStub") is True and "rangeThrew" not in r, str(r))
        check("gpuguard: the client told of it as a RangeError", len(rt) == 1 and rt[0].startswith("GPUDevice.createBuffer: RangeError: "), str(rt))


def devtools(a, path, method="GET"):
    """The browser's own list of tabs: new, activate, close."""
    with urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{a.port}/json/{path}", method=method)) as r:
        body = r.read()
    return json.loads(body) if body.strip().startswith(b"{") else body


async def hidden(a, page, check, url):
    """Another tab in front (the browser's own hiding: no animation frames,
    the page's timers held back): the ticker runs the game while the page is
    hidden (web::hidden_tick), never while it is shown. A slow page is given
    the next tick only after its last, so what else comes to it (a server's
    packets) is not kept waiting behind them (Live petition 7704)."""
    # a turn of the ticker's made as long as `slowTurn` says (ms); the clock's
    # messages below are heard by addEventListener, which this leaves alone
    slow = await page.call("Page.addScriptToEvaluateOnNewDocument", source="""
        const d = Object.getOwnPropertyDescriptor(Worker.prototype, 'onmessage');
        Object.defineProperty(Worker.prototype, 'onmessage', { ...d, set(f) {
            d.set.call(this, (e) => { const t = performance.now(); while (performance.now() - t < (window.slowTurn || 0)); return f.call(this, e); });
        } });""")
    await page.open(url)
    ticks = "window.eqoaHiddenTicks || 0"
    check("the page has a ticker for when it is hidden", await page.js("typeof window.eqoaHiddenTicks") == "number")
    t0 = await page.js(ticks)
    await asyncio.sleep(1.5)
    check("a shown page's game is not ticked (control)", await page.js(ticks) == t0 and await page.js("document.visibilityState") == "visible")
    blank = devtools(a, "new?about:blank", "PUT")
    devtools(a, f"activate/{blank['id']}")
    await asyncio.sleep(0.5)
    t1 = await page.js(ticks)
    await asyncio.sleep(3)
    n = await page.js(ticks) - t1
    vis = await page.js("document.visibilityState")
    check("a hidden page's game is ticked at 30 frames a second", vis == "hidden" and 75 <= n <= 100, f"{vis}, {n} ticks in 3 s")
    # each turn 50 ms, longer than the 33 between ticks: ten messages a second
    # from another worker, each with the time it was sent
    await page.js("""window.late = []; window.slowTurn = 50;
        window.clock = new Worker(URL.createObjectURL(new Blob(['setInterval(() => postMessage(Date.now()), 100)'])));
        window.clock.addEventListener('message', (e) => window.late.push(Date.now() - e.data)); 0""")
    t1 = await page.js(ticks)
    await asyncio.sleep(5)
    n = await page.js(ticks) - t1
    late = await page.js("window.late.slice(-10)") or []
    check("a slow hidden page is still ticked", 60 <= n <= 100, f"{n} ticks in 5 s")
    check("and what comes to it does not wait behind its ticks", len(late) == 10 and max(late) < 250, f"the last ten messages {late} ms late")
    await page.js("window.slowTurn = 0; window.clock.terminate(); 0")
    devtools(a, f"activate/{a.target_id}")
    devtools(a, f"close/{blank['id']}")
    await asyncio.sleep(0.5)
    t2 = await page.js(ticks)
    await asyncio.sleep(1.5)
    check("shown again, the ticks stop", await page.js(ticks) == t2 and await page.js("document.visibilityState") == "visible")
    await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=slow["identifier"])


async def missing(page, check, site, base, q):
    """A page naming a build that is not there: the browser kept it from an older visit. It loads
    itself again, once, which brings the newest; still the same page, it says so."""
    (site.root / "gone.html").write_text(site.page.replace(f"v/{site.first}/", "v/" + "f" * 12 + "/"))
    # after the other scenarios the newest is a build this tab was reloaded for already: forgotten
    newest = json.loads((site.root / "version.json").read_text())["build"]
    await page.open(base + q)
    await page.js("sessionStorage.clear(); true")
    await page.call("Page.navigate", url=base + "gone.html" + q)
    said = await page.until("document.getElementById('status').textContent.includes('did not load')", 10)
    check("a page whose build is gone says so", bool(said))
    # it loaded itself again first, the once: the site's newest is another build
    check("it had loaded itself again, once", await page.js("performance.getEntriesByType('navigation')[0].type") == "reload"
          and await page.js("sessionStorage.getItem('eqoa.reloadedFor')") == newest)
    # an older visit's page whose scripts the browser still has and whose client is gone: the reload brings the newest
    old = "0" * 12
    shutil.copytree(site.root / "v" / site.first, site.root / "v" / old)
    (site.root / "v" / old / "eqoa_bg.wasm").unlink()
    (site.root / "old.html").write_text(site.page.replace(f"v/{site.first}/", f"v/{old}/"))
    await page.js("sessionStorage.clear(); true")
    await page.call("Page.navigate", url=base + "old.html" + q)
    (site.root / "old.html").write_text(site.page)
    os.utime(site.root / "old.html", (time.time() + 60, time.time() + 60))  # revalidated by whole seconds (deploy)
    fresh = await page.until(f"window.eqoaBuild === '{site.first}' && document.getElementById('status').textContent.includes('ready')", 30)
    check("an older visit's page whose client is gone loads the newest by itself", bool(fresh),
          str(await page.js("window.eqoaBuild + ' ' + document.getElementById('status').textContent")))
    check("and says nothing of it", not await page.js("!!document.querySelector('#notices .notice[data-key^=problem]')"))


async def tests(a, site, base, page):
    failed = []

    def check(name, ok, detail=""):
        print(f"{'ok  ' if ok else 'FAIL'} {name}{': ' + detail if detail and not ok else ''}", flush=True)
        if not ok:
            failed.append(name)

    if a.only == "gpuguard":
        await gpuguard_first(page, check, base + "?later=3000")
        await gpuguard(page, check, base + "?later=3000")
        return failed
    if a.only == "oldgpu":
        await oldgpu(a, page, check, base)
        return failed
    if a.only == "hidden":
        await hidden(a, page, check, base + "?later=3000")
        return failed
    if a.only == "missing":
        await missing(page, check, site, base, "?later=3000")
        return failed

    notices = "JSON.stringify([...document.querySelectorAll('#notices .notice')].map(n => n.dataset.key))"
    q = "?later=3000"

    # ---- update
    first = site.first
    check("the page is its build", await page.open(base + q) == first, str(await page.js("window.eqoaBuild")))

    # ---- iOS: its pickers grey a disc image out under the inputs' accept
    # (every browser there is WebKit), so the page drops it there (main.js
    # `onIOS`); the control, a desktop page keeps it
    accepts = "document.getElementById('iso').accept + '|' + document.getElementById('iso2002').accept"
    check("a desktop page's disc inputs keep their filter (control)", await page.js(accepts) == ".iso,.bin,.img|.iso,.bin,.img")
    ua = await page.js("navigator.userAgent")
    await page.call("Emulation.setUserAgentOverride", userAgent="Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/131.0.6778.73 Mobile/15E148 Safari/604.1")
    await page.open(base + q)
    check("on an iPhone they take any file", await page.js(accepts) == "|", str(await page.js(accepts)))
    check("an iPhone uses the mobile frame-rate default", await page.js("window.eqoaMobile === true"))
    # Android's pickers grey it out too (2026-11-07), and so may any touch device's
    await page.call("Emulation.setUserAgentOverride", userAgent="Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Mobile Safari/537.36")
    await page.open(base + q)
    check("on an Android phone they take any file", await page.js(accepts) == "|", str(await page.js(accepts)))
    check("an Android phone uses the mobile frame-rate default", await page.js("window.eqoaMobile === true"))
    await page.call("Emulation.setUserAgentOverride", userAgent=ua)
    await page.call("Emulation.setTouchEmulationEnabled", enabled=True, maxTouchPoints=5)
    await page.call("Emulation.setEmitTouchEventsForMouse", enabled=True, configuration="mobile")
    await page.open(base + q)
    check("on any touch-first device they take any file", await page.js(accepts) == "|", str(await page.js(accepts)))
    check("a touchscreen desktop uses the desktop frame-rate default", await page.js("window.eqoaMobile === false"))
    await page.call("Emulation.setEmitTouchEventsForMouse", enabled=False)
    await page.call("Emulation.setTouchEmulationEnabled", enabled=False)
    await page.open(base + q)
    check("and back on the desktop, filtered again", await page.js(accepts) == ".iso,.bin,.img|.iso,.bin,.img")
    await page.stay()
    latest = await page.js("eqoaCheckUpdate()")
    await asyncio.sleep(0.5)
    check("no new build: no reload, no notice (control)", latest == first and await page.stayed() and await page.js(notices) == "[]")

    site.deploy("b" * 12)
    await page.js("eqoaCheckUpdate()")
    check("an untouched page reloads into a new build", await page.reloaded() == "b" * 12)

    await page.pick(a.iso)
    await page.stay()
    site.deploy("c" * 12)
    await page.js("eqoaCheckUpdate()")
    shown = await page.until(f"{notices}.includes('update')", 5)
    check("a page with a disc picked is told, not reloaded", bool(shown) and await page.stayed() and await page.js("window.eqoaBuild") == "b" * 12)
    told = "document.querySelector('#notices .notice[data-key=update] .text').textContent"
    check("no notes new to it: no What's new (control)", "What's new" not in await page.js(told))
    await page.js("[...document.querySelectorAll('#notices .notice button')].find(b => b.textContent === 'Later').click()")
    await page.js("eqoaCheckUpdate()")
    check("Later holds for that build", "update" not in await page.js(notices))
    await asyncio.sleep(3.2)
    await page.js("eqoaCheckUpdate()")
    check("Later's while over, it is told again", bool(await page.until(f"{notices}.includes('update')", 5)))
    await page.js("[...document.querySelectorAll('#notices .notice button')].find(b => b.textContent === 'Later').click()")
    site.deploy("d" * 12, notes="## 2099-01-01 · A test section\n- A test bullet, **bold**\n  carried on\n")
    await page.js("eqoaCheckUpdate()")
    check("a newer build is told again after Later", bool(await page.until(f"{notices}.includes('update')", 5)))
    text = await page.js(told)
    check("the notice says what is new in it", "What's new:\n2099-01-01 · A test section\n• A test bullet, bold carried on" in text, repr(text[-160:]))
    await page.js("[...document.querySelectorAll('#notices .notice button')].find(b => b.textContent === 'Reload').click()")
    check("Reload brings the newest", await page.reloaded() == "d" * 12)


    # version.json moves on and the page stays behind (a cache keeping it):
    # one reload, then a problem, not a reload every minute
    site.deploy("e" * 12, page=False)
    await page.stay()
    await page.js("eqoaCheckUpdate()")
    still = await page.reloaded()
    await page.stay()
    await page.js("eqoaCheckUpdate()")
    stale = await page.until(f"{notices}.includes('problem:stale-page')", 5)
    check("a reload that brings the old page is a problem, not a loop", still == "d" * 12 and bool(stale) and await page.stayed())
    site.deploy("e" * 12)

    # in the game (`?ingame`): never reloaded by itself, untouched gate or not;
    # one short line, Reload asks once more, What's new opens the notes
    await page.open(base + q + "&ingame")
    await page.stay()
    site.deploy("7" * 12, notes="## 2099-01-02 · Another test section\n- Another bullet\n")
    await page.js("eqoaCheckUpdate()")
    shown = await page.until(f"{notices}.includes('update')", 5)
    await asyncio.sleep(1.5)
    text = await page.js(told)
    check("in the game a new build is told, never loaded by itself", bool(shown) and await page.stayed() and await page.js("window.eqoaBuild") == "e" * 12)
    check("in the game the notice is one short line", text == "A new version is ready \u2014 reload when you are ready.", repr(text))
    btn = "(t) => [...document.querySelectorAll('#notices .notice button')].find(b => b.textContent === t)"
    await page.js(f"({btn})('What\u2019s new').click()")
    text = await page.js(told)
    check("What's new opens the notes", "Another test section" in text, repr(text[-120:]))
    await page.js(f"({btn})('Reload\u2026').click()")
    text = await page.js(told)
    check("Reload asks once more", "Reload now?" in text and await page.stayed(), repr(text))
    await page.js(f"({btn})('Not yet').click()")
    check("Not yet keeps the game", await page.stayed() and "ready" in await page.js(told))
    await page.js(f"({btn})('Reload\u2026').click()")
    await page.js(f"({btn})('Reload now').click()")
    check("Reload now brings the newest", await page.reloaded() == "7" * 12)
    await page.open(base + q)

    # ---- pointer: the mouse look's pointer lock refused (winit drops the
    # promise the browser answers with) is no problem of the page's (F3
    # 20261023-193535), only a line in the log; a rejection of the page's own
    # nobody handles is one (the control)
    await page.open(base + q)
    await page.js("window.__refused = 0; document.addEventListener('pointerlockerror', () => { window.__refused += 1 }); document.getElementById('eqoa').requestPointerLock(); 0")
    refused = await page.until("window.__refused > 0", 5)
    await asyncio.sleep(0.5)
    shown = await page.js(notices) or ""
    check("a refused pointer lock is no problem", bool(refused) and "problem:page" not in shown
          and any(l.startswith("the pointer lock was refused") for l in page.lines), f"refused {refused}, notices {shown}")
    await page.js("Promise.reject(new Error('a test rejection')); 0")
    check("an unhandled rejection is one (control)", bool(await page.until(f"{notices}.includes('problem:page')", 5)))

    # ---- another origin's script (an extension's): the browser says only
    # "Script error.", and that is no problem of the page's; one of the page's
    # own is (the control)
    await page.open(base + q)
    await page.js("dispatchEvent(new ErrorEvent('error', { message: 'Script error.' })); 0")
    await asyncio.sleep(0.5)
    shown = await page.js(notices) or ""
    check("another origin's script error is no problem", "problem:page" not in shown, shown)
    await page.js("Promise.reject(new Error('a test rejection: Could not establish connection. Receiving end does not exist.')); 0")
    await asyncio.sleep(0.5)
    shown = await page.js(notices) or ""
    check("an extension's messaging error is no problem", "problem:page" not in shown, shown)
    await page.js("dispatchEvent(new ErrorEvent('error', { message: 'a test', error: new Error('a test'), filename: location.href })); 0")
    check("an error of the page's own is one (control)", bool(await page.until(f"{notices}.includes('problem:page')", 5)))

    # ---- crash: the client stopping (web::crash, window.eqoaCrash) is a
    # notice with a Reload button; a second (a panic's trap after it) says
    # nothing more
    await page.open(base + q)
    check("no crash notice before one (control)", "crash" not in (await page.js(notices) or ""))
    await page.js("eqoaCrash(['The client stopped', 'a test panic\\nits second line']); eqoaCrash(['The client stopped', 'its trap']); true")
    shown = json.loads(await page.js(notices) or "[]")
    said = await page.js("document.querySelector('#notices .notice[data-key=crash] .text').textContent") or ""
    buttons = await page.js("JSON.stringify([...document.querySelectorAll('#notices .notice[data-key=crash] button')].map(b => b.textContent))")
    check("the client stopping is a notice to reload by, one only", shown.count("crash") == 1 and said.startswith("The client stopped: a test panic\n")
          and "its trap" not in said and "reload the page" in said and buttons == '["Reload"]', f"{shown} {said!r} {buttons}")
    check("a stop with memory to spare says nothing of memory (control)", "more memory" not in said, said)

    # one that memory refused: said
    await page.open(base + q)
    await page.js("window.eqoaMemoryFacts = () => 'wasm heap 1136 MB; out of memory: an allocation of 6500727 bytes refused with the wasm heap at 1136 MB'; "
                  "eqoaCrash(['The client stopped', 'RuntimeError: unreachable']); true")
    said = await page.js("document.querySelector('#notices .notice[data-key=crash] .text').textContent") or ""
    check("a stop for want of memory says so", "would not give the game more memory" in said and "reload the page" in said, said)

    await gpuguard(page, check, base + q)

    # ---- missing
    await missing(page, check, site, base, q)

    # ---- hidden
    await hidden(a, page, check, base + q)

    # ---- disc
    await page.open(base + q)
    await page.pick(a.iso)
    line = await page.until("document.getElementById('iso-what').className.includes('ok') && document.getElementById('iso-what').textContent", 10)
    check("the Frontiers disc is named", bool(line) and "SLUS-20744" in line, str(line))
    # the same disc cut short, as a copy that stopped early leaves it: its
    # first 32 MB (the directory, SYSTEM.CNF) and a length short of its end
    cut = site.root / "cut.iso"
    with open(a.iso, "rb") as whole, open(cut, "wb") as f:
        f.write(whole.read(32 << 20))
        f.truncate(2_500_000_000)
    await page.pick(cut)
    line = await page.until("document.getElementById('iso-what').className.includes('warn') && document.getElementById('iso-what').textContent", 10)
    check("a disc image cut short is warned of, still named", bool(line) and "SLUS-20744" in line and "cut short" in line and "2,500,000,000 of its 3,056,369,664 bytes" in line, str(line))
    await page.pick(a.iso)
    line = await page.until("document.getElementById('iso-what').className.includes('ok') && document.getElementById('iso-what').textContent", 10)
    check("the whole disc picked after it is named with no warning", bool(line) and "cut short" not in line, str(line))
    # a file that is no disc image at all (a zip still packed)
    zipped = site.root / "packed.zip"
    zipped.write_bytes(b"PK\x03\x04" + bytes(64 << 10))
    await page.pick(zipped)
    line = await page.until("document.getElementById('iso-what').textContent.includes('unpacked first') && document.getElementById('iso-what').textContent", 10)
    check("a file that is no disc image says what to choose", bool(line) and ".iso" in line and "volume descriptor" not in line, str(line))
    await page.pick(a.iso)
    await page.until("document.getElementById('iso-what').className.includes('ok')", 10)
    if a.other_iso:
        await page.pick(a.other_iso)
        line = await page.until("document.getElementById('iso-what').className.includes('warn') && document.getElementById('iso-what').textContent", 10)
        check("another disc is named, and what it lacks", bool(line) and "Frontiers" in line, str(line))

    # ---- worlds: a server's own world built off the disc picked, in the
    # page's worker into the origin's private storage (main.js eqoaWorlds,
    # worlds.js, crates/eqoa/src/web/worlds.rs): Aviak Village alone, as
    # go-eqoa-server's cmd/worldbuild built it (serverworlds.rs's test)
    def world_list(zone_crc):
        s8 = lambda t: bytes([len(t)]) + t.encode()
        b = bytes([1, 1, 10]) + s8("the Homelands") + (5880303).to_bytes(4, "little") + (0xB6D94C34).to_bytes(4, "little") + bytes([1])
        return list(b + s8("TUNARIA.ESF") + (115).to_bytes(2, "little") + (5879151).to_bytes(4, "little") + zone_crc.to_bytes(4, "little")
                    + bytes([4, 10]) + s8("Aviak Village") + bytes([14]))
    def build_js(lst, name="world10-b6d94c34.ESF"):
        return f"""(async () => {{
            const disc = document.getElementById('iso').files[0], phases = new Set();
            try {{
                const r = await window.eqoaWorlds.build(disc, new Uint8Array({json.dumps(lst)}), '{name}', 5880303, (p) => phases.add(p));
                return JSON.stringify({{ how: r.how, size: r.file.size, heap: r.heap, phases: [...phases] }});
            }} catch (e) {{
                return JSON.stringify({{ error: String(e.message), quiet: !!e.quiet }});
            }}
        }})()"""
    kept_size = """(async () => { try { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('worlds');
        return (await (await d.getFileHandle('%s')).getFile()).size; } catch { return -1; } })()"""
    await page.open(base + q)
    await page.js("navigator.storage.getDirectory().then((r) => r.removeEntry('worlds', { recursive: true })).catch(() => {})")
    await page.pick(a.iso)
    await page.until("document.getElementById('iso-what').className.includes('ok')", 10)
    check("the page can keep a server's world here", await page.js("window.eqoaWorlds.usable()") is True)
    r = json.loads(await page.js(build_js(world_list(0x7257AE33))) or "{}")
    check("a world is built off the disc into the page's storage, saying how far it came",
          r.get("how") == "built" and r.get("size") == 5880303 and {"build", "verify"} <= set(r.get("phases", [])) and 0 < r.get("heap", 0) < 64 << 20, str(r))
    r = json.loads(await page.js(build_js(world_list(0x7257AE33))) or "{}")
    check("the next time it is found kept", r.get("how") == "found kept" and r.get("size") == 5880303, str(r))
    await page.js("""(async () => { const d = await (await navigator.storage.getDirectory()).getDirectoryHandle('worlds');
        const w = await (await d.getFileHandle('world10-b6d94c34.ESF')).createWritable({ keepExistingData: true });
        await w.write({ type: 'write', position: 4096, data: new Uint8Array([1, 2, 3]) }); await w.close(); })()""")
    r = json.loads(await page.js(build_js(world_list(0x7257AE33))) or "{}")
    check("a copy damaged since is built again", r.get("how") == "built", str(r))
    r = json.loads(await page.js(build_js(world_list(0x7257AE33 ^ 1), "world10-0000dead.ESF")) or "{}")
    check("another disc's zone is refused, nothing kept under its name (control)",
          "not the server's" in r.get("error", "") and not r.get("quiet") and await page.js(kept_size % "world10-0000dead.ESF") == -1, str(r))
    await page.open(base + q)
    await page.js("Object.defineProperty(navigator.storage, 'getDirectory', { value: undefined, configurable: true })")
    check("a page without the storage cannot keep one (control)", await page.js("window.eqoaWorlds.usable()") is False)

    # ---- 2002: the second disc, judged by the client's rules (era.rs)
    if a.iso_2002:
        await page.open(base + q)
        what = "document.getElementById('iso2002-what')"
        await page.pick(a.iso_2002, "#iso2002")
        line = await page.until(f"{what}.className.includes('ok') && {what}.textContent", 15)
        check("the 2002 disc is taken in the second input", bool(line) and "SLUS-20470" in line and "F9" in line, str(line))
        await page.pick(a.iso, "#iso2002")
        line = await page.until(f"{what}.className.includes('warn') && {what}.textContent", 15)
        check("the Frontiers disc there is refused with the client's line (control)", bool(line) and "Frontiers disc the game runs off" in line, str(line))
        # F9's ask (web::hooks_2002 calls window.eqoaAsk2002): the picker opens
        # in a key's activation, not from a script without one; its notice
        # either way
        await page.call("Page.setInterceptFileChooserDialog", enabled=True)
        n = len(page.choosers)
        await page.js("eqoaAsk2002()")
        await asyncio.sleep(0.5)
        quiet = len(page.choosers) == n
        shown = await page.until(f"{notices}.includes('disc2002')", 5)
        check("without an activation the picker does not open, the notice does (control)", quiet and bool(shown), f"choosers {len(page.choosers) - n}")
        await page.gesture("eqoaAsk2002()")
        for _ in range(20):
            if len(page.choosers) > n:
                break
            await asyncio.sleep(0.1)
        check("in an activation the ask opens the picker", len(page.choosers) > n, f"choosers {len(page.choosers) - n}")
        # the notice's button opens it again, and what is picked there is taken
        m = len(page.choosers)
        await page.gesture("[...document.querySelectorAll('#notices .notice[data-key=disc2002] button')].find(b => b.textContent === 'Choose the disc').click()")
        for _ in range(20):
            if len(page.choosers) > m:
                break
            await asyncio.sleep(0.1)
        if len(page.choosers) > m:
            await page.call("DOM.setFileInputFiles", backendNodeId=page.choosers[-1]["backendNodeId"], files=[str(Path(a.iso_2002).resolve())])
        line = await page.until(f"{what}.className.includes('ok') && {what}.textContent", 15)
        check("the notice's button opens it again and takes the disc", len(page.choosers) > m and bool(line) and "SLUS-20470" in line, str(line))
        await page.call("Page.setInterceptFileChooserDialog", enabled=False)

    # ---- remember: the disc images kept in this browser (main.js
    # `remembering`), with a file of the origin's own storage (OPFS) standing
    # in for a picked image: its handle is kept as a picked one is
    await page.open(base + q)
    check("the Remember box is offered, unticked", await page.js("!document.getElementById('remember-row').hidden && !document.getElementById('remember').checked") is True)
    keep_js = """(async () => {
      const root = await navigator.storage.getDirectory();
      const fh = await root.getFileHandle('remembered.iso', { create: true });
      const w = await fh.createWritable(); await w.write(new Uint8Array(4096)); await w.close();
      localStorage.setItem('eqoa.rememberDiscs', '1');
      await new Promise((ok) => { const o = indexedDB.open('eqoa-discs', 1);
        o.onupgradeneeded = () => o.result.createObjectStore('handles');
        o.onsuccess = () => { const t = o.result.transaction('handles', 'readwrite'); t.objectStore('handles').put({ handle: fh, name: 'remembered.iso' }, 'disc'); t.oncomplete = ok; }; });
      return true; })()"""
    kept_js = """new Promise((ok) => { const o = indexedDB.open('eqoa-discs', 1);
      o.onupgradeneeded = () => o.result.createObjectStore('handles');
      o.onsuccess = () => { const q = o.result.transaction('handles').objectStore('handles').get('disc'); q.onsuccess = () => ok(!!q.result); q.onerror = () => ok(false); }; })"""
    picked = "(document.getElementById('iso').files[0] || {}).name || ''"
    await page.js(keep_js)
    await page.open(base + q)
    name = await page.until(f"{picked} === 'remembered.iso' && document.getElementById('iso').dataset.again === '1' && document.getElementById('iso-what').textContent && {picked}", 10)
    check("a kept disc is back in its input next visit, and named", name == "remembered.iso", str(await page.js(picked)))
    # the control: unticked, it is forgotten and the next visit has none
    await page.gesture("document.getElementById('remember').click()")
    await asyncio.sleep(0.3)
    gone = await page.js(kept_js) is False and await page.js("localStorage.getItem('eqoa.rememberDiscs')") is None
    await page.open(base + q)
    await asyncio.sleep(1.0)
    check("unticked, the disc is forgotten (control)", gone and await page.js(picked) == "", str(await page.js(picked)))
    # moved or deleted since: said, and forgotten
    await page.js(keep_js)
    await page.js("navigator.storage.getDirectory().then((r) => r.removeEntry('remembered.iso')).then(() => true)")
    await page.open(base + q)
    line = await page.until("document.getElementById('iso-what').textContent.includes('no longer where it was') && document.getElementById('iso-what').textContent", 10)
    check("a kept disc moved since is said so and forgotten", bool(line) and "remembered.iso" in line and await page.js(kept_js) is False, str(line))
    # not allowed without asking: offered on a button, taken on its click
    await page.js(keep_js)
    hook = await page.call("Page.addScriptToEvaluateOnNewDocument", source="""
      FileSystemHandle.prototype.queryPermission = async function () { return 'prompt'; };
      FileSystemHandle.prototype.requestPermission = async function () { return navigator.userActivation.isActive ? 'granted' : 'denied'; };""")
    await page.open(base + q)
    offer = await page.until("!document.getElementById('iso-again-row').hidden && document.getElementById('iso-again').textContent", 10)
    check("a disc the browser must ask for is offered, not taken", offer == "Use remembered.iso again" and await page.js(picked) == "", str(offer))
    await page.gesture("document.getElementById('iso-again').click()")
    name = await page.until(f"{picked} === 'remembered.iso' && document.getElementById('iso-again-row').hidden && {picked}", 10)
    check("its button takes it", name == "remembered.iso", str(await page.js(picked)))
    await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=hook["identifier"])
    # ticked, a click opens the picker that can be remembered, not the input's
    await page.call("Page.setInterceptFileChooserDialog", enabled=True)
    n = len(page.choosers)
    await page.gesture("document.getElementById('iso').click()")
    await asyncio.sleep(0.8)
    own = [c for c in page.choosers[n:] if c.get("backendNodeId")]
    check("ticked, a click does not open the input's own chooser", not own, str(page.choosers[n:]))
    await page.gesture("document.getElementById('remember').click()")
    await asyncio.sleep(0.3)
    n = len(page.choosers)
    await page.gesture("document.getElementById('iso').click()")
    for _ in range(20):
        if len(page.choosers) > n:
            break
        await asyncio.sleep(0.1)
    check("unticked, the input's own chooser opens (control)", any(c.get("backendNodeId") for c in page.choosers[n:]), str(page.choosers[n:]))
    await page.call("Page.setInterceptFileChooserDialog", enabled=False)
    await page.js("navigator.storage.getDirectory().then((r) => r.removeEntry('remembered.iso')).catch(() => 0).then(() => true)")

    # ---- remember, F3 20261026-014934 ("did not actually remember"). The
    # File System Access picker can't be driven headless: a stand-in for
    # window.showOpenFilePicker hands back a file of the origin's own storage
    # and, as the real one, refuses without an activation; `fail` makes it
    # refuse a start in a kept image's folder ('start') or every call ('all').
    stub_js = """(async () => {
      const root = await navigator.storage.getDirectory();
      for (const n of ['remembered.iso', 'picked-again.iso']) {
        const fh = await root.getFileHandle(n, { create: true });
        const w = await fh.createWritable(); await w.write(new Uint8Array(4096)); await w.close();
      }
      window.__picks = [];
      window.__pickFail = '';
      window.__pickName = 'remembered.iso';
      window.showOpenFilePicker = async (opts) => {
        window.__picks.push({ startIn: !!(opts && opts.startIn), id: opts && opts.id });
        if (!navigator.userActivation.isActive) throw new DOMException('Must be handling a user gesture to show a file picker.', 'SecurityError');
        if (window.__pickFail === 'all' || (window.__pickFail === 'start' && opts.startIn)) throw new DOMException('the picker could not open there', 'NotFoundError');
        return [await (await navigator.storage.getDirectory()).getFileHandle(window.__pickName)];
      };
      return true; })()"""
    keep_row = "!document.getElementById('iso-again-row').hidden && document.getElementById('iso-again').textContent"
    # a disc picked the browser's own way, then the box ticked: without an
    # activation the picker can't open, so a button that opens it is offered
    await page.open(base + q)
    await page.js(stub_js)
    await page.pick(a.iso)
    await page.until("document.getElementById('iso').files.length > 0", 10)
    await page.js("document.getElementById('remember').click()")
    offer = await page.until(keep_row, 5)
    check("ticked after a pick with no activation, a button to remember it is offered (control)",
          bool(offer) and offer.startswith("Remember ") and await page.js("window.__picks.length") == 0, str(offer))
    await page.js("document.getElementById('remember').click()")
    check("unticked, that button goes", await page.js("document.getElementById('iso-again-row').hidden") is True)
    # ticked after the pick in the tick's own activation: the picker that can
    # keep it opens at once, and the disc is kept
    await page.gesture("document.getElementById('remember').click()")
    name = await page.until(f"({picked}) === 'remembered.iso' && ({picked})", 10)
    check("ticked after a pick, the picker opens at once and the disc is kept",
          name == "remembered.iso" and await page.js("window.__picks.length") == 1 and await page.js(kept_js) is True,
          f"{await page.js(picked)} picks {await page.js('window.__picks.length')}")
    # next visit, the browser must ask: Start asks it in its own click and
    # starts with the kept disc (the form's submit stood in for, to stop short
    # of booting a stand-in file)
    hook = await page.call("Page.addScriptToEvaluateOnNewDocument", source="""
      FileSystemHandle.prototype.queryPermission = async function () { return 'prompt'; };
      FileSystemHandle.prototype.requestPermission = async function () { return navigator.userActivation.isActive ? 'granted' : 'denied'; };""")
    await page.open(base + q)
    offer = await page.until("!document.getElementById('iso-again-row').hidden && document.getElementById('iso-what').textContent", 10)
    check("a kept disc the browser must ask for is said on the disc's line", bool(offer) and "press Start" in offer, str(offer))
    submit_js = """document.getElementById('gate').addEventListener('submit', (e) => {
      window.__submitted = (document.getElementById('iso').files[0] || {}).name || 'none';
      e.preventDefault(); e.stopImmediatePropagation(); }, true); true"""
    await page.js(submit_js)
    await page.js("document.getElementById('go').click()")
    await asyncio.sleep(0.5)
    check("Start without an activation asks nothing and starts nothing (control)",
          await page.js("window.__submitted === undefined") is True and await page.js(picked) == "", str(await page.js("window.__submitted")))
    await page.gesture("document.getElementById('go').click()")
    went = await page.until("window.__submitted", 10)
    check("Start asks the browser for the kept disc in its click and starts with it", went == "remembered.iso", str(went))
    await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=hook["identifier"])
    # the picker is given no start folder (entry 1323: a start in a kept image
    # that had moved failed, and a second try had no activation left), so a
    # picker that can't start in one still opens
    await page.open(base + q)
    await page.until(f"({picked}) === 'remembered.iso'", 10)
    await page.js(stub_js)
    await page.js("window.__pickFail = 'all'; true")
    await page.gesture("document.getElementById('iso').click()")
    line = await page.until("document.getElementById('iso-what').textContent.includes('did not open') && document.getElementById('iso-what').textContent", 5)
    check("a picker that opens nowhere says so, and nothing is picked (control)", bool(line) and await page.js(picked) == "remembered.iso", str(line))
    await page.open(base + q)
    await page.until(f"({picked}) === 'remembered.iso'", 10)
    await page.js(stub_js)
    await page.js("window.__pickFail = 'start'; window.__pickName = 'picked-again.iso'; true")
    await page.gesture("document.getElementById('iso').click()")
    name = await page.until(f"({picked}) === 'picked-again.iso' && ({picked})", 10)
    starts = await page.js("JSON.stringify(window.__picks.map((p) => p.startIn))")
    check("the picker is asked once, with no start folder, and the pick is taken",
          name == "picked-again.iso" and starts == "[false]", f"{name} {starts}")
    await page.js("document.getElementById('remember').click()")
    await asyncio.sleep(0.3)
    check("unticked, it is forgotten (control)", await page.js(kept_js) is False)
    await page.js("navigator.storage.getDirectory().then(async (r) => { for (const n of ['remembered.iso', 'picked-again.iso']) await r.removeEntry(n).catch(() => 0); return true; })")

    # ---- spellfx: the community page, its server a stand-in (Site.pick)
    fx = base + "spellfx.html"
    ids = "JSON.stringify([...document.querySelectorAll('#spells li[data-id]')].map((l) => +l.dataset.id))"
    async def open_fx():
        await page.call("Page.navigate", url=fx)
        return await page.until("window.eqoaSpellfx && eqoaSpellfx.spells.length === 4 && document.querySelectorAll('#spells li[data-id]').length", 15)
    check("the community page lists the spells still on a stand-in", await open_fx() == 3 and await page.js(ids) == "[2,3,4]",
          str(await page.js(ids)))
    check("a spell whose visual is set is not listed, though the page has it (control)",
          await page.js("eqoaSpellfx.byId.has(1) && !document.querySelector('#spells li[data-id=\"1\"]')") is True)
    await page.js("(() => { const c = document.getElementById('class'); c.value = '9'; c.dispatchEvent(new Event('change')); return true; })()")
    check("a class shows its own spells alone", await page.js(ids) == "[2,3]", str(await page.js(ids)))
    await page.js("(() => { const c = document.getElementById('class'); c.value = ''; c.dispatchEvent(new Event('change')); return true; })()")
    check("every class shows them all (control)", await page.js(ids) == "[2,3,4]", str(await page.js(ids)))
    # tick every spell the filters show, then untick them (the user's "select all")
    ticked = "document.querySelectorAll('#spells input.pickbox:checked').length"
    await page.js("document.getElementById('tick-shown').click(); true")
    check("Tick all ticks every spell shown", await page.js(ticked) == 3 and "3 spells" in (await page.js("document.getElementById('pick-spell').textContent") or ""),
          str(await page.js("document.getElementById('pick-spell').textContent")))
    await page.js("document.getElementById('tick-shown').click(); true")
    check("pressed again it unticks them (control)", await page.js(ticked) == 0)
    await page.js("document.getElementById('spell-search').value = 'tap'; document.getElementById('spell-search').dispatchEvent(new Event('input')); true")
    check("a search finds a spell by its name", await page.until(f"{ids} === '[4]'", 3) is True)
    check("Tick all counts only the spells shown", "Tick all 1" in (await page.js("document.getElementById('tick-shown').textContent") or ""))
    tagged = await page.js("document.querySelector('#spells li[data-id=\"4\"] .tag.got') && document.querySelector('#spells li[data-id=\"4\"] .tag.got').textContent")
    check("a master class's spell says so", tagged == "master class · Lich", str(tagged))
    await page.js("document.getElementById('spell-search').value = 'lich'; document.getElementById('spell-search').dispatchEvent(new Event('input')); true")
    check("a search finds it by its master class", await page.until(f"{ids} === '[4]'", 3) is True)
    check("a spell got by level carries no such tag (control)", await page.js("!document.querySelector('.tag.got') || document.querySelectorAll('.tag.got').length === 1") is True)
    await page.js("document.getElementById('spell-search').value = ''; document.getElementById('spell-search').dispatchEvent(new Event('input')); true")
    await page.until(f"{ids} === '[2,3,4]'", 3)
    sendable = "!document.getElementById('send').disabled"
    check("no pick, nothing to send (control)", await page.js(sendable) is False)
    await page.js("document.querySelector('#spells li[data-id=\"4\"] button').click(); true")
    check("a spell alone is no pick yet (control)", await page.js(sendable) is False and "Test Tap" in (await page.js("document.getElementById('pick-spell').textContent") or ""))
    # the visual list as the preview sends it when it has read the disc
    await page.until("(() => { const w = document.getElementById('preview').contentWindow; return w.location.pathname.endsWith('fxview.html') && w.document.readyState === 'complete'; })()", 10)
    # what the page asks the preview to play, as the preview's frame gets it
    await page.js("(() => { const w = document.getElementById('preview').contentWindow; w.__asked = []; w.addEventListener('message', (e) => { if (e.data && e.data.type === 'fxview-play') w.__asked.push(e.data.effect + ' ' + e.data.aim); }); return true; })()")
    asked = "document.getElementById('preview').contentWindow.__asked.join()"
    await page.js("document.getElementById('preview').contentWindow.eval(\"parent.postMessage({source: 'eqoa-fxview', type: 'started', visuals: ['0x11111111', '0x55555555']}, location.origin)\")")
    listed = await page.until("document.querySelectorAll('#visuals li[data-visual]').length === 2 && [...document.querySelectorAll('#visuals li[data-visual]')].map((l) => l.dataset.visual).join()", 5)
    check("the visuals the preview read are listed", listed == "0x11111111,0x55555555", str(listed))
    given = await page.js("document.querySelector('#visuals li[data-visual=\"0x11111111\"]').textContent")
    check("a visual says which spell has it", "Test Bolt" in (given or ""), str(given))
    # what a cast lands on: by the spell a harmful one at a second human, never
    # the dummy (the user: its hitbox makes the visual smaller), the caster and a
    # second human at once when asked, and that kept
    played = await page.until(asked, 5)
    check("a harmful spell lands on a second human by itself", played == "0x44444444 human", str(played))
    offered = await page.js("[...document.getElementById('aim').options].map((o) => o.value).join()")
    check("the training dummy is not offered", offered == "auto,both,human,caster", str(offered))
    await page.js("document.querySelector('#spells li[data-id=\"3\"] button').click(); true")
    played = await page.until(f"{asked}.endsWith('0x33333333 caster') && {asked}", 5)
    check("a beneficial one at the caster (control)", bool(played), str(await page.js(asked)))
    await page.js("(() => { const a = document.getElementById('aim'); a.value = 'both'; a.dispatchEvent(new Event('change')); return true; })()")
    played = await page.until(f"{asked}.endsWith('0x33333333 both') && {asked}", 5)
    check("the caster and a second human at once, kept", bool(played) and await page.js("localStorage.getItem('eqoa.spellfxAim')") == "both", str(await page.js(asked)))
    await page.js("document.querySelector('#spells li[data-id=\"4\"] button').click(); true")
    # W and S: the visual before and after, wherever the page's keys are, the preview's too
    visual = "eqoaSpellfx.visual"
    await page.js("document.activeElement && document.activeElement.blur(); true")
    await page.key("s", "KeyS", 83)
    check("S steps to the next visual", await page.until(f"{visual} === '0x11111111'", 3) is True, str(await page.js(visual)))
    await page.js("document.getElementById('spell-search').focus(); true")
    # a key that types: its text with it, as a keyboard's
    await page.call("Input.dispatchKeyEvent", type="keyDown", key="s", code="KeyS", windowsVirtualKeyCode=83, text="s")
    await page.call("Input.dispatchKeyEvent", type="keyUp", key="s", code="KeyS", windowsVirtualKeyCode=83)
    await asyncio.sleep(0.3)
    typed = await page.js(f"{visual} + ' ' + document.getElementById('spell-search').value")
    check("not while a box takes typing (control)", typed == "0x11111111 s", str(typed))
    await page.js("(() => { const s = document.getElementById('spell-search'); s.value = ''; s.dispatchEvent(new Event('input')); s.blur(); return true; })()")
    await page.until(f"{ids} === '[2,3,4]'", 3)
    await page.js("(() => { const f = document.getElementById('preview'); f.focus(); f.contentDocument.getElementById('eqoa').focus(); return true; })()")
    await page.key("w", "KeyW", 87)
    check("W in the preview steps back", await page.until(f"{visual} === '0x55555555'", 3) is True, str(await page.js(visual)))
    await page.js("document.querySelector('#visuals li[data-visual=\"0x55555555\"] button').click(); true")
    check("a spell and a visual make a pick", await page.js(sendable) is True and "Test Tap" in (await page.js("document.getElementById('send').textContent") or ""))
    await page.js("document.getElementById('who').value = 'Tester'; document.getElementById('note').value = 'it rang'; document.getElementById('send').click(); true")
    thanked = await page.until("document.getElementById('sent').textContent.startsWith('Thanks') && document.getElementById('sent').textContent", 5)
    check("the pick is sent as the server takes it", bool(thanked) and site.picks[-1:] == [{"spell": 4, "visual": "0x55555555", "name": "Tester", "note": "it rang"}],
          f"{thanked} {site.picks[-1:]}")
    # several spells, one visual (the user: "a check mark next to multiple spells and can select one spellfx")
    await page.js("for (const id of [2, 3]) document.querySelector('#spells li[data-id=\"' + id + '\"] input.pickbox').click(); true")
    told = await page.js("document.getElementById('pick-spell').textContent + ' | ' + document.getElementById('send').textContent")
    check("ticked spells make one pick for them all", "2 spells" in (told or "") and "these 2 spells" in (told or ""), str(told))
    before = len(site.picks)
    await page.js("document.getElementById('send').click(); true")
    sent2 = await page.until("document.getElementById('sent').textContent.startsWith('Thanks') && document.getElementById('sent').textContent.includes('all 2') && document.getElementById('sent').textContent", 5)
    got = site.picks[before:]
    check("one visual is sent for each ticked spell", bool(sent2) and sorted(p["spell"] for p in got) == [2, 3] and len({p["visual"] for p in got}) == 1, f"{sent2} {got}")
    check("the ticks are cleared after the send", await page.js("document.querySelectorAll('#spells input.pickbox:checked').length") == 0)
    check("no ticks: the pick is the spell picked again (control)", "Test Tap" in (await page.js("document.getElementById('send').textContent") or ""))
    await page.js("document.getElementById('who').value = 'flood'; document.getElementById('send').click(); true")
    refused = await page.until("document.getElementById('sent').textContent.startsWith('Not sent') && document.getElementById('sent').textContent", 5)
    check("a refusal is said, not thanked", "Too many picks" in (refused or "") and len(site.picks) == 3, str(refused))
    await open_fx()
    check("the name is kept for the next visit", await page.js("document.getElementById('who').value") == "flood")
    check("so is what a cast lands on", await page.js("document.getElementById('aim').value") == "both")
    await page.js("localStorage.removeItem('eqoa.spellfxName'); localStorage.removeItem('eqoa.spellfxAim'); true")
    await open_fx()
    check("none kept, the field is empty (control)", await page.js("document.getElementById('who').value") == "")
    check("and a cast lands by the spell (control)", await page.js("document.getElementById('aim').value") == "auto")
    # a spell GMs give its visual while the page is open leaves the list at the next refresh
    await page.until(f"{ids} === '[2,3,4]'", 5)
    SPELLFX_SPELLS[1]["standin"] = False  # Test Heal (id 2) has its visual now
    try:
        await page.js("eqoaSpellfx.refresh(); true")
        gone = await page.until(f"{ids} === '[3,4]'", 5)
        check("a spell given its visual meanwhile leaves the open page", gone is True, str(await page.js(ids)))
    finally:
        SPELLFX_SPELLS[1]["standin"] = True
    await page.js("eqoaSpellfx.refresh(); true")
    check("and comes back if it is put back on a stand-in (control)", await page.until(f"{ids} === '[2,3,4]'", 5) is True)
    check("the game's page links it", 'href="./spellfx.html"' in (HERE / "dist" / "index.html").read_text())
    build = json.loads((HERE / "dist" / "version.json").read_text())["build"]
    icons = [p for p in ("index", "fxview", "spellfx") if f'href="./v/{build}/disc.svg"' in (HERE / "dist" / f"{p}.html").read_text()]
    check("every page carries the program's icon, in its build", icons == ["index", "fxview", "spellfx"] and (HERE / "dist" / "v" / build / "disc.svg").is_file(), str(icons))

    # ---- typed: a phone's or a tablet's own keyboard for the game's edit
    # boxes, the client stood in for by eqoaWantText (main.js)
    await page.open(base + q)
    await page.js("window.__keys = []; document.getElementById('eqoa').addEventListener('keydown', (e) => window.__keys.push(e.key)); true")
    touch_up = "document.getElementById('eqoa').dispatchEvent(new PointerEvent('pointerup', {pointerType: 'touch', bubbles: true})); document.activeElement && document.activeElement.id"
    check("no edit box: a touch puts no keyboard up (control)", await page.js(touch_up) != "eqoatyped")
    await page.js("window.eqoaWantText(true); true")
    check("an edit box: a touch puts the focus in the page's input, its keyboard with it", await page.js(touch_up) == "eqoatyped")
    for ch in "Ab 1":
        await page.call("Input.insertText", text=ch)
    await page.key("Backspace", "Backspace", 8)
    await page.key("Enter", "Enter", 13)
    keys = await page.js("JSON.stringify(window.__keys)")
    check("what is typed there comes to the canvas as its keys", json.loads(keys or "null") == ["A", "b", " ", "1", "Backspace", "Enter"], str(keys))
    check("and none of it stays in the input", await page.js("document.getElementById('eqoatyped').value.trim()") == "")
    await page.js("window.eqoaWantText(false); true")
    check("the box gone, the focus is the canvas's again", await page.js("document.activeElement && document.activeElement.id") == "eqoa")
    check("and a touch puts no keyboard up any more", await page.js(touch_up) != "eqoatyped")

    await page.js("""
        Object.defineProperty(navigator, 'userActivation', {configurable: true, value: {isActive: true}});
        document.getElementById('eqoa').dispatchEvent(new PointerEvent('pointerdown', {pointerType: 'touch'}));
        window.eqoaWantText(true, true);
    """)
    active = "document.activeElement && document.activeElement.id"
    check("controller chat leaves focus on the canvas after a recent touch", await page.js(active) == "eqoa")
    check("a touch outside the controller chat editor keeps the device keyboard closed", await page.js(touch_up) == "eqoa")
    await page.js("window.eqoaFocusTouchText(); true")
    check("tapping the controller chat editor can still raise the device keyboard", await page.js(active) == "eqoatyped")
    await page.js("window.eqoaWantText(false); delete navigator.userActivation; true")
    check("closing controller chat returns focus to the canvas", await page.js(active) == "eqoa")

    # ---- fullscreen: Start puts the page full screen in its own click on a
    # computer whose browser keeps Escape for the page (Keyboard Lock) and on
    # a touch device (CDP's touch emulation: its pointer coarse), where a touch
    # on the game puts it back once it is left, but not while an edit box has
    # the keyboard; not where Escape would end it (no Keyboard Lock: a
    # stand-in), not with another window of the game open (multiboxing), not
    # on an iPhone. F11 stays the browser's: Chromium takes it before the page
    # in any full screen (checked headed, through X: README "In a browser").
    fs = "!!document.fullscreenElement"
    # the browser's own install offer kept from the page, so the card shows
    # what these checks put there (a stand-in offer is not trusted)
    quiet = await page.call("Page.addScriptToEvaluateOnNewDocument", source="addEventListener('beforeinstallprompt', (e) => { if (e.isTrusted) e.stopImmediatePropagation(); }, true);")

    async def start():
        """Start pressed in a click's activation, the disc picked: whether the
        page went full screen."""
        await page.open(base + q)
        await page.pick(a.iso)
        await page.gesture("document.getElementById('go').click(); true")
        return bool(await page.until(fs, 3))

    async def tap():
        await page.call("Input.dispatchTouchEvent", type="touchStart", touchPoints=[{"x": 300, "y": 300, "id": 1}])
        await page.call("Input.dispatchTouchEvent", type="touchEnd", touchPoints=[])

    async def leave():
        await page.js("document.exitFullscreen().then(() => true, () => true)")
        return bool(await page.until(f"!{fs}", 3))

    locks = await page.call("Page.addScriptToEvaluateOnNewDocument", source="""{ const k = navigator.keyboard;
      if (k && k.lock) { const l = k.lock.bind(k); k.lock = (keys) => { window.__locked = JSON.stringify(keys); return l(keys); }; } }""")
    try:
        check("a computer whose browser keeps Escape for the page: Start goes full screen", await start())
        said = await page.until("window.__locked", 3)
        check("Escape locked to the game there", said == '["Escape"]', str(said))
    finally:
        await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=locks["identifier"])
    nolock = await page.call("Page.addScriptToEvaluateOnNewDocument", source="Object.defineProperty(Navigator.prototype, 'keyboard', { configurable: true, get: () => undefined });")
    try:
        check("one whose browser can't (Firefox, Safari: a stand-in): no full screen (control)", not await start())
    finally:
        await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=nolock["identifier"])
    await page.open(base + q)
    other = devtools(a, "new?" + base, "PUT")
    try:
        devtools(a, f"activate/{a.target_id}")
        both = await page.until("eqoaWindows.live.length === 2 && document.visibilityState === 'visible'", 5)
        await page.pick(a.iso)
        await page.gesture("document.getElementById('go').click(); true")
        went = await page.until(fs, 2)
        check("another window of the game open (multiboxing): no full screen", bool(both) and not went, str(both))
    finally:
        devtools(a, f"close/{other['id']}")
        devtools(a, f"activate/{a.target_id}")
    await page.call("Emulation.setUserAgentOverride", userAgent="Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1")
    try:
        check("an iPhone: none (iOS lets no page there)", not await start())
        what = await page.js("document.getElementById('install').hidden ? '' : document.getElementById('install-what').textContent")
        check("its card says how: the Home Screen app", "Add to Home Screen" in (what or ""), str(what))
    finally:
        await page.call("Emulation.setUserAgentOverride", userAgent=ua)

    await page.call("Emulation.setTouchEmulationEnabled", enabled=True, maxTouchPoints=5)
    try:
        check("a touch device: Start goes full screen", await start())
        playing = await page.until("document.body.classList.contains('playing')", 60)
        left = await leave()
        await tap()
        check("left, a touch on the game puts it back", bool(playing) and left and bool(await page.until(fs, 3)), f"playing {playing}, left {left}")
        await page.js("eqoaWantText(true); true")
        await leave()
        await tap()
        await asyncio.sleep(0.5)
        check("not while an edit box has the keyboard (control): the touch puts it up", not await page.js(fs) and await page.js("document.activeElement && document.activeElement.id") == "eqoatyped")
        await page.js("eqoaWantText(false); true")
    finally:
        await page.call("Emulation.setTouchEmulationEnabled", enabled=False)
    check("a computer: Start goes full screen", await start())
    playing = await page.until("document.body.classList.contains('playing')", 60)
    await leave()
    await page.call("Input.dispatchMouseEvent", type="mousePressed", x=300, y=300, button="left", clickCount=1)
    await page.call("Input.dispatchMouseEvent", type="mouseReleased", x=300, y=300, button="left", clickCount=1)
    await asyncio.sleep(0.5)
    check("left, it stays left at a click on the game (control: a computer's is the player's)", bool(playing) and not await page.js(fs))

    # ---- install: the build is an app a browser can install (its manifest,
    # the drawn disc's icons); the card's button asks a Chromium-based
    # browser's own prompt (a stand-in offer: the real one comes when the
    # browser's rules say), elsewhere the card says which menu has it, and
    # started as the app it says nothing
    await page.open(base + q)
    man = await page.call("Page.getAppManifest") or {}
    parsed = json.loads(man.get("data") or "{}")
    check("the page names its build's manifest, which parses", re.search(r"/v/[0-9a-f]{12}/manifest\.json$", man.get("url", "")) is not None and not man.get("errors") and parsed.get("display") == "fullscreen",
          json.dumps(man.get("errors")) + " " + man.get("url", ""))
    installable = ((await page.call("Page.getInstallabilityErrors")) or {}).get("installabilityErrors")
    check("Chromium can install it: no installability error", installable == [], json.dumps(installable))
    await page.call("Page.navigate", url=base + "spellfx.html")
    await page.until("document.readyState === 'complete'", 10)
    bare = ((await page.call("Page.getInstallabilityErrors")) or {}).get("installabilityErrors")
    check("a page with no manifest can't be (control)", bool(bare), json.dumps(bare))
    build = json.loads((HERE / "dist" / "version.json").read_text())["build"]
    made = [i for i in ("icon-192.png", "icon-512.png", "icon-maskable-512.png", "apple-touch-icon.png") if (HERE / "dist" / "v" / build / i).read_bytes()[:8] == b"\x89PNG\r\n\x1a\n"]
    check("its icons are in the build, PNGs", len(made) == 4 and f'href="./v/{build}/apple-touch-icon.png"' in (HERE / "dist" / "index.html").read_text(), str(made))

    card = "JSON.stringify([!document.getElementById('install').hidden, !document.getElementById('install-go').hidden, document.getElementById('install-what').textContent])"
    offer = """(() => { const e = new Event('beforeinstallprompt');
      e.prompt = () => { window.__prompted = (window.__prompted || 0) + 1; return Promise.resolve(); };
      e.userChoice = Promise.resolve({ outcome: %s }); dispatchEvent(e); return true; })()"""
    await page.open(base + q)
    shown = json.loads(await page.js(card))
    check("a computer's browser that has not offered it: nothing on the card (control)", shown[:2] == [False, False], str(shown))
    await page.js(offer % "'accepted'")
    shown = json.loads(await page.js(card))
    check("one that offers it: the button", shown[:2] == [True, True] and "full screen" in shown[2], str(shown))
    await page.gesture("document.getElementById('install-go').click(); true")
    said = await page.until(f"{card}.includes('Installed:')", 3)
    check("pressed, the browser's own prompt; accepted, the card says so and the button goes", await page.js("window.__prompted") == 1 and bool(said) and not json.loads(await page.js(card))[1], str(await page.js(card)))
    await page.open(base + q)
    await page.js(offer % "'dismissed'")
    await page.gesture("document.getElementById('install-go').click(); true")
    await asyncio.sleep(0.3)
    shown = json.loads(await page.js(card))
    check("dismissed, the button goes (on a computer the card says nothing more)", shown[:2] == [False, False], str(shown))
    await page.call("Emulation.setTouchEmulationEnabled", enabled=True, maxTouchPoints=5)
    try:
        await page.open(base + q)
        shown = json.loads(await page.js(card))
        check("a phone's browser that has not offered it: its menu", shown[:2] == [True, False] and "Install app or Add to Home screen" in shown[2], str(shown))
        await page.call("Emulation.setUserAgentOverride", userAgent="Mozilla/5.0 (Android 14; Mobile; rv:131.0) Gecko/131.0 Firefox/131.0")
        await page.open(base + q)
        shown = json.loads(await page.js(card))
        check("Firefox on a phone: Firefox's menu", shown[:2] == [True, False] and "Firefox" in shown[2], str(shown))
    finally:
        await page.call("Emulation.setUserAgentOverride", userAgent=ua)
        await page.call("Emulation.setTouchEmulationEnabled", enabled=False)
    standalone = await page.call("Page.addScriptToEvaluateOnNewDocument", source="Object.defineProperty(Navigator.prototype, 'standalone', { configurable: true, get: () => true });")
    try:
        await page.open(base + q)
        await page.js(offer % "'accepted'")
        shown = json.loads(await page.js(card))
        check("started as the installed app: nothing on the card, offered or not", not shown[0], str(shown))
    finally:
        await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=standalone["identifier"])
    await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=quiet["identifier"])

    # ---- software: a browser drawing without the graphics card is told so
    # once, on the card's line, in a notice and on the status line in the
    # world (F3 20261027-003944: Windows' Microsoft Basic Render Driver,
    # which the card's check missed). Stand-ins, before the page loads: no
    # WebGPU and a renderer's name from WebGL2; then the client's own
    # graphics line as that player's client sent it.
    warp = "ANGLE (Microsoft, Microsoft Basic Render Driver (0x0000008C) Direct3D11 vs_5_0 ps_5_0, D3D11)"
    card = "ANGLE (NVIDIA, NVIDIA GeForce RTX 3060 (0x00002504) Direct3D11 vs_5_0 ps_5_0, D3D11)"
    gfx = "document.getElementById('gfx-state').textContent"
    soft = f"{notices}.includes('software-graphics')"
    told = "(document.querySelector('#notices .notice[data-key=software-graphics] .text') || {}).textContent || ''"
    status = "document.getElementById('status').textContent"

    async def probed(renderer):
        """The page opened on a stand-in renderer: the card's line once its
        check is done."""
        stub = await page.call("Page.addScriptToEvaluateOnNewDocument", source=f"""
            Object.defineProperty(Navigator.prototype, 'gpu', {{ configurable: true, get: () => undefined }});
            const get = WebGL2RenderingContext.prototype.getParameter;
            WebGL2RenderingContext.prototype.getParameter = function (p) {{
              return p === 0x9246 || p === 0x1F01 ? {json.dumps(renderer)} : get.call(this, p);
            }};""")
        try:
            await page.open(base + q)
            return await page.until(f"!{gfx}.startsWith('Checking') && {gfx}", 10) or ""
        finally:
            await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=stub["identifier"])

    line = await probed(warp)
    check("the page's probe on Basic Render Driver: the card says so", line.startswith("Graphics: WebGL2, drawn without the graphics card"), line)
    text = await page.until(told, 5) or ""
    check("and a notice says what to do", "without the graphics card" in text and "Use graphics acceleration when available" in text and "driver" in text, text)
    help_ = await page.js("document.getElementById('gfx-help').textContent") or ""
    check("the card's steps are acceleration's", "chrome://settings/system" in help_ and "chrome://flags" not in help_, help_)
    line = await probed(card)
    check("on a graphics card: WebGL2's line, no notice (control)", line.startswith("Graphics: WebGL2. It works") and not await page.js(soft), line)
    await page.js(f"document.body.classList.add('playing'); eqoaStatus({json.dumps('graphics: ' + card + ' (Gl)')}); eqoaStatus('booted · 60 fps · 300 MB'); true")
    check("nor from the client's adapter on one (control)", not await page.js(soft) and await page.js(status) == "booted · 60 fps · 300 MB", str(await page.js(status)))
    await page.js(f"eqoaStatus({json.dumps('graphics: ' + warp + ' (Gl)')}); eqoaStatus('booted · 27 fps · 300 MB'); true")
    check("the client's adapter on Basic Render Driver: the notice", bool(await page.until(soft, 5)))
    check("the card's line says so", (await page.js(gfx) or "").startswith("Graphics: WebGL2, drawn without the graphics card"), str(await page.js(gfx)))
    check("and the status line in the world", await page.js(status) == "booted · 27 fps · 300 MB · drawn without the graphics card", str(await page.js(status)))
    await page.js("[...document.querySelectorAll('#notices .notice[data-key=software-graphics] button')].find(b => b.textContent === 'Dismiss').click()")
    await page.js(f"eqoaStatus({json.dumps('graphics: ' + warp + ' (Gl)')}); eqoaStatus('booted · 27 fps · 300 MB'); true")
    await asyncio.sleep(0.3)
    check("dismissed, it is not raised again", not await page.js(soft) and "drawn without" in (await page.js(status) or ""))
    await page.js("document.body.classList.remove('playing'); true")

    # ---- simd: the client is built with WebAssembly's SIMD (build.sh). A
    # browser whose WebAssembly has none (Safari before 16.4, Firefox before
    # 89) is told which browsers run the game, not shown a compile error, and
    # the client is not fetched. A stand-in, before the page loads: validate
    # refuses the page's probe (a module of 31 bytes) alone.
    simd_told = "(document.querySelector('#notices .notice[data-key=\"problem:simd\"] .text') || {}).textContent || ''"
    nosimd = await page.call("Page.addScriptToEvaluateOnNewDocument", source="""
        { const validate = WebAssembly.validate;
          WebAssembly.validate = (b) => (b.byteLength === 31 ? false : validate(b)); }""")
    try:
        await page.call("Page.navigate", url=base + q)
        text = await page.until(simd_told, 15) or ""
        check("a browser without WebAssembly's SIMD is told which browsers run the game", "no SIMD" in text and "Safari 16.4" in text and "Chrome" in text and "Reload" not in text, text)
        check("and what takes it from a current one, and that the download needs none", "Enhance your security on the web" in text and "processor" in text and "downloaded game" in text, text)
        buttons = await page.js("[...document.querySelectorAll('#notices .notice[data-key=\"problem:simd\"] button')].map(b => b.textContent).join()")
        check("with nothing to reload by", buttons == "Dismiss", str(buttons))
        line = await page.js(status) or ""
        check("its status line says so", "no WebAssembly SIMD" in line, line)
        fetched = await page.js("performance.getEntriesByType('resource').some((e) => e.name.endsWith('eqoa_bg.wasm'))")
        check("and the client is not fetched", fetched is False, str(fetched))
    finally:
        await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=nosimd["identifier"])
    # one with WebAssembly turned off altogether (Safari's Lockdown Mode)
    wasm_told = "(document.querySelector('#notices .notice[data-key=\"problem:wasm\"] .text') || {}).textContent || ''"
    nowasm = await page.call("Page.addScriptToEvaluateOnNewDocument", source="delete globalThis.WebAssembly;")
    try:
        await page.call("Page.navigate", url=base + q)
        text = await page.until(wasm_told, 15) or ""
        check("a browser with WebAssembly turned off is told so", "WebAssembly turned off" in text and "Lockdown Mode" in text, text)
        shown = await page.js(notices) or ""
        check("and shown no page error for it", "problem:page" not in shown, shown)
    finally:
        await page.call("Page.removeScriptToEvaluateOnNewDocument", identifier=nowasm["identifier"])
    opened = await page.open(base + q)
    keys = await page.js(notices) or ""
    fetched = await page.js("performance.getEntriesByType('resource').some((e) => e.name.endsWith('eqoa_bg.wasm'))")
    check("with SIMD the client is fetched and loads, no such notice (control)", bool(opened) and fetched is True and "problem:simd" not in keys, f"{keys} {fetched}")

    errors = [l for l in page.lines if l.startswith("EXCEPTION") and "a test rejection" not in l]
    check("no exception in the page beyond the tests' own", not errors, "; ".join(errors[:3]))
    return failed


async def main(a):
    dist = Path(a.dist)
    if not (dist / "version.json").exists():
        sys.exit("no web/dist: run web/build.sh first")
    site = Site(dist)
    httpd = site.serve(a.http_port)
    base = f"http://127.0.0.1:{httpd.server_address[1]}/"
    if a.serve:
        print(f"serving {site.root} at {base}", flush=True)
        while True:
            await asyncio.sleep(3600)
    prof = Path(a.profile).expanduser()
    shutil.rmtree(prof, ignore_errors=True)
    prof.mkdir(parents=True)
    tmp = prof.parent / "tmp"
    tmp.mkdir(exist_ok=True)
    flags = [shutil.which("chromium") or "chromium", "--headless=new", f"--user-data-dir={prof}", f"--remote-debugging-port={a.port}",
             "--no-first-run", "--no-default-browser-check", "--window-size=1280,800", "--use-angle=vulkan", "--enable-features=Vulkan",
             "--ignore-gpu-blocklist", "--enable-gpu",
             # the stops played here are tests': none of their reports goes to the live report server
             "--host-resolver-rules=MAP eqoaclassic.com ~NOTFOUND", "about:blank"]
    env = dict(os.environ, TMPDIR=str(tmp), DBUS_SESSION_BUS_ADDRESS="disabled:")
    proc = subprocess.Popen(flags, env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(100):
            try:
                urllib.request.urlopen(f"http://127.0.0.1:{a.port}/json/version", timeout=1)
                break
            except OSError:
                await asyncio.sleep(0.1)
        req = urllib.request.Request(f"http://127.0.0.1:{a.port}/json/new?about:blank", method="PUT")
        target = json.load(urllib.request.urlopen(req))
        a.target_id = target["id"]
        async with websockets.connect(target["webSocketDebuggerUrl"], max_size=1 << 26) as ws:
            page = Page(ws)
            rt = asyncio.ensure_future(page.reader())
            await page.call("Runtime.enable")
            await page.call("Page.enable")
            failed = await tests(a, site, base, page)
            rt.cancel()
    finally:
        proc.terminate()
        try:
            proc.wait(5)
        except subprocess.TimeoutExpired:
            proc.kill()
        httpd.shutdown()
        shutil.rmtree(site.root, ignore_errors=True)
    print(f"{'all passed' if not failed else f'{len(failed)} failed'}")
    return 1 if failed else 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--iso", default=str(HERE.parent / "run" / "eqoa.iso"))
    ap.add_argument("--other-iso", help="a disc image other than Frontiers, for the disc check's other half")
    ap.add_argument("--iso-2002", help="the EverQuest Online Adventures (USA) disc image, for the 2002 checks")
    ap.add_argument("--dist", default=str(HERE / "dist"), help="the built page (build.sh's output)")
    ap.add_argument("--serve", action="store_true", help="only serve the site")
    ap.add_argument("--only", choices=["gpuguard", "oldgpu", "hidden", "missing"], help="run one scenario alone")
    ap.add_argument("--http-port", type=int, default=0)
    ap.add_argument("--port", type=int, default=9335)
    ap.add_argument("--profile", default="~/.cache/eqoa-rs-web/pagetest/profile")
    sys.exit(asyncio.run(main(ap.parse_args())))
