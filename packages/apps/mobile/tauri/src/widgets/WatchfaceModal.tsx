import { useState } from "react";
import { useNow } from "../hooks/useNow";
import { cx, subCls } from "../lib/ui";
import { DetailModal } from "../components/DetailModal";

type Face = "dot" | "minimal";

const two = (n: number) => String(n).padStart(2, "0");

// Analog "dot" face — hour/minute/second hands rendered as dots on a ring,
// ported from the native Clock watchface.
const DotFace = ({ now }: { now: Date }) => {
  const size = 180;
  const c = size / 2;
  const r = size * 0.36;
  const hourA = ((now.getHours() % 12) + now.getMinutes() / 60) * 30;
  const minA = (now.getMinutes() + now.getSeconds() / 60) * 6;
  const secA = now.getSeconds() * 6;
  const dot = (angle: number, radius: number, d: number, cls: string) => {
    const rad = ((angle - 90) * Math.PI) / 180;
    return (
      <div
        className={cx("absolute rounded-full", cls)}
        style={{
          width: d,
          height: d,
          left: c + radius * Math.cos(rad) - d / 2,
          top: c + radius * Math.sin(rad) - d / 2,
        }}
      />
    );
  };
  return (
    <div className="relative mx-auto aspect-square w-full max-w-70">
      <div className="bg-base-300 border-neutral absolute inset-0 rounded-full border-2 shadow-lg" />
      {dot(hourA, r * 0.82, 10, "bg-accent")}
      {dot(minA, r, 7, "bg-base-content/60")}
      {dot(secA, r * 1.12, 4, "bg-base-content/30")}
      <div className="bg-base-content absolute top-1/2 left-1/2 size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full" />
    </div>
  );
};

const MinimalFace = ({ now }: { now: Date }) => (
  <div className="flex h-full flex-col items-center justify-center">
    <div className="font-mono text-5xl font-light tracking-tight tabular-nums">
      {two(now.getHours())}
      <span className="text-base-content/30">:</span>
      <span className="text-accent">{two(now.getMinutes())}</span>
      <span className="text-base-content/30">:</span>
      <span className="text-base-content/70">{two(now.getSeconds())}</span>
    </div>
    <div className={cx(subCls, "mt-2")}>
      {now.toLocaleDateString("en-US", {
        weekday: "long",
        month: "long",
        day: "numeric",
      })}
    </div>
  </div>
);

/** Watchface as a modal — opened by tapping the Time widget on the Clock
 *  page (natives' watchface section parity). */
export const WatchfaceModal = ({ onClose }: { onClose: () => void }) => {
  const [face, setFace] = useState<Face>("dot");
  const now = useNow(1000);
  return (
    <DetailModal title="Watchface" onClose={onClose}>
      <div className="flex justify-center gap-1">
        {(["dot", "minimal"] as const).map((f) => (
          <button
            key={f}
            className={cx(
              "cursor-pointer rounded-full border-0 px-2 py-0.5 text-[10px] uppercase",
              face === f
                ? "bg-primary text-primary-content"
                : "bg-base-300 text-muted hover:text-base-content",
            )}
            onClick={() => setFace(f)}
          >
            {f}
          </button>
        ))}
      </div>
      <div className="py-2">
        {face === "dot" ? <DotFace now={now} /> : <MinimalFace now={now} />}
      </div>
    </DetailModal>
  );
};
