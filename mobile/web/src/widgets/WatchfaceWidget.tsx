import { useState } from "react";
import { useNow } from "../hooks/useNow";
import { cx, subCls } from "../lib/ui";
import { Widget } from "./Widget";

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
    <div className="relative mx-auto aspect-square w-full max-w-55">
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

export const WatchfaceWidget = () => {
  const [face, setFace] = useState<Face>("dot");
  const now = useNow(1000);
  return (
    <Widget
      label={
        <span className="flex items-center justify-between">
          Watchface
          <span className="flex gap-1">
            {(["dot", "minimal"] as const).map((f) => (
              <button
                key={f}
                className={cx(
                  "cursor-pointer rounded border-0 px-1.5 py-px text-[10px] uppercase",
                  face === f
                    ? "bg-primary text-white"
                    : "bg-base-300 text-muted hover:text-base-content",
                )}
                onClick={() => setFace(f)}
              >
                {f}
              </button>
            ))}
          </span>
        </span>
      }
    >
      {face === "dot" ? <DotFace now={now} /> : <MinimalFace now={now} />}
    </Widget>
  );
};
