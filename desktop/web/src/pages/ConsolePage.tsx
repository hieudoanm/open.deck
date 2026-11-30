import { useCallback, useEffect, useRef, useState } from "react";
import {
  PiAppWindow,
  PiArrowClockwise,
  PiArrowsLeftRight,
  PiBookmarkSimple,
  PiCalculator,
  PiChartLine,
  PiChartPieSlice,
  PiClipboardText,
  PiClock,
  PiCpu,
  PiDesktop,
  PiGlobe,
  PiGlobeHemisphereWest,
  PiHardDrives,
  PiMonitor,
  PiNetwork,
  PiPlugsConnected,
  PiPower,
  PiQrCode,
  PiSlidersHorizontal,
} from "react-icons/pi";
import type { IconType } from "react-icons";
import { APP_VERSION, BUILD_TIME } from "../lib/build";
import { cx } from "../lib/ui";
import { fmtBytes } from "../lib/format";
import type {
  AppEntry,
  HelloMsg,
  PortEntry,
  StatsMsg,
  StatusMsg,
} from "../types";
import { AppsView } from "../components/AppsView";
import { BookmarksView, chunkBookmarks } from "../components/BookmarksView";
import { CalculatorView } from "../components/CalculatorView";
import { ClipboardView } from "../components/ClipboardView";
import { ControlView } from "../components/ControlView";
import { ConverterView } from "../components/ConverterView";
import { DnsView } from "../components/DnsView";
import { IPView } from "../components/IPView";
import { OverviewView } from "../components/OverviewView";
import { PairingView } from "../components/PairingView";
import { PortsView } from "../components/PortsView";
import { ServerView } from "../components/ServerView";
import { StreamView } from "../components/StreamView";
import { SystemView } from "../components/SystemView";
import { WorkspacesView } from "../components/WorkspacesView";
import { BOOKMARKS } from "../data/bookmarks";
import { ClockPage } from "../widgets/ClockPage";
import { WidgetsPage } from "../widgets/WidgetsPage";
import { WorldClockPage } from "../widgets/WorldClockPage";

type View =
  | "screen"
  | "overview"
  | "pairing"
  | "server"
  | "system"
  | "ports"
  | "apps"
  | "clipboard"
  | "controls"
  | "workspaces"
  | "ip"
  | "dns"
  | "bookmarks"
  | "calc"
  | "convert"
  | "widgets"
  | "clock"
  | "worldclock";

const NAV: {
  group: string;
  items: { id: View; label: string; icon: IconType }[];
}[] = [
  {
    group: "Session",
    items: [
      { id: "screen", label: "Screen", icon: PiMonitor },
      { id: "overview", label: "Overview", icon: PiChartPieSlice },
      { id: "pairing", label: "Pairing", icon: PiQrCode },
      { id: "server", label: "Server", icon: PiHardDrives },
    ],
  },
  {
    group: "Host",
    items: [
      { id: "system", label: "System", icon: PiCpu },
      { id: "ports", label: "Ports", icon: PiPlugsConnected },
      { id: "apps", label: "Apps", icon: PiAppWindow },
      { id: "clipboard", label: "Clipboard", icon: PiClipboardText },
      { id: "controls", label: "Controls", icon: PiSlidersHorizontal },
      { id: "workspaces", label: "Workspaces", icon: PiDesktop },
    ],
  },
  {
    group: "Network",
    items: [
      { id: "ip", label: "IP Info", icon: PiGlobe },
      { id: "dns", label: "DNS", icon: PiNetwork },
    ],
  },
  {
    group: "Tools",
    items: [
      { id: "bookmarks", label: "Bookmarks", icon: PiBookmarkSimple },
      { id: "calc", label: "Calculator", icon: PiCalculator },
      { id: "convert", label: "Converter", icon: PiArrowsLeftRight },
      { id: "widgets", label: "Widgets", icon: PiChartLine },
      { id: "clock", label: "Clock", icon: PiClock },
      { id: "worldclock", label: "World Clock", icon: PiGlobeHemisphereWest },
    ],
  },
];

const BOOKMARK_PAGES = chunkBookmarks(BOOKMARKS);

const NAV_ITEM_CLS =
  "flex w-full items-center gap-2 rounded-lg px-3 py-1.5 text-sm text-left cursor-pointer border-0 bg-transparent text-muted hover:text-base-content hover:bg-base-300";
const NAV_ITEM_ACTIVE_CLS = "bg-primary/15 text-primary hover:bg-primary/15";

