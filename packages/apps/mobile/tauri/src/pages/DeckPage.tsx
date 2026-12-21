import { useCallback, useEffect, useRef, useState } from "react";
import { useWakeLock } from "../hooks/useWakeLock";
import { fmtBytes } from "../lib/format";
import { APP_VERSION, BUILD_TIME } from "../lib/build";
import type {
  AppEntry,
  HelloMsg,
  PortEntry,
  StatsMsg,
  StatusMsg,
} from "../types";
import {
  PiArrowClockwise,
  PiCaretLeft,
  PiCaretRight,
  PiPower,
} from "react-icons/pi";
import { BOOKMARKS } from "../data/bookmarks";
import { cx, pageCls } from "../lib/ui";
import { AppsView } from "../components/AppsView";
import { BookmarksView, chunkBookmarks } from "../components/BookmarksView";
import { CalculatorView } from "../components/CalculatorView";
import { ClipboardView } from "../components/ClipboardView";
import { ConverterView } from "../components/ConverterView";
import { ControlView } from "../components/ControlView";
import { DnsView } from "../components/DnsView";
import { IPView } from "../components/IPView";
import { NfcView } from "../components/NfcView";
import { PortsView } from "../components/PortsView";
import { StreamView } from "../components/StreamView";
import { SystemView } from "../components/SystemView";
import { WorkspacesView } from "../components/WorkspacesView";
import { ClockPage } from "../widgets/ClockPage";
import { WidgetsPage } from "../widgets/WidgetsPage";
import { WorldClockPage } from "../widgets/WorldClockPage";

const BOOKMARK_PAGES = chunkBookmarks(BOOKMARKS);
const PAGE_COUNT = 15 + BOOKMARK_PAGES.length;
// Pager section order: stream, control, system, widgets, clock, world clock,
// ip, dns, ports, apps, workspaces, clipboard, nfc, calculator, converter,
// then bookmark pages.
const CALC_PAGE = 13;

const NAV_BTN_CLS =
  "size-8 rounded-full border border-neutral bg-base-300 text-base-content text-base leading-none cursor-pointer shrink-0 inline-flex items-center justify-center p-0 active:bg-primary active:text-primary-content active:border-primary";
const ICON_BTN_CLS =
  "size-8 rounded-full border border-neutral bg-base-300 text-primary text-base leading-none cursor-pointer shrink-0 inline-flex items-center justify-center p-0 active:bg-primary active:text-primary-content active:border-primary";
const ICON_BTN_DANGER_CLS =
  "size-8 rounded-full border border-error/40 bg-base-300 text-error text-base leading-none cursor-pointer shrink-0 inline-flex items-center justify-center p-0 active:bg-error active:text-white active:border-error";
const WAKE_BADGE_CLS =
  "text-xs font-semibold px-2 py-0.5 rounded-full border border-neutral text-muted shrink-0";
// Client → server message types that act on the host; a "view"-scoped token
// is rejected for these server-side, so don't bother sending them.
const INPUT_TYPES = new Set([
  "mouse_move",
  "mouse_button",
  "scroll",
  "key",
  "text",
  "run_action",
]);
const VERSION_BTN_CLS =
  "text-xs font-semibold px-2 py-0.5 rounded-full border border-neutral bg-base-300 text-muted cursor-pointer shrink-0 active:bg-primary active:text-primary-content active:border-primary";

