#!/usr/bin/env python3
"""Mock OpenDeck server for e2e captures — canned data only, no host probes.

Implements the wire surface the Rune console consumes:
  - HTTP GET  /health /status /devices /actions /ports /apps /clipboard
              /controls /workspaces /net/ip /net/dns
  - HTTP POST/DELETE stubs (controls, clipboard, workspaces) -> 200 "ok"
  - WS /ws?token=... -> hello + stats JSON events, then a static JPEG frame
    stream (a rendered mock desktop, generated with Pillow)

Run by e2e/capture.py via `sys.executable`; requires `websockets` and `pillow`
(uv run --with websockets --with pillow).
"""

import argparse
import asyncio
import io
import json
import time
from urllib.parse import urlparse, parse_qs

import websockets
from PIL import Image, ImageDraw

TOKEN = "e2e-opendeck-token-0123456789"

NOW = int(time.time())


def mock_jpeg() -> bytes:
    """Render a fake desktop: wallpaper, menu bar, three app windows."""
    w, h = 1440, 900
    img = Image.new("RGB", (w, h), (32, 34, 40))
    d = ImageDraw.Draw(img)
    # wallpaper gradient bands
    for y in range(0, h - 28, 4):
        t = y / h
        d.line([(0, y), (w, y)], fill=(int(38 + 20 * t), int(42 + 22 * t), int(56 + 30 * t)))
    # menu bar
    d.rectangle([0, 0, w, 28], fill=(18, 19, 24))
    d.text((16, 8), "Finder   File   Edit   View   Go   Window   Help", fill=(220, 220, 225))
    d.text((w - 140, 8), "Mon 12:00", fill=(220, 220, 225))
    # three fake windows
    windows = [
        (60, 70, 560, 380, (245, 245, 247), "Documents — 3 items"),
        (660, 140, 720, 440, (250, 250, 252), "notes.md — TextEdit"),
        (240, 480, 420, 300, (240, 242, 245), "Terminal"),
    ]
    for x, y, ww, hh, bg, title in windows:
        d.rectangle([x, y, x + ww, y + hh], fill=(30, 31, 36))
        d.rectangle([x + 1, y + 1, x + ww - 1, y + hh - 1], fill=bg)
        d.rectangle([x + 1, y + 1, x + ww - 1, y + 27], fill=(228, 229, 233))
        d.ellipse([x + 14, y + 9, x + 22, y + 17], fill=(255, 95, 86))
        d.ellipse([x + 28, y + 9, x + 36, y + 17], fill=(255, 189, 46))
        d.ellipse([x + 42, y + 9, x + 50, y + 17], fill=(39, 201, 63))
        d.text((x + 80, y + 8), title, fill=(60, 60, 70))
        # fake content rows
        for i in range(5):
            ry = y + 44 + i * 26
            d.rectangle([x + 16, ry, x + 16 + (ww - 32) * (0.4 + 0.12 * i % 3), ry + 10],
                        fill=(200 - 20 * i, 202 - 20 * i, 210 - 20 * i))
    # dock
    d.rectangle([0, h - 60, w, h], fill=(20, 21, 26))
    for i in range(8):
        d.rounded_rectangle([w // 2 - 180 + i * 48, h - 52, w // 2 - 150 + i * 48, h - 16],
                            radius=10, fill=(70 + i * 15, 90 + i * 10, 140 + i * 8))
    buf = io.BytesIO()
    img.save(buf, format="JPEG", quality=80)
    return buf.getvalue()


JPEG = mock_jpeg()

ROUTES = {
    "/health": {"ok": True},
    "/status": {"clients": 1, "desktop_width": 1440, "desktop_height": 900, "fps": 15},
    "/devices": [{
        "id": 1, "name": "Mock Phone", "addr": "192.0.2.10", "connected_at": NOW - 3600,
        "token_name": "primary",
    }],
    "/actions": [
        {"name": "Mute", "kind": "audio", "detail": "toggle output mute"},
        {"name": "Sleep display", "kind": "power", "detail": "turn the display off"},
        {"name": "Lock screen", "kind": "session", "detail": "lock the session"},
    ],
    "/ports": [
        {"protocol": "tcp", "address": "127.0.0.1", "port": 8080, "state": "LISTEN", "pid": 4101, "process": "mock-server"},
        {"protocol": "tcp", "address": "0.0.0.0", "port": 47821, "state": "LISTEN", "pid": 4200, "process": "mock-deck"},
        {"protocol": "tcp", "address": "127.0.0.1", "port": 5432, "state": "LISTEN", "pid": 4302, "process": "postgres"},
        {"protocol": "tcp", "address": "127.0.0.1", "port": 6379, "state": "LISTEN", "pid": 4310, "process": "redis-server"},
        {"protocol": "udp", "address": "0.0.0.0", "port": 5353, "state": "LISTEN", "pid": 4400, "process": "mdns"},
        {"protocol": "tcp", "address": "127.0.0.1", "port": 3000, "state": "LISTEN", "pid": 4500, "process": "node"},
    ],
    "/apps": [
        {"pid": 4200, "name": "mock-deck", "cpu_percent": 1.2, "mem_bytes": 84_200_000},
        {"pid": 4101, "name": "mock-server", "cpu_percent": 0.4, "mem_bytes": 51_700_000},
        {"pid": 4302, "name": "postgres", "cpu_percent": 2.8, "mem_bytes": 210_500_000},
        {"pid": 4310, "name": "redis-server", "cpu_percent": 0.9, "mem_bytes": 12_300_000},
        {"pid": 4500, "name": "node", "cpu_percent": 4.1, "mem_bytes": 380_000_000},
        {"pid": 4600, "name": "Finder", "cpu_percent": 0.2, "mem_bytes": 96_400_000},
    ],
    "/clipboard": [
        {"id": 3, "content": "https://example.com/mock-release-notes", "is_url": True, "created_at": NOW - 120, "copied_count": 4},
        {"id": 2, "content": "Quarterly report draft — mock data only", "is_url": False, "created_at": NOW - 3600, "copied_count": 1},
        {"id": 1, "content": "192.0.2.55", "is_url": False, "created_at": NOW - 7200, "copied_count": 2},
    ],
    "/controls": {
        "platform": "mock",
        "controls": [
            {"id": "wifi", "label": "Wi-Fi", "kind": "toggle", "supported": True, "on": True, "value": None, "detail": None},
            {"id": "sound", "label": "Sound", "kind": "toggle", "supported": True, "on": True, "value": None, "detail": None},
            {"id": "bluetooth", "label": "Bluetooth", "kind": "toggle", "supported": True, "on": False, "value": None, "detail": None},
            {"id": "brightness", "label": "Brightness", "kind": "slider", "supported": True, "on": None, "value": 72, "detail": None},
            {"id": "keyboard-layout", "label": "Keyboard layout", "kind": "select", "supported": True, "on": None, "value": 0, "detail": "US"},
        ],
    },
    "/workspaces": {
        "supported": True,
        "permission": "granted",
        "workspaces": [{
            "id": "ws-1", "name": "Focus", "created_at": NOW - 86400, "updated_at": NOW - 3600,
            "windows": [
                {"id": "w1", "app": "TextEdit", "title": "notes.md",
                 "screen_id": "main", "zone": {"x": 0.05, "y": 0.06, "width": 0.5, "height": 0.6}},
                {"id": "w2", "app": "Terminal", "title": "zsh",
                 "screen_id": "main", "zone": {"x": 0.58, "y": 0.06, "width": 0.37, "height": 0.6}},
            ],
        }],
    },
    "/net/ip": {
        "public": {
            "ip": "198.51.100.23", "version": "4", "city": "Mockville",
            "region": "Testland", "country_name": "Example", "country_code": "EX",
            "postal": "00000", "latitude": "0.0", "longitude": "0.0",
            "timezone": "UTC", "org": "Example ISP", "asn": "AS64500",
            "provider": "MockNet",
        },
        "interfaces": [
            {"name": "en0", "addresses": ["192.0.2.10", "fe80::1"]},
            {"name": "lo0", "addresses": ["127.0.0.1", "::1"]},
        ],
    },
}

DNS_RESULT = {
    "domain": "example.com",
    "a": ["93.184.216.34"],
    "aaaa": ["2606:2800:220:1:248:1893:25c8:1946"],
    "cname": "",
    "mx": ["10 mail.example.com"],
    "ns": ["ns1.example.net", "ns2.example.net"],
    "txt": ["v=spf1 -all"],
}


def http_response(status: int, payload) -> "websockets.http11.Response":
    from websockets.http11 import Response
    from websockets.datastructures import Headers

    if isinstance(payload, (dict, list)):
        body = json.dumps(payload).encode()
        ctype = "application/json"
    else:
        body = str(payload).encode()
        ctype = "text/plain"
    return Response(status, "OK" if status == 200 else "Error",
                    Headers([("content-type", ctype),
                             ("content-length", str(len(body)))]), body)


def route(path: str, query: str):
    """Return (status, payload) for a plain-HTTP request, or None for /ws."""
    if path == "/ws":
        return None
    if path == "/net/dns":
        domain = parse_qs(query).get("domain", ["example.com"])[0]
        return 200, {**DNS_RESULT, "domain": domain}
    if path in ROUTES:
        return 200, ROUTES[path]
    return 404, {"error": "not found"}


async def process_request(connection, request):
    """Serve REST endpoints on the same port as the WebSocket upgrade."""
    if "upgrade" in {k.lower() for k in request.headers} and \
            request.headers.get("Upgrade", "").lower() == "websocket":
        return None  # let websockets handle the handshake
    parsed = urlparse(request.path)
    routed = route(parsed.path, parsed.query)
    if routed is None:
        return None
    status, payload = routed
    return http_response(status, payload)


async def stream_frames(ws):
    hello = {
        "type": "hello", "version": 1, "name": "Mock Phone",
        "scope": "full", "desktop_width": 1440, "desktop_height": 900,
        "stream_width": 1440, "stream_height": 900, "fps": 15, "max_fps": 30,
    }
    stats = {
        "type": "stats", "cpu_percent": 12.5, "mem_used": 8_500_000_000,
        "mem_total": 16_000_000_000, "swap_used": 0, "swap_total": 1_000_000_000,
        "disk_used": 220_000_000_000, "disk_total": 500_000_000_000,
        "net_rx_rate": 1_200_000, "net_tx_rate": 400_000, "uptime_secs": 86_400,
        "battery_percent": 87.0, "battery_state": "ac", "memory_pressure": 0.2,
        "host_model": "MacBookPro18,3", "cpu_brand": "Apple M1 Pro",
        "physical_cores": 8, "logical_cores": 8,
        "load_avg_1": 1.2, "load_avg_5": 0.9, "load_avg_15": 0.8,
        "mem_active": 6_000_000_000, "mem_wired": 1_500_000_000,
        "mem_compressed": 300_000_000, "mem_cached": 2_000_000_000,
        "mem_inactive": 1_800_000_000, "mem_free": 500_000_000,
        "disk_free": 280_000_000_000, "disk_purgeable": 10_000_000_000,
    }
    await ws.send(json.dumps(hello))
    await ws.send(json.dumps(stats))
    while True:
        await ws.send(JPEG)
        await asyncio.sleep(0.4)


async def ws_handler(ws):
    sender = asyncio.create_task(stream_frames(ws))
    try:
        async for _ in ws:
            pass  # client input frames — ignored by the mock
    finally:
        sender.cancel()


async def main(port: int):
    async with websockets.serve(
        ws_handler, "127.0.0.1", port,
        process_request=process_request,
        ping_interval=None,
    ):
        print(f"mock opendeck server on http://127.0.0.1:{port} (ws /ws)")
        await asyncio.Future()  # run forever


if __name__ == "__main__":
    ap = argparse.ArgumentParser()
    ap.add_argument("--port", type=int, default=47831)
    args = ap.parse_args()
    asyncio.run(main(args.port))
