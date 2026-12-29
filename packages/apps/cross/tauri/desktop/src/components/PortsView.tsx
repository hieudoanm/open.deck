import { useCallback, useState } from "react";
import type { PortEntry } from "../types";
import { emptyCls, listCls, pageTitleCls, rowNameCls } from "../lib/ui";
import { Widget } from "../widgets/Widget";
import { SkeletonRows } from "../widgets/Skeleton";

/** Listening ports — `GET /ports` plus token-gated `POST /ports/kill`
 *  (natives' Ports page parity). */
export const PortsView = ({
  ports,
  base,
  token,
}: {
  ports: PortEntry[] | null;
  base: string;
  token: string;
}) => {
  const [busy, setBusy] = useState<number | null>(null);
  const [killErr, setKillErr] = useState<string | null>(null);

  const kill = useCallback(
    async (p: PortEntry, force: boolean) => {
      const label = p.process || `pid ${p.pid}`;
      if (
        !window.confirm(
          force
            ? `Force kill ${label} (pid ${p.pid})?`
            : `Kill ${label} (pid ${p.pid})?`,
        )
      )
        return;
      setBusy(p.pid);
      setKillErr(null);
      try {
        const r = await fetch(
          `${base}/ports/kill?token=${encodeURIComponent(token)}`,
          {
            method: "POST",
            headers: { "Content-Type": "application/json" },
            body: JSON.stringify({ pid: p.pid, force }),
          },
        );
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
      } catch {
        setKillErr(`kill failed for ${label}`);
      } finally {
        setBusy(null);
      }
    },
    [base, token],
  );

  return (
    <>
      <div className={pageTitleCls}>Listening ports</div>
      {killErr && <div className="text-error mb-1 text-xs">{killErr}</div>}
      <Widget className="min-h-0 flex-1">
        <div className={listCls}>
          {ports == null ? (
            <SkeletonRows />
          ) : ports.length === 0 ? (
            <div className={emptyCls}>no listeners</div>
          ) : (
            ports.slice(0, 60).map((p, i) => (
              <div className="flex items-baseline gap-2 py-0.5 text-xs" key={i}>
                <b className={rowNameCls}>{p.process || "?"}</b>
                <span className="text-primary font-mono font-bold">
                  :{p.port}
                </span>
                <span className="text-muted shrink-0 font-mono">
                  {p.protocol} {p.address} · {p.state}
                </span>
                <span className="flex-1" />
                {p.pid > 0 && (
                  <span className="flex gap-1">
                    <button
                      className="text-error cursor-pointer text-xs disabled:opacity-40"
                      disabled={busy === p.pid}
                      onClick={() => kill(p, false)}
                    >
                      Kill
                    </button>
                    <button
                      className="text-error/70 cursor-pointer text-xs disabled:opacity-40"
                      disabled={busy === p.pid}
                      onClick={() => kill(p, true)}
                    >
                      Force
                    </button>
                  </span>
                )}
              </div>
            ))
          )}
        </div>
      </Widget>
    </>
  );
};