export const DeckPage = ({
  host,
  port,
  token,
  onClose,
}: {
  host: string;
  port: string;
  token: string;
  onClose: () => void;
}) => {
  // The page's own scheme decides http(s)/ws(s): when the UI is served over
  // the server's --tls HTTPS port, API calls and the socket must use TLS too
  // (and https is what unlocks the Screen Wake Lock API on iOS).
  const secure = window.location.protocol === "https:";
  const base = `${secure ? "https" : "http"}://${host}:${port}`;
  const [statusText, setStatusText] = useState("connecting…");
  const [statusOk, setStatusOk] = useState(false);
  const [hello, setHello] = useState<HelloMsg | null>(null);
  const [stats, setStats] = useState<StatsMsg | null>(null);
  const [server, setServer] = useState<StatusMsg | null>(null);
  const [ports, setPorts] = useState<PortEntry[] | null>(null);
  const [apps, setApps] = useState<AppEntry[] | null>(null);
  const [page, setPage] = useState(0);
  const [calcExpr, setCalcExpr] = useState("");
  const [frameUrl, setFrameUrl] = useState<string | null>(null);
  const frameUrlRef = useRef<string | null>(null);
  const [confirming, setConfirming] = useState(false);
  const [showBuild, setShowBuild] = useState(false);
  const wake = useWakeLock();
  const viewOnly = hello?.scope === "view";

  const wsRef = useRef<WebSocket | null>(null);
  const pollRef = useRef<ReturnType<typeof setInterval> | null>(null);

  const setDeckStatus = useCallback((text: string, ok: boolean) => {
    setStatusText(text);
    setStatusOk(ok);
  }, []);

  const pollHttp = useCallback(async () => {
    const auth = `token=${encodeURIComponent(token)}`;
    try {
      const r = await fetch(`${base}/status?${auth}`);
      setServer(await r.json());
    } catch {
      /* ignore */
    }
    if (!viewOnly) {
      try {
        const r = await fetch(`${base}/ports?${auth}`);
        setPorts(await r.json());
      } catch {
        /* ignore */
      }
      try {
        const r = await fetch(`${base}/apps?${auth}`);
        const list: AppEntry[] = await r.json();
        setApps(list);
      } catch {
        /* ignore */
      }
    }
  }, [base, token, viewOnly]);

  useEffect(() => {
    let closed = false;
    const url = `${secure ? "wss" : "ws"}://${host}:${port}/ws?token=${encodeURIComponent(token)}`;
    const ws = new WebSocket(url);
    ws.binaryType = "blob";
    wsRef.current = ws;

    ws.onopen = () => {
      ws.send(
        JSON.stringify({ type: "hello", name: "OpenDeck Web", version: 1 }),
      );
      setDeckStatus("connected", true);
      pollHttp();
      pollRef.current = setInterval(pollHttp, 5000);
    };

    ws.onmessage = (ev) => {
      if (typeof ev.data !== "string") {
        // Binary JPEG frame — show on the stream page.
        const url = URL.createObjectURL(
          ev.data instanceof Blob ? ev.data : new Blob([ev.data]),
        );
        if (frameUrlRef.current) URL.revokeObjectURL(frameUrlRef.current);
        frameUrlRef.current = url;
        setFrameUrl(url);
        return;
      }
      let msg: Record<string, unknown>;
      try {
        msg = JSON.parse(ev.data);
      } catch {
        return;
      }
      if (msg.type === "hello") {
        setHello(msg as unknown as HelloMsg);
      } else if (msg.type === "error") {
        setDeckStatus(`error: ${msg.message}`, false);
      } else if (msg.type === "stats") {
        setStats(msg as unknown as StatsMsg);
        const s = msg as unknown as StatsMsg;
        setDeckStatus(
          `cpu ${s.cpu_percent != null ? s.cpu_percent.toFixed(0) + "%" : "?"} · ${fmtBytes(s.mem_used)}/${fmtBytes(s.mem_total)}`,
          true,
        );
      }
    };

    ws.onclose = () => {
      if (closed) return;
      setDeckStatus("disconnected", false);
      onClose();
    };
    ws.onerror = () => {
      setDeckStatus("connection failed", false);
    };

    // Auto-disconnect on exit — parity with the native apps' onStop/background
    // hooks. pagehide fires on tab close, navigation, and mobile backgrounding.
    const onPageHide = () => ws.close();
    window.addEventListener("pagehide", onPageHide);

    return () => {
      closed = true;
      window.removeEventListener("pagehide", onPageHide);
      if (pollRef.current) clearInterval(pollRef.current);
      if (frameUrlRef.current) URL.revokeObjectURL(frameUrlRef.current);
      ws.close();
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [host, port, token]);

  const goTo = useCallback((i: number) => {
    setPage(Math.max(0, Math.min(PAGE_COUNT - 1, i)));
  }, []);

  const startX = useRef<number | null>(null);

  const send = useCallback(
    (msg: Record<string, unknown>) => {
      if (viewOnly && INPUT_TYPES.has(String(msg.type))) return;
      const ws = wsRef.current;
      if (ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(msg));
    },
    [viewOnly],
  );

  const openUrl = useCallback(
    (url: string) => {
      if (viewOnly) return;
      fetch(`${base}/open?token=${encodeURIComponent(token)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url }),
      }).catch(() => {});
    },
    [base, token, viewOnly],
  );

  const wakeBadge =
    wake.state == null ? null : wake.state === "awake" ? (
      <span
        className={cx(WAKE_BADGE_CLS, "text-success border-success/40")}
        title={wake.detail || "screen wake lock API"}
      >
        awake
      </span>
    ) : wake.state === "playing" ? (
      <span
        className={cx(WAKE_BADGE_CLS, "text-info border-info/40")}
        title={wake.detail || "hidden video fallback"}
      >
        playing
      </span>
    ) : (
      <span
        className={cx(WAKE_BADGE_CLS, "text-error border-error/40")}
        title={wake.detail || "screen wake lock"}
      >
        sleeping
      </span>
    );

  return (
    <div className="relative flex h-full flex-col overflow-hidden pt-[calc(14px+env(safe-area-inset-top))] pr-[calc(14px+env(safe-area-inset-right))] pb-[calc(14px+env(safe-area-inset-bottom))] pl-[calc(14px+env(safe-area-inset-left))]">
      <div className="mb-3 flex items-center gap-2.5">
        <button
          className={NAV_BTN_CLS}
          aria-label="previous"
          title="previous"
          onClick={() => goTo(page - 1)}
        >
          <PiCaretLeft />
        </button>
        <span className="font-bold tracking-tight">OpenDeck</span>
        <span
          className={cx(
            "size-2.5 shrink-0 rounded-full",
            statusOk ? "bg-success" : "bg-error",
          )}
        />
        <span className="text-muted truncate text-xs">{statusText}</span>
        {wakeBadge}
        {viewOnly && (
          <span
            className={cx(WAKE_BADGE_CLS, "text-warning border-warning/40")}
            title="view-only token — input and host controls are disabled"
          >
            view only
          </span>
        )}
        <span className="flex-1" />
        <button
          className={VERSION_BTN_CLS}
          aria-label={`version ${APP_VERSION}`}
          title="version"
          onClick={() => setShowBuild(true)}
        >
          v{APP_VERSION}
        </button>
        <button
          className={ICON_BTN_CLS}
          aria-label="refresh"
          title="refresh"
          onClick={pollHttp}
        >
          <PiArrowClockwise />
        </button>
        <button
          className={ICON_BTN_DANGER_CLS}
          aria-label="disconnect"
          title="disconnect"
          onClick={() => setConfirming(true)}
        >
          <PiPower />
        </button>
        <button
          className={NAV_BTN_CLS}
          aria-label="next"
          title="next"
          onClick={() => goTo(page + 1)}
        >
          <PiCaretRight />
        </button>
      </div>

      <div
        className="relative min-h-0 flex-1 touch-pan-y overflow-hidden"
        onPointerDown={(e) => {
          startX.current = e.clientX;
        }}
        onPointerUp={(e) => {
          if (startX.current == null) return;
          const dx = e.clientX - startX.current;
          startX.current = null;
          if (Math.abs(dx) > 50) goTo(page + (dx < 0 ? 1 : -1));
        }}
        onPointerCancel={() => {
          startX.current = null;
        }}
      >
        <div
          className="ease flex h-full transition-transform duration-300"
          style={{ transform: `translateX(-${page * 100}%)` }}
        >
          <section className={cx(pageCls, "overflow-hidden p-0")}>
            <StreamView
              hello={hello}
              frameUrl={frameUrl}
              send={send}
              active={page === 0}
            />
          </section>
          <section className={pageCls}>
            <ControlView base={base} token={token} />
          </section>
          <section className={pageCls}>
            <SystemView stats={stats} hello={hello} server={server} />
          </section>
          <section className={pageCls}>
            <WidgetsPage />
          </section>
          <section className={pageCls}>
            <ClockPage />
          </section>
          <section className={pageCls}>
            <WorldClockPage />
          </section>
          <section className={pageCls}>
            <IPView host={host} port={port} secure={secure} />
          </section>
          <section className={pageCls}>
            <DnsView />
          </section>
          <section className={pageCls}>
            <PortsView ports={ports} base={base} token={token} />
          </section>
          <section className={pageCls}>
            <AppsView apps={apps} />
          </section>
          <section className={pageCls}>
            <WorkspacesView base={base} token={token} />
          </section>
          <section className={pageCls}>
            <ClipboardView base={base} token={token} />
          </section>
          <section className={pageCls}>
            <NfcView />
          </section>
          <section className={pageCls}>
            <CalculatorView
              expression={calcExpr}
              onExpression={setCalcExpr}
              active={page === CALC_PAGE}
            />
          </section>
          <section className={pageCls}>
            <ConverterView expression={calcExpr} />
          </section>
          {BOOKMARK_PAGES.map((items, i) => (
            <section className={pageCls} key={i}>
              <BookmarksView
                items={items}
                index={i}
                total={BOOKMARK_PAGES.length}
                onOpen={openUrl}
              />
            </section>
          ))}
        </div>
      </div>

      <div className="pointer-events-none absolute bottom-[calc(8px+env(safe-area-inset-bottom))] left-1/2 z-10 flex -translate-x-1/2 gap-2">
        {Array.from({ length: PAGE_COUNT }, (_, i) => (
          <button
            key={i}
            className={cx(
              "pointer-events-auto size-2 cursor-pointer rounded-full border-0 p-0",
              i === page ? "bg-primary" : "bg-white/25",
            )}
            onClick={() => goTo(i)}
            aria-label={`page ${i + 1}`}
          />
        ))}
      </div>

      {showBuild && (
        <div
          className="modal modal-open bg-black/60 backdrop-blur-sm"
          role="dialog"
          aria-modal="true"
          onClick={() => setShowBuild(false)}
        >
          <div
            className="modal-box max-w-xs"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 className="text-base font-bold">OpenDeck v{APP_VERSION}</h3>
            <p className="text-muted mt-1 text-sm">Built {BUILD_TIME}</p>
            <div className="modal-action">
              <button
                className="btn btn-ghost btn-sm"
                onClick={() => setShowBuild(false)}
              >
                Close
              </button>
            </div>
          </div>
        </div>
      )}

      {confirming && (
        <div
          className="modal modal-open bg-black/60 backdrop-blur-sm"
          role="dialog"
          aria-modal="true"
          onClick={() => setConfirming(false)}
        >
          <div
            className="modal-box max-w-xs"
            onClick={(e) => e.stopPropagation()}
          >
            <h3 className="text-base font-bold">Disconnect?</h3>
            <p className="text-muted mt-1 text-sm">
              The dashboard will close and return to the connect screen.
            </p>
            <div className="modal-action">
              <button
                className="btn btn-ghost btn-sm"
                onClick={() => setConfirming(false)}
              >
                Cancel
              </button>
              <button className="btn btn-error btn-sm" onClick={onClose}>
                Disconnect
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
