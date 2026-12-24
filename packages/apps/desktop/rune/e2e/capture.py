#!/usr/bin/env python3
"""End-to-end capture for the OpenDeck Rune console.

Starts `e2e/mock_server.py` (canned wire-protocol data — no host probes, no
real ports/apps/clipboard) and runs the debug binary headlessly: Rune's
``--snap`` renders the view tree offscreen to PNG at a virtual timestamp, so
no window, no Screen Recording permission, and no real display are needed.
Theme is forced with RUNE_THEME=light|dark, the console tab is deep-linked
with OPENDECK_VIEW and the connection with OPENDECK_AUTOCONNECT (see
src/state.rs).

    python3 e2e/capture.py

Output: e2e/screenshots/{light,dark}/NN-name.png
"""

import argparse
import os
import subprocess
import sys
import time
import urllib.request
from pathlib import Path

APP_DIR = Path(__file__).resolve().parent.parent
E2E_DIR = Path(__file__).resolve().parent
SHOTS = E2E_DIR / "screenshots"
DEFAULT_BINARY = APP_DIR / "target" / "debug" / "opendeck-rune"
TOKEN = "e2e-opendeck-token-0123456789"
PORT = "47831"

# (shot name, OPENDECK_VIEW value or None for the connect screen)
SCENARIOS = [
    ("01-connect", None),
    ("02-screen", "screen"),
    ("03-overview", "overview"),
    ("04-pairing", "pairing"),
    ("05-server", "server"),
    ("06-system", "system"),
    ("07-ports", "ports"),
    ("08-apps", "apps"),
    ("09-clipboard", "clipboard"),
    ("10-controls", "controls"),
    ("11-workspaces", "workspaces"),
    ("12-ip", "ip"),
    ("13-dns", "dns"),
    ("14-bookmarks", "bookmarks"),
    ("15-calculator", "calculator"),
    ("16-converter", "converter"),
    ("17-widgets", "widgets"),
    ("18-clock", "clock"),
    ("19-world-clock", "world-clock"),
]

SIZE = "1180x760"  # AppSpec window size (main.rs)
SCALE = "2"
AT = "6"  # WS connect + HTTP fetches need real time to settle


def run(binary: Path, theme: str, name: str, view: str | None,
        realtime: bool) -> bool:
    env = dict(os.environ)
    env["RUNE_THEME"] = theme
    if view is None:
        env.pop("OPENDECK_AUTOCONNECT", None)
        env.pop("OPENDECK_VIEW", None)
    else:
        env["OPENDECK_AUTOCONNECT"] = "1"
        env["OPENDECK_HOST"] = "127.0.0.1"
        env["OPENDECK_PORT"] = PORT
        env["OPENDECK_TOKEN"] = TOKEN
        env["OPENDECK_VIEW"] = view
    out = SHOTS / theme / f"{name}.png"
    out.parent.mkdir(parents=True, exist_ok=True)
    cmd = [
        str(binary),
        "--snap", str(out),
        "--at", str(AT),
        "--size", SIZE,
        "--scale", SCALE,
    ]
    if realtime:
        cmd.append("--realtime")
    proc = subprocess.run(cmd, env=env, capture_output=True, text=True, timeout=180)
    if proc.returncode != 0 or not out.exists():
        print(f"FAIL {theme}/{name}: rc={proc.returncode}\n{proc.stderr[-800:]}")
        return False
    print(f"shot {out}")
    return True


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--theme", choices=["light", "dark", "both"], default="both")
    ap.add_argument("--scenario", help="run scenarios whose name starts with this")
    ap.add_argument("--realtime", action="store_true",
                    help="run the headless loop in real time (needed for WS/HTTP settle)")
    args = ap.parse_args()

    binary = DEFAULT_BINARY
    if not binary.exists():
        sys.exit(f"error: no binary at {binary}; run `cargo build` first")

    mock = subprocess.Popen(
        [sys.executable, str(E2E_DIR / "mock_server.py"), "--port", PORT],
        stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL,
    )
    deadline = time.monotonic() + 10
    healthy = False
    while time.monotonic() < deadline:
        try:
            with urllib.request.urlopen(f"http://127.0.0.1:{PORT}/health", timeout=2) as resp:
                if resp.status == 200:
                    healthy = True
                    break
        except Exception:
            pass
        time.sleep(0.2)
    if not healthy:
        mock.kill()
        sys.exit("error: mock_server.py did not become healthy")

    themes = ["light", "dark"] if args.theme == "both" else [args.theme]
    results = []
    try:
        for theme in themes:
            for name, view in SCENARIOS:
                if args.scenario and not name.startswith(args.scenario):
                    continue
                results.append(run(binary, theme, name, view, args.realtime))
    finally:
        mock.terminate()
        try:
            mock.wait(timeout=3)
        except subprocess.TimeoutExpired:
            mock.kill()

    ok = all(results)
    print(f"\n{'PASS' if ok else 'FAIL'}: {sum(results)}/{len(results)} scenarios")
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
