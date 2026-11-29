import { useCallback, useEffect, useState } from "react";
import { PiArrowCounterClockwise, PiPlus, PiTrash } from "react-icons/pi";
import type {
  Workspace,
  WorkspaceRestoreResult,
  WorkspacesResponse,
} from "../types";
import { emptyCls, listCls, pageTitleCls, rowCls, rowNameCls } from "../lib/ui";
import { Widget } from "../widgets/Widget";
import { SkeletonRows } from "../widgets/Skeleton";

/** Saved window layouts — `GET/POST/DELETE /workspaces` plus
 *  `POST /workspaces/{id}/restore` (omni Workspaces parity, host-side). */
export const WorkspacesView = ({
  base,
  token,
}: {
  base: string;
  token: string;
}) => {
  const [data, setData] = useState<WorkspacesResponse | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [busy, setBusy] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const auth = `token=${encodeURIComponent(token)}`;

  const load = useCallback(async () => {
    try {
      const r = await fetch(`${base}/workspaces?${auth}`);
      if (!r.ok) throw new Error(`HTTP ${r.status}`);
      setData(await r.json());
      setErr(null);
    } catch {
      setErr("failed to load workspaces");
    }
  }, [base, auth]);

  useEffect(() => {
    // eslint-disable-next-line react-hooks/set-state-in-effect
    void load();
  }, [load]);

  const save = useCallback(async () => {
    const name = window.prompt(
      "Workspace name",
      `Workspace ${(data?.workspaces.length ?? 0) + 1}`,
    );
    if (name == null) return;
    setBusy("save");
    setErr(null);
    try {
      const r = await fetch(`${base}/workspaces?${auth}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ name }),
      });
      if (!r.ok) throw new Error((await r.text()) || `HTTP ${r.status}`);
      await load();
    } catch (e) {
      setErr(e instanceof Error ? e.message : "capture failed");
    } finally {
      setBusy(null);
    }
  }, [base, auth, data, load]);

  const restore = useCallback(
    async (ws: Workspace) => {
      setBusy(ws.id);
      setErr(null);
      setNotice(null);
      try {
        const r = await fetch(`${base}/workspaces/${ws.id}/restore?${auth}`, {
          method: "POST",
        });
        if (!r.ok) throw new Error((await r.text()) || `HTTP ${r.status}`);
        const res = (await r.json()) as WorkspaceRestoreResult;
        setNotice(
          `placed ${res.placed}/${res.placed + res.failed} windows` +
            (res.launched.length ? ` · launched ${res.launched.length}` : "") +
            (res.failed_launch.length
              ? ` · failed: ${res.failed_launch.join(", ")}`
              : ""),
        );
      } catch (e) {
        setErr(e instanceof Error ? e.message : "restore failed");
      } finally {
        setBusy(null);
      }
    },
    [base, auth],
  );

  const remove = useCallback(
    async (ws: Workspace) => {
      if (!window.confirm(`Delete workspace "${ws.name}"?`)) return;
      setBusy(ws.id);
      try {
        const r = await fetch(`${base}/workspaces/${ws.id}?${auth}`, {
          method: "DELETE",
        });
        if (!r.ok) throw new Error(`HTTP ${r.status}`);
        await load();
      } catch {
        setErr("delete failed");
      } finally {
        setBusy(null);
      }
    },
    [base, auth, load],
  );

  const unsupported = data != null && !data.supported;
  const needsPermission = data?.permission === "needed";

  return (
    <>
      <div className={pageTitleCls}>Workspaces</div>
      {err && <div className="text-error mb-1 text-xs">{err}</div>}
      {notice && <div className="text-success mb-1 text-xs">{notice}</div>}
      {unsupported && (
        <div className="text-warning mb-1 text-xs">
          window management unsupported on this host
        </div>
      )}
      {needsPermission && (
        <div className="text-warning mb-1 text-xs">
          grant Accessibility permission to the server to restore windows
        </div>
      )}
      <Widget className="min-h-0 flex-1">
        <div className="mb-1 flex items-center justify-between">
          <span className="text-muted text-xs">
            {data ? `${data.workspaces.length} saved` : ""}
          </span>
          <button
            className="btn btn-primary btn-xs"
            disabled={busy != null || unsupported}
            onClick={save}
          >
            <PiPlus /> Save current
          </button>
        </div>
        <div className={listCls}>
          {data == null ? (
            <SkeletonRows />
          ) : data.workspaces.length === 0 ? (
            <div className={emptyCls}>no saved layouts</div>
          ) : (
            data.workspaces.map((ws) => (
              <div className={rowCls} key={ws.id}>
                <b className={rowNameCls}>{ws.name}</b>
                <span className="text-muted text-xs">
                  {ws.windows.length} windows
                </span>
                <span className="flex gap-1">
                  <button
                    className="text-primary cursor-pointer text-xs disabled:opacity-40"
                    disabled={busy === ws.id || needsPermission}
                    title="restore window layout"
                    onClick={() => restore(ws)}
                  >
                    <PiArrowCounterClockwise /> Restore
                  </button>
                  <button
                    className="text-error cursor-pointer text-xs disabled:opacity-40"
                    disabled={busy === ws.id}
                    title="delete"
                    onClick={() => remove(ws)}
                  >
                    <PiTrash />
                  </button>
                </span>
              </div>
            ))
          )}
        </div>
      </Widget>
    </>
  );
};
