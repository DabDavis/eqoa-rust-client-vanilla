#!/usr/bin/env python3
"""Name the calls in a client's crash or freeze report.

A report's stack is a list of modules and offsets (crates/stackof), the
client's own as `self+0x53d1a0`: the players' programs carry no names. The
release workflow keeps each build's program and its names for 90 days
(`symbols-windows`, `symbols-linux`, .github/workflows/dev.yml); this prints
the report again with a function and a line beside each of the client's calls.

    tools/callnames.py REPORT              the build's names from its run (gh)
    tools/callnames.py REPORT --dir DIR    from DIR: eqoa.exe + eqoa.pdb, or eqoa

Needs llvm-symbolizer (it reads the .pdb itself).
"""

import argparse
import pathlib
import re
import shutil
import subprocess
import sys

REPO = "DabDavis/eqoa-rust-client-vanilla"
# the number, the offset, and where on the stack: `now` is where the thread
# is, any other where a call comes back to
CALL = re.compile(r"^\s*\d+: self\+0x([0-9a-f]+)( now|$| )")


def names(program, places):
    """`places` (an offset, and whether a call comes back to it) as functions
    with their lines, the innermost of the inlined ones first."""
    tool = shutil.which("llvm-symbolizer") or next((t for v in range(40, 14, -1) if (t := shutil.which(f"llvm-symbolizer-{v}"))), None)
    if not tool:
        sys.exit("callnames: llvm-symbolizer is not here (LLVM's)")
    ask = "".join(f"{at - back:#x}\n" for at, back in places)
    said = subprocess.run([tool, f"--obj={program}", "--relative-address", "--demangle"], input=ask, capture_output=True, text=True, check=True).stdout
    blocks = [b.split("\n") for b in said.strip("\n").split("\n\n")]
    return [list(zip(b[::2], b[1::2])) for b in blocks]


def shorter(where):
    """A source line's place, from the source tree's folder on."""
    where = where.replace("\\", "/")
    for root in ("/crates/", "/library/", "/src/"):
        if root in where:
            return where[where.index(root) + 1 :]
    return where.rsplit("/", 1)[-1]


def fetch(build, system):
    """The kept program and names of `build` (dev-1234567)."""

    def gh(*a):
        return subprocess.run(["gh", *a], capture_output=True, text=True, check=True).stdout.strip()

    commit = build.removeprefix("dev-")
    to = pathlib.Path.home() / ".cache/eqoa-symbols" / f"{commit}-{system}"
    if not to.exists():
        full = gh("api", f"repos/{REPO}/commits/{commit}", "--jq", ".sha")
        run = gh("run", "list", "--repo", REPO, "--workflow", "dev.yml", "--commit", full, "--json", "databaseId", "--jq", ".[0].databaseId")
        gh("run", "download", run, "--repo", REPO, "-n", f"symbols-{system}", "-D", str(to))
    return to


def main():
    ap = argparse.ArgumentParser(description="Name the calls in a client's crash or freeze report.")
    ap.add_argument("report")
    ap.add_argument("--dir", help="the program and its names, in place of the build's kept ones")
    a = ap.parse_args()
    lines = pathlib.Path(a.report).read_text(errors="replace").splitlines()
    fact = lambda k: next((l.split(": ", 1)[1] for l in lines if l.startswith(k + ": ")), "")
    system = fact("platform").split(" ")[0]
    where = pathlib.Path(a.dir) if a.dir else fetch(fact("build"), system)
    calls = {k: (int(m[1], 16), m[2] != " now") for k, l in enumerate(lines) if (m := CALL.match(l))}
    named = dict(zip(calls, names(where / ("eqoa.exe" if system == "windows" else "eqoa"), calls.values()))) if calls else {}
    for k, l in enumerate(lines):
        print(l)
        for f, w in named.get(k, []):
            print(f"        {f}  {shorter(w)}")


if __name__ == "__main__":
    main()
