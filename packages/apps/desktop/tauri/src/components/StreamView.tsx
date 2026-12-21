import { useCallback, useEffect, useRef } from "react";
import type { HelloMsg } from "../types";

/** Remote-control page — parity with the natives' deck/stream page.
 *  Renders the server's JPEG frames and injects mouse/keyboard input back
 *  through the same WS protocol (`mouse_move`/`mouse_button`/`scroll`/`key`/`text`). */

export type SendJson = (msg: Record<string, unknown>) => void;

const KEY_NAMES: Record<string, string> = {
  Escape: "Escape",
  Backspace: "Backspace",
  Enter: "Return",
  Tab: "Tab",
  ArrowUp: "ArrowUp",
  ArrowDown: "ArrowDown",
  ArrowLeft: "ArrowLeft",
  ArrowRight: "ArrowRight",
  Home: "Home",
  End: "End",
  PageUp: "PageUp",
  PageDown: "PageDown",
  Delete: "Delete",
  Insert: "Insert",
};

const keyName = (key: string): string | null => {
  if (KEY_NAMES[key]) return KEY_NAMES[key];
  if (/^F([1-9]|1[0-2])$/.test(key)) return key;
  if (key.length === 1) return key.toLowerCase();
  return null;
};

export const StreamView = ({
  hello,
  frameUrl,
  send,
  active,
}: {
  hello: HelloMsg | null;
  frameUrl: string | null;
  send: SendJson;
  active: boolean;
}) => {
  const boxRef = useRef<HTMLDivElement>(null);

  const mapToDesktop = useCallback(
    (clientX: number, clientY: number): { x: number; y: number } | null => {
      const el = boxRef.current;
      const sw = hello?.stream_width || 1280;
      const sh = hello?.stream_height || 720;
      const dw = hello?.desktop_width || sw;
      const dh = hello?.desktop_height || sh;
      if (!el) return null;
      const r = el.getBoundingClientRect();
      const scale = Math.min(r.width / sw, r.height / sh);
      const drawW = sw * scale;
      const drawH = sh * scale;
      const offX = (r.width - drawW) / 2;
      const offY = (r.height - drawH) / 2;
      const px = clientX - r.left - offX;
      const py = clientY - r.top - offY;
      if (px < 0 || py < 0 || px > drawW || py > drawH) return null;
      return {
        x: Math.round((px / drawW) * dw),
        y: Math.round((py / drawH) * dh),
      };
    },
    [hello],
  );

  const move = useCallback(
    (cx: number, cy: number) => {
      const p = mapToDesktop(cx, cy);
      if (p) send({ type: "mouse_move", x: p.x, y: p.y });
    },
    [mapToDesktop, send],
  );

  // Keyboard input — only while this page is the visible one.
  useEffect(() => {
    if (!active) return;
    const down = (e: KeyboardEvent) => {
      if (e.key.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
        send({ type: "text", text: e.key });
        e.preventDefault();
        return;
      }
      const name = keyName(e.key);
      if (!name) return;
      const mods = [
        e.ctrlKey ? "Control" : null,
        e.altKey ? "Alt" : null,
        e.shiftKey ? "Shift" : null,
        e.metaKey ? "Meta" : null,
      ].filter(Boolean);
      send({
        type: "key",
        key: mods.length ? [...mods, name].join("+") : name,
        state: "press",
      });
      e.preventDefault();
    };
    window.addEventListener("keydown", down);
    return () => window.removeEventListener("keydown", down);
  }, [active, send]);

  const button = useCallback(
    (which: number, state: "down" | "up") => {
      const b =
        which === 2
          ? "right"
          : which === 1
            ? "middle"
            : which === 3 || which === 4
              ? which === 3
                ? "back"
                : "forward"
              : "left";
      send({ type: "mouse_button", button: b, state });
    },
    [send],
  );

  return (
    <div
      ref={boxRef}
      className="relative h-full w-full touch-none overflow-hidden bg-black select-none"
      onPointerDown={(e) => {
        e.preventDefault();
        e.stopPropagation(); // pager swipe must not fight stream input
        move(e.clientX, e.clientY);
        button(e.button, "down");
      }}
      onPointerMove={(e) => {
        if (e.buttons !== 0 || e.pointerType === "mouse")
          move(e.clientX, e.clientY);
      }}
      onPointerUp={(e) => {
        e.stopPropagation();
        button(e.button, "up");
      }}
      onPointerCancel={(e) => {
        e.stopPropagation();
        button(e.button, "up");
      }}
      onContextMenu={(e) => e.preventDefault()}
      onWheel={(e) => {
        e.preventDefault();
        e.stopPropagation();
        const dy = Math.max(-10, Math.min(10, Math.trunc(e.deltaY / 40)));
        const dx = Math.max(-10, Math.min(10, Math.trunc(e.deltaX / 40)));
        if (dx !== 0 || dy !== 0) send({ type: "scroll", dx, dy });
      }}
    >
      {frameUrl ? (
        <img
          src={frameUrl}
          alt="desktop stream"
          className="absolute inset-0 h-full w-full object-contain"
          draggable={false}
        />
      ) : (
        <div className="absolute inset-0 flex items-center justify-center text-sm text-white/50">
          Waiting for frames…
        </div>
      )}
      <div className="absolute bottom-2 left-1/2 flex -translate-x-1/2 gap-1.5 rounded-full bg-black/60 px-2 py-1">
        {[
          ["ESC", "Escape"],
          ["TAB", "Tab"],
          ["↵", "Return"],
          ["⌫", "Backspace"],
          ["◀", "ArrowLeft"],
          ["▲", "ArrowUp"],
          ["▼", "ArrowDown"],
          ["▶", "ArrowRight"],
        ].map(([label, key]) => (
          <button
            key={key}
            className="flex h-9 w-9 items-center justify-center rounded-full bg-white/10 text-sm text-white active:bg-white/30"
            onPointerDown={(e) => e.stopPropagation()}
            onClick={() => send({ type: "key", key, state: "press" })}
          >
            {label}
          </button>
        ))}
      </div>
    </div>
  );
};
