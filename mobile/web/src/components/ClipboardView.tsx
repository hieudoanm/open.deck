import { useCallback, useEffect, useState } from "react";
import type { ClipboardEntry } from "../types";
import {
  cx,
  emptyCls,
  listCls,
  pageTitleCls,
  rowCls,
  rowNameCls,
} from "../lib/ui";
import { Widget } from "../widgets/Widget";
import { SkeletonRows } from "../widgets/Skeleton";

/** Desktop clipboard history — `GET/POST/DELETE /clipboard` (token-gated).
 *  Natives' Clipboard page parity (desktop side; phone clipboard n/a on web). */
export const ClipboardView = ({
  base,
  token,
}: {
  base: string;
  token: string;
}) => {
  const [items, setItems] = useState<ClipboardEntry[] | null>(null);
  const [draft, setDraft] = useState("");
  const [err, setErr] = useState<string | null>(null);

  const authed = `${base}/clipboard?token=${encodeURIComponent(token)}`;

  const load = useCallback(async () => {
    try {
      const r = await fetch(authed);
      if (!r.ok) throw new Error(String(r.status));
      setItems(await r.json());
      setErr(null);
    } catch {
      setErr("unreachable");
    }
  }, [authed]);

  useEffect(() => {
    const first = setTimeout(load, 0);
    const t = setInterval(load, 5000);
    return () => {
      clearTimeout(first);
      clearInterval(t);
    };
  }, [load]);

  const write = useCallback(
    async (content: string) => {
      try {
        await fetch(authed, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body: JSON.stringify({ content }),
        });
        load();
      } catch {
        /* surfaced on next poll */
      }
    },
    [authed, load],
  );

  const clear = useCallback(async () => {
    if (!window.confirm("Clear desktop clipboard history?")) return;
    try {
      await fetch(authed, { method: "DELETE" });
      load();
    } catch {
      /* ignore */
    }
  }, [authed, load]);

  return (
    <>
      <div className={cx(pageTitleCls, "flex items-center gap-2")}>
        Clipboard
        <span className="flex-1" />
        <button
          className="text-error cursor-pointer text-xs font-semibold"
          onClick={clear}
        >
          Clear
        </button>
      </div>
      {err && <div className="text-error mb-1 text-xs">{err}</div>}
      <div className="mb-2 flex gap-2">
        <input
          type="text"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter" && draft.trim()) {
              write(draft);
              setDraft("");
            }
          }}
          placeholder="Copy text to desktop…"
          className="input input-sm input-bordered bg-base-200 flex-1"
        />
        <button
          className="btn btn-sm btn-primary"
          disabled={!draft.trim()}
          onClick={() => {
            write(draft);
            setDraft("");
          }}
        >
          Copy
        </button>
      </div>
      <Widget className="min-h-0 flex-1">
        <div className={listCls}>
          {items == null ? (
            <SkeletonRows />
          ) : items.length === 0 ? (
            <div className={emptyCls}>clipboard empty</div>
          ) : (
            items.slice(0, 60).map((c) => (
              <button
                key={c.id}
                className={cx(rowCls, "w-full cursor-pointer text-left")}
                title="copy back to desktop"
                onClick={() => write(c.content)}
              >
                <b className={rowNameCls}>
                  {c.is_url ? "🔗 " : ""}
                  {c.content.length > 80
                    ? c.content.slice(0, 80) + "…"
                    : c.content}
                </b>
                <span className="numCls">
                  ×{c.copied_count} ·{" "}
                  {new Date(c.created_at).toLocaleTimeString()}
                </span>
              </button>
            ))
          )}
        </div>
      </Widget>
    </>
  );
};
