import { useCallback, useEffect, useState } from "react";
import { PiArrowClockwise, PiPower } from "react-icons/pi";
import type {
  ActionInfo,
  AppEntry,
  DeviceInfo,
  HelloMsg,
  PortEntry,
  StatsMsg,
  StatusMsg,
} from "../types";
import { fmtBytes, fmtRate, fmtUptime } from "../lib/format";
import {
  cx,
  emptyCls,
  labelCls,
  pageTitleCls,
  rowCls,
  valueCls,
} from "../lib/ui";
import { SkeletonTiles } from "../widgets/Skeleton";

const auth = (token: string) => `token=${encodeURIComponent(token)}`;

const Card = ({
  title,
  children,
  action,
}: {
  title: string;
  children: React.ReactNode;
  action?: React.ReactNode;
}) => (
  <section className="bg-base-200 border-neutral flex min-h-0 flex-col rounded-2xl border p-4">
    <div className="mb-2 flex items-center justify-between gap-2">
      <div className={pageTitleCls}>{title}</div>
      {action}
    </div>
    {children}
  </section>
);

const Stat = ({ label, value }: { label: string; value: string }) => (
  <div className="min-w-0">
    <div className={labelCls}>{label}</div>
    <div className={cx(valueCls, "mt-0.5 text-base")}>{value}</div>
  </div>
);

/** Overview — the desktop companions' status/pairing panel, plus the
 *  `/devices` and `/actions` endpoints the mobile pager doesn't surface. */
export const OverviewView = ({
  base,
  token,
  hello,
  stats,
  server,
  ports,
  apps,
}: {
  base: string;
  token: string;
  hello: HelloMsg | null;
  stats: StatsMsg | null;
  server: StatusMsg | null;
  ports: PortEntry[] | null;
  apps: AppEntry[] | null;
}) => {
  const [devices, setDevices] = useState<DeviceInfo[] | null>(null);
  const [actions, setActions] = useState<ActionInfo[] | null>(null);
  const [actionMsg, setActionMsg] = useState("");

  const refresh = useCallback(async () => {
    try {
      const r = await fetch(`${base}/devices?${auth(token)}`);
      setDevices(await r.json());
    } catch {
      /* ignore */
    }
    try {
      const r = await fetch(`${base}/actions?${auth(token)}`);
      setActions(await r.json());
    } catch {
      /* ignore */
    }
  }, [base, token]);

  useEffect(() => {
    const first = setTimeout(refresh, 0);
    const t = setInterval(refresh, 5000);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  }, [refresh]);

  const disconnect = async (id: number) => {
    await fetch(`${base}/devices/${id}/disconnect?${auth(token)}`, {
      method: "POST",
    }).catch(() => {});
    refresh();
  };

  const runAction = async (name: string) => {
    setActionMsg("");
    try {
      const r = await fetch(`${base}/actions/run?${auth(token)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name }),
      });
      setActionMsg(r.ok ? `ran '${name}'` : await r.text());
    } catch {
      setActionMsg("request failed");
    }
  };

  const s = stats;
  const sw = hello?.stream_width ?? server?.desktop_width;
  const sh = hello?.stream_height ?? server?.desktop_height;

  return (
    <div className="grid h-full min-h-0 grid-cols-3 gap-3 overflow-y-auto p-1">
      <Card title="Server">
        <div className="grid grid-cols-2 gap-x-4 gap-y-3">
          <Stat label="Clients" value={server ? String(server.clients) : "—"} />
          <Stat label="FPS" value={server ? String(server.fps) : "—"} />
          <Stat
            label="Monitor"
            value={
              server ? `${server.desktop_width}×${server.desktop_height}` : "—"
            }
          />
          <Stat label="Stream" value={sw && sh ? `${sw}×${sh}` : "—"} />
        </div>
        {s && (
          <div className="border-neutral mt-3 grid grid-cols-2 gap-x-4 gap-y-3 border-t pt-3">
            <Stat
              label="CPU"
              value={
                s.cpu_percent != null ? `${s.cpu_percent.toFixed(0)}%` : "—"
              }
            />
            <Stat
              label="Memory"
              value={`${fmtBytes(s.mem_used)} / ${fmtBytes(s.mem_total)}`}
            />
            <Stat label="Disk" value={fmtBytes(s.disk_used)} />
            <Stat
              label="Net"
              value={`${fmtRate(s.net_rx_rate)} ↓ ${fmtRate(s.net_tx_rate)} ↑`}
            />
            <Stat label="Uptime" value={fmtUptime(s.uptime_secs)} />
            <Stat label="Host" value={s.host_model || s.cpu_brand || "—"} />
          </div>
        )}
      </Card>

      <Card
        title="Devices"
        action={
          <button
            className="btn btn-ghost btn-xs"
            onClick={refresh}
            aria-label="refresh devices"
          >
            <PiArrowClockwise />
          </button>
        }
      >
        {!devices && <SkeletonTiles count={3} />}
        {devices?.length === 0 && (
          <div className={emptyCls}>No devices connected.</div>
        )}
        <ul className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto">
          {devices?.map((d) => (
            <li
              key={d.id}
              className="bg-base-300 flex items-center gap-2 rounded-xl px-3 py-2"
            >
              <div className="min-w-0 flex-1">
                <div className="truncate text-sm font-medium">{d.name}</div>
                <div className="text-muted truncate text-xs">
                  {d.addr} · since{" "}
                  {new Date(d.connected_at * 1000).toLocaleTimeString()}
                </div>
              </div>
              <button
                className="btn btn-ghost btn-xs text-error"
                onClick={() => disconnect(d.id)}
                aria-label={`disconnect ${d.name}`}
              >
                <PiPower />
              </button>
            </li>
          ))}
        </ul>
        <div
          className={cx(rowCls, "border-neutral mt-2 shrink-0 border-t pt-2")}
        >
          <span>Listening ports</span>
          <span className="tabular-nums">{ports?.length ?? "—"}</span>
        </div>
        <div className={rowCls}>
          <span>Running apps</span>
          <span className="tabular-nums">{apps?.length ?? "—"}</span>
        </div>
      </Card>

      <Card title="Actions">
        {!actions && <SkeletonTiles count={4} />}
        {actions?.length === 0 && (
          <div className={emptyCls}>
            No actions — add them in the server&apos;s actions.json.
          </div>
        )}
        <ul className="flex min-h-0 flex-1 flex-col gap-1.5 overflow-y-auto">
          {actions?.map((a) => (
            <li key={a.name}>
              <button
                className="bg-base-300 hover:border-primary flex w-full items-center justify-between gap-2 rounded-xl border border-transparent px-3 py-2 text-left"
                onClick={() => runAction(a.name)}
              >
                <span className="truncate text-sm font-medium">{a.name}</span>
                <span className="text-muted shrink-0 text-xs">{a.kind}</span>
              </button>
            </li>
          ))}
        </ul>
        {actionMsg && (
          <div className="text-muted mt-2 shrink-0 text-xs">{actionMsg}</div>
        )}
      </Card>
    </div>
  );
};
