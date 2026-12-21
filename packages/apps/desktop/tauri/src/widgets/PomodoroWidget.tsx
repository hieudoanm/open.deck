import { useEffect, useRef, useState } from "react";
import {
  PiArrowCounterClockwise,
  PiPauseFill,
  PiPlayFill,
  PiSkipForward,
} from "react-icons/pi";
import { useNow } from "../hooks/useNow";
import { cx, subCls } from "../lib/ui";
import { Widget } from "./Widget";

const PRESETS = [
  { label: "25 / 5", work: 25 * 60, rest: 5 * 60 },
  { label: "50 / 10", work: 50 * 60, rest: 10 * 60 },
  { label: "90 / 20", work: 90 * 60, rest: 20 * 60 },
] as const;

type Phase = "work" | "break";

// Port of the native PomodoroViewModel: preset work/break phases, round
// counter, 1s tick, progress ring.
export const PomodoroWidget = ({ className }: { className?: string }) => {
  const [presetIdx, setPresetIdx] = useState(1);
  const [phase, setPhase] = useState<Phase>("work");
  const phaseRef = useRef<Phase>("work");
  const setPhaseBoth = (p: Phase) => {
    phaseRef.current = p;
    setPhase(p);
  };
  const [remaining, setRemaining] = useState(PRESETS[1].work);
  const [running, setRunning] = useState(false);
  const [round, setRound] = useState(1);
  const [deadline, setDeadline] = useState<number | null>(null);
  const now = useNow(250);

  const preset = PRESETS[presetIdx];
  const total = phase === "work" ? preset.work : preset.rest;
  const secsLeft =
    running && deadline != null
      ? Math.max(0, Math.ceil((deadline - now.getTime()) / 1000))
      : remaining;
  const progress = total > 0 ? 1 - Math.min(secsLeft, total) / total : 0;

  useEffect(() => {
    if (!running) return;
    const t = setInterval(() => {
      if (deadline == null) return;
      const left = Math.ceil((deadline - Date.now()) / 1000);
      if (left > 0) return;
      // Phase ended — switch like the native tick().
      setDeadline(null);
      setRunning(false);
      const next: Phase = phaseRef.current === "work" ? "break" : "work";
      setPhaseBoth(next);
      setRemaining(next === "work" ? preset.work : preset.rest);
      if (next === "work") setRound((r) => r + 1);
    }, 250);
    return () => clearInterval(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [running, presetIdx]);

  const applyPreset = (i: number) => {
    setPresetIdx(i);
    setPhaseBoth("work");
    setRemaining(PRESETS[i].work);
    setRunning(false);
    setDeadline(null);
    setRound(1);
  };

  const toggle = () => {
    if (running) {
      setRunning(false);
      setDeadline(null);
      setRemaining(secsLeft);
    } else {
      setDeadline(Date.now() + secsLeft * 1000);
      setRunning(true);
    }
  };

  const skip = () => {
    const next: Phase = phase === "work" ? "break" : "work";
    setPhaseBoth(next);
    if (next === "work") setRound((r) => r + 1);
    setRemaining(next === "work" ? preset.work : preset.rest);
    setRunning(false);
    setDeadline(null);
  };

  const reset = () => {
    setRemaining(total);
    setRunning(false);
    setDeadline(null);
  };

  const accent = phase === "work";
  const R = 34;
  const C = 2 * Math.PI * R;

  return (
    <Widget
      className={className}
      label={
        <span className="flex items-center justify-between">
          Pomodoro
          <span className="flex gap-1">
            {PRESETS.map((p, i) => (
              <button
                key={p.label}
                className={cx(
                  "cursor-pointer rounded-full border-0 px-1.5 py-px text-[10px]",
                  i === presetIdx
                    ? "bg-primary text-primary-content"
                    : "bg-base-300 text-muted hover:text-base-content",
                )}
                onClick={() => applyPreset(i)}
              >
                {p.label}
              </button>
            ))}
          </span>
        </span>
      }
    >
      <div className={cx(subCls, "text-center")}>
        {phase === "work" ? "Focus" : "Break"} · Round {round}
      </div>
      <div className="relative mx-auto my-1 size-24">
        <svg viewBox="0 0 80 80" className="size-full -rotate-90">
          <circle
            cx="40"
            cy="40"
            r={R}
            fill="none"
            strokeWidth="6"
            className="stroke-base-300"
          />
          <circle
            cx="40"
            cy="40"
            r={R}
            fill="none"
            strokeWidth="6"
            strokeLinecap="round"
            strokeDasharray={C}
            strokeDashoffset={C * (1 - progress)}
            className={cx(
              "transition-[stroke-dashoffset] duration-300",
              accent ? "stroke-primary" : "stroke-success",
            )}
          />
        </svg>
        <div className="absolute inset-0 flex items-center justify-center font-mono text-lg font-medium tabular-nums">
          {`${String(Math.floor(secsLeft / 60)).padStart(2, "0")}:${String(secsLeft % 60).padStart(2, "0")}`}
        </div>
      </div>
      <div className="flex items-center justify-center gap-5">
        <button
          className="text-muted hover:text-base-content cursor-pointer border-0 bg-transparent p-0 disabled:opacity-40"
          onClick={reset}
          disabled={secsLeft === total && !running}
          aria-label="Reset"
        >
          <PiArrowCounterClockwise size={18} />
        </button>
        <button
          className={cx(
            "text-primary-content flex size-11 cursor-pointer items-center justify-center rounded-full border-0",
            accent ? "bg-primary" : "bg-success",
          )}
          onClick={toggle}
          aria-label={running ? "Pause" : "Start"}
        >
          {running ? (
            <PiPauseFill size={22} />
          ) : (
            <PiPlayFill size={22} className="ml-0.5" />
          )}
        </button>
        <button
          className="text-muted hover:text-base-content cursor-pointer border-0 bg-transparent p-0"
          onClick={skip}
          aria-label="Skip phase"
        >
          <PiSkipForward size={18} />
        </button>
      </div>
    </Widget>
  );
};