export const ConsolePage = ({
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
  // Same scheme rule as the mobile app: https pages imply wss + TLS API.
  const secure = window.location.protocol === "https:";
  const base = `${secure ? "https" : "http"}://${host}:${port}`;

  const [view, setView] = useState<View>("screen");
  const [statusText, setStatusText] = useState("connecting…");
  const [statusOk, setStatusOk] = useState(false);
  const [hello, setHello] = useState<HelloMsg | null>(null);
  const [stats, setStats] = useState<StatsMsg | null>(null);
  const [server, setServer] = useState<StatusMsg | null>(null);
  const [ports, setPorts] = useState<PortEntry[] | null>(null);
  const [apps, setApps] = useState<AppEntry[] | null>(null);
  const [calcExpr, setCalcExpr] = useState("");
  const [frameUrl, setFrameUrl] = useState<string | null>(null);
  const frameUrlRef = useRef<string | null>(null);
  const [showBuild, setShowBuild] = useState(false);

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
    try {
      const r = await fetch(`${base}/ports?${auth}`);
      setPorts(await r.json());
    } catch {
      /* ignore */
    }
    try {
      const r = await fetch(`${base}/apps?${auth}`);
      setApps(await r.json());
    } catch {
      /* ignore */
    }
  }, [base, token]);

  useEffect(() => {
    let closed = false;
    const url = `${secure ? "wss" : "ws"}://${host}:${port}/ws?token=${encodeURIComponent(token)}`;
    const ws = new WebSocket(url);
    ws.binaryType = "blob";
    wsRef.current = ws;

    ws.onopen = () => {
      ws.send(
        JSON.stringify({
          type: "hello",
          name: "OpenDeck Desktop Web",
          version: 1,
        }),
      );
      setDeckStatus("connected", true);
      pollHttp();
      pollRef.current = setInterval(pollHttp, 5000);
    };

    ws.onmessage = (ev) => {
      if (typeof ev.data !== "string") {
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
        const s = msg as unknown as StatsMsg;
        setStats(s);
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

  const send = useCallback((msg: Record<string, unknown>) => {
    const ws = wsRef.current;
    if (ws && ws.readyState === WebSocket.OPEN) ws.send(JSON.stringify(msg));
  }, []);

  const openUrl = useCallback(
    (url: string) => {
      fetch(`${base}/open?token=${encodeURIComponent(token)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ url }),
      }).catch(() => {});
    },
    [base, token],
  );

  const viewCls = "h-full min-h-0 overflow-hidden";
  const content = (() => {
    switch (view) {
      case "screen":
        return (
          <StreamView
            hello={hello}
            frameUrl={frameUrl}
            send={send}
            active={view === "screen"}
          />
        );
      case "overview":
        return (
          <OverviewView
            base={base}
            token={token}
            hello={hello}
            stats={stats}
            server={server}
            ports={ports}
            apps={apps}
          />
        );
      case "pairing":
        return (
          <PairingView
            host={host}
            port={port}
            token={token}
            base={base}
            secure={secure}
          />
        );
      case "server":
        return (
          <ServerView
            host={host}
            port={port}
            token={token}
            hello={hello}
            server={server}
          />
        );
      case "system":
        return <SystemView stats={stats} hello={hello} server={server} />;
      case "ports":
        return <PortsView ports={ports} base={base} token={token} />;
      case "apps":
        return <AppsView apps={apps} />;
      case "clipboard":
        return <ClipboardView base={base} token={token} />;
      case "controls":
        return <ControlView base={base} token={token} />;
      case "workspaces":
        return <WorkspacesView base={base} token={token} />;
      case "ip":
        return <IPView host={host} port={port} secure={secure} />;
      case "dns":
        return <DnsView />;
      case "bookmarks":
        return (
          <div className="h-full overflow-y-auto p-1">
            {BOOKMARK_PAGES.map((items, i) => (
              <div key={i} className="mb-4">
                <BookmarksView
                  items={items}
                  index={i}
                  total={BOOKMARK_PAGES.length}
                  onOpen={openUrl}
                />
              </div>
            ))}
          </div>
        );
      case "calc":
        return (
          <CalculatorView
            expression={calcExpr}
            onExpression={setCalcExpr}
            active={view === "calc"}
          />
        );
      case "convert":
        return <ConverterView expression={calcExpr} />;
      case "widgets":
        return <WidgetsPage />;
      case "clock":
        return <ClockPage />;
      case "worldclock":
        return <WorldClockPage />;
    }
  })();

  return (
    <div className="flex h-full">
      <aside className="bg-base-200 border-neutral flex w-52 shrink-0 flex-col border-r">
        <div className="flex items-center gap-2 px-4 py-3">
          <PiDesktop className="text-primary text-lg" />
          <span className="font-bold tracking-tight">OpenDeck</span>
        </div>
        <nav className="flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto px-2 pb-3">
          {NAV.map((group) => (
            <div key={group.group}>
              <div className="text-muted px-3 pb-1 text-[10px] font-semibold tracking-widest uppercase">
                {group.group}
              </div>
              {group.items.map((item) => (
                <button
                  key={item.id}
                  className={cx(
                    NAV_ITEM_CLS,
                    view === item.id && NAV_ITEM_ACTIVE_CLS,
                  )}
                  onClick={() => setView(item.id)}
                >
                  <item.icon className="shrink-0" />
                  {item.label}
                </button>
              ))}
            </div>
          ))}
        </nav>
        <div className="border-neutral border-t px-4 py-2">
          <button
            className="text-muted hover:text-base-content w-full cursor-pointer border-0 bg-transparent text-left text-xs"
            onClick={() => setShowBuild(true)}
          >
            v{APP_VERSION}
          </button>
        </div>
      </aside>

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="border-neutral flex items-center gap-3 border-b px-4 py-2">
          <span
            className={cx(
              "size-2.5 shrink-0 rounded-full",
              statusOk ? "bg-success" : "bg-error",
            )}
          />
          <span className="text-muted truncate text-xs">{statusText}</span>
          <span className="flex-1" />
          <span className="text-muted hidden text-xs sm:inline">
            {host}:{port}
          </span>
          <button
            className="btn btn-ghost btn-xs"
            onClick={pollHttp}
            aria-label="refresh"
            title="refresh"
          >
            <PiArrowClockwise />
          </button>
          <button
            className="btn btn-ghost btn-xs text-error"
            onClick={onClose}
            aria-label="disconnect"
            title="disconnect"
          >
            <PiPower />
          </button>
        </header>
        <main className={cx(viewCls, "p-3")}>{content}</main>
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
            <h3 className="text-base font-bold">
              OpenDeck Desktop v{APP_VERSION}
            </h3>
            <p className="text-muted mt-1 text-sm">Built {BUILD_TIME}</p>
            <p className="text-muted mt-2 text-xs">
              Companion console for open-deck-server — screen streaming,
              pairing, and host administration.
            </p>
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
    </div>
  );
};
